//! 豆包官方 Windows 版（Wine）—— 独立软件，用 Wine 跑官方 Windows 客户端，不内嵌网页。
use gtk::prelude::*;
use gtk::{Align, Box as GBox, Button, FileChooserAction, FileChooserDialog, FileFilter, HeaderBar, Label, Orientation, PolicyType, ResponseType, ScrolledWindow, TextView, Window, WrapMode};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Duration;

mod wine;

const VERSION: &str = "3.0.0";

enum Msg { Log(String), Done }

struct WineUi {
    win: Window,
    l_wine: Label,
    l_prefix: Label,
    l_client: Label,
    l_tool: Label,
    hint: Label,
    tv: TextView,
    btn_launch: Button,
    btn_install: Button,
    btn_deploy: Button,
    btn_recheck: Button,
    busy: Cell<bool>,
    tx: Sender<Msg>,
}

fn apply_css() {
    let css = b"
    window { background: #f5f6fa; }
    .card { background: #ffffff; border: 1px solid #e4e7ef; border-radius: 12px; padding: 14px; }
    .title { font-size: 16px; font-weight: 700; color: #1b2030; }
    .sub { color: #5c667a; font-size: 12px; }
    .key { color: #6a7388; }
    .val { color: #1d2433; font-weight: 700; }
    .hint { color: #8a6a1f; background: #fff8e6; border: 1px solid #f2dfae; border-radius: 8px; padding: 8px; }
    button.primary { background: #1668ff; color: #fff; border: none; border-radius: 8px; padding: 8px 14px; font-weight: 700; }
    button.primary:hover { background: #0f57dd; }
    button.normal { background: #eef1f8; color: #1c2436; border: none; border-radius: 8px; padding: 8px 12px; }
    button.normal:hover { background: #e3e8f3; }
    textview { font-family: monospace; font-size: 11px; }
    ";
    if let Some(screen) = gdk_screen() {
        let p = gtk::CssProvider::new();
        if let Err(e) = p.load_from_data(css) { eprintln!("CSS 警告：{}", e.message()); }
        gtk::StyleContext::add_provider_for_screen(&screen, &p, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
    }
}
fn gdk_screen() -> Option<gtk::gdk::Screen> { Some(gtk::gdk::Screen::default()?) }

fn row(grid: &gtk::Grid, r: i32, key: &str) -> Label {
    let k = Label::new(Some(key));
    k.set_halign(Align::Start);
    k.set_valign(Align::Start);
    k.style_context().add_class("key");
    let v = Label::new(Some("检测中…"));
    v.set_halign(Align::Start);
    v.set_xalign(0.0);
    v.set_line_wrap(true);
    v.set_max_width_chars(64);
    v.style_context().add_class("val");
    grid.attach(&k, 0, r, 1, 1);
    grid.attach(&v, 1, r, 1, 1);
    v
}
fn btn(text: &str, cls: &str) -> Button {
    let b = Button::with_label(text);
    b.style_context().add_class(cls);
    b
}

impl WineUi {
    fn log(&self, msg: &str) {
        let buf = self.tv.buffer().expect("text buffer");
        let stamp = chrono::Local::now().format("%H:%M:%S");
        buf.insert(&mut buf.end_iter(), &format!("[{}] {}\n", stamp, msg));
        if let Some(mark) = buf.get_insert() { self.tv.scroll_to_mark(&mark, 0.0, false, 0.0, 0.0); }
    }

    fn refresh(&self) {
        let (wine_txt, prefix_txt, client_txt, tool_txt, exe) = wine::status_report();
        let has_wine = wine::find_wine().is_some();
        self.l_wine.set_text(&wine_txt);
        self.l_prefix.set_text(&prefix_txt);
        self.l_client.set_text(&client_txt);
        self.l_tool.set_text(&tool_txt);
        self.btn_launch.set_sensitive(exe.is_some() && has_wine);
        if !has_wine {
            self.hint.set_text("尚未安装 Wine：Ubuntu / Debian 执行  sudo apt install wine64 winetricks；Arch 执行  sudo pacman -S wine winetricks。\n运行官方安装器需要较新的 Wine；若安装器崩溃或缺少 Wine，可使用「离线包一键部署」（纯 Rust 解包官方离线 exe 内嵌的 zstd 载荷，不需要 Wine 参与解包）。");
            self.hint.set_visible(true);
        } else if exe.is_none() {
            self.hint.set_text("已检测到 Wine。请选择官方离线安装包（如 D:\\LeStoreDownload\\doubao_*_store_*.exe）并使用「离线包一键部署」；也可用「运行官方安装器」。");
            self.hint.set_visible(true);
        } else {
            self.hint.set_visible(false);
        }
    }

    fn job_done(self: &Rc<Self>) {
        self.busy.set(false);
        self.btn_install.set_sensitive(true);
        self.btn_deploy.set_sensitive(true);
        self.btn_recheck.set_sensitive(true);
        self.refresh();
    }

    fn start_job(self: &Rc<Self>, offline: bool, path: String) {
        if self.busy.get() { return; }
        self.busy.set(true);
        for b in [&self.btn_install, &self.btn_deploy, &self.btn_launch, &self.btn_recheck] { b.set_sensitive(false); }
        self.log(&format!("开始处理：{}", path));
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let ltx = tx.clone();
            let lf = move |s: String| { let _ = ltx.send(Msg::Log(s)); };
            let res = if offline { wine::deploy_offline(&path, &lf) } else { wine::run_installer(&path, &lf) };
            match &res {
                Ok(exe) => { let _ = tx.send(Msg::Log(format!("OK：{}", exe.display()))); }
                Err(e) => { let _ = tx.send(Msg::Log(format!("失败：{}", e))); }
            }
            let _ = tx.send(Msg::Done);
        });
    }

    fn on_pick(self: &Rc<Self>, offline: bool) {
        if self.busy.get() { return; }
        let title = if offline { "选择豆包官方离线安装包（.exe）" } else { "选择豆包官方安装包（.exe）" };
        let dlg = FileChooserDialog::new(Some(title), Some(&self.win), FileChooserAction::Open);
        dlg.add_buttons(&[("取消", ResponseType::Cancel), ("选择", ResponseType::Accept)]);
        let f = FileFilter::new();
        f.set_name(Some("安装包 (*.exe)；也可选已解包的 133~ TAR"));
        f.add_pattern("*.exe");
        f.add_pattern("133~");
        dlg.add_filter(f);
        let fa = FileFilter::new();
        fa.set_name(Some("所有文件"));
        fa.add_pattern("*");
        dlg.add_filter(fa);
        for cand in [wine::home().join("Downloads"), std::path::PathBuf::from("/mnt/d/LeStoreDownload"), std::path::PathBuf::from("/media")] {
            if cand.exists() { dlg.set_current_folder(&cand); break; }
        }
        let resp = dlg.run();
        let path = if resp == ResponseType::Accept { dlg.filename().map(|p| p.to_string_lossy().to_string()) } else { None };
        dlg.close();
        if let Some(p) = path { self.start_job(offline, p); }
    }
}

fn build_ui() -> Rc<WineUi> {
    apply_css();
    let win = Window::new(gtk::WindowType::Toplevel);
    win.set_title("豆包官方 Windows 版（Wine）");
    win.set_default_size(780, 660);
    let hb = HeaderBar::new();
    hb.set_show_close_button(true);
    hb.set_title(Some("豆包官方 Windows 版（Wine）"));
    hb.set_subtitle(Some("独立软件 · Wine 运行官方 Windows 客户端 · 不内嵌网页"));
    win.set_titlebar(Some(&hb));

    let vbox = GBox::new(Orientation::Vertical, 10);
    vbox.set_margin_start(16); vbox.set_margin_end(16); vbox.set_margin_top(12); vbox.set_margin_bottom(14);
    win.add(&vbox);

    let card = GBox::new(Orientation::Vertical, 6);
    card.style_context().add_class("card");
    vbox.pack_start(&card, false, false, 0);
    let t = Label::new(Some("官方 Windows 客户端（Wine）"));
    t.set_halign(Align::Start);
    t.style_context().add_class("title");
    card.pack_start(&t, false, false, 0);
    let s = Label::new(Some("独立软件，不是豆包电脑版（Linux 原生）的一部分，也不内嵌任何网页。\n此软件用 Wine 运行豆包官方 Windows 客户端（账号与 Win 端一致）；能否正常登录并被官方网页识别为「本地电脑」取决于 Wine 兼容性与官方客户端本身。"));
    s.set_halign(Align::Start);
    s.set_xalign(0.0); s.set_line_wrap(true); s.set_max_width_chars(76);
    s.style_context().add_class("sub");
    card.pack_start(&s, false, false, 0);

    let grid = gtk::Grid::new();
    grid.set_column_spacing(12); grid.set_row_spacing(5);
    card.pack_start(&grid, false, false, 2);
    let l_wine = row(&grid, 0, "Wine 状态");
    let l_prefix = row(&grid, 1, "Wine 前缀");
    let l_client = row(&grid, 2, "官方客户端");
    let l_tool = row(&grid, 3, "解包工具");
    let hint = Label::new(Some(""));
    hint.set_halign(Align::Start); hint.set_xalign(0.0); hint.set_line_wrap(true); hint.set_max_width_chars(76);
    hint.style_context().add_class("hint");
    hint.set_no_show_all(true);
    card.pack_start(&hint, false, false, 0);

    let row1 = GBox::new(Orientation::Horizontal, 8);
    vbox.pack_start(&row1, false, false, 0);
    let btn_launch = btn("启动官方 Windows 客户端", "primary");
    let btn_recheck = btn("重新检测", "normal");
    let btn_download = btn("官方下载页（浏览器）", "normal");
    row1.pack_start(&btn_launch, false, false, 0);
    row1.pack_start(&btn_recheck, false, false, 0);
    row1.pack_end(&btn_download, false, false, 0);

    let row2 = GBox::new(Orientation::Horizontal, 8);
    vbox.pack_start(&row2, false, false, 0);
    let btn_install = btn("运行官方安装器（.exe）", "normal");
    let btn_deploy = btn("离线包一键部署（安装器崩溃时用）", "primary");
    let btn_cmd = btn("复制安装 Wine 命令", "normal");
    row2.pack_start(&btn_install, false, false, 0);
    row2.pack_start(&btn_deploy, false, false, 0);
    row2.pack_end(&btn_cmd, false, false, 0);

    let note = Label::new(Some("说明：本软件只负责部署/启动真正的官方 Windows 客户端；豆包电脑版（Linux 原生 Rust）与豆包网页版（独立网页）是各自分开的软件/入口，不在这里混合。离线包可在 D:\\LeStoreDownload 找到。"));
    note.set_halign(Align::Start); note.set_xalign(0.0); note.set_line_wrap(true); note.set_max_width_chars(80);
    note.style_context().add_class("sub");
    vbox.pack_start(&note, false, false, 0);

    let sw = ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>);
    sw.set_policy(PolicyType::Automatic, PolicyType::Automatic);
    sw.set_min_content_height(200);
    let tv = TextView::new();
    tv.set_editable(false); tv.set_cursor_visible(false);
    tv.set_wrap_mode(WrapMode::WordChar);
    sw.add(&tv);
    vbox.pack_start(&sw, true, true, 0);

    let (tx, rx): (Sender<Msg>, Receiver<Msg>) = mpsc::channel();
    let ui = Rc::new(WineUi {
        win: win.clone(), l_wine, l_prefix, l_client, l_tool, hint, tv,
        btn_launch: btn_launch.clone(), btn_install: btn_install.clone(), btn_deploy: btn_deploy.clone(), btn_recheck: btn_recheck.clone(),
        busy: Cell::new(false), tx,
    });

    // 按钮事件
    {
        let u = ui.clone();
        btn_launch.connect_clicked(move |_| {
            match wine::launch_client() { Ok(m) => u.log(&m), Err(e) => { u.log(&e); u.refresh(); } }
            u.refresh();
        });
    }
    {
        let u = ui.clone();
        btn_recheck.connect_clicked(move |_| { u.refresh(); u.log("已重新检测 Wine 与官方客户端状态"); });
    }
    {
        let u = ui.clone();
        btn_download.connect_clicked(move |_| { wine::open_download_page(); u.log("已在系统浏览器打开豆包官方下载页（非内嵌网页）"); });
    }
    {
        let u = ui.clone();
        btn_install.connect_clicked(move |_| u.on_pick(false));
    }
    {
        let u = ui.clone();
        btn_deploy.connect_clicked(move |_| u.on_pick(true));
    }
    {
        let u = ui.clone();
        btn_cmd.connect_clicked(move |_| {
            let cmd = wine::install_cmd();
            let clip = gtk::Clipboard::get(&gtk::gdk::SELECTION_CLIPBOARD);
            {
                clip.set_text(cmd);
            }
            u.log(&format!("已复制安装命令：{}", cmd));
        });
    }

    // 后台线程消息泵
    {
        let u = ui.clone();
        gtk::glib::timeout_add_local(Duration::from_millis(80), move || {
            while let Ok(m) = rx.try_recv() {
                match m {
                    Msg::Log(s) => u.log(&s),
                    Msg::Done => u.job_done(),
                }
            }
            gtk::glib::ControlFlow::Continue
        });
    }

    ui.log("准备就绪。本软件为独立的「豆包官方 Windows 版（Wine）」，不内嵌网页；请先检查上方状态。");
    ui.refresh();
    win.show_all();
    if !ui.hint.is_visible() { ui.hint.hide(); }
    ui
}

fn print_status() -> i32 {
    let (wine_txt, prefix_txt, client_txt, tool_txt, _) = wine::status_report();
    let wine_name = wine::find_wine().map(|(n, _)| n).unwrap_or_default();
    let m = wine::load_marker().map(|m| m.exe).unwrap_or_default();
    println!("wine={} version={} prefix={} client={}", wine_name, wine::wine_version(), wine::prefix_dir().display(), m);
    println!("Wine 状态：{}", wine_txt);
    println!("Wine 前缀：{}", prefix_txt);
    println!("官方客户端：{}", client_txt);
    println!("解包工具：{}", tool_txt);
    0
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--version") { println!("doubao-official-wine {}", VERSION); return; }
    if args.iter().any(|a| a == "--status") { std::process::exit(print_status()); }
    if args.iter().any(|a| a == "--launch") {
        match wine::launch_client() {
            Ok(m) => { println!("{}", m); std::process::exit(0); }
            Err(e) => { println!("{}", e); std::process::exit(2); }
        }
    }
    if let Some(i) = args.iter().position(|a| a == "--deploy") {
        if i + 1 >= args.len() { eprintln!("用法：doubao-official-wine --deploy /path/to/offline.exe"); std::process::exit(2); }
        std::process::exit(wine::cli_deploy(&args[i + 1]));
    }
    if args.iter().any(|a| a == "--help") {
        println!("豆包官方 Windows 版（Wine）{}\n用法：\n  doubao-official-wine             打开图形界面\n  doubao-official-wine --status    查看 Wine/前缀/官方客户端状态\n  doubao-official-wine --deploy X  离机部署官方离线 .exe\n  doubao-official-wine --launch    启动已部署的官方 Windows 客户端", VERSION);
        return;
    }
    if gtk::init().is_err() { eprintln!("无法初始化 GTK3，请确认已安装 libgtk-3-0 且有可用显示（DISPLAY / WAYLAND_DISPLAY）"); std::process::exit(1); }
    let ui = build_ui();
    let w = ui.win.clone();
    w.connect_destroy(|_| gtk::main_quit());
    gtk::main();
    // 阻止 Rc 提前释放（窗口销毁后才会走到这里）
    let _keep = RefCell::new(ui);
}
