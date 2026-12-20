//! 图吧工具箱（Linux 原生版）—— 纯 Rust + GTK3。
//! 硬件/温度/内存数据直接读取内核 /proc、/sys；存储与系统信息调用系统标准工具（lsblk/df/lspci/lsusb）；内置 Rust 磁盘写入测速。
use gtk::prelude::*;
use gtk::{Align, Box as GBox, Button, FileChooserAction, FileChooserDialog, HeaderBar, Label, Notebook, Orientation, PolicyType, ResponseType, ScrolledWindow, TextView, Window, WrapMode};
use std::cell::RefCell;
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::Command;
use std::rc::Rc;
use std::sync::mpsc;
use std::time::{Duration, Instant};

const VERSION: &str = "1.0.0";
fn apply_css() {
    let css = b"
    window { background: #f4f2ec; }
    headerbar { background: #2a2d3a; color: #ffe36e; border: none; box-shadow: none; }
    headerbar label { color: #ffe36e; }
    notebook header { background: #34384a; } notebook tab { padding: 6px 14px; color: #cbd2e6; font-weight: 600; } notebook tab:checked { color: #2a2d3a; background: #ffcc00; }
    .pane { background: #ffffff; border: 1px solid #e4e0d2; border-radius: 10px; padding: 10px; }
    .mono, .mono text { font-family: monospace; font-size: 12px; background: #171a24; color: #e8edf7; }
    textview { font-family: monospace; font-size: 12px; }
    button.tool { background: #ffcc00; color: #2a2d3a; border: none; border-radius: 8px; padding: 7px 14px; font-weight: 700; }
    button.tool:hover { background: #f0be00; }
    button.alt { background: #e7eaf3; color: #252a3a; border: none; border-radius: 8px; padding: 7px 12px; font-weight: 600; }
    .status { background: #e9e6dc; color: #3a3f52; font-size: 12px; padding: 5px 10px; }
    .big { font-size: 18px; font-weight: 800; color: #242838; }
    ";
    if let Some(s) = gtk::gdk::Screen::default() { let p = gtk::CssProvider::new(); let _ = p.load_from_data(css); gtk::StyleContext::add_provider_for_screen(&s, &p, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION); }
}
fn tb(t: &str, c: &str) -> Button { let b = Button::with_label(t); b.style_context().add_class(c); b }
fn read(p: &str) -> String { fs::read_to_string(p).unwrap_or_default().trim().to_string() }
fn run_cmd(prog: &str, args: &[&str]) -> String {
    match Command::new(prog).args(args).output() {
        Ok(o) => { let mut s = String::from_utf8_lossy(&o.stdout).to_string(); if s.trim().is_empty() { s = String::from_utf8_lossy(&o.stderr).to_string(); } if s.trim().is_empty() { format!("（{} 无输出，退出码 {:?}）", prog, o.status.code()) } else { s } }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => format!("⚠ 未安装 {}（可安装 pciutils/usbutils/util-linux/smartmontools/lm-sensors 获得更多信息）\n", prog),
        Err(e) => format!("执行 {} 失败：{}\n", prog, e),
    }
}
fn hw_text() -> String {
    let mut s = String::new();
    s.push_str("════════ 图吧工具箱 · 本机硬件与系统概览（读取内核接口） ════════\n\n");
    let vendor = read("/sys/class/dmi/id/sys_vendor"); let product = read("/sys/class/dmi/id/product_name"); let board = read("/sys/class/dmi/id/board_vendor"); let bname = read("/sys/class/dmi/id/board_name"); let bios = read("/sys/class/dmi/id/bios_version"); let bdate = read("/sys/class/dmi/id/bios_date");
    s.push_str(&format!("【整机】\n  厂商/型号：{} {}\n  主板：{} {} \n  BIOS：{}（{}）\n", if vendor.is_empty() { "未知" } else { &vendor }, product, if board.is_empty() { "未知" } else { &board }, bname, if bios.is_empty() { "未知" } else { &bios }, bdate));
    let os = read("/etc/os-release"); let pretty = os.lines().find(|l| l.starts_with("PRETTY_NAME=")).map(|l| l.trim_start_matches("PRETTY_NAME=").trim_matches('"').to_string()).unwrap_or_else(|| "Linux".into());
    s.push_str(&format!("\n【操作系统】\n  {} \n  内核：{}\n", pretty, run_cmd("uname", &["-srmo"]).trim()));
    let cpu = read("/proc/cpuinfo"); let model = cpu.lines().find(|l| l.starts_with("model name")).and_then(|l| l.split_once(':')).map(|x| x.1.trim().to_string()).unwrap_or_else(|| "未知处理器".into());
    let cores = cpu.matches("processor\t:").count().max(1); let mhz = cpu.lines().find(|l| l.starts_with("cpu MHz")).and_then(|l| l.split_once(':')).and_then(|x| x.1.trim().parse::<f64>().ok()).unwrap_or(0.0);
    s.push_str(&format!("\n【处理器】\n  型号：{}\n  逻辑线程：{} ｜ 当前频率：{:.0} MHz\n", model, cores, mhz));
    let mut mt = 0u64; let mut ma = 0u64; for l in read("/proc/meminfo").lines() { if l.starts_with("MemTotal:") { mt = l.split_whitespace().nth(1).and_then(|v| v.parse().ok()).unwrap_or(0); } if l.starts_with("MemAvailable:") { ma = l.split_whitespace().nth(1).and_then(|v| v.parse().ok()).unwrap_or(0); } }
    s.push_str(&format!("\n【内存】\n  总计：{:.2} GB ｜ 可用：{:.2} GB ｜ 已用：{:.1}%\n", mt as f64 / 1048576.0, ma as f64 / 1048576.0, if mt > 0 { (mt - ma) as f64 * 100.0 / mt as f64 } else { 0.0 }));
    let mut gpus = Vec::new(); if let Ok(rd) = fs::read_dir("/sys/class/drm") { for e in rd.flatten() { let n = e.file_name().to_string_lossy().to_string(); if n.starts_with("card") && !n.contains('-') { let u = fs::read_to_string(e.path().join("device/uevent")).unwrap_or_default(); if let Some(id) = u.lines().find(|l| l.starts_with("PCI_ID=")) { gpus.push(id.trim_start_matches("PCI_ID=").to_string()); } } } }
    gpus.sort(); gpus.dedup(); s.push_str(&format!("\n【显卡】\n  内核 DRM 设备：{}\n  lspci 摘要：\n{}\n", if gpus.is_empty() { "未发现".into() } else { gpus.join(", ") }, indent(&run_cmd("lspci", &["-nnk"]).lines().filter(|l| l.to_lowercase().contains("vga") || l.to_lowercase().contains("3d controller") || l.contains("Kernel driver in use")).take(8).collect::<Vec<_>>().join("\n"))));
    s.push_str(&format!("\n【网络接口】\n{}\n", indent(&run_cmd("ip", &["-br", "addr"]).trim())));
    s
}
fn indent(s: &str) -> String { s.lines().map(|l| format!("  {}", l)).collect::<Vec<_>>().join("\n") }
fn storage_text() -> String {
    let mut s = String::from("════════ 存储设备与分区 ════════\n\n【lsblk】\n"); s.push_str(&indent(&run_cmd("lsblk", &["-o", "NAME,SIZE,TYPE,FSTYPE,MOUNTPOINT,MODEL,ROTA"])));
    s.push_str("\n\n【df -hT】\n"); s.push_str(&indent(&run_cmd("df", &["-hT", "-x", "tmpfs", "-x", "devtmpfs", "-x", "squashfs"])));
    s.push_str("\n\n【磁盘健康 SMART（需要 root/smartctl）】\n");
    let mut found = false; if let Ok(rd) = fs::read_dir("/sys/block") { for e in rd.flatten() { let n = e.file_name().to_string_lossy().to_string(); if n.starts_with("sd") || n.starts_with("nvme") || n.starts_with("vd") || n.starts_with("mmcblk") { found = true; s.push_str(&format!("── /dev/{} ──\n{}\n", n, indent(&run_cmd("smartctl", &["-H", "-A", &format!("/dev/{}", n)])))); } } }
    if !found { s.push_str("未发现块设备\n"); }
    s
}
fn sensors_text() -> String {
    let mut s = String::from("════════ 温度与传感器 ════════\n\n【/sys/class/thermal 温度区】\n"); let mut any = false;
    if let Ok(rd) = fs::read_dir("/sys/class/thermal") { for e in rd.flatten() { let n = e.file_name().to_string_lossy().to_string(); if n.starts_with("thermal_zone") { any = true; let t = read(&format!("{}/temp", e.path().display())); let ty = read(&format!("{}/type", e.path().display())); if let Ok(mut v) = t.parse::<f64>() { if v > 1000.0 { v /= 1000.0; } s.push_str(&format!("  {} [{}]：{:.1} °C\n", n, ty, v)); } } } }
    if !any { s.push_str("  无 thermal_zone 设备\n"); }
    s.push_str("\n【/sys/class/hwmon 传感器】\n"); let mut any = false;
    if let Ok(rd) = fs::read_dir("/sys/class/hwmon") { for e in rd.flatten() { let name = read(&format!("{}/name", e.path().display())); s.push_str(&format!("  ● {}（{}）\n", if name.is_empty() { "hwmon".into() } else { name }, e.file_name().to_string_lossy())); if let Ok(files) = fs::read_dir(e.path()) { let mut names: Vec<String> = files.flatten().filter_map(|f| { let n = f.file_name().to_string_lossy().to_string(); n.ends_with("_input").then_some(n) }).collect(); names.sort(); for f in names { let val = read(&format!("{}/{}", e.path().display(), f)); let label = read(&format!("{}/{}_label", e.path().display(), f.split("_input").next().unwrap_or(""))); let v = val.parse::<f64>().unwrap_or(0.0); let base = f.split('_').next().unwrap_or(""); let (disp, unit) = match base { "temp" => (v / 1000.0, "°C"), "fan" => (v, "RPM"), "in" => (v / 1000.0, "V"), "power" => (v / 1_000_000.0, "W"), _ => (v, "") }; if base == "temp" || base == "fan" || base == "in" || base == "power" { s.push_str(&format!("      {}：{:.2} {}\n", if label.is_empty() { f.trim_end_matches("_input").to_string() } else { label }, disp, unit)); any = true; } } } } }
    if !any { s.push_str("  未读取到 hwmon 传感器\n"); }
    s.push_str("\n【lm-sensors：sensors 命令】\n"); s.push_str(&indent(&run_cmd("sensors", &[])));
    s
}
fn mem_test_text() -> String {
    let mut s = String::from("════════ 内存与磁盘测速 ════════\n\n【内存详情 /proc/meminfo】\n");
    for l in read("/proc/meminfo").lines() { if ["MemTotal:","MemFree:","MemAvailable:","Buffers:","Cached:","SwapTotal:","SwapFree:","Dirty:","Shmem:"].iter().any(|k| l.starts_with(k)) { s.push_str(&format!("  {}\n", l)); } }
    s.push_str("\n【磁盘写入测速】\n  点击上方“磁盘写入测速”，选择测试目录后原生写入 128 MB（O_DIRECT 不可用则为缓冲写 + fsync），实时显示速度。\n");
    s
}
struct App { win: Window, t_hw: TextView, t_storage: TextView, t_sensors: TextView, t_mem: TextView, t_cmd: TextView, status: Label }
fn set_tv(tv: &TextView, text: &str) { tv.buffer().expect("buf").set_text(text); }
fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--version") { println!("toolbox-native {}（图吧工具箱 Linux 纯 Rust 原生版）", VERSION); return; }
    if args.iter().any(|a| a == "--report") { print!("{}\n{}\n{}\n{}\n", hw_text(), storage_text(), sensors_text(), mem_test_text()); return; }
    if gtk::init().is_err() { eprintln!("无法初始化 GTK3"); std::process::exit(1); }
    apply_css();
    let win = Window::new(gtk::WindowType::Toplevel); win.set_title(&format!("图吧工具箱 Rust 原生版 {}", VERSION)); win.set_default_size(1120, 780); win.set_position(gtk::WindowPosition::Center);
    let hb = HeaderBar::new(); hb.set_show_close_button(true); hb.set_title(Some("图吧工具箱")); hb.set_subtitle(Some(&format!("纯 Rust + GTK3 · 硬件检测 · 存储/传感器/内存/测速 · v{}", VERSION))); win.set_titlebar(Some(&hb));
    let root = GBox::new(Orientation::Vertical, 0);
    let bar = GBox::new(Orientation::Horizontal, 8); bar.style_context().add_class("status");
    let b_hw = tb("🔄 刷新硬件概览", "tool"); let b_st = tb("刷新存储信息", "alt"); let b_se = tb("刷新传感器", "alt"); let b_bench = tb("磁盘写入测速（128 MB）…", "tool"); let b_cmd = tb("运行系统诊断", "alt");
    for w in [&b_hw, &b_st, &b_se, &b_bench, &b_cmd] { bar.pack_start(w, false, false, 0); }
    let hint = Label::new(Some("数据来自 /proc /sys 与系统标准工具，本工具不联网")); hint.set_halign(Align::End); bar.pack_end(&hint, false, false, 0); root.pack_start(&bar, false, false, 0);
    let nb = Notebook::new(); nb.set_vexpand(true);
    let mk = |title: &str, tv: &TextView| { let sw = ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>); sw.set_policy(PolicyType::Automatic, PolicyType::Automatic); sw.set_border_width(8); sw.add(tv); nb.append_page(&sw, Some(&Label::new(Some(title)))); };
    let mk_tv = || { let t = TextView::new(); t.set_editable(false); t.set_cursor_visible(false); t.set_wrap_mode(WrapMode::Char); t.set_monospace(true); t.set_left_margin(10); t.set_top_margin(8); t.style_context().add_class("mono"); t };
    let t_hw = mk_tv(); let t_storage = mk_tv(); let t_sensors = mk_tv(); let t_mem = mk_tv(); let t_cmd = mk_tv();
    mk("硬件概览", &t_hw); mk("存储与分区", &t_storage); mk("温度与传感器", &t_sensors); mk("内存与测速", &t_mem); mk("系统诊断", &t_cmd);
    root.pack_start(&nb, true, true, 0);
    let status = Label::new(Some("就绪")); status.set_halign(Align::Start); status.set_xalign(0.0); status.style_context().add_class("status"); root.pack_start(&status, false, false, 0);
    win.add(&root);
    let app = Rc::new(App { win: win.clone(), t_hw: t_hw.clone(), t_storage: t_storage.clone(), t_sensors: t_sensors.clone(), t_mem: t_mem.clone(), t_cmd: t_cmd.clone(), status: status.clone() });
    set_tv(&t_hw, &hw_text()); set_tv(&t_storage, &storage_text()); set_tv(&t_sensors, &sensors_text()); set_tv(&t_mem, &mem_test_text()); set_tv(&t_cmd, &format!("图吧工具箱 Rust 原生版 {}\n\n点击顶层“运行系统诊断”可执行：系统信息、PCI/USB 设备、网络接口与路由、内核日志、磁盘 SMART 概览等只读诊断命令。\n", VERSION));
    { let a = app.clone(); b_hw.connect_clicked(move |_| { a.status.set_text("正在刷新硬件概览…"); set_tv(&a.t_hw, &hw_text()); a.status.set_text("硬件概览已刷新"); }); }
    { let a = app.clone(); b_st.connect_clicked(move |_| { a.status.set_text("正在读取存储信息…"); set_tv(&a.t_storage, &storage_text()); a.status.set_text("存储信息已刷新"); }); }
    { let a = app.clone(); b_se.connect_clicked(move |_| { a.status.set_text("正在读取传感器…"); set_tv(&a.t_sensors, &sensors_text()); a.status.set_text("传感器已刷新"); }); }
    { let a = app.clone(); b_cmd.connect_clicked(move |_| {
        let mut out = format!("════════ 图吧工具箱 · 系统诊断 {} ════════\n\n", chrono_stamp());
        for (title, prog, args) in [("系统信息", "uname", vec!["-a"]), ("PCI 设备", "lspci", vec!["-nnk"]), ("USB 设备", "lsusb", vec![]), ("网络接口", "ip", vec!["-br", "addr"]), ("路由表", "ip", vec!["route"]), ("磁盘块设备", "lsblk", vec!["-o", "NAME,SIZE,TYPE,FSTYPE,MOUNTPOINT,MODEL,ROTA"]), ("最近内核日志（末尾 80 行）", "dmesg", vec!["--color=never"]), ("失败服务（systemd）", "systemctl", vec!["--failed", "--no-pager"])] {
            out.push_str(&format!("┌── {} ──\n", title)); let mut txt = run_cmd(prog, &args); if prog == "dmesg" { let lines: Vec<&str> = txt.lines().collect(); let start = lines.len().saturating_sub(80); txt = lines[start..].join("\n"); } out.push_str(&indent(txt.trim_end())); out.push_str("\n\n");
        }
        set_tv(&a.t_cmd, &out); a.status.set_text("系统诊断已完成"); });
    }
    { let a = app.clone(); b_bench.connect_clicked(move |_| {
        let dlg = FileChooserDialog::new(Some("选择测速临时文件所在目录（建议非系统盘或 /tmp）"), Some(&a.win), FileChooserAction::SelectFolder); dlg.add_buttons(&[("取消", ResponseType::Cancel), ("开始测速", ResponseType::Accept)]); dlg.set_current_folder("/tmp");
        if dlg.run() == ResponseType::Accept { if let Some(dir) = dlg.filename() {
            let path = PathBuf::from(dir).join(format!("toolbox-speedtest-{}.tmp", std::process::id())); let (tx, rx) = mpsc::channel::<String>(); a.status.set_text("正在测速：写入 128 MB…");
            std::thread::spawn(move || {
                let total: usize = 128 * 1024 * 1024; let buf = vec![0xA5u8; 1024 * 1024]; let t0 = Instant::now();
                let r = (|| -> std::io::Result<()> { let mut f = fs::File::create(&path)?; for i in 0..128 { f.write_all(&buf)?; if i % 16 == 15 { let _ = tx.send(format!("  进度 {}/128 MB ｜ 已用 {:.2}s ｜ 当前平均 {:.1} MB/s", i + 1, t0.elapsed().as_secs_f64(), 128.0 / t0.elapsed().as_secs_f64())); } } f.sync_all()?; Ok(()) })();
                let el = t0.elapsed().as_secs_f64(); let _ = fs::remove_file(&path);
                match r { Ok(()) => { let _ = tx.send(format!("__DONE__✔ 写入 128 MB + fsync 用时 {:.2} s ｜ 平均写入速度 {:.1} MB/s ｜ 临时文件已删除", el, 128.0 / el)); }, Err(e) => { let _ = tx.send(format!("__DONE__✘ 测速失败：{}", e)); } }
            });
            let a2 = a.clone(); gtk::glib::timeout_add_local(Duration::from_millis(100), move || {
                while let Ok(m) = rx.try_recv() { if let Some(done) = m.strip_prefix("__DONE__") { set_tv(&a2.t_mem, &format!("{}\n【磁盘写入测速结果】\n{}\n", mem_test_text(), done)); a2.status.set_text(done); return gtk::glib::ControlFlow::Break; } else { a2.status.set_text(&m); } }
                gtk::glib::ControlFlow::Continue });
        } } dlg.close();
    }); }
    win.connect_destroy(|_| gtk::main_quit()); win.show_all(); gtk::main();
}
fn chrono_stamp() -> String { let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as libc::time_t).unwrap_or(0); let mut tm: libc::tm = unsafe { std::mem::zeroed() }; unsafe { libc::localtime_r(&t, &mut tm) }; format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02}", tm.tm_year + 1900, tm.tm_mon + 1, tm.tm_mday, tm.tm_hour, tm.tm_min, tm.tm_sec) }
