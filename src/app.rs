use crate::model::*;
use gtk::prelude::*;
use gtk::{gdk_pixbuf, glib};
use std::cell::{Cell, RefCell};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

enum UiMsg { Line(String), Disconnected }

fn lbl(text: &str, class: &str) -> gtk::Label {
    let l = gtk::Label::new(Some(text));
    l.set_xalign(0.0);
    for c in class.split_whitespace() { l.style_context().add_class(c); }
    l
}
fn btn(text: &str, class: &str) -> gtk::Button {
    let b = gtk::Button::with_label(text);
    for c in class.split_whitespace() { b.style_context().add_class(c); }
    b.set_can_focus(false);
    b
}
fn vbox(spacing: i32) -> gtk::Box { gtk::Box::new(gtk::Orientation::Vertical, spacing) }
fn hbox(spacing: i32) -> gtk::Box { gtk::Box::new(gtk::Orientation::Horizontal, spacing) }
fn clear<C: IsA<gtk::Container>>(container: &C) {
    let kids: Vec<gtk::Widget> = container.children();
    for k in kids { container.remove(&k); }
}
fn spacer() -> gtk::Box { let b = gtk::Box::new(gtk::Orientation::Horizontal, 0); b.set_hexpand(true); b }

pub struct App {
    window: gtk::Window,
    content: gtk::Box,
    alerts_btn: gtk::Button,
    settings_btn: gtk::Button,
    section: RefCell<String>,
    view_mode: RefCell<String>,
    monitor_alerts: RefCell<Vec<Alert>>,
    history_alerts: RefCell<Vec<Alert>>,
    selected_idx: Cell<i32>,
    stats: RefCell<Stats>,
    connected: Cell<bool>,
    tx: RefCell<Option<UnixStream>>,
    rx: RefCell<Option<Receiver<UiMsg>>>,
    spawned: RefCell<Option<Child>>,
    status_label: gtk::Label,
    toast_label: gtk::Label,
    count_label: RefCell<Option<gtk::Label>>,
    meta_label: RefCell<Option<gtk::Label>>,
    chain_box: RefCell<Option<gtk::Box>>,
    last_reconnect: RefCell<Instant>,
}

impl App {
    fn rc(&self) -> Rc<App> {
        unsafe {
            let raw = self as *const App;
            Rc::increment_strong_count(raw);
            Rc::from_raw(raw)
        }
    }
    fn toast(&self, msg: &str) { self.toast_label.set_text(msg); }

    fn new() -> Rc<App> {
        crate::engine::seed_data_dir();
        let window = gtk::Window::new(gtk::WindowType::Toplevel);
        window.set_title("SSZ 原生版");
        window.set_default_size(760, 820);
        window.set_size_request(640, 640);
        if let Ok(pb) = gdk_pixbuf::Pixbuf::from_read(&include_bytes!("../assets/app-icon.png")[..]) {
            let scaled = pb.scale_simple(32, 32, gdk_pixbuf::InterpType::Bilinear).unwrap_or(pb);
            window.set_icon(Some(&scaled));
        }
        let root = vbox(0);
        root.style_context().add_class("app-root");
        root.set_hexpand(true); root.set_vexpand(true);

        // 应用顶栏
        let top = hbox(10);
        top.style_context().add_class("topbar");
        top.set_margin_start(14); top.set_margin_end(14); top.set_margin_top(8); top.set_margin_bottom(8);
        if let Ok(pb) = gdk_pixbuf::Pixbuf::from_read(&include_bytes!("../assets/icon.png")[..]) {
            let img = gtk::Image::from_pixbuf(Some(&pb));
            top.pack_start(&img, false, false, 0);
        }
        let tv = vbox(0);
        tv.pack_start(&lbl("SSZ", "brand"), false, false, 0);
        tv.pack_start(&lbl("Linux 原生行为检测", "brand-sub"), false, false, 0);
        top.pack_start(&tv, false, false, 0);
        top.pack_start(&spacer(), true, true, 0);
        let status_label = lbl("● 重连中…", "status-pill warn");
        status_label.set_tooltip_text(Some(&format!("引擎 Socket：{}", socket_path().display())));
        top.pack_end(&status_label, false, false, 0);
        root.pack_start(&top, false, false, 0);

        // 主体：侧栏 + 内容
        let body = hbox(0);
        body.set_vexpand(true); body.set_hexpand(true);
        let sidebar = vbox(8);
        sidebar.style_context().add_class("sidebar");
        sidebar.set_size_request(60, -1);
        sidebar.set_halign(gtk::Align::Start);
        sidebar.set_valign(gtk::Align::Start);
        let alerts_btn = btn("⚠", "nav-btn nav-active");
        alerts_btn.set_tooltip_text(Some("告警"));
        let settings_btn = btn("⚙", "nav-btn");
        settings_btn.set_tooltip_text(Some("设置"));
        sidebar.pack_start(&alerts_btn, false, false, 4);
        sidebar.pack_start(&settings_btn, false, false, 4);
        body.pack_start(&sidebar, false, false, 0);

        let content = vbox(10);
        content.set_hexpand(true); content.set_vexpand(true);
        content.set_margin_start(12); content.set_margin_end(12); content.set_margin_top(10); content.set_margin_bottom(6);
        body.pack_start(&content, true, true, 0);
        root.pack_start(&body, true, true, 0);

        // 底部提示条
        let footer = hbox(8);
        footer.style_context().add_class("footer");
        footer.set_margin_start(12); footer.set_margin_end(12); footer.set_margin_bottom(8);
        let toast_label = lbl("就绪", "toast");
        toast_label.set_ellipsize(gtk::pango::EllipsizeMode::End);
        footer.pack_start(&toast_label, true, true, 0);
        let data_lbl = lbl(&format!("数据目录：{}", data_dir().display()), "muted-small");
        data_lbl.set_ellipsize(gtk::pango::EllipsizeMode::Middle);
        data_lbl.set_tooltip_text(Some(&data_dir().to_string_lossy()));
        footer.pack_end(&data_lbl, false, false, 0);
        root.pack_start(&footer, false, false, 0);

        window.add(&root);

        let app = Rc::new(App {
            window: window.clone(), content, alerts_btn: alerts_btn.clone(), settings_btn: settings_btn.clone(),
            section: RefCell::new("Alerts".into()), view_mode: RefCell::new("monitor".into()),
            monitor_alerts: RefCell::new(Vec::new()), history_alerts: RefCell::new(Vec::new()),
            selected_idx: Cell::new(0), stats: RefCell::new(Stats::default()), connected: Cell::new(false),
            tx: RefCell::new(None), rx: RefCell::new(None), spawned: RefCell::new(None),
            status_label, toast_label, count_label: RefCell::new(None), meta_label: RefCell::new(None),
            chain_box: RefCell::new(None), last_reconnect: RefCell::new(Instant::now()),
        });
        app.apply_css();

        {
            let a = app.rc();
            alerts_btn.connect_clicked(move |_| { a.set_section("Alerts"); });
        }
        {
            let a = app.rc();
            settings_btn.connect_clicked(move |_| { a.set_section("Settings"); });
        }
        app.ensure_engine();
        app.render_content();
        app.update_status();

        {
            let a = app.rc();
            glib::timeout_add_local(Duration::from_millis(90), move || { a.pump(); glib::ControlFlow::Continue });
        }
        {
            let a = app.rc();
            glib::timeout_add_local(Duration::from_millis(1500), move || {
                if !a.connected.get() && a.last_reconnect.borrow().elapsed() >= Duration::from_millis(1400) {
                    *a.last_reconnect.borrow_mut() = Instant::now();
                    if a.ensure_engine() { a.toast("已重新连接 SSZ 引擎"); }
                }
                glib::ControlFlow::Continue
            });
        }
        {
            let a = app.rc();
            window.connect_destroy(move |_| {
                if let Some(mut c) = a.spawned.borrow_mut().take() { let _ = c.kill(); let _ = c.wait(); }
                gtk::main_quit();
            });
        }
        app
    }

    fn apply_css(&self) {
        let css = r#"
        window { background-color: #10131a; color: #e9eef7; font-family: "Noto Sans CJK SC", "Noto Sans", sans-serif; }
        .app-root { background-color: #10131a; }
        .topbar { background-color: #151a23; border: 1px solid #222b3a; border-radius: 12px; }
        .brand { color: #f4f8ff; font-size: 20px; font-weight: 900; letter-spacing: 1px; }
        .brand-sub { color: #7d8da5; font-size: 10px; }
        .status-pill { border-radius: 999px; padding: 3px 10px; font-size: 11px; font-weight: 700; }
        .status-pill.ok { background-color: #0e2e24; color: #4ade80; }
        .status-pill.warn { background-color: #36270c; color: #fbbf24; }
        .sidebar { background-color: #151a23; border: 1px solid #222b3a; border-radius: 12px; padding: 10px 2px; }
        .nav-btn { background-image: none; background-color: transparent; border: 1px solid transparent; border-radius: 10px; padding: 6px; font-size: 19px; color: #93a3ba; box-shadow: none; min-width: 42px; }
        .nav-btn:hover { background-color: #1f2735; color: #e7f0ff; }
        .nav-active { background-color: #8bbcd6; color: #0c1728; border-color: #a8d8ee; }
        .content-card { background-color: #151a23; border: 1px solid #222b3a; border-radius: 12px; padding: 12px; }
        .stats-bar { background-color: #151a23; border: 1px solid #222b3a; border-radius: 12px; padding: 8px 12px; }
        .count-title { color: #dbe6f5; font-size: 12px; font-weight: 600; }
        .count-num { color: #ff6b6b; font-size: 16px; font-weight: 900; }
        .muted { color: #8292a9; font-size: 11px; }
        .muted-small { color: #67788f; font-size: 10px; }
        .footer { background-color: transparent; }
        .toast { color: #7dd3fc; font-size: 11px; }
        .seg-btn { background-image: none; background-color: #223046; color: #dbe8f8; border: 1px solid #2b3b54; border-radius: 7px; padding: 4px 11px; font-size: 11px; box-shadow: none; }
        .seg-btn:hover { background-color: #2b3d57; }
        .seg-active { background-color: #8bbcd6; color: #0b1624; border-color: #b9e2f4; font-weight: 700; }
        .btn-sm { background-image: none; background-color: #223046; color: #dbe8f8; border: 1px solid #2b3b54; border-radius: 7px; padding: 4px 10px; font-size: 11px; box-shadow: none; }
        .btn-sm:hover { background-color: #2b3d57; }
        .btn-danger { background-image: none; background-color: #3a1218; color: #fecdd3; border: 1px solid #7f1d2d; border-radius: 6px; padding: 2px 8px; font-size: 10px; box-shadow: none; }
        .btn-danger:hover { background-color: #521821; }
        .scroller, .scroller viewport { background-color: transparent; border: none; }
        list, listbox { background-color: transparent; color: #e9eef7; }
        row { background-color: transparent; padding: 0; }
        row:selected { background-color: transparent; }
        .alert-card { background-color: #171d28; border: 1px solid #263143; border-radius: 10px; padding: 9px 10px; margin: 4px 2px 5px 2px; }
        row:selected .alert-card { border-color: #7dd3fc; background-color: #1b2433; }
        .alert-card:hover { background-color: #1a2230; }
        .detector { color: #f3f7ff; font-size: 13px; font-weight: 800; }
        .technique { color: #8ea1bb; font-size: 10px; }
        .alert-msg { color: #cdd9ea; font-size: 11px; }
        .suggestion { color: #ffd54f; font-size: 10px; }
        .alert-time { color: #7d8fa8; font-size: 10px; font-family: "DejaVu Sans Mono", monospace; }
        .sev { border-radius: 999px; padding: 1px 7px; font-size: 9px; font-weight: 800; }
        .sev-critical { background-color: #4a121a; color: #ff6b6b; }
        .sev-high { background-color: #43240d; color: #ffa94d; }
        .sev-medium { background-color: #3c320c; color: #ffd43b; }
        .sev-low { background-color: #102c44; color: #74c0fc; }
        .chain-panel { background-color: #141922; border: 1px solid #222b3a; border-radius: 10px; padding: 8px 10px; }
        .chain-title { color: #91a4bd; font-size: 11px; font-weight: 700; }
        .chain-line { color: #d6e2f2; font-family: "DejaVu Sans Mono", monospace; font-size: 11px; }
        .chain-target { color: #ff6b6b; font-family: "DejaVu Sans Mono", monospace; font-size: 11px; font-weight: 800; }
        .empty { color: #7f91aa; padding: 26px; }
        .settings-title { color: #f5f8ff; font-size: 17px; font-weight: 800; }
        .setting-name { color: #f0f6ff; font-size: 13px; font-weight: 700; }
        .setting-desc { color: #8496b0; font-size: 10px; }
        .kv-key { color: #8496b0; font-size: 11px; }
        .kv-val { color: #cfe0f5; font-size: 11px; font-family: "DejaVu Sans Mono", monospace; }
        switch { background-color: #263448; border: 1px solid #344761; border-radius: 999px; }
        switch:checked { background-color: #2563eb; border-color: #60a5fa; }
        switch slider { background-color: #eef7ff; border-radius: 999px; min-width: 15px; min-height: 15px; }
        "#;
        let provider = gtk::CssProvider::new();
        if let Err(e) = provider.load_from_data(css.as_bytes()) { eprintln!("[SSZ] CSS 解析错误：{e}"); }
        gtk::StyleContext::add_provider_for_screen(&gtk::gdk::Screen::default().expect("screen"), &provider, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
    }

    fn set_section(&self, section: &str) {
        *self.section.borrow_mut() = section.to_string();
        let ab = self.alerts_btn.style_context();
        let sb = self.settings_btn.style_context();
        if section == "Alerts" {
            ab.add_class("nav-active"); sb.remove_class("nav-active");
        } else {
            sb.add_class("nav-active"); ab.remove_class("nav-active");
        }
        self.render_content();
    }

    fn ensure_engine(&self) -> bool {
        if self.tx.borrow().is_some() { return true; }
        let sock = socket_path();
        let mut stream = UnixStream::connect(&sock).ok();
        if stream.is_none() {
            let need_spawn = match self.spawned.borrow_mut().as_mut() {
                Some(c) => match c.try_wait() { Ok(Some(_)) => true, Ok(None) => false, Err(_) => true },
                None => true,
            };
            if need_spawn {
                if let Ok(exe) = std::env::current_exe() {
                    let _ = std::fs::create_dir_all(logs_dir());
                    let stderr = std::fs::OpenOptions::new().create(true).append(true).open(logs_dir().join("engine.log")).ok().map(Stdio::from).unwrap_or_else(Stdio::null);
                    let mut cmd = Command::new(exe);
                    cmd.arg("--engine").stdin(Stdio::null()).stdout(Stdio::null()).stderr(stderr);
                    if let Ok(child) = cmd.spawn() { *self.spawned.borrow_mut() = Some(child); }
                }
            }
            for _ in 0..20 {
                std::thread::sleep(Duration::from_millis(80));
                if let Ok(s) = UnixStream::connect(&sock) { stream = Some(s); break; }
            }
        }
        if let Some(s) = stream {
            let _ = s.set_nonblocking(false);
            if let Ok(reader) = s.try_clone() {
                let (tx, rx) = mpsc::channel();
                *self.rx.borrow_mut() = Some(rx);
                std::thread::spawn(move || {
                    let mut br = BufReader::new(reader);
                    let mut line = String::new();
                    loop {
                        line.clear();
                        match br.read_line(&mut line) {
                            Ok(0) => break,
                            Ok(_) => { if tx.send(UiMsg::Line(line.trim().to_string())).is_err() { break; } }
                            Err(_) => break,
                        }
                    }
                    let _ = tx.send(UiMsg::Disconnected);
                });
            }
            *self.tx.borrow_mut() = Some(s);
            self.connected.set(true);
            self.update_status();
            return true;
        }
        self.connected.set(false);
        self.update_status();
        false
    }

    fn send_cmd(&self, cmd: &ClientCmd) {
        if let Some(s) = self.tx.borrow_mut().as_mut() {
            if let Ok(mut line) = serde_json::to_string(cmd) { line.push('\n'); let _ = s.write_all(line.as_bytes()); let _ = s.flush(); }
        }
    }

    fn update_status(&self) {
        let ctx = self.status_label.style_context();
        ctx.remove_class("ok"); ctx.remove_class("warn");
        if self.connected.get() {
            self.status_label.set_text("● 引擎已连接");
            ctx.add_class("ok");
        } else {
            self.status_label.set_text("● 重连中…");
            ctx.add_class("warn");
        }
    }

    fn pump(&self) {
        let mut lines = Vec::new();
        let mut disconnected = false;
        if let Some(rx) = self.rx.borrow().as_ref() {
            while let Ok(m) = rx.try_recv() {
                match m { UiMsg::Line(l) => lines.push(l), UiMsg::Disconnected => { disconnected = true; break; } }
            }
        }
        for line in lines { self.handle_engine_line(&line); }
        if disconnected {
            *self.tx.borrow_mut() = None;
            *self.rx.borrow_mut() = None;
            self.connected.set(false);
            self.update_status();
            self.toast("引擎连接已断开，正在自动重连…");
        }
    }

    fn handle_engine_line(&self, line: &str) {
        if line.trim().is_empty() { return; }
        let Ok(msg) = serde_json::from_str::<EngineMsg>(line) else { return; };
        if let Some(st) = msg.stats.clone() { *self.stats.borrow_mut() = st; }
        match msg.kind.as_str() {
            "snapshot" => {
                *self.monitor_alerts.borrow_mut() = msg.alerts.clone();
                if self.selected_idx.get() as usize >= msg.alerts.len() { self.selected_idx.set(0); }
                self.connected.set(true);
                self.update_status();
                self.update_alerts_chrome();
                if *self.section.borrow() == "Alerts" && *self.view_mode.borrow() == "monitor" { self.render_content(); }
            }
            "alert" => {
                if let Some(a) = msg.alert.clone() {
                    {
                        let mut m = self.monitor_alerts.borrow_mut();
                        m.insert(0, a);
                        m.truncate(10);
                    }
                    self.selected_idx.set(0);
                    self.update_alerts_chrome();
                    if *self.section.borrow() == "Alerts" && *self.view_mode.borrow() == "monitor" { self.render_content(); }
                }
            }
            "stats" => { self.update_alerts_chrome(); }
            "ok" => {
                if !msg.message.is_empty() { self.toast(&msg.message); }
            }
            _ => {}
        }
    }

    fn update_alerts_chrome(&self) {
        let st = self.stats.borrow().clone();
        let n = self.current_alerts().len();
        if let Some(l) = self.count_label.borrow().as_ref() { l.set_text(&st.alert_count.max(n as u64).to_string()); }
        if let Some(l) = self.meta_label.borrow().as_ref() {
            l.set_text(&format!("规则 {} · Sigma {} · IOC {} · 事件 {} · 当前进程 {} · {} 事件/秒",
                st.rule_count, st.sigma_count, st.ioc_count, st.event_count, st.process_count, st.events_per_sec));
        }
    }

    fn current_alerts(&self) -> Vec<Alert> {
        if *self.view_mode.borrow() == "history" { self.history_alerts.borrow().clone() } else { self.monitor_alerts.borrow().clone() }
    }

    fn render_content(&self) {
        clear(&self.content);
        *self.count_label.borrow_mut() = None;
        *self.meta_label.borrow_mut() = None;
        *self.chain_box.borrow_mut() = None;
        if *self.section.borrow() == "Alerts" { self.render_alerts(); } else { self.render_settings(); }
        self.content.show_all();
        if *self.section.borrow() == "Alerts" { self.update_chain(); self.update_alerts_chrome(); }
        self.update_status();
    }

    fn render_alerts(&self) {
        let bar = hbox(8);
        bar.style_context().add_class("stats-bar");
        bar.pack_start(&lbl("告警", "count-title"), false, false, 0);
        let count = lbl("0", "count-num");
        *self.count_label.borrow_mut() = Some(count.clone());
        bar.pack_start(&count, false, false, 0);
        bar.pack_start(&spacer(), true, true, 0);
        let mode = self.view_mode.borrow().clone();
        let mon_btn = btn("监控", if mode == "monitor" { "seg-btn seg-active" } else { "seg-btn" });
        mon_btn.set_tooltip_text(Some("最新十条实时告警"));
        let hist_btn = btn("历史", if mode == "history" { "seg-btn seg-active" } else { "seg-btn" });
        hist_btn.set_tooltip_text(Some("读取 logs/alerts.jsonl 历史告警"));
        let clear_btn = btn("清空", "seg-btn");
        clear_btn.set_tooltip_text(Some("清空监控窗口和历史文件"));
        bar.pack_start(&mon_btn, false, false, 0);
        bar.pack_start(&hist_btn, false, false, 0);
        bar.pack_start(&clear_btn, false, false, 0);
        self.content.pack_start(&bar, false, false, 0);

        let meta = lbl("", "muted");
        meta.set_xalign(0.0);
        *self.meta_label.borrow_mut() = Some(meta.clone());
        self.content.pack_start(&meta, false, false, 0);

        let alerts = self.current_alerts();
        let list = gtk::ListBox::new();
        list.style_context().add_class("alert-list");
        list.set_selection_mode(gtk::SelectionMode::Single);
        if alerts.is_empty() {
            let empty = lbl(if mode == "history" {
                "暂无历史告警。\n日志文件：logs/alerts.jsonl"
            } else {
                "暂无告警。\n引擎正在通过 /proc、文件系统快照与自身完整性监控采集事件；\n可尝试在另一终端执行：bash -c 'uname -a; sleep 1' 或向 /tmp 写入 .sh 脚本。"
            }, "empty");
            empty.set_justify(gtk::Justification::Center);
            empty.set_xalign(0.5);
            let row = gtk::ListBoxRow::new();
            row.set_activatable(false); row.set_selectable(false);
            row.add(&empty);
            list.add(&row);
        } else {
            for a in alerts.iter() {
                let row = gtk::ListBoxRow::new();
                row.style_context().add_class("alert-row");
                row.set_activatable(true);
                let card = vbox(4);
                card.style_context().add_class("alert-card");
                let head = hbox(6);
                let name = lbl(&a.detector_name, "detector");
                name.set_ellipsize(gtk::pango::EllipsizeMode::End);
                head.pack_start(&name, true, true, 0);
                let (sev_txt, sev_cls) = match a.severity.as_str() {
                    "critical" => ("严重", "sev sev-critical"), "high" => ("高", "sev sev-high"),
                    "medium" => ("中", "sev sev-medium"), _ => ("低", "sev sev-low"),
                };
                head.pack_start(&lbl(sev_txt, sev_cls), false, false, 0);
                if !a.technique.is_empty() { head.pack_start(&lbl(&a.technique, "technique"), false, false, 0); }
                card.pack_start(&head, false, false, 0);
                let msg = lbl(&a.message, "alert-msg");
                msg.set_line_wrap(true); msg.set_xalign(0.0); msg.set_max_width_chars(80);
                card.pack_start(&msg, false, false, 0);
                for s in a.suggestions.iter().take(4) {
                    let sl = lbl(&format!("• {s}"), "suggestion");
                    sl.set_line_wrap(true); sl.set_xalign(0.0); sl.set_max_width_chars(80);
                    card.pack_start(&sl, false, false, 0);
                }
                let foot = hbox(6);
                foot.pack_start(&lbl(&format_time(&a.timestamp), "alert-time"), false, false, 0);
                if a.pid > 0 {
                    let proc_txt = if a.process_name.is_empty() { format!("PID {}", a.pid) } else { format!("{} (PID {})", a.process_name, a.pid) };
                    foot.pack_start(&lbl(&proc_txt, "technique"), false, false, 0);
                }
                if a.killed { foot.pack_start(&lbl("已终止", "sev sev-low"), false, false, 0); }
                foot.pack_start(&spacer(), true, true, 0);
                if a.pid > 0 {
                    let kill_btn = btn(if a.killed { "已终止" } else { "终止进程" }, "btn-danger");
                    kill_btn.set_sensitive(!a.killed);
                    kill_btn.set_tooltip_text(Some("向引擎发送终止进程树指令"));
                    let app = self.rc();
                    let pid = a.pid; let ts = a.timestamp.clone(); let det = a.detector_name.clone();
                    kill_btn.connect_clicked(move |_| {
                        app.send_cmd(&ClientCmd { cmd: "kill".into(), pid });
                        for l in app.monitor_alerts.borrow_mut().iter_mut() {
                            if l.pid == pid && l.timestamp == ts && l.detector_name == det { l.killed = true; }
                        }
                        for l in app.history_alerts.borrow_mut().iter_mut() {
                            if l.pid == pid && l.timestamp == ts && l.detector_name == det { l.killed = true; }
                        }
                        app.toast(&format!("已发送终止请求：PID {pid}"));
                        app.render_content();
                    });
                    foot.pack_end(&kill_btn, false, false, 0);
                }
                card.pack_start(&foot, false, false, 0);
                row.add(&card);
                list.add(&row);
            }
        }
        let scroller = gtk::ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>);
        scroller.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
        scroller.set_vexpand(true); scroller.style_context().add_class("scroller");
        scroller.add(&list);
        self.content.pack_start(&scroller, true, true, 0);

        {
            let app = self.rc();
            list.connect_selected_rows_changed(move |lb| {
                let rows = lb.selected_rows();
                if let Some(row) = rows.first() {
                    app.selected_idx.set(row.index().max(0));
                    app.update_chain();
                }
            });
        }
        let sel = self.selected_idx.get();
        if !alerts.is_empty() && sel >= 0 && (sel as usize) < alerts.len() {
            if let Some(row) = list.row_at_index(sel) { list.select_row(Some(&row)); }
        }

        let panel = vbox(4);
        panel.style_context().add_class("chain-panel");
        panel.set_size_request(-1, 184);
        panel.pack_start(&lbl("攻击链", "chain-title"), false, false, 0);
        let chain_scroll = gtk::ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>);
        chain_scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
        chain_scroll.style_context().add_class("scroller");
        let chain_inner = vbox(2);
        *self.chain_box.borrow_mut() = Some(chain_inner.clone());
        chain_scroll.add(&chain_inner);
        panel.pack_start(&chain_scroll, true, true, 0);
        self.content.pack_start(&panel, false, false, 0);

        {
            let app = self.rc();
            mon_btn.connect_clicked(move |_| {
                *app.view_mode.borrow_mut() = "monitor".into();
                app.selected_idx.set(0);
                app.render_content();
            });
        }
        {
            let app = self.rc();
            hist_btn.connect_clicked(move |_| {
                *app.view_mode.borrow_mut() = "history".into();
                let mut hist = read_history(300);
                hist.reverse();
                *app.history_alerts.borrow_mut() = hist;
                app.selected_idx.set(0);
                app.toast("已从 logs/alerts.jsonl 读取历史告警");
                app.render_content();
            });
        }
        {
            let app = self.rc();
            clear_btn.connect_clicked(move |_| {
                app.send_cmd(&ClientCmd { cmd: "clear".into(), pid: 0 });
                app.monitor_alerts.borrow_mut().clear();
                app.history_alerts.borrow_mut().clear();
                app.selected_idx.set(0);
                app.toast("已请求清空监控窗口与 alerts.jsonl");
                app.render_content();
            });
        }
    }

    fn update_chain(&self) {
        let Some(chain) = self.chain_box.borrow().clone() else { return; };
        clear(&chain);
        let alerts = self.current_alerts();
        let idx = self.selected_idx.get() as usize;
        let alert = alerts.get(idx);
        match alert {
            None => {
                let hint = lbl("选择一条告警查看进程祖先链（根 → 目标进程）", "muted");
                hint.set_xalign(0.0);
                chain.pack_start(&hint, false, false, 0);
            }
            Some(a) => {
                if a.ancestry.is_empty() {
                    let txt = if a.process_name.is_empty() { "该告警来自文件/PID 0 事件，无进程祖先链".to_string() } else { format!("{} (PID {}) · 无祖先链记录", a.process_name, a.pid) };
                    let l = lbl(&format!("▸ {txt}"), "chain-target");
                    l.set_xalign(0.0);
                    chain.pack_start(&l, false, false, 0);
                } else {
                    let n = a.ancestry.len();
                    for (i, p) in a.ancestry.iter().enumerate() {
                        let is_target = i + 1 == n;
                        let prefix = if is_target { "▸ " } else { "  " };
                        let indent: String = "  ".repeat(i);
                        let text = format!("{indent}{prefix}{} (PID {})", if p.name.is_empty() { "?" } else { &p.name }, p.pid);
                        let l = lbl(&text, if is_target { "chain-target" } else { "chain-line" });
                        l.set_xalign(0.0);
                        if !p.image.is_empty() { l.set_tooltip_text(Some(&p.image)); }
                        chain.pack_start(&l, false, false, 0);
                    }
                }
            }
        }
        chain.show_all();
    }

    fn autostart_path() -> PathBuf {
        let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".into());
        PathBuf::from(home).join(".config/autostart/ssz-native.desktop")
    }

    fn render_settings(&self) {
        let title = lbl("设置", "settings-title");
        title.set_xalign(0.0);
        self.content.pack_start(&title, false, false, 0);

        let card1 = vbox(6);
        card1.style_context().add_class("content-card");
        let row = hbox(8);
        let av = vbox(2);
        av.pack_start(&lbl("开机自启", "setting-name"), false, false, 0);
        let desc = lbl("登录 Linux 桌面时自动启动 SSZ 原生版（写入 ~/.config/autostart/ssz-native.desktop）", "setting-desc");
        desc.set_line_wrap(true); desc.set_max_width_chars(60); desc.set_xalign(0.0);
        av.pack_start(&desc, false, false, 0);
        row.pack_start(&av, true, true, 0);
        let sw = gtk::Switch::new();
        sw.set_active(Self::autostart_path().exists());
        sw.set_valign(gtk::Align::Center);
        {
            let app = self.rc();
            let path = Self::autostart_path();
            sw.connect_state_set(move |_, state| {
                let res: Result<(), String> = if state {
                    (|| -> Result<(), String> {
                        if let Some(p) = path.parent() { std::fs::create_dir_all(p).map_err(|e| e.to_string())?; }
                        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
                        let content = format!("[Desktop Entry]\nType=Application\nName=SSZ 原生版\nComment=Linux 原生行为检测引擎\nExec=\"{}\"\nTerminal=false\nX-GNOME-Autostart-enabled=true\n", exe.display());
                        std::fs::write(&path, content).map_err(|e| e.to_string())
                    })()
                } else if path.exists() { std::fs::remove_file(&path).map_err(|e| e.to_string()) } else { Ok(()) };
                match res {
                    Ok(_) => { app.toast(if state { "已开启开机自启" } else { "已关闭开机自启" }); glib::Propagation::Proceed }
                    Err(e) => { app.toast(&format!("设置开机自启失败：{e}")); glib::Propagation::Stop }
                }
            });
        }
        row.pack_end(&sw, false, false, 0);
        card1.pack_start(&row, false, false, 0);
        self.content.pack_start(&card1, false, false, 0);

        let card2 = vbox(6);
        card2.style_context().add_class("content-card");
        card2.pack_start(&lbl("引擎与检测面", "setting-name"), false, false, 0);
        let st = self.stats.borrow().clone();
        let kv_rows = [
            ("连接状态", if self.connected.get() { "已连接（Unix Socket）".to_string() } else { "未连接，自动重连中".to_string() }),
            ("Socket", socket_path().to_string_lossy().to_string()),
            ("数据目录", data_dir().to_string_lossy().to_string()),
            ("规则 / Sigma / IOC", format!("{} 条 JSON 规则 · {} 条 Sigma · {} 项 IOC", st.rule_count, st.sigma_count, st.ioc_count)),
            ("运行统计", format!("累计事件 {} · 告警 {} · 当前进程 {} · {} 事件/秒", st.event_count, st.alert_count, st.process_count, st.events_per_sec)),
            ("监控目录", std::env::var("SSZ_WATCH_DIRS").unwrap_or_else(|_| "/tmp 及 ~/.config/autostart、~/.local/bin".into())),
        ];
        for (k, v) in kv_rows {
            let r = hbox(8);
            let kl = lbl(k, "kv-key"); kl.set_size_request(150, -1); kl.set_xalign(0.0);
            let vl = lbl(&v, "kv-val"); vl.set_selectable(true); vl.set_line_wrap(true); vl.set_max_width_chars(62); vl.set_xalign(0.0);
            r.pack_start(&kl, false, false, 0); r.pack_start(&vl, true, true, 0);
            card2.pack_start(&r, false, false, 0);
        }
        self.content.pack_start(&card2, false, false, 0);

        let card3 = vbox(6);
        card3.style_context().add_class("content-card");
        card3.pack_start(&lbl("操作", "setting-name"), false, false, 0);
        let btns = hbox(8);
        let reconnect = btn("重新连接引擎", "btn-sm");
        let open_data = btn("打开数据目录", "btn-sm");
        let open_rules = btn("打开规则目录", "btn-sm");
        let open_logs = btn("打开日志目录", "btn-sm");
        btns.pack_start(&reconnect, false, false, 0);
        btns.pack_start(&open_data, false, false, 0);
        btns.pack_start(&open_rules, false, false, 0);
        btns.pack_start(&open_logs, false, false, 0);
        card3.pack_start(&btns, false, false, 0);
        let hint = lbl("说明：本原生版用 Linux /proc 轮询（进程/网络）、文件系统快照（写入）、SHA256 自身完整性监控映射上游 Windows ETW + Sysmon + 安全日志检测面；极短命进程（< 40ms）可能无法捕获 process.start，与上游已披露的短命进程边界一致。", "muted");
        hint.set_line_wrap(true); hint.set_max_width_chars(80); hint.set_xalign(0.0);
        card3.pack_start(&hint, false, false, 0);
        self.content.pack_start(&card3, false, false, 0);

        {
            let app = self.rc();
            reconnect.connect_clicked(move |_| {
                *app.tx.borrow_mut() = None;
                *app.rx.borrow_mut() = None;
                app.connected.set(false);
                if app.ensure_engine() { app.toast("已重新连接 SSZ 引擎"); } else { app.toast("连接引擎失败，请查看 logs/engine.log"); }
                app.render_content();
            });
        }
        {
            let app = self.rc(); let open = open_data.clone();
            open_data.connect_clicked(move |_| { let _ = Command::new("xdg-open").arg(data_dir()).stdout(Stdio::null()).stderr(Stdio::null()).spawn(); app.toast("已尝试用系统文件管理器打开数据目录"); });
            let _ = open;
        }
        {
            let app = self.rc(); let open = open_rules.clone();
            open_rules.connect_clicked(move |_| { let _ = Command::new("xdg-open").arg(rules_dir()).stdout(Stdio::null()).stderr(Stdio::null()).spawn(); app.toast("已尝试打开规则目录"); });
            let _ = open;
        }
        {
            let app = self.rc(); let open = open_logs.clone();
            open_logs.connect_clicked(move |_| { let _ = Command::new("xdg-open").arg(logs_dir()).stdout(Stdio::null()).stderr(Stdio::null()).spawn(); app.toast("已尝试打开日志目录"); });
            let _ = open;
        }

        let note = lbl("配置与规则保存在本机；清空告警可在告警页执行。IOC 清单支持 domains/ips/hashes/paths_regex，一行一条，修改后重连引擎生效。", "muted");
        note.set_line_wrap(true); note.set_max_width_chars(80); note.set_xalign(0.0);
        self.content.pack_start(&note, false, false, 0);
    }
}

pub fn run_gui() {
    gtk::init().expect("GTK 初始化失败");
    let app = App::new();
    app.window.show_all();
    gtk::main();
}