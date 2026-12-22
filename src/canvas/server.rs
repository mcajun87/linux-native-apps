//! 本地 HTTP 服务（127.0.0.1:18765）：给原生界面、字字动画插件与外部脚本提供与上游一致的接口。
//! 路由对齐 core/server.py：/api/state /api/generate /api/tasks/* /api/accounts/* /api/settings 等。

use crate::canvas::cdp;
use crate::canvas::store::{self, CanvasHandle};
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::time::Duration;

pub fn start_server(h: CanvasHandle) {
    {
        let mut st = h.server_started.lock().unwrap();
        if *st { return; }
        *st = true;
    }
    let port = h.data.lock().unwrap().settings.port;
    std::thread::spawn(move || {
        let addr = format!("127.0.0.1:{}", port);
        let listener = match TcpListener::bind(&addr) {
            Ok(l) => l,
            Err(e) => {
                store::log_line(&format!("[server] 无法监听 {}：{}", addr, e));
                return;
            }
        };
        store::log_line(&format!("[server] 本地插件接口已监听 http://{}", addr));
        for stream in listener.incoming() {
            match stream {
                Ok(s) => {
                    let h2 = h.clone();
                    std::thread::spawn(move || { let _ = handle_conn(h2, s); });
                }
                Err(_) => std::thread::sleep(Duration::from_millis(50)),
            }
        }
    });
}

fn handle_conn(h: CanvasHandle, mut stream: TcpStream) -> std::io::Result<()> {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(3)));
    let mut buf = Vec::new();
    let mut tmp = [0u8; 4096];
    let mut need: Option<usize> = None;
    let mut header_end = 0usize;
    loop {
        match stream.read(&mut tmp) {
            Ok(0) => break,
            Ok(n) => {
                buf.extend_from_slice(&tmp[..n]);
                if header_end == 0 {
                    if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                        header_end = pos + 4;
                        let head = String::from_utf8_lossy(&buf[..pos]).to_string();
                        let cl = head.lines().find_map(|l| {
                            let (k, v) = l.split_once(':')?;
                            if k.eq_ignore_ascii_case("content-length") { v.trim().parse::<usize>().ok() } else { None }
                        }).unwrap_or(0);
                        need = Some(header_end + cl);
                    }
                }
                if let Some(nneed) = need {
                    if buf.len() >= nneed { break; }
                }
                if buf.len() > 8 * 1024 * 1024 { break; }
            }
            Err(_) => break,
        }
    }
    if header_end == 0 { return Ok(()); }
    let head = String::from_utf8_lossy(&buf[..header_end - 4]).to_string();
    let mut lines = head.lines();
    let first = lines.next().unwrap_or("");
    let mut parts = first.split_whitespace();
    let method = parts.next().unwrap_or("GET").to_string();
    let path = parts.next().unwrap_or("/").to_string();
    let body = if buf.len() > header_end { String::from_utf8_lossy(&buf[header_end..]).to_string() } else { String::new() };
    if method == "OPTIONS" {
        return write_resp(&mut stream, 204, "");
    }
    let (status, json_body) = dispatch(&h, &method, &path, &body);
    let text = serde_json::to_string(&json_body).unwrap_or_else(|_| "{}".into());
    let resp = format!(
        "HTTP/1.1 {} {}\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: {}\r\nAccess-Control-Allow-Origin: *\r\nAccess-Control-Allow-Headers: Content-Type\r\nAccess-Control-Allow-Methods: GET,POST,OPTIONS\r\nConnection: close\r\n\r\n{}",
        status,
        if status == 200 { "OK" } else { "Error" },
        text.as_bytes().len(),
        text
    );
    stream.write_all(resp.as_bytes())
}

fn write_resp(stream: &mut TcpStream, status: u16, body: &str) -> std::io::Result<()> {
    let resp = format!("HTTP/1.1 {} OK\r\nContent-Length: {}\r\nAccess-Control-Allow-Origin: *\r\nConnection: close\r\n\r\n{}", status, body.len(), body);
    stream.write_all(resp.as_bytes())
}

fn parse_body(body: &str) -> Value {
    serde_json::from_str(body).unwrap_or_else(|_| json!({}))
}

fn dispatch(h: &CanvasHandle, method: &str, path: &str, raw_body: &str) -> (u16, Value) {
    let path = path.split('?').next().unwrap_or(path);
    let body = if method == "POST" { parse_body(raw_body) } else { json!({}) };
    let ok = |v: Value| (200, v);
    let bad = |msg: &str| (200, json!({"ok": false, "error": msg}));

    if path == "/api/health" {
        return ok(json!({"ok": true, "version": store::CANVAS_VERSION, "app": "豆包画布助手 · Linux 原生版", "native": true}));
    }
    if path == "/api/license" {
        return ok(json!({"licensed": true, "plan": "本地原生版", "trial": {"active": false}, "exp": null}));
    }
    if path == "/api/state" && method == "GET" {
        return ok(h.snapshot());
    }
    if path == "/api/state" && method == "POST" {
        return ok(h.snapshot());
    }
    if let Some(id) = path.strip_prefix("/api/tasks/") {
        if method == "GET" && !id.contains('/') {
            return match h.get_task_json(id) {
                Some(t) => ok(t),
                None => ok(json!({"ok": false, "error": "任务不存在"})),
            };
        }
    }
    if path == "/api/generate" {
        return match h.create_task(&body) {
            Ok(t) => ok(json!({"ok": true, "task_id": t.id, "task": store::strip_task(&t)})),
            Err(e) => bad(&e),
        };
    }
    if path == "/api/tasks/cancel" {
        let id = body.get("id").and_then(|v| v.as_str()).unwrap_or("");
        return ok(json!({"ok": h.request_cancel(id)}));
    }
    if path == "/api/tasks/retry" {
        let id = body.get("id").and_then(|v| v.as_str()).unwrap_or("");
        return ok(json!({"ok": h.retry_task(id)}));
    }
    if path == "/api/tasks/delete" {
        let id = body.get("id").and_then(|v| v.as_str()).unwrap_or("");
        return ok(json!({"ok": h.delete_task(id)}));
    }
    if path == "/api/tasks/cancel_all" {
        let n = h.cancel_all();
        return ok(json!({"ok": true, "cancelled": n}));
    }
    if path == "/api/tasks/clear" {
        let n = h.clear_tasks();
        return ok(json!({"ok": true, "deleted": n}));
    }
    if path == "/api/settings" {
        return match h.update_settings(&body) {
            Ok(()) => ok(json!({"ok": true, "settings": h.snapshot().get("settings").cloned().unwrap_or(Value::Null)})),
            Err(e) => bad(&e),
        };
    }
    if path == "/api/scheduler/pause" {
        let paused = body.get("paused").and_then(|v| v.as_bool()).unwrap_or(false);
        let cancelled = h.set_paused(paused);
        return ok(json!({"ok": true, "paused": paused, "cancelled": cancelled}));
    }
    if path == "/api/accounts" && method == "POST" {
        let acc = h.add_account(
            body.get("name").and_then(|v| v.as_str()).unwrap_or("账号"),
            body.get("platform").and_then(|v| v.as_str()).unwrap_or("doubao"),
            body.get("group").and_then(|v| v.as_str()).unwrap_or(""),
            body.get("limit").and_then(|v| v.as_i64()).unwrap_or(0),
        );
        return ok(json!({"ok": true, "account": acc}));
    }
    if path == "/api/accounts/open" || path == "/api/accounts/login" {
        let id = body.get("id").and_then(|v| v.as_str()).unwrap_or("");
        let acc = h.data.lock().unwrap().accounts.iter().find(|a| a.id == id).cloned();
        return match acc {
            Some(a) => match cdp::open_login_window(h, &a) {
                Ok(()) => ok(json!({"ok": true})),
                Err(e) => bad(&e),
            },
            None => bad("账号不存在"),
        };
    }
    if path == "/api/accounts/update" {
        let id = body.get("id").and_then(|v| v.as_str()).unwrap_or("");
        return ok(json!({"ok": h.update_account(id, body.clone())}));
    }
    if path == "/api/accounts/reset_counts" {
        let id = body.get("id").and_then(|v| v.as_str()).map(|s| s.to_string());
        match id {
            Some(ref s) if !s.is_empty() => h.reset_account_counts(Some(s)),
            _ => h.reset_account_counts(None),
        }
        return ok(json!({"ok": true}));
    }
    if path == "/api/accounts/batch_update" || path == "/api/accounts/batch_delete" {
        let ids: Vec<String> = body.get("ids").and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(|s| s.to_string())).collect()).unwrap_or_default();
        if path.ends_with("delete") {
            for id in &ids { h.delete_account(id); }
        } else {
            let patch = body.get("patch").cloned().unwrap_or_else(|| body.clone());
            for id in &ids { h.update_account(id, patch.clone()); }
        }
        return ok(json!({"ok": true, "count": ids.len()}));
    }
    if path == "/api/accounts/delete" {
        let id = body.get("id").and_then(|v| v.as_str()).unwrap_or("");
        return ok(json!({"ok": h.delete_account(id)}));
    }
    if path == "/api/accounts/clear_error" {
        let id = body.get("id").and_then(|v| v.as_str()).unwrap_or("");
        return ok(json!({"ok": h.update_account(id, json!({"last_error": "", "logged_in": true}))}));
    }
    if path == "/api/update/check" {
        return ok(json!({"ok": true, "has_update": false, "current": store::CANVAS_VERSION, "latest": store::CANVAS_VERSION, "notes": "Linux 原生版随 deb/源码包更新"}));
    }
    if path == "/api/update/apply" {
        return bad("Linux 原生版通过 deb 包或源码重新编译更新，不执行 Windows 自替换");
    }
    if path == "/api/open" {
        return ok(json!({"ok": true}));
    }
    (404, json!({"ok": false, "error": "not found"}))
}