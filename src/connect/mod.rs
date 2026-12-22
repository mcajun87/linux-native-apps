//! 豆包连接 · OpenAI 兼容本地桥（owdnys/dsh-doubao-connect 0.1.0 的纯 Rust 原生移植）。
pub mod bridge;
pub mod ui;

use crate::dock;
use serde_json::{json, Value};
use std::sync::Mutex;
use std::thread;
use std::time::Duration;

pub use bridge::{DEFAULT_PORT, MODELS, BRIDGE_VERSION};

static CTL: Mutex<Option<bridge::ServerHandle>> = Mutex::new(None);

/// 显式启动（同一进程内单实例；重复启动会先停掉旧实例）。
pub fn start(port: u16) -> Result<u16, String> {
    stop();
    let h = bridge::start_server(dock::global(), port)?;
    let p = h.port;
    *CTL.lock().unwrap() = Some(h);
    Ok(p)
}

pub fn stop() {
    if let Some(h) = CTL.lock().unwrap().take() { h.stop(); }
}

pub fn running_port() -> Option<u16> {
    CTL.lock().unwrap().as_ref().map(|h| h.port)
}

/// 主程序启动时自动拉起本地桥（可用 DOUBAO_CONNECT_AUTOSTART=0 关闭）。
pub fn boot_background() {
    if std::env::var("DOUBAO_CONNECT_AUTOSTART").map(|v| v == "0" || v.eq_ignore_ascii_case("false")).unwrap_or(false) { return; }
    let port: u16 = std::env::var("DOUBAO_CONNECT_PORT").ok().and_then(|s| s.parse().ok()).unwrap_or(DEFAULT_PORT);
    if running_port().is_none() {
        if let Err(e) = start(port) { eprintln!("[豆包连接] 自动启动失败：{}", e); }
    }
}

pub fn print_help() {
    println!("豆包连接 · OpenAI 兼容本地桥 v{}（纯 Rust 原生，dsh-doubao-connect 语义）\n", BRIDGE_VERSION);
    println!("把豆包客户端/豆包驿站里的模型接入 DeepSeek Harness 或任意 OpenAI 兼容客户端。");
    println!("默认监听：http://127.0.0.1:{}  接口：/v1/models、/v1/chat/completions、/health\n", DEFAULT_PORT);
    for l in [
        "  doubao-desktop --connect-open                 在主程序内打开「豆包连接」原生窗口",
        "  doubao-desktop --connect-gui                  仅启动「豆包连接」独立窗口",
        "  doubao-desktop --connect-serve [--port N]     前台启动本地 OpenAI 兼容桥（默认 18764）",
        "  doubao-desktop --connect-status [--port N]    探测本地桥健康状态与登录态",
        "  doubao-desktop --connect-models               列出可选模型（id / 名称 / model_item_key）",
        "  doubao-desktop --connect-chat PROMPT [--model ID] [--stream]  通过本地桥测试一次对话",
    ] { println!("{}", l); }
    println!("\n凭据：优先环境变量 DOUBAO_SESSIONID / DOUBAO_DEVICE_ID；否则用「豆包驿站」当前账号的 Cookie 与 device_id；否则读取豆包客户端 Local State。");
    println!("环境变量：DOUBAO_CONNECT_PORT(18764)、DOUBAO_SYSTEM_MODE(drop|keep)、DOUBAO_CONNECT_MAX_CHARS(20000)、DOUBAO_AGENT_MODE(0)、DOUBAO_THINK(0|1)。");
    println!("说明：默认不转发系统提示（drop）避免审核拒答；agent_mode=0 使用普通对话模式；工具调用采用 <tool_call> 标签并转为 OpenAI tool_calls。");
}

fn arg_after(args: &[String], flag: &str) -> Option<String> {
    args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1).cloned())
}

fn status_value(port: u16) -> Value {
    let port_eff = if port == 0 { std::env::var("DOUBAO_CONNECT_PORT").ok().and_then(|s| s.parse().ok()).unwrap_or(DEFAULT_PORT) } else { port };
    match bridge::local_health(port_eff) {
        Ok(h) => json!({"running": true, "port": port_eff, "health": h}),
        Err(e) => {
            let s = bridge::resolve_session(&dock::global());
            json!({"running": false, "port": port_eff, "hasSession": !s.session_id.is_empty(), "source": s.source, "error": e})
        }
    }
}

pub fn cli(args: &[String]) -> Option<i32> {
    match args[1].as_str() {
        "--connect-help" | "--connect" => { print_help(); Some(0) }
        "--connect-models" => {
            for m in MODELS { println!("{}\t{}\t{}\t状态={}", m.id, m.name, m.key, if m.deep_think { "深度思考" } else { "普通" }); }
            Some(0)
        }
        "--connect-status" => {
            let port = arg_after(args, "--port").and_then(|s| s.parse().ok()).unwrap_or(0);
            println!("{}", serde_json::to_string_pretty(&status_value(port)).unwrap_or_default());
            Some(0)
        }
        "--connect-serve" => {
            let port: u16 = arg_after(args, "--port").and_then(|s| s.parse().ok()).or_else(|| std::env::var("DOUBAO_CONNECT_PORT").ok().and_then(|s| s.parse().ok())).unwrap_or(DEFAULT_PORT);
            match bridge::start_server(dock::global(), port) {
                Ok(h) => {
                    let s = bridge::resolve_session(&dock::global());
                    println!("[豆包连接] listening on http://127.0.0.1:{}/v1", h.port);
                    if let Some(p) = log_path_hint() { println!("[豆包连接] 日志：{}", p); }
                    println!("[豆包连接] 登录态：{}（{}）", if s.session_id.is_empty() { "未找到" } else { "已找到" }, s.source);
                    println!("接口：GET /health、GET /v1/models、POST /v1/chat/completions；Ctrl+C 退出。");
                    loop { thread::sleep(Duration::from_secs(3600)); }
                }
                Err(e) => { eprintln!("启动失败：{}", e); Some(2) }
            }
        }
        "--connect-chat" => {
            let Some(prompt) = args.get(2).cloned() else { eprintln!("缺少 PROMPT"); return Some(2); };
            let model = arg_after(args, "--model").unwrap_or_else(|| "auto".into());
            let want_stream = args.iter().any(|a| a == "--stream");
            let explicit_port = arg_after(args, "--port").and_then(|s| s.parse::<u16>().ok());
            let mut temp = None;
            let port = if let Some(p) = explicit_port { p } else if let Some(p) = running_port().or_else(|| status_value(0).get("port").and_then(|x| x.as_u64()).map(|x| x as u16).filter(|p| bridge::local_health(*p).is_ok())) { p } else {
                match bridge::start_server(dock::global(), 0) {
                    Ok(h) => { let p = h.port; temp = Some(h); p }
                    Err(e) => { eprintln!("启动临时桥失败：{}", e); return Some(2); }
                }
            };
            let result = (|| -> Result<Value, String> {
                if want_stream {
                    let payload = json!({"model": model, "stream": true, "messages": [{"role": "user", "content": prompt}]});
                    let body = payload.to_string();
                    let url = format!("http://127.0.0.1:{}/v1/chat/completions", port);
                    let resp = ureq::post(&url).header("content-type", "application/json").send(body.as_bytes()).map_err(|e| format!("请求失败：{}", e))?;
                    let mut resp = resp;
                    let text = resp.body_mut().read_to_string().unwrap_or_default();
                    println!("{}", text);
                    Ok(json!({}))
                } else {
                    let payload = json!({"model": model, "stream": false, "messages": [{"role": "user", "content": prompt}]});
                    bridge::local_chat(port, &payload)
                }
            })();
            if let Some(h) = temp { h.stop(); }
            match result {
                Ok(v) => {
                    if !want_stream {
                        let msg = v.pointer("/choices/0/message").cloned().unwrap_or(Value::Null);
                        println!("{}", serde_json::to_string_pretty(&msg).unwrap_or_default());
                    }
                    Some(0)
                }
                Err(e) => { eprintln!("测试失败：{}", e); Some(2) }
            }
        }
        "--connect-gui" => None,
        "--connect-open" => None,
        _ => None,
    }
}

fn log_path_hint() -> Option<String> {
    let base = std::env::var("XDG_CONFIG_HOME").map(std::path::PathBuf::from).unwrap_or_else(|_| std::path::PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| "/tmp".into())).join(".config"));
    Some(base.join("doubao-desktop").join("connect.log").display().to_string())
}
