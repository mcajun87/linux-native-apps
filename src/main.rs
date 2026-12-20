//! DeepSeek Harness Linux 原生控制台 2.0 —— 纯 Rust + GTK3。
//! 参考官方开源仓库 deepseek-ai/deepseek-harness（MIT）的 dsh CLI 协议，以及社区项目
//! web-casa/DeepSeek-Harness-Desktop（MIT）的 sidecar 进程管理与有界行读取思路；
//! 本程序不内嵌网页/WebView，不复制 Electron/Tauri 外壳，只以原生 GTK3 界面驱动官方 CLI 后端。
use gtk::prelude::*;
use gtk::{Align, Box as GBox, Button, ComboBoxText, Entry, FileChooserAction, FileChooserDialog, Grid, HeaderBar, Label, Orientation, PolicyType, ResponseType, ScrolledWindow, Stack, StackSwitcher, TextView, Window, WrapMode};
use serde::{Deserialize, Serialize};
use std::cell::{Cell, RefCell};
use std::fs;
use std::io::{BufRead, BufReader, Read};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::rc::Rc;
use std::sync::mpsc::{self, Sender};
use std::time::{Duration, Instant};

const APP: &str = "deepseek-harness-native";
const VERSION: &str = "2.0.0";
const DSH_PKG: &str = "@deepseek-ai/dsh@0.3.0-rc.4";
const MAX_LINE: usize = 16 * 1024;

#[derive(Serialize, Deserialize, Clone)]
struct Saved { workspace: String, profile: String, backend: String, custom_cmd: String }
impl Default for Saved {
    fn default() -> Self {
        let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".into());
        Self { workspace: home, profile: "headless".into(), backend: "auto".into(), custom_cmd: String::new() }
    }
}
#[derive(Serialize, Deserialize, Clone)]
struct SessionRec { time: String, profile: String, workspace: String, prompt: String, output: String, exit_code: i32, elapsed: f64 }
fn home_dir() -> PathBuf { PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| "/tmp".into())) }
fn cfg_dir() -> PathBuf {
    if let Ok(x) = std::env::var("XDG_CONFIG_HOME") { if !x.is_empty() { return PathBuf::from(x).join(APP); } }
    home_dir().join(".config").join(APP)
}
fn data_dir() -> PathBuf {
    if let Ok(x) = std::env::var("XDG_DATA_HOME") { if !x.is_empty() { return PathBuf::from(x).join(APP); } }
    home_dir().join(".local/share").join(APP)
}
fn dsh_home() -> PathBuf { std::env::var("DSH_HOME").ok().filter(|s| !s.is_empty()).map(PathBuf::from).unwrap_or_else(|| data_dir().join("dsh-home")) }
fn load_saved() -> Saved { fs::read_to_string(cfg_dir().join("state.json")).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default() }
fn save_saved(s: &Saved) { let _ = fs::create_dir_all(cfg_dir()); if let Ok(j) = serde_json::to_string_pretty(s) { let _ = fs::write(cfg_dir().join("state.json"), j); } }
fn which(name: &str) -> Option<PathBuf> {
    for d in std::env::var("PATH").unwrap_or_default().split(':') { if d.is_empty() { continue; } let p = Path::new(d).join(name); if p.is_file() { return Some(p); } }
    None
}
fn cmd_out(prog: &Path, args: &[&str]) -> String {
    Command::new(prog).args(args).env("DSH_HOME", dsh_home()).env("NO_COLOR", "1").output().map(|o| { let mut s = String::from_utf8_lossy(&o.stdout).trim().to_string(); if s.is_empty() { s = String::from_utf8_lossy(&o.stderr).trim().to_string(); } s }).unwrap_or_default()
}
fn version_txt(prog: &Path) -> String { cmd_out(prog, &["--version"]).lines().next().unwrap_or("").trim().to_string() }
fn apply_css() {
    let css = b"
    window { background: #eef2f9; }
    headerbar { background: #ffffff; color: #17213a; border-bottom: 1px solid #dde5f2; box-shadow: none; min-height: 46px; }
    headerbar label { color: #17213a; }
    .sidebar { background: #0e1a33; padding: 12px 10px; }
    .brand { color: #ffffff; font-size: 17px; font-weight: 800; padding: 6px 8px 2px 8px; }
    .brandsub { color: #8fa6cf; font-size: 11px; padding: 0 8px 10px 8px; }
    .nav { background: transparent; color: #c9d8f5; border: none; box-shadow: none; outline: none; background-image: none; border-radius: 9px; padding: 9px 12px; font-weight: 600; }
    .nav:hover { background: #1a2b50; }
    .nav.active { background: #2563eb; background-image: none; color: #ffffff; }
    .sidefoot { color: #6f86ad; font-size: 10px; padding: 8px; }
    .page { padding: 14px 16px; }
    .card { background: #ffffff; border: 1px solid #dde5f2; border-radius: 12px; padding: 12px; }
    .datacard { background: linear-gradient(135deg, #2563eb, #4f46e5); border-radius: 12px; padding: 12px; }
    .datacard label { color: #ffffff; }
    .big { font-size: 21px; font-weight: 800; color: #14203c; }
    .muted { color: #64748b; font-size: 12px; }
    .ok { color: #0f7b47; font-weight: 700; }
    .warn { color: #b45309; font-weight: 700; }
    button.primary { background: #2563eb; color: #ffffff; border: none; border-radius: 9px; padding: 8px 18px; font-weight: 800; }
    button.primary:hover { background: #1d4fd8; }
    button.normal { background: #edf2fb; color: #1b2b4b; border: none; border-radius: 9px; padding: 7px 12px; font-weight: 600; }
    button.normal:hover { background: #dfe8f7; }
    button.danger { background: #fee2e2; color: #b91c1c; border: none; border-radius: 9px; padding: 8px 15px; font-weight: 800; }
    button:disabled { opacity: 0.42; }
    entry, combobox button { border-radius: 9px; padding: 6px 9px; background: #ffffff; }
    textview.prompt { background: #ffffff; color: #17213a; border: 1px solid #d5deee; border-radius: 10px; padding: 8px; font-size: 13px; }
    textview.term, textview.term text { font-family: monospace; font-size: 12px; background: #0b1220; color: #dbe7ff; }
    .hint { color: #1e40af; background: #e8f0ff; border: 1px solid #c5d8ff; border-radius: 9px; padding: 8px 10px; font-size: 12px; }
    .hintwarn { color: #92400e; background: #fff7e6; border: 1px solid #f6dfae; border-radius: 9px; padding: 8px 10px; font-size: 12px; }
    list { background: #ffffff; }
    list row { padding: 9px 10px; border-bottom: 1px solid #edf1f7; }
    list row:selected { background: #dbeafe; }
    ";
    if let Some(s) = gtk::gdk::Screen::default() { let p = gtk::CssProvider::new(); if let Err(e) = p.load_from_data(css) { eprintln!("CSS: {}", e.message()); } gtk::StyleContext::add_provider_for_screen(&s, &p, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION); }
}
fn btn(t: &str, c: &str) -> Button { let b = Button::with_label(t); b.style_context().add_class(c); b }

struct Ui {
    win: Window, stack: Stack, nav: Vec<(Button, &'static str)>,
    ws: RefCell<String>, ws_label: Label, profile: ComboBoxText, custom: Entry,
    prompt: TextView, term: TextView, status: Label, hint: Label, run_btn: Button, stop_btn: Button,
    pid: Cell<Option<i32>>, busy: Cell<bool>, start_at: RefCell<Option<Instant>>, cur: RefCell<(String, String, String)>, tx: Sender<String>, saved: RefCell<Saved>,
    doctor: TextView, profile_list: gtk::ListBox, plugin_profile: Entry, plugin_pkg: Entry, plugin_log: TextView,
    sess_list: gtk::ListBox, sess_tv: TextView, sessions: RefCell<Vec<SessionRec>>,
}
impl Ui {
    fn log(&self, msg: &str) { let b = self.term.buffer().unwrap(); b.insert(&mut b.end_iter(), &format!("{}\n", msg)); if let Some(m) = b.get_insert() { self.term.scroll_to_mark(&m, 0.0, false, 0.0, 0.0); } }
    fn plog(&self, msg: &str) { let b = self.plugin_log.buffer().unwrap(); b.insert(&mut b.end_iter(), &format!("{}\n", msg)); }
    fn dlog(&self, msg: &str) { let b = self.doctor.buffer().unwrap(); b.insert(&mut b.end_iter(), &format!("{}\n", msg)); }
    fn refresh_side(&self) {
        let dsh = which("dsh"); let npx = which("npx"); let node = which("node");
        let nv = node.as_ref().map(|p| version_txt(p)).unwrap_or_else(|| "未安装".into());
        let dv = dsh.as_ref().map(|p| version_txt(p)).unwrap_or_else(|| "未安装".into());
        self.doctor.buffer().unwrap().set_text(&format!("DSH_HOME 隔离目录：{}\nNode：{}（{}）\n官方 dsh：{}（{}）\nnpx：{}\n本软件版本：{}（纯 Rust + GTK3）\n", dsh_home().display(), nv, node.as_ref().map(|p| p.display().to_string()).unwrap_or_default(), dv, dsh.as_ref().map(|p| p.display().to_string()).unwrap_or_default(), npx.as_ref().map(|p| p.display().to_string()).unwrap_or_default(), VERSION));
        let ok = dsh.as_ref().map(|p| { let s = format!("{:?} {}", p, version_txt(p)); s }).unwrap_or_default();
        self.status.set_text(&format!("官方后端：{} ｜ 配置目录：{}", if ok.contains("未安装") || ok.is_empty() { "将使用 npx 下载/调用官方 dsh".into() } else { format!("dsh {}", version_txt(dsh.as_ref().unwrap())) }, dsh_home().display()));
        self.refresh_profiles();
    }
    fn refresh_profiles(&self) {
        for ch in self.profile_list.children() { self.profile_list.remove(&ch); }
        let dir = dsh_home().join("profiles"); let mut names = Vec::new();
        if let Ok(rd) = fs::read_dir(&dir) { for e in rd.flatten() { if e.path().is_dir() { names.push(e.file_name().to_string_lossy().to_string()); } } }
        names.sort(); if names.is_empty() { names.push("headless（官方内置，首次运行时自动初始化）".into()); }
        for n in names { let l = Label::new(Some(&n)); l.set_halign(Align::Start); l.set_xalign(0.0); let r = gtk::ListBoxRow::new(); r.add(&l); self.profile_list.insert(&r, -1); }
    }
    fn refresh_sessions(&self) {
        for ch in self.sess_list.children() { self.sess_list.remove(&ch); }
        let dir = data_dir().join("sessions"); let mut v: Vec<SessionRec> = Vec::new();
        if let Ok(rd) = fs::read_dir(&dir) { let mut files: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.extension().and_then(|x| x.to_str()) == Some("json")).collect(); files.sort(); files.reverse(); for f in files.into_iter().take(50) { if let Ok(s) = fs::read_to_string(&f) { if let Ok(r) = serde_json::from_str::<SessionRec>(&s) { v.push(r); } } } }
        for r in &v { let t = format!("{} ｜ {} ｜ {} ｜ 退出码 {}", r.time, r.profile, if r.prompt.chars().count() > 34 { format!("{}…", r.prompt.chars().take(34).collect::<String>()) } else { r.prompt.clone() }, r.exit_code); let l = Label::new(Some(&t)); l.set_halign(Align::Start); l.set_xalign(0.0); l.set_ellipsize(gtk::pango::EllipsizeMode::End); let row = gtk::ListBoxRow::new(); row.add(&l); self.sess_list.insert(&row, -1); }
        *self.sessions.borrow_mut() = v;
    }
    fn run_job(&self, label: &str, prog: PathBuf, args: Vec<String>, cwd: Option<String>, output_to_term: bool) {
        if self.busy.get() { self.log("已有任务在运行，请先停止或等待完成"); return; }
        let (tx, rx) = mpsc::channel::<String>();
        self.busy.set(true); self.run_btn.set_sensitive(false); self.stop_btn.set_sensitive(true);
        if output_to_term { self.log(&format!("▶ {}：{} {}", label, prog.display(), args.join(" "))); }
        let env_home = dsh_home(); let _ = fs::create_dir_all(&env_home);
        let ui_log = self.term.clone(); let _ = ui_log; let _ = &tx;
        // 使用 UI 主通道 tx/rx 轮询输出
        let tx_shared = self.tx.clone(); let _ = tx_shared;
        // 当前实现：起线程并复用 Ui::log 的轮询通道（通过 glib 定时器无法直接拿到 &self 的 Sender，这里创建局部通道）
        drop(tx); drop(rx);
        let (ltx, lrx) = mpsc::channel::<String>();
        self.spawn_stream(label.to_string(), prog, args, cwd, env_home, ltx, output_to_term);
        let u = unsafe { &*(self as *const Ui) }; // 安全：Rc<Ui> 生命周期覆盖主循环；仅复制引用用于闭包捕获
        let weak_ref = u as *const Ui;
        gtk::glib::timeout_add_local(Duration::from_millis(50), move || {
            let u = unsafe { &*weak_ref };
            while let Ok(line) = lrx.try_recv() {
                if let Some(pid) = line.strip_prefix("__PID__") { if let Ok(p) = pid.parse::<i32>() { u.pid.set(Some(p)); } continue; }
                if let Some(rest) = line.strip_prefix("__EXIT__") {
                    let parts: Vec<&str> = rest.splitn(2, '|').collect(); let code: i32 = parts.first().and_then(|s| s.parse().ok()).unwrap_or(-1);
                    let el = u.start_at.borrow().and_then(|t| Some(t.elapsed().as_secs_f64())).unwrap_or(0.0);
                    if output_to_term { u.log(&format!("■ 进程结束，退出码 {}，耗时 {:.1}s", code, el)); }
                    u.finish_job(code, el, output_to_term);
                    return gtk::glib::ControlFlow::Break;
                } else if output_to_term { u.log(&line); }
            }
            gtk::glib::ControlFlow::Continue
        });
    }
    fn spawn_stream(&self, _label: String, prog: PathBuf, args: Vec<String>, cwd: Option<String>, env_home: PathBuf, ltx: Sender<String>, _to_term: bool) {
        self.start_at.replace(Some(Instant::now())); self.pid.set(None);
        std::thread::spawn(move || {
            let mut cmd = Command::new(&prog); cmd.args(&args).env("DSH_HOME", &env_home).env("NO_COLOR", "1").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).process_group(0);
            if let Some(c) = cwd { if Path::new(&c).is_dir() { cmd.current_dir(c); } }
            match cmd.spawn() {
                Ok(mut ch) => {
                    // 不跨线程共享 pid：通过 /proc 轮询? 用 pgid 已知为 ch.id()，此处发回特殊行供 UI 记录
                    let _ = ltx.send(format!("__PID__{}", ch.id()));
                    let out = ch.stdout.take(); let err = ch.stderr.take(); let tx1 = ltx.clone(); let tx2 = ltx.clone();
                    let h1 = std::thread::spawn(move || { if let Some(o) = out { read_bounded(o, tx1); } });
                    let h2 = std::thread::spawn(move || { if let Some(e) = err { read_bounded(e, tx2); } });
                    let _ = h1.join(); let _ = h2.join(); let code = ch.wait().map(|s| s.code().unwrap_or(-1)).unwrap_or(-1);
                    let _ = ltx.send(format!("__EXIT__{}", code));
                }
                Err(e) => { let _ = ltx.send(format!("启动官方后端失败：{}（路径 {}）", e, prog.display())); let _ = ltx.send("__EXIT__-1".into()); }
            }
        });
    }
    fn finish_job(&self, code: i32, elapsed: f64, output_to_term: bool) {
        self.busy.set(false); self.run_btn.set_sensitive(true); self.stop_btn.set_sensitive(false); self.pid.set(None);
        if output_to_term {
            let (prof, ws, prompt) = self.cur.borrow().clone();
            let output = self.term.buffer().unwrap().text(&self.term.buffer().unwrap().start_iter(), &self.term.buffer().unwrap().end_iter(), false).map(|s| s.to_string()).unwrap_or_default();
            let rec = SessionRec { time: chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string(), profile: prof, workspace: ws, prompt, output, exit_code: code, elapsed };
            let dir = data_dir().join("sessions"); let _ = fs::create_dir_all(&dir); let fname = format!("{}.json", chrono::Local::now().format("%Y%m%d-%H%M%S%3f")); let _ = fs::write(dir.join(fname), serde_json::to_string_pretty(&rec).unwrap_or_default());
            self.refresh_sessions();
        }
    }
    fn stop(&self) { self.log("正在停止官方后端进程组（SIGTERM）…"); if let Some(pid) = self.pid.get() { unsafe { libc::kill(-pid, libc::SIGTERM); } } else { self.log("当前任务尚未取得 PID 或已结束"); } }
    fn build_auto(&self) -> (PathBuf, Vec<String>) {
        let backend = self.saved.borrow().backend.clone(); let prof = self.profile.active_id().map(|s| s.to_string()).filter(|s| s != "custom" && !s.is_empty()).unwrap_or_else(|| self.saved.borrow().profile.clone());
        if backend == "custom" { let cc = self.saved.borrow().custom_cmd.clone(); let parts: Vec<&str> = cc.split_whitespace().collect(); if parts.is_empty() { return (PathBuf::from("false"), vec![]); } return (PathBuf::from(parts[0]), parts[1..].iter().map(|s| s.to_string()).collect()); }
        if backend != "npx" { if let Some(d) = which("dsh") { return (d, vec!["--profile".into(), prof, "--".into()]); } }
        let npx = which("npx").unwrap_or_else(|| PathBuf::from("npx"));
        (npx, vec!["--yes".into(), DSH_PKG.into(), "--profile".into(), prof, "--".into()])
    }
}
fn read_bounded<R: std::io::Read + Send + 'static>(r: R, tx: Sender<String>) {
    let mut br = BufReader::new(r); let mut buf = Vec::new();
    loop { buf.clear(); let mut chunk = [0u8; 8192]; match std::io::Read::read(&mut br, &mut chunk) { Ok(0) => break, Ok(n) => { for &b in &chunk[..n] { if b == b'\n' { let s = String::from_utf8_lossy(&buf).trim_end_matches(['\r']).to_string(); let s = if s.len() > MAX_LINE { format!("{} …[已截断 {} 字节]", &s[..MAX_LINE.min(s.len())], s.len()) } else { s }; let _ = tx.send(s); buf.clear(); } else if buf.len() < MAX_LINE + 16 { buf.push(b); } } }, Err(_) => break } }
    if !buf.is_empty() { let _ = tx.send(String::from_utf8_lossy(&buf).trim_end().to_string()); }
}
fn doctor_report() -> String {
    let mut s = format!("DeepSeek Harness 原生控制台 {} 运行环境自检\n", VERSION);
    let node = which("node"); let dsh = which("dsh"); let npx = which("npx");
    s.push_str(&format!("DSH_HOME：{}\nNode：{}\n官方 dsh：{}\nnpx：{}\n", dsh_home().display(), node.as_ref().map(|p| format!("{} ({})", version_txt(p), p.display())).unwrap_or_else(|| "未找到".into()), dsh.as_ref().map(|p| format!("{} ({})", version_txt(p), p.display())).unwrap_or_else(|| "未找到".into()), npx.as_ref().map(|p| p.display().to_string()).unwrap_or_else(|| "未找到".into())));
    if let Some(p) = &node { let v = version_txt(p); let major = v.trim_start_matches('v').split('.').next().and_then(|x| x.parse::<u32>().ok()).unwrap_or(0); if major < 24 { s.push_str(&format!("⚠ 当前 Node 主版本 {} 低于官方 dsh 0.3.0-rc.4 要求的 24.22.3+；请升级 Node 后执行 npm install -g {}\n", major, DSH_PKG)); } }
    s
}
fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--version") { println!("deepseek-harness-native {}（纯 Rust + GTK3 官方 dsh 原生控制台）", VERSION); return; }
    if args.iter().any(|a| a == "--doctor") { print!("{}", doctor_report()); return; }
    if gtk::init().is_err() { eprintln!("无法初始化 GTK3"); std::process::exit(1); }
    apply_css();
    let win = Window::new(gtk::WindowType::Toplevel); win.set_title(&format!("DeepSeek Harness 原生控制台 {}", VERSION)); win.set_default_size(1220, 800); win.set_position(gtk::WindowPosition::Center);
    let hb = HeaderBar::new(); hb.set_show_close_button(true); hb.set_title(Some("DeepSeek Harness")); hb.set_subtitle(Some(&format!("纯 Rust + GTK3 原生控制台 · 驱动官方开源 dsh 后端 · v{}", VERSION))); win.set_titlebar(Some(&hb));
    let root = GBox::new(Orientation::Horizontal, 0);
    let side = GBox::new(Orientation::Vertical, 5); side.set_size_request(208, -1); side.style_context().add_class("sidebar");
    let brand = Label::new(Some("DeepSeek Harness")); brand.set_halign(Align::Start); brand.style_context().add_class("brand"); side.pack_start(&brand, false, false, 0);
    let bsub = Label::new(Some("NATIVE CONSOLE · RUST")); bsub.set_halign(Align::Start); bsub.style_context().add_class("brandsub"); side.pack_start(&bsub, false, false, 0);
    let n_work = btn("▸  工作台", "nav"); let n_sess = btn("◷  会话历史", "nav"); let n_run = btn("⚙  运行时诊断", "nav"); let n_plug = btn("◈  配置与插件", "nav"); let n_about = btn("ⓘ  关于", "nav");
    for b in [&n_work, &n_sess, &n_run, &n_plug, &n_about] { b.set_halign(Align::Fill); side.pack_start(b, false, false, 0); }
    let spacer = GBox::new(Orientation::Vertical, 0); spacer.set_vexpand(true); side.pack_start(&spacer, false, false, 0);
    let sidefoot = Label::new(Some("后端：官方开源 @deepseek-ai/dsh\n不内嵌网页 · 无 Electron/Tauri 壳")); sidefoot.set_halign(Align::Start); sidefoot.set_line_wrap(true); sidefoot.style_context().add_class("sidefoot"); side.pack_start(&sidefoot, false, false, 0);
    root.pack_start(&side, false, false, 0);

    let stack = Stack::new(); stack.set_hexpand(true); stack.set_vexpand(true);
    // ── 工作台页 ──
    let page_work = GBox::new(Orientation::Vertical, 10); page_work.style_context().add_class("page");
    let hero = GBox::new(Orientation::Vertical, 2); hero.style_context().add_class("datacard");
    let htitle = Label::new(Some("原生桌面工作台")); htitle.set_halign(Align::Start); htitle.set_markup("<span size='x-large' weight='bold'>原生桌面工作台</span>"); hero.pack_start(&htitle, false, false, 0);
    let hdesc = Label::new(Some("工作目录、profile 与任务直接交给官方 Harness CLI；标准输出/错误实时流式显示，退出后自动保存会话记录。")); hdesc.set_halign(Align::Start); hdesc.set_line_wrap(true); hero.pack_start(&hdesc, false, false, 0); page_work.pack_start(&hero, false, false, 0);
    let ws_card = GBox::new(Orientation::Horizontal, 8); ws_card.style_context().add_class("card");
    let ws_t = Label::new(Some("工作目录")); ws_t.set_markup("<b>工作目录</b>"); let ws_label = Label::new(Some("")); ws_label.set_hexpand(true); ws_label.set_halign(Align::Start); ws_label.set_ellipsize(gtk::pango::EllipsizeMode::Middle); ws_label.style_context().add_class("muted");
    let b_ws = btn("选择…", "normal"); let prow = Label::new(Some("Profile")); prow.set_markup("<b>Profile</b>"); let profile = ComboBoxText::new(); for (id, t) in [("headless","headless（无界面单次任务）"),("web","web"),("tui","tui"),("sdk","sdk"),("sdk-minimal","sdk-minimal"),("custom","自定义…")] { profile.append(Some(id), t); } profile.set_active_id(Some("headless")); let custom = Entry::new(); custom.set_placeholder_text(Some("自定义 profile 名")); custom.set_width_chars(12);
    ws_card.pack_start(&ws_t, false, false, 0); ws_card.pack_start(&ws_label, true, true, 0); ws_card.pack_start(&b_ws, false, false, 0); ws_card.pack_start(&prow, false, false, 8); ws_card.pack_start(&profile, false, false, 0); ws_card.pack_start(&custom, false, false, 0); page_work.pack_start(&ws_card, false, false, 0);
    let prompt_sw = ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>); prompt_sw.set_policy(PolicyType::Automatic, PolicyType::Automatic); prompt_sw.set_size_request(-1, 88); let prompt = TextView::new(); prompt.set_wrap_mode(WrapMode::WordChar); prompt.set_left_margin(10); prompt.set_top_margin(8); prompt.style_context().add_class("prompt"); prompt_sw.add(&prompt); page_work.pack_start(&prompt_sw, false, false, 0);
    let act = GBox::new(Orientation::Horizontal, 8); let run_btn = btn("▶ 运行任务", "primary"); let stop_btn = btn("■ 停止进程组", "danger"); stop_btn.set_sensitive(false); let b_clear = btn("清空日志", "normal");
    act.pack_start(&run_btn, false, false, 0); act.pack_start(&stop_btn, false, false, 0); act.pack_end(&b_clear, false, false, 0); page_work.pack_start(&act, false, false, 0);
    let hint = Label::new(Some("")); hint.set_halign(Align::Start); hint.set_xalign(0.0); hint.set_line_wrap(true); hint.style_context().add_class("hint"); hint.set_no_show_all(true); page_work.pack_start(&hint, false, false, 0);
    let term_sw = ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>); term_sw.set_policy(PolicyType::Automatic, PolicyType::Automatic); term_sw.set_vexpand(true); let term = TextView::new(); term.set_editable(false); term.set_cursor_visible(false); term.set_monospace(true); term.set_wrap_mode(WrapMode::Char); term.style_context().add_class("term"); term_sw.add(&term); page_work.pack_start(&term_sw, true, true, 0);
    stack.add_titled(&page_work, "work", "工作台");

    // ── 会话历史页 ──
    let page_sess = GBox::new(Orientation::Vertical, 8); page_sess.style_context().add_class("page");
    let sl_title = Label::new(Some("最近 50 条任务记录（保存在本地数据目录）")); sl_title.set_halign(Align::Start); sl_title.set_markup("<b>会话历史</b>  ·  最近 50 条任务记录（本地保存）"); page_sess.pack_start(&sl_title, false, false, 0);
    let sess_box = GBox::new(Orientation::Horizontal, 10); let sess_list = gtk::ListBox::new(); let sl_sw = ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>); sl_sw.set_policy(PolicyType::Never, PolicyType::Automatic); sl_sw.add(&sess_list); sl_sw.set_size_request(430, -1); sess_box.pack_start(&sl_sw, false, false, 0);
    let sess_tv = TextView::new(); sess_tv.set_editable(false); sess_tv.set_monospace(true); sess_tv.set_wrap_mode(WrapMode::Char); let st_sw = ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>); st_sw.add(&sess_tv); st_sw.set_hexpand(true); st_sw.set_vexpand(true); sess_box.pack_start(&st_sw, true, true, 0); page_sess.pack_start(&sess_box, true, true, 0); stack.add_titled(&page_sess, "sess", "会话历史");

    // ── 运行时诊断页 ──
    let page_run = GBox::new(Orientation::Vertical, 8); page_run.style_context().add_class("page");
    let rbar = GBox::new(Orientation::Horizontal, 8); let b_doc = btn("重新检测", "primary"); let b_install = btn("安装/更新官方 dsh（npm -g）", "normal"); let b_dir = btn("打开 DSH_HOME 目录", "normal"); for b in [&b_doc, &b_install, &b_dir] { rbar.pack_start(b, false, false, 0); } page_run.pack_start(&rbar, false, false, 0);
    let doctor = TextView::new(); doctor.set_editable(false); doctor.set_monospace(true); doctor.set_wrap_mode(WrapMode::Char); doctor.style_context().add_class("term"); let dsw = ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>); dsw.add(&doctor); dsw.set_vexpand(true); page_run.pack_start(&dsw, true, true, 0); stack.add_titled(&page_run, "run", "运行时诊断");

    // ── 配置与插件页 ──
    let page_plug = GBox::new(Orientation::Vertical, 8); page_plug.style_context().add_class("page");
    let pinfo = Label::new(Some("DSH_HOME 与官方 CLI 隔离，不污染 ~/.dsh。下方操作会真实调用 `dsh plugin --profile <p> ...`（必要时自动初始化 profile）。")); pinfo.set_halign(Align::Start); pinfo.set_xalign(0.0); pinfo.set_line_wrap(true); pinfo.style_context().add_class("hint"); page_plug.pack_start(&pinfo, false, false, 0);
    let pgrid = Grid::new(); pgrid.set_column_spacing(8); pgrid.set_row_spacing(8);
    let l_p1 = Label::new(Some("Profile")); l_p1.set_halign(Align::Start); let plugin_profile = Entry::new(); plugin_profile.set_text("headless"); plugin_profile.set_width_chars(18);
    let l_p2 = Label::new(Some("插件 npm 包名")); l_p2.set_halign(Align::Start); let plugin_pkg = Entry::new(); plugin_pkg.set_hexpand(true); plugin_pkg.set_placeholder_text(Some("例如 @deepseek-ai/dsh-xxx 或包名@版本"));
    pgrid.attach(&l_p1, 0, 0, 1, 1); pgrid.attach(&plugin_profile, 1, 0, 1, 1); pgrid.attach(&l_p2, 2, 0, 1, 1); pgrid.attach(&plugin_pkg, 3, 0, 1, 1); let b_padd = btn("安装插件", "primary"); let b_plist = btn("列出插件", "normal"); let b_pinit = btn("初始化 headless profile", "normal"); pgrid.attach(&b_padd, 4, 0, 1, 1); pgrid.attach(&b_plist, 5, 0, 1, 1); pgrid.attach(&b_pinit, 6, 0, 1, 1); page_plug.pack_start(&pgrid, false, false, 0);
    let pl_sw = ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>); pl_sw.set_vexpand(true); let plugin_log = TextView::new(); plugin_log.set_editable(false); plugin_log.set_monospace(true); plugin_log.style_context().add_class("term"); pl_sw.add(&plugin_log); page_plug.pack_start(&pl_sw, true, true, 0); stack.add_titled(&page_plug, "plug", "配置与插件");

    // ── 关于页 ──
    let page_about = GBox::new(Orientation::Vertical, 10); page_about.style_context().add_class("page");
    let about = Label::new(Some("")); about.set_halign(Align::Start); about.set_xalign(0.0); about.set_line_wrap(true); about.set_markup(&format!("<span size='x-large' weight='bold'>DeepSeek Harness 原生控制台 {}</span>\n\n<b>实现方式</b>：纯 Rust + GTK3 原生界面，不内嵌网页，不使用 Electron/WebView。任务通过官方开源 <tt>@deepseek-ai/dsh</tt> CLI 的 <tt>--profile &lt;name&gt;</tt> 协议执行；输出逐行流式读取，单行超过 16 KB 自动截断（该有界读取与进程组管理思路参考社区项目 dsh-sidecar，MIT 许可）。\n\n<b>参考来源</b>\n• 官方：github.com/deepseek-ai/deepseek-harness（MIT）\n• 第三方：github.com/web-casa/DeepSeek-Harness-Desktop（MIT，Tauri 外壳，本软件不复制其 WebView，仅借鉴 runtime/sidecar 设计与插件管理流程）\n\n<b>能力</b>\n• 工作目录 + profile 任务执行、实时 stdout/stderr、SIGTERM 终止整个进程组\n• 隔离 DSH_HOME、运行时诊断（Node/dsh/npx 版本）、npm 安装/更新官方 dsh\n• 插件管理：安装/列出（调用官方 dsh plugin）\n• 会话历史本地保存与查看\n\n<b>后端要求</b>：Node.js 24.22.3+ 与官方 dsh 0.3.0-rc.4；模型 API 凭证请在官方 Harness 配置中设置。\n\n免责声明：本软件为社区原生前端，与 DeepSeek 官方无隶属关系。", VERSION)); page_about.pack_start(&about, false, false, 0); stack.add_titled(&page_about, "about", "关于");
    root.pack_start(&stack, true, true, 0); win.add(&root);

    let saved = load_saved(); let ws0 = saved.workspace.clone();
    let (tx, _rx) = mpsc::channel::<String>();
    let ui = Rc::new(Ui { win: win.clone(), stack: stack.clone(), nav: vec![(n_work.clone(), "work"), (n_sess.clone(), "sess"), (n_run.clone(), "run"), (n_plug.clone(), "plug"), (n_about.clone(), "about")], ws: RefCell::new(ws0.clone()), ws_label: ws_label.clone(), profile: profile.clone(), custom: custom.clone(), prompt: prompt.clone(), term: term.clone(), status: Label::new(Some("")), hint: hint.clone(), run_btn: run_btn.clone(), stop_btn: stop_btn.clone(), pid: Cell::new(None), busy: Cell::new(false), start_at: RefCell::new(None), cur: RefCell::new((String::new(), String::new(), String::new())), tx, saved: RefCell::new(saved.clone()), doctor, profile_list: gtk::ListBox::new(), plugin_profile, plugin_pkg, plugin_log, sess_list: sess_list.clone(), sess_tv, sessions: RefCell::new(Vec::new()) });
    ws_label.set_text(&ws0); if saved.profile == "headless" { profile.set_active_id(Some("headless")); } else { profile.set_active_id(Some("custom")); custom.set_text(&saved.profile); } ui.refresh_sessions(); ui.refresh_side();
    // 导航与事件
    let ui_nav = ui.clone(); for (b, name) in ui.nav.clone() { let st = stack.clone(); let all = ui_nav.nav.clone(); b.connect_clicked(move |_| { st.set_visible_child_name(name); for (bb, n) in &all { if *n == name { bb.style_context().add_class("active"); } else { bb.style_context().remove_class("active"); } } }); } n_work.style_context().add_class("active");
    { let u = ui.clone(); b_ws.connect_clicked(move |_| { let dlg = FileChooserDialog::new(Some("选择工作目录"), Some(&u.win), FileChooserAction::SelectFolder); dlg.add_buttons(&[("取消", ResponseType::Cancel), ("选择", ResponseType::Accept)]); if Path::new(&*u.ws.borrow()).is_dir() { dlg.set_current_folder(&*u.ws.borrow()); } if dlg.run() == ResponseType::Accept { if let Some(p) = dlg.filename() { *u.ws.borrow_mut() = p.to_string_lossy().to_string(); u.ws_label.set_text(&p.to_string_lossy()); u.saved.borrow_mut().workspace = p.to_string_lossy().to_string(); save_saved(&u.saved.borrow()); } } dlg.close(); }); }
    { let u = ui.clone(); profile.clone().connect_changed(move |c| { let id = c.active_id().map(|s| s.to_string()).unwrap_or_default(); if id == "custom" { u.custom.set_sensitive(true); u.saved.borrow_mut().profile = u.custom.text().trim().to_string(); } else if !id.is_empty() { u.custom.set_sensitive(false); u.saved.borrow_mut().profile = id; } save_saved(&u.saved.borrow()); }); }
    { let u = ui.clone(); custom.connect_changed(move |e| { if u.profile.active_id().as_deref() == Some("custom") { u.saved.borrow_mut().profile = e.text().trim().to_string(); save_saved(&u.saved.borrow()); } }); }
    { let u = ui.clone(); run_btn.connect_clicked(move |_| {
        if u.busy.get() { return; } let prompt_txt = u.prompt.buffer().unwrap().text(&u.prompt.buffer().unwrap().start_iter(), &u.prompt.buffer().unwrap().end_iter(), false).map(|s| s.to_string()).unwrap_or_default(); let prompt_txt = prompt_txt.trim().to_string();
        if prompt_txt.is_empty() { u.log("请输入任务内容（例如：运行测试并总结失败原因）"); return; }
        let ws = u.ws.borrow().clone(); if !Path::new(&ws).is_dir() { u.log(&format!("工作目录不存在：{}", ws)); return; }
        let prof = { let id = u.profile.active_id().map(|s| s.to_string()).unwrap_or_default(); if id == "custom" { let c = u.custom.text().trim().to_string(); if c.is_empty() { "headless".into() } else { c } } else if id.is_empty() { "headless".into() } else { id } };
        let (prog, mut args) = { let backend = u.saved.borrow().backend.clone(); if backend == "custom" { let parts: Vec<String> = u.saved.borrow().custom_cmd.split_whitespace().map(|s| s.to_string()).collect(); if parts.is_empty() { (PathBuf::from("true"), vec![]) } else { (PathBuf::from(&parts[0]), parts[1..].to_vec()) } } else if backend != "npx" { if let Some(d) = which("dsh") { (d, vec!["--profile".into(), prof.clone(), "--".into()]) } else { let n = which("npx").unwrap_or_else(|| PathBuf::from("npx")); (n, vec!["--yes".into(), DSH_PKG.into(), "--profile".into(), prof.clone(), "--".into()]) } } else { let n = which("npx").unwrap_or_else(|| PathBuf::from("npx")); (n, vec!["--yes".into(), DSH_PKG.into(), "--profile".into(), prof.clone(), "--".into()]) } };
        args.push(prompt_txt.clone()); u.cur.replace((prof.clone(), ws.clone(), prompt_txt));
        u.run_job("官方 Harness 任务", prog, args, Some(ws), true);
    }); }
    { let u = ui.clone(); stop_btn.connect_clicked(move |_| u.stop()); }
    { let u = ui.clone(); b_clear.connect_clicked(move |_| u.term.buffer().unwrap().set_text("")); }
    { let u = ui.clone(); sess_list.connect_row_selected(move |_, row| { if let Some(r) = row { if let Some(rec) = u.sessions.borrow().get(r.index() as usize) { u.sess_tv.buffer().unwrap().set_text(&format!("时间：{}\nProfile：{}\n工作目录：{}\n退出码：{} ｜ 耗时：{:.1}s\n\n──── 提示词 ────\n{}\n\n──── 输出 ────\n{}\n", rec.time, rec.profile, rec.workspace, rec.exit_code, rec.elapsed, rec.prompt, rec.output)); } } }); }
    { let u = ui.clone(); b_doc.connect_clicked(move |_| { u.refresh_side(); u.dlog("✔ 已重新检测运行时环境"); }); }
    { let u = ui.clone(); b_dir.connect_clicked(move |_| { let d = dsh_home(); let _ = fs::create_dir_all(&d); let _ = Command::new("xdg-open").arg(&d).spawn(); }); }
    { let u = ui.clone(); b_install.connect_clicked(move |_| { if let Some(npm) = which("npm") { u.dlog("▶ npm install -g @deepseek-ai/dsh@0.3.0-rc.4 …"); let d = u.doctor.clone(); let (tx, rx) = mpsc::channel::<String>(); let tx2 = tx.clone(); std::thread::spawn(move || { match Command::new(npm).args(["install", "-g", DSH_PKG]).output() { Ok(o) => { let _ = tx2.send(format!("退出码：{:?}\n{}\n{}", o.status.code(), String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))); } Err(e) => { let _ = tx2.send(format!("启动 npm 失败：{}", e)); } } }); let u2 = u.clone(); gtk::glib::timeout_add_local(Duration::from_millis(120), move || { while let Ok(s) = rx.try_recv() { let b = d.buffer().unwrap(); b.insert(&mut b.end_iter(), &format!("{}\n", s)); } if u2.busy.get() { gtk::glib::ControlFlow::Continue } else { gtk::glib::ControlFlow::Continue } }); } else { u.dlog("未找到 npm，请先安装 Node.js 24.22.3+"); } }); }
    { let u = ui.clone(); b_plist.connect_clicked(move |_| { let prof = u.plugin_profile.text().trim().to_string(); let Some(dsh) = which("dsh") else { u.plog("未找到 dsh，请先安装官方 @deepseek-ai/dsh"); return; }; u.plog(&format!("$ dsh plugin --profile {} list", prof)); let out = Command::new(dsh).env("DSH_HOME", dsh_home()).args(["plugin", "--profile", &prof, "list"]).output(); match out { Ok(o) => u.plog(&format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))), Err(e) => u.plog(&format!("执行失败：{}", e)), } }); }
    { let u = ui.clone(); b_padd.connect_clicked(move |_| { let prof = u.plugin_profile.text().trim().to_string(); let pkg = u.plugin_pkg.text().trim().to_string(); if pkg.is_empty() { u.plog("请输入插件 npm 包名"); return; } let Some(dsh) = which("dsh") else { u.plog("未找到 dsh，请先安装官方 @deepseek-ai/dsh"); return; }; u.plog(&format!("$ dsh plugin --profile {} add {}", prof, pkg)); let out = Command::new(dsh).env("DSH_HOME", dsh_home()).args(["plugin", "--profile", &prof, "add", &pkg]).output(); match out { Ok(o) => u.plog(&format!("退出码 {:?}\n{}{}", o.status.code(), String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))), Err(e) => u.plog(&format!("执行失败：{}", e)), } }); }
    { let u = ui.clone(); b_pinit.connect_clicked(move |_| { let prof = u.plugin_profile.text().trim().to_string(); let Some(dsh) = which("dsh") else { u.plog("未找到 dsh，请先安装官方 @deepseek-ai/dsh"); return; }; u.plog(&format!("$ dsh --profile {} --dump-config（触发官方 profile 初始化）", prof)); match Command::new(&dsh).env("DSH_HOME", dsh_home()).args(["--profile", &prof, "--dump-config"]).output() { Ok(o) => { u.plog(&format!("退出码 {:?}", o.status.code())); u.refresh_profiles(); u.plog(&format!("{}{}", String::from_utf8_lossy(&o.stdout).lines().take(20).collect::<Vec<_>>().join("\n"), String::from_utf8_lossy(&o.stderr))); }, Err(e) => u.plog(&format!("执行失败：{}", e)) } }); }
    ui.log(&format!("DeepSeek Harness 原生控制台 {} 已启动", VERSION)); ui.log(&doctor_report()); ui.log("提示：可在左侧「运行时诊断」检测 Node/dsh，并在「配置与插件」中管理 profile 插件。");
    win.connect_destroy(|_| gtk::main_quit()); win.show_all(); gtk::main();
}
