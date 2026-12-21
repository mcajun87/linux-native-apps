//! GTK3 原生暗色控制台（对照 public/index.html 逐块复刻，无 WebView / 无本地 HTTP 服务）。

use crate::config::{self, AppState, Patch};
use crate::css;
use crate::detect;
use crate::engine::{self, RunMode, RunOptions, Sink};
use crate::export;
use gtk::gdk;
use gtk::glib;
use gtk::prelude::*;
use gtk::{
    Align, Box as GBox, Button, CheckButton, CssProvider, Entry, Grid, Label, Orientation, Overlay, PolicyType,
    ScrolledWindow, StyleContext, Switch, TextBuffer, TextView, Window, WindowType, WrapMode, STYLE_PROVIDER_PRIORITY_APPLICATION,
};
use std::cell::{Cell, RefCell};
use std::collections::{hash_map::DefaultHasher, HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

#[derive(Default)]
struct RunShared {
    running: AtomicBool,
    only: Mutex<String>,
    output: Mutex<String>,
    last_exit: Mutex<Option<i32>>,
}

#[derive(Clone)]
struct Ctx {
    toast: Label,
    toast_gen: Rc<Cell<u64>>,
    grid: Grid,
    sub_label: Label,
    runpill: Label,
    runall: Button,
    force: CheckButton,
    log_tv: TextView,
    log_buf: TextBuffer,
    runout_tv: TextView,
    runout_buf: TextBuffer,
    runout_wrap: GBox,
    autolog: CheckButton,
    shared: Arc<RunShared>,
    last_sig: Rc<RefCell<String>>,
    open: Rc<RefCell<HashSet<String>>>,
}

fn lb(text: &str, class: &str) -> Label {
    let l = Label::new(Some(text));
    if !class.is_empty() { l.style_context().add_class(class); }
    l
}
fn hbox(spacing: i32) -> GBox { GBox::new(Orientation::Horizontal, spacing) }
fn vbox(spacing: i32) -> GBox { GBox::new(Orientation::Vertical, spacing) }
fn spacer() -> GBox { let b = GBox::new(Orientation::Horizontal, 0); b.set_hexpand(true); b }
fn esc(s: &str) -> String { glib::markup_escape_text(s).to_string() }

fn show_toast(ctx: &Ctx, msg: &str) {
    ctx.toast.set_text(msg);
    ctx.toast.set_visible(true);
    let gen = ctx.toast_gen.get().wrapping_add(1);
    ctx.toast_gen.set(gen);
    let t = ctx.toast.clone();
    let g = ctx.toast_gen.clone();
    glib::timeout_add_local(Duration::from_millis(2600), move || {
        if g.get() == gen { t.set_visible(false); }
        glib::ControlFlow::Break
    });
}

fn save_patch(name: &str, patch: Patch) -> Result<(), String> {
    let mut cfg = config::load_config()?;
    let Some(app) = cfg.apps.iter_mut().find(|a| a.name == name) else {
        return Err(format!("找不到应用: {}", name));
    };
    config::apply_patch(app, &patch);
    config::save_config(&cfg)
}

fn invalidate_and_reload(ctx: &Ctx) {
    *ctx.last_sig.borrow_mut() = String::new();
    let c = ctx.clone();
    glib::timeout_add_local_once(Duration::from_millis(15), move || {
        refresh_state(&c);
        refresh_log(&c);
    });
}

fn refresh_pill(ctx: &Ctx) {
    let running = ctx.shared.running.load(Ordering::SeqCst);
    let only = ctx.shared.only.lock().map(|g| g.clone()).unwrap_or_default();
    let sc = ctx.runpill.style_context();
    if running {
        let txt = if only.is_empty() { "运行中".to_string() } else { format!("运行中 ({})", only) };
        ctx.runpill.set_text(&txt);
        sc.remove_class("on");
        sc.add_class("run");
    } else {
        ctx.runpill.set_text("空闲");
        sc.remove_class("run");
        sc.remove_class("on");
    }
    ctx.runall.set_sensitive(!running);
}

fn refresh_runout(ctx: &Ctx) {
    let out = ctx.shared.output.lock().map(|g| g.clone()).unwrap_or_default();
    let cur = ctx.runout_buf.text(&ctx.runout_buf.start_iter(), &ctx.runout_buf.end_iter(), false).unwrap_or_default().to_string();
    if cur != out {
        ctx.runout_buf.set_text(&out);
        let end = ctx.runout_buf.end_iter();
        ctx.runout_buf.place_cursor(&end);
        if let Some(m) = ctx.runout_buf.get_insert() { ctx.runout_tv.scroll_to_mark(&m, 0.0, false, 0.0, 0.0); }
    }
    if out.is_empty() { ctx.runout_wrap.set_visible(false); }
    else if !ctx.runout_wrap.get_visible() { ctx.runout_wrap.set_visible(true); ctx.runout_wrap.show_all(); }
}

fn refresh_log(ctx: &Ctx) {
    let text = config::read_log_tail(200);
    let cur = ctx.log_buf.text(&ctx.log_buf.start_iter(), &ctx.log_buf.end_iter(), false).unwrap_or_default().to_string();
    if cur != text {
        ctx.log_buf.set_text(&text);
        let end = ctx.log_buf.end_iter();
        ctx.log_buf.place_cursor(&end);
        if let Some(m) = ctx.log_buf.get_insert() { ctx.log_tv.scroll_to_mark(&m, 0.0, false, 0.0, 0.0); }
    }
}

fn start_run(ctx: &Ctx, only: Option<String>, force: bool) {
    if ctx.shared.running.swap(true, Ordering::SeqCst) { return; }
    if let Ok(mut g) = ctx.shared.only.lock() { *g = only.clone().unwrap_or_default(); }
    if let Ok(mut g) = ctx.shared.output.lock() { g.clear(); }
    if let Ok(mut g) = ctx.shared.last_exit.lock() { *g = None; }
    let shared = ctx.shared.clone();
    let skip_net = std::env::var("DAILY_CHECKIN_SKIP_NET").map(|v| v == "1" || v.eq_ignore_ascii_case("true")).unwrap_or(false);
    thread::spawn(move || {
        let out_ref = shared.clone();
        let sink: Sink = Arc::new(move |s: String| {
            if let Ok(mut g) = out_ref.output.lock() { g.push_str(&s); }
        });
        let opts = RunOptions { mode: RunMode::Run, only, force, passive: false, skip_net };
        let code = engine::run(&opts, Some(sink));
        if let Ok(mut g) = shared.last_exit.lock() { *g = Some(code); }
        shared.running.store(false, Ordering::SeqCst);
    });
    refresh_pill(ctx);
    let c = ctx.clone();
    glib::timeout_add_local_once(Duration::from_millis(30), move || { refresh_state(&c); refresh_runout(&c); });
}

fn sig_hash(s: &str) -> u64 {
    let mut h = DefaultHasher::new();
    s.hash(&mut h);
    h.finish()
}

fn refresh_state(ctx: &Ctx) {
    let today = config::today_bj();
    ctx.sub_label.set_markup(&format!("daily_checkin · {}", esc(&today)));
    refresh_pill(ctx);
    let running = ctx.shared.running.load(Ordering::SeqCst);
    let only = ctx.shared.only.lock().map(|g| g.clone()).unwrap_or_default();
    let cfg = match config::load_config() {
        Ok(c) => c,
        Err(e) => {
            // 配置缺失时只提示一次（靠 last_sig 去重）
            let msg = format!("加载失败: {}", e);
            if *ctx.last_sig.borrow() != msg {
                *ctx.last_sig.borrow_mut() = msg.clone();
                show_toast(ctx, &msg);
            }
            return;
        }
    };
    let results = config::last_results();
    let apps: Vec<AppState> = cfg.apps.iter().map(config::app_state).collect();
    let mut pairs: Vec<(String, String)> = apps.iter().filter_map(|a| results.get(&a.name).map(|v| (a.name.clone(), v.clone()))).collect();
    pairs.sort();
    let sig_src = serde_json::to_string(&(today.clone(), apps.clone(), pairs, running, only.clone())).unwrap_or_default();
    let sig = format!("{:x}", sig_hash(&sig_src));
    if sig == *ctx.last_sig.borrow() { return; }
    *ctx.last_sig.borrow_mut() = sig;
    rebuild_cards(ctx, &today, &apps, &results, running);
}

fn result_pill_markup(a: &AppState, last: &str, today: &str) -> (String, &'static str) {
    if a.stamp.as_deref() == Some(today) {
        if last.trim_start().starts_with("OK") || last.contains("ALREADY") {
            ("今天已完成".into(), "ok")
        } else if last.contains("NOTFOUND") {
            ("今天无入口".into(), "warn")
        } else if last.contains("UNVERIFIED") {
            ("今天已点/未验证".into(), "warn")
        } else {
            ("今天已处理".into(), "ok")
        }
    } else if let Some(st) = &a.stamp {
        (format!("上次: {}", st), "")
    } else {
        ("未运行".into(), "")
    }
}

fn badge(text: &str, extra_class: &str) -> Label {
    let l = lb(text, "badge");
    if !extra_class.is_empty() { l.style_context().add_class(extra_class); }
    l.set_valign(Align::Center);
    l
}

fn editor_textview(text: &str) -> (ScrolledWindow, TextBuffer) {
    let tv = TextView::new();
    tv.style_context().add_class("editor");
    tv.set_wrap_mode(WrapMode::WordChar);
    tv.set_left_margin(8);
    tv.set_right_margin(8);
    tv.set_top_margin(6);
    tv.set_bottom_margin(6);
    let buf = tv.buffer().expect("buffer");
    buf.set_text(text);
    let sc = ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>);
    sc.set_policy(PolicyType::Never, PolicyType::Automatic);
    sc.set_shadow_type(gtk::ShadowType::None);
    sc.set_min_content_height(54);
    sc.set_max_content_height(120);
    sc.set_propagate_natural_height(true);
    sc.add(&tv);
    (sc, buf)
}

fn buf_text(buf: &TextBuffer) -> String {
    buf.text(&buf.start_iter(), &buf.end_iter(), false).unwrap_or_default().to_string()
}

fn rebuild_cards(ctx: &Ctx, today: &str, apps: &[AppState], results: &HashMap<String, String>, running: bool) {
    for ch in ctx.grid.children() { ctx.grid.remove(&ch); }
    for (idx, a) in apps.iter().enumerate() {
        let (card, editor) = build_card(ctx, a, results.get(&a.name).map(|s| s.as_str()).unwrap_or(""), today, running);
        let is_open = ctx.open.borrow().contains(&a.name);
        ctx.grid.attach(&card, (idx % 2) as i32, (idx / 2) as i32, 1, 1);
        card.show_all();
        editor.set_visible(is_open);
    }
}

fn build_card(ctx: &Ctx, a: &AppState, last: &str, today: &str, running: bool) -> (GBox, GBox) {
    let card = vbox(0);
    card.style_context().add_class("card");
    if !a.enabled { card.style_context().add_class("off"); }
    card.set_hexpand(true);

    // ---- row: switch + name + result badge ----
    let row = hbox(10);
    let sw = Switch::new();
    sw.set_active(a.enabled);
    sw.set_valign(Align::Center);
    sw.set_tooltip_text(Some("启用/停用"));
    let name_lbl = lb(&a.name, "name");
    let (pill_text, pill_cls) = result_pill_markup(a, last, today);
    let pill = badge(&pill_text, pill_cls);
    row.pack_start(&sw, false, false, 0);
    row.pack_start(&name_lbl, false, false, 0);
    row.pack_start(&spacer(), true, true, 0);
    row.pack_end(&pill, false, false, 0);
    card.pack_start(&row, false, false, 0);

    // ---- meta badges ----
    let meta = hbox(6);
    meta.set_margin_top(4);
    meta.set_margin_bottom(8);
    meta.pack_start(&badge(&format!(":{}", a.port), ""), false, false, 0);
    if !a.refresh_at.is_empty() {
        meta.pack_start(&badge(&format!("{} 后才跑", a.refresh_at), "warn"), false, false, 0);
    }
    if a.bubble { meta.pack_start(&badge("bubble", ""), false, false, 0); }
    if a.webview2 { meta.pack_start(&badge("webview2", ""), false, false, 0); }
    if a.keep_running { meta.pack_start(&badge("领后不关", "warn"), false, false, 0); }
    meta.pack_start(&badge(&format!("{} 次重试", a.retries), ""), false, false, 0);
    card.pack_start(&meta, false, false, 0);

    // ---- last result ----
    let last_txt = if last.is_empty() { "暂无记录" } else { last };
    let last_lbl = Label::new(None);
    last_lbl.set_markup(&format!(
        "<span foreground=\"#8b98a5\" size=\"small\">最近: </span><span foreground=\"#e6edf3\" size=\"small\" weight=\"bold\">{}</span>",
        esc(last_txt)
    ));
    last_lbl.set_xalign(0.0);
    last_lbl.set_line_wrap(true);
    last_lbl.set_line_wrap_mode(gtk::pango::WrapMode::WordChar);
    last_lbl.set_margin_top(6);
    last_lbl.set_margin_bottom(10);
    if !last.is_empty() { last_lbl.set_tooltip_text(Some(last)); }
    card.pack_start(&last_lbl, false, false, 0);

    // ---- action buttons ----
    let acts = hbox(8);
    let run_btn = Button::with_label("▶ 只跑这个");
    run_btn.set_sensitive(!running);
    let edit_btn = Button::with_label("✎ 自定义规则");
    acts.pack_start(&run_btn, false, false, 0);
    acts.pack_start(&edit_btn, false, false, 0);
    card.pack_start(&acts, false, false, 0);

    // ---- editor ----
    let editor = vbox(0);
    editor.style_context().add_class("edit");

    let add_field_label = |parent: &GBox, text: &str| {
        let l = lb(text, "field-label");
        l.set_halign(Align::Start);
        l.set_margin_top(8);
        l.set_margin_bottom(3);
        parent.pack_start(&l, false, false, 0);
    };

    add_field_label(&editor, "actions — 要点击的按钮文字（逗号分隔）");
    let (a_sc, actions_buf) = editor_textview(&a.actions.join(", "));
    editor.pack_start(&a_sc, false, false, 0);
    add_field_label(&editor, "done — 出现即视为完成（逗号分隔）");
    let (d_sc, done_buf) = editor_textview(&a.done.join(", "));
    editor.pack_start(&d_sc, false, false, 0);
    add_field_label(&editor, "openers — 先点开的入口（逗号分隔，可空）");
    let (o_sc, openers_buf) = editor_textview(&a.openers.join(", "));
    editor.pack_start(&o_sc, false, false, 0);

    let nums_row = hbox(12);
    nums_row.set_margin_top(0);
    let ra_col = vbox(0);
    ra_col.set_hexpand(true);
    let ra_lbl = lb("refreshAt — 每日刷新时间（HH:mm，可空）", "field-label");
    ra_lbl.set_halign(Align::Start);
    ra_lbl.set_margin_top(8);
    ra_lbl.set_margin_bottom(3);
    ra_col.pack_start(&ra_lbl, false, false, 0);
    let ra_entry = Entry::new();
    ra_entry.set_width_chars(8);
    ra_entry.set_max_width_chars(12);
    ra_entry.set_placeholder_text(Some("如 10:05"));
    ra_entry.set_text(&a.refresh_at);
    ra_col.pack_start(&ra_entry, false, false, 0);
    nums_row.pack_start(&ra_col, true, true, 0);

    let rt_col = vbox(0);
    rt_col.set_size_request(110, -1);
    let rt_lbl = lb("retries", "field-label");
    rt_lbl.set_halign(Align::Start);
    rt_lbl.set_margin_top(8);
    rt_lbl.set_margin_bottom(3);
    rt_col.pack_start(&rt_lbl, false, false, 0);
    let rt_entry = Entry::new();
    rt_entry.set_width_chars(4);
    rt_entry.set_max_width_chars(6);
    rt_entry.set_text(&format!("{}", a.retries));
    rt_col.pack_start(&rt_entry, false, false, 0);
    nums_row.pack_start(&rt_col, false, false, 0);

    let ws_col = vbox(0);
    ws_col.set_size_request(110, -1);
    let ws_lbl = lb("waitSeconds", "field-label");
    ws_lbl.set_halign(Align::Start);
    ws_lbl.set_margin_top(8);
    ws_lbl.set_margin_bottom(3);
    ws_col.pack_start(&ws_lbl, false, false, 0);
    let ws_entry = Entry::new();
    ws_entry.set_width_chars(4);
    ws_entry.set_max_width_chars(6);
    ws_entry.set_text(&format!("{}", a.wait_seconds));
    ws_col.pack_start(&ws_entry, false, false, 0);
    nums_row.pack_start(&ws_col, false, false, 0);
    editor.pack_start(&nums_row, false, false, 0);

    let checks = hbox(18);
    checks.set_margin_top(8);
    let keep_chk = CheckButton::with_label("领完不关闭");
    keep_chk.set_active(a.keep_running);
    checks.pack_start(&keep_chk, false, false, 0);
    editor.pack_start(&checks, false, false, 0);

    let save_row = hbox(10);
    save_row.set_margin_top(10);
    let save_btn = Button::with_label("保存");
    save_btn.style_context().add_class("primary");
    let saved_lbl = lb("", "oktxt");
    save_row.pack_start(&save_btn, false, false, 0);
    save_row.pack_start(&saved_lbl, false, false, 0);
    editor.pack_start(&save_row, false, false, 0);
    card.pack_start(&editor, false, false, 0);

    // ---- signals ----
    {
        let c = ctx.clone();
        let name = a.name.clone();
        sw.connect_active_notify(move |s| {
            let active = s.is_active();
            let patch = Patch { enabled: Some(active), ..Default::default() };
            match save_patch(&name, patch) {
                Ok(_) => {
                    show_toast(&c, &format!("{} {}", name, if active { "已启用" } else { "已停用" }));
                    invalidate_and_reload(&c);
                }
                Err(e) => {
                    show_toast(&c, &format!("保存失败: {}", e));
                    invalidate_and_reload(&c);
                }
            }
        });
    }
    {
        let c = ctx.clone();
        let name = a.name.clone();
        run_btn.connect_clicked(move |_| {
            if c.shared.running.load(Ordering::SeqCst) { return; }
            show_toast(&c, &format!("已启动: {}", name));
            start_run(&c, Some(name.clone()), false);
        });
    }
    {
        let c = ctx.clone();
        let name = a.name.clone();
        let ed = editor.clone();
        edit_btn.connect_clicked(move |_| {
            let now_vis = ed.get_visible();
            if now_vis {
                ed.set_visible(false);
                c.open.borrow_mut().remove(&name);
            } else {
                c.open.borrow_mut().insert(name.clone());
                ed.set_visible(true);
                ed.show_all();
            }
        });
    }
    {
        let c = ctx.clone();
        let name = a.name.clone();
        let saved = saved_lbl.clone();
        save_btn.connect_clicked(move |_| {
            let actions = buf_text(&actions_buf);
            let done = buf_text(&done_buf);
            let openers = buf_text(&openers_buf);
            let mut retries_v: u32 = rt_entry.text().trim().parse::<u32>().unwrap_or(0);
            let _ = &mut retries_v;
            let mut wait_v: u32 = ws_entry.text().trim().parse::<u32>().unwrap_or(50);
            if wait_v == 0 { wait_v = 50; }
            let patch = Patch {
                actions: Some(actions),
                done: Some(done),
                openers: Some(openers),
                refresh_at: Some(ra_entry.text().trim().to_string()),
                retries: Some(retries_v),
                wait_seconds: Some(wait_v),
                keep_running: Some(keep_chk.is_active()),
                ..Default::default()
            };
            match save_patch(&name, patch) {
                Ok(_) => {
                    saved.set_text("已保存 ✓");
                    show_toast(&c, &format!("{} 规则已保存", name));
                    let saved2 = saved.clone();
                    glib::timeout_add_local_once(Duration::from_millis(2200), move || { saved2.set_text(""); });
                    invalidate_and_reload(&c);
                }
                Err(e) => show_toast(&c, &format!("保存失败: {}", e)),
            }
        });
    }

    (card, editor)
}

pub fn run(_ui_flag: bool) -> Result<(), String> {
    if !gtk::is_initialized_main_thread() {
        gtk::init().map_err(|e| format!("无法初始化 GTK 图形界面: {}", e))?;
    }
    let provider = CssProvider::new();
    provider.load_from_data(css::CSS.as_bytes()).unwrap_or_else(|e| eprintln!("CSS 警告：{}", e.message()));
    if let Some(screen) = gdk::Screen::default() {
        StyleContext::add_provider_for_screen(&screen, &provider, STYLE_PROVIDER_PRIORITY_APPLICATION);
    }

    // 首次启动：没有配置就自动生成示例并探测本机客户端
    let mut startup_toast: Option<String> = None;
    match detect::ensure_config_for_gui() {
        Ok(Some(res)) => {
            if res.missing.is_empty() {
                startup_toast = Some("首次运行：已生成 apps_config.json，检测到的客户端已启用".into());
            } else {
                startup_toast = Some(format!("首次运行：已生成 apps_config.json（未检测到: {}）", res.missing.join("、")));
            }
        }
        Ok(None) => {}
        Err(e) => startup_toast = Some(format!("加载失败: {}", e)),
    }

    let window = Window::new(WindowType::Toplevel);
    window.set_title("每日签到控制台");
    window.set_default_size(1120, 900);
    window.set_size_request(1000, 600);

    let overlay = Overlay::new();
    window.add(&overlay);
    let scrolled = ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>);
    scrolled.set_policy(PolicyType::Never, PolicyType::Automatic);
    scrolled.set_hexpand(true);
    scrolled.set_vexpand(true);
    overlay.add(&scrolled);

    let content = vbox(0);
    content.set_size_request(1060, -1);
    content.set_halign(Align::Center);
    content.set_margin_top(20);
    content.set_margin_bottom(60);
    scrolled.add(&content);

    // ---------- header ----------
    let header = hbox(12);
    header.set_margin_bottom(18);
    let title_col = vbox(2);
    let h1 = lb("每日签到控制台", "h1");
    h1.set_halign(Align::Start);
    let today0 = config::today_bj();
    let sub = lb(&format!("daily_checkin · {}", today0), "sub");
    sub.set_halign(Align::Start);
    title_col.pack_start(&h1, false, false, 0);
    title_col.pack_start(&sub, false, false, 0);
    let runpill = lb("空闲", "pill");
    runpill.set_valign(Align::Center);
    let runall = Button::with_label("▶ 运行全部");
    runall.style_context().add_class("primary");
    runall.set_valign(Align::Center);
    let force = CheckButton::with_label("-Force");
    force.set_valign(Align::Center);
    let export_btn = Button::with_label("⬇ 导出 Skill");
    export_btn.set_valign(Align::Center);
    header.pack_start(&title_col, false, false, 0);
    header.pack_start(&spacer(), true, true, 0);
    header.pack_start(&runpill, false, false, 0);
    header.pack_start(&runall, false, false, 0);
    header.pack_start(&force, false, false, 0);
    header.pack_start(&export_btn, false, false, 0);
    content.pack_start(&header, false, false, 0);

    // ---------- cards grid ----------
    let grid = Grid::new();
    grid.set_column_spacing(14);
    grid.set_row_spacing(14);
    grid.set_column_homogeneous(true);
    grid.set_hexpand(true);
    content.pack_start(&grid, false, false, 0);

    // ---------- log box ----------
    let logbox = vbox(0);
    logbox.style_context().add_class("logbox");
    logbox.set_margin_top(18);
    let loghd = hbox(10);
    loghd.style_context().add_class("loghd");
    let logtitle = Label::new(None);
    logtitle.set_markup("<b>运行日志</b>");
    let autolog = CheckButton::with_label("自动刷新");
    autolog.set_active(true);
    let refresh_btn = Button::with_label("刷新");
    refresh_btn.style_context().add_class("small");
    loghd.pack_start(&logtitle, false, false, 0);
    loghd.pack_start(&autolog, false, false, 0);
    loghd.pack_start(&spacer(), true, true, 0);
    loghd.pack_end(&refresh_btn, false, false, 0);
    logbox.pack_start(&loghd, false, false, 0);

    let runout_wrap = vbox(0);
    runout_wrap.style_context().add_class("runout-wrap");
    let runout_tv = TextView::new();
    runout_tv.style_context().add_class("runout");
    runout_tv.set_editable(false);
    runout_tv.set_cursor_visible(false);
    runout_tv.set_wrap_mode(WrapMode::WordChar);
    runout_tv.set_left_margin(14);
    runout_tv.set_right_margin(14);
    runout_tv.set_top_margin(12);
    runout_tv.set_bottom_margin(12);
    let runout_buf = runout_tv.buffer().expect("runout buffer");
    let runout_sc = ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>);
    runout_sc.set_policy(PolicyType::Never, PolicyType::Automatic);
    runout_sc.set_shadow_type(gtk::ShadowType::None);
    runout_sc.set_min_content_height(120);
    runout_sc.set_max_content_height(220);
    runout_sc.set_propagate_natural_height(true);
    runout_sc.add(&runout_tv);
    runout_wrap.pack_start(&runout_sc, false, false, 0);
    logbox.pack_start(&runout_wrap, false, false, 0);

    let log_tv = TextView::new();
    log_tv.style_context().add_class("log");
    log_tv.set_editable(false);
    log_tv.set_cursor_visible(false);
    log_tv.set_wrap_mode(WrapMode::WordChar);
    log_tv.set_left_margin(14);
    log_tv.set_right_margin(14);
    log_tv.set_top_margin(12);
    log_tv.set_bottom_margin(12);
    let log_buf = log_tv.buffer().expect("log buffer");
    let log_sc = ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>);
    log_sc.set_policy(PolicyType::Never, PolicyType::Automatic);
    log_sc.set_shadow_type(gtk::ShadowType::None);
    log_sc.set_min_content_height(240);
    log_sc.set_max_content_height(340);
    log_sc.set_propagate_natural_height(true);
    log_sc.add(&log_tv);
    logbox.pack_start(&log_sc, false, false, 0);
    content.pack_start(&logbox, false, false, 0);

    // ---------- toast overlay ----------
    let toast = lb("", "toast");
    toast.set_halign(Align::Center);
    toast.set_valign(Align::End);
    toast.set_margin_bottom(22);
    overlay.add_overlay(&toast);
    overlay.set_overlay_pass_through(&toast, true);

    let ctx = Ctx {
        toast: toast.clone(),
        toast_gen: Rc::new(Cell::new(0)),
        grid: grid.clone(),
        sub_label: sub.clone(),
        runpill: runpill.clone(),
        runall: runall.clone(),
        force: force.clone(),
        log_tv: log_tv.clone(),
        log_buf: log_buf.clone(),
        runout_tv: runout_tv.clone(),
        runout_buf: runout_buf.clone(),
        runout_wrap: runout_wrap.clone(),
        autolog: autolog.clone(),
        shared: Arc::new(RunShared::default()),
        last_sig: Rc::new(RefCell::new(String::new())),
        open: Rc::new(RefCell::new(HashSet::new())),
    };

    // ---------- static handlers ----------
    {
        let c = ctx.clone();
        runall.connect_clicked(move |_| {
            if c.shared.running.load(Ordering::SeqCst) { return; }
            let f = c.force.is_active();
            start_run(&c, None, f);
        });
    }
    {
        let c = ctx.clone();
        refresh_btn.connect_clicked(move |_| {
            *c.last_sig.borrow_mut() = String::new();
            refresh_state(&c);
            refresh_log(&c);
            refresh_runout(&c);
        });
    }
    {
        let c = ctx.clone();
        let btn = export_btn.clone();
        export_btn.connect_clicked(move |_| {
            btn.set_sensitive(false);
            btn.set_label("打包中…");
            let c2 = c.clone();
            let btn2 = btn.clone();
            // 打包可能耗时，放到下一轮事件循环，先让按钮文案刷新
            glib::timeout_add_local_once(Duration::from_millis(30), move || {
                match export::export_skill(None) {
                    Ok((path, kb)) => show_toast(&c2, &format!("Skill 已导出 ({} KB): {}", kb, path.display())),
                    Err(e) => show_toast(&c2, &format!("导出失败: {}", e)),
                }
                btn2.set_sensitive(true);
                btn2.set_label("⬇ 导出 Skill");
            });
        });
    }

    window.show_all();
    toast.set_visible(false);
    runout_wrap.set_visible(false);

    refresh_log(&ctx);
    refresh_runout(&ctx);
    refresh_state(&ctx);

    // 周期轮询（对齐原版 3s 节奏，略快以改善手感）
    {
        let c = ctx.clone();
        glib::timeout_add_local(Duration::from_millis(700), move || {
            refresh_state(&c);
            if c.autolog.is_active() { refresh_log(&c); }
            refresh_runout(&c);
            glib::ControlFlow::Continue
        });
    }
    {
        let c = ctx.clone();
        glib::timeout_add_local(Duration::from_millis(250), move || {
            refresh_pill(&c);
            refresh_runout(&c);
            glib::ControlFlow::Continue
        });
    }

    if let Some(msg) = startup_toast {
        let c = ctx.clone();
        let m = msg.clone();
        glib::timeout_add_local_once(Duration::from_millis(250), move || { show_toast(&c, &m); });
    }

    gtk::main();
    Ok(())
}
