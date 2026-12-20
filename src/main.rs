//! DeepSeek Harness Linux 原生控制台（纯 Rust + GTK3）。
//! 不照抄官方 Electron 壳、不内嵌网页；界面只负责工作目录/任务输入/日志与停止控制，
//! 实际执行调用官方开源 CLI：`dsh --profile headless "<prompt>"`（或 `npx --yes @deepseek-ai/dsh@0.3.0-rc.4 ...`）。
use gtk::prelude::*;
use gtk::{Align, Box as GBox, Button, FileChooserAction, FileChooserDialog, HeaderBar, Label, Orientation, PolicyType, ResponseType, ScrolledWindow, TextView, Window, WrapMode};
use serde::{Deserialize, Serialize};
use std::cell::{Cell, RefCell};
use std::io::{BufRead, BufReader};
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::rc::Rc;
use std::sync::mpsc::{self, Sender};
use std::time::Duration;

const APP: &str = "deepseek-harness-native";
const VERSION: &str = "1.0.0";

#[derive(Serialize, Deserialize, Clone)]
struct Saved {
    workspace: String,
    backend: String, // auto / dsh / npx / custom
    custom_cmd: String,
    extra_args: String,
}
impl Default for Saved {
    fn default() -> Self {
        let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".into());
        Self { workspace: home, backend: "auto".into(), custom_cmd: String::new(), extra_args: String::new() }
    }
}
fn cfg_dir() -> PathBuf {
    if let Ok(x) = std::env::var("XDG_CONFIG_HOME") { if !x.is_empty() { return PathBuf::from(x).join(APP); } }
    PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| "/tmp".into())).join(".config").join(APP)
}
fn load_saved() -> Saved {
    std::fs::read_to_string(cfg_dir().join("state.json")).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}
fn save_saved(s: &Saved) { let _ = std::fs::create_dir_all(cfg_dir()); if let Ok(j) = serde_json::to_string_pretty(s) { let _ = std::fs::write(cfg_dir().join("state.json"), j); } }
fn which(name: &str) -> Option<PathBuf> {
    let paths = std::env::var("PATH").unwrap_or_default();
    for d in paths.split(':') { if d.is_empty() { continue; } let p = std::path::Path::new(d).join(name); if p.is_file() { return Some(p); } }
    None
}

fn apply_css() {
    let css = b"
    window { background: #f5f7fb; }
    .card { background: #ffffff; border: 1px solid #e4e7ef; border-radius: 12px; padding: 14px; }
    .title { font-size: 17px; font-weight: 700; color: #16213a; }
    .sub { color: #5c667a; font-size: 12px; }
    .key { color: #6a7388; }
    .val { color: #1d2433; font-weight: 700; }
    .hint { color: #185abd; background: #eef4ff; border: 1px solid #cfe0ff; border-radius: 8px; padding: 8px; }
    button.primary { background: #2f6bff; color: #fff; border: none; border-radius: 8px; padding: 8px 16px; font-weight: 700; }
    button.primary:hover { background: #1f58e0; }
    button.normal { background: #eef1f8; color: #1c2436; border: none; border-radius: 8px; padding: 8px 12px; }
    button.normal:hover { background: #e3e8f3; }
    button.danger { background: #fdecec; color: #b42318; border: none; border-radius: 8px; padding: 8px 14px; font-weight: 700; }
    textview { font-family: monospace; font-size: 11px; }
    entry { border-radius: 8px; padding: 6px 8px; }
    ";
    if let Some(screen) = gtk::gdk::Screen::default() {
        let p = gtk::CssProvider::new();
        if let Err(e) = p.load_from_data(css) { eprintln!("CSS 警告：{}", e.message()); }
        gtk::StyleContext::add_provider_for_screen(&screen, &p, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
    }
}
fn label(text: &str, cls: &str) -> Label {
    let l = Label::new(Some(text));
    l.set_halign(Align::Start); l.set_xalign(0.0); l.set_line_wrap(true);
    l.style_context().add_class(cls);
    l
}
fn btn(text: &str, cls: &str) -> Button { let b = Button::with_label(text); b.style_context().add_class(cls); b }

struct Ui {
    win: Window,
    workspace: RefCell<String>,
    ws_label: Label,
    backend_choice: RefCell<String>,
    backend_btn: Button,
    custom_entry: gtk::Entry,
    extra_entry: gtk::Entry,
    status: Label,
    hint: Label,
    prompt: TextView,
    tv: TextView,
    btn_run: Button,
    btn_stop: Button,
    child_pid: Cell<Option<i32>>,
    busy: Cell<bool>,
    tx: Sender<String>,
    saved: RefCell<Saved>,
}

impl Ui {
    fn log(&self, msg: &str) {
        let buf = self.tv.buffer().expect("buffer");
        let stamp = chrono::Local::now().format("%H:%M:%S");
        buf.insert(&mut buf.end_iter(), &format!("[{}] {}\n", stamp, msg));
        if let Some(mark) = buf.get_insert() { self.tv.scroll_to_mark(&mark, 0.0, false, 0.0, 0.0); }
    }
    fn backend_text(&self) -> &'static str {
        match self.backend_choice.borrow().as_str() { "dsh" => "官方 dsh（PATH）", "npx" => "npx @deepseek-ai/dsh", "custom" => "自定义命令", _ => "自动检测" }
    }
    fn refresh_status(&self) {
        let dsh = which("dsh");
        let npx = which("npx");
        let ver = dsh.as_ref().and_then(|p| Command::new(p).arg("--version").output().ok()).map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
        let auto = if let Some(p) = &dsh { format!("dsh：{} {}", p.display(), ver) }
            else if npx.is_some() { "未找到 dsh，将用 npx --yes @deepseek-ai/dsh@0.3.0-rc.4".to_string() }
            else { "未找到 dsh / npx：请先安装 Node.js 24.22.3+ 与 @deepseek-ai/dsh 0.3.0-rc.4".to_string() };
        self.status.set_text(&format!("后端（{}）：工作目录 {} ｜ {}", self.backend_text(), self.workspace.borrow(), auto));
        self.backend_btn.set_label(&format!("后端：{}（点击切换）", self.backend_text()));
        let ws = self.workspace.borrow().clone();
        if !std::path::Path::new(&ws).is_dir() {
            self.hint.set_text("工作目录不存在，请点击「选择工作目录」。"); self.hint.set_visible(true);
        } else if dsh.is_none() && npx.is_none() {
            self.hint.set_text("尚未安装官方 Harness：请安装 Node.js 24.22.3+ 后执行  npm install -g @deepseek-ai/dsh@0.3.0-rc.4（或保持自动模式用 npx 首次下载）。本软件不内嵌网页，只调用官方开源 dsh 后端；模型 API 请在官方 Harness 配置中设置。"); self.hint.set_visible(true);
        } else if dsh.is_none() {
            self.hint.set_text("当前使用 npx 模式：首次运行会从 npm 下载 @deepseek-ai/dsh，需要网络；也可执行 npm install -g @deepseek-ai/dsh 获得更快启动。本软件只做原生界面与任务控制，不照抄 Electron 壳。"); self.hint.set_visible(true);
        } else { self.hint.set_visible(false); }
    }
    fn build_command(&self, prompt: &str) -> Result<(Command, String), String> {
        let ws = self.workspace.borrow().clone();
        if !std::path::Path::new(&ws).is_dir() { return Err(format!("工作目录不存在：{}", ws)); }
        if prompt.trim().is_empty() { return Err("请输入任务描述".into()); }
        let saved = self.saved.borrow().clone();
        let extra: Vec<String> = saved.extra_args.split_whitespace().map(|s| s.to_string()).collect();
        let choice = self.backend_choice.borrow().clone();
        let mut cmd;
        let desc;
        if choice == "custom" && !saved.custom_cmd.trim().is_empty() {
            let mut parts = saved.custom_cmd.split_whitespace();
            let prog = parts.next().ok_or("自定义命令为空")?;
            cmd = Command::new(prog);
            for a in parts { cmd.arg(a); }
            for a in &extra { cmd.arg(a); }
            cmd.arg("--profile").arg("headless").arg(prompt);
            desc = format!("{} --profile headless <prompt>", saved.custom_cmd);
        } else {
            let use_npx = match choice.as_str() {
                "dsh" => false,
                "npx" => true,
                _ => which("dsh").is_none(),
            };
            if use_npx {
                let npx = which("npx").ok_or("未找到 npx，请先安装 Node.js（npm）或安装 @deepseek-ai/dsh")?;
                cmd = Command::new(npx);
                cmd.arg("--yes").arg("@deepseek-ai/dsh@0.3.0-rc.4");
                desc = "npx --yes @deepseek-ai/dsh@0.3.0-rc.4@0.3.0-rc.4".to_string();
            } else {
                let p = which("dsh").ok_or("未找到官方 dsh，可切换为 npx 模式或安装：npm install -g @deepseek-ai/dsh")?;
                cmd = Command::new(p);
                desc = "dsh".to_string();
            }
            for a in &extra { cmd.arg(a); }
            cmd.arg("--profile").arg("headless").arg(prompt);
        }
        cmd.current_dir(&ws)
            .env("NO_COLOR", "1").env("FORCE_COLOR", "0").env("TERM", "dumb")
            .stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
        Ok((cmd, desc))
    }
    fn run_task(self: &Rc<Self>) {
        if self.busy.get() { self.log("已有任务在运行，请先停止或等待完成"); return; }
        let buf = self.prompt.buffer().expect("buffer");
        let prompt = buf.text(&buf.start_iter(), &buf.end_iter(), false).unwrap_or_default().trim().to_string();
        let (mut cmd, desc) = match self.build_command(&prompt) { Ok(v) => v, Err(e) => { self.log(&format!("无法启动：{}", e)); return; } };
        let ws = self.workspace.borrow().clone();
        self.log(&format!("启动官方 Harness：{} --profile headless {}", desc, prompt));
        self.log(&format!("工作目录：{}", ws));
        cmd.process_group(0);
        let mut child = match cmd.spawn() {
            Ok(c) => c,
            Err(e) => { self.log(&format!("启动失败：{}", e)); return; }
        };
        let pid = child.id() as i32;
        self.child_pid.set(Some(pid));
        self.busy.set(true);
        self.btn_run.set_sensitive(false);
        self.btn_stop.set_sensitive(true);
        let tx = self.tx.clone();
        let tx_err = tx.clone();
        let out = child.stdout.take(); let err = child.stderr.take();
        if let Some(o) = out {
            std::thread::spawn(move || { for line in BufReader::new(o).lines().map_while(Result::ok) { let _ = tx.send(line); } });
        }
        if let Some(e) = err {
            std::thread::spawn(move || { for line in BufReader::new(e).lines().map_while(Result::ok) { let _ = tx_err.send(format!("[stderr] {}", line)); } });
        }
        let ui = self.clone();
        let tx_done = self.tx.clone();
        std::thread::spawn(move || {
            let status = child.wait();
            let msg = match status {
                Ok(s) => format!("__DONE__退出码 {}", s.code().map(|c| c.to_string()).unwrap_or_else(|| "signal".into())),
                Err(e) => format!("__DONE__等待进程失败：{}", e),
            };
            let _ = tx_done.send(msg);
            let _ = ui;
        });
    }
    fn finish_task(self: &Rc<Self>, line: &str) {
        self.busy.set(false);
        self.child_pid.set(None);
        self.btn_run.set_sensitive(true);
        self.btn_stop.set_sensitive(false);
        self.log(&format!("任务结束：{}", line.trim_start_matches("__DONE__")));
    }
    fn stop_task(&self) {
        if let Some(pid) = self.child_pid.get() {
            unsafe { libc::kill(-pid, libc::SIGTERM); }
            self.log(&format!("已发送停止信号（进程组 {}）", pid));
        } else { self.log("当前没有运行中的任务"); }
    }
}

fn build_ui() -> Rc<Ui> {
    apply_css();
    let saved = load_saved();
    let win = Window::new(gtk::WindowType::Toplevel);
    win.set_title("DeepSeek Harness · Linux 原生控制台");
    win.set_default_size(960, 760);
    let hb = HeaderBar::new();
    hb.set_show_close_button(true);
    hb.set_title(Some("DeepSeek Harness · Linux 原生控制台"));
    hb.set_subtitle(Some("纯 Rust + GTK3 · 调用官方 dsh headless 后端 · 无 Electron / 无 WebView"));
    win.set_titlebar(Some(&hb));

    let root = GBox::new(Orientation::Vertical, 10);
    root.set_margin_start(14); root.set_margin_end(14); root.set_margin_top(12); root.set_margin_bottom(14);
    win.add(&root);

    let top = GBox::new(Orientation::Horizontal, 10);
    root.pack_start(&top, false, false, 0);
    let title = label("DeepSeek Harness（原生界面）", "title");
    top.pack_start(&title, false, false, 0);
    let spacer = GBox::new(Orientation::Horizontal, 0); top.pack_start(&spacer, true, true, 0);
    let backend_btn = btn("后端：自动检测（点击切换）", "normal");
    let ws_btn = btn("选择工作目录", "normal");
    top.pack_end(&ws_btn, false, false, 0);
    top.pack_end(&backend_btn, false, false, 0);

    let card = GBox::new(Orientation::Vertical, 6);
    card.style_context().add_class("card");
    root.pack_start(&card, false, false, 0);
    let sub = label("本软件不是 Electron 壳：不使用 WebView，不加载任何网页。它调用官方开源 Harness（@deepseek-ai/dsh）的 headless profile 执行任务，并把官方 CLI 的实时输出显示在原生 GTK3 界面中。", "sub");
    card.pack_start(&sub, false, false, 0);
    let ws_label = label(&format!("工作目录：{}", saved.workspace), "val");
    card.pack_start(&ws_label, false, false, 0);
    let status = label("检测中…", "sub");
    card.pack_start(&status, false, false, 0);
    let hint = label("", "hint"); hint.set_no_show_all(true);
    card.pack_start(&hint, false, false, 0);

    let opts = GBox::new(Orientation::Horizontal, 8);
    root.pack_start(&opts, false, false, 0);
    let k1 = label("自定义后端命令：", "key"); opts.pack_start(&k1, false, false, 0);
    let custom_entry = gtk::Entry::new(); custom_entry.set_placeholder_text(Some("如 /usr/local/bin/dsh 或 npx --yes @deepseek-ai/dsh@0.3.0-rc.4"));
    custom_entry.set_text(&saved.custom_cmd); custom_entry.set_width_chars(34);
    opts.pack_start(&custom_entry, true, true, 0);
    let k2 = label("附加参数：", "key"); opts.pack_start(&k2, false, false, 0);
    let extra_entry = gtk::Entry::new(); extra_entry.set_placeholder_text(Some("如 --verbose")); extra_entry.set_text(&saved.extra_args); extra_entry.set_width_chars(12);
    opts.pack_start(&extra_entry, false, false, 0);

    let prompt_scroll = ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>);
    prompt_scroll.set_policy(PolicyType::Automatic, PolicyType::Automatic);
    prompt_scroll.set_min_content_height(74);
    let prompt = TextView::new();
    prompt.set_wrap_mode(WrapMode::WordChar);
    prompt.set_left_margin(10); prompt.set_right_margin(10); prompt.set_top_margin(8); prompt.set_bottom_margin(8);
    prompt_scroll.add(&prompt);
    root.pack_start(&prompt_scroll, false, false, 0);

    let btns = GBox::new(Orientation::Horizontal, 8);
    root.pack_start(&btns, false, false, 0);
    let btn_run = btn("运行官方 Harness 任务", "primary");
    let btn_stop = btn("停止", "danger"); btn_stop.set_sensitive(false);
    let btn_help = btn("安装与配置说明", "normal");
    let btn_clear = btn("清空日志", "normal");
    btns.pack_start(&btn_run, false, false, 0);
    btns.pack_start(&btn_stop, false, false, 0);
    btns.pack_end(&btn_clear, false, false, 0);
    btns.pack_end(&btn_help, false, false, 0);

    let log_label = label("官方 dsh 输出（实时）", "key");
    root.pack_start(&log_label, false, false, 0);
    let sw = ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>);
    sw.set_policy(PolicyType::Automatic, PolicyType::Automatic);
    sw.set_min_content_height(260);
    let tv = TextView::new();
    tv.set_editable(false); tv.set_cursor_visible(false); tv.set_wrap_mode(WrapMode::WordChar);
    tv.set_left_margin(8); tv.set_right_margin(8); tv.set_top_margin(6); tv.set_bottom_margin(6);
    sw.add(&tv);
    root.pack_start(&sw, true, true, 0);

    let (tx, rx) = mpsc::channel::<String>();
    let ui = Rc::new(Ui {
        win: win.clone(),
        workspace: RefCell::new(saved.workspace.clone()),
        ws_label, backend_choice: RefCell::new(saved.backend.clone()), backend_btn: backend_btn.clone(),
        custom_entry: custom_entry.clone(), extra_entry: extra_entry.clone(), status, hint,
        prompt: prompt.clone(), tv, btn_run: btn_run.clone(), btn_stop: btn_stop.clone(),
        child_pid: Cell::new(None), busy: Cell::new(false), tx, saved: RefCell::new(saved.clone()),
    });

    {
        let u = ui.clone();
        ws_btn.connect_clicked(move |_| {
            let dlg = FileChooserDialog::new(Some("选择 DeepSeek Harness 工作目录"), Some(&u.win), FileChooserAction::SelectFolder);
            dlg.add_buttons(&[("取消", ResponseType::Cancel), ("选择", ResponseType::Accept)]);
            dlg.set_current_folder(&*u.workspace.borrow());
            if dlg.run() == ResponseType::Accept {
                if let Some(p) = dlg.filename() {
                    let s = p.to_string_lossy().to_string();
                    *u.workspace.borrow_mut() = s.clone();
                    u.ws_label.set_text(&format!("工作目录：{}", s));
                    u.saved.borrow_mut().workspace = s;
                    save_saved(&u.saved.borrow());
                }
            }
            dlg.close(); u.refresh_status();
        });
    }
    {
        let u = ui.clone();
        backend_btn.connect_clicked(move |_| {
            let cur = u.backend_choice.borrow().clone();
            let next = match cur.as_str() { "auto" => "dsh", "dsh" => "npx", "npx" => "custom", _ => "auto" };
            *u.backend_choice.borrow_mut() = next.to_string();
            u.saved.borrow_mut().backend = next.to_string();
            save_saved(&u.saved.borrow());
            u.refresh_status();
        });
    }
    {
        let u = ui.clone();
        custom_entry.connect_changed(move |e| { let s = e.text().to_string(); u.saved.borrow_mut().custom_cmd = s.clone(); save_saved(&u.saved.borrow()); });
    }
    {
        let u = ui.clone();
        extra_entry.connect_changed(move |e| { let s = e.text().to_string(); u.saved.borrow_mut().extra_args = s.clone(); save_saved(&u.saved.borrow()); });
    }
    {
        let u = ui.clone();
        btn_run.connect_clicked(move |_| u.run_task());
    }
    {
        let u = ui.clone();
        btn_stop.connect_clicked(move |_| u.stop_task());
    }
    {
        let u = ui.clone();
        btn_clear.connect_clicked(move |_| { u.tv.buffer().expect("buf").set_text(""); });
    }
    {
        let u = ui.clone();
        btn_help.connect_clicked(move |_| {
            u.log("── 官方 Harness 安装/配置说明 ────────────────────────────────");
            u.log("1) 安装 Node.js 24.22.3+（官方 engines 要求）与官方 CLI：npm install -g @deepseek-ai/dsh（也可保持自动模式，由 npx --yes @deepseek-ai/dsh@0.3.0-rc.4 首次拉取）");
            u.log("2) 模型凭证/供应商按官方 deepseek-harness 文档在 dsh 的 profile / 环境变量中配置；本软件不保存也不伪造密钥。");
            u.log("3) 本软件调用命令：dsh --profile headless \"<你的任务>\"，工作目录即上方所选目录；输出实时显示在下方。");
            u.log("4) 已检查官方包：Windows 版是 Electron 壳（app.asar + Node）；Linux 没有官方原生 GUI，官方提供开源 dsh CLI/后端，因此这里做纯 Rust GTK3 原生控制台调用官方后端。");
        });
    }
    {
        let u = ui.clone();
        gtk::glib::timeout_add_local(Duration::from_millis(80), move || {
            while let Ok(line) = rx.try_recv() {
                if let Some(rest) = line.strip_prefix("__DONE__") { u.finish_task(rest); } else { u.log(&line); }
            }
            gtk::glib::ControlFlow::Continue
        });
    }

    ui.log(&format!("DeepSeek Harness 原生控制台 {} 已启动。纯 Rust + GTK3，不加载网页。", VERSION));
    ui.refresh_status();
    win.show_all();
    if !ui.hint.is_visible() { ui.hint.hide(); }
    ui
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--version") { println!("deepseek-harness-native {}", VERSION); return; }
    if args.iter().any(|a| a == "--help") {
        println!("DeepSeek Harness 原生控制台 {}\n用法：\n  deepseek-harness-native           打开 GTK3 原生界面\n  deepseek-harness-native --version\n说明：调用官方开源 dsh CLI（headless profile），不是 Electron/WebView 壳。", VERSION);
        return;
    }
    if gtk::init().is_err() { eprintln!("无法初始化 GTK3（请检查 DISPLAY / WAYLAND_DISPLAY）"); std::process::exit(1); }
    let ui = build_ui();
    let w = ui.win.clone();
    w.connect_destroy(|_| gtk::main_quit());
    gtk::main();
    let _keep = ui;
}
