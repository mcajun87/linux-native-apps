//! 豆包画布助手 · 原生 GTK3 界面（纯 Rust，不内嵌网页）
//! 布局与交互对齐 doubao-release V1.4.7 的 sidebar.html + tasks.html：
//! 左侧账号池（添加/登录/重置/编辑/删除），右侧任务队列（新建/取消/重试/删除），顶部调度控制与设置。

use crate::canvas::cdp;
use crate::canvas::scheduler;
use crate::canvas::server;
use crate::canvas::store::{self, Account, CanvasHandle, Settings, Task, MODELS};
use gtk::gdk;
use gtk::prelude::*;
use gtk::{
    Align, Adjustment, Box as GBox, Button, CheckButton, ComboBoxText, CssProvider, DialogFlags, Entry,
    FileChooserAction, FileChooserNative, Label, MessageDialog, MessageType, Orientation, PolicyType,
    ScrolledWindow, TextView, Window, WindowPosition, WindowType, STYLE_PROVIDER_PRIORITY_APPLICATION,
};
use serde_json::json;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

const CANVAS_CSS: &str = r#"
.cv-win { background-color: #0d1017; }
.cv-root { background-color: #0d1017; }
.cv-root label { color: #e6ebf5; }
.cv-titlebar { background-color: #111623; border-bottom: 1px solid #232b3d; padding: 0 8px 0 14px; min-height: 44px; }
.cv-brand { font-size: 15px; font-weight: 700; color: #ffffff; }
.cv-ver { font-size: 11px; color: #8b95a8; }
.cv-tb-btn { min-width: 36px; min-height: 34px; border-radius: 8px; color: #8b95a8; font-size: 15px; }
.cv-tb-btn:hover { background-color: #1f2838; color: #ffffff; }
.cv-tb-close:hover { background-color: #e5484d; color: #ffffff; }
.cv-header { background-color: #111623; border-bottom: 1px solid #232b3d; padding: 10px 14px; }
.cv-h1 { font-size: 17px; font-weight: 700; color: #ffffff; }
.cv-badge { background-color: #1a2130; border: 1px solid #2a3348; border-radius: 14px; padding: 4px 11px; color: #9fb0cc; font-size: 12px; }
.cv-btn { background-color: #1a2130; border: 1px solid #2a3348; border-radius: 9px; padding: 7px 13px; min-height: 20px; color: #e6ebf5; font-size: 12.5px; }
.cv-btn:hover { background-color: #232d40; border-color: #3a4763; }
.cv-btn.primary { background-image: linear-gradient(135deg, #5b8cff, #7b5cff); border-color: #6c7cff; color: #ffffff; font-weight: 600; }
.cv-btn.primary:hover { background-image: linear-gradient(135deg, #6f9bff, #8b70ff); }
.cv-btn.danger { border-color: #59303a; color: #ff8b8b; }
.cv-btn.danger:hover { background-color: #3a1f26; }
.cv-btn.small { padding: 4px 10px; min-height: 16px; font-size: 11.5px; border-radius: 7px; }
.cv-btn:disabled { opacity: 0.45; }
.cv-side { background-color: #0f131d; border-right: 1px solid #232b3d; padding: 12px; }
.cv-side-title { font-size: 13px; font-weight: 700; color: #ffffff; }
.cv-side-sub { font-size: 11px; color: #7f8aa0; }
.cv-card { background-color: #151a24; border: 1px solid #242c3d; border-radius: 12px; padding: 10px 11px; margin-bottom: 9px; }
.cv-card:hover { border-color: #35415c; }
.cv-card-off { background-color: #11151e; border-color: #1d2432; }
.cv-acc-name { font-size: 13px; font-weight: 700; color: #ffffff; }
.cv-acc-meta { font-size: 11px; color: #8b95a8; }
.cv-acc-err { font-size: 11px; color: #ff8b8b; }
.cv-ok { color: #3ecf8e; }
.cv-warn { color: #f5a524; }
.cv-err { color: #ff6b6b; }
.cv-task-prompt { font-size: 13px; color: #e6ebf5; }
.cv-task-id { font-size: 11px; color: #8b95a8; }
.cv-task-meta { font-size: 11.5px; color: #9aa5b8; }
.cv-task-err { font-size: 11.5px; color: #ff8b8b; }
.cv-task-hint { font-size: 11.5px; color: #d8b36a; }
.cv-st { border-radius: 10px; padding: 2px 9px; font-size: 11px; font-weight: 600; }
.cv-st-queued { background-color: #202a3d; color: #a9b6cc; }
.cv-st-running { background-color: #1d2d4f; color: #86aaff; }
.cv-st-generating { background-color: #2c2445; color: #b79aff; }
.cv-st-downloading { background-color: #1c3540; color: #6cd4e8; }
.cv-st-done { background-color: #17382c; color: #4fe0a0; }
.cv-st-failed { background-color: #3d2027; color: #ff8585; }
.cv-st-cancelled { background-color: #2a2f3a; color: #9aa5b8; }
.cv-root progressbar progress { background-image: linear-gradient(90deg, #5b8cff, #7b5cff); border-radius: 3px; min-height: 5px; }
.cv-root progressbar trough { background-color: #222b3d; border-radius: 3px; min-height: 5px; border: none; }
.cv-bar { background-color: #222b3d; border-radius: 3px; min-height: 5px; }
.cv-bar-fill { background-image: linear-gradient(90deg, #5b8cff, #7b5cff); border-radius: 3px; min-height: 5px; }
.cv-empty { font-size: 12.5px; color: #7f8aa0; padding: 36px 12px; }
.cv-section { font-size: 12px; color: #8b95a8; }
.cv-dlg { background-color: #141a26; }
.cv-dlg-title { font-size: 15px; font-weight: 700; color: #ffffff; }
.cv-lbl { font-size: 11.5px; color: #9aa5b8; }
.cv-entry, .cv-root entry { background-color: #0f141e; color: #e6ebf5; border: 1px solid #2a3348; border-radius: 8px; padding: 7px 9px; min-height: 20px; }
.cv-root entry:focus { border-color: #5b8cff; }
.cv-root textview, .cv-root textview text { background-color: #0f141e; color: #e6ebf5; font-size: 12.5px; }
.cv-root combobox button { background-color: #0f141e; color: #e6ebf5; border: 1px solid #2a3348; border-radius: 8px; padding: 5px 8px; min-height: 24px; }
.cv-root combobox button:hover { background-color: #182032; }
.cv-root combobox button cellview { color: #e6ebf5; }
.cv-root combobox arrow { color: #9aa5b8; }
.cv-root checkbutton { color: #cfd6e4; }
.cv-root checkbutton label { color: #cfd6e4; }
.cv-notice { font-size: 11.5px; color: #8b95a8; }
.cv-scroll { background-color: transparent; }
.cv-tasklist { padding: 14px; }
.cv-divider { background-color: #232b3d; min-height: 1px; }
"#;

fn ensure_css() {
    use std::sync::Once;
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        if let Some(screen) = gdk::Screen::default() {
            let p = CssProvider::new();
            p.load_from_data(CANVAS_CSS.as_bytes()).unwrap_or_else(|e| eprintln!("画布样式警告：{}", e.message()));
            gtk::StyleContext::add_provider_for_screen(&screen, &p, STYLE_PROVIDER_PRIORITY_APPLICATION + 1);
        }
    });
}

fn lab(text: &str, class: &str) -> Label {
    let l = Label::new(Some(text));
    if !class.is_empty() { l.style_context().add_class(class); }
    l
}

fn btn(text: &str, class: &str) -> Button {
    let b = Button::with_label(text);
    b.set_relief(gtk::ReliefStyle::None);
    b.set_focus_on_click(false);
    b.style_context().add_class("cv-btn");
    for c in class.split_whitespace() {
        if !c.is_empty() { b.style_context().add_class(c); }
    }
    b
}

fn hbox(sp: i32) -> GBox { GBox::new(Orientation::Horizontal, sp) }
fn vbox(sp: i32) -> GBox { GBox::new(Orientation::Vertical, sp) }

fn add_title_button(w: &Window, text: &str, class: &str) -> Button {
    let b = Button::with_label(text);
    b.set_relief(gtk::ReliefStyle::None);
    b.set_focus_on_click(false);
    b.style_context().add_class("cv-tb-btn");
    if !class.is_empty() { b.style_context().add_class(class); }
    let w2 = w.clone();
    b.connect_clicked(move |_| w2.close());
    b
}

fn drag_window(win: &Window, header: &GBox) {
    let w = win.clone();
    header.connect_button_press_event(move |_, ev| {
        if let Some(eb) = ev.downcast_ref::<gdk::EventButton>() {
            if eb.button() == 1 {
                let (rx, ry) = eb.root();
                w.begin_move_drag(1, rx as i32, ry as i32, eb.time());
                return gtk::glib::Propagation::Stop;
            }
        }
        gtk::glib::Propagation::Proceed
    });
}

fn confirm(parent: &Window, title: &str, text: &str) -> bool {
    let d = MessageDialog::new(Some(parent), DialogFlags::MODAL, MessageType::Question, gtk::ButtonsType::YesNo, text);
    d.set_title(title);
    let ok = d.run() == gtk::ResponseType::Yes;
    d.close();
    ok
}

fn pick_folder(parent: &Window, start: &str) -> Option<String> {
    let d = FileChooserNative::new(Some("选择成片保存目录"), Some(parent), FileChooserAction::SelectFolder, Some("选择"), Some("取消"));
    if !start.trim().is_empty() { let _ = d.set_current_folder(start.trim()); }
    let resp = d.run();
    let out = if resp == gtk::ResponseType::Accept { d.filename().map(|p| p.to_string_lossy().to_string()) } else { None };
    d.hide();
    out
}

pub struct CanvasUi {
    pub window: Window,
    pub handle: CanvasHandle,
    pub account_box: GBox,
    pub task_box: GBox,
    pub badge: Label,
    pub pause_btn: Button,
    pub notice: Label,
    pub last_rev: Cell<u64>,
    pub self_ref: RefCell<Option<Rc<CanvasUi>>>,
}

impl CanvasUi {
    pub fn notice(&self, text: &str) {
        self.notice.set_text(text);
    }

    pub fn refresh(self: &Rc<Self>, force: bool) {
        let rev = self.handle.rev();
        if !force && rev == self.last_rev.get() { return; }
        self.last_rev.set(rev);
        let snap = self.handle.snapshot();
        let accounts: Vec<Account> = serde_json::from_value(snap.get("accounts").cloned().unwrap_or(json!([]))).unwrap_or_default();
        let tasks: Vec<Task> = serde_json::from_value(snap.get("tasks").cloned().unwrap_or(json!([]))).unwrap_or_default();
        let settings: Settings = serde_json::from_value(snap.get("settings").cloned().unwrap_or(json!({}))).unwrap_or_default();
        let summary = snap.get("summary").cloned().unwrap_or(json!({}));
        let running = summary.get("running").and_then(|v| v.as_i64()).unwrap_or(0)
            + summary.get("generating").and_then(|v| v.as_i64()).unwrap_or(0)
            + summary.get("downloading").and_then(|v| v.as_i64()).unwrap_or(0);
        let queued = summary.get("queued").and_then(|v| v.as_i64()).unwrap_or(0);
        self.badge.set_text(&format!("运行 {} ｜ 排队 {} ｜ 并发 {}", running, queued, settings.max_concurrency));
        if settings.paused {
            self.pause_btn.set_label("▶ 继续调度");
        } else {
            self.pause_btn.set_label("⏸ 暂停调度");
        }
        self.render_accounts(&accounts);
        self.render_tasks(&tasks);
    }

    fn render_accounts(self: &Rc<Self>, accounts: &[Account]) {
        crate::ui::clear_box(&self.account_box);
        if accounts.is_empty() {
            let e = lab("还没有账号。\n点击上方「＋ 添加账号」，\n选择豆包或即梦，\n再点「登录」在独立浏览器里登录。", "cv-empty");
            self.account_box.add(&e);
            return;
        }
        let now = store::now_sec();
        for a in accounts {
            let card = vbox(5);
            card.style_context().add_class("cv-card");
            if !a.enabled { card.style_context().add_class("cv-card-off"); }
            let top = hbox(6);
            let dot = lab(if a.logged_in { "●" } else { "○" }, if a.logged_in { "cv-ok" } else { "cv-acc-meta" });
            let name = lab(&a.name, "cv-acc-name");
            name.set_ellipsize(gtk::pango::EllipsizeMode::End);
            name.set_hexpand(true);
            name.set_halign(Align::Start);
            let plat = lab(if a.platform == "jimeng" { "即梦" } else { "豆包" }, "cv-acc-meta");
            top.add(&dot); top.add(&name); top.add(&plat);
            card.add(&top);

            let state = if a.logged_in { "已登录" } else { "未登录" };
            let meta = lab(&format!("{} · {}", state, store::account_state_line(a)), "cv-acc-meta");
            meta.set_halign(Align::Start);
            meta.set_line_wrap(true);
            card.add(&meta);
            if a.cooldown_until > now {
                let mins = ((a.cooldown_until - now) + 59) / 60;
                let c = lab(&format!("冷却中：约 {} 分钟后恢复", mins), "cv-warn");
                c.set_halign(Align::Start);
                card.add(&c);
            }
            if !a.last_error.trim().is_empty() {
                let e = lab(&format!("上次错误：{}", a.last_error.chars().take(70).collect::<String>()), "cv-acc-err");
                e.set_halign(Align::Start);
                e.set_line_wrap(true);
                e.set_max_width_chars(30);
                card.add(&e);
            }
            let row1 = hbox(5);
            let b_login = btn("登录", "small primary");
            b_login.set_tooltip_text(Some("打开该账号的独立 Chromium 窗口登录豆包/即梦"));
            let h1 = self.handle.clone();
            let ui1 = self.self_ref.borrow().clone();
            let aid1 = a.id.clone();
            b_login.connect_clicked(move |_| {
                let acc = h1.data.lock().unwrap().accounts.iter().find(|x| x.id == aid1).cloned();
                if let Some(acc) = acc {
                    match cdp::open_login_window(&h1, &acc) {
                        Ok(()) => {
                            let _ = h1.update_account(&acc.id, json!({"last_check": store::now_sec()}));
                            if let Some(u) = &ui1 { u.notice(&format!("已为「{}」打开独立浏览器，请登录后点「已登录」或直接运行任务", acc.name)); }
                        }
                        Err(e) => { if let Some(u) = &ui1 { u.notice(&format!("打开浏览器失败：{}", e)); } }
                    }
                }
            });
            let b_mark = btn(if a.logged_in { "取消登录态" } else { "标记已登录" }, "small");
            let h2 = self.handle.clone();
            let ui2 = self.self_ref.borrow().clone();
            let aid2 = a.id.clone();
            let next_login = !a.logged_in;
            b_mark.connect_clicked(move |_| {
                h2.update_account(&aid2, json!({"logged_in": next_login}));
                if let Some(u) = &ui2 { u.notice(if next_login { "已标记为已登录" } else { "已取消登录标记" }); }
            });
            row1.add(&b_login); row1.add(&b_mark);
            card.add(&row1);

            let row2 = hbox(5);
            let b_reset = btn("重置次数", "small");
            let h3 = self.handle.clone();
            let ui3 = self.self_ref.borrow().clone();
            let aid3 = a.id.clone();
            b_reset.connect_clicked(move |_| {
                h3.reset_account_counts(Some(&aid3));
                if let Some(u) = &ui3 { u.notice("已重置该账号使用次数与冷却"); }
            });
            let b_edit = btn("编辑", "small");
            let ui4 = self.self_ref.borrow().clone();
            let acc4 = a.clone();
            b_edit.connect_clicked(move |_| {
                if let Some(u) = &ui4 { open_account_dialog(&u.window, u, Some(acc4.clone())); }
            });
            let b_del = btn("删除", "small danger");
            let h5 = self.handle.clone();
            let ui5 = self.self_ref.borrow().clone();
            let aid5 = a.id.clone();
            let name5 = a.name.clone();
            b_del.connect_clicked(move |_| {
                let win = ui5.as_ref().map(|u| u.window.clone());
                if let Some(w) = win {
                    if confirm(&w, "删除账号", &format!("删除账号「{}」？该账号的浏览器资料目录会保留在配置目录 profiles/ 下。", name5)) {
                        h5.delete_account(&aid5);
                        if let Some(u) = &ui5 { u.notice("已删除账号"); }
                    }
                }
            });
            row2.add(&b_reset); row2.add(&b_edit); row2.add(&b_del);
            card.add(&row2);
            self.account_box.add(&card);
        }
    }

    fn render_tasks(self: &Rc<Self>, tasks: &[Task]) {
        crate::ui::clear_box(&self.task_box);
        if tasks.is_empty() {
            let e = lab("还没有任务，点击右上角「＋ 新建任务」\n\n支持执行模式：对话框 / 画布模式 / 外部弹窗 / 即梦\n提交后由原生调度器自动轮换账号、排队生成并下载成片。", "cv-empty");
            e.set_justify(gtk::Justification::Center);
            self.task_box.add(&e);
            return;
        }
        let mut list: Vec<&Task> = tasks.iter().collect();
        list.sort_by(|a, b| b.created.cmp(&a.created).then(b.id.cmp(&a.id)));
        for t in list {
            let s = t.status.as_str();
            let card = vbox(6);
            card.style_context().add_class("cv-card");
            let top = hbox(8);
            let idtxt = format!("{} · {}", t.id.chars().take(10).collect::<String>(), fmt_time(t.created));
            let idl = lab(&idtxt, "cv-task-id");
            idl.set_hexpand(true);
            idl.set_halign(Align::Start);
            let st_text = store::status_text(s);
            let st_label = if t.progress > 0 && !matches!(s, "done" | "queued" | "failed" | "cancelled") {
                format!("{} {}%", st_text, t.progress)
            } else {
                st_text.to_string()
            };
            let st = lab(&st_label, &format!("cv-st cv-st-{}", s));
            top.add(&idl); top.add(&st);
            card.add(&top);

            let prompt_text: String = t.prompt.chars().take(160).collect();
            let pl = lab(&prompt_text, "cv-task-prompt");
            pl.set_halign(Align::Start);
            pl.set_line_wrap(true);
            pl.set_max_width_chars(80);
            pl.set_selectable(true);
            card.add(&pl);

            let mut metas: Vec<String> = vec![format!("模式 {}", t.mode)];
            if !t.account_name.is_empty() || !t.account.is_empty() {
                metas.push(format!("账号 {}", store::task_account_label(t)));
            }
            if !t.model.is_empty() { metas.push(t.model.clone()); }
            if !t.ratio.is_empty() || !t.duration.is_empty() {
                metas.push(format!("{} · {}", t.ratio, t.duration));
            }
            if !t.resolution.is_empty() { metas.push(t.resolution.clone()); }
            if !t.images.is_empty() { metas.push(format!("参考图 {}", t.images.len())); }
            if !t.stage.is_empty() { metas.push(t.stage.clone()); }
            let ml = lab(&metas.join("  ·  "), "cv-task-meta");
            ml.set_halign(Align::Start);
            ml.set_line_wrap(true);
            ml.set_max_width_chars(90);
            card.add(&ml);

            if !t.error.is_empty() {
                let et = format!("[{}{}] {}", t.error_code, if t.error_code.is_empty() { "" } else { " " }, t.error);
                let el = lab(&et, "cv-task-err");
                el.set_halign(Align::Start); el.set_line_wrap(true); el.set_max_width_chars(90);
                card.add(&el);
                let hint = store::error_hint(&t.error_code);
                if !hint.is_empty() {
                    let hl = lab(&format!("排查：{}", hint), "cv-task-hint");
                    hl.set_halign(Align::Start); hl.set_line_wrap(true); hl.set_max_width_chars(90);
                    card.add(&hl);
                }
            }
            if s == "done" && !t.result_path.is_empty() {
                let rl = lab(&format!("成片：{}", t.result_path), "cv-task-meta");
                rl.set_halign(Align::Start); rl.set_line_wrap(true); rl.set_max_width_chars(90);
                rl.set_selectable(true);
                card.add(&rl);
            }
            // 进度条
            let bar_wrap = gtk::Overlay::new();
            let bar_bg = GBox::new(Orientation::Horizontal, 0);
            bar_bg.style_context().add_class("cv-bar");
            bar_bg.set_halign(Align::Fill);
            let fill = GBox::new(Orientation::Horizontal, 0);
            fill.style_context().add_class("cv-bar-fill");
            bar_bg.add(&fill);
            let pct = t.progress.clamp(0, 100);
            // 用宽度请求近似百分比（百分比由容器宽度换算在 GTK 中不便，改用 ProgressBar 的 CSS 更可靠）
            let pb = gtk::ProgressBar::new();
            pb.set_fraction(pct as f64 / 100.0);
            pb.set_show_text(false);
            pb.set_size_request(-1, 5);
            pb.style_context().add_class("cv-progress");
            bar_wrap.add(&pb);
            let _ = &bar_bg; let _ = &fill;
            card.add(&bar_wrap);

            let actions = hbox(6);
            let active = matches!(s, "queued" | "running" | "generating" | "downloading");
            if active {
                let b = btn("取消", "small danger");
                let h = self.handle.clone(); let id = t.id.clone();
                b.connect_clicked(move |_| { h.request_cancel(&id); });
                actions.add(&b);
            }
            if matches!(s, "failed" | "cancelled") {
                let b = btn("重试", "small primary");
                let h = self.handle.clone(); let id = t.id.clone();
                b.connect_clicked(move |_| { h.retry_task(&id); });
                actions.add(&b);
            }
            if s == "done" && !t.result_path.is_empty() {
                let b = btn("打开成片", "small");
                let p = t.result_path.clone();
                b.connect_clicked(move |_| { let _ = std::process::Command::new("xdg-open").arg(&p).spawn(); });
                actions.add(&b);
            }
            let b_del = btn("删除", "small danger");
            let h = self.handle.clone(); let id = t.id.clone();
            let ui = self.self_ref.borrow().clone();
            b_del.connect_clicked(move |_| {
                if let Some(u) = &ui {
                    if confirm(&u.window, "删除任务", "删除这条任务记录？进行中的会先取消。") { h.delete_task(&id); }
                }
            });
            actions.add(&b_del);
            card.add(&actions);
            self.task_box.add(&card);
        }
    }
}

fn fmt_time(ts: i64) -> String {
    if ts <= 0 { return String::new(); }
    use chrono::TimeZone;
    match chrono::Local.timestamp_opt(ts, 0) {
        chrono::LocalResult::Single(d) => d.format("%m-%d %H:%M:%S").to_string(),
        _ => String::new(),
    }
}

fn make_shell(title: &str, subtitle: &str, width: i32, height: i32, x: i32, y: i32) -> (Window, GBox, GBox, Label) {
    let win = Window::new(WindowType::Toplevel);
    win.set_default_size(width, height);
    win.set_decorated(false);
    win.set_position(WindowPosition::None);
    win.move_(x, y);
    win.style_context().add_class("cv-win");
    let root = vbox(0);
    root.style_context().add_class("cv-root");
    win.add(&root);
    let tb = hbox(8);
    tb.style_context().add_class("cv-titlebar");
    let brand = lab(title, "cv-brand");
    brand.set_valign(Align::Center);
    tb.add(&brand);
    let ver = lab(subtitle, "cv-ver");
    ver.set_valign(Align::Center);
    tb.add(&ver);
    let sp = hbox(0); sp.set_hexpand(true); tb.add(&sp);
    let bmin = add_title_button(&win, "—", "");
    let bclose = add_title_button(&win, "×", "cv-tb-close");
    tb.add(&bmin); tb.add(&bclose);
    root.pack_start(&tb, false, false, 0);
    drag_window(&win, &tb);
    let body = vbox(0);
    root.pack_start(&body, true, true, 0);
    (win, root, body, ver)
}

pub fn open_window(parent: Option<&Window>, handle: CanvasHandle) -> Rc<CanvasUi> {
    ensure_css();
    scheduler::start_scheduler(handle.clone());
    server::start_server(handle.clone());
    let (x, y) = (40, 40);
    let _ = parent;
    let (win, _root, body, _ver) = make_shell("豆包画布助手", &format!("Linux 原生版 v{} · 纯 Rust + GTK3", store::CANVAS_VERSION), 1220, 780, x, y);

    // ---- header ----
    let header = hbox(8);
    header.style_context().add_class("cv-header");
    let h1 = lab("画布任务", "cv-h1");
    header.add(&h1);
    let badge = lab("运行 0 ｜ 并发 2", "cv-badge");
    badge.set_valign(Align::Center);
    header.add(&badge);
    let sp = hbox(0); sp.set_hexpand(true); header.add(&sp);
    let b_new = btn("＋ 新建任务", "primary");
    let b_settings = btn("⚙ 设置", "");
    let b_refresh = btn("↻ 刷新", "");
    let b_pause = btn("⏸ 暂停调度", "");
    let b_cancel_all = btn("⏹ 取消全部", "danger");
    let b_clear = btn("🗑 删除全部", "danger");
    for b in [&b_new, &b_settings, &b_refresh, &b_pause, &b_cancel_all, &b_clear] { b.set_valign(Align::Center); }
    header.add(&b_new); header.add(&b_settings); header.add(&b_refresh); header.add(&b_pause); header.add(&b_cancel_all); header.add(&b_clear);
    body.pack_start(&header, false, false, 0);

    // ---- content split ----
    let split = hbox(0);
    split.set_vexpand(true);
    body.pack_start(&split, true, true, 0);

    // sidebar accounts
    let side = vbox(7);
    side.style_context().add_class("cv-side");
    side.set_size_request(292, -1);
    let side_top = hbox(6);
    let stitle = lab("账号池", "cv-side-title");
    stitle.set_hexpand(true); stitle.set_halign(Align::Start);
    let b_add_acc = btn("＋ 添加账号", "small primary");
    side_top.add(&stitle); side_top.add(&b_add_acc);
    side.add(&side_top);
    let ssub = lab("每账号独立 Chromium 资料目录 · 自动轮换 / 冷却 / 次数上限", "cv-side-sub");
    ssub.set_halign(Align::Start); ssub.set_line_wrap(true); ssub.set_max_width_chars(34);
    side.add(&ssub);
    let sc = ScrolledWindow::new(Adjustment::NONE, Adjustment::NONE);
    sc.set_policy(PolicyType::Never, PolicyType::Automatic);
    sc.set_vexpand(true);
    sc.style_context().add_class("cv-scroll");
    let account_box = vbox(0);
    account_box.set_halign(Align::Fill);
    sc.add(&account_box);
    side.add(&sc);
    let side_bottom = hbox(6);
    let b_reset_all = btn("重置全部次数", "small");
    side_bottom.add(&b_reset_all);
    side.add(&side_bottom);
    split.pack_start(&side, false, false, 0);

    // main tasks
    let main = vbox(0);
    main.set_hexpand(true);
    main.set_vexpand(true);
    let mhead = hbox(8);
    mhead.style_context().add_class("cv-header");
    let mt = lab("任务队列", "cv-side-title");
    mt.set_valign(Align::Center);
    let notice = lab("提示：任务由本机 Chromium 驱动；豆包账号首次使用请先点账号卡片「登录」并完成扫码/验证码。", "cv-notice");
    notice.set_hexpand(true); notice.set_halign(Align::Start); notice.set_ellipsize(gtk::pango::EllipsizeMode::End);
    mhead.add(&mt); mhead.add(&notice);
    main.pack_start(&mhead, false, false, 0);
    let tsc = ScrolledWindow::new(Adjustment::NONE, Adjustment::NONE);
    tsc.set_policy(PolicyType::Never, PolicyType::Automatic);
    tsc.set_vexpand(true);
    tsc.style_context().add_class("cv-scroll");
    let task_box = vbox(0);
    task_box.style_context().add_class("cv-tasklist");
    task_box.set_halign(Align::Fill);
    tsc.add(&task_box);
    main.pack_start(&tsc, true, true, 0);
    split.pack_start(&main, true, true, 0);

    let ui = Rc::new(CanvasUi {
        window: win,
        handle,
        account_box,
        task_box,
        badge,
        pause_btn: b_pause.clone(),
        notice,
        last_rev: Cell::new(0),
        self_ref: RefCell::new(None),
    });
    *ui.self_ref.borrow_mut() = Some(ui.clone());

    // callbacks
    {
        let u = ui.clone();
        b_new.connect_clicked(move |_| open_task_dialog(&u));
    }
    {
        let u = ui.clone();
        b_settings.connect_clicked(move |_| open_settings_dialog(&u));
    }
    {
        let u = ui.clone();
        b_refresh.connect_clicked(move |_| { u.refresh(true); u.notice("已刷新状态"); });
    }
    {
        let u = ui.clone();
        b_add_acc.connect_clicked(move |_| open_account_dialog(&u.window, &u, None));
    }
    {
        let u = ui.clone();
        b_pause.connect_clicked(move |_| {
            let paused = u.handle.data.lock().unwrap().settings.paused;
            let next = !paused;
            let cancelled = u.handle.set_paused(next);
            if next {
                u.notice(&format!("已暂停调度，取消了 {} 个进行中/排队任务；再点「继续调度」恢复", cancelled));
            } else {
                u.notice("已继续调度");
            }
            u.refresh(true);
        });
    }
    {
        let u = ui.clone();
        b_cancel_all.connect_clicked(move |_| {
            if confirm(&u.window, "取消全部", "取消所有排队/进行中的任务？") {
                let n = u.handle.cancel_all();
                u.notice(&format!("已取消 {} 个任务", n));
            }
        });
    }
    {
        let u = ui.clone();
        b_clear.connect_clicked(move |_| {
            if confirm(&u.window, "删除全部", "删除全部任务记录？（进行中的任务也会被取消）") {
                let n = u.handle.clear_tasks();
                u.notice(&format!("已删除 {} 条任务记录", n));
            }
        });
    }
    {
        let u = ui.clone();
        b_reset_all.connect_clicked(move |_| {
            u.handle.reset_account_counts(None);
            u.notice("已重置全部账号的使用次数与冷却");
        });
    }
    ui.refresh(true);

    // 定时轮询（与上游 tasks.js 的 2.5s refresh 对齐，原生版 0.8s 更跟手）
    {
        let u2 = ui.clone();
        let w = ui.window.clone();
        gtk::glib::timeout_add_local(Duration::from_millis(800), move || {
            if !w.get_visible() { return gtk::glib::ControlFlow::Continue; }
            u2.refresh(false);
            gtk::glib::ControlFlow::Continue
        });
    }
    ui.window.show_all();
    ui
}

fn combo(items: &[&str], active: &str) -> ComboBoxText {
    let c = ComboBoxText::new();
    for it in items {
        c.append(Some(it), it);
    }
    let cur = if items.contains(&active) { active } else { items.first().copied().unwrap_or("") };
    c.set_active_id(Some(cur));
    c
}

fn entry(text: &str) -> Entry {
    let e = Entry::new();
    e.set_text(text);
    e.style_context().add_class("cv-entry");
    e
}

fn field(parent: &GBox, caption: &str, widget: &impl IsA<gtk::Widget>) {
    let l = lab(caption, "cv-lbl");
    l.set_halign(Align::Start);
    parent.add(&l);
    parent.add(widget);
}

fn open_task_dialog(ui: &Rc<CanvasUi>) {
    let (win, _root, body, _v) = make_shell("新建任务", "画布助手", 640, 540, 320, 120);
    win.set_transient_for(Some(&ui.window));
    let form = vbox(6);
    form.set_margin_start(18); form.set_margin_end(18); form.set_margin_top(12); form.set_margin_bottom(14);
    let title = lab("新建任务", "cv-dlg-title");
    title.set_halign(Align::Start); form.add(&title);
    let lbl = lab("提示词", "cv-lbl"); lbl.set_halign(Align::Start); form.add(&lbl);
    let prompt = TextView::new();
    prompt.set_wrap_mode(gtk::WrapMode::WordChar);
    prompt.set_size_request(-1, 118);
    let psw = ScrolledWindow::new(Adjustment::NONE, Adjustment::NONE);
    psw.add(&prompt);
    form.add(&psw);

    let row1 = hbox(12);
    let c1 = vbox(4); c1.set_hexpand(true);
    let mode = ComboBoxText::new();
    for (id, txt) in [("chat", "对话框"), ("canvas", "画布模式"), ("popup", "外部弹窗"), ("jimeng", "即梦")] { mode.append(Some(id), txt); }
    mode.set_active_id(Some("chat"));
    field(&c1, "执行模式", &mode);
    let c2 = vbox(4); c2.set_hexpand(true);
    let acc = ComboBoxText::new();
    acc.append(Some(""), "自动（留空自动轮换）");
    let accounts = ui.handle.data.lock().unwrap().accounts.clone();
    for a in &accounts {
        acc.append(Some(&a.id), &format!("{}（{}）", a.name, if a.platform == "jimeng" { "即梦" } else { "豆包" }));
    }
    acc.set_active_id(Some(""));
    field(&c2, "账号（留空自动轮换）", &acc);
    row1.add(&c1); row1.add(&c2); form.add(&row1);

    let (settings, all_models): (Settings, Vec<String>) = {
        let p = ui.handle.data.lock().unwrap();
        (p.settings.clone(), MODELS.iter().map(|s| s.to_string()).collect())
    };
    let model_items: Vec<&str> = all_models.iter().map(|s| s.as_str()).collect();
    let row2 = hbox(10);
    let c1 = vbox(4); c1.set_hexpand(true);
    let model = combo(&model_items, &settings.model);
    field(&c1, "模型", &model);
    let c2 = vbox(4);
    let ratio = combo(&["16:9", "9:16", "4:3", "3:4", "1:1"], &settings.ratio);
    c2.set_size_request(100, -1);
    field(&c2, "比例", &ratio);
    let c3 = vbox(4);
    let duration = combo(&["5s", "10s", "15s", "20s", "25s", "30s"], &settings.duration);
    c3.set_size_request(90, -1);
    field(&c3, "时长", &duration);
    let c4 = vbox(4);
    let resolution = combo(&["720P", "1080P", "2K", "4K"], &settings.resolution);
    c4.set_size_request(95, -1);
    field(&c4, "清晰度", &resolution);
    row2.add(&c1); row2.add(&c2); row2.add(&c3); row2.add(&c4); form.add(&row2);

    let row3 = hbox(12);
    let c1 = vbox(4); c1.set_hexpand(true);
    let group = entry("");
    group.set_placeholder_text(Some("例如：组1"));
    field(&c1, "账号分组（可空）", &group);
    let c2 = vbox(4); c2.set_hexpand(true);
    let project = entry("");
    project.set_placeholder_text(Some("例如：项目名（可选）"));
    field(&c2, "项目名（字字动画自动传入，可空）", &project);
    let c3 = vbox(4);
    c3.set_size_request(80, -1);
    let shot = entry("");
    shot.set_placeholder_text(Some("如 17"));
    field(&c3, "分镜号", &shot);
    row3.add(&c1); row3.add(&c2); row3.add(&c3); form.add(&row3);

    let il = lab("参考图路径（每行一张，可空；支持 png/jpg/webp 等）", "cv-lbl"); il.set_halign(Align::Start); form.add(&il);
    let images = TextView::new();
    images.set_size_request(-1, 54);
    let isw = ScrolledWindow::new(Adjustment::NONE, Adjustment::NONE);
    isw.add(&images); form.add(&isw);

    let foot = hbox(8);
    let hint = lab("", "cv-acc-err");
    hint.set_hexpand(true); hint.set_halign(Align::Start); hint.set_line_wrap(true);
    let b_cancel = btn("取消", "");
    let b_go = btn("提交任务", "primary");
    foot.add(&hint); foot.add(&b_cancel); foot.add(&b_go);
    form.add(&foot);
    body.pack_start(&form, true, true, 0);

    {
        let w = win.clone();
        b_cancel.connect_clicked(move |_| w.close());
    }
    {
        let w = win.clone();
        let h = ui.handle.clone();
        let ui2 = ui.clone();
        let prompt = prompt.clone();
        let mode = mode.clone();
        let acc = acc.clone();
        let model = model.clone();
        let ratio = ratio.clone();
        let duration = duration.clone();
        let resolution = resolution.clone();
        let group = group.clone();
        let project = project.clone();
        let shot = shot.clone();
        let images = images.clone();
        let hint = hint.clone();
        b_go.connect_clicked(move |_| {
            let buf = prompt.buffer().unwrap();
            let p = buf.text(&buf.start_iter(), &buf.end_iter(), false).map(|s| s.to_string()).unwrap_or_default();
            if p.trim().is_empty() { hint.set_text("请输入提示词"); return; }
            let ib = images.buffer().unwrap();
            let imgs: Vec<String> = ib.text(&ib.start_iter(), &ib.end_iter(), false).map(|s| s.to_string()).unwrap_or_default()
                .lines().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
            let payload = json!({
                "prompt": p,
                "images": imgs,
                "mode": mode.active_id().map(|s| s.to_string()).unwrap_or_else(|| "chat".into()),
                "account": acc.active_id().map(|s| s.to_string()).unwrap_or_default(),
                "account_group": group.text().to_string(),
                "model": model.active_id().map(|s| s.to_string()).unwrap_or_default(),
                "ratio": ratio.active_id().map(|s| s.to_string()).unwrap_or_default(),
                "duration": duration.active_id().map(|s| s.to_string()).unwrap_or_default(),
                "resolution": resolution.active_id().map(|s| s.to_string()).unwrap_or_default(),
                "project": project.text().to_string(),
                "shot": shot.text().to_string(),
            });
            match h.create_task(&payload) {
                Ok(t) => {
                    ui2.notice(&format!("已提交任务 {}，调度器将自动选择账号执行", t.id.chars().take(10).collect::<String>()));
                    w.close();
                    ui2.refresh(true);
                }
                Err(e) => hint.set_text(&e),
            }
        });
    }
    win.show_all();
}

fn open_settings_dialog(ui: &Rc<CanvasUi>) {
    let s: Settings = ui.handle.data.lock().unwrap().settings.clone();
    let (win, _root, body, _v) = make_shell("设置", "画布助手", 640, 640, 330, 100);
    win.set_transient_for(Some(&ui.window));
    let form = vbox(8);
    form.set_margin_start(18); form.set_margin_end(18); form.set_margin_top(12); form.set_margin_bottom(14);
    let title = lab("设置", "cv-dlg-title"); title.set_halign(Align::Start); form.add(&title);

    fn row(caption: &str, widget: &impl IsA<gtk::Widget>, form: &GBox) {
        let r = hbox(10);
        let l = lab(caption, "cv-lbl");
        l.set_size_request(240, -1); l.set_halign(Align::Start);
        r.add(&l);
        widget.set_hexpand(true);
        r.add(widget);
        form.add(&r);
    }
    let maxc = entry(&s.max_concurrency.to_string());
    row("最大并发任务数（1–50，自己决定）", &maxc, &form);
    let timeout = entry(&s.timeout_sec.to_string());
    row("等待成片超时（秒，60–7200）", &timeout, &form);
    let nudge = entry(&s.nudge_text);
    row("未生成时自动回复内容", &nudge, &form);
    let model = combo(&MODELS, &s.model);
    row("默认模型（豆包）", &model, &form);
    let ratio = entry(&s.ratio);
    row("默认比例（如 16:9）", &ratio, &form);
    let duration = entry(&s.duration);
    row("默认时长（如 15s）", &duration, &form);
    let resolution = entry(&s.resolution);
    row("默认清晰度（720P/1080P/2K/4K）", &resolution, &form);

    let dlrow = hbox(8);
    let dll = lab("成片保存目录（留空=默认）", "cv-lbl"); dll.set_size_request(240, -1); dll.set_halign(Align::Start);
    let dldir = entry(&s.downloads_dir);
    let b_pick = btn("📁 选择", "small");
    dlrow.add(&dll); dlrow.add(&dldir); dlrow.add(&b_pick);
    form.add(&dlrow);

    let jm_model = combo(&MODELS, &s.jimeng_model);
    row("即梦默认模型", &jm_model, &form);
    let jm_ratio = entry(&s.jimeng_ratio);
    row("即梦默认比例", &jm_ratio, &form);
    let jm_res = entry(&s.jimeng_resolution);
    row("即梦默认清晰度", &jm_res, &form);
    let jm_dur = entry(&s.jimeng_duration);
    row("即梦默认时长（auto=按分镜自动）", &jm_dur, &form);

    let auto_sh = CheckButton::with_label("全部任务结束后发送桌面通知（Linux 原生版不自动关机）");
    auto_sh.set_active(s.auto_shutdown);
    form.add(&auto_sh);

    let foot_extra = hbox(8);
    let b_open_data = btn("打开数据目录", "small");
    let b_open_dl = btn("打开下载目录", "small");
    foot_extra.add(&b_open_data); foot_extra.add(&b_open_dl);
    form.add(&foot_extra);

    let foot = hbox(8);
    let hint = lab("", "cv-acc-err"); hint.set_hexpand(true); hint.set_halign(Align::Start);
    let b_cancel = btn("取消", "");
    let b_save = btn("保存设置", "primary");
    foot.add(&hint); foot.add(&b_cancel); foot.add(&b_save);
    form.add(&foot);
    body.pack_start(&form, true, true, 0);

    {
        let w = win.clone();
        b_cancel.connect_clicked(move |_| w.close());
    }
    {
        let w = win.clone();
        let dldir2 = dldir.clone();
        let start = dldir.text().to_string();
        b_pick.connect_clicked(move |_| {
            if let Some(p) = pick_folder(&w, &start) { dldir2.set_text(&p); }
        });
    }
    {
        let h = ui.handle.clone();
        let data_dir = h.dir.to_string_lossy().to_string();
        b_open_data.connect_clicked(move |_| { let _ = std::process::Command::new("xdg-open").arg(&data_dir).spawn(); });
    }
    {
        let h = ui.handle.clone();
        b_open_dl.connect_clicked(move |_| {
            let d = h.data.lock().unwrap().settings.downloads_dir.clone();
            let _ = std::fs::create_dir_all(&d);
            let _ = std::process::Command::new("xdg-open").arg(&d).spawn();
        });
    }
    {
        let w = win.clone();
        let h = ui.handle.clone();
        let ui2 = ui.clone();
        let maxc = maxc.clone(); let timeout = timeout.clone(); let nudge = nudge.clone();
        let model = model.clone(); let ratio = ratio.clone(); let duration = duration.clone(); let resolution = resolution.clone();
        let dldir = dldir.clone(); let jm_model = jm_model.clone(); let jm_ratio = jm_ratio.clone(); let jm_res = jm_res.clone(); let jm_dur = jm_dur.clone();
        let hint = hint.clone();
        b_save.connect_clicked(move |_| {
            let mc: i64 = maxc.text().trim().parse().unwrap_or(2);
            let to: i64 = timeout.text().trim().parse().unwrap_or(1800);
            if !(1..=50).contains(&mc) { hint.set_text("最大并发需在 1–50 之间"); return; }
            if !(60..=7200).contains(&to) { hint.set_text("等待超时需在 60–7200 秒之间"); return; }
            let payload = json!({
                "max_concurrency": mc,
                "timeout_sec": to,
                "nudge_text": nudge.text().to_string(),
                "model": model.active_id().map(|s| s.to_string()).unwrap_or_default(),
                "ratio": ratio.text().to_string(), "duration": duration.text().to_string(), "resolution": resolution.text().to_string(),
                "downloads_dir": dldir.text().to_string(),
                "jimeng_model": jm_model.active_id().map(|s| s.to_string()).unwrap_or_default(),
                "jimeng_ratio": jm_ratio.text().to_string(), "jimeng_resolution": jm_res.text().to_string(), "jimeng_duration": jm_dur.text().to_string(),
                "auto_shutdown": auto_sh.is_active(),
            });
            match h.update_settings(&payload) {
                Ok(()) => { ui2.notice("设置已保存"); w.close(); ui2.refresh(true); }
                Err(e) => hint.set_text(&e),
            }
        });
    }
    win.show_all();
}

fn open_account_dialog(parent: &Window, ui: &Rc<CanvasUi>, editing: Option<Account>) {
    let is_edit = editing.is_some();
    let a = editing.clone().unwrap_or_default();
    let (win, _root, body, _v) = make_shell(if is_edit { "编辑账号" } else { "添加账号" }, "画布助手", 470, 480, 400, 150);
    win.set_transient_for(Some(parent));
    let form = vbox(8);
    form.set_margin_start(18); form.set_margin_end(18); form.set_margin_top(12); form.set_margin_bottom(14);
    let title = lab(if is_edit { "编辑账号" } else { "添加账号" }, "cv-dlg-title"); title.set_halign(Align::Start); form.add(&title);

    let name_label = lab("账号名称", "cv-lbl"); name_label.set_halign(Align::Start); form.add(&name_label);
    let default_name = if is_edit { a.name.clone() } else { format!("账号 {}", ui.handle.data.lock().unwrap().accounts.len() + 1) };
    let name = entry(&default_name);
    form.add(&name);

    let plat_label = lab("平台", "cv-lbl"); plat_label.set_halign(Align::Start); form.add(&plat_label);
    let plat = ComboBoxText::new();
    plat.append(Some("doubao"), "豆包（www.doubao.com）");
    plat.append(Some("jimeng"), "即梦（jimeng.jianying.com）");
    plat.set_active_id(Some(if a.platform == "jimeng" { "jimeng" } else { "doubao" }));
    form.add(&plat);

    let group_label = lab("账号分组（可空）", "cv-lbl"); group_label.set_halign(Align::Start); form.add(&group_label);
    let group = entry(&a.group);
    form.add(&group);

    let limit_label = lab("使用次数上限（0=不限）", "cv-lbl"); limit_label.set_halign(Align::Start); form.add(&limit_label);
    let limit = entry(&a.limit.to_string());
    form.add(&limit);

    let enabled = CheckButton::with_label("启用参与自动调度");
    enabled.set_active(if is_edit { a.enabled } else { true });
    form.add(&enabled);

    let hint = lab("添加后点账号卡片「登录」，在独立 Chromium 窗口里扫码/登录；每个账号使用独立资料目录。", "cv-side-sub");
    hint.set_halign(Align::Start); hint.set_line_wrap(true); hint.set_max_width_chars(30);

    let foot = hbox(8);
    let spacer = hbox(0); spacer.set_hexpand(true);
    let b_cancel = btn("取消", "");
    let b_ok = btn(if is_edit { "保存修改" } else { "添加账号" }, "primary");
    foot.add(&hint); foot.add(&spacer); foot.add(&b_cancel); foot.add(&b_ok);
    form.pack_end(&foot, false, false, 0);
    body.pack_start(&form, true, true, 0);

    {
        let w = win.clone();
        b_cancel.connect_clicked(move |_| w.close());
    }
    {
        let w = win.clone();
        let h = ui.handle.clone();
        let ui2 = ui.clone();
        let name = name.clone(); let plat = plat.clone(); let group = group.clone(); let limit = limit.clone(); let enabled = enabled.clone();
        let edit_id = if is_edit { Some(a.id.clone()) } else { None };
        b_ok.connect_clicked(move |_| {
            let limit_n: i64 = limit.text().trim().parse().unwrap_or(0).max(0);
            if let Some(id) = &edit_id {
                h.update_account(id, json!({
                    "name": name.text().to_string(), "platform": plat.active_id().map(|s| s.to_string()).unwrap_or_else(|| "doubao".into()),
                    "group": group.text().to_string(), "limit": limit_n, "enabled": enabled.is_active(),
                }));
                ui2.notice("账号已更新");
            } else {
                let acc = h.add_account(&name.text(), &plat.active_id().map(|s| s.to_string()).unwrap_or_else(|| "doubao".into()), &group.text(), limit_n);
                h.update_account(&acc.id, json!({"enabled": enabled.is_active()}));
                ui2.notice(&format!("已添加账号「{}」，点「登录」打开独立浏览器登录", acc.name));
            }
            w.close();
            ui2.refresh(true);
        });
    }
    win.show_all();
}

// 保留给后续脚本/测试：直接触发打开窗口并让主循环运行
pub fn run_standalone(handle: CanvasHandle) {
    if !gtk::is_initialized_main_thread() {
        if gtk::init().is_err() {
            eprintln!("无法初始化 GTK3（请确认 DISPLAY 已设置）");
            return;
        }
    }
    let _ui = open_window(None, handle);
    gtk::main();
}