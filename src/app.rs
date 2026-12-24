use crate::model::*;
use crate::ui::Ui;
use gtk::glib;
use gtk::prelude::*;
use serde_json::{json, Value};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{ChildStdin, Command, Stdio};
use std::rc::Rc;
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(Clone, PartialEq, Debug)]
pub enum View {
    Welcome,
    Work(String),
    Chat,
    Cloud,
}

#[derive(Default)]
pub struct Drafts {
    pub folder: Option<String>,
    pub files: Vec<String>,
}

pub struct RunningTask {
    pub record_id: String,
    pub pid: i32,
    pub stdin: Arc<Mutex<Option<ChildStdin>>>,
    pub task_file: String,
}

pub struct AppState {
    pub data: AppData,
    pub view: View,
    pub running: Option<RunningTask>,
    pub drafts: Drafts,
    pub settings_tab: String,
    pub chat_busy: bool,
    pub app_dir: String,
    pub worker_tx: Option<mpsc::Sender<WorkerEvent>>,
}

pub type SharedState = Rc<RefCell<AppState>>;

pub enum WorkerEvent {
    Started { record_id: String, pid: i32, stdin: Arc<Mutex<Option<ChildStdin>>> },
    Ev { record_id: String, value: Value },
    Exit { record_id: String, code: i32, stderr: String },
}

pub fn save_state(state: &SharedState) {
    save_data(&state.borrow().data);
}

pub fn notify_desktop(title: &str, body: &str) {
    let _ = Command::new("notify-send")
        .arg("--app-name=豆包")
        .arg(title)
        .arg(body)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
}

pub fn open_path(path: &str) {
    let _ = Command::new("xdg-open").arg(path).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
}

pub fn active_project_path(state: &SharedState) -> Option<String> {
    let s = state.borrow();
    if let Some(pid) = &s.data.active_project {
        if let Some(p) = s.data.projects.iter().find(|p| &p.id == pid) {
            if !p.path.trim().is_empty() {
                return Some(p.path.clone());
            }
        }
    }
    None
}

pub fn build_task_json(state: &SharedState, ui: &Rc<Ui>, record_id: &str, prompt: &str) -> (Value, String, String) {
    let s = state.borrow();
    let proj_name = if let Some(pid) = &s.data.active_project {
        s.data.projects.iter().find(|p| &p.id == pid).map(|p| p.name.clone()).unwrap_or_default()
    } else {
        String::new()
    };
    let folder = if !proj_name.is_empty() {
        active_project_path(state).unwrap_or_default()
    } else if let Some(f) = &s.drafts.folder {
        f.clone()
    } else {
        String::new()
    };
    let out_base = default_out_base(&s.data);
    let _ = ui;
    let ts = chrono::Local::now().format("%Y%m%d%H%M%S").to_string();
    let suffix: String = format!("{:06}", now_ms() % 1_000_000).chars().take(3).collect();
    let out_dir = format!("{}/任务_{}_{}", out_base.trim_end_matches('/'), ts, suffix);
    let task = json!({
        "prompt": prompt,
        "context": {
            "folder": folder,
            "files": s.drafts.files.clone(),
            "projectPath": folder,
            "projectName": proj_name,
        },
        "mode": s.data.settings.confirm_mode,
        "out_dir": out_dir,
    });
    (task, out_dir, proj_name)
}

pub fn start_worker(ui: &Rc<Ui>, state: &SharedState, prompt: String) {
    if state.borrow().running.is_some() {
        ui.toast("已有任务正在运行，请先停止当前任务");
        return;
    }
    let prompt = prompt.trim().to_string();
    if prompt.is_empty() {
        ui.toast("请输入任务内容");
        return;
    }
    let (task, out_dir, proj_name) = build_task_json(state, ui, "pending", &prompt);
    let id = format!("t{}_{}", now_ms(), (now_ms() % 997) as u32);
    let task_file = format!("/tmp/doubao-native-task-{}.json", id);
    if let Err(e) = fs::write(&task_file, serde_json::to_string(&task).unwrap_or_default()) {
        ui.toast(&format!("无法写入任务文件：{}", e));
        return;
    }
    let settings = state.borrow().data.settings.clone();
    let run_label = if settings.run_mode == "cloud" { "云端运行" } else { "本地电脑运行" };
    let mode_label = if settings.confirm_mode == "auto" { "自动执行" } else { "每次确认" };
    let goal_ctx = {
        let s = state.borrow();
        let mut ctx = Vec::new();
        if let Some(f) = &s.drafts.folder { ctx.push(format!("本地文件夹：{}", f)); }
        for f in &s.drafts.files { ctx.push(format!("本地文件：{}", base_name(f))); }
        ctx.join(" · ")
    };
    {
        let mut s = state.borrow_mut();
        let rec = Record {
            id: id.clone(),
            title: "正在准备任务…".into(),
            prompt: prompt.clone(),
            ts: now_ms(),
            status: "运行中".into(),
            steps: Vec::new(),
            logs: Vec::new(),
            artifacts: Vec::new(),
            summary: String::new(),
            mode_label: format!("豆包工作 · {}", if s.data.settings.plan_mode { "计划模式" } else { "执行模式" }),
            device_label: run_label.into(),
            confirm_label: mode_label.into(),
            plan_mode: s.data.settings.plan_mode,
            goal_mode: s.data.settings.goal_mode,
            project_name: proj_name,
            context_folder: Some(if !goal_ctx.is_empty() { goal_ctx } else { "默认工作目录".into() }),
            context_files: s.drafts.files.clone(),
            out_dir: out_dir.clone(),
            artifact_kind: String::new(),
            confirm: None,
            task_type: String::new(),
            started: false,
        };
        s.data.history.insert(0, rec);
        if s.data.history.len() > 200 { s.data.history.truncate(200); }
        s.view = View::Work(id.clone());
        s.drafts = Drafts::default();
        s.running = Some(RunningTask { record_id: id.clone(), pid: 0, stdin: Arc::new(Mutex::new(None)), task_file: task_file.clone() });
    }
    save_state(state);
    ui.set_prompt("");
    ui.refresh_all(state);
    ui.update_send_button(true);

    let tx = state.borrow().worker_tx.clone();
    let app_dir = state.borrow().app_dir.clone();
    let worker_bin = std::env::var("DOUBAO_WORKER").ok().or_else(|| {
        let p1 = format!("{}/bin/doubao-worker", app_dir);
        if std::path::Path::new(&p1).exists() { return Some(p1); }
        let p2 = std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.join("doubao-worker")));
        if let Some(p2) = p2 { if p2.exists() { return Some(p2.to_string_lossy().to_string()); } }
        None
    }).unwrap_or_else(|| "/usr/lib/doubao-desktop/bin/doubao-worker".into());
    if !std::path::Path::new(&worker_bin).exists() {
        let msg = format!("找不到 Rust 本地任务引擎：{}", worker_bin);
        if let Some(tx) = tx { let _ = tx.send(WorkerEvent::Exit { record_id: id, code: -1, stderr: msg }); }
        return;
    }
    let spawn_dir = if app_dir.is_empty() { "/tmp".to_string() } else { app_dir.clone() };
    std::thread::spawn(move || {
        let mut cmd = Command::new(&worker_bin);
        cmd.arg(&task_file)
            .current_dir(&spawn_dir)
            .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
        let mut child = match cmd.spawn() {
            Ok(c) => c,
            Err(e) => {
                if let Some(tx) = tx { let _ = tx.send(WorkerEvent::Exit { record_id: id, code: -1, stderr: format!("无法启动 Rust 本地任务引擎：{}", e) }); }
                return;
            }
        };
        let pid = child.id() as i32;
        let stdin = Arc::new(Mutex::new(child.stdin.take()));
        if let Some(tx) = &tx { let _ = tx.send(WorkerEvent::Started { record_id: id.clone(), pid, stdin: stdin.clone() }); }
        let errbuf = Arc::new(Mutex::new(String::new()));
        let stderr_handle = child.stderr.take().map(|se| {
            let eb = errbuf.clone();
            std::thread::spawn(move || {
                for line in BufReader::new(se).lines().map_while(Result::ok) {
                    let mut b = eb.lock().unwrap();
                    if b.len() < 8000 { b.push_str(&line); b.push('\n'); }
                }
            })
        });
        if let Some(out) = child.stdout.take() {
            for line in BufReader::new(out).lines().map_while(Result::ok) {
                let t = line.trim();
                if t.is_empty() { continue; }
                if let Ok(v) = serde_json::from_str::<Value>(t) {
                    if let Some(tx) = &tx { let _ = tx.send(WorkerEvent::Ev { record_id: id.clone(), value: v }); }
                }
            }
        }
        let code = child.wait().map(|s| s.code().unwrap_or(-1)).unwrap_or(-1);
        if let Some(h) = stderr_handle { let _ = h.join(); }
        drop(stdin);
        let stderr = errbuf.lock().unwrap().clone();
        if let Some(tx) = &tx { let _ = tx.send(WorkerEvent::Exit { record_id: id.clone(), code, stderr }); }
    });
}

fn find_record<'a>(records: &'a mut Vec<Record>, id: &str) -> Option<&'a mut Record> {
    records.iter_mut().find(|r| r.id == id)
}

fn is_viewing(state: &SharedState, id: &str) -> bool {
    matches!(&state.borrow().view, View::Work(x) if x == id)
}

fn current_running(state: &SharedState, id: &str) -> bool {
    state.borrow().running.as_ref().map(|r| r.record_id == id).unwrap_or(false)
}

pub fn handle_worker_event(ui: &Rc<Ui>, state: &SharedState, ev: WorkerEvent) {
    match ev {
        WorkerEvent::Started { record_id, pid, stdin } => {
            let mut s = state.borrow_mut();
            if let Some(r) = s.running.as_mut() {
                if r.record_id == record_id {
                    r.pid = pid;
                    *r.stdin.lock().unwrap() = stdin.lock().unwrap().take();
                }
            }
            if let Some(rec) = find_record(&mut s.data.history, &record_id) {
                rec.started = true;
            }
        }
        WorkerEvent::Ev { record_id, value } => {
            let ev_name = value.get("event").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let mut changed_hist = false;
            let mut finished = false;
            let mut failed = false;
            let mut done_msg = String::new();
            if ev_name == "exit" { return; }
            {
                let mut s = state.borrow_mut();
                let rec = match find_record(&mut s.data.history, &record_id) { Some(r) => r, None => return };
                if rec.status == "已取消" || rec.status == "已停止" { return; }
                match ev_name.as_str() {
                    "plan" => {
                        if let Some(t) = value.get("title").and_then(|v| v.as_str()) {
                            if !t.trim().is_empty() { rec.title = t.trim().to_string(); changed_hist = true; }
                        } else if rec.title == "正在准备任务…" {
                            rec.title = short_prompt(&rec.prompt);
                            changed_hist = true;
                        }
                        if let Some(tt) = value.get("task_type").and_then(|v| v.as_str()) { rec.task_type = tt.to_string(); }
                        rec.steps.clear();
                        if let Some(arr) = value.get("steps").and_then(|v| v.as_array()) {
                            for st in arr {
                                let text = if let Some(x) = st.as_str() { x.to_string() } else { st.get("text").and_then(|v| v.as_str()).unwrap_or("").to_string() };
                                rec.steps.push(Step { text, status: "pending".into() });
                            }
                        }
                    }
                    "step" => {
                        if let Some(idx) = value.get("index").and_then(|v| v.as_u64()) {
                            if let Some(st) = rec.steps.get_mut(idx as usize) {
                                st.status = value.get("status").and_then(|v| v.as_str()).unwrap_or("running").to_string();
                            }
                        }
                    }
                    "log" => {
                        let text = value.get("text").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
                        if !text.is_empty() {
                            rec.logs.push(text);
                            if rec.logs.len() > 240 { rec.logs.remove(0); }
                        }
                    }
                    "need_confirm" => {
                        let msg = value.get("message").and_then(|v| v.as_str()).unwrap_or("是否继续？").to_string();
                        rec.confirm = Some(Confirm { message: msg, pending: true, answer: String::new() });
                        rec.status = "等待确认".into();
                    }
                    "artifact" => {
                        let name = value.get("name").and_then(|v| v.as_str()).unwrap_or("产物").to_string();
                        let path = value.get("path").and_then(|v| v.as_str()).unwrap_or("").to_string();
                        let kind = value.get("kind").and_then(|v| v.as_str()).unwrap_or("file").to_string();
                        let size = value.get("size").and_then(|v| v.as_u64()).unwrap_or(0);
                        let size_text = value.get("size_text").and_then(|v| v.as_str()).map(|s| s.to_string()).unwrap_or_else(|| format!("{} B", size));
                        let preview = value.get("preview").and_then(|v| v.as_str()).unwrap_or("").to_string();
                        rec.artifacts.push(Artifact { name, path, kind: kind.clone(), size, size_text, preview });
                        rec.artifact_kind = kind;
                    }
                    "done" => {
                        rec.status = "已完成".into();
                        if let Some(m) = value.get("message").and_then(|v| v.as_str()) {
                            rec.summary = m.to_string(); done_msg = m.to_string();
                        }
                        if let Some(t) = value.get("title").and_then(|v| v.as_str()) {
                            if !t.trim().is_empty() { rec.title = t.to_string(); changed_hist = true; }
                        }
                        if let Some(tt) = value.get("task_type").and_then(|v| v.as_str()) { rec.task_type = tt.to_string(); }
                        if let Some(od) = value.get("out_dir").and_then(|v| v.as_str()) { if !od.is_empty() { rec.out_dir = od.to_string(); } }
                        if let Some(c) = rec.confirm.as_mut() { c.pending = false; }
                        finished = true; changed_hist = true;
                    }
                    "error" => {
                        let msg = value.get("message").and_then(|v| v.as_str()).unwrap_or("任务执行失败").to_string();
                        rec.status = "失败".into();
                        rec.summary = msg.clone();
                        if let Some(c) = rec.confirm.as_mut() { c.pending = false; }
                        finished = true; failed = true; changed_hist = true;
                    }
                    _ => {}
                }
            }
            let viewing = is_viewing(state, &record_id);
            if viewing {
                if ev_name == "log" { ui.render_thread(state); }
                else { ui.refresh_view(state); }
            }
            if changed_hist { ui.refresh_sidebar(state); save_state(state); }
            if finished {
                let was_running = current_running(state, &record_id);
                if was_running {
                    let rf = { let mut s = state.borrow_mut(); if s.running.as_ref().map(|r| r.record_id == record_id).unwrap_or(false) { s.running.take() } else { None } };
                    if let Some(rt) = rf { let _ = fs::remove_file(&rt.task_file); }
                    if viewing { ui.refresh_view(state); }
                }
                if ev_name == "done" {
                    let (nd, ns) = { let s = state.borrow(); (s.data.settings.notify_done, s.data.settings.notify_sound) };
                    ui.toast(&format!("任务完成：{}", short_prompt(done_msg.trim_start_matches("任务已结束："))));
                    if nd { notify_desktop("豆包 · 任务完成", &done_msg); }
                    if ns { if let Some(d) = gtk::gdk::Display::default() { d.beep(); } }
                } else if failed {
                    let (ne, ns) = { let s = state.borrow(); (s.data.settings.notify_error, s.data.settings.notify_sound) };
                    ui.toast("任务执行失败，详情请查看对话窗口");
                    if ne { notify_desktop("豆包 · 任务失败", &done_msg); }
                    if ns { if let Some(d) = gtk::gdk::Display::default() { d.beep(); } }
                }
                ui.update_send_button(false);
                ui.refresh_bench(state);
                ui.refresh_composer(state);
                save_state(state);
            }
        }
        WorkerEvent::Exit { record_id, code, stderr } => {
            let _ = fs::remove_file(format!("/tmp/doubao-native-task-{}.json", record_id));
            let mut cleanup_running = false;
            let mut final_status: Option<(String, String)> = None;
            {
                let mut s = state.borrow_mut();
                if let Some(rec) = find_record(&mut s.data.history, &record_id) {
                    if rec.status == "运行中" || rec.status == "等待确认" {
                        if code == 0 {
                            rec.status = "已完成".into();
                            if rec.summary.is_empty() { rec.summary = "任务已结束，产物已写入输出目录。".into(); }
                            final_status = Some(("done".into(), rec.summary.clone()));
                        } else {
                            rec.status = "失败".into();
                            let tail: String = stderr.lines().rev().take(3).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join(" | ");
                            rec.summary = if tail.trim().is_empty() { format!("本地任务引擎异常退出（退出码 {}）", code) } else { format!("任务失败（退出码 {}）：{}", code, tail) };
                            final_status = Some(("fail".into(), rec.summary.clone()));
                        }
                        if let Some(c) = rec.confirm.as_mut() { c.pending = false; }
                    }
                }
                if s.running.as_ref().map(|r| r.record_id == record_id).unwrap_or(false) {
                    s.running.take();
                    cleanup_running = true;
                }
            }
            if let Some((kind, msg)) = final_status {
                if cleanup_running {
                    if kind == "done" {
                        let (nd, ns) = { let s = state.borrow(); (s.data.settings.notify_done, s.data.settings.notify_sound) };
                        ui.toast(&format!("任务完成：{}", short_prompt(&msg)));
                        if nd { notify_desktop("豆包 · 任务完成", &msg); }
                        if ns { if let Some(d) = gtk::gdk::Display::default() { d.beep(); } }
                    } else {
                        let (ne, ns) = { let s = state.borrow(); (s.data.settings.notify_error, s.data.settings.notify_sound) };
                        ui.toast("任务执行失败，详情请查看对话窗口");
                        if ne { notify_desktop("豆包 · 任务失败", &msg); }
                        if ns { if let Some(d) = gtk::gdk::Display::default() { d.beep(); } }
                    }
                    ui.update_send_button(false);
                }
                save_state(state);
                ui.refresh_sidebar(state);
                if is_viewing(state, &record_id) { ui.refresh_view(state); }
                ui.refresh_bench(state);
            }
        }
    }
}

pub fn answer_confirm(ui: &Rc<Ui>, state: &SharedState, yes: bool) {
    let (rec_id, stdin_arc, pid) = {
        let s = state.borrow();
        match &s.running {
            Some(r) => (r.record_id.clone(), r.stdin.clone(), r.pid),
            None => { ui.toast("没有等待确认的任务"); return; }
        }
    };
    let wrote = {
        let mut guard = stdin_arc.lock().unwrap();
        if let Some(stdin) = guard.as_mut() {
            let line = if yes { "yes\n" } else { "no\n" };
            let ok = stdin.write_all(line.as_bytes()).is_ok() && stdin.flush().is_ok();
            ok
        } else { false }
    };
    if !wrote {
        let _ = pid;
        ui.toast("确认通道不可用，请停止任务后重试");
        return;
    }
    {
        let mut s = state.borrow_mut();
        if let Some(rec) = find_record(&mut s.data.history, &rec_id) {
            if let Some(c) = rec.confirm.as_mut() {
                c.pending = false;
                c.answer = if yes { "yes".into() } else { "no".into() };
            }
            if rec.status == "等待确认" { rec.status = "运行中".into(); }
        }
    }
    save_state(state);
    ui.refresh_view(state);
    ui.refresh_sidebar(state);
    ui.refresh_bench(state);
}

pub fn stop_worker(ui: &Rc<Ui>, state: &SharedState) {
    let (rec_id, pid, stdin_arc, task_file) = {
        let mut s = state.borrow_mut();
        match s.running.take() {
            Some(r) => (r.record_id, r.pid, r.stdin, r.task_file),
            None => { ui.toast("当前没有正在运行的任务"); return; }
        }
    };
    {
        let mut guard = stdin_arc.lock().unwrap();
        if let Some(stdin) = guard.as_mut() { let _ = stdin.write_all(b"no\n"); let _ = stdin.flush(); }
    }
    if pid > 0 {
        unsafe { libc::kill(pid, libc::SIGTERM); }
    }
    let _ = fs::remove_file(&task_file);
    {
        let mut s = state.borrow_mut();
        if let Some(rec) = find_record(&mut s.data.history, &rec_id) {
            if rec.status == "运行中" || rec.status == "等待确认" {
                rec.status = "已取消".into();
                rec.summary = "已停止当前任务（已终止子进程）。".into();
            }
            if let Some(c) = rec.confirm.as_mut() { c.pending = false; }
        }
    }
    save_state(state);
    ui.update_send_button(false);
    ui.refresh_all(state);
    ui.toast("已停止当前任务");
}

#[derive(Clone, Debug)]
pub struct ApiOutcome {
    pub content: String,
    pub model: String,
    pub latency_ms: u128,
    pub usage: String,
}

/// 原生 HTTPS 调用 OpenAI 兼容 /chat/completions（火山方舟等），返回回复正文与服务端实际响应的 model 字段。
pub fn call_chat_once(key: &str, raw_url: &str, model: &str, msgs: &[ChatMsg]) -> Result<ApiOutcome, String> {
    let api_url = normalize_api_url(raw_url);
    let payload_msgs: Vec<Value> = msgs.iter().map(|m| json!({"role": m.role, "content": m.content})).collect();
    let body = json!({"model": model, "messages": payload_msgs, "stream": false});
    let t0 = std::time::Instant::now();
    let tls_cfg = ureq::tls::TlsConfig::builder()
        .root_certs(ureq::tls::RootCerts::PlatformVerifier)
        .build();
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(120)))
        .http_status_as_error(false)
        .tls_config(tls_cfg)
        .build()
        .into();
    let mut resp = match agent.post(&api_url)
        .header("Authorization", &format!("Bearer {}", key))
        .header("Content-Type", "application/json")
        .send_json(&body) {
        Ok(r) => r,
        Err(e) => return Err(format!("网络请求失败：{}", e)),
    };
    let status = resp.status().as_u16();
    let v: Value = resp.body_mut().read_json::<Value>().map_err(|e| format!("解析响应失败（HTTP {}）：{}", status, e))?;
    if status >= 400 {
        let code = v.pointer("/error/code").and_then(|x| x.as_str()).unwrap_or("");
        let em = v.pointer("/error/message").and_then(|x| x.as_str())
            .or_else(|| v.get("message").and_then(|x| x.as_str()))
            .unwrap_or("服务端返回错误");
        let suffix = if code.is_empty() { String::new() } else { format!("（{}）", code) };
        return Err(format!("HTTP {}：{}{}", status, em, suffix));
    }
    let latency_ms = t0.elapsed().as_millis();
    let content = v.pointer("/choices/0/message/content").and_then(|x| x.as_str()).map(|s| s.to_string());
    let reasoning = v.pointer("/choices/0/message/reasoning_content").and_then(|x| x.as_str()).unwrap_or("");
    let model_ret = v.get("model").and_then(|x| x.as_str()).unwrap_or("").to_string();
    let usage = v.get("usage").map(|u| {
        let p = u.get("prompt_tokens").and_then(|x| x.as_u64()).unwrap_or(0);
        let c = u.get("completion_tokens").and_then(|x| x.as_u64()).unwrap_or(0);
        format!("输入 {} tokens / 输出 {} tokens", p, c)
    }).unwrap_or_default();
    match content {
        Some(c) if !c.trim().is_empty() => Ok(ApiOutcome { content: c, model: model_ret, latency_ms, usage }),
        _ if !reasoning.trim().is_empty() => Ok(ApiOutcome { content: format!("（仅返回思考内容）\n{}", reasoning), model: model_ret, latency_ms, usage }),
        _ => {
            let err = v.pointer("/error/message").and_then(|x| x.as_str()).unwrap_or("响应中没有 choices[0].message.content");
            Err(format!("响应格式不符合 OpenAI 兼容规范：{}", err))
        }
    }
}

/// 读取当前设置，向所选模型发送一条最小验证请求；返回「服务端实际响应模型 + 回复」。
pub fn check_api_now(settings: &Settings) -> Result<ApiOutcome, String> {
    let key = settings.api_key.trim();
    if key.is_empty() { return Err("未配置 API Key".into()); }
    let model = resolve_api_model(settings);
    if model.is_empty() {
        return Err(format!("当前所选模型「{}」尚未绑定火山方舟官方模型 ID，请在 设置 → 账号 → 模型 Endpoint ID 中手动填写", settings.model_name));
    }
    let msgs = vec![ChatMsg { role: "user".into(), content: "请只回复四个字：连接成功".into() }];
    call_chat_once(key, &settings.api_url, &model, &msgs)
}

fn official_logged(settings: &Settings) -> bool {
    !settings.official_cookie.trim().is_empty() && !settings.official_user_id.trim().is_empty()
}

/// 把主界面保存的官方登录会话同步成一个可用的豆包驿站账号（兼容旧版本只保存了官方会话字段的状态）。
fn ensure_official_account(settings: &Settings) -> Option<crate::dock::store::DockAccount> {
    if !official_logged(settings) { return None; }
    let handle = crate::dock::global();
    if let Some(a) = handle.data.lock().unwrap().accounts.iter()
        .find(|a| a.user_id == settings.official_user_id && !a.cookie.trim().is_empty())
        .cloned()
    {
        return Some(a);
    }
    let mut query = BTreeMap::new();
    let pairs = [
        ("aid", "1044603"), ("device_platform", "web"), ("samantha_web", "1"),
        ("pc_version", "2.32.10"), ("doubao_pc_version", "2.32.10"), ("version_code", "20800"),
        ("language", "zh"), ("region", "CN"), ("sys_region", "CN"),
        ("web_id", settings.official_web_id.as_str()), ("device_id", settings.official_device_id.as_str()),
    ];
    for (k, v) in pairs { query.insert(k.to_string(), v.to_string()); }
    let name = if settings.official_nickname.trim().is_empty() {
        format!("豆包账号 {}", settings.official_user_id)
    } else {
        settings.official_nickname.trim().to_string()
    };
    let acc = handle.add_account_from_session(
        &name, &settings.official_cookie, crate::dock::client::DEFAULT_UA, "",
        "https://www.doubao.com/chat/", query, &settings.official_user_id,
        &settings.official_nickname, "doubao",
    );
    Some(acc)
}

fn pick_official_model(models: &[crate::dock::store::ModelInfo], selected: &str) -> Option<crate::dock::store::ModelInfo> {
    if models.is_empty() { return None; }
    let enabled: Vec<&crate::dock::store::ModelInfo> = models.iter().filter(|m| m.enabled).collect();
    let list: Vec<&crate::dock::store::ModelInfo> = if enabled.is_empty() { models.iter().collect() } else { enabled };
    let sel = selected.to_lowercase();
    if sel.contains("pro") {
        if let Some(m) = list.iter().find(|m| {
            let n = m.name.to_lowercase();
            let i = m.id.to_lowercase();
            n.contains("pro") || i.contains("pro")
        }) { return Some((*m).clone()); }
    }
    if sel.contains("flash") || sel.contains("lite") || sel.contains("fast") {
        if let Some(m) = list.iter().find(|m| {
            let n = m.name.to_lowercase();
            n.contains("flash") || n.contains("lite") || n.contains("fast")
        }) { return Some((*m).clone()); }
    }
    list.first().map(|m| (*m).clone())
}

fn send_official_chat(ui: &Rc<Ui>, state: &SharedState, text: String, mut msgs: Vec<ChatMsg>, selected: String) {
    let settings_snapshot = state.borrow().data.settings.clone();
    let memory_ctx = { let s = state.borrow(); memory_context(&s.data.memories, s.data.settings.memory_enabled) };
    let prompt_for_worker = if memory_ctx.trim().is_empty() { text.clone() } else { format!("{}\n\n用户消息：\n{}", memory_ctx.trim_end(), text) };
    msgs.push(ChatMsg { role: "user".into(), content: text.clone() });
    msgs.push(ChatMsg { role: "assistant".into(), content: "正在连接豆包官方对话…".into() });
    {
        let mut s = state.borrow_mut();
        s.data.chat = msgs.clone();
        s.chat_busy = true;
        s.view = View::Chat;
        if s.data.chat.len() > 100 { let n = s.data.chat.len() - 100; s.data.chat.drain(0..n); }
    }
    save_state(state);
    ui.set_prompt("");
    ui.refresh_all(state);
    ui.render_chat(state, true);

    let (tx, rx) = mpsc::channel::<Result<String, String>>();
    let live = Arc::new(Mutex::new(String::new()));
    let live_worker = live.clone();
    std::thread::spawn(move || {
        let result = (|| -> Result<String, String> {
            let handle = crate::dock::global();
            let acc = ensure_official_account(&settings_snapshot)
                .ok_or_else(|| "官方账号会话不存在，请重新登录官方账号。".to_string())?;
            let models_now = handle.data.lock().unwrap().models.clone();
            let models = if models_now.is_empty() {
                crate::dock::client::sync_models(&handle, &acc)
                    .map_err(|e| format!("获取官方工作模型失败：{}", e.message))?
            } else { models_now };
            let model = pick_official_model(&models, &selected)
                .ok_or_else(|| "官方未返回可用的工作模型，请稍后重试。".to_string())?;
            let pref = handle.account(&acc.id).map(|a| a.prefs(&model)).unwrap_or_default();
            let effort = model.effort_or_default(&pref);
            let thinking = model.reasoning && !model.reasoning_levels.is_empty();
            let live_cb = live_worker.clone();
            let mut cb = move |ev: crate::dock::client::ChatEvent| {
                if !ev.text.is_empty() { live_cb.lock().unwrap().push_str(&ev.text); }
            };
            let ok = crate::dock::client::chat_stream(&handle, &acc.id, &model.id, &prompt_for_worker, &effort, thinking, &mut cb)
                .map_err(|e| {
                    let mut msg = e.message.clone();
                    if !e.code.is_empty() { msg.push_str(&format!("（{}）", e.code)); }
                    let sug = e.suggestion();
                    if !sug.is_empty() { msg.push_str(&format!(" {}", sug)); }
                    msg
                })?;
            let final_text = if ok.text.trim().is_empty() { live_worker.lock().unwrap().clone() } else { ok.text };
            if final_text.trim().is_empty() { Err("官方账号返回了空回复，请稍后重试。".into()) } else { Ok(final_text) }
        })();
        let _ = tx.send(result);
    });

    let ui2 = ui.clone();
    let state2 = state.clone();
    let live2 = live.clone();
    glib::timeout_add_local(Duration::from_millis(120), move || {
        let partial = live2.lock().unwrap().clone();
        if !partial.is_empty() {
            let mut changed = false;
            {
                let mut s = state2.borrow_mut();
                if let Some(last) = s.data.chat.last_mut() {
                    if last.role == "assistant" && last.content != partial {
                        last.content = partial.clone();
                        changed = true;
                    }
                }
            }
            if changed && matches!(state2.borrow().view, View::Chat) {
                ui2.render_chat(&state2, true);
            }
        }
        match rx.try_recv() {
            Ok(res) => {
                let (content, ok) = match res {
                    Ok(text) => (text, true),
                    Err(e) => (format!("请求失败：{}", e), false),
                };
                {
                    let mut s = state2.borrow_mut();
                    s.chat_busy = false;
                    if let Some(last) = s.data.chat.last_mut() {
                        if last.role == "assistant" { last.content = content.clone(); }
                        else { s.data.chat.push(ChatMsg { role: "assistant".into(), content: content.clone() }); }
                    }
                }
                save_state(&state2);
                if ok { ui2.toast("官方账号回复完成"); } else { ui2.toast(&content); }
                if matches!(state2.borrow().view, View::Chat) { ui2.render_chat(&state2, false); }
                ui2.refresh_view(&state2);
                glib::ControlFlow::Break
            }
            Err(mpsc::TryRecvError::Empty) => glib::ControlFlow::Continue,
            Err(mpsc::TryRecvError::Disconnected) => {
                {
                    let mut s = state2.borrow_mut();
                    s.chat_busy = false;
                }
                ui2.refresh_view(&state2);
                glib::ControlFlow::Break
            }
        }
    });
}

pub fn send_chat(ui: &Rc<Ui>, state: &SharedState, text: String) {
    if state.borrow().chat_busy {
        ui.toast("正在等待上一条回复，请稍候…");
        return;
    }
    let memory_ctx = { let s = state.borrow(); memory_context(&s.data.memories, s.data.settings.memory_enabled) };
    let (is_official, key, url, model, selected, msgs) = {
        let s = state.borrow();
        let is_official = official_logged(&s.data.settings);
        let key = s.data.settings.api_key.trim().to_string();
        let url = s.data.settings.api_url.trim().to_string();
        let model = resolve_api_model(&s.data.settings);
        let selected = s.data.settings.model_name.clone();
        (is_official, key, url, model, selected, s.data.chat.clone())
    };
    if is_official {
        send_official_chat(ui, state, text, msgs, selected);
        return;
    }
    if key.is_empty() {
        ui.toast("请先登录豆包官方账号，登录后可直接对话，无需 API Key");
        ui.open_settings(state, "账号");
        return;
    }
    if model.is_empty() {
        ui.toast(&format!("所选模型「{}」未绑定官方模型 ID，请在 设置 → 账号 中填写模型 Endpoint ID", selected));
        ui.open_settings(state, "账号");
        return;
    }
    let mut msgs = msgs;
    msgs.push(ChatMsg { role: "user".into(), content: text.clone() });
    {
        let mut s = state.borrow_mut();
        s.data.chat = msgs.clone();
        s.chat_busy = true;
        s.view = View::Chat;
        if s.data.chat.len() > 100 { let n = s.data.chat.len() - 100; s.data.chat.drain(0..n); }
    }
    save_state(state);
    ui.set_prompt("");
    ui.refresh_all(state);
    ui.render_chat(state, true);
    let mut payload_msgs = msgs.clone();
    if !memory_ctx.trim().is_empty() {
        payload_msgs.insert(0, ChatMsg { role: "system".into(), content: memory_ctx });
    }
    let (tx, rx) = mpsc::channel::<Result<ApiOutcome, String>>();
    std::thread::spawn(move || {
        let result = call_chat_once(&key, &url, &model, &payload_msgs);
        let _ = tx.send(result);
    });
    let ui2 = ui.clone();
    let state2 = state.clone();
    glib::timeout_add_local(Duration::from_millis(60), move || match rx.try_recv() {
        Ok(res) => {
            let (content, ok, note) = match res {
                Ok(out) => {
                    let model_note = if out.model.is_empty() { String::new() } else { format!(" · 服务端模型 {}", out.model) };
                    let content = if out.model.is_empty() { out.content } else { format!("{}\n\n—— 由 {} 响应（{} ms{}）", out.content, out.model, out.latency_ms, if out.usage.is_empty() { String::new() } else { format!(" · {}", out.usage) }) };
                    (content, true, format!("{} 响应完成{}", state2.borrow().data.settings.model_name, model_note))
                }
                Err(e) => (format!("请求失败：{}", e), false, String::new()),
            };
            {
                let mut s = state2.borrow_mut();
                s.chat_busy = false;
                s.data.chat.push(ChatMsg { role: "assistant".into(), content: content.clone() });
            }
            save_state(&state2);
            if ok { if !note.is_empty() { ui2.toast(&note); } } else { ui2.toast(&content); }
            if matches!(state2.borrow().view, View::Chat) { ui2.render_chat(&state2, false); }
            ui2.refresh_view(&state2);
            glib::ControlFlow::Break
        }
        Err(mpsc::TryRecvError::Empty) => glib::ControlFlow::Continue,
        Err(mpsc::TryRecvError::Disconnected) => {
            state2.borrow_mut().chat_busy = false;
            ui2.refresh_view(&state2);
            glib::ControlFlow::Break
        }
    });
}

pub fn retry_record(ui: &Rc<Ui>, state: &SharedState, id: &str) {
    let (prompt, proj, folder) = {
        let s = state.borrow();
        match s.data.history.iter().find(|r| r.id == id) {
            Some(r) => (r.prompt.clone(), r.project_name.clone(), r.context_folder.clone()),
            None => return,
        }
    };
    if prompt.trim().is_empty() { ui.toast("该记录没有可重跑的任务描述"); return; }
    if !proj.is_empty() {
        let mut s = state.borrow_mut();
        if let Some(p) = s.data.projects.iter().find(|p| p.name == proj) { s.data.active_project = Some(p.id.clone()); }
    }
    let _ = folder;
    start_worker(ui, state, prompt);
}
