//! 本地 OpenAI 风格服务：复刻上游 FastAPI `POST /v1/completions` 的请求/响应语义，
//! 纯 std::net 实现，不依赖 Python/FastAPI。
use crate::model::{Config, Message};
use crate::prompt::parse_npc_reply;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub struct ServerHandle {
    pub port: u16,
    pub cfg: Arc<Mutex<Config>>,
    pub history: Arc<Mutex<Vec<Message>>>,
    pub log: Arc<Mutex<Vec<String>>>,
    pub requests: Arc<AtomicU32>,
    stop: Arc<AtomicBool>,
}

impl ServerHandle {
    pub fn stop(&self) { self.stop.store(true, Ordering::Relaxed); }
    pub fn log_lines(&self) -> Vec<String> { self.log.lock().map(|v| v.clone()).unwrap_or_default() }
    pub fn push_log(&self, line: &str) {
        if let Ok(mut l) = self.log.lock() {
            l.push(line.to_string());
            if l.len() > 200 { let n = l.len() - 200; l.drain(0..n); }
        }
    }
    pub fn turn_count(&self) -> usize {
        self.history.lock().map(|h| h.iter().filter(|m| m.role == "assistant").count()).unwrap_or(0)
    }
    pub fn snapshot(&self) -> Vec<Message> { self.history.lock().map(|h| h.clone()).unwrap_or_default() }
    pub fn reset_history(&self) {
        if let Ok(mut h) = self.history.lock() {
            let sys = self.cfg.lock().map(|c| c.system_prompt.clone()).unwrap_or_else(|_| crate::model::DEFAULT_SYSTEM_PROMPT.to_string());
            *h = vec![Message { role: "system".into(), content: sys }];
        }
        self.push_log("对话历史已重置（仅保留 system_prompt）");
    }
    pub fn update_config(&self, new_cfg: Config) {
        if let Ok(mut c) = self.cfg.lock() {
            // 若 system_prompt 变化，重置历史以匹配上游「注入一次」语义
            let prompt_changed = c.system_prompt != new_cfg.system_prompt;
            *c = new_cfg;
            if prompt_changed {
                if let Ok(mut h) = self.history.lock() {
                    *h = vec![Message { role: "system".into(), content: c.system_prompt.clone() }];
                }
            }
        }
    }
}

impl Drop for ServerHandle { fn drop(&mut self) { self.stop(); } }

fn respond(stream: &mut TcpStream, status: &str, content_type: &str, body: &str) {
    let head = format!(
        "HTTP/1.1 {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nAccess-Control-Allow-Origin: *\r\nAccess-Control-Allow-Headers: Content-Type\r\nAccess-Control-Allow-Methods: GET, POST, OPTIONS\r\nConnection: close\r\n\r\n",
        status, content_type, body.as_bytes().len()
    );
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(body.as_bytes());
    let _ = stream.flush();
}

fn find_header_end(buf: &[u8]) -> Option<usize> {
    buf.windows(4).position(|w| w == b"\r\n\r\n")
}

fn read_request(stream: &mut TcpStream) -> Result<(String, String, String), String> {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
    let mut buf = Vec::new();
    let mut tmp = [0u8; 4096];
    let header_end;
    loop {
        let n = stream.read(&mut tmp).map_err(|e| e.to_string())?;
        if n == 0 { return Err("empty request".into()); }
        buf.extend_from_slice(&tmp[..n]);
        if buf.len() > 2 * 1024 * 1024 { return Err("request too large".into()); }
        if let Some(pos) = find_header_end(&buf) { header_end = pos; break; }
    }
    let head = String::from_utf8_lossy(&buf[..header_end]).to_string();
    let mut lines = head.split("\r\n");
    let first = lines.next().unwrap_or("");
    let mut parts = first.split_whitespace();
    let method = parts.next().unwrap_or("").to_string();
    let path = parts.next().unwrap_or("/").split('?').next().unwrap_or("/").to_string();
    let mut content_length = 0usize;
    for l in lines {
        if let Some((k, v)) = l.split_once(':') {
            if k.trim().eq_ignore_ascii_case("content-length") { content_length = v.trim().parse().unwrap_or(0); }
        }
    }
    if content_length > 2 * 1024 * 1024 { return Err("request body too large".into()); }
    let mut body = buf[header_end + 4..].to_vec();
    while body.len() < content_length {
        let n = stream.read(&mut tmp).map_err(|e| e.to_string())?;
        if n == 0 { break; }
        body.extend_from_slice(&tmp[..n]);
    }
    if body.len() > content_length { body.truncate(content_length); }
    Ok((method, path, String::from_utf8_lossy(&body).to_string()))
}

pub fn start(mut cfg: Config, port: u16) -> Result<ServerHandle, String> {
    let listener = TcpListener::bind(("127.0.0.1", port)).map_err(|e| format!("端口 {} 绑定失败：{}", port, e))?;
    let actual_port = listener.local_addr().map(|a| a.port()).unwrap_or(port);
    listener.set_nonblocking(true).map_err(|e| e.to_string())?;
    cfg.port = actual_port;
    let cfg = Arc::new(Mutex::new(cfg));
    let prompt = cfg.lock().map(|c| c.system_prompt.clone()).unwrap_or_default();
    let history = Arc::new(Mutex::new(vec![Message { role: "system".into(), content: prompt }]));
    let log = Arc::new(Mutex::new(Vec::<String>::new()));
    let requests = Arc::new(AtomicU32::new(0));
    let stop = Arc::new(AtomicBool::new(false));
    let handle = ServerHandle { port: actual_port, cfg: cfg.clone(), history: history.clone(), log: log.clone(), requests: requests.clone(), stop: stop.clone() };
    handle.push_log(&format!("本地兼容服务已启动：http://127.0.0.1:{}/v1/completions", actual_port));
    let st = stop.clone();
    let _ = std::thread::Builder::new().name("rmmz-npc-api".into()).spawn(move || {
        while !st.load(Ordering::Relaxed) {
            match listener.accept() {
                Ok((mut stream, _addr)) => {
                    let _ = stream.set_nonblocking(false);
                    let _ = stream.set_write_timeout(Some(Duration::from_secs(15)));
                    let (method, path, body) = match read_request(&mut stream) {
                        Ok(x) => x,
                        Err(_) => continue,
                    };
                    handle_conn(&mut stream, &method, &path, &body, &cfg, &history, &log, &requests);
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => std::thread::sleep(Duration::from_millis(40)),
                Err(_) => std::thread::sleep(Duration::from_millis(100)),
            }
        }
    });
    Ok(handle)
}

fn handle_conn(stream: &mut TcpStream, method: &str, path: &str, body: &str, cfg: &Arc<Mutex<Config>>, history: &Arc<Mutex<Vec<Message>>>, log: &Arc<Mutex<Vec<String>>>, requests: &Arc<AtomicU32>) {
    let push_log = |line: String| { if let Ok(mut l) = log.lock() { l.push(line); if l.len() > 200 { let n = l.len() - 200; l.drain(0..n); } } };
    if method == "OPTIONS" { respond(stream, "204 No Content", "text/plain", ""); return; }
    match (method, path) {
        ("GET", "/health") => {
            let c = cfg.lock().map(|x| x.clone()).unwrap_or_default();
            let j = json!({"ok": true, "service": "rmmz-npc-native", "port": c.port, "provider": c.provider, "model": c.model}).to_string();
            respond(stream, "200 OK", "application/json", &j);
        }
        ("GET", "/api/state") => {
            let hist = history.lock().map(|h| h.clone()).unwrap_or_default();
            let c = cfg.lock().map(|x| x.clone()).unwrap_or_default();
            let pending = requests.load(Ordering::Relaxed);
            let j = json!({"history": hist, "turns": hist.iter().filter(|m| m.role == "assistant").count(), "provider": c.provider, "model": c.model, "requests": pending}).to_string();
            respond(stream, "200 OK", "application/json", &j);
        }
        ("POST", "/api/reset") => {
            let c = cfg.lock().map(|x| x.clone()).unwrap_or_default();
            if let Ok(mut h) = history.lock() { *h = vec![Message { role: "system".into(), content: c.system_prompt.clone() }]; }
            requests.store(0, Ordering::Relaxed);
            push_log("对话历史已重置（仅保留 system_prompt）".into());
            respond(stream, "200 OK", "application/json", r#"{"ok":true}"#);
        }
        ("POST", "/v1/completions") => {
            let val: Value = match serde_json::from_str(body) { Ok(v) => v, Err(_) => { respond(stream, "400 Bad Request", "application/json", r#"{"error":"invalid json body"}"#); return; } };
            let content = val.get("content").and_then(|x| x.as_str()).unwrap_or("").trim().to_string();
            if content.is_empty() { respond(stream, "400 Bad Request", "application/json", r#"{"error":"content is required"}"#); return; }
            let c = cfg.lock().map(|x| x.clone()).unwrap_or_default();
            requests.fetch_add(1, Ordering::Relaxed);
            push_log(format!("POST /v1/completions · [{}] {}", c.provider, content.chars().take(60).collect::<String>()));
            {
                if let Ok(mut h) = history.lock() { h.push(Message { role: "user".into(), content: content.clone() }); }
            }
            let msgs = history.lock().map(|h| h.clone()).unwrap_or_default();
            match crate::provider::chat(&c, &msgs) {
                Ok(reply_text) => {
                    if let Ok(mut h) = history.lock() { h.push(Message { role: "assistant".into(), content: reply_text.clone() }); }
                    let parsed = parse_npc_reply(&reply_text);
                    push_log(format!("200 OK · response=\"{}\"{}", parsed.response.chars().take(40).collect::<String>(), if parsed.has_action() { format!(" next_action={:?}", parsed.next_action) } else { String::new() }));
                    // 复刻 FastAPI 返回 Python str：JSON 字符串字面量（插件 response.json() 得到字符串后再 JSON.parse）
                    let wire = serde_json::to_string(&reply_text).unwrap_or_else(|_| "\"\"".into());
                    respond(stream, "200 OK", "application/json", &wire);
                }
                Err(e) => {
                    if let Ok(mut h) = history.lock() { h.pop(); }
                    push_log(format!("502 Bad Gateway · {}", e));
                    let msg = serde_json::to_string(&e).unwrap_or_else(|_| "\"provider error\"".into());
                    respond(stream, "502 Bad Gateway", "application/json", &msg);
                }
            }
        }
        _ => respond(stream, "404 Not Found", "application/json", r#"{"error":"not found"}"#),
    }
}
