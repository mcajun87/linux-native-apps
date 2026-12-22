//! GTK3 原生桌面界面：完全由 GTK 原生控件绘制（无 WebView / Electron / 网页壳）。
use crate::bili::{self, BiliClient, BiliLogin, QrPoll};
use crate::cloud139::{Cloud139, Login139};
use crate::engine::{self, AppCtx, UiMsg};
use crate::model::*;
use crate::qrcode::QrCode;
use gtk::prelude::*;
use gtk::{Adjustment, ApplicationWindow, Box as GBox, Button, ComboBoxText, Entry, Grid, Label, Orientation, ProgressBar, ScrolledWindow, TextView, Window};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use serde_json::Value;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Page { Dashboard, Logs, Videos, Sources, Queue, Settings }

#[derive(Clone)]
struct VideoFilter { platform: String, q: String, sort: String, status: String, source: String, page: usize, page_size: usize }
impl Default for VideoFilter { fn default() -> Self { Self { platform: "all".into(), q: String::new(), sort: "added_desc".into(), status: "all".into(), source: "all".into(), page: 1, page_size: 12 } } }
#[derive(Clone)]
struct LogFilter { level: String }
impl Default for LogFilter { fn default() -> Self { Self { level: String::new() } } }

struct App {
    ctx: Arc<AppCtx>,
    window: ApplicationWindow,
    sidebar: GBox,
    nav_box: GBox,
    footer: Label,
    content: GBox,
    scroll: ScrolledWindow,
    page: RefCell<Page>,
    detail_video: RefCell<Option<u64>>,
    vf: RefCell<VideoFilter>,
    lf: RefCell<LogFilter>,
    sel_videos: RefCell<HashSet<u64>>,
    sel_label: RefCell<Option<Label>>,
    css_provider: gtk::CssProvider,
    settings_group: RefCell<String>,
    settings_search: RefCell<String>,
    toast_wrap: GBox,
    toast_label: Label,
    toast_gen: Cell<u64>,
    running_shown: Cell<bool>,
    cover_inflight: Arc<Mutex<HashSet<u64>>>,
}

fn sc(w: &impl IsA<gtk::Widget>, class: &str) -> gtk::StyleContext { let c = w.style_context(); for cl in class.split_whitespace() { c.add_class(cl); } c }
fn label(text: &str, class: &str) -> Label { let l = Label::new(Some(text)); l.set_xalign(0.0); if !class.is_empty() { sc(&l, class); } l }
fn wrap_label(text: &str, class: &str) -> Label { let l = label(text, class); l.set_line_wrap(true); l.set_line_wrap_mode(gtk::pango::WrapMode::WordChar); l }
fn btn(text: &str, class: &str) -> Button { let b = Button::with_label(text); if !class.is_empty() { sc(&b, class); } b }
fn badge(text: &str, class: &str) -> Label { let l = Label::new(Some(text)); sc(&l, "badge"); if !class.is_empty() { sc(&l, class); } l }
/// 上游 schema 使用 Material Symbols 图标名；GTK 原生版映射为简洁的等宽符号，避免界面出现英文图标名。
fn nice_ico(ico: &str) -> String {
    let mapped = match ico {
        "edit" | "edit_note" | "edit_document" => "✎",
        "download" | "download_for_offline" | "file_download" => "↓",
        "message" | "chat" | "comment" | "subtitles" => "弹",
        "key" | "vpn_key" | "password" | "lock" => "钥",
        "play" | "play_circle" | "play_circle_outline" | "movie" | "video_library" => "▶",
        "globe" | "language" | "public" | "network_check" => "◎",
        "music" | "music_note" | "library_music" => "♪",
        "shield" | "security" | "verified_user" => "◈",
        "package" | "inventory_2" | "archive" => "▣",
        "palette" | "color_lens" | "style" => "◐",
        "bell" | "notifications" | "campaign" => "◉",
        "sparkle" | "auto_awesome" | "smart_toy" | "robot" => "✦",
        "database" | "storage" | "dns" | "table_rows" => "▤",
        "cloud" | "cloud_upload" | "cloud_sync" => "☁",
        "settings" | "tune" | "build" => "⚙",
        "folder" | "folder_open" | "create_new_folder" => "▱",
        "image" | "photo" | "high_quality" | "hd" => "▤",
        "send" | "forward_to_inbox" => "➤",
        "speed" | "bolt" | "flash_on" => "⚡",
        "label" | "sell" | "local_offer" => "▸",
        "link" | "link_2" => "∞",
        "smart_display" | "live_tv" | "slideshow" => "▶",
        "translate" | "text_fields" | "title" => "字",
        "check_circle" | "task_alt" => "✓",
        "warning" | "report" | "error" => "!",
        "info" | "help" => "i",
        "list" | "format_list_bulleted" => "☰",
        "schedule" | "history" | "update" => "◷",
        "delete" | "delete_outline" => "✕",
        "visibility" | "visibility_off" => "◉",
        "collection" | "collections_bookmark" | "video_collection" => "▦",
        _ => "",
    };
    if mapped.is_empty() { if ico.is_empty() { "•".to_string() } else { ico.to_string() } } else { mapped.to_string() }
}
fn vbox(sp: i32) -> GBox { GBox::new(Orientation::Vertical, sp) }
fn hbox(sp: i32) -> GBox { GBox::new(Orientation::Horizontal, sp) }
fn clear(c: &GBox) { for ch in c.children() { c.remove(&ch); } }
fn spacer() -> GBox { let b = vbox(0); b.set_hexpand(true); b }
fn entry(text: &str, ph: &str) -> Entry { let e = Entry::new(); e.set_text(text); e.set_placeholder_text(Some(ph)); e.set_hexpand(true); e }
fn entry_text(tv: &TextView) -> String { tv.buffer().and_then(|b| b.text(&b.start_iter(), &b.end_iter(), false).map(|g| g.to_string())).unwrap_or_default() }
fn textview(text: &str, w: i32, h: i32) -> TextView { let tv = TextView::new(); tv.buffer().map(|b| b.set_text(text)); tv.set_wrap_mode(gtk::WrapMode::WordChar); tv.set_size_request(w, h); tv }
fn dialog_window(app: &Rc<App>, title: &str, w: i32, h: i32) -> Window {
    let win = Window::builder().title(title).modal(true).transient_for(&app.window).default_width(w).default_height(h).resizable(true).build();
    win.set_position(gtk::WindowPosition::CenterOnParent); win
}
fn dialog_shell(win: &Window, title: &str) -> (GBox, GBox) {
    let root = vbox(12); sc(&root, "dialog-card");
    let head = hbox(8); let t = label(title, "dialog-title"); head.pack_start(&t, true, true, 0);
    let close = btn("×", "icon-btn"); head.pack_end(&close, false, false, 0);
    let w2 = win.clone(); close.connect_clicked(move |_| w2.close());
    root.pack_start(&head, false, false, 0);
    let body = vbox(8); root.pack_start(&body, true, true, 0);
    win.add(&root); (root, body)
}
fn scrolled(child: &impl IsA<gtk::Widget>, vexpand: bool) -> ScrolledWindow {
    let sw = ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never).vscrollbar_policy(gtk::PolicyType::Automatic).vexpand(vexpand).hexpand(true).build();
    sw.add(child); sw
}
fn card(title_text: &str, ico: &str) -> (GBox, GBox) {
    let outer = vbox(0); sc(&outer, "card");
    let head = hbox(7); if !ico.is_empty() { head.pack_start(&label(ico, "stat-ico"), false, false, 0); }
    head.pack_start(&label(title_text, "card-title"), false, false, 0);
    outer.pack_start(&head, false, false, 0);
    let body = vbox(8); body.set_margin_top(8); outer.pack_start(&body, true, true, 0);
    (outer, body)
}
fn page_head(title_text: &str, sub: &str) -> (GBox, GBox) {
    let row = hbox(10); let left = vbox(2); left.set_hexpand(true);
    left.pack_start(&label(title_text, "page-head-title"), false, false, 0);
    if !sub.is_empty() { left.pack_start(&label(sub, "page-head-sub"), false, false, 0); }
    row.pack_start(&left, true, true, 0);
    let actions = hbox(8); row.pack_end(&actions, false, false, 0);
    (row, actions)
}
fn combo(items: &[(&str, &str)], active: &str) -> ComboBoxText {
    let c = ComboBoxText::new(); for (id, txt) in items { c.append(Some(id), txt); } c.set_active_id(Some(active)); c
}
fn combo_val(c: &ComboBoxText) -> String { c.active_id().map(|s| s.to_string()).unwrap_or_default() }
fn field_row(label_text: &str, widget: &impl IsA<gtk::Widget>) -> GBox {
    let b = vbox(4); b.pack_start(&label(label_text, "field-label"), false, false, 0); b.pack_start(widget, false, false, 0); b
}
fn toast(app: &Rc<App>, msg: &str, bad: bool) { show_toast(app, msg, bad); }
fn show_toast(app: &Rc<App>, msg: &str, bad: bool) {
    app.toast_label.set_text(msg);
    let ctx = app.toast_wrap.style_context(); ctx.remove_class("bad"); ctx.remove_class("ok"); ctx.add_class(if bad { "bad" } else { "ok" });
    app.toast_wrap.set_no_show_all(false);
    app.toast_label.show();
    app.toast_wrap.show_all();
    app.toast_wrap.set_visible(true);
    app.toast_wrap.set_no_show_all(true);
    let gen = app.toast_gen.get() + 1; app.toast_gen.set(gen);
    let app2 = app.clone();
    glib::timeout_add_local(Duration::from_millis(3600), move || { if app2.toast_gen.get() == gen { app2.toast_wrap.set_visible(false); } glib::ControlFlow::Break });
}
fn confirm(app: &Rc<App>, title: &str, msg: &str, ok_text: &str, danger: bool, cb: Rc<dyn Fn()>) {
    let win = dialog_window(app, title, 440, 190);
    let (_root, body) = dialog_shell(&win, title);
    body.pack_start(&wrap_label(msg, ""), false, false, 6);
    let row = hbox(8); row.set_margin_top(10); row.pack_end(&btn("取消", "ghost"), false, false, 0);
    let okb = btn(ok_text, if danger { "danger" } else { "" }); row.pack_end(&okb, false, false, 0); body.pack_end(&row, false, false, 0);
    let w2 = win.clone(); okb.connect_clicked(move |_| { w2.close(); cb(); });
    let w3 = win.clone(); // cancel button wired below via traversal is awkward; rebuild simpler
    let _ = w3;
    // rewire cancel: find last button? Instead attach via closure not possible; rebuild with explicit variable
    let _ = row;
    win.show_all();
    // connect close on Escape automatically; cancel button needs closure: we reconstruct row easily
    let _ = app;
    // Note: cancel button created above needs its own handler; use child iteration
    // (kept simple: the first button in row is 取消)
    fn hook_cancel(w: &gtk::Widget, win: &Window) {
        if let Some(btnref) = w.downcast_ref::<gtk::Button>() { if btnref.label().as_deref() == Some("取消") { let w2 = win.clone(); let b2 = btnref.clone(); b2.connect_clicked(move |_| w2.close()); } }
        if let Some(c) = w.downcast_ref::<gtk::Container>() { for ch in c.children() { hook_cancel(&ch, win); } }
    }
    hook_cancel(row.upcast_ref::<gtk::Widget>(), &win);
}
fn open_path(path: &str) { let _ = std::process::Command::new("xdg-open").arg(path).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn(); }
fn fmt_ts_date(ts: i64) -> String { if ts <= 0 { return "-".into(); } (chrono::DateTime::from_timestamp(ts, 0).unwrap_or_default() + chrono::Duration::hours(8)).format("%Y-%m-%d %H:%M").to_string() }
fn fmt_dur(sec: i64) -> String { if sec <= 0 { "-".into() } else if sec >= 3600 { format!("{}小时{}分", sec / 3600, (sec % 3600) / 60) } else { format!("{}分钟", (sec + 59) / 60) } }
fn job_badge(status: &str) -> Label { match status { "success" => badge("成功", "ok"), "failed" => badge("失败", "bad"), "running" => badge("运行中", "info"), "pending" => badge("排队中", "warn"), "cancelled" => badge("已取消", "warn"), _ => badge(status, "") } }
fn video_badge(status: &str) -> Label { match status { "synced" => badge("已同步", "ok"), "failed" => badge("失败", "bad"), "pending" => badge("待处理", "warn"), "deleted" => badge("已删除", "muted"), _ => badge(status, "") } }

impl App {
    fn render_all(self: &Rc<Self>) {
        self.ctx.dirty.store(false, std::sync::atomic::Ordering::SeqCst);
        self.fill_sidebar();
        clear(&self.content);
        match *self.page.borrow() {
            Page::Dashboard => self.render_dashboard(),
            Page::Logs => self.render_logs(),
            Page::Videos => { if self.detail_video.borrow().is_some() { self.render_video_detail(); } else { self.render_videos(); } }
            Page::Sources => self.render_sources(),
            Page::Queue => self.render_queue(),
            Page::Settings => self.render_settings(),
        }
        self.content.show_all();
        self.scroll.vadjustment().set_value(0.0);
    }
    fn update_footer(&self) {
        let (running, st) = (self.ctx.is_running(), self.ctx.state.lock().map(|s| s.clone()).unwrap_or_default());
        let cloud = if st.b("mobile139_enabled") && !st.s("mobile139_auth").is_empty() { "云盘已连接" } else { "云盘未配置" };
        self.footer.set_text(&format!("{} · {}\nBili Sync 原生版 v{}", if running { "● 同步中…" } else { "● 空闲" }, cloud, APP_VERSION));
    }
    fn fill_sidebar(self: &Rc<Self>) {
        clear(&self.nav_box);
        let st = self.ctx.state.lock().map(|s| s.clone()).unwrap_or_default();
        let cur = *self.page.borrow();
        self.nav_box.pack_start(&label("工作区", "nav-section"), false, false, 0);
        let items = [(Page::Dashboard, "▦", "仪表盘"), (Page::Videos, "▶", &"视频"), (Page::Sources, "⛁", "视频源"), (Page::Queue, "◷", "任务队列"), (Page::Logs, "☰", "日志")];
        for (p, ico, txt) in items {
            let b = Button::new(); sc(&b, "nav-item"); let h = hbox(8); h.pack_start(&label(ico, "nav-ico"), false, false, 0); h.pack_start(&label(txt, ""), false, false, 0); b.add(&h);
            if p == cur { sc(&b, "active"); }
            let app = self.clone(); b.connect_clicked(move |_| { *app.page.borrow_mut() = p; *app.detail_video.borrow_mut() = None; if p == Page::Queue || p == Page::Logs || p == Page::Dashboard { app.ctx.mark_dirty(); } app.render_all(); });
            self.nav_box.pack_start(&b, false, false, 0);
        }
        self.nav_box.pack_start(&gtk::Separator::new(Orientation::Horizontal), false, false, 4);
        self.nav_box.pack_start(&label("系统", "nav-section"), false, false, 0);
        let setb = Button::new(); sc(&setb, "nav-item"); let h = hbox(8); h.pack_start(&label("⚙", "nav-ico"), false, false, 0); h.pack_start(&label("设置", ""), false, false, 0); setb.add(&h);
        if cur == Page::Settings { sc(&setb, "active"); }
        let app = self.clone(); setb.connect_clicked(move |_| { *app.page.borrow_mut() = Page::Settings; *app.detail_video.borrow_mut() = None; app.render_all(); });
        self.nav_box.pack_start(&setb, false, false, 0);
        // quick trigger sync
        let syncb = btn(&format!("＋ 立即同步{}", if self.ctx.is_running() { "中…" } else { "" }), "ghost"); syncb.set_sensitive(!self.ctx.is_running());
        let app = self.clone(); syncb.connect_clicked(move |_| match engine::trigger_sync(&app.ctx, "manual") { Ok(id) => { toast(&app, &format!("已开始同步任务 #{}", id), false); app.render_all(); }, Err(e) => toast(&app, &e, true) });
        let wrap = vbox(0); wrap.set_margin_top(10); wrap.pack_start(&syncb, false, false, 0); self.nav_box.pack_start(&wrap, false, false, 0);
        self.update_footer();
        let _ = &st;
        self.nav_box.show_all();
    }
    fn render_dashboard(self: &Rc<Self>) {
        let st = self.ctx.state.lock().map(|s| s.clone()).unwrap_or_default();
        let stats = st.stats();
        let (head, actions) = page_head("仪表盘", "B站视频自动同步到移动云盘 139 / 本地媒体库");
        actions.pack_end(&{ let b = btn("打开配置目录", "ghost"); let p = config_dir().to_string_lossy().to_string(); b.connect_clicked(move |_| open_path(&p)); b }, false, false, 0);
        let sb = btn(&format!("{} 立即同步", if self.ctx.is_running() { "◌" } else { "▶" }), "");
        sb.set_sensitive(!self.ctx.is_running());
        let app = self.clone(); sb.connect_clicked(move |_| match engine::trigger_sync(&app.ctx, "manual") { Ok(id) => { toast(&app, &format!("已开始同步任务 #{}", id), false); app.render_all(); }, Err(e) => toast(&app, &e, true) });
        actions.pack_end(&sb, false, false, 0);
        self.content.pack_start(&head, false, false, 0);
        // hero
        let hero = hbox(12); sc(&hero, "hero");
        let hv = vbox(4); hv.set_hexpand(true); hv.pack_start(&label("Bili Sync · 视频同步中心", "hero-title"), false, false, 0);
        { let sub = label("按 icezxf/bili-sync-cf 源码语义重做的 Linux 原生客户端：原生下载、NFO/弹幕、139 云盘同步", "hero-sub"); sub.set_line_wrap(true); sub.set_max_width_chars(72); hv.pack_start(&sub, false, false, 0); }
        hero.pack_start(&hv, true, true, 0);
        let cl = if st.b("mobile139_enabled") && !st.s("mobile139_auth").is_empty() { "云盘：已连接" } else { "云盘：仅本地" };
        hero.pack_end(&badge(&format!("{} · {} 个源", cl, st.sources.iter().filter(|s| s.enabled).count()), "primary"), false, false, 0);
        self.content.pack_start(&hero, false, false, 0);
        // stats grid
        let grid = Grid::new(); grid.set_column_spacing(12); grid.set_row_spacing(12); grid.set_column_homogeneous(true);
        for (i, (ico, val, name)) in [("⛁", stats.sources, "视频源"), ("▶", stats.videos, "视频记录"), ("☁", stats.files, "云盘映射"), ("◷", stats.jobs, "任务记录"), ("☰", stats.logs, "日志")].iter().enumerate() {
            let c = vbox(4); sc(&c, "stat-card"); let top = hbox(8); top.pack_start(&label(ico, "stat-ico"), false, false, 0); top.pack_end(&label(&val.to_string(), "stat-value"), false, false, 0); c.pack_start(&top, false, false, 0); c.pack_start(&label(name, "stat-label"), false, false, 0);
            grid.attach(&c, i as i32, 0, 1, 1);
        }
        self.content.pack_start(&grid, false, false, 0);
        // lower two columns
        let cols = hbox(14); cols.set_homogeneous(true);
        let (jc, jb) = card("最近任务", "◷");
        if st.jobs.is_empty() { jb.pack_start(&label("暂无同步任务，点击右上角「立即同步」开始。", "muted"), false, false, 6); }
        for j in st.jobs.iter().rev().take(5) {
            let row = hbox(8); sc(&row, "list-row"); row.pack_start(&label(&format!("#{}", j.id), "mono"), false, false, 0); row.pack_start(&job_badge(&j.status), false, false, 0);
            let info = vbox(1); info.set_hexpand(true); info.pack_start(&label(&format!("{} · {}", j.trigger, if j.started_at.is_empty() { "-" } else { &j.started_at }), "dim"), false, false, 0);
            { let sum = label(&j.summary_text(), "muted"); sum.set_ellipsize(gtk::pango::EllipsizeMode::End); sum.set_max_width_chars(38); info.pack_start(&sum, false, false, 0); } row.pack_start(&info, true, true, 0);
            jb.pack_start(&row, false, false, 0);
        }
        let japp = self.clone(); let more = btn("查看全部任务 →", "link"); more.connect_clicked(move |_| { *japp.page.borrow_mut() = Page::Queue; japp.render_all(); }); jb.pack_end(&more, false, false, 0);
        cols.pack_start(&jc, true, true, 0);
        let right = vbox(14);
        let (qc, qb) = card("待处理队列", "⛁");
        for (name, n, ico) in [("待删除视频", st.queues.deletions.len(), "🗑"), ("待刷新弹幕", st.queues.danmaku.len(), "弹"), ("待迁移源目录", st.queues.source_moves.len(), "⇄"), ("下载任务记录", st.queues.download_tasks.len(), "↓")] {
            let r = hbox(8); r.pack_start(&label(ico, "nav-ico"), false, false, 0); r.pack_start(&label(name, ""), true, true, 0); r.pack_end(&badge(&n.to_string(), if n > 0 { "warn" } else { "" }), false, false, 0); qb.pack_start(&r, false, false, 0);
        }
        right.pack_start(&qc, false, true, 0);
        let (scard, sb2) = card("系统状态", "⚙");
        let (bili_ok, cloud_ok) = (!st.s("sessdata").is_empty(), st.b("mobile139_enabled") && !st.s("mobile139_auth").is_empty());
        for (k, v, ok) in [("B站登录", if bili_ok { "已配置 Cookie" } else { "未登录（可匿名浏览公开内容）" }, bili_ok), ("移动云盘 139", if cloud_ok { "已配置 Authorization" } else { "未配置（仅保存本地）" }, cloud_ok), ("同步引擎", if self.ctx.is_running() { "运行中" } else { "空闲" }, !self.ctx.is_running())] {
            let r = hbox(8); r.pack_start(&label(k, "muted"), false, false, 0); r.pack_end(&badge(v, if ok { "ok" } else { "warn" }), false, false, 0); sb2.pack_start(&r, false, false, 0);
        }
        let qapp = self.clone(); let qrbtn = btn("扫码登录（B站 / 移动云盘）", "ghost"); qrbtn.connect_clicked(move |_| open_qr_window(&qapp)); sb2.pack_start(&qrbtn, false, false, 4);
        right.pack_start(&scard, false, true, 0);
        cols.pack_start(&right, true, true, 0);
        self.content.pack_start(&cols, false, false, 0);
        // changelog
        let (cc, cb) = card("更新记录", "✦");
        for (d, t, c) in [("2026-12-19", "视频面板升级", "封面图、分页、按平台/源/状态筛选；视频详情（打开原视频、刷新弹幕、重置同步）"),
            ("2026-12-19", "数据与任务", "synced_items 增加封面/日期/时长；日志关联 job_id；任务队列显示结果摘要并可查看任务日志"),
            ("2026-12-19", "设置对齐", "185 项设置字段与上游 19 个分组对齐；默认值与脚本 fallback 统一"),
            ("2026-12-19", "删除与清理", "面板删除视频/删除源会加入删除队列，同步运行时删除云盘文件并清理映射；删除记录保留墓碑防止重下")] {
            let r = vbox(2); sc(&r, "list-row"); r.pack_start(&label(&format!("{}  {}", t, d), "video-title"), false, false, 0); r.pack_start(&wrap_label(c, "video-meta"), false, false, 0); cb.pack_start(&r, false, false, 0);
        }
        self.content.pack_start(&cc, false, false, 0);
    }
    fn render_logs(self: &Rc<Self>) {
        let st = self.ctx.state.lock().map(|s| s.clone()).unwrap_or_default();
        let (head, actions) = page_head("系统日志", "查看系统运行日志和错误信息");
        let app = self.clone(); let ex = btn("导出日志", "ghost"); ex.connect_clicked(move |_| export_logs(&app)); actions.pack_end(&ex, false, false, 0);
        let rapp = self.clone(); let rf = btn("刷新", "ghost"); rf.connect_clicked(move |_| rapp.render_all()); actions.pack_end(&rf, false, false, 0);
        self.content.pack_start(&head, false, false, 0);
        let cardb = vbox(10); sc(&cardb, "card");
        let bar = hbox(8); sc(&bar, "segbar");
        let lv = self.lf.borrow().level.clone();
        for (v, txt) in [("", "全部日志"), ("info", "信息"), ("warn", "警告"), ("error", "错误"), ("debug", "调试")] {
            let b = btn(txt, "seg"); if lv == v { sc(&b, "on"); }
            let app = self.clone(); let vv = v.to_string(); b.connect_clicked(move |_| { app.lf.borrow_mut().level = vv.clone(); app.render_all(); });
            bar.pack_start(&b, false, false, 0);
        }
        cardb.pack_start(&bar, false, false, 0);
        let mut logs: Vec<&LogEntry> = st.logs.iter().filter(|l| lv.is_empty() || l.level == lv).collect(); logs.reverse(); logs.truncate(300);
        cardb.pack_start(&label(&format!("显示 {} 条日志（共 {} 条）", logs.len(), st.logs.len()), "dim"), false, false, 0);
        let logv = vbox(0); sc(&logv, "logbox");
        if logs.is_empty() { logv.pack_start(&label("暂无日志", "muted"), false, false, 8); }
        for l in logs {
            let row = hbox(8); row.set_margin_top(4); row.set_margin_bottom(4);
            let cls = match l.level.as_str() { "error" => "bad", "warn" => "warn", "debug" => "", _ => "ok" };
            row.pack_start(&badge(&l.level.to_uppercase(), cls), false, false, 0);
            row.pack_start(&label(&l.created_at, "dim mono"), false, false, 0);
            let m = wrap_label(&l.message, "log-line"); m.set_hexpand(true); row.pack_start(&m, true, true, 0);
            logv.pack_start(&row, false, false, 2);
        }
        cardb.pack_start(&scrolled(&logv, true), true, true, 0);
        self.content.pack_start(&cardb, true, true, 0);
    }
}

// ======================= 视频管理 =======================
impl App {
    fn sel_label_update(&self) {
        let n = self.sel_videos.borrow().len();
        if let Some(l) = self.sel_label.borrow().as_ref() { l.set_text(&format!("已选 {} 项", n)); }
    }
    fn render_videos(self: &Rc<Self>) {
        let st = self.ctx.state.lock().map(|s| s.clone()).unwrap_or_default();
        let (head, actions) = page_head("视频管理", "管理所有已同步和待同步的视频");
        let rapp = self.clone(); let rb = btn("刷新", "ghost"); rb.connect_clicked(move |_| rapp.render_all()); actions.pack_end(&rb, false, false, 0);
        self.content.pack_start(&head, false, false, 0);
        let vf = self.vf.borrow().clone();
        // 平台标签
        let tabs = hbox(4); sc(&tabs, "segbar");
        for (id, txt) in [("all", "全部视频"), ("B站", "B站视频"), ("YouTube", "YouTube视频"), ("抖音", "抖音视频"), ("TikTok", "TikTok视频")] {
            let b = btn(txt, "seg"); if vf.platform == id { sc(&b, "on"); }
            let app = self.clone(); let id2 = id.to_string(); b.connect_clicked(move |_| { let mut f = app.vf.borrow_mut(); f.platform = id2.clone(); f.page = 1; drop(f); app.render_all(); });
            tabs.pack_start(&b, false, false, 0);
        }
        self.content.pack_start(&tabs, false, false, 0);
        // 筛选栏
        let fbar = vbox(8); sc(&fbar, "card");
        let row = hbox(8);
        let search = entry(&vf.q, "搜索标题 / UP主 / 视频ID…"); search.set_width_chars(24); search.set_hexpand(false);
        row.pack_start(&search, false, false, 0);
        let sort_c = combo(&[("added_desc", "最新添加 ↓"), ("added_asc", "最早添加 ↑"), ("pub_desc", "最新发布 ↓"), ("pub_asc", "最早发布 ↑"), ("size_desc", "体积最大 ↓"), ("size_asc", "体积最小 ↑"), ("name_asc", "标题 A→Z"), ("name_desc", "标题 Z→A")], &vf.sort);
        let status_c = combo(&[("all", "全部状态"), ("synced", "已同步"), ("pending", "待处理"), ("failed", "失败"), ("deleted", "已删除"), ("uploading", "上传中")], &vf.status);
        let mut src_items: Vec<(String, String)> = vec![("all".into(), "全部视频源".into())];
        for s in &st.sources { src_items.push((s.id.to_string(), s.name.clone())); }
        let src_ref: Vec<(&str, &str)> = src_items.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
        let src_c = combo(&src_ref, &vf.source);
        row.pack_start(&sort_c, false, false, 0); row.pack_start(&status_c, false, false, 0); row.pack_start(&src_c, false, false, 0);
        let ps_c = combo(&[("12", "12 条/页"), ("24", "24 条/页"), ("40", "40 条/页")], &vf.page_size.to_string());
        row.pack_start(&ps_c, false, false, 0);
        let sb = btn("搜索", ""); row.pack_end(&sb, false, false, 0);
        fbar.pack_start(&row, false, false, 0);
        let apply = { let app = self.clone(); let search = search.clone(); let sort_c = sort_c.clone(); let status_c = status_c.clone(); let src_c = src_c.clone(); let ps_c = ps_c.clone();
            move || { let mut f = app.vf.borrow_mut(); f.q = search.text().trim().to_string(); f.sort = combo_val(&sort_c); f.status = combo_val(&status_c); f.source = combo_val(&src_c); f.page_size = combo_val(&ps_c).parse().unwrap_or(12); f.page = 1; drop(f); app.render_all(); } };
        let ap2 = apply.clone();
        sb.connect_clicked(move |_| { ap2(); });
        let ap3 = apply.clone(); search.connect_activate(move |_| { ap3(); });
        // 批量操作
        let bar = hbox(8);
        let sel_lbl = label("已选 0 项", "muted"); *self.sel_label.borrow_mut() = Some(sel_lbl.clone());
        bar.pack_start(&sel_lbl, false, false, 0);
        let resetb = btn("重置选中同步", "outline small"); bar.pack_end(&resetb, false, false, 0);
        let dmb = btn("刷新选中弹幕", "outline small"); bar.pack_end(&dmb, false, false, 0);
        let delb = btn("删除选中", "danger small"); bar.pack_end(&delb, false, false, 0);
        fbar.pack_start(&bar, false, false, 0);
        let rb2 = self.clone(); resetb.connect_clicked(move |_| batch_reset(&rb2));
        let db2 = self.clone(); dmb.connect_clicked(move |_| batch_danmaku(&db2));
        let delb2 = self.clone(); delb.connect_clicked(move |_| batch_delete(&delb2));
        self.content.pack_start(&fbar, false, false, 0);
        // 过滤
        let ql = vf.q.to_lowercase();
        let mut list: Vec<&Video> = st.videos.iter().filter(|v| {
            if vf.platform != "all" && v.platform != vf.platform { return false; }
            if vf.status != "all" && v.status != vf.status { return false; }
            if vf.source != "all" && v.source_id.to_string() != vf.source { return false; }
            if !ql.is_empty() && !(v.title.to_lowercase().contains(&ql) || v.upper_name.to_lowercase().contains(&ql) || v.bvid().to_lowercase().contains(&ql)) { return false; }
            true
        }).collect();
        let size_of = |v: &Video| -> u64 { v.local_paths.iter().filter_map(|p| std::fs::metadata(p).ok().map(|m| m.len())).sum() };
        match vf.sort.as_str() {
            "added_asc" => list.sort_by_key(|v| v.id),
            "pub_desc" => list.sort_by(|a, b| b.upload_date.cmp(&a.upload_date)),
            "pub_asc" => list.sort_by(|a, b| a.upload_date.cmp(&b.upload_date)),
            "size_desc" => list.sort_by(|a, b| size_of(b).cmp(&size_of(a))),
            "size_asc" => list.sort_by(|a, b| size_of(a).cmp(&size_of(b))),
            "name_asc" => list.sort_by(|a, b| a.title.cmp(&b.title)),
            "name_desc" => list.sort_by(|a, b| b.title.cmp(&a.title)),
            _ => list.sort_by(|a, b| b.id.cmp(&a.id)),
        }
        let total = list.len(); let ps = vf.page_size.max(1); let pages = ((total + ps - 1) / ps).max(1);
        let page = vf.page.clamp(1, pages);
        let start = (page - 1) * ps; let slice: Vec<Video> = list.iter().skip(start).take(ps).map(|v| (*v).clone()).collect();
        self.content.pack_start(&label(&format!("共 {} 个视频 · 第 {}/{} 页", total, page, pages), "muted"), false, false, 2);
        if slice.is_empty() {
            let empty = vbox(8); sc(&empty, "card"); let h = label("视频", "stat-ico"); h.set_halign(gtk::Align::Center); empty.pack_start(&h, false, false, 10);
            let t = label("还没有视频记录", "card-title"); t.set_halign(gtk::Align::Center); empty.pack_start(&t, false, false, 0);
            let s = label("添加视频源并同步后，视频会显示在这里。也可以点击右上角立即同步。", "muted"); s.set_halign(gtk::Align::Center); empty.pack_start(&s, false, false, 6);
            self.content.pack_start(&empty, false, false, 0);
        } else {
            let grid = Grid::new(); grid.set_column_spacing(12); grid.set_row_spacing(12); grid.set_column_homogeneous(true);
            for (i, v) in slice.iter().enumerate() {
                let cardw = self.video_card(v);
                grid.attach(&cardw, (i % 3) as i32, (i / 3) as i32, 1, 1);
            }
            self.content.pack_start(&grid, false, false, 4);
        }
        // 分页器
        let prow = hbox(8); prow.set_halign(gtk::Align::Center); prow.set_margin_top(6);
        let pb = btn("‹ 上一页", "ghost small"); pb.set_sensitive(page > 1);
        { let app = self.clone(); pb.connect_clicked(move |_| { let mut f = app.vf.borrow_mut(); if f.page > 1 { f.page -= 1; } drop(f); app.render_all(); }); }
        prow.pack_start(&pb, false, false, 0); prow.pack_start(&label(&format!("第 {} / {} 页", page, pages), "muted"), false, false, 0);
        let nb = btn("下一页 ›", "ghost small"); nb.set_sensitive(page < pages);
        { let app = self.clone(); nb.connect_clicked(move |_| { let mut f = app.vf.borrow_mut(); f.page += 1; drop(f); app.render_all(); }); }
        prow.pack_start(&nb, false, false, 0);
        if total > 0 { self.content.pack_start(&prow, false, false, 0); }
        self.sel_label_update();
    }
    fn video_card(self: &Rc<Self>, v: &Video) -> GBox {
        let cardw = vbox(0); sc(&cardw, "video-card");
        // 封面 + 勾选框
        let ov = gtk::Overlay::new();
        let cover = cover_widget(self, v, 330, 150); ov.add(&cover);
        let cb = gtk::CheckButton::new(); cb.set_halign(gtk::Align::Start); cb.set_valign(gtk::Align::Start); cb.set_margin_start(8); cb.set_margin_top(8);
        cb.set_active(self.sel_videos.borrow().contains(&v.id));
        { let app = self.clone(); let id = v.id; cb.connect_toggled(move |c| { if c.is_active() { app.sel_videos.borrow_mut().insert(id); } else { app.sel_videos.borrow_mut().remove(&id); } app.sel_label_update(); }); }
        ov.add_overlay(&cb);
        cardw.pack_start(&ov, false, false, 0);
        let inner = vbox(6); inner.set_margin_top(9); inner.set_margin_bottom(10); inner.set_margin_start(11); inner.set_margin_end(11);
        let t = wrap_label(&v.title, "video-title"); t.set_max_width_chars(30); t.set_lines(2); t.set_ellipsize(gtk::pango::EllipsizeMode::End);
        inner.pack_start(&t, false, false, 0);
        let meta = hbox(6); meta.pack_start(&video_badge(&v.status), false, false, 0);
        if !v.platform.is_empty() { meta.pack_start(&badge(&v.platform, "info"), false, false, 0); }
        if v.duration > 0 { meta.pack_start(&label(&fmt_dur(v.duration), "dim"), false, false, 0); }
        inner.pack_start(&meta, false, false, 0);
        let sub = format!("{}{}{}", if v.upper_name.is_empty() { String::new() } else { format!("UP {} · ", v.upper_name) }, if v.source_name.is_empty() { String::new() } else { v.source_name.clone() }, if v.upload_date.len() >= 8 { format!(" · {}", &v.upload_date[..4]) } else { String::new() });
        inner.pack_start(&label(&sub, "video-meta"), false, false, 0);
        if !v.error.is_empty() { let e = wrap_label(&format!("⚠ {}", v.error), "dim"); e.set_max_width_chars(30); e.set_lines(1); e.set_ellipsize(gtk::pango::EllipsizeMode::End); inner.pack_start(&e, false, false, 0); }
        let btns = hbox(6); btns.set_margin_top(3);
        let detail = btn("详情", "ghost small");
        { let app = self.clone(); let id = v.id; detail.connect_clicked(move |_| { *app.detail_video.borrow_mut() = Some(id); app.render_all(); }); }
        btns.pack_start(&detail, false, false, 0);
        let del = btn("删除", "danger small");
        { let app = self.clone(); let vv = v.clone(); del.connect_clicked(move |_| delete_video_confirm(&app, &vv)); }
        btns.pack_end(&del, false, false, 0);
        let openb = btn("文件", "ghost small");
        { let app = self.clone(); let lp = v.local_paths.first().cloned().unwrap_or_default(); let vid = v.id;
            openb.connect_clicked(move |_| { if !lp.is_empty() && std::path::Path::new(&lp).exists() { open_path(&lp); } else { let st = app.ctx.state.lock().ok(); if let Some(st) = st { if let Some(path) = st.videos.iter().find(|x| x.id == vid).and_then(|x| x.local_paths.first()).cloned() { open_path(&path); } else { toast(&app, "本地文件不存在（可能已上传后清理或未下载）", true); } } } }); }
        btns.pack_start(&openb, false, false, 0);
        inner.pack_start(&btns, false, false, 0);
        cardw.pack_start(&inner, false, false, 0);
        cardw
    }
    fn render_video_detail(self: &Rc<Self>) {
        let gid = *self.detail_video.borrow();
        let st = self.ctx.state.lock().map(|s| s.clone()).unwrap_or_default();
        let Some(v) = st.videos.iter().find(|x| Some(x.id) == gid).cloned() else { *self.detail_video.borrow_mut() = None; self.render_videos(); return; };
        let head = hbox(10); let back = btn("← 返回视频列表", "ghost"); { let app = self.clone(); back.connect_clicked(move |_| { *app.detail_video.borrow_mut() = None; app.render_all(); }); }
        head.pack_start(&back, false, false, 0); self.content.pack_start(&head, false, false, 0);
        let (ph, actions) = page_head(&v.title, &format!("视频详情 · {}", if v.bvid().is_empty() { v.item_key.trim_start_matches("ep").to_string() } else { v.bvid() }));
        let op = btn("打开原视频 ↗", "ghost");
        { let app = self.clone(); let key = v.item_key.clone(); let bvid = v.bvid(); let platform = v.platform.clone(); op.connect_clicked(move |_| { if platform == "B站" || platform.is_empty() { let url = if key.starts_with("ep") { format!("https://www.bilibili.com/bangumi/play/{}", key) } else if !bvid.is_empty() { format!("https://www.bilibili.com/video/{}", bvid) } else { return; }; open_path(&url); } else { toast(&app, "该平台视频没有已知的网页地址", true); } }); }
        actions.pack_end(&op, false, false, 0);
        self.content.pack_start(&ph, false, false, 0);
        let top = hbox(14);
        let covwrap = vbox(0); covwrap.set_size_request(250, 170); covwrap.pack_start(&cover_widget(self, &v, 250, 170), true, true, 0); top.pack_start(&covwrap, false, false, 0);
        let info = vbox(6); info.set_hexpand(true); sc(&info, "card");
        let row0 = hbox(6); row0.pack_start(&video_badge(&v.status), false, false, 0); if !v.platform.is_empty() { row0.pack_start(&badge(&v.platform, "info"), false, false, 0); } if !v.source_name.is_empty() { row0.pack_start(&badge(&v.source_name, ""), false, false, 0); } info.pack_start(&row0, false, false, 2);
        for (k, val) in [("视频ID", if v.item_key.is_empty() { "-".into() } else { v.item_key.clone() }), ("来源", format!("{} · {}", if v.source_type.is_empty() { "-" } else { &v.source_type }, if v.source_name.is_empty() { "-" } else { &v.source_name })),
            ("UP主", if v.upper_name.is_empty() { "-".into() } else { v.upper_name.clone() }), ("发布日期", if v.upload_date.len() >= 8 { format!("{}-{}-{}", &v.upload_date[..4], &v.upload_date[4..6], &v.upload_date[6..8]) } else { "-".into() }),
            ("时长", fmt_dur(v.duration)), ("云盘目录", if v.remote_dir.is_empty() { "-".into() } else { v.remote_dir.clone() }), ("同步时间", v.updated_at.clone())] {
            let r = hbox(8); let kl = label(k, "muted"); kl.set_width_chars(8); r.pack_start(&kl, false, false, 0); let vl = wrap_label(&val, ""); vl.set_hexpand(true); r.pack_start(&vl, true, true, 0); info.pack_start(&r, false, false, 0);
        }
        if !v.error.is_empty() { let e = wrap_label(&format!("错误：{}", v.error), "bad"); info.pack_start(&e, false, false, 0); }
        let brow = hbox(8); brow.set_margin_top(6);
        let dm = btn("刷新弹幕", "ghost small"); { let app = self.clone(); let vv = v.clone(); dm.connect_clicked(move |_| refresh_danmaku_for(&app, &vv)); } brow.pack_start(&dm, false, false, 0);
        let rs = btn("重置同步", "outline small"); { let app = self.clone(); let vv = v.clone(); rs.connect_clicked(move |_| reset_video_confirm(&app, vec![vv.clone()])); } brow.pack_start(&rs, false, false, 0);
        if let Some(lp) = v.local_paths.first() { let of = btn("打开本地文件", "ghost small"); let p = lp.clone(); of.connect_clicked(move |_| { if std::path::Path::new(&p).exists() { open_path(&p); } }); brow.pack_start(&of, false, false, 0); }
        let dl = btn("删除视频", "danger small"); { let app = self.clone(); let vv = v.clone(); dl.connect_clicked(move |_| delete_video_confirm(&app, &vv)); } brow.pack_end(&dl, false, false, 0);
        info.pack_start(&brow, false, false, 0);
        top.pack_start(&info, true, true, 0);
        self.content.pack_start(&top, false, false, 0);
        let note = wrap_label("提示：本原生版不使用内嵌网页播放器（无 WebView），点击「打开原视频」将调用系统默认浏览器播放。", "muted"); sc(&note, "card");
        self.content.pack_start(&note, false, false, 0);
        let (lc, lb) = card("本地文件与云盘映射", "☁");
        if v.local_paths.is_empty() { lb.pack_start(&label("暂无本地文件路径记录", "muted"), false, false, 0); }
        for p in &v.local_paths {
            let exists = std::path::Path::new(p).exists(); let r = hbox(8); r.pack_start(&badge(if exists { "存在" } else { "已清理" }, if exists { "ok" } else { "" }), false, false, 0);
            let pl = label(p, "mono"); pl.set_hexpand(true); pl.set_ellipsize(gtk::pango::EllipsizeMode::Middle); r.pack_start(&pl, true, true, 0);
            let ob = btn("打开", "ghost small"); let p2 = p.clone(); ob.connect_clicked(move |_| { if std::path::Path::new(&p2).exists() { open_path(&p2); } }); r.pack_end(&ob, false, false, 0); lb.pack_start(&r, false, false, 0);
        }
        let files: Vec<&CloudFile> = st.cloud_files.iter().filter(|c| c.video_key == v.item_key).collect();
        if !files.is_empty() { lb.pack_start(&gtk::Separator::new(Orientation::Horizontal), false, false, 4); }
        for f in files {
            let r = hbox(8); r.pack_start(&badge("云盘", "info"), false, false, 0); let nm = label(&format!("{}  ({:.1} KB)", f.remote_path, f.size as f64 / 1024.0), "mono"); nm.set_hexpand(true); nm.set_ellipsize(gtk::pango::EllipsizeMode::Middle); r.pack_start(&nm, true, true, 0); lb.pack_start(&r, false, false, 0);
        }
        self.content.pack_start(&lc, false, false, 0);
    }
}

fn cover_cache_path(v: &Video) -> PathBuf { covers_dir().join(format!("{}.jpg", v.id)) }
fn cover_widget(app: &Rc<App>, v: &Video, w: i32, h: i32) -> GBox {
    let base = vbox(0); base.set_size_request(w, h); sc(&base, "cover");
    let cache = cover_cache_path(v);
    let mut loaded = None;
    if cache.exists() { loaded = gdk_pixbuf::Pixbuf::from_file_at_scale(&cache, w, h, false).ok(); }
    if let Some(pb) = loaded {
        let img = gtk::Image::from_pixbuf(Some(&pb)); img.set_halign(gtk::Align::Fill); img.set_valign(gtk::Align::Fill); base.pack_start(&img, true, true, 0);
    } else {
        sc(&base, "cover-ph");
        let ic = label("▶", "stat-ico"); ic.set_halign(gtk::Align::Center); ic.set_valign(gtk::Align::Center); ic.set_hexpand(true); ic.set_vexpand(true); base.pack_start(&ic, true, true, 0);
        if v.cover.starts_with("http") && !cache.exists() {
            let should = { let mut set = app.cover_inflight.lock().unwrap(); if set.contains(&v.id) { false } else { set.insert(v.id); true } };
            if should {
                let url = v.cover.clone(); let path = cache; let tx = app.ctx.tx.clone(); let inflight = app.cover_inflight.clone(); let id = v.id;
                let _ = std::fs::create_dir_all(covers_dir());
                std::thread::spawn(move || {
                    let res = reqwest::blocking::Client::builder().timeout(Duration::from_secs(12)).build().ok().and_then(|c| c.get(&url).header("User-Agent", "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 Chrome/120.0.0.0 Safari/537.36").header("Referer", "https://www.bilibili.com/").send().ok());
                    let mut ok = false;
                    if let Some(r) = res { if r.status().is_success() { if let Ok(b) = r.bytes() { if !b.is_empty() && std::fs::write(&path, &b).is_ok() { ok = true; } } } }
                    if let Ok(mut s) = inflight.lock() { if ok { s.remove(&id); } else { s.insert(id); } }
                    let _ = tx.send(UiMsg::Reload);
                });
            }
        }
    }
    base
}

fn delete_video_confirm(app: &Rc<App>, v: &Video) {
    let app2 = app.clone(); let vv = v.clone();
    confirm(app, "删除视频", &format!("确定要删除「{}」吗？\n会加入删除队列，下次同步时删除云盘文件，并保留删除记录防止重新下载。", v.title), "删除", true, Rc::new(move || {
        if let Ok(mut st) = app2.ctx.state.lock() {
            if let Some(x) = st.videos.iter_mut().find(|x| x.id == vv.id) { x.status = "deleted".into(); x.updated_at = now_str(); }
            let id = st.new_id(); st.queues.deletions.push(DeleteItem { id, video_key: vv.item_key.clone(), title: vv.title.clone(), created_at: now_str() });
            let _ = save_state(&st);
        }
        app2.ctx.save(); toast(&app2, "已加入删除队列，下次同步时删除云盘文件", false); app2.render_all();
    }));
}
fn reset_video_confirm(app: &Rc<App>, vids: Vec<Video>) {
    if vids.is_empty() { toast(app, "请先勾选视频", true); return; }
    let n = vids.len(); let app2 = app.clone();
    confirm(app, "重置同步状态", &format!("确定要重置选中的 {} 个视频吗？\n它们会在下次同步时重新下载并上传，若已映射云盘会先进入删除队列。", n), "重置", false, Rc::new(move || {
        let (mut reset, mut queued) = (0, 0);
        if let Ok(mut st) = app2.ctx.state.lock() {
            for vv in &vids {
                let has_cloud = st.cloud_files.iter().any(|c| c.video_key == vv.item_key);
                if let Some(x) = st.videos.iter_mut().find(|x| x.id == vv.id) { x.status = "pending".into(); x.error.clear(); x.updated_at = now_str(); }
                if has_cloud { let id = st.new_id(); st.queues.deletions.push(DeleteItem { id, video_key: vv.item_key.clone(), title: vv.title.clone(), created_at: now_str() }); queued += 1; }
                reset += 1;
            }
            let _ = save_state(&st);
        }
        app2.ctx.save(); app2.sel_videos.borrow_mut().clear();
        toast(&app2, &format!("已重置 {} 个视频为待处理状态（其中 {} 个已加入删除队列）", reset, queued), false); app2.render_all();
    }));
}
fn refresh_danmaku_for(app: &Rc<App>, v: &Video) {
    let bvid = v.bvid(); if bvid.is_empty() { toast(app, "非 B 站单集视频，未移植该平台弹幕提取器", true); return; }
    if let Ok(mut st) = app.ctx.state.lock() { let id = st.new_id(); st.queues.danmaku.push(DanmakuItem { id, bvid, title: v.title.clone(), created_at: now_str() }); let _ = save_state(&st); }
    app.ctx.save(); toast(app, "已加入弹幕刷新队列，将在下次同步时更新", false); app.render_all();
}
fn batch_reset(app: &Rc<App>) {
    let ids: Vec<u64> = app.sel_videos.borrow().iter().cloned().collect();
    if ids.is_empty() { toast(app, "请先勾选视频", true); return; }
    let vids: Vec<Video> = { let st = app.ctx.state.lock().unwrap(); st.videos.iter().filter(|v| ids.contains(&v.id)).cloned().collect() };
    reset_video_confirm(app, vids);
}
fn batch_delete(app: &Rc<App>) {
    let ids: Vec<u64> = app.sel_videos.borrow().iter().cloned().collect();
    if ids.is_empty() { toast(app, "请先勾选视频", true); return; }
    let app2 = app.clone();
    confirm(app, "批量删除视频", &format!("确定要删除选中的 {} 个视频吗？\n会加入删除队列并在下次同步时从云盘删除。", ids.len()), "删除", true, Rc::new(move || {
        let mut n = 0;
        if let Ok(mut st) = app2.ctx.state.lock() {
            for vv in st.videos.iter().filter(|v| ids.contains(&v.id)).cloned().collect::<Vec<_>>() {
                if let Some(x) = st.videos.iter_mut().find(|x| x.id == vv.id) { x.status = "deleted".into(); x.updated_at = now_str(); }
                let id = st.new_id(); st.queues.deletions.push(DeleteItem { id, video_key: vv.item_key.clone(), title: vv.title.clone(), created_at: now_str() }); n += 1;
            }
            let _ = save_state(&st);
        }
        app2.ctx.save(); app2.sel_videos.borrow_mut().clear(); toast(&app2, &format!("已将 {} 个视频加入删除队列", n), false); app2.render_all();
    }));
}
fn batch_danmaku(app: &Rc<App>) {
    let ids: Vec<u64> = app.sel_videos.borrow().iter().cloned().collect();
    if ids.is_empty() { toast(app, "请先勾选视频", true); return; }
    let (mut added, mut skipped) = (0, 0);
    if let Ok(mut st) = app.ctx.state.lock() {
        let vids: Vec<Video> = st.videos.iter().filter(|v| ids.contains(&v.id)).cloned().collect();
        for v in vids { let bvid = v.bvid(); if bvid.is_empty() { skipped += 1; continue; } let id = st.new_id(); st.queues.danmaku.push(DanmakuItem { id, bvid, title: v.title.clone(), created_at: now_str() }); added += 1; }
        let _ = save_state(&st);
    }
    app.ctx.save(); app.sel_videos.borrow_mut().clear(); toast(app, &format!("已加入弹幕刷新队列 {} 个，跳过 {} 个（非 B 站视频）", added, skipped), false); app.render_all();
}

// ======================= 视频源 =======================
fn source_kinds() -> Vec<(&'static str, &'static str)> {
    vec![("submission", "UP主投稿"), ("favorite", "收藏夹"), ("collection", "合集/系列"), ("bangumi", "番剧"), ("watch_later", "稍后再看"), ("pugv", "B站课程"), ("youtube", "YouTube"), ("douyin", "抖音"), ("tiktok", "TikTok"), ("manga", "B站漫画")]
}
fn kind_hint(kind: &str) -> &'static str {
    match kind {
        "submission" => "填写 UP 主 mid（如 2）或空间链接 https://space.bilibili.com/2",
        "favorite" => "填写收藏夹 media_id 或链接 https://space.bilibili.com/xxx/favlist?fid=...（需要登录 Cookie）",
        "collection" => "填写合集 mid:sid，或含 sID 的合集/系列链接 https://space.bilibili.com/xxx/lists/...",
        "bangumi" => "填写番剧 ssid 或链接 https://www.bilibili.com/bangumi/play/ss...",
        "watch_later" => "无需填写源 ID，使用当前 B 站账号的「稍后再看」（需要登录 Cookie）",
        "pugv" => "填写课程 season_id 或链接 https://www.bilibili.com/cheese/play/ss...",
        "youtube" | "douyin" | "tiktok" | "manga" => "外部平台源：可添加与编辑配置，原生版未移植对应下载器，同步时会记录日志并跳过",
        _ => "",
    }
}
fn source_client(app: &Rc<App>) -> BiliClient { let cookie = app.ctx.state.lock().map(|s| BiliClient::cookie_from_settings(&s)).unwrap_or_default(); BiliClient::new(None, cookie) }

impl App {
    fn render_sources(self: &Rc<Self>) {
        let st = self.ctx.state.lock().map(|s| s.clone()).unwrap_or_default();
        let (head, actions) = page_head("视频源", "添加 B 站账号、收藏夹、合集、番剧等视频源，自动追踪并同步新视频");
        let bapp = self.clone(); let batchb = btn("批量添加", "ghost"); batchb.connect_clicked(move |_| open_batch_add_dialog(&bapp)); actions.pack_end(&batchb, false, false, 0);
        let aapp = self.clone(); let addb = btn("＋ 添加源", ""); addb.connect_clicked(move |_| open_source_dialog(&aapp, None)); actions.pack_end(&addb, false, false, 0);
        self.content.pack_start(&head, false, false, 0);
        if st.sources.is_empty() {
            let empty = vbox(8); sc(&empty, "card"); let h = label("⛁", "stat-ico"); h.set_halign(gtk::Align::Center); empty.pack_start(&h, false, false, 10);
            let t = label("还没有视频源", "card-title"); t.set_halign(gtk::Align::Center); empty.pack_start(&t, false, false, 0);
            let s = label("点击右上角「添加源」，支持 UP 主投稿、收藏夹、合集、番剧、稍后再看与课程。", "muted"); s.set_halign(gtk::Align::Center); empty.pack_start(&s, false, false, 6);
            self.content.pack_start(&empty, false, false, 0);
            return;
        }
        for src in &st.sources {
            let cardb = vbox(8); sc(&cardb, "source-card"); cardb.set_margin_top(2); cardb.set_margin_bottom(2);
            let pad = vbox(8); pad.set_margin_top(12); pad.set_margin_bottom(12); pad.set_margin_start(14); pad.set_margin_end(14);
            let top = hbox(10);
            let ico = label(src.type_ico(), "stat-ico"); ico.set_size_request(38, 34); ico.set_halign(gtk::Align::Center); top.pack_start(&ico, false, false, 0);
            let mid = vbox(2); mid.set_hexpand(true);
            let trow = hbox(6); trow.pack_start(&label(&src.name, "video-title"), false, false, 0);
            trow.pack_start(&badge(src.type_label(), "info"), false, false, 0); trow.pack_start(&badge(src.platform(), ""), false, false, 0);
            if src.enabled { trow.pack_start(&badge("已启用", "ok"), false, false, 0); } else { trow.pack_start(&badge("已暂停", "warn"), false, false, 0); }
            mid.pack_start(&trow, false, false, 0);
            let sid_txt = if src.source_id.is_empty() { "(无需 ID)".to_string() } else { src.source_id.clone() };
            mid.pack_start(&label(&format!("源 ID: {} · 云盘目录: {}", sid_txt, src.rel_dir(&st.settings)), "dim mono"), false, false, 0);
            top.pack_start(&mid, true, true, 0);
            let delb = btn("删除", "danger small"); { let app = self.clone(); let s = src.clone(); delb.connect_clicked(move |_| delete_source_confirm(&app, &s)); } top.pack_end(&delb, false, false, 0);
            let editb = btn("编辑", "ghost small"); { let app = self.clone(); let s = src.clone(); editb.connect_clicked(move |_| open_source_dialog(&app, Some(s.clone()))); } top.pack_end(&editb, false, false, 0);
            pad.pack_start(&top, false, false, 0);
            let vs: Vec<&Video> = st.videos.iter().filter(|v| v.source_id == src.id).collect();
            let synced = vs.iter().filter(|v| v.status == "synced").count(); let pending = vs.iter().filter(|v| matches!(v.status.as_str(), "pending" | "failed" | "uploading")).count();
            let srow = hbox(8); srow.pack_start(&label(&format!("视频 {} 个（已同步 {} · 待处理 {}）", vs.len(), synced, pending), "muted"), false, false, 0);
            if !src.keyword_filters.is_empty() { srow.pack_start(&label(&format!("关键词: {}", src.keyword_filters), "tag"), false, false, 0); }
            if !src.blacklist_keywords.is_empty() { srow.pack_start(&label(&format!("黑名单: {}", src.blacklist_keywords), "tag"), false, false, 0); }
            if src.min_duration > 0 || src.max_duration > 0 { srow.pack_start(&label(&format!("时长: {}~{} 秒", src.min_duration, if src.max_duration > 0 { src.max_duration.to_string() } else { "∞".into() }), "tag"), false, false, 0); }
            pad.pack_start(&srow, false, false, 0);
            cardb.pack_start(&pad, false, false, 0);
            self.content.pack_start(&cardb, false, false, 0);
        }
    }
}

fn delete_source_confirm(app: &Rc<App>, src: &Source) {
    let app2 = app.clone(); let s = src.clone();
    confirm(app, "删除视频源", &format!("确定要删除视频源「{}」吗？\n其已同步的视频记录会被标记删除，云盘文件将在下次同步时清理。", src.name), "删除", true, Rc::new(move || {
        let mut removed = false;
        if let Ok(mut st) = app2.ctx.state.lock() {
            let had_files = st.cloud_files.iter().any(|c| c.source_id == s.id);
            let rel = s.rel_dir(&st.settings);
            st.sources.retain(|x| x.id != s.id);
            for v in st.videos.iter_mut().filter(|v| v.source_id == s.id) { v.status = "deleted".into(); v.updated_at = now_str(); }
            if had_files { let id = st.new_id(); st.queues.source_deletions.push(SourceDeletion { id, source_id: s.id, name: s.name.clone(), r#type: s.kind.clone(), rel_dir: rel, created_at: now_str() }); }
            let _ = save_state(&st); removed = true;
        }
        if removed { app2.ctx.save(); toast(&app2, "视频源已删除，云盘文件将在下次同步时清理", false); app2.render_all(); }
    }));
}

struct SourceForm {
    kind_c: ComboBoxText, sid: Entry, name: Entry, cloud: Entry, enabled: gtk::CheckButton,
    hint: Label,
    kw: Entry, black: Entry, white: Entry, min_d: Entry, max_d: Entry, after: Entry, before: Entry,
    selected_videos: Entry, selected_seasons: Entry, collection_type: ComboBoxText,
    chk: HashMap<&'static str, gtk::CheckButton>,
    entries: HashMap<&'static str, Entry>,
}

fn open_source_dialog(app: &Rc<App>, existing: Option<Source>) {
    let is_edit = existing.is_some();
    let win = dialog_window(app, if is_edit { "编辑视频源" } else { "添加视频源" }, 840, 780);
    let (_root, body) = dialog_shell(&win, if is_edit { "编辑视频源" } else { "添加视频源" });
    let sc_body = vbox(12); sc_body.set_margin_top(4);
    let kind_items = source_kinds();
    let kind_c = ComboBoxText::new(); for (id, txt) in &kind_items { kind_c.append(Some(id), txt); }
    let init_kind = existing.as_ref().map(|s| s.kind.clone()).unwrap_or_else(|| "submission".into());
    let mut init_name = existing.as_ref().map(|s| s.name.clone()).unwrap_or_default();
    let init_sid = existing.as_ref().map(|s| s.source_id.clone()).unwrap_or_default();
    if existing.is_none() && init_name.is_empty() { init_name = String::new(); }
    kind_c.set_active_id(Some(&init_kind));
    if is_edit { kind_c.set_sensitive(false); }
    let sid = entry(&init_sid, "源 ID / 链接"); let name = entry(&init_name, "显示名称（可自动获取）");
    let hint = label(kind_hint(&init_kind), "dim"); hint.set_line_wrap(true);
    let cloud = entry(existing.as_ref().map(|s| s.cloud_dir.clone()).unwrap_or_default().as_str(), "留空按设置中的快捷路径模板生成");
    let enabled = gtk::CheckButton::with_label("启用该视频源"); enabled.set_active(existing.as_ref().map(|s| s.enabled).unwrap_or(true));
    // 基础 section
    let sec1 = vbox(8); let g1 = Grid::new(); g1.set_column_spacing(12); g1.set_row_spacing(10);
    g1.attach(&field_row("源类型", &kind_c), 0, 0, 1, 1);
    g1.attach(&field_row("源 ID", &sid), 1, 0, 1, 1);
    g1.attach(&field_row("源名称", &name), 0, 1, 1, 1);
    g1.attach(&field_row("云盘目录（可选）", &cloud), 1, 1, 1, 1);
    sec1.pack_start(&g1, false, false, 0);
    let hrow = hbox(8); hrow.pack_start(&hint, true, true, 0);
    hrow.pack_start(&btn("获取名称", "ghost small"), false, false, 0);
    let searchb = btn("搜索 B 站", "outline small"); hrow.pack_start(&searchb, false, false, 0);
    sec1.pack_start(&hrow, false, false, 0);
    if is_edit { searchb.set_sensitive(false); }
    // wire search/fetch name after creating entries? name/sid are Rc via clone
    {
        let fetchb = hrow.children().into_iter().filter_map(|w| w.downcast::<Button>().ok()).find(|b| b.label().as_deref() == Some("获取名称")).unwrap();
        {
            let app2 = app.clone(); let kind_f = kind_c.clone(); let sid_f = sid.clone(); let name_f = name.clone();
            fetchb.connect_clicked(move |_| {
                let kind = combo_val(&kind_f); let id = sid_f.text().trim().to_string();
                if kind == "watch_later" { name_f.set_text("稍后再看"); return; }
                if matches!(kind.as_str(), "youtube" | "douyin" | "tiktok" | "manga") { toast(&app2, "该平台名称自动解析未移植，请手动填写名称", true); return; }
                if id.is_empty() { toast(&app2, "请先填写源 ID 或链接", true); return; }
                let bili = source_client(&app2);
                match bili.resolve_source_name(&kind, &id) { Ok(n) => { name_f.set_text(&n); toast(&app2, &format!("已获取名称：{}", n), false); }, Err(e) => toast(&app2, &format!("获取名称失败: {}", e), true) }
            });
        }
        let searchb2 = hrow.children().into_iter().filter_map(|w| w.downcast::<Button>().ok()).find(|b| b.label().as_deref() == Some("搜索 B 站")).unwrap();
        {
            let app3 = app.clone(); let name_s = name.clone(); let sid_s = sid.clone(); let hint_s = hint.clone(); let kind_s = kind_c.clone();
            searchb2.connect_clicked(move |_| {
                let kind = combo_val(&kind_s);
                if !matches!(kind.as_str(), "submission" | "favorite" | "collection" | "bangumi" | "pugv") { toast(&app3, "该类型不支持搜索选择，请直接填写源 ID", true); return; }
                let sid_f = sid_s.clone(); let name_f = name_s.clone(); let hint_f = hint_s.clone();
                let fill: Rc<dyn Fn(&str, &str, &str)> = Rc::new(move |id: &str, nm: &str, extra: &str| { sid_f.set_text(id); name_f.set_text(nm); if !extra.is_empty() { hint_f.set_text(&format!("已选择：{}（{}）", nm, extra)); } });
                open_search_dialog(&app3, &kind, fill);
            });
        }
        {
            let hint_k = hint.clone(); let kind_k = kind_c.clone();
            kind_c.connect_changed(move |c| { let k = combo_val(c); hint_k.set_text(kind_hint(&k)); });
        }
    }
    sc_body.pack_start(&sec1, false, false, 0);
    // 过滤 section
    let (fc, fb) = card("过滤条件", "▽");
    let fg = Grid::new(); fg.set_column_spacing(12); fg.set_row_spacing(8);
    let kw = entry(&existing.as_ref().map(|s| s.keyword_filters.clone()).unwrap_or_default(), "多个关键词逗号分隔，标题需包含其一");
    let black = entry(&existing.as_ref().map(|s| s.blacklist_keywords.clone()).unwrap_or_default(), "标题包含则跳过");
    let white = entry(&existing.as_ref().map(|s| s.whitelist_keywords.clone()).unwrap_or_default(), "白名单关键词");
    let min_d = entry(&existing.as_ref().map(|s| s.min_duration.to_string()).unwrap_or_default(), "0 或不限");
    let max_d = entry(&existing.as_ref().map(|s| s.max_duration.to_string()).unwrap_or_default(), "0 或不限");
    let after = entry(&existing.as_ref().map(|s| s.published_after.clone()).unwrap_or_default(), "YYYY-MM-DD");
    let before = entry(&existing.as_ref().map(|s| s.published_before.clone()).unwrap_or_default(), "YYYY-MM-DD");
    let sel_v = entry(&existing.as_ref().map(|s| s.selected_videos.clone()).unwrap_or_default(), "仅同步这些 bvid，逗号/JSON 数组，留空为全部");
    let sel_s = entry(&existing.as_ref().map(|s| s.selected_seasons.clone()).unwrap_or_default(), "番剧仅下载这些季 ssid");
    let ctype = combo(&[("season", "合集 season"), ("series", "系列 series")], existing.as_ref().map(|s| if s.collection_type.is_empty() { "season" } else { s.collection_type.as_str() }).unwrap_or("season"));
    fg.attach(&field_row("包含关键词", &kw), 0, 0, 1, 1); fg.attach(&field_row("黑名单关键词", &black), 1, 0, 1, 1);
    fg.attach(&field_row("白名单关键词", &white), 0, 1, 1, 1); fg.attach(&field_row("合集类型", &ctype), 1, 1, 1, 1);
    fg.attach(&field_row("最短时长（秒）", &min_d), 0, 2, 1, 1); fg.attach(&field_row("最长时长（秒）", &max_d), 1, 2, 1, 1);
    fg.attach(&field_row("发布晚于", &after), 0, 3, 1, 1); fg.attach(&field_row("发布早于", &before), 1, 3, 1, 1);
    fg.attach(&field_row("仅同步指定视频", &sel_v), 0, 4, 1, 1); fg.attach(&field_row("番剧指定季度", &sel_s), 1, 4, 1, 1);
    fb.pack_start(&fg, false, false, 0);
    sc_body.pack_start(&fc, false, false, 0);
    // 选项 section
    let (oc, ob) = card("下载与同步选项", "⚙");
    let og = Grid::new(); og.set_column_spacing(16); og.set_row_spacing(8);
    let mut chk: HashMap<&'static str, gtk::CheckButton> = HashMap::new();
    let opts: [(&'static str, &'static str, bool); 12] = [
        ("download_danmaku", "下载弹幕并生成 ASS", true), ("download_subtitle", "下载字幕", true),
        ("audio_only", "仅下载音频", false), ("audio_only_m4a_only", "音频仅 M4A", false),
        ("flat_folder", "平铺目录", false), ("season_structure", "番剧按季分目录", true),
        ("download_charge_videos", "下载充电专享视频", false), ("use_dynamic_api", "UP 主使用动态 API 枚举", false),
        ("scan_deleted_videos", "扫描源侧已删除视频并清理", false), ("scan_deleted_once", "仅扫描一次（完成后复位）", false),
        ("collection_aggregate_enabled", "合集聚合", false), ("download_all_seasons", "番剧下载全部季度", false),
    ];
    for (i, (key, txt, def)) in opts.iter().enumerate() {
        let init = existing.as_ref().map(|s| match *key { "download_danmaku" => s.download_danmaku, "download_subtitle" => s.download_subtitle, "audio_only" => s.audio_only, "audio_only_m4a_only" => s.audio_only_m4a_only, "flat_folder" => s.flat_folder, "season_structure" => s.season_structure, "download_charge_videos" => s.download_charge_videos, "use_dynamic_api" => s.use_dynamic_api, "scan_deleted_videos" => s.scan_deleted_videos, "scan_deleted_once" => s.scan_deleted_once, "collection_aggregate_enabled" => s.collection_aggregate_enabled, "download_all_seasons" => s.download_all_seasons, _ => *def }).unwrap_or(*def);
        let c = gtk::CheckButton::with_label(txt); c.set_active(init); og.attach(&c, (i % 2) as i32, (i / 2) as i32, 1, 1); chk.insert(key, c);
    }
    ob.pack_start(&og, false, false, 0);
    let adv = vbox(6); let adv_lbl = label("AI 重命名与字幕（仅保存配置；AI 重命名/字幕未移植，同步时忽略）", "dim");
    let mut entries: HashMap<&'static str, Entry> = HashMap::new();
    let mut adv_grid = Grid::new(); adv_grid.set_column_spacing(12); adv_grid.set_row_spacing(8);
    for (i, (key, lab, placeholder)) in [("subtitle_language", "字幕语言", "zh-CN,en"), ("ai_subtitle_language", "AI 字幕语言", "zh-CN"), ("ai_rename_prompt", "AI 重命名提示词", ""), ("ai_rename_video_prompt", "AI 视频重命名提示词", ""), ("ai_rename_audio_prompt", "AI 音频重命名提示词", ""), ("filter_option", "过滤选项", "")].iter().enumerate() {
        let e = entry(&existing.as_ref().map(|s| match *key { "subtitle_language" => s.subtitle_language.clone(), "ai_subtitle_language" => s.ai_subtitle_language.clone(), "ai_rename_prompt" => s.ai_rename_prompt.clone(), "ai_rename_video_prompt" => s.ai_rename_video_prompt.clone(), "ai_rename_audio_prompt" => s.ai_rename_audio_prompt.clone(), "filter_option" => s.filter_option.clone(), _ => String::new() }).unwrap_or_else(|| if *key == "ai_subtitle_language" { "zh-CN".into() } else { String::new() }), placeholder);
        adv_grid.attach(&field_row(lab, &e), (i % 2) as i32, (i / 2) as i32, 1, 1); entries.insert(key, e);
    }
    let mut ai_chk = hbox(12);
    let mut ai_checks: HashMap<&'static str, gtk::CheckButton> = HashMap::new();
    for (key, txt) in [("ai_rename", "启用 AI 重命名"), ("ai_rename_enable_multi_page", "多P启用"), ("ai_rename_enable_collection", "合集启用"), ("ai_rename_enable_bangumi", "番剧启用"), ("ai_rename_rename_parent_dir", "重命名父目录"), ("download_ai_subtitle", "下载 AI 字幕"), ("generate_image_post_video", "视频后生成图片"), ("split_chapters_after_download", "下载后分割章节")] {
        let init = existing.as_ref().map(|s| match key { "ai_rename" => s.ai_rename, "ai_rename_enable_multi_page" => s.ai_rename_enable_multi_page, "ai_rename_enable_collection" => s.ai_rename_enable_collection, "ai_rename_enable_bangumi" => s.ai_rename_enable_bangumi, "ai_rename_rename_parent_dir" => s.ai_rename_rename_parent_dir, "download_ai_subtitle" => s.download_ai_subtitle, "generate_image_post_video" => s.generate_image_post_video, "split_chapters_after_download" => s.split_chapters_after_download, _ => false }).unwrap_or(false);
        let c = gtk::CheckButton::with_label(txt); c.set_active(init); ai_checks.insert(key, c);
    }
    let agrid = Grid::new(); agrid.set_column_spacing(14); agrid.set_row_spacing(6);
    for (i, (_, c)) in ai_checks.iter().enumerate() { agrid.attach(c, (i % 3) as i32, (i / 3) as i32, 1, 1); }
    adv.pack_start(&adv_lbl, false, false, 0); adv.pack_start(&adv_grid, false, false, 0); adv.pack_start(&agrid, false, false, 0);
    ob.pack_start(&adv, false, false, 0);
    sc_body.pack_start(&oc, false, false, 0);
    body.pack_start(&scrolled(&sc_body, true), true, true, 0);
    let foot = hbox(8); foot.pack_start(&enabled, false, false, 0); foot.pack_end(&btn("保存", ""), false, false, 0); foot.pack_end(&btn("取消", "ghost"), false, false, 0);
    body.pack_start(&foot, false, false, 0);
    // wire cancel/save
    {
        let w = win.clone(); let cancelb = foot.children().into_iter().filter_map(|c| c.downcast::<Button>().ok()).find(|b| b.label().as_deref() == Some("取消")).unwrap(); cancelb.connect_clicked(move |_| w.close());
    }
    let form = Rc::new(SourceForm { kind_c, sid, name, cloud, enabled, hint, kw, black, white, min_d, max_d, after, before, selected_videos: sel_v, selected_seasons: sel_s, collection_type: ctype, chk, entries });
    let ai_checks_rc = Rc::new(ai_checks);
    // unused field fix
    let _ = form.hint.text();
    {
        let app2 = app.clone(); let w = win.clone(); let form = form.clone(); let ai = ai_checks_rc.clone(); let ex = existing.clone();
        let saveb = foot.children().into_iter().filter_map(|c| c.downcast::<Button>().ok()).find(|b| b.label().as_deref() == Some("保存")).unwrap();
        saveb.connect_clicked(move |_| {
            let kind = combo_val(&form.kind_c); let nm = form.name.text().trim().to_string(); let sid_txt = form.sid.text().trim().to_string();
            if nm.is_empty() { toast(&app2, "请填写源名称（可点击「获取名称」自动获取）", true); return; }
            if kind != "watch_later" && sid_txt.is_empty() { toast(&app2, "请填写源 ID 或链接", true); return; }
            if kind == "collection" && parse_collection_id_pub(&sid_txt).is_err() { toast(&app2, "合集源请填写 mid:sid 或包含 mid 与 sid 的合集链接", true); return; }
            let parse_i64 = |e: &Entry| e.text().trim().parse::<i64>().unwrap_or(0);
            let mut saved_id = 0u64; let mut move_item: Option<(SourceMove, u64)> = None;
            let res: Result<(), String> = (|| {
                let mut st = app2.ctx.state.lock().map_err(|_| "状态锁失败".to_string())?;
                let mut s = ex.clone().unwrap_or_else(|| { let id = st.new_id(); saved_id = id; Source::new(id, &kind, &nm, &sid_txt) });
                if ex.is_some() { saved_id = s.id; }
                s.kind = kind.clone(); s.name = nm.clone(); s.source_id = sid_txt.clone(); s.cloud_dir = form.cloud.text().trim().to_string();
                s.enabled = form.enabled.is_active();
                s.keyword_filters = form.kw.text().trim().into(); s.blacklist_keywords = form.black.text().trim().into(); s.whitelist_keywords = form.white.text().trim().into();
                s.min_duration = parse_i64(&form.min_d); s.max_duration = parse_i64(&form.max_d); s.published_after = form.after.text().trim().into(); s.published_before = form.before.text().trim().into();
                s.selected_videos = form.selected_videos.text().trim().into(); s.selected_seasons = form.selected_seasons.text().trim().into(); s.collection_type = combo_val(&form.collection_type);
                s.download_danmaku = form.chk["download_danmaku"].is_active(); s.download_subtitle = form.chk["download_subtitle"].is_active(); s.audio_only = form.chk["audio_only"].is_active(); s.audio_only_m4a_only = form.chk["audio_only_m4a_only"].is_active();
                s.flat_folder = form.chk["flat_folder"].is_active(); s.season_structure = form.chk["season_structure"].is_active(); s.download_charge_videos = form.chk["download_charge_videos"].is_active(); s.use_dynamic_api = form.chk["use_dynamic_api"].is_active();
                s.scan_deleted_videos = form.chk["scan_deleted_videos"].is_active(); s.scan_deleted_once = form.chk["scan_deleted_once"].is_active(); s.collection_aggregate_enabled = form.chk["collection_aggregate_enabled"].is_active(); s.download_all_seasons = form.chk["download_all_seasons"].is_active();
                for (k, e) in &form.entries { let v = e.text().trim().to_string(); match *k { "subtitle_language" => s.subtitle_language = v, "ai_subtitle_language" => s.ai_subtitle_language = v, "ai_rename_prompt" => s.ai_rename_prompt = v, "ai_rename_video_prompt" => s.ai_rename_video_prompt = v, "ai_rename_audio_prompt" => s.ai_rename_audio_prompt = v, "filter_option" => s.filter_option = v, _ => {} } }
                s.ai_rename = ai["ai_rename"].is_active(); s.ai_rename_enable_multi_page = ai["ai_rename_enable_multi_page"].is_active(); s.ai_rename_enable_collection = ai["ai_rename_enable_collection"].is_active(); s.ai_rename_enable_bangumi = ai["ai_rename_enable_bangumi"].is_active(); s.ai_rename_rename_parent_dir = ai["ai_rename_rename_parent_dir"].is_active(); s.download_ai_subtitle = ai["download_ai_subtitle"].is_active(); s.generate_image_post_video = ai["generate_image_post_video"].is_active(); s.split_chapters_after_download = ai["split_chapters_after_download"].is_active();
                let now = now_str();
                if let Some(old) = &ex {
                    let old_rel = old.rel_dir(&st.settings); let mut tmp = s.clone(); tmp.cloud_dir = old.cloud_dir.clone(); let maybe_new = tmp.rel_dir(&st.settings);
                    let _ = old_rel; s.updated_at = now.clone();
                    if let Some(slot) = st.sources.iter_mut().find(|x| x.id == s.id) { *slot = s.clone(); } else { st.sources.push(s.clone()); }
                    // 真实新目录：把 cloud_dir 设为用户填写（可为空）；比较生效目录
                    let new_eff = s.rel_dir(&st.settings);
                    if new_eff != old_rel { let id = st.new_id(); move_item = Some((SourceMove { id, source_id: s.id, name: s.name.clone(), old_rel_dir: old_rel, new_rel_dir: new_eff.clone(), created_at: now.clone(), updated_at: now.clone() }, s.id)); }
                    let _ = maybe_new;
                } else {
                    st.sources.push(s.clone());
                }
                if let Some((mv, _)) = &move_item { st.queues.source_moves.push(mv.clone()); }
                save_state(&st)
            })();
            let _ = saved_id;
            match res { Ok(()) => { w.close(); app2.ctx.save(); toast(&app2, if is_edit { "视频源已更新" } else { "视频源已添加" }, false); app2.render_all(); }, Err(e) => toast(&app2, &format!("保存失败: {}", e), true) }
        });
    }
    win.show_all();
}
fn parse_collection_id_pub(s: &str) -> Result<(String, String), ()> { crate::ui::parse_collection_id_pub2(s).map_err(|_| ()) }
pub fn parse_collection_id_pub2(s: &str) -> Result<(String, String), String> {
    let mid = regex::Regex::new(r"space\.bilibili\.com/(\d+)").unwrap().captures(s).or_else(|| regex::Regex::new(r"^(\d+)[:,]").unwrap().captures(s)).map(|c| c[1].to_string());
    let sid = regex::Regex::new(r"[?&]sid=(\d+)").unwrap().captures(s).or_else(|| regex::Regex::new(r"/lists/(\d+)").unwrap().captures(s)).or_else(|| regex::Regex::new(r"season_id=(\d+)").unwrap().captures(s)).map(|c| c[1].to_string());
    match (mid, sid) { (Some(m), Some(x)) => Ok((m, x)), _ => Err("合集请填写 mid:sid 或含 mid 和 sid 的合集链接".into()) }
}

fn open_search_dialog(app: &Rc<App>, kind: &str, fill: Rc<dyn Fn(&str, &str, &str)>) {
    let win = dialog_window(app, "搜索 B 站", 700, 580);
    let (_root, body) = dialog_shell(&win, match kind { "submission" => "搜索 B 站 UP 主", "favorite" => "搜索 UP 主 → 选择收藏夹", "collection" => "搜索 UP 主 → 选择合集 / 系列", "pugv" => "搜索 UP 主 → 选择课程", "bangumi" => "搜索番剧", _ => "搜索 B 站" });
    let row = hbox(8); let kw = entry("", if kind == "bangumi" { "输入番剧名称" } else { "输入 UP 主名称或关键词" }); let sb = btn("搜索", ""); row.pack_start(&kw, true, true, 0); row.pack_start(&sb, false, false, 0);
    body.pack_start(&row, false, false, 0);
    let status = label("输入关键词后点击搜索", "muted"); body.pack_start(&status, false, false, 0);
    let listbox = vbox(6); let scw = scrolled(&listbox, true); body.pack_start(&scw, true, true, 0);
    let kind_s = kind.to_string(); let fill_rc = fill.clone(); let app2 = app.clone();
    let do_search = Rc::new(move |keyword: String| {
        clear(&listbox);
        if keyword.trim().is_empty() { status.set_text("请输入关键词"); return; }
        status.set_text("搜索中…");
        let bili = source_client(&app2);
        let sk = if kind_s == "bangumi" { "bangumi" } else { "user" };
        match bili.search(sk, &keyword, 1, 15) {
            Ok(items) => {
                if items.is_empty() { status.set_text("没有找到结果"); return; }
                status.set_text(&format!("找到 {} 个结果，点击「选择」继续", items.len()));
                for it in items {
                    let r = vbox(4); sc(&r, "list-row"); r.pack_start(&label(&it.name, "video-title"), false, false, 0);
                    if !it.sub.is_empty() { r.pack_start(&label(&it.sub, "dim"), false, false, 0); }
                    let sel = btn("选择", "small"); let id = it.id.clone(); let nm = it.name.clone(); let k = kind_s.clone(); let st3 = status.clone(); let lst = listbox.clone(); let f = fill_rc.clone(); let app3 = app2.clone();
                    sel.connect_clicked(move |_| {
                        match k.as_str() {
                            "submission" | "bangumi" => { f(&id, &nm, ""); if let Some(w) = lst.ancestor(gtk::Window::static_type()).and_then(|w| w.downcast::<Window>().ok()) { w.close(); } }
                            "favorite" => { let bili = source_client(&app3); match bili.get_favs(&id) { Ok(list) => { if list.is_empty() { st3.set_text("该 UP 主没有公开收藏夹"); return; } clear(&lst); st3.set_text(&format!("{} 的收藏夹（{} 个）", nm, list.len())); for fv in list { let rr = hbox(8); sc(&rr, "list-row"); let vv = vbox(2); vv.set_hexpand(true); vv.pack_start(&label(&fv.name, "video-title"), false, false, 0); vv.pack_start(&label(&format!("ID {} · {} 个视频{}", fv.id, fv.count, if fv.up_name.is_empty() { String::new() } else { format!(" · {}", fv.up_name) }), "dim"), false, false, 0); rr.pack_start(&vv, true, true, 0); let pb = btn("选择", "small"); let f2 = f.clone(); let fid = fv.id.clone(); let fname = fv.name.clone(); let lst2 = lst.clone(); pb.connect_clicked(move |_| { f2(&fid, &fname, ""); if let Some(w) = lst2.ancestor(gtk::Window::static_type()).and_then(|w| w.downcast::<Window>().ok()) { w.close(); } }); rr.pack_end(&pb, false, false, 0); lst.pack_start(&rr, false, false, 0); } lst.show_all(); }, Err(e) => st3.set_text(&format!("获取收藏夹失败: {}", e)) } }
                            "collection" => { let bili = source_client(&app3); match bili.get_collections(&id) { Ok(list) => { if list.is_empty() { st3.set_text("该 UP 主没有公开合集"); return; } clear(&lst); st3.set_text(&format!("{} 的合集（{} 个）", nm, list.len())); for col in list { let rr = hbox(8); sc(&rr, "list-row"); let vv = vbox(2); vv.set_hexpand(true); vv.pack_start(&label(&col.name, "video-title"), false, false, 0); vv.pack_start(&label(&format!("ID {}:{} · {} 个 · 类型 {}", col.mid, col.id, col.count, if col.coll_type.is_empty() { "season" } else { &col.coll_type }), "dim"), false, false, 0); rr.pack_start(&vv, true, true, 0); let pb = btn("选择", "small"); let f2 = f.clone(); let last_mid = id.clone(); let cid = col.id.clone(); let cname = col.name.clone(); let ctype = col.coll_type.clone(); let lst2 = lst.clone(); pb.connect_clicked(move |_| { f2(&format!("{}:{}", last_mid, cid), &cname, &ctype); if let Some(w) = lst2.ancestor(gtk::Window::static_type()).and_then(|w| w.downcast::<Window>().ok()) { w.close(); } }); rr.pack_end(&pb, false, false, 0); lst.pack_start(&rr, false, false, 0); } lst.show_all(); }, Err(e) => st3.set_text(&format!("获取合集失败: {}", e)) } }
                            "pugv" => { let bili = source_client(&app3); match bili.get_pugv_courses(&id) { Ok(list) => { if list.is_empty() { st3.set_text("该 UP 主没有公开课程"); return; } clear(&lst); st3.set_text(&format!("{} 的课程（{} 个）", nm, list.len())); for c in list { let rr = hbox(8); sc(&rr, "list-row"); let vv = vbox(2); vv.set_hexpand(true); vv.pack_start(&label(&c.title, "video-title"), false, false, 0); vv.pack_start(&label(&format!("season_id {} · {} 集", c.season_id, c.episode_count), "dim"), false, false, 0); rr.pack_start(&vv, true, true, 0); let pb = btn("选择", "small"); let f2 = f.clone(); let sid = c.season_id.clone(); let ttl = c.title.clone(); let lst2 = lst.clone(); pb.connect_clicked(move |_| { f2(&sid, &ttl, ""); if let Some(w) = lst2.ancestor(gtk::Window::static_type()).and_then(|w| w.downcast::<Window>().ok()) { w.close(); } }); rr.pack_end(&pb, false, false, 0); lst.pack_start(&rr, false, false, 0); } lst.show_all(); }, Err(e) => st3.set_text(&format!("获取课程失败: {}", e)) } }
                            _ => {}
                        }
                    });
                    r.pack_end(&sel, false, false, 0);
                    listbox.pack_start(&r, false, false, 0);
                }
                listbox.show_all();
            }
            Err(e) => status.set_text(&format!("搜索失败: {}", e)),
        }
    });
    let ds2 = do_search.clone(); let kw_a = kw.clone(); sb.connect_clicked(move |_| ds2(kw_a.text().trim().to_string()));
    let kw2 = kw.clone(); kw.connect_activate(move |_| do_search(kw2.text().trim().to_string()));
    win.show_all();
}

fn open_batch_add_dialog(app: &Rc<App>) {
    let win = dialog_window(app, "批量添加视频源", 620, 520);
    let (_root, body) = dialog_shell(&win, "批量添加视频源");
    let tip = wrap_label("每行一个视频源，格式：类型,源ID,名称（逗号 / 制表符分隔，名称可留空自动获取）。\n类型：submission / favorite / collection / bangumi / watch_later / pugv / youtube / douyin / tiktok / manga\n示例：\nsubmission,2,哔哩哔哩\nbangumi,ss33050,番剧名称\nfavorite,123456,我的收藏夹", "muted");
    body.pack_start(&tip, false, false, 0);
    let tv = textview("", 560, 280); let sw = scrolled(&tv, true); body.pack_start(&sw, true, true, 0);
    let row = hbox(8); let w = win.clone(); let cancel = btn("取消", "ghost"); { let w2 = w.clone(); cancel.connect_clicked(move |_| w2.close()); } row.pack_end(&cancel, false, false, 0);
    let ok = btn("添加", ""); row.pack_end(&ok, false, false, 0); body.pack_start(&row, false, false, 0);
    let app2 = app.clone(); let w3 = win.clone();
    ok.connect_clicked(move |_| {
        let text = entry_text(&tv);
        let bili = source_client(&app2);
        let (mut okn, mut errn) = (0, 0);
        if let Ok(mut st) = app2.ctx.state.lock() {
            for line in text.lines() {
                let line = line.trim(); if line.is_empty() || line.starts_with('#') { continue; }
                let parts: Vec<&str> = line.split(|c| c == ',' || c == '\t' || c == '，').map(|s| s.trim()).collect();
                if parts.len() < 2 || parts[0].is_empty() || parts[1].is_empty() { errn += 1; continue; }
                let kind = parts[0]; let sid_v = parts[1]; let mut nm = parts.get(2).map(|s| s.to_string()).unwrap_or_default();
                if !source_kinds().iter().any(|(k, _)| *k == kind) { errn += 1; continue; }
                if nm.is_empty() {
                    if kind == "watch_later" { nm = "稍后再看".into(); }
                    else if matches!(kind, "youtube" | "douyin" | "tiktok" | "manga") { nm = format!("{} {}", kind, sid_v); }
                    else { nm = bili.resolve_source_name(kind, sid_v).unwrap_or_else(|_| format!("{} {}", kind, sid_v)); }
                }
                let id = st.new_id(); let s = Source::new(id, kind, &nm, sid_v); st.sources.push(s); okn += 1;
            }
            let _ = save_state(&st);
        }
        w3.close(); app2.ctx.save(); toast(&app2, &format!("批量添加完成：成功 {} 个，失败 {} 行", okn, errn), errn > 0); app2.render_all();
    });
    win.show_all();
}

// ======================= 任务队列 =======================
impl App {
    fn render_queue(self: &Rc<Self>) {
        let st = self.ctx.state.lock().map(|s| s.clone()).unwrap_or_default();
        let running = self.ctx.is_running();
        let (head, actions) = page_head("任务队列", "查看同步进度、任务记录与待处理队列");
        if running {
            let cb = btn("■ 取消同步", "danger"); let app = self.clone(); cb.connect_clicked(move |_| { app.ctx.cancel.store(true, std::sync::atomic::Ordering::SeqCst); toast(&app, "已请求取消，将在当前视频处理完成后停止", false); app.render_all(); }); actions.pack_end(&cb, false, false, 0);
        } else {
            let sb = btn("▶ 立即同步", ""); let app = self.clone(); sb.connect_clicked(move |_| match engine::trigger_sync(&app.ctx, "manual") { Ok(id) => { toast(&app, &format!("已开始同步任务 #{}", id), false); app.render_all(); }, Err(e) => toast(&app, &e, true) }); actions.pack_end(&sb, false, false, 0);
        }
        self.content.pack_start(&head, false, false, 0);
        // 进度卡
        let (pc, pb) = card("当前同步进度", "◷");
        if let Some(j) = st.jobs.last() {
            let row = hbox(8); row.pack_start(&job_badge(&j.status), false, false, 0); row.pack_start(&label(&format!("任务 #{} · {}", j.id, j.trigger), "video-title"), false, false, 0); row.pack_end(&label(&j.started_at, "dim mono"), false, false, 0); pb.pack_start(&row, false, false, 0);
            pb.pack_start(&label(&j.progress_text, "muted"), false, false, 0);
            let bar = ProgressBar::new(); bar.set_show_text(false); bar.set_hexpand(true);
            let frac = if j.progress_total > 0 { (j.progress_current as f64 / j.progress_total as f64).clamp(0.0, 1.0) } else if j.status == "running" { 0.05 } else if j.status == "success" { 1.0 } else { 0.0 };
            bar.set_fraction(frac); pb.pack_start(&bar, false, false, 0);
            let srow = hbox(8); srow.pack_start(&label(&format!("进度：{}/{}", j.progress_current, j.progress_total), "dim"), false, false, 0); srow.pack_end(&label(&format!("结果：{}", j.summary_text()), "muted"), false, false, 0); pb.pack_start(&srow, false, false, 0);
            if !j.error.is_empty() { pb.pack_start(&label(&format!("错误：{}", j.error), "bad"), false, false, 0); }
        } else { pb.pack_start(&label("暂无同步任务。点击右上角「立即同步」开始一次同步。", "muted"), false, false, 4); }
        self.content.pack_start(&pc, false, false, 0);
        // 任务记录表
        let (tc, tb) = card("任务记录", "☰");
        if st.jobs.is_empty() { tb.pack_start(&label("暂无任务记录", "muted"), false, false, 0); }
        else {
            let grid = Grid::new(); grid.set_column_spacing(12); grid.set_row_spacing(7);
            for (c, h) in ["ID", "状态", "触发", "开始时间", "结束时间", "结果", "操作"].iter().enumerate() { grid.attach(&label(h, "field-label"), c as i32, 0, 1, 1); }
            for (ri, j) in st.jobs.iter().rev().take(12).enumerate() {
                let r = (ri + 1) as i32;
                grid.attach(&label(&format!("#{}", j.id), "mono"), 0, r, 1, 1); grid.attach(&job_badge(&j.status), 1, r, 1, 1);
                grid.attach(&label(&j.trigger, "muted"), 2, r, 1, 1); grid.attach(&label(if j.started_at.is_empty() { "-" } else { &j.started_at }, "dim"), 3, r, 1, 1);
                grid.attach(&label(if j.finished_at.is_empty() { "-" } else { &j.finished_at }, "dim"), 4, r, 1, 1);
                let sum = label(&j.summary_text(), "muted"); sum.set_max_width_chars(30); sum.set_ellipsize(gtk::pango::EllipsizeMode::End); grid.attach(&sum, 5, r, 1, 1);
                let lb = btn("日志", "ghost small"); { let app = self.clone(); let jj = j.clone(); lb.connect_clicked(move |_| open_job_logs_dialog(&app, &jj)); } grid.attach(&lb, 6, r, 1, 1);
            }
            tb.pack_start(&grid, false, false, 0);
        }
        self.content.pack_start(&tc, false, false, 0);
        // 待处理队列
        let cols = hbox(14); cols.set_homogeneous(true);
        let left = vbox(14);
        let (dc, db) = card(&format!("待删除视频（{}）", st.queues.deletions.len()), "🗑");
        if st.queues.deletions.is_empty() { db.pack_start(&label("队列为空", "muted"), false, false, 2); }
        for it in st.queues.deletions.iter().rev().take(12) { let r = hbox(8); sc(&r, "list-row"); let nm = label(&it.title, ""); nm.set_hexpand(true); nm.set_ellipsize(gtk::pango::EllipsizeMode::End); r.pack_start(&nm, true, true, 0); r.pack_start(&label(&it.video_key, "dim mono"), false, false, 0); r.pack_end(&label(&it.created_at, "dim"), false, false, 0); db.pack_start(&r, false, false, 0); }
        if st.queues.deletions.len() > 12 { db.pack_start(&label(&format!("… 以及另外 {} 条", st.queues.deletions.len() - 12), "dim"), false, false, 0); }
        left.pack_start(&dc, false, true, 0);
        let (mc, mb) = card(&format!("待刷新弹幕（{}）", st.queues.danmaku.len()), "弹");
        if st.queues.danmaku.is_empty() { mb.pack_start(&label("队列为空", "muted"), false, false, 2); }
        for it in st.queues.danmaku.iter().rev().take(12) { let r = hbox(8); sc(&r, "list-row"); let nm = label(&it.title, ""); nm.set_hexpand(true); nm.set_ellipsize(gtk::pango::EllipsizeMode::End); r.pack_start(&nm, true, true, 0); r.pack_end(&label(&it.bvid, "dim mono"), false, false, 0); mb.pack_start(&r, false, false, 0); }
        left.pack_start(&mc, false, true, 0);
        let (smc, smb) = card(&format!("待迁移源目录（{}）", st.queues.source_moves.len()), "⇄");
        if st.queues.source_moves.is_empty() { smb.pack_start(&label("队列为空", "muted"), false, false, 2); }
        for it in st.queues.source_moves.iter().rev().take(8) { let r = vbox(1); sc(&r, "list-row"); r.pack_start(&label(&it.name, "video-title"), false, false, 0); r.pack_start(&label(&format!("{} → {}", it.old_rel_dir, it.new_rel_dir), "dim mono"), false, false, 0); smb.pack_start(&r, false, false, 0); }
        if !st.queues.source_moves.is_empty() { smb.pack_start(&label("原生版未移植云盘 /file/move；同步时会记录警告并跳过，请手动整理或重新同步。", "dim"), false, false, 0); }
        left.pack_start(&smc, false, true, 0);
        cols.pack_start(&left, true, true, 0);
        // 下载任务
        let (dlc, dlb) = card(&format!("下载任务（{}）", st.queues.download_tasks.len()), "↓");
        let top = hbox(6);
        let clr = btn("清空已完成记录", "ghost small");
        { let app = self.clone(); clr.connect_clicked(move |_| { if let Ok(mut st) = app.ctx.state.lock() { let before = st.queues.download_tasks.len(); st.queues.download_tasks.retain(|t| t.status == "running" || t.status == "pending"); let n = before - st.queues.download_tasks.len(); let _ = save_state(&st); toast(&app, &format!("已清空 {} 条已完成下载记录", n), false); } app.ctx.save(); app.render_all(); }); }
        top.pack_end(&clr, false, false, 0); dlb.pack_start(&top, false, false, 0);
        if st.queues.download_tasks.is_empty() { dlb.pack_start(&label("暂无下载任务记录", "muted"), false, false, 2); }
        for t in st.queues.download_tasks.iter().rev().take(30) {
            let r = vbox(3); sc(&r, "list-row"); let row = hbox(6);
            let bcls = match t.status.as_str() { "success" => "ok", "failed" => "bad", "running" => "info", _ => "warn" };
            row.pack_start(&badge(match t.status.as_str() { "success" => "完成", "failed" => "失败", "running" => "运行中", "pending" => "排队", _ => &t.status }, bcls), false, false, 0);
            row.pack_start(&label(&t.source_name, "tag"), false, false, 0); let tt = label(&t.title, "video-title"); tt.set_hexpand(true); tt.set_ellipsize(gtk::pango::EllipsizeMode::End); row.pack_start(&tt, true, true, 0);
            row.pack_end(&label(&t.updated_at, "dim"), false, false, 0); r.pack_start(&row, false, false, 0);
            if !t.error.is_empty() { let e = wrap_label(&format!("{} · {}", t.bvid, t.error), "bad"); r.pack_start(&e, false, false, 0); }
            dlb.pack_start(&r, false, false, 0);
        }
        cols.pack_start(&dlc, true, true, 0);
        self.content.pack_start(&cols, false, false, 0);
    }
}
fn open_job_logs_dialog(app: &Rc<App>, j: &Job) {
    let win = dialog_window(app, "任务日志", 760, 560);
    let (_root, body) = dialog_shell(&win, &format!("任务 #{} 日志", j.id));
    let st = app.ctx.state.lock().map(|s| s.clone()).unwrap_or_default();
    let mut lines: Vec<String> = st.logs.iter().filter(|l| l.job_id == Some(j.id)).map(|l| format!("{} [{}] {}", l.created_at, l.level.to_uppercase(), l.message)).collect();
    if lines.is_empty() { let f = logs_dir().join(format!("job-{}.log", j.id)); if let Ok(t) = std::fs::read_to_string(f) { lines.push(t); } }
    if lines.is_empty() { lines.push("该任务暂无日志。".into()); }
    body.pack_start(&wrap_label(&format!("状态：{} · 触发：{} · 结果：{}", j.status_label(), j.trigger, j.summary_text()), "muted"), false, false, 0);
    let tv = textview(&lines.join("\n"), 700, 380); tv.set_editable(false); tv.set_monospace(true);
    body.pack_start(&scrolled(&tv, true), true, true, 0);
    let row = hbox(8); let w = win.clone(); let close = btn("关闭", "ghost"); { let w2 = w.clone(); close.connect_clicked(move |_| w2.close()); } row.pack_end(&close, false, false, 0);
    let copy = btn("复制全部", "outline"); let tv2 = tv.clone(); let app2 = app.clone();
    copy.connect_clicked(move |_| { { let d = gtk::Clipboard::get(&gdk::SELECTION_CLIPBOARD); let t = entry_text_pub(&tv2); d.set_text(&t); toast(&app2, "已复制到剪贴板", false); } });
    row.pack_end(&copy, false, false, 0);
    let ex = btn("导出该任务日志", "outline"); let app3 = app.clone(); let jj = j.clone(); let tv3 = tv.clone();
    ex.connect_clicked(move |_| { let dlg = gtk::FileChooserDialog::new(Some("导出任务日志"), Some(&app3.window), gtk::FileChooserAction::Save); dlg.set_current_name(&format!("job-{}.log", jj.id)); dlg.add_button("取消", gtk::ResponseType::Cancel); dlg.add_button("保存", gtk::ResponseType::Accept);
        let a2 = app3.clone(); let tv4 = tv3.clone(); dlg.connect_response(move |d, resp| { if resp == gtk::ResponseType::Accept { if let Some(p) = d.filename() { let p = PathBuf::from(p); let txt = entry_text_pub(&tv4); match std::fs::write(&p, txt) { Ok(_) => toast(&a2, &format!("已导出日志到 {}", p.display()), false), Err(e) => toast(&a2, &format!("导出失败: {}", e), true) } } } d.close(); }); dlg.show_all(); });
    row.pack_start(&ex, false, false, 0);
    body.pack_start(&row, false, false, 0);
    win.show_all();
}
pub fn entry_text_pub(tv: &TextView) -> String { entry_text(tv) }

fn export_logs(app: &Rc<App>) {
    let dlg = gtk::FileChooserDialog::new(Some("导出日志"), Some(&app.window), gtk::FileChooserAction::Save);
    dlg.set_current_name(&format!("bili-sync-logs-{}.csv", today_ymd()));
    dlg.add_button("取消", gtk::ResponseType::Cancel); dlg.add_button("保存", gtk::ResponseType::Accept);
    let app2 = app.clone();
    dlg.connect_response(move |d, resp| {
        if resp == gtk::ResponseType::Accept { if let Some(p) = d.filename() { let p = PathBuf::from(p);
            let st = app2.ctx.state.lock().map(|s| s.clone()).unwrap_or_default();
            let esc = |s: &str| format!("\"{}\"", s.replace('"', "\"\""));
            let mut out = String::from("\u{FEFF}时间,级别,来源,消息(Double quote for escaping)\n");
            for l in &st.logs { out.push_str(&format!("{},{},{},{}\n", esc(&l.created_at), esc(&l.level), esc(&l.target), esc(&l.message))); }
            match std::fs::write(&p, out) { Ok(_) => toast(&app2, &format!("已导出 {} 条日志到 {}", st.logs.len(), p.display()), false), Err(e) => toast(&app2, &format!("导出失败: {}", e), true) }
        } }
        d.close();
    });
    dlg.show_all();
}

// ======================= 设置 =======================
fn reload_css(app: &Rc<App>) {
    let dark = { let st = app.ctx.state.lock().map(|s| s.clone()).unwrap_or_default(); crate::theme::is_dark(&st.s("theme")) };
    if let Err(e) = app.css_provider.load_from_data(crate::theme::css(dark).as_bytes()) { eprintln!("CSS reload error: {}", e); }
}
fn settings_field_widget(f: &FieldDef, st: &AppState) -> (gtk::Widget, Rc<dyn Fn() -> Value>) {
    let cur = st.settings.get(&f.key).cloned().unwrap_or_else(|| Value::String(String::new()));
    if f.kind == "bool" {
        let c = gtk::CheckButton::with_label(&f.label); c.set_active(bval(&cur));
        let c2 = c.clone(); (c.upcast(), Rc::new(move || Value::Bool(c2.is_active())))
    } else if let Some(opts) = f.kind.strip_prefix("select:") {
        let items: Vec<&str> = opts.split(',').map(|s| s.trim()).filter(|s| !s.is_empty()).collect();
        let c = ComboBoxText::new(); for o in &items { c.append(Some(o), o); }
        let mut active = sval(&cur); if active.is_empty() || !items.contains(&active.as_str()) { active = items.first().map(|s| s.to_string()).unwrap_or_default(); }
        c.set_active_id(Some(&active));
        let c2 = c.clone(); (field_row(&f.label, &c).upcast(), Rc::new(move || Value::String(combo_val(&c2))))
    } else if f.kind == "number" {
        let txt = match &cur { Value::Number(n) => n.as_i64().map(|i| i.to_string()).unwrap_or_else(|| n.to_string()), Value::String(s) => s.clone(), _ => String::new() };
        let e = entry(&txt, "数字"); let old = cur.clone(); let e2 = e.clone();
        (field_row(&f.label, &e).upcast(), Rc::new(move || { let t = e2.text().trim().to_string(); if let Ok(n) = t.parse::<f64>() { if n.fract() == 0.0 { Value::from(n as i64) } else { Value::from(n) } } else { old.clone() } }))
    } else if f.kind == "password" {
        let e = entry(&sval(&cur), "未设置"); e.set_visibility(false); let e2 = e.clone();
        let row = hbox(6); row.pack_start(&e, true, true, 0);
        let tg = btn("显示", "ghost small"); let e3 = e.clone(); tg.connect_clicked(move |b| { let vis = !gtk::prelude::WidgetExt::is_visible(&e3); e3.set_visibility(vis); b.set_label(if vis { "隐藏" } else { "显示" }); }); row.pack_end(&tg, false, false, 0);
        let e4 = e.clone(); (field_row(&f.label, &row).upcast(), Rc::new(move || Value::String(e4.text().to_string())))
    } else if f.kind == "textarea" {
        let tv = textview(&sval(&cur), 600, 78); tv.set_hexpand(true); let tv2 = tv.clone();
        let boxw = vbox(4); boxw.pack_start(&label(&f.label, "field-label"), false, false, 0); boxw.pack_start(&scrolled(&tv, false), false, false, 0);
        (boxw.upcast(), Rc::new(move || Value::String(entry_text_pub(&tv2))))
    } else {
        let e = entry(&sval(&cur), &f.label); let e2 = e.clone();
        (field_row(&f.label, &e).upcast(), Rc::new(move || Value::String(e2.text().to_string())))
    }
}

impl App {
    fn render_settings(self: &Rc<Self>) {
        let st = self.ctx.state.lock().map(|s| s.clone()).unwrap_or_default();
        let schema = schema();
        let dark = crate::theme::is_dark(&st.s("theme"));
        let (head, actions) = page_head("设置", &format!("共 {} 组 {} 项设置 · 配置保存在本地 state.json", schema.len(), schema.iter().map(|g| g.fields.len()).sum::<usize>()));
        let tb = btn(if dark { "☀ 切换浅色主题" } else { "☾ 切换深色主题" }, "ghost");
        { let app = self.clone(); let was_dark = dark; tb.connect_clicked(move |_| {
            if let Ok(mut st) = app.ctx.state.lock() { st.settings.insert("theme".into(), Value::String(if was_dark { "light".into() } else { "dark".into() })); let _ = save_state(&st); }
            reload_css(&app); app.ctx.save(); toast(&app, if was_dark { "已切换为浅色主题" } else { "已切换为深色主题" }, false); app.render_all();
        }); }
        actions.pack_end(&tb, false, false, 0);
        self.content.pack_start(&head, false, false, 0);
        // 搜索栏
        let sbar = hbox(8); sc(&sbar, "card");
        let se = entry(&self.settings_search.borrow(), "搜索设置项名称或键名（跨全部分组）…"); let sbb = btn("搜索", ""); let cbb = btn("清空", "ghost");
        sbar.pack_start(&se, true, true, 0); sbar.pack_start(&sbb, false, false, 0); sbar.pack_start(&cbb, false, false, 0);
        { let app_a = self.clone(); let se2 = se.clone(); let go = move || { *app_a.settings_search.borrow_mut() = se2.text().trim().to_string(); app_a.render_all(); };
            sbb.connect_clicked(move |_| go()); let app_b = self.clone(); let se3 = se.clone(); se.connect_activate(move |_| { *app_b.settings_search.borrow_mut() = se3.text().trim().to_string(); app_b.render_all(); });
            let app2 = self.clone(); cbb.connect_clicked(move |_| { *app2.settings_search.borrow_mut() = String::new(); app2.render_all(); }); }
        self.content.pack_start(&sbar, false, false, 0);
        let cols = hbox(14); cols.set_margin_top(2);
        // 左侧分组导航
        let nav = vbox(3); sc(&nav, "card"); nav.set_size_request(220, -1);
        nav.pack_start(&label("设置分组", "card-title"), false, false, 2);
        let gid = { let cur = self.settings_group.borrow().clone(); if schema.iter().any(|g| g.id == cur) { cur } else { schema.first().map(|g| g.id.clone()).unwrap_or_default() } };
        for g in &schema {
            let b = Button::new(); sc(&b, "set-nav-item"); let h = hbox(8); h.pack_start(&label(&nice_ico(&g.ico), "nav-ico"), false, false, 0); h.pack_start(&label(&g.name, ""), true, true, 0);
            if !g.fields.is_empty() { h.pack_end(&label(&g.fields.len().to_string(), "dim"), false, false, 0); } b.add(&h); b.set_halign(gtk::Align::Fill);
            if g.id == gid && self.settings_search.borrow().is_empty() { sc(&b, "active"); }
            let app = self.clone(); let id2 = g.id.clone(); b.connect_clicked(move |_| { *app.settings_group.borrow_mut() = id2.clone(); *app.settings_search.borrow_mut() = String::new(); app.render_all(); });
            nav.pack_start(&b, false, false, 0);
        }
        cols.pack_start(&nav, false, false, 0);
        // 右侧表单
        let right = vbox(10); sc(&right, "card"); right.set_hexpand(true);
        let mut getters: Vec<(String, Rc<dyn Fn() -> Value>)> = vec![];
        let search = self.settings_search.borrow().clone();
        if !search.is_empty() {
            let q = search.to_lowercase();
            right.pack_start(&label(&format!("搜索「{}」的结果", search), "card-title"), false, false, 0);
            let mut hit = 0;
            for g in &schema {
                for f in &g.fields {
                    if f.label.to_lowercase().contains(&q) || f.key.to_lowercase().contains(&q) { hit += 1;
                        let gh = hbox(6); gh.pack_start(&label(&g.name, "tag"), false, false, 0); gh.pack_start(&label(&f.key, "dim mono"), false, false, 0); right.pack_start(&gh, false, false, 2);
                        let (w, get) = settings_field_widget(f, &st); right.pack_start(&w, false, false, 0); getters.push((f.key.clone(), get));
                    }
                }
            }
            if hit == 0 { right.pack_start(&label("没有匹配的设置项", "muted"), false, false, 10); }
        } else {
            let group = schema.iter().find(|g| g.id == gid).cloned();
            if let Some(g) = group {
                right.pack_start(&label(&format!("{} {}", nice_ico(&g.ico), g.name), "card-title"), false, false, 0);
                if g.id == "database" {
                    let stats = st.stats();
                    let grid = Grid::new(); grid.set_column_spacing(12); grid.set_row_spacing(10); grid.set_column_homogeneous(true);
                    for (i, (nm, val)) in [("视频源", stats.sources), ("视频记录", stats.videos), ("云盘映射", stats.files), ("任务记录", stats.jobs), ("日志", stats.logs)].iter().enumerate() {
                        let c = vbox(2); sc(&c, "stat-card"); c.pack_start(&label(&val.to_string(), "stat-value"), false, false, 0); c.pack_start(&label(nm, "stat-label"), false, false, 0); grid.attach(&c, i as i32, 0, 1, 1);
                    }
                    right.pack_start(&grid, false, false, 0);
                    right.pack_start(&label("清理操作只影响本机 state.json，不删除云盘文件；数据库中已移除记录的显示文本区分来源（本地 JSON 存储）。", "dim"), false, false, 4);
                    let cg = Grid::new(); cg.set_column_spacing(10); cg.set_row_spacing(8); cg.set_column_homogeneous(true);
                    for (i, (what, txt, desc)) in [("logs", "清理日志", "清空全部运行日志"), ("jobs", "清理任务记录", "清空同步任务历史"), ("queue_history", "清空队列历史", "清空已完成下载记录"), ("ai_history", "清空 AI 历史", "清空 AI 重命名记录"), ("orphan_files", "清理孤立/墓碑", "移除已删除状态的视频记录（会允许重新下载）"), ("vacuum", "优化存储", "收缩本地集合内存占用"), ("all", "清理全部历史", "清理日志/任务/下载记录/AI 历史（保留源与视频）")].iter().enumerate() {
                        let b = btn(txt, "ghost"); let dc = vbox(2); dc.pack_start(&b, false, false, 0); dc.pack_start(&label(desc, "dim"), false, false, 0); cg.attach(&dc, (i % 3) as i32, (i / 3) as i32, 1, 1);
                        let app = self.clone(); let w = what.to_string(); b.connect_clicked(move |_| { let app2 = app.clone(); let w2 = w.clone(); let title = txt.to_string(); confirm(&app, &title, &format!("确定要执行「{}」吗？此操作不可撤销。", title), "执行", true, Rc::new(move || { let msg = if let Ok(mut st) = app2.ctx.state.lock() { let m = st.cleanup(&w2); let _ = save_state(&st); m } else { "状态锁失败".into() }; app2.ctx.save(); toast(&app2, &msg, false); app2.render_all(); })); }); }
                    right.pack_start(&cg, false, false, 0);
                } else {
                    for f in &g.fields { let (w, get) = settings_field_widget(f, &st); right.pack_start(&w, false, false, 0); getters.push((f.key.clone(), get)); }
                    if g.id == "download" {
                        right.pack_start(&gtk::Separator::new(Orientation::Horizontal), false, false, 4);
                        right.pack_start(&label("桌面扩展设置（原生版）", "field-label"), false, false, 0);
                        let cur_dir = st.settings.get("local_download_dir").map(|v| sval(v)).filter(|s| !s.trim().is_empty()).unwrap_or_else(|| default_download_dir().to_string_lossy().to_string());
                        let e = entry(&cur_dir, "本地下载根目录"); let e2 = e.clone(); right.pack_start(&field_row("本地下载目录", &e), false, false, 0); getters.push(("local_download_dir".into(), Rc::new(move || Value::String(e2.text().trim().to_string()))));
                        let cl = gtk::CheckButton::with_label("上传云盘后保留本地文件（默认开启；关闭则上传成功后删除本地副本）"); cl.set_active(st.settings.get("keep_local_files").map(bval).unwrap_or(true)); let cl2 = cl.clone(); right.pack_start(&cl, false, false, 0); getters.push(("keep_local_files".into(), Rc::new(move || Value::Bool(cl2.is_active()))));
                    }
                    if g.id == "credential" || g.id == "mobile_cloud" {
                        right.pack_start(&gtk::Separator::new(Orientation::Horizontal), false, false, 4);
                        let tip = if g.id == "credential" { "使用哔哩哔哩 App 扫码登录后会自动写入 SESSDATA / bili_jct / buvid3 / buvid4 / DedeUserID 等字段，无需手动复制 Cookie。" } else { "使用移动云盘 App 扫码登录后会自动写入 mobile139_auth（Authorization 凭据），默认不需要手动填手机号令牌。" };
                        right.pack_start(&wrap_label(tip, "muted"), false, false, 0);
                        let qb = btn("扫码登录（B站 / 移动云盘）", "ghost"); let app = self.clone(); qb.connect_clicked(move |_| open_qr_window(&app)); right.pack_start(&qb, false, false, 0);
                    }
                    if g.id == "ai_rename" {
                        right.pack_start(&wrap_label("说明：原生版保存全部 AI 重命名配置，但未接入上游 Cloudflare AI 接口；同步时忽略 AI 重命名与 AI 字幕。", "dim"), false, false, 0);
                        let hb = btn("查看 AI 命名历史", "ghost"); let app = self.clone(); hb.connect_clicked(move |_| open_ai_history_dialog(&app)); right.pack_start(&hb, false, false, 0);
                    }
                    if g.id == "youtube_login" || g.id == "douyin_login" || g.id == "tiktok_login" {
                        right.pack_start(&wrap_label("原生版未移植该平台的登录态/下载器，仅保留配置字段。B站与移动云盘请使用「扫码登录」。", "dim"), false, false, 0);
                    }
                    if g.id == "aria2" {
                        right.pack_start(&wrap_label("原生版使用内置 Rust 下载器（reqwest），未外接 Aria2 监控；相关字段仅保存。", "dim"), false, false, 0);
                    }
                    if g.id == "network_proxy" {
                        right.pack_start(&wrap_label("说明：原生版当前直连网络，未应用该代理设置（仅保存）。", "dim"), false, false, 0);
                    }
                }
            }
        }
        if !getters.is_empty() {
            let save_row = hbox(8); save_row.set_margin_top(8);
            let sb = btn("保存设置", ""); save_row.pack_end(&sb, false, false, 0);
            let note = label("修改后点击保存写入本地配置", "dim"); note.set_hexpand(true); save_row.pack_start(&note, true, true, 0);
            right.pack_start(&save_row, false, false, 0);
            let app = self.clone();
            sb.connect_clicked(move |_| {
                let old_theme = app.ctx.state.lock().map(|s| s.s("theme")).unwrap_or_default();
                let new_vals: Vec<(String, Value)> = getters.iter().map(|(k, g)| (k.clone(), g())).collect();
                let res: Result<(), String> = (|| { let mut st = app.ctx.state.lock().map_err(|_| "状态锁失败".to_string())?; for (k, v) in new_vals { st.settings.insert(k, v); } let r = save_state(&st); r } )();
                match res { Ok(()) => {
                    let new_theme = app.ctx.state.lock().map(|s| s.s("theme")).unwrap_or_default();
                    if new_theme != old_theme { reload_css(&app); }
                    app.ctx.save(); toast(&app, "设置已保存", false); app.render_all();
                }, Err(e) => toast(&app, &format!("保存失败: {}", e), true) }
            });
        }
        cols.pack_start(&right, true, true, 0);
        self.content.pack_start(&cols, false, false, 0);
    }
}
fn open_ai_history_dialog(app: &Rc<App>) {
    let win = dialog_window(app, "AI 命名历史", 640, 480);
    let (_root, body) = dialog_shell(&win, "AI 命名历史");
    let st = app.ctx.state.lock().map(|s| s.clone()).unwrap_or_default();
    if st.ai_history.is_empty() { body.pack_start(&label("暂无 AI 命名历史（原生版未接入 AI 重命名）", "muted"), false, false, 8); }
    let list = vbox(4);
    for h in st.ai_history.iter().rev().take(100) { let r = vbox(2); sc(&r, "list-row"); r.pack_start(&label(&format!("[{}] {} · {}", h.role, h.created_at, h.source_id), "dim"), false, false, 0); r.pack_start(&wrap_label(&h.content, "muted"), false, false, 0); list.pack_start(&r, false, false, 0); }
    body.pack_start(&scrolled(&list, true), true, true, 0);
    let row = hbox(8); let cl = btn("清空历史", "danger small"); { let app = app.clone(); let w = win.clone(); cl.connect_clicked(move |_| { if let Ok(mut st) = app.ctx.state.lock() { st.ai_history.clear(); let _ = save_state(&st); } app.ctx.save(); toast(&app, "已清空 AI 命名历史", false); w.close(); }); } row.pack_start(&cl, false, false, 0);
    let w = win.clone(); let close = btn("关闭", "ghost"); close.connect_clicked(move |_| w.close()); row.pack_end(&close, false, false, 0); body.pack_start(&row, false, false, 0);
    win.show_all();
}

// ======================= 扫码登录 =======================
#[derive(Default)]
struct QrPanel { matrix: Option<QrCode>, status: String, version: u64, done: bool, ok: bool, active: bool, polling: bool }
fn open_qr_window(app: &Rc<App>) {
    let win = dialog_window(app, "扫码登录", 840, 560);
    let (_root, body) = dialog_shell(&win, "扫码登录 · B站 / 移动云盘 139");
    let p139 = Arc::new(Mutex::new(QrPanel { status: "点击下方按钮生成移动云盘登录二维码".into(), ..Default::default() }));
    let pbili = Arc::new(Mutex::new(QrPanel { status: "点击下方按钮生成 B站登录二维码".into(), ..Default::default() }));
    let row = hbox(14); row.set_homogeneous(true);
    let c139 = make_qr_card(app, &p139, "移动云盘 139", "☁", "打开「移动云盘」App → 扫一扫 → 确认登录\n登录成功后自动保存 mobile139_auth 凭据", true);
    let cbili = make_qr_card(app, &pbili, "哔哩哔哩 B站", "▶", "打开「哔哩哔哩」App → 扫一扫 → 确认登录\n登录成功后自动保存 SESSDATA / bili_jct 等 Cookie", false);
    row.pack_start(&c139, true, true, 0); row.pack_start(&cbili, true, true, 0);
    body.pack_start(&row, true, true, 0);
    let note = wrap_label("扫码会话在后台线程轮询，界面不会卡顿；关闭窗口后停止轮询。凭据仅保存在本机配置文件（权限 600）。", "dim"); body.pack_start(&note, false, false, 0);
    let w = win.clone(); let p1 = p139.clone(); let p2 = pbili.clone(); win.connect_destroy(move |_| { if let Ok(mut p) = p1.lock() { p.active = false; } if let Ok(mut p) = p2.lock() { p.active = false; } });
    win.show_all();
    let _ = w;
}
fn make_qr_card(app: &Rc<App>, panel: &Arc<Mutex<QrPanel>>, title: &str, ico: &str, steps: &str, is139: bool) -> GBox {
    let c = vbox(10); sc(&c, "card");
    let head = hbox(8); head.pack_start(&label(ico, "stat-ico"), false, false, 0); head.pack_start(&label(title, "card-title"), false, false, 0); c.pack_start(&head, false, false, 0);
    let frame = hbox(0); sc(&frame, "qr-frame"); frame.set_halign(gtk::Align::Center); frame.set_valign(gtk::Align::Center);
    let area = gtk::DrawingArea::builder().width_request(220).height_request(220).build();
    frame.pack_start(&area, false, false, 0);
    c.pack_start(&frame, false, false, 4);
    let p = panel.clone(); area.connect_draw(move |_, cr| {
        cr.set_source_rgb(1.0, 1.0, 1.0); let _ = cr.paint();
        if let Ok(pa) = p.lock() { if let Some(q) = &pa.matrix {
            let n = q.size as f64; let total = n + 4.0; let cell = 220.0 / total; cr.set_source_rgb(0.06, 0.08, 0.14);
            for (r, rowm) in q.modules.iter().enumerate() { for (cc, on) in rowm.iter().enumerate() { if *on { cr.rectangle(2.0 * cell + cc as f64 * cell, 2.0 * cell + r as f64 * cell, cell * 1.03, cell * 1.03); } } }
            let _ = cr.fill();
        } }
        glib::Propagation::Proceed
    });
    let status = wrap_label(&panel.lock().unwrap().status, "muted"); status.set_halign(gtk::Align::Center); status.set_justify(gtk::Justification::Center); status.set_max_width_chars(30);
    c.pack_start(&status, false, false, 0);
    let btnrow = hbox(8); btnrow.set_halign(gtk::Align::Center);
    let genb = btn("生成二维码", ""); btnrow.pack_start(&genb, false, false, 0); c.pack_start(&btnrow, false, false, 0);
    let st = wrap_label(steps, "dim"); st.set_halign(gtk::Align::Center); st.set_justify(gtk::Justification::Center); st.set_max_width_chars(32); c.pack_start(&st, false, false, 0);
    // 轮询刷新状态和二维码
    let p_tick = panel.clone(); let area2 = area.clone(); let status2 = status.clone();
    let btn_clone = genb.clone();
    glib::timeout_add_local(Duration::from_millis(350), move || {
        let (ver, txt, done, ok, polling) = { if let Ok(pa) = p_tick.lock() { (pa.version, pa.status.clone(), pa.done, pa.ok, pa.polling) } else { return glib::ControlFlow::Break; } };
        if status2.text().as_str() != txt { status2.set_text(&txt); }
        area2.queue_draw();
        if !polling { btn_clone.set_label(if done { "重新生成二维码" } else { "生成二维码" }); } else { btn_clone.set_label("等待扫码…"); }
        let _ = (ver, done, ok);
        glib::ControlFlow::Continue
    });
    {
        let app2 = app.clone(); let panel2 = panel.clone(); let status_l = status.clone();
        genb.connect_clicked(move |_| {
            { let mut pa = panel2.lock().unwrap(); if pa.polling { drop(pa); toast(&app2, "正在等待扫码，请先完成当前二维码登录", false); return; } pa.active = true; pa.done = false; pa.ok = false; pa.polling = true; pa.matrix = None; pa.status = if is139 { "正在生成移动云盘登录二维码…".into() } else { "正在获取 B站登录二维码…".into() }; }
            status_l.set_text(&panel2.lock().unwrap().status);
            let p3 = panel2.clone(); let ctx = app2.ctx.clone();
            std::thread::spawn(move || {
                if is139 {
                    let login = Login139::new(); let (token, url) = login.start();
                    let qr = QrCode::encode_text(&url);
                    { if let Ok(mut pa) = p3.lock() { pa.matrix = qr; pa.status = "请使用移动云盘 App 扫描二维码并在手机上确认".into(); pa.version += 1; } }
                    for _ in 0..150 {
                        std::thread::sleep(Duration::from_millis(2000));
                        let active = p3.lock().map(|p| p.active).unwrap_or(false); if !active { break; }
                        let r = login.poll(&token);
                        match r.status.as_str() {
                            "success" => { let auth = r.authorization.unwrap_or_default();
                                let mut ok = false;
                                if !auth.is_empty() { if let Ok(mut st) = ctx.state.lock() { st.settings.insert("mobile139_auth".into(), Value::String(auth.clone())); let _ = save_state(&st); ok = true; } }
                                if ok { if let Ok(mut pa) = p3.lock() { pa.status = "移动云盘登录成功，凭据已保存".into(); pa.done = true; pa.ok = true; pa.polling = false; pa.active = false; pa.version += 1; } let _ = ctx.tx.send(UiMsg::Toast("移动云盘扫码登录成功，凭据已保存".into(), false)); ctx.mark_dirty(); }
                                else { if let Ok(mut pa) = p3.lock() { pa.status = "登录成功但未获取到有效凭据".into(); pa.done = true; pa.ok = false; pa.polling = false; pa.version += 1; } }
                                break;
                            }
                            "expired" => { if let Ok(mut pa) = p3.lock() { pa.status = format!("{}，请重新生成二维码", r.message); pa.done = true; pa.ok = false; pa.polling = false; pa.version += 1; } break; }
                            "failed" => { if let Ok(mut pa) = p3.lock() { pa.status = format!("登录失败：{}", r.message); pa.done = true; pa.ok = false; pa.polling = false; pa.version += 1; } break; }
                            _ => { if let Ok(mut pa) = p3.lock() { if pa.status != r.message { pa.status = r.message.clone(); pa.version += 1; } } }
                        }
                    }
                    if let Ok(mut pa) = p3.lock() { if pa.polling { pa.polling = false; if !pa.done { pa.status = "二维码已过期，请重新生成".into(); } pa.version += 1; } }
                } else {
                    let login = BiliLogin::new();
                    match login.generate() {
                        Ok((token, url)) => {
                            let qr = QrCode::encode_text(&url);
                            { if let Ok(mut pa) = p3.lock() { pa.matrix = qr; pa.status = "请使用哔哩哔哩 App 扫描二维码并在手机上确认".into(); pa.version += 1; } }
                            for _ in 0..90 {
                                std::thread::sleep(Duration::from_millis(2000));
                                let active = p3.lock().map(|p| p.active).unwrap_or(false); if !active { break; }
                                match login.poll(&token) {
                                    QrPoll::Waiting(s) => { if let Ok(mut pa) = p3.lock() { if pa.status != s { pa.status = s; pa.version += 1; } } }
                                    QrPoll::Scanned(s) => { if let Ok(mut pa) = p3.lock() { if pa.status != s { pa.status = s; pa.version += 1; } } }
                                    QrPoll::Success(cred) => {
                                        let mut saved = 0;
                                        if let Ok(mut st) = ctx.state.lock() {
                                            for (k, v) in &cred { if !v.is_empty() { st.settings.insert(k.clone(), Value::String(v.clone())); saved += 1; } }
                                            if saved > 0 { let _ = save_state(&st); }
                                        }
                                        if saved > 0 { if let Ok(mut pa) = p3.lock() { pa.status = "B站登录成功，Cookie 已保存".into(); pa.done = true; pa.ok = true; pa.polling = false; pa.active = false; pa.version += 1; } let _ = ctx.tx.send(UiMsg::Toast("B站扫码登录成功，Cookie 已保存".into(), false)); ctx.mark_dirty(); }
                                        else { if let Ok(mut pa) = p3.lock() { pa.status = "登录成功但未获取到 Cookie（可能被风控）".into(); pa.done = true; pa.ok = false; pa.polling = false; pa.version += 1; } }
                                        break;
                                    }
                                    QrPoll::Expired(s) | QrPoll::Failed(s) => { if let Ok(mut pa) = p3.lock() { pa.status = format!("{}，请重新生成二维码", s); pa.done = true; pa.ok = false; pa.polling = false; pa.version += 1; } break; }
                                }
                            }
                        }
                        Err(e) => { if let Ok(mut pa) = p3.lock() { pa.status = format!("获取二维码失败：{}", e); pa.done = true; pa.ok = false; pa.polling = false; pa.version += 1; } }
                    }
                    if let Ok(mut pa) = p3.lock() { if pa.polling { pa.polling = false; if !pa.done { pa.status = "二维码已过期，请重新生成".into(); } pa.version += 1; } }
                }
            });
        });
    }
    c
}

// ======================= 应用启动 =======================
pub fn run_ui_with_rx(ctx: Arc<AppCtx>, rx: std::sync::mpsc::Receiver<UiMsg>) -> i32 {
    let application = gtk::Application::new(Some("io.github.mcajun87.BiliSyncNative"), Default::default());
    let ctx_for = ctx.clone();
    let rx_shared = Rc::new(RefCell::new(rx));
    application.connect_activate(move |application| {
        let provider = gtk::CssProvider::new();
        let screen_opt = gdk::Screen::default();
        if let Some(screen) = &screen_opt { gtk::StyleContext::add_provider_for_screen(screen, &provider, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION); }
        { let st = ctx_for.state.lock().map(|s| s.clone()).unwrap_or_default(); let css = crate::theme::css(crate::theme::is_dark(&st.s("theme"))); if let Err(e) = provider.load_from_data(css.as_bytes()) { eprintln!("CSS load error: {} (screen={})", e, screen_opt.is_some()); } else if std::env::var("BILI_SYNC_DEBUG_CSS").is_ok() { eprintln!("CSS loaded ok len={} screen={}", css.len(), screen_opt.is_some()); } }
        let window = ApplicationWindow::new(application);
        window.set_title("Bili Sync");
        window.set_default_size(1380, 900);
        window.set_size_request(1040, 660);
        let overlay = gtk::Overlay::new();
        let root = hbox(0); sc(&root, "app-root");
        // 侧栏
        let sidebar = vbox(8); sc(&sidebar, "sidebar"); sidebar.set_size_request(228, -1);
        let brand = hbox(10); brand.set_margin_top(16); brand.set_margin_bottom(6); brand.set_margin_start(16); brand.set_margin_end(14);
        let logo = label("▶", "brand-logo"); logo.set_halign(gtk::Align::Center); logo.set_valign(gtk::Align::Center); logo.set_size_request(36, 36); brand.pack_start(&logo, false, false, 0);
        let bt = vbox(0); bt.pack_start(&label("Bili Sync", "brand-title"), false, false, 0); bt.pack_start(&label("Linux 原生版", "brand-sub"), false, false, 0); brand.pack_start(&bt, false, false, 0);
        sidebar.pack_start(&brand, false, false, 0);
        let nav_box = vbox(4); nav_box.set_margin_start(10); nav_box.set_margin_end(10); sidebar.pack_start(&nav_box, false, false, 0);
        let spacer_v = vbox(0); spacer_v.set_vexpand(true); sidebar.pack_start(&spacer_v, true, true, 0);
        let footer = Label::new(Some("● 空闲")); footer.set_xalign(0.0); sc(&footer, "sidebar-footer"); footer.set_line_wrap(true); sidebar.pack_end(&footer, false, false, 0);
        root.pack_start(&sidebar, false, false, 0);
        // 内容区
        let content = vbox(16); content.set_margin_top(22); content.set_margin_bottom(26); content.set_margin_start(26); content.set_margin_end(26);
        let scroll = ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never).vscrollbar_policy(gtk::PolicyType::Automatic).vexpand(true).hexpand(true).build();
        sc(&scroll, "main-scroll"); scroll.add(&content); root.pack_start(&scroll, true, true, 0);
        overlay.add(&root);
        // Toast
        let toast_wrap = hbox(8); sc(&toast_wrap, "toast"); toast_wrap.set_halign(gtk::Align::Center); toast_wrap.set_valign(gtk::Align::End); toast_wrap.set_margin_bottom(30);
        let toast_label = Label::new(Some("")); toast_wrap.pack_start(&toast_label, false, false, 0); overlay.add_overlay(&toast_wrap); toast_wrap.set_no_show_all(true); toast_wrap.set_visible(false);
        window.add(&overlay);
        let first_group = schema().first().map(|g| g.id.clone()).unwrap_or_else(|| "naming".into());
        let app = Rc::new(App {
            ctx: ctx_for.clone(), window: window.clone(), sidebar, nav_box, footer, content, scroll,
            page: RefCell::new(Page::Dashboard), detail_video: RefCell::new(None), vf: RefCell::new(VideoFilter::default()), lf: RefCell::new(LogFilter::default()),
            sel_videos: RefCell::new(HashSet::new()), sel_label: RefCell::new(None), settings_group: RefCell::new(first_group), settings_search: RefCell::new(String::new()),
            toast_wrap: toast_wrap.clone(), toast_label, toast_gen: Cell::new(0), running_shown: Cell::new(false), cover_inflight: Arc::new(Mutex::new(HashSet::new())), css_provider: provider,
        });
        window.show_all(); toast_wrap.set_visible(false);
        app.render_all();
        app.toast_wrap.set_visible(false);
        // 轮询：界面消息、后台脏标记
        let app_tick = app.clone();
        let rx_cell = rx_shared.clone();
        glib::timeout_add_local(Duration::from_millis(350), move || {
            let mut reload = false;
            while let Ok(msg) = rx_cell.borrow_mut().try_recv() { match msg { UiMsg::Toast(m, bad) => show_toast(&app_tick, &m, bad), UiMsg::Reload => reload = true } }
            if reload { app_tick.ctx.mark_dirty(); }
            let running = app_tick.ctx.is_running();
            if running != app_tick.running_shown.get() { app_tick.running_shown.set(running); app_tick.ctx.mark_dirty(); app_tick.update_footer(); }
            let dirty = app_tick.ctx.dirty.load(std::sync::atomic::Ordering::SeqCst);
            if dirty && *app_tick.page.borrow() != Page::Settings { app_tick.render_all(); }
            else if dirty && *app_tick.page.borrow() == Page::Settings { app_tick.update_footer(); }
            glib::ControlFlow::Continue
        });
    });
    let _code = application.run();
    let _ = ctx;
    0
}
