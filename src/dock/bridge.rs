//! 纯 Rust CDP 签名桥：连接本机豆包官方客户端（或任意带调试端口的 Chromium 页面），
//! 由页面自身 fetch（带官方运行时签名 Hook）发出请求，并通过 Runtime binding 回传流式分片。
//! 不实现也不逆向官方签名算法；凭据不离开本进程内存。
use super::protocol::DockError;
use base64::Engine;
use serde_json::{json, Value};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::{Duration, Instant};
use tungstenite::stream::MaybeTlsStream;
use tungstenite::{connect, Message, WebSocket};

const PUSH_BINDING: &str = "__doubaoDockPush";

pub struct BridgeTarget { pub web_socket_url: String, pub url: String }

pub fn parse_origin(url: &str) -> String {
    // base_url -> scheme://host[:port]
    if let Some(pos) = url.find("://") {
        let rest = &url[pos + 3..];
        let host_end = rest.find('/').unwrap_or(rest.len());
        return format!("{}://{}", &url[..pos], &rest[..host_end]);
    }
    url.trim_end_matches('/').to_string()
}

fn port_open(port: u16) -> bool {
    let addr = format!("127.0.0.1:{}", port);
    let Ok(mut addrs) = addr.to_socket_addrs() else { return false };
    let Some(sa) = addrs.next() else { return false };
    TcpStream::connect_timeout(&sa, Duration::from_millis(600)).is_ok()
}

fn http_json(port: u16, path: &str) -> Result<Value, String> {
    let url = format!("http://127.0.0.1:{}{}", port, path);
    let mut resp = ureq::get(&url).config().timeout_global(Some(Duration::from_secs(3))).build().call()
        .map_err(|e| format!("CDP 端口未响应：{}", e))?;
    let s = resp.body_mut().read_to_string().map_err(|e| e.to_string())?;
    serde_json::from_str(&s).map_err(|e| format!("CDP 返回解析失败：{}", e))
}

fn pick_target(list: &Value, base_url: &str) -> Option<BridgeTarget> {
    let origin = parse_origin(base_url);
    for item in list.as_array()? {
        if item.get("type").and_then(|x| x.as_str()) != Some("page") { continue; }
        let Some(u) = item.get("url").and_then(|x| x.as_str()) else { continue };
        let Some(ws) = item.get("webSocketDebuggerUrl").and_then(|x| x.as_str()) else { continue };
        if ws.is_empty() { continue; }
        let official = u.starts_with("https://www.doubao.com/") || u == "https://www.doubao.com"
            || u.starts_with("doubao://doubao-chat") || u.starts_with("doubaowork://doubaowork-chat")
            || u.starts_with("chrome://doubao-chat") || u.starts_with("chrome://doubaowork-chat");
        let custom = origin != "https://www.doubao.com" && (u.starts_with(&format!("{}/", origin)) || u == origin);
        if official || custom {
            return Some(BridgeTarget { web_socket_url: ws.to_string(), url: u.to_string() });
        }
    }
    None
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct BridgeDiagnosis {
    /// ready | client-not-running | debug-port-off | port-foreign | probe-failed
    pub state: String,
    pub port: u16,
    pub message: String,
}

pub fn diagnose(port: u16, base_url: &str) -> BridgeDiagnosis {
    if !port_open(port) {
        return BridgeDiagnosis { state: "client-not-running".into(), port, message: format!("未检测到监听 {} 端口的豆包官方客户端（或未开启调试端口）。可启动官方客户端并加 --remote-debugging-port={}，或在设置切换直连兼容模式。", port, port) };
    }
    let ver = http_json(port, "/json/version");
    if ver.is_err() {
        return BridgeDiagnosis { state: "port-foreign".into(), port, message: format!("本机 {} 端口被其他程序占用，不是 Chromium 调试端口。", port) };
    }
    match http_json(port, "/json/list") {
        Ok(list) => match pick_target(&list, base_url) {
            Some(_) => BridgeDiagnosis { state: "ready".into(), port, message: format!("签名桥就绪：已找到豆包页面目标（端口 {}）。", port) },
            None => BridgeDiagnosis { state: "debug-port-off".into(), port, message: format!("已连接 {} 端口，但没有找到豆包聊天页面；请打开豆包官方客户端并进入对话页。", port) },
        },
        Err(e) => BridgeDiagnosis { state: "probe-failed".into(), port, message: format!("读取页面列表失败：{}", e) },
    }
}

pub struct Bridge {
    ws: WebSocket<MaybeTlsStream<TcpStream>>,
    next_id: i64,
    pub target_url: String,
}

impl Bridge {
    pub fn connect(port: u16, base_url: &str) -> Result<Bridge, DockError> {
        let d = diagnose(port, base_url);
        if d.state != "ready" { return Err(DockError::new("BRIDGE_UNAVAILABLE", &d.message, 503)); }
        let list = http_json(port, "/json/list").map_err(|e| DockError::new("BRIDGE_UNAVAILABLE", &e, 503))?;
        let t = pick_target(&list, base_url).ok_or_else(|| DockError::new("BRIDGE_UNAVAILABLE", "未找到豆包页面目标", 503))?;
        let (ws, _) = connect(t.web_socket_url.as_str()).map_err(|e| DockError::new("BRIDGE_UNAVAILABLE", &format!("连接签名桥失败：{}", e), 503))?;
        if let MaybeTlsStream::Plain(s) = ws.get_ref() { let _ = s.set_read_timeout(Some(Duration::from_secs(1))); }
        Ok(Bridge { ws, next_id: 1, target_url: t.url })
    }

    fn send_call(&mut self, method: &str, params: Value) -> Result<i64, DockError> {
        let id = self.next_id; self.next_id += 1;
        let msg = json!({"id": id, "method": method, "params": params});
        self.ws.send(Message::Text(msg.to_string().into())).map_err(|e| DockError::new("BRIDGE_UNAVAILABLE", &format!("签名桥发送失败：{}", e), 503))?;
        Ok(id)
    }

    fn read_msg(&mut self, deadline: Instant) -> Result<Option<Value>, DockError> {
        loop {
            if Instant::now() > deadline { return Err(DockError::new("TIMEOUT", "签名桥请求超时", 504)); }
            match self.ws.read() {
                Ok(Message::Text(txt)) => {
                    if let Ok(v) = serde_json::from_str::<Value>(&txt) { return Ok(Some(v)); }
                }
                Ok(Message::Close(_)) => return Err(DockError::new("BRIDGE_UNAVAILABLE", "签名桥连接已关闭", 503)),
                Ok(_) => {}
                Err(tungstenite::Error::Io(e)) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => { continue; }
                Err(e) => return Err(DockError::new("BRIDGE_UNAVAILABLE", &format!("签名桥读取失败：{}", e), 503)),
            }
        }
    }

    fn wait_result(&mut self, id: i64, deadline: Instant) -> Result<Value, DockError> {
        loop {
            let Some(v) = self.read_msg(deadline)? else { continue };
            if v.get("id").and_then(|x| x.as_i64()) == Some(id) {
                if let Some(err) = v.get("error") {
                    return Err(DockError::new("BRIDGE_PROTOCOL", &format!("CDP 调用失败：{}", err), 502));
                }
                return Ok(v.get("result").cloned().unwrap_or(Value::Null));
            }
        }
    }

    fn eval_json(&mut self, js: &str, await_promise: bool, deadline: Instant) -> Result<Value, DockError> {
        let id = self.send_call("Runtime.evaluate", json!({
            "expression": js, "returnByValue": true, "awaitPromise": await_promise, "userGesture": true
        }))?;
        let res = self.wait_result(id, deadline)?;
        if let Some(ex) = res.get("exceptionDetails") {
            let txt = ex.get("text").and_then(|x| x.as_str()).unwrap_or("JS 异常");
            return Err(DockError::new("BRIDGE_PROTOCOL", &format!("签名桥页面执行异常：{}", txt), 502));
        }
        Ok(res.pointer("/result/value").cloned().unwrap_or(Value::Null))
    }

    /// 在页面上下文内核验当前登录身份，防止官方客户端与所选账号不一致。
    pub fn verify_identity(&mut self, base_url: &str, expected_user_id: &str) -> Result<(), DockError> {
        if expected_user_id.is_empty() { return Ok(()); }
        let url = format!("{}{}?aid=497858&device_platform=web", base_url.trim_end_matches('/'), super::protocol::path("identity"));
        let js = format!(r#"(async()=>{{try{{const r=await fetch({url:?},{{credentials:'include'}});const t=await r.text();try{{const j=JSON.parse(t);const d=j.data||{{}};return {{ok:true,uid:String(d.user_id_str||d.user_id||d.uid||''),name:String(d.name||d.nickname||'')}}}}catch{{return {{ok:false,status:r.status}}}}}}catch(e){{return {{ok:false,err:String(e)}}}}}})()"#);
        let deadline = Instant::now() + Duration::from_secs(20);
        let val = self.eval_json(&js, true, deadline)?;
        let ok = val.get("ok").and_then(|x| x.as_bool()).unwrap_or(false);
        let uid = val.get("uid").and_then(|x| x.as_str()).unwrap_or("");
        if !ok || uid.is_empty() { return Err(DockError::new("BRIDGE_IDENTITY_UNCONFIRMED", "无法核验签名桥页面的登录账号，本轮未发送业务请求。", 409)); }
        if uid != expected_user_id {
            return Err(DockError::new("BRIDGE_ACCOUNT_MISMATCH", "官方客户端与所选账号不一致。请同步到豆包，或在豆包里切换后重试；本轮未发送业务请求。", 409));
        }
        Ok(())
    }

    pub fn json_request(&mut self, url: &str, body: Option<&Value>, base_url: &str, expected_user_id: &str) -> Result<(u16, String), DockError> {
        self.verify_identity(base_url, expected_user_id)?;
        let js = build_fetch_js(url, body, false);
        let deadline = Instant::now() + Duration::from_secs(45);
        let val = self.eval_json(&js, true, deadline)?;
        let status = val.get("status").and_then(|x| x.as_u64()).unwrap_or(0) as u16;
        let text = val.get("text").and_then(|x| x.as_str()).unwrap_or("").to_string();
        Ok((status, text))
    }

    pub fn stream_request<F: FnMut(&str)>(&mut self, url: &str, body: &Value, base_url: &str, expected_user_id: &str,
                                          total_timeout: Duration, on_chunk: &mut F) -> Result<(u16, String, String), DockError> {
        self.verify_identity(base_url, expected_user_id)?;
        let _ = self.send_call("Runtime.addBinding", json!({"name": PUSH_BINDING}));
        let js = build_fetch_js(url, Some(body), true);
        let id = self.send_call("Runtime.evaluate", json!({
            "expression": js, "returnByValue": true, "awaitPromise": true, "userGesture": true
        }))?;
        let deadline = Instant::now() + total_timeout;
        let mut content_type = String::new();
        let mut status = 0u16;
        let mut rest_text = String::new();
        loop {
            let Some(v) = self.read_msg(deadline)? else { continue };
            if v.get("method").and_then(|x| x.as_str()) == Some("Runtime.bindingCalled") {
                let p = v.get("params").cloned().unwrap_or(Value::Null);
                if p.get("name").and_then(|x| x.as_str()) == Some(PUSH_BINDING) {
                    if let Some(payload) = p.get("payload").and_then(|x| x.as_str()) {
                        on_chunk(payload);
                    }
                }
                continue;
            }
            if v.get("method").and_then(|x| x.as_str()) == Some("Runtime.bindingCalled") { continue; }
            if v.get("id").and_then(|x| x.as_i64()) == Some(id) {
                if let Some(err) = v.get("error") {
                    return Err(DockError::new("BRIDGE_PROTOCOL", &format!("签名桥流式调用失败：{}", err), 502));
                }
                let res = v.get("result").cloned().unwrap_or(Value::Null);
                if let Some(ex) = res.get("exceptionDetails") {
                    let desc = ex.pointer("/exception/description").and_then(|x| x.as_str()).unwrap_or("页面 fetch 失败");
                    return Err(DockError::new("BRIDGE_TRANSPORT", &format!("签名桥页面请求失败：{}", desc.chars().take(160).collect::<String>()), 502));
                }
                if let Some(val) = res.pointer("/result/value") {
                    status = val.get("status").and_then(|x| x.as_u64()).unwrap_or(0) as u16;
                    content_type = val.get("contentType").and_then(|x| x.as_str()).unwrap_or("").to_string();
                    rest_text = val.get("text").and_then(|x| x.as_str()).unwrap_or("").to_string();
                }
                break;
            }
        }
        Ok((status, content_type, rest_text))
    }
}

fn build_fetch_js(url: &str, body: Option<&Value>, stream: bool) -> String {
    let body_js = match body {
        Some(b) => format!("JSON.stringify({})", serde_json::to_string(&b.to_string()).unwrap_or_else(|_| "\"\"".into())),
        None => "undefined".to_string(),
    };
    if !stream {
        let method = if body.is_some() { "'POST'" } else { "'GET'" };
        let body_part = if body.is_some() { format!(",body:{}", body_js) } else { String::new() };
        return format!(
            r#"(async()=>{{try{{const r=await fetch("{url}",{{method:{method},headers:{{'accept':'application/json','content-type':'application/json','agw-js-conv':'str'}},credentials:'include',redirect:'error'{body_part}}});const t=await r.text();return {{status:r.status,contentType:r.headers.get('content-type')||'',text:t.slice(0,60000)}}}}catch(e){{return {{status:0,text:'',err:String(e)}}}}}})()"#,
            url = url.replace('\\', "\\\\").replace('"', "\\\"")
        );
    }
    format!(
        r#"(async()=>{{try{{const r=await fetch("{url}",{{method:'POST',headers:{{'accept':'*/*','content-type':'application/json','agw-js-conv':'str'}},credentials:'include',redirect:'error',body:{body_js}}});const ct=r.headers.get('content-type')||'';if(!r.body||ct.indexOf('text/event-stream')<0){{const t=await r.text();return {{status:r.status,contentType:ct,text:t.slice(0,60000)}}}}const reader=r.body.getReader();const dec=new TextDecoder();for(;;){{const x=await reader.read();if(x.done)break;window.{binding}(dec.decode(x.value,{{stream:true}}));}}return {{status:r.status,contentType:ct,text:''}}}}catch(e){{return {{status:0,contentType:'',text:'',err:String(e)}}}}}})()"#,
        url = url.replace('\\', "\\\\").replace('"', "\\\""), binding = PUSH_BINDING
    )
}

/// 页面身份核验（供登录资料复用/调试）；返回 (userId, name)。
pub fn page_identity_direct(base_url: &str, cookie: &str, ua: &str, referer: &str) -> Result<(String, String), DockError> {
    let url = format!("{}{}?aid=497858&device_platform=web", base_url.trim_end_matches('/'), super::protocol::path("identity"));
    let resp = ureq::get(&url).header("User-Agent", ua).header("Referer", referer).header("Cookie", cookie)
        .header("Accept", "application/json").config().timeout_global(Some(Duration::from_secs(15))).build().call();
    let mut r = match resp { Ok(r) => r, Err(ureq::Error::StatusCode(c)) => return Err(DockError::new("AUTH", &format!("身份核验 HTTP {}", c), 401)), Err(e) => return Err(DockError::new("TRANSPORT", &format!("身份核验失败：{}", e), 502)) };
    let v: Value = r.body_mut().read_json().map_err(|e| DockError::new("INVALID_RESPONSE", &format!("身份响应解析失败：{}", e), 502))?;
    let d = v.get("data").cloned().unwrap_or(Value::Null);
    let uid = d.get("user_id_str").or_else(|| d.get("user_id")).or_else(|| d.get("uid")).map(json_id_string).unwrap_or_default();
    let name = d.get("name").or_else(|| d.get("nickname")).or_else(|| d.get("screen_name")).and_then(|x| x.as_str()).unwrap_or("").to_string();
    if uid.is_empty() && name.is_empty() { return Err(DockError::new("AUTH", "豆包未认可当前登录会话，请重新登录。", 401)); }
    Ok((uid, name))
}

pub fn json_id_string(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        _ => String::new(),
    }
}

/// 从 base64 解码（保留给测试/二进制响应）。
pub fn decode_b64(s: &str) -> Vec<u8> { base64::engine::general_purpose::STANDARD.decode(s).unwrap_or_default() }
