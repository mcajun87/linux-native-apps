use crate::app::{App, NewTaskOptions, Page};
use crate::events::{BgEvent, ProbeInfo};
use crate::export;
use crate::model::*;
use crate::views::{self, asset_image, btn, clear_children, lbl, wrap_lbl};
use gtk::prelude::*;
use gtk::{Align, Orientation};
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

static BG_TX: OnceLock<glib::Sender<BgEvent>> = OnceLock::new();
static UI_READY: AtomicBool = AtomicBool::new(false);

thread_local! {
    static APP: RefCell<Option<App>> = RefCell::new(None);
    static MAIN_WINDOW: RefCell<Option<gtk::ApplicationWindow>> = RefCell::new(None);
    static NAV_BOX: RefCell<Option<gtk::Box>> = RefCell::new(None);
    static CONTENT_BOX: RefCell<Option<gtk::Box>> = RefCell::new(None);
    static TOAST_LABEL: RefCell<Option<gtk::Label>> = RefCell::new(None);
    static SPEED_LABEL: RefCell<Option<gtk::Label>> = RefCell::new(None);
    static ACTIVE_LABEL: RefCell<Option<gtk::Label>> = RefCell::new(None);
    static THEME_BTN: RefCell<Option<gtk::Button>> = RefCell::new(None);
    static SEARCH_ENTRY: RefCell<Option<gtk::Entry>> = RefCell::new(None);
    static GTK_APP: RefCell<Option<gtk::Application>> = RefCell::new(None);
}

pub fn bg_sender() -> glib::Sender<BgEvent> {
    if let Some(tx) = BG_TX.get() { return tx.clone(); }
    let (tx, _rx): (glib::Sender<BgEvent>, glib::Receiver<BgEvent>) = glib::MainContext::channel(glib::Priority::default());
    std::mem::forget(_rx);
    let _ = BG_TX.set(tx.clone());
    tx
}

pub fn with_app<F: FnOnce(&mut App)>(f: F) {
    APP.with(|cell| { if let Some(app) = cell.borrow_mut().as_mut() { f(app); } });
}
pub fn with_app_ret<T: Default, F: FnOnce(&mut App) -> T>(f: F) -> T {
    let mut out = T::default();
    with_app(|a| { out = f(a); });
    out
}
pub fn main_window() -> Option<gtk::ApplicationWindow> { MAIN_WINDOW.with(|c| c.borrow().clone()) }

pub fn open_pt_window() { GTK_APP.with(|c| { if let Some(app) = c.borrow().as_ref() { crate::pt::ui::open_window(app); } }); }

pub fn refresh_all() {
    if !UI_READY.load(Ordering::SeqCst) { return; }
    update_header_live();
    with_app(|app| {
        let nav = views::build_nav(app);
        if let Some(nb) = NAV_BOX.with(|c| c.borrow().clone()) { clear_children(&nb); nb.pack_start(&nav, true, true, 0); nav.show_all(); }
        let content = views::build_content(app);
        if let Some(cb) = CONTENT_BOX.with(|c| c.borrow().clone()) { clear_children(&cb); cb.pack_start(&content, true, true, 0); content.show_all(); }
        if let Some(tl) = TOAST_LABEL.with(|c| c.borrow().clone()) {
            if let Some((msg, kind, at)) = &app.toast {
                if at.elapsed() < Duration::from_secs(3) {
                    tl.set_text(msg);
                    tl.style_context().remove_class("toast-success"); tl.style_context().remove_class("toast-error");
                    if *kind == 1 { tl.style_context().add_class("toast-success"); } else if *kind == 2 { tl.style_context().add_class("toast-error"); }
                    tl.show();
                } else { tl.hide(); }
            } else { tl.hide(); }
        }
    });
}

fn update_header_live() {
    let speed = with_app_ret(|a| a.total_speed());
    let active = with_app_ret(|a| a.active_count());
    let queued = with_app_ret(|a| a.state.tasks.iter().filter(|t| t.state == TaskState::Queued).count());
    let dark = with_app_ret(|a| a.theme.dark);
    SPEED_LABEL.with(|c| if let Some(l) = c.borrow().as_ref() { l.set_text(&format!("↓ {}", fmt_speed(speed))); });
    ACTIVE_LABEL.with(|c| if let Some(l) = c.borrow().as_ref() { l.set_text(&format!("{} 活动 · {} 排队", active, queued)); });
    THEME_BTN.with(|c| if let Some(b) = c.borrow().as_ref() { b.set_label(if dark { "☀" } else { "☾" }); b.set_tooltip_text(Some(if dark { "切换到浅色模式" } else { "切换到深色模式" })); });
}

pub fn run_app() {
    let (tx, rx): (glib::Sender<BgEvent>, glib::Receiver<BgEvent>) = glib::MainContext::channel(glib::Priority::default());
    let _ = BG_TX.set(tx);
    let gtk_app = gtk::Application::builder().application_id("io.github.mcajun87.fluxdown").build();
    let rx_cell = RefCell::new(Some(rx));
    gtk_app.connect_activate(move |application| {
        if UI_READY.load(Ordering::SeqCst) {
            if let Some(w) = main_window() { w.present(); }
            return;
        }
        let mut app = App::new();
        app.apply_theme_now();
        APP.with(|c| *c.borrow_mut() = Some(app));
        let rx = rx_cell.borrow_mut().take().expect("rx");
        build_ui(application, rx);
    });
    let status = gtk_app.run();
    std::process::exit(status.value() as i32);
}

fn build_ui(application: &gtk::Application, rx: glib::Receiver<BgEvent>) {
    GTK_APP.with(|c| *c.borrow_mut() = Some(application.clone()));
    let window = gtk::ApplicationWindow::builder()
        .application(application)
        .title("FluxDown · 下载，全面加速")
        .default_width(1380).default_height(880)
        .width_request(1120).height_request(720)
        .build();
    window.style_context().add_class("app-window");
    MAIN_WINDOW.with(|c| *c.borrow_mut() = Some(window.clone()));

    let overlay = gtk::Overlay::new();
    let main_box = gtk::Box::new(Orientation::Vertical, 0);
    let header = build_header();
    main_box.pack_start(&header, false, false, 0);
    let body = gtk::Box::new(Orientation::Horizontal, 0);
    let nav_box = gtk::Box::new(Orientation::Vertical, 0);
    let nav_scroll = gtk::ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>);
    nav_scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    nav_scroll.set_propagate_natural_width(true);
    nav_scroll.add(&nav_box);
    NAV_BOX.with(|c| *c.borrow_mut() = Some(nav_box));
    body.pack_start(&nav_scroll, false, false, 0);

    let content_scroll = gtk::ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>);
    content_scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    content_scroll.set_hexpand(true); content_scroll.set_vexpand(true);
    let content_box = gtk::Box::new(Orientation::Vertical, 0);
    content_box.set_hexpand(true);
    CONTENT_BOX.with(|c| *c.borrow_mut() = Some(content_box.clone()));
    content_scroll.add(&content_box);
    body.pack_start(&content_scroll, true, true, 0);
    main_box.pack_start(&body, true, true, 0);
    overlay.add(&main_box);

    let toast = lbl("", &["toast"]);
    toast.set_halign(Align::Center); toast.set_valign(Align::End);
    toast.set_margin_bottom(26); toast.set_no_show_all(true);
    TOAST_LABEL.with(|c| *c.borrow_mut() = Some(toast.clone()));
    overlay.add_overlay(&toast);
    overlay.set_overlay_pass_through(&toast, true);

    window.add(&overlay);
    UI_READY.store(true, Ordering::SeqCst);
    refresh_all();
    window.show_all();
    toast.hide();

    window.connect_delete_event(|_, _| { with_app(|a| a.persist_now()); glib::Propagation::Proceed });

    rx.attach(None, move |event| {
        let force = matches!(event, BgEvent::TaskFinished { .. } | BgEvent::RssFetched { .. } | BgEvent::WebhookTest { .. } | BgEvent::Toast { .. } | BgEvent::GrabDone { .. });
        with_app(|a| a.handle_bg(event));
        if force { refresh_all(); }
        glib::ControlFlow::Continue
    });

    let last_download_refresh = Rc::new(Cell::new(Instant::now()));
    let ldr = last_download_refresh.clone();
    glib::timeout_add_local(Duration::from_millis(300), move || {
        let mut need = false;
        with_app(|a| {
            a.tick();
            if let Some((_, _, at)) = &a.toast {
                if at.elapsed() > Duration::from_secs(3) { a.toast = None; need = true; }
            }
            if a.page == Page::Downloads && a.state.tasks.iter().any(|t| t.state == TaskState::Downloading) && ldr.get().elapsed() >= Duration::from_millis(600) {
                ldr.set(Instant::now()); need = true;
            }
        });
        if need { refresh_all(); }
        glib::ControlFlow::Continue
    });
    let last_clip = Rc::new(Cell::new(Instant::now()));
    let lc = last_clip.clone();
    glib::timeout_add_local(Duration::from_millis(500), move || {
        if lc.get().elapsed() < Duration::from_millis(1200) { return glib::ControlFlow::Continue; }
        lc.set(Instant::now());
        let watch = with_app_ret(|a| a.state.settings.clipboard_watch);
        if !watch { return glib::ControlFlow::Continue; }
        if let Some(display) = gtk::gdk::Display::default() {
            let cb = gtk::Clipboard::for_display(&display, &gtk::gdk::SELECTION_CLIPBOARD);
            if let Some(text) = cb.wait_for_text() {
                let t = text.to_string();
                let changed = with_app_ret(|a| { let before = a.clipboard_last.clone(); a.handle_clipboard_text(&t); a.clipboard_last != before });
                if changed { refresh_all(); }
            }
        }
        glib::ControlFlow::Continue
    });
}

fn build_header() -> gtk::Box {
    let header = gtk::Box::new(Orientation::Horizontal, 10);
    header.style_context().add_class("header");
    header.set_spacing(8);
    let logo = asset_image("logo/fluxdown_logo.png", 34);
    logo.set_margin_start(2);
    header.pack_start(&logo, false, false, 0);
    let tv = gtk::Box::new(Orientation::Vertical, 0);
    tv.set_valign(Align::Center);
    tv.pack_start(&lbl("FluxDown", &["brand-title"]), false, false, 0);
    tv.pack_start(&lbl("下载，全面加速。", &["brand-sub"]), false, false, 0);
    header.pack_start(&tv, false, false, 0);
    let sep = gtk::Separator::new(Orientation::Vertical); sep.set_margin_start(8); sep.set_margin_end(6); sep.set_margin_top(14); sep.set_margin_bottom(14);
    header.pack_start(&sep, false, false, 0);

    let add_btn = btn("＋ 新建下载", &["primary-btn"]);
    add_btn.set_tooltip_text(Some("新建下载任务（Ctrl+N）"));
    add_btn.connect_clicked(|_| open_new_download_dialog());
    header.pack_start(&add_btn, false, false, 0);
    let pause_btn = btn("暂停全部", &["ghost-btn", "small-btn"]);
    pause_btn.connect_clicked(|_| { with_app(|a| { a.pause_all(); a.toast("已暂停全部活动任务", 1); }); refresh_all(); });
    header.pack_start(&pause_btn, false, false, 0);
    let resume_btn = btn("恢复全部", &["ghost-btn", "small-btn"]);
    resume_btn.connect_clicked(|_| { with_app(|a| { a.resume_all(); a.toast("已恢复全部暂停任务", 1); }); refresh_all(); });
    header.pack_start(&resume_btn, false, false, 0);
    let clear_btn = btn("清除已完成", &["ghost-btn", "small-btn"]);
    clear_btn.connect_clicked(|_| { with_app(|a| a.clear_finished()); refresh_all(); });
    header.pack_start(&clear_btn, false, false, 0);
    let export_btn = btn("导出 TXT", &["ghost-btn", "small-btn"]);
    export_btn.set_tooltip_text(Some("将当前列表导出为制表符分隔文本（名称 / 链接 / 大小）"));
    export_btn.connect_clicked(|_| export_tasks_dialog());
    header.pack_start(&export_btn, false, false, 0);

    let search = gtk::Entry::new();
    search.set_placeholder_text(Some("搜索任务名称、链接、分类…"));
    search.set_width_chars(22);
    search.set_margin_start(10);
    search.connect_changed(|entry| {
        let text = entry.text().to_string();
        let changed = with_app_ret(|a| { if a.search != text { a.search = text.clone(); true } else { false } });
        if changed { refresh_all(); }
    });
    SEARCH_ENTRY.with(|c| *c.borrow_mut() = Some(search.clone()));
    header.pack_start(&search, false, false, 0);

    let sp = gtk::Box::new(Orientation::Horizontal, 0); sp.set_hexpand(true); header.pack_start(&sp, true, true, 0);

    let live = gtk::Box::new(Orientation::Vertical, 0);
    live.set_valign(Align::Center);
    let speed = lbl("↓ 0 B/s", &["bold", "accent-text", "header-speed"]);
    speed.set_halign(Align::End);
    let active = lbl("0 活动 · 0 排队", &["tiny", "muted"]);
    active.set_halign(Align::End);
    live.pack_start(&speed, false, false, 0);
    live.pack_start(&active, false, false, 0);
    SPEED_LABEL.with(|c| *c.borrow_mut() = Some(speed));
    ACTIVE_LABEL.with(|c| *c.borrow_mut() = Some(active));
    header.pack_start(&live, false, false, 0);

    let theme_btn = btn("☾", &["ghost-btn", "icon-btn"]);
    theme_btn.set_tooltip_text(Some("切换浅色/深色主题"));
    theme_btn.set_margin_start(4);
    theme_btn.connect_clicked(|_| {
        with_app(|a| { a.toggle_quick_theme(); let d = a.theme.dark; a.toast(if d { "已切换为深色模式" } else { "已切换为浅色模式" }, 1); });
        refresh_all();
    });
    THEME_BTN.with(|c| *c.borrow_mut() = Some(theme_btn.clone()));
    header.pack_end(&theme_btn, false, false, 0);
    header
}

// ═════════════════════════ 对话框通用 ═════════════════════════
fn new_dialog(title: &str, width: i32, height: i32) -> gtk::Dialog {
    let dlg = gtk::Dialog::new();
    dlg.set_title(title);
    if let Some(w) = main_window() { dlg.set_transient_for(Some(&w)); }
    dlg.set_modal(true);
    dlg.set_default_size(width, height);
    dlg.set_destroy_with_parent(true);
    dlg
}
fn add_form_row(grid: &gtk::Grid, row: i32, label: &str, widget: &impl IsA<gtk::Widget>) {
    let l = lbl(label, &["form-label"]);
    l.set_halign(Align::Start); l.set_valign(Align::Center);
    grid.attach(&l, 0, row, 1, 1);
    widget.set_hexpand(true);
    grid.attach(widget, 1, row, 1, 1);
}

fn choose_save_file(title: &str, default_name: &str) -> Option<PathBuf> {
    let dlg = gtk::FileChooserDialog::with_buttons(Some(title), main_window().as_ref(), gtk::FileChooserAction::Save, &[("取消", gtk::ResponseType::Cancel), ("保存", gtk::ResponseType::Accept)]);
    dlg.set_current_name(default_name);
    dlg.set_do_overwrite_confirmation(true);
    let resp = dlg.run();
    let path = if resp == gtk::ResponseType::Accept { dlg.filename() } else { None };
    dlg.close();
    path
}
fn choose_folder() -> Option<PathBuf> {
    let dlg = gtk::FileChooserDialog::with_buttons(Some("选择文件夹"), main_window().as_ref(), gtk::FileChooserAction::SelectFolder, &[("取消", gtk::ResponseType::Cancel), ("选择", gtk::ResponseType::Accept)]);
    let resp = dlg.run();
    let path = if resp == gtk::ResponseType::Accept { dlg.filename() } else { None };
    dlg.close();
    path
}
pub fn choose_folder_into(entry: &gtk::Entry) {
    if let Some(p) = choose_folder() { entry.set_text(&p.to_string_lossy()); }
}

pub fn confirm_text(title: &str, message: &str, confirm_label: &str) -> bool {
    let dlg = gtk::Dialog::with_buttons(Some(title), main_window().as_ref(), gtk::DialogFlags::MODAL | gtk::DialogFlags::DESTROY_WITH_PARENT, &[("取消", gtk::ResponseType::Cancel), (confirm_label, gtk::ResponseType::Accept)]);
    dlg.set_default_size(440, -1);
    if let Some(btnw) = dlg.widget_for_response(gtk::ResponseType::Accept) { btnw.style_context().add_class("danger-btn"); }
    let content = dlg.content_area();
    let msg = wrap_lbl(message, &["small"], 52);
    msg.set_margin_start(18); msg.set_margin_end(18); msg.set_margin_top(18); msg.set_margin_bottom(12);
    content.pack_start(&msg, true, true, 0);
    msg.show();
    let resp = dlg.run();
    dlg.close();
    resp == gtk::ResponseType::Accept
}

pub fn confirm_delete_task(id: &str, _from_selected: bool) {
    let (name, path) = with_app_ret(|a| a.state.task(id).map(|t| (t.name.clone(), if t.file_path.is_empty() { format!("{}/{}", t.save_dir, t.name) } else { t.file_path.clone() })).unwrap_or_default());
    let msg = format!("确定删除任务「{}」吗？\n\n将同时删除已下载的文件（若存在）：\n{}\n\n此操作不可恢复。", name, path);
    if confirm_text("删除任务", &msg, "删除任务和文件") {
        with_app(|a| { a.delete_task(id, true); a.toast("任务已删除", 1); });
        refresh_all();
    }
}
pub fn confirm_delete_selected() {
    let (ids, n) = with_app_ret(|a| { let ids: Vec<String> = a.selected.iter().cloned().collect(); let n = ids.len(); (ids, n) });
    if ids.is_empty() { return; }
    if confirm_text("删除所选任务", &format!("确定删除选中的 {} 个任务吗？\n将同时删除它们的已下载文件（若存在），此操作不可恢复。", n), "删除所选任务") {
        with_app(|a| { for id in &ids { a.delete_task(id, true); } a.selected.clear(); a.toast(&format!("已删除 {} 个任务", n), 1); });
        refresh_all();
    }
}

pub fn export_tasks_dialog() {
    let text = with_app_ret(|a| a.export_text(false));
    if text.lines().count() <= 1 { with_app(|a| a.toast("没有可导出的任务", 2)); refresh_all(); return; }
    if let Some(path) = choose_save_file("导出任务信息为 TXT（制表符分隔）", "fluxdown-tasks.txt") {
        match std::fs::write(&path, text) {
            Ok(_) => { let n = with_app_ret(|a| { let v = a.visible_tasks(); if v.is_empty() { 0 } else { let sel = v.iter().filter(|t| a.selected.contains(&t.id)).count(); if sel > 0 { sel } else { v.len() } } }); with_app(|a| a.toast(&format!("已导出 {} 条任务到 {}", n, path.display()), 1)); }
            Err(e) => with_app(|a| a.toast(&format!("导出失败：{}", e), 2)),
        }
        refresh_all();
    }
}

// ═════════════════════════ 新建下载 ═════════════════════════
pub fn open_new_download_dialog() {
    let dlg = new_dialog("新建下载", 780, 820);
    let (defaults, queue_list, ua_default) = with_app_ret(|a| {
        let s = a.state.settings.clone();
        let qs: Vec<(String, String)> = a.state.queues.iter().map(|q| (q.id.clone(), format!("{}（并发 {}{}）", q.name, q.max_concurrent, if q.enabled { "" } else { " · 已停止" }))).collect();
        (s.clone(), qs, s.default_user_agent.clone())
    });
    let root = gtk::Box::new(Orientation::Vertical, 10);
    root.style_context().add_class("dialog-root");
    root.pack_start(&lbl("新建下载", &["dialog-title"]), false, false, 0);
    root.pack_start(&wrap_lbl("每行一个链接：HTTP / HTTPS / FTP / HLS(.m3u8) / DASH(.mpd) 自动识别，支持 m3u8dl:// 协议、out=文件名、checksum=sha256:... 续行以及 Ctrl+V 粘贴 aria2c/curl 命令；视频网页请在「下载引擎」选择 yt-dlp。", &["dialog-sub"], 74), false, false, 0);

    let tv = gtk::TextView::new();
    tv.set_wrap_mode(gtk::WrapMode::WordChar);
    tv.set_left_margin(10); tv.set_right_margin(10); tv.set_top_margin(8); tv.set_bottom_margin(8);
    tv.style_context().add_class("code-box");
    let sw = gtk::ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>);
    sw.set_min_content_height(112); sw.set_max_content_height(150); sw.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    sw.add(&tv);
    if let Some(display) = gtk::gdk::Display::default() {
        let cb = gtk::Clipboard::for_display(&display, &gtk::gdk::SELECTION_CLIPBOARD);
        if let Some(t) = cb.wait_for_text() {
            let s0 = t.trim().to_string();
            let low = s0.to_lowercase();
            if low.starts_with("http://") || low.starts_with("https://") || low.starts_with("ftp://") || low.starts_with("m3u8dl:") { if let Some(buf) = tv.buffer() { buf.set_text(&s0); } }
        }
    }
    root.pack_start(&sw, false, false, 0);
    let hint = lbl("提示：可粘贴链接列表、aria2c 命令行（含 out=/checksum= 续行）或磁力/eD2K 链接（P2P 未内置，会记为失败）。", &["hint"]);
    hint.set_line_wrap(true); hint.set_max_width_chars(70);
    root.pack_start(&hint, false, false, 0);

    let grid = gtk::Grid::new(); grid.set_row_spacing(8); grid.set_column_spacing(10);
    let dir_entry = gtk::Entry::new(); dir_entry.set_text(&defaults.default_save_dir);
    let dir_box = gtk::Box::new(Orientation::Horizontal, 6);
    dir_box.pack_start(&dir_entry, true, true, 0);
    let pick = btn("选择…", &["small-btn", "ghost-btn"]); let de = dir_entry.clone();
    pick.connect_clicked(move |_| choose_folder_into(&de));
    dir_box.pack_start(&pick, false, false, 0);
    add_form_row(&grid, 0, "保存位置", &dir_box);

    let name_entry = gtk::Entry::new();
    name_entry.set_placeholder_text(Some("留空则使用链接末段或响应头文件名（仅单链接生效）"));
    add_form_row(&grid, 1, "文件名（可选）", &name_entry);

    let engine_combo = gtk::ComboBoxText::new();
    engine_combo.append(Some("auto"), "自动识别（按链接类型 / 默认引擎）");
    for e in EngineId::ALL { engine_combo.append(Some(e.id()), e.label()); }
    engine_combo.append(Some("ytdlp"), "yt-dlp 视频（强制外部 yt-dlp 执行层）");
    engine_combo.set_active_id(Some(defaults.default_engine.id()));
    add_form_row(&grid, 2, "下载引擎", &engine_combo);

    let queue_combo = gtk::ComboBoxText::new();
    for (id, label) in &queue_list { queue_combo.append(Some(id), label); }
    queue_combo.set_active_id(Some("main"));
    add_form_row(&grid, 3, "队列", &queue_combo);

    let cat_combo = gtk::ComboBoxText::new();
    for c in ["未分类", "影视", "音乐", "图片", "文档", "压缩包", "软件", "其他"] { cat_combo.append(Some(c), c); }
    cat_combo.set_active_id(Some("未分类"));
    add_form_row(&grid, 4, "分类", &cat_combo);

    let conns_spin = gtk::SpinButton::with_range(1.0, 32.0, 1.0); conns_spin.set_value(defaults.default_connections.clamp(1, 32) as f64);
    add_form_row(&grid, 5, "连接 / 分段数", &conns_spin);
    let limit_spin = gtk::SpinButton::with_range(0.0, 1048576.0, 64.0); limit_spin.set_value((defaults.default_speed_limit_bps as f64 / 1024.0).round());
    add_form_row(&grid, 6, "单任务限速 KiB/s（0=不限）", &limit_spin);

    let ua_entry = gtk::Entry::new(); ua_entry.set_text(&ua_default);
    add_form_row(&grid, 7, "User-Agent", &ua_entry);
    let chk_entry = gtk::Entry::new(); chk_entry.set_placeholder_text(Some("可选：sha256:... / sha1:... / md5:... 或 64 位十六进制"));
    add_form_row(&grid, 8, "校验值（可选）", &chk_entry);
    root.pack_start(&grid, false, false, 0);

    let opt_row = gtk::Box::new(Orientation::Horizontal, 14);
    let paused_check = gtk::CheckButton::with_label("添加后暂停"); paused_check.set_active(false);
    if !defaults.auto_start { paused_check.set_active(true); }
    opt_row.pack_start(&paused_check, false, false, 0);
    let sub_check = gtk::CheckButton::with_label("按名称使用子文件夹"); sub_check.set_active(defaults.use_named_subfolder);
    opt_row.pack_start(&sub_check, false, false, 0);
    let probe_btn = btn("探测链接", &["small-btn", "ghost-btn"]);
    opt_row.pack_end(&probe_btn, false, false, 0);
    root.pack_start(&opt_row, false, false, 0);

    let status_lbl = wrap_lbl("探测：粘贴链接后可点击「探测链接」获取文件名、大小与是否支持分段。", &["hint"], 72);
    root.pack_start(&status_lbl, false, false, 0);
    let err_lbl = wrap_lbl("", &["error-text"], 72);
    root.pack_start(&err_lbl, false, false, 0);

    let content = dlg.content_area();
    content.pack_start(&root, true, true, 0);
    root.show_all();
    let _ = dlg.add_button("取消", gtk::ResponseType::Cancel);
    let exp_btn = dlg.add_button("导出任务信息(.txt)", gtk::ResponseType::Other(100));
    exp_btn.style_context().add_class("ghost-btn");
    let start_btn = dlg.add_button("开始下载", gtk::ResponseType::Ok);
    start_btn.style_context().add_class("primary-btn");

    let alive = Rc::new(Cell::new(true));
    let alive_destroy = alive.clone();
    dlg.connect_destroy(move |_| alive_destroy.set(false));

    let buffer_clone = tv.buffer().expect("text buffer");
    let probe_status = status_lbl.clone();
    let name_probe = name_entry.clone(); let chk_probe = chk_entry.clone(); let alive_probe = alive.clone();
    probe_btn.connect_clicked(move |_| {
        let b = buffer_clone.clone();
        let text = b.text(&b.start_iter(), &b.end_iter(), false).map(|s| s.to_string()).unwrap_or_default();
        let entries = export::parse_entries(&text);
        let Some(first) = entries.first() else { probe_status.set_text("探测：请先在文本框中输入至少一个链接。"); return; };
        let url = first.url.clone();
        probe_status.set_text(&format!("探测：正在连接 {} …", url.chars().take(64).collect::<String>()));
        let tx = bg_sender();
        let settings = with_app_ret(|a| a.state.settings.clone());
        std::thread::spawn(move || {
            let result = crate::engine::probe_url(&url, &settings, &settings.default_user_agent);
            let _ = tx.send(BgEvent::ProbeDone { result });
        });
        let label = probe_status.clone();
        let alive_poll = alive_probe.clone();
        let name_e = name_probe.clone();
        let chk_e = chk_probe.clone();
        glib::timeout_add_local(Duration::from_millis(180), move || {
            if !alive_poll.get() { return glib::ControlFlow::Break; }
            let res: Option<Result<ProbeInfo, String>> = with_app_ret(|a| a.probe_result.take());
            if let Some(r) = res {
                match r {
                    Ok(p) => {
                        let size_txt = p.size.map(fmt_bytes).unwrap_or_else(|| "未知".into());
                        let ct = if p.content_type.is_empty() { "未知类型".into() } else { p.content_type.clone() };
                        let is_hls = ct.to_lowercase().contains("mpegurl") || p.name.to_lowercase().ends_with(".m3u8");
                        label.set_text(&format!("探测成功：{} · {} · {} · {} · {}", if p.name.is_empty() { "未命名" } else { &p.name }, size_txt, ct, if p.supports_range && !is_hls { "支持分段续传" } else if is_hls { "HLS 播放列表" } else { "单流下载" }, if p.final_url.is_empty() { "" } else { &p.final_url }.chars().take(40).collect::<String>().as_str()));
                        if name_e.text().trim().is_empty() && !p.name.is_empty() { name_e.set_text(&p.name); }
                        if chk_e.text().trim().is_empty() && !p.supports_range && !is_hls && p.size.is_some() { /* noop */ }
                    }
                    Err(e) => { label.set_text(&format!("探测失败：{}", e)); }
                }
                return glib::ControlFlow::Break;
            }
            glib::ControlFlow::Continue
        });
    });

    let buffer_resp = tv.buffer().expect("text buffer");
    let engine_resp = engine_combo.clone();
    let dir_resp = dir_entry.clone(); let name_resp = name_entry.clone(); let queue_resp = queue_combo.clone(); let cat_resp = cat_combo.clone();
    let conns_resp = conns_spin.clone(); let limit_resp = limit_spin.clone(); let ua_resp = ua_entry.clone(); let chk_resp = chk_entry.clone();
    let paused_resp = paused_check.clone(); let sub_resp = sub_check.clone(); let err_resp = err_lbl.clone();
    dlg.connect_response(move |dlg, resp| {
        if resp == gtk::ResponseType::Cancel || resp == gtk::ResponseType::DeleteEvent || resp == gtk::ResponseType::Close {
            alive.set(false);
            dlg.close();
            return;
        }
        if resp == gtk::ResponseType::Other(100) {
            let text = buffer_resp.text(&buffer_resp.start_iter(), &buffer_resp.end_iter(), false).map(|s| s.to_string()).unwrap_or_default();
            let entries = export::parse_entries(&text);
            if entries.is_empty() { err_resp.set_text("没有可导出的链接，请先输入链接。"); return; }
            let name_ov = name_resp.text().trim().to_string();
            let rows: Vec<export::LinkEntry> = entries.iter().map(|e| { let mut e2 = e.clone(); if entries.len() == 1 && e2.name.is_empty() && !name_ov.is_empty() { e2.name = name_ov.clone(); } e2 }).collect();
            let text_out = export::batch_link_info_text(&rows, false);
            if let Some(p) = choose_save_file("导出任务信息为 TXT", "fluxdown-new-tasks.txt") {
                match std::fs::write(&p, text_out) { Ok(_) => { err_resp.set_text(""); with_app(|a| a.toast(&format!("已导出 {} 条链接到 {}", rows.len(), p.display()), 1)); refresh_all(); } Err(e) => err_resp.set_text(&format!("导出失败：{}", e)) }
            }
            return;
        }
        if resp == gtk::ResponseType::Ok {
            let text = buffer_resp.text(&buffer_resp.start_iter(), &buffer_resp.end_iter(), false).map(|s| s.to_string()).unwrap_or_default();
            let entries = export::parse_entries(&text);
            if entries.is_empty() { err_resp.set_text("请输入至少一个有效的 http(s)://、ftp://、.m3u8 或磁力/eD2K 链接。"); return; }
            let dir = dir_resp.text().trim().to_string();
            if dir.is_empty() { err_resp.set_text("请填写或选择保存位置。"); return; }
            let eng_id = engine_resp.active_id().unwrap_or_else(|| "auto".into()).to_string();
            let (engine, force_ytdlp) = if eng_id == "auto" { (EngineId::Fluxdown, false) }
                else if eng_id == "ytdlp" { (EngineId::Ghost, true) }
                else { (EngineId::parse(&eng_id), false) };
            let opts = NewTaskOptions {
                save_dir: dir, queue_id: queue_resp.active_id().unwrap_or_else(|| "main".into()).to_string(),
                category: cat_resp.active_id().unwrap_or_else(|| "未分类".into()).to_string(),
                connections: conns_resp.value().clamp(1.0, 32.0) as u32,
                speed_limit_bps: parse_bps_from_kib(limit_resp.value()),
                user_agent: ua_resp.text().trim().to_string(), checksum: chk_resp.text().trim().to_string(),
                start_paused: paused_resp.is_active(), use_subfolder: sub_resp.is_active(),
                single_name: name_resp.text().trim().to_string(), engine, force_ytdlp,
            };
            let n_entries = entries.len();
            let (added, errs) = with_app_ret(|a| a.add_link_tasks(entries, &opts));
            let msg = if errs.is_empty() { format!("已添加 {} 个下载任务", added) } else { format!("已添加 {} 个任务，{} 个失败：{}", added, errs.len(), errs.first().cloned().unwrap_or_default()) };
            with_app(|a| a.toast(&msg, if errs.is_empty() { 1 } else { 2 }));
            let _ = n_entries;
            alive.set(false);
            dlg.close();
            refresh_all();
        }
    });
    dlg.show();
}

// ═════════════════════════ 重命名 ═════════════════════════
pub fn open_rename_dialog(id: &str) {
    let cur = with_app_ret(|a| a.state.task(id).map(|t| t.name.clone()).unwrap_or_default());
    let dlg = new_dialog("重命名任务", 520, -1);
    let root = gtk::Box::new(Orientation::Vertical, 10); root.style_context().add_class("dialog-root");
    root.pack_start(&lbl("重命名任务", &["dialog-title"]), false, false, 0);
    root.pack_start(&wrap_lbl("修改任务显示名称；若文件已存在于磁盘，会同步重命名文件。", &["dialog-sub"], 50), false, false, 0);
    let entry = gtk::Entry::new(); entry.set_text(&cur); entry.set_activates_default(true);
    root.pack_start(&entry, false, false, 0);
    let err = wrap_lbl("", &["error-text"], 50); root.pack_start(&err, false, false, 0);
    dlg.content_area().pack_start(&root, true, true, 0); root.show_all();
    dlg.add_button("取消", gtk::ResponseType::Cancel);
    let ok = dlg.add_button("保存", gtk::ResponseType::Ok); ok.style_context().add_class("primary-btn");
    dlg.set_default_response(gtk::ResponseType::Ok);
    let id2 = id.to_string(); let e2 = entry.clone(); let err2 = err.clone();
    dlg.connect_response(move |dlg, resp| {
        if resp == gtk::ResponseType::Ok {
            let name = e2.text().trim().to_string();
            if name.is_empty() { err2.set_text("名称不能为空"); return; }
            let r: Option<Result<(), String>> = with_app_ret(|a| Some(a.rename_task(&id2, &name)));
            match r { Some(Ok(_)) => { with_app(|a| a.toast("任务已重命名", 1)); dlg.close(); refresh_all(); } Some(Err(e)) => err2.set_text(&e), None => {} }
        } else { dlg.close(); }
    });
    dlg.show();
}

// ═════════════════════════ 队列对话框 ═════════════════════════
pub fn open_queue_dialog(existing: Option<QueueConfig>) {
    let editing = existing.clone();
    let dlg = new_dialog(if existing.is_some() { "编辑队列" } else { "新建队列" }, 560, -1);
    let root = gtk::Box::new(Orientation::Vertical, 10); root.style_context().add_class("dialog-root");
    root.pack_start(&lbl(if existing.is_some() { "编辑队列" } else { "新建队列" }, &["dialog-title"]), false, false, 0);
    root.pack_start(&wrap_lbl("命名队列用于分组调度下载任务：可限制并发数与队列总速度，并可设置每日启用时段（留空表示全天启用）。", &["dialog-sub"], 56), false, false, 0);
    let grid = gtk::Grid::new(); grid.set_row_spacing(8); grid.set_column_spacing(10);
    let name_entry = gtk::Entry::new(); name_entry.set_text(existing.as_ref().map(|q| q.name.as_str()).unwrap_or("")); name_entry.set_placeholder_text(Some("例如：夜间下载、番剧队列"));
    add_form_row(&grid, 0, "队列名称", &name_entry);
    let max_spin = gtk::SpinButton::with_range(1.0, 16.0, 1.0); max_spin.set_value(existing.as_ref().map(|q| q.max_concurrent.max(1)).unwrap_or(2) as f64);
    add_form_row(&grid, 1, "最大并发", &max_spin);
    let lim_spin = gtk::SpinButton::with_range(0.0, 1048576.0, 64.0); lim_spin.set_value(existing.as_ref().map(|q| (q.speed_limit_bps as f64 / 1024.0).round()).unwrap_or(0.0));
    add_form_row(&grid, 2, "队列限速 KiB/s（0=不限）", &lim_spin);
    let start_entry = gtk::Entry::new(); start_entry.set_placeholder_text(Some("HH:MM，例如 23:00")); start_entry.set_text(existing.as_ref().map(|q| q.schedule_start.as_str()).unwrap_or(""));
    add_form_row(&grid, 3, "每日开始时间", &start_entry);
    let end_entry = gtk::Entry::new(); end_entry.set_placeholder_text(Some("HH:MM，例如 07:00")); end_entry.set_text(existing.as_ref().map(|q| q.schedule_end.as_str()).unwrap_or(""));
    add_form_row(&grid, 4, "每日结束时间", &end_entry);
    let en_row = gtk::Box::new(Orientation::Horizontal, 8);
    let en_switch = gtk::Switch::new(); en_switch.set_active(existing.as_ref().map(|q| q.enabled).unwrap_or(true)); en_switch.set_valign(Align::Center);
    en_row.pack_start(&en_switch, false, false, 0); en_row.pack_start(&lbl("创建后立即启用（若配置了时段，仅在时段内调度）", &["hint"]), false, false, 0);
    add_form_row(&grid, 5, "启用队列", &en_row);
    root.pack_start(&grid, false, false, 0);
    let err = wrap_lbl("", &["error-text"], 54); root.pack_start(&err, false, false, 0);
    dlg.content_area().pack_start(&root, true, true, 0); root.show_all();
    dlg.add_button("取消", gtk::ResponseType::Cancel);
    let ok = dlg.add_button(if editing.is_some() { "保存" } else { "创建队列" }, gtk::ResponseType::Ok); ok.style_context().add_class("primary-btn");
    dlg.set_default_response(gtk::ResponseType::Ok);
    dlg.connect_response(move |dlg, resp| {
        if resp != gtk::ResponseType::Ok { dlg.close(); return; }
        let name = name_entry.text().trim().to_string();
        if name.is_empty() { err.set_text("队列名称不能为空"); return; }
        let ss = start_entry.text().trim().to_string(); let se = end_entry.text().trim().to_string();
        if ss.is_empty() != se.is_empty() { err.set_text("请同时填写每日开始与结束时间，或同时留空"); return; }
        if !ss.is_empty() && parse_hhmm(&ss).is_none() { err.set_text("开始时间格式应为 HH:MM（24 小时制）"); return; }
        if !se.is_empty() && parse_hhmm(&se).is_none() { err.set_text("结束时间格式应为 HH:MM（24 小时制）"); return; }
        if !ss.is_empty() && ss == se { err.set_text("开始与结束时间不能相同"); return; }
        let maxc = max_spin.value() as u32; let lim = parse_bps_from_kib(lim_spin.value()); let enabled = en_switch.is_active();
        with_app(|a| {
            if let Some(q) = &editing {
                if let Some(qm) = a.state.queues.iter_mut().find(|x| x.id == q.id) {
                    qm.name = name.clone(); qm.max_concurrent = maxc; qm.speed_limit_bps = lim; qm.enabled = enabled; qm.schedule_start = ss.clone(); qm.schedule_end = se.clone();
                }
                a.toast("队列已更新", 1);
            } else {
                let mut id = new_id("queue"); while a.state.queues.iter().any(|q| q.id == id) { id = new_id("queue"); }
                a.state.queues.push(QueueConfig { id, name: name.clone(), max_concurrent: maxc, speed_limit_bps: lim, enabled, schedule_start: ss.clone(), schedule_end: se.clone(), created_at: now_str() });
                a.toast(&format!("队列「{}」已创建", name), 1);
            }
            a.persist_now();
        });
        dlg.close();
        refresh_all();
    });
    dlg.show();
}

// ═════════════════════════ RSS 对话框 ═════════════════════════
pub fn open_rss_dialog(existing: Option<RssFeed>) {
    let editing = existing.clone();
    let dlg = new_dialog(if existing.is_some() { "编辑 RSS 订阅" } else { "添加 RSS 订阅" }, 620, -1);
    let root = gtk::Box::new(Orientation::Vertical, 10); root.style_context().add_class("dialog-root");
    root.pack_start(&lbl(if existing.is_some() { "编辑 RSS 订阅" } else { "添加 RSS 订阅" }, &["dialog-title"]), false, false, 0);
    root.pack_start(&wrap_lbl("支持 RSS 2.0 与 Atom。首次抓取只收录历史条目不自动下载；之后抓取到的新条目，若开启自动下载并通过关键词过滤，会自动加入主队列。", &["dialog-sub"], 62), false, false, 0);
    let grid = gtk::Grid::new(); grid.set_row_spacing(8); grid.set_column_spacing(10);
    let name_entry = gtk::Entry::new(); name_entry.set_text(existing.as_ref().map(|f| f.name.as_str()).unwrap_or("")); name_entry.set_placeholder_text(Some("可选，留空则使用域名"));
    add_form_row(&grid, 0, "订阅名称", &name_entry);
    let url_entry = gtk::Entry::new(); url_entry.set_text(existing.as_ref().map(|f| f.url.as_str()).unwrap_or("")); url_entry.set_placeholder_text(Some("https://example.com/feed.xml"));
    add_form_row(&grid, 1, "RSS / Atom 地址 *", &url_entry);
    let inc_entry = gtk::Entry::new(); inc_entry.set_text(existing.as_ref().map(|f| f.include_keywords.as_str()).unwrap_or("")); inc_entry.set_placeholder_text(Some("逗号分隔，例如：4K, HEVC, 简体（留空=全部）"));
    add_form_row(&grid, 2, "包含关键词", &inc_entry);
    let exc_entry = gtk::Entry::new(); exc_entry.set_text(existing.as_ref().map(|f| f.exclude_keywords.as_str()).unwrap_or("")); exc_entry.set_placeholder_text(Some("逗号分隔，例如：预告, 花絮"));
    add_form_row(&grid, 3, "排除关键词", &exc_entry);
    let auto_row = gtk::Box::new(Orientation::Horizontal, 8);
    let auto_sw = gtk::Switch::new(); auto_sw.set_active(existing.as_ref().map(|f| f.auto_download).unwrap_or(true)); auto_sw.set_valign(Align::Center);
    auto_row.pack_start(&auto_sw, false, false, 0); auto_row.pack_start(&lbl("新条目匹配关键词时自动加入主队列（分类 RSS）", &["hint"]), false, false, 0);
    add_form_row(&grid, 4, "自动下载", &auto_row);
    root.pack_start(&grid, false, false, 0);
    let err = wrap_lbl("", &["error-text"], 60); root.pack_start(&err, false, false, 0);
    dlg.content_area().pack_start(&root, true, true, 0); root.show_all();
    dlg.add_button("取消", gtk::ResponseType::Cancel);
    let ok = dlg.add_button(if editing.is_some() { "保存" } else { "添加并抓取" }, gtk::ResponseType::Ok); ok.style_context().add_class("primary-btn");
    dlg.set_default_response(gtk::ResponseType::Ok);
    dlg.connect_response(move |dlg, resp| {
        if resp != gtk::ResponseType::Ok { dlg.close(); return; }
        let url = url_entry.text().trim().to_string();
        if !(url.starts_with("http://") || url.starts_with("https://")) { err.set_text("请输入以 http:// 或 https:// 开头的订阅地址"); return; }
        let mut name = name_entry.text().trim().to_string();
        if name.is_empty() { name = url.split("://").nth(1).unwrap_or(&url).split('/').next().unwrap_or("RSS 订阅").to_string(); }
        let inc = inc_entry.text().trim().to_string(); let exc = exc_entry.text().trim().to_string(); let auto = auto_sw.is_active();
        let mut fetch_id: Option<String> = None;
        with_app(|a| {
            if let Some(f) = &editing {
                if let Some(fm) = a.state.rss_feeds.iter_mut().find(|x| x.id == f.id) { fm.name = name.clone(); fm.url = url.clone(); fm.include_keywords = inc.clone(); fm.exclude_keywords = exc.clone(); fm.auto_download = auto; }
                fetch_id = Some(f.id.clone());
                a.toast("RSS 订阅已更新，正在抓取…", 1);
            } else {
                let mut id = new_id("feed"); while a.state.rss_feeds.iter().any(|f| f.id == id) { id = new_id("feed"); }
                a.state.rss_feeds.push(RssFeed { id: id.clone(), name: name.clone(), url: url.clone(), include_keywords: inc.clone(), exclude_keywords: exc.clone(), auto_download: auto, last_fetch_at: String::new(), last_error: String::new(), items: vec![], history: vec![] });
                fetch_id = Some(id);
                a.toast(&format!("已添加 RSS 订阅「{}」，正在首次抓取…", name), 1);
            }
            a.persist_now();
        });
        dlg.close();
        if let Some(id) = fetch_id { with_app(|a| a.fetch_feed_async(&id)); }
        refresh_all();
    });
    dlg.show();
}

// ═════════════════════════ Webhook 对话框 ═════════════════════════
pub fn open_webhook_dialog(existing: Option<WebhookConfig>) {
    let editing = existing.clone();
    let dlg = new_dialog(if existing.is_some() { "编辑 Webhook" } else { "添加 Webhook" }, 620, -1);
    let root = gtk::Box::new(Orientation::Vertical, 10); root.style_context().add_class("dialog-root");
    root.pack_start(&lbl(if existing.is_some() { "编辑 Webhook" } else { "添加 Webhook" }, &["dialog-title"]), false, false, 0);
    root.pack_start(&wrap_lbl("任务开始 / 完成 / 失败时向 URL 发送 HTTP POST（Content-Type: application/json），请求头包含 X-FluxDown-Event 与 X-FluxDown-Signature。", &["dialog-sub"], 62), false, false, 0);
    let grid = gtk::Grid::new(); grid.set_row_spacing(8); grid.set_column_spacing(10);
    let name_entry = gtk::Entry::new(); name_entry.set_text(existing.as_ref().map(|h| h.name.as_str()).unwrap_or("")); name_entry.set_placeholder_text(Some("例如：通知机器人"));
    add_form_row(&grid, 0, "名称", &name_entry);
    let url_entry = gtk::Entry::new(); url_entry.set_text(existing.as_ref().map(|h| h.url.as_str()).unwrap_or("")); url_entry.set_placeholder_text(Some("https://example.com/hook"));
    add_form_row(&grid, 1, "POST 地址 *", &url_entry);
    let secret_entry = gtk::Entry::new(); secret_entry.set_text(existing.as_ref().map(|h| h.secret.as_str()).unwrap_or("")); secret_entry.set_placeholder_text(Some("可选：用于 HMAC-SHA256 签名")); secret_entry.set_visibility(false);
    add_form_row(&grid, 2, "签名密钥", &secret_entry);
    let ev_box = gtk::Box::new(Orientation::Horizontal, 12);
    let evs = existing.as_ref().map(|h| h.events.clone()).unwrap_or_default();
    let all_default = evs.is_empty();
    let cb_start = gtk::CheckButton::with_label("任务开始 task.started"); cb_start.set_active(all_default || evs.iter().any(|e| e == "task.started"));
    let cb_done = gtk::CheckButton::with_label("任务完成 task.completed"); cb_done.set_active(all_default || evs.iter().any(|e| e == "task.completed"));
    let cb_fail = gtk::CheckButton::with_label("任务失败 task.failed"); cb_fail.set_active(all_default || evs.iter().any(|e| e == "task.failed"));
    ev_box.pack_start(&cb_start, false, false, 0); ev_box.pack_start(&cb_done, false, false, 0); ev_box.pack_start(&cb_fail, false, false, 0);
    add_form_row(&grid, 3, "订阅事件", &ev_box);
    let en_row = gtk::Box::new(Orientation::Horizontal, 8);
    let en_sw = gtk::Switch::new(); en_sw.set_active(existing.as_ref().map(|h| h.enabled).unwrap_or(true)); en_sw.set_valign(Align::Center);
    en_row.pack_start(&en_sw, false, false, 0); en_row.pack_start(&lbl("启用此 Webhook", &["hint"]), false, false, 0);
    add_form_row(&grid, 4, "启用", &en_row);
    root.pack_start(&grid, false, false, 0);
    root.pack_start(&wrap_lbl("提示：全部取消勾选等同于订阅全部事件；签名值为小写十六进制 HMAC-SHA256(secret, 原始请求体字节)。", &["hint"], 62), false, false, 0);
    let err = wrap_lbl("", &["error-text"], 60); root.pack_start(&err, false, false, 0);
    dlg.content_area().pack_start(&root, true, true, 0); root.show_all();
    dlg.add_button("取消", gtk::ResponseType::Cancel);
    let ok = dlg.add_button(if editing.is_some() { "保存" } else { "添加" }, gtk::ResponseType::Ok); ok.style_context().add_class("primary-btn");
    dlg.set_default_response(gtk::ResponseType::Ok);
    dlg.connect_response(move |dlg, resp| {
        if resp != gtk::ResponseType::Ok { dlg.close(); return; }
        let url = url_entry.text().trim().to_string();
        if !(url.starts_with("http://") || url.starts_with("https://")) { err.set_text("请输入以 http:// 或 https:// 开头的 POST 地址"); return; }
        let mut name = name_entry.text().trim().to_string();
        if name.is_empty() { name = url.split("://").nth(1).unwrap_or(&url).split('/').next().unwrap_or("Webhook").to_string(); }
        let mut events: Vec<String> = Vec::new();
        if cb_start.is_active() { events.push("task.started".into()); }
        if cb_done.is_active() { events.push("task.completed".into()); }
        if cb_fail.is_active() { events.push("task.failed".into()); }
        let secret = secret_entry.text().to_string(); let enabled = en_sw.is_active();
        with_app(|a| {
            if let Some(h) = &editing {
                if let Some(hm) = a.state.webhooks.iter_mut().find(|x| x.id == h.id) { hm.name = name.clone(); hm.url = url.clone(); hm.events = events.clone(); hm.secret = secret.clone(); hm.enabled = enabled; }
                a.toast("Webhook 已更新", 1);
            } else {
                let mut id = new_id("hook"); while a.state.webhooks.iter().any(|w| w.id == id) { id = new_id("hook"); }
                a.state.webhooks.push(WebhookConfig { id, name: name.clone(), url: url.clone(), events: events.clone(), enabled, secret: secret.clone() });
                a.toast(&format!("Webhook「{}」已添加", name), 1);
            }
            a.persist_now();
        });
        dlg.close();
        refresh_all();
    });
    dlg.show();
}

// ═════════════════════════ 站点抓取工具 ═════════════════════════
pub fn start_grab_tool(url: String, depth: i32, accept: String, save_dir: String) {
    let url = url.trim().to_string();
    if url.is_empty() { with_app(|a| a.toast("请填写站点抓取起始链接", 2)); refresh_all(); return; }
    if with_app_ret(|a| a.grab_running) { with_app(|a| a.toast("站点抓取正在进行中，请等待完成", 0)); refresh_all(); return; }
    let settings = with_app_ret(|a| a.state.settings.clone());
    with_app(|a| { a.grab_running = true; a.grab_log = String::new(); });
    refresh_all();
    let tx = bg_sender();
    std::thread::spawn(move || {
        let opts = crate::sitegrab::GrabOptions { url, depth, accept, save_dir, max_files: 200 };
        let log_tx = tx.clone();
        let result = crate::sitegrab::run_grab(&opts, &settings, move |line| { let _ = log_tx.send(BgEvent::GrabLog { line }); });
        match result {
            Ok(s) => { let _ = tx.send(BgEvent::GrabDone { summary: format!("站点抓取完成：页面 {} · 文件 {} · 跳过 {} · 失败 {} · 共 {} 字节", s.pages, s.files, s.skipped, s.failed, s.bytes), error: None }); }
            Err(e) => { let _ = tx.send(BgEvent::GrabDone { summary: "站点抓取失败".into(), error: Some(e) }); }
        }
    });
}
