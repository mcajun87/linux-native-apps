//! 流量监控（TrafficMonitor 原生重写）—— 纯 Rust + GTK3。
//! 数据全部来自 Linux 内核 /proc 与 /sys；不加载网页、不使用 Electron/WebView。
use gtk::gdk::prelude::*;
use gtk::prelude::*;
use gtk::{Align, Box as GBox, Button, ComboBoxText, HeaderBar, Label, Orientation, PositionType, Window, WrapMode};
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

const APP: &str = "traffic-monitor-native";
const VERSION: &str = "1.0.0";

#[derive(Serialize, Deserialize, Clone)]
struct Cfg { iface: String, interval_ms: u32, opacity: f64, show_cpu: bool, show_mem: bool, show_disk: bool }
impl Default for Cfg {
    fn default() -> Self { Self { iface: "auto".into(), interval_ms: 1000, opacity: 0.92, show_cpu: true, show_mem: true, show_disk: false } }
}
fn cfg_path() -> PathBuf {
    let base = std::env::var("XDG_CONFIG_HOME").ok().filter(|s| !s.is_empty()).map(PathBuf::from).unwrap_or_else(|| PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| "/tmp".into())).join(".config"));
    base.join(APP).join("state.json")
}
fn load_cfg() -> Cfg { fs::read_to_string(cfg_path()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default() }
fn save_cfg(c: &Cfg) { let p = cfg_path(); if let Some(d) = p.parent() { let _ = fs::create_dir_all(d); } if let Ok(j) = serde_json::to_string_pretty(c) { let _ = fs::write(p, j); } }

#[derive(Clone, Default)]
struct Net { rx: u64, tx: u64 }
fn read_net() -> BTreeMap<String, Net> {
    let mut m = BTreeMap::new();
    if let Ok(s) = fs::read_to_string("/proc/net/dev") {
        for line in s.lines().skip(2) {
            let Some((name, rest)) = line.split_once(':') else { continue };
            let cols: Vec<&str> = rest.split_whitespace().collect();
            if cols.len() >= 9 {
                let rx = cols[0].parse::<u64>().unwrap_or(0);
                let tx = cols[8].parse::<u64>().unwrap_or(0);
                m.insert(name.trim().to_string(), Net { rx, tx });
            }
        }
    }
    m
}
#[derive(Clone, Default)]
struct Cpu { total: u64, idle: u64 }
fn read_cpu() -> Cpu {
    let mut c = Cpu::default();
    if let Ok(s) = fs::read_to_string("/proc/stat") {
        if let Some(line) = s.lines().next() {
            let v: Vec<u64> = line.split_whitespace().skip(1).filter_map(|x| x.parse().ok()).collect();
            if v.len() >= 4 { c.idle = v[3] + v.get(4).copied().unwrap_or(0); c.total = v.iter().sum(); }
        }
    }
    c
}
fn read_mem() -> (u64, u64) {
    let mut total = 0u64; let mut avail = 0u64;
    if let Ok(s) = fs::read_to_string("/proc/meminfo") {
        for l in s.lines() {
            let p: Vec<&str> = l.split_whitespace().collect();
            if p.len() >= 2 {
                if p[0] == "MemTotal:" { total = p[1].parse().unwrap_or(0); }
                if p[0] == "MemAvailable:" { avail = p[1].parse().unwrap_or(0); }
            }
        }
    }
    (total, avail)
}
fn read_disk() -> (u64, u64) {
    let mut st: libc::statvfs = unsafe { std::mem::zeroed() };
    let rc = unsafe { libc::statvfs(b"/\0".as_ptr() as *const libc::c_char, &mut st) };
    if rc == 0 {
        let total = st.f_blocks as u64 * st.f_frsize as u64;
        let avail = st.f_bavail as u64 * st.f_frsize as u64;
        (total, avail)
    } else { (0, 0) }
}
fn read_temp() -> Option<f64> {
    if let Ok(rd) = fs::read_dir("/sys/class/thermal") {
        for e in rd.flatten() {
            if e.file_name().to_string_lossy().starts_with("thermal_zone") {
                if let Ok(s) = fs::read_to_string(e.path().join("temp")) {
                    if let Ok(v) = s.trim().parse::<f64>() {
                        let c = if v > 1000.0 { v / 1000.0 } else { v };
                        if c > 0.0 && c < 150.0 { return Some(c); }
                    }
                }
            }
        }
    }
    if let Ok(rd) = fs::read_dir("/sys/class/hwmon") {
        for e in rd.flatten() {
            if let Ok(s) = fs::read_to_string(e.path().join("temp1_input")) {
                if let Ok(v) = s.trim().parse::<f64>() {
                    let c = if v > 1000.0 { v / 1000.0 } else { v };
                    if c > 0.0 && c < 150.0 { return Some(c); }
                }
            }
        }
    }
    None
}
fn read_gpu() -> String {
    let mut found = Vec::new();
    if let Ok(rd) = fs::read_dir("/sys/class/drm") {
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if name.starts_with("card") && !name.contains('-') {
                let uevent = e.path().join("device/uevent");
                if let Ok(s) = fs::read_to_string(uevent) {
                    for l in s.lines() { if let Some(id) = l.strip_prefix("PCI_ID=") { found.push(id.to_string()); } }
                }
            }
        }
    }
    found.sort(); found.dedup();
    if found.is_empty() { "未检测到 DRM 显卡设备".into() } else { format!("DRM 设备 PCI_ID：{}", found.join(" / ")) }
}
fn fmt_rate(bps: f64) -> String {
    if bps >= 1048576.0 { format!("{:.2} MB/s", bps / 1048576.0) }
    else if bps >= 1024.0 { format!("{:.1} KB/s", bps / 1024.0) }
    else { format!("{:.0} B/s", bps) }
}
fn fmt_bytes(kb: u64) -> String {
    if kb >= 1048576 { format!("{:.2} GB", kb as f64 / 1048576.0) } else { format!("{:.0} MB", kb as f64 / 1024.0) }
}
fn pick_iface(m: &BTreeMap<String, Net>, pref: &str) -> String {
    if pref != "auto" && m.contains_key(pref) { return pref.to_string(); }
    if let Some((k, v)) = m.iter().find(|(k, v)| k.as_str() != "lo" && (v.rx > 0 || v.tx > 0)) { return k.clone(); }
    m.keys().find(|k| k.as_str() != "lo").cloned().unwrap_or_else(|| "lo".into())
}
fn colors() -> (&'static str, &'static str) { ("#1668ff", "#ffffff") }

struct M {
    cfg: RefCell<Cfg>, last_net: RefCell<BTreeMap<String, Net>>, last_cpu: RefCell<Cpu>, last_tick: RefCell<std::time::Instant>,
    speed: RefCell<(f64, f64, f64, f64)>, // down, up, cpu, mem
    float: Window, fl_down: Label, fl_up: Label, fl_meta: Label,
    detail: Window, d_iface_val: Label, d_net: Label, d_cpu: Label, d_mem: Label, d_disk: Label, d_gpu: Label, d_temp: Label,
    on_top: RefCell<bool>,
}
impl M {
    fn sample(&self) {
        let now = std::time::Instant::now();
        let dt = now.duration_since(*self.last_tick.borrow()).as_secs_f64().max(0.05);
        *self.last_tick.borrow_mut() = now;
        let nets = read_net();
        let cpu = read_cpu();
        let iface_list: Vec<String> = nets.keys().cloned().collect();
        let mut cfg = self.cfg.borrow().clone();
        if cfg.iface == "auto" || !nets.contains_key(&cfg.iface) { cfg.iface = pick_iface(&nets, &cfg.iface); }
        let (mut down, mut up) = (0.0, 0.0);
        {
            let last = self.last_net.borrow();
            if let (Some(a), Some(b)) = (last.get(&cfg.iface), nets.get(&cfg.iface)) {
                down = b.rx.saturating_sub(a.rx) as f64 / dt;
                up = b.tx.saturating_sub(a.tx) as f64 / dt;
            }
        }
        *self.last_net.borrow_mut() = nets;
        let lc = self.last_cpu.borrow().clone();
        let cpu_pct = if cpu.total > lc.total { ((cpu.total - lc.total).saturating_sub(cpu.idle - lc.idle)) as f64 * 100.0 / (cpu.total - lc.total) as f64 } else { 0.0 };
        *self.last_cpu.borrow_mut() = cpu;
        let (mt, ma) = read_mem();
        let mem_pct = if mt > 0 { (mt - ma) as f64 * 100.0 / mt as f64 } else { 0.0 };
        *self.speed.borrow_mut() = (down, up, cpu_pct, mem_pct);
        let (_, _) = colors();
        self.fl_down.set_text(&format!("↓ {}", fmt_rate(down)));
        self.fl_up.set_text(&format!("↑ {}", fmt_rate(up)));
        let mut meta = String::new();
        if self.cfg.borrow().show_cpu { meta.push_str(&format!("CPU {:.0}%  ", cpu_pct)); }
        if self.cfg.borrow().show_mem { meta.push_str(&format!("内存 {:.0}%  ", mem_pct)); }
        if self.cfg.borrow().show_disk { let (t, a) = read_disk(); if t > 0 { meta.push_str(&format!("磁盘 {:.0}%", (t - a) as f64 * 100.0 / t as f64)); } }
        self.fl_meta.set_text(meta.trim());
        self.d_iface_val.set_text(&format!("{}（共 {} 个网卡：{}）", cfg.iface, iface_list.len(), iface_list.join(", ")));
        self.d_net.set_text(&format!("下载 {} ／ 上传 {}", fmt_rate(down), fmt_rate(up)));
        self.d_cpu.set_text(&format!("{:.1}%", cpu_pct));
        self.d_mem.set_text(&format!("{:.1}%（已用 {} / 共 {}）", mem_pct, fmt_bytes(mt.saturating_sub(ma)), fmt_bytes(mt)));
        let (dtot, davail) = read_disk();
        self.d_disk.set_text(&format!("{:.1}%（可用 {} / 共 {}）", if dtot > 0 { (dtot - davail) as f64 * 100.0 / dtot as f64 } else { 0.0 }, fmt_bytes(davail / 1024), fmt_bytes(dtot / 1024)));
        self.d_gpu.set_text(&read_gpu());
        self.d_temp.set_text(&read_temp().map(|t| format!("{:.1} °C", t)).unwrap_or_else(|| "未检测到温度传感器".into()));
    }
}

fn apply_css() {
    let css = b"
    .float-root { background: rgba(18, 22, 34, 0.92); border-radius: 14px; border: 1px solid rgba(255,255,255,0.12); }
    .fl-title { color: #9fb4d8; font-size: 10px; font-weight: 700; }
    .fl-down { color: #4cd7a5; font-size: 17px; font-weight: 800; }
    .fl-up { color: #ffb454; font-size: 17px; font-weight: 800; }
    .fl-meta { color: #cfd8ea; font-size: 11px; }
    .card { background: #ffffff; border: 1px solid #e4e7ef; border-radius: 12px; padding: 14px; }
    .title { font-size: 17px; font-weight: 700; color: #16213a; }
    .sub { color: #5c667a; font-size: 12px; }
    .key { color: #6a7388; font-size: 12px; }
    .val { color: #16213a; font-weight: 700; font-size: 13px; }
    button.normal { background: #eef1f8; color: #1c2436; border: none; border-radius: 8px; padding: 6px 12px; }
    button.primary { background: #1668ff; color: #fff; border: none; border-radius: 8px; padding: 6px 14px; font-weight: 700; }
    combobox button { border-radius: 8px; }
    ";
    if let Some(screen) = gtk::gdk::Screen::default() {
        let p = gtk::CssProvider::new();
        let _ = p.load_from_data(css);
        gtk::StyleContext::add_provider_for_screen(&screen, &p, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
    }
}
fn label(text: &str, cls: &str) -> Label { let l = Label::new(Some(text)); l.set_halign(Align::Start); l.set_xalign(0.0); l.style_context().add_class(cls); l }
fn row(grid: &gtk::Grid, r: i32, key: &str) -> Label {
    let k = label(key, "key"); let v = label("—", "val"); v.set_line_wrap(true); v.set_max_width_chars(60);
    grid.attach(&k, 0, r, 1, 1); grid.attach(&v, 1, r, 1, 1); v
}

fn build_ui() -> (Rc<M>, Window) {
    apply_css();
    let cfg = load_cfg();

    // 悬浮窗（无边框、置顶、可拖动）
    let float = Window::new(gtk::WindowType::Toplevel);
    float.set_title("流量监控");
    float.set_decorated(false);
    float.set_keep_above(true);
    float.set_skip_taskbar_hint(true);
    float.set_type_hint(gtk::gdk::WindowTypeHint::Utility);
    float.set_default_size(286, 88);
    float.set_opacity(cfg.opacity);
    let fb = GBox::new(Orientation::Vertical, 4);
    fb.style_context().add_class("float-root");
    fb.set_margin_start(14); fb.set_margin_end(14); fb.set_margin_top(10); fb.set_margin_bottom(10);
    float.add(&fb);
    let top = GBox::new(Orientation::Horizontal, 6);
    let title = label("● 流量监控", "fl-title"); top.pack_start(&title, false, false, 0);
    let sp = GBox::new(Orientation::Horizontal, 0); top.pack_start(&sp, true, true, 0);
    let hint_lbl = label("双击详情", "fl-title"); top.pack_end(&hint_lbl, false, false, 0);
    fb.pack_start(&top, false, false, 0);
    let netbox = GBox::new(Orientation::Horizontal, 14);
    let fl_down = label("↓ 0 B/s", "fl-down"); let fl_up = label("↑ 0 B/s", "fl-up");
    netbox.pack_start(&fl_down, false, false, 0); netbox.pack_start(&fl_up, false, false, 0);
    fb.pack_start(&netbox, false, false, 0);
    let fl_meta = label("CPU 0%  内存 0%", "fl-meta"); fb.pack_start(&fl_meta, false, false, 0);

    // 详情窗口
    let detail = Window::new(gtk::WindowType::Toplevel);
    detail.set_title("流量监控 · 详细数据");
    detail.set_default_size(680, 560);
    let hb = HeaderBar::new(); hb.set_show_close_button(true);
    hb.set_title(Some("流量监控 · 详细数据")); hb.set_subtitle(Some("TrafficMonitor 原生重写 · 纯 Rust + GTK3 · /proc 与 /sys 实时数据"));
    detail.set_titlebar(Some(&hb));
    let root = GBox::new(Orientation::Vertical, 10);
    root.set_margin_start(14); root.set_margin_end(14); root.set_margin_top(12); root.set_margin_bottom(14);
    detail.add(&root);

    let card = GBox::new(Orientation::Vertical, 6); card.style_context().add_class("card");
    root.pack_start(&card, false, false, 0);
    card.pack_start(&label("实时监控", "title"), false, false, 0);
    card.pack_start(&label("数据来源：/proc/net/dev、/proc/stat、/proc/meminfo、statvfs、/sys/class/thermal、/sys/class/drm；不联网、不加载网页。", "sub"), false, false, 0);
    let grid = gtk::Grid::new(); grid.set_column_spacing(14); grid.set_row_spacing(6); grid.set_margin_top(6);
    card.pack_start(&grid, false, false, 0);
    let d_iface_val = row(&grid, 0, "当前网卡");
    let d_net = row(&grid, 1, "实时网速");
    let d_cpu = row(&grid, 2, "CPU 使用率");
    let d_mem = row(&grid, 3, "内存");
    let d_disk = row(&grid, 4, "根分区磁盘");
    let d_gpu = row(&grid, 5, "显卡（DRM）");
    let d_temp = row(&grid, 6, "温度传感器");

    let ctrl = GBox::new(Orientation::Vertical, 6); ctrl.style_context().add_class("card");
    root.pack_start(&ctrl, false, false, 0);
    ctrl.pack_start(&label("网卡 / 刷新 / 悬浮窗透明度", "title"), false, false, 0);
    let r1 = GBox::new(Orientation::Horizontal, 8); ctrl.pack_start(&r1, false, false, 4);
    r1.pack_start(&label("网络连接：", "key"), false, false, 0);
    let combo = ComboBoxText::new();
    combo.append(Some("auto"), "自动（有流量的非 lo 网卡）");
    for k in read_net().keys() { if k != "auto" { combo.append(Some(k), k); } }
    combo.set_active_id(Some(if cfg.iface.is_empty() { "auto" } else { &cfg.iface }));
    r1.pack_start(&combo, false, false, 0);
    r1.pack_start(&label("刷新间隔：", "key"), false, false, 0);
    let ic = ComboBoxText::new();
    for (id, t) in [("1000", "1 秒"), ("2000", "2 秒"), ("5000", "5 秒")] { ic.append(Some(id), t); }
    ic.set_active_id(Some(match cfg.interval_ms { 2000 => "2000", 5000 => "5000", _ => "1000" }));
    r1.pack_start(&ic, false, false, 0);
    let r2 = GBox::new(Orientation::Horizontal, 8); ctrl.pack_start(&r2, false, false, 0);
    r2.pack_start(&label("悬浮窗透明度：", "key"), false, false, 0);
    let scale = gtk::Scale::with_range(Orientation::Horizontal, 35.0, 100.0, 5.0);
    scale.set_value(cfg.opacity * 100.0); scale.set_size_request(180, -1); scale.set_digits(0);
    r2.pack_start(&scale, false, false, 0);
    let cb_cpu = gtk::CheckButton::with_label("悬浮窗显示 CPU"); cb_cpu.set_active(cfg.show_cpu);
    let cb_mem = gtk::CheckButton::with_label("显示内存"); cb_mem.set_active(cfg.show_mem);
    let cb_disk = gtk::CheckButton::with_label("显示磁盘"); cb_disk.set_active(cfg.show_disk);
    r2.pack_start(&cb_cpu, false, false, 0); r2.pack_start(&cb_mem, false, false, 0); r2.pack_start(&cb_disk, false, false, 0);
    let btnrow = GBox::new(Orientation::Horizontal, 8); ctrl.pack_start(&btnrow, false, false, 4);
    let btn_apply = Button::with_label("应用设置"); btn_apply.style_context().add_class("primary");
    let btn_float = Button::with_label("显示/隐藏悬浮窗"); btn_float.style_context().add_class("normal");
    btnrow.pack_start(&btn_apply, false, false, 0); btnrow.pack_start(&btn_float, false, false, 0);

    let (sd, su, _sc, _sm) = (Label::new(Some("0")), Label::new(Some("0")), Label::new(Some("0")), Label::new(Some("0")));
    let _ = (&sd, &su);
    let m = Rc::new(M {
        cfg: RefCell::new(cfg.clone()),
        last_net: RefCell::new(read_net()),
        last_cpu: RefCell::new(read_cpu()),
        last_tick: RefCell::new(std::time::Instant::now()),
        speed: RefCell::new((0.0, 0.0, 0.0, 0.0)),
        float: float.clone(), fl_down: fl_down.clone(), fl_up: fl_up.clone(), fl_meta: fl_meta.clone(),
        detail: detail.clone(), d_iface_val, d_net, d_cpu, d_mem, d_disk, d_gpu, d_temp,
        on_top: RefCell::new(true),
    });

    // 拖动悬浮窗
    {
        let f = float.clone();
        let drag_start = Rc::new(RefCell::new((0i32, 0i32, 0i32, 0i32)));
        float.add_events(gtk::gdk::EventMask::BUTTON_PRESS_MASK | gtk::gdk::EventMask::BUTTON1_MOTION_MASK | gtk::gdk::EventMask::BUTTON_RELEASE_MASK);
        let ds = drag_start.clone();
        float.connect_button_press_event(move |w, ev| {
            if ev.button() == 1 {
                if let Some(win) = w.window() {
                    let (x, y) = win.position();
                    *ds.borrow_mut() = (x, y, ev.position().0 as i32, ev.position().1 as i32);
                }
            }
            gtk::glib::Propagation::Proceed
        });
        let ds2 = drag_start.clone();
        float.connect_motion_notify_event(move |w, ev| {
            let st = *ds2.borrow();
            if ev.state().contains(gtk::gdk::ModifierType::BUTTON1_MASK) {
                let nx = st.0 + ev.position().0 as i32 - st.2;
                let ny = st.1 + ev.position().1 as i32 - st.3;
                w.move_(nx, ny);
            }
            gtk::glib::Propagation::Proceed
        });
    }
    // 悬浮窗双击打开详情
    {
        let d = detail.clone();
        float.connect_event(move |_, ev| {
            if ev.event_type() == gtk::gdk::EventType::DoubleButtonPress { d.show_all(); d.present(); }
            gtk::glib::Propagation::Proceed
        });
    }
    // 悬浮窗右键菜单
    {
        let m2 = m.clone();
        let d = detail.clone();
        let f = float.clone();
        float.add_events(gtk::gdk::EventMask::BUTTON_PRESS_MASK);
        float.connect_button_press_event(move |_, ev| {
            if ev.button() == 3 {
                let menu = gtk::Menu::new();
                let it1 = gtk::MenuItem::with_label("打开详细监控");
                let d2 = d.clone(); it1.connect_activate(move |_| { d2.show_all(); d2.present(); });
                let it2 = gtk::MenuItem::with_label("置顶 / 取消置顶");
                let f2 = f.clone(); let m3 = m2.clone();
                it2.connect_activate(move |_| { let mut t = m3.on_top.borrow_mut(); *t = !*t; f2.set_keep_above(*t); });
                let it3 = gtk::MenuItem::with_label("隐藏悬浮窗");
                let f3 = f.clone(); it3.connect_activate(move |_| f3.hide());
                let it4 = gtk::MenuItem::with_label("退出");
                it4.connect_activate(|_| gtk::main_quit());
                for it in [&it1, &it2, &it3, &it4] { menu.append(it); }
                menu.show_all();
                menu.popup_at_pointer(Some(ev));
                return gtk::glib::Propagation::Stop;
            }
            gtk::glib::Propagation::Proceed
        });
    }
    {
        let m2 = m.clone(); let f = float.clone();
        btn_float.connect_clicked(move |_| { if f.is_visible() { f.hide(); } else { f.show_all(); f.present(); } m2.sample(); });
    }
    {
        let m2 = m.clone(); let f = float.clone(); let ic2 = ic.clone(); let sc2 = scale.clone();
        let c2 = cb_cpu.clone(); let c3 = cb_mem.clone(); let c4 = cb_disk.clone(); let cmb = combo.clone();
        btn_apply.connect_clicked(move |_| {
            let mut c = m2.cfg.borrow_mut();
            c.iface = cmb.active_id().map(|s| s.to_string()).unwrap_or_else(|| "auto".into());
            c.interval_ms = ic2.active_id().and_then(|s| s.parse().ok()).unwrap_or(1000);
            c.opacity = sc2.value() / 100.0;
            c.show_cpu = c2.is_active(); c.show_mem = c3.is_active(); c.show_disk = c4.is_active();
            save_cfg(&c); f.set_opacity(c.opacity);
            drop(c); m2.sample();
        });
    }
    let _ = (PositionType::Top, WrapMode::WordChar);
    (m, detail)
}

fn run_once() {
    let nets = read_net();
    let iface = pick_iface(&nets, "auto");
    let lc = read_cpu();
    std::thread::sleep(Duration::from_millis(500));
    let c = read_cpu(); let n2 = read_net();
    let cpu_pct = if c.total > lc.total { ((c.total - lc.total).saturating_sub(c.idle - lc.idle)) as f64 * 100.0 / (c.total - lc.total) as f64 } else { 0.0 };
    let (mt, ma) = read_mem(); let mem_pct = if mt > 0 { (mt - ma) as f64 * 100.0 / mt as f64 } else { 0.0 };
    let (b, a) = (nets.get(&iface).cloned().unwrap_or_default(), n2.get(&iface).cloned().unwrap_or_default());
    let (dt, da) = read_disk();
    println!("traffic-monitor-native {}\niface={} down={} up={} cpu={:.1}% mem={:.1}% disk_used={:.1}% gpu={} temp={}",
        VERSION, iface, fmt_rate(b.rx.saturating_sub(a.rx) as f64 * 2.0), fmt_rate(b.tx.saturating_sub(a.tx) as f64 * 2.0), cpu_pct, mem_pct,
        if dt > 0 { (dt - da) as f64 * 100.0 / dt as f64 } else { 0.0 }, read_gpu(), read_temp().map(|t| format!("{:.1}C", t)).unwrap_or_else(|| "-".into()));
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--version") { println!("traffic-monitor-native {}", VERSION); return; }
    if args.iter().any(|a| a == "--once") { run_once(); return; }
    if gtk::init().is_err() { eprintln!("无法初始化 GTK3（请检查 DISPLAY / WAYLAND_DISPLAY）"); std::process::exit(1); }
    let (m, detail) = build_ui();
    let (_, _) = colors();
    m.sample();
    // 先定位悬浮窗在右上角
    m.float.show_all();
    if let Some(gdkwin) = m.float.window() { let sw = gdkwin.display().primary_monitor().map(|mo| mo.geometry().width()).unwrap_or(1366); gdkwin.move_(sw - 302, 24); }
    detail.show_all();
    let d2 = detail.clone();
    detail.connect_delete_event(move |w, _| { w.hide(); gtk::glib::Propagation::Stop });
    let _ = d2;
    let m2 = m.clone();
    let interval = m.cfg.borrow().interval_ms.max(200);
    gtk::glib::timeout_add_local(Duration::from_millis(interval as u64), move || {
        m2.sample();
        gtk::glib::ControlFlow::Continue
    });
    let m3 = m.clone();
    m.float.connect_destroy(move |_| { let _ = &m3; gtk::main_quit(); });
    gtk::main();
    let _keep = m;
}
