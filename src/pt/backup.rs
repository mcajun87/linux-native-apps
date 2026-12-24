//! 数据备份与恢复 + WebDAV：对应上游 lib/services/backup_service.dart（备份版本 1.4.0）与 webdav_service.dart
use crate::pt::adapters::client_for;
use crate::pt::model::*;
use serde_json::{json, Value};
use std::collections::HashMap;

pub const BACKUP_VERSION: &str = "1.4.0";
pub const APP_VERSION: &str = "3.0.0";

fn site_to_upstream(s: &SiteConfig) -> Value {
    json!({
        "id": s.id, "name": s.name, "baseUrl": s.base_url, "apiKey": s.api_key, "passKey": s.pass_key, "authKey": s.auth_key,
        "cookie": s.cookie, "userId": s.user_id, "siteType": s.site_type.as_str(), "isActive": s.is_active,
        "searchCategories": s.search_categories.iter().map(|c| json!({"id": c.id, "displayName": c.display_name, "parameters": c.parameters})).collect::<Vec<_>>(),
        "templateId": s.template_id, "siteColor": s.site_color, "operationIntervalMs": s.operation_interval_ms,
        "features": {"userProfile": s.features.support_member_profile, "torrentSearch": s.features.torrent_search, "torrentDetail": s.features.torrent_detail, "download": s.features.download, "favorites": s.features.favorites, "categorySearch": s.features.category_search, "advancedSearch": s.features.advanced_search, "nativeDetail": s.features.native_detail, "downloadHistory": s.features.download_history},
        "logo": s.icon
    })
}
fn site_from_upstream(v: &Value) -> Option<SiteConfig> {
    let id = v.get("id").and_then(|x| x.as_str()).unwrap_or("").to_string();
    if id.is_empty() { return None; }
    let gs = |k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
    let f = v.get("features").cloned().unwrap_or(Value::Null);
    let fb = |k: &str, d: bool| f.get(k).and_then(|x| x.as_bool()).unwrap_or(d);
    let cats = v.get("searchCategories").and_then(|x| x.as_array()).map(|a| a.iter().filter_map(|c| {
        let id = c.get("id").map(|x| x.as_str().map(|s| s.to_string()).unwrap_or_else(|| x.to_string())).unwrap_or_default();
        if id.is_empty() { return None; }
        Some(SearchCategoryConfig { id, display_name: c.get("displayName").and_then(|x| x.as_str()).unwrap_or("").to_string(), parameters: c.get("parameters").map(|x| if let Some(s) = x.as_str() { s.to_string() } else { x.to_string() }).unwrap_or_default() })
    }).collect()).unwrap_or_default();
    Some(SiteConfig {
        id, name: gs("name"), base_url: gs("baseUrl"), api_key: gs("apiKey"), pass_key: gs("passKey"), auth_key: gs("authKey"), cookie: gs("cookie"), user_id: gs("userId"),
        site_type: SiteType::from_str(&gs("siteType")), is_active: v.get("isActive").and_then(|x| x.as_bool()).unwrap_or(true), search_categories: cats,
        features: FeatureFlags { support_member_profile: fb("userProfile", true), torrent_search: fb("torrentSearch", true), torrent_detail: fb("torrentDetail", true), download: fb("download", true), favorites: fb("favorites", false), category_search: fb("categorySearch", true), advanced_search: fb("advancedSearch", false), native_detail: fb("nativeDetail", true), download_history: fb("downloadHistory", false) },
        template_id: gs("templateId"), site_color: gs("siteColor"), operation_interval_ms: v.get("operationIntervalMs").and_then(|x| x.as_u64()).unwrap_or(500),
        info_finder: None, request: None, discount_mapping: HashMap::new(), tag_mapping: HashMap::new(), icon: gs("logo"), username: gs("username"),
    })
}

pub fn export_json(state: &AppState) -> String {
    let now = chrono::Local::now().to_rfc3339();
    let dl_pw: HashMap<String, String> = state.downloaders.iter().map(|d| (d.id.clone(), d.secret())).collect();
    let wd_pw: HashMap<String, String> = state.webdav_configs.iter().map(|w| (w.id.clone(), w.password.clone())).collect();
    let data = json!({
        "siteConfigs": state.sites.iter().map(site_to_upstream).collect::<Vec<_>>(),
        "activeSiteId": state.active_site_id,
        "downloaderConfigs": state.downloaders.iter().map(|d| json!({"id": d.id, "name": d.name, "type": d.kind.as_str(), "config": {"host": d.config.host, "port": d.port(), "username": d.config.username, "useLocalRelay": d.config.use_local_relay, "allowSelfSignedCert": d.config.allow_self_signed_cert, "version": d.config.version, "urlBase": d.config.url_base}})).collect::<Vec<_>>(),
        "defaultDownloaderId": state.prefs.default_downloader_id,
        "downloaderPasswords": dl_pw,
        "userPreferences": {
            "followSystemDark": state.prefs.follow_system_dark, "themeMode": state.prefs.theme_mode, "autoLoadImages": state.prefs.auto_load_images,
            "torrentSwipeMode": "none", "defaultDownloadSettings": {"category": state.prefs.default_category, "tags": state.prefs.default_tags, "autoAddSiteTag": state.prefs.auto_add_site_tag, "savePath": state.prefs.default_save_path},
            "proxy": {"enabled": state.prefs.proxy_enabled, "host": state.prefs.proxy_host, "port": state.prefs.proxy_port, "username": state.prefs.proxy_username, "password": state.prefs.proxy_password, "bypassLan": state.prefs.proxy_bypass_lan, "bypassRules": state.prefs.proxy_bypass_rules},
            "defaultStartPaused": state.prefs.default_start_paused, "connectTimeoutSecs": state.prefs.connect_timeout_secs, "receiveTimeoutSecs": state.prefs.receive_timeout_secs
        },
        "downloaderCategoriesCache": {}, "downloaderTagsCache": {},
        "aggregateSearchSettings": {"searchConfigs": state.aggregate.search_configs.iter().map(|c| json!({"id": c.id, "name": c.name, "type": c.kind, "enabledSites": c.enabled_sites.iter().map(|s| json!({"id": s.id, "additionalParams": s.additional_params})).collect::<Vec<_>>(), "isActive": c.is_active})).collect::<Vec<_>>(), "searchThreads": state.aggregate.search_threads},
        "cookieCloudConfig": {"url": state.cookie_cloud.url, "uuid": state.cookie_cloud.uuid, "password": state.cookie_cloud.password, "autoSync": state.cookie_cloud.auto_sync, "syncIntervalMinutes": state.cookie_cloud.sync_interval_minutes, "lastSyncAt": state.cookie_cloud.last_sync_at, "lastSyncSummary": state.cookie_cloud.last_sync_summary},
        "deviceId": state.device_id,
        "webdavConfig": state.webdav_configs.first().map(|w| json!({"id": w.id, "name": w.name, "serverUrl": w.server_url, "username": w.username, "remotePath": w.remote_path, "maxBackups": w.max_backups, "isDefault": w.is_default})),
        "webdavConfigHistory": [],
        "webdavPasswords": wd_pw,
        "native": state
    });
    serde_json::to_string_pretty(&json!({"version": BACKUP_VERSION, "timestamp": now, "appVersion": APP_VERSION, "data": data})).unwrap_or_default()
}

pub fn import_json(text: &str) -> Result<AppState, String> {
    let root: Value = serde_json::from_str(text).map_err(|e| format!("备份文件不是有效 JSON: {e}"))?;
    let version = root.get("version").and_then(|x| x.as_str()).unwrap_or("");
    if !version.is_empty() && !["1.0.0", "1.1.0", "1.2.0", "1.3.0", "1.4.0"].contains(&version) { return Err(format!("不支持的备份版本: {}", version)); }
    let data = root.get("data").ok_or("备份文件缺少 data 字段")?;
    if let Some(n) = data.get("native") { if let Ok(st) = serde_json::from_value::<AppState>(n.clone()) { return Ok(st); } }
    // 兼容上游 pt_mate 导出的备份
    let mut st = AppState::default();
    if let Some(arr) = data.get("siteConfigs").and_then(|x| x.as_array()) { for s in arr { if let Some(c) = site_from_upstream(s) { st.sites.push(c); } } }
    st.active_site_id = data.get("activeSiteId").and_then(|x| x.as_str()).unwrap_or("").to_string();
    let dlpw: HashMap<String, String> = data.get("downloaderPasswords").and_then(|x| x.as_object()).map(|o| o.iter().map(|(k, v)| (k.clone(), v.as_str().unwrap_or("").to_string())).collect()).unwrap_or_default();
    if let Some(arr) = data.get("downloaderConfigs").and_then(|x| x.as_array()) {
        for d in arr {
            let id = d.get("id").and_then(|x| x.as_str()).unwrap_or("").to_string(); if id.is_empty() { continue; }
            let c = d.get("config").cloned().unwrap_or(Value::Null);
            let kind = DownloaderType::from_str(d.get("type").and_then(|x| x.as_str()).unwrap_or("qbittorrent"));
            st.downloaders.push(DownloaderConfig { id: id.clone(), name: d.get("name").and_then(|x| x.as_str()).unwrap_or("下载器").to_string(), kind,
                config: DownloaderDetails { host: c.get("host").and_then(|x| x.as_str()).unwrap_or("127.0.0.1").to_string(), port: c.get("port").and_then(|x| x.as_u64()).unwrap_or(8080) as u16,
                    username: c.get("username").and_then(|x| x.as_str()).unwrap_or("").to_string(), password: String::new(), use_local_relay: c.get("useLocalRelay").and_then(|x| x.as_bool()).unwrap_or(false),
                    allow_self_signed_cert: c.get("allowSelfSignedCert").and_then(|x| x.as_bool()).unwrap_or(false), version: c.get("version").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                    url_base: c.get("urlBase").and_then(|x| x.as_str()).unwrap_or("").to_string() },
                password: dlpw.get(&id).cloned().unwrap_or_default() });
        }
    }
    if let Some(up) = data.get("userPreferences") {
        let gs = |k: &str| up.get(k).and_then(|x| x.as_str()).map(|s| s.to_string());
        if let Some(v) = up.get("followSystemDark").and_then(|x| x.as_bool()) { st.prefs.follow_system_dark = v; }
        if let Some(v) = gs("themeMode") { st.prefs.theme_mode = v; }
        if let Some(v) = up.get("autoLoadImages").and_then(|x| x.as_bool()) { st.prefs.auto_load_images = v; }
        if let Some(d) = up.get("defaultDownloadSettings") {
            st.prefs.default_category = d.get("category").and_then(|x| x.as_str()).unwrap_or("").to_string();
            st.prefs.default_tags = d.get("tags").and_then(|x| x.as_str()).unwrap_or("").to_string();
            st.prefs.auto_add_site_tag = d.get("autoAddSiteTag").and_then(|x| x.as_bool()).unwrap_or(false);
            st.prefs.default_save_path = d.get("savePath").and_then(|x| x.as_str()).unwrap_or("").to_string();
        }
        if let Some(px) = up.get("proxy") {
            st.prefs.proxy_enabled = px.get("enabled").and_then(|x| x.as_bool()).unwrap_or(false);
            st.prefs.proxy_host = px.get("host").and_then(|x| x.as_str()).unwrap_or("").to_string();
            st.prefs.proxy_port = px.get("port").and_then(|x| x.as_u64()).unwrap_or(8080) as u16;
            st.prefs.proxy_username = px.get("username").and_then(|x| x.as_str()).unwrap_or("").to_string();
            st.prefs.proxy_password = px.get("password").and_then(|x| x.as_str()).unwrap_or("").to_string();
            st.prefs.proxy_bypass_lan = px.get("bypassLan").and_then(|x| x.as_bool()).unwrap_or(true);
            st.prefs.proxy_bypass_rules = px.get("bypassRules").and_then(|x| x.as_str()).unwrap_or("").to_string();
        }
        if let Some(v) = up.get("defaultStartPaused").and_then(|x| x.as_bool()) { st.prefs.default_start_paused = v; }
    }
    st.prefs.default_downloader_id = data.get("defaultDownloaderId").and_then(|x| x.as_str()).unwrap_or("").to_string();
    if let Some(ag) = data.get("aggregateSearchSettings") {
        let mut cfgs = Vec::new();
        for c in ag.get("searchConfigs").and_then(|x| x.as_array()).cloned().unwrap_or_default() {
            cfgs.push(AggregateSearchConfig { id: c.get("id").and_then(|x| x.as_str()).unwrap_or("").to_string(), name: c.get("name").and_then(|x| x.as_str()).unwrap_or("").to_string(), kind: c.get("type").and_then(|x| x.as_str()).unwrap_or("all").to_string(),
                enabled_sites: c.get("enabledSites").and_then(|x| x.as_array()).map(|a| a.iter().map(|s| AggregateSiteRef { id: s.get("id").and_then(|x| x.as_str()).unwrap_or("").to_string(), additional_params: s.get("additionalParams").and_then(|x| x.as_object()).map(|o| o.iter().map(|(k, v)| (k.clone(), v.as_str().unwrap_or("").to_string())).collect()).unwrap_or_default() }).collect()).unwrap_or_default(),
                is_active: c.get("isActive").and_then(|x| x.as_bool()).unwrap_or(true) });
        }
        if !cfgs.is_empty() { st.aggregate.search_configs = cfgs; }
        st.aggregate.search_threads = ag.get("searchThreads").and_then(|x| x.as_u64()).unwrap_or(3).max(1) as u32;
    }
    if let Some(cc) = data.get("cookieCloudConfig") {
        st.cookie_cloud = CookieCloudConfig { url: cc.get("url").and_then(|x| x.as_str()).unwrap_or("").to_string(), uuid: cc.get("uuid").and_then(|x| x.as_str()).unwrap_or("").to_string(), password: cc.get("password").and_then(|x| x.as_str()).unwrap_or("").to_string(), auto_sync: cc.get("autoSync").and_then(|x| x.as_bool()).unwrap_or(false), sync_interval_minutes: cc.get("syncIntervalMinutes").and_then(|x| x.as_u64()).unwrap_or(60) as u32, last_sync_at: cc.get("lastSyncAt").and_then(|x| x.as_str()).unwrap_or("").to_string(), last_sync_summary: cc.get("lastSyncSummary").and_then(|x| x.as_str()).unwrap_or("").to_string() };
    }
    let wdpw: HashMap<String, String> = data.get("webdavPasswords").and_then(|x| x.as_object()).map(|o| o.iter().map(|(k, v)| (k.clone(), v.as_str().unwrap_or("").to_string())).collect()).unwrap_or_default();
    if let Some(w) = data.get("webdavConfig").filter(|x| x.is_object()) {
        let id = w.get("id").and_then(|x| x.as_str()).unwrap_or("default").to_string();
        st.webdav_configs.push(WebdavConfig { password: wdpw.get(&id).cloned().unwrap_or_default(), id, name: w.get("name").and_then(|x| x.as_str()).unwrap_or("WebDAV").to_string(), server_url: w.get("serverUrl").and_then(|x| x.as_str()).unwrap_or("").to_string(), username: w.get("username").and_then(|x| x.as_str()).unwrap_or("").to_string(), remote_path: w.get("remotePath").and_then(|x| x.as_str()).unwrap_or("/pt_mate_backup").to_string(), max_backups: w.get("maxBackups").and_then(|x| x.as_u64()).unwrap_or(5) as u32, is_default: true, last_sync: String::new() });
    }
    if st.sites.is_empty() && st.downloaders.is_empty() && data.get("siteConfigs").and_then(|x| x.as_array()).map(|a| a.is_empty()).unwrap_or(true) { return Err("备份文件中没有可恢复的站点或下载器配置".into()); }
    if st.active_site_id.is_empty() { st.active_site_id = st.sites.first().map(|s| s.id.clone()).unwrap_or_default(); }
    Ok(st)
}

// ═══════════════════════ WebDAV ═══════════════════════
fn wd_base(cfg: &WebdavConfig) -> Result<String, String> {
    let u = cfg.server_url.trim().trim_end_matches('/');
    if u.is_empty() { return Err("WebDAV 服务器地址为空".into()); }
    Ok(if u.ends_with("/remote.php/dav/files") || u.contains("/remote.php/dav") { u.to_string() } else { u.to_string() })
}
fn wd_client(prefs: &Prefs, cfg: &WebdavConfig) -> Result<reqwest::blocking::Client, String> {
    let c = client_for(prefs, false)?;
    Ok(c)
}
fn auth(rb: reqwest::blocking::RequestBuilder, cfg: &WebdavConfig) -> reqwest::blocking::RequestBuilder { if !cfg.username.is_empty() || !cfg.password.is_empty() { rb.basic_auth(&cfg.username, Some(&cfg.password)) } else { rb } }
fn norm_remote(cfg: &WebdavConfig) -> String {
    let p = cfg.remote_path.trim();
    let p = if p.is_empty() { "/pt_mate_backup" } else { p };
    if p.starts_with('/') { p.trim_end_matches('/').to_string() } else { format!("/{}", p.trim_end_matches('/')) }
}
fn enc_path(p: &str) -> String { p.split('/').map(|seg| percent_encoding::utf8_percent_encode(seg, percent_encoding::NON_ALPHANUMERIC).to_string()).collect::<Vec<_>>().join("/") }

fn handle_status(r: reqwest::blocking::Response) -> Result<reqwest::blocking::Response, String> {
    let st = r.status();
    if st.is_success() || st.as_u16() == 207 { return Ok(r); }
    let msg = match st.as_u16() { 401 => "用户名或密码错误", 403 => "WebDAV 访问被拒绝，请检查账号权限", 404 => "服务器地址或远程路径不存在", 405 => "WebDAV 操作不被允许", 409 => "远程目录不存在", 423 => "资源被锁定", 507 => "WebDAV 空间不足", _ => "WebDAV 请求失败" };
    if st.as_u16() == 401 && !r.url().host_str().unwrap_or("").is_empty() { /* fallthrough */ }
    Err(format!("{}（HTTP {}）", msg, st.as_u16()))
}

fn put_bytes(c: &reqwest::blocking::Client, cfg: &WebdavConfig, url: &str, body: Vec<u8>, content_type: &str) -> Result<reqwest::blocking::Response, String> {
    auth(c.put(url).header("Content-Type", content_type).body(body), cfg).send().map_err(|e| format!("WebDAV 请求失败: {e}"))
}

/// 逐级 MKCOL 确保远端目录存在
fn ensure_dirs(c: &reqwest::blocking::Client, cfg: &WebdavConfig, remote: &str) -> Result<(), String> {
    let base = wd_base(cfg)?;
    let mut acc = String::new();
    for seg in remote.trim_matches('/').split('/') { if seg.is_empty() { continue; } acc.push('/'); acc.push_str(seg);
        let url = format!("{}{}", base, enc_path(&acc));
        let r = auth(c.request(reqwest::Method::from_bytes(b"MKCOL").unwrap(), &url), cfg).send().map_err(|e| format!("WebDAV 目录检查失败: {e}"))?;
        let code = r.status().as_u16();
        if code == 401 || code == 403 { return handle_status(r).map(|_| ()).map_err(|e| e); }
        // 201 创建成功 / 405 已存在 / 301,302 已存在 / 509 空间不足
        if code == 507 { return Err("WebDAV 空间不足".into()); }
    }
    Ok(())
}

pub fn test_connection(prefs: &Prefs, cfg: &WebdavConfig) -> Result<(), String> {
    let c = wd_client(prefs, cfg)?; let base = wd_base(cfg)?;
    let url = format!("{}{}", base, enc_path(&norm_remote(cfg)));
    let r = auth(c.request(reqwest::Method::from_bytes(b"PROPFIND").unwrap(), &url).header("Depth", "0"), cfg).send().map_err(|e| format!("WebDAV 连接失败: {e}"))?;
    let st = r.status();
    if st.is_success() || st.as_u16() == 207 { Ok(()) } else if st.as_u16() == 404 { Ok(()) /* 目录尚未创建，上传时会自动创建 */ } else { handle_status(r).map(|_| ()) }
}

pub fn upload_backup(prefs: &Prefs, cfg: &WebdavConfig, json_text: &str, filename: Option<&str>) -> Result<String, String> {
    let c = wd_client(prefs, cfg)?; let base = wd_base(cfg)?; let remote = norm_remote(cfg);
    ensure_dirs(&c, cfg, &remote)?;
    let name = filename.map(|s| s.to_string()).unwrap_or_else(|| format!("pt_mate_backup_{}.json", now_ms()));
    let url = format!("{}{}/{}", base, enc_path(&remote), percent_encoding::utf8_percent_encode(&name, percent_encoding::NON_ALPHANUMERIC));
    let r = put_bytes(&c, cfg, &url, json_text.as_bytes().to_vec(), "application/json; charset=utf-8")?;
    if !r.status().is_success() { handle_status(r)?; }
    Ok(name)
}

pub fn list_backups(prefs: &Prefs, cfg: &WebdavConfig) -> Result<Vec<(String, String)>, String> {
    let c = wd_client(prefs, cfg)?; let base = wd_base(cfg)?; let remote = norm_remote(cfg);
    let url = format!("{}{}/", base, enc_path(&remote));
    let r = auth(c.request(reqwest::Method::from_bytes(b"PROPFIND").unwrap(), &url).header("Depth", "1").header("Content-Type", "application/xml"), cfg)
        .body(r#"<?xml version="1.0" encoding="utf-8"?><d:propfind xmlns:d="DAV:"><d:prop><d:getlastmodified/><d:getcontentlength/></d:prop></d:propfind>"#).send().map_err(|e| format!("WebDAV 列表失败: {e}"))?;
    let r = handle_status(r)?;
    let text = r.text().unwrap_or_default();
    let re = regex::Regex::new(r"(?is)<d?:?response[^>]*>(.*?)</d?:?response>").unwrap();
    let href_re = regex::Regex::new(r"(?is)<d?:?href[^>]*>(.*?)</d?:?href>").unwrap();
    let mod_re = regex::Regex::new(r"(?is)<d?:?getlastmodified[^>]*>(.*?)</d?:?getlastmodified>").unwrap();
    let mut out: Vec<(String, String)> = Vec::new();
    for cap in re.captures_iter(&text) {
        let block = &cap[1];
        let href_raw = match href_re.captures(block) { Some(h) => h[1].trim().to_string(), None => continue };
        let decoded = percent_encoding::percent_decode_str(&href_raw).decode_utf8_lossy().to_string();
        let name = decoded.trim_end_matches('/').rsplit('/').next().unwrap_or("").to_string();
        if !name.ends_with(".json") { continue; }
        let lm = mod_re.captures(block).map(|m| m[1].trim().to_string()).unwrap_or_default();
        out.push((name, lm));
    }
    out.sort_by(|a, b| b.1.cmp(&a.1));
    Ok(out)
}

pub fn download_backup(prefs: &Prefs, cfg: &WebdavConfig, name: &str) -> Result<String, String> {
    let c = wd_client(prefs, cfg)?; let base = wd_base(cfg)?; let remote = norm_remote(cfg);
    let url = format!("{}{}/{}", base, enc_path(&remote), percent_encoding::utf8_percent_encode(name, percent_encoding::NON_ALPHANUMERIC));
    let r = auth(c.get(&url), cfg).send().map_err(|e| format!("WebDAV 下载失败: {e}"))?;
    let r = handle_status(r)?;
    r.text().map_err(|e| format!("读取远端备份失败: {e}"))
}

pub fn download_latest(prefs: &Prefs, cfg: &WebdavConfig) -> Result<(String, String), String> {
    let list = list_backups(prefs, cfg)?;
    let (name, _) = list.first().ok_or("远端目录中没有备份文件")?.clone();
    let text = download_backup(prefs, cfg, &name)?;
    Ok((name, text))
}

pub fn prune_old(prefs: &Prefs, cfg: &WebdavConfig, keep: u32) -> usize {
    let Ok(list) = list_backups(prefs, cfg) else { return 0 }; let keep = keep.max(1) as usize;
    if list.len() <= keep { return 0; }
    let Ok(c) = wd_client(prefs, cfg) else { return 0 }; let Ok(base) = wd_base(cfg) else { return 0 }; let remote = norm_remote(cfg);
    let mut removed = 0;
    for (name, _) in list.iter().skip(keep) {
        let url = format!("{}{}/{}", base, enc_path(&remote), percent_encoding::utf8_percent_encode(name, percent_encoding::NON_ALPHANUMERIC));
        if let Ok(r) = auth(c.delete(&url), cfg).send() { if r.status().is_success() { removed += 1; } }
    }
    removed
}