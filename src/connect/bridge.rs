//! 豆包客户端会话桥：把豆包 /chat/completion 转为 OpenAI Chat Completions 兼容接口。
//! 纯 Rust 原生实现（std TcpListener + ureq + serde_json），不依赖 Node/Python/WebView。
//! 语义对齐 owdnys/dsh-doubao-connect 0.1.0（首轮新建豆包会话、续轮复用会话、本地标题回答、
//! 工具调用 <tool_call> 协议、系统提示默认丢弃、空回复退避重试、上游单请求串行）。

use crate::dock::store::{self, DockHandle};
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::collections::VecDeque;
use std::fs;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::{Duration, Instant};

pub const BRIDGE_VERSION: &str = "2026-12-20.1-rust";
pub const DEFAULT_PORT: u16 = 18764;
const BOT_ID: &str = "7338286299411103781";
const DEFAULT_UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/147.0.7727.149 Safari/537.36 SamanthaDoubao/2.39.20";

#[derive(Clone, Debug)]
pub struct ConnectModel {
    pub id: &'static str,
    pub name: &'static str,
    pub key: &'static str,
    pub deep_think: bool,
}

pub const MODELS: &[ConnectModel] = &[
    ConnectModel { id: "auto", name: "自动", key: "9", deep_think: false },
    ConnectModel { id: "doubao-2-1-lite", name: "豆包 2.1 Lite", key: "seed-lite-7b", deep_think: false },
    ConnectModel { id: "doubao-2-1-pro", name: "豆包 2.1 Pro", key: "5", deep_think: false },
    ConnectModel { id: "deepseek-v4-1-flash", name: "DeepSeek V4.1 Flash", key: "person-deepseek-v4-1-flash-261017", deep_think: false },
    ConnectModel { id: "glm-5-4", name: "GLM 5.4", key: "person-glm-5-4", deep_think: false },
    ConnectModel { id: "qwen4-max", name: "Qwen 4 Max", key: "person-qwen4-max", deep_think: false },
    ConnectModel { id: "kimi-k3-1-pro", name: "Kimi K3.1 Pro", key: "person-kimi-k3-1-pro-261111", deep_think: false },
    ConnectModel { id: "kimi-k3-1-pro-highspeed", name: "Kimi K3.1 Pro 高速", key: "person-kimi-k3-1-pro-highspeed-261111", deep_think: false },
    ConnectModel { id: "kimi-k3", name: "Kimi K3", key: "person-kimi-k3-261111", deep_think: false },
    ConnectModel { id: "glm-5-3", name: "GLM 5.3", key: "person-glm-5-3-261111", deep_think: false },
    ConnectModel { id: "glm-5-3-flash", name: "GLM 5.3 Flash", key: "person-glm-5-3-flash-261111", deep_think: false },
];

pub fn model_by_id(id: &str) -> &'static ConnectModel {
    MODELS.iter().find(|m| m.id == id).unwrap_or(&MODELS[0])
}

fn env_or(k: &str, d: &str) -> String {
    std::env::var(k).ok().filter(|s| !s.trim().is_empty()).unwrap_or_else(|| d.to_string())
}

fn log_path() -> PathBuf {
    if let Ok(p) = std::env::var("DOUBAO_CONNECT_LOG") {
        if !p.trim().is_empty() { return PathBuf::from(p); }
    }
    let base = std::env::var("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or_else(|_| {
        PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| "/tmp".into())).join(".config")
    });
    base.join("doubao-desktop").join("connect.log")
}

fn uuid() -> String {
    let mut bytes = [0u8; 16];
    if let Ok(mut f) = fs::File::open("/dev/urandom") {
        let _ = f.read_exact(&mut bytes);
    } else {
        let n = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
        bytes.copy_from_slice(&n.to_le_bytes());
    }
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    format!("{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
        bytes[8], bytes[9], bytes[10], bytes[11], bytes[12], bytes[13], bytes[14], bytes[15])
}

fn form_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') { out.push(b as char); }
        else { out.push_str(&format!("%{:02X}", b)); }
    }
    out
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) { out.push(v); i += 3; continue; }
        }
        out.push(bytes[i]); i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

// ---------------------------------------------------------------- 会话凭据

#[derive(Clone, Debug, Default)]
pub struct ResolvedSession {
    pub cookie: String,
    pub session_id: String,
    pub device_id: String,
    pub source: String,
    pub account_name: String,
}

fn user_data_candidates() -> Vec<PathBuf> {
    let mut v = Vec::new();
    if let Ok(p) = std::env::var("DOUBAO_USER_DATA") { if !p.trim().is_empty() { v.push(PathBuf::from(p)); } }
    if let Ok(p) = std::env::var("LOCALAPPDATA") { if !p.trim().is_empty() { v.push(PathBuf::from(p).join("Doubao").join("User Data")); } }
    if let Ok(h) = std::env::var("HOME") {
        v.push(PathBuf::from(&h).join(".config").join("Doubao").join("User Data"));
        v.push(PathBuf::from(&h).join(".config").join("doubao"));
    }
    v
}

fn find_multi_sids(v: &Value, depth: usize) -> Option<String> {
    if depth > 8 { return None; }
    match v {
        Value::Object(m) => {
            if let Some(Value::String(s)) = m.get("x-tt-multi-sids") {
                if !s.is_empty() { return Some(s.clone()); }
            }
            for (k, val) in m {
                if k == "x-tt-multi-sids" {
                    if let Some(s) = val.as_str() { if !s.is_empty() { return Some(s.to_string()); } }
                }
                if let Some(found) = find_multi_sids(val, depth + 1) { return Some(found); }
            }
            None
        }
        Value::Array(a) => a.iter().find_map(|x| find_multi_sids(x, depth + 1)),
        Value::String(s) if s.trim_start().starts_with('{') || s.trim_start().starts_with('[') => {
            serde_json::from_str::<Value>(s).ok().and_then(|x| find_multi_sids(&x, depth + 1))
        }
        _ => None,
    }
}

/// 读取豆包客户端 Local State 中的 sessionid / device_id（与上游 dsh-doubao-connect 相同）。
pub fn read_session_from_local_state() -> (String, String) {
    for dir in user_data_candidates() {
        if dir.as_os_str().is_empty() { continue; }
        let p = dir.join("Local State");
        let Ok(raw) = fs::read_to_string(&p) else { continue };
        let Ok(state) = serde_json::from_str::<Value>(&raw) else { continue };
        let device_id = state.pointer("/aha/device/device_id").and_then(|x| x.as_str())
            .or_else(|| state.pointer("/aha/device/install_id").and_then(|x| x.as_str()))
            .unwrap_or("").to_string();
        let mut session_id = String::new();
        if let Some(enterprise) = state.pointer("/saman/local_storage_app_for_web/enterprise").and_then(|x| x.as_str()) {
            if let Ok(ls) = serde_json::from_str::<Value>(enterprise) {
                if let Some(multi) = find_multi_sids(&ls, 0) {
                    let decoded = percent_decode(&multi);
                    session_id = decoded.split_once(':').map(|(_, b)| b.to_string()).unwrap_or(decoded);
                }
            }
        }
        if session_id.is_empty() {
            if let Some(multi) = find_multi_sids(&state, 0) {
                let decoded = percent_decode(&multi);
                session_id = decoded.split_once(':').map(|(_, b)| b.to_string()).unwrap_or(decoded);
            }
        }
        return (session_id, device_id);
    }
    (String::new(), String::new())
}

fn cookie_has_sessionid(cookie: &str) -> bool {
    cookie.split(';').any(|p| p.trim().starts_with("sessionid=") && p.trim().len() > 10)
}

/// 凭据优先级：环境变量 DOUBAO_SESSIONID > 豆包驿站当前账号（或指定账号）> Local State。
pub fn resolve_session(handle: &DockHandle) -> ResolvedSession {
    if let Ok(sid) = std::env::var("DOUBAO_SESSIONID") {
        if !sid.trim().is_empty() {
            return ResolvedSession {
                cookie: format!("sessionid={}", sid.trim()),
                session_id: sid.trim().to_string(),
                device_id: std::env::var("DOUBAO_DEVICE_ID").unwrap_or_default(),
                source: "环境变量 DOUBAO_SESSIONID".into(),
                account_name: String::new(),
            };
        }
    }
    if let Some(acc) = handle.selected() {
        if cookie_has_sessionid(&acc.cookie) {
            let sid = acc.cookie.split(';').find_map(|p| {
                let (k, v) = p.trim().split_once('=')?;
                if k.trim() == "sessionid" { Some(v.trim().to_string()) } else { None }
            }).unwrap_or_default();
            let device_id = acc.query.get("device_id").cloned().unwrap_or_default();
            return ResolvedSession {
                cookie: acc.cookie.clone(), session_id: sid, device_id,
                source: format!("豆包驿站账号：{}", acc.name), account_name: acc.name.clone(),
            };
        }
    }
    let (sid, dev) = read_session_from_local_state();
    if !sid.is_empty() {
        return ResolvedSession { cookie: format!("sessionid={}", sid), session_id: sid, device_id: dev, source: "豆包客户端 Local State".into(), account_name: String::new() };
    }
    ResolvedSession {
        cookie: String::new(),
        session_id: String::new(),
        device_id: std::env::var("DOUBAO_DEVICE_ID").unwrap_or_default(),
        source: "未找到（请先在豆包驿站登录账号，或设置 DOUBAO_SESSIONID）".into(),
        account_name: String::new(),
    }
}

// ---------------------------------------------------------------- 请求整形（对齐上游）

fn content_to_text(content: &Value) -> String {
    match content {
        Value::String(s) => s.clone(),
        Value::Array(a) => a.iter().map(|p| match p {
            Value::String(s) => s.clone(),
            Value::Object(m) => if m.get("type").and_then(|x| x.as_str()) == Some("text") {
                m.get("text").and_then(|x| x.as_str()).unwrap_or("").to_string()
            } else { String::new() },
            _ => String::new(),
        }).filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n"),
        _ => String::new(),
    }
}

const TOOL_PROTOCOL: &str = "你可以使用工具来完成任务，可用的工具如下（参数里带 ? 的是可选）：\n\n%s\n\n需要调用工具时，只输出下面这种标签，标签独占一行，前面不要解释、不要说自己没有权限：\n<tool_call>{\"name\":\"read_file\",\"arguments\":{\"path\":\"a.txt\"}}</tool_call>\n\n要连续调用多个工具就输出多行这样的标签。系统执行后会以“工具结果”继续这轮对话，你再据此回答。不需要工具时正常回答，不要输出标签。";

fn compact_schema(params: &Value) -> String {
    let Some(obj) = params.as_object() else { return "{}".into() };
    if obj.get("type").and_then(|x| x.as_str()) != Some("object") { return "{}".into(); }
    let Some(props) = obj.get("properties").and_then(|x| x.as_object()) else { return "{}".into() };
    let required: Vec<&str> = obj.get("required").and_then(|x| x.as_array()).map(|a| a.iter().filter_map(|x| x.as_str()).collect()).unwrap_or_default();
    let parts: Vec<String> = props.iter().take(8).map(|(k, v)| {
        let ty = v.get("type").and_then(|x| x.as_str()).unwrap_or("any");
        format!("{}{}:{}", k, if required.contains(&k.as_str()) { "" } else { "?" }, ty)
    }).collect();
    format!("{{{}}}", parts.join(", "))
}

fn describe_tools(tools: &[Value]) -> String {
    tools.iter().map(|t| {
        let f = t.get("function").unwrap_or(t);
        let name = f.get("name").and_then(|x| x.as_str()).unwrap_or("");
        let desc: String = f.get("description").and_then(|x| x.as_str()).unwrap_or("").split_whitespace().collect::<Vec<_>>().join(" ").chars().take(80).collect();
        format!("- {}：{}\n  参数 {}", name, desc, compact_schema(f.get("parameters").unwrap_or(&Value::Null)))
    }).collect::<Vec<_>>().join("\n")
}

fn safe_parse_args(v: &Value) -> Value {
    match v {
        Value::String(s) => serde_json::from_str(s).unwrap_or_else(|_| json!({})),
        Value::Null => json!({}),
        other => other.clone(),
    }
}

fn is_refusal_turn(text: &str) -> bool {
    ["无法直接读取", "无法读取", "无法直接访问", "无法访问", "没有直接读取", "没有读取权限", "没有直接访问权限", "不能直接读取", "没法读取", "做不到读取"]
        .iter().any(|x| text.contains(x))
}

fn json_hash(v: &Value) -> String {
    let s = serde_json::to_string(v).unwrap_or_default();
    let mut h = Sha256::new();
    h.update(s.as_bytes());
    format!("{:x}", h.finalize())
}

fn is_reminder(text: &str) -> bool { text.contains("<system-reminder>") }

pub fn build_transcript(messages: &[Value], tools: &[Value], budget: usize, drop_system: bool, tools_mode: &str) -> String {
    let mut sys: Vec<String> = Vec::new();
    let mut rest: Vec<String> = Vec::new();
    let tool_result_limit = 1600usize;
    for m in messages {
        let role = m.get("role").and_then(|x| x.as_str()).unwrap_or("");
        let text = content_to_text(m.get("content").unwrap_or(&Value::Null));
        if role == "system" || role == "developer" {
            if !drop_system && !text.trim().is_empty() { sys.push(format!("【系统】\n{}", text.chars().take(6000).collect::<String>())); }
        } else if role == "user" {
            if text.trim().is_empty() { continue; }
            if is_reminder(&text) {
                if !drop_system { sys.push(format!("【上下文】\n{}", text.chars().take(4000).collect::<String>())); }
                continue;
            }
            rest.push(format!("【用户】\n{}", text));
        } else if role == "assistant" {
            let calls = m.get("tool_calls").and_then(|x| x.as_array()).cloned().unwrap_or_default();
            let mut call_parts = Vec::new();
            for c in &calls {
                let f = c.get("function").unwrap_or(c);
                let name = f.get("name").and_then(|x| x.as_str()).unwrap_or("");
                let args = safe_parse_args(f.get("arguments").unwrap_or(&Value::Null));
                call_parts.push(format!("<tool_call>{}</tool_call>", json!({"name": name, "arguments": args})));
            }
            let call_text = call_parts.join("\n");
            if !tools.is_empty() && calls.is_empty() && is_refusal_turn(&text) { continue; }
            let body = [text, call_text].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n");
            if !body.trim().is_empty() { rest.push(format!("【助手】\n{}", body)); }
        } else if role == "tool" {
            let name = m.get("name").or_else(|| m.get("tool_call_id")).and_then(|x| x.as_str()).unwrap_or("tool");
            let cut = if text.chars().count() > tool_result_limit {
                format!("{}…（结果已截断，共 {} 字）", text.chars().take(tool_result_limit).collect::<String>(), text.chars().count())
            } else { text };
            rest.push(format!("【工具结果 {}】\n{}", name, cut));
        }
    }
    let sys_text = sys.join("\n\n");
    let tools_text = if tools.is_empty() { String::new() } else if tools_mode == "names" {
        let names: Vec<&str> = tools.iter().map(|t| t.get("function").unwrap_or(t).get("name").and_then(|x| x.as_str()).unwrap_or("")).collect();
        format!("【系统】可用工具（详细参数见前文对话）：{}\n调用格式同前：<tool_call>{{\"name\":\"工具名\",\"arguments\":{{...}}}}</tool_call>", names.join(", "))
    } else {
        format!("【系统】\n{}", TOOL_PROTOCOL.replace("%s", &describe_tools(tools)))
    };
    let tail = "\n\n【助手】";
    let fixed = sys_text.chars().count() + tools_text.chars().count() + tail.chars().count();
    let room = budget.saturating_sub(fixed).max(4000);
    let mut body = rest.join("\n\n");
    let body_len = body.chars().count();
    if body_len > room {
        let omitted = body_len - room;
        let keep: String = body.chars().skip(body_len - room).collect();
        body = format!("……（较早对话已截断，共省略 {} 字）\n\n{}", omitted, keep);
    }
    let tool_reminder = if !tools.is_empty() {
        "【系统】你有工具可以直接操作用户的电脑（读写文件、执行命令等）。如果你想说“无法读取本地文件”，那是错的——能靠工具完成的事，直接输出 <tool_call> 标签调用工具，不要用文字推脱，也不要让用户自己去跑代码。"
    } else { "" };
    let parts: Vec<String> = [sys_text, tools_text, body, tool_reminder.to_string()].into_iter().filter(|s| !s.is_empty()).collect();
    format!("{}{}", parts.join("\n\n"), tail)
}

fn extract_tool_calls(text: &str) -> Vec<(String, Value)> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find("<tool_call>") {
        let after = &rest[start + "<tool_call>".len()..];
        let Some(end) = after.find("</tool_call>") else { break };
        let inside = after[..end].trim();
        if let Ok(v) = serde_json::from_str::<Value>(inside) {
            if let Some(name) = v.get("name").and_then(|x| x.as_str()) {
                if !name.is_empty() {
                    let args = v.get("arguments").cloned().unwrap_or_else(|| json!({}));
                    out.push((name.to_string(), args));
                }
            }
        }
        rest = &after[end + "</tool_call>".len()..];
    }
    out
}

fn strip_tool_calls(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(start) = rest.find("<tool_call>") {
        out.push_str(&rest[..start]);
        let after = &rest[start..];
        if let Some(end) = after.find("</tool_call>") { rest = &after[end + "</tool_call>".len()..]; } else { rest = ""; break; }
    }
    out.push_str(rest);
    out.trim().to_string()
}

fn estimate_tokens(text: &str) -> usize { (text.chars().count() / 2).max(1) }

fn clean_title(text: &str) -> String {
    let t: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let t = t.trim_matches(|c| matches!(c, '"' | '\'' | '“' | '”' | '‘' | '’')).trim();
    if t.is_empty() { return "新对话".into(); }
    if t.chars().count() > 24 { format!("{}…", t.chars().take(24).collect::<String>()) } else { t.to_string() }
}

/// 检测 DSH 的会话标题生成/更新请求（本地直接回答，不消耗豆包会话）。
pub fn detect_title_request(messages: &[Value]) -> Option<String> {
    for m in messages.iter().rev() {
        if m.get("role").and_then(|x| x.as_str()) != Some("user") { continue; }
        let text = content_to_text(m.get("content").unwrap_or(&Value::Null)).trim().to_string();
        let lower = text.to_lowercase();
        if lower.starts_with("generate the session title from this json array of human messages:") {
            let idx = text.find(':').map(|i| i + 1).unwrap_or(0);
            let tail = text[idx..].trim();
            if let Ok(Value::Array(arr)) = serde_json::from_str::<Value>(tail) {
                if let Some(last) = arr.last() {
                    return Some(clean_title(last.get("text").and_then(|x| x.as_str()).unwrap_or("")));
                }
            }
            return Some("新对话".into());
        }
        if lower.starts_with("update the session title from this json object:") {
            let idx = text.find(':').map(|i| i + 1).unwrap_or(0);
            let tail = text[idx..].trim();
            if let Ok(obj) = serde_json::from_str::<Value>(tail) {
                let arr = obj.get("messages").and_then(|x| x.as_array());
                let last_text = arr.and_then(|a| a.last()).and_then(|m| m.get("text")).and_then(|x| x.as_str()).unwrap_or("");
                let cur = obj.get("currentTitle").and_then(|x| x.as_str()).unwrap_or("");
                return Some(clean_title(if last_text.is_empty() { cur } else { last_text }));
            }
            return Some("新对话".into());
        }
        return None;
    }
    None
}

// ---------------------------------------------------------------- 会话映射

#[derive(Clone)]
struct ConvState {
    conversation_id: String,
    section_id: String,
    local_conversation_id: String,
    sent_count: usize,
    prefix_hash: String,
    updated_at: u128,
}

struct ConvReq {
    conversation_id: String,
    section_id: String,
    local_conversation_id: String,
    create: bool,
}

#[derive(Clone, Default)]
struct AckMeta { conversation_id: String, section_id: String }

fn find_conv(states: &[ConvState], messages: &[Value]) -> Option<ConvState> {
    for st in states.iter().rev() {
        if st.sent_count == 0 || st.sent_count > messages.len() { continue; }
        if json_hash(&Value::Array(messages[..st.sent_count].to_vec())) == st.prefix_hash { return Some(st.clone()); }
    }
    None
}

fn upsert_conv(states: &mut Vec<ConvState>, entry: ConvState) {
    if let Some(pos) = states.iter().position(|s| s.local_conversation_id == entry.local_conversation_id) {
        states[pos] = entry;
    } else { states.push(entry); }
    states.sort_by_key(|s| s.updated_at);
    while states.len() > 80 { states.remove(0); }
}

// ---------------------------------------------------------------- 上游调用

struct BridgeErr { http: u16, kind: String, message: String }
impl BridgeErr {
    fn new(http: u16, kind: &str, msg: impl Into<String>) -> Self { BridgeErr { http, kind: kind.into(), message: msg.into() } }
}

struct Permit { busy: Arc<(Mutex<bool>, Condvar)> }
impl Permit {
    fn acquire(shared: &Arc<(Mutex<bool>, Condvar)>) -> Permit {
        let busy = shared.clone();
        {
            let (lock, cv) = &*busy;
            let mut b = lock.lock().unwrap();
            while *b { b = cv.wait(b).unwrap(); }
            *b = true;
        }
        Permit { busy }
    }
}
impl Drop for Permit {
    fn drop(&mut self) {
        let (lock, cv) = &*self.busy;
        *lock.lock().unwrap() = false;
        cv.notify_one();
    }
}

struct StreamOutcome {
    full: String,
    ack: AckMeta,
}

struct Frame { event: String, data: String }

fn extract_frames(buf: &mut String) -> Vec<Frame> {
    let mut out = Vec::new();
    loop {
        let sep = buf.find("\n\n").map(|i| (i, 2)).or_else(|| buf.find("\r\n\r\n").map(|i| (i, 4)));
        let Some((idx, slen)) = sep else { break };
        let block = buf[..idx].to_string();
        buf.drain(..idx + slen);
        let mut event = String::new();
        let mut data: Vec<String> = Vec::new();
        for line in block.split('\n') {
            let line = line.strip_suffix('\r').unwrap_or(line);
            if line.starts_with("event:") { event = line[6..].trim().to_string(); }
            else if line.starts_with("data:") { data.push(line[5..].trim().to_string()); }
        }
        if !event.is_empty() || !data.is_empty() { out.push(Frame { event, data: data.join("\n") }); }
    }
    out
}

fn query_string(device_id: &str) -> String {
    let params = [
        ("aid", "582478".to_string()), ("channel", "win".to_string()),
        ("chromium_version", "147.0.7727.149".to_string()), ("client_platform", "pc_client".to_string()),
        ("device_id", if device_id.is_empty() { "0".to_string() } else { device_id.to_string() }),
        ("device_platform", "web".to_string()), ("doubao_device_platform", "desktop".to_string()),
        ("doubao_pc_version", "2.39.20".to_string()),
        ("fp", format!("verify_{}", if device_id.is_empty() { "0" } else { device_id })),
        ("language", "zh".to_string()), ("os", "windows".to_string()), ("pc_version", "2.39.20".to_string()),
        ("pkg_type", "release_version".to_string()), ("real_aid", "582478".to_string()),
        ("region", "CN".to_string()), ("runtime", "web".to_string()), ("runtime_version", "3.49.9".to_string()),
        ("samantha_web", "1".to_string()), ("sys_region", "CN".to_string()),
        ("tea_uuid", if device_id.is_empty() { "0".to_string() } else { device_id.to_string() }),
        ("tz_name", "Asia/Shanghai".to_string()), ("use_olympus_account", "1".to_string()),
        ("version_code", "20800".to_string()), ("web_platform", "desktop".to_string()),
        ("web_tab_id", uuid()),
    ];
    params.iter().map(|(k, v)| format!("{}={}", k, form_encode(v))).collect::<Vec<_>>().join("&")
}

fn build_body(text: &str, model: &ConnectModel, conv: &ConvReq, agent_mode: i64) -> Value {
    let creating = conv.create;
    let deep_think = model.deep_think || std::env::var("DOUBAO_THINK").map(|v| v == "1" || v.eq_ignore_ascii_case("true")).unwrap_or(false);
    let mut option = Map::new();
    option.insert("create_time_ms".into(), json!(chrono::Utc::now().timestamp_millis()));
    option.insert("agent_mode".into(), json!(agent_mode));
    option.insert("need_deep_think".into(), json!(if deep_think { 10001 } else { 0 }));
    option.insert("scene_type".into(), json!(0));
    option.insert("unique_key".into(), json!(uuid()));
    option.insert("start_seq".into(), json!(0));
    option.insert("need_create_conversation".into(), json!(creating));
    option.insert("conversation_init_option".into(), json!({"project_id":"","need_ack_conversation":true}));
    option.insert("sse_recv_event_options".into(), json!({"support_chunk_delta":true}));
    option.insert("support_lazy_fetch_stream".into(), json!(true));
    option.insert("is_old_user".into(), json!(true));
    if !model.key.is_empty() {
        option.insert("conversation_init_ext".into(), json!({"model_item_key":model.key,"reasoning_effort":"5","mode_id":"3"}));
    }
    json!({
        "client_meta": {
            "local_conversation_id": conv.local_conversation_id,
            "conversation_id": if creating { "" } else { &conv.conversation_id },
            "bot_id": BOT_ID,
            "last_section_id": if creating { "" } else { &conv.section_id },
            "last_message_index": null,
            "local_permissions": [],
        },
        "messages": [{
            "local_message_id": uuid(),
            "content_block": [{
                "block_type": 10000,
                "content": {"text_block": {"text": text, "pc_event_block": ""}},
                "block_id": uuid(), "parent_id": "", "meta_info": [], "extra_info": {}, "append_fields": [],
            }],
            "message_status": 0,
        }],
        "option": Value::Object(option),
    })
}

struct Share {
    handle: DockHandle,
    port: u16,
    system_mode: String,
    max_context_chars: usize,
    agent_mode: i64,
    base_url: String,
    agent: ureq::Agent,
    convs: Mutex<Vec<ConvState>>,
    upstream: Arc<(Mutex<bool>, Condvar)>,
    last_error: Mutex<String>,
    logs: Mutex<VecDeque<String>>,
}

impl Share {
    fn log(&self, msg: &str) {
        let line = format!("{} {}", chrono::Local::now().format("%Y-%m-%d %H:%M:%S"), msg);
        if let Some(p) = log_path().parent() { let _ = fs::create_dir_all(p); }
        if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(log_path()) {
            let _ = writeln!(f, "{}", line);
        }
        if let Ok(mut q) = self.logs.lock() {
            q.push_back(line);
            while q.len() > 120 { q.pop_front(); }
        }
    }
    fn set_error(&self, e: &str) { if let Ok(mut x) = self.last_error.lock() { *x = e.to_string(); } }
}

fn open_upstream(share: &Share, transcript: &str, model: &ConnectModel, conv: &ConvReq) -> Result<(ureq::http::Response<ureq::Body>, Permit), BridgeErr> {
    let session = resolve_session(&share.handle);
    if session.session_id.is_empty() && !cookie_has_sessionid(&session.cookie) {
        return Err(BridgeErr::new(401, "session_missing", "未找到豆包登录态（sessionid）。请先在豆包驿站登录账号，或设置 DOUBAO_SESSIONID。"));
    }
    let permit = Permit::acquire(&share.upstream);
    let base = share.base_url.trim_end_matches('/');
    let url = format!("{}/chat/completion?{}", base, query_string(&session.device_id));
    let body = build_body(transcript, model, conv, share.agent_mode);
    let ua = std::env::var("DOUBAO_CONNECT_UA").unwrap_or_else(|_| DEFAULT_UA.to_string());
    let req = share.agent.post(&url)
        .header("content-type", "application/json")
        .header("cookie", &session.cookie)
        .header("user-agent", &ua)
        .header("agw-js-conv", "str, str")
        .header("accept", "*/*")
        .header("origin", base)
        .header("referer", &format!("{}/chat/", base));
    let mut resp = match req.send_json(body) {
        Ok(r) => r,
        Err(e) => {
            let msg = format!("连接豆包上游失败：{}", e);
            return Err(BridgeErr::new(502, "upstream_connect", msg));
        }
    };
    let status = resp.status().as_u16();
    if status != 200 {
        let text = resp.body_mut().read_to_string().unwrap_or_default();
        let kind = match status { 401 | 403 => "session_dead", 402 => "hard_credit", 429 => "soft_rate", 500.. => "server", _ => "client" };
        let http = match kind { "session_dead" => 401, "hard_credit" => 402, "soft_rate" => 429, _ => 502 };
        return Err(BridgeErr::new(http, kind, format!("豆包上游返回 {}: {}", status, text.chars().take(300).collect::<String>())));
    }
    Ok((resp, permit))
}

fn moderation_hit(s: &str) -> bool {
    s.contains("涉嫌违反") || s.contains("使用规范") || s.contains("内容违规") || s.to_lowercase().contains("content policy")
}

/// 读取一次上游 SSE，把正文增量交给 on_piece。返回完整正文与 ACK 会话信息。
fn consume_upstream(share: &Share, transcript: &str, model: &ConnectModel, conv: &ConvReq, on_piece: &mut dyn FnMut(&str) -> Result<(), BridgeErr>) -> Result<StreamOutcome, BridgeErr> {
    let (mut resp, _permit) = open_upstream(share, transcript, model, conv)?;
    let mut reader = resp.body_mut().as_reader();
    let mut buf = String::new();
    let mut sse_buf = String::new();
    let mut bytes = [0u8; 16384];
    let mut full = String::new();
    let mut ack = AckMeta { conversation_id: conv.conversation_id.clone(), section_id: conv.section_id.clone() };
    let mut ended = false;
    loop {
        match reader.read(&mut bytes) {
            Ok(0) => break,
            Ok(n) => {
                buf.push_str(&String::from_utf8_lossy(&bytes[..n]));
                sse_buf.push_str(&buf);
                buf.clear();
                let frames = extract_frames(&mut sse_buf);
                for fr in frames {
                    if fr.event == "SSE_REPLY_END" {
                        if let Ok(v) = serde_json::from_str::<Value>(&fr.data) {
                            if v.get("end_type").and_then(|x| x.as_i64()) == Some(3) { ended = true; }
                        }
                        if ended { break; }
                        continue;
                    }
                    if fr.event == "SSE_ACK" {
                        if let Ok(v) = serde_json::from_str::<Value>(&fr.data) {
                            if let Some(meta) = v.get("ack_client_meta") {
                                if let Some(id) = meta.get("conversation_id").and_then(|x| x.as_str()) { if !id.is_empty() { ack.conversation_id = id.to_string(); } }
                                if let Some(sec) = meta.get("section_id").and_then(|x| x.as_str()) { if !sec.is_empty() { ack.section_id = sec.to_string(); } }
                            }
                        }
                        continue;
                    }
                    if fr.event == "CHUNK_DELTA" {
                        if let Ok(v) = serde_json::from_str::<Value>(&fr.data) {
                            if let Some(t) = v.get("text").and_then(|x| x.as_str()) {
                                if !t.is_empty() { full.push_str(t); on_piece(t)?; }
                            }
                        }
                        continue;
                    }
                    if fr.event != "STREAM_CHUNK" && fr.event != "STREAM_MSG_NOTIFY" { continue; }
                    let Ok(payload) = serde_json::from_str::<Value>(&fr.data) else { continue };
                    if fr.event.to_uppercase().contains("ERROR") {
                        return Err(BridgeErr::new(502, "upstream_event_error", format!("豆包事件错误 {}: {}", payload.get("code").and_then(|x| x.as_i64()).unwrap_or(-1), payload.get("msg").or_else(|| payload.get("message")).and_then(|x| x.as_str()).unwrap_or(""))));
                    }
                    if let Some(code) = payload.get("code").and_then(|x| x.as_i64()) {
                        if code != 0 {
                            return Err(BridgeErr::new(502, "upstream_code", format!("豆包返回错误码 {}: {}", code, payload.get("msg").or_else(|| payload.get("message")).and_then(|x| x.as_str()).unwrap_or(""))));
                        }
                    }
                    let mut blocks: Vec<Value> = Vec::new();
                    if let Some(ops) = payload.get("patch_op").and_then(|x| x.as_array()) {
                        for op in ops {
                            if op.get("patch_object").and_then(|x| x.as_i64()) != Some(1) { continue; }
                            if let Some(bs) = op.pointer("/patch_value/content_block").and_then(|x| x.as_array()) { blocks.extend(bs.clone()); }
                        }
                    }
                    if fr.event == "STREAM_MSG_NOTIFY" {
                        if let Some(bs) = payload.pointer("/content/content_block").and_then(|x| x.as_array()) { blocks.extend(bs.clone()); }
                    }
                    for b in blocks {
                        if b.get("block_type").and_then(|x| x.as_i64()) != Some(10000) { continue; }
                        if b.get("parent_id").and_then(|x| x.as_str()).map(|s| !s.is_empty()).unwrap_or(false) { continue; }
                        if let Some(t) = b.pointer("/content/text_block/text").and_then(|x| x.as_str()) {
                            if !t.is_empty() { full.push_str(t); on_piece(t)?; }
                        }
                    }
                    if ended { break; }
                }
                if ended { break; }
            }
            Err(e) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {
                return Err(BridgeErr::new(504, "upstream_timeout", "豆包上游读取超时"));
            }
            Err(e) => return Err(BridgeErr::new(502, "upstream_read", format!("读取豆包上游流失败：{}", e))),
        }
    }
    Ok(StreamOutcome { full, ack })
}

// ---------------------------------------------------------------- OpenAI HTTP 服务

fn http_respond(stream: &mut TcpStream, status: u16, ctype: &str, extra: &str, body: &str) {
    let reason = match status { 200 => "OK", 204 => "No Content", 400 => "Bad Request", 401 => "Unauthorized", 402 => "Payment Required", 404 => "Not Found", 405 => "Method Not Allowed", 429 => "Too Many Requests", 500 => "Internal Server Error", 502 => "Bad Gateway", 504 => "Gateway Timeout", _ => "Error" };
    let head = format!("HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nAccess-Control-Allow-Origin: *\r\nAccess-Control-Allow-Headers: *\r\nAccess-Control-Allow-Methods: GET, POST, OPTIONS\r\nConnection: close\r\n{}\r\n", status, reason, ctype, body.as_bytes().len(), extra);
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(body.as_bytes());
    let _ = stream.flush();
}

fn http_json(stream: &mut TcpStream, status: u16, v: &Value) {
    http_respond(stream, status, "application/json; charset=utf-8", "", &v.to_string());
}

fn chunk_send(stream: &mut TcpStream, s: &str) -> std::io::Result<()> {
    stream.write_all(format!("{:x}\r\n", s.as_bytes().len()).as_bytes())?;
    stream.write_all(s.as_bytes())?;
    stream.write_all(b"\r\n")?;
    stream.flush()
}

fn sse_chunk(id: &str, model: &str, delta: Value, finish: Option<&str>) -> String {
    format!("data: {}\n\n", json!({
        "id": id, "object": "chat.completion.chunk", "created": chrono::Utc::now().timestamp(),
        "model": model, "choices": [{"index": 0, "delta": delta, "finish_reason": finish}],
    }))
}

fn start_sse(stream: &mut TcpStream) {
    let _ = stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream; charset=utf-8\r\nCache-Control: no-cache\r\nTransfer-Encoding: chunked\r\nAccess-Control-Allow-Origin: *\r\nConnection: close\r\n\r\n");
    let _ = stream.flush();
}

fn remember_conversation(share: &Share, conv: &ConvReq, ack: &AckMeta, all_msgs: &[Value]) {
    let conv_id = if !ack.conversation_id.is_empty() { ack.conversation_id.clone() } else { conv.conversation_id.clone() };
    if conv_id.is_empty() { return; }
    let entry = ConvState {
        conversation_id: conv_id,
        section_id: if !ack.section_id.is_empty() { ack.section_id.clone() } else { conv.section_id.clone() },
        local_conversation_id: conv.local_conversation_id.clone(),
        sent_count: all_msgs.len(),
        prefix_hash: json_hash(&Value::Array(all_msgs.to_vec())),
        updated_at: std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0),
    };
    let mut states = share.convs.lock().unwrap();
    upsert_conv(&mut states, entry);
}

fn model_count_prompt(model: &ConnectModel) -> usize { model.name.chars().count() }

fn handle_chat(share: &Arc<Share>, stream: &mut TcpStream, payload: &Value, method: &str) {
    let started = Instant::now();
    share.set_error("");
    let model_id = payload.get("model").and_then(|x| x.as_str()).unwrap_or("auto");
    let model = model_by_id(model_id);
    let empty_vec: Vec<Value> = Vec::new();
    let all_msgs: Vec<Value> = payload.get("messages").and_then(|x| x.as_array()).cloned().unwrap_or_else(|| empty_vec.clone());
    let tools: Vec<Value> = payload.get("tools").and_then(|x| x.as_array()).cloned().unwrap_or_default();
    let streaming = payload.get("stream").and_then(|x| x.as_bool()).unwrap_or(false);
    let id = format!("chatcmpl-doubao-{}", uuid());

    // 1) 会话标题请求本地回答
    if let Some(title) = detect_title_request(&all_msgs) {
        share.log(&format!("title request answered locally: {:?}", title));
        if !streaming {
            http_json(stream, 200, &json!({
                "id": id, "object": "chat.completion", "created": chrono::Utc::now().timestamp(), "model": model.id,
                "choices": [{"index": 0, "message": {"role": "assistant", "content": title}, "finish_reason": "stop"}],
                "usage": {"prompt_tokens": 1, "completion_tokens": 1, "total_tokens": 2},
            }));
        } else {
            start_sse(stream);
            let _ = chunk_send(stream, &sse_chunk(&id, model.id, json!({"role":"assistant","content": title}), None));
            let _ = chunk_send(stream, &sse_chunk(&id, model.id, json!({}), Some("stop")));
            let _ = chunk_send(stream, "data: [DONE]\n\n");
            let _ = stream.write_all(b"0\r\n\r\n"); let _ = stream.flush();
        }
        return;
    }

    // 2) 前缀匹配：续接同一豆包会话，只发送新增消息
    let mut conv = ConvReq { conversation_id: String::new(), section_id: String::new(), local_conversation_id: format!("local_{}{}", chrono::Utc::now().timestamp_millis(), (uuid().as_bytes()[0] as u32) % 100000), create: true };
    let mut delta_msgs: Vec<Value> = all_msgs.clone();
    let mut used_state = false;
    {
        let states = share.convs.lock().unwrap();
        if let Some(matched) = find_conv(&states, &all_msgs) {
            let rest = &all_msgs[matched.sent_count..];
            let mut k = 0usize;
            while k < rest.len() && rest[k].get("role").and_then(|x| x.as_str()) == Some("assistant") { k += 1; }
            let delta = &rest[k..];
            let has_real = delta.iter().any(|m| {
                let role = m.get("role").and_then(|x| x.as_str()).unwrap_or("");
                if role == "system" || role == "developer" { return false; }
                let t = content_to_text(m.get("content").unwrap_or(&Value::Null));
                !(role == "user" && is_reminder(&t))
            });
            if !delta.is_empty() && has_real {
                delta_msgs = delta.to_vec();
                used_state = true;
                conv = ConvReq { conversation_id: matched.conversation_id, section_id: matched.section_id, local_conversation_id: matched.local_conversation_id, create: false };
            }
        }
    }
    let transcript = build_transcript(&delta_msgs, &tools, share.max_context_chars, share.system_mode != "keep", if used_state { "names" } else { "full" });
    share.log(&format!("prompt model={} chars={} messages={} conv={} delta={}", model.id, transcript.chars().count(), all_msgs.len(), if conv.conversation_id.is_empty() { "new" } else { &conv.conversation_id }, if used_state { delta_msgs.len().to_string() } else { "all".into() }));
    share.log(&format!("prompt-head {:?} prompt-tail {:?}", transcript.chars().take(100).collect::<String>(), transcript.chars().rev().take(150).collect::<String>().chars().rev().collect::<String>()));

    let retry_waits = [2000u64, 5000u64];
    let include_usage = payload.pointer("/stream_options/include_usage").and_then(|x| x.as_bool()).unwrap_or(false);

    // 3) 无工具：真正的流式输出；有工具：完整收集后解析 <tool_call>
    if streaming && tools.is_empty() {
        let mut head_sent = false;
        let mut full = String::new();
        let mut pre_buf = String::new();
        let mut ack = AckMeta { conversation_id: String::new(), section_id: String::new() };
        let mut need_retry = false;
        let mut last_ack = ack.clone();
        let mut emit = |stream: &mut TcpStream, head_sent: &mut bool, piece: &str| -> Result<(), BridgeErr> {
            if piece.is_empty() { return Ok(()); }
            if !*head_sent { start_sse(stream); *head_sent = true; }
            chunk_send(stream, &sse_chunk(&id, model.id, json!({"content": piece}), None)).map_err(|e| BridgeErr::new(500, "client_write", e.to_string()))
        };
        let mut run_once = |stream: &mut TcpStream, head_sent: &mut bool, pre_buf: &mut String, full: &mut String, ack: &mut AckMeta, transcript_arg: &str| -> Result<(), BridgeErr> {
            let mut on_piece = |piece: &str| -> Result<(), BridgeErr> {
                full.push_str(piece);
                if !*head_sent {
                    pre_buf.push_str(piece);
                    if moderation_hit(pre_buf) {
                        return Err(BridgeErr::new(400, "content_blocked", "豆包内容审核拦截：上游判定这次请求涉嫌违反豆包使用规范（多见于系统提示里带越狱/渗透类文本）。可在设置中关闭系统提示转发。"));
                    }
                    if pre_buf.chars().count() < 24 { return Ok(()); }
                    let head = pre_buf.clone(); pre_buf.clear();
                    emit(stream, head_sent, &head)?;
                    return Ok(());
                }
                emit(stream, head_sent, piece)
            };
            let outcome = consume_upstream(share, transcript_arg, model, &conv, &mut on_piece)?;
            ack.conversation_id = outcome.ack.conversation_id;
            ack.section_id = outcome.ack.section_id;
            Ok(())
        };
        if let Err(e) = run_once(stream, &mut head_sent, &mut pre_buf, &mut full, &mut ack, &transcript) {
            if !head_sent { send_upstream_error(stream, &e, share); }
            return;
        }
        if full.is_empty() {
            last_ack = ack.clone();
            need_retry = true;
        }
        if need_retry {
            for w in retry_waits {
                share.log(&format!("empty reply model={} chars={}，{}ms 后重试", model.id, transcript.chars().count(), w));
                thread::sleep(Duration::from_millis(w));
                full.clear();
                ack = last_ack.clone();
                if let Err(e) = run_once(stream, &mut head_sent, &mut pre_buf, &mut full, &mut ack, &transcript) {
                    share.log(&format!("retry failed {}", e.message));
                    continue;
                }
                if !full.is_empty() { break; }
            }
            if full.is_empty() {
                share.log(&format!("empty reply again model={}", model.id));
                if !head_sent {
                    share.set_error("豆包上游未返回内容（常见于瞬时限流，请稍后重试）");
                    http_respond(stream, 429, "application/json; charset=utf-8", "Retry-After: 20\r\n", &json!({"error":{"message":"豆包上游未返回内容（常见于瞬时限流，请稍后重试）","type":"rate_limit_error","code":"upstream_empty"}}).to_string());
                    return;
                }
            }
        }
        if !pre_buf.is_empty() { let tail = pre_buf.clone(); pre_buf.clear(); let _ = emit(stream, &mut head_sent, &tail); }
        if !head_sent { start_sse(stream); head_sent = true; }
        let _ = chunk_send(stream, &sse_chunk(&id, model.id, json!({}), Some("stop")));
        if include_usage {
            let _ = chunk_send(stream, &format!("data: {}\n\n", json!({"id": id, "object":"chat.completion.chunk","created":chrono::Utc::now().timestamp(),"model":model.id,"choices":[],"usage":{"prompt_tokens":estimate_tokens(&transcript),"completion_tokens":estimate_tokens(&full),"total_tokens":estimate_tokens(&transcript)+estimate_tokens(&full)}})));
        }
        let _ = chunk_send(stream, "data: [DONE]\n\n");
        let _ = stream.write_all(b"0\r\n\r\n"); let _ = stream.flush();
        remember_conversation(share, &conv, &ack, &all_msgs);
        share.log(&format!("ttft model={} chars={} {}ms", model.id, transcript.chars().count(), started.elapsed().as_millis()));
        return;
    }

    // 非流式 或 带工具（先完整收集再解析 tool_calls）
    let mut full = String::new();
    let mut ack = AckMeta { conversation_id: String::new(), section_id: String::new() };
    let mut transcript_used = transcript.clone();
    let mut run_collect = |transcript_arg: &str| -> Result<(String, AckMeta), BridgeErr> {
        let mut collected = String::new();
        let mut on_piece = |p: &str| -> Result<(), BridgeErr> { collected.push_str(p); Ok(()) };
        let outcome = consume_upstream(share, transcript_arg, model, &conv, &mut on_piece)?;
        Ok((outcome.full, outcome.ack))
    };
    match run_collect(&transcript) {
        Ok((t, a)) => { full = t; ack = a; }
        Err(e) => { send_upstream_error(stream, &e, share); return; }
    }
    if full.is_empty() {
        for w in retry_waits {
            share.log(&format!("empty reply model={} chars={}，{}ms 后重试（非流式）", model.id, transcript.chars().count(), w));
            thread::sleep(Duration::from_millis(w));
            if transcript.contains("【工具结果") {
                transcript_used = format!("{}\n\n【系统】请直接根据上面的工具结果用文字回答用户，不要再调用工具。", transcript);
            }
            match run_collect(&transcript_used) {
                Ok((t, a)) => { full = t; ack = a; if !full.is_empty() { break; } }
                Err(e) => share.log(&format!("retry failed {}", e.message)),
            }
        }
        if full.is_empty() { full = "（豆包这次没有返回内容，可能是瞬时限流，请再发一次。）".into(); }
    }
    remember_conversation(share, &conv, &ack, &all_msgs);
    let calls = if tools.is_empty() { Vec::new() } else { extract_tool_calls(&full) };
    let visible = if calls.is_empty() { full.clone() } else { strip_tool_calls(&full) };
    if !streaming {
        let message = if calls.is_empty() {
            json!({"role":"assistant","content":visible})
        } else {
            let tc: Vec<Value> = calls.iter().enumerate().map(|(i, (name, args))| json!({
                "id": format!("call_{}_{}", i, &uuid()[..8]), "type":"function",
                "function": {"name": name, "arguments": args.to_string()},
            })).collect();
            json!({"role":"assistant","content": if visible.is_empty() { Value::Null } else { json!(visible) }, "tool_calls": tc})
        };
        http_json(stream, 200, &json!({
            "id": id, "object":"chat.completion", "created": chrono::Utc::now().timestamp(), "model": model.id,
            "choices": [{"index": 0, "message": message, "finish_reason": if calls.is_empty() { "stop" } else { "tool_calls" }}],
            "usage": {"prompt_tokens": estimate_tokens(&transcript), "completion_tokens": estimate_tokens(&full), "total_tokens": estimate_tokens(&transcript)+estimate_tokens(&full)},
        }));
    } else {
        start_sse(stream);
        if !visible.is_empty() {
            let _ = chunk_send(stream, &sse_chunk(&id, model.id, json!({"role":"assistant","content": visible}), None));
        } else {
            let _ = chunk_send(stream, &sse_chunk(&id, model.id, json!({"role":"assistant","content":""}), None));
        }
        if calls.is_empty() {
            let _ = chunk_send(stream, &sse_chunk(&id, model.id, json!({}), Some("stop")));
        } else {
            let deltas: Vec<Value> = calls.iter().enumerate().map(|(i, (name, args))| json!({
                "index": i, "id": format!("call_{}_{}", i, &uuid()[..8]), "type":"function",
                "function": {"name": name, "arguments": args.to_string()},
            })).collect();
            let _ = chunk_send(stream, &sse_chunk(&id, model.id, json!({"tool_calls": deltas}), None));
            let _ = chunk_send(stream, &sse_chunk(&id, model.id, json!({}), Some("tool_calls")));
        }
        if include_usage {
            let _ = chunk_send(stream, &format!("data: {}\n\n", json!({"id": id, "object":"chat.completion.chunk","created":chrono::Utc::now().timestamp(),"model":model.id,"choices":[],"usage":{"prompt_tokens":estimate_tokens(&transcript),"completion_tokens":estimate_tokens(&full),"total_tokens":estimate_tokens(&transcript)+estimate_tokens(&full)}})));
        }
        let _ = chunk_send(stream, "data: [DONE]\n\n");
        let _ = stream.write_all(b"0\r\n\r\n"); let _ = stream.flush();
    }
    let _ = method;
    share.log(&format!("chat done model={} chars={} {}ms", model.id, transcript.chars().count(), started.elapsed().as_millis()));
}

fn send_upstream_error(stream: &mut TcpStream, e: &BridgeErr, share: &Share) {
    share.set_error(&e.message);
    share.log(&format!("error {} {}", e.kind, e.message));
    let typ = if e.kind == "soft_rate" || e.kind == "rate_limit" { "rate_limit_error" } else { "doubao_bridge_error" };
    http_respond(stream, e.http, "application/json; charset=utf-8", if e.http == 429 { "Retry-After: 20\r\n" } else { "" },
        &json!({"error": {"message": e.message, "type": typ, "code": e.kind}}).to_string());
}

fn handle_connection(share: &Arc<Share>, mut stream: TcpStream) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(30)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(120)));
    let mut raw: Vec<u8> = Vec::new();
    let mut buf = [0u8; 8192];
    let head_end;
    loop {
        match stream.read(&mut buf) {
            Ok(0) => return,
            Ok(n) => {
                raw.extend_from_slice(&buf[..n]);
                if let Some(pos) = find_bytes(&raw, b"\r\n\r\n") { head_end = pos + 4; break; }
                if raw.len() > 1024 * 1024 { return; }
            }
            Err(_) => return,
        }
    }
    let header_text = String::from_utf8_lossy(&raw[..head_end - 4]).to_string();
    let mut lines = header_text.lines();
    let req_line = lines.next().unwrap_or("");
    let mut parts = req_line.split_whitespace();
    let method = parts.next().unwrap_or("").to_string();
    let target = parts.next().unwrap_or("/").to_string();
    let path = target.split('?').next().unwrap_or("/").to_string();
    let mut content_length = 0usize;
    let mut expect_continue = false;
    for line in lines {
        if let Some((k, v)) = line.split_once(':') {
            let k = k.trim().to_lowercase();
            if k == "content-length" { content_length = v.trim().parse().unwrap_or(0); }
            if k == "expect" && v.to_lowercase().contains("100-continue") { expect_continue = true; }
        }
    }
    if content_length > 32 * 1024 * 1024 { http_respond(&mut stream, 400, "application/json", "", "{\"error\":{\"message\":\"request too large\"}}"); return; }
    if expect_continue { let _ = stream.write_all(b"HTTP/1.1 100 Continue\r\n\r\n"); let _ = stream.flush(); }
    let mut body = raw[head_end..].to_vec();
    while body.len() < content_length {
        match stream.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => body.extend_from_slice(&buf[..n]),
            Err(_) => break,
        }
    }
    body.truncate(content_length.min(body.len()));

    if method == "OPTIONS" {
        let _ = stream.write_all(b"HTTP/1.1 204 No Content\r\nAccess-Control-Allow-Origin: *\r\nAccess-Control-Allow-Headers: *\r\nAccess-Control-Allow-Methods: GET, POST, OPTIONS\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
        return;
    }
    if method == "GET" && path == "/health" {
        let s = resolve_session(&share.handle);
        let last = share.last_error.lock().map(|x| x.clone()).unwrap_or_default();
        http_json(&mut stream, 200, &json!({"ok": last.is_empty(), "hasSession": !s.session_id.is_empty(), "source": s.source, "lastError": last, "version": BRIDGE_VERSION, "port": share.port}));
        return;
    }
    if method == "GET" && (path == "/v1/models" || path == "/models") {
        let data: Vec<Value> = MODELS.iter().map(|m| json!({"id": m.id, "object": "model", "owned_by": "doubao", "name": m.name, "model_item_key": m.key})).collect();
        http_json(&mut stream, 200, &json!({"object": "list", "data": data}));
        return;
    }
    if method == "POST" && (path == "/v1/chat/completions" || path == "/chat/completions") {
        let payload: Value = match serde_json::from_slice(&body) {
            Ok(v) => v,
            Err(e) => { http_respond(&mut stream, 400, "application/json; charset=utf-8", "", &json!({"error":{"message": format!("invalid JSON: {}", e), "type":"invalid_request_error"}}).to_string()); return; }
        };
        handle_chat(share, &mut stream, &payload, &method);
        return;
    }
    http_respond(&mut stream, 404, "text/plain; charset=utf-8", "", "not found");
}

fn find_bytes(hay: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || hay.len() < needle.len() { return None; }
    hay.windows(needle.len()).position(|w| w == needle)
}

// ---------------------------------------------------------------- 服务启动/停止

pub struct ServerHandle {
    pub port: u16,
    stop: Arc<AtomicBool>,
}

impl ServerHandle {
    pub fn stop(&self) { self.stop.store(true, Ordering::Relaxed); }
}

fn build_share(handle: DockHandle, port: u16) -> Arc<Share> {
    let system_mode = env_or("DOUBAO_SYSTEM_MODE", "drop");
    let max_context_chars: usize = std::env::var("DOUBAO_CONNECT_MAX_CHARS").ok().and_then(|x| x.parse().ok()).filter(|x| *x >= 1000).unwrap_or(20000);
    let agent_mode: i64 = std::env::var("DOUBAO_AGENT_MODE").ok().and_then(|x| x.parse().ok()).unwrap_or(0);
    let base_url = std::env::var("DOUBAO_CONNECT_BASE_URL").ok().filter(|s| !s.trim().is_empty()).unwrap_or_else(|| "https://www.doubao.com".to_string());
    let mut cfg = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(300))).http_status_as_error(false);
    let tls_cfg = ureq::tls::TlsConfig::builder().root_certs(ureq::tls::RootCerts::PlatformVerifier).build();
    cfg = cfg.tls_config(tls_cfg);
    let agent: ureq::Agent = cfg.build().into();
    Arc::new(Share {
        handle, port, system_mode, max_context_chars, agent_mode, base_url, agent,
        convs: Mutex::new(Vec::new()),
        upstream: Arc::new((Mutex::new(false), Condvar::new())),
        last_error: Mutex::new(String::new()),
        logs: Mutex::new(VecDeque::new()),
    })
}

/// 绑定端口并启动后台 accept 线程。port=0 时系统分配端口。
pub fn start_server(handle: DockHandle, port: u16) -> Result<ServerHandle, String> {
    let listener = TcpListener::bind(("127.0.0.1", port)).map_err(|e| format!("监听 127.0.0.1:{} 失败：{}", port, e))?;
    let actual = listener.local_addr().map(|a| a.port()).unwrap_or(port);
    listener.set_nonblocking(true).map_err(|e| e.to_string())?;
    let stop = Arc::new(AtomicBool::new(false));
    let stop2 = stop.clone();
    let share = build_share(handle, actual);
    thread::spawn(move || {
        while !stop2.load(Ordering::Relaxed) {
            match listener.accept() {
                Ok((stream, _)) => {
                    let sh = share.clone();
                    thread::spawn(move || handle_connection(&sh, stream));
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => thread::sleep(Duration::from_millis(60)),
                Err(_) => thread::sleep(Duration::from_millis(120)),
            }
        }
    });
    Ok(ServerHandle { port: actual, stop })
}

/// 直接调用桥处理器内部核心（单元测试/CLI 用）：对本地已启动端口发起 OpenAI 请求。
pub fn local_chat(port: u16, payload: &Value) -> Result<Value, String> {
    let body = payload.to_string();
    let url = format!("http://127.0.0.1:{}/v1/chat/completions", port);
    let mut resp = ureq::post(&url).header("content-type", "application/json").send(body.as_bytes()).map_err(|e| format!("本地桥请求失败：{}", e))?;
    let status = resp.status().as_u16();
    let text = resp.body_mut().read_to_string().map_err(|e| e.to_string())?;
    let v: Value = serde_json::from_str(&text).unwrap_or_else(|_| json!({"raw": text}));
    if status >= 400 { return Err(format!("HTTP {}: {}", status, v.pointer("/error/message").and_then(|x| x.as_str()).unwrap_or(&text))); }
    Ok(v)
}

pub fn local_health(port: u16) -> Result<Value, String> {
    let mut resp = ureq::get(&format!("http://127.0.0.1:{}/health", port)).call().map_err(|e| e.to_string())?;
    let text = resp.body_mut().read_to_string().map_err(|e| e.to_string())?;
    serde_json::from_str::<Value>(&text).map_err(|e| e.to_string())
}
