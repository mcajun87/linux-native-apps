//! 下载器客户端：qBittorrent Web API v2 / Transmission JSON-RPC / ruTorrent httprpc
use crate::pt::adapters::client_for;
use crate::pt::model::*;
use base64::Engine;
use serde_json::{json, Value};
use std::collections::HashMap;

fn norm_base(cfg: &DownloaderConfig) -> String { cfg.base_url().trim_end_matches('/').to_string() }

fn status_kind(state: &str) -> (&'static str, &'static str) { DownloadTask::label_for(state) }

// ═══════════════════════ qBittorrent ═══════════════════════
struct Qb<'a> { prefs: &'a Prefs, cfg: &'a DownloaderConfig, client: reqwest::blocking::Client, cookie: String }
impl<'a> Qb<'a> {
    fn login(prefs: &'a Prefs, cfg: &'a DownloaderConfig) -> Result<Qb<'a>, String> {
        let client = client_for(prefs, cfg.config.allow_self_signed_cert)?;
        let base = norm_base(cfg);
        let r = client.post(format!("{}/api/v2/auth/login", base)).header("Referer", format!("{}/", base)).header("Origin", base.clone())
            .form(&[("username", cfg.config.username.as_str()), ("password", cfg.secret().as_str())]).send().map_err(|e| format!("qBittorrent 连接失败: {e}"))?;
        let status = r.status();
        let cookies: Vec<String> = r.headers().get_all("set-cookie").iter().filter_map(|v| v.to_str().ok()).map(|s| s.split(';').next().unwrap_or("").to_string()).filter(|s| !s.is_empty()).collect();
        let text = r.text().unwrap_or_default();
        if status == reqwest::StatusCode::FORBIDDEN || text.trim().eq_ignore_ascii_case("Fails.") { return Err("qBittorrent 登录失败：用户名或密码错误（或 IP 被暂时封禁）".into()); }
        if !status.is_success() { return Err(format!("qBittorrent 登录失败: HTTP {}", status.as_u16())); }
        // 登录成功返回 Ok. 或空；即便没有返回 SID 也保留空 cookie（部分 qB 允许免登录）
        Ok(Qb { prefs, cfg, client, cookie: cookies.join("; ") })
    }
    fn get(&self, path: &str) -> Result<reqwest::blocking::Response, String> {
        let mut rb = self.client.get(format!("{}{}", norm_base(self.cfg), path)).header("Referer", format!("{}/", norm_base(self.cfg)));
        if !self.cookie.is_empty() { rb = rb.header("Cookie", &self.cookie); }
        rb.send().map_err(|e| format!("qBittorrent 请求失败: {e}"))
    }
    fn post(&self, path: &str, form: &[(&str, &str)]) -> Result<reqwest::blocking::Response, String> {
        let mut rb = self.client.post(format!("{}{}", norm_base(self.cfg), path)).header("Referer", format!("{}/", norm_base(self.cfg))).form(form);
        if !self.cookie.is_empty() { rb = rb.header("Cookie", &self.cookie); }
        rb.send().map_err(|e| format!("qBittorrent 请求失败: {e}"))
    }
}

fn qb_tasks(q: &Qb) -> Result<Vec<DownloadTask>, String> {
    let r = q.get("/api/v2/torrents/info")?;
    if !r.status().is_success() { return Err(format!("获取任务失败: HTTP {}", r.status().as_u16())); }
    let arr: Value = r.json().map_err(|e| format!("解析任务失败: {e}"))?;
    let mut out = Vec::new();
    for t in arr.as_array().cloned().unwrap_or_default() {
        let state = t.get("state").and_then(|x| x.as_str()).unwrap_or("unknown").to_string();
        let (label, kind) = status_kind(&state);
        out.push(DownloadTask {
            hash: t.get("hash").and_then(|x| x.as_str()).unwrap_or("").to_string(), name: t.get("name").and_then(|x| x.as_str()).unwrap_or("").to_string(),
            state: state.clone(), state_label: label.into(), state_kind: kind.into(), size: t.get("size").and_then(|x| x.as_i64()).unwrap_or(0),
            progress: t.get("progress").and_then(|x| x.as_f64()).unwrap_or(0.0), dlspeed: t.get("dlspeed").and_then(|x| x.as_i64()).unwrap_or(0), upspeed: t.get("upspeed").and_then(|x| x.as_i64()).unwrap_or(0),
            eta: t.get("eta").and_then(|x| x.as_i64()).unwrap_or(0), category: t.get("category").and_then(|x| x.as_str()).unwrap_or("").to_string(),
            tags: t.get("tags").and_then(|x| x.as_str()).unwrap_or("").to_string(), save_path: t.get("save_path").and_then(|x| x.as_str()).unwrap_or("").to_string(),
            added_on: t.get("added_on").and_then(|x| x.as_i64()).unwrap_or(0), amount_left: t.get("amount_left").and_then(|x| x.as_i64()).unwrap_or(0),
            ratio: t.get("ratio").and_then(|x| x.as_f64()).unwrap_or(0.0), uploaded: t.get("uploaded").and_then(|x| x.as_i64()).unwrap_or(0),
        });
    }
    Ok(out)
}

// ═══════════════════════ Transmission ═══════════════════════
struct Tr<'a> { prefs: &'a Prefs, cfg: &'a DownloaderConfig, client: reqwest::blocking::Client, sid: String }
impl<'a> Tr<'a> {
    fn new(prefs: &'a Prefs, cfg: &'a DownloaderConfig) -> Result<Tr<'a>, String> {
        let client = client_for(prefs, cfg.config.allow_self_signed_cert)?;
        Ok(Tr { prefs, cfg, client, sid: String::new() })
    }
    fn endpoint(&self) -> String {
        let b = norm_base(self.cfg);
        if b.ends_with("/transmission/rpc") { b } else { format!("{}/transmission/rpc", b) }
    }
    fn rpc(&mut self, method: &str, arguments: Value) -> Result<Value, String> {
        let _ = self.prefs;
        for attempt in 0..2 {
            let mut rb = self.client.post(self.endpoint()).header("Content-Type", "application/json").json(&json!({"method": method, "arguments": arguments}));
            if !self.cfg.config.username.is_empty() { rb = rb.basic_auth(&self.cfg.config.username, Some(self.secret())); }
            if !self.sid.is_empty() { rb = rb.header("X-Transmission-Session-Id", &self.sid); }
            let r = rb.send().map_err(|e| format!("Transmission 连接失败: {e}"))?;
            if r.status().as_u16() == 409 {
                if let Some(s) = r.headers().get("X-Transmission-Session-Id").and_then(|v| v.to_str().ok()) { self.sid = s.to_string(); }
                if attempt == 0 { continue; }
                return Err("Transmission 会话协商失败（409）".into());
            }
            if r.status().as_u16() == 401 { return Err("Transmission 认证失败：用户名或密码错误".into()); }
            if !r.status().is_success() { return Err(format!("Transmission 请求失败: HTTP {}", r.status().as_u16())); }
            let v: Value = r.json().map_err(|e| format!("Transmission 响应解析失败: {e}"))?;
            if v.get("result").and_then(|x| x.as_str()).unwrap_or("success") != "success" { return Err(format!("Transmission 返回错误: {}", v.get("result").and_then(|x| x.as_str()).unwrap_or(""))); }
            return Ok(v.get("arguments").cloned().unwrap_or(Value::Null));
        }
        Err("Transmission 请求失败".into())
    }
    fn secret(&self) -> &str { if !self.cfg.config.password.is_empty() { &self.cfg.config.password } else { &self.cfg.password } }
}

fn tr_tasks(tr: &mut Tr) -> Result<Vec<DownloadTask>, String> {
    let a = tr.rpc("torrent-get", json!({"fields": ["id","name","status","totalSize","percentDone","rateDownload","rateUpload","eta","labels","downloadDir","addedDate","leftUntilDone","uploadRatio","activityDate","hashString","uploadedEver"]}))?;
    let mut out = Vec::new();
    for t in a.get("torrents").and_then(|x| x.as_array()).cloned().unwrap_or_default() {
        let st = t.get("status").and_then(|x| x.as_i64()).unwrap_or(0);
        let state = match st { 0 => "stopped", 1 | 2 => "checkingDL", 3 | 5 => "queuedDL", 4 => "downloading", 6 => "seeding", _ => "unknown" };
        let (label, kind) = status_kind(state);
        let labels: Vec<String> = t.get("labels").and_then(|x| x.as_array()).map(|a| a.iter().map(|x| x.as_str().unwrap_or("").to_string()).collect()).unwrap_or_default();
        out.push(DownloadTask {
            hash: t.get("hashString").and_then(|x| x.as_str()).unwrap_or("").to_string(), name: t.get("name").and_then(|x| x.as_str()).unwrap_or("").to_string(),
            state: state.into(), state_label: label.into(), state_kind: kind.into(), size: t.get("totalSize").and_then(|x| x.as_i64()).unwrap_or(0),
            progress: t.get("percentDone").and_then(|x| x.as_f64()).unwrap_or(0.0), dlspeed: t.get("rateDownload").and_then(|x| x.as_i64()).unwrap_or(0), upspeed: t.get("rateUpload").and_then(|x| x.as_i64()).unwrap_or(0),
            eta: t.get("eta").and_then(|x| x.as_i64()).unwrap_or(0), category: labels.first().cloned().unwrap_or_default(), tags: labels.iter().skip(1).cloned().collect::<Vec<_>>().join(","),
            save_path: t.get("downloadDir").and_then(|x| x.as_str()).unwrap_or("").to_string(), added_on: t.get("addedDate").and_then(|x| x.as_i64()).unwrap_or(0),
            amount_left: t.get("leftUntilDone").and_then(|x| x.as_i64()).unwrap_or(0), ratio: t.get("uploadRatio").and_then(|x| x.as_f64()).unwrap_or(0.0), uploaded: t.get("uploadedEver").and_then(|x| x.as_i64()).unwrap_or(0),
        });
    }
    Ok(out)
}
fn tr_hashes_to_ids(tr: &mut Tr, hashes: &[String]) -> Result<Vec<i64>, String> {
    let a = tr.rpc("torrent-get", json!({"fields": ["id","hashString"]}))?;
    let mut ids = Vec::new();
    for t in a.get("torrents").and_then(|x| x.as_array()).cloned().unwrap_or_default() {
        let h = t.get("hashString").and_then(|x| x.as_str()).unwrap_or("").to_lowercase();
        if hashes.iter().any(|x| x.to_lowercase() == h) { if let Some(id) = t.get("id").and_then(|x| x.as_i64()) { ids.push(id); } }
    }
    Ok(ids)
}

// ═══════════════════════ ruTorrent ═══════════════════════
fn rt_client(prefs: &Prefs, cfg: &DownloaderConfig) -> Result<reqwest::blocking::Client, String> { client_for(prefs, cfg.config.allow_self_signed_cert) }
fn rt_req(rb: reqwest::blocking::RequestBuilder, cfg: &DownloaderConfig) -> reqwest::blocking::RequestBuilder {
    if !cfg.config.username.is_empty() { rb.basic_auth(&cfg.config.username, Some(cfg.secret())) } else { rb }
}
fn rt_tasks(prefs: &Prefs, cfg: &DownloaderConfig) -> Result<Vec<DownloadTask>, String> {
    let c = rt_client(prefs, cfg)?;
    let r = rt_req(c.post(format!("{}/plugins/httprpc/action.php", norm_base(cfg))), cfg).form(&[("mode", "list")]).send().map_err(|e| format!("ruTorrent 连接失败: {e}"))?;
    if r.status().as_u16() == 401 { return Err("ruTorrent 认证失败".into()); }
    let v: Value = r.json().map_err(|e| format!("ruTorrent 响应解析失败: {e}"))?;
    let mut out = Vec::new();
    for (hash, raw) in v.get("t").and_then(|x| x.as_object()).cloned().unwrap_or_default() {
        let arr = raw.as_array().cloned().unwrap_or_default();
        let g = |i: usize| -> i64 { arr.get(i).map(|x| { if let Some(n) = x.as_i64() { n } else if let Some(f) = x.as_f64() { f as i64 } else { x.as_str().unwrap_or("").trim().parse().unwrap_or(0) } }).unwrap_or(0) };
        let gs = |i: usize| -> String { arr.get(i).map(|x| if let Some(s) = x.as_str() { s.to_string() } else { x.to_string() }).unwrap_or_default() };
        let is_open = g(0); let is_hash_checking = g(1); let get_state = g(3); let name = gs(4); let size = g(5); let completed_chunks = g(6); let size_chunks = g(7);
        let uploaded = g(9); let ratio = g(10); let up = g(11); let down = g(12); let label = percent_encoding::percent_decode_str(&gs(14)).decode_utf8_lossy().to_string(); let base_path = gs(25); let created = g(26); let is_active = g(28); let msg = gs(29); let get_hashing = g(23);
        let progress = if size_chunks > 0 { (if is_hash_checking == 0 { completed_chunks } else { g(24) }) as f64 / size_chunks as f64 } else { 0.0 };
        let completed = progress >= 1.0;
        let state = if is_open != 0 { if get_state == 0 || is_active == 0 { "pausedDL" } else if completed { "uploading" } else { "downloading" } } else if get_hashing != 0 { "queuedDL" } else if is_hash_checking != 0 { "checkingDL" } else if !msg.is_empty() && msg != "Tracker: [Tried all trackers.]" { "error" } else { "unknown" };
        let (lb, kind) = status_kind(state);
        let save_path = if base_path.ends_with(&format!("/{}", name)) { base_path.trim_end_matches(&format!("/{}", name)).to_string() } else { base_path };
        out.push(DownloadTask { hash: hash.to_lowercase(), name, state: state.into(), state_label: lb.into(), state_kind: kind.into(), size, progress, dlspeed: down, upspeed: up, eta: 0, category: label.clone(), tags: label, save_path, added_on: created, amount_left: size - g(8), ratio: ratio as f64 / 1000.0, uploaded });
    }
    Ok(out)
}

// ═══════════════════════ 统一接口 ═══════════════════════

pub fn test_connection(prefs: &Prefs, cfg: &DownloaderConfig) -> Result<String, String> {
    match cfg.kind {
        DownloaderType::Qbittorrent => { let q = Qb::login(prefs, cfg)?; let r = q.get("/api/v2/app/version")?; let st = r.status(); let t = r.text().unwrap_or_default(); if st.is_success() { Ok(t.trim().trim_start_matches('v').to_string()) } else { Err(format!("HTTP {}", st.as_u16())) } }
        DownloaderType::Transmission => { let mut tr = Tr::new(prefs, cfg)?; let a = tr.rpc("session-get", json!({}))?; Ok(a.get("version").and_then(|x| x.as_str()).unwrap_or("Transmission").to_string()) }
        DownloaderType::Rutorrent => { let tasks = rt_tasks(prefs, cfg)?; Ok(format!("ruTorrent（{} 个任务）", tasks.len())) }
    }
}

pub struct Snapshot { pub tasks: Vec<DownloadTask>, pub server: ServerState }

pub fn snapshot(prefs: &Prefs, cfg: &DownloaderConfig) -> Result<Snapshot, String> {
    let mut server = ServerState { version: cfg.config.version.clone(), ..Default::default() };
    let tasks = match cfg.kind {
        DownloaderType::Qbittorrent => {
            let q = Qb::login(prefs, cfg)?;
            if let Ok(r) = q.get("/api/v2/app/version") { server.version = r.text().unwrap_or_default().trim().to_string(); }
            if let Ok(r) = q.get("/api/v2/transfer/info") { if let Ok(v) = r.json::<Value>() { server.up_speed = v.get("upSpeed").and_then(|x| x.as_i64()).unwrap_or(0); server.dl_speed = v.get("dlSpeed").and_then(|x| x.as_i64()).unwrap_or(0); } }
            if let Ok(r) = q.get("/api/v2/sync/maindata") { if let Ok(v) = r.json::<Value>() { server.free_space = v.pointer("/server_state/freeSpaceOnDisk").and_then(|x| x.as_i64()).unwrap_or(0); } }
            qb_tasks(&q)?
        }
        DownloaderType::Transmission => {
            let mut tr = Tr::new(prefs, cfg)?;
            if let Ok(a) = tr.rpc("session-get", json!({})) { server.free_space = a.get("download-dir-free-space").and_then(|x| x.as_i64()).unwrap_or(0); server.version = a.get("version").and_then(|x| x.as_str()).unwrap_or("").to_string(); }
            if let Ok(a) = tr.rpc("session-stats", json!({})) { server.dl_speed = a.get("downloadSpeed").and_then(|x| x.as_i64()).unwrap_or(0); server.up_speed = a.get("uploadSpeed").and_then(|x| x.as_i64()).unwrap_or(0); }
            tr_tasks(&mut tr)?
        }
        DownloaderType::Rutorrent => {
            let c = rt_client(prefs, cfg)?;
            if let Ok(r) = rt_req(c.get(format!("{}/plugins/diskspace/action.php", norm_base(cfg))), cfg).send() { if let Ok(v) = r.json::<Value>() { server.free_space = v.get("free").and_then(|x| x.as_i64()).unwrap_or(0); } }
            rt_tasks(prefs, cfg)?
        }
    };
    Ok(Snapshot { tasks, server })
}

fn multipart_body(boundary: &str, fields: &[(&str, &str)], file: Option<(&str, &str, &[u8])>) -> Vec<u8> {
    let mut b: Vec<u8> = Vec::new();
    for (k, v) in fields {
        b.extend_from_slice(format!("--{}\r\nContent-Disposition: form-data; name=\"{}\"\r\n\r\n{}\r\n", boundary, k, v).as_bytes());
    }
    if let Some((name, fname, data)) = file {
        b.extend_from_slice(format!("--{}\r\nContent-Disposition: form-data; name=\"{}\"; filename=\"{}\"\r\nContent-Type: application/x-bittorrent\r\n\r\n", boundary, name, fname).as_bytes());
        b.extend_from_slice(data); b.extend_from_slice(b"\r\n");
    }
    b.extend_from_slice(format!("--{}--\r\n", boundary).as_bytes());
    b
}

pub fn add_torrent(prefs: &Prefs, cfg: &DownloaderConfig, params: &AddTaskParams, torrent_bytes: Option<&[u8]>) -> Result<String, String> {
    let url = params.url.trim_start_matches("##").to_string();
    if url.is_empty() && torrent_bytes.is_none() { return Err("下载链接为空".into()); }
    match cfg.kind {
        DownloaderType::Qbittorrent => {
            let q = Qb::login(prefs, cfg)?;
            let boundary = format!("----ptmate{}", rand::random::<u64>());
            let mut fields: Vec<(&str, &str)> = vec![("autoTMM", "false"), ("stopCondition", "None")];
            let cat = params.category.clone().unwrap_or_default(); let tags = params.tags.join(","); let sp = params.save_path.clone().unwrap_or_default();
            let started = if params.start_paused { "true" } else { "false" };
            if !cat.is_empty() { fields.push(("category", &cat)); }
            if !tags.is_empty() { fields.push(("tags", &tags)); }
            if !sp.is_empty() { fields.push(("savepath", &sp)); }
            let mut body_fields: Vec<(&str, &str)> = fields.clone();
            let mut file: Option<(&str, &str, &[u8])> = None;
            if let Some(bytes) = torrent_bytes { file = Some(("torrents", "download.torrent", bytes)); }
            if !url.is_empty() { body_fields.push(("urls", &url)); }
            if file.is_none() { body_fields.push(("stopped", started)); body_fields.push(("startPaused", started)); } else { body_fields.push(("stopped", started)); body_fields.push(("paused", started)); }
            let body = multipart_body(&boundary, &body_fields, file);
            let mut rb = q.client.post(format!("{}/api/v2/torrents/add", norm_base(cfg))).header("Referer", format!("{}/", norm_base(cfg))).header("Content-Type", format!("multipart/form-data; boundary={}", boundary)).body(body);
            if !q.cookie.is_empty() { rb = rb.header("Cookie", &q.cookie); }
            let r = rb.send().map_err(|e| format!("添加任务失败: {e}"))?;
            let st = r.status(); let t = r.text().unwrap_or_default();
            if !st.is_success() || t.trim().eq_ignore_ascii_case("Fails.") { return Err(format!("qBittorrent 拒绝添加任务: {} {}", st.as_u16(), t.trim())); }
            Ok("已添加到 qBittorrent".into())
        }
        DownloaderType::Transmission => {
            let mut tr = Tr::new(prefs, cfg)?;
            let mut args = json!({"paused": params.start_paused});
            if url.starts_with("magnet:") && torrent_bytes.is_none() { args["filename"] = json!(url); }
            else {
                let bytes = match torrent_bytes { Some(b) => b.to_vec(), None => http_get(prefs, &url, cfg.config.allow_self_signed_cert)? };
                args["metainfo"] = json!(base64::engine::general_purpose::STANDARD.encode(bytes));
            }
            if let Some(sp) = params.save_path.as_ref().filter(|s| !s.trim().is_empty()) { args["download-dir"] = json!(sp.trim()); }
            let mut labels: Vec<String> = Vec::new(); if let Some(c) = params.category.as_ref().filter(|s| !s.is_empty()) { labels.push(c.clone()); } labels.extend(params.tags.iter().filter(|t| !t.is_empty()).cloned());
            if !labels.is_empty() { args["labels"] = json!(labels); }
            tr.rpc("torrent-add", args)?;
            Ok("已添加到 Transmission".into())
        }
        DownloaderType::Rutorrent => {
            let c = rt_client(prefs, cfg)?;
            let mut cmds: Vec<String> = vec![format!("d.custom.set=addtime,{}", chrono::Local::now().timestamp())];
            if let Some(sp) = params.save_path.as_ref().filter(|s| !s.trim().is_empty()) { cmds.push(format!("d.directory.set={}", sp.trim())); }
            if let Some(cat) = params.category.as_ref().filter(|s| !s.is_empty()) { cmds.push(format!("d.custom1.set={}", percent_encoding::utf8_percent_encode(cat, percent_encoding::NON_ALPHANUMERIC))); }
            let mut params_xml = String::new();
            let mut push_val = |v: &str| { params_xml.push_str(&format!("<param><value><string>{}</string></value></param>", xml_escape(v))); };
            if torrent_bytes.is_none() && url.starts_with("magnet:") {
                push_val(""); push_val(&url); for cmd in &cmds { push_val(cmd); }
                let method = if params.start_paused { "load.normal" } else { "load.start" };
                let xml = format!("<?xml version=\"1.0\"?><methodCall><methodName>{}</methodName><params>{}</params></methodCall>", method, params_xml);
                let r = rt_req(c.post(format!("{}/plugins/httprpc/action.php", norm_base(cfg))).header("Content-Type", "application/xml"), cfg).body(xml).send().map_err(|e| format!("ruTorrent 添加失败: {e}"))?;
                if !r.status().is_success() { return Err(format!("ruTorrent 添加失败: HTTP {}", r.status().as_u16())); }
                Ok("已添加到 ruTorrent".into())
            } else {
                let bytes = match torrent_bytes { Some(b) => b.to_vec(), None => http_get(prefs, &url, cfg.config.allow_self_signed_cert)? };
                let b64 = base64::engine::general_purpose::STANDARD.encode(bytes);
                push_val(""); push_val(&b64); for cmd in &cmds { push_val(cmd); }
                let method = if params.start_paused { "load.raw" } else { "load.raw_start" };
                let xml = format!("<?xml version=\"1.0\"?><methodCall><methodName>{}</methodName><params>{}</params></methodCall>", method, params_xml);
                let r = rt_req(c.post(format!("{}/plugins/httprpc/action.php", norm_base(cfg))).header("Content-Type", "application/xml"), cfg).body(xml).send().map_err(|e| format!("ruTorrent 添加失败: {e}"))?;
                let st = r.status(); let t = r.text().unwrap_or_default();
                if !st.is_success() || t.contains("fault") { return Err(format!("ruTorrent 添加失败: {}", t.chars().take(120).collect::<String>())); }
                Ok("已添加到 ruTorrent".into())
            }
        }
    }
}
fn xml_escape(s: &str) -> String { s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;") }

pub fn http_get(prefs: &Prefs, url: &str, allow_self_signed: bool) -> Result<Vec<u8>, String> {
    let c = client_for(prefs, allow_self_signed)?;
    let r = c.get(url).header("User-Agent", crate::pt::adapters::UA).send().map_err(|e| format!("下载种子文件失败: {e}"))?;
    let st = r.status();
    let bytes = r.bytes().map_err(|e| format!("读取种子文件失败: {e}"))?;
    if !st.is_success() { return Err(format!("下载种子文件失败: HTTP {}（链接可能已过期或需要重新生成）", st.as_u16())); }
    if bytes.len() < 20 || (!bytes.starts_with(b"d") && !bytes.starts_with(b"d8:announce") && bytes.windows(5).all(|w| w != b"4:info")) {
        let snip = String::from_utf8_lossy(&bytes[..bytes.len().min(120)]).replace('\n', " ");
        if bytes.len() < 4096 && (snip.to_lowercase().contains("<html") || snip.contains("登录") || snip.to_lowercase().contains("login")) { return Err("下载种子失败：站点返回了登录页，请检查 Cookie / PassKey 是否有效".into()); }
        if bytes.len() < 4096 && snip.trim_start().starts_with('{') { return Err(format!("下载种子失败：站点返回了 API 数据而非种子文件（{}）", snip.chars().take(80).collect::<String>())); }
    }
    Ok(bytes.to_vec())
}

pub fn task_action(prefs: &Prefs, cfg: &DownloaderConfig, hashes: &[String], action: &str, delete_files: bool) -> Result<(), String> {
    if hashes.is_empty() { return Ok(()); }
    match cfg.kind {
        DownloaderType::Qbittorrent => {
            let q = Qb::login(prefs, cfg)?;
            let joined = hashes.join("|");
            let r = match action {
                "pause" => { let v = q.get("/api/v2/app/version").ok().and_then(|x| x.text().ok()).unwrap_or_default(); let v = v.trim().trim_start_matches('v').to_string(); let major: u32 = v.split('.').next().and_then(|x| x.parse().ok()).unwrap_or(4); if major >= 5 { q.post("/api/v2/torrents/stop", &[("hashes", &joined)])? } else { q.post("/api/v2/torrents/pause", &[("hashes", &joined)])? } }
                "resume" => { let v = q.get("/api/v2/app/version").ok().and_then(|x| x.text().ok()).unwrap_or_default(); let v = v.trim().trim_start_matches('v').to_string(); let major: u32 = v.split('.').next().and_then(|x| x.parse().ok()).unwrap_or(4); if major >= 5 { q.post("/api/v2/torrents/start", &[("hashes", &joined)])? } else { q.post("/api/v2/torrents/resume", &[("hashes", &joined)])? } }
                _ => q.post("/api/v2/torrents/delete", &[("hashes", &joined), ("deleteFiles", if delete_files { "true" } else { "false" })])?,
            };
            if !r.status().is_success() { return Err(format!("任务操作失败: HTTP {}", r.status().as_u16())); }
            Ok(())
        }
        DownloaderType::Transmission => {
            let mut tr = Tr::new(prefs, cfg)?;
            let ids = tr_hashes_to_ids(&mut tr, hashes)?;
            if ids.is_empty() { return Ok(()); }
            match action { "pause" => { tr.rpc("torrent-stop", json!({"ids": ids}))?; } "resume" => { tr.rpc("torrent-start", json!({"ids": ids}))?; } _ => { tr.rpc("torrent-remove", json!({"ids": ids, "delete-local-data": delete_files}))?; } }
            Ok(())
        }
        DownloaderType::Rutorrent => {
            let c = rt_client(prefs, cfg)?;
            for h in hashes {
                let hu = h.to_uppercase();
                let r = match action {
                    "pause" => rt_req(c.post(format!("{}/plugins/httprpc/action.php", norm_base(cfg))), cfg).form(&[("mode", "pause"), ("hash", hu.as_str())]),
                    "resume" => rt_req(c.post(format!("{}/plugins/httprpc/action.php", norm_base(cfg))), cfg).form(&[("mode", "start"), ("hash", hu.as_str())]),
                    _ => rt_req(c.post(format!("{}/plugins/httprpc/action.php", norm_base(cfg))), cfg).form(&[("mode", if delete_files { "d.erase" } else { "remove" }), ("hash", hu.as_str())]),
                }.send().map_err(|e| format!("任务操作失败: {e}"))?;
                if !r.status().is_success() { return Err(format!("ruTorrent 操作失败: HTTP {}", r.status().as_u16())); }
            }
            Ok(())
        }
    }
}

pub fn categories_and_tags(prefs: &Prefs, cfg: &DownloaderConfig) -> (Vec<String>, Vec<String>) {
    match cfg.kind {
        DownloaderType::Qbittorrent => {
            let mut cats = Vec::new(); let mut tags = Vec::new();
            if let Ok(q) = Qb::login(prefs, cfg) {
                if let Ok(r) = q.get("/api/v2/torrents/categories") { if let Ok(v) = r.json::<Value>() { if let Some(o) = v.as_object() { for k in o.keys() { cats.push(k.clone()); } } } }
                if let Ok(r) = q.get("/api/v2/torrents/tags") { if let Ok(v) = r.json::<Value>() { if let Some(a) = v.as_array() { for t in a { if let Some(s) = t.as_str() { tags.push(s.to_string()); } } } } }
            }
            cats.sort(); tags.sort(); (cats, tags)
        }
        DownloaderType::Transmission => {
            let mut paths = Vec::new(); let mut labels = Vec::new();
            if let Ok(mut tr) = Tr::new(prefs, cfg) { if let Ok(tasks) = tr_tasks(&mut tr) { for t in tasks { if !t.save_path.is_empty() && !paths.contains(&t.save_path) { paths.push(t.save_path); } if !t.category.is_empty() && !labels.contains(&t.category) { labels.push(t.category); } } } }
            paths.sort(); labels.sort(); (paths, labels)
        }
        DownloaderType::Rutorrent => {
            let mut labels = Vec::new();
            if let Ok(tasks) = rt_tasks(prefs, cfg) { for t in tasks { if !t.category.is_empty() && !labels.contains(&t.category) { labels.push(t.category.clone()); } } }
            labels.sort(); (vec![], labels)
        }
    }
}

/// 聚合任务视图按 hash 去重计数
pub fn summarize(tasks: &[DownloadTask]) -> HashMap<String, usize> {
    let mut m = HashMap::new(); for k in ["downloading", "paused", "seeding"] { m.insert(k.to_string(), tasks.iter().filter(|t| t.state_kind == k).count()); } m
}
pub fn speed_text(bps: i64) -> String { if bps <= 0 { "0 B/s".into() } else { format!("{}/s", fmt_bytes(bps)) } }