//! 豆包驿站 · 独立 Chromium 浏览器登录与会话采集（纯 Rust CDP）。
//! 对齐上游 auth.ts：独立临时浏览器资料目录，不读取已有浏览器配置；登录后需在
//! 「工作」模式手动发送一条消息以采集本次登录的 aid / device_id 请求身份。
use super::bridge::{self, page_identity_direct};
use super::protocol::{self, DockError};
use super::store::{self, DockAccount, DockHandle};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fs;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use tungstenite::stream::MaybeTlsStream;
use tungstenite::{connect, Message, WebSocket};

pub struct LoginSession {
    pub key: String,
    pub name: String,
    pub port: u16,
    pub profile: PathBuf,
    pub base_url: String,
}

impl Clone for LoginSession {
    fn clone(&self) -> Self { LoginSession { key: self.key.clone(), name: self.name.clone(), port: self.port, profile: self.profile.clone(), base_url: self.base_url.clone() } }
}

fn sessions() -> &'static Mutex<BTreeMap<String, LoginSession>> {
    static S: OnceLock<Mutex<BTreeMap<String, LoginSession>>> = OnceLock::new();
    S.get_or_init(|| Mutex::new(BTreeMap::new()))
}

fn free_port() -> u16 {
    if let Ok(l) = TcpListener::bind("127.0.0.1:0") {
        if let Ok(addr) = l.local_addr() { return addr.port(); }
    }
    19850
}

fn base_url(handle: &DockHandle) -> String {
    let s = handle.data.lock().unwrap().settings.base_url.trim().trim_end_matches('/').to_string();
    if s.is_empty() { store::DEFAULT_BASE_URL.into() } else { s }
}

struct Ws { ws: WebSocket<MaybeTlsStream<std::net::TcpStream>>, next_id: i64 }

fn http_json(port: u16, p: &str) -> Result<Value, String> {
    let url = format!("http://127.0.0.1:{}{}", port, p);
    let mut r = ureq::get(&url).config().timeout_global(Some(Duration::from_secs(2))).build().call().map_err(|e| e.to_string())?;
    let s = r.body_mut().read_to_string().map_err(|e| e.to_string())?;
    serde_json::from_str(&s).map_err(|e| e.to_string())
}

fn page_ws(port: u16, base: &str) -> Result<String, String> {
    let list = http_json(port, "/json/list")?;
    let host = base.split("://").nth(1).unwrap_or("").split('/').next().unwrap_or("");
    let arr = list.as_array().ok_or("CDP 页面列表为空")?;
    let mut fallback = None;
    for p in arr {
        if p.get("type").and_then(|x| x.as_str()) != Some("page") { continue; }
        let Some(ws) = p.get("webSocketDebuggerUrl").and_then(|x| x.as_str()) else { continue };
        let u = p.get("url").and_then(|x| x.as_str()).unwrap_or("");
        if let Some(fb) = &fallback { let _ = fb; } else { fallback = Some(ws.to_string()); }
        if u.contains(host) || u == "about:blank" { return Ok(ws.to_string()); }
    }
    fallback.ok_or_else(|| "未找到登录浏览器页面".into())
}

impl Ws {
    fn connect(port: u16, base: &str) -> Result<Ws, String> {
        let deadline = Instant::now() + Duration::from_secs(20);
        let mut last = String::new();
        while Instant::now() < deadline {
            match page_ws(port, base).and_then(|u| connect(u.as_str()).map(|(w, _)| w).map_err(|e| e.to_string())) {
                Ok(ws) => {
                    if let MaybeTlsStream::Plain(s) = ws.get_ref() { let _ = s.set_read_timeout(Some(Duration::from_secs(30))); }
                    return Ok(Ws { ws, next_id: 1 });
                }
                Err(e) => { last = e; std::thread::sleep(Duration::from_millis(300)); }
            }
        }
        Err(format!("连接登录浏览器失败：{}", last))
    }
    fn call(&mut self, method: &str, params: Value) -> Result<Value, String> {
        let id = self.next_id; self.next_id += 1;
        self.ws.send(Message::Text(json!({"id": id, "method": method, "params": params}).to_string().into())).map_err(|e| e.to_string())?;
        let deadline = Instant::now() + Duration::from_secs(45);
        loop {
            if Instant::now() > deadline { return Err(format!("CDP 调用超时：{}", method)); }
            match self.ws.read() {
                Ok(Message::Text(t)) => {
                    if let Ok(v) = serde_json::from_str::<Value>(&t) {
                        if v.get("id").and_then(|x| x.as_i64()) == Some(id) {
                            if let Some(err) = v.get("error") { return Err(format!("CDP {} 错误：{}", method, err)); }
                            return Ok(v.get("result").cloned().unwrap_or(Value::Null));
                        }
                    }
                }
                Ok(Message::Close(_)) => return Err("登录浏览器调试连接已关闭".into()),
                Ok(_) => {}
                Err(tungstenite::Error::Io(e)) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => continue,
                Err(e) => return Err(format!("CDP 读取失败：{}", e)),
            }
        }
    }
    fn eval(&mut self, js: &str, await_promise: bool) -> Result<Value, String> {
        let res = self.call("Runtime.evaluate", json!({"expression": js, "returnByValue": true, "awaitPromise": await_promise, "userGesture": true}))?;
        if let Some(ex) = res.get("exceptionDetails") {
            return Err(format!("页面脚本异常：{}", ex.get("text").and_then(|x| x.as_str()).unwrap_or("")));
        }
        Ok(res.pointer("/result/value").cloned().unwrap_or(Value::Null))
    }
}

/// 打开独立登录浏览器（后台运行，不阻塞）。返回会话 key。
pub fn start_login(handle: &DockHandle, name: &str) -> Result<LoginSession, String> {
    let exe = crate::canvas::cdp::find_chromium().ok_or_else(|| "未找到 Chrome、Edge 或 Chromium。请安装其中一个浏览器，或通过 DOUBAO_CHROME 指定浏览器。".to_string())?;
    let port = free_port();
    let profile = std::env::temp_dir().join(store::new_id("doubao-dock-login"));
    let _ = fs::create_dir_all(&profile);
    let base = base_url(handle);
    let url = format!("{}/chat/", base);
    let mut cmd = Command::new(&exe);
    cmd.arg(format!("--remote-debugging-port={}", port))
        .arg("--remote-allow-origins=*")
        .arg(format!("--user-data-dir={}", profile.display()))
        .arg("--no-first-run")
        .arg("--no-default-browser-check")
        .arg("--disable-sync")
        .arg("--window-size=1280,900")
        .arg("--lang=zh-CN")
        .arg(&url)
        .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    cmd.spawn().map_err(|e| format!("启动登录浏览器失败：{}", e))?;
    let key = store::new_id("login");
    let s = LoginSession { key: key.clone(), name: name.trim().to_string(), port, profile, base_url: base };
    sessions().lock().unwrap().insert(key.clone(), s.clone());
    Ok(s)
}

pub fn get_session(key: &str) -> Option<LoginSession> { sessions().lock().unwrap().get(key).cloned() }

pub struct Captured {
    pub cookie: String,
    pub ua: String,
    pub sec_chua: String,
    pub referer: String,
    pub query: BTreeMap<String, String>,
    pub user_id: String,
    pub nickname: String,
}

fn cookie_host_matches(domain: &str, base: &str) -> bool {
    let host = base.split("://").nth(1).unwrap_or("").split('/').next().unwrap_or("").split(':').next().unwrap_or("");
    let d = domain.trim_start_matches('.').to_lowercase();
    if host == "127.0.0.1" || host == "localhost" { return d == host || d == "localhost"; }
    d == "doubao.com" || d == "www.doubao.com" || (host.ends_with(".doubao.com") && d == host)
}

/// 从登录窗口采集会话 Cookie、请求身份与账号信息。用户尚未发送工作消息时返回可读提示。
pub fn capture_login(session: &LoginSession) -> Result<Captured, String> {
    let mut ws = Ws::connect(session.port, &session.base_url)?;
    // 等待页面就绪
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let ready = ws.eval("document.readyState==='complete'||document.readyState==='interactive'", false).ok().and_then(|v| v.as_bool()).unwrap_or(false);
        if ready { break; }
        if Instant::now() > deadline { return Err("豆包官方页面尚未就绪，请检查登录窗口网络后重试。".into()); }
        std::thread::sleep(Duration::from_millis(300));
    }
    let cookies_val = ws.call("Storage.getCookies", json!({})).or_else(|_| ws.call("Network.getAllCookies", json!({})))?;
    let rows = cookies_val.get("cookies").and_then(|x| x.as_array()).cloned().unwrap_or_default();
    let mut cookies: Vec<(String, String, String)> = Vec::new();
    for row in rows {
        let domain = row.get("domain").and_then(|x| x.as_str()).unwrap_or("").to_string();
        if !cookie_host_matches(&domain, &session.base_url) { continue; }
        let name = row.get("name").and_then(|x| x.as_str()).unwrap_or("");
        let value = row.get("value").and_then(|x| x.as_str()).unwrap_or("");
        if name.is_empty() || value.contains(';') || value.contains('\n') { continue; }
        let exp = row.get("expires").and_then(|x| x.as_f64()).unwrap_or(-1.0);
        if exp > 0.0 && exp * 1000.0 < chrono::Utc::now().timestamp_millis() as f64 { continue; }
        cookies.push((name.to_string(), value.to_string(), domain));
    }
    cookies.sort_by(|a, b| b.2.len().cmp(&a.2.len()));
    let mut cmap: BTreeMap<String, String> = BTreeMap::new();
    for (n, v, _) in &cookies { cmap.entry(n.clone()).or_insert(v.clone()); }
    if !cmap.contains_key("sessionid") {
        return Err("尚未检测到豆包登录会话，请先在登录窗口完成扫码/手机号登录。".into());
    }
    let cookie = cmap.iter().map(|(k, v)| format!("{}={}", k, v)).collect::<Vec<_>>().join("; ");
    let js = r#"(()=>{const a=performance.getEntriesByType('resource').map(e=>e.name||'');return {res:a,ua:navigator.userAgent||'',href:location.href,origin:location.origin,sec:(navigator.userAgentData&&navigator.userAgentData.brands)?navigator.userAgentData.brands.map(b=>'"'+b.brand+'";v="'+b.version+'"').join(', '):''};})()"#;
    let page = ws.eval(js, false)?;
    let ua = page.get("ua").and_then(|x| x.as_str()).unwrap_or("").to_string();
    let sec = page.get("sec").and_then(|x| x.as_str()).unwrap_or("").to_string();
    let href = page.get("href").and_then(|x| x.as_str()).unwrap_or("").to_string();
    let origin = page.get("origin").and_then(|x| x.as_str()).unwrap_or("").to_string();
    let mut resources: Vec<String> = page.get("res").and_then(|x| x.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(|s| s.to_string())).collect()).unwrap_or_default();
    resources.push(href.clone());
    // 选取优先级：/chat/completion 3 > /alice/ 2 > 带 device_id 1
    let mut best: Option<(i32, BTreeMap<String, String>, String)> = None;
    for u in &resources {
        if !origin.is_empty() && !u.starts_with(&origin) { continue; }
        let Some(q) = super::client::identity_query_from_url(u) else { continue };
        let pri = if u.contains("/chat/completion") { 3 } else if u.contains("/alice/") { 2 } else { 1 };
        if best.as_ref().map(|(p, _, _)| pri > *p).unwrap_or(true) {
            let referer = u.split('?').next().unwrap_or(&href).to_string();
            best = Some((pri, q, if u.contains("/chat/") || u.contains("/alice/") { format!("{}/chat/", origin) } else { referer }));
        }
    }
    let Some((_, query, referer)) = best else {
        return Err("已检测到登录会话，但仍需工作模式请求参数：请在登录窗口切到「工作」并手动发送任意一条消息，然后再点「完成登录」（本软件不会自动发送）。".into());
    };
    // 在页面上下文中核验身份（带页面自身 Cookie）
    let idjs = r#"(async()=>{try{const r=await fetch('/passport/account/info/v2/?aid=497858&device_platform=web',{credentials:'include'});const j=await r.json();const d=j.data||{};return {ok:true,uid:String(d.user_id_str||d.user_id||d.uid||''),name:String(d.name||d.nickname||d.screen_name||'')}}catch(e){return {ok:false}}})()"#;
    let idv = ws.eval(idjs, true).unwrap_or(Value::Null);
    let mut uid = idv.get("uid").and_then(|x| x.as_str()).unwrap_or("").to_string();
    let mut nickname = idv.get("name").and_then(|x| x.as_str()).unwrap_or("").to_string();
    if uid.is_empty() && nickname.is_empty() {
        if let Ok((u2, n2)) = page_identity_direct(&session.base_url, &cookie, &ua, &format!("{}/chat/", origin)) { uid = u2; nickname = n2; }
    }
    if uid.is_empty() && nickname.is_empty() {
        return Err("豆包未认可当前登录会话，请重新登录后再试。".into());
    }
    Ok(Captured { cookie, ua: if ua.is_empty() { super::client::DEFAULT_UA.to_string() } else { ua }, sec_chua: sec, referer: format!("{}/chat/", origin), query, user_id: uid, nickname })
}

/// 完成登录并保存账号（再次登录同一用户会更新已有会话）。
pub fn finish_login(handle: &DockHandle, session: &LoginSession) -> Result<DockAccount, String> {
    let cap = capture_login(session)?;
    let acc = handle.add_account_from_session(&session.name, &cap.cookie, &cap.ua, &cap.sec_chua, &cap.referer, cap.query, &cap.user_id, &cap.nickname, "doubao");
    handle.add_activity("account", "success", "浏览器登录", &acc, &format!("登录成功（用户 {}）", if cap.user_id.is_empty() { "已连接" } else { &cap.user_id }), "", "", None);
    close_login(session);
    sessions().lock().unwrap().remove(&session.key);
    Ok(acc)
}

pub fn cancel_login(session: &LoginSession) {
    close_login(session);
    sessions().lock().unwrap().remove(&session.key);
}

pub fn close_login(session: &LoginSession) {
    if let Ok(mut ws) = Ws::connect(session.port, &session.base_url) { let _ = ws.call("Browser.close", json!({})); }
    let pat = format!("--user-data-dir={}", session.profile.display());
    let _ = Command::new("sh").arg("-c").arg(format!("ps -eo pid,args | grep -F -- '{}' | grep -v grep | awk '{{print $1}}' | xargs -r kill", pat.replace('\'', "'\\''"))).status();
    std::thread::sleep(Duration::from_millis(500));
    let _ = fs::remove_dir_all(&session.profile);
}

/// 命令行导入已有会话（cookie + query），先做身份核验再保存。
pub fn import_session(handle: &DockHandle, name: &str, cookie: &str, query_raw: &str, ua: &str, sec_chua: &str, platform: &str) -> Result<DockAccount, DockError> {
    if cookie.trim().is_empty() { return Err(DockError::new("MISSING_CREDENTIAL", "缺少 cookie", 400)); }
    if !cookie.contains("sessionid=") { return Err(DockError::new("MISSING_CREDENTIAL", "登录会话缺少 sessionid，请重新登录。", 401)); }
    if cookie.contains('\n') || cookie.contains('\r') || ua.contains('\n') { return Err(DockError::new("INVALID_CONFIG", "会话请求头格式无效。", 400)); }
    let query = protocol::sanitize_query(query_raw);
    let base = base_url(handle);
    let ua_use = if ua.trim().is_empty() { super::client::DEFAULT_UA } else { ua.trim() };
    let (uid, nickname) = page_identity_direct(&base, cookie, ua_use, &format!("{}/chat/", base)).map_err(|e| {
        if e.code == "AUTH" { e } else { DockError::new("AUTH", &e.message, e.status) }
    })?;
    let acc = handle.add_account_from_session(name, cookie.trim(), ua_use, sec_chua.trim(), &format!("{}/chat/", base), query, &uid, &nickname, if platform.is_empty() { "doubao" } else { platform });
    handle.add_activity("account", "success", "导入账号", &acc, &format!("身份核验通过（用户 {}）", uid), "", "", None);
    Ok(acc)
}

/// 备份导入：在临时浏览器页面通过只读请求核验 cookie 身份后合入。这里用原生请求核验（不读取本地浏览器数据）。
pub fn import_backup(handle: &DockHandle, backup: &Value) -> Result<Vec<(String, String)>, String> {
    let entries = store::parse_backup(backup)?;
    let base = base_url(handle);
    let mut out = Vec::new();
    for (label, m) in entries {
        let cookie = m.get("cookie").cloned().unwrap_or_default();
        let ua = m.get("ua").cloned().unwrap_or_default();
        let query = m.get("query").cloned().unwrap_or_default();
        let sec = m.get("sec").cloned().unwrap_or_default();
        match import_session(handle, &label, &cookie, &query, &ua, &sec, "doubao") {
            Ok(a) => out.push((label, format!("已导入（用户 {}）", if a.user_id.is_empty() { "已核验" } else { &a.user_id }))),
            Err(e) => out.push((label, format!("导入失败：[{}] {}", e.code, e.message))),
        }
    }
    Ok(out)
}

pub fn bridge_diag(handle: &DockHandle) -> bridge::BridgeDiagnosis {
    let (port, base) = { let d = handle.data.lock().unwrap(); (d.settings.bridge_port, if d.settings.base_url.trim().is_empty() { store::DEFAULT_BASE_URL.to_string() } else { d.settings.base_url.clone() }) };
    bridge::diagnose(port, &base)
}

pub fn profile_exists(p: &Path) -> bool { p.exists() }
