//! 豆包连接 · OpenAI 兼容本地桥的原生 GTK3 控制窗口（纯 Rust，不内嵌网页）。

use super::bridge::{self, MODELS};
use super::{self as connect};
use crate::dock;
use gtk::gdk;
use gtk::prelude::*;
use gtk::{
    Align, Box as GBox, Button, ComboBoxText, CssProvider, Entry, Label, Orientation, PolicyType,
    ScrolledWindow, TextView, Window, WindowPosition, STYLE_PROVIDER_PRIORITY_APPLICATION,
};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::mpsc;
use std::time::Duration;

const CSS: &str = r#"
* { font-family: "Source Han Sans CN","Source Han Sans SC","Noto Sans CJK SC","DejaVu Sans",sans-serif; }
.cn-win { background-color: #0d1017; }
.cn-win label { color: #e6ebf5; }
.cn-head { background-color: #111623; border-bottom: 1px solid #232b3d; padding: 10px 14px; }
.cn-brand { font-size: 16px; font-weight: 700; color: #ffffff; }
.cn-ver { font-size: 11px; color: #8b95a8; }
.cn-badge { background-color: #1a2130; border: 1px solid #2a3348; border-radius: 13px; padding: 3px 10px; color: #9fb0cc; font-size: 12px; }
.cn-badge.on { color: #7dffb2; border-color: #2c5a43; background-color: #12261c; }
.cn-badge.off { color: #ff9b9b; border-color: #59303a; background-color: #24161a; }
.cn-btn { background-color: #1a2130; border: 1px solid #2a3348; border-radius: 9px; padding: 6px 12px; min-height: 18px; color: #e6ebf5; font-size: 12.5px; }
.cn-btn:hover { background-color: #232d40; border-color: #3a4763; }
.cn-btn.primary { background-image: linear-gradient(135deg, #5b8cff, #7b5cff); border-color: #6c7cff; color: #ffffff; font-weight: 600; }
.cn-btn.danger { border-color: #59303a; color: #ff8b8b; }
.cn-btn.small { padding: 4px 9px; min-height: 16px; font-size: 11.5px; border-radius: 7px; }
.cn-card { background-color: #151a24; border: 1px solid #242c3d; border-radius: 12px; padding: 11px 13px; }
.cn-title { font-size: 13.5px; font-weight: 700; color: #ffffff; }
.cn-meta { font-size: 11.5px; color: #8b95a8; }
.cn-ok { color: #3ecf8e; } .cn-warn { color: #f5a524; } .cn-err { color: #ff7b7b; }
.cn-entry, .cn-win entry { background-color: #0f141e; color: #e6ebf5; border: 1px solid #2a3348; border-radius: 8px; padding: 6px 9px; min-height: 20px; }
.cn-win textview, .cn-win textview text { background-color: #0f141e; color: #e6ebf5; font-size: 12.5px; }
.cn-win combobox button { background-color: #0f141e; color: #e6ebf5; border: 1px solid #2a3348; border-radius: 8px; padding: 4px 8px; min-height: 22px; }
.cn-win combobox button cellview { color: #e6ebf5; }
.cn-scroll { background-color: transparent; border: none; }
.cn-footer { background-color: #0f131d; border-top: 1px solid #232b3d; padding: 6px 14px; color: #8b95a8; font-size: 11.5px; }
.cn-row { border-bottom: 1px solid #1d2433; padding: 5px 2px; }
"#;

fn ensure_css() {
    use std::sync::Once;
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        if let Some(screen) = gdk::Screen::default() {
            let p = CssProvider::new();
            p.load_from_data(CSS.as_bytes()).unwrap_or_else(|e| eprintln!("豆包连接样式警告：{}", e.message()));
            gtk::StyleContext::add_provider_for_screen(&screen, &p, STYLE_PROVIDER_PRIORITY_APPLICATION + 3);
        }
    });
}

fn lab(text: &str, class: &str) -> Label {
    let l = Label::new(Some(text));
    l.set_halign(Align::Start);
    l.set_xalign(0.0);
    if !class.is_empty() { l.style_context().add_class(class); }
    l
}
fn btn(text: &str, class: &str) -> Button {
    let b = Button::with_label(text);
    b.set_relief(gtk::ReliefStyle::None);
    b.set_focus_on_click(false);
    b.style_context().add_class("cn-btn");
    for c in class.split_whitespace() { if !c.is_empty() { b.style_context().add_class(c); } }
    b
}
fn hbox(sp: i32) -> GBox { GBox::new(Orientation::Horizontal, sp) }
fn vbox(sp: i32) -> GBox { GBox::new(Orientation::Vertical, sp) }
fn card() -> GBox {
    let c = vbox(6);
    c.style_context().add_class("cn-card");
    c
}
fn scroll(child: &impl IsA<gtk::Widget>, h: i32) -> ScrolledWindow {
    let sw = ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>);
    sw.set_policy(PolicyType::Never, PolicyType::Automatic);
    sw.set_min_content_height(h);
    sw.set_hexpand(true);
    sw.style_context().add_class("cn-scroll");
    sw.add(child);
    sw
}

struct Ui {
    handle: dock::DockHandle,
    window: Window,
    badge: Label,
    base_lbl: Label,
    session_lbl: Label,
    error_lbl: Label,
    port_entry: Entry,
    btn_start: Button,
    btn_stop: Button,
    btn_restart: Button,
    btn_refresh: Button,
    model_combo: ComboBoxText,
    prompt_view: TextView,
    result_view: TextView,
    test_status: Label,
    footer: Label,
}

const DSH_CONFIG: &str = r#"{
  // DeepSeek Harness：llm-pi-ai 的 doubao provider（与 dsh-doubao-connect 一致）
  provider: doubao
  baseURL: http://127.0.0.1:18764/v1
  apiKey: doubao-local
  models:
    - auto (自动)
    - doubao-2-1-lite / doubao-2-1-pro
    - deepseek-v4-1-flash
    - glm-5-4 / glm-5-3 / glm-5-3-flash
    - qwen4-max
    - kimi-k3-1-pro / kimi-k3-1-pro-highspeed / kimi-k3
  contextWindow: 256000, maxTokens: 32768
}"#;

fn port_from_entry(ui: &Ui) -> u16 {
    ui.port_entry.text().trim().parse::<u16>().ok().filter(|p| *p > 0).unwrap_or(connect::DEFAULT_PORT)
}

fn refresh_status(ui: &Ui) {
    let own = connect::running_port();
    let port = own.unwrap_or_else(|| port_from_entry(ui));
    let healthy = bridge::local_health(port).is_ok();
    let running = own.or(if healthy { Some(port) } else { None });
    let s = bridge::resolve_session(&dock::global());
    ui.base_lbl.set_text(&format!("http://127.0.0.1:{}/v1", port));
    ui.session_lbl.set_text(&format!(
        "{} · {}",
        if s.session_id.is_empty() { "未找到豆包登录态" } else { "已找到豆包登录态" },
        s.source
    ));
    if let Some(_p) = running {
        let health = bridge::local_health(port);
        let err = health.as_ref().ok().and_then(|h| h.get("lastError")).and_then(|x| x.as_str()).unwrap_or("").to_string();
        ui.error_lbl.set_text(if err.is_empty() { "无" } else { &err });
        ui.badge.set_text(&format!("● 运行中 · 127.0.0.1:{}", port));
        ui.badge.style_context().remove_class("off");
        ui.badge.style_context().add_class("on");
    } else {
        ui.error_lbl.set_text("服务未启动");
        ui.badge.set_text("○ 已停止");
        ui.badge.style_context().remove_class("on");
        ui.badge.style_context().add_class("off");
    }
    ui.btn_start.set_sensitive(running.is_none());
    ui.btn_stop.set_sensitive(own.is_some());
    ui.port_entry.set_sensitive(running.is_none());
}

fn run(parent: Option<&Window>) -> Window {
    ensure_css();
    let window = Window::new(gtk::WindowType::Toplevel);
    window.set_title("豆包连接 · 豆包电脑版 v3.6.1");
    window.set_default_size(1160, 820);
    window.set_position(WindowPosition::Center);
    if let Some(p) = parent { window.set_transient_for(Some(p)); }
    window.style_context().add_class("cn-win");

    let root = vbox(0);
    root.style_context().add_class("cn-win");

    // Header
    let head = hbox(10);
    head.style_context().add_class("cn-head");
    head.pack_start(&lab("⇄ 豆包连接", "cn-brand"), false, false, 0);
    head.pack_start(&lab("dsh-doubao-connect 语义 · OpenAI 兼容桥 · 纯 Rust 原生", "cn-ver"), false, false, 0);
    let sp = GBox::new(Orientation::Horizontal, 0); sp.set_hexpand(true);
    head.pack_start(&sp, true, true, 0);
    let badge = lab("○ 已停止", "cn-badge");
    head.pack_start(&badge, false, false, 0);
    root.pack_start(&head, false, false, 0);

    let body = vbox(10);
    body.set_margin_top(12); body.set_margin_bottom(10); body.set_margin_start(14); body.set_margin_end(14);

    // 状态卡
    let c_status = card();
    let r0 = hbox(10);
    r0.pack_start(&lab("服务状态", "cn-title"), false, false, 0);
    r0.pack_start(&lab("本地 OpenAI 兼容接口 · 豆包账号对外提供 /v1/models 与 /v1/chat/completions", "cn-meta"), false, false, 0);
    c_status.pack_start(&r0, false, false, 0);
    let base_row = hbox(8);
    base_row.pack_start(&lab("Base URL", "cn-meta"), false, false, 0);
    let base_lbl = lab("http://127.0.0.1:18764/v1", "cn-title");
    base_lbl.set_selectable(true);
    base_row.pack_start(&base_lbl, false, false, 0);
    let btn_copy = btn("复制 DSH 配置", "small");
    base_row.pack_start(&btn_copy, false, false, 0);
    let sp2 = GBox::new(Orientation::Horizontal, 0); sp2.set_hexpand(true); base_row.pack_start(&sp2, true, true, 0);
    base_row.pack_start(&lab("API Key：任意（如 doubao-local）", "cn-meta"), false, false, 0);
    c_status.pack_start(&base_row, false, false, 0);
    let session_lbl = lab("登录态：检测中…", "cn-meta");
    session_lbl.set_line_wrap(true);
    c_status.pack_start(&session_lbl, false, false, 0);
    let err_row = hbox(8);
    err_row.pack_start(&lab("最后错误：", "cn-meta"), false, false, 0);
    let error_lbl = lab("无", "cn-warn");
    error_lbl.set_line_wrap(true);
    error_lbl.set_selectable(true);
    err_row.pack_start(&error_lbl, true, true, 0);
    c_status.pack_start(&err_row, false, false, 0);
    body.pack_start(&c_status, false, false, 0);

    // 控制卡
    let c_ctrl = card();
    let ctl_row = hbox(8);
    ctl_row.pack_start(&lab("监听端口", "cn-title"), false, false, 0);
    let port_entry = Entry::new();
    port_entry.set_text(&connect::DEFAULT_PORT.to_string());
    port_entry.set_width_chars(7);
    port_entry.style_context().add_class("cn-entry");
    ctl_row.pack_start(&port_entry, false, false, 0);
    let btn_start = btn("启动服务", "primary");
    let btn_stop = btn("停止", "danger");
    let btn_restart = btn("重启", "");
    let btn_refresh = btn("刷新状态", "small");
    ctl_row.pack_start(&btn_start, false, false, 0);
    ctl_row.pack_start(&btn_stop, false, false, 0);
    ctl_row.pack_start(&btn_restart, false, false, 0);
    ctl_row.pack_start(&btn_refresh, false, false, 0);
    let sp3 = GBox::new(Orientation::Horizontal, 0); sp3.set_hexpand(true); ctl_row.pack_start(&sp3, true, true, 0);
    ctl_row.pack_start(&lab("启动软件时自动监听；日志 ~/.config/doubao-desktop/connect.log", "cn-meta"), false, false, 0);
    c_ctrl.pack_start(&ctl_row, false, false, 0);
    let hint = lab("凭据顺序：环境变量 DOUBAO_SESSIONID / DOUBAO_DEVICE_ID → 豆包驿站当前账号 → 豆包客户端 Local State。默认 drop 系统提示避免审核拒答；agent_mode=0 为普通对话模式。", "cn-meta");
    hint.set_line_wrap(true);
    c_ctrl.pack_start(&hint, false, false, 0);
    body.pack_start(&c_ctrl, false, false, 0);

    // 中间两列：模型 + 用法 / 测试
    let mid = hbox(10);
    let left_sw = ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>);
    left_sw.set_policy(PolicyType::Never, PolicyType::Automatic);
    left_sw.set_size_request(440, -1);
    left_sw.set_min_content_height(340);
    left_sw.style_context().add_class("cn-scroll");
    let left = vbox(10);
    left.set_margin_end(4);
    left_sw.add(&left);
    let c_models = card();
    let mh = hbox(8);
    mh.pack_start(&lab(&format!("模型列表（{} 个）", MODELS.len()), "cn-title"), false, false, 0);
    mh.pack_start(&lab("对应豆包 model_item_key", "cn-meta"), false, false, 0);
    c_models.pack_start(&mh, false, false, 0);
    for m in MODELS {
        let row = hbox(6);
        row.style_context().add_class("cn-row");
        let idl = lab(m.id, "cn-title"); idl.set_size_request(175, -1);
        let nl = lab(m.name, ""); nl.set_size_request(105, -1);
        row.pack_start(&idl, false, false, 0);
        row.pack_start(&nl, false, false, 0);
        row.pack_start(&lab(m.key, "cn-meta"), true, true, 0);
        c_models.pack_start(&row, false, false, 0);
    }
    left.pack_start(&c_models, false, false, 0);
    let c_usage = card();
    c_usage.pack_start(&lab("如何接入 DeepSeek Harness / 其他客户端", "cn-title"), false, false, 0);
    let usage = "• DeepSeek Harness（dsh-doubao-connect 同款）：llm-pi-ai 中新增 provider「doubao」，baseURL 填 http://127.0.0.1:18764/v1，Authorization 任意（如 Bearer doubao-local），模型 id 用左表。\n• 任意 OpenAI 兼容客户端：Base URL 填上述地址，API Key 任意。\n• 接口：GET /health、GET /v1/models、POST /v1/chat/completions（stream / 非 stream / tools）。\n• 实际走豆包客户端私有协议 /chat/completion；同一对话前缀命中时自动复用豆包会话，只发送新增消息。\n• 工具调用：豆包输出 <tool_call>{...}</tool_call> 标签，桥转换为标准 OpenAI tool_calls。\n• 会话标题生成/更新请求在本地直接回答，不请求豆包。";
    let ul = lab(usage, "cn-meta");
    ul.set_line_wrap(true);
    ul.set_max_width_chars(46);
    ul.set_selectable(true);
    c_usage.pack_start(&ul, false, false, 0);
    left.pack_start(&c_usage, false, false, 0);
    mid.pack_start(&left_sw, false, true, 0);

    let right = vbox(10);
    right.set_size_request(0, 340);
    let c_test = card();
    let th = hbox(8);
    th.pack_start(&lab("在线测试", "cn-title"), false, false, 0);
    let model_combo = ComboBoxText::new();
    for m in MODELS { model_combo.append(Some(m.id), &format!("{} · {}", m.id, m.name)); }
    model_combo.set_active_id(Some("auto"));
    th.pack_start(&model_combo, false, false, 0);
    let btn_send = btn("发送测试", "primary");
    th.pack_start(&btn_send, false, false, 0);
    let test_status = lab("就绪", "cn-meta");
    th.pack_start(&test_status, true, true, 0);
    c_test.pack_start(&th, false, false, 0);
    c_test.pack_start(&lab("提示词", "cn-meta"), false, false, 0);
    let prompt_view = TextView::new();
    prompt_view.set_wrap_mode(gtk::WrapMode::WordChar);
    prompt_view.set_size_request(-1, 74);
    prompt_view.buffer().unwrap().set_text("你好，请用一句话介绍你自己。");
    c_test.pack_start(&scroll(&prompt_view, 74), false, false, 0);
    c_test.pack_start(&lab("回复（经本机 /v1/chat/completions 非流式；有工具时显示 tool_calls）", "cn-meta"), false, false, 0);
    let result_view = TextView::new();
    result_view.set_wrap_mode(gtk::WrapMode::WordChar);
    result_view.set_editable(false);
    result_view.set_cursor_visible(false);
    c_test.pack_start(&scroll(&result_view, 240), true, true, 0);
    right.pack_start(&c_test, true, true, 0);
    mid.pack_start(&right, true, true, 0);
    body.pack_start(&mid, true, true, 0);

    root.pack_start(&body, true, true, 0);

    let footer = lab("就绪 · 豆包连接原生模块 v3.6.1（本地 OpenAI 兼容桥，默认端口 18764）", "");
    footer.style_context().add_class("cn-footer");
    root.pack_start(&footer, false, false, 0);

    window.add(&root);

    // 主程序已自动启动；独立 GUI 模式也顺手拉起
    if connect::running_port().is_none() { connect::boot_background(); }

    let ui = Rc::new(Ui {
        handle: dock::global(), window: window.clone(), badge, base_lbl, session_lbl, error_lbl, port_entry,
        btn_start, btn_stop, btn_restart, btn_refresh, model_combo, prompt_view, result_view, test_status, footer,
    });

    // Bind: copy config
    {
        let u = ui.clone();
        btn_copy.connect_clicked(move |_| {
            gtk::Clipboard::get(&gdk::SELECTION_CLIPBOARD).set_text(DSH_CONFIG);
            u.footer.set_text("已复制 DeepSeek Harness doubao provider 配置说明到剪贴板");
        });
    }
    // Bind: start
    {
        let u = ui.clone();
        let b = ui.btn_start.clone();
        b.connect_clicked(move |_| {
            let port = port_from_entry(&u);
            match connect::start(port) {
                Ok(p) => u.footer.set_text(&format!("豆包连接已启动：http://127.0.0.1:{}/v1", p)),
                Err(e) => u.footer.set_text(&format!("启动失败：{}", e)),
            }
            refresh_status(&u);
        });
    }
    // Bind: stop
    {
        let u = ui.clone();
        ui.btn_stop.clone().connect_clicked(move |_| {
            connect::stop();
            u.footer.set_text("豆包连接已停止");
            refresh_status(&u);
        });
    }
    // Bind: restart
    {
        let u = ui.clone();
        ui.btn_restart.clone().connect_clicked(move |_| {
            let port = port_from_entry(&u);
            match connect::start(port) {
                Ok(p) => u.footer.set_text(&format!("已重启：http://127.0.0.1:{}/v1", p)),
                Err(e) => u.footer.set_text(&format!("重启失败：{}", e)),
            }
            refresh_status(&u);
        });
    }
    // Bind: refresh
    {
        let u = ui.clone();
        ui.btn_refresh.clone().connect_clicked(move |_| {
            refresh_status(&u);
            u.footer.set_text("状态已刷新");
        });
    }
    // Bind: test send
    {
        let u = ui.clone();
        btn_send.connect_clicked(move |_| {
            let Some(port) = connect::running_port() else {
                u.test_status.set_text("服务未启动，请先启动");
                return;
            };
            let model = u.model_combo.active_id().map(|s| s.to_string()).unwrap_or_else(|| "auto".into());
            let buf = u.prompt_view.buffer().unwrap();
            let prompt = buf.text(&buf.start_iter(), &buf.end_iter(), false).map(|s| s.to_string()).unwrap_or_default();
            if prompt.trim().is_empty() { u.test_status.set_text("请输入提示词"); return; }
            u.test_status.set_text("发送中…");
            u.result_view.buffer().unwrap().set_text("");
            let (tx, rx) = mpsc::channel::<Result<serde_json::Value, String>>();
            std::thread::spawn(move || {
                let payload = serde_json::json!({
                    "model": model, "stream": false,
                    "messages": [{"role": "user", "content": prompt}],
                });
                let _ = tx.send(bridge::local_chat(port, &payload));
            });
            let u2 = u.clone();
            gtk::glib::timeout_add_local(Duration::from_millis(120), move || {
                match rx.try_recv() {
                    Ok(Ok(v)) => {
                        let msg = v.pointer("/choices/0/message").cloned().unwrap_or(serde_json::Value::Null);
                        let pretty = serde_json::to_string_pretty(&msg).unwrap_or_default();
                        u2.result_view.buffer().unwrap().set_text(&pretty);
                        u2.test_status.set_text("测试完成");
                        refresh_status(&u2);
                        gtk::glib::ControlFlow::Break
                    }
                    Ok(Err(e)) => {
                        u2.result_view.buffer().unwrap().set_text(&format!("测试失败：{}", e));
                        u2.test_status.set_text("失败");
                        refresh_status(&u2);
                        gtk::glib::ControlFlow::Break
                    }
                    Err(mpsc::TryRecvError::Empty) => gtk::glib::ControlFlow::Continue,
                    Err(mpsc::TryRecvError::Disconnected) => {
                        u2.test_status.set_text("测试线程异常退出");
                        gtk::glib::ControlFlow::Break
                    }
                }
            });
        });
    }

    refresh_status(&ui);
    ui.footer.set_text("就绪 · 豆包连接原生模块 v3.6.1（本地 OpenAI 兼容桥，默认端口 18764）");
    window.show_all();
    window.clone()
}

pub fn open_window(parent: Option<&Window>) {
    let w = run(parent);
    w.show_all();
    std::mem::forget(w);
}

pub fn run_standalone() {
    let w = run(None);
    w.show_all();
    gtk::main();
    drop(w);
}
