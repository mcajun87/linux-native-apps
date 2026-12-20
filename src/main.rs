//! 图吧工具箱（Linux 原生版 2.0）—— 纯 Rust + GTK3。
//! 外观按原版图吧工具箱 2026.08 复刻：蓝青渐变、左侧 12 分类、顶部提示栏、硬件信息三卡片 + 详细信息、分类工具网格。
use gtk::gdk_pixbuf::Pixbuf;
use gtk::glib;
use gtk::prelude::*;
use gtk::{Align, Box as GBox, Button, EventBox, Grid, Image, Label, Orientation, ScrolledWindow, Window};
use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::rc::Rc;

const VERSION: &str = "2.0.0";
const VER_TEXT: &str = "Version : 2026.08";
fn read(p: &str) -> String { fs::read_to_string(p).unwrap_or_default().trim().to_string() }
fn run_cmd(prog: &str, args: &[&str]) -> String {
    match Command::new(prog).args(args).env("LC_ALL", "C").output() {
        Ok(o) => { let mut s = String::from_utf8_lossy(&o.stdout).to_string(); if s.trim().is_empty() { s = String::from_utf8_lossy(&o.stderr).to_string(); } s }
        Err(_) => String::new(),
    }
}
fn icon_path(name: &str) -> Option<PathBuf> {
    let mut cands: Vec<PathBuf> = Vec::new();
    if let Ok(exe) = std::env::current_exe() { if let Some(d) = exe.parent() { cands.push(d.join("assets/icons").join(format!("{}.png", name))); cands.push(d.join("../../assets/icons").join(format!("{}.png", name))); cands.push(d.join("../share/toolbox-native/icons").join(format!("{}.png", name))); } }
    cands.push(PathBuf::from(format!("/usr/share/toolbox-native/icons/{}.png", name)));
    cands.into_iter().find(|p| p.is_file())
}
fn uptime_text() -> String {
    let secs = read("/proc/uptime").split_whitespace().next().and_then(|x| x.parse::<u64>().ok()).unwrap_or(0);
    format!("{}天{}小时{}分钟{}秒", secs / 86400, (secs % 86400) / 3600, (secs % 3600) / 60, secs % 60)
}
fn hw_values() -> Vec<(String, String)> {
    let vendor = read("/sys/class/dmi/id/sys_vendor"); let product = read("/sys/class/dmi/id/product_name"); let model = if product.is_empty() { "未知设备（虚拟机/容器）".into() } else { format!("{} {}", vendor, product) };
    let os = read("/etc/os-release"); let pretty = os.lines().find(|l| l.starts_with("PRETTY_NAME=")).map(|l| l.trim_start_matches("PRETTY_NAME=").trim_matches('"').to_string()).unwrap_or_else(|| "Linux".into());
    let osbit = format!("{} 64位", pretty);
    let cpu = read("/proc/cpuinfo"); let model_cpu = cpu.lines().find(|l| l.starts_with("model name")).and_then(|l| l.split_once(':')).map(|x| x.1.trim().to_string()).unwrap_or_else(|| "未知处理器".into());
    let cores = cpu.matches("processor\t:").count().max(1);
    let board = format!("{} {}", read("/sys/class/dmi/id/board_vendor"), read("/sys/class/dmi/id/board_name")).trim().to_string(); let board = if board.is_empty() { "未知主板".into() } else { board };
    let mut mt = 0u64; for l in read("/proc/meminfo").lines() { if l.starts_with("MemTotal:") { mt = l.split_whitespace().nth(1).and_then(|v| v.parse().ok()).unwrap_or(0); } }
    let mem = if mt > 0 { format!("{:.1} GB 可用内存（/proc/meminfo）", mt as f64 / 1048576.0) } else { "未知".into() };
    let mut gpus: Vec<String> = Vec::new(); if let Ok(rd) = fs::read_dir("/sys/class/drm") { for e in rd.flatten() { let n = e.file_name().to_string_lossy().to_string(); if n.starts_with("card") && !n.contains('-') { if let Ok(s) = fs::read_to_string(e.path().join("device/uevent")) { if let Some(l) = s.lines().find(|l| l.starts_with("PCI_ID=")) { gpus.push(l.trim_start_matches("PCI_ID=").to_string()); } } if let Ok(s) = fs::read_to_string(e.path().join("device/uevent")) { if let Some(l) = s.lines().find(|l| l.starts_with("DRIVER=")) { let d = l.trim_start_matches("DRIVER=").to_string(); if !gpus.iter().any(|x| x == &d) { gpus.push(d); } } } } } }
    let lspci = run_cmd("lspci", &[]); let gpu_txt = lspci.lines().filter(|l| l.to_lowercase().contains("vga") || l.to_lowercase().contains("3d controller")).map(|l| l.split(": ").nth(1).unwrap_or(l).to_string()).collect::<Vec<_>>().join("\n"); let gpu = if !gpu_txt.is_empty() { gpu_txt } else if !gpus.is_empty() { gpus.join(" / ") } else { "未检测到 DRM 显卡（虚拟机/远程桌面）".into() };
    let display = "Linux 显示输出（DRM / X11 / Wayland）".to_string();
    let lsblk = run_cmd("lsblk", &["-dn", "-o", "MODEL,SIZE"]); let disks = lsblk.lines().filter(|l| !l.trim().is_empty()).take(4).map(|l| l.trim().to_string()).collect::<Vec<_>>().join("\n"); let disks = if disks.is_empty() { "未知".into() } else { disks };
    let sound = lspci.lines().filter(|l| l.to_lowercase().contains("audio")).map(|l| l.split(": ").nth(1).unwrap_or(l).to_string()).collect::<Vec<_>>().join("\n"); let sound = if sound.is_empty() { "未检测到 PCI 声卡（可使用内置音频）".into() } else { sound };
    let mut nets: Vec<String> = Vec::new(); if let Ok(rd) = fs::read_dir("/sys/class/net") { for e in rd.flatten() { let n = e.file_name().to_string_lossy().to_string(); if n != "lo" { nets.push(format!("{}（{}）", n, read(&format!("{}/operstate", e.path().display())))); } } } let net = if nets.is_empty() { "无网络接口".into() } else { nets.join("\n") };
    vec![("处理器：".into(), format!("{}（{} 逻辑线程）", model_cpu, cores)), ("主板：".into(), board), ("内存：".into(), mem), ("显卡：".into(), gpu), ("显示器：".into(), display), ("磁盘：".into(), disks), ("声卡：".into(), sound), ("网卡：".into(), net)]
}
struct Tool { key: &'static str, name: &'static str, icon: &'static str, cmd: &'static str }
const HARDWARE: &[Tool] = &[Tool{key:"hw",name:"硬件信息",icon:"chip",cmd:"lscpu; free -h; lsblk"},Tool{key:"sys",name:"系统信息",icon:"info",cmd:"uname -a; cat /etc/os-release"},Tool{key:"run",name:"运行时间",icon:"run",cmd:"uptime; cat /proc/uptime"},Tool{key:"speed",name:"磁盘测速",icon:"speed",cmd:"df -hT"}];
const CPU: &[Tool] = &[
 Tool{key:"cpuz",name:"CPU-Z (64位)",icon:"cpu_z",cmd:"lscpu"},Tool{key:"cpuz32",name:"CPU-Z (32位)",icon:"cpu_z",cmd:"lscpu"},Tool{key:"linx",name:"LinX",icon:"linx",cmd:"sysbench cpu run"},Tool{key:"p95",name:"Prime95",icon:"prime95",cmd:"stress-ng --cpu 0"},Tool{key:"p95burn",name:"P95一键烤机",icon:"prime95",cmd:"stress-ng --cpu 0"},Tool{key:"superpi",name:"Superπ",icon:"superpi",cmd:"time openssl speed sha256"},Tool{key:"wprime",name:"wPrime",icon:"wprime",cmd:"sysbench cpu --threads=2 run"},Tool{key:"fritz",name:"Fritz Chess Benchmark",icon:"fritz",cmd:"sysbench cpu run"},Tool{key:"ladder",name:"CPU天梯图",icon:"ladder",cmd:"lscpu"},Tool{key:"cpuburn",name:"cpuburn",icon:"cpuburn",cmd:"stress-ng --cpu 0"},Tool{key:"coretemp1",name:"Core Temp (64位)",icon:"coretemp",cmd:"sensors"},Tool{key:"coretemp2",name:"Core Temp (32位)",icon:"coretemp",cmd:"sensors"},Tool{key:"aida",name:"AIDA64",icon:"aida64",cmd:"lscpu; free -h"},Tool{key:"throttle",name:"ThrottleStop",icon:"throttle",cmd:"lscpu"},Tool{key:"latency",name:"核间延迟测试",icon:"latency",cmd:"lscpu"},Tool{key:"guide",name:"新手指引",icon:"guide",cmd:"lscpu"}];
const BOARD: &[Tool] = &[Tool{key:"aida",name:"AIDA64",icon:"aida64",cmd:"sudo dmidecode -t baseboard"},Tool{key:"cpuz",name:"CPU-Z",icon:"cpu_z",cmd:"sudo dmidecode -t baseboard"},Tool{key:"hwinfo",name:"HWiNFO",icon:"hwinfo",cmd:"sudo dmidecode"},Tool{key:"info",name:"主板信息",icon:"info",cmd:"cat /sys/class/dmi/id/board_name"},Tool{key:"bat",name:"主板电池检测",icon:"other",cmd:"ls /sys/class/power_supply"}];
const MEM: &[Tool] = &[Tool{key:"memtest",name:"MemTest",icon:"memtest",cmd:"memtester 256M"},Tool{key:"memtest64",name:"MemTest64",icon:"memtest64",cmd:"memtester 256M"},Tool{key:"ramdisk",name:"魔方内存盘",icon:"ramdisk",cmd:"mount | grep tmpfs"},Tool{key:"thaiphoon",name:"Thaiphoon",icon:"thaiphoon",cmd:"sudo dmidecode -t memory"},Tool{key:"memplus",name:"MemTest pro",icon:"memplus",cmd:"memtester 256M"},Tool{key:"tm5",name:"TM5",icon:"tm5",cmd:"memtester 256M"},Tool{key:"zen",name:"ZenTimings",icon:"zentimings",cmd:"sudo dmidecode -t memory"}];
const GPU: &[Tool] = &[
 Tool{key:"gpuz",name:"GPU-Z",icon:"gpuz",cmd:"lspci -nnk | grep -A3 -Ei 'vga|3d'"},Tool{key:"burn1",name:"一键烤显卡",icon:"furmark",cmd:"glxgears"},Tool{key:"burn2",name:"一键烤显存",icon:"furmark",cmd:"glxgears"},Tool{key:"fur1",name:"FurMark",icon:"furmark",cmd:"glxgears"},Tool{key:"fur2",name:"FurMark2",icon:"furmark",cmd:"glxgears"},Tool{key:"fur3",name:"Furmark2显存测试",icon:"furmark",cmd:"glxgears"},Tool{key:"gputest",name:"GpuTest",icon:"gputest",cmd:"glxgears"},Tool{key:"gpuladder",name:"显卡天梯图",icon:"gpuladder",cmd:"lspci | grep -Ei 'vga|3d'"},Tool{key:"dxva",name:"DXVAChecker",icon:"dxva",cmd:"vainfo"},Tool{key:"nspanel",name:"nvidiaProfileInspector",icon:"nspanel",cmd:"nvidia-smi"},Tool{key:"ddu",name:"Display Driver Uninstall",icon:"ddu",cmd:"sudo ubuntu-drivers devices"},Tool{key:"gpushark",name:"gpushark",icon:"gpushark",cmd:"lspci | grep -Ei 'vga|3d'"},Tool{key:"gpushark2",name:"gpushark2.0",icon:"gpushark2",cmd:"lspci | grep -Ei 'vga|3d'"},Tool{key:"gamefps",name:"游戏内帧数显示(游戏加加)",icon:"gamefps",cmd:"glxgears"},Tool{key:"nvdriver",name:"Nvidia显卡驱动下载",icon:"nvdriver",cmd:"sudo ubuntu-drivers devices"},Tool{key:"amddriver",name:"AMD显卡驱动下载",icon:"amddriver",cmd:"lspci | grep -i amd"}];
const DISK: &[Tool] = &[
 Tool{key:"asssd",name:"ASSSD Benchmark",icon:"asssd",cmd:"sudo hdparm -tT /dev/vda"},Tool{key:"diskinfo64",name:"DiskInfo (64位)",icon:"diskinfo",cmd:"lsblk -o NAME,SIZE,TYPE,FSTYPE,MOUNTPOINT,MODEL"},Tool{key:"diskinfo32",name:"DiskInfo (32位)",icon:"diskinfo",cmd:"lsblk -o NAME,SIZE,TYPE,FSTYPE,MOUNTPOINT,MODEL"},Tool{key:"diskmark64",name:"DiskMark (64位)",icon:"diskmark",cmd:"sudo hdparm -tT /dev/vda"},Tool{key:"diskmarko",name:"DiskMark原版",icon:"diskmark",cmd:"sudo hdparm -tT /dev/vda"},Tool{key:"hdtune",name:"HDTune",icon:"hdtune",cmd:"sudo smartctl -a /dev/vda"},Tool{key:"atto",name:"ATTO 磁盘基准测试",icon:"atto",cmd:"sudo hdparm -tT /dev/vda"},Tool{key:"txbench",name:"TxBENCH",icon:"txbench",cmd:"sudo hdparm -tT /dev/vda"},Tool{key:"defrag",name:"Defraggler",icon:"defrag",cmd:"e4defrag -c /"},Tool{key:"diskgenius",name:"DiskGenius",icon:"diskgenius",cmd:"lsblk -f"},Tool{key:"mydisk",name:"MyDiskTest",icon:"mydisk",cmd:"lsblk -o NAME,MODEL,SIZE"},Tool{key:"mofang",name:"魔方数据恢复",icon:"mofang",cmd:"lsblk -f"},Tool{key:"finaldata",name:"FINALDATA",icon:"finaldata",cmd:"lsblk -f"},Tool{key:"fdwizard",name:"FdWizard",icon:"fdwizard",cmd:"lsblk -f"},Tool{key:"llf",name:"LLFTOOL",icon:"llftool",cmd:"lsblk"},Tool{key:"h2testw",name:"h2testw_1.4",icon:"h2testw",cmd:"df -hT"},Tool{key:"urw",name:"urwtest_v18",icon:"urwtest",cmd:"df -hT"},Tool{key:"windirstat",name:"windirstat",icon:"windirstat",cmd:"du -h --max-depth=1 ~"},Tool{key:"spacesniffer",name:"SpaceSniffer",icon:"spacesniffer",cmd:"du -h --max-depth=1 ~"},Tool{key:"wiztree",name:"WizTree",icon:"wiztree",cmd:"du -h --max-depth=1 ~"},Tool{key:"ssdz",name:"SSDZ",icon:"ssdz",cmd:"lsblk -d -o NAME,SIZE,MODEL,ROTA"},Tool{key:"flashid",name:"各种Flash ID",icon:"flashid",cmd:"lsblk -d"},Tool{key:"flashmaster",name:"FlashMaster",icon:"flashmaster",cmd:"lsblk -d"}];
const SCREEN: &[Tool] = &[Tool{key:"badpixel",name:"坏点与漏光测试",icon:"badpixel",cmd:"xrandr --query"},Tool{key:"colorspace",name:"显示器色域检测V2.2.1",icon:"colorspace",cmd:"xrandr --query"},Tool{key:"screenonline",name:"在线屏幕测试",icon:"screenonline",cmd:"xrandr --query"},Tool{key:"ufo",name:"UFO测试",icon:"ufo",cmd:"xrandr --query"}];
const GENERAL: &[Tool] = &[Tool{key:"hw",name:"硬件信息",icon:"chip",cmd:"lscpu; free -h; lsblk"},Tool{key:"sys",name:"系统信息",icon:"info",cmd:"uname -a; cat /etc/os-release"},Tool{key:"run",name:"运行时间",icon:"run",cmd:"uptime"},Tool{key:"sensor",name:"温度监控",icon:"monitor",cmd:"sensors"},Tool{key:"diskbench",name:"磁盘测速",icon:"speed",cmd:"df -hT"},Tool{key:"net",name:"网络信息",icon:"info",cmd:"ip -br addr; ip route"},Tool{key:"pci",name:"PCI设备",icon:"other",cmd:"lspci"},Tool{key:"usb",name:"USB设备",icon:"other",cmd:"lsusb"}];
const PERIPH: &[Tool] = &[Tool{key:"kbd",name:"键盘检测",icon:"keyboard",cmd:"xinput list"},Tool{key:"mouse",name:"鼠标测试",icon:"mouse",cmd:"xinput list"},Tool{key:"pad",name:"手柄测试",icon:"game",cmd:"ls /dev/input"}];
const BURN: &[Tool] = &[Tool{key:"p95",name:"Prime95",icon:"prime95",cmd:"stress-ng --cpu 0 --timeout 60s"},Tool{key:"fur",name:"FurMark",icon:"furmark",cmd:"glxgears"},Tool{key:"aida",name:"AIDA64 稳定性测试",icon:"aida64",cmd:"stress-ng --cpu 2 --vm 1 --timeout 60s"},Tool{key:"occt",name:"OCCT",icon:"burn",cmd:"stress-ng --all 1 --timeout 60s"}];
const GAME: &[Tool] = &[Tool{key:"fps",name:"游戏内帧数显示",icon:"gamefps",cmd:"glxgears"},Tool{key:"mangohud",name:"MangoHud 帧率监控",icon:"game",cmd:"mangohud"},Tool{key:"vk",name:"Vulkan 信息",icon:"other",cmd:"vulkaninfo --summary"}];
const OTHER: &[Tool] = &[Tool{key:"about",name:"关于本工具",icon:"info",cmd:"uname -a"},Tool{key:"logs",name:"系统日志",icon:"other",cmd:"dmesg | tail -40"},Tool{key:"services",name:"服务状态",icon:"other",cmd:"systemctl --failed --no-pager"},Tool{key:"report",name:"导出硬件报告",icon:"other",cmd:"lscpu; free -h; lsblk; lspci"},Tool{key:"calc",name:"计算器",icon:"other",cmd:"bc"}];
const CATS: &[(&str, &str, &[Tool])] = &[("硬件信息","hw",HARDWARE),("CPU工具","chip",CPU),("主板工具","chip",BOARD),("内存工具","chip",MEM),("显卡工具","monitor",GPU),("磁盘工具","monitor",DISK),("屏幕工具","monitor",SCREEN),("综合工具","chip",GENERAL),("外设工具","keyboard",PERIPH),("烤鸡工具","burn",BURN),("游戏工具","game",GAME),("其他工具","other",OTHER)];
fn apply_css() {
    let css = b"
    window { background-color: #178fd6; background-image: linear-gradient(135deg, #2bb3e6 0%, #1e9ad9 38%, #1672d2 100%); }
    .sidebar { background-color: rgba(10,80,170,0.42); background-image: linear-gradient(180deg, rgba(20,120,200,0.55), rgba(8,66,150,0.70)); border-right: 1px solid rgba(255,255,255,0.16); }
    .brand { color: #ffffff; font-size: 24px; font-weight: 800; padding: 18px 0 16px 0; }
    .cat { background: transparent; background-image: none; border: none; box-shadow: none; outline: none; color: #ffffff; font-size: 16px; font-weight: 500; padding: 13px 0; border-radius: 0; }
    .cat:hover { background-color: rgba(255,255,255,0.10); }
    .cat.active { background-color: rgba(255,255,255,0.14); font-weight: 700; }
    .ver { color: #eaf6ff; font-size: 13px; padding: 12px 0 14px 0; }
    .topbar { background-color: rgba(255,255,255,0.10); border-bottom: 1px solid rgba(255,255,255,0.16); }
    .topbar label { color: #ffffff; font-size: 16px; }
    .hamb { background: transparent; background-image: none; border: none; box-shadow: none; color: #ffffff; font-size: 20px; padding: 2px 12px; }
    .hamb:hover { background-color: rgba(255,255,255,0.14); border-radius: 6px; }
    .closebtn:hover { background-color: #e81123; border-radius: 6px; }
    .card { background-color: rgba(255,255,255,0.10); border: 1px solid rgba(255,255,255,0.14); border-radius: 8px; padding: 18px 22px; }
    .cardtitle { color: #ffffff; font-size: 20px; font-weight: 600; }
    .cardvalue { color: #ffffff; font-size: 17px; font-weight: 500; }
    .detailcard { background-color: rgba(255,255,255,0.10); border: 1px solid rgba(255,255,255,0.14); border-radius: 8px; padding: 20px 26px; }
    .detailtitle { color: #ffffff; font-size: 21px; font-weight: 700; }
    .detail { color: #ffffff; font-size: 16px; }
    .toolname { color: #ffffff; font-size: 13px; }
    .tip { color: #ffffff; font-size: 15px; }
    .toolbox { background: transparent; border: none; }
    .toolbox:hover { background-color: rgba(255,255,255,0.10); border-radius: 8px; }
    ";
    if let Some(s) = gtk::gdk::Screen::default() { let p = gtk::CssProvider::new(); let _ = p.load_from_data(css); gtk::StyleContext::add_provider_for_screen(&s, &p, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION); }
}
fn lbl(text: &str, cls: &str) -> Label { let l = Label::new(Some(text)); l.style_context().add_class(cls); l }
struct Ui { win: Window, content: gtk::Stack, tip: Label, cat_buttons: Vec<(Button, usize)>, current: RefCell<usize> }
impl Ui {
    fn show_info_dialog(&self, title: &str, body: &str) {
        let w = Window::new(gtk::WindowType::Toplevel); w.set_transient_for(Some(&self.win)); w.set_modal(true); w.set_default_size(560, 360); w.set_title(title); w.set_position(gtk::WindowPosition::Center);
        let b = GBox::new(Orientation::Vertical, 8); b.set_border_width(14); let t = gtk::TextView::new(); t.set_editable(false); t.set_monospace(true); t.set_wrap_mode(gtk::WrapMode::Char); t.buffer().unwrap().set_text(body); let sw = ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>); sw.add(&t); sw.set_vexpand(true); b.pack_start(&sw, true, true, 0); let ok = Button::with_label("关闭"); { let w2 = w.clone(); ok.connect_clicked(move |_| w2.close()); } b.pack_start(&ok, false, false, 0); w.add(&b); w.show_all();
    }
}
fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--version") { println!("toolbox-native {}（图吧工具箱 Linux 原生外观复刻版）", VERSION); return; }
    if args.iter().any(|a| a == "--report") { println!("图吧工具箱 Linux 原生版 {}", VERSION); for (k,v) in hw_values() { println!("{}{}", k, v.replace("\n", " / ")); } return; }
    if gtk::init().is_err() { eprintln!("无法初始化 GTK3"); std::process::exit(1); }
    apply_css();
    let win = Window::new(gtk::WindowType::Toplevel); win.set_decorated(false); win.set_title(&format!("图吧工具箱 Linux 原生版 {}", VERSION)); win.set_default_size(1220, 790); win.set_position(gtk::WindowPosition::Center);
    let root = GBox::new(Orientation::Horizontal, 0);
    // 左侧分类栏
    let side = GBox::new(Orientation::Vertical, 0); side.set_size_request(232, -1); side.style_context().add_class("sidebar");
    let brand = lbl("图吧工具箱", "brand"); brand.set_halign(Align::Center); side.pack_start(&brand, false, false, 0);
    let cats = GBox::new(Orientation::Vertical, 0); side.pack_start(&cats, true, true, 0);
    let bottom = lbl(VER_TEXT, "ver"); bottom.set_halign(Align::Center); side.pack_end(&bottom, false, false, 0);
    root.pack_start(&side, false, false, 0);
    // 右侧主区域
    let mainbox = GBox::new(Orientation::Vertical, 0); mainbox.set_hexpand(true); mainbox.set_vexpand(true);
    let top = GBox::new(Orientation::Horizontal, 0); top.style_context().add_class("topbar"); top.set_size_request(-1, 52);
    let tip = lbl("硬件信息", "tip"); tip.set_halign(Align::Start); tip.set_margin_start(26); tip.set_hexpand(true); top.pack_start(&tip, true, true, 0);
    let bh = Button::with_label("≡"); bh.style_context().add_class("hamb"); let bm = Button::with_label("—"); bm.style_context().add_class("hamb"); let bx = Button::with_label("✕"); bx.style_context().add_class("hamb"); bx.style_context().add_class("closebtn"); top.pack_end(&bx, false, false, 0); top.pack_end(&bm, false, false, 0); top.pack_end(&bh, false, false, 0);
    mainbox.pack_start(&top, false, false, 0);
    let content = gtk::Stack::new(); content.set_hexpand(true); content.set_vexpand(true); mainbox.pack_start(&content, true, true, 0); root.pack_start(&mainbox, true, true, 0); win.add(&root);
    // 拖动窗口
    { let w = win.clone(); top.connect_button_press_event(move |_, ev| { if let Some(e) = ev.downcast_ref::<gtk::gdk::EventButton>() { if e.button() == 1 { let (x, y) = e.root(); w.begin_move_drag(1, x as i32, y as i32, e.time()); } } gtk::glib::Propagation::Proceed }); }
    { let w = win.clone(); bm.connect_clicked(move |_| w.iconify()); } { let w = win.clone(); bx.connect_clicked(move |_| w.close()); }
    // 硬件信息页
    let hwpage = ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>); hwpage.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    let hwbox = GBox::new(Orientation::Vertical, 24); hwbox.set_margin_top(26); hwbox.set_margin_bottom(26); hwbox.set_margin_start(28); hwbox.set_margin_end(28);
    let cards = GBox::new(Orientation::Horizontal, 22); cards.set_homogeneous(true);
    let vals = hw_values(); let model_txt = vals.get(1).map(|x| x.1.clone()).filter(|s| !s.starts_with("未知")).unwrap_or_else(|| "未知设备".into());
    let os_txt = read("/etc/os-release").lines().find(|l| l.starts_with("PRETTY_NAME=")).map(|l| l.trim_start_matches("PRETTY_NAME=").trim_matches('"').to_string()).unwrap_or_else(|| "Linux".into());
    for (ic, title, val) in [("monitor", "型号信息", model_txt.clone()), ("monitor", "系统信息", format!("{} 64位", os_txt)), ("monitor", "运行时间", uptime_text())] {
        let card = GBox::new(Orientation::Vertical, 16); card.style_context().add_class("card"); card.set_size_request(-1, 150);
        let head = GBox::new(Orientation::Horizontal, 10); head.set_halign(Align::Start); if let Some(p) = icon_path(if ic == "monitor" { "monitor" } else { ic }).and_then(|p| Pixbuf::from_file(p).ok()) { let im = Image::from_pixbuf(Some(&p.scale_simple(24, 24, gtk::gdk_pixbuf::InterpType::Bilinear).unwrap_or(p))); head.pack_start(&im, false, false, 0); } head.pack_start(&lbl(title, "cardtitle"), false, false, 0);
        let value = lbl(&val, "cardvalue"); value.set_halign(Align::Center); value.set_valign(Align::Center); value.set_line_wrap(true); value.set_justify(gtk::Justification::Center); value.set_vexpand(true); card.pack_start(&head, false, false, 0); card.pack_start(&value, true, true, 0); cards.pack_start(&card, true, true, 0);
    }
    hwbox.pack_start(&cards, false, false, 0);
    let detail = GBox::new(Orientation::Vertical, 14); detail.style_context().add_class("detailcard"); let dt = lbl("详细信息", "detailtitle"); dt.set_halign(Align::Start); detail.pack_start(&dt, false, false, 0);
    let grid = Grid::new(); grid.set_column_spacing(26); grid.set_row_spacing(10); for (i, (k, v)) in vals.iter().enumerate() { let kl = lbl(k, "detail"); kl.set_halign(Align::Start); kl.set_valign(Align::Start); let vl = lbl(v, "detail"); vl.set_halign(Align::Start); vl.set_xalign(0.0); vl.set_line_wrap(true); vl.set_max_width_chars(32); grid.attach(&kl, 0, i as i32, 1, 1); grid.attach(&vl, 1, i as i32, 1, 1); }
    detail.pack_start(&grid, false, false, 0); let spacer = GBox::new(Orientation::Vertical, 0); spacer.set_vexpand(true); detail.pack_start(&spacer, true, true, 0); hwbox.pack_start(&detail, true, true, 0); hwpage.add(&hwbox); content.add_named(&hwpage, "page_hw");
    let ui = Rc::new(Ui { win: win.clone(), content: content.clone(), tip: tip.clone(), cat_buttons: Vec::new(), current: RefCell::new(0) });
    // 工具分类页
    for (ci, (cname, cicon, tools)) in CATS.iter().enumerate() {
        let sw = ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>); sw.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
        let page = GBox::new(Orientation::Vertical, 0); page.set_margin_top(20); page.set_margin_start(26); page.set_margin_end(20); page.set_margin_bottom(20);
        let g = Grid::new(); g.set_column_spacing(14); g.set_row_spacing(18); g.set_column_homogeneous(true); let cols = 6usize;
        for (ti, t) in tools.iter().enumerate() {
            let item = EventBox::new(); item.style_context().add_class("toolbox"); let vb = GBox::new(Orientation::Vertical, 5); vb.set_size_request(112, 102); vb.set_margin_top(6); vb.set_margin_bottom(6); vb.set_margin_start(6); vb.set_margin_end(6);
            let im = if let Some(p) = icon_path(t.icon).and_then(|p| Pixbuf::from_file(p).ok()) { let pb = p.scale_simple(48, 48, gtk::gdk_pixbuf::InterpType::Bilinear).unwrap_or(p); Image::from_pixbuf(Some(&pb)) } else { Image::from_icon_name(Some(cicon), gtk::IconSize::Dialog) };
            im.set_halign(Align::Center); vb.pack_start(&im, false, false, 0);
            let nl = lbl(t.name, "toolname"); nl.set_halign(Align::Center); nl.set_justify(gtk::Justification::Center); nl.set_line_wrap(true); nl.set_max_width_chars(13); nl.set_ellipsize(gtk::pango::EllipsizeMode::End); nl.set_lines(2); vb.pack_start(&nl, false, false, 0); item.add(&vb); g.attach(&item, (ti % cols) as i32, (ti / cols) as i32, 1, 1);
            let u = ui.clone(); let tt = t; item.connect_button_press_event(move |_, ev| { if let Some(e) = ev.downcast_ref::<gtk::gdk::EventButton>() { if e.button() == 1 { if e.event_type() == gtk::gdk::EventType::DoubleButtonPress { if tt.key == "hw" || (cname == &"综合工具" && tt.name == "硬件信息") { u.content.set_visible_child_name("page_hw"); u.tip.set_text("硬件信息"); } else { let d = format!("工具：{}\n\n原版图吧工具箱中该工具为 Windows 程序；Linux 原生版给出等价命令/工具：\n\n  $ {}\n\n可复制到终端执行；若系统已安装对应 Linux 工具，将直接显示其输出。", tt.name, tt.cmd); let out = Command::new("sh").args(["-lc", &format!("LC_ALL=C timeout 4 {}", tt.cmd)]).output(); let body = match out { Ok(o) => { let s = format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)); if s.trim().is_empty() { format!("{}\n（命令未安装或无输出，请安装对应 Linux 原生工具）", d) } else { format!("{}\n\n──── 本机输出 ────\n{}", d, s) } }, Err(e) => format!("{}\n\n执行失败：{}", d, e) }; u.show_info_dialog(&tt.name, &body); } } else { u.tip.set_text(&format!("提示：单击选择工具可查看工具说明，双击可启动工具。    已选择：{} — Linux 等价命令：{}", tt.name, tt.cmd)); } } } gtk::glib::Propagation::Proceed }); let _ = &item;
        }
        page.pack_start(&g, false, false, 0); sw.add(&page); content.add_named(&sw, &format!("page_{}", ci));
    }
    // 侧栏按钮
    let mut btn_pairs: Vec<(Button, Rc<Ui>, usize)> = Vec::new();
    for (ci, (cname, _, _)) in CATS.iter().enumerate() { let b = Button::with_label(cname); b.style_context().add_class("cat"); b.set_relief(gtk::ReliefStyle::None); cats.pack_start(&b, false, false, 0); btn_pairs.push((b, ui.clone(), ci)); }
    let ui_setup = ui.clone(); let pairs_for_cb: Rc<RefCell<Vec<Button>>> = Rc::new(RefCell::new(Vec::new()));
    // 需要保存按钮用于 active 样式
    let all_btns: Rc<RefCell<Vec<Button>>> = Rc::new(RefCell::new(Vec::new()));
    for (b, u, ci) in btn_pairs {
        all_btns.borrow_mut().push(b.clone());
        let all = all_btns.clone();
        b.connect_clicked(move |_| {
            for (i, bb) in all.borrow().iter().enumerate() { if i == ci { bb.style_context().add_class("active"); } else { bb.style_context().remove_class("active"); } }
            if ci == 0 { u.content.set_visible_child_name("page_hw"); u.tip.set_text("硬件信息"); } else { u.content.set_visible_child_name(&format!("page_{}", ci)); u.tip.set_text("提示：单击选择工具可查看工具说明，双击可启动工具。"); }
            *u.current.borrow_mut() = ci;
        });
    }
    let _ = (&ui_setup, &pairs_for_cb); if let Some(first) = all_btns.borrow().first() { first.emit_clicked(); }
    win.connect_destroy(|_| gtk::main_quit()); win.show_all(); gtk::main();
}
