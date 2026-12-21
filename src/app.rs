use crate::collect::*;
use gtk::prelude::*;
use gtk::{gdk_pixbuf, glib};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::Arc;
use std::time::{Duration, Instant};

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
fn vbox(sp: i32) -> gtk::Box { gtk::Box::new(gtk::Orientation::Vertical, sp) }
fn hbox(sp: i32) -> gtk::Box { gtk::Box::new(gtk::Orientation::Horizontal, sp) }
fn clear<C: IsA<gtk::Container>>(c: &C) { for k in c.children() { c.remove(&k); } }
fn spacer() -> gtk::Box { let b = gtk::Box::new(gtk::Orientation::Horizontal, 0); b.set_hexpand(true); b }

fn add_row(store: &gtk::ListStore, vals: &[String]) {
    let iter = store.append();
    for (i, v) in vals.iter().enumerate() {
        store.set_value(&iter, i as u32, &v.to_value());
    }
}

fn make_table(cols: &[(&str, i32)]) -> (gtk::ScrolledWindow, gtk::TreeView, gtk::ListStore) {
    let types = vec![glib::Type::STRING; cols.len()];
    let store = gtk::ListStore::new(&types);
    let tv = gtk::TreeView::new();
    tv.set_model(Some(&store));
    tv.set_enable_search(false);
    tv.set_grid_lines(gtk::TreeViewGridLines::Horizontal);
    for (i, (title, width)) in cols.iter().enumerate() {
        let r = gtk::CellRendererText::new();
        let col = gtk::TreeViewColumn::new();
        col.set_title(title);
        col.set_resizable(true);
        col.set_sizing(gtk::TreeViewColumnSizing::Fixed);
        col.set_fixed_width(*width);
        gtk::prelude::CellLayoutExt::pack_start(&col, &r, true);
        gtk::prelude::CellLayoutExt::add_attribute(&col, &r, "text", i as i32);
        tv.append_column(&col);
    }
    tv.style_context().add_class("hr-tree");
    let sw = gtk::ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>);
    sw.set_policy(gtk::PolicyType::Automatic, gtk::PolicyType::Automatic);
    sw.set_vexpand(true);
    sw.set_hexpand(true);
    sw.style_context().add_class("hr-scroll");
    sw.add(&tv);
    (sw, tv, store)
}

fn text_view(text: &str, editable: bool, mono: bool) -> (gtk::ScrolledWindow, gtk::TextView) {
    let tv = gtk::TextView::new();
    tv.set_editable(editable);
    tv.set_cursor_visible(editable);
    tv.set_monospace(mono);
    tv.set_wrap_mode(gtk::WrapMode::WordChar);
    tv.buffer().unwrap().set_text(text);
    tv.style_context().add_class("hr-textview");
    let sw = gtk::ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>);
    sw.set_policy(gtk::PolicyType::Automatic, gtk::PolicyType::Automatic);
    sw.set_vexpand(true);
    sw.set_hexpand(true);
    sw.style_context().add_class("hr-scroll");
    sw.add(&tv);
    (sw, tv)
}

fn kv_grid(items: &[(String, String)]) -> gtk::Grid {
    let grid = gtk::Grid::new();
    grid.set_column_spacing(28);
    grid.set_row_spacing(9);
    grid.set_halign(gtk::Align::Start);
    for (i, (k, v)) in items.iter().enumerate() {
        let kl = lbl(k, "hr-kv-key");
        kl.set_size_request(150, -1);
        let vl = lbl(v, "hr-kv-val");
        vl.set_selectable(true);
        vl.set_line_wrap(true);
        vl.set_max_width_chars(95);
        grid.attach(&kl, 0, i as i32, 1, 1);
        grid.attach(&vl, 1, i as i32, 1, 1);
    }
    grid
}

fn proc_vals(r: &ProcRow, tree_mode: bool, depth: usize) -> [String; 8] {
    let name = if tree_mode && depth > 0 { format!("{}└ {}", "　".repeat(depth - 1), r.name) } else { r.name.clone() };
    [name, r.pid.to_string(), r.ppid.to_string(), r.user.clone(), format!("{:.1}%", r.cpu), r.mem.clone(), r.path.clone(), r.desc.clone()]
}

fn compute_tree_order(rows: &[ProcRow], tree_mode: bool) -> Vec<(i32, usize)> {
    let by_pid: HashMap<i32, &ProcRow> = rows.iter().map(|r| (r.pid, r)).collect();
    let mut children: HashMap<i32, Vec<i32>> = HashMap::new();
    for r in rows { children.entry(r.ppid).or_default().push(r.pid); }
    for v in children.values_mut() { v.sort(); }
    let mut roots: Vec<i32> = rows.iter().filter(|r| r.pid == r.ppid || !by_pid.contains_key(&r.ppid) || r.ppid <= 1).map(|r| r.pid).collect();
    roots.sort(); roots.dedup();
    let mut visited = std::collections::HashSet::new();
    let mut ordered: Vec<(i32, usize)> = Vec::new();
    fn walk(pid: i32, depth: usize, children: &HashMap<i32, Vec<i32>>, visited: &mut std::collections::HashSet<i32>, out: &mut Vec<(i32, usize)>) {
        if !visited.insert(pid) { return; }
        out.push((pid, depth));
        if depth < 12 {
            if let Some(ch) = children.get(&pid) { for c in ch { if *c != pid { walk(*c, depth + 1, children, visited, out); } } }
        }
    }
    if tree_mode {
        for r in &roots { if let Some(ch) = children.get(r) { if !ch.contains(r) { walk(*r, 0, &children, &mut visited, &mut ordered); } } }
        for r in rows { if !visited.contains(&r.pid) { walk(r.pid, 0, &children, &mut visited, &mut ordered); } }
    } else {
        for r in rows { ordered.push((r.pid, 0)); }
    }
    ordered
}

enum DiagMsg { Done(Vec<DiagCheck>, u128) }

pub struct App {
    window: gtk::Window,
    content: gtk::Box,
    nav_buttons: RefCell<Vec<(String, gtk::Button)>>,
    page: RefCell<String>,
    dark: Cell<bool>,
    css_provider: RefCell<Option<gtk::CssProvider>>,
    theme_btn: RefCell<Option<gtk::Button>>,
    toast_label: gtk::Label,
    // 实时监控
    mon_running: Arc<AtomicBool>,
    mon_rx: RefCell<Option<Receiver<MonEvt>>>,
    mon_events: RefCell<Vec<MonEvt>>,
    mon_store: RefCell<Option<gtk::ListStore>>,
    mon_scroll: RefCell<Option<gtk::ScrolledWindow>>,
    mon_count: RefCell<Option<gtk::Label>>,
    mon_shown: RefCell<Option<gtk::Label>>,
    mon_status: RefCell<Option<gtk::Label>>,
    mon_start_btn: RefCell<Option<gtk::Button>>,
    mon_filters: RefCell<Vec<(String, gtk::CheckButton)>>,
    mon_search: RefCell<Option<gtk::Entry>>,
    // 进程
    proc_store: RefCell<Option<gtk::ListStore>>,
    proc_tree: RefCell<Option<gtk::TreeView>>,
    proc_scroll: RefCell<Option<gtk::ScrolledWindow>>,
    proc_iters: RefCell<HashMap<i32, gtk::TreeIter>>,
    proc_details: RefCell<Option<Vec<gtk::TextView>>>,
    proc_cmd_lbl: RefCell<Option<gtk::Label>>,
    proc_cache: RefCell<HashMap<i32, (u64, u64, Instant)>>,
    proc_tree_mode: Cell<bool>,
    // 启动项 / 服务
    autorun_all: RefCell<Vec<AutorunItem>>,
    autorun_store: RefCell<Option<gtk::ListStore>>,
    autorun_cat: RefCell<String>,
    service_store: RefCell<Option<gtk::ListStore>>,
    service_tv: RefCell<Option<gtk::TreeView>>,
    service_all: RefCell<Vec<ServiceRow>>,
    // 网络
    net_all: RefCell<Vec<NetRow>>,
    net_store: RefCell<Option<gtk::ListStore>>,
    net_search: RefCell<Option<gtk::Entry>>,
    net_count: RefCell<Option<gtk::Label>>,
    // 系统诊断
    diag_cancel: Arc<AtomicBool>,
    diag_rx: RefCell<Option<Receiver<DiagMsg>>>,
    diag_running: Cell<bool>,
    diag_results: RefCell<Vec<DiagCheck>>,
    diag_report: RefCell<Option<gtk::TextBuffer>>,
    diag_count_lbls: RefCell<Vec<gtk::Label>>, // monitored, risk, elapsed
    diag_status: RefCell<Option<gtk::Label>>,
    diag_start: RefCell<Option<Instant>>,
    hosts_buf: RefCell<Option<gtk::TextBuffer>>,
    pkg_store: RefCell<Option<gtk::ListStore>>,
    pkg_all: RefCell<Vec<PackageRow>>,
    pkg_search: RefCell<Option<gtk::Entry>>,
    autorun_count: RefCell<Option<gtk::Label>>,
    service_count: RefCell<Option<gtk::Label>>,
    pkg_count: RefCell<Option<gtk::Label>>,
}

impl App {
    fn rc(&self) -> Rc<App> {
        unsafe { let raw = self as *const App; Rc::increment_strong_count(raw); Rc::from_raw(raw) }
    }
    fn toast(&self, msg: &str) { self.toast_label.set_text(msg); }

    fn new() -> Rc<App> {
        let window = gtk::Window::new(gtk::WindowType::Toplevel);
        window.set_title("HRSword 火绒安全分析工具 · Linux 原生版");
        window.set_default_size(1360, 860);
        window.set_size_request(1080, 680);
        if let Ok(pb) = gdk_pixbuf::Pixbuf::from_read(&include_bytes!("../assets/app-icon.png")[..]) {
            let scaled = pb.scale_simple(48, 48, gdk_pixbuf::InterpType::Bilinear).unwrap_or(pb);
            window.set_icon(Some(&scaled));
        }
        let root = vbox(0);
        root.style_context().add_class("hr-bg");
        root.set_hexpand(true); root.set_vexpand(true);

        // 顶栏
        let header = hbox(12);
        header.style_context().add_class("hr-header");
        header.set_margin_start(14); header.set_margin_end(14); header.set_margin_top(9); header.set_margin_bottom(9);
        if let Ok(pb) = gdk_pixbuf::Pixbuf::from_read(&include_bytes!("../assets/logo.png")[..]) {
            let img = gtk::Image::from_pixbuf(Some(&pb.scale_simple(38, 38, gdk_pixbuf::InterpType::Bilinear).as_ref().unwrap_or(&pb)));
            header.pack_start(&img, false, false, 0);
        }
        let hv = vbox(0);
        let title_row = hbox(8);
        title_row.pack_start(&lbl("HRSword", "hr-brand"), false, false, 0);
        title_row.pack_start(&lbl("火绒安全分析工具 · Linux 原生版", "hr-brand-cn"), false, false, 0);
        hv.pack_start(&title_row, false, false, 0);
        hv.pack_start(&lbl("系统监控 · 进程管理 · 启动项 · 服务 · 驱动 · 网络 · 系统诊断　|　纯 Rust + GTK3 原生实现，无 WebView", "hr-sub"), false, false, 0);
        header.pack_start(&hv, false, false, 0);
        header.pack_start(&spacer(), true, true, 0);
        let ver = lbl("v1.0.0  ·  参考 HRSword 6.0 皮肤/布局", "hr-sub");
        header.pack_end(&ver, false, false, 4);
        let theme_btn = btn("浅色主题", "hr-btn");
        header.pack_end(&theme_btn, false, false, 0);
        root.pack_start(&header, false, false, 0);

        let body = hbox(0);
        body.set_vexpand(true); body.set_hexpand(true);
        let nav = vbox(4);
        nav.style_context().add_class("hr-nav");
        nav.set_size_request(86, -1);
        let mut nav_buttons = Vec::new();
        for (key, icon, text) in [
            ("system", "▤", "系统"), ("process", "▦", "进程"), ("autorun", "↗", "启动项"),
            ("service", "⚙", "服务"), ("drivers", "◆", "驱动"), ("network", "⊕", "网络"), ("sysdiag", "✚", "系统诊断"),
        ] {
            let b = gtk::Button::new();
            b.style_context().add_class("hr-nav-btn");
            b.set_can_focus(false);
            b.set_tooltip_text(Some(text));
            let ib = vbox(2);
            ib.set_halign(gtk::Align::Center);
            let ic = lbl(icon, "hr-nav-icon"); ic.set_xalign(0.5); ic.set_halign(gtk::Align::Center); ic.set_size_request(56, 26);
            let tl = lbl(text, "hr-nav-label"); tl.set_xalign(0.5); tl.set_halign(gtk::Align::Center);
            ib.pack_start(&ic, false, false, 0);
            ib.pack_start(&tl, false, false, 0);
            b.add(&ib);
            nav.pack_start(&b, false, false, 0);
            nav_buttons.push((key.to_string(), b));
        }
        body.pack_start(&nav, false, false, 0);

        let content = vbox(0);
        content.set_hexpand(true); content.set_vexpand(true);
        content.set_margin_start(12); content.set_margin_end(12); content.set_margin_top(10); content.set_margin_bottom(6);
        body.pack_start(&content, true, true, 0);
        root.pack_start(&body, true, true, 0);

        let footer = hbox(8);
        footer.style_context().add_class("hr-footer");
        footer.set_margin_start(14); footer.set_margin_end(14); footer.set_margin_bottom(6);
        let toast_label = lbl("就绪 · 所有数据均实时读取自本机 Linux 系统接口", "hr-toast");
        toast_label.set_ellipsize(gtk::pango::EllipsizeMode::End);
        footer.pack_start(&toast_label, true, true, 0);
        footer.pack_end(&lbl("数据来源：/proc · /sys · systemd · dpkg · /etc　（只读分析，不修改系统配置）", "hr-sub"), false, false, 0);
        root.pack_start(&footer, false, false, 0);
        window.add(&root);

        let app = Rc::new(App {
            window: window.clone(), content, nav_buttons: RefCell::new(nav_buttons.clone()), page: RefCell::new("system".into()),
            dark: Cell::new(true), css_provider: RefCell::new(None), theme_btn: RefCell::new(None), toast_label,
            mon_running: Arc::new(AtomicBool::new(false)), mon_rx: RefCell::new(None), mon_events: RefCell::new(Vec::new()),
            mon_store: RefCell::new(None), mon_scroll: RefCell::new(None), mon_count: RefCell::new(None), mon_shown: RefCell::new(None),
            mon_status: RefCell::new(None), mon_start_btn: RefCell::new(None), mon_filters: RefCell::new(Vec::new()), mon_search: RefCell::new(None),
            proc_store: RefCell::new(None), proc_tree: RefCell::new(None), proc_scroll: RefCell::new(None), proc_iters: RefCell::new(HashMap::new()), proc_details: RefCell::new(None), proc_cmd_lbl: RefCell::new(None),
            proc_cache: RefCell::new(HashMap::new()), proc_tree_mode: Cell::new(true),
            autorun_all: RefCell::new(Vec::new()), autorun_store: RefCell::new(None), autorun_cat: RefCell::new("全部".into()),
            service_store: RefCell::new(None), service_tv: RefCell::new(None), service_all: RefCell::new(Vec::new()),
            net_all: RefCell::new(Vec::new()), net_store: RefCell::new(None), net_search: RefCell::new(None), net_count: RefCell::new(None),
            diag_cancel: Arc::new(AtomicBool::new(false)), diag_rx: RefCell::new(None), diag_running: Cell::new(false),
            diag_results: RefCell::new(Vec::new()), diag_report: RefCell::new(None), diag_count_lbls: RefCell::new(Vec::new()),
            diag_status: RefCell::new(None), diag_start: RefCell::new(None), hosts_buf: RefCell::new(None),
            pkg_store: RefCell::new(None), pkg_all: RefCell::new(Vec::new()), pkg_search: RefCell::new(None),
            autorun_count: RefCell::new(None), service_count: RefCell::new(None), pkg_count: RefCell::new(None),
        });
        app.apply_theme();
        *app.theme_btn.borrow_mut() = Some(theme_btn.clone());
        {
            let a = app.rc();
            theme_btn.connect_clicked(move |b| {
                let d = !a.dark.get();
                a.dark.set(d);
                a.apply_theme();
                b.set_label(if d { "浅色主题" } else { "深色主题" });
                a.toast(if d { "已切换为深色皮肤（HRSword black）" } else { "已切换为浅色皮肤（HRSword white）" });
            });
        }
        for (key, b) in nav_buttons.iter() {
            let a = app.rc();
            let k = key.clone();
            b.connect_clicked(move |_| { a.show_page(&k); });
        }
        {
            let a = app.rc();
            glib::timeout_add_local(Duration::from_millis(150), move || { a.tick(); glib::ControlFlow::Continue });
        }
        {
            let a = app.rc();
            window.connect_destroy(move |_| {
                a.mon_running.store(false, Ordering::Relaxed);
                a.diag_cancel.store(true, Ordering::Relaxed);
                gtk::main_quit();
            });
        }
        app.show_page("system");
        app
    }

    fn css(&self, dark: bool) -> String {
        let (bg, header, panel, panel2, border, text, muted, accent, accent_hover, red, _green, select) = if dark {
            ("#1f1f1f", "#242424", "#2d2d2d", "#313131", "#3d3d3d", "#dddddd", "#8c8c8c", "#de8705", "#eba42a", "#ca4638", "#4caf7a", "#e6a23c")
        } else {
            ("#f4f4f4", "#ffffff", "#f9f9f9", "#efefef", "#bfbfbf", "#1f1f1f", "#595959", "#ff9800", "#d97b00", "#e74c3c", "#2e9e6b", "#ff9800")
        };
        format!(r#"
        window {{ background-color: {bg}; color: {text}; font-family: "Noto Sans CJK SC", "Noto Sans", sans-serif; }}
        .hr-bg {{ background-color: {bg}; }}
        .hr-header {{ background-color: {header}; border: 1px solid {border}; border-radius: 10px; }}
        .hr-footer {{ background-color: transparent; border-top: 1px solid {border}; padding-top: 5px; }}
        .hr-brand {{ color: {accent}; font-size: 22px; font-weight: 900; letter-spacing: 1px; }}
        .hr-brand-cn {{ color: {text}; font-size: 14px; font-weight: 700; }}
        .hr-sub {{ color: {muted}; font-size: 10px; }}
        .hr-toast {{ color: {accent}; font-size: 11px; }}
        .hr-nav {{ background-color: {header}; border: 1px solid {border}; border-radius: 10px; padding: 8px 5px; }}
        .hr-nav-btn {{ background-image: none; background-color: transparent; border: 1px solid transparent; border-radius: 8px; padding: 7px 2px; box-shadow: none; min-width: 74px; }}
        .hr-nav-btn:hover {{ background-color: {panel2}; }}
        .hr-nav-active {{ background-color: {panel2}; border-color: {accent}; }}
        .hr-nav-icon {{ color: {muted}; font-size: 20px; }}
        .hr-nav-label {{ color: {muted}; font-size: 11px; }}
        .hr-nav-active .hr-nav-icon {{ color: {accent}; }}
        .hr-nav-active .hr-nav-label {{ color: {text}; font-weight: 800; }}
        .hr-panel {{ background-color: {header}; border: 1px solid {border}; border-radius: 10px; padding: 10px 12px; }}
        .hr-toolbar {{ background-color: {header}; border: 1px solid {border}; border-radius: 10px; padding: 7px 10px; }}
        .hr-section-title {{ color: {text}; font-size: 16px; font-weight: 800; }}
        .hr-card-title {{ color: {text}; font-size: 13px; font-weight: 700; }}
        .hr-btn {{ background-image: none; background-color: {panel2}; color: {text}; border: 1px solid {border}; border-radius: 6px; padding: 6px 13px; font-size: 12px; box-shadow: none; }}
        .hr-btn:hover {{ background-color: {border}; }}
        .hr-accent-btn {{ background-image: none; background-color: {accent}; color: #15100a; border: 1px solid {accent_hover}; border-radius: 6px; padding: 6px 15px; font-size: 12px; font-weight: 800; box-shadow: none; }}
        .hr-accent-btn:hover {{ background-color: {accent_hover}; }}
        .hr-danger-btn {{ background-image: none; background-color: transparent; color: {red}; border: 1px solid {red}; border-radius: 6px; padding: 6px 13px; font-size: 12px; box-shadow: none; }}
        .hr-danger-btn:hover {{ background-color: {red}; color: #ffffff; }}
        .hr-stat-card {{ background-color: {panel}; border: 1px solid {border}; border-radius: 8px; padding: 8px 14px; }}
        .hr-stat-num {{ color: {accent}; font-size: 21px; font-weight: 900; }}
        .hr-stat-risk {{ color: {red}; font-size: 21px; font-weight: 900; }}
        .hr-stat-lbl {{ color: {muted}; font-size: 10px; }}
        .hr-kv-key {{ color: {muted}; font-size: 12px; }}
        .hr-kv-val {{ color: {text}; font-size: 12px; font-family: "DejaVu Sans Mono", "Noto Sans Mono CJK SC", monospace; }}
        .hr-scroll, .hr-scroll viewport {{ background-color: {panel}; border: 1px solid {border}; border-radius: 6px; }}
        treeview.hr-tree.view {{ background-color: {panel}; color: {text}; font-size: 11px; }}
        treeview.hr-tree.view:selected {{ background-color: {select}; color: #111111; }}
        treeview.hr-tree.view header button {{ background-image: none; background-color: {panel2}; color: {muted}; border: 1px solid {border}; border-radius: 0; box-shadow: none; padding: 4px 6px; font-size: 11px; font-weight: 700; }}
        .hr-textview {{ background-color: {panel}; color: {text}; font-size: 12px; }}
        .hr-textview text {{ background-color: {panel}; color: {text}; }}
        entry {{ background-image: none; background-color: {panel}; color: {text}; border: 1px solid {border}; border-radius: 6px; padding: 5px 8px; min-height: 20px; }}
        entry:focus {{ border-color: {accent}; }}
        checkbutton {{ color: {text}; }}
        checkbutton check {{ background-image: none; background-color: {panel}; border: 1px solid {border}; border-radius: 3px; -gtk-icon-source: none; }}
        checkbutton check:checked {{ background-color: {accent}; border-color: {accent}; }}
        notebook {{ background-color: transparent; }}
        notebook header {{ background-color: {header}; border: 1px solid {border}; border-radius: 8px; padding: 2px; }}
        notebook tab {{ background-color: transparent; color: {muted}; padding: 5px 15px; border-radius: 6px; }}
        notebook tab:checked {{ background-color: {accent}; color: #15100a; font-weight: 800; }}
        notebook stack {{ background-color: transparent; }}
        combobox button {{ background-image: none; background-color: {panel2}; color: {text}; border: 1px solid {border}; border-radius: 6px; box-shadow: none; padding: 4px 10px; }}
        combobox arrow {{ color: {text}; }}
        scrollbar slider {{ background-color: {border}; border-radius: 4px; min-width: 6px; min-height: 6px; }}
        separator {{ background-color: {border}; }}
        dialog {{ background-color: {header}; }}
        "#)
    }

    fn apply_theme(&self) {
        let screen = gtk::gdk::Screen::default().expect("screen");
        if let Some(p) = self.css_provider.borrow_mut().take() {
            gtk::StyleContext::remove_provider_for_screen(&screen, &p);
        }
        let p = gtk::CssProvider::new();
        if let Err(e) = p.load_from_data(self.css(self.dark.get()).as_bytes()) { eprintln!("[HRSword] CSS 错误：{e}"); }
        gtk::StyleContext::add_provider_for_screen(&screen, &p, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
        *self.css_provider.borrow_mut() = Some(p);
    }

    fn reset_page_refs(&self) {
        *self.mon_store.borrow_mut() = None;
        *self.mon_scroll.borrow_mut() = None;
        *self.mon_count.borrow_mut() = None;
        *self.mon_shown.borrow_mut() = None;
        *self.mon_status.borrow_mut() = None;
        *self.mon_start_btn.borrow_mut() = None;
        self.mon_filters.borrow_mut().clear();
        *self.mon_search.borrow_mut() = None;
        *self.proc_store.borrow_mut() = None;
        *self.proc_tree.borrow_mut() = None;
        *self.proc_scroll.borrow_mut() = None;
        self.proc_iters.borrow_mut().clear();
        *self.proc_details.borrow_mut() = None;
        *self.proc_cmd_lbl.borrow_mut() = None;
        *self.autorun_store.borrow_mut() = None;
        *self.service_store.borrow_mut() = None;
        *self.service_tv.borrow_mut() = None;
        *self.net_store.borrow_mut() = None;
        *self.net_search.borrow_mut() = None;
        *self.net_count.borrow_mut() = None;
        *self.diag_report.borrow_mut() = None;
        self.diag_count_lbls.borrow_mut().clear();
        *self.diag_status.borrow_mut() = None;
        *self.hosts_buf.borrow_mut() = None;
        *self.pkg_store.borrow_mut() = None;
        *self.pkg_search.borrow_mut() = None;
        *self.autorun_count.borrow_mut() = None;
        *self.service_count.borrow_mut() = None;
        *self.pkg_count.borrow_mut() = None;
    }

    fn show_page(&self, key: &str) {
        *self.page.borrow_mut() = key.to_string();
        for (k, b) in self.nav_buttons.borrow().iter() {
            if k == key { b.style_context().add_class("hr-nav-active"); } else { b.style_context().remove_class("hr-nav-active"); }
        }
        clear(&self.content);
        self.reset_page_refs();
        match key {
            "system" => self.build_system(),
            "process" => self.build_process(),
            "autorun" => self.build_autorun(),
            "service" => self.build_service(),
            "drivers" => self.build_drivers(),
            "network" => self.build_network(),
            "sysdiag" => self.build_sysdiag(),
            _ => {}
        }
        self.content.show_all();
    }

    fn tick(&self) {
        // 实时监控消息
        let mut got = false;
        {
            let mut incoming = Vec::new();
            if let Some(rx) = self.mon_rx.borrow().as_ref() {
                while let Ok(e) = rx.try_recv() { incoming.push(e); }
            }
            if !incoming.is_empty() {
                got = true;
                let mut ev = self.mon_events.borrow_mut();
                ev.extend(incoming);
                let len = ev.len();
                if len > 1200 { ev.drain(0..len - 1200); }
            }
        }
        if got && *self.page.borrow() == "system" { self.rebuild_mon_rows(); }
        // 诊断消息
        let mut diag_done = None;
        if let Some(rx) = self.diag_rx.borrow().as_ref() {
            if let Ok(msg) = rx.try_recv() { diag_done = Some(msg); }
        }
        if let Some(DiagMsg::Done(checks, ms)) = diag_done { self.finish_diag(checks, ms); }
        // 更新诊断耗时
        if self.diag_running.get() {
            if let Some(st) = self.diag_start.borrow().as_ref() {
                let labels = self.diag_count_lbls.borrow();
                if let Some(l) = labels.get(2) { l.set_text(&format!("{:.1}s", st.elapsed().as_secs_f64())); }
            }
        }
        // 周期刷新
        let page = self.page.borrow().clone();
        if page == "process" && self.proc_store.borrow().is_some() { self.update_procs_inplace(); }
        if page == "network" && self.net_store.borrow().is_some() { self.refresh_network(); }
    }

    fn page_header(&self, title: &str, desc: &str) -> gtk::Box {
        let vb = vbox(2);
        vb.pack_start(&lbl(title, "hr-section-title"), false, false, 0);
        let d = lbl(desc, "hr-sub"); d.set_line_wrap(true); d.set_max_width_chars(120);
        vb.pack_start(&d, false, false, 0);
        vb
    }

    // ---------------- 系统（实时监控） ----------------
    fn build_system(&self) {
        let head = self.page_header("系统", "实时行为监控：基于 /proc 轮询捕获进程创建/退出与新建网络连接，基于目录快照捕获文件创建/修改/删除（可用环境变量 HRSWORD_WATCH_DIRS 配置监控目录）");
        self.content.pack_start(&head, false, false, 4);

        let bar = hbox(8);
        bar.style_context().add_class("hr-toolbar");
        let start_btn = btn("开启监控", "hr-accent-btn");
        let stop_btn = btn("停止监控", "hr-btn");
        let clear_btn = btn("清空全部日志", "hr-btn");
        let export_btn = btn("导出日志", "hr-btn");
        bar.pack_start(&start_btn, false, false, 0);
        bar.pack_start(&stop_btn, false, false, 0);
        bar.pack_start(&clear_btn, false, false, 0);
        bar.pack_start(&export_btn, false, false, 0);
        bar.pack_start(&lbl("过滤：", "hr-sub"), false, false, 8);
        let mut filters = Vec::new();
        for kind in ["执行", "文件", "网络", "退出"] {
            let cb = gtk::CheckButton::with_label(kind);
            cb.set_active(true);
            let a = self.rc();
            cb.connect_toggled(move |_| { if *a.page.borrow() == "system" { a.rebuild_mon_rows(); } });
            bar.pack_start(&cb, false, false, 0);
            filters.push((kind.to_string(), cb));
        }
        *self.mon_filters.borrow_mut() = filters;
        bar.pack_start(&spacer(), true, true, 0);
        let search = gtk::Entry::new();
        search.set_placeholder_text(Some("搜索 进程 / 动作 / 路径…"));
        search.set_width_chars(22);
        {
            let a = self.rc();
            search.connect_changed(move |_| { if *a.page.borrow() == "system" { a.rebuild_mon_rows(); } });
        }
        bar.pack_start(&search, false, false, 0);
        *self.mon_search.borrow_mut() = Some(search);
        self.content.pack_start(&bar, false, false, 0);

        let stats = hbox(8);
        let mk = |title: &str| {
            let lbl_v = lbl(title, "hr-stat-lbl");
            lbl_v
        };
        let c1 = lbl("0", "hr-stat-num"); *self.mon_count.borrow_mut() = Some(c1.clone());
        let c2 = lbl("0", "hr-stat-num"); *self.mon_shown.borrow_mut() = Some(c2.clone());
        let c3 = lbl("已停止", "hr-stat-num"); *self.mon_status.borrow_mut() = Some(c3.clone());
        for (num, t) in [(c1, "总日志数"), (c2, "显示日志数"), (c3, "监控状态")] {
            let card = hbox(8);
            card.style_context().add_class("hr-stat-card");
            card.pack_start(&mk(t), false, false, 0);
            card.pack_start(&num, false, false, 0);
            stats.pack_start(&card, false, false, 0);
        }
        stats.pack_start(&spacer(), true, true, 0);
        self.content.pack_start(&stats, false, false, 0);

        let (sw, _tv, store) = make_table(&[("时间", 92), ("PID", 72), ("进程名", 130), ("动作", 100), ("参数", 280), ("路径", 260), ("结果", 80)]);
        *self.mon_store.borrow_mut() = Some(store);
        *self.mon_scroll.borrow_mut() = Some(sw.clone());
        self.content.pack_start(&sw, true, true, 0);

        {
            let a = self.rc();
            start_btn.connect_clicked(move |_| {
                if a.mon_running.load(Ordering::Relaxed) { a.toast("监控已在运行中"); return; }
                a.mon_running.store(true, Ordering::Relaxed);
                let (tx, rx) = mpsc::channel();
                *a.mon_rx.borrow_mut() = Some(rx);
                spawn_monitor(tx, a.mon_running.clone());
                if let Some(l) = a.mon_status.borrow().as_ref() { l.set_text("监控中"); }
                if let Some(b) = a.mon_start_btn.borrow().as_ref() { b.set_sensitive(false); }
                a.toast("已开启实时监控：进程、网络与文件变更事件将实时显示");
            });
        }
        {
            let a = self.rc();
            stop_btn.connect_clicked(move |_| {
                a.mon_running.store(false, Ordering::Relaxed);
                *a.mon_rx.borrow_mut() = None;
                if let Some(l) = a.mon_status.borrow().as_ref() { l.set_text("已停止"); }
                if let Some(b) = a.mon_start_btn.borrow().as_ref() { b.set_sensitive(true); }
                a.toast("已停止实时监控");
            });
        }
        {
            let a = self.rc();
            clear_btn.connect_clicked(move |_| {
                a.mon_events.borrow_mut().clear();
                a.rebuild_mon_rows();
                a.toast("已清空全部监控日志");
            });
        }
        {
            let a = self.rc();
            export_btn.connect_clicked(move |_| { a.export_monitor_log(); });
        }
        *self.mon_start_btn.borrow_mut() = Some(start_btn.clone());
        if self.mon_running.load(Ordering::Relaxed) {
            start_btn.set_sensitive(false);
            if let Some(l) = self.mon_status.borrow().as_ref() { l.set_text("监控中"); }
        } else if self.mon_start_btn.borrow().is_some() {
            if let Some(l) = self.mon_status.borrow().as_ref() { l.set_text("已停止"); }
        }
        self.rebuild_mon_rows();
    }

    fn rebuild_mon_rows(&self) {
        let Some(store) = self.mon_store.borrow().clone() else { return; };
        let events = self.mon_events.borrow().clone();
        let filter_map: HashMap<String, bool> = self.mon_filters.borrow().iter().map(|(k, cb)| (k.clone(), cb.is_active())).collect();
        let query = self.mon_search.borrow().as_ref().map(|e| e.text().to_string().to_lowercase()).unwrap_or_default();
        store.clear();
        let mut shown = 0usize;
        for e in &events {
            if !filter_map.get(&e.kind).copied().unwrap_or(true) { continue; }
            if !query.is_empty() {
                let hay = format!("{} {} {} {} {} {}", e.proc_name, e.action, e.param, e.path, e.pid, e.result).to_lowercase();
                if !hay.contains(&query) { continue; }
            }
            add_row(&store, &[e.time.clone(), e.pid.to_string(), e.proc_name.clone(), e.action.clone(), e.param.clone(), e.path.clone(), e.result.clone()]);
            shown += 1;
        }
        if let Some(l) = self.mon_count.borrow().as_ref() { l.set_text(&events.len().to_string()); }
        if let Some(l) = self.mon_shown.borrow().as_ref() { l.set_text(&shown.to_string()); }
        if shown > 0 {
            if let Some(sw) = self.mon_scroll.borrow().as_ref() { sw.vadjustment().set_value(sw.vadjustment().upper()); }
        }
    }

    fn export_monitor_log(&self) {
        let dlg = {
            let d = gtk::FileChooserDialog::new(Some("导出监控日志"), Some(&self.window), gtk::FileChooserAction::Save);
            d.add_button("取消", gtk::ResponseType::Cancel); d.add_button("保存", gtk::ResponseType::Accept); d
        };
        dlg.set_do_overwrite_confirmation(true);
        dlg.set_current_name(&format!("hrsword-monitor-{}.txt", chrono::Local::now().format("%Y%m%d-%H%M%S")));
        let app = self.rc();
        dlg.connect_response(move |d, resp| {
            if resp == gtk::ResponseType::Accept {
                if let Some(chooser) = d.downcast_ref::<gtk::FileChooserDialog>() {
                    if let Some(path) = chooser.filename() {
                        let mut out = String::from("时间\tPID\t进程名\t动作\t参数\t路径\t结果\n");
                        for e in app.mon_events.borrow().iter() {
                            out.push_str(&format!("{}\t{}\t{}\t{}\t{}\t{}\t{}\n", e.time, e.pid, e.proc_name, e.action, e.param, e.path, e.result));
                        }
                        match fs::write(&path, out) { Ok(_) => app.toast(&format!("日志已导出：{}", path.display())), Err(e) => app.toast(&format!("导出失败：{e}")) }
                    }
                }
            }
            d.close();
        });
        dlg.show_all();
    }

    // ---------------- 进程 ----------------
    fn build_process(&self) {
        let head = self.page_header("进程", "查看系统进程与父子关系；选中进程可查看模块映射、句柄、线程与环境变量，并支持结束进程（SIGTERM → SIGKILL）");
        self.content.pack_start(&head, false, false, 4);

        let bar = hbox(8);
        bar.style_context().add_class("hr-toolbar");
        let kill_btn = btn("结束进程", "hr-danger-btn");
        let refresh_btn = btn("刷新", "hr-btn");
        let tree_label = if self.proc_tree_mode.get() { "进程树：开" } else { "进程树：关" };
        let tree_btn = btn(tree_label, "hr-btn");
        bar.pack_start(&kill_btn, false, false, 0);
        bar.pack_start(&refresh_btn, false, false, 0);
        bar.pack_start(&tree_btn, false, false, 0);
        bar.pack_start(&spacer(), true, true, 0);
        bar.pack_start(&lbl("自动刷新间隔 1.5 秒 · CPU% 为两次采样差值", "hr-sub"), false, false, 0);
        self.content.pack_start(&bar, false, false, 0);

        let (sw, tv, store) = make_table(&[("进程名", 180), ("PID", 70), ("PPID", 70), ("用户", 95), ("CPU%", 70), ("内存", 90), ("路径", 230), ("描述 / 命令行", 390)]);
        *self.proc_store.borrow_mut() = Some(store);
        *self.proc_tree.borrow_mut() = Some(tv.clone());
        *self.proc_scroll.borrow_mut() = Some(sw.clone());
        self.content.pack_start(&sw, true, true, 0);

        let cmd_lbl = lbl("未选择进程", "hr-sub");
        *self.proc_cmd_lbl.borrow_mut() = Some(cmd_lbl.clone());
        self.content.pack_start(&cmd_lbl, false, false, 2);

        let nb = gtk::Notebook::new();
        nb.set_vexpand(false);
        nb.set_size_request(-1, 190);
        let mut views = Vec::new();
        for title in ["模块 (maps)", "句柄 (fd)", "线程 (task)", "环境 (environ)"] {
            let (vsw, vtv) = text_view("（选择上方进程后显示）", false, true);
            vtv.buffer().unwrap().set_text("（选择上方进程后显示）");
            nb.append_page(&vsw, Some(&gtk::Label::new(Some(title))));
            views.push(vtv);
        }
        *self.proc_details.borrow_mut() = Some(views);
        self.content.pack_start(&nb, false, false, 0);

        {
            let a = self.rc();
            tv.selection().connect_changed(move |sel| {
                if let Some((model, iter)) = sel.selected() {
                    let pid_s = model.value(&iter, 1).get::<String>().unwrap_or_default();
                    let path = model.value(&iter, 6).get::<String>().unwrap_or_default();
                    let name = model.value(&iter, 0).get::<String>().unwrap_or_default();
                    if let Ok(pid) = pid_s.parse::<i32>() {
                        let d = proc_details(pid);
                        if let Some(l) = a.proc_cmd_lbl.borrow().as_ref() { l.set_text(&format!("已选：{} (PID {}) · 映像：{} · 命令行：{}", name.trim_start_matches(|c: char| !c.is_alphanumeric() && !c.is_ascii_alphabetic()), pid, path, if d.cmdline.is_empty() { "—" } else { &d.cmdline }.chars().take(160).collect::<String>())); }
                        if let Some(vs) = a.proc_details.borrow().as_ref() {
                            if vs.len() >= 4 {
                                vs[0].buffer().unwrap().set_text(&d.maps);
                                vs[1].buffer().unwrap().set_text(&d.fds);
                                vs[2].buffer().unwrap().set_text(&d.threads);
                                vs[3].buffer().unwrap().set_text(&format!("{}\n\n── /proc/{pid}/status ──\n{}", d.env, d.status));
                            }
                        }
                    }
                }
            });
        }
        {
            let a = self.rc();
            refresh_btn.connect_clicked(move |_| { a.refresh_procs(); a.toast("进程列表已刷新"); });
        }
        {
            let a = self.rc();
            let tb_btn = tree_btn.clone();
            tree_btn.connect_clicked(move |_| {
                let n = !a.proc_tree_mode.get();
                a.proc_tree_mode.set(n);
                tb_btn.set_label(if n { "进程树：开" } else { "进程树：关" });
                a.refresh_procs();
            });
        }
        {
            let a = self.rc();
            kill_btn.connect_clicked(move |_| {
                let Some(tv) = a.proc_tree.borrow().clone() else { return; };
                let Some((model, iter)) = tv.selection().selected() else { a.toast("请先在进程列表中选择要结束的进程"); return; };
                let pid_s = model.value(&iter, 1).get::<String>().unwrap_or_default();
                let name = model.value(&iter, 0).get::<String>().unwrap_or_default();
                let Ok(pid) = pid_s.parse::<i32>() else { return; };
                let dlg = gtk::MessageDialog::new(Some(&a.window), gtk::DialogFlags::MODAL, gtk::MessageType::Question, gtk::ButtonsType::None, &format!("确认结束进程 {}（PID {}）？将依次发送 SIGTERM 与 SIGKILL。", name, pid));
                dlg.set_title("结束进程");
                dlg.add_button("取消", gtk::ResponseType::Cancel);
                dlg.add_button("结束进程", gtk::ResponseType::Ok);
                let app = a.rc();
                dlg.connect_response(move |d, resp| {
                    if resp == gtk::ResponseType::Ok {
                        match kill_pid(pid) {
                            Ok(_) => app.toast(&format!("已结束进程 {}（PID {}）", name, pid)),
                            Err(e) => app.toast(&format!("结束进程失败：{e}")),
                        }
                    }
                    d.close();
                });
                dlg.show_all();
            });
        }
        self.refresh_procs();
    }

    fn refresh_procs(&self) {
        let Some(store) = self.proc_store.borrow().clone() else { return; };
        let rows = { let mut cache = self.proc_cache.borrow_mut(); snapshot_procs(&mut cache) };
        let sel_pid: Option<String> = self.proc_tree.borrow().as_ref().and_then(|tv| tv.selection().selected()).and_then(|(m, it)| m.value(&it, 1).get::<String>().ok());
        let scroll_val = self.proc_scroll.borrow().as_ref().map(|sw| sw.vadjustment().value()).unwrap_or(0.0);
        store.clear();
        let tree_mode = self.proc_tree_mode.get();
        let ordered = compute_tree_order(&rows, tree_mode);
        let by_pid: HashMap<i32, &ProcRow> = rows.iter().map(|r| (r.pid, r)).collect();
        let mut sel_iter = None;
        let mut iters = HashMap::new();
        for (pid, depth) in ordered {
            let Some(r) = by_pid.get(&pid) else { continue; };
            let iter = store.append();
            let vals = proc_vals(r, tree_mode, depth);
            for (i, v) in vals.iter().enumerate() { store.set_value(&iter, i as u32, &v.to_value()); }
            iters.insert(r.pid, iter);
            if Some(r.pid.to_string()) == sel_pid { sel_iter = Some(iter); }
        }
        *self.proc_iters.borrow_mut() = iters;
        if let Some(it) = sel_iter {
            if let Some(tv) = self.proc_tree.borrow().as_ref() { tv.selection().select_iter(&it); }
        }
        if scroll_val > 0.0 {
            if let Some(sw) = self.proc_scroll.borrow().clone() {
                glib::timeout_add_local_once(Duration::from_millis(25), move || {
                    let adj = sw.vadjustment();
                    adj.set_value(scroll_val.min((adj.upper() - adj.page_size()).max(0.0)));
                });
            }
        }
    }

    /// 自动刷新时原位更新现有行，只增删变更进程，避免清空列表造成滚动位置/选中项跳动
    fn update_procs_inplace(&self) {
        let Some(store) = self.proc_store.borrow().clone() else { return; };
        let rows = { let mut cache = self.proc_cache.borrow_mut(); snapshot_procs(&mut cache) };
        let tree_mode = self.proc_tree_mode.get();
        let depths: HashMap<i32, usize> = compute_tree_order(&rows, tree_mode).into_iter().collect();
        let cur_pids: std::collections::HashSet<i32> = rows.iter().map(|r| r.pid).collect();
        let mut iters = self.proc_iters.borrow_mut();
        let gone: Vec<i32> = iters.keys().copied().filter(|p| !cur_pids.contains(p)).collect();
        for p in gone {
            if let Some(it) = iters.remove(&p) { store.remove(&it); }
        }
        for r in &rows {
            let depth = *depths.get(&r.pid).unwrap_or(&0);
            let vals = proc_vals(r, tree_mode, depth);
            if let Some(it) = iters.get(&r.pid) {
                for (i, v) in vals.iter().enumerate() { store.set_value(it, i as u32, &v.to_value()); }
            } else {
                let it = store.append();
                for (i, v) in vals.iter().enumerate() { store.set_value(&it, i as u32, &v.to_value()); }
                iters.insert(r.pid, it);
            }
        }
    }

    // ---------------- 启动项 ----------------
    fn build_autorun(&self) {
        let head = self.page_header("启动项", "汇总 Linux 系统开机/登录自动执行项：桌面自启、systemd 启用单元、Cron 计划任务、Shell 启动脚本、动态链接预加载与内核模块加载配置");
        self.content.pack_start(&head, false, false, 4);

        let bar = hbox(8);
        bar.style_context().add_class("hr-toolbar");
        bar.pack_start(&lbl("启动项分类：", "hr-text"), false, false, 0);
        let combo = gtk::ComboBoxText::new();
        for c in ["全部", "桌面自启", "Systemd 服务", "计划任务", "Shell 启动", "动态链接", "内核模块"] { combo.append_text(c); }
        combo.set_active(Some(0));
        bar.pack_start(&combo, false, false, 0);
        let refresh = btn("刷新", "hr-btn");
        bar.pack_start(&refresh, false, false, 0);
        bar.pack_start(&spacer(), true, true, 0);
        let count_lbl = lbl("", "hr-sub");
        bar.pack_end(&count_lbl, false, false, 0);
        self.content.pack_start(&bar, false, false, 0);

        let (sw, _tv, store) = make_table(&[("名称", 200), ("类别", 115), ("路径", 300), ("状态", 120), ("说明 / 详情", 480)]);
        *self.autorun_store.borrow_mut() = Some(store);
        self.content.pack_start(&sw, true, true, 0);
        *self.autorun_all.borrow_mut() = scan_autorun();
        *self.autorun_cat.borrow_mut() = "全部".into();
        *self.autorun_count.borrow_mut() = Some(count_lbl.clone());
        self.fill_autorun();
        {
            let a = self.rc();
            combo.connect_changed(move |c| {
                if let Some(t) = c.active_text() { *a.autorun_cat.borrow_mut() = t.to_string(); a.fill_autorun(); }
            });
        }
        {
            let a = self.rc();
            refresh.connect_clicked(move |_| { *a.autorun_all.borrow_mut() = scan_autorun(); a.fill_autorun(); a.toast("启动项已重新扫描"); });
        }
    }

    fn fill_autorun(&self) {
        let Some(store) = self.autorun_store.borrow().clone() else { return; };
        let cat = self.autorun_cat.borrow().clone();
        store.clear();
        let mut shown = 0usize;
        for it in self.autorun_all.borrow().iter() {
            if cat != "全部" && it.category != cat { continue; }
            add_row(&store, &[it.name.clone(), it.category.clone(), it.path.clone(), it.status.clone(), it.detail.clone()]);
            shown += 1;
        }
        if let Some(l) = self.autorun_count.borrow().as_ref() {
            l.set_text(&format!("显示 {shown} / 共 {} 项", self.autorun_all.borrow().len()));
        }
    }

    // ---------------- 服务 ----------------
    fn build_service(&self) {
        let head = self.page_header("服务", "列出本机 systemd 服务单元、运行状态、启动类型、单元文件路径与主进程 PID（来自 systemctl 与 /proc 解析）");
        self.content.pack_start(&head, false, false, 4);

        let bar = hbox(8);
        bar.style_context().add_class("hr-toolbar");
        let start_b = btn("启动服务", "hr-btn");
        let stop_b = btn("停止服务", "hr-btn");
        let restart_b = btn("重启服务", "hr-btn");
        let refresh_b = btn("刷新", "hr-btn");
        bar.pack_start(&start_b, false, false, 0);
        bar.pack_start(&stop_b, false, false, 0);
        bar.pack_start(&restart_b, false, false, 0);
        bar.pack_start(&refresh_b, false, false, 0);
        bar.pack_start(&spacer(), true, true, 0);
        let count_lbl = lbl("", "hr-sub");
        bar.pack_end(&count_lbl, false, false, 0);
        self.content.pack_start(&bar, false, false, 0);

        let (sw, tv, store) = make_table(&[("服务名", 230), ("显示名 / 描述", 270), ("状态", 90), ("启动类型", 120), ("PID", 70), ("路径 / ExecStart", 500)]);
        *self.service_store.borrow_mut() = Some(store);
        *self.service_tv.borrow_mut() = Some(tv);
        self.content.pack_start(&sw, true, true, 0);
        *self.service_count.borrow_mut() = Some(count_lbl.clone());
        self.fill_services();
        for (b, action, label) in [(start_b, "start", "启动服务"), (stop_b, "stop", "停止服务"), (restart_b, "restart", "重启服务")] {
            let a = self.rc();
            b.connect_clicked(move |_| {
                let Some(tv) = a.service_tv.borrow().clone() else { return; };
                let Some((model, iter)) = tv.selection().selected() else { a.toast("请先选择一个服务单元"); return; };
                let unit = model.value(&iter, 0).get::<String>().unwrap_or_default();
                let _ = label;
                match service_action(action, &unit) {
                    Ok(msg) => { a.toast(&format!("{msg}（将在下次刷新显示最新状态）")); }
                    Err(e) => { a.toast(&format!("systemctl {action} {unit} 失败：{}", e.chars().take(90).collect::<String>())); }
                }
                a.fill_services();
            });
        }
        {
            let a = self.rc();
            refresh_b.connect_clicked(move |_| { a.fill_services(); a.toast("服务列表已刷新"); });
        }
    }

    fn fill_services(&self) {
        let Some(store) = self.service_store.borrow().clone() else { return; };
        let rows = scan_services();
        *self.service_all.borrow_mut() = rows.clone();
        store.clear();
        for r in &rows {
            add_row(&store, &[r.name.clone(), r.desc.clone(), r.state.clone(), r.startup.clone(), r.pid.clone(), r.path.clone()]);
        }
        if let Some(l) = self.service_count.borrow().as_ref() {
            l.set_text(&format!("共 {} 个 systemd 服务单元（运行中 {} 个）", rows.len(), rows.iter().filter(|r| r.state == "运行中").count()));
        }
    }

    // ---------------- 驱动 ----------------
    fn build_drivers(&self) {
        let head = self.page_header("驱动", "查看已加载内核模块（/proc/modules）与本机存储设备、文件系统挂载情况（/sys/block、/proc/mounts）");
        self.content.pack_start(&head, false, false, 4);
        let nb = gtk::Notebook::new();
        let refresh = btn("刷新", "hr-btn");
        let bar = hbox(8);
        bar.style_context().add_class("hr-toolbar");
        bar.pack_start(&refresh, false, false, 0);
        let mod_count = lbl("", "hr-sub"); bar.pack_end(&mod_count, false, false, 0);
        let nb_holder = vbox(6); nb_holder.pack_start(&bar, false, false, 0); nb_holder.pack_start(&nb, true, true, 0);
        self.content.pack_start(&nb_holder, true, true, 0);

        let (sw1, _tv1, st1) = make_table(&[("模块名", 240), ("内存大小", 160), ("引用计数", 85), ("依赖模块", 330), ("状态", 100)]);
        let (sw2, _tv2, st2) = make_table(&[("设备 / 源", 240), ("类型", 170), ("详细信息", 330), ("挂载点", 230), ("状态", 100)]);
        nb.append_page(&sw1, Some(&gtk::Label::new(Some("内核模块"))));
        nb.append_page(&sw2, Some(&gtk::Label::new(Some("存储设备与挂载"))));
        let fill1 = Rc::new({ let st = st1.clone(); let mc = mod_count.clone(); move || { let rows = scan_modules(); st.clear(); for r in &rows { add_row(&st, &[r.name.clone(), r.size.clone(), r.refs.clone(), r.used_by.clone(), r.state.clone()]); } mc.set_text(&format!("已加载 {} 个内核模块", rows.len())); } });
        let fill2 = Rc::new({ let st = st2.clone(); move || { let rows = scan_devices(); st.clear(); for r in &rows { add_row(&st, &[r.name.clone(), r.kind.clone(), r.info.clone(), r.mount.clone(), r.status.clone()]); } } });
        (fill1.clone())();
        (fill2.clone())();
        let f1 = fill1.clone(); let f2 = fill2.clone();
        {
            let a = self.rc();
            refresh.connect_clicked(move |_| { f1(); f2(); a.toast("驱动与设备信息已刷新"); });
        }
    }

    // ---------------- 网络 ----------------
    fn build_network(&self) {
        let head = self.page_header("网络", "列出本机 TCP/UDP/TCP6/UDP6 套接字及其所属进程（/proc/net/* 与 /proc/<pid>/fd inode 关联），自动标记监听、主动连接与无主套接字");
        self.content.pack_start(&head, false, false, 4);
        let bar = hbox(8);
        bar.style_context().add_class("hr-toolbar");
        let refresh = btn("刷新", "hr-btn");
        bar.pack_start(&refresh, false, false, 0);
        bar.pack_start(&spacer(), true, true, 0);
        let search = gtk::Entry::new();
        search.set_placeholder_text(Some("搜索 进程 / 地址 / 端口 / 状态…"));
        search.set_width_chars(28);
        {
            let a = self.rc();
            search.connect_changed(move |_| { if *a.page.borrow() == "network" { a.rebuild_net_rows(); } });
        }
        bar.pack_start(&search, false, false, 0);
        *self.net_search.borrow_mut() = Some(search);
        let count = lbl("", "hr-sub");
        bar.pack_start(&count, false, false, 0);
        *self.net_count.borrow_mut() = Some(count);
        self.content.pack_start(&bar, false, false, 0);

        let (sw, _tv, store) = make_table(&[("进程名", 150), ("PID", 75), ("协议", 65), ("本地地址", 190), ("远端地址", 190), ("状态", 110), ("访问模式", 120), ("安全状态", 140)]);
        *self.net_store.borrow_mut() = Some(store);
        self.content.pack_start(&sw, true, true, 0);
        {
            let a = self.rc();
            refresh.connect_clicked(move |_| { a.refresh_network(); a.toast("网络连接列表已刷新"); });
        }
        self.refresh_network();
    }

    fn refresh_network(&self) {
        *self.net_all.borrow_mut() = scan_network();
        self.rebuild_net_rows();
    }

    fn rebuild_net_rows(&self) {
        let Some(store) = self.net_store.borrow().clone() else { return; };
        let q = self.net_search.borrow().as_ref().map(|e| e.text().to_string().to_lowercase()).unwrap_or_default();
        store.clear();
        let mut shown = 0;
        for r in self.net_all.borrow().iter() {
            if !q.is_empty() {
                let hay = format!("{} {} {} {} {} {} {}", r.proc_name, r.pid, r.proto, r.laddr, r.raddr, r.state, r.safety).to_lowercase();
                if !hay.contains(&q) { continue; }
            }
            add_row(&store, &[r.proc_name.clone(), r.pid.to_string(), r.proto.clone(), r.laddr.clone(), r.raddr.clone(), r.state.clone(), r.mode.clone(), r.safety.clone()]);
            shown += 1;
        }
        if let Some(l) = self.net_count.borrow().as_ref() { l.set_text(&format!("显示 {shown} / 共 {} 条套接字", self.net_all.borrow().len())); }
    }

    // ---------------- 系统诊断 ----------------
    fn build_sysdiag(&self) {
        let head = self.page_header("系统诊断", "一键安全体检 + 系统摘要 / 硬件 / 网络配置 / 环境变量 / 已安装应用 / Hosts 管理（全部为真实本机数据）");
        self.content.pack_start(&head, false, false, 4);
        let nb = gtk::Notebook::new();
        nb.set_vexpand(true);
        self.content.pack_start(&nb, true, true, 0);

        // 一键诊断
        let diag_tab = vbox(8);
        diag_tab.set_margin_top(8); diag_tab.set_margin_start(6); diag_tab.set_margin_end(6);
        let bar = hbox(8);
        bar.style_context().add_class("hr-toolbar");
        let start_b = btn("开始一键诊断", "hr-accent-btn");
        let stop_b = btn("停止诊断", "hr-btn");
        let redo_b = btn("重新诊断", "hr-btn");
        let export_b = btn("导出报告", "hr-btn");
        let cfg_b = btn("配置", "hr-btn");
        bar.pack_start(&start_b, false, false, 0);
        bar.pack_start(&stop_b, false, false, 0);
        bar.pack_start(&redo_b, false, false, 0);
        bar.pack_start(&export_b, false, false, 0);
        bar.pack_start(&cfg_b, false, false, 0);
        bar.pack_start(&spacer(), true, true, 0);
        let status_l = lbl("尚未开始诊断", "hr-sub");
        *self.diag_status.borrow_mut() = Some(status_l.clone());
        bar.pack_end(&status_l, false, false, 0);
        diag_tab.pack_start(&bar, false, false, 0);

        let cards = hbox(8);
        let n1 = lbl("0", "hr-stat-num"); let n2 = lbl("0", "hr-stat-risk"); let n3 = lbl("0.0s", "hr-stat-num");
        *self.diag_count_lbls.borrow_mut() = vec![n1.clone(), n2.clone(), n3.clone()];
        for (num, t) in [(n1, "监测项"), (n2, "病毒 / 风险项"), (n3, "诊断耗时")] {
            let card = hbox(8); card.style_context().add_class("hr-stat-card");
            card.pack_start(&lbl(t, "hr-stat-lbl"), false, false, 0);
            card.pack_start(&num, false, false, 0);
            cards.pack_start(&card, false, false, 0);
        }
        cards.pack_start(&lbl("检查项：ld.so.preload 劫持 · SUID/SGID 程序 · /etc 全局可写 · UID 0 账号 · SSH 配置 · 监听端口 · Cron 任务 · 临时目录可执行文件 · 失败服务 · 核心文件权限 · Hosts 映射", "hr-sub"), true, true, 10);
        diag_tab.pack_start(&cards, false, false, 0);
        let (rsw, rtv) = text_view("点击「开始一键诊断」对本机执行 11 项真实安全检查。\n\n报告将在此实时显示：\n  [安全] 检查项通过\n  [提示] 需人工核对的信息\n  [风险] 发现可疑项或基线偏差", false, true);
        *self.diag_report.borrow_mut() = Some(rtv.buffer().unwrap());
        diag_tab.pack_start(&rsw, true, true, 0);
        nb.append_page(&diag_tab, Some(&gtk::Label::new(Some("一键诊断"))));

        // 系统摘要
        let sum_tab = vbox(0); sum_tab.set_margin_top(12); sum_tab.set_margin_start(10);
        let sum_sw = gtk::ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>);
        sum_sw.style_context().add_class("hr-scroll"); sum_sw.set_vexpand(true);
        sum_sw.add(&kv_grid(&system_summary()));
        sum_tab.pack_start(&sum_sw, true, true, 0);
        nb.append_page(&sum_tab, Some(&gtk::Label::new(Some("系统摘要"))));

        // 硬件
        let hw_tab = vbox(0); hw_tab.set_margin_top(12); hw_tab.set_margin_start(10);
        let hw_sw = gtk::ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>);
        hw_sw.style_context().add_class("hr-scroll"); hw_sw.set_vexpand(true);
        hw_sw.add(&kv_grid(&hardware_info()));
        hw_tab.pack_start(&hw_sw, true, true, 0);
        nb.append_page(&hw_tab, Some(&gtk::Label::new(Some("硬件信息"))));

        // 网络配置
        let net_tab = vbox(0); net_tab.set_margin_top(8);
        let (nsw, _ntv) = text_view(&net_config_text(), false, true);
        net_tab.pack_start(&nsw, true, true, 0);
        nb.append_page(&net_tab, Some(&gtk::Label::new(Some("网络配置"))));

        // 环境变量
        let env_tab = vbox(0); env_tab.set_margin_top(8);
        let mut env_lines: Vec<String> = std::env::vars().map(|(k, v)| {
            let masked = if k.to_lowercase().contains("token") || k.to_lowercase().contains("key") || k.to_lowercase().contains("secret") || k.to_lowercase().contains("password") { "<已脱敏>".into() } else { v };
            format!("{k}={}", masked.chars().take(400).collect::<String>())
        }).collect();
        env_lines.sort();
        let (esw, _etv) = text_view(&env_lines.join("\n"), false, true);
        env_tab.pack_start(&esw, true, true, 0);
        nb.append_page(&env_tab, Some(&gtk::Label::new(Some("环境变量"))));

        // 已安装应用
        let pkg_tab = vbox(6); pkg_tab.set_margin_top(8);
        let pbar = hbox(8);
        pbar.style_context().add_class("hr-toolbar");
        let psearch = gtk::Entry::new(); psearch.set_placeholder_text(Some("搜索已安装软件包…")); psearch.set_width_chars(28);
        pbar.pack_start(&psearch, false, false, 0);
        let pcopy = btn("一键复制列表", "hr-btn");
        pbar.pack_start(&pcopy, false, false, 0);
        pbar.pack_start(&spacer(), true, true, 0);
        let pcount = lbl("", "hr-sub");
        pbar.pack_end(&pcount, false, false, 0);
        pkg_tab.pack_start(&pbar, false, false, 0);
        let (psw, _ptv, pstore) = make_table(&[("软件包", 240), ("版本", 220), ("描述", 620)]);
        *self.pkg_store.borrow_mut() = Some(pstore.clone());
        *self.pkg_search.borrow_mut() = Some(psearch.clone());
        *self.pkg_all.borrow_mut() = scan_packages();
        *self.pkg_count.borrow_mut() = Some(pcount.clone());
        pkg_tab.pack_start(&psw, true, true, 0);
        nb.append_page(&pkg_tab, Some(&gtk::Label::new(Some("已安装应用"))));
        self.fill_packages();
        {
            let a = self.rc();
            psearch.connect_changed(move |_| { if *a.page.borrow() == "sysdiag" { a.fill_packages(); } });
        }
        {
            let a = self.rc();
            pcopy.connect_clicked(move |_| {
                let mut txt = String::from("软件包\t版本\t描述\n");
                for p in a.pkg_all.borrow().iter() { txt.push_str(&format!("{}\t{}\t{}\n", p.name, p.version, p.summary)); }
                let clip = gtk::Clipboard::get(&gtk::gdk::SELECTION_CLIPBOARD);
                clip.set_text(&txt);
                a.toast(&format!("已复制 {} 个软件包列表到剪贴板", a.pkg_all.borrow().len()));
            });
        }

        // Hosts
        let hosts_tab = vbox(6); hosts_tab.set_margin_top(8);
        let hbar = hbox(8);
        hbar.style_context().add_class("hr-toolbar");
        let reload_b = btn("重新加载", "hr-btn");
        let save_b = btn("保存修改", "hr-accent-btn");
        let copy_b = btn("一键复制 /etc/hosts", "hr-btn");
        hbar.pack_start(&reload_b, false, false, 0);
        hbar.pack_start(&save_b, false, false, 0);
        hbar.pack_start(&copy_b, false, false, 0);
        hbar.pack_start(&spacer(), true, true, 0);
        hbar.pack_start(&lbl("保存将写入 /etc/hosts（需要 root 权限；普通用户保存会如实提示失败）", "hr-sub"), false, false, 0);
        hosts_tab.pack_start(&hbar, false, false, 0);
        let (hsw, htv) = text_view(&read_hosts(), true, true);
        *self.hosts_buf.borrow_mut() = Some(htv.buffer().unwrap());
        hosts_tab.pack_start(&hsw, true, true, 0);
        nb.append_page(&hosts_tab, Some(&gtk::Label::new(Some("Hosts"))));

        // 诊断动作
        let start_diag = |a: Rc<App>| {
            if a.diag_running.get() { a.toast("诊断正在进行中，请稍候…"); return; }
            a.diag_running.set(true);
            a.diag_cancel.store(false, Ordering::Relaxed);
            *a.diag_start.borrow_mut() = Some(Instant::now());
            a.diag_results.borrow_mut().clear();
            if let Some(buf) = a.diag_report.borrow().as_ref() { buf.set_text("正在执行系统安全诊断，请稍候…\n"); }
            if let Some(l) = a.diag_status.borrow().as_ref() { l.set_text("正在诊断…"); }
            {
                let labels = a.diag_count_lbls.borrow();
                if let Some(l) = labels.get(0) { l.set_text("11"); }
                if let Some(l) = labels.get(1) { l.set_text("…"); }
            }
            let (tx, rx) = mpsc::channel();
            *a.diag_rx.borrow_mut() = Some(rx);
            let cancel = a.diag_cancel.clone();
            std::thread::spawn(move || {
                let t0 = Instant::now();
                let checks = run_diag(&cancel);
                let _ = tx.send(DiagMsg::Done(checks, t0.elapsed().as_millis()));
            });
            a.toast("已开始一键诊断（11 项真实系统检查）");
        };
        {
            let a = self.rc();
            start_b.connect_clicked(move |_| start_diag(a.clone()));
        }
        {
            let a = self.rc();
            redo_b.connect_clicked(move |_| start_diag(a.clone()));
        }
        {
            let a = self.rc();
            stop_b.connect_clicked(move |_| {
                if a.diag_running.get() {
                    a.diag_cancel.store(true, Ordering::Relaxed);
                    if let Some(l) = a.diag_status.borrow().as_ref() { l.set_text("正在停止…"); }
                    a.toast("已请求停止诊断");
                } else { a.toast("当前没有正在运行的诊断"); }
            });
        }
        {
            let a = self.rc();
            export_b.connect_clicked(move |_| { a.export_diag_report(); });
        }
        {
            let a = self.rc();
            cfg_b.connect_clicked(move |_| {
                let dlg = gtk::MessageDialog::new(Some(&a.window), gtk::DialogFlags::MODAL, gtk::MessageType::Info, gtk::ButtonsType::Ok, "一键诊断内置 11 项检查，全部基于本机真实系统文件与接口：\n\n1. 动态链接预加载 /etc/ld.so.preload 劫持\n2. SUID/SGID 提权位程序枚举\n3. /etc 顶层全局可写文件\n4. UID 0 特权账号\n5. SSH 服务配置（PermitRootLogin / PasswordAuthentication）\n6. TCP 网络监听端口\n7. Cron 计划任务\n8. 临时目录可执行文件 / 脚本\n9. systemd 失败服务\n10. 核心系统文件权限\n11. Hosts 异常映射\n\n本页为只读检查，不会修改系统配置。");
                dlg.set_title("诊断项配置说明");
                dlg.connect_response(|d, _| d.close());
                dlg.show_all();
            });
        }
        {
            let a = self.rc();
            reload_b.connect_clicked(move |_| {
                if let Some(buf) = a.hosts_buf.borrow().as_ref() { buf.set_text(&read_hosts()); a.toast("已重新加载 /etc/hosts"); }
            });
        }
        {
            let a = self.rc();
            save_b.connect_clicked(move |_| {
                if let Some(buf) = a.hosts_buf.borrow().as_ref() {
                    let txt = buf.text(&buf.start_iter(), &buf.end_iter(), false).unwrap_or_default().to_string();
                    match write_hosts(&txt) { Ok(_) => a.toast("已保存 /etc/hosts"), Err(e) => a.toast(&format!("保存 /etc/hosts 失败：{e}（需要 root 权限）")) }
                }
            });
        }
        {
            let a = self.rc();
            copy_b.connect_clicked(move |_| {
                if let Some(buf) = a.hosts_buf.borrow().as_ref() {
                    let txt = buf.text(&buf.start_iter(), &buf.end_iter(), false).unwrap_or_default().to_string();
                    gtk::Clipboard::get(&gtk::gdk::SELECTION_CLIPBOARD).set_text(&txt);
                    a.toast("已复制 /etc/hosts 内容到剪贴板");
                }
            });
        }
    }

    fn fill_packages(&self) {
        let Some(store) = self.pkg_store.borrow().clone() else { return; };
        let q = self.pkg_search.borrow().as_ref().map(|e| e.text().to_string().to_lowercase()).unwrap_or_default();
        store.clear();
        let mut shown = 0;
        for p in self.pkg_all.borrow().iter() {
            if !q.is_empty() {
                let hay = format!("{} {} {}", p.name, p.version, p.summary).to_lowercase();
                if !hay.contains(&q) { continue; }
            }
            add_row(&store, &[p.name.clone(), p.version.clone(), p.summary.clone()]);
            shown += 1;
        }
        if let Some(l) = self.pkg_count.borrow().as_ref() {
            l.set_text(&format!("显示 {shown} / 共 {} 个软件包", self.pkg_all.borrow().len()));
        }
    }

    fn finish_diag(&self, checks: Vec<DiagCheck>, ms: u128) {
        self.diag_running.set(false);
        *self.diag_rx.borrow_mut() = None;
        let risks = checks.iter().filter(|c| c.level == "risk").count();
        let infos = checks.iter().filter(|c| c.level == "info").count();
        let passes = checks.iter().filter(|c| c.level == "pass").count();
        let mut report = String::new();
        report.push_str(&format!("火绒安全分析工具 · Linux 原生版  系统诊断报告\n生成时间：{}\n主机：{}\n{}\n\n", chrono::Local::now().format("%Y-%m-%d %H:%M:%S"), fs::read_to_string("/proc/sys/kernel/hostname").unwrap_or_default().trim(), "═".repeat(72)));
        for (i, c) in checks.iter().enumerate() {
            let tag = match c.level.as_str() { "risk" => "风险", "info" => "提示", _ => "安全" };
            report.push_str(&format!("{:>2}. [{tag}] {}\n      {}\n", i + 1, c.name, c.detail));
        }
        report.push_str(&format!("\n{}\n检查结论：共 {} 项 · 安全 {} 项 · 提示 {} 项 · 风险 {} 项\n", "─".repeat(72), checks.len(), passes, infos, risks));
        if risks == 0 { report.push_str("未发现明确风险项，请结合「提示」项进一步人工核对。\n"); } else { report.push_str("发现风险项，请优先处理红色标记项并复核其来源。\n"); }
        if let Some(buf) = self.diag_report.borrow().as_ref() { buf.set_text(&report); }
        if let Some(l) = self.diag_status.borrow().as_ref() {
            let stopped = self.diag_cancel.load(Ordering::Relaxed);
            l.set_text(if stopped { "已停止（仅完成部分检查）" } else { "诊断完成" });
        }
        {
            let labels = self.diag_count_lbls.borrow();
            if let Some(l) = labels.get(0) { l.set_text(&checks.len().to_string()); }
            if let Some(l) = labels.get(1) { l.set_text(&risks.to_string()); }
            if let Some(l) = labels.get(2) { l.set_text(&format!("{:.1}s", ms as f64 / 1000.0)); }
        }
        *self.diag_results.borrow_mut() = checks;
        self.toast(&format!("系统诊断完成：{} 项检查，发现 {} 个风险项、{} 个提示项", passes + infos + risks, risks, infos));
    }

    fn export_diag_report(&self) {
        let Some(buf) = self.diag_report.borrow().clone() else { return; };
        let report = buf.text(&buf.start_iter(), &buf.end_iter(), false).unwrap_or_default().to_string();
        if self.diag_results.borrow().is_empty() { self.toast("尚无可导出的诊断报告，请先执行一键诊断"); return; }
        let dlg = {
            let d = gtk::FileChooserDialog::new(Some("导出诊断报告"), Some(&self.window), gtk::FileChooserAction::Save);
            d.add_button("取消", gtk::ResponseType::Cancel); d.add_button("保存", gtk::ResponseType::Accept); d
        };
        dlg.set_do_overwrite_confirmation(true);
        dlg.set_current_name(&format!("hrsword-diag-{}.txt", chrono::Local::now().format("%Y%m%d-%H%M%S")));
        let app = self.rc();
        dlg.connect_response(move |d, resp| {
            if resp == gtk::ResponseType::Accept {
                if let Some(chooser) = d.downcast_ref::<gtk::FileChooserDialog>() {
                    if let Some(path) = chooser.filename() {
                        match fs::write(&path, &report) { Ok(_) => app.toast(&format!("诊断报告已导出：{}", path.display())), Err(e) => app.toast(&format!("导出失败：{e}")) }
                    }
                }
            }
            d.close();
        });
        dlg.show_all();
    }
}

pub fn run_gui() {
    gtk::init().expect("GTK 初始化失败");
    let app = App::new();
    app.window.show_all();
    gtk::main();
}

fn _unused(_: Option<PathBuf>) {}