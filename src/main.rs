//! 流量监控 native v2.0.0 —— 按照 zhongyang219/TrafficMonitor 源码重写（纯 Rust + GTK3）。
//! 还原原版：皮肤引擎（skin.ini / 背景图 / 绝对布局）、悬浮主窗口 + 任务栏窗口、右键菜单、
//! 连接详情、历史流量统计、选项设置（主窗口/任务栏窗口/常规设置），以及显示项、网速单位与透明/穿透等。
use gtk::gdk;
use gtk::prelude::*;
use gtk::{Align, Box as GBox, Button, CheckButton, ColorButton, ComboBoxText, Dialog, DrawingArea, Entry,
           FileChooserAction, FileChooserDialog, Fixed, Grid, Label, Menu, MenuItem, Notebook, Orientation,
           PolicyType, RadioButton, ResponseType, Scale, ScrolledWindow, SpinButton, Window, WrapMode};
use serde::{Deserialize, Serialize};
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

const APP: &str = "traffic-monitor-native";
const VERSION: &str = "2.0.0";

fn data_root() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".into());
    let base = std::env::var("XDG_DATA_HOME").ok().filter(|s| !s.is_empty()).map(PathBuf::from).unwrap_or_else(|| PathBuf::from(&home).join(".local/share"));
    base.join(APP)
}
fn cfg_root() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".into());
    let base = std::env::var("XDG_CONFIG_HOME").ok().filter(|s| !s.is_empty()).map(PathBuf::from).unwrap_or_else(|| PathBuf::from(&home).join(".config"));
    base.join(APP)
}
fn cfg_path() -> PathBuf { cfg_root().join("config.json") }
fn history_path() -> PathBuf { data_root().join("history.json") }
fn asset_roots() -> Vec<PathBuf> {
    let mut v = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(d) = exe.parent() {
            v.push(d.join("assets"));
            v.push(d.join("../share/traffic-monitor-native"));
        }
    }
    v.push(PathBuf::from("assets"));
    v.push(PathBuf::from("/usr/share/traffic-monitor-native"));
    v
}
fn find_asset(rel: &str) -> Option<PathBuf> {
    for r in asset_roots() { let p = r.join(rel); if p.exists() { return Some(p); } }
    None
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
struct Cfg {
    iface: String,
    interval_ms: u32,
    opacity: f64,
    always_on_top: bool,
    mouse_penetrate: bool,
    lock_pos: bool,
    show_notify: bool,
    show_more: bool,
    show_taskbar: bool,
    show_main: bool,
    show_cpu: bool,
    show_mem: bool,
    show_disk: bool,
    show_temp: bool,
    show_gpu: bool,
    swap_up_down: bool,
    compact_rate: bool,
    right_align: bool,
    rate_width: u32,
    space_unit: bool,
    horizontal: bool,
    tooltip: bool,
    unit_bit: bool,
    unit_select: String,
    no_unit: bool,
    font_family: String,
    text_height: i32,
    text_color: Option<String>,
    transparent_bg: bool,
    specify_each_item_color: bool,
    taskbar_opacity: f64,
    taskbar_cpu: bool,
    taskbar_mem: bool,
    skin: String,
    main_x: Option<i32>, main_y: Option<i32>,
    taskbar_x: Option<i32>, taskbar_y: Option<i32>,
}
impl Default for Cfg {
    fn default() -> Self { Self {
        iface: "auto".into(), interval_ms: 1000, opacity: 0.95, always_on_top: true, mouse_penetrate: false,
        lock_pos: false, show_notify: true, show_more: true, show_taskbar: false, show_main: true,
        show_cpu: true, show_mem: true, show_disk: false, show_temp: false, show_gpu: false,
        swap_up_down: false, compact_rate: false, right_align: false, rate_width: 4, space_unit: true,
        horizontal: false, tooltip: true, unit_bit: false, unit_select: "auto".into(), no_unit: false,
        font_family: "Noto Sans CJK SC".into(), text_height: 20, text_color: None, transparent_bg: true,
        specify_each_item_color: false, taskbar_opacity: 1.0, taskbar_cpu: false, taskbar_mem: false,
        skin: "0默认皮肤".into(), main_x: None, main_y: None, taskbar_x: None, taskbar_y: None,
    } }
}
fn private_dir(d: &Path) { let _ = fs::create_dir_all(d); #[cfg(unix)] { use std::os::unix::fs::PermissionsExt; let _ = fs::set_permissions(d, fs::Permissions::from_mode(0o700)); } }
fn write_private(p: &Path, data: &str) -> std::io::Result<()> { if let Some(d) = p.parent() { private_dir(d); } fs::write(p, data)?; #[cfg(unix)] { use std::os::unix::fs::PermissionsExt; fs::set_permissions(p, fs::Permissions::from_mode(0o600))?; } Ok(()) }
fn harden(p: &Path) { #[cfg(unix)] { use std::os::unix::fs::PermissionsExt; if p.exists() { let _ = fs::set_permissions(p, fs::Permissions::from_mode(0o600)); } } }
fn load_cfg() -> Cfg { private_dir(&cfg_root()); harden(&cfg_path()); fs::read_to_string(cfg_path()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default() }
fn save_cfg(c: &Cfg) { if let Ok(j) = serde_json::to_string_pretty(c) { let _ = write_private(&cfg_path(), &j); } }

#[derive(Serialize, Deserialize, Clone, Default)]
struct History { total_up: u64, total_down: u64, days: BTreeMap<String, [u64; 2]> }
impl History {
    fn load() -> Self { private_dir(&data_root()); harden(&history_path()); fs::read_to_string(history_path()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default() }
    fn save(&self) { if let Ok(j) = serde_json::to_string(self) { let _ = write_private(&history_path(), &j); } }
    fn add(&mut self, up: u64, down: u64) {
        self.total_up += up; self.total_down += down;
        let day = chrono::Local::now().format("%Y-%m-%d").to_string();
        let e = self.days.entry(day).or_insert([0, 0]);
        e[0] += up; e[1] += down;
    }
    fn today(&self) -> (u64, u64) { let v = *self.days.get(&chrono::Local::now().format("%Y-%m-%d").to_string()).unwrap_or(&[0, 0]); (v[0], v[1]) }
    fn month(&self) -> (u64, u64) {
        let prefix = chrono::Local::now().format("%Y-%m").to_string();
        let mut r = (0u64, 0u64);
        for (k, v) in &self.days { if k.starts_with(&prefix) { r.0 += v[0]; r.1 += v[1]; } }
        r
    }
}

// ---------------- 数据采集（/proc 与 /sys） ----------------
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
    let (mut total, mut avail) = (0u64, 0u64);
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
    if rc == 0 { (st.f_blocks as u64 * st.f_frsize as u64, st.f_bavail as u64 * st.f_frsize as u64) } else { (0, 0) }
}
fn read_temp() -> Option<f64> {
    let mut read_file = |p: PathBuf| -> Option<f64> {
        let v: f64 = fs::read_to_string(p).ok()?.trim().parse().ok()?;
        let c = if v > 1000.0 { v / 1000.0 } else { v };
        if c > 0.0 && c < 150.0 { Some(c) } else { None }
    };
    if let Ok(rd) = fs::read_dir("/sys/class/thermal") {
        for e in rd.flatten() {
            if e.file_name().to_string_lossy().starts_with("thermal_zone") {
                if let Some(t) = read_file(e.path().join("temp")) { return Some(t); }
            }
        }
    }
    if let Ok(rd) = fs::read_dir("/sys/class/hwmon") {
        for e in rd.flatten() { if let Some(t) = read_file(e.path().join("temp1_input")) { return Some(t); } }
    }
    None
}
fn read_gpu() -> Option<f64> {
    if let Ok(rd) = fs::read_dir("/sys/class/drm") {
        for e in rd.flatten() {
            let n = e.file_name().to_string_lossy().to_string();
            if n.starts_with("card") && !n.contains('-') {
                for f in ["gpu_busy_percent", "device/gpu_busy_percent"] {
                    if let Ok(s) = fs::read_to_string(e.path().join(f)) {
                        if let Ok(v) = s.trim().parse::<f64>() { return Some(v); }
                    }
                }
            }
        }
    }
    None
}
fn pick_iface(m: &BTreeMap<String, Net>, pref: &str) -> String {
    if pref != "auto" && m.contains_key(pref) { return pref.to_string(); }
    if let Some((k, _)) = m.iter().find(|(k, v)| k.as_str() != "lo" && (v.rx > 0 || v.tx > 0)) { return k.clone(); }
    m.keys().find(|k| k.as_str() != "lo").cloned().unwrap_or_else(|| "lo".into())
}

fn fmt_bytes(b: u64) -> String {
    if b >= 1_073_741_824 { format!("{:.2} GB", b as f64 / 1_073_741_824.0) }
    else if b >= 1_048_576 { format!("{:.2} MB", b as f64 / 1_048_576.0) }
    else if b >= 1024 { format!("{:.1} KB", b as f64 / 1024.0) }
    else { format!("{} B", b) }
}
fn fmt_rate(bps: f64, c: &Cfg) -> String {
    let (val, unit) = if c.unit_bit {
        let bits = bps * 8.0;
        if bits >= 1_000_000.0 { (bits / 1_000_000.0, "Mbps") } else if bits >= 1000.0 { (bits / 1000.0, "Kbps") } else { (bits, "bps") }
    } else {
        match c.unit_select.as_str() {
            "KB" => (bps / 1024.0, "KB/s"),
            "MB" => (bps / 1_048_576.0, "MB/s"),
            _ => if bps >= 1_048_576.0 { (bps / 1_048_576.0, "MB/s") } else if bps >= 1024.0 { (bps / 1024.0, "KB/s") } else { (bps, "B/s") },
        }
    };
    let num = if val >= 100.0 { format!("{:.0}", val) } else if val >= 10.0 { format!("{:.1}", val) } else { format!("{:.2}", val) };
    let unit = if c.no_unit { unit.split('/').next().unwrap_or(unit) } else { unit };
    if c.compact_rate { format!("{}{}", num, unit) }
    else if c.space_unit { format!("{} {}", num, unit) } else { format!("{}{}", num, unit) }
}

// ---------------- 皮肤解析与加载 ----------------
#[derive(Clone)]
struct SkinLayout {
    width_l: i32, height_l: i32,
    up_x_l: i32, up_y_l: i32, up_width_l: i32, up_align_l: i32,
    down_x_l: i32, down_y_l: i32, down_width_l: i32, down_align_l: i32,
    cpu_x_l: i32, cpu_y_l: i32, cpu_width_l: i32, cpu_align_l: i32,
    mem_x_l: i32, mem_y_l: i32, mem_width_l: i32, mem_align_l: i32,
    show_up_l: bool, show_down_l: bool, show_cpu_l: bool, show_memory_l: bool,
    width_s: i32, height_s: i32,
    up_x_s: i32, up_y_s: i32, up_width_s: i32, up_align_s: i32,
    down_x_s: i32, down_y_s: i32, down_width_s: i32, down_align_s: i32,
    cpu_x_s: i32, cpu_y_s: i32, cpu_width_s: i32, cpu_align_s: i32,
    mem_x_s: i32, mem_y_s: i32, mem_width_s: i32, mem_align_s: i32,
    show_up_s: bool, show_down_s: bool, show_cpu_s: bool, show_memory_s: bool,
    text_height: i32, text_color: (u16, u16, u16),
}
impl Default for SkinLayout {
    fn default() -> Self { Self {
        width_l: 232, height_l: 55, up_x_l: 12, up_y_l: 8, up_width_l: 108, up_align_l: 0,
        down_x_l: 120, down_y_l: 8, down_width_l: 110, down_align_l: 0,
        cpu_x_l: 12, cpu_y_l: 28, cpu_width_l: 108, cpu_align_l: 0,
        mem_x_l: 120, mem_y_l: 28, mem_width_l: 110, mem_align_l: 0,
        show_up_l: true, show_down_l: true, show_cpu_l: true, show_memory_l: true,
        width_s: 232, height_s: 40, up_x_s: 12, up_y_s: 10, up_width_s: 108, up_align_s: 0,
        down_x_s: 120, down_y_s: 10, down_width_s: 110, down_align_s: 0,
        cpu_x_s: 0, cpu_y_s: 0, cpu_width_s: 0, cpu_align_s: 0,
        mem_x_s: 0, mem_y_s: 0, mem_width_s: 0, mem_align_s: 0,
        show_up_s: true, show_down_s: true, show_cpu_s: false, show_memory_s: false,
        text_height: 20, text_color: (0, 0, 0),
    } }
}
fn colorref_to_rgb(v: u32) -> (u16, u16, u16) { ((v & 0xff) as u16, ((v >> 8) & 0xff) as u16, ((v >> 16) & 0xff) as u16) }
fn parse_bool(v: &str) -> bool { matches!(v.trim(), "1" | "true" | "True" | "TRUE") }
fn parse_skin(dir: &Path) -> SkinLayout {
    let mut l = SkinLayout::default();
    let ini = dir.join("skin.ini");
    if let Ok(s) = fs::read_to_string(&ini) {
        let mut section = String::new();
        for raw in s.lines() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with(';') || line.starts_with('#') { continue; }
            if line.starts_with('[') && line.ends_with(']') { section = line[1..line.len()-1].to_lowercase(); continue; }
            let Some((k, v)) = line.split_once('=') else { continue };
            let k = k.trim().to_lowercase();
            let v = v.trim().trim_matches('"');
            if section == "skin" && k == "text_color" { if let Ok(n) = v.parse::<u32>() { l.text_color = colorref_to_rgb(n); } continue; }
            if section != "layout" { continue; }
            let iv = || v.parse::<i32>().unwrap_or(0);
            match k.as_str() {
                "width_l" => l.width_l = iv(), "height_l" => l.height_l = iv(),
                "up_x_l" => l.up_x_l = iv(), "up_y_l" => l.up_y_l = iv(), "up_width_l" => l.up_width_l = iv(), "up_align_l" => l.up_align_l = iv(),
                "down_x_l" => l.down_x_l = iv(), "down_y_l" => l.down_y_l = iv(), "down_width_l" => l.down_width_l = iv(), "down_align_l" => l.down_align_l = iv(),
                "cpu_x_l" => l.cpu_x_l = iv(), "cpu_y_l" => l.cpu_y_l = iv(), "cpu_width_l" => l.cpu_width_l = iv(), "cpu_align_l" => l.cpu_align_l = iv(),
                "memory_x_l" => l.mem_x_l = iv(), "memory_y_l" => l.mem_y_l = iv(), "memory_width_l" => l.mem_width_l = iv(), "memory_align_l" => l.mem_align_l = iv(),
                "show_up_l" => l.show_up_l = parse_bool(v), "show_down_l" => l.show_down_l = parse_bool(v), "show_cpu_l" => l.show_cpu_l = parse_bool(v), "show_memory_l" => l.show_memory_l = parse_bool(v),
                "width_s" => l.width_s = iv(), "height_s" => l.height_s = iv(),
                "up_x_s" => l.up_x_s = iv(), "up_y_s" => l.up_y_s = iv(), "up_width_s" => l.up_width_s = iv(), "up_align_s" => l.up_align_s = iv(),
                "down_x_s" => l.down_x_s = iv(), "down_y_s" => l.down_y_s = iv(), "down_width_s" => l.down_width_s = iv(), "down_align_s" => l.down_align_s = iv(),
                "cpu_x_s" => l.cpu_x_s = iv(), "cpu_y_s" => l.cpu_y_s = iv(), "cpu_width_s" => l.cpu_width_s = iv(), "cpu_align_s" => l.cpu_align_s = iv(),
                "memory_x_s" => l.mem_x_s = iv(), "memory_y_s" => l.mem_y_s = iv(), "memory_width_s" => l.mem_width_s = iv(), "memory_align_s" => l.mem_align_s = iv(),
                "show_up_s" => l.show_up_s = parse_bool(v), "show_down_s" => l.show_down_s = parse_bool(v), "show_cpu_s" => l.show_cpu_s = parse_bool(v), "show_memory_s" => l.show_memory_s = parse_bool(v),
                "text_height" => l.text_height = iv(),
                _ => {}
            }
        }
    }
    l
}
fn skin_dirs() -> Vec<(String, PathBuf)> {
    let mut out = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let mut roots = Vec::new();
    if let Some(p) = find_asset("skins") { roots.push(p); }
    roots.push(data_root().join("skins"));
    for root in roots {
        if let Ok(rd) = fs::read_dir(&root) {
            for e in rd.flatten() {
                let p = e.path();
                if p.is_dir() && (p.join("skin.ini").exists() || p.join("skin.xml").exists() || p.join("background.png").exists() || p.join("background.bmp").exists()) {
                    let name = e.file_name().to_string_lossy().to_string();
                    if seen.insert(name.clone()) { out.push((name, p)); }
                }
            }
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}
fn bg_path(dir: &Path, long: bool) -> Option<PathBuf> {
    let names: &[&str] = if long { &["background_l.png", "background_l.bmp", "background.png", "background.bmp"] } else { &["background.png", "background.bmp", "background_l.png", "background_l.bmp"] };
    for n in names { let p = dir.join(n); if p.exists() { return Some(p); } }
    if let Ok(rd) = fs::read_dir(dir) {
        for e in rd.flatten() { let n = e.file_name().to_string_lossy().to_lowercase(); if n.starts_with("background") && (n.ends_with(".png") || n.ends_with(".bmp")) { return Some(e.path()); } }
    }
    None
}

#[derive(Clone)]
struct LoadedSkin { name: String, layout: SkinLayout, main_pix: Option<gtk::gdk_pixbuf::Pixbuf>, task_pix: Option<gtk::gdk_pixbuf::Pixbuf>, main_scale: (f64, f64), task_scale: (f64, f64), main_size: (i32, i32), task_size: (i32, i32) }
fn load_skin(name: &str) -> LoadedSkin {
    let dirs = skin_dirs();
    let dir = dirs.iter().find(|(n, _)| n == name).or_else(|| dirs.iter().find(|(n, _)| n == "0默认皮肤")).or_else(|| dirs.first()).map(|(_, p)| p.clone());
    let layout = dir.as_ref().map(|d| parse_skin(d)).unwrap_or_default();
    let (main_pix, task_pix) = match &dir {
        Some(d) => (
            bg_path(d, true).and_then(|p| gtk::gdk_pixbuf::Pixbuf::from_file(p).ok()),
            bg_path(d, false).and_then(|p| gtk::gdk_pixbuf::Pixbuf::from_file(p).ok()),
        ),
        None => (None, None),
    };
    let size_for = |pix: &Option<gtk::gdk_pixbuf::Pixbuf>, w: i32, h: i32| -> ((i32, i32), (f64, f64)) {
        if let Some(p) = pix {
            let (pw, ph) = (p.width().max(1), p.height().max(1));
            if w > 0 && h > 0 { ((pw, ph), (pw as f64 / w as f64, ph as f64 / h as f64)) }
            else { ((pw, ph), (pw as f64 / 232.0, ph as f64 / 55.0)) }
        } else {
            let ww = if w > 0 { w } else { 232 }; let hh = if h > 0 { h } else { 55 };
            ((ww, hh), (1.0, 1.0))
        }
    };
    let (main_size, main_scale) = size_for(&main_pix, layout.width_l, layout.height_l);
    let (task_size, task_scale) = size_for(&task_pix, layout.width_s, layout.height_s);
    LoadedSkin { name: dirs.iter().find(|(_, p)| Some(p) == dir.as_ref()).map(|(n, _)| n.clone()).unwrap_or_else(|| name.to_string()), layout, main_pix, task_pix, main_scale, task_scale, main_size, task_size }
}

// ---------------- 应用状态 ----------------
struct SkinWindow {
    win: Window,
    area: DrawingArea,
    fixed: Fixed,
    up: Label, down: Label, cpu: Label, mem: Label,
    skin: Rc<RefCell<LoadedSkin>>,
    task_mode: bool,
}
fn make_skin_at(x: i32, y: i32, task_mode: bool) -> SkinWindow {
    let win = Window::new(gtk::WindowType::Toplevel);
    win.set_decorated(false);
    win.set_skip_taskbar_hint(true);
    win.set_skip_pager_hint(true);
    win.set_app_paintable(true);
    win.set_type_hint(if task_mode { gdk::WindowTypeHint::Dock } else { gdk::WindowTypeHint::Utility });
    win.style_context().add_class("skinwin");
    let fixed = Fixed::new();
    let area = DrawingArea::new();
    area.set_app_paintable(true);
    fixed.put(&area, 0, 0);
    let mk_label = || { let l = Label::new(Some("")); l.set_halign(Align::Start); l.set_valign(Align::Start); l.set_single_line_mode(true); l.set_ellipsize(gtk::pango::EllipsizeMode::End); l.set_has_tooltip(false); l.style_context().add_class("skinlabel"); l };
    let up = mk_label(); let down = mk_label(); let cpu = mk_label(); let mem = mk_label();
    for l in [&up, &down, &cpu, &mem] { fixed.put(l, 0, 0); }
    win.add(&fixed);
    win.move_(x, y);
    SkinWindow { win, area, fixed, up, down, cpu, mem, skin: Rc::new(RefCell::new(load_skin("0默认皮肤"))), task_mode }
}
fn apply_skin_to_view(v: &SkinWindow, skin: &LoadedSkin, c: &Cfg) {
    let pix = if v.task_mode { skin.task_pix.clone() } else { skin.main_pix.clone() };
    let (w, h) = if v.task_mode { skin.task_size } else { skin.main_size };
    let (sx, sy) = if v.task_mode { skin.task_scale } else { skin.main_scale };
    v.win.set_default_size(w, h);
    v.win.resize(w, h);
    v.area.set_size_request(w, h);
    v.fixed.set_size_request(w, h);
    // background draw
    let pix2 = pix.clone();
    let area2 = v.area.clone();
    area2.connect_draw(move |_, cr| {
        if let Some(p) = &pix2 {
            cr.set_source_pixbuf(p, 0.0, 0.0);
            let _ = cr.paint();
        } else { cr.set_source_rgba(0.94, 0.97, 0.94, 1.0); let _ = cr.paint(); }
        gtk::glib::Propagation::Proceed
    });
    let apply_lbl = |l: &Label, x: i32, y: i32, width: i32, align: i32, family: &str, height: i32, color: &str| {
        let _ = (x, y, sy);
        l.set_size_request((width as f64 * sx).round() as i32, -1);
        l.set_xalign(match align { 1 => 0.5, 2 => 1.0, _ => 0.0 });
        l.set_halign(match align { 1 => Align::Center, 2 => Align::End, _ => Align::Start });
        let css = format!("label.skinlabel {{ font-family: \"{}\"; font-size: {}px; color: {}; }}", family.replace('"', ""), (height.max(10) - 2).max(9), color);
        if let Some(screen) = gdk::Screen::default() {
            let p = gtk::CssProvider::new(); let _ = p.load_from_data(css.as_bytes());
            l.style_context().add_provider(&p, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION + 1);
        }
    };
    let l = &skin.layout;
    let color_str = if let Some(tc) = &c.text_color { tc.clone() } else { format!("#{:02x}{:02x}{:02x}", l.text_color.0, l.text_color.1, l.text_color.2) };
    let fam = if c.font_family.trim().is_empty() { "Noto Sans CJK SC" } else { c.font_family.trim() };
    let th = if c.text_height > 0 { c.text_height } else { l.text_height };
    if v.task_mode {
        let align_of = |a: i32| -> i32 { a };
        apply_lbl(&v.up, l.up_x_s, l.up_y_s, l.up_width_s.max(0), align_of(l.up_align_s), fam, th, &color_str);
        apply_lbl(&v.down, l.down_x_s, l.down_y_s, l.down_width_s.max(0), align_of(l.down_align_s), fam, th, &color_str);
        apply_lbl(&v.cpu, l.cpu_x_s, l.cpu_y_s, l.cpu_width_s.max(0), align_of(l.cpu_align_s), fam, th, &color_str);
        apply_lbl(&v.mem, l.mem_x_s, l.mem_y_s, l.mem_width_s.max(0), align_of(l.mem_align_s), fam, th, &color_str);
        v.cpu.set_visible(l.show_cpu_s && c.taskbar_cpu);
        v.mem.set_visible(l.show_memory_s && c.taskbar_mem);
        v.up.set_visible(l.show_up_s); v.down.set_visible(l.show_down_s);
    } else {
        apply_lbl(&v.up, l.up_x_l, l.up_y_l, l.up_width_l.max(0), l.up_align_l, fam, th, &color_str);
        apply_lbl(&v.down, l.down_x_l, l.down_y_l, l.down_width_l.max(0), l.down_align_l, fam, th, &color_str);
        apply_lbl(&v.cpu, l.cpu_x_l, l.cpu_y_l, l.cpu_width_l.max(0), l.cpu_align_l, fam, th, &color_str);
        apply_lbl(&v.mem, l.mem_x_l, l.mem_y_l, l.mem_width_l.max(0), l.mem_align_l, fam, th, &color_str);
        v.cpu.set_visible(l.show_cpu_l && c.show_cpu && c.show_more);
        v.mem.set_visible(l.show_memory_l && c.show_mem && c.show_more);
        v.up.set_visible(l.show_up_l); v.down.set_visible(l.show_down_l);
    }
    // 重新用 Fixed move 定位（margin 与 Fixed 混用可能无效）
    if let Some(anchor) = v.area.parent().and_then(|p| p.downcast::<Fixed>().ok()) {
        let l = &skin.layout;
        let (ux, uy, uw) = if v.task_mode { (l.up_x_s, l.up_y_s, l.up_width_s) } else { (l.up_x_l, l.up_y_l, l.up_width_l) };
        let (dx, dy, dw) = if v.task_mode { (l.down_x_s, l.down_y_s, l.down_width_s) } else { (l.down_x_l, l.down_y_l, l.down_width_l) };
        let (cx, cy) = if v.task_mode { (l.cpu_x_s, l.cpu_y_s) } else { (l.cpu_x_l, l.cpu_y_l) };
        let (mx, my) = if v.task_mode { (l.mem_x_s, l.mem_y_s) } else { (l.mem_x_l, l.mem_y_l) };
        for (lab, x, y, ww) in [(&v.up, ux, uy, uw), (&v.down, dx, dy, dw), (&v.cpu, cx, cy, 0), (&v.mem, mx, my, 0)] {
            let _ = ww;
            anchor.move_(lab, (x as f64 * sx).round() as i32, (y as f64 * sy).round() as i32);
        }
    }
    v.area.queue_draw();
}

struct App {
    cfg: RefCell<Cfg>,
    history: RefCell<History>,
    last_net: RefCell<BTreeMap<String, Net>>,
    last_cpu: RefCell<Cpu>,
    last_tick: RefCell<std::time::Instant>,
    iface_now: RefCell<String>,
    speed: RefCell<(f64, f64, f64, f64, f64, Option<f64>, Option<f64>)>,
    skin: Rc<RefCell<LoadedSkin>>,
    main_view: SkinWindow,
    task_view: SkinWindow,
    detail: Window,
    d_labels: RefCell<Vec<(String, String)>>,
    detail_grid: Grid,
    detail_summary: Label,
    history_win: Window,
    history_box: GBox,
    ticks: Cell<u64>,
}
impl App {
    fn sample(&self) {
        let now = std::time::Instant::now();
        let dt = now.duration_since(*self.last_tick.borrow()).as_secs_f64().max(0.05);
        *self.last_tick.borrow_mut() = now;
        let nets = read_net();
        let cpu = read_cpu();
        let mut cfg = self.cfg.borrow().clone();
        let iface = pick_iface(&nets, &cfg.iface);
        if cfg.iface != "auto" && !nets.contains_key(&cfg.iface) { cfg.iface = "auto".into(); }
        *self.iface_now.borrow_mut() = iface.clone();
        let (mut down, mut up) = (0.0, 0.0);
        let (mut d_up, mut d_down) = (0u64, 0u64);
        {
            let last = self.last_net.borrow();
            if let (Some(a), Some(b)) = (last.get(&iface), nets.get(&iface)) {
                d_down = b.rx.saturating_sub(a.rx); d_up = b.tx.saturating_sub(a.tx);
                down = d_down as f64 / dt; up = d_up as f64 / dt;
            }
        }
        *self.last_net.borrow_mut() = nets.clone();
        if d_up > 0 || d_down > 0 { self.history.borrow_mut().add(d_up, d_down); }
        let lc = self.last_cpu.borrow().clone();
        let cpu_pct = if cpu.total > lc.total { ((cpu.total - lc.total).saturating_sub(cpu.idle - lc.idle)) as f64 * 100.0 / (cpu.total - lc.total) as f64 } else { 0.0 };
        *self.last_cpu.borrow_mut() = cpu;
        let (mt, ma) = read_mem();
        let mem_pct = if mt > 0 { (mt - ma) as f64 * 100.0 / mt as f64 } else { 0.0 };
        let (dtot, davail) = read_disk();
        let disk_pct = if dtot > 0 { (dtot - davail) as f64 * 100.0 / dtot as f64 } else { 0.0 };
        let temp = read_temp(); let gpu = read_gpu();
        *self.speed.borrow_mut() = (up, down, cpu_pct, mem_pct, disk_pct, temp, gpu);
        let cfg2 = self.cfg.borrow().clone();
        let up_txt = format!("上传: {}", fmt_rate(up, &cfg2));
        let down_txt = format!("下载: {}", fmt_rate(down, &cfg2));
        let cpu_txt = format!("CPU: {:.0} %", cpu_pct);
        let mem_txt = format!("内存: {:.0} %", mem_pct);
        for (view, is_task) in [(&self.main_view, false), (&self.task_view, true)] {
            let (u2, d2) = if cfg2.swap_up_down { (&down_txt, &up_txt) } else { (&up_txt, &down_txt) };
            view.up.set_text(u2); view.down.set_text(d2);
            view.cpu.set_text(&cpu_txt); view.mem.set_text(&mem_txt);
            let tip = if is_task {
                format!("上传: {}\n下载: {}\nCPU: {:.1}%\n内存: {:.1}% ({}/{})", fmt_rate(up, &cfg2), fmt_rate(down, &cfg2), cpu_pct, mem_pct, fmt_bytes((mt - ma) * 1024), fmt_bytes(mt * 1024))
            } else {
                format!("上传: {}\n下载: {}\nCPU: {:.1}%\n内存: {:.1}% ({}/{})\n磁盘: {:.1}%\n温度: {}\nGPU: {}", fmt_rate(up, &cfg2), fmt_rate(down, &cfg2), cpu_pct, mem_pct, fmt_bytes((mt - ma) * 1024), fmt_bytes(mt * 1024), disk_pct, temp.map(|t| format!("{:.0}°C", t)).unwrap_or_else(|| "—".into()), gpu.map(|g| format!("{:.0}%", g)).unwrap_or_else(|| "—".into()))
            };
            view.win.set_tooltip_text(if cfg2.tooltip { Some(tip.as_str()) } else { None });
        }
        // 详情窗口
        let (mut t_up, mut t_down) = (0u64, 0u64);
        for n in nets.values() { t_up += n.tx; t_down += n.rx; }
        let hs = self.history.borrow();
        let (tu, td) = hs.today();
        self.detail_summary.set_text(&format!("今日已使用流量: {}    内存使用: {} / {}", fmt_bytes(tu + td), fmt_bytes((mt - ma) * 1024), fmt_bytes(mt * 1024)));
        for child in self.detail_grid.children() { self.detail_grid.remove(&child); }
        let headers = ["连接名称", "上传速度", "下载速度", "累计上传", "累计下载"];
        for (i, h) in headers.iter().enumerate() { let l = Label::new(Some(h)); l.set_xalign(0.0); l.style_context().add_class("thead"); self.detail_grid.attach(&l, i as i32, 0, 1, 1); }
        let mut row = 1i32;
        for (name, n) in &nets {
            let is_cur = name == &*self.iface_now.borrow(); let (u, d) = if is_cur { (up, down) } else { (0.0, 0.0) };
            let vals = [name.clone(), fmt_rate(u, &cfg2), fmt_rate(d, &cfg2), fmt_bytes(n.tx), fmt_bytes(n.rx)];
            for (i, v) in vals.iter().enumerate() {
                let l = Label::new(Some(v)); l.set_xalign(0.0); l.set_ellipsize(gtk::pango::EllipsizeMode::End); l.set_max_width_chars(22);
                if is_cur { l.style_context().add_class("selrow"); }
                self.detail_grid.attach(&l, i as i32, row, 1, 1);
            }
            row += 1;
            if row > 24 { break; }
        }
        // 历史窗口刷新
        self.refresh_history_window(&cfg2);
        self.ticks.set(self.ticks.get() + 1);
        if self.ticks.get() % 20 == 0 { self.history.borrow().save(); }
        self.apply_click_through();
    }
    fn refresh_history_window(&self, c: &Cfg) {
        if !self.history_win.is_visible() { return; }
        for ch in self.history_box.children() { self.history_box.remove(&ch); }
        let h = self.history.borrow().clone();
        let (tu, td) = h.today(); let (mu, md) = h.month();
        let add_row = |k: &str, v: &str| {
            let r = GBox::new(Orientation::Horizontal, 12);
            let kl = Label::new(Some(k)); kl.set_xalign(0.0); kl.set_size_request(210, -1); kl.style_context().add_class("key");
            let vl = Label::new(Some(v)); vl.set_xalign(0.0); vl.style_context().add_class("val");
            r.pack_start(&kl, false, false, 0); r.pack_start(&vl, false, false, 0); self.history_box.pack_start(&r, false, false, 2);
        };
        add_row("今日已使用流量：", &fmt_bytes(tu + td));
        add_row("今日上传流量：", &fmt_bytes(tu));
        add_row("今日下载流量：", &fmt_bytes(td));
        add_row("本月已使用流量：", &fmt_bytes(mu + md));
        add_row("本月上传流量：", &fmt_bytes(mu));
        add_row("本月下载流量：", &fmt_bytes(md));
        add_row("历史总流量：", &fmt_bytes(h.total_up + h.total_down));
        add_row("历史上传流量：", &fmt_bytes(h.total_up));
        add_row("历史下载流量：", &fmt_bytes(h.total_down));
        let sep = gtk::Separator::new(Orientation::Horizontal); self.history_box.pack_start(&sep, false, false, 6);
        let title = Label::new(Some("每日流量记录")); title.set_xalign(0.0); title.style_context().add_class("title"); self.history_box.pack_start(&title, false, false, 2);
        let mut shown = 0;
        for (day, v) in h.days.iter().rev() {
            let r = GBox::new(Orientation::Horizontal, 12);
            let kl = Label::new(Some(day)); kl.set_xalign(0.0); kl.set_size_request(140, -1); kl.style_context().add_class("key");
            let vl = Label::new(Some(&format!("上传 {}   下载 {}   合计 {}", fmt_bytes(v[0]), fmt_bytes(v[1]), fmt_bytes(v[0] + v[1])))); vl.set_xalign(0.0);
            r.pack_start(&kl, false, false, 0); r.pack_start(&vl, false, false, 0); self.history_box.pack_start(&r, false, false, 1);
            shown += 1; if shown >= 14 { break; }
        }
        if shown == 0 { self.history_box.pack_start(&Label::new(Some("暂无历史记录")), false, false, 4); }
        self.history_box.show_all();
        let _ = c;
    }
    fn apply_click_through(&self) {
        let on = self.cfg.borrow().mouse_penetrate;
        for v in [&self.main_view, &self.task_view] {
            if on {
                let region = gtk::cairo::Region::create();
                gtk::prelude::WidgetExt::input_shape_combine_region(&v.win, Some(&region));
            } else {
                gtk::prelude::WidgetExt::input_shape_combine_region(&v.win, None);
            }
            v.win.set_accept_focus(!on);
        }
    }
    fn apply_cfg(&self, c: &Cfg) {
        let sk = load_skin(&c.skin);
        *self.skin.borrow_mut() = sk.clone();
        apply_skin_to_view(&self.main_view, &sk, c);
        apply_skin_to_view(&self.task_view, &sk, c);
        self.main_view.win.set_opacity(c.opacity.clamp(0.2, 1.0));
        self.task_view.win.set_opacity(c.taskbar_opacity.clamp(0.2, 1.0));
        if c.always_on_top { self.main_view.win.set_keep_above(true); self.task_view.win.set_keep_above(true); }
        else { self.main_view.win.set_keep_above(false); self.task_view.win.set_keep_above(false); }
        self.main_view.win.set_visible(c.show_main);
        self.task_view.win.set_visible(c.show_taskbar);
        self.apply_click_through();
    }
}

// ---------------- 通用样式 ----------------
fn apply_css() {
    let css = br#"
    window { font-family: "Noto Sans CJK SC", "Microsoft YaHei", sans-serif; font-size: 13px; }
    window.skinwin { background-color: transparent; }
    label.skinlabel { background: transparent; }
    window.dlg { background: #f0f0f0; }
    .group { background: #ffffff; border: 1px solid #d9d9d9; border-radius: 2px; padding: 10px; }
    .grouptitle { font-weight: 700; color: #1b1b1b; margin-bottom: 4px; }
    .key { color: #444; }
    .val { color: #111; font-weight: 700; }
    .title { font-size: 15px; font-weight: 700; color: #1b1b1b; }
    .sub { color: #666; font-size: 12px; }
    .thead { font-weight: 700; color: #333; border-bottom: 1px solid #ddd; padding: 4px 6px; }
    .selrow { color: #0a6c2f; font-weight: 700; }
    button { border-radius: 3px; padding: 4px 12px; }
    button.primary { background: #e9f2ff; border: 1px solid #2f6fdc; font-weight: 700; }
    notebook tab { padding: 5px 14px; }
    entry, spinbutton, combobox button { border-radius: 2px; }
    "#;
    if let Some(screen) = gdk::Screen::default() {
        let p = gtk::CssProvider::new(); let _ = p.load_from_data(css);
        gtk::StyleContext::add_provider_for_screen(&screen, &p, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
    }
}
fn group(title: &str) -> (GBox, GBox) {
    let frame = GBox::new(Orientation::Vertical, 6); frame.style_context().add_class("group");
    let t = Label::new(Some(title)); t.set_xalign(0.0); t.style_context().add_class("grouptitle");
    frame.pack_start(&t, false, false, 0);
    let inner = GBox::new(Orientation::Vertical, 6); frame.pack_start(&inner, false, false, 0);
    (frame, inner)
}
fn hrow() -> GBox { let r = GBox::new(Orientation::Horizontal, 8); r.set_halign(Align::Start); r }
fn dlg_window(parent: Option<&Window>, title: &str, w: i32, h: i32) -> Window {
    let wdw = Window::new(gtk::WindowType::Toplevel);
    wdw.set_title(title); wdw.set_default_size(w, h); wdw.style_context().add_class("dlg");
    if let Some(p) = parent { wdw.set_transient_for(Some(p)); wdw.set_modal(true); }
    wdw.set_position(gtk::WindowPosition::CenterOnParent);
    wdw
}
fn set_lbl_family(l: &Label, family: &str, size: i32, color: &str) {
    let css = format!("label {{ font-family: \"{}\"; font-size: {}px; color: {}; }}", family.replace('"', ""), size.max(8), color);
    if let Some(screen) = gdk::Screen::default() {
        let p = gtk::CssProvider::new(); let _ = p.load_from_data(css.as_bytes());
        l.style_context().add_provider(&p, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION + 2);
    }
}

// ---------------- 主构建 ----------------
fn build_ui() -> (Rc<App>, Window) {
    apply_css();
    let cfg = load_cfg();
    let skin = load_skin(&cfg.skin);
    let mut main_view = make_skin_at(0, 0, false);
    let mut task_view = make_skin_at(0, 0, true);
    let skin_rc = Rc::new(RefCell::new(skin.clone()));
    main_view.skin = skin_rc.clone(); task_view.skin = skin_rc.clone();
    apply_skin_to_view(&main_view, &skin, &cfg);
    apply_skin_to_view(&task_view, &skin, &cfg);

    // 详情窗口
    let detail = dlg_window(None, "连接详情", 760, 560);
    let droot = GBox::new(Orientation::Vertical, 8);
    droot.set_margin_start(12); droot.set_margin_end(12); droot.set_margin_top(10); droot.set_margin_bottom(10);
    detail.add(&droot);
    let dhead = GBox::new(Orientation::Horizontal, 8);
    dhead.pack_start(&{ let l = Label::new(Some("网络连接")); l.set_xalign(0.0); l.style_context().add_class("title"); l }, false, false, 0);
    droot.pack_start(&dhead, false, false, 0);
    let dgrid = Grid::new(); dgrid.set_column_spacing(16); dgrid.set_row_spacing(4); dgrid.set_margin_top(4);
    let scroll = ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>); scroll.set_policy(PolicyType::Automatic, PolicyType::Automatic);
    scroll.set_vexpand(true); scroll.set_hexpand(true); scroll.add(&dgrid);
    droot.pack_start(&scroll, true, true, 0);
    let detail_summary = Label::new(Some("今日已使用流量: 0 B    内存使用: 0 B / 0 B"));
    detail_summary.set_xalign(0.0); detail_summary.style_context().add_class("sub");
    droot.pack_start(&detail_summary, false, false, 0);
    let dclose = Button::with_label("关闭"); dclose.set_halign(Align::End);
    droot.pack_start(&dclose, false, false, 0);
    {
        let d = detail.clone(); dclose.connect_clicked(move |_| d.hide());
        let d2 = detail.clone(); detail.connect_delete_event(move |w, _| { w.hide(); gtk::glib::Propagation::Stop });
    }

    // 历史窗口
    let history_win = dlg_window(None, "历史流量统计", 520, 560);
    let history_box = GBox::new(Orientation::Vertical, 4);
    history_box.set_margin_start(16); history_box.set_margin_end(16); history_box.set_margin_top(14); history_box.set_margin_bottom(14);
    // wrapper for history window with reset button
    let hwrap = GBox::new(Orientation::Vertical, 0);
    let hreset = Button::with_label("重置历史流量统计"); hreset.set_margin_start(16); hreset.set_margin_bottom(12); hreset.set_halign(Align::Start);
    let hscroll2 = ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>); hscroll2.set_vexpand(true); hscroll2.add(&history_box);
    hwrap.pack_start(&hscroll2, true, true, 0); hwrap.pack_start(&hreset, false, false, 0);
    history_win.add(&hwrap);
    let hw2 = history_win.clone();
    history_win.connect_delete_event(move |w, _| { w.hide(); gtk::glib::Propagation::Stop });
    let _ = hw2;

    let main_win_ret = main_view.win.clone();
    let app = Rc::new(App {
        cfg: RefCell::new(cfg.clone()), history: RefCell::new(History::load()),
        last_net: RefCell::new(read_net()), last_cpu: RefCell::new(read_cpu()), last_tick: RefCell::new(std::time::Instant::now()),
        iface_now: RefCell::new("auto".into()), speed: RefCell::new((0.0, 0.0, 0.0, 0.0, 0.0, None, None)),
        skin: skin_rc, main_view, task_view, detail: detail.clone(),
        d_labels: RefCell::new(Vec::new()), detail_grid: dgrid, detail_summary,
        history_win: history_win.clone(), history_box, ticks: Cell::new(0),
    });

    // 重置历史
    {
        let a = app.clone();
        hreset.connect_clicked(move |_| {
            let dlg = Dialog::with_buttons(Some("确认"), Some(&a.history_win), gtk::DialogFlags::MODAL, &[("取消", ResponseType::No), ("确定", ResponseType::Yes)]);
            let content = dlg.content_area();
            content.pack_start(&Label::new(Some("确定要重置历史流量统计吗？此操作不可撤销。")), true, true, 12);
            if dlg.run() == ResponseType::Yes { *a.history.borrow_mut() = History::default(); a.history.borrow().save(); }
            dlg.close();
        });
    }

    // 构建右键菜单
    build_menus(&app);

    // 拖拽 + 双击 + 位置恢复
    setup_drag(&app, &app.main_view, false);
    setup_drag(&app, &app.task_view, true);
    if let (Some(x), Some(y)) = (cfg.main_x, cfg.main_y) { app.main_view.win.move_(x, y); }
    if let (Some(x), Some(y)) = (cfg.taskbar_x, cfg.taskbar_y) { app.task_view.win.move_(x, y); }

    // 关闭退出时保存历史
    {
        let a = app.clone();
        app.main_view.win.connect_destroy(move |_| { a.history.borrow().save(); save_cfg(&a.cfg.borrow()); gtk::main_quit(); });
    }
    (app, main_win_ret)
}

fn popup_menu_for(app: &Rc<App>) -> Menu {
    let menu = Menu::new();
    let cfg = app.cfg.borrow().clone();
    // 选择网络连接
    let net_item = MenuItem::with_label("选择网络连接(S)");
    let net_menu = Menu::new();
    let mut nets: Vec<String> = read_net().keys().filter(|k| k.as_str() != "lo").cloned().collect();
    nets.sort();
    let auto_it = gtk::CheckMenuItem::with_label("自动选择");
    auto_it.set_active(cfg.iface == "auto");
    {
        let a = app.clone();
        auto_it.connect_activate(move |_| { a.cfg.borrow_mut().iface = "auto".into(); save_cfg(&a.cfg.borrow()); });
    }
    net_menu.append(&auto_it);
    for n in nets {
        let it = gtk::CheckMenuItem::with_label(&n);
        it.set_active(cfg.iface == n);
        let a = app.clone(); let name = n.clone();
        it.connect_activate(move |_| { a.cfg.borrow_mut().iface = name.clone(); save_cfg(&a.cfg.borrow()); });
        net_menu.append(&it);
    }
    net_menu.show_all(); net_item.set_submenu(Some(&net_menu)); menu.append(&net_item);

    let detail_it = MenuItem::with_label("连接详情(I)");
    { let a = app.clone(); detail_it.connect_activate(move |_| { a.detail.show_all(); a.detail.present(); }); }
    menu.append(&detail_it);
    menu.append(&gtk::SeparatorMenuItem::new());

    let add_toggle = |label: &str, active: bool, key: &str| -> gtk::CheckMenuItem {
        let it = gtk::CheckMenuItem::with_label(label); it.set_active(active);
        let a = app.clone(); let k = key.to_string();
        it.connect_toggled(move |c| {
            let mut cf = a.cfg.borrow_mut();
            match k.as_str() {
                "always_on_top" => { cf.always_on_top = c.is_active(); if cf.always_on_top { a.main_view.win.set_keep_above(true); a.task_view.win.set_keep_above(true); } else { a.main_view.win.set_keep_above(false); a.task_view.win.set_keep_above(false); } }
                "mouse_penetrate" => { cf.mouse_penetrate = c.is_active(); drop(cf); a.apply_click_through(); return; }
                "lock_pos" => cf.lock_pos = c.is_active(),
                "show_notify" => cf.show_notify = c.is_active(),
                "show_more" => { cf.show_more = c.is_active(); let sk = a.skin.borrow().clone(); let cc = cf.clone(); drop(cf); apply_skin_to_view(&a.main_view, &sk, &cc); return; }
                "show_taskbar" => { cf.show_taskbar = c.is_active(); a.task_view.win.set_visible(cf.show_taskbar); }
                "show_main" => { cf.show_main = c.is_active(); a.main_view.win.set_visible(cf.show_main); }
                _ => {}
            }
            save_cfg(&cf);
        });
        it
    };
    for (label, key, act) in [("总是置顶(T)", "always_on_top", cfg.always_on_top), ("鼠标穿透(M)", "mouse_penetrate", cfg.mouse_penetrate),
        ("锁定窗口位置(L)", "lock_pos", cfg.lock_pos), ("显示通知区域图标(N)", "show_notify", cfg.show_notify),
        ("显示更多信息(C)", "show_more", cfg.show_more), ("显示任务栏窗口(W)", "show_taskbar", cfg.show_taskbar), ("显示主窗口(H)", "show_main", cfg.show_main)] {
        menu.append(&add_toggle(label, act, key));
    }
    // 不透明度
    let op_item = MenuItem::with_label("窗口不透明度(P)");
    let op_menu = Menu::new();
    for pct in [100, 90, 80, 70, 60, 50] {
        let it = gtk::CheckMenuItem::with_label(&format!("{}%", pct));
        it.set_active(((cfg.opacity * 100.0).round() as i32) == pct);
        let a = app.clone();
        it.connect_activate(move |_| { a.cfg.borrow_mut().opacity = pct as f64 / 100.0; a.main_view.win.set_opacity(pct as f64 / 100.0); save_cfg(&a.cfg.borrow()); });
        op_menu.append(&it);
    }
    op_menu.show_all(); op_item.set_submenu(Some(&op_menu)); menu.append(&op_item);
    menu.append(&gtk::SeparatorMenuItem::new());

    // 其他功能
    let other = MenuItem::with_label("其他功能(E)");
    let other_menu = Menu::new();
    let hist = MenuItem::with_label("历史流量统计");
    { let a = app.clone(); hist.connect_activate(move |_| { a.history_win.show_all(); a.history_win.present(); }); }
    other_menu.append(&hist);
    let skin_item = MenuItem::with_label("更换皮肤");
    { let a = app.clone(); skin_item.connect_activate(move |_| { open_skin_dialog(&a); }); }
    other_menu.append(&skin_item);
    let plugin_it = MenuItem::with_label("插件管理");
    { let a = app.clone(); plugin_it.connect_activate(move |_| { show_plugins(&a); }); }
    other_menu.append(&plugin_it);
    other_menu.show_all(); other.set_submenu(Some(&other_menu)); menu.append(&other);

    let opt = MenuItem::with_label("选项(O)...");
    { let a = app.clone(); opt.connect_activate(move |_| { open_options(&a); }); }
    menu.append(&opt);

    // 帮助
    let help = MenuItem::with_label("帮助(H)");
    let help_menu = Menu::new();
    let doc = MenuItem::with_label("帮助文档");
    { let a = app.clone(); doc.connect_activate(move |_| { show_help(&a); }); }
    help_menu.append(&doc);
    let about = MenuItem::with_label("关于");
    { let a = app.clone(); about.connect_activate(move |_| { show_about(&a); }); }
    help_menu.append(&about);
    help_menu.show_all(); help.set_submenu(Some(&help_menu)); menu.append(&help);

    let quit = MenuItem::with_label("退出(X)");
    quit.connect_activate(|_| { save_cfg(&load_cfg()); gtk::main_quit(); });
    menu.append(&quit);
    menu.show_all();
    menu
}

fn build_menus(app: &Rc<App>) {
    for view in [&app.main_view, &app.task_view] {
        let a = app.clone();
        let win = view.win.clone();
        win.add_events(gdk::EventMask::BUTTON_PRESS_MASK);
        win.connect_button_press_event(move |_, ev| {
            if ev.button() == 3 {
                let menu = popup_menu_for(&a);
                menu.popup_at_pointer(Some(ev));
                return gtk::glib::Propagation::Stop;
            }
            gtk::glib::Propagation::Proceed
        });
    }
}

fn setup_drag(app: &Rc<App>, view: &SkinWindow, task_mode: bool) {
    let app_rc = app.clone();
    let drag = Rc::new(RefCell::new((0i32, 0i32, 0i32, 0i32)));
    let ds = drag.clone(); let app_b = app_rc.clone();
    view.win.add_events(gdk::EventMask::BUTTON_PRESS_MASK | gdk::EventMask::BUTTON1_MOTION_MASK | gdk::EventMask::BUTTON_RELEASE_MASK);
    view.win.connect_button_press_event(move |w, ev| {
        if ev.button() == 1 && !app_b.cfg.borrow().lock_pos {
            if let Some(win) = w.window() {
                let (x, y) = win.position();
                *ds.borrow_mut() = (x, y, ev.position().0 as i32, ev.position().1 as i32);
            }
        }
        gtk::glib::Propagation::Proceed
    });
    let a = app_rc.clone(); let ds2 = drag.clone();
    view.win.connect_motion_notify_event(move |w, ev| {
        if ev.state().contains(gdk::ModifierType::BUTTON1_MASK) && !a.cfg.borrow().lock_pos {
            let st = *ds2.borrow();
            let nx = st.0 + ev.position().0 as i32 - st.2;
            let ny = st.1 + ev.position().1 as i32 - st.3;
            w.move_(nx, ny);
        }
        gtk::glib::Propagation::Proceed
    });
    let a = app_rc.clone(); let ds3 = drag.clone();
    view.win.connect_button_release_event(move |w, ev| {
        if ev.button() == 1 {
            if let Some(win) = w.window() {
                let (x, y) = win.position();
                let mut c = a.cfg.borrow_mut();
                if task_mode { c.taskbar_x = Some(x); c.taskbar_y = Some(y); } else { c.main_x = Some(x); c.main_y = Some(y); }
                save_cfg(&c);
            }
        }
        gtk::glib::Propagation::Proceed
    });
    // 双击打开连接详情
    let a2 = app_rc.clone();
    view.win.connect_event(move |_, ev| {
        if ev.event_type() == gdk::EventType::DoubleButtonPress { a2.detail.show_all(); a2.detail.present(); }
        gtk::glib::Propagation::Proceed
    });
}

fn open_skin_dialog(app: &Rc<App>) {
    let dlg = dlg_window(Some(&app.main_view.win), "选择皮肤", 700, 520);
    let root = GBox::new(Orientation::Vertical, 8);
    root.set_margin_start(12); root.set_margin_end(12); root.set_margin_top(10); root.set_margin_bottom(10);
    dlg.add(&root);
    let scroll = ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>); scroll.set_policy(PolicyType::Never, PolicyType::Automatic);
    let list = GBox::new(Orientation::Vertical, 6); scroll.add(&list); root.pack_start(&scroll, true, true, 0);
    let cur = app.cfg.borrow().skin.clone();
    let mut group: Option<gtk::RadioButton> = None;
    let mut selected = cur.clone();
    let sel_rc = Rc::new(RefCell::new(selected.clone()));
    for (name, dir) in skin_dirs() {
        let row = GBox::new(Orientation::Horizontal, 10);
        let rb = gtk::RadioButton::with_label(&name);
        if let Some(g) = &group { rb.join_group(Some(g)); } else { group = Some(rb.clone()); }
        rb.set_active(name == cur);
        let nm = name.clone(); let sel2 = sel_rc.clone();
        rb.connect_toggled(move |b| { if b.is_active() { *sel2.borrow_mut() = nm.clone(); } });
        row.pack_start(&rb, false, false, 0);
        let img = gtk::Image::new();
        if let Some(p) = bg_path(&dir, true).or_else(|| bg_path(&dir, false)) {
            if let Ok(pb) = gtk::gdk_pixbuf::Pixbuf::from_file_at_scale(&p, 240, 56, true) { img.set_from_pixbuf(Some(&pb)); }
        }
        row.pack_start(&img, false, false, 0);
        let l = parse_skin(&dir);
        let info = Label::new(Some(&format!("{}×{}", l.width_l, l.height_l))); info.style_context().add_class("sub"); info.set_xalign(0.0);
        row.pack_end(&info, false, false, 4);
        list.pack_start(&row, false, false, 0);
    }
    let btns = GBox::new(Orientation::Horizontal, 8); btns.set_halign(Align::End);
    let cancel = Button::with_label("取消"); let ok = Button::with_label("确定"); ok.style_context().add_class("primary");
    btns.pack_start(&cancel, false, false, 0); btns.pack_start(&ok, false, false, 0);
    root.pack_start(&btns, false, false, 0);
    {
        let d = dlg.clone(); cancel.connect_clicked(move |_| { d.close(); });
    }
    let a = app.clone(); let s2 = sel_rc.clone();
    ok.connect_clicked(move |_| {
        a.cfg.borrow_mut().skin = s2.borrow().clone();
        save_cfg(&a.cfg.borrow());
        let c = a.cfg.borrow().clone(); a.apply_cfg(&c);
    });
    dlg.show_all();
}

fn open_options(app: &Rc<App>) {
    let cfg0 = app.cfg.borrow().clone();
    let dlg = dlg_window(Some(&app.main_view.win), "选项设置", 640, 620);
    let root = GBox::new(Orientation::Vertical, 8);
    root.set_margin_start(10); root.set_margin_end(10); root.set_margin_top(8); root.set_margin_bottom(10);
    dlg.add(&root);
    let nb = Notebook::new(); root.pack_start(&nb, true, true, 0);

    // ---------- 主窗口设置 ----------
    let main_tab = GBox::new(Orientation::Vertical, 8);
    let (font_frame, font_in) = group("颜色和字体");
    let r_font = hrow();
    r_font.pack_start(&Label::new(Some("字体：")), false, false, 0);
    let e_font = Entry::new(); e_font.set_text(&cfg0.font_family); e_font.set_width_chars(18); r_font.pack_start(&e_font, false, false, 0);
    r_font.pack_start(&Label::new(Some("字体大小：")), false, false, 0);
    let sp_size = SpinButton::with_range(8.0, 40.0, 1.0); sp_size.set_value(cfg0.text_height as f64); r_font.pack_start(&sp_size, false, false, 0);
    font_in.pack_start(&r_font, false, false, 0);
    let r_color = hrow();
    r_color.pack_start(&Label::new(Some("文本颜色：")), false, false, 0);
    let cb_color = ColorButton::new();
    if let Some(tc) = &cfg0.text_color { cb_color.set_rgba(&gdk::RGBA::new(1.0, 1.0, 1.0, 1.0)); let _ = tc; cb_color.set_title("选择文本颜色"); }
    r_color.pack_start(&cb_color, false, false, 0);
    let ck_each = CheckButton::with_label("指定每个项目的颜色"); ck_each.set_active(cfg0.specify_each_item_color); r_color.pack_start(&ck_each, false, false, 0);
    font_in.pack_start(&r_color, false, false, 0);
    let r_bg = hrow();
    r_bg.pack_start(&Label::new(Some("背景颜色：")), false, false, 0);
    let cb_bg = ColorButton::new(); r_bg.pack_start(&cb_bg, false, false, 0);
    let ck_trans = CheckButton::with_label("背景透明"); ck_trans.set_active(cfg0.transparent_bg); r_bg.pack_start(&ck_trans, false, false, 0);
    font_in.pack_start(&r_bg, false, false, 0);
    main_tab.pack_start(&font_frame, false, false, 0);

    let (disp_frame, disp_in) = group("显示设置");
    let r_disp1 = hrow();
    let ck_swap = CheckButton::with_label("交换上传和下载的位置"); ck_swap.set_active(cfg0.swap_up_down); r_disp1.pack_start(&ck_swap, false, false, 0);
    let ck_compact = CheckButton::with_label("网速显示简洁模式"); ck_compact.set_active(cfg0.compact_rate); r_disp1.pack_start(&ck_compact, false, false, 0);
    disp_in.pack_start(&r_disp1, false, false, 0);
    let r_disp2 = hrow();
    let ck_right = CheckButton::with_label("数值右对齐"); ck_right.set_active(cfg0.right_align); r_disp2.pack_start(&ck_right, false, false, 0);
    r_disp2.pack_start(&Label::new(Some("网速数据宽度：")), false, false, 0);
    let sp_width = SpinButton::with_range(1.0, 20.0, 1.0); sp_width.set_value(cfg0.rate_width as f64); r_disp2.pack_start(&sp_width, false, false, 0);
    r_disp2.pack_start(&Label::new(Some("字符")), false, false, 0);
    disp_in.pack_start(&r_disp2, false, false, 0);
    let r_disp3 = hrow();
    let ck_space = CheckButton::with_label("数值和单位用空格分隔"); ck_space.set_active(cfg0.space_unit); r_disp3.pack_start(&ck_space, false, false, 0);
    let ck_hor = CheckButton::with_label("水平排列"); ck_hor.set_active(cfg0.horizontal); r_disp3.pack_start(&ck_hor, false, false, 0);
    disp_in.pack_start(&r_disp3, false, false, 0);
    let r_disp4 = hrow();
    let ck_tip = CheckButton::with_label("显示鼠标提示"); ck_tip.set_active(cfg0.tooltip); r_disp4.pack_start(&ck_tip, false, false, 0);
    let ck_more = CheckButton::with_label("显示更多信息（CPU/内存）"); ck_more.set_active(cfg0.show_more); r_disp4.pack_start(&ck_more, false, false, 0);
    disp_in.pack_start(&r_disp4, false, false, 0);
    let r_items = hrow();
    for (label, key, active) in [("显示 CPU", "cpu", cfg0.show_cpu), ("显示内存", "mem", cfg0.show_mem), ("显示磁盘", "disk", cfg0.show_disk), ("显示温度", "temp", cfg0.show_temp), ("显示 GPU", "gpu", cfg0.show_gpu)] {
        let ck = CheckButton::with_label(label); ck.set_active(active); ck.set_widget_name(key); r_items.pack_start(&ck, false, false, 0);
    }
    disp_in.pack_start(&r_items, false, false, 0);
    main_tab.pack_start(&disp_frame, false, false, 0);

    let (unit_frame, unit_in) = group("单位设置");
    let r_u1 = hrow();
    let rb_b = gtk::RadioButton::with_label("B（字节）"); let rb_bit = gtk::RadioButton::with_label("b（比特）");
    rb_bit.join_group(Some(&rb_b)); if cfg0.unit_bit { rb_bit.set_active(true); } else { rb_b.set_active(true); }
    r_u1.pack_start(&Label::new(Some("网速单位：")), false, false, 0); r_u1.pack_start(&rb_b, false, false, 0); r_u1.pack_start(&rb_bit, false, false, 0);
    unit_in.pack_start(&r_u1, false, false, 0);
    let r_u2 = hrow();
    r_u2.pack_start(&Label::new(Some("单位选择：")), false, false, 0);
    let cmb_unit = ComboBoxText::new(); for u in ["auto", "KB", "MB"] { cmb_unit.append(Some(u), u); }
    cmb_unit.set_active_id(Some(match cfg0.unit_select.as_str() { "KB" | "MB" => cfg0.unit_select.as_str(), _ => "auto" }));
    r_u2.pack_start(&cmb_unit, false, false, 0);
    let ck_nounit = CheckButton::with_label("不显示网速单位"); ck_nounit.set_active(cfg0.no_unit); r_u2.pack_start(&ck_nounit, false, false, 0);
    unit_in.pack_start(&r_u2, false, false, 0);
    main_tab.pack_start(&unit_frame, false, false, 0);
    nb.append_page(&main_tab, Some(&Label::new(Some("主窗口设置"))));

    // ---------- 任务栏窗口设置 ----------
    let task_tab = GBox::new(Orientation::Vertical, 8);
    let (tf, ti) = group("任务栏窗口设置");
    let ck_tshow = CheckButton::with_label("显示任务栏窗口"); ck_tshow.set_active(cfg0.show_taskbar); ti.pack_start(&ck_tshow, false, false, 0);
    let r_ta = hrow();
    let ck_tcpu = CheckButton::with_label("任务栏窗口显示 CPU"); ck_tcpu.set_active(cfg0.taskbar_cpu); r_ta.pack_start(&ck_tcpu, false, false, 0);
    let ck_tmem = CheckButton::with_label("任务栏窗口显示内存"); ck_tmem.set_active(cfg0.taskbar_mem); r_ta.pack_start(&ck_tmem, false, false, 0);
    ti.pack_start(&r_ta, false, false, 0);
    let r_ta2 = hrow();
    r_ta2.pack_start(&Label::new(Some("任务栏窗口不透明度：")), false, false, 0);
    let sc_task = Scale::with_range(Orientation::Horizontal, 20.0, 100.0, 5.0); sc_task.set_value(cfg0.taskbar_opacity * 100.0); sc_task.set_size_request(200, -1);
    r_ta2.pack_start(&sc_task, false, false, 0);
    ti.pack_start(&r_ta2, false, false, 0);
    task_tab.pack_start(&tf, false, false, 0);
    nb.append_page(&task_tab, Some(&Label::new(Some("任务栏窗口设置"))));

    // ---------- 常规设置 ----------
    let gen_tab = GBox::new(Orientation::Vertical, 8);
    let (gf, gi) = group("常规设置");
    let r_g1 = hrow();
    r_g1.pack_start(&Label::new(Some("网络连接：")), false, false, 0);
    let cmb_if = ComboBoxText::new(); cmb_if.append(Some("auto"), "自动选择");
    for n in read_net().keys() { if n != "lo" { cmb_if.append(Some(n), n); } }
    cmb_if.set_active_id(Some(if cfg0.iface == "auto" { "auto" } else { cfg0.iface.as_str() }));
    r_g1.pack_start(&cmb_if, false, false, 0);
    r_g1.pack_start(&Label::new(Some("刷新间隔：")), false, false, 0);
    let cmb_itv = ComboBoxText::new(); for (id, t) in [("500", "0.5 秒"), ("1000", "1 秒"), ("2000", "2 秒"), ("5000", "5 秒")] { cmb_itv.append(Some(id), t); }
    cmb_itv.set_active_id(Some(match cfg0.interval_ms { 500 => "500", 2000 => "2000", 5000 => "5000", _ => "1000" }));
    r_g1.pack_start(&cmb_itv, false, false, 0);
    gi.pack_start(&r_g1, false, false, 0);
    for (label, key, act) in [("总是置顶", "top", cfg0.always_on_top), ("鼠标穿透", "penetrate", cfg0.mouse_penetrate), ("锁定窗口位置", "lock", cfg0.lock_pos), ("显示通知区域图标", "notify", cfg0.show_notify)] {
        let ck = CheckButton::with_label(label); ck.set_active(act); ck.set_widget_name(key); gi.pack_start(&ck, false, false, 0);
    }
    let r_g2 = hrow();
    r_g2.pack_start(&Label::new(Some("窗口不透明度：")), false, false, 0);
    let sc_op = Scale::with_range(Orientation::Horizontal, 20.0, 100.0, 5.0); sc_op.set_value(cfg0.opacity * 100.0); sc_op.set_size_request(220, -1);
    r_g2.pack_start(&sc_op, false, false, 0);
    gi.pack_start(&r_g2, false, false, 0);
    let r_g3 = hrow();
    let btn_skin = Button::with_label("更换皮肤..."); let btn_hist = Button::with_label("历史流量统计...");
    r_g3.pack_start(&btn_skin, false, false, 0); r_g3.pack_start(&btn_hist, false, false, 0);
    gi.pack_start(&r_g3, false, false, 0);
    let info = Label::new(Some("数据来源：/proc/net/dev、/proc/stat、/proc/meminfo、statvfs 与 /sys；皮肤来自 TrafficMonitor 原版 skin 目录。")); info.set_xalign(0.0); info.set_line_wrap(true); info.style_context().add_class("sub");
    gi.pack_start(&info, false, false, 4);
    gen_tab.pack_start(&gf, false, false, 0);
    nb.append_page(&gen_tab, Some(&Label::new(Some("常规设置"))));

    let btns = GBox::new(Orientation::Horizontal, 8); btns.set_halign(Align::End);
    let cancel = Button::with_label("取消"); let ok = Button::with_label("确定"); ok.style_context().add_class("primary");
    btns.pack_start(&cancel, false, false, 0); btns.pack_start(&ok, false, false, 0);
    root.pack_start(&btns, false, false, 0);

    { let d = dlg.clone(); cancel.connect_clicked(move |_| { d.close(); }); }
    { let a = app.clone(); let d = dlg.clone(); btn_skin.connect_clicked(move |_| { open_skin_dialog(&a); let _ = &d; }); }
    { let a = app.clone(); btn_hist.connect_clicked(move |_| { a.history_win.show_all(); a.history_win.present(); }); }

    let a = app.clone(); let dlg_ok = dlg.clone();
    ok.connect_clicked(move |_| {
        let mut c = a.cfg.borrow_mut().clone();
        c.font_family = e_font.text().to_string(); c.text_height = sp_size.value() as i32;
        let rgba = cb_color.rgba(); if rgba.alpha() > 0.0 { c.text_color = Some(format!("#{:02x}{:02x}{:02x}", (rgba.red() * 255.0) as u8, (rgba.green() * 255.0) as u8, (rgba.blue() * 255.0) as u8)); }
        if cfg0.text_color.is_none() && rgba.red() > 0.99 && rgba.green() > 0.99 && rgba.blue() > 0.99 { c.text_color = Some("#ffffff".into()); }
        c.specify_each_item_color = ck_each.is_active(); c.transparent_bg = ck_trans.is_active();
        c.swap_up_down = ck_swap.is_active(); c.compact_rate = ck_compact.is_active(); c.right_align = ck_right.is_active();
        c.rate_width = sp_width.value() as u32; c.space_unit = ck_space.is_active(); c.horizontal = ck_hor.is_active();
        c.tooltip = ck_tip.is_active(); c.show_more = ck_more.is_active();
        for ch in r_items.children() {
            if let Ok(ck) = ch.downcast::<CheckButton>() {
                let key = ck.widget_name().to_string();
                match key.as_str() { "cpu" => c.show_cpu = ck.is_active(), "mem" => c.show_mem = ck.is_active(), "disk" => c.show_disk = ck.is_active(), "temp" => c.show_temp = ck.is_active(), "gpu" => c.show_gpu = ck.is_active(), _ => {} }
            }
        }
        c.unit_bit = rb_bit.is_active(); c.unit_select = cmb_unit.active_id().map(|s| s.to_string()).unwrap_or_else(|| "auto".into()); c.no_unit = ck_nounit.is_active();
        c.show_taskbar = ck_tshow.is_active(); c.taskbar_cpu = ck_tcpu.is_active(); c.taskbar_mem = ck_tmem.is_active(); c.taskbar_opacity = sc_task.value() / 100.0;
        c.iface = cmb_if.active_id().map(|s| s.to_string()).unwrap_or_else(|| "auto".into());
        c.interval_ms = cmb_itv.active_id().and_then(|s| s.parse().ok()).unwrap_or(1000);
        for ch in gi.children() {
            if let Ok(ck) = ch.downcast::<CheckButton>() {
                let key = ck.widget_name().to_string();
                match key.as_str() { "top" => c.always_on_top = ck.is_active(), "penetrate" => c.mouse_penetrate = ck.is_active(), "lock" => c.lock_pos = ck.is_active(), "notify" => c.show_notify = ck.is_active(), _ => {} }
            }
        }
        c.opacity = sc_op.value() / 100.0;
        *a.cfg.borrow_mut() = c.clone();
        save_cfg(&c);
        a.apply_cfg(&c);
        // 刷新定时采样间隔：重启定时器通过重新设置（GTK 无法改已有 timeout，下一次由 apply_cfg 里启动的定时器读取）
        dlg_ok.close();
    });
    dlg.show_all();
}

fn show_plugins(app: &Rc<App>) {
    let dlg = dlg_window(Some(&app.main_view.win), "插件管理", 560, 360);
    let root = GBox::new(Orientation::Vertical, 8);
    root.set_margin_start(14); root.set_margin_end(14); root.set_margin_top(12); root.set_margin_bottom(12);
    dlg.add(&root);
    let t = Label::new(Some("插件管理")); t.set_xalign(0.0); t.style_context().add_class("title"); root.pack_start(&t, false, false, 0);
    let l = Label::new(Some("TrafficMonitor 原版通过 plugins/ 目录加载 DLL 插件（PluginDemo 提供示例）。\nLinux 原生版不加载 Windows DLL；皮肤与显示项已内置，可通过“其他功能 → 更换皮肤”管理。"));
    l.set_xalign(0.0); l.set_line_wrap(true); l.style_context().add_class("sub"); root.pack_start(&l, false, false, 0);
    let dir = data_root().join("plugins"); private_dir(&dir);
    let l2 = Label::new(Some(&format!("原生插件目录：{}（预留）", dir.display()))); l2.set_xalign(0.0); l2.set_line_wrap(true); l2.style_context().add_class("key"); root.pack_start(&l2, false, false, 0);
    let btn = Button::with_label("关闭"); btn.set_halign(Align::End); root.pack_end(&btn, false, false, 0);
    { let d = dlg.clone(); btn.connect_clicked(move |_| { d.close(); }); }
    dlg.show_all();
}
fn show_help(app: &Rc<App>) {
    let dlg = dlg_window(Some(&app.main_view.win), "帮助文档", 560, 420);
    let root = GBox::new(Orientation::Vertical, 8); root.set_margin_start(14); root.set_margin_end(14); root.set_margin_top(12); root.set_margin_bottom(12); dlg.add(&root);
    let text = "流量监控 2.0.0（TrafficMonitor 原生重写）\n\n• 悬浮窗显示上传/下载速度、CPU 与内存；右键菜单可切换显示项。\n• 任务栏窗口：右键选择“显示任务栏窗口”开启，可独立调节不透明度。\n• 鼠标穿透开启后窗口不再接收鼠标事件；可在右键菜单关闭（或选项设置）。\n• 更换皮肤：支持 TrafficMonitor 原版 skin.ini + background(_l).png 皮肤。\n• 连接详情：逐网卡实时速率与累计流量。\n• 历史流量统计：按天记录上传/下载与总量。\n• 选项设置：主窗口/任务栏窗口/常规设置，包含字体、颜色、单位、刷新间隔等。\n\n数据全部来自 Linux /proc 与 /sys，不联网、不加载网页。";
    let l = Label::new(Some(text)); l.set_xalign(0.0); l.set_valign(Align::Start); l.set_line_wrap(true); root.pack_start(&l, true, true, 0);
    let btn = Button::with_label("关闭"); btn.set_halign(Align::End); root.pack_end(&btn, false, false, 0);
    { let d = dlg.clone(); btn.connect_clicked(move |_| { d.close(); }); }
    dlg.show_all();
}
fn show_about(app: &Rc<App>) {
    let dlg = dlg_window(Some(&app.main_view.win), "关于", 440, 260);
    let root = GBox::new(Orientation::Vertical, 8); root.set_margin_start(16); root.set_margin_end(16); root.set_margin_top(14); root.set_margin_bottom(14); dlg.add(&root);
    let t = Label::new(Some("流量监控 TrafficMonitor")); t.set_xalign(0.0); t.style_context().add_class("title"); root.pack_start(&t, false, false, 0);
    let l = Label::new(Some(&format!("原生重写版 {}（纯 Rust + GTK3）\n依据 zhongyang219/TrafficMonitor 源码与皮肤资源实现。\n\n原项目：Windows 网速/CPU/内存悬浮窗（C++/MFC）。\n本软件：Linux 原生实现，不使用 Electron/WebView。", VERSION)));
    l.set_xalign(0.0); l.set_line_wrap(true); root.pack_start(&l, true, true, 0);
    let btn = Button::with_label("确定"); btn.set_halign(Align::End); root.pack_end(&btn, false, false, 0);
    { let d = dlg.clone(); btn.connect_clicked(move |_| { d.close(); }); }
    dlg.show_all();
}

fn run_once() {
    let cfg = load_cfg();
    let nets = read_net();
    let iface = pick_iface(&nets, &cfg.iface);
    let lc = read_cpu();
    std::thread::sleep(Duration::from_millis(500));
    let c = read_cpu(); let n2 = read_net();
    let cpu_pct = if c.total > lc.total { ((c.total - lc.total).saturating_sub(c.idle - lc.idle)) as f64 * 100.0 / (c.total - lc.total) as f64 } else { 0.0 };
    let (mt, ma) = read_mem(); let mem_pct = if mt > 0 { (mt - ma) as f64 * 100.0 / mt as f64 } else { 0.0 };
    let (b, a) = (nets.get(&iface).cloned().unwrap_or_default(), n2.get(&iface).cloned().unwrap_or_default());
    let (dt, da) = read_disk();
    println!("traffic-monitor-native {}\niface={} up={} down={} cpu={:.1}% mem={:.1}% disk_used={:.1}% temp={} gpu={}",
        VERSION, iface, fmt_rate(b.tx.saturating_sub(a.tx) as f64 * 2.0, &cfg), fmt_rate(b.rx.saturating_sub(a.rx) as f64 * 2.0, &cfg), cpu_pct, mem_pct,
        if dt > 0 { (dt - da) as f64 * 100.0 / dt as f64 } else { 0.0 }, read_temp().map(|t| format!("{:.1}C", t)).unwrap_or_else(|| "-".into()), read_gpu().map(|g| format!("{:.0}%", g)).unwrap_or_else(|| "-".into()));
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--version") { println!("traffic-monitor-native {}", VERSION); return; }
    if args.iter().any(|a| a == "--once") { run_once(); return; }
    if gtk::init().is_err() { eprintln!("无法初始化 GTK3（请检查 DISPLAY / WAYLAND_DISPLAY）"); std::process::exit(1); }
    let (app, _main_win) = build_ui();
    app.sample();
    let cfg = app.cfg.borrow().clone();
    if cfg.main_x.is_none() || cfg.main_y.is_none() {
        if let Some(mo) = gdk::Display::default().and_then(|d| d.primary_monitor()).or_else(|| gdk::Display::default().and_then(|d| d.monitor(0))) {
            let g = mo.geometry();
            app.main_view.win.move_(g.width() - 368, 40);
        } else { app.main_view.win.move_(900, 40); }
    }
    if cfg.taskbar_x.is_none() || cfg.taskbar_y.is_none() {
        if let Some(mo) = gdk::Display::default().and_then(|d| d.primary_monitor()).or_else(|| gdk::Display::default().and_then(|d| d.monitor(0))) {
            let g = mo.geometry();
            app.task_view.win.move_((g.width() - 370).max(0), g.height() - 90);
        } else { app.task_view.win.move_(700, 720); }
    }
    app.apply_cfg(&cfg);
    app.main_view.win.show_all();
    app.task_view.win.show_all();
    app.task_view.win.set_visible(cfg.show_taskbar);
    app.main_view.win.set_visible(cfg.show_main);
    app.detail.set_visible(false);
    { let a = app.clone(); app.task_view.win.connect_destroy(move |_| { a.history.borrow().save(); gtk::main_quit(); }); }
    // 定时刷新（按当前 interval_ms 动态调度）
    let a2 = app.clone();
    gtk::glib::timeout_add_local(Duration::from_millis(500), move || {
        a2.sample();
        gtk::glib::ControlFlow::Continue
    });
    gtk::main();
    app.history.borrow().save();
}
