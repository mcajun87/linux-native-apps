//! 官方 DeepSeek 账号登录（OAuth + PKCE）、Anthropic Messages / OpenAI 兼容流式对话与真实本机工具循环。
//! 纯 Rust：ureq + rustls，无 WebView/Electron/Node/Python 依赖。
use base64::Engine;
use serde_json::{json, Value};
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

pub const PLATFORM: &str = "https://platform.deepseek.com";
pub const INFERENCE: &str = "https://api.deepseek.com";
pub const CLIENT_VERSION: &str = "0.4.0-alpha.1";

#[derive(Clone)]
pub struct AgentConfig {
    pub api_key: String,
    pub base_url: String,
    pub model: String,
    pub workspace: String,
    pub permission: String,
    pub mode: String,
    pub memory_enabled: bool,
    pub use_account: bool,
    pub account_token: String,
    pub account_name: String,
    pub account_models: Vec<(String, String)>,
}

#[derive(Clone)]
pub struct ChatMsg { pub role: String, pub content: String, pub thought: String, pub error: String }

pub enum AgentEvent {
    Delta { thought: String, content: String },
    ToolStart { name: String, args: String },
    ToolResult { name: String, summary: String },
    Confirm { name: String, args: String, decision: Arc<(Mutex<Option<bool>>, Condvar)> },
    Finished { content: String, thought: String, error: String, code: String },
}

pub type ConfirmFn = Arc<dyn Fn(&str, &str) -> bool + Send + Sync>;

fn b64url(b: &[u8]) -> String { base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(b) }
fn random_b64url(n: usize) -> String {
    let mut b = vec![0u8; n];
    if let Ok(mut f) = fs::File::open("/dev/urandom") { let _ = f.read_exact(&mut b); }
    if b.iter().all(|x| *x == 0) { let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos(); for (i, x) in b.iter_mut().enumerate() { *x = ((t >> ((i % 8) * 8)) & 0xff) as u8 ^ (i as u8).wrapping_mul(37); } }
    b64url(&b)
}
fn sha256_b64url(s: &str) -> String {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new(); h.update(s.as_bytes()); b64url(&h.finalize())
}

fn account_headers() -> Vec<(&'static str, String)> {
    let tz = chrono::Local::now().offset().local_minus_utc();
    vec![
        ("x-client-platform", "web".into()),
        ("x-client-version", CLIENT_VERSION.into()),
        ("x-client-locale", "zh_CN".into()),
        ("x-client-bundle-id", "".into()),
        ("x-client-timezone-offset", tz.to_string()),
        ("User-Agent", format!("DeepSeek-Harness-Desktop-Linux/{}", env!("CARGO_PKG_VERSION"))),
    ]
}

fn http_agent(timeout_secs: u64) -> ureq::Agent {
    let tls = ureq::tls::TlsConfig::builder().root_certs(ureq::tls::RootCerts::PlatformVerifier).build();
    ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(timeout_secs)))
        .http_status_as_error(false).tls_config(tls).build().into()
}
fn http_json(method: &str, url: &str, body: Option<&str>, token: Option<&str>) -> Result<(u16, String), String> {
    let ag = http_agent(30);
    let res = if let Some(b) = body {
        let mut req = ag.post(url);
        for (k, v) in account_headers() { req = req.header(k, &v); }
        req = req.header("content-type", "application/json");
        if let Some(t) = token { if !t.is_empty() { req = req.header("x-dsh-auth-token", t); } }
        req.send(b)
    } else {
        let mut req = ag.get(url);
        for (k, v) in account_headers() { req = req.header(k, &v); }
        if let Some(t) = token { if !t.is_empty() { req = req.header("x-dsh-auth-token", t); } }
        req.call()
    };
    match res {
        Ok(mut r) => { let st = r.status().as_u16(); let t = r.body_mut().read_to_string().unwrap_or_default(); Ok((st, t)) }
        Err(e) => Err(format!("网络请求失败：{}", e)),
    }
}

fn biz_data(text: &str) -> Result<Value, String> {
    let o: Value = serde_json::from_str(text).map_err(|_| format!("平台返回非 JSON：{}", text.chars().take(160).collect::<String>()))?;
    if o.get("code").and_then(|v| v.as_i64()).unwrap_or(-1) != 0 { return Err(format!("平台返回错误码 {}", o.get("code").and_then(|v| v.as_i64()).unwrap_or(-1))); }
    let data = o.get("data").ok_or_else(|| "平台响应缺少 data".to_string())?;
    let biz = data.get("biz_code").and_then(|v| v.as_i64()).unwrap_or(-1);
    if biz != 0 { return Err(format!("授权服务返回错误码 {}", biz)); }
    data.get("biz_data").cloned().ok_or_else(|| "平台响应缺少 biz_data".to_string())
}

fn extract_name(o: Option<&Value>) -> String {
    let Some(o) = o else { return String::new(); };
    let ip = o.get("id_profile");
    let mut cands: Vec<String> = Vec::new();
    for k in ["mobile_number", "mobile", "email", "name", "nickname", "display_name", "username"] {
        if let Some(v) = o.get(k).and_then(|v| v.as_str()) { if !v.is_empty() && v != "null" { cands.push(v.trim().to_string()); } }
    }
    if let Some(ip) = ip { for k in ["name", "nickname"] { if let Some(v) = ip.get(k).and_then(|v| v.as_str()) { if !v.is_empty() && v != "null" { cands.push(v.trim().to_string()); } } } }
    cands.into_iter().next().unwrap_or_default()
}

pub fn display_model_name(id: &str, label: &str) -> String {
    if id == "deepseek-flash" { "DeepSeek-V4.1-Flash-1214".into() }
    else if label.trim().is_empty() { id.to_string() } else { label.to_string() }
}

/// 阻塞式官方账号登录：本机回环回调 + 系统浏览器。由界面在后台线程调用。
pub fn login_blocking(status: impl Fn(&str)) -> Result<(String, String, String), String> {
    let verifier = random_b64url(32);
    let state = random_b64url(32);
    let challenge = sha256_b64url(&verifier);
    let listener = TcpListener::bind("127.0.0.1:0").map_err(|e| format!("无法监听本机回调端口：{}", e))?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    let redirect = format!("http://127.0.0.1:{}/oauth/callback", port);
    let init_body = json!({"code_challenge": challenge, "code_challenge_method": "S256", "state": state, "redirect_uri": redirect, "locale": "zh_CN", "login_source": "web"}).to_string();
    status("正在向 DeepSeek 平台申请授权…");
    let (ic, itxt) = http_json("POST", &format!("{}/auth-api/v0/dsh/auth_init", PLATFORM), Some(&init_body), None)?;
    if !(200..300).contains(&ic) { return Err(format!("申请授权失败（HTTP {}）：{}", ic, itxt.chars().take(160).collect::<String>())); }
    let biz = biz_data(&itxt)?;
    let authorize_url = biz.get("authorize_url").and_then(|v| v.as_str()).unwrap_or("").to_string();
    if authorize_url.is_empty() { return Err("平台未返回授权地址".into()); }
    let expires = biz.get("expires_in").and_then(|v| v.as_i64()).unwrap_or(300).clamp(30, 900) as u64;
    status("已打开系统浏览器，请在官方授权页完成登录…");
    let _ = Command::new("xdg-open").arg(&authorize_url).spawn();
    let _ = listener.set_nonblocking(true);
    let start = Instant::now();
    let mut auth_code = String::new();
    let mut last_err = String::new();
    while start.elapsed() < Duration::from_secs(expires) {
        match listener.accept() {
            Ok((mut stream, _)) => {
                let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
                let mut buf = [0u8; 8192];
                let n = stream.read(&mut buf).unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]).to_string();
                let target = req.lines().next().and_then(|l| l.split_whitespace().nth(1)).unwrap_or("/").to_string();
                let (path, query) = target.split_once('?').unwrap_or((&target, ""));
                let mut code = String::new(); let mut st = String::new();
                for kv in query.split('&') {
                    if let Some(v) = kv.strip_prefix("code=") { code = url_decode(v); }
                    if let Some(v) = kv.strip_prefix("state=") { st = url_decode(v); }
                }
                let (status_line, body) = if path == "/oauth/callback" && st == state && !code.is_empty() {
                    auth_code = code;
                    ("200 OK", "<!doctype html><meta charset=utf-8><title>DeepSeek 登录成功</title><body style=\"font-family:sans-serif;text-align:center;padding:48px 20px\"><h2>授权完成</h2><p>已收到 DeepSeek 账号授权，现在可以关闭此页面并返回 DeepSeek Harness 桌面端。</p></body>")
                } else {
                    if path == "/oauth/callback" { last_err = "回调校验失败，请重新登录".into(); }
                    ("400 Bad Request", "<!doctype html><meta charset=utf-8><title>DeepSeek 登录</title><body style=\"font-family:sans-serif;text-align:center;padding:48px 20px\"><h2>授权回调无效</h2><p>请回到 DeepSeek Harness 重新发起登录。</p></body>")
                };
                let header = format!("HTTP/1.1 {}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: no-store\r\n\r\n", status_line, body.len());
                let _ = stream.write_all(header.as_bytes()); let _ = stream.write_all(body.as_bytes()); let _ = stream.flush();
                if !auth_code.is_empty() { break; }
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => { std::thread::sleep(Duration::from_millis(150)); }
            Err(_) => { std::thread::sleep(Duration::from_millis(200)); }
        }
    }
    if auth_code.is_empty() { return Err(if !last_err.is_empty() { last_err } else { "等待浏览器授权超时，请重试".into() }); }
    status("正在兑换账号令牌…");
    let device_id = random_b64url(18);
    let uname = Command::new("uname").arg("-s").output().ok().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_else(|| "Linux".into());
    let os_ver = Command::new("uname").arg("-r").output().ok().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
    let ex_body = json!({"code": auth_code, "code_verifier": verifier, "redirect_uri": redirect, "device_id": device_id, "device_model": format!("linux-x86_64"), "os_version": format!("{} {}", uname, os_ver)}).to_string();
    let (ec, etxt) = http_json("POST", &format!("{}/auth-api/v0/dsh/auth_exchange", PLATFORM), Some(&ex_body), None)?;
    if !(200..300).contains(&ec) { return Err(format!("授权兑换失败（HTTP {}）：{}", ec, etxt.chars().take(160).collect::<String>())); }
    let ex = biz_data(&etxt)?;
    let token = ex.get("token").and_then(|v| v.as_str()).unwrap_or("").to_string();
    if token.is_empty() { return Err("平台未返回账号令牌".into()); }
    let mut name = extract_name(ex.get("user"));
    let mut contact = name.clone();
    if let Ok((pc, ptxt)) = http_json("GET", &format!("{}/auth-api/v0/users/current", PLATFORM), None, Some(&token)) {
        if (200..300).contains(&pc) {
            if let Ok(v) = serde_json::from_str::<Value>(&ptxt) {
                if let Some(bd) = v.get("data").and_then(|d| d.get("biz_data")) {
                    let n = extract_name(Some(bd)); if !n.is_empty() { if name.is_empty() { name = n.clone(); } if contact.is_empty() { contact = n; } }
                }
            }
        }
    }
    if name.is_empty() { name = "DeepSeek 用户".into(); }
    if contact.is_empty() { contact = name.clone(); }
    Ok((token, name, contact))
}

pub fn logout(token: &str) {
    if token.is_empty() { return; }
    let _ = http_json("POST", &format!("{}/auth-api/v0/users/logout", PLATFORM), None, Some(token));
}

pub fn fetch_models(token: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    if token.is_empty() { return out; }
    if let Ok((code, txt)) = http_json("GET", &format!("{}/models", INFERENCE), None, Some(token)) {
        if (200..300).contains(&code) {
            if let Ok(v) = serde_json::from_str::<Value>(&txt) {
                if let Some(arr) = v.get("data").and_then(|d| d.as_array()) {
                    for o in arr {
                        let id = o.get("id").and_then(|x| x.as_str()).unwrap_or("").trim().to_string();
                        if id.is_empty() { continue; }
                        let label = o.get("display_name").and_then(|x| x.as_str()).or_else(|| o.get("name").and_then(|x| x.as_str())).unwrap_or("").to_string();
                        out.push((id.clone(), display_model_name(&id, &label)));
                    }
                }
            }
        }
    }
    out
}

fn url_decode(s: &str) -> String {
    let hex = |c: u8| -> Option<u8> { match c { b'0'..=b'9' => Some(c - b'0'), b'a'..=b'f' => Some(c - b'a' + 10), b'A'..=b'F' => Some(c - b'A' + 10), _ => None } };
    let b = s.as_bytes(); let mut out = Vec::new(); let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let (Some(hi), Some(lo)) = (hex(b[i+1]), hex(b[i+2])) { out.push(hi * 16 + lo); i += 3; continue; }
        } else if b[i] == b'+' { out.push(b' '); i += 1; continue; }
        out.push(b[i]); i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

fn html_unescape(s: &str) -> String {
    let mut t = s.replace("&amp;", "&").replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&#39;", "'").replace("&#x27;", "'").replace("&nbsp;", " ");
    t = regex_replace_entities(&t);
    t
}
fn regex_replace_entities(s: &str) -> String {
    let mut out = String::new(); let mut rest = s;
    while let Some(i) = rest.find("&#") {
        out.push_str(&rest[..i]);
        let after = &rest[i+2..];
        if let Some(end) = after.find(';') {
            let code = &after[..end];
            let ch = if let Some(h) = code.strip_prefix('x').or_else(|| code.strip_prefix('X')) { u32::from_str_radix(h, 16).ok().and_then(char::from_u32) } else { code.parse::<u32>().ok().and_then(char::from_u32) };
            if let Some(c) = ch { out.push(c); rest = &after[end+1..]; continue; }
        }
        out.push_str("&#"); rest = &rest[i+2..];
    }
    out.push_str(rest); out
}
fn starts_ascii_ci(bytes: &[u8], tag: &[u8]) -> bool {
    bytes.len() >= tag.len() && bytes[..tag.len()].iter().zip(tag).all(|(a, b)| a.to_ascii_lowercase() == *b)
}
fn strip_html(s: &str) -> String {
    let mut out = String::new(); let mut in_tag = false; let mut skip = 0i32;
    let bytes = s.as_bytes(); let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'<' {
            let tail = &bytes[i..];
            if skip > 0 {
                if starts_ascii_ci(tail, b"</script") || starts_ascii_ci(tail, b"</style") || starts_ascii_ci(tail, b"</noscript") || starts_ascii_ci(tail, b"</svg") { skip -= 1; }
                in_tag = true; i += 1; continue;
            }
            if starts_ascii_ci(tail, b"<script") || starts_ascii_ci(tail, b"<style") || starts_ascii_ci(tail, b"<noscript") || starts_ascii_ci(tail, b"<svg") { skip += 1; in_tag = true; i += 1; continue; }
            in_tag = true; out.push(' '); i += 1; continue;
        }
        if bytes[i] == b'>' { in_tag = false; i += 1; continue; }
        if skip > 0 || in_tag {
            if bytes[i] < 128 { i += 1; } else { let ch = s[i..].chars().next().unwrap(); i += ch.len_utf8(); }
            continue;
        }
        let ch = s[i..].chars().next().unwrap(); out.push(ch); i += ch.len_utf8();
    }
    let t = html_unescape(&out);
    t.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn http_get_text(url: &str, timeout_secs: u64) -> Result<(u16, String), String> {
    let ag = http_agent(timeout_secs);
    match ag.get(url).header("User-Agent", "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 Chrome/131 Safari/537.36").header("Accept-Language", "zh-CN,zh;q=0.9,en;q=0.6").call() {
        Ok(mut r) => { let st = r.status().as_u16(); let mut t = String::new(); let _ = r.body_mut().as_reader().take(600_000).read_to_string(&mut t); Ok((st, t)) }
        Err(e) => Err(e.to_string()),
    }
}
fn pct_encode(s: &str) -> String {
    let mut out = String::new(); for b in s.bytes() { match b { b'A'..=b'Z'|b'a'..=b'z'|b'0'..=b'9'|b'-'|b'_'|b'.'|b'~' => out.push(b as char), b' ' => out.push('+'), _ => out.push_str(&format!("%{:02X}", b)) } } out
}
fn web_search(query: &str, count: usize) -> String {
    let n = count.clamp(1, 8); let q = pct_encode(query); let mut out: Vec<String> = Vec::new();
    for u in [format!("https://www.bing.com/search?format=rss&q={}", q), format!("https://cn.bing.com/search?format=rss&q={}", q)] {
        if let Ok((code, xml)) = http_get_text(&u, 12) {
            if (200..300).contains(&code) && xml.contains("<item") {
                let parts: Vec<&str> = xml.split("<item>").skip(1).take(n).collect();
                for p in parts {
                    let body = p.split("</item>").next().unwrap_or("");
                    let tag = |name: &str| -> String { body.split(&format!("<{}>", name)).nth(1).and_then(|x| x.split(&format!("</{}>", name)).next()).unwrap_or("").trim().to_string() };
                    let title = html_unescape(&tag("title")); let link = html_unescape(&tag("link")); let desc: String = strip_html(&tag("description")).chars().take(220).collect();
                    if !title.is_empty() && !link.is_empty() { out.push(format!("{}. {}\n   {}\n   {}", out.len()+1, title, link, desc)); }
                }
            }
        }
        if !out.is_empty() { break; }
    }
    if out.is_empty() { return format!("搜索「{}」失败：未获取到结果（可能是网络不可达或被搜索站点限流）。", query); }
    format!("搜索「{}」的结果：\n{}", query, out.join("\n"))
}
fn fetch_url_text(url: &str, max_chars: usize) -> String {
    let u = url.trim();
    if !u.starts_with("http://") && !u.starts_with("https://") { return "错误：只支持 http/https 网址".into(); }
    match http_get_text(u, 18) {
        Ok((code, body)) if (200..300).contains(&code) => { let txt: String = strip_html(&body).chars().take(max_chars.clamp(400, 8000)).collect(); if txt.trim().is_empty() { format!("页面没有可提取的正文（可能是纯脚本渲染页面）：{}", u) } else { format!("网页正文（{}）：\n{}", u, txt) } }
        Ok((code, _)) => format!("读取失败：HTTP {}（{}）", code, u),
        Err(e) => format!("读取失败：{}（{}）", e, u),
    }
}

pub fn tool_schemas_openai() -> Vec<Value> {
    let f = |name: &str, desc: &str, props: Value, req: Vec<&str>| json!({"type":"function","function":{"name":name,"description":desc,"parameters":{"type":"object","properties":props,"required":req}}});
    vec![
        f("list_dir", "列出工作区或指定目录中的文件与子目录。", json!({"path":{"type":"string","description":"相对工作区的目录路径，留空为工作区根目录"}}), vec![]),
        f("read_file", "读取工作区内的文本文件内容。", json!({"path":{"type":"string","description":"相对工作区的文件路径"}}), vec!["path"]),
        f("write_file", "在工作区内创建或覆盖文本文件。需要审批权限时会在界面请求确认。", json!({"path":{"type":"string","description":"相对工作区的文件路径"},"content":{"type":"string","description":"完整文件内容"}}), vec!["path","content"]),
        f("run_command", "在指定工作区目录执行 shell 命令（45 秒超时），返回退出码、stdout/stderr。需要审批权限时会在界面请求确认。", json!({"command":{"type":"string","description":"要执行的 shell 命令"},"cwd":{"type":"string","description":"相对工作区的运行目录，可留空"}}), vec!["command"]),
        f("web_search", "搜索实时网页信息，返回标题、链接和摘要。需要最新事实、新闻、行情或不确定的信息时使用。", json!({"query":{"type":"string","description":"搜索关键词"},"count":{"type":"integer","description":"返回条数，默认 5"}}), vec!["query"]),
        f("fetch_url", "打开一个 http/https 网址并提取可读正文。", json!({"url":{"type":"string","description":"要读取的网址"},"max_chars":{"type":"integer","description":"最多返回字符数，默认 4000"}}), vec!["url"]),
        f("save_memory", "把用户明确希望长期记住的事实写入本机长期记忆。不要保存一次性内容或敏感密钥。", json!({"text":{"type":"string","description":"一条简洁、独立的长期事实"}}), vec!["text"]),
    ]
}

fn safe_join(ws: &Path, rel: &str) -> Result<PathBuf, String> {
    let p = Path::new(rel);
    let joined = if p.is_absolute() { p.to_path_buf() } else { ws.join(p) };
    let canon_ws = fs::canonicalize(ws).unwrap_or_else(|_| ws.to_path_buf());
    let canon = if joined.exists() { fs::canonicalize(&joined).unwrap_or(joined.clone()) } else {
        let parent = joined.parent().unwrap_or(ws); let cp = fs::canonicalize(parent).unwrap_or_else(|_| parent.to_path_buf()); cp.join(joined.file_name().unwrap_or_default())
    };
    if !canon.starts_with(&canon_ws) { return Err(format!("路径超出工作区：{}（当前权限下仅允许操作工作区 {} 内的文件）", rel, ws.display())); }
    Ok(joined)
}

fn run_command(ws: &Path, command: &str, cwd: Option<&str>) -> String {
    let dir = match cwd { Some(c) if !c.trim().is_empty() => safe_join(ws, c.trim()).unwrap_or_else(|_| ws.to_path_buf()), _ => ws.to_path_buf() };
    let out = Command::new("timeout").args(["45s", "sh", "-c", command]).current_dir(&dir).output();
    match out {
        Ok(o) => {
            let mut s = format!("退出码：{}\n", o.status.code().map(|c| c.to_string()).unwrap_or_else(|| "超时或信号终止".into()));
            let so = String::from_utf8_lossy(&o.stdout); let se = String::from_utf8_lossy(&o.stderr);
            if !so.trim().is_empty() { s.push_str("stdout:\n"); s.push_str(so.chars().take(6000).collect::<String>().as_str()); s.push('\n'); }
            if !se.trim().is_empty() { s.push_str("stderr:\n"); s.push_str(se.chars().take(3000).collect::<String>().as_str()); s.push('\n'); }
            s
        }
        Err(e) => format!("无法执行命令：{}", e),
    }
}

fn execute_tool(name: &str, args: &Value, cfg: &AgentConfig, confirm: &ConfirmFn, events: &impl Fn(AgentEvent)) -> String {
    let ws = PathBuf::from(&cfg.workspace);
    let read_only = cfg.permission == "只读";
    let need_confirm = cfg.permission == "审批执行";
    let args_pretty = serde_json::to_string(args).unwrap_or_default();
    let approved = |desc: &str| -> bool {
        if read_only { return false; }
        if !need_confirm { return true; }
        let decision = Arc::new((Mutex::new(None), Condvar::new()));
        events(AgentEvent::Confirm { name: name.to_string(), args: desc.to_string(), decision: decision.clone() });
        let (lock, cv) = &*decision; let mut g = lock.lock().unwrap();
        let deadline = Instant::now() + Duration::from_secs(120);
        while g.is_none() { let left = deadline.saturating_duration_since(Instant::now()); if left.is_zero() { break; } let (ng, _) = cv.wait_timeout(g, left).unwrap(); g = ng; }
        g.unwrap_or(false)
    };
    if read_only && matches!(name, "write_file" | "run_command" | "save_memory") { return "当前权限为只读，已拒绝写入/执行/记忆工具。".into(); }
    match name {
        "list_dir" => {
            let rel = args.get("path").and_then(|v| v.as_str()).unwrap_or("");
            let dir = if rel.trim().is_empty() { ws.clone() } else { match safe_join(&ws, rel.trim()) { Ok(p) => p, Err(e) => return e } };
            match fs::read_dir(&dir) { Ok(rd) => { let mut items: Vec<String> = rd.flatten().take(200).map(|e| { let n = e.file_name().to_string_lossy().to_string(); if e.path().is_dir() { format!("{}/", n) } else { format!("{}  ({} bytes)", n, e.metadata().map(|m| m.len()).unwrap_or(0)) } }).collect(); items.sort(); if items.is_empty() { "目录为空".into() } else { format!("{} 内容：\n{}", dir.display(), items.join("\n")) } }, Err(e) => format!("无法读取目录：{}", e) }
        }
        "read_file" => {
            let rel = args.get("path").and_then(|v| v.as_str()).unwrap_or("");
            if rel.trim().is_empty() { return "错误：path 为空".into(); }
            match safe_join(&ws, rel.trim()) { Ok(p) => match fs::read_to_string(&p) { Ok(t) => if t.chars().count() > 24000 { format!("{}（已截断到 24000 字符）\n{}", p.display(), t.chars().take(24000).collect::<String>()) } else { format!("{}：\n{}", p.display(), t) }, Err(e) => format!("无法读取文件：{}", e) }, Err(e) => e }
        }
        "write_file" => {
            let rel = args.get("path").and_then(|v| v.as_str()).unwrap_or(""); let content = args.get("content").and_then(|v| v.as_str()).unwrap_or("");
            if rel.trim().is_empty() { return "错误：path 为空".into(); }
            let p = match safe_join(&ws, rel.trim()) { Ok(p) => p, Err(e) => return e };
            if !approved(&format!("写入文件：{}\n内容长度：{} 字符", rel, content.chars().count())) { return "用户拒绝了写入文件操作。".into(); }
            if let Some(d) = p.parent() { let _ = fs::create_dir_all(d); }
            match fs::write(&p, content) { Ok(_) => format!("已写入 {}（{} 字节）", p.display(), content.len()), Err(e) => format!("写入失败：{}", e) }
        }
        "run_command" => {
            let cmd = args.get("command").and_then(|v| v.as_str()).unwrap_or(""); let cwd = args.get("cwd").and_then(|v| v.as_str());
            if cmd.trim().is_empty() { return "错误：command 为空".into(); }
            if !approved(&format!("执行命令：\n{}\n工作目录：{}", cmd, cwd.unwrap_or("工作区根目录"))) { return "用户拒绝了命令执行。".into(); }
            run_command(&ws, cmd, cwd)
        }
        "web_search" => web_search(args.get("query").and_then(|v| v.as_str()).unwrap_or("").trim(), args.get("count").and_then(|v| v.as_u64()).unwrap_or(5) as usize),
        "fetch_url" => fetch_url_text(args.get("url").and_then(|v| v.as_str()).unwrap_or(""), args.get("max_chars").and_then(|v| v.as_u64()).unwrap_or(4000) as usize),
        "save_memory" => { let t = args.get("text").and_then(|v| v.as_str()).unwrap_or("").trim().to_string(); if t.is_empty() { "错误：text 为空".into() } else { format!("__SAVE_MEMORY__:{}", t) } }
        other => format!("未知工具：{}", other),
    }
}

fn system_prompt(cfg: &AgentConfig, memories: &[String]) -> String {
    let mut parts: Vec<String> = Vec::new();
    parts.push("你是 DeepSeek Harness 桌面端原生版内置的智能体。可以使用本机工具读取/修改工作区文件、执行命令、联网检索；操作前遵守用户权限设置，不要编造工具结果。".into());
    if cfg.mode == "规划模式" { parts.push("当前为规划模式：先给出清晰的分步计划，再执行必要的只读调查；未经用户明确要求不要修改文件或执行有副作用的命令。".into()); }
    if cfg.mode == "专家模式" { parts.push("当前为专家模式：给出充分、严谨的推理与可核查的依据。".into()); }
    if cfg.memory_enabled && !memories.is_empty() { parts.push(format!("以下是用户的长期记忆，请在合适时使用：\n{}", memories.iter().map(|m| format!("- {}", m)).collect::<Vec<_>>().join("\n"))); }
    parts.push(format!("当前工作区：{}", cfg.workspace));
    parts.join("\n\n")
}

fn build_initial_messages_simple(history: &[ChatMsg], sys: &str, with_image: bool) -> Vec<Value> {
    let mut msgs: Vec<Value> = Vec::new();
    if !sys.is_empty() { msgs.push(json!({"role":"system","content":sys})); }
    for m in history {
        if m.role == "user" { msgs.push(json!({"role":"user","content":m.content})); }
        else if m.error.is_empty() && !m.content.is_empty() && !m.content.starts_with("正在") { msgs.push(json!({"role":"assistant","content":m.content})); }
    }
    let _ = with_image;
    msgs
}

/// 流式运行一轮多步工具调用。返回最终 assistant 文本与思考文本；出错返回 (中文错误, 错误码)。
pub fn run_agent(mut cfg: AgentConfig, history: &[ChatMsg], memories: Vec<String>, emit: &(dyn Fn(AgentEvent) + Send + Sync)) -> Result<(String, String, Vec<String>), (String, String)> {
    let sys = system_prompt(&cfg, &memories);
    let model = cfg.model.trim().to_string();
    let use_account = cfg.use_account && !cfg.account_token.is_empty() && model != "dsh-agent";
    let confirm: ConfirmFn = Arc::new(|_, _| false); // 实际确认走 emit 事件；这里占位
    let mut new_memories: Vec<String> = Vec::new();
    let confirmed = |name: &str, desc: &str| -> bool {
        if cfg.permission == "只读" { return false; }
        if cfg.permission != "审批执行" { return true; }
        let d = Arc::new((Mutex::new(None), Condvar::new()));
        emit(AgentEvent::Confirm { name: name.to_string(), args: desc.to_string(), decision: d.clone() });
        let (lock, cv) = &*d; let mut g = lock.lock().unwrap();
        let deadline = Instant::now() + Duration::from_secs(300);
        while g.is_none() { let left = deadline.saturating_duration_since(Instant::now()); if left.is_zero() { break; } let (ng, _) = cv.wait_timeout(g, left).unwrap(); g = ng; }
        g.unwrap_or(false)
    };
    let mut tool_exec = |name: &str, args: &Value| -> String {
        let ws = PathBuf::from(&cfg.workspace);
        match name {
            "list_dir" => { let rel = args.get("path").and_then(|v| v.as_str()).unwrap_or(""); let dir = if rel.trim().is_empty() { ws.clone() } else { match safe_join(&ws, rel.trim()) { Ok(p) => p, Err(e) => return e } }; match fs::read_dir(&dir) { Ok(rd) => { let mut items: Vec<String> = rd.flatten().take(200).map(|e| { let n = e.file_name().to_string_lossy().to_string(); if e.path().is_dir() { format!("{}/", n) } else { format!("{}  ({} bytes)", n, e.metadata().map(|m| m.len()).unwrap_or(0)) } }).collect(); items.sort(); if items.is_empty() { "目录为空".into() } else { format!("{} 内容：\n{}", dir.display(), items.join("\n")) } }, Err(e) => format!("无法读取目录：{}", e) } }
            "read_file" => { let rel = args.get("path").and_then(|v| v.as_str()).unwrap_or(""); if rel.trim().is_empty() { return "错误：path 为空".into(); } match safe_join(&ws, rel.trim()) { Ok(p) => match fs::read_to_string(&p) { Ok(t) => if t.chars().count() > 24000 { format!("{}（已截断到 24000 字符）\n{}", p.display(), t.chars().take(24000).collect::<String>()) } else { format!("{}：\n{}", p.display(), t) }, Err(e) => format!("无法读取文件：{}", e) }, Err(e) => e } }
            "write_file" => { let rel = args.get("path").and_then(|v| v.as_str()).unwrap_or(""); let content = args.get("content").and_then(|v| v.as_str()).unwrap_or(""); if rel.trim().is_empty() { return "错误：path 为空".into(); } let p = match safe_join(&ws, rel.trim()) { Ok(p) => p, Err(e) => return e }; if !confirmed(name, &format!("写入文件：{}\n内容长度：{} 字符", rel, content.chars().count())) { return "用户拒绝了写入文件操作。".into(); } if let Some(d) = p.parent() { let _ = fs::create_dir_all(d); } match fs::write(&p, content) { Ok(_) => format!("已写入 {}（{} 字节）", p.display(), content.len()), Err(e) => format!("写入失败：{}", e) } }
            "run_command" => { let cmd = args.get("command").and_then(|v| v.as_str()).unwrap_or(""); let cwd = args.get("cwd").and_then(|v| v.as_str()); if cmd.trim().is_empty() { return "错误：command 为空".into(); } if !confirmed(name, &format!("执行命令：\n{}\n工作目录：{}", cmd, cwd.unwrap_or("工作区根目录"))) { return "用户拒绝了命令执行。".into(); } run_command(&ws, cmd, cwd) }
            "web_search" => { if cfg.permission == "只读" { return "当前权限为只读，已拒绝联网搜索。".into(); } web_search(args.get("query").and_then(|v| v.as_str()).unwrap_or("").trim(), args.get("count").and_then(|v| v.as_u64()).unwrap_or(5) as usize) }
            "fetch_url" => { if cfg.permission == "只读" { return "当前权限为只读，已拒绝读取网址。".into(); } fetch_url_text(args.get("url").and_then(|v| v.as_str()).unwrap_or(""), args.get("max_chars").and_then(|v| v.as_u64()).unwrap_or(4000) as usize) }
            "save_memory" => { let t = args.get("text").and_then(|v| v.as_str()).unwrap_or("").trim().to_string(); if t.is_empty() { "错误：text 为空".into() } else { new_memories.push(t.clone()); format!("已保存到本机长期记忆：{}", t) } }
            other => format!("未知工具：{}", other),
        }
    };

    if model == "dsh-agent" {
        let out = Command::new("dsh").args(["--profile", "headless", "--", history.iter().rev().find(|m| m.role == "user").map(|m| m.content.as_str()).unwrap_or("")]).current_dir(&cfg.workspace).env("LC_ALL", "C").output();
        return match out {
            Ok(o) => { let s = format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)); if o.status.success() { Ok((s.trim().to_string(), String::new(), new_memories)) } else { Err((format!("dsh 退出码 {:?}", o.status.code()), "DSH_ERROR".into())) } }
            Err(e) => Err((format!("未找到 dsh：{}。请安装官方 @deepseek-ai/dsh（需要 Node.js 24.22.3+），或将模型切回官方账号/API Key 模式。", e), "DSH_NOT_FOUND".to_string())),
        };
    }

    if use_account {
        let tok = cfg.account_token.clone();
        let mut sys_text = sys.clone();
        let mut messages: Vec<Value> = Vec::new();
        for m in history {
            if m.role == "user" { messages.push(json!({"role":"user","content": m.content})); }
            else if m.error.is_empty() && !m.content.is_empty() && !m.content.starts_with("正在") { messages.push(json!({"role":"assistant","content": m.content})); }
        }
        let tools_oa = tool_schemas_openai();
        let mut tools_anth = Vec::new();
        for t in &tools_oa { let f = &t["function"]; tools_anth.push(json!({"name": f["name"], "description": f["description"], "input_schema": f["parameters"]})); }
        let mut final_content = String::new(); let mut final_thought = String::new();
        let mut round_content_total = String::new(); let mut round_thought_total = String::new();
        for round in 0..8 {
            let effort = "high";
            let body = json!({
                "model": model, "stream": true, "max_tokens": 32000, "messages": messages,
                "system": sys_text, "tools": tools_anth,
                "thinking": {"type": "enabled"}, "output_config": {"effort": effort}
            });
            let ag = http_agent(300);
            let mut req = ag.post(&format!("{}/anthropic/v1/messages", INFERENCE)).header("Content-Type", "application/json").header("Accept", "text/event-stream").header("anthropic-version", "2023-06-01").header("x-deepseek-harness-user-id", random_b64url(12));
            for (k, v) in account_headers() { req = req.header(k, &v); }
            let res = req.header("x-dsh-auth-token", &tok).send(serde_json::to_string(&body).unwrap_or_default());
            let mut resp = match res { Ok(r) => r, Err(e) => return Err((format!("网络请求失败：{}", e), "NETWORK".into())) };
            let status = resp.status().as_u16();
            if !(200..300).contains(&status) {
                let t = resp.body_mut().read_to_string().unwrap_or_default();
                let v: Value = serde_json::from_str(&t).unwrap_or(Value::Null);
                let msg = v.get("error").and_then(|e| e.get("message")).and_then(|m| m.as_str()).or_else(|| v.get("message").and_then(|m| m.as_str())).unwrap_or("请求失败").to_string();
                if status == 401 { return Err(("DeepSeek 账号登录已失效，请到设置页重新登录。".into(), "ACCOUNT_TOKEN_INVALID".into())); }
                if status == 402 || status == 429 { return Err(("当前请求的额度已用尽".into(), "ACCOUNT_QUOTA".into())); }
                return Err((msg, format!("HTTP_{}", status)));
            }
            let mut reader = BufReader::new(resp.body_mut().as_reader());
            let mut line = String::new();
            let mut blocks: std::collections::HashMap<i64, (String, String, String, String, String, String)> = std::collections::HashMap::new(); // type,id,name,json,sig,initial
            let mut tool_calls: Vec<(i64, String, String, String)> = Vec::new();
            let mut round_content = String::new(); let mut round_reasoning = String::new(); let mut round_sig = String::new();
            let mut stopped = false;
            while !stopped {
                line.clear();
                match reader.read_line(&mut line) { Ok(0) => break, Err(_) => break, _ => {} }
                let l = line.trim();
                if !l.starts_with("data:") { continue; }
                let data = l[5..].trim();
                if data.is_empty() || data == "[DONE]" { continue; }
                let o: Value = match serde_json::from_str(data) { Ok(v) => v, Err(_) => continue };
                match o.get("type").and_then(|v| v.as_str()).unwrap_or("") {
                    "error" => { let msg = o.get("error").and_then(|e| e.get("message")).and_then(|m| m.as_str()).unwrap_or("模型流返回错误").to_string(); return Err((msg, "STREAM_ERROR".into())); }
                    "content_block_start" => {
                        let idx = o.get("index").and_then(|v| v.as_i64()).unwrap_or(-1);
                        let cb = &o["content_block"]; let typ = cb.get("type").and_then(|v| v.as_str()).unwrap_or("").to_string();
                        blocks.insert(idx, (typ.clone(), cb.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string(), cb.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string(), String::new(), String::new(), cb.get("input").map(|v| v.to_string()).unwrap_or_default()));
                        if typ == "text" { if let Some(t) = cb.get("text").and_then(|v| v.as_str()) { if !t.is_empty() { round_content.push_str(t); round_content_total.push_str(t); emit(AgentEvent::Delta { thought: String::new(), content: t.to_string() }); } } }
                        if typ == "thinking" { if let Some(t) = cb.get("thinking").and_then(|v| v.as_str()) { if !t.is_empty() { round_reasoning.push_str(t); round_thought_total.push_str(t); emit(AgentEvent::Delta { thought: t.to_string(), content: String::new() }); } } }
                    }
                    "content_block_delta" => {
                        let idx = o.get("index").and_then(|v| v.as_i64()).unwrap_or(-1); let d = &o["delta"]; let dt = d.get("type").and_then(|v| v.as_str()).unwrap_or("");
                        if let Some(b) = blocks.get_mut(&idx) {
                            match dt {
                                "text_delta" => { let t = d.get("text").and_then(|v| v.as_str()).unwrap_or("").to_string(); if !t.is_empty() { round_content.push_str(&t); round_content_total.push_str(&t); emit(AgentEvent::Delta { thought: String::new(), content: t }); } }
                                "thinking_delta" => { let t = d.get("thinking").and_then(|v| v.as_str()).unwrap_or("").to_string(); if !t.is_empty() { round_reasoning.push_str(&t); round_thought_total.push_str(&t); emit(AgentEvent::Delta { thought: t, content: String::new() }); } }
                                "signature_delta" => { b.4.push_str(d.get("signature").and_then(|v| v.as_str()).unwrap_or("")); }
                                "input_json_delta" => { b.3.push_str(d.get("partial_json").and_then(|v| v.as_str()).unwrap_or("")); }
                                _ => {}
                            }
                        }
                    }
                    "content_block_stop" => {
                        let idx = o.get("index").and_then(|v| v.as_i64()).unwrap_or(-1);
                        if let Some(b) = blocks.get(&idx) { if b.0 == "tool_use" { tool_calls.push((idx, b.1.clone(), b.2.clone(), if b.3.is_empty() { b.5.clone() } else { b.3.clone() })); } else if b.0 == "thinking" { if !b.4.is_empty() { round_sig.push_str(&b.4); } } }
                    }
                    "message_delta" => { if o.get("delta").and_then(|d| d.get("stop_reason")).and_then(|v| v.as_str()).is_some() { /* stop */ } }
                    "message_stop" => { stopped = true; }
                    _ => {}
                }
            }
            if tool_calls.is_empty() {
                final_content = round_content_total.clone(); final_thought = round_thought_total.clone();
                if final_content.trim().is_empty() && final_thought.trim().is_empty() { return Err(("模型返回内容为空".into(), "EMPTY_RESPONSE".into())); }
                return Ok((final_content, final_thought, new_memories));
            }
            tool_calls.sort_by_key(|t| t.0);
            let mut assistant_blocks = Vec::new();
            if !round_reasoning.is_empty() { let mut tb = json!({"type":"thinking","thinking": round_reasoning}); if !round_sig.is_empty() { tb["signature"] = json!(round_sig); } assistant_blocks.push(tb); }
            if !round_content.is_empty() { assistant_blocks.push(json!({"type":"text","text": round_content})); }
            let mut results = Vec::new();
            for (_, id, name, raw_args) in tool_calls {
                let args_val: Value = serde_json::from_str(if raw_args.trim().is_empty() { "{}" } else { &raw_args }).unwrap_or(json!({}));
                assistant_blocks.push(json!({"type":"tool_use","id":id,"name":name,"input":args_val}));
                emit(AgentEvent::ToolStart { name: name.clone(), args: raw_args.chars().take(240).collect() });
                let result = tool_exec(&name, &args_val);
                emit(AgentEvent::ToolResult { name: name.clone(), summary: result.replace('\n', " ").chars().take(240).collect() });
                results.push(json!({"type":"tool_result","tool_use_id":id,"content": result}));
                if !round_content_total.trim().is_empty() { round_content_total.push_str("\n\n"); }
            }
            messages.push(json!({"role":"assistant","content": assistant_blocks}));
            messages.push(json!({"role":"user","content": results}));
            emit(AgentEvent::Delta { thought: String::new(), content: format!("\n\n") });
            if round == 7 { return Err(("工具调用轮次过多，已停止".into(), "TOOL_LOOP_LIMIT".into())); }
        }
        return Err(("工具循环异常结束".into(), "TOOL_LOOP_ERROR".into()));
    }

    // OpenAI 兼容 / DeepSeek API Key 模式
    let base = cfg.base_url.trim_end_matches('/').to_string();
    let key = if !cfg.api_key.trim().is_empty() { cfg.api_key.trim().to_string() } else { std::env::var("DEEPSEEK_API_KEY").unwrap_or_default() };
    if key.trim().is_empty() { return Err(("尚未登录 DeepSeek 账号，也未配置 API Key。请到「设置」登录官方账号，或填写 API Key。".into(), "NOT_CONFIGURED".into())); }
    let tools_oa = tool_schemas_openai();
    let mut messages = build_initial_messages_simple(history, &sys, false);
    let mut final_thought = String::new();
    for round in 0..8 {
        let body = json!({"model": model, "messages": messages, "stream": true, "tools": tools_oa, "tool_choice": "auto"});
        let ag = http_agent(300);
        let res = ag.post(&format!("{}/chat/completions", base)).header("Authorization", &format!("Bearer {}", key)).header("Content-Type", "application/json").header("Accept", "text/event-stream").send(serde_json::to_string(&body).unwrap_or_default());
        let mut resp = match res { Ok(r) => r, Err(e) => return Err((format!("请求失败：{}（可检查网络 / Base URL / API Key）", e), "NETWORK".into())) };
        let status = resp.status().as_u16();
        if !(200..300).contains(&status) {
            let t = resp.body_mut().read_to_string().unwrap_or_default();
            let v: Value = serde_json::from_str(&t).unwrap_or(Value::Null);
            let raw_code = v.get("error").and_then(|e| e.get("code").or_else(|| e.get("type"))).and_then(|x| x.as_str()).unwrap_or("API_ERROR").to_string();
            let raw_msg = v.get("error").and_then(|e| e.get("message")).and_then(|x| x.as_str()).unwrap_or("请求失败").to_string();
            if raw_code.to_uppercase().contains("QUOTA") || status == 402 || status == 429 { return Err(("当前请求的额度已用尽".into(), "ACCOUNT_QUOTA".into())); }
            return Err((raw_msg, if raw_code == "API_ERROR" && status == 402 { "ACCOUNT_QUOTA".into() } else { raw_code }));
        }
        let mut reader = BufReader::new(resp.body_mut().as_reader());
        let mut line = String::new();
        let mut content = String::new(); let mut thought = String::new();
        let mut calls: std::collections::BTreeMap<i64, (String, String, String)> = std::collections::BTreeMap::new();
        let mut finish_reason = String::new();
        loop {
            line.clear();
            match reader.read_line(&mut line) { Ok(0) => break, Err(_) => break, _ => {} }
            let l = line.trim();
            if !l.starts_with("data:") { continue; }
            let data = l[5..].trim();
            if data.is_empty() { continue; }
            if data == "[DONE]" { break; }
            let o: Value = match serde_json::from_str(data) { Ok(v) => v, Err(_) => continue };
            if let Some(e) = o.get("error") { if !e.is_null() { let m = e.get("message").and_then(|x| x.as_str()).unwrap_or("模型流返回错误").to_string(); let c = e.get("code").or_else(|| e.get("type")).and_then(|x| x.as_str()).unwrap_or("STREAM_ERROR").to_string(); return Err((m, c)); } }
            if let Some(ch) = o.get("choices").and_then(|c| c.as_array()).and_then(|a| a.first()) {
                if let Some(fr) = ch.get("finish_reason").and_then(|x| x.as_str()) { finish_reason = fr.to_string(); }
                if let Some(d) = ch.get("delta") {
                    if let Some(rc) = d.get("reasoning_content").and_then(|x| x.as_str()) { if !rc.is_empty() { thought.push_str(rc); final_thought.push_str(rc); emit(AgentEvent::Delta { thought: rc.to_string(), content: String::new() }); } }
                    if let Some(ct) = d.get("content").and_then(|x| x.as_str()) { if !ct.is_empty() { content.push_str(ct); emit(AgentEvent::Delta { thought: String::new(), content: ct.to_string() }); } }
                    if let Some(tcs) = d.get("tool_calls").and_then(|x| x.as_array()) {
                        for tc in tcs {
                            let idx = tc.get("index").and_then(|x| x.as_i64()).unwrap_or(0);
                            let e = calls.entry(idx).or_insert((String::new(), String::new(), String::new()));
                            if let Some(id) = tc.get("id").and_then(|x| x.as_str()) { if !id.is_empty() { e.0 = id.to_string(); } }
                            if let Some(f) = tc.get("function") {
                                if let Some(n) = f.get("name").and_then(|x| x.as_str()) { if !n.is_empty() { e.1 = n.to_string(); } }
                                if let Some(a) = f.get("arguments").and_then(|x| x.as_str()) { e.2.push_str(a); }
                            }
                        }
                    }
                }
            }
        }
        if calls.is_empty() {
            if content.trim().is_empty() && thought.trim().is_empty() { return Err((format!("模型返回内容为空（finish_reason={}）", if finish_reason.is_empty() { "unknown" } else { &finish_reason }), "EMPTY_RESPONSE".into())); }
            return Ok((content, final_thought, new_memories));
        }
        let mut tool_calls_json = Vec::new();
        let mut tool_msgs = Vec::new();
        let mut pending_names: Vec<String> = Vec::new();
        for (_, (id, name, raw_args)) in calls {
            let args_val: Value = serde_json::from_str(if raw_args.trim().is_empty() { "{}" } else { &raw_args }).unwrap_or(json!({}));
            emit(AgentEvent::ToolStart { name: name.clone(), args: raw_args.chars().take(240).collect() });
            let result = tool_exec(&name, &args_val);
            emit(AgentEvent::ToolResult { name: name.clone(), summary: result.replace('\n', " ").chars().take(240).collect() });
            tool_calls_json.push(json!({"id": id, "type":"function", "function":{"name": name, "arguments": raw_args}}));
            tool_msgs.push(json!({"role":"tool","tool_call_id": id, "content": result}));
            pending_names.push(name);
        }
        let mut asst = json!({"role":"assistant","content": content, "tool_calls": tool_calls_json});
        if !thought.is_empty() { asst["reasoning_content"] = json!(thought); }
        messages.push(asst);
        for m in tool_msgs { messages.push(m); }
        emit(AgentEvent::Delta { thought: String::new(), content: "\n\n".into() });
        if round == 7 { return Err(("工具调用轮次过多，已停止".into(), "TOOL_LOOP_LIMIT".into())); }
    }
    Err(("工具循环异常结束".into(), "TOOL_LOOP_ERROR".into()))
}
