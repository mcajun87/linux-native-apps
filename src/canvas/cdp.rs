//! 纯 Rust 原生浏览器桥：系统 Chromium + 原生 WebSocket（CDP）。
//! 不内嵌 WebView/WebEngine：账号登录在独立 Chromium 窗口（每账号独立 user-data-dir），
//! 任务执行通过 DevTools Protocol 驱动该窗口（语义对齐上游 BrowserBridge + 驱动 JS）。

use crate::canvas::store::{self, Account, CanvasHandle};
use base64::Engine;
use serde_json::{json, Value};
use std::fs;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use tungstenite::stream::MaybeTlsStream;
use tungstenite::{connect, Message, WebSocket};

pub const UA: &str =
    "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

pub fn find_chromium() -> Option<String> {
    for var in ["DOUBAO_CHROME", "CHROME_BIN"] {
        if let Ok(v) = std::env::var(var) {
            if !v.trim().is_empty() && Path::new(&v).exists() {
                return Some(v);
            }
        }
    }
    for name in ["chromium", "chromium-browser", "google-chrome", "google-chrome-stable", "microsoft-edge"] {
        if let Ok(out) = Command::new("which").arg(name).output() {
            let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !s.is_empty() && Path::new(&s).exists() {
                return Some(s);
            }
        }
    }
    None
}

pub fn account_port(acc: &Account) -> u16 {
    let mut h: u64 = 5381;
    for b in acc.id.bytes() {
        h = h.wrapping_mul(33) ^ (b as u64);
    }
    19400 + (h % 500) as u16
}

/// 打开/复用该账号的独立浏览器窗口（返回调试端口）。不等待页面加载。
pub fn launch_browser(profile: &Path, port: u16, url: &str, headless: bool) -> Result<(), String> {
    let exe = find_chromium().ok_or_else(|| "未找到系统 Chromium（请安装 chromium 或设置 DOUBAO_CHROME）".to_string())?;
    let _ = fs::create_dir_all(profile);
    let mut cmd = Command::new(&exe);
    cmd.arg(format!("--user-data-dir={}", profile.display()))
        .arg(format!("--remote-debugging-port={}", port))
        .arg("--remote-allow-origins=*")
        .arg("--no-first-run")
        .arg("--no-default-browser-check")
        .arg("--disable-session-crashed-bubble")
        .arg("--disable-popup-blocking")
        .arg("--window-size=1280,860")
        .arg("--lang=zh-CN")
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    if headless {
        cmd.arg("--headless=new");
    }
    cmd.spawn().map_err(|e| format!("启动浏览器失败：{}", e))?;
    // 若已有同 profile 实例在运行，新进程会把 URL 交给旧实例后自行退出；调试端口仍可用。
    Ok(())
}

fn http_json(port: u16, path: &str) -> Result<Value, String> {
    let url = format!("http://127.0.0.1:{}{}", port, path);
    let mut resp = ureq::get(&url)
        .config()
        .timeout_global(Some(Duration::from_secs(3)))
        .build()
        .call()
        .map_err(|e| format!("CDP 端口未就绪：{}", e))?;
    let s = resp.body_mut().read_to_string().map_err(|e| e.to_string())?;
    serde_json::from_str(&s).map_err(|e| format!("CDP 返回解析失败：{}", e))
}

pub fn page_ws_url(port: u16) -> Result<String, String> {
    let list = http_json(port, "/json/list")?;
    let arr = list.as_array().ok_or_else(|| "CDP /json/list 非数组".to_string())?;
    for p in arr {
        if p.get("type").and_then(|v| v.as_str()) == Some("page") {
            if let Some(u) = p.get("webSocketDebuggerUrl").and_then(|v| v.as_str()) {
                if !u.is_empty() {
                    return Ok(u.to_string());
                }
            }
        }
    }
    Err("未找到可用的浏览器页面（CDP page target 为空）".into())
}

pub struct Cdp {
    ws: WebSocket<MaybeTlsStream<TcpStream>>,
    next_id: i64,
}

impl Cdp {
    pub fn connect(port: u16) -> Result<Cdp, String> {
        let mut last_err = String::new();
        let deadline = Instant::now() + Duration::from_secs(15);
        while Instant::now() < deadline {
            match page_ws_url(port).and_then(|ws_url| {
                let (ws, _) = connect(ws_url.as_str()).map_err(|e| format!("WebSocket 连接失败：{}", e))?;
                Ok(ws)
            }) {
                Ok(ws) => {
                    if let MaybeTlsStream::Plain(s) = ws.get_ref() {
                        let _ = s.set_read_timeout(Some(Duration::from_secs(30)));
                    }
                    return Ok(Cdp { ws, next_id: 1 });
                }
                Err(e) => {
                    last_err = e;
                    std::thread::sleep(Duration::from_millis(400));
                }
            }
        }
        Err(format!("连接浏览器调试端口超时：{}", last_err))
    }

    pub fn call(&mut self, method: &str, params: Value) -> Result<Value, String> {
        let id = self.next_id;
        self.next_id += 1;
        let msg = json!({"id": id, "method": method, "params": params});
        self.ws
            .send(Message::Text(msg.to_string().into()))
            .map_err(|e| format!("CDP 发送失败：{}", e))?;
        let deadline = Instant::now() + Duration::from_secs(60);
        loop {
            if Instant::now() > deadline {
                return Err(format!("CDP 调用超时：{}", method));
            }
            match self.ws.read() {
                Ok(Message::Text(txt)) => {
                    if let Ok(v) = serde_json::from_str::<Value>(&txt) {
                        if v.get("id").and_then(|x| x.as_i64()) == Some(id) {
                            if let Some(err) = v.get("error") {
                                return Err(format!("CDP {} 错误：{}", method, err));
                            }
                            return Ok(v.get("result").cloned().unwrap_or(Value::Null));
                        }
                    }
                }
                Ok(Message::Binary(_)) | Ok(Message::Ping(_)) | Ok(Message::Pong(_)) => {}
                Ok(Message::Close(_)) => return Err("浏览器调试连接已关闭".into()),
                Ok(_) => {}
                Err(tungstenite::Error::Io(e)) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {
                    continue;
                }
                Err(e) => return Err(format!("CDP 读取失败：{}", e)),
            }
        }
    }

    pub fn eval(&mut self, js: &str, await_promise: bool) -> Result<Value, String> {
        let res = self.call(
            "Runtime.evaluate",
            json!({
                "expression": js,
                "returnByValue": true,
                "awaitPromise": await_promise,
                "userGesture": true,
            }),
        )?;
        if let Some(ex) = res.get("exceptionDetails") {
            let txt = ex.get("text").and_then(|v| v.as_str()).unwrap_or("JS 异常");
            let desc = ex.pointer("/exception/description").and_then(|v| v.as_str()).unwrap_or("");
            return Err(format!("{} {}", txt, desc));
        }
        Ok(res.pointer("/result/value").cloned().unwrap_or(Value::Null))
    }

    pub fn navigate(&mut self, url: &str) -> Result<(), String> {
        self.call("Page.enable", json!({}))?;
        self.call("Page.navigate", json!({"url": url}))?;
        Ok(())
    }

    pub fn wait_ready(&mut self, timeout_sec: i64) -> Result<(), String> {
        let deadline = Instant::now() + Duration::from_secs(timeout_sec.max(3) as u64);
        while Instant::now() < deadline {
            if let Ok(v) = self.eval("document.readyState", false) {
                if v.as_str() == Some("complete") || v.as_str() == Some("interactive") {
                    return Ok(());
                }
            }
            std::thread::sleep(Duration::from_millis(400));
        }
        Err("页面加载超时".into())
    }

    pub fn set_files(&mut self, selector: &str, files: &[String]) -> Result<bool, String> {
        self.call("DOM.enable", json!({}))?;
        let doc = self.call("DOM.getDocument", json!({"depth": 1, "pierce": false}))?;
        let root = doc.get("root").and_then(|r| r.get("nodeId")).and_then(|v| v.as_i64()).unwrap_or(0);
        if root == 0 { return Ok(false); }
        let q = self.call("DOM.querySelector", json!({"nodeId": root, "selector": selector}))?;
        let node = q.get("nodeId").and_then(|v| v.as_i64()).unwrap_or(0);
        if node == 0 { return Ok(false); }
        self.call("DOM.setFileInputFiles", json!({"files": files, "nodeId": node}))?;
        Ok(true)
    }

    pub fn press_enter(&mut self) -> Result<(), String> {
        self.call("Input.dispatchKeyEvent", json!({"type": "keyDown", "key": "Enter", "code": "Enter", "windowsVirtualKeyCode": 13}))?;
        self.call("Input.dispatchKeyEvent", json!({"type": "keyUp", "key": "Enter", "code": "Enter", "windowsVirtualKeyCode": 13}))?;
        Ok(())
    }

    pub fn cookies(&mut self) -> Vec<(String, String)> {
        let mut out = Vec::new();
        if let Ok(v) = self.call("Storage.getCookies", json!({})) {
            if let Some(arr) = v.get("cookies").and_then(|c| c.as_array()) {
                for c in arr {
                    let name = c.get("name").and_then(|x| x.as_str()).unwrap_or("");
                    let value = c.get("value").and_then(|x| x.as_str()).unwrap_or("");
                    let domain = c.get("domain").and_then(|x| x.as_str()).unwrap_or("");
                    if !name.is_empty() && (domain.contains("doubao") || domain.contains("jianying") || domain.contains("jimeng") || domain.contains("127.0.0.1") || domain.contains("localhost")) {
                        out.push((name.to_string(), value.to_string()));
                    }
                }
            }
        }
        out
    }
}

/// 打开账号独立窗口并等待页面可操作
pub fn open_for_account(handle: &CanvasHandle, acc: &Account, url: &str, headless: bool) -> Result<Cdp, String> {
    let profile = store::profile_path(handle, acc);
    let port = account_port(acc);
    launch_browser(&profile, port, url, headless)?;
    let mut cdp = Cdp::connect(port)?;
    cdp.navigate(url)?;
    cdp.wait_ready(25)?;
    Ok(cdp)
}

/// 仅打开浏览器窗口供用户登录（不要求连接成功）
pub fn open_login_window(handle: &CanvasHandle, acc: &Account) -> Result<(), String> {
    let profile = store::profile_path(handle, acc);
    let port = account_port(acc);
    let url = if acc.platform == "jimeng" { store::JIMENG_URL } else { store::CHAT_URL };
    launch_browser(&profile, port, url, false)
}

pub fn download_url(url: &str, dest: &Path, cookies: &[(String, String)], referer: &str) -> Result<u64, String> {
    let cookie_header = cookies.iter().map(|(k, v)| format!("{}={}", k, v)).collect::<Vec<_>>().join("; ");
    let mut resp = ureq::get(url)
        .header("User-Agent", UA)
        .header("Referer", referer)
        .header("Accept", "*/*")
        .header("Cookie", &cookie_header)
        .config()
        .timeout_global(Some(Duration::from_secs(600)))
        .build()
        .call()
        .map_err(|e| format!("下载请求失败：{}", e))?;
    if resp.status().as_u16() >= 400 {
        return Err(format!("下载 HTTP {}", resp.status()));
    }
    let tmp = dest.with_extension("mp4.part");
    {
        let mut f = fs::File::create(&tmp).map_err(|e| format!("无法创建成片文件：{}", e))?;
        let mut reader = resp.body_mut().as_reader();
        let mut buf = [0u8; 65536];
        let mut total: u64 = 0;
        loop {
            let n = reader.read(&mut buf).map_err(|e| format!("下载读取失败：{}", e))?;
            if n == 0 { break; }
            f.write_all(&buf[..n]).map_err(|e| format!("写入成片失败：{}", e))?;
            total += n as u64;
        }
        if total < 100 { let _ = fs::remove_file(&tmp); return Err("下载内容过小（不是有效视频）".into()); }
    }
    fs::rename(&tmp, dest).map_err(|e| format!("保存成片失败：{}", e))?;
    Ok(fs::metadata(dest).map(|m| m.len()).unwrap_or(0))
}

/// 兜底：在浏览器上下文内 fetch 视频并分块用 base64 取回（拿不到 Cookie 直下时使用）
pub fn download_via_js(cdp: &mut Cdp, url: &str, dest: &Path) -> Result<u64, String> {
    let js = format!(
        r#"(async()=>{{const r=await fetch({url:?},{{credentials:'include'}}); if(!r.ok) throw new Error('HTTP '+r.status); const ab=await r.arrayBuffer(); const b=new Uint8Array(ab); let s=''; const CH=0x8000; for(let i=0;i<b.length;i+=CH){{s+=String.fromCharCode.apply(null,b.subarray(i,i+CH));}} return btoa(s);}})()"#
    );
    let val = cdp.eval(&js, true).map_err(|e| format!("浏览器内下载失败：{}", e))?;
    let b64 = val.as_str().ok_or_else(|| "浏览器内下载未返回数据".to_string())?;
    let bytes = base64::engine::general_purpose::STANDARD.decode(b64).map_err(|e| format!("视频解码失败：{}", e))?;
    if bytes.len() < 100 { return Err("下载内容过小（不是有效视频）".into()); }
    fs::write(dest, &bytes).map_err(|e| format!("保存成片失败：{}", e))?;
    Ok(bytes.len() as u64)
}

pub fn verify_video(path: &Path, expect_mp4: bool) -> Result<u64, String> {
    let meta = fs::metadata(path).map_err(|e| format!("成片文件不可读：{}", e))?;
    let len = meta.len();
    if len < 1024 { return Err(format!("成片文件异常（{} 字节），判定失败", len)); }
    let mut f = fs::File::open(path).map_err(|e| e.to_string())?;
    let mut head = [0u8; 32];
    let n = f.read(&mut head).unwrap_or(0);
    let head = &head[..n];
    let ok = if expect_mp4 {
        head.windows(4).any(|w| w == b"ftyp") || (n >= 4 && &head[..4] == b"\x1a\x45\xdf\xa3")
    } else {
        n >= 4
    };
    if !ok {
        let _ = fs::remove_file(path);
        return Err("成片内容格式无效（非 MP4/WebM），疑似旧片/占位，不回传".into());
    }
    Ok(len)
}

pub fn url_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || "-_.~/".contains(b as char) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{:02X}", b));
        }
    }
    out
}