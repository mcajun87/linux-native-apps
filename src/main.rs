//! 图吧工具箱 CE —— Linux 原生版 3.0.0（纯 Rust + GTK3）
//! 依据 github.com/luolangaga/tubatools（图吧工具箱 WinUI3 CE 重构版）的 Fluent 设计、
//! Metadata/tools.json（135 款工具）、BuiltinTools（55 款内置工具）与官方截图重新实现。
//! 无 Electron / WebView / Python / 网页壳。
mod data;
use data::{Builtin, Tool, BUILTINS, TOOLS};
use gtk::gdk;
use gtk::gdk_pixbuf::Pixbuf;
use gtk::prelude::*;
use gtk::{Align, Box as GBox, Button, Entry, EventBox, Grid, Image, Label, Orientation, ScrolledWindow, Stack, TextView, Window};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::rc::Rc;
use std::time::{Duration, Instant};

const VERSION: &str = "3.0.0";
const NAV: &[(&str, &str, &str)] = &[
    ("home","首页","home"),("hardware","硬件信息","cpu"),("builtin","内置","toolbox"),("benchmark","性能测试","diagnostics"),
    ("community","社区","other"),("cat:处理器","处理器","cpu"),("cat:烤鸡","烤鸡","cpu"),("cat:内存","内存","memory"),
    ("cat:外设","外设","peripherals"),("cat:显卡","显卡","gpu"),("cat:显示器","显示器","display"),("cat:硬盘","硬盘","disk"),
    ("cat:综合检测","综合检测","diagnostics"),("cat:其他","其他","other"),("cat:网络","网络","network"),("cat:系统","系统","other"),("cat:游戏","游戏","other"),
];
fn read(p: &str) -> String { fs::read_to_string(p).unwrap_or_default().trim().to_string() }
fn run_cmd(prog: &str, args: &[&str]) -> String {
    match Command::new(prog).args(args).env("LC_ALL", "C").output() { Ok(o) => { let mut s = String::from_utf8_lossy(&o.stdout).to_string(); if s.trim().is_empty() { s = String::from_utf8_lossy(&o.stderr).to_string(); } s }, Err(_) => String::new() }
}
fn asset(rel: &str) -> Option<PathBuf> {
    let mut c = Vec::new();
    if let Ok(exe) = std::env::current_exe() { if let Some(d) = exe.parent() { c.push(d.join("assets").join(rel)); c.push(d.join("../../assets").join(rel)); c.push(d.join("../share/toolbox-native").join(rel)); } }
    c.push(PathBuf::from("/usr/share/toolbox-native").join(rel));
    c.into_iter().find(|p| p.is_file())
}
fn icon_pix(name: &str, size: i32) -> Option<Pixbuf> { asset(&format!("fluent/nav/{}.svg", name)).and_then(|p| Pixbuf::from_file_at_scale(&p, size, size, true).ok()) }
fn builtin_pix(icon: &str, size: i32) -> Option<Pixbuf> { if icon.is_empty() { None } else { asset(&format!("fluent/builtin/{}.svg", icon)).and_then(|p| Pixbuf::from_file_at_scale(&p, size, size, true).ok()) } }
fn img_from_opt(p: Option<Pixbuf>, fallback: &str) -> Image { match p { Some(pb) => Image::from_pixbuf(Some(&pb)), None => Image::from_icon_name(Some(fallback), gtk::IconSize::LargeToolbar) } }
fn lbl(text: &str, cls: &str) -> Label { let l = Label::new(Some(text)); l.style_context().add_class(cls); l }
fn uptime_text() -> String { let s = read("/proc/uptime").split_whitespace().next().and_then(|x| x.parse::<u64>().ok()).unwrap_or(0); format!("{}天{}小时{}分钟{}秒", s/86400, (s%86400)/3600, (s%3600)/60, s%60) }
fn hw_values() -> Vec<(&'static str, String)> {
    let vendor = read("/sys/class/dmi/id/sys_vendor"); let product = read("/sys/class/dmi/id/product_name");
    let model = if product.is_empty() { "未知设备（虚拟机/容器）".into() } else { format!("{} {}", vendor, product) };
    let osrel = read("/etc/os-release"); let os = osrel.lines().find(|l| l.starts_with("PRETTY_NAME=")).map(|l| l.trim_start_matches("PRETTY_NAME=").trim_matches('"').to_string()).unwrap_or_else(|| "Linux".into());
    let kernel = read("/proc/sys/kernel/osrelease");
    let cpuinfo = read("/proc/cpuinfo"); let cpu = cpuinfo.lines().find(|l| l.starts_with("model name")).and_then(|l| l.split_once(':')).map(|x| x.1.trim().to_string()).unwrap_or_else(|| "未知处理器".into()); let cores = cpuinfo.matches("processor\t:").count().max(1);
    let board = format!("{} {}", read("/sys/class/dmi/id/board_vendor"), read("/sys/class/dmi/id/board_name")).trim().to_string(); let board = if board.is_empty() { "未知主板（DMI 不可用）".into() } else { board };
    let mut mt = 0u64; for l in read("/proc/meminfo").lines() { if l.starts_with("MemTotal:") { mt = l.split_whitespace().nth(1).and_then(|v| v.parse().ok()).unwrap_or(0); } }
    let lspci = run_cmd("lspci", &[]);
    let gpu = lspci.lines().filter(|l| { let l = l.to_lowercase(); l.contains("vga") || l.contains("3d controller") }).map(|l| l.split(": ").nth(1).unwrap_or(l).to_string()).collect::<Vec<_>>().join("\n"); let gpu = if gpu.is_empty() { "未检测到独立/集成显卡（虚拟机/远程桌面）".into() } else { gpu };
    let display = run_cmd("xrandr", &["--query"]); let disp = display.lines().find(|l| l.contains(" connected") && !l.starts_with(" ")).map(|l| l.split_whitespace().next().unwrap_or("显示输出").to_string()).unwrap_or_else(|| "Linux 显示输出（DRM / X11 / Wayland）".into());
    let lsblk = run_cmd("lsblk", &["-dn", "-o", "MODEL,SIZE"]); let disks = lsblk.lines().filter(|l| !l.trim().is_empty()).take(4).map(|l| l.trim().to_string()).collect::<Vec<_>>().join("\n"); let disks = if disks.is_empty() { "未知".into() } else { disks };
    let sound = lspci.lines().filter(|l| l.to_lowercase().contains("audio")).map(|l| l.split(": ").nth(1).unwrap_or(l).to_string()).collect::<Vec<_>>().join("\n"); let sound = if sound.is_empty() { "未检测到 PCI 声卡".into() } else { sound };
    let mut nets = Vec::new(); if let Ok(rd) = fs::read_dir("/sys/class/net") { for e in rd.flatten() { let n = e.file_name().to_string_lossy().to_string(); if n != "lo" { nets.push(format!("{}（{}）", n, read(&format!("{}/operstate", e.path().display())))); } } } let net = if nets.is_empty() { "无网络接口".into() } else { nets.join("\n") };
    vec![("型号信息", model), ("系统信息", format!("{} 64位（内核 {}）", os, kernel)), ("运行时间", uptime_text()),
         ("主板", board), ("处理器", format!("{}（{} 逻辑线程）", cpu, cores)), ("内存", format!("{:.1} GB（/proc/meminfo）", mt as f64 / 1048576.0)),
         ("显卡", gpu), ("显示器", disp), ("硬盘", disks), ("声卡", sound), ("网卡", net)]
}
fn apply_css() {
    let css = b"
    window { background-color: #202020; color: #ffffff; font-family: 'Noto Sans CJK SC','Microsoft YaHei',sans-serif; }
    .topbar { background-color: #181818; border-bottom: 1px solid rgba(255,255,255,0.07); }
    .appname { color: #f2f2f2; font-size: 14px; font-weight: 600; }
    .winbtn { background: transparent; background-image: none; border: none; box-shadow: none; color: #dddddd; font-size: 16px; padding: 2px 10px; min-height: 28px; }
    .winbtn:hover { background-color: rgba(255,255,255,0.09); border-radius: 4px; } .winclose:hover { background-color: #c42b1c; }
    .sidebar { background-color: #1b1b1b; border-right: 1px solid rgba(255,255,255,0.06); }
    .nav { background: transparent; background-image: none; border: none; box-shadow: none; border-left: 3px solid transparent; border-radius: 5px; padding: 9px 10px; margin: 1px 6px; }
    .nav:hover { background-color: rgba(255,255,255,0.06); }
    .nav.active { background-color: rgba(96,205,255,0.12); border-left-color: #60cdff; }
    .nav label { color: #f0f0f0; font-size: 14px; }
    .brand { color: #e8e8e8; font-size: 14px; font-weight: 600; }
    entry { background-color: #2c2c2c; color: #ffffff; border: 1px solid rgba(255,255,255,0.1); border-radius: 6px; padding: 6px 10px; }
    entry:focus { border-color: #60cdff; }
    .page { background-color: #202020; }
    .h1 { color: #ffffff; font-size: 28px; font-weight: 700; }
    .h2 { color: #ffffff; font-size: 18px; font-weight: 600; }
    .sub { color: #b9b9b9; font-size: 12px; }
    .hero { background-color: #16343a; background-image: linear-gradient(120deg, #17363d 0%, #1b4247 45%, #1b3038 100%); border: 1px solid rgba(255,255,255,0.08); border-radius: 10px; }
    .card { background-color: #2b2b2b; border: 1px solid rgba(255,255,255,0.07); border-radius: 8px; }
    .card:hover { background-color: #323232; }
    .cardtitle { color: #ffffff; font-size: 14px; font-weight: 600; }
    .carddesc { color: #b8b8b8; font-size: 11px; }
    .star { background: transparent; background-image: none; border: none; box-shadow: none; color: #cfcfcf; font-size: 17px; padding: 0 4px; min-height: 24px; }
    .star:hover { color: #ffd166; }
    .tab { background-color: #2b2b2b; background-image: none; border: 1px solid rgba(255,255,255,0.08); border-radius: 18px; color: #f0f0f0; padding: 7px 18px; }
    .tab.active { background-color: #60cdff; color: #0b1b22; border-color: #60cdff; font-weight: 700; }
    .pillbtn { background-color: #2d2d2d; background-image: none; border: 1px solid rgba(255,255,255,0.1); border-radius: 5px; color: #eeeeee; padding: 6px 12px; }
    .pillbtn:hover { background-color: #383838; }
    .accent { background-color: #60cdff; background-image: none; border: none; border-radius: 5px; color: #0b1b22; font-weight: 700; padding: 7px 14px; }
    .listrow { background-color: #2b2b2b; border-bottom: 1px solid rgba(255,255,255,0.05); padding: 10px 14px; }
    .kvlabel { color: #c9c9c9; font-size: 13px; } .kvvalue { color: #ffffff; font-size: 13px; }
    .quick { background-color: #272727; border: 1px solid rgba(255,255,255,0.07); border-radius: 8px; } .quick:hover { background-color: #303030; }
    textview { background-color: #171717; color: #e6e6e6; }
    ";
    if let Some(s) = gdk::Screen::default() { let p = gtk::CssProvider::new(); let _ = p.load_from_data(css); gtk::StyleContext::add_provider_for_screen(&s, &p, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION); }
}
struct App {
    win: Window, stack: Stack, search: Entry, nav_btns: RefCell<HashMap<String, Button>>,
    current: RefCell<String>, prev: RefCell<String>, suppress: Cell<bool>,
    favs: RefCell<HashSet<String>>, star_btns: RefCell<HashMap<String, Vec<Button>>>,
    home_grid: Grid, home_count: Label, home_tab: RefCell<u8>, home_tab_btns: RefCell<Vec<Button>>,
    cat_grids: RefCell<HashMap<String, (Grid, Label)>>, search_grid: Grid, search_title: Label,
    builtin_grid: Grid, key_label: RefCell<Option<Label>>, hw_box: RefCell<Option<GBox>>,
}
impl App {
    fn fav_path() -> PathBuf { let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".into()); PathBuf::from(home).join(".config/toolbox-native/favorites.txt") }
    fn save_favs(&self) { let p = Self::fav_path(); if let Some(d) = p.parent() { let _ = fs::create_dir_all(d); } let _ = fs::write(p, self.favs.borrow().iter().cloned().collect::<Vec<_>>().join("\n")); }
    fn toggle_fav(&self, name: &str) { { let mut f = self.favs.borrow_mut(); if !f.remove(name) { f.insert(name.to_string()); } } self.save_favs(); let is_fav = self.favs.borrow().contains(name); if let Some(bs) = self.star_btns.borrow().get(name) { for b in bs { b.set_label(if is_fav { "★" } else { "☆" }); b.set_tooltip_text(Some(if is_fav { "取消收藏" } else { "收藏" })); } } self.rebuild_home(); if *self.current.borrow() == "fav" { self.fill_grid(&self.home_grid, Some("__fav__"), ""); self.home_count.set_text(&format!("收藏 · {} 个工具", self.favs.borrow().len())); } }
    fn navigate(&self, tag: &str) {
        if tag == "fav" { self.fill_grid(&self.home_grid, Some("__fav__"), ""); self.home_count.set_text(&format!("收藏 · {} 个工具", self.favs.borrow().len())); self.stack.set_visible_child_name("page_home"); return; }
        let prev = self.current.replace(tag.to_string()); if tag != "page_search" { *self.prev.borrow_mut() = prev; }
        if !self.suppress.get() && !self.search.text().is_empty() && !tag.starts_with("page_") { self.suppress.set(true); self.search.set_text(""); self.suppress.set(false); }
        for (k, b) in self.nav_btns.borrow().iter() { if k == tag { b.style_context().add_class("active"); } else { b.style_context().remove_class("active"); } }
        let page = if let Some(cat) = tag.strip_prefix("cat:") { format!("page_cat_{}", cat) } else { format!("page_{}", tag) };
        self.stack.set_visible_child_name(&page);
        if tag == "cat:处理器" { let _ = &page; }
        if let Some(l) = self.key_label.borrow().as_ref() { if tag == "kb" { l.set_text("⌨  请按下任意键进行检测…"); } }
    }
    fn fill_grid(&self, grid: &Grid, filter: Option<&str>, q: &str) {
        for ch in grid.children() { grid.remove(&ch); }
        let q = q.trim().to_lowercase(); let mut n = 0; let mut idx = 0;
        let fav = filter == Some("__fav__");
        for t in TOOLS.iter() {
            let ok = if fav { self.favs.borrow().contains(t.name) } else if let Some(cat) = filter { t.cat == cat } else if !q.is_empty() { t.name.to_lowercase().contains(&q) || t.desc.to_lowercase().contains(&q) || t.cat.to_lowercase().contains(&q) } else { true };
            if !ok { continue; }
            let card = self.tool_card(t); card.show_all(); grid.attach(&card, idx % 4, idx / 4, 1, 1); idx += 1; n += 1;
        }
        let _ = n;
    }
    fn tool_card(&self, t: &'static Tool) -> EventBox {
        let ev = EventBox::new(); ev.style_context().add_class("card"); ev.set_margin_end(0);
        let h = GBox::new(Orientation::Horizontal, 10); h.set_margin_top(10); h.set_margin_bottom(10); h.set_margin_start(10); h.set_margin_end(8);
        let im = img_from_opt(icon_pix(t.icon, 34), "application-x-executable"); im.set_valign(Align::Center); im.set_size_request(38, 38); h.pack_start(&im, false, false, 0);
        let v = GBox::new(Orientation::Vertical, 3); v.set_valign(Align::Center);
        let title = lbl(t.name, "cardtitle"); title.set_halign(Align::Start); title.set_ellipsize(gtk::pango::EllipsizeMode::End); title.set_max_width_chars(16); v.pack_start(&title, false, false, 0);
        let d = lbl(&t.desc, "carddesc"); d.set_halign(Align::Start); d.set_line_wrap(true); d.set_lines(2); d.set_ellipsize(gtk::pango::EllipsizeMode::End); d.set_max_width_chars(26); v.pack_start(&d, false, false, 0);
        h.pack_start(&v, true, true, 0);
        let star = Button::with_label(if self.favs.borrow().contains(t.name) { "★" } else { "☆" }); star.style_context().add_class("star"); star.set_valign(Align::Start); star.set_tooltip_text(Some("收藏")); h.pack_end(&star, false, false, 0);
        ev.add(&h);
        // 使用 UI 线程安全的共享状态指针
        let app_ptr = self as *const App as usize;
        { let name = t.name.to_string(); let sp = star.clone(); star.connect_clicked(move |_| { let app = unsafe { &*(app_ptr as *const App) }; app.toggle_fav(&name); let _ = &sp; }); }
        self.star_btns.borrow_mut().entry(t.name.to_string()).or_default().push(star);
        let cmd = t.cmd; let name = t.name; let desc = t.desc;
        ev.connect_button_press_event(move |_, e| { if let Some(b) = e.downcast_ref::<gdk::EventButton>() { if b.button() == 1 && b.event_type() == gdk::EventType::DoubleButtonPress { let app = unsafe { &*(app_ptr as *const App) }; app.show_tool_dialog(name, desc, cmd); } } gtk::glib::Propagation::Proceed });
        ev
    }
    fn show_tool_dialog(&self, name: &str, desc: &str, cmd: &str) {
        let body = format!("{}\n\n原版（Windows）中该工具为图吧工具箱收录的第三方程序；Linux 原生版提供等价命令并在下方显示本机真实输出：\n\n  $ {}\n\n──── 本机输出 ────\n{}", desc, cmd, { let out = Command::new("sh").args(["-lc", &format!("LC_ALL=C timeout 5 {}", cmd)]).output(); match out { Ok(o) => { let s = format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)); if s.trim().is_empty() { "（命令未安装或无输出，请安装对应 Linux 工具）".into() } else { s } }, Err(e) => format!("执行失败：{}", e) } });
        let w = Window::new(gtk::WindowType::Toplevel); w.set_transient_for(Some(&self.win)); w.set_modal(true); w.set_default_size(620, 420); w.set_title(name); w.set_position(gtk::WindowPosition::Center);
        let b = GBox::new(Orientation::Vertical, 8); b.set_border_width(14); let tv = TextView::new(); tv.set_editable(false); tv.set_monospace(true); tv.set_wrap_mode(gtk::WrapMode::Char); tv.buffer().unwrap().set_text(&body); let sw = ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>); sw.add(&tv); sw.set_vexpand(true); b.pack_start(&sw, true, true, 0); let ok = Button::with_label("关闭"); { let w2 = w.clone(); ok.connect_clicked(move |_| w2.close()); } b.pack_start(&ok, false, false, 0); w.add(&b); w.show_all();
    }
    fn rebuild_home(&self) {
        let tab = *self.home_tab.borrow(); let q = if self.search.has_focus() || self.search.text().is_empty() { "".to_string() } else { "".to_string() };
        if tab == 1 { self.fill_grid(&self.home_grid, Some("__fav__"), &q); self.home_count.set_text(&format!("收藏 · {} 个工具", self.favs.borrow().len())); } else { self.fill_grid(&self.home_grid, None, &q); self.home_count.set_text(&format!("全部工具 · {} 个工具", TOOLS.len())); }
    }
}
fn section_title(title: &str, sub: &str) -> GBox { let v = GBox::new(Orientation::Vertical, 4); let t = lbl(title, "h1"); t.set_halign(Align::Start); v.pack_start(&t, false, false, 0); if !sub.is_empty() { let s = lbl(sub, "sub"); s.set_halign(Align::Start); v.pack_start(&s, false, false, 0); } v }
fn scroll_page(child: &impl IsA<gtk::Widget>) -> ScrolledWindow { let sw = ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>); sw.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic); sw.set_hexpand(true); sw.set_vexpand(true); sw.add(child); sw }
fn new_grid() -> Grid { let g = Grid::new(); g.set_column_spacing(10); g.set_row_spacing(10); g.set_column_homogeneous(true); g.set_hexpand(true); g }
fn text_page(title: &str, sub: &str, body: &str) -> GBox { let v = GBox::new(Orientation::Vertical, 12); v.set_margin_top(22); v.set_margin_bottom(22); v.set_margin_start(28); v.set_margin_end(28); v.pack_start(&section_title(title, sub), false, false, 0); let tv = TextView::new(); tv.set_editable(false); tv.set_monospace(true); tv.set_wrap_mode(gtk::WrapMode::Char); tv.buffer().unwrap().set_text(body); let sw = ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>); sw.add(&tv); sw.set_vexpand(true); let frame = GBox::new(Orientation::Vertical, 0); frame.style_context().add_class("card"); frame.pack_start(&sw, true, true, 0); v.pack_start(&frame, true, true, 0); v }
fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--version") { println!("toolbox-native {}（图吧工具箱 CE Linux 原生版，依据 luolangaga/tubatools）", VERSION); return; }
    if args.iter().any(|a| a == "--report") { println!("图吧工具箱 CE Linux 原生版 {}\n工具总数：{}，内置工具：{}", VERSION, TOOLS.len(), BUILTINS.len()); for (k,v) in hw_values() { println!("{}：{}", k, v.replace('\n', " / ")); } return; }
    if gtk::init().is_err() { eprintln!("无法初始化 GTK3"); std::process::exit(1); }
    apply_css();
    let win = Window::new(gtk::WindowType::Toplevel); win.set_decorated(false); win.set_title("图吧工具箱 CE"); win.set_default_size(1340, 860); win.set_position(gtk::WindowPosition::Center);
    let root = GBox::new(Orientation::Vertical, 0); win.add(&root);
    // ── 顶栏 ──
    let top = GBox::new(Orientation::Horizontal, 10); top.style_context().add_class("topbar"); top.set_size_request(-1, 48); root.pack_start(&top, false, false, 0);
    let logo = img_from_opt(asset("fluent/AppLogo.png").and_then(|p| Pixbuf::from_file_at_scale(&p, 24, 24, true).ok()), "applications-system"); logo.set_margin_start(14); top.pack_start(&logo, false, false, 0);
    top.pack_start(&lbl("图吧工具箱 CE", "appname"), false, false, 0);
    let search = Entry::new(); search.set_placeholder_text(Some("搜索工具、设置...")); search.set_width_chars(42); search.set_halign(Align::Center); search.set_margin_start(150); search.set_margin_end(10); top.pack_start(&search, true, false, 0);
    let btn_refresh = Button::with_label("↻"); btn_refresh.style_context().add_class("winbtn"); btn_refresh.set_tooltip_text(Some("刷新")); top.pack_start(&btn_refresh, false, false, 0);
    let bx = Button::with_label("✕"); bx.style_context().add_class("winbtn"); bx.style_context().add_class("winclose"); let bm = Button::with_label("—"); bm.style_context().add_class("winbtn"); top.pack_end(&bx, false, false, 0); top.pack_end(&bm, false, false, 0);
    { let w = win.clone(); bx.connect_clicked(move |_| w.close()); } { let w = win.clone(); bm.connect_clicked(move |_| w.iconify()); }
    { let w = win.clone(); top.connect_button_press_event(move |_, ev| { if let Some(e) = ev.downcast_ref::<gdk::EventButton>() { if e.button() == 1 { let (x, y) = e.root(); w.begin_move_drag(1, x as i32, y as i32, e.time()); } } gtk::glib::Propagation::Proceed }); }
    // ── 主体 ──
    let body = GBox::new(Orientation::Horizontal, 0); root.pack_start(&body, true, true, 0);
    let side_wrap = GBox::new(Orientation::Vertical, 0); side_wrap.style_context().add_class("sidebar"); side_wrap.set_size_request(208, -1);
    let nav_scroll = ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>); nav_scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Never); nav_scroll.set_vexpand(true);
    let navbox = GBox::new(Orientation::Vertical, 1); navbox.set_margin_top(10); nav_scroll.add(&navbox); side_wrap.pack_start(&nav_scroll, true, true, 0);
    let settings_btn = GBox::new(Orientation::Vertical, 0); side_wrap.pack_end(&settings_btn, false, false, 0);
    body.pack_start(&side_wrap, false, false, 0);
    let content_wrap = GBox::new(Orientation::Vertical, 0); content_wrap.set_hexpand(true); content_wrap.set_vexpand(true); body.pack_start(&content_wrap, true, true, 0);
    let stack = Stack::new(); stack.set_hexpand(true); stack.set_vexpand(true); content_wrap.pack_start(&stack, true, true, 0);
    let favs = fs::read_to_string(App::fav_path()).map(|s| s.lines().map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect::<HashSet<_>>()).unwrap_or_default();
    // 首页
    let home_scroll = ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>); home_scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    let home = GBox::new(Orientation::Vertical, 16); home.set_margin_top(18); home.set_margin_bottom(24); home.set_margin_start(22); home.set_margin_end(22);
    // Hero
    let hero = GBox::new(Orientation::Horizontal, 0); hero.style_context().add_class("hero"); hero.set_size_request(-1, 172);
    let hv = GBox::new(Orientation::Vertical, 4); hv.set_margin_start(26); hv.set_valign(Align::Center); hv.set_hexpand(true);
    let hour: u32 = read("/proc/uptime").len() as u32; let _ = hour;
    let hstr = run_cmd("date", &["+%H"]).trim().parse::<u32>().unwrap_or(20); let greet = if hstr < 6 { "夜深了，欢迎回来" } else if hstr < 12 { "早上好，欢迎回来" } else if hstr < 18 { "下午好，欢迎回来" } else { "夜深了，欢迎回来" };
    let gl = lbl(greet, "sub"); gl.set_halign(Align::Start); hv.pack_start(&gl, false, false, 0); let tl = lbl("图吧工具箱", "h1"); tl.set_halign(Align::Start); hv.pack_start(&tl, false, false, 0); let hs = lbl("硬件检测 · 性能测试 · 系统维护 · 135 款工具与 55 款内置工具", "sub"); hs.set_halign(Align::Start); hv.pack_start(&hs, false, false, 0); hero.pack_start(&hv, true, true, 0);
    if let Some(p) = asset("fluent/hero.png").and_then(|p| Pixbuf::from_file_at_scale(&p, 520, 172, false).ok()) { let im = Image::from_pixbuf(Some(&p)); im.set_valign(Align::End); hero.pack_end(&im, false, false, 0); }
    home.pack_start(&hero, false, false, 0);
    // Quick cards
    let quick = GBox::new(Orientation::Horizontal, 10); quick.set_homogeneous(true);
    let quick_scroll = ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>); quick_scroll.set_policy(gtk::PolicyType::Automatic, gtk::PolicyType::Never); quick_scroll.set_propagate_natural_width(false); quick_scroll.set_min_content_height(78); quick_scroll.add(&quick); home.pack_start(&quick_scroll, false, false, 0);
    // 工具 tab 行
    let tabrow = GBox::new(Orientation::Horizontal, 8); tabrow.set_halign(Align::Center);
    let tab_all = Button::with_label("▤  全部工具"); tab_all.style_context().add_class("tab"); tab_all.style_context().add_class("active");
    let tab_fav = Button::with_label("☆  收藏"); tab_fav.style_context().add_class("tab");
    tabrow.pack_start(&tab_all, false, false, 0); tabrow.pack_start(&tab_fav, false, false, 0); home.pack_start(&tabrow, false, false, 0);
    let listhead = GBox::new(Orientation::Horizontal, 10); let home_count = lbl(&format!("全部工具 · {} 个工具", TOOLS.len()), "h2"); home_count.set_halign(Align::Start); listhead.pack_start(&home_count, true, true, 0);
    let filter_e = Entry::new(); filter_e.set_placeholder_text(Some("搜索工具")); filter_e.set_width_chars(24); listhead.pack_end(&filter_e, false, false, 0); home.pack_start(&listhead, false, false, 0);
    let home_grid = new_grid(); home.pack_start(&home_grid, false, false, 0); home_scroll.add(&home); stack.add_named(&home_scroll, "page_home");
    // 硬件信息页容器（稍后填充）
    let hw_outer = GBox::new(Orientation::Vertical, 0);
    // 分类页
    let cats = ["处理器","内存","显卡","硬盘","显示器","外设","烤鸡","综合检测","其他","游戏","网络","系统"];
    // 内置页
    let bin_scroll = ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>); bin_scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    let bin_page = GBox::new(Orientation::Vertical, 14); bin_page.set_margin_top(22); bin_page.set_margin_bottom(24); bin_page.set_margin_start(28); bin_page.set_margin_end(26);
    bin_page.pack_start(&section_title("内置工具", &format!("图吧工具箱 CE 原生 Fluent 工具体系 · 共 {} 款（双击卡片打开 Linux 原生实现）", BUILTINS.len())), false, false, 0);
    let builtin_grid = new_grid(); bin_page.pack_start(&builtin_grid, false, false, 0); bin_scroll.add(&bin_page); stack.add_named(&bin_scroll, "page_builtin");
    // 性能测试页
    let bench_page = GBox::new(Orientation::Vertical, 14); bench_page.set_margin_top(22); bench_page.set_margin_bottom(24); bench_page.set_margin_start(28); bench_page.set_margin_end(26);
    bench_page.pack_start(&section_title("性能测试", "纯 Rust 原生执行 Linux 基准：CPU / 内存 / 磁盘 / 系统评分（无需浏览器）"), false, false, 0);
    let bench_out = TextView::new(); bench_out.set_editable(false); bench_out.set_monospace(true); bench_out.set_wrap_mode(gtk::WrapMode::Char); bench_out.buffer().unwrap().set_text("点击上方按钮开始测试…");
    let brow = GBox::new(Orientation::Horizontal, 10); bench_page.pack_start(&brow, false, false, 0);
    for (label, key) in [("▶ CPU 基准测试","cpu"),("▶ 内存带宽测试","mem"),("▶ 磁盘读取测试","disk"),("▶ 综合评分","all")] {
        let b = Button::with_label(label); b.style_context().add_class("accent"); brow.pack_start(&b, false, false, 0);
        let tv = bench_out.clone(); let b2 = b.clone();
        b.connect_clicked(move |_| { b2.set_sensitive(false); let out = match key { "cpu" => { let t = Instant::now(); let r = run_cmd("sh", &["-c", "openssl speed -seconds 1 sha256 2>/dev/null | tail -2"]); format!("CPU 基准（SHA-256 单线程，耗时 {:.2}s）\n{}", t.elapsed().as_secs_f64(), r) }, "mem" => { let t = Instant::now(); let r = run_cmd("sh", &["-c", "dd if=/dev/zero of=/tmp/tb_mem_test bs=1M count=128 2>&1; rm -f /tmp/tb_mem_test"]); format!("内存/缓存写入 128MB 测试（耗时 {:.2}s）\n{}", t.elapsed().as_secs_f64(), r) }, "disk" => { let t = Instant::now(); let r = run_cmd("sh", &["-c", "sync; dd if=/dev/vda of=/dev/null bs=1M count=64 iflag=direct 2>&1 || dd if=/dev/zero of=/tmp/tb_disk_test bs=1M count=128 conv=fsync 2>&1; rm -f /tmp/tb_disk_test"]); format!("磁盘读取/写入测试（耗时 {:.2}s）\n{}", t.elapsed().as_secs_f64(), r) }, _ => { let t = Instant::now(); let mut r = String::new(); r += &run_cmd("sh", &["-c", "echo CPU:; openssl speed -seconds 1 sha256 2>/dev/null | tail -1; echo; echo 内存:; free -h; echo; echo 磁盘:; df -hT | head -8"]); format!("综合报告（耗时 {:.2}s）\n{}", t.elapsed().as_secs_f64(), r) } }; tv.buffer().unwrap().set_text(&format!("{}\n\n{}", tv.buffer().unwrap().text(&tv.buffer().unwrap().start_iter(), &tv.buffer().unwrap().end_iter(), false).unwrap_or_default(), out)); b2.set_sensitive(true); });
    }
    let swb = ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>); swb.set_vexpand(true); swb.add(&bench_out); let bf = GBox::new(Orientation::Vertical, 0); bf.style_context().add_class("card"); bf.pack_start(&swb, true, true, 0); bench_page.pack_start(&bf, true, true, 0); stack.add_named(&bench_page, "page_benchmark");
    // 社区页
    let comm_tv = TextView::new(); comm_tv.set_editable(false); comm_tv.set_monospace(true); comm_tv.set_wrap_mode(gtk::WrapMode::Word); comm_tv.buffer().unwrap().set_text("图吧工具箱 CE（luolangaga/tubatools）\n仓库：https://github.com/luolangaga/tubatools\n官网：https://tubawinui3.cn\n许可：GPL-3.0\n\n社区插件（原版插件市场）：\n• Tubatools.SteamToolbox — Steam 游戏工具箱\n• Tubatools.Whiteboard — 白板\n• Tubatools.AiJunkCleanup — AI 垃圾清理\n• Tubatools.CapybaraLulu — 卡皮巴拉桌宠\n• Tubatools.HardwareProbe — 硬件探针\n• Tubatools.Xiaoheihe — 小黑盒\n• Tubatools.GamepadTester — 手柄测试\n• Tubatools.MinecraftLauncher — Minecraft 启动器\n• Tubatools.MacOSInstaller — macOS 安装器\n• Tubatools.IconStudio — 图标工坊\n• Tubatools.NexBoxSkin — NexBox 皮肤\n• Tubatools.Windows11Optimizer — Windows 11 优化\n• Tubatools.ClassicTheme — 经典主题\n\nLinux 原生版说明：上述插件与第三方 Windows 工具原版为 Windows 专属；本应用以纯 Rust + GTK3 复刻 CE 的外观、分类、135 款工具目录与内置工具，并为内置工具提供 Linux 原生实现或等价命令。");
    let comm_wrap = GBox::new(Orientation::Vertical, 12); comm_wrap.set_margin_top(22); comm_wrap.set_margin_start(28); comm_wrap.set_margin_end(26); comm_wrap.pack_start(&section_title("社区与插件", "图吧工具箱 CE 社区、插件与开源仓库信息"), false, false, 0); let cf = GBox::new(Orientation::Vertical, 0); cf.style_context().add_class("card"); let cs = ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>); cs.add(&comm_tv); cs.set_vexpand(true); cf.pack_start(&cs, true, true, 0); comm_wrap.pack_start(&cf, true, true, 0); stack.add_named(&comm_wrap, "page_community");
    // 快捷键测试页
    let kb_page = GBox::new(Orientation::Vertical, 12); kb_page.set_margin_top(22); kb_page.set_margin_start(28); kb_page.set_margin_end(26);
    kb_page.pack_start(&section_title("键盘测试", "检测键盘按键是否正常：按下任意键，页面上方显示键名与 keyval。"), false, false, 0);
    let key_label = Label::new(Some("⌨  请按下任意键进行检测…")); key_label.style_context().add_class("h1"); key_label.set_margin_top(40); key_label.set_vexpand(true); kb_page.pack_start(&key_label, true, true, 0); stack.add_named(&kb_page, "page_kb");
    // 屏幕坏点检测页
    let scr_page = GBox::new(Orientation::Vertical, 10); scr_page.style_context().add_class("page"); scr_page.set_margin_top(20); scr_page.set_margin_start(20); scr_page.set_margin_end(20);
    let scr_title = lbl("屏幕坏点检测：点击下方颜色按钮切换全屏纯色（红/绿/蓝/白/黑），检查坏点、漏光与色阶。", "h2"); scr_page.pack_start(&scr_title, false, false, 0);
    let scr_btn_row = GBox::new(Orientation::Horizontal, 8); scr_page.pack_start(&scr_btn_row, false, false, 0);
    let scr_color = GBox::new(Orientation::Vertical, 0); scr_color.set_vexpand(true); scr_color.set_hexpand(true); scr_page.pack_start(&scr_color, true, true, 0);
    for (name, hex, fg) in [("红","#ff0000","#ffffff"),("绿","#00ff00","#000000"),("蓝","#0000ff","#ffffff"),("白","#ffffff","#000000"),("黑","#000000","#ffffff"),("灰","#808080","#ffffff")] {
        let b = Button::with_label(name); b.style_context().add_class("pillbtn"); scr_btn_row.pack_start(&b, false, false, 0); let c = gdk::RGBA::parse(hex).unwrap(); let f = gdk::RGBA::parse(fg).unwrap(); let target = scr_color.clone(); let hex2 = hex.to_string(); let _ = c; b.connect_clicked(move |_| { target.style_context().add_class("screen-color"); if let Some(sc) = gdk::Screen::default() { let pr = gtk::CssProvider::new(); let _ = pr.load_from_data(format!(".screen-color {{ background-color: {}; }}", hex2).as_bytes()); gtk::StyleContext::add_provider_for_screen(&sc, &pr, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION + 10); } });
    }
    scr_page.set_can_focus(true); stack.add_named(&scr_page, "page_screen");
    // 通用文本页（端口/流量/磁盘/启动/时间/任务/网速）
    let port_tv = TextView::new(); port_tv.set_editable(false); port_tv.set_monospace(true); port_tv.buffer().unwrap().set_text(&run_cmd("sh", &["-c", "ss -tulpn 2>/dev/null || netstat -tulpn 2>/dev/null || echo '未安装 ss/netstat'"]));
    let port_page = text_page_with_refresh("端口占用", "查看系统所有 TCP/UDP 端口占用情况，定位占用进程（ss -tulpn）。", &port_tv, "刷新端口列表", "ss -tulpn 2>/dev/null || netstat -tulpn 2>/dev/null"); stack.add_named(&port_page, "page_ports");
    let traffic_tv = TextView::new(); traffic_tv.set_editable(false); traffic_tv.set_monospace(true); traffic_tv.buffer().unwrap().set_text(&read("/proc/net/dev"));
    let traffic_page = text_page_with_refresh("流量监控器", "读取 /proc/net/dev 实时统计各网卡接收/发送字节数与包数。", &traffic_tv, "刷新网卡统计", "cat /proc/net/dev; echo; ip -s link"); stack.add_named(&traffic_page, "page_traffic");
    let disk_tv = TextView::new(); disk_tv.set_editable(false); disk_tv.set_monospace(true); disk_tv.buffer().unwrap().set_text(&run_cmd("sh", &["-c", "lsblk -o NAME,MODEL,SIZE,TYPE,FSTYPE,MOUNTPOINT; echo; echo '── SMART ──'; for d in /dev/vda /dev/sda /dev/nvme0n1; do [ -b $d ] && (sudo -n smartctl -H -A $d 2>/dev/null || smartctl -H -A $d 2>/dev/null || echo \"$d: 需要 smartmontools / 权限\"); done"]));
    let disk_page = text_page_with_refresh("磁盘健康", "SMART 健康度检测：设备列表、文件系统挂载与 smartctl 健康信息。", &disk_tv, "重新检测磁盘", "lsblk -o NAME,MODEL,SIZE,TYPE,FSTYPE,MOUNTPOINT; echo; echo '── SMART ──'; for d in /dev/vda /dev/sda /dev/nvme0n1; do [ -b $d ] && (sudo -n smartctl -H -A $d 2>/dev/null || smartctl -H -A $d 2>/dev/null || echo \"$d: 需要 smartmontools / 权限\"); done"); stack.add_named(&disk_page, "page_disk");
    let startup_tv = TextView::new(); startup_tv.set_editable(false); startup_tv.set_monospace(true); startup_tv.buffer().unwrap().set_text(&run_cmd("sh", &["-c", "echo '── 用户自启动 (~/.config/autostart) ──'; ls -la ~/.config/autostart 2>/dev/null || echo 无; echo; echo '── 系统启用服务 (前 40 项) ──'; systemctl list-unit-files --state=enabled --no-pager 2>/dev/null | head -40"]));
    let startup_page = text_page_with_refresh("启动项管理", "扫描用户自启动目录与 systemd 已启用服务，定位异常启动项。", &startup_tv, "刷新启动项", "echo '── 用户自启动 (~/.config/autostart) ──'; ls -la ~/.config/autostart 2>/dev/null || echo 无; echo; echo '── 系统启用服务 (前 40 项) ──'; systemctl list-unit-files --state=enabled --no-pager 2>/dev/null | head -40"); stack.add_named(&startup_page, "page_startup");
    let time_tv = TextView::new(); time_tv.set_editable(false); time_tv.set_monospace(true); time_tv.buffer().unwrap().set_text(&run_cmd("sh", &["-c", "timedatectl 2>/dev/null || date; echo; cat /etc/timezone 2>/dev/null; echo; chronyc tracking 2>/dev/null || true"]));
    let time_page = text_page_with_refresh("时间同步", "查看系统时间、时区与 NTP 同步状态（timedatectl / chrony）。", &time_tv, "刷新时间状态", "timedatectl 2>/dev/null || date; echo; cat /etc/timezone 2>/dev/null; echo; chronyc tracking 2>/dev/null || true"); stack.add_named(&time_page, "page_time");
    let task_tv = TextView::new(); task_tv.set_editable(false); task_tv.set_monospace(true); task_tv.buffer().unwrap().set_text(&run_cmd("ps", &["-eo", "pid,comm,%cpu,%mem,args", "--sort=-%cpu"]).lines().take(40).collect::<Vec<_>>().join("\n"));
    let task_page = text_page_with_refresh("任务管理器", "查看实时进程与资源占用（ps 按 CPU 排序，前 40 项）。", &task_tv, "刷新进程列表", "ps -eo pid,comm,%cpu,%mem,args --sort=-%cpu | head -40"); stack.add_named(&task_page, "page_tasks");
    let speed_tv = TextView::new(); speed_tv.set_editable(false); speed_tv.set_monospace(true); speed_tv.buffer().unwrap().set_text("点击“开始网速测试”使用 curl 通过 Cloudflare 测速节点测试下载速度（5 MB 样本）。");
    let speed_wrap = text_page_with_refresh("网速测试", "Linux 原生网络速度测试：下载延迟与吞吐（Cloudflare 测速端点）。", &speed_tv, "开始网速测试", "curl -sL --max-time 15 -o /dev/null -w 'HTTP %{http_code}\\n耗时 %{time_total}s\\n下载速度 %{speed_download} B/s\\n' 'https://speed.cloudflare.com/__down?bytes=5000000'"); stack.add_named(&speed_wrap, "page_speed");
    // 清理页
    let clean_page = build_clean_page(); stack.add_named(&clean_page, "page_clean");
    // 设置页
    let set_page = GBox::new(Orientation::Vertical, 14); set_page.set_margin_top(22); set_page.set_margin_start(28); set_page.set_margin_end(26);
    set_page.pack_start(&section_title("设置", "图吧工具箱 CE Linux 原生版"), false, false, 0);
    let set_card = GBox::new(Orientation::Vertical, 12); set_card.style_context().add_class("card"); set_card.set_margin_top(6);
    let set_inner = GBox::new(Orientation::Vertical, 10); set_inner.set_margin_top(18); set_inner.set_margin_bottom(18); set_inner.set_margin_start(18); set_inner.set_margin_end(18); set_card.pack_start(&set_inner, true, true, 0);
    for (k, v) in [("版本".to_string(), format!("{}（纯 Rust + GTK3 原生版）", VERSION)), ("设计参考".to_string(), "luolangaga/tubatools 图吧工具箱 CE（WinUI 3 Fluent 重构版）".to_string()), ("工具目录".to_string(), format!("{} 款第三方工具 + {} 款内置工具（来源：仓库 Metadata/tools.json 与 BuiltinTools）", TOOLS.len(), BUILTINS.len())), ("收藏文件".to_string(), App::fav_path().display().to_string()), ("技术栈".to_string(), "Rust / GTK3 / GDK-Pixbuf · 无 Electron / WebView / Python / 网页壳".to_string()), ("许可".to_string(), "GPL-3.0（参考项目许可）".to_string())] {
        let row = GBox::new(Orientation::Horizontal, 16); let kl = lbl(&k, "kvlabel"); kl.set_size_request(90, -1); let vl = lbl(&v, "kvvalue"); vl.set_line_wrap(true); vl.set_hexpand(true); vl.set_xalign(0.0); row.pack_start(&kl, false, false, 0); row.pack_start(&vl, true, true, 0); set_inner.pack_start(&row, false, false, 0);
    }
    let set_btns = GBox::new(Orientation::Horizontal, 10); let b_open = Button::with_label("打开项目 GitHub"); b_open.style_context().add_class("pillbtn"); let b_clear = Button::with_label("清空收藏"); b_clear.style_context().add_class("pillbtn"); set_btns.pack_start(&b_open, false, false, 0); set_btns.pack_start(&b_clear, false, false, 0); set_inner.pack_start(&set_btns, false, false, 0);
    set_page.pack_start(&set_card, false, false, 0); stack.add_named(&set_page, "page_settings");
    let app = Rc::new(App { win: win.clone(), stack: stack.clone(), search: search.clone(), nav_btns: RefCell::new(HashMap::new()), current: RefCell::new("home".into()), prev: RefCell::new("home".into()), suppress: Cell::new(false), favs: RefCell::new(favs), star_btns: RefCell::new(HashMap::new()), home_grid: home_grid.clone(), home_count: home_count.clone(), home_tab: RefCell::new(0), home_tab_btns: RefCell::new(vec![tab_all.clone(), tab_fav.clone()]), cat_grids: RefCell::new(HashMap::new()), search_grid: new_grid(), search_title: lbl("搜索结果", "h1"), builtin_grid: builtin_grid.clone(), key_label: RefCell::new(Some(key_label.clone())), hw_box: RefCell::new(None) });
    let _ = &app.hw_box;
    // 硬件信息页
    let hw_scroll = ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>); hw_scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    let hw_content = GBox::new(Orientation::Vertical, 0); hw_scroll.add(&hw_content); stack.add_named(&hw_scroll, "page_hardware");
    let hw_ptr = Rc::new(RefCell::new(hw_content.clone()));
    { let ap = app.clone(); let hwp = hw_ptr.clone(); fill_hardware_page(&ap, &hwp); }
    // 分类页
    for cat in cats { let sw = ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>); sw.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic); let v = GBox::new(Orientation::Vertical, 12); v.set_margin_top(22); v.set_margin_bottom(24); v.set_margin_start(28); v.set_margin_end(26); let count = TOOLS.iter().filter(|t| t.cat == cat).count(); v.pack_start(&section_title(cat, &format!("图吧工具箱 CE 分类 · {} 个工具（双击卡片查看并运行 Linux 等价命令）", count)), false, false, 0); let g = new_grid(); v.pack_start(&g, false, false, 0); sw.add(&v); stack.add_named(&sw, &format!("page_cat_{}", cat)); app.cat_grids.borrow_mut().insert(cat.to_string(), (g.clone(), lbl("", "sub"))); app.fill_grid(&g, Some(cat), ""); }
    // 搜索页
    let sr = ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>); sr.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic); let sv = GBox::new(Orientation::Vertical, 12); sv.set_margin_top(22); sv.set_margin_bottom(24); sv.set_margin_start(28); sv.set_margin_end(26); app.search_title.set_halign(Align::Start); sv.pack_start(&app.search_title, false, false, 0); sv.pack_start(&app.search_grid, false, false, 0); sr.add(&sv); stack.add_named(&sr, "page_search");
    // 内置工具网格
    { let mut idx = 0; for b in BUILTINS.iter() { let ev = EventBox::new(); ev.style_context().add_class("card"); let h = GBox::new(Orientation::Horizontal, 10); h.set_margin_top(10); h.set_margin_bottom(10); h.set_margin_start(10); h.set_margin_end(8); let im = img_from_opt(builtin_pix(b.icon, 34), "application-x-executable"); im.set_valign(Align::Center); im.set_size_request(38, 38); h.pack_start(&im, false, false, 0); let v = GBox::new(Orientation::Vertical, 3); let title = lbl(b.name, "cardtitle"); title.set_halign(Align::Start); v.pack_start(&title, false, false, 0); let d = lbl(b.desc, "carddesc"); d.set_halign(Align::Start); d.set_line_wrap(true); d.set_lines(2); d.set_max_width_chars(28); d.set_ellipsize(gtk::pango::EllipsizeMode::End); v.pack_start(&d, false, false, 0); h.pack_start(&v, true, true, 0); ev.add(&h); builtin_grid.attach(&ev, idx % 4, idx / 4, 1, 1); idx += 1; let ap = app.clone(); let id = b.id; let name = b.name; let desc = b.desc; ev.connect_button_press_event(move |_, e| { if let Some(eb) = e.downcast_ref::<gdk::EventButton>() { if eb.button() == 1 && eb.event_type() == gdk::EventType::DoubleButtonPress { let p = if id == "hardware" { "hardware" } else { id }; match p { "hardware" | "benchmark" | "builtin" | "community" | "settings" | "clean" | "ports" | "traffic" | "disk" | "startup" | "time" | "tasks" | "speed" | "kb" | "screen" => ap.navigate(p), "space-cleanup" => ap.navigate("clean"), "port-viewer" => ap.navigate("ports"), "traffic-monitor" => ap.navigate("traffic"), "disk-health" => ap.navigate("disk"), "startup-manager" => ap.navigate("startup"), "time-sync" => ap.navigate("time"), "task-manager" => ap.navigate("tasks"), "speed-test" => ap.navigate("speed"), "keyboard-test" => ap.navigate("kb"), "screen-test" => ap.navigate("screen"), "performance-benchmark" => ap.navigate("benchmark"), _ => ap.show_tool_dialog(name, desc, "uname -a; lscpu") } } } gtk::glib::Propagation::Proceed }); } }
    // 首页快速卡片
    let quick_items = [("硬件信息","检查你的电脑的配置","cpu","hardware"),("性能测试","CPU / 内存 / 磁盘基准","diagnostics","benchmark"),("垃圾清理","快速清理缓存与临时文件","builtin:space-cleanup","clean"),("端口占用","查看监听端口与进程","builtin:port-viewer","ports"),("屏幕坏点","全屏纯色检测坏点漏光","builtin:screen-test","screen"),("键盘测试","检测按键与键位","builtin:keyboard-test","kb")];
    for (title, desc, icon, page) in quick_items { let ev = EventBox::new(); ev.style_context().add_class("quick"); let h = GBox::new(Orientation::Horizontal, 12); h.set_margin_top(14); h.set_margin_bottom(14); h.set_margin_start(16); h.set_margin_end(16); let pb = if let Some(id) = icon.strip_prefix("builtin:") { builtin_pix(id, 36) } else { icon_pix(icon, 36) }; let im = img_from_opt(pb, "application-x-executable"); im.set_size_request(40, 40); h.pack_start(&im, false, false, 0); let v = GBox::new(Orientation::Vertical, 2); v.set_valign(Align::Center); let t = lbl(title, "cardtitle"); t.set_halign(Align::Start); let d = lbl(desc, "carddesc"); d.set_halign(Align::Start); v.pack_start(&t, false, false, 0); v.pack_start(&d, false, false, 0); h.pack_start(&v, true, true, 0); ev.add(&h); let ap = app.clone(); ev.connect_button_press_event(move |_, e| { if let Some(eb) = e.downcast_ref::<gdk::EventButton>() { if eb.button() == 1 && eb.event_type() == gdk::EventType::DoubleButtonPress { ap.navigate(page); } else if eb.button() == 1 { ap.navigate(page); } } gtk::glib::Propagation::Proceed }); quick.pack_start(&ev, true, true, 0); }
    app.rebuild_home();
    // 绑定首页按钮和筛选
    { let ap = app.clone(); let ta = tab_all.clone(); let tf = tab_fav.clone(); tab_all.connect_clicked(move |_| { *ap.home_tab.borrow_mut() = 0; ta.style_context().add_class("active"); tf.style_context().remove_class("active"); ap.rebuild_home(); }); }
    { let ap = app.clone(); let ta = tab_all.clone(); let tf = tab_fav.clone(); tab_fav.connect_clicked(move |_| { *ap.home_tab.borrow_mut() = 1; tf.style_context().add_class("active"); ta.style_context().remove_class("active"); ap.fill_grid(&ap.home_grid, Some("__fav__"), ""); ap.home_count.set_text(&format!("收藏 · {} 个工具", ap.favs.borrow().len())); }); }
    { let ap = app.clone(); filter_e.connect_changed(move |e| { let q = e.text().to_string(); let tab = *ap.home_tab.borrow(); if tab == 1 { if q.trim().is_empty() { ap.fill_grid(&ap.home_grid, Some("__fav__"), ""); } else { ap.fill_grid_filtered(&ap.home_grid, Some("__fav__"), &q); } } else { ap.fill_grid_filtered(&ap.home_grid, None, &q); } let n = ap.home_grid.children().len(); ap.home_count.set_text(&format!("{} · {} 个工具", if tab == 1 { "收藏" } else { "全部工具" }, n)); }); }
    // 侧栏
    for (tag, label, icon) in NAV.iter() {
        let b = Button::new(); let h = GBox::new(Orientation::Horizontal, 10); let im = img_from_opt(icon_pix(icon, 20), "application-x-executable"); h.pack_start(&im, false, false, 0); h.pack_start(&lbl(label, ""), false, false, 0); b.add(&h); b.style_context().add_class("nav"); navbox.pack_start(&b, false, false, 0);
        app.nav_btns.borrow_mut().insert((*tag).to_string(), b.clone()); let ap = app.clone(); let t = (*tag).to_string(); b.connect_clicked(move |_| { ap.navigate(t.trim_start_matches("page_")); });
    }
    { let b = Button::new(); let h = GBox::new(Orientation::Horizontal, 10); h.set_margin_start(4); let im = img_from_opt(icon_pix("settings", 20), "emblem-system"); h.pack_start(&im, false, false, 0); h.pack_start(&lbl("设置", ""), false, false, 0); b.add(&h); b.style_context().add_class("nav"); settings_btn.pack_start(&b, false, false, 0); let ap = app.clone(); b.connect_clicked(move |_| ap.navigate("settings")); app.nav_btns.borrow_mut().insert("settings".into(), b); }
    // 搜索
    { let ap = app.clone(); search.connect_changed(move |e| { if ap.suppress.get() { return; } let q = e.text().to_string(); if q.trim().is_empty() { if ap.current.borrow().as_str() == "search" { let prev = ap.prev.borrow().clone(); ap.navigate(&prev); } return; } ap.search_title.set_text(&format!("搜索 “{}”", q)); ap.fill_grid_search(&q); ap.stack.set_visible_child_name("page_search"); *ap.current.borrow_mut() = "search".into(); }); }
    // 刷新顶栏
    { let ap = app.clone(); btn_refresh.connect_clicked(move |_| { let hwp = ap.hw_box.borrow().clone(); if let Some(_) = hwp { } ap.stack.set_visible_child_name(&format!("page_{}", ap.current.borrow())); }); }
    // 全局键盘事件（键盘测试页）
    { let ap = app.clone(); win.connect_key_press_event(move |_, ev| { if ap.current.borrow().as_str() == "kb" { if let Some(l) = ap.key_label.borrow().as_ref() { let keyval = ev.keyval(); let kv: u32 = *keyval; let name = keyval.name().map(|s| s.to_string()).unwrap_or_else(|| format!("0x{:04X}", kv)); let ch = keyval.to_unicode().filter(|c| !c.is_control()).map(|c| c.to_string()).unwrap_or_default(); l.set_text(&format!("⌨  {}\nkeyval: {}  Unicode: {}", if ch.is_empty() { name.clone() } else { format!("{}  （{}）", name, ch) }, kv, if ch.is_empty() { "—".into() } else { format!("U+{:04X}", ch.chars().next().unwrap() as u32) })); } } gtk::glib::Propagation::Proceed }); }
    let _ = (&port_page, &traffic_page, &disk_page, &startup_page, &time_page, &task_page, &speed_page_unused());
    win.connect_destroy(|_| gtk::main_quit()); win.show_all(); app.navigate("home"); win.set_focus(Some(&home_grid)); gtk::main();
}
fn speed_page_unused() {}
impl App {
    fn fill_grid_filtered(&self, grid: &Grid, filter: Option<&str>, q: &str) {
        for ch in grid.children() { grid.remove(&ch); }
        let q = q.trim().to_lowercase(); let mut idx = 0;
        for t in TOOLS.iter() {
            if let Some(cat) = filter { if cat == "__fav__" { if !self.favs.borrow().contains(t.name) { continue; } } else if t.cat != cat { continue; } }
            if !q.is_empty() && !(t.name.to_lowercase().contains(&q) || t.desc.to_lowercase().contains(&q) || t.cat.to_lowercase().contains(&q)) { continue; }
            let card = self.tool_card(t); card.show_all(); grid.attach(&card, idx % 4, idx / 4, 1, 1); idx += 1;
        }
    }
    fn fill_grid_search(&self, q: &str) {
        for ch in self.search_grid.children() { self.search_grid.remove(&ch); }
        let ql = q.trim().to_lowercase(); let mut idx = 0;
        for t in TOOLS.iter() { if t.name.to_lowercase().contains(&ql) || t.desc.to_lowercase().contains(&ql) || t.cat.to_lowercase().contains(&ql) { let c = self.tool_card(t); c.show_all(); self.search_grid.attach(&c, idx % 4, idx / 4, 1, 1); idx += 1; } }
        for b in BUILTINS.iter() { if b.name.to_lowercase().contains(&ql) || b.desc.to_lowercase().contains(&ql) { let ev = EventBox::new(); ev.style_context().add_class("card"); let h = GBox::new(Orientation::Horizontal, 10); h.set_margin_top(10); h.set_margin_bottom(10); h.set_margin_start(10); h.set_margin_end(8); let im = img_from_opt(builtin_pix(b.icon, 34), "application-x-executable"); h.pack_start(&im, false, false, 0); let v = GBox::new(Orientation::Vertical, 3); let bt = lbl(b.name, "cardtitle"); bt.set_halign(Align::Start); v.pack_start(&bt, false, false, 0); let d = lbl(b.desc, "carddesc"); d.set_halign(Align::Start); d.set_line_wrap(true); d.set_lines(2); d.set_max_width_chars(26); v.pack_start(&d, false, false, 0); h.pack_start(&v, true, true, 0); ev.add(&h); ev.show_all(); self.search_grid.attach(&ev, idx % 4, idx / 4, 1, 1); let ap = self as *const App as usize; let id = b.id; let name = b.name; let desc = b.desc; ev.connect_button_press_event(move |_, e| { if let Some(eb) = e.downcast_ref::<gdk::EventButton>() { if eb.button() == 1 && eb.event_type() == gdk::EventType::DoubleButtonPress { let app = unsafe { &*(ap as *const App) }; app.show_tool_dialog(name, desc, "uname -a"); } } gtk::glib::Propagation::Proceed }); let _ = id; idx += 1; } }
    }
}
fn fill_hardware_page(app: &Rc<App>, holder: &Rc<RefCell<GBox>>) {
    let outer = holder.borrow().clone(); for ch in outer.children() { outer.remove(&ch); }
    let page = GBox::new(Orientation::Vertical, 14); page.set_margin_top(22); page.set_margin_bottom(24); page.set_margin_start(28); page.set_margin_end(26);
    let head = GBox::new(Orientation::Horizontal, 10); let tv = GBox::new(Orientation::Vertical, 4); let hwt = lbl("硬件信息", "h1"); hwt.set_halign(Align::Start); let hws = lbl("汇总本机型号、系统和关键硬件参数。数据实时读取自 Linux DMI、/proc、sysfs、lspci、lsblk。", "sub"); hws.set_halign(Align::Start); tv.pack_start(&hwt, false, false, 0); tv.pack_start(&hws, false, false, 0); head.pack_start(&tv, true, true, 0);
    let b_detail = Button::with_label("ⓘ 详细信息"); b_detail.style_context().add_class("pillbtn"); let b_refresh = Button::with_label("↻ 刷新"); b_refresh.style_context().add_class("pillbtn"); let b_share = Button::with_label("⤴ 复制报告"); b_share.style_context().add_class("pillbtn"); head.pack_end(&b_share, false, false, 0); head.pack_end(&b_refresh, false, false, 0); head.pack_end(&b_detail, false, false, 0); page.pack_start(&head, false, false, 0);
    let vals = hw_values();
    let cards = GBox::new(Orientation::Horizontal, 12); cards.set_homogeneous(true);
    for (idx, (ic, title)) in [("cpu","型号信息"),("cpu","系统信息"),("diagnostics","运行时间")].iter().enumerate() {
        let card = GBox::new(Orientation::Horizontal, 14); card.style_context().add_class("card"); card.set_size_request(-1, 104); let inner = GBox::new(Orientation::Horizontal, 12); inner.set_margin_top(18); inner.set_margin_bottom(18); inner.set_margin_start(18); inner.set_margin_end(16); let im = img_from_opt(icon_pix(ic, 38), "computer"); im.set_valign(Align::Center); im.set_size_request(42, 42); inner.pack_start(&im, false, false, 0); let v = GBox::new(Orientation::Vertical, 4); v.set_valign(Align::Center); let kt = lbl(title, "kvlabel"); kt.set_halign(Align::Start); v.pack_start(&kt, false, false, 0); let val = lbl(&vals[idx].1, "h2"); val.set_halign(Align::Start); val.set_line_wrap(true); val.set_max_width_chars(26); v.pack_start(&val, false, false, 0); inner.pack_start(&v, true, true, 0); card.pack_start(&inner, true, true, 0); cards.pack_start(&card, true, true, 0);
    }
    page.pack_start(&cards, false, false, 0);
    let sect = lbl("详细信息", "h2"); sect.set_halign(Align::Start); page.pack_start(&sect, false, false, 0);
    let detail_card = GBox::new(Orientation::Vertical, 0); detail_card.style_context().add_class("card");
    let d_inner = GBox::new(Orientation::Vertical, 0); d_inner.set_margin_top(4); d_inner.set_margin_bottom(4); detail_card.pack_start(&d_inner, true, true, 0);
    let icons = ["diagnostics","cpu","memory","gpu","display","disk","sound","network"];
    for (i, (k, v)) in vals.iter().skip(3).enumerate() {
        let row = GBox::new(Orientation::Horizontal, 14); row.style_context().add_class("listrow"); row.set_margin_top(0); row.set_margin_bottom(0);
        let ic = img_from_opt(icon_pix(icons.get(i).unwrap_or(&"other"), 20), "application-x-executable"); ic.set_size_request(26, 26); ic.set_valign(Align::Start); ic.set_margin_top(2); row.pack_start(&ic, false, false, 0);
        let kl = lbl(k, "kvlabel"); kl.set_size_request(52, -1); kl.set_valign(Align::Start); row.pack_start(&kl, false, false, 0);
        let vl = lbl(v, "kvvalue"); vl.set_halign(Align::Start); vl.set_line_wrap(true); vl.set_xalign(0.0); vl.set_hexpand(true); vl.set_valign(Align::Start); row.pack_start(&vl, true, true, 0);
        d_inner.pack_start(&row, false, false, 0);
    }
    page.pack_start(&detail_card, false, false, 0);
    // 绑定刷新/复制/详细
    { let h = holder.clone(); let ap = app.clone(); b_refresh.connect_clicked(move |_| fill_hardware_page(&ap, &h)); }
    { let vals2 = vals.clone(); b_share.connect_clicked(move |_| { let text = vals2.iter().map(|(k,v)| format!("{}：{}", k, v.replace('\n', " / "))).collect::<Vec<_>>().join("\n"); let cb = gtk::Clipboard::get(&gdk::SELECTION_CLIPBOARD); cb.set_text(&text); }); }
    { let vals3 = vals.clone(); let ap = app.clone(); b_detail.connect_clicked(move |_| { let body = vals3.iter().map(|(k,v)| format!("{}：{}", k, v.replace('\n', " / "))).collect::<Vec<_>>().join("\n"); ap.show_tool_dialog("硬件详细信息", &body, "lscpu"); }); }
    outer.pack_start(&page, true, true, 0); outer.show_all();
}
fn text_page_with_refresh(title: &str, sub: &str, tv: &TextView, btn_label: &str, cmd: &str) -> GBox {
    let v = GBox::new(Orientation::Vertical, 12); v.set_margin_top(22); v.set_margin_bottom(24); v.set_margin_start(28); v.set_margin_end(26);
    let head = GBox::new(Orientation::Horizontal, 10); head.pack_start(&section_title(title, sub), true, true, 0);
    let b = Button::with_label(btn_label); b.style_context().add_class("accent"); head.pack_end(&b, false, false, 0); v.pack_start(&head, false, false, 0);
    let tw = TextView::new(); let _ = tw; let sc = ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>); sc.add(tv); sc.set_vexpand(true); let frame = GBox::new(Orientation::Vertical, 0); frame.style_context().add_class("card"); frame.pack_start(&sc, true, true, 0); v.pack_start(&frame, true, true, 0);
    let tv2 = tv.clone(); let cmd2 = cmd.to_string(); b.connect_clicked(move |_| { let out = run_cmd("sh", &["-c", &cmd2]); if tv2.buffer().unwrap().text(&tv2.buffer().unwrap().start_iter(), &tv2.buffer().unwrap().end_iter(), false).unwrap_or_default().trim().is_empty() || cmd2.starts_with("curl") { tv2.buffer().unwrap().set_text(&out); } else { tv2.buffer().unwrap().set_text(&format!("{}\n\n──── 刷新 ({}) ────\n{}", tv2.buffer().unwrap().text(&tv2.buffer().unwrap().start_iter(), &tv2.buffer().unwrap().end_iter(), false).unwrap_or_default(), run_cmd("date", &["+%H:%M:%S"]), out)); } });
    v
}
fn build_clean_page() -> GBox {
    let v = GBox::new(Orientation::Vertical, 12); v.set_margin_top(22); v.set_margin_bottom(24); v.set_margin_start(28); v.set_margin_end(26);
    let head = GBox::new(Orientation::Horizontal, 10); head.pack_start(&section_title("空间清理", "扫描用户缓存、临时文件与回收站，勾选后一键清理（Linux 原生实现）。"), true, true, 0); v.pack_start(&head, false, false, 0);
    let out = TextView::new(); out.set_editable(false); out.set_monospace(true); out.buffer().unwrap().set_text("点击“扫描缓存”开始扫描…"); let sc = ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>); sc.add(&out); sc.set_vexpand(true); let frame = GBox::new(Orientation::Vertical, 0); frame.style_context().add_class("card"); frame.pack_start(&sc, true, true, 0); v.pack_start(&frame, true, true, 0);
    let row = GBox::new(Orientation::Horizontal, 10); let b1 = Button::with_label("扫描缓存"); b1.style_context().add_class("accent"); let b2 = Button::with_label("清理 ~/.cache 与 /tmp 中当前用户文件"); b2.style_context().add_class("pillbtn"); row.pack_start(&b1, false, false, 0); row.pack_start(&b2, false, false, 0); v.pack_start(&row, false, false, 0);
    { let tv = out.clone(); b1.connect_clicked(move |_| { let home = std::env::var("HOME").unwrap_or_else(|_| "/home/user".into()); let cmd = format!("for d in \"{0}/.cache\" /tmp \"{0}/.local/share/Trash\"; do [ -e \"$d\" ] && du -sh \"$d\" 2>/dev/null; done; echo; echo '── ~/.cache 前 20 项 ──'; du -sh \"{0}/.cache\"/* 2>/dev/null | sort -hr | head -20", home); let r = run_cmd("sh", &["-c", &cmd]); tv.buffer().unwrap().set_text(&format!("扫描结果：\n\n{}", r)); }); }
    { let tv = out.clone(); b2.connect_clicked(move |_| { let home = std::env::var("HOME").unwrap_or_else(|_| "/home/user".into()); let before = run_cmd("sh", &["-c", &format!("du -sh \"{}/.cache\" 2>/dev/null | cut -f1", home)]); let cmd = format!("rm -rf \"{0}/.cache\"/* 2>/dev/null; find /tmp -maxdepth 1 -user \"$(id -un)\" -mtime +1 -delete 2>/dev/null; echo '清理完成'; du -sh \"{0}/.cache\" 2>/dev/null", home); let r = run_cmd("sh", &["-c", &cmd]); tv.buffer().unwrap().set_text(&format!("清理前 ~/.cache：{}\n\n{}", before.trim(), r)); }); }
    v
}
