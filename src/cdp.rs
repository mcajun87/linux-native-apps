//! Chrome DevTools Protocol 驱动（纯 Rust 移植自 cdp.js）。
//! 负责：/json/list、最小 WebSocket 客户端、Runtime.evaluate、真实鼠标点击、
//! 通用按钮扫描 + openers 链 + closed-shadow 气泡（bubble）+ localStorage 兜底（lsKey）。

use base64::Engine;
use serde_json::{json, Value};
use std::collections::HashSet;
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

static RAND_CTR: AtomicU64 = AtomicU64::new(1);

#[derive(Clone, Debug, Default)]
pub struct Target {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub url: String,
    pub ws_url: String,
}

fn rand_bytes(n: usize) -> Vec<u8> {
    let t = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos() as u64;
    let c = RAND_CTR.fetch_add(1, Ordering::Relaxed);
    let mut x = t ^ (c.wrapping_mul(0x9E3779B97F4A7C15)) ^ ((std::process::id() as u64) << 17);
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        x ^= x << 13; x ^= x >> 7; x ^= x << 17;
        out.push((x & 0xff) as u8);
    }
    out
}

// ---------------- 极简 HTTP（仅访问本机调试端口） ----------------

fn decode_chunked(mut body: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    loop {
        let Some(pos) = body.windows(2).position(|w| w == b"\r\n") else { break; };
        let line = String::from_utf8_lossy(&body[..pos]);
        let size_str = line.split(';').next().unwrap_or("").trim();
        let Ok(size) = usize::from_str_radix(size_str, 16) else { break; };
        body = &body[pos + 2..];
        if size == 0 { break; }
        if body.len() < size { break; }
        out.extend_from_slice(&body[..size]);
        body = &body[(size + 2).min(body.len())..];
    }
    out
}

fn http_get(port: u16, path: &str) -> Result<String, String> {
    let addr = ("127.0.0.1", port).to_socket_addrs().map_err(|e| e.to_string())?.next().ok_or("无法解析 127.0.0.1")?;
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_secs(2)).map_err(|e| format!("fetch failed: {}", e))?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));
    let req = format!("GET {} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nConnection: close\r\n\r\n", path, port);
    stream.write_all(req.as_bytes()).map_err(|e| e.to_string())?;
    let mut buf = Vec::new();
    stream.read_to_end(&mut buf).map_err(|e| e.to_string())?;
    let split = buf.windows(4).position(|w| w == b"\r\n\r\n").ok_or("HTTP 响应格式错误")?;
    let head = String::from_utf8_lossy(&buf[..split]).to_string();
    if !head.lines().next().map(|l| l.contains(" 200")).unwrap_or(false) {
        return Err(format!("HTTP 非 200: {}", head.lines().next().unwrap_or("")));
    }
    let body = &buf[split + 4..];
    if head.to_lowercase().contains("transfer-encoding: chunked") {
        Ok(String::from_utf8_lossy(&decode_chunked(body)).to_string())
    } else {
        Ok(String::from_utf8_lossy(body).to_string())
    }
}

pub fn port_up(port: u16) -> bool {
    if port == 0 { return false; }
    match http_get(port, "/json/version") { Ok(s) => s.contains("Browser") || s.contains("webSocketDebuggerUrl"), Err(_) => false }
}

pub fn list_targets(port: u16) -> Result<Vec<Target>, String> {
    let raw = http_get(port, "/json/list")?;
    let arr: Value = serde_json::from_str(&raw).map_err(|e| format!("json/list 解析失败: {}", e))?;
    let mut out = Vec::new();
    if let Some(items) = arr.as_array() {
        for v in items {
            out.push(Target {
                id: v.get("id").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                kind: v.get("type").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                title: v.get("title").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                url: v.get("url").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                ws_url: v.get("webSocketDebuggerUrl").and_then(|x| x.as_str()).unwrap_or("").to_string(),
            });
        }
    }
    Ok(out)
}

// ---------------- 极简 WebSocket 客户端 ----------------

struct WsClient {
    stream: TcpStream,
}

impl WsClient {
    fn connect(url: &str) -> Result<Self, String> {
        let rest = url.strip_prefix("ws://").ok_or("不支持的 WebSocket 地址")?;
        let (hostport, path) = match rest.find('/') {
            Some(i) => (&rest[..i], &rest[i..]),
            None => (rest, "/"),
        };
        let addr = hostport.to_socket_addrs().map_err(|e| e.to_string())?.next().ok_or("无法解析 ws 地址")?;
        let mut stream = TcpStream::connect_timeout(&addr, Duration::from_secs(8)).map_err(|_| "ws 连接超时".to_string())?;
        let _ = stream.set_read_timeout(Some(Duration::from_secs(8)));
        let _ = stream.set_write_timeout(Some(Duration::from_secs(8)));
        let key = base64::engine::general_purpose::STANDARD.encode(rand_bytes(16));
        let req = format!(
            "GET {} HTTP/1.1\r\nHost: {}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: {}\r\nSec-WebSocket-Version: 13\r\n\r\n",
            path, hostport, key
        );
        stream.write_all(req.as_bytes()).map_err(|e| e.to_string())?;
        let mut buf = Vec::new();
        let mut b = [0u8; 1];
        loop {
            let n = stream.read(&mut b).map_err(|e| e.to_string())?;
            if n == 0 { break; }
            buf.push(b[0]);
            if buf.ends_with(b"\r\n\r\n") { break; }
            if buf.len() > 16384 { break; }
        }
        let head = String::from_utf8_lossy(&buf);
        if !head.lines().next().map(|l| l.contains(" 101")).unwrap_or(false) {
            return Err("ws 握手失败".into());
        }
        Ok(Self { stream })
    }

    fn write_frame(&mut self, opcode: u8, payload: &[u8]) -> Result<(), String> {
        let mut out = Vec::with_capacity(payload.len() + 14);
        out.push(0x80 | (opcode & 0x0f));
        let len = payload.len();
        if len < 126 {
            out.push(0x80 | len as u8);
        } else if len <= 65535 {
            out.push(0x80 | 126);
            out.extend_from_slice(&(len as u16).to_be_bytes());
        } else {
            out.push(0x80 | 127);
            out.extend_from_slice(&(len as u64).to_be_bytes());
        }
        let mask = rand_bytes(4);
        out.extend_from_slice(&mask);
        for (i, byte) in payload.iter().enumerate() {
            out.push(byte ^ mask[i % 4]);
        }
        self.stream.write_all(&out).map_err(|e| format!("ws write: {}", e))?;
        self.stream.flush().map_err(|e| e.to_string())
    }

    fn read_frame(&mut self) -> Result<(bool, u8, Vec<u8>), String> {
        let mut h = [0u8; 2];
        self.stream.read_exact(&mut h).map_err(|e| e.to_string())?;
        let fin = (h[0] & 0x80) != 0;
        let opcode = h[0] & 0x0f;
        let masked = (h[1] & 0x80) != 0;
        let mut len = (h[1] & 0x7f) as u64;
        if len == 126 {
            let mut ext = [0u8; 2];
            self.stream.read_exact(&mut ext).map_err(|e| e.to_string())?;
            len = u16::from_be_bytes(ext) as u64;
        } else if len == 127 {
            let mut ext = [0u8; 8];
            self.stream.read_exact(&mut ext).map_err(|e| e.to_string())?;
            len = u64::from_be_bytes(ext);
        }
        if len > 64 * 1024 * 1024 { return Err("ws frame too large".into()); }
        let mut mask = [0u8; 4];
        if masked { self.stream.read_exact(&mut mask).map_err(|e| e.to_string())?; }
        let mut payload = vec![0u8; len as usize];
        self.stream.read_exact(&mut payload).map_err(|e| e.to_string())?;
        if masked { for (i, b) in payload.iter_mut().enumerate() { *b ^= mask[i % 4]; } }
        Ok((fin, opcode, payload))
    }

    fn send(&mut self, id: u64, method: &str, params: Value, timeout: Duration) -> Result<Value, String> {
        let msg = json!({"id": id, "method": method, "params": params});
        let _ = self.stream.set_read_timeout(Some(timeout));
        self.write_frame(0x1, msg.to_string().as_bytes())?;
        let start = Instant::now();
        let mut text_buf: Vec<u8> = Vec::new();
        loop {
            let remaining = timeout.saturating_sub(start.elapsed());
            if remaining.as_millis() < 50 { return Err(format!("timeout {}", method)); }
            let _ = self.stream.set_read_timeout(Some(remaining));
            let (fin, opcode, payload) = match self.read_frame() {
                Ok(v) => v,
                Err(e) => {
                    let low = e.to_lowercase();
                    if low.contains("would block") || low.contains("timed out") || low.contains("timeout") {
                        return Err(format!("timeout {}", method));
                    }
                    return Err(e);
                }
            };
            match opcode {
                0x9 => { let _ = self.write_frame(0xA, &payload); continue; }
                0x8 => return Err("ws closed".into()),
                0x1 | 0x2 => {
                    text_buf.clear();
                    text_buf.extend_from_slice(&payload);
                    if !fin { continue; }
                }
                0x0 => {
                    text_buf.extend_from_slice(&payload);
                    if !fin { continue; }
                }
                _ => continue,
            }
            let text = String::from_utf8_lossy(&text_buf);
            let Ok(v) = serde_json::from_str::<Value>(&text) else { continue; };
            if v.get("id").and_then(|x| x.as_u64()) == Some(id) {
                if let Some(err) = v.get("error") {
                    return Err(err.to_string());
                }
                return Ok(v.get("result").cloned().unwrap_or(Value::Null));
            }
            // 其它事件（如 Runtime.consoleAPICalled）忽略
        }
    }

    fn evaluate(&mut self, code: &str, timeout: Duration) -> Result<Value, String> {
        let wrapped = format!("(async () => {{ {} }})()", code);
        let r = self.send(1, "Runtime.evaluate", json!({
            "expression": wrapped, "awaitPromise": true, "returnByValue": true, "userGesture": true
        }), timeout)?;
        if let Some(ex) = r.get("exceptionDetails") {
            let desc = ex.get("exception").and_then(|e| e.get("description")).and_then(|x| x.as_str())
                .or_else(|| ex.get("text").and_then(|x| x.as_str())).unwrap_or("exception");
            return Err(format!("JS: {}", desc));
        }
        Ok(r.get("result").and_then(|x| x.get("value")).cloned().unwrap_or(Value::Null))
    }

    fn real_click(&mut self, x: f64, y: f64) -> Result<(), String> {
        let base = json!({"x": x, "y": y, "button": "left", "clickCount": 1, "modifiers": 0});
        let mut mv = json!({"x": x, "y": y, "button": "none", "modifiers": 0});
        self.send(2, "Input.dispatchMouseEvent", {
            let mut m = mv.take();
            m["type"] = json!("mouseMoved"); m
        }, Duration::from_secs(20))?;
        thread::sleep(Duration::from_millis(60));
        let mut pressed = base.clone();
        pressed["type"] = json!("mousePressed"); pressed["buttons"] = json!(1);
        self.send(3, "Input.dispatchMouseEvent", pressed, Duration::from_secs(20))?;
        thread::sleep(Duration::from_millis(80));
        let mut released = base;
        released["type"] = json!("mouseReleased"); released["buttons"] = json!(0);
        self.send(4, "Input.dispatchMouseEvent", released, Duration::from_secs(20))?;
        Ok(())
    }
}

// ---------------- 注入脚本（与 cdp.js 一致） ----------------

const BUBBLE_JS: &str = r#"return JSON.stringify({ has: !!document.querySelector('.daily-checkin'), last: localStorage.getItem('pcfc.lastClaimBjDay'), day: String(Math.floor((Date.now()+8*3600000)/86400000)) })"#;

const LS_DONE_JS_TPL: &str = r#"
const v = localStorage.getItem(__KEY__);
let vals = [];
if (v) { try { const o = JSON.parse(v); vals = Object.values(o).map(String); } catch { vals = [v]; } }
const today = new Intl.DateTimeFormat('en-CA', { timeZone: 'Asia/Shanghai', year: 'numeric', month: '2-digit', day: '2-digit' }).format(new Date());
return JSON.stringify({ today, vals, has: vals.includes(today) });
"#;

const SCAN_JS_TPL: &str = r#"
const L = __LABELS__;
const oi = __OI__;
const TAGS = ['BUTTON', 'A', 'INPUT', 'LABEL', 'SUMMARY'];
const ROLES = ['button', 'link', 'menuitem', 'menuitemcheckbox', 'menuitemradio', 'tab', 'option', 'checkbox', 'radio', 'switch', 'treeitem'];
const iv = (e, aria) => {
  if (aria) return true;
  if (TAGS.includes(e.tagName)) return true;
  if (ROLES.includes((e.getAttribute('role') || '').toLowerCase())) return true;
  return /button|action-label|action-item|menu-item/.test(String(e.getAttribute('class') || '').toLowerCase());
};
const els = [];
for (const e of document.querySelectorAll('*')) {
  let aria = false;
  let t = Array.from(e.childNodes).filter(n => n.nodeType === 3).map(n => n.textContent).join('').replace(/\s+/g, ' ').trim();
  if (!t) {
    const kids = e.children.length;
    t = (e.textContent || '').replace(/\s+/g, ' ').trim();
    if (kids && t) continue;
    if (!t) { t = (e.getAttribute('aria-label') || e.getAttribute('title') || '').replace(/\s+/g, ' ').trim(); aria = !!t; }
  }
  if (!t || t.length > 32) continue;
  const r = e.getBoundingClientRect();
  if (r.width < 10 || r.height < 6) continue;
  els.push({ t, x: Math.round(r.x + r.width / 2), y: Math.round(r.y + r.height / 2), a: r.width * r.height, iv: iv(e, aria) });
}
const doneHit = els.find(e => (L.done || []).some(d => e.t.includes(d)));
if (doneHit) return JSON.stringify({ s: 'DONE', t: doneHit.t });
const lc = (s) => String(s).toLowerCase();
let acts = els.filter(e => (L.actions || []).some(a => e.t === a || lc(e.t) === lc(a)));
if (!acts.length) acts = els.filter(e => e.iv && e.t.length <= 24 && (L.actions || []).some(a => lc(e.t).includes(lc(a))));
if (!acts.length) {
  const opt = (L.openers || [])[oi];
  const ops = opt ? els.filter(e => e.iv && e.t.toLowerCase().includes(String(opt).toLowerCase())) : [];
  if (!ops.length) return JSON.stringify({ s: 'NOTFOUND' });
  ops.sort((x, y) => x.a - y.a);
  return JSON.stringify({ s: 'OPENER', t: ops[0].t, x: ops[0].x, y: ops[0].y, n: ops.length });
}
acts.sort((x, y) => x.a - y.a);
return JSON.stringify({ s: 'FOUND', t: acts[0].t, x: acts[0].x, y: acts[0].y, n: acts.length });
"#;

fn ls_done_js(key: &str) -> String {
    let k = serde_json::to_string(key).unwrap_or_else(|_| "\"\"".into());
    LS_DONE_JS_TPL.replace("__KEY__", &k)
}
fn scan_js(labels: &Value, oi: usize) -> String {
    let l = serde_json::to_string(labels).unwrap_or_else(|_| "{}".into());
    SCAN_JS_TPL.replace("__LABELS__", &l).replace("__OI__", &oi.to_string())
}

fn strip_tags(html: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    for c in html.chars() {
        match c {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(c),
            _ => {}
        }
    }
    out.trim().to_string()
}

// ---------------- WorkBuddy closed-shadow 气泡 ----------------

fn walk_nodes(n: &Value, els: &mut Vec<Value>) {
    if n.get("nodeId").and_then(|x| x.as_u64()).is_some() {
        let nm = n.get("nodeName").and_then(|x| x.as_str()).unwrap_or("");
        if nm == "BUTTON" || nm == "DIV" { els.push(n.clone()); }
    }
    if let Some(ch) = n.get("children").and_then(|x| x.as_array()) {
        for c in ch { walk_nodes(c, els); }
    }
    if let Some(sr) = n.get("shadowRoots").and_then(|x| x.as_array()) {
        for c in sr { walk_nodes(c, els); }
    }
}

fn attr(n: &Value, k: &str) -> String {
    if let Some(a) = n.get("attributes").and_then(|x| x.as_array()) {
        let mut i = 0;
        while i + 1 < a.len() {
            if a[i].as_str() == Some(k) {
                return a[i + 1].as_str().unwrap_or("").to_string();
            }
            i += 2;
        }
    }
    String::new()
}

struct ShadowCard { dots: Vec<Value>, go: Option<Value>, go_text: String }

fn shadow_card(ws: &mut WsClient) -> Result<ShadowCard, String> {
    let doc = ws.send(60, "DOM.getDocument", json!({"depth": -1, "pierce": true}), Duration::from_secs(15))?;
    let mut els = Vec::new();
    if let Some(root) = doc.get("root") { walk_nodes(root, &mut els); }
    let dots: Vec<Value> = els.iter().filter(|n| attr(n, "class") == "dot").cloned().collect();
    let go = els.iter().find(|n| attr(n, "class") == "go").cloned();
    let mut go_text = String::new();
    if let Some(g) = &go {
        if let Some(nid) = g.get("nodeId").and_then(|x| x.as_u64()) {
            if let Ok(html) = ws.send(61, "DOM.getOuterHTML", json!({"nodeId": nid}), Duration::from_secs(8)) {
                if let Some(h) = html.get("outerHTML").and_then(|x| x.as_str()) {
                    go_text = strip_tags(h);
                }
            }
        }
    }
    Ok(ShadowCard { dots, go, go_text })
}

fn box_click(ws: &mut WsClient, node: &Value, min_h: f64) -> Result<(), String> {
    let nid = node.get("nodeId").and_then(|x| x.as_u64()).ok_or("nodeId missing")?;
    let b = ws.send(62, "DOM.getBoxModel", json!({"nodeId": nid}), Duration::from_secs(8))?;
    let qc = b.pointer("/model/content").and_then(|x| x.as_array()).ok_or("content quad missing")?;
    let v = |i: usize| qc.get(i).and_then(|x| x.as_f64()).unwrap_or(0.0);
    let x = (v(0) + (v(2) - v(0)) / 2.0).round();
    let y = (v(1) + ((v(3) - v(1)).max(min_h)) / 2.0).round();
    ws.real_click(x, y)
}

fn bubble_claim(ws: &mut WsClient) -> Option<String> {
    let _ = ws.send(50, "DOM.enable", json!({}), Duration::from_secs(8));
    for k in 0..6 {
        let card = match shadow_card(ws) { Ok(c) => c, Err(_) => return None };
        if card.go.is_some() && (card.go_text.contains("领取") || card.go_text.contains("签到")) {
            if let Some(go) = &card.go {
                if box_click(ws, go, 24.0).is_err() { return None; }
            }
            for _ in 0..10 {
                thread::sleep(Duration::from_secs(1));
                if let Ok(v) = ws.evaluate(BUBBLE_JS, Duration::from_secs(4)) {
                    if let Ok(r) = serde_json::from_str::<Value>(v.as_str().unwrap_or("")) {
                        let last = r.get("last").and_then(|x| x.as_str()).unwrap_or("");
                        let day = r.get("day").and_then(|x| x.as_str()).unwrap_or("");
                        if !last.is_empty() && last == day {
                            let txt = if card.go_text.is_empty() { "领取".to_string() } else { card.go_text.clone() };
                            return Some(format!("OK clicked \"{}\" (bubble)", txt));
                        }
                    }
                }
            }
            let txt = if card.go_text.is_empty() { "领取".to_string() } else { card.go_text.clone() };
            return Some(format!("CLICKED \"{}\" (bubble) UNVERIFIED", txt));
        }
        if let Some(dot) = card.dots.get(k) {
            if box_click(ws, dot, 6.0).is_err() { return None; }
            thread::sleep(Duration::from_millis(700));
        } else {
            break;
        }
    }
    None
}

// ---------------- 签到主流程（--signin） ----------------

pub fn signin(port: u16, labels: &Value) -> Result<String, String> {
    let _ = port;
    let mut bad: HashSet<String> = HashSet::new();
    let mut verdict = "NOTFOUND".to_string();
    let mut opener_idx: usize = 0;
    let mut found_hits: u32 = 0;
    let mut finished = false;
    let mut stagnant: u32 = 0;
    let ls_key = labels.get("lsKey").and_then(|x| x.as_str()).unwrap_or("").to_string();
    let bubble = labels.get("bubble").and_then(|x| x.as_bool()).unwrap_or(false);

    for round in 0..8 {
        if finished { break; }
        let targets = list_targets(port)?;
        let pages: Vec<Target> = targets.into_iter().filter(|t| {
            t.kind == "page" || (t.kind == "iframe" && (t.url.starts_with("http://") || t.url.starts_with("https://")))
        }).collect();
        let mut progressed = false;
        for t in pages {
            if finished { break; }
            if bad.contains(&t.id) { continue; }
            let mut ws = match WsClient::connect(&t.ws_url) {
                Ok(w) => w,
                Err(_) => { bad.insert(t.id.clone()); continue; }
            };
            let label = if !t.title.is_empty() { t.title.clone() } else { t.url.clone() };
            for _pass in 0..4 {
                if finished { break; }
                if !ls_key.is_empty() {
                    if let Ok(v) = ws.evaluate(&ls_done_js(&ls_key), Duration::from_secs(4)) {
                        if let Ok(ls) = serde_json::from_str::<Value>(v.as_str().unwrap_or("")) {
                            if ls.get("has").and_then(|x| x.as_bool()).unwrap_or(false) {
                                verdict = "ALREADY [ls]".into();
                                finished = true;
                                break;
                            }
                        }
                    }
                }
                if bubble {
                    if let Ok(v) = ws.evaluate(BUBBLE_JS, Duration::from_secs(4)) {
                        if let Ok(st) = serde_json::from_str::<Value>(v.as_str().unwrap_or("")) {
                            let last = st.get("last").and_then(|x| x.as_str()).unwrap_or("");
                            let day = st.get("day").and_then(|x| x.as_str()).unwrap_or("");
                            if !last.is_empty() && last == day {
                                verdict = "ALREADY [bubble]".into();
                                finished = true;
                                break;
                            }
                            if st.get("has").and_then(|x| x.as_bool()).unwrap_or(false) {
                                if let Some(v2) = bubble_claim(&mut ws) {
                                    verdict = format!("{} [{}]", v2, label);
                                    finished = true;
                                    break;
                                }
                            }
                        }
                    }
                }
                let raw = match ws.evaluate(&scan_js(labels, opener_idx), Duration::from_secs(6)) {
                    Ok(v) => v,
                    Err(_) => { bad.insert(t.id.clone()); break; }
                };
                let res: Value = match serde_json::from_str(raw.as_str().unwrap_or("")) {
                    Ok(r) => r,
                    Err(_) => break,
                };
                let s = res.get("s").and_then(|x| x.as_str()).unwrap_or("");
                if s == "DONE" {
                    verdict = "ALREADY".into();
                    finished = true;
                    break;
                }
                if s == "FOUND" {
                    found_hits += 1;
                    progressed = true;
                    let x = res.get("x").and_then(|v| v.as_f64()).unwrap_or(0.0);
                    let y = res.get("y").and_then(|v| v.as_f64()).unwrap_or(0.0);
                    let txt = res.get("t").and_then(|v| v.as_str()).unwrap_or("").to_string();
                    if ws.real_click(x, y).is_err() { bad.insert(t.id.clone()); break; }
                    thread::sleep(Duration::from_millis(2200));
                    let after = match ws.evaluate(&scan_js(labels, opener_idx), Duration::from_secs(6)) {
                        Ok(v) => v,
                        Err(_) => { bad.insert(t.id.clone()); break; }
                    };
                    let after_s = serde_json::from_str::<Value>(after.as_str().unwrap_or(""))
                        .ok().and_then(|v| v.get("s").and_then(|x| x.as_str()).map(|x| x.to_string())).unwrap_or_default();
                    if after_s == "DONE" {
                        verdict = format!("OK [{}] clicked \"{}\"", label, txt);
                        finished = true;
                        break;
                    }
                    if !ls_key.is_empty() {
                        if let Ok(v) = ws.evaluate(&ls_done_js(&ls_key), Duration::from_secs(4)) {
                            if serde_json::from_str::<Value>(v.as_str().unwrap_or(""))
                                .ok().and_then(|x| x.get("has").and_then(|b| b.as_bool())).unwrap_or(false) {
                                verdict = format!("OK [{}] clicked \"{}\" (ls)", label, txt);
                                finished = true;
                                break;
                            }
                        }
                    }
                    verdict = format!("CLICKED [{}] \"{}\" UNVERIFIED", label, txt);
                    if found_hits >= 2 { finished = true; break; }
                    continue;
                }
                if s == "OPENER" {
                    opener_idx += 1;
                    progressed = true;
                    let x = res.get("x").and_then(|v| v.as_f64()).unwrap_or(0.0);
                    let y = res.get("y").and_then(|v| v.as_f64()).unwrap_or(0.0);
                    if ws.real_click(x, y).is_err() { bad.insert(t.id.clone()); break; }
                    thread::sleep(Duration::from_millis(1800));
                    continue;
                }
                break; // NOTFOUND on this target
            }
            drop(ws);
        }
        if !finished && !progressed {
            stagnant += 1;
            if stagnant >= 3 && opener_idx == 0 && found_hits == 0 { break; }
            thread::sleep(Duration::from_millis(2500));
        } else if !finished {
            stagnant = 0;
        }
        let _ = round;
    }
    Ok(verdict)
}

pub fn scan_lines(port: u16) -> Result<String, String> {
    let targets = list_targets(port)?;
    let mut lines = Vec::new();
    for t in targets { lines.push(format!("{}\t{}\t{}", t.kind, t.title, t.url)); }
    Ok(lines.join("\n"))
}
