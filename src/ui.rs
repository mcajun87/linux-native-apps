//! RMMZ_GPT_movement Linux 原生工作台（纯 GTK3 + Cairo）：
//! 左侧复刻 RMMZ 场景/移动/气泡/跳跃预览，右侧与本地兼容服务对话，复现上游 test.js 的 choices/next_action 交互。
use crate::model::{Config, Message, APP_VERSION, DEFAULT_SYSTEM_PROMPT, DEFAULT_OLLAMA_BASE, DEFAULT_OLLAMA_MODEL, UPSTREAM_ARK_BASE, UPSTREAM_ARK_MODEL};
use crate::prompt::{parse_npc_reply, NpcReply};
use crate::server::{self, ServerHandle};
use crate::sim::{balloon_glyph, Sim, BALLOON_NAMES};
use gtk::cairo::Context as CairoContext;
use gtk::glib;
use gtk::prelude::*;
use gtk::{Adjustment, Box as GBox, Button, CheckButton, ComboBoxText, Entry, FileChooserAction, FileChooserDialog,
    Label, MessageDialog, MessageType, Orientation, ResponseType, ScrolledWindow, SpinButton, TextView, Window, WindowPosition};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;

fn sc(w: &impl IsA<gtk::Widget>, class: &str) { let c = w.style_context(); for cl in class.split_whitespace() { c.add_class(cl); } }
fn label(text: &str, class: &str) -> Label { let l = Label::new(Some(text)); l.set_xalign(0.0); if !class.is_empty() { sc(&l, class); } l }
fn wrap_label(text: &str, class: &str) -> Label { let l = label(text, class); l.set_line_wrap(true); l.set_line_wrap_mode(gtk::pango::WrapMode::WordChar); l }
fn vbox(sp: i32) -> GBox { GBox::new(Orientation::Vertical, sp) }
fn hbox(sp: i32) -> GBox { GBox::new(Orientation::Horizontal, sp) }
fn clear(c: &GBox) { for ch in c.children() { c.remove(&ch); } }
fn spacer() -> GBox { let b = vbox(0); b.set_hexpand(true); b }
fn btn(text: &str, class: &str) -> Button { let b = Button::with_label(text); if !class.is_empty() { sc(&b, class); } b }
fn entry(text: &str, ph: &str) -> Entry { let e = Entry::new(); e.set_text(text); e.set_placeholder_text(Some(ph)); e.set_hexpand(true); e }
fn spin_range(min: f64, max: f64, step: f64, val: f64) -> SpinButton {
    let s = SpinButton::new(Some(&Adjustment::new(val, min, max, step, 10.0, 0.0)), 1.0, 0);
    s.set_numeric(true); s.set_value(val); s
}
fn tv_text(tv: &TextView) -> String {
    tv.buffer().and_then(|b| b.text(&b.start_iter(), &b.end_iter(), false).map(|g| g.to_string())).unwrap_or_default()
}
fn textview(text: &str, w: i32, h: i32) -> TextView {
    let tv = TextView::new(); if let Some(b) = tv.buffer() { b.set_text(text); } tv.set_wrap_mode(gtk::WrapMode::WordChar); tv.set_size_request(w, h); tv
}
fn dialog_window(parent: &Window, title: &str, w: i32, h: i32) -> Window {
    let win = Window::builder().title(title).modal(true).transient_for(parent).default_width(w).default_height(h).resizable(true).build();
    win.set_position(WindowPosition::CenterOnParent); win
}
fn msg_error(parent: &Window, text: &str) {
    let d = MessageDialog::new(Some(parent), gtk::DialogFlags::MODAL, MessageType::Error, gtk::ButtonsType::Ok, text);
    d.set_title("RMMZ NPC"); d.connect_response(|d, _| d.close()); d.show_all();
}

#[derive(Clone)]
struct ChatItem { role: String, text: String, action: String }

#[derive(Clone)]
struct App {
    window: Window,
    cfg: Rc<RefCell<Config>>,
    server: Rc<RefCell<Option<ServerHandle>>>,
    sim: Rc<RefCell<Sim>>,
    transcript: Rc<RefCell<Vec<ChatItem>>>,
    choices: Rc<RefCell<Vec<String>>>,
    pending: Rc<Cell<bool>>,
    map_area: gtk::DrawingArea,
    chat_box: GBox,
    chat_scroll: ScrolledWindow,
    choices_box: GBox,
    action_live: Label,
    log_label: Label,
    log_sw: ScrolledWindow,
    last_log_sig: Rc<RefCell<String>>,
    step_label: Label,
    status_server: Label,
    api_dot: Label,
    status_provider: Label,
    footer_left: Label,
    footer_right: Label,
    input: Entry,
    send_btn: Button,
    tx_tx: mpsc::Sender<Result<NpcReply, String>>,
    rx: Rc<RefCell<mpsc::Receiver<Result<NpcReply, String>>>>,
}

fn refresh_status(app: &App) {
    let cfg = app.cfg.borrow().clone();
    let srv = app.server.borrow();
    match srv.as_ref() {
        Some(h) => {
            sc(&app.api_dot, "api-dot-on"); app.api_dot.style_context().remove_class("api-dot-off");
            app.status_server.set_text(&format!("本地服务 127.0.0.1:{}", h.port));
            let turns = h.turn_count();
            let msgs = app.transcript.borrow().len();
            app.footer_left.set_text(&format!("对话 {} 轮 · 消息 {} 条 · 历史 {} 条（system + 多轮）", turns, msgs, h.snapshot().len()));
        }
        None => {
            sc(&app.api_dot, "api-dot-off"); app.api_dot.style_context().remove_class("api-dot-on");
            app.status_server.set_text("本地服务未启动");
            app.footer_left.set_text("本地服务未启动 · 请在设置中检查端口");
        }
    }
    app.status_provider.set_text(&format!("{} · {}", cfg.provider_label(), if cfg.model.trim().is_empty() { "未设置模型" } else { cfg.model.trim() }));
    app.footer_right.set_text(&format!("RMMZ_GPT_movement 原生版 v{} · POST /v1/completions", APP_VERSION));
    let pending = app.pending.get();
    app.send_btn.set_sensitive(!pending);
    app.send_btn.set_label(if pending { "等待 NPC…" } else { "发送" });
}

fn scroll_chat_bottom(app: &App) {
    let adj = app.chat_scroll.vadjustment();
    glib::timeout_add_local_once(Duration::from_millis(60), move || {
        adj.set_value((adj.upper() - adj.page_size()).max(0.0));
    });
}

fn render_chat(app: &App) {
    clear(&app.chat_box);
    let items = app.transcript.borrow().clone();
    if items.is_empty() {
        let empty = vbox(8); empty.set_valign(gtk::Align::Center); empty.set_halign(gtk::Align::Center); empty.set_vexpand(true); empty.set_margin_top(80);
        let g = Label::new(Some("♪")); sc(&g, "empty-glyph"); g.set_size_request(64, 64); g.set_halign(gtk::Align::Center); g.set_valign(gtk::Align::Center);
        empty.pack_start(&g, false, false, 0);
        empty.pack_start(&label("和场景里的 NPC 聊聊吧", "empty-title"), false, false, 0);
        empty.pack_start(&label("发送「你好啊」开始对话；NPC 回复会驱动移动、气泡与 next_action", "empty-sub"), false, false, 0);
        app.chat_box.pack_start(&empty, true, true, 0);
    } else {
        for it in items.iter() {
            if it.role == "user" {
                let row = hbox(0); row.set_halign(gtk::Align::End);
                let card = vbox(2); sc(&card, "chat-user"); card.set_margin_bottom(8); card.set_margin_top(2);
                let nm = label("玩家", "chat-name"); nm.set_halign(gtk::Align::End); card.pack_start(&nm, false, false, 0);
                let txt = wrap_label(&it.text, "chat-text"); txt.set_max_width_chars(42); txt.set_halign(gtk::Align::End); card.pack_start(&txt, false, false, 0);
                row.pack_start(&card, false, false, 0); app.chat_box.pack_start(&row, false, false, 0);
            } else if it.role == "npc" {
                let row = hbox(0); row.set_halign(gtk::Align::Start);
                let card = vbox(3); sc(&card, "chat-npc"); card.set_margin_bottom(8); card.set_margin_top(2);
                let nm = label("NPC", "chat-name"); card.pack_start(&nm, false, false, 0);
                let txt = wrap_label(&it.text, "chat-text"); txt.set_max_width_chars(44); card.pack_start(&txt, false, false, 0);
                if !it.action.is_empty() {
                    let badge = label(&format!("next_action · {}", it.action), "action-banner"); badge.set_margin_top(4); card.pack_start(&badge, false, false, 0);
                }
                row.pack_start(&card, false, false, 0); app.chat_box.pack_start(&row, false, false, 0);
            } else {
                let l = wrap_label(&it.text, "chat-sys"); l.set_margin_top(3); l.set_margin_bottom(6); l.set_margin_start(4);
                app.chat_box.pack_start(&l, false, false, 0);
            }
        }
    }
    app.chat_box.show_all();
    scroll_chat_bottom(app);
    refresh_status(app);
}

fn render_choices(app: &App) {
    clear(&app.choices_box);
    let choices = app.choices.borrow().clone();
    if choices.is_empty() { app.choices_box.hide(); return; }
    app.choices_box.pack_start(&label("选择你的回应（RMMZ $gameMessage.setChoices，第 3 项结束对话）", "field-label"), false, false, 0);
    for (i, ch) in choices.iter().enumerate() {
        let b = btn(ch, "choice");
        if i == 2 || ch == "没事了" { sc(&b, "choice-last"); }
        let a = app.clone(); let idx = i; let text = ch.clone();
        b.connect_clicked(move |_| {
            if a.pending.get() { return; }
            a.choices.borrow_mut().clear(); render_choices(&a);
            if idx == 2 {
                a.transcript.borrow_mut().push(ChatItem { role: "sys".into(), text: format!("你选择了：{}", text), action: String::new() });
                a.transcript.borrow_mut().push(ChatItem { role: "sys".into(), text: "好的，回见".into(), action: String::new() });
                if let Ok(mut s) = a.sim.try_borrow_mut() { s.push_log(&format!("选择回调 idx={}：$gameMessage.add(\"好的，回见\")，本次 saySth 流程结束", idx)); }
                render_chat(&a); a.map_area.queue_draw();
            } else {
                send_message(&a, &text);
            }
        });
        app.choices_box.pack_start(&b, false, false, 0);
    }
    app.choices_box.show_all();
}

fn send_message(app: &App, text: &str) {
    let text = text.trim().to_string();
    if text.is_empty() || app.pending.get() { return; }
    let cfg = app.cfg.borrow().clone();
    app.transcript.borrow_mut().push(ChatItem { role: "user".into(), text: text.clone(), action: String::new() });
    if cfg.move_on_say {
        let started = app.sim.borrow_mut().trigger_say_movement();
        if started { app.map_area.queue_draw(); }
    }
    let port = app.server.borrow().as_ref().map(|h| h.port);
    let Some(port) = port else {
        app.transcript.borrow_mut().push(ChatItem { role: "sys".into(), text: "发送失败：本地兼容服务未启动，请在设置中检查端口后重试".into(), action: String::new() });
        render_chat(app); return;
    };
    app.pending.set(true);
    app.input.set_text("");
    render_chat(app);
    render_choices(app);
    let tx = app.tx_tx.clone();
    std::thread::spawn(move || {
        let result: Result<NpcReply, String> = (|| {
            let client = reqwest::blocking::Client::builder().no_proxy().timeout(Duration::from_secs(100)).build().map_err(|e| e.to_string())?;
            let resp = client.post(format!("http://127.0.0.1:{}/v1/completions", port))
                .json(&serde_json::json!({"content": text})).send().map_err(|e| format!("连接本地服务失败：{}", e))?;
            let status = resp.status();
            let body = resp.text().unwrap_or_default();
            if !status.is_success() {
                return Err(serde_json::from_str::<String>(&body).unwrap_or_else(|_| format!("本地服务返回 HTTP {}：{}", status.as_u16(), body.chars().take(200).collect::<String>())));
            }
            // 上游 FastAPI 返回 JSON 字符串：response.json() 得到字符串，再 JSON.parse
            let reply_text: String = serde_json::from_str(&body).map_err(|e| format!("响应不是 JSON 字符串：{}（{}）", e, body.chars().take(120).collect::<String>()))?;
            Ok(parse_npc_reply(&reply_text))
        })();
        let _ = tx.send(result);
    });
}

fn finish_reply(app: &App, result: Result<NpcReply, String>) {
    app.pending.set(false);
    match result {
        Ok(reply) => {
            let cfg = app.cfg.borrow().clone();
            let action_text = if reply.has_action() { reply.action_text() } else { String::new() };
            app.transcript.borrow_mut().push(ChatItem { role: "npc".into(), text: reply.response.clone(), action: action_text.clone() });
            {
                let mut s = app.sim.borrow_mut();
                s.npc_message = reply.response.clone();
                if reply.has_action() {
                    s.apply_next_actions(&reply.next_action, cfg.balloon_on_action);
                } else {
                    s.push_log(&format!("NPC 回复 choices={:?}：$gameMessage.setChoices(choices, 2, 2) 等待玩家选择", reply.choices));
                }
            }
            {
                let mut ch = app.choices.borrow_mut();
                ch.clear();
                if !reply.has_action() { *ch = reply.choices.clone(); }
            }
            render_chat(app);
            render_choices(app);
            app.map_area.queue_draw();
        }
        Err(e) => {
            app.transcript.borrow_mut().push(ChatItem { role: "sys".into(), text: format!("请求失败：{}", e), action: String::new() });
            if let Ok(mut s) = app.sim.try_borrow_mut() { s.push_log(&format!("请求失败：{}", e)); }
            render_chat(app);
            render_choices(app);
            app.map_area.queue_draw();
        }
    }
}

fn rounded_rect(cr: &CairoContext, x: f64, y: f64, w: f64, h: f64, r: f64) {
    use std::f64::consts::PI;
    cr.new_sub_path();
    cr.arc(x + w - r, y + r, r, -PI / 2.0, 0.0);
    cr.arc(x + w - r, y + h - r, r, 0.0, PI / 2.0);
    cr.arc(x + r, y + h - r, r, PI / 2.0, PI);
    cr.arc(x + r, y + r, r, PI, 3.0 * PI / 2.0);
    cr.close_path();
}

fn set_rgb(cr: &CairoContext, hex: u32) { cr.set_source_rgb(((hex >> 16) & 0xFF) as f64 / 255.0, ((hex >> 8) & 0xFF) as f64 / 255.0, (hex & 0xFF) as f64 / 255.0); }

fn draw_balloon(cr: &CairoContext, cx: f64, cy: f64, id: u8) {
    set_rgb(cr, 0xFFFFFF); cr.arc(cx, cy, 15.0, 0.0, std::f64::consts::PI * 2.0); cr.fill();
    set_rgb(cr, 0x333333); cr.set_line_width(1.8); cr.arc(cx, cy, 15.0, 0.0, std::f64::consts::PI * 2.0); cr.stroke();
    set_rgb(cr, 0xFFFFFF); cr.move_to(cx - 5.0, cy + 13.0); cr.line_to(cx, cy + 22.0); cr.line_to(cx + 2.0, cy + 13.0); cr.close_path(); cr.fill();
    set_rgb(cr, 0x0067C0);
    cr.select_font_face("Noto Sans CJK SC", gtk::cairo::FontSlant::Normal, gtk::cairo::FontWeight::Bold);
    cr.set_font_size(if id == 3 || id == 4 { 17.0 } else if id >= 10 { 12.0 } else { 13.0 });
    let g = balloon_glyph(id);
    let ext = cr.text_extents(g).map(|e| e.width()).unwrap_or(12.0);
    cr.move_to(cx - ext / 2.0, cy + 5.5); let _ = cr.show_text(g);
}

fn draw_person(cr: &CairoContext, cx: f64, base_y: f64, tile: f64, is_player: bool, jump_h: f64, singing: bool) {
    let s = tile / 44.0;
    let w = 20.0 * s; let h = 24.0 * s;
    let top = base_y - h - jump_h;
    // 阴影
    set_rgb(cr, 0x4E7A3A); cr.save(); cr.translate(cx, base_y); cr.scale(1.0, 0.35); cr.arc(0.0, 0.0, w * 0.62, 0.0, std::f64::consts::PI * 2.0); cr.fill(); cr.restore();
    // 身体
    set_rgb(cr, if is_player { 0x2F6FD0 } else { 0xE86A33 });
    rounded_rect(cr, cx - w / 2.0, top, w, h, 6.0 * s); cr.fill();
    // 头
    set_rgb(cr, 0xFFD9B3); cr.arc(cx, top - 2.0 * s, 8.5 * s, 0.0, std::f64::consts::PI * 2.0); cr.fill();
    // 头发 / 帽子
    set_rgb(cr, if is_player { 0x1D3F73 } else { 0x7A3E1D });
    cr.arc(cx, top - 4.5 * s, 8.8 * s, std::f64::consts::PI, 2.0 * std::f64::consts::PI); cr.fill();
    // 眼睛
    set_rgb(cr, 0x222222); cr.arc(cx - 3.0 * s, top - 1.8 * s, 1.3 * s, 0.0, 6.3); cr.fill(); cr.arc(cx + 3.0 * s, top - 1.8 * s, 1.3 * s, 0.0, 6.3); cr.fill();
    // 嘴（唱歌时张开）
    set_rgb(cr, 0x8A3B2A);
    if singing { cr.arc(cx, top + 2.6 * s, 2.2 * s, 0.0, 6.3); cr.fill(); } else { cr.rectangle(cx - 2.0 * s, top + 2.4 * s, 4.0 * s, 1.2 * s); cr.fill(); }
}

fn draw_scene(cr: &CairoContext, w: f64, h: f64, sim: &Sim) {
    let cols = 12.0; let rows = 8.0; let pad = 10.0;
    let tile = ((w - 2.0 * pad) / cols).min((h - 2.0 * pad) / rows).max(10.0);
    let ox = (w - cols * tile) / 2.0; let oy = (h - rows * tile) / 2.0;
    // 背景底
    set_rgb(cr, 0xE9F4E3); rounded_rect(cr, 0.0, 0.0, w, h, 12.0); cr.fill();
    for gy in 0..8 {
        for gx in 0..12 {
            let x = ox + gx as f64 * tile; let y = oy + gy as f64 * tile;
            let pond = (gx == 8 || gx == 9) && (gy == 2 || gy == 3);
            let path = (gx == 2 || gx == 5 || gx == 7) && gy == 5;
            if pond { set_rgb(cr, if (gx + gy) % 2 == 0 { 0x5DB4EC } else { 0x52A9E3 }); }
            else if path { set_rgb(cr, 0xE6D3A8); }
            else { set_rgb(cr, if (gx + gy) % 2 == 0 { 0x8CCB6E } else { 0x84C566 }); }
            cr.rectangle(x, y, tile + 0.5, tile + 0.5); cr.fill();
            if !pond && !path && (gx * 7 + gy * 13) % 11 == 0 {
                set_rgb(cr, 0x6FAF57); cr.rectangle(x + tile * 0.2, y + tile * 0.45, tile * 0.11, tile * 0.05); cr.fill();
            }
        }
    }
    // 事件 7 标记（目标）
    let tx = ox + (sim.target_x as f64 + 0.5) * tile; let ty = oy + (sim.target_y as f64 + 0.5) * tile;
    set_rgb(cr, 0xF5B301); cr.rectangle(tx - 1.5, ty - tile * 0.38, 3.0, tile * 0.62); cr.fill();
    cr.move_to(tx - 1.0, ty - tile * 0.38); cr.line_to(tx + tile * 0.34, ty - tile * 0.27); cr.line_to(tx - 1.0, ty - tile * 0.12); cr.close_path(); cr.fill();
    set_rgb(cr, 0x6B4A00); cr.select_font_face("Noto Sans CJK SC", gtk::cairo::FontSlant::Normal, gtk::cairo::FontWeight::Bold); cr.set_font_size(10.0);
    cr.move_to(tx - 18.0, ty + tile * 0.52); let _ = cr.show_text("事件 7");
    // 玩家
    let px = ox + (sim.player_x as f64 + 0.5) * tile; let py = oy + (sim.player_y as f64 + 0.5) * tile + tile * 0.35;
    draw_person(cr, px, py, tile, true, 0.0, false);
    // NPC
    let nx = ox + (sim.npc_x as f64 + 0.5) * tile; let ny = oy + (sim.npc_y as f64 + 0.5) * tile + tile * 0.35;
    let jump_h = if sim.jump_ttl > 0 { (sim.jump_ttl as f64 / 8.0 * std::f64::consts::PI).sin().abs() * tile * 0.42 } else { 0.0 };
    draw_person(cr, nx, ny, tile, false, jump_h, sim.active_action.contains("唱"));
    if sim.active_action.contains("钓") {
        set_rgb(cr, 0x4B3621); cr.set_line_width(2.0); cr.move_to(nx + tile * 0.22, ny - tile * 0.55); cr.line_to(nx + tile * 0.82, ny - tile * 0.95); cr.stroke();
        set_rgb(cr, 0xCFE8F7); cr.set_line_width(1.0); cr.move_to(nx + tile * 0.82, ny - tile * 0.95); cr.line_to(nx + tile * 0.9, ny + tile * 0.15); cr.stroke();
    }
    // NPC 对话文字气泡（先画，requestBalloon 气泡叠在其上以便看清）
    if !sim.npc_message.is_empty() {
        let chars: Vec<char> = sim.npc_message.chars().collect();
        let lines: Vec<String> = chars.chunks(13).take(3).map(|c| c.iter().collect::<String>()).collect();
        let maxw = lines.iter().map(|l| l.chars().count()).max().unwrap_or(1) as f64 * 13.0 + 18.0;
        let bw = maxw.min(220.0); let bh = lines.len() as f64 * 17.0 + 12.0;
        let bx = (nx - bw / 2.0).clamp(ox + 2.0, ox + cols * tile - bw - 2.0);
        let by = (ny - tile * 1.25 - bh - 12.0).max(oy + 4.0);
        set_rgb(cr, 0xFFFFFF); rounded_rect(cr, bx, by, bw, bh, 8.0); cr.fill_preserve(); set_rgb(cr, 0xD0D0D0); cr.set_line_width(1.0); cr.stroke();
        set_rgb(cr, 0xFFFFFF); cr.move_to((nx - 6.0).max(bx + 6.0), by + bh); cr.line_to((nx + 6.0).min(bx + bw - 6.0), by + bh); cr.line_to(nx.clamp(bx + 8.0, bx + bw - 8.0), by + bh + 9.0); cr.close_path(); cr.fill();
        set_rgb(cr, 0x1B1B1B); cr.select_font_face("Noto Sans CJK SC", gtk::cairo::FontSlant::Normal, gtk::cairo::FontWeight::Normal); cr.set_font_size(12.0);
        for (i, l) in lines.iter().enumerate() { cr.move_to(bx + 9.0, by + 17.0 + i as f64 * 17.0); let _ = cr.show_text(l); }
    }
    if let Some(b) = sim.balloon_for(false) { draw_balloon(cr, nx, ny - tile * 1.34, b); }
    if let Some(b) = sim.balloon_for(true) { draw_balloon(cr, px, py - tile * 1.34, b); }
    if sim.active_action.contains("唱") {
        set_rgb(cr, 0x0067C0); cr.select_font_face("Noto Sans CJK SC", gtk::cairo::FontSlant::Normal, gtk::cairo::FontWeight::Bold); cr.set_font_size(14.0);
        cr.move_to(nx + tile * 0.5, ny - tile * 0.62); let _ = cr.show_text("♪"); cr.move_to(nx + tile * 0.78, ny - tile * 0.86); let _ = cr.show_text("♫");
    }
    // 图例
    set_rgb(cr, 0x5A5A5A); cr.select_font_face("Noto Sans CJK SC", gtk::cairo::FontSlant::Normal, gtk::cairo::FontWeight::Normal); cr.set_font_size(10.0);
    cr.move_to(ox + 2.0, oy + rows * tile - 4.0); let _ = cr.show_text("NPC 橙 · 玩家 蓝 · 事件 7 金旗 · 斜向每拍一格");
}

fn build_main(cfg: Config) -> App {
    let window = Window::new(gtk::WindowType::Toplevel);
    window.set_title("RMMZ NPC AI Movement · Linux 原生版");
    window.set_default_size(1200, 800);
    window.set_size_request(980, 640);
    sc(&window, "app-root");
    let root = vbox(0);

    // 顶部标题栏
    let titlebar = hbox(8); sc(&titlebar, "titlebar"); titlebar.set_margin_start(20); titlebar.set_margin_end(16); titlebar.set_margin_top(9); titlebar.set_margin_bottom(8);
    let tv = vbox(0);
    tv.pack_start(&label("RMMZ NPC AI Movement", "titlebar-title"), false, false, 0);
    tv.pack_start(&label("RPG Maker MZ 插件工作台 · NPC 对话 / 移动 / 气泡 / next_action（纯 Rust + GTK3）", "titlebar-sub"), false, false, 0);
    titlebar.pack_start(&tv, false, false, 0);
    titlebar.pack_start(&spacer(), true, true, 0);
    let api_dot = label("●", "api-dot-off"); api_dot.set_valign(gtk::Align::Center);
    let status_server = label("本地服务未启动", "status-text"); status_server.set_valign(gtk::Align::Center);
    let status_provider = label("", "badge badge-mock"); status_provider.set_valign(gtk::Align::Center);
    titlebar.pack_start(&api_dot, false, false, 0); titlebar.pack_start(&status_server, false, false, 0); titlebar.pack_start(&status_provider, false, false, 0);
    titlebar.pack_start(&label(&format!("v{}", APP_VERSION), "titlebar-ver"), false, false, 0);
    root.pack_start(&titlebar, false, false, 0);

    let content = hbox(14); content.set_margin_start(18); content.set_margin_end(18); content.set_margin_top(12);
    // 左列：场景预览 + 动作实验室 + 日志
    let left = vbox(10); left.set_size_request(590, -1);
    let scene_head = hbox(8);
    scene_head.pack_start(&label("场景预览 · 事件 7", "section-title"), false, false, 0);
    scene_head.pack_start(&spacer(), true, true, 0);
    let step_label = label("NPC 待机", "status-text"); scene_head.pack_end(&step_label, false, false, 0);
    left.pack_start(&scene_head, false, false, 0);

    let map_area = gtk::DrawingArea::new(); map_area.set_size_request(540, 370); map_area.set_hexpand(true); map_area.set_vexpand(false);
    let map_wrap = vbox(0); sc(&map_wrap, "card"); map_wrap.set_margin_top(0); map_wrap.pack_start(&map_area, true, true, 0);
    left.pack_start(&map_wrap, false, false, 0);

    // 手动动作按钮
    let controls = vbox(6);
    let row1 = hbox(6);
    let b_say = btn("▶ saySth 移动（朝事件 7）", "primary");
    let b_jump = btn("⤴ npc.jump(0, 0)", "soft");
    let b_player_jump = btn("⤴ 玩家 jump", "soft");
    let b_toward = btn("➜ 朝玩家移动", "soft");
    row1.pack_start(&b_say, false, false, 0); row1.pack_start(&b_jump, false, false, 0); row1.pack_start(&b_player_jump, false, false, 0); row1.pack_start(&b_toward, false, false, 0);
    controls.pack_start(&row1, false, false, 0);
    controls.pack_start(&label("气泡 requestBalloon(1–10)：", "field-label"), false, false, 0);
    let row2 = hbox(6);
    for id in 1..=10u8 {
        let (_, nm) = BALLOON_NAMES[(id - 1) as usize];
        let b = btn(&format!("{} {}", id, nm), "balloon-btn");
        b.set_tooltip_text(Some(&format!("requestBalloon({})：{}", id, nm)));
        let area = map_area.clone();
        b.connect_clicked(move |_| { /* 占位，稍后绑定到 app */ let _ = &area; });
        row2.pack_start(&b, false, false, 0);
    }
    controls.pack_start(&row2, false, false, 0);
    row2.set_no_show_all(false);
    left.pack_start(&controls, false, false, 0);

    // 日志
    let log_head = hbox(6); log_head.pack_start(&label("动作 / RMMZ API 调用日志", "field-label"), false, false, 0);
    left.pack_start(&log_head, false, false, 0);
    let log_label = Label::new(None); sc(&log_label, "log-view"); log_label.set_xalign(0.0); log_label.set_yalign(0.0); log_label.set_line_wrap(true); log_label.set_line_wrap_mode(gtk::pango::WrapMode::WordChar); log_label.set_selectable(true);
    let log_sw = ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never).vscrollbar_policy(gtk::PolicyType::Automatic).vexpand(true).hexpand(true).build();
    log_sw.add(&log_label); left.pack_start(&log_sw, true, true, 0);
    content.pack_start(&left, false, false, 0);

    // 右列：NPC 对话
    let right = vbox(8); right.set_hexpand(true);
    let chat_head = hbox(8);
    chat_head.pack_start(&label("NPC 对话", "section-title"), false, false, 0);
    chat_head.pack_start(&label("POST /v1/completions · 兼容上游插件", "hint"), false, false, 0);
    chat_head.pack_start(&spacer(), true, true, 0);
    let reset_btn = btn("重置对话", "ghost"); chat_head.pack_end(&reset_btn, false, false, 0);
    right.pack_start(&chat_head, false, false, 0);

    let chat_box = vbox(2); chat_box.set_margin_start(10); chat_box.set_margin_end(10); chat_box.set_margin_top(10); chat_box.set_margin_bottom(10);
    let chat_scroll = ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never).vscrollbar_policy(gtk::PolicyType::Automatic).vexpand(true).hexpand(true).build();
    sc(&chat_scroll, "chat-scroll"); chat_scroll.add(&chat_box); chat_scroll.set_size_request(-1, 360);
    right.pack_start(&chat_scroll, true, true, 0);

    let action_live = Label::new(Some("")); sc(&action_live, "action-live"); action_live.set_xalign(0.0);
    right.pack_start(&action_live, false, false, 0);

    let choices_box = vbox(5);
    right.pack_start(&choices_box, false, false, 0);

    let input_row = hbox(6);
    let input = entry("", "输入你想对 NPC 说的话，回车发送…");
    let greet_btn = btn("你好啊", "soft");
    let send_btn = btn("发送", "primary"); send_btn.set_size_request(88, -1);
    input_row.pack_start(&input, true, true, 0); input_row.pack_start(&greet_btn, false, false, 0); input_row.pack_start(&send_btn, false, false, 0);
    right.pack_start(&input_row, false, false, 0);
    right.pack_start(&wrap_label("提示：上游 test.js 在 saySth 开头让 NPC 朝事件 7 移动（500ms×25 拍）；回复带 next_action 时玩家弹出气泡 3（♪）且不展示选项；否则展示 3 个 choices，选第 3 项「没事了」结束本轮。", "hint"), false, false, 0);
    content.pack_start(&right, true, true, 0);
    root.pack_start(&content, true, true, 0);

    // 底部状态栏
    let footer = hbox(10); sc(&footer, "footer");
    let footer_left = label("", "footer-text"); footer_left.set_hexpand(true);
    let footer_right = label("", "footer-text");
    footer.pack_start(&footer_left, true, true, 0); footer.pack_start(&footer_right, false, false, 0);
    root.pack_start(&footer, false, false, 0);
    window.add(&root);

    let (tx_tx, rx) = mpsc::channel::<Result<NpcReply, String>>();
    let app = App {
        window: window.clone(), cfg: Rc::new(RefCell::new(cfg)), server: Rc::new(RefCell::new(None)),
        sim: Rc::new(RefCell::new(Sim::new())), transcript: Rc::new(RefCell::new(Vec::new())),
        choices: Rc::new(RefCell::new(Vec::new())), pending: Rc::new(Cell::new(false)),
        map_area: map_area.clone(), chat_box, chat_scroll, choices_box: choices_box.clone(), action_live: action_live.clone(), log_label, log_sw: log_sw.clone(),
        last_log_sig: Rc::new(RefCell::new(String::new())), step_label, status_server, api_dot, status_provider,
        footer_left, footer_right, input: input.clone(), send_btn: send_btn.clone(),
        tx_tx, rx: Rc::new(RefCell::new(rx)),
    };

    // 连接各类交互
    { let a = app.clone(); send_btn.connect_clicked(move |_| { let text = a.input.text().to_string(); send_message(&a, &text); }); }
    { let a = app.clone(); input.connect_activate(move |_| { let text = a.input.text().to_string(); send_message(&a, &text); }); }
    { let a = app.clone(); greet_btn.connect_clicked(move |_| { send_message(&a, "你好啊"); }); }
    { let a = app.clone(); reset_btn.connect_clicked(move |_| {
        if let Some(h) = a.server.borrow().as_ref() { h.reset_history(); }
        a.sim.borrow_mut().reset();
        a.transcript.borrow_mut().clear();
        a.choices.borrow_mut().clear();
        render_chat(&a); render_choices(&a); a.map_area.queue_draw();
    }); }
    { let a = app.clone(); b_say.connect_clicked(move |_| { a.sim.borrow_mut().trigger_say_movement(); a.map_area.queue_draw(); }); }
    { let a = app.clone(); b_jump.connect_clicked(move |_| { a.sim.borrow_mut().jump(false); a.map_area.queue_draw(); }); }
    { let a = app.clone(); b_player_jump.connect_clicked(move |_| { a.sim.borrow_mut().jump(true); a.map_area.queue_draw(); }); }
    { let a = app.clone(); b_toward.connect_clicked(move |_| { a.sim.borrow_mut().move_toward_player(); a.map_area.queue_draw(); }); }
    // 气泡按钮重新构建绑定
    {
        let parent = row2.clone();
        clear(&parent);
        for id in 1..=10u8 {
            let (_, nm) = BALLOON_NAMES[(id - 1) as usize];
            let b = btn(&format!("{} {}", id, nm), "balloon-btn");
            b.set_tooltip_text(Some(&format!("requestBalloon({})：{}", id, nm)));
            let a = app.clone();
            b.connect_clicked(move |_| { a.sim.borrow_mut().request_balloon(id, false); a.map_area.queue_draw(); });
            parent.pack_start(&b, false, false, 0);
        }
        parent.show_all();
    }
    {
        let sim = app.sim.clone();
        map_area.connect_draw(move |area, cr| {
            let w = area.allocated_width() as f64; let h = area.allocated_height() as f64;
            let s = sim.borrow();
            draw_scene(cr, w, h, &s);
            glib::Propagation::Proceed
        });
    }
    // 设置与导出按钮加入标题栏
    let export_btn = btn("导出 test.js", "ghost"); let settings_btn = btn("设置", "soft");
    titlebar.pack_end(&settings_btn, false, false, 0);
    titlebar.pack_end(&export_btn, false, false, 0);
    { let a = app.clone(); settings_btn.connect_clicked(move |_| open_settings(&a)); }
    { let a = app.clone(); export_btn.connect_clicked(move |_| open_export_dialog(&a)); }

    // 启动本地服务
    start_or_restart_server(&app, false);
    window.show_all();
    action_live.hide(); choices_box.hide();
    render_chat(&app);

    // 500ms 节拍：与上游 setInterval(..., 500) 一致
    {
        let a = app.clone();
        glib::timeout_add_local(Duration::from_millis(500), move || {
            let results: Vec<Result<NpcReply, String>> = {
                let rx = a.rx.borrow();
                let mut v = Vec::new();
                while let Ok(r) = rx.try_recv() { v.push(r); }
                v
            };
            if !results.is_empty() {
                for r in results { finish_reply(&a, r); }
            }
            {
                let mut s = a.sim.borrow_mut();
                s.tick();
                let sig = s.log.join("\n");
                if *a.last_log_sig.borrow() != sig {
                    *a.last_log_sig.borrow_mut() = sig.clone();
                    let tail: Vec<&str> = s.log.iter().rev().take(6).rev().map(|x| x.as_str()).collect();
                    a.log_label.set_text(&tail.join("\n"));
                    let adj = a.log_sw.vadjustment();
                    glib::idle_add_local_once(move || { adj.set_value((adj.upper() - adj.page_size()).max(0.0)); });
                }
                if s.move_ticks_left > 0 {
                    let done = s.move_ticks_total - s.move_ticks_left + 1;
                    a.step_label.set_text(&format!("移动中 {}/{} 拍", done, s.move_ticks_total));
                } else if s.npc_x == s.target_x && s.npc_y == s.target_y { a.step_label.set_text("NPC 已到达事件 7"); }
                else { a.step_label.set_text("NPC 待机"); }
                if !s.active_action.is_empty() { a.action_live.set_text(&format!("动作进行中：{} · 玩家气泡 3（♪，requestBalloon(3)）", s.active_action)); a.action_live.show(); }
                else { a.action_live.hide(); }
            }
            a.map_area.queue_draw();
            refresh_status(&a);
            glib::ControlFlow::Continue
        });
    }
    app
}

fn start_or_restart_server(app: &App, reset_transcript: bool) {
    let cfg = app.cfg.borrow().clone();
    {
        let old = app.server.borrow_mut().take();
        if let Some(h) = old { h.stop(); }
    }
    std::thread::sleep(Duration::from_millis(90));
    match server::start(cfg.clone(), cfg.port) {
        Ok(h) => {
            h.push_log(&format!("工作台已连接：provider={} model={} port={}", cfg.provider, cfg.model, h.port));
            *app.server.borrow_mut() = Some(h);
            if reset_transcript {
                app.transcript.borrow_mut().clear();
                app.choices.borrow_mut().clear();
                app.sim.borrow_mut().reset();
                app.transcript.borrow_mut().push(ChatItem { role: "sys".into(), text: "设置已保存，本地兼容服务已重启，对话历史与场景已重置".into(), action: String::new() });
            }
        }
        Err(e) => {
            *app.server.borrow_mut() = None;
            app.transcript.borrow_mut().push(ChatItem { role: "sys".into(), text: format!("本地服务启动失败：{}", e), action: String::new() });
            let _ = &e;
        }
    }
    render_chat(app);
    render_choices(app);
    refresh_status(app);
}

fn open_export_dialog(app: &App) {
    let dlg = FileChooserDialog::new(Some("选择导出目录（写入 test.js）"), Some(&app.window), FileChooserAction::SelectFolder);
    dlg.add_button("取消", ResponseType::Cancel); dlg.add_button("导出到此处", ResponseType::Accept);
    let win = app.window.clone();
    let port_now = app.server.borrow().as_ref().map(|h| h.port).unwrap_or(8000);
    dlg.connect_response(move |d, r| {
        if r == ResponseType::Accept {
            if let Some(dir) = d.filename() {
                let path = dir.join("test.js");
                match std::fs::write(&path, include_str!("../assets/rmmz/test.js")) {
                    Ok(()) => {
                        let md = MessageDialog::new(Some(&win), gtk::DialogFlags::MODAL, MessageType::Info, gtk::ButtonsType::Ok,
                            &format!("已导出 RPG Maker MZ 插件：\n{}\n\n在 RMMZ 工程中作为插件加载，即可把 fetch 指向本地兼容服务 http://127.0.0.1:{}/v1/completions。", path.display(), port_now));
                        md.set_title("导出完成"); md.connect_response(|m, _| m.close()); md.show_all();
                    }
                    Err(e) => msg_error(&win, &format!("导出失败：{}", e)),
                }
            }
        }
        d.close();
    });
    dlg.show_all();
}

fn open_settings(app: &App) {
    let cfg = app.cfg.borrow().clone();
    let win = dialog_window(&app.window, "设置 · RMMZ NPC AI Movement", 760, 800);
    sc(&win, "dialog-root");
    let outer = vbox(0);
    let head = vbox(2); head.set_margin_start(24); head.set_margin_end(24); head.set_margin_top(18);
    head.pack_start(&label("设置", "dialog-title"), false, false, 0);
    head.pack_start(&wrap_label("对话提供方、本地兼容服务端口与上游 system_prompt。保存后立即生效；端口变化会重启本地服务并清空对话历史。", "dialog-sub"), false, false, 0);
    outer.pack_start(&head, false, false, 0);
    let body = vbox(10); body.set_margin_start(24); body.set_margin_end(24); body.set_margin_top(14); body.set_margin_bottom(12);
    let sw = ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never).vscrollbar_policy(gtk::PolicyType::Automatic).vexpand(true).hexpand(true).build();
    sw.add(&body); outer.pack_start(&sw, true, true, 0);

    let card_cn = vbox(8); sc(&card_cn, "card");
    card_cn.pack_start(&label("模型提供方", "section-title"), false, false, 0);
    let cb = ComboBoxText::new();
    for (id, name) in [("doubao", "豆包 / 火山方舟 Ark（上游默认）"), ("ollama", "Ollama 本地模型"), ("openai", "OpenAI 兼容接口"), ("mock", "本地演示（Mock，离线）")] {
        cb.append(Some(id), name);
    }
    cb.set_active_id(Some(match cfg.provider.as_str() { "ollama" => "ollama", "openai" => "openai", "mock" => "mock", _ => "doubao" }));
    cb.set_size_request(300, -1); card_cn.pack_start(&cb, false, false, 0);
    let row_rc = hbox(12);
    let c_base = vbox(3); c_base.set_hexpand(true); c_base.pack_start(&label("API Base", "field-label"), false, false, 0);
    let ent_base = entry(&cfg.api_base, "https://ark.cn-beijing.volces.com/api/v3"); c_base.pack_start(&ent_base, false, false, 0);
    let c_model = vbox(3); c_model.set_hexpand(true); c_model.pack_start(&label("模型 / Endpoint ID", "field-label"), false, false, 0);
    let ent_model = entry(&cfg.model, UPSTREAM_ARK_MODEL); c_model.pack_start(&ent_model, false, false, 0);
    row_rc.pack_start(&c_base, true, true, 0); row_rc.pack_start(&c_model, true, true, 0); card_cn.pack_start(&row_rc, false, false, 0);
    let c_key = vbox(3); c_key.pack_start(&label("API Key（火山方舟 ARK_API_KEY / OpenAI Key；Ollama 与 Mock 可留空）", "field-label"), false, false, 0);
    let ent_key = entry(&cfg.api_key, "留空则不发送 Authorization"); ent_key.set_visibility(false); ent_key.set_invisible_char(Some('●')); c_key.pack_start(&ent_key, false, false, 0); card_cn.pack_start(&c_key, false, false, 0);
    card_cn.pack_start(&wrap_label("上游 server/main.py 使用 volcengine Ark SDK：POST /chat/completions，model 为方舟推理接入点 ID（默认 ep-20240526112518-f2m5k，可换成自己的 Endpoint）。Ollama 走 /api/chat（stream=false）。", "hint"), false, false, 0);
    body.pack_start(&card_cn, false, false, 0);

    let card_srv = vbox(8); sc(&card_srv, "card");
    card_srv.pack_start(&label("本地兼容服务", "section-title"), false, false, 0);
    let row_p = hbox(12);
    let c_port = vbox(3); c_port.pack_start(&label("监听端口（仅 127.0.0.1）", "field-label"), false, false, 0);
    let spin_port = spin_range(1024.0, 65535.0, 1.0, cfg.port as f64); spin_port.set_size_request(150, -1); c_port.pack_start(&spin_port, false, false, 0); row_p.pack_start(&c_port, false, false, 0);
    let c_url = vbox(3); c_url.set_hexpand(true); c_url.pack_start(&label("插件请求地址（与上游 js/test.js 一致）", "field-label"), false, false, 0);
    let url_lbl = entry(&format!("http://127.0.0.1:{}/v1/completions", cfg.port), ""); url_lbl.set_editable(false); c_url.pack_start(&url_lbl, false, false, 0); row_p.pack_start(&c_url, true, true, 0);
    card_srv.pack_start(&row_p, false, false, 0);
    { let e = url_lbl.clone(); let sp = spin_port.clone(); sp.connect_value_changed(move |s| { e.set_text(&format!("http://127.0.0.1:{}/v1/completions", s.value().round() as u32)); }); }
    let chk_move = CheckButton::with_label("每次 saySth 开头让 NPC 朝事件 7 移动（500ms × 25 拍）"); chk_move.set_active(cfg.move_on_say); card_srv.pack_start(&chk_move, false, false, 0);
    let chk_balloon = CheckButton::with_label("回复包含 next_action 时：$gamePlayer.requestBalloon(3)（♪），且不显示 choices"); chk_balloon.set_active(cfg.balloon_on_action); card_srv.pack_start(&chk_balloon, false, false, 0);
    card_srv.pack_start(&wrap_label("POST /v1/completions 请求体 {\"content\":\"...\"}；响应为 JSON 字符串（FastAPI 返回 str 的语义），插件 response.json() 后再 JSON.parse 得到 response / choices / next_action。额外提供 GET /health、GET /api/state、POST /api/reset。", "hint"), false, false, 0);
    body.pack_start(&card_srv, false, false, 0);

    let card_prompt = vbox(6); sc(&card_prompt, "card");
    card_prompt.pack_start(&label("System Prompt（沿用上游 server/main.py 原文）", "section-title"), false, false, 0);
    let tv_prompt = textview(&cfg.system_prompt, 600, 150);
    let prompt_sw = ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never).vscrollbar_policy(gtk::PolicyType::Automatic).min_content_height(160).max_content_height(200).build();
    prompt_sw.add(&tv_prompt); card_prompt.pack_start(&prompt_sw, false, false, 0);
    let row_pr = hbox(8);
    let reset_prompt_btn = btn("恢复上游默认提示词", "soft");
    row_pr.pack_start(&reset_prompt_btn, false, false, 0);
    row_pr.pack_start(&wrap_label("修改后保存会按新提示词重建对话历史（上游在启动时向 chat_history 注入一次 system）。", "hint"), true, true, 0);
    card_prompt.pack_start(&row_pr, false, false, 0);
    { let tv2 = tv_prompt.clone(); reset_prompt_btn.connect_clicked(move |_| { if let Some(b) = tv2.buffer() { b.set_text(DEFAULT_SYSTEM_PROMPT); } }); }
    body.pack_start(&card_prompt, false, false, 0);

    // provider 切换时填入默认值（仅当当前值为空或等于其他提供方默认）
    {
        let e_base = ent_base.clone(); let e_model = ent_model.clone();
        cb.connect_changed(move |c| {
            let id = c.active_id().map(|x| x.to_string()).unwrap_or_default();
            let b = e_base.text().trim().to_string(); let m = e_model.text().trim().to_string();
            let known_b = ["", UPSTREAM_ARK_BASE, DEFAULT_OLLAMA_BASE, "https://api.openai.com/v1", "mock"];
            let known_m = ["", UPSTREAM_ARK_MODEL, DEFAULT_OLLAMA_MODEL, "gpt-4o-mini", "mock-npc"];
            if known_b.contains(&b.as_str()) && known_m.contains(&m.as_str()) {
                match id.as_str() {
                    "ollama" => { e_base.set_text(DEFAULT_OLLAMA_BASE); e_model.set_text(DEFAULT_OLLAMA_MODEL); }
                    "openai" => { e_base.set_text("https://api.openai.com/v1"); e_model.set_text("gpt-4o-mini"); }
                    "mock" => { e_base.set_text("本地演示无需地址"); e_model.set_text("mock-npc"); }
                    _ => { e_base.set_text(UPSTREAM_ARK_BASE); e_model.set_text(UPSTREAM_ARK_MODEL); }
                }
            }
        });
    }

    let foot = hbox(10); foot.set_margin_start(24); foot.set_margin_end(24); foot.set_margin_top(6); foot.set_margin_bottom(14);
    let status = label("配置保存在 config.json", "status-text"); status.set_hexpand(true); status.set_ellipsize(gtk::pango::EllipsizeMode::End);
    let export2 = btn("导出插件 test.js", "soft"); let cancel = btn("取消", "ghost"); let save = btn("保存并应用", "primary");
    foot.pack_start(&status, true, true, 0); foot.pack_end(&save, false, false, 0); foot.pack_end(&cancel, false, false, 0); foot.pack_end(&export2, false, false, 0);
    outer.pack_end(&foot, false, false, 0);
    win.add(&outer);

    let wclose = win.clone(); cancel.connect_clicked(move |_| wclose.close());
    { let a = app.clone(); let w = win.clone(); export2.connect_clicked(move |_| { w.hide(); open_export_dialog(&a); }); }
    let a = app.clone(); let w = win.clone();
    save.connect_clicked(move |_| {
        let mut nc = a.cfg.borrow().clone();
        let provider = cb.active_id().map(|x| x.to_string()).unwrap_or_else(|| "doubao".into());
        nc.provider = provider;
        nc.api_base = ent_base.text().trim().to_string();
        nc.model = ent_model.text().trim().to_string();
        nc.api_key = ent_key.text().trim().to_string();
        nc.port = spin_port.value().round().clamp(1024.0, 65535.0) as u16;
        nc.move_on_say = chk_move.is_active();
        nc.balloon_on_action = chk_balloon.is_active();
        let sp = tv_text(&tv_prompt).trim().to_string();
        nc.system_prompt = if sp.is_empty() { DEFAULT_SYSTEM_PROMPT.to_string() } else { sp };
        if nc.provider == "mock" { nc.api_base = "本地演示无需地址".into(); if nc.model.is_empty() { nc.model = "mock-npc".into(); } }
        if let Err(e) = nc.save() { status.set_text(&format!("保存失败：{}", e)); sc(&status, "error-text"); return; }
        let old_port = a.cfg.borrow().port;
        let old_prompt = a.cfg.borrow().system_prompt.clone();
        *a.cfg.borrow_mut() = nc.clone();
        if old_port == nc.port {
            let keep_history = old_prompt == nc.system_prompt;
            if let Some(h) = a.server.borrow().as_ref() { h.update_config(nc.clone()); }
            if !keep_history {
                if let Some(h) = a.server.borrow().as_ref() { h.reset_history(); }
                a.transcript.borrow_mut().clear(); a.choices.borrow_mut().clear();
                a.transcript.borrow_mut().push(ChatItem { role: "sys".into(), text: "system_prompt 已更新，对话历史已按上游「注入一次」语义重建".into(), action: String::new() });
                render_chat(&a); render_choices(&a);
            } else {
                a.transcript.borrow_mut().push(ChatItem { role: "sys".into(), text: "设置已保存并生效（本地服务保持运行）".into(), action: String::new() });
                render_chat(&a); render_choices(&a);
            }
        } else {
            start_or_restart_server(&a, true);
        }
        w.close();
    });
    win.show_all();
}

pub fn run(cfg: Config) -> i32 {
    if gtk::init().is_err() { eprintln!("无法初始化 GTK3 图形界面（请检查 DISPLAY）"); return 1; }
    let provider = gtk::CssProvider::new();
    if let Some(screen) = gtk::gdk::Screen::default() { gtk::StyleContext::add_provider_for_screen(&screen, &provider, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION); }
    if let Err(e) = provider.load_from_data(crate::theme::css().as_bytes()) { eprintln!("[css] {}", e); }
    let app = build_main(cfg);
    app.window.connect_delete_event(|_, _| { gtk::main_quit(); glib::Propagation::Proceed });
    gtk::main();
    0
}

#[allow(dead_code)]
fn _silence(_x: Arc<Mutex<Vec<Message>>>) {}
