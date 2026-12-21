use crate::model::{self, Rule};
use crate::tracer::{self, TraceEvent, TraceMsg};
use gtk::prelude::*;
use gtk::{gdk_pixbuf, glib};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::Arc;
use std::time::Duration;

fn lbl(text: &str, class: &str) -> gtk::Label {
    let l = gtk::Label::new(Some(text));
    for c in class.split_whitespace() { l.style_context().add_class(c); }
    l
}
fn btn(text: &str, class: &str) -> gtk::Button {
    let b = gtk::Button::with_label(text);
    for c in class.split_whitespace() { b.style_context().add_class(c); }
    b
}
fn vbox(spacing: i32) -> gtk::Box { gtk::Box::new(gtk::Orientation::Vertical, spacing) }
fn hbox(spacing: i32) -> gtk::Box { gtk::Box::new(gtk::Orientation::Horizontal, spacing) }
fn clear<C: IsA<gtk::Container>>(container: &C) {
    let kids: Vec<gtk::Widget> = container.children();
    for k in kids { container.remove(&k); }
}

pub struct App {
    pub window: gtk::Window,
    rules: RefCell<Vec<Rule>>,
    rx: RefCell<Option<Receiver<TraceMsg>>>,
    stop: RefCell<Option<Arc<AtomicBool>>>,
    root_pid: Cell<i32>,
    running: Cell<bool>,
    rules_list: gtk::ListBox,
    rules_count: gtk::Label,
    events_list: gtk::ListBox,
    event_log: RefCell<Vec<TraceEvent>>,
    cmd_entry: gtk::Entry,
    status_label: gtk::Label,
    toast_label: gtk::Label,
    l_count: gtk::Label,
    l_deny: gtk::Label,
    l_allow: gtk::Label,
    l_audit: gtk::Label,
    start_btn: gtk::Button,
    stop_btn: gtk::Button,
    only_hit: Cell<bool>,
    scroller: gtk::ScrolledWindow,
}

impl App {
    fn rc(&self) -> Rc<App> {
        unsafe {
            let raw = self as *const App;
            Rc::increment_strong_count(raw);
            Rc::from_raw(raw)
        }
    }
    fn toast(&self, msg: &str) {
        self.toast_label.set_text(msg);
    }
    fn new() -> Rc<App> {
        let window = gtk::Window::new(gtk::WindowType::Toplevel);
        window.set_title("MiniHIPS 原生版");
        window.set_default_size(1180, 820);
        window.set_size_request(980, 700);
        if let Ok(pb) = gdk_pixbuf::Pixbuf::from_read(&include_bytes!("../assets/app-icon.png")[..]) {
            window.set_icon(Some(&pb));
        }
        let rules = RefCell::new(model::load_rules(None));

        let root = vbox(0);
        root.set_hexpand(true); root.set_vexpand(true);

        // 顶栏
        let header = hbox(12);
        header.style_context().add_class("header");
        header.set_margin_start(18); header.set_margin_end(18); header.set_margin_top(12); header.set_margin_bottom(12);
        if let Ok(pb) = gdk_pixbuf::Pixbuf::from_read(&include_bytes!("../assets/app-icon.png")[..]) {
            let scaled = pb.scale_simple(34, 34, gdk_pixbuf::InterpType::Bilinear).unwrap_or(pb);
            let img = gtk::Image::from_pixbuf(Some(&scaled));
            header.pack_start(&img, false, false, 0);
        }
        let hv = vbox(0);
        hv.pack_start(&lbl("MiniHIPS", "app-title"), false, false, 0);
        hv.pack_start(&lbl("Linux 原生进程级文件访问控制 · ptrace 实时拦截", "app-sub"), false, false, 0);
        header.pack_start(&hv, false, false, 0);
        let spacer = gtk::Box::new(gtk::Orientation::Horizontal, 0); spacer.set_hexpand(true);
        header.pack_start(&spacer, true, true, 0);
        let toast_label = lbl("规则保存在 ~/.config/minihips-native/rules.json", "toast");
        toast_label.set_ellipsize(gtk::pango::EllipsizeMode::End);
        header.pack_end(&toast_label, false, false, 0);
        root.pack_start(&header, false, false, 0);

        let body = hbox(16);
        body.set_margin_start(18); body.set_margin_end(18); body.set_margin_bottom(18);
        body.set_hexpand(true); body.set_vexpand(true);

        // 左栏：规则
        let left = vbox(10);
        left.set_size_request(430, -1);
        left.set_hexpand(false);
        let rule_head = hbox(8);
        rule_head.pack_start(&lbl("权限规则", "card-title"), false, false, 0);
        let rules_count = lbl("", "muted");
        rule_head.pack_start(&rules_count, false, false, 0);
        let sp = gtk::Box::new(gtk::Orientation::Horizontal, 0); sp.set_hexpand(true);
        rule_head.pack_start(&sp, true, true, 0);
        let reset_btn = btn("恢复默认", "btn-ghost btn-sm");
        rule_head.pack_end(&reset_btn, false, false, 0);
        let save_btn = btn("保存规则", "btn-ghost btn-sm");
        rule_head.pack_end(&save_btn, false, false, 0);
        left.pack_start(&rule_head, false, false, 0);

        let form = vbox(8);
        for c in "card form-card".split_whitespace() { form.style_context().add_class(c); }
        form.set_margin_top(0);
        let frow1 = hbox(8);
        let proc_entry = gtk::Entry::new();
        proc_entry.set_placeholder_text(Some("进程名，如 cat（留空 = 任意 *）"));
        proc_entry.style_context().add_class("entry"); proc_entry.set_hexpand(true);
        let path_entry = gtk::Entry::new();
        path_entry.set_placeholder_text(Some("路径通配，如 **/secret* 或 /etc/shadow"));
        path_entry.style_context().add_class("entry"); path_entry.set_hexpand(true);
        frow1.pack_start(&proc_entry, false, false, 0); frow1.pack_start(&path_entry, true, true, 0);
        form.pack_start(&frow1, false, false, 0);
        let frow2 = hbox(8);
        let access_combo = gtk::ComboBoxText::new();
        for (id, text) in [("any", "任意访问"), ("read", "读取"), ("write", "写入")] { access_combo.append(Some(id), text); }
        access_combo.set_active_id(Some("read")); access_combo.style_context().add_class("combo");
        let action_combo = gtk::ComboBoxText::new();
        for (id, text) in [("deny", "拒绝（EACCES）"), ("allow", "允许"), ("audit", "仅审计")] { action_combo.append(Some(id), text); }
        action_combo.set_active_id(Some("deny")); action_combo.style_context().add_class("combo");
        let add_btn = btn("＋ 添加规则", "btn-primary btn-sm");
        frow2.pack_start(&access_combo, false, false, 0); frow2.pack_start(&action_combo, false, false, 0);
        let sp2 = gtk::Box::new(gtk::Orientation::Horizontal, 0); sp2.set_hexpand(true);
        frow2.pack_start(&sp2, true, true, 0); frow2.pack_end(&add_btn, false, false, 0);
        form.pack_start(&frow2, false, false, 0);
        left.pack_start(&form, false, false, 0);

        let rules_scroll = gtk::ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>);
        rules_scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
        rules_scroll.set_vexpand(true); rules_scroll.style_context().add_class("scroll");
        let rules_list = gtk::ListBox::new();
        rules_list.set_selection_mode(gtk::SelectionMode::None);
        rules_list.style_context().add_class("list-plain");
        for c in "list-row".split_whitespace() { rules_list.style_context().add_class(c); }
        rules_scroll.add(&rules_list);
        left.pack_start(&rules_scroll, true, true, 0);
        body.pack_start(&left, false, false, 0);

        // 右栏：监控
        let right = vbox(10);
        right.set_hexpand(true);
        let mon_card = vbox(10);
        for c in "card".split_whitespace() { mon_card.style_context().add_class(c); }
        let mh = hbox(8);
        mh.pack_start(&lbl("受控进程监控", "card-title"), false, false, 0);
        let status_label = lbl("空闲", "status-pill idle");
        mh.pack_start(&status_label, false, false, 0);
        let spm = gtk::Box::new(gtk::Orientation::Horizontal, 0); spm.set_hexpand(true);
        mh.pack_start(&spm, true, true, 0);
        let only_hit_btn = btn("仅看命中", "toggle-btn");
        mh.pack_end(&only_hit_btn, false, false, 0);
        clear_btn_init(&mh);
        let clear_btn = btn("清空日志", "btn-ghost btn-sm");
        mh.pack_end(&clear_btn, false, false, 0);
        mon_card.pack_start(&mh, false, false, 0);

        let cmd_row = hbox(8);
        let cmd_entry = gtk::Entry::new();
        cmd_entry.set_placeholder_text(Some("输入要监控的命令，如：cat /tmp/minihips-test/secret.txt"));
        cmd_entry.set_text("cat /tmp/mh_test/secret.txt");
        cmd_entry.style_context().add_class("entry"); cmd_entry.set_hexpand(true);
        let start_btn = btn("▶ 开始监控", "btn-primary");
        let stop_btn = btn("■ 停止", "btn-danger"); stop_btn.set_sensitive(false);
        cmd_row.pack_start(&cmd_entry, true, true, 0);
        cmd_row.pack_start(&start_btn, false, false, 0);
        cmd_row.pack_start(&stop_btn, false, false, 0);
        mon_card.pack_start(&cmd_row, false, false, 0);

        let stats = hbox(10);
        let (card_count, l_count) = stat_card("事件总数", "0", "stat-blue");
        let (card_deny, l_deny) = stat_card("已拒绝", "0", "stat-red");
        let (card_allow, l_allow) = stat_card("允许", "0", "stat-green");
        let (card_audit, l_audit) = stat_card("审计", "0", "stat-amber");
        stats.pack_start(&card_count, true, true, 0); stats.pack_start(&card_deny, true, true, 0);
        stats.pack_start(&card_allow, true, true, 0); stats.pack_start(&card_audit, true, true, 0);
        mon_card.pack_start(&stats, false, false, 0);
        right.pack_start(&mon_card, false, false, 0);

        let ev_scroll = gtk::ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>);
        ev_scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
        ev_scroll.set_vexpand(true); ev_scroll.style_context().add_class("scroll");
        let events_list = gtk::ListBox::new();
        events_list.set_selection_mode(gtk::SelectionMode::None);
        for c in "event-list".split_whitespace() { events_list.style_context().add_class(c); }
        ev_scroll.add(&events_list);
        let event_box = vbox(8);
        event_box.style_context().add_class("card");
        event_box.set_vexpand(true);
        let ev_head = hbox(8);
        ev_head.pack_start(&lbl("实时访问事件", "card-title"), false, false, 0);
        ev_head.pack_start(&lbl("命中 deny 的策略会给进程返回 EACCES", "muted"), false, false, 0);
        event_box.pack_start(&ev_head, false, false, 0);
        event_box.pack_start(&ev_scroll, true, true, 0);
        right.pack_start(&event_box, true, true, 0);

        let foot = lbl("拦截范围：由本应用启动的命令及其 fork/clone 子进程的 open / openat / openat2。默认策略：拒绝读取 /etc/shadow、SSH 私钥与 *secret* 路径；*.key 仅审计。", "footnote");
        foot.set_line_wrap(true);
        right.pack_start(&foot, false, false, 0);
        body.pack_start(&right, true, true, 0);
        root.pack_start(&body, true, true, 0);

        window.add(&root);

        let app = Rc::new(App {
            window: window.clone(), rules, rx: RefCell::new(None), stop: RefCell::new(None),
            root_pid: Cell::new(0), running: Cell::new(false),
            rules_list, rules_count, events_list, event_log: RefCell::new(Vec::new()),
            cmd_entry, status_label, toast_label, l_count, l_deny, l_allow, l_audit,
            start_btn: start_btn.clone(), stop_btn: stop_btn.clone(), only_hit: Cell::new(false), scroller: ev_scroll,
        });
        app.apply_css();
        app.render_rules();
        app.update_counters();
        app.render_events();

        // 添加规则
        {
            let a = app.rc();
            let p = proc_entry.clone(); let pa = path_entry.clone(); let ac = access_combo.clone(); let aa = action_combo.clone();
            add_btn.connect_clicked(move |_| {
                let path = pa.text().to_string();
                if path.trim().is_empty() { a.toast("请填写路径通配，例如 **/secret*"); return; }
                let rule = Rule::new(&p.text(), &path, ac.active_id().unwrap_or_else(|| "any".into()).as_str(), aa.active_id().unwrap_or_else(|| "deny".into()).as_str(), "自定义策略");
                a.rules.borrow_mut().push(rule);
                if let Err(e) = model::save_rules(&a.rules.borrow()) { a.toast(&format!("保存失败：{e}")); } else { a.toast("已添加并保存规则"); }
                pa.set_text("");
                a.render_rules();
            });
        }
        {
            let a = app.rc();
            save_btn.connect_clicked(move |_| {
                match model::save_rules(&a.rules.borrow()) { Ok(_) => a.toast("规则已保存"), Err(e) => a.toast(&format!("保存失败：{e}")) }
            });
        }
        {
            let a = app.rc();
            reset_btn.connect_clicked(move |_| {
                *a.rules.borrow_mut() = model::default_rules();
                let _ = model::save_rules(&a.rules.borrow());
                a.render_rules(); a.toast("已恢复默认规则");
            });
        }
        {
            let a = app.rc();
            let sb = start_btn.clone(); let stb = stop_btn.clone();
            start_btn.connect_clicked(move |_| {
                if a.running.get() { return; }
                let cmd = a.cmd_entry.text().to_string();
                if cmd.trim().is_empty() { a.toast("请输入要监控的命令"); return; }
                let _ = model::save_rules(&a.rules.borrow());
                let (tx, rx) = mpsc::channel();
                *a.rx.borrow_mut() = Some(rx);
                let stop = Arc::new(AtomicBool::new(false));
                *a.stop.borrow_mut() = Some(stop.clone());
                let rules = a.rules.borrow().clone();
                a.running.set(true);
                sb.set_sensitive(false); stb.set_sensitive(true);
                a.status_label.set_text("启动中…");
                a.set_status_class("status-pill busy");
                a.toast(&format!("开始监控：{cmd}"));
                std::thread::spawn(move || {
                    if let Err(e) = tracer::run_traced(&cmd, rules, tx, stop) {
                        // 错误通过独立线程消息无法回传时直接打印；正常路径由 Finished 回传
                        eprintln!("MiniHIPS tracer error: {e}");
                    }
                });
            });
        }
        {
            let a = app.rc();
            stop_btn.connect_clicked(move |_| {
                if !a.running.get() { return; }
                if let Some(s) = a.stop.borrow().as_ref() { s.store(true, Ordering::Relaxed); }
                let pid = a.root_pid.get();
                if pid > 1 { tracer::kill_group(pid); }
                a.status_label.set_text("正在停止…");
                a.set_status_class("status-pill busy");
            });
        }
        {
            let a = app.rc();
            clear_btn.connect_clicked(move |_| {
                a.event_log.borrow_mut().clear();
                a.render_events();
                a.update_counters();
                a.toast("已清空界面事件日志");
            });
        }
        {
            let a = app.rc();
            let ohb = only_hit_btn.clone();
            only_hit_btn.connect_clicked(move |_| {
                let v = !a.only_hit.get(); a.only_hit.set(v);
                if v { ohb.style_context().add_class("toggle-active"); } else { ohb.style_context().remove_class("toggle-active"); }
                a.render_events();
            });
        }
        // 定时拉取追踪事件
        {
            let a = app.rc();
            glib::timeout_add_local(Duration::from_millis(80), move || { a.pump(); glib::ControlFlow::Continue });
        }
        app
    }

    fn set_status_class(&self, class: &str) {
        let ctx = self.status_label.style_context();
        for c in ["idle", "busy", "ok", "fail"] { ctx.remove_class(&format!("status-pill {c}").replace("status-pill ", "")); }
        let _ = class;
        // 重新设置完整类
        self.status_label.style_context().add_class(class.trim_start_matches("status-pill "));
    }

    fn apply_css(&self) {
        let css = r#"
        window { background-color: #0b1220; color: #e6edf7; font-family: "Noto Sans CJK SC", "Noto Sans", sans-serif; }
        .header { background-color: #0f1a2e; border-bottom: 1px solid #1e2d47; }
        .app-title { color: #f1f7ff; font-size: 19px; font-weight: 800; }
        .app-sub { color: #7e93b3; font-size: 11px; }
        .toast { color: #7dd3fc; font-size: 11px; }
        .card { background-color: #101c31; border: 1px solid #1d2e4a; border-radius: 14px; padding: 14px; }
        .form-card { background-color: #0e182a; padding: 12px; }
        .card-title { color: #e2ecfb; font-size: 15px; font-weight: 700; }
        .muted { color: #7f93b2; font-size: 11px; }
        .footnote { color: #667c9c; font-size: 11px; }
        .scroll, .scroll viewport { background-color: transparent; border: none; }
        list, .list-plain, .event-list { background-color: transparent; color: #dbe6f6; }
        row { background-color: transparent; padding: 0; }
        .rule-card { background-color: #0c1729; border: 1px solid #1c2c46; border-radius: 11px; padding: 11px 12px; margin: 4px 0; }
        .rule-path { color: #93c5fd; font-family: "DejaVu Sans Mono", monospace; font-size: 12px; }
        .rule-note { color: #6c82a3; font-size: 10px; }
        .badge { border-radius: 999px; padding: 2px 8px; font-size: 10px; font-weight: 700; }
        .badge-deny { background-color: #3a1218; color: #fb7185; }
        .badge-allow { background-color: #0f2d24; color: #4ade80; }
        .badge-audit { background-color: #3a2a0c; color: #fbbf24; }
        .badge-proc { background-color: #172a45; color: #93c5fd; }
        .badge-access { background-color: #1c2a40; color: #9fb3cf; }
        .entry { background-color: #0a1424; color: #e7f0ff; border: 1px solid #253a5a; border-radius: 9px; padding: 7px 10px; min-height: 20px; }
        .entry:focus { border-color: #22d3ee; }
        button { background-image: none; background-color: #17263e; color: #dce8f8; border: 1px solid #263d60; border-radius: 9px; padding: 8px 13px; box-shadow: none; text-shadow: none; -gtk-icon-shadow: none; }
        button:hover { background-color: #1f3250; border-color: #33527d; }
        button:disabled { opacity: 0.45; }
        .btn-primary { background-color: #0891b2; border-color: #22d3ee; color: #f0fdff; font-weight: 700; }
        .btn-primary:hover { background-color: #06a6cc; }
        .btn-danger { background-color: #3a1218; border-color: #7f1d2d; color: #fecdd3; }
        .btn-danger:hover { background-color: #4c1820; }
        .btn-ghost { background-color: transparent; border-color: #243a5a; color: #9db4d2; }
        .btn-sm { padding: 5px 9px; font-size: 11px; }
        .toggle-btn { padding: 5px 9px; font-size: 11px; background-color: transparent; color: #8fa6c4; }
        .toggle-active { background-color: #12364a; border-color: #22d3ee; color: #a5f3fc; }
        .status-pill { border-radius: 999px; padding: 2px 9px; font-size: 10px; font-weight: 700; }
        .idle { background-color: #1b2a42; color: #93a9c7; }
        .busy { background-color: #0c3a4c; color: #67e8f9; }
        .ok { background-color: #0f2d24; color: #4ade80; }
        .fail { background-color: #3a1218; color: #fb7185; }
        .stat { border-radius: 11px; padding: 10px 12px; background-color: #0c1729; border: 1px solid #1c2c46; }
        .stat-label { color: #7e93b3; font-size: 11px; }
        .stat-num { font-size: 22px; font-weight: 800; }
        .stat-blue { color: #7dd3fc; } .stat-red { color: #fb7185; } .stat-green { color: #4ade80; } .stat-amber { color: #fbbf24; }
        .event-row { border-bottom: 1px solid #16263e; padding: 8px 4px; }
        .event-time { color: #667b9a; font-family: "DejaVu Sans Mono", monospace; font-size: 10px; }
        .event-proc { color: #e2ecfb; font-family: "DejaVu Sans Mono", monospace; font-size: 12px; font-weight: 700; }
        .event-path { color: #a9bfdc; font-family: "DejaVu Sans Mono", monospace; font-size: 11px; }
        .event-rule { color: #62789a; font-size: 10px; }
        .empty { color: #62789a; padding: 30px; }
        combobox button { background-image: none; background-color: #0a1424; color: #e7f0ff; border: 1px solid #253a5a; border-radius: 9px; padding: 5px 9px; box-shadow: none; }
        combobox cellview { color: #e7f0ff; background-color: transparent; }
        combobox arrow { color: #9db4d2; }
        combobox window.popup, combobox window.popup menuitem { background-color: #101c31; color: #e7f0ff; }
        switch { background-color: #22364f; border: 1px solid #2f496a; border-radius: 999px; }
        switch:checked { background-color: #0891b2; border-color: #22d3ee; }
        switch slider { background-color: #e6f6ff; border-radius: 999px; min-width: 15px; min-height: 15px; }
        "#;
        let provider = gtk::CssProvider::new();
        provider.load_from_data(css.as_bytes()).ok();
        gtk::StyleContext::add_provider_for_screen(&gtk::gdk::Screen::default().expect("screen"), &provider, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
    }

    fn render_rules(&self) {
        clear(&self.rules_list);
        let rules = self.rules.borrow().clone();
        self.rules_count.set_text(&format!("· {} 条", rules.len()));
        for r in rules {
            let row = gtk::ListBoxRow::new();
            row.set_activatable(false); row.set_selectable(false);
            row.style_context().add_class("rule-card");
            let v = vbox(6);
            let head = hbox(7);
            let badge = lbl(r.action_label(), match r.action.as_str() { "deny" => "badge badge-deny", "audit" => "badge badge-audit", _ => "badge badge-allow" });
            head.pack_start(&badge, false, false, 0);
            head.pack_start(&lbl(&format!("进程 {}", r.process), "badge badge-proc"), false, false, 0);
            head.pack_start(&lbl(r.access_label(), "badge badge-access"), false, false, 0);
            let sp = gtk::Box::new(gtk::Orientation::Horizontal, 0); sp.set_hexpand(true);
            head.pack_start(&sp, true, true, 0);
            let del = btn("删除", "btn-ghost btn-sm");
            let a = self.rc(); let id = r.id.clone();
            let a_del = a.clone(); let id_del = id.clone();
            del.connect_clicked(move |_| {
                a_del.rules.borrow_mut().retain(|x| x.id != id_del);
                let _ = model::save_rules(&a_del.rules.borrow());
                a_del.render_rules(); a_del.toast("已删除规则");
            });
            head.pack_end(&del, false, false, 0);
            let sw = gtk::Switch::new();
            sw.set_active(r.enabled); sw.set_valign(gtk::Align::Center);
            sw.connect_state_set(move |_, state| {
                { let mut rs = a.rules.borrow_mut(); if let Some(x) = rs.iter_mut().find(|x| x.id == id) { x.enabled = state; } }
                let _ = model::save_rules(&a.rules.borrow());
                a.toast(if state { "规则已启用" } else { "规则已停用" });
                glib::Propagation::Proceed
            });
            head.pack_end(&sw, false, false, 0);
            v.pack_start(&head, false, false, 0);
            let path_lbl = lbl(&r.path, "rule-path");
            path_lbl.set_ellipsize(gtk::pango::EllipsizeMode::Middle);
            path_lbl.set_tooltip_text(Some(&r.path));
            path_lbl.set_xalign(0.0);
            v.pack_start(&path_lbl, false, false, 0);
            if !r.note.is_empty() { let n = lbl(&r.note, "rule-note"); n.set_line_wrap(true); n.set_xalign(0.0); v.pack_start(&n, false, false, 0); }
            row.add(&v);
            self.rules_list.add(&row);
        }
        self.rules_list.show_all();
    }

    fn render_events(&self) {
        clear(&self.events_list);
        let logs = self.event_log.borrow().clone();
        let only = self.only_hit.get();
        let mut shown = 0;
        for (idx, ev) in logs.iter().enumerate().rev() {
            if only && ev.action == "allow" && ev.rule_id.is_empty() { continue; }
            if shown >= 200 { break; }
            let row = gtk::ListBoxRow::new();
            row.set_activatable(false); row.set_selectable(false);
            row.style_context().add_class("event-row");
            let v = vbox(3);
            let line1 = hbox(7);
            line1.pack_start(&lbl(&ev.time, "event-time"), false, false, 0);
            let badge = lbl(match ev.action.as_str() { "deny" => "拒绝", "audit" => "审计", _ => "允许" }, match ev.action.as_str() { "deny" => "badge badge-deny", "audit" => "badge badge-audit", _ => "badge badge-allow" });
            line1.pack_start(&badge, false, false, 0);
            line1.pack_start(&lbl(&format!("{}({})", ev.process, ev.pid), "event-proc"), false, false, 0);
            line1.pack_start(&lbl(if ev.access == "write" { "写入" } else { "读取" }, "badge badge-access"), false, false, 0);
            v.pack_start(&line1, false, false, 0);
            let pl = lbl(&ev.path, "event-path");
            pl.set_ellipsize(gtk::pango::EllipsizeMode::Middle);
            pl.set_tooltip_text(Some(&ev.path)); pl.set_xalign(0.0);
            v.pack_start(&pl, false, false, 0);
            if !ev.rule_note.is_empty() || !ev.rule_id.is_empty() {
                let note = if ev.rule_note.is_empty() { format!("命中规则 {}", ev.rule_id) } else { format!("命中规则 {} · {}", ev.rule_id, ev.rule_note) };
                v.pack_start(&lbl(&note, "event-rule"), false, false, 0);
            }
            row.add(&v);
            self.events_list.add(&row);
            let _ = idx;
            shown += 1;
        }
        if shown == 0 {
            let empty = lbl("暂无访问事件。在右侧输入一条命令并点击「开始监控」。", "empty");
            self.events_list.add(&empty);
        }
        self.events_list.show_all();
        let adj = self.scroller.vadjustment();
        glib::idle_add_local_once(move || { adj.set_value(adj.lower()); });
    }

    fn update_counters(&self) {
        let logs = self.event_log.borrow();
        let deny = logs.iter().filter(|e| e.action == "deny").count();
        let allow = logs.iter().filter(|e| e.action == "allow").count();
        let audit = logs.iter().filter(|e| e.action == "audit").count();
        self.l_count.set_text(&logs.len().to_string());
        self.l_deny.set_text(&deny.to_string());
        self.l_allow.set_text(&allow.to_string());
        self.l_audit.set_text(&audit.to_string());
    }

    fn pump(&self) {
        let mut got_new = false;
        let mut finished: Option<(i32, Option<String>)> = None;
        let mut msgs = Vec::new();
        if let Some(rx) = self.rx.borrow().as_ref() {
            while let Ok(m) = rx.try_recv() { msgs.push(m); }
        }
        for m in msgs {
            match m {
                TraceMsg::Started { root_pid } => {
                    self.root_pid.set(root_pid);
                    self.status_label.set_text(&format!("监控中 · 根进程 PID {root_pid}"));
                    self.set_status_class("busy");
                }
                TraceMsg::Event(ev) => { self.event_log.borrow_mut().push(ev); got_new = true; }
                TraceMsg::Finished { exit_code, error } => { finished = Some((exit_code, error)); }
            }
        }
        if got_new {
            if self.event_log.borrow().len() > 500 { let mut l = self.event_log.borrow_mut(); let keep = l.len() - 300; l.drain(0..keep); }
            self.render_events();
            self.update_counters();
        }
        if let Some((code, error)) = finished {
            if let Some(rx) = self.rx.borrow().as_ref() {
                while let Ok(m) = rx.try_recv() { if let TraceMsg::Event(ev) = m { self.event_log.borrow_mut().push(ev); got_new = true; } }
            }
            if got_new { self.render_events(); self.update_counters(); }
            self.running.set(false);
            *self.rx.borrow_mut() = None;
            *self.stop.borrow_mut() = None;
            self.root_pid.set(0);
            self.start_btn.set_sensitive(true);
            self.stop_btn.set_sensitive(false);
            if let Some(err) = error {
                self.status_label.set_text(&format!("已结束 · {err}"));
                self.set_status_class("idle");
                self.toast(&format!("监控结束：{err}"));
            } else {
                self.status_label.set_text(&format!("已结束 · 退出码 {code}"));
                self.set_status_class(if code == 0 { "ok" } else { "fail" });
                self.toast(&format!("监控完成，子进程退出码 {code}"));
            }
        }
    }
}

fn stat_card(title: &str, value: &str, class: &str) -> (gtk::Box, gtk::Label) {
    let b = vbox(2);
    for c in "stat".split_whitespace() { b.style_context().add_class(c); }
    b.pack_start(&lbl(title, "stat-label"), false, false, 0);
    let l = lbl(value, &format!("stat-num {class}"));
    l.set_xalign(0.0);
    b.pack_start(&l, false, false, 0);
    (b, l)
}
fn clear_btn_init(_h: &gtk::Box) {}

pub fn run_gui() {
    gtk::init().expect("GTK 初始化失败");
    let app = App::new();
    app.window.show_all();
    app.window.connect_destroy(|_| gtk::main_quit());
    gtk::main();
}