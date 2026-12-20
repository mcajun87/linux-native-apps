//! 搞机助手（Odin4 线刷 + ADB 快捷工具）—— 纯 Rust + GTK3 原生界面。
//! 刷机底层调用 Linux 原生 odin4（Llucs/odin4，Thor 协议）；本程序只负责选固件、检测设备、拼参数、显示日志与确认。
use gtk::prelude::*;
use gtk::{Align, Box as GBox, Button, CheckButton, Entry, FileChooserAction, FileChooserDialog, HeaderBar, Label, Orientation, PolicyType, ResponseType, ScrolledWindow, TextView, Window, WrapMode};
use std::cell::{Cell, RefCell};
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::rc::Rc;
use std::sync::mpsc::{self, Sender};
use std::time::Duration;

const VERSION: &str = "1.0.0";
fn which(name: &str) -> Option<PathBuf> {
    for d in std::env::var("PATH").unwrap_or_default().split(':') {
        if d.is_empty() { continue; }
        let p = std::path::Path::new(d).join(name);
        if p.is_file() { return Some(p); }
    }
    None
}
fn apply_css() {
    let css = b"
    window { background: #f5f7fb; }
    .card { background: #ffffff; border: 1px solid #e4e7ef; border-radius: 12px; padding: 12px; }
    .title { font-size: 16px; font-weight: 700; color: #16213a; }
    .sub { color: #5c667a; font-size: 12px; }
    .key { color: #6a7388; font-size: 12px; }
    .val { color: #1d2433; font-weight: 700; }
    .hint { color: #8a6a1f; background: #fff8e6; border: 1px solid #f2dfae; border-radius: 8px; padding: 8px; }
    .dangerhint { color: #9a2b1c; background: #fff1ee; border: 1px solid #ffc9bf; border-radius: 8px; padding: 8px; }
    button.primary { background: #1668ff; color: #fff; border: none; border-radius: 8px; padding: 7px 14px; font-weight: 700; }
    button.primary:hover { background: #0f57dd; }
    button.normal { background: #eef1f8; color: #1c2436; border: none; border-radius: 8px; padding: 7px 11px; }
    button.normal:hover { background: #e3e8f3; }
    button.danger { background: #e5484d; color: #fff; border: none; border-radius: 8px; padding: 7px 16px; font-weight: 700; }
    button.danger:disabled { background: #f0b4b6; }
    textview { font-family: monospace; font-size: 11px; }
    entry { border-radius: 8px; padding: 5px 7px; }
    ";
    if let Some(screen) = gtk::gdk::Screen::default() {
        let p = gtk::CssProvider::new();
        let _ = p.load_from_data(css);
        gtk::StyleContext::add_provider_for_screen(&screen, &p, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
    }
}
fn label(text: &str, cls: &str) -> Label { let l = Label::new(Some(text)); l.set_halign(Align::Start); l.set_xalign(0.0); l.style_context().add_class(cls); l }
fn btn(text: &str, cls: &str) -> Button { let b = Button::with_label(text); b.style_context().add_class(cls); b }

struct App {
    win: Window, tv: TextView, tx: Sender<String>,
    f_bl: Entry, f_ap: Entry, f_cp: Entry, f_csc: Entry, f_ums: Entry, f_dev: Entry, f_serial: Entry,
    cb_check: CheckButton, cb_reboot: CheckButton, cb_redl: CheckButton, cb_unknown: CheckButton, cb_efs: CheckButton, cb_bl: CheckButton,
    btn_flash: Button, btn_stop: Button, pid: Cell<Option<i32>>, busy: Cell<bool>,
    status: Label, hint: Label,
    /// 只有用户确认后的刷写动作才进入此队列（check-only / 设备检测直接执行）
    pending_flash: RefCell<Option<Vec<String>>>,
}
impl App {
    fn log(&self, msg: &str) {
        let buf = self.tv.buffer().expect("buf");
        let stamp = chrono::Local::now().format("%H:%M:%S");
        buf.insert(&mut buf.end_iter(), &format!("[{}] {}\n", stamp, msg));
        if let Some(m) = buf.get_insert() { self.tv.scroll_to_mark(&m, 0.0, false, 0.0, 0.0); }
    }
    fn refresh_status(&self) {
        let odin = which("odin4"); let adb = which("adb"); let fb = which("fastboot");
        let odin_txt = match &odin {
            Some(p) => Command::new(p).arg("-v").output().ok().map(|o| String::from_utf8_lossy(&o.stdout).lines().next().unwrap_or("").trim().to_string()).filter(|s| !s.is_empty()).unwrap_or_else(|| format!("{}", p.display())),
            None => "未找到 odin4".into(),
        };
        self.status.set_text(&format!("后端：odin4［{}］ · adb［{}］ · fastboot［{}］", odin_txt, adb.map(|p| p.display().to_string()).unwrap_or_else(|| "未找到".into()), fb.map(|p| p.display().to_string()).unwrap_or_else(|| "未找到".into())));
        if odin.is_none() {
            self.hint.set_text("未检测到 odin4：请从 github.com/Llucs/odin4/releases 下载 v7.3.1 Linux 版本并放到 PATH（如 /usr/local/bin/odin4），或将 USB 规则安装到 /etc/udev/rules.d/60-odin4.rules。ADB 快捷工具需要 android-tools-adb / android-tools-fastboot。");
            self.hint.set_visible(true);
            self.btn_flash.set_sensitive(false);
        } else {
            self.hint.set_visible(false);
            self.btn_flash.set_sensitive(!self.busy.get());
        }
    }
    fn spawn_stream(&self, program: String, args: Vec<String>, label_text: &str) {
        if self.busy.get() { self.log("已有任务在运行，请等待完成或点停止"); return; }
        self.log(&format!("$ {} {}", program, args.join(" ")));
        let mut cmd = Command::new(&program);
        cmd.args(&args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).process_group(0);
        let mut child = match cmd.spawn() { Ok(c) => c, Err(e) => { self.log(&format!("启动 {} 失败：{}", label_text, e)); return; } };
        let pid = child.id() as i32;
        self.pid.set(Some(pid)); self.busy.set(true);
        self.btn_stop.set_sensitive(true); self.btn_flash.set_sensitive(false);
        let tx = self.tx.clone(); let txe = self.tx.clone();
        if let Some(o) = child.stdout.take() {
            let prog = program.clone();
            std::thread::spawn(move || {
                use std::io::{BufRead, BufReader};
                for line in BufReader::new(o).lines().map_while(Result::ok) { let _ = tx.send(format!("{}  {}", if prog.ends_with("odin4") { "[odin4]" } else { "[out]" }, line)); }
            });
        }
        if let Some(e) = child.stderr.take() {
            std::thread::spawn(move || {
                use std::io::{BufRead, BufReader};
                for line in BufReader::new(e).lines().map_while(Result::ok) { let _ = txe.send(format!("[stderr] {}", line)); }
            });
        }
        let txd = self.tx.clone();
        let lbl = label_text.to_string();
        std::thread::spawn(move || {
            let st = child.wait();
            let msg = match st { Ok(s) => format!("__DONE__{} 结束，退出码 {}", lbl, s.code().map(|c| c.to_string()).unwrap_or_else(|| "signal".into())), Err(e) => format!("__DONE__等待失败：{}", e) };
            let _ = txd.send(msg);
        });
    }
    fn pick_file(&self, entry: Entry, title: &str) {
        let dlg = FileChooserDialog::new(Some(title), Some(&self.win), FileChooserAction::Open);
        dlg.add_buttons(&[("取消", ResponseType::Cancel), ("选择", ResponseType::Accept)]);
        let f = gtk::FileFilter::new(); f.set_name(Some("三星固件 (*.tar, *.tar.md5, *.zip, *.lz4)")); f.add_pattern("*.tar"); f.add_pattern("*.md5"); f.add_pattern("*.zip"); f.add_pattern("*.lz4"); f.add_pattern("*.img"); dlg.add_filter(f);
        let fa = gtk::FileFilter::new(); fa.set_name(Some("所有文件")); fa.add_pattern("*"); dlg.add_filter(fa);
        let home = std::env::var("HOME").unwrap_or_default();
        for c in [PathBuf::from(&home).join("Downloads"), PathBuf::from("/mnt/d")] { if c.exists() { dlg.set_current_folder(c); break; } }
        if dlg.run() == ResponseType::Accept { if let Some(p) = dlg.filename() { entry.set_text(&p.to_string_lossy()); } }
        dlg.close();
    }
    fn build_odin_args(&self, check_only_override: Option<bool>) -> Result<Vec<String>, String> {
        let mut args: Vec<String> = Vec::new();
        let dev = self.f_dev.text().trim().to_string();
        if !dev.is_empty() { args.push("-d".into()); args.push(dev); }
        let mut any = false;
        for (flag, entry, name) in [("-b", &self.f_bl, "BL"), ("-a", &self.f_ap, "AP"), ("-c", &self.f_cp, "CP"), ("-s", &self.f_csc, "CSC"), ("-u", &self.f_ums, "UMS")] {
            let path = entry.text().trim().to_string();
            if path.is_empty() { continue; }
            if !std::path::Path::new(&path).is_file() { return Err(format!("{} 固件文件不存在：{}", name, path)); }
            args.push(flag.into()); args.push(path); any = true;
        }
        if !any { return Err("请至少选择一个固件文件（BL / AP / CP / CSC / UMS）".into()); }
        let check_only = check_only_override.unwrap_or_else(|| self.cb_check.is_active());
        if check_only { args.insert(0, "--check-only".into()); }
        if self.cb_reboot.is_active() { args.push("--reboot".into()); }
        if self.cb_redl.is_active() { args.push("--redownload".into()); }
        if self.cb_unknown.is_active() { args.push("--allow-unknown".into()); }
        if self.cb_efs.is_active() { args.push("--efs-clear".into()); }
        if self.cb_bl.is_active() { args.push("--bl-update".into()); }
        Ok(args)
    }
    fn on_flash(self: &Rc<Self>) {
        let odin = match which("odin4") { Some(p) => p, None => { self.log("未找到 odin4，无法刷写/校验。请先安装 odin4 并确保在 PATH 中"); return; } };
        let check_only = self.cb_check.is_active();
        let args = match self.build_odin_args(None) { Ok(a) => a, Err(e) => { self.log(&format!("参数错误：{}", e)); return; } };
        if check_only {
            self.log("开始校验 PIT 与固件（--check-only，不写入设备）…");
            self.spawn_stream(odin.to_string_lossy().to_string(), args, "odin4 校验");
            return;
        }
        // 刷写前必须二次确认
        let summary = format!("即将开始线刷写入设备！\n\n命令：odin4 {}\n\n请确认：\n• 已选择与机型匹配的 BL / AP / CP / CSC 固件\n• 数据线连接稳定、勿断电\n• 清楚刷机会清除数据\n\n点「确认刷入」才会真正执行。", args.join(" "));
        let odin_s = odin.to_string_lossy().to_string();
        let dlg = gtk::MessageDialog::new(Some(&self.win), gtk::DialogFlags::MODAL, gtk::MessageType::Warning, gtk::ButtonsType::None, &summary);
        dlg.set_title("确认线刷");
        dlg.add_button("取消", ResponseType::Cancel);
        dlg.add_button("确认刷入", ResponseType::Accept);
        let resp = dlg.run();
        dlg.close();
        if resp == ResponseType::Accept {
            self.log("用户已确认，开始 odin4 刷入…");
            self.spawn_stream(odin_s, args, "odin4 刷机");
        } else { self.log("已取消刷入（未向设备写入任何内容）"); }
    }
    fn on_adb(&self, kind: &str, apk: Option<String>) {
        let adb = match which("adb") { Some(p) => p.to_string_lossy().to_string(), None => { self.log("未找到 adb，请安装 android-tools-adb"); return; } };
        let mut args: Vec<String> = Vec::new();
        let serial = self.f_serial.text().trim().to_string();
        if !serial.is_empty() { args.push("-s".into()); args.push(serial); }
        match kind {
            "devices" => { args.push("devices".into()); args.push("-l".into()); }
            "sys" => { args.push("reboot".into()); }
            "rec" => { args.push("reboot".into()); args.push("recovery".into()); }
            "boot" => { args.push("reboot".into()); args.push("bootloader".into()); }
            "dl" => { args.push("reboot".into()); args.push("download".into()); }
            "install" => { args.push("install".into()); args.push("-r".into()); if let Some(p) = apk { args.push(p); } }
            _ => {}
        }
        self.spawn_stream(adb, args, "adb");
    }
    fn detect_all(&self) {
        if self.busy.get() { self.log("已有任务在运行，请等待完成或点停止"); return; }
        self.log("── 检测设备（adb / fastboot / odin4）────────────────");
        let mut script = String::from("set +e\n");
        match which("adb") { Some(p) => script.push_str(&format!("echo '== adb devices -l =='\n{} devices -l\n", p.display())), None => script.push_str("echo 'adb：未安装（apt install adb）'\n") }
        match which("fastboot") { Some(p) => script.push_str(&format!("echo '== fastboot devices =='\n{} devices\n", p.display())), None => script.push_str("echo 'fastboot：未安装（apt install fastboot）'\n") }
        match which("odin4") { Some(p) => script.push_str(&format!("echo '== odin4 -l =='\n{} -l\n", p.display())), None => script.push_str("echo 'odin4：未安装，Download Mode 检测不可用'\n") }
        script.push_str("exit 0");
        self.spawn_stream("/bin/sh".into(), vec!["-c".into(), script], "设备检测");
    }
    fn stop(&self) {
        if let Some(pid) = self.pid.get() { unsafe { libc::kill(-pid, libc::SIGTERM); } self.log(&format!("已发送停止信号（进程组 {}）", pid)); }
        else { self.log("当前没有运行中的任务"); }
    }
}

fn build_ui() -> Rc<App> {
    apply_css();
    let win = Window::new(gtk::WindowType::Toplevel);
    win.set_title("搞机助手");
    win.set_default_size(960, 760);
    let hb = HeaderBar::new(); hb.set_show_close_button(true);
    hb.set_title(Some("搞机助手 · Odin4 线刷与 ADB")); hb.set_subtitle(Some("纯 Rust + GTK3 原生界面 · 底层调用 odin4 / adb / fastboot"));
    win.set_titlebar(Some(&hb));
    let root = GBox::new(Orientation::Vertical, 10);
    root.set_margin_start(14); root.set_margin_end(14); root.set_margin_top(12); root.set_margin_bottom(14);
    win.add(&root);

    let top = GBox::new(Orientation::Horizontal, 8);
    root.pack_start(&top, false, false, 0);
    top.pack_start(&label("搞机助手", "title"), false, false, 0);
    let sp = GBox::new(Orientation::Horizontal, 0); top.pack_start(&sp, true, true, 0);
    let btn_detect = btn("检测设备（adb / fastboot / odin4）", "normal");
    top.pack_end(&btn_detect, false, false, 0);

    let status_card = GBox::new(Orientation::Vertical, 4); status_card.style_context().add_class("card");
    root.pack_start(&status_card, false, false, 0);
    let status = label("检测中…", "sub"); status_card.pack_start(&status, false, false, 0);
    let hint = label("", "hint"); hint.set_no_show_all(true); status_card.pack_start(&hint, false, false, 0);

    let fw_card = GBox::new(Orientation::Vertical, 6); fw_card.style_context().add_class("card");
    root.pack_start(&fw_card, false, false, 0);
    fw_card.pack_start(&label("Odin4 固件（三星 Download Mode / Thor 协议）", "title"), false, false, 0);
    let grid = gtk::Grid::new(); grid.set_column_spacing(8); grid.set_row_spacing(6); fw_card.pack_start(&grid, false, false, 0);
    let mut mk = |r: i32, key: &str, title: &str| -> (Entry, Button) {
        let k = label(key, "key"); let e = Entry::new(); e.set_placeholder_text(Some(".tar / .tar.md5 / .zip / .img")); e.set_width_chars(52);
        let b = btn("选择…", "normal");
        grid.attach(&k, 0, r, 1, 1); grid.attach(&e, 1, r, 1, 1); grid.attach(&b, 2, r, 1, 1);
        (e, b)
    };
    let (f_bl, b_bl) = mk(0, "BL 引导", "选择 BL 固件");
    let (f_ap, b_ap) = mk(1, "AP 系统", "选择 AP 固件");
    let (f_cp, b_cp) = mk(2, "CP 基带", "选择 CP 固件");
    let (f_csc, b_csc) = mk(3, "CSC 区域", "选择 CSC 固件");
    let (f_ums, b_ums) = mk(4, "UMS 存储", "选择 UMS 固件（可选）");
    let rdev = GBox::new(Orientation::Horizontal, 8); grid.attach(&rdev, 0, 5, 3, 1);
    rdev.pack_start(&label("指定 USB 设备：", "key"), false, false, 0);
    let f_dev = Entry::new(); f_dev.set_placeholder_text(Some("留空自动；如 /dev/bus/usb/001/002（来自 odin4 -l）")); f_dev.set_width_chars(44); rdev.pack_start(&f_dev, false, false, 0);

    let optrow = GBox::new(Orientation::Horizontal, 8); fw_card.pack_start(&optrow, false, false, 2);
    let cb_check = CheckButton::with_label("仅校验 PIT/固件（--check-only，不写入）");
    let cb_reboot = CheckButton::with_label("刷完重启（--reboot）");
    let cb_redl = CheckButton::with_label("重进 Download（--redownload）");
    let cb_unknown = CheckButton::with_label("允许未知分区（--allow-unknown）");
    let cb_efs = CheckButton::with_label("清 EFS（--efs-clear）");
    let cb_bl = CheckButton::with_label("BL 更新（--bl-update）");
    for c in [&cb_check, &cb_reboot, &cb_redl, &cb_unknown, &cb_efs, &cb_bl] { optrow.pack_start(c, false, false, 0); }

    let flash_row = GBox::new(Orientation::Horizontal, 8); fw_card.pack_start(&flash_row, false, false, 2);
    let btn_flash = btn("开始刷入（需确认）", "danger");
    let btn_stop = btn("停止", "normal"); btn_stop.set_sensitive(false);
    let warn = label("提示：现代三星机型优先用 odin4；先点「仅校验」可检查固件与 PIT 是否匹配。旧机型/特殊固件可配合 heimdall。", "sub");
    flash_row.pack_start(&btn_flash, false, false, 0); flash_row.pack_start(&btn_stop, false, false, 0); flash_row.pack_start(&warn, false, false, 0);

    let adb_card = GBox::new(Orientation::Vertical, 6); adb_card.style_context().add_class("card");
    root.pack_start(&adb_card, false, false, 0);
    adb_card.pack_start(&label("ADB 快捷工具（设备开机 / Recovery / 已连 USB 调试）", "title"), false, false, 0);
    let adb_row = GBox::new(Orientation::Horizontal, 8); adb_card.pack_start(&adb_row, false, false, 0);
    adb_row.pack_start(&label("序列号（可选）：", "key"), false, false, 0);
    let f_serial = Entry::new(); f_serial.set_placeholder_text(Some("留空=唯一设备")); f_serial.set_width_chars(20); adb_row.pack_start(&f_serial, false, false, 0);
    let ba1 = btn("查看设备信息", "normal"); let ba2 = btn("重启系统", "normal"); let ba3 = btn("重启 Recovery", "normal");
    let ba4 = btn("重启 Bootloader", "normal"); let ba5 = btn("重启 Download", "normal"); let ba6 = btn("安装 APK…", "normal");
    for b in [&ba1, &ba2, &ba3, &ba4, &ba5, &ba6] { adb_row.pack_start(b, false, false, 0); }

    let log_card = GBox::new(Orientation::Vertical, 4); log_card.style_context().add_class("card");
    root.pack_start(&log_card, true, true, 0);
    log_card.pack_start(&label("执行日志", "key"), false, false, 0);
    let sw = ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>);
    sw.set_policy(PolicyType::Automatic, PolicyType::Automatic); sw.set_min_content_height(190);
    let tv = TextView::new(); tv.set_editable(false); tv.set_cursor_visible(false); tv.set_wrap_mode(WrapMode::WordChar);
    tv.set_left_margin(8); tv.set_right_margin(8); tv.set_top_margin(6); tv.set_bottom_margin(6);
    sw.add(&tv); log_card.pack_start(&sw, true, true, 0);

    let (tx, rx) = mpsc::channel::<String>();
    let app = Rc::new(App {
        win: win.clone(), tv, tx, f_bl, f_ap, f_cp, f_csc, f_ums, f_dev, f_serial,
        cb_check, cb_reboot, cb_redl, cb_unknown, cb_efs, cb_bl,
        btn_flash: btn_flash.clone(), btn_stop: btn_stop.clone(), pid: Cell::new(None), busy: Cell::new(false),
        status, hint, pending_flash: RefCell::new(None),
    });

    for (b, e, t) in [(&b_bl, &app.f_bl, "选择 BL 固件"), (&b_ap, &app.f_ap, "选择 AP 固件"), (&b_cp, &app.f_cp, "选择 CP 固件"), (&b_csc, &app.f_csc, "选择 CSC 固件"), (&b_ums, &app.f_ums, "选择 UMS 固件")] {
        let u = app.clone(); let en = e.clone(); let title = t.to_string();
        b.connect_clicked(move |_| u.pick_file(en.clone(), &title));
    }
    { let u = app.clone(); btn_detect.connect_clicked(move |_| u.detect_all()); }
    { let u = app.clone(); btn_flash.connect_clicked(move |_| u.on_flash()); }
    { let u = app.clone(); btn_stop.connect_clicked(move |_| u.stop()); }
    { let u = app.clone(); ba1.connect_clicked(move |_| u.on_adb("devices", None)); }
    { let u = app.clone(); ba2.connect_clicked(move |_| u.on_adb("sys", None)); }
    { let u = app.clone(); ba3.connect_clicked(move |_| u.on_adb("rec", None)); }
    { let u = app.clone(); ba4.connect_clicked(move |_| u.on_adb("boot", None)); }
    { let u = app.clone(); ba5.connect_clicked(move |_| u.on_adb("dl", None)); }
    {
        let u = app.clone();
        ba6.connect_clicked(move |_| {
            let dlg = FileChooserDialog::new(Some("选择 APK 安装包"), Some(&u.win), FileChooserAction::Open);
            dlg.add_buttons(&[("取消", ResponseType::Cancel), ("安装", ResponseType::Accept)]);
            let f = gtk::FileFilter::new(); f.set_name(Some("Android 安装包 (*.apk)")); f.add_pattern("*.apk"); f.add_pattern("*.APK"); dlg.add_filter(f);
            if dlg.run() == ResponseType::Accept { if let Some(p) = dlg.filename() { u.on_adb("install", Some(p.to_string_lossy().to_string())); } }
            dlg.close();
        });
    }
    {
        let u = app.clone();
        gtk::glib::timeout_add_local(Duration::from_millis(80), move || {
            while let Ok(line) = rx.try_recv() {
                if let Some(rest) = line.strip_prefix("__DONE__") {
                    u.log(&rest);
                    u.busy.set(false); u.pid.set(None); u.btn_stop.set_sensitive(false);
                    u.refresh_status();
                } else { u.log(&line); }
            }
            gtk::glib::ControlFlow::Continue
        });
    }

    app.log(&format!("搞机助手 {} 已启动。刷机底层：odin4（Thor 协议，Llucs/odin4）；ADB：adb / fastboot。", VERSION));
    app.refresh_status();
    win.show_all();
    if !app.hint.is_visible() { app.hint.hide(); }
    app
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--version") { println!("odin-assistant {}", VERSION); return; }
    if args.iter().any(|a| a == "--detect") {
        for (n, p) in [("odin4", which("odin4")), ("adb", which("adb")), ("fastboot", which("fastboot")), ("heimdall", which("heimdall"))] {
            println!("{}: {}", n, p.map(|x| x.display().to_string()).unwrap_or_else(|| "未找到".into()));
        }
        return;
    }
    if gtk::init().is_err() { eprintln!("无法初始化 GTK3（请检查 DISPLAY / WAYLAND_DISPLAY）"); std::process::exit(1); }
    let app = build_ui();
    let w = app.win.clone(); w.connect_destroy(|_| gtk::main_quit());
    gtk::main();
    let _keep = app;
}
