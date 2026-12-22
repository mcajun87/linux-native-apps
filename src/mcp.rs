//! MCP stdio JSON-RPC 服务（并入自 sluice-native / qwdownload-native 的 MCP 工具服务）
//! 与桌面界面、CLI 共用 state.json；下载执行由桌面界面调度器完成。
use crate::model::*;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};

fn ok_response(id: Value, result: Value) -> Value { json!({ "jsonrpc": "2.0", "id": id, "result": result }) }
fn err_response(id: Value, code: i64, msg: &str) -> Value { json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": msg } }) }

fn tools_schema() -> Value {
    json!([
        { "name": "list_downloads", "description": "列出 FluxDown 下载中心的所有任务（与桌面界面共用 state.json）", "inputSchema": { "type": "object", "properties": { "state": { "type": "string", "description": "可选状态筛选：queued/downloading/paused/completed/failed" } } } },
        { "name": "get_download", "description": "按任务 id 获取下载任务详情", "inputSchema": { "type": "object", "properties": { "id": { "type": "string" } }, "required": ["id"] } },
        { "name": "add_download", "description": "添加下载任务（HTTP/HTTPS/FTP/HLS(.m3u8)/DASH(.mpd)/m3u8dl://，或选择 yt-dlp / QW A–M 引擎），下次界面调度或重新打开应用时开始下载", "inputSchema": { "type": "object", "properties": { "url": { "type": "string" }, "dir": { "type": "string" }, "name": { "type": "string" }, "category": { "type": "string" }, "queue": { "type": "string" }, "connections": { "type": "integer" }, "engine": { "type": "string", "description": "fluxdown/qw_builtin/mdm/ghost/gopeed/ab/fluxdown_ext/xdm/jdownloader/motrix/persepolis/dlman/risuko/idm/ytdlp" }, "paused": { "type": "boolean" } }, "required": ["url"] } },
        { "name": "pause_download", "description": "暂停指定任务（状态写入 state.json；运行中的界面会感知并停止）", "inputSchema": { "type": "object", "properties": { "id": { "type": "string" } }, "required": ["id"] } },
        { "name": "resume_download", "description": "恢复/重试指定任务", "inputSchema": { "type": "object", "properties": { "id": { "type": "string" } }, "required": ["id"] } },
        { "name": "remove_download", "description": "删除指定任务，可选同时删除已下载文件", "inputSchema": { "type": "object", "properties": { "id": { "type": "string" }, "delete_file": { "type": "boolean" } }, "required": ["id"] } }
    ])
}

fn call_tool(name: &str, args: &Value) -> Result<Value, String> {
    let mut st = crate::store::load_state();
    let arg_str = |k: &str| -> String { args.get(k).and_then(|v| v.as_str()).unwrap_or("").trim().to_string() };
    match name {
        "list_downloads" => {
            let filter = arg_str("state");
            let tasks: Vec<&DownloadTask> = st.tasks.iter().filter(|t| filter.is_empty() || format!("{:?}", t.state).to_lowercase() == filter.to_lowercase() || t.state.label() == filter).collect();
            Ok(json!({ "count": tasks.len(), "tasks": tasks }))
        }
        "get_download" => {
            let id = arg_str("id");
            st.task(&id).map(|t| serde_json::to_value(t).unwrap_or(Value::Null)).ok_or(format!("未找到任务: {id}"))
        }
        "add_download" => {
            let mut url = arg_str("url");
            if url.is_empty() { return Err("缺少 url".into()); }
            let mut name = arg_str("name");
            let mut dir = arg_str("dir");
            if url.to_lowercase().starts_with("m3u8dl:") {
                let p = crate::ytdlp::parse_m3u8dl(&url).ok_or("m3u8dl:// 协议链接解析失败")?;
                url = p.url;
                if name.is_empty() { name = p.save_name; }
                if dir.is_empty() { dir = p.save_dir; }
            }
            let low = url.to_lowercase();
            if !(low.starts_with("http://") || low.starts_with("https://") || low.starts_with("ftp://") || low.starts_with("magnet:") || low.starts_with("ed2k://")) { return Err("不支持的链接协议".into()); }
            let mut kind = TaskKind::from_url(&url);
            let engine_opt = arg_str("engine");
            let engine = if engine_opt.is_empty() || engine_opt == "auto" { st.settings.default_engine } else if engine_opt == "ytdlp" { EngineId::Ghost } else { EngineId::parse(&engine_opt) };
            if engine_opt == "ytdlp" { kind = TaskKind::Ytdlp; }
            if dir.is_empty() { dir = st.settings.default_save_dir.clone(); }
            let _ = std::fs::create_dir_all(&dir);
            if name.is_empty() { name = crate::export::link_name(&url); if name.is_empty() { name = "download.bin".into(); } }
            let paused = args.get("paused").and_then(|v| v.as_bool()).unwrap_or(!st.settings.auto_start) || kind.is_p2p();
            let t = DownloadTask {
                id: new_id("task"), name, url, kind, state: if paused { TaskState::Paused } else { TaskState::Queued },
                save_dir: dir, file_path: String::new(), size_bytes: 0, downloaded_bytes: 0, speed_bps: 0,
                connections: args.get("connections").and_then(|v| v.as_u64()).unwrap_or(st.settings.default_connections as u64).clamp(1, 32) as u32,
                queue_id: { let q = arg_str("queue"); if q.is_empty() { MAIN_QUEUE_ID.into() } else { q } },
                category: { let c = arg_str("category"); if c.is_empty() { "未分类".into() } else { c } },
                created_at: now_str(), completed_at: String::new(), error: String::new(), supports_range: kind == TaskKind::Ftp, resumable: kind != TaskKind::Http,
                segments: vec![], checksum: String::new(), user_agent: st.settings.default_user_agent.clone(), speed_limit_bps: 0,
                paused_by_user: paused, hls_done: 0, hls_total: 0, final_url: String::new(), content_type: String::new(), verify_failed: false,
                engine, headers: String::new(),
            };
            if kind.is_p2p() { return Err(format!("未内置 {} P2P 引擎", kind.label())); }
            let out = serde_json::to_value(&t).unwrap_or(Value::Null);
            st.tasks.insert(0, t);
            crate::store::save_state(&st)?;
            Ok(json!({ "added": out }))
        }
        "pause_download" => {
            let id = arg_str("id");
            let t = st.tasks.iter_mut().find(|t| t.id == id).ok_or(format!("未找到任务: {id}"))?;
            if matches!(t.state, TaskState::Queued | TaskState::Downloading) { t.state = TaskState::Paused; t.paused_by_user = true; t.speed_bps = 0; }
            crate::store::save_state(&st)?;
            Ok(json!({ "id": id, "state": "paused" }))
        }
        "resume_download" => {
            let id = arg_str("id");
            let t = st.tasks.iter_mut().find(|t| t.id == id).ok_or(format!("未找到任务: {id}"))?;
            if matches!(t.state, TaskState::Paused | TaskState::Failed) { t.state = TaskState::Queued; t.paused_by_user = false; t.error.clear(); }
            crate::store::save_state(&st)?;
            Ok(json!({ "id": id, "state": "queued" }))
        }
        "remove_download" => {
            let id = arg_str("id");
            let del = args.get("delete_file").and_then(|v| v.as_bool()).unwrap_or(false);
            let Some(pos) = st.tasks.iter().position(|t| t.id == id) else { return Err(format!("未找到任务: {id}")); };
            let t = st.tasks.remove(pos);
            if del { let p = if !t.file_path.is_empty() { t.file_path.clone() } else { format!("{}/{}", t.save_dir, t.name) }; let _ = std::fs::remove_file(p); }
            crate::store::save_state(&st)?;
            Ok(json!({ "removed": id }))
        }
        _ => Err(format!("未知工具: {name}")),
    }
}

fn handle_msg(v: &Value) -> Option<Value> {
    let method = v.get("method").and_then(|m| m.as_str()).unwrap_or("");
    let id = v.get("id").cloned();
    if id.is_none() { return None; }
    let id = id.unwrap();
    match method {
        "initialize" => Some(ok_response(id, json!({ "protocolVersion": v.get("params").and_then(|p| p.get("protocolVersion")).and_then(|s| s.as_str()).unwrap_or("2024-11-05"), "capabilities": { "tools": {} }, "serverInfo": { "name": "fluxdown-native", "version": APP_VERSION } }))),
        "ping" => Some(ok_response(id, json!({}))),
        "tools/list" => Some(ok_response(id, json!({ "tools": tools_schema() }))),
        "tools/call" => {
            let name = v.get("params").and_then(|p| p.get("name")).and_then(|s| s.as_str()).unwrap_or("");
            let args = v.get("params").and_then(|p| p.get("arguments")).cloned().unwrap_or_else(|| json!({}));
            match call_tool(name, &args) {
                Ok(val) => Some(ok_response(id, json!({ "content": [{ "type": "text", "text": serde_json::to_string_pretty(&val).unwrap_or_default() }], "isError": false }))),
                Err(e) => Some(ok_response(id, json!({ "content": [{ "type": "text", "text": e }], "isError": true }))),
            }
        }
        _ => Some(err_response(id, -32601, &format!("Method not found: {method}"))),
    }
}

pub fn run_mcp() {
    let stdin = std::io::stdin(); let stdout = std::io::stdout();
    let mut out = stdout.lock();
    for line in BufReader::new(stdin.lock()).lines() {
        let Ok(line) = line else { break; };
        let t = line.trim(); if t.is_empty() { continue; }
        let Ok(v) = serde_json::from_str::<Value>(t) else { let _ = writeln!(out, "{}", err_response(Value::Null, -32700, "Parse error")); let _ = out.flush(); continue; };
        if let Some(resp) = handle_msg(&v) { let _ = writeln!(out, "{}", resp); let _ = out.flush(); }
    }
}
