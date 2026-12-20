//! 7-Zip 文件管理器（Linux 原生版）—— 纯 Rust + GTK3 界面。
//! 压缩/解压引擎为随包附带的官方 7-Zip 26.02 Linux 命令行 7zz；本程序不加载网页/Electron。
use gtk::prelude::*;
use gtk::{Align, Box as GBox, Button, CellRendererText, Entry, FileChooserAction, FileChooserDialog, HeaderBar, Label, ListStore, Orientation, PolicyType, ResponseType, ScrolledWindow, SelectionMode, TextView, TreeView, TreeViewColumn, Window, WrapMode};
use std::cell::{Cell, RefCell};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::rc::Rc;
use std::sync::mpsc;
use std::time::Duration;

const APP: &str = "sevenzip-native";
const VERSION: &str = "1.0.0";
const ARCHIVE_EXT: &[&str] = &["7z","zip","tar","gz","tgz","xz","txz","bz2","tbz2","rar","iso","deb","rpm","wim","cab","ar","zst","lz4","lzma","apk","jar","img"];

fn engine() -> PathBuf {
    if let Ok(p) = std::env::var("SEVENZIP_NATIVE_BIN") { return PathBuf::from(p); }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            for c in [dir.join("7zz"), dir.join("../../assets/7zz"), dir.parent().unwrap_or(dir).join("lib/sevenzip-native/7zz")] { if c.is_file() { return c; } }
        }
    }
    for c in ["/usr/lib/sevenzip-native/7zz", "/usr/bin/7zz", "/usr/local/bin/7zz"] { let p = PathBuf::from(c); if p.is_file() { return p; } }
    PathBuf::from("7zz")
}
fn is_archive(p: &Path) -> bool {
    p.extension().and_then(|e| e.to_str()).map(|e| ARCHIVE_EXT.contains(&e.to_ascii_lowercase().as_str())).unwrap_or(false)
}
fn human(n: u64) -> String {
    if n < 1024 { return format!("{} B", n); }
    let units = ["KB","MB","GB","TB"]; let mut v = n as f64 / 1024.0; let mut i = 0;
    while v >= 1024.0 && i < units.len()-1 { v /= 1024.0; i += 1; }
    format!("{:.1} {}", v, units[i])
}
fn fmt_time(t: Option<std::time::SystemTime>) -> String {
    let Some(t) = t else { return String::new() };
    let secs = t.duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) as i64;
    let mut tm: libc::tm = unsafe { std::mem::zeroed() }; unsafe { libc::localtime_r(&secs, &mut tm) };
    format!("{:04}-{:02}-{:02} {:02}:{:02}", tm.tm_year + 1900, tm.tm_mon + 1, tm.tm_mday, tm.tm_hour, tm.tm_min)
}
fn apply_css() {
    let css = b"
    window { background: #f3f5f9; }
    headerbar { background: #ffffff; border-bottom: 1px solid #e2e6ef; box-shadow: none; }
    .toolbar { background: #ffffff; border-bottom: 1px solid #e2e6ef; padding: 7px 10px; }
    button.tool { background: #eef2fa; color: #172033; border: none; border-radius: 8px; padding: 6px 11px; font-weight: 600; }
    button.tool:hover { background: #dfe7f6; }
    button.go { background: #0a66ff; color: #ffffff; border: none; border-radius: 8px; padding: 6px 14px; font-weight: 700; }
    button.go:hover { background: #0755d6; }
    entry { border-radius: 8px; padding: 5px 8px; }
    treeview:selected { background: #dbe8ff; color: #102040; }
    textview.log, textview.log text { font-family: monospace; font-size: 11px; background: #111827; color: #d7e2f5; }
    .status { background: #e9eef7; color: #32405a; font-size: 12px; padding: 4px 10px; }
    .badge { background: #e7f7ee; color: #147a44; border-radius: 6px; padding: 3px 8px; font-weight: 700; font-size: 11px; }
    ";
    if let Some(screen) = gtk::gdk::Screen::default() {
        let p = gtk::CssProvider::new(); let _ = p.load_from_data(css);
        gtk::StyleContext::add_provider_for_screen(&screen, &p, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
    }
}
#[derive(Clone)]
struct Row { name: String, path: String, size: u64, modified: String, attr: String, folder: bool }

struct App {
    win: Window, path_entry: Entry, store: ListStore, tree: TreeView, log: TextView, status: Label, badge: Label,
    cwd: RefCell<PathBuf>, archive: RefCell<Option<String>>, prefix: RefCell<String>, rows: RefCell<Vec<Row>>, busy: Cell<bool>,
    btn_add: Button, btn_extract: Button, btn_test: Button, btn_info: Button,
}
impl App {
    fn logln(&self, s: &str) {
        let buf = self.log.buffer().expect("buf");
        buf.insert(&mut buf.end_iter(), &format!("{}\n", s));
        if let Some(m) = buf.get_insert() { self.log.scroll_to_mark(&m, 0.0, false, 0.0, 0.0); }
    }
    fn set_busy(&self, b: bool) {
        self.busy.set(b);
        for x in [&self.btn_add, &self.btn_extract, &self.btn_test, &self.btn_info] { x.set_sensitive(!b); }
        self.win.set_title(&format!("{} — 7-Zip 文件管理器 {}", if b { "正在处理…" } else { "Rust 原生版" }, VERSION));
    }
    fn set_rows(&self, rows: Vec<Row>) {
        self.store.clear();
        for r in &rows { self.store.set(&self.store.append(), &[(0, &r.name), (1, &if r.folder { String::new() } else { human(r.size) }), (2, &r.modified), (3, &r.attr)]); }
        self.status.set_text(&format!("{} 个项目", rows.len()));
        *self.rows.borrow_mut() = rows;
    }
    fn refresh(&self) {
        let arch = self.archive.borrow().clone(); let cwd = self.cwd.borrow().clone();
        if let Some(arch) = arch { self.list_archive(&arch); } else { self.list_dir(cwd); }
    }
    fn update_badge(&self) {
        if let Some(a) = self.archive.borrow().clone() {
            let p = self.prefix.borrow().clone();
            let inside = if p.is_empty() { String::new() } else { format!(" › {}", p.trim_end_matches('/')) };
            self.badge.set_text(&format!("压缩包：{}{}", Path::new(&a).file_name().and_then(|x| x.to_str()).unwrap_or(&a), inside));
            self.path_entry.set_text(&format!("{}{}", a, inside));
        } else {
            self.badge.set_text("文件系统");
            self.path_entry.set_text(&self.cwd.borrow().to_string_lossy());
        }
    }
    fn list_dir(&self, dir: PathBuf) {
        *self.archive.borrow_mut() = None; *self.prefix.borrow_mut() = String::new();
        let dir = if dir.is_dir() { dir } else { dir.parent().map(|p| p.to_path_buf()).unwrap_or_else(|| PathBuf::from("/")) };
        match fs::read_dir(&dir) {
            Ok(rd) => {
                let mut rows: Vec<Row> = Vec::new();
                for e in rd.flatten() {
                    let p = e.path(); let name = e.file_name().to_string_lossy().to_string();
                    let md = e.metadata().ok(); let folder = p.is_dir();
                    rows.push(Row { name, path: p.to_string_lossy().to_string(), size: md.as_ref().map(|m| m.len()).unwrap_or(0), modified: md.as_ref().and_then(|m| m.modified().ok()).map(|t| fmt_time(Some(t))).unwrap_or_default(), attr: md.as_ref().map(|m| { let mode = m.permissions().mode(); if folder { "目录".into() } else if mode & 0o111 != 0 { "可执行".into() } else { "文件".into() } }).unwrap_or_default(), folder });
                }
                rows.sort_by(|a, b| b.folder.cmp(&a.folder).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
                *self.cwd.borrow_mut() = dir; self.set_rows(rows); self.update_badge();
            }
            Err(e) => { self.logln(&format!("无法打开目录：{}", e)); self.status.set_text(&format!("打开失败：{}", e)); }
        }
    }
    fn list_archive(&self, arch: &str) {
        let out = Command::new(engine()).env("LC_ALL", "C").args(["l", "-slt", "--", arch]).output();
        match out {
            Ok(o) if o.status.success() => {
                let text = String::from_utf8_lossy(&o.stdout);
                let prefix = self.prefix.borrow().clone();
                let mut rows: Vec<Row> = Vec::new(); let mut seen = false;
                let mut cur: Vec<(String,String)> = Vec::new();
                let mut flush = |cur: &mut Vec<(String,String)>, rows: &mut Vec<Row>| {
                    let get = |k: &str| cur.iter().find(|(a,_)| a == k).map(|(_,b)| b.clone()).unwrap_or_default();
                    let p = get("Path"); if !p.is_empty() {
                        let folder = get("Folder").trim() == "+" || p.ends_with('/');
                        let name_rel = p.strip_prefix(&prefix).unwrap_or(&p);
                        if p != prefix && !name_rel.is_empty() {
                            let first = name_rel.trim_start_matches('/').split('/').next().unwrap_or("").to_string();
                            if !first.is_empty() && (folder || !p[prefix.len()..].trim_start_matches('/').contains('/')) {
                                let full = format!("{}{}", prefix, first);
                                if !rows.iter().any(|r| r.path == full) {
                                    rows.push(Row { name: first.clone(), path: full, size: get("Size").parse().unwrap_or(0), modified: get("Modified").chars().take(16).collect(), attr: get("Attributes"), folder: folder || name_rel.trim_start_matches('/').contains('/') });
                                }
                            }
                        }
                    }
                    cur.clear();
                };
                for l in text.lines() {
                    if l == "----------" { seen = true; continue; }
                    if !seen { continue; }
                    if l.trim().is_empty() { flush(&mut cur, &mut rows); continue; }
                    if let Some((k, v)) = l.split_once(" = ") { cur.push((k.trim().to_string(), v.to_string())); }
                }
                flush(&mut cur, &mut rows);
                rows.sort_by(|a, b| b.folder.cmp(&a.folder).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
                *self.archive.borrow_mut() = Some(arch.to_string());
                self.set_rows(rows); self.update_badge();
                self.btn_extract.set_sensitive(!self.busy.get()); self.btn_test.set_sensitive(!self.busy.get()); self.btn_info.set_sensitive(!self.busy.get());
            }
            Ok(o) => { let err = String::from_utf8_lossy(&o.stderr); self.logln(&format!("7zz 无法列出该文件：{}", err.trim())); }
            Err(e) => self.logln(&format!("无法启动 7zz 引擎（{}）：{}", engine().display(), e)),
        }
    }
    fn open_path(&self, p: &str) {
        let path = PathBuf::from(p);
        if path.is_dir() { self.list_dir(path); } else if is_archive(&path) { *self.prefix.borrow_mut() = String::new(); self.list_archive(p); } else { self.status.set_text("不是目录或受支持的压缩包"); }
    }
    fn selected_paths(&self) -> Vec<String> {
        let (paths, _model) = self.tree.selection().selected_rows();
        let mut out = Vec::new();
        for tp in paths { if let Some(idx) = tp.indices().first() { if let Some(r) = self.rows.borrow().get(*idx as usize) { out.push(r.path.clone()); } } }
        out
    }
    fn run_async(app: &Rc<App>, title: &str, args: Vec<String>, done: Option<Box<dyn Fn(&Rc<App>, bool)>>) {
        if app.busy.get() { return; }
        let (tx, rx) = mpsc::channel::<String>();
        app.set_busy(true); app.logln(&format!("▶ {}", title)); app.status.set_text(title);
        let eng = engine(); let args2 = args.clone();
        std::thread::spawn(move || {
            let _ = tx.send(format!("$ 7zz {}", args2.join(" ")));
            match Command::new(&eng).env("LC_ALL", "C").args(&args2).output() {
                Ok(o) => {
                    let so = String::from_utf8_lossy(&o.stdout); let se = String::from_utf8_lossy(&o.stderr);
                    let all: Vec<&str> = so.lines().chain(se.lines()).collect();
                    let start = all.len().saturating_sub(400);
                    for l in &all[start..] { let _ = tx.send(l.to_string()); }
                    let _ = tx.send(format!("__EXIT__{}", o.status.code().unwrap_or(-1)));
                }
                Err(e) => { let _ = tx.send(format!("启动引擎失败：{}", e)); let _ = tx.send("__EXIT__-1".into()); }
            }
        });
        let done = done.map(|f| Rc::new(f) as Rc<dyn Fn(&Rc<App>, bool)>);
        let a = app.clone();
        gtk::glib::timeout_add_local(Duration::from_millis(60), move || {
            while let Ok(line) = rx.try_recv() {
                if let Some(code) = line.strip_prefix("__EXIT__") {
                    let ok = code == "0"; a.set_busy(false); a.logln(if ok { "✔ 操作完成" } else { "✘ 操作失败，详见上方 7zz 输出" });
                    a.status.set_text(if ok { "完成" } else { "失败" });
                    if let Some(f) = &done { f(&a, ok); }
                    return gtk::glib::ControlFlow::Break;
                } else { a.logln(&line); }
            }
            gtk::glib::ControlFlow::Continue
        });
    }
}

fn tb(text: &str, cls: &str) -> Button { let b = Button::with_label(text); b.style_context().add_class(cls); b }

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--version") { println!("sevenzip-native {} (7-Zip 26.02 Rust GTK3 GUI)", VERSION); return; }
    if let Some(i) = args.iter().position(|a| a == "--list") {
        let arch = args.get(i + 1).cloned().unwrap_or_default();
        match Command::new(engine()).env("LC_ALL", "C").args(["l", "-slt", "--", &arch]).output() {
            Ok(o) => { print!("{}", String::from_utf8_lossy(&o.stdout)); std::process::exit(if o.status.success() { 0 } else { 1 }); }
            Err(e) => { eprintln!("无法启动 7zz：{}", e); std::process::exit(2); }
        }
    }
    if gtk::init().is_err() { eprintln!("无法初始化 GTK3 图形界面"); std::process::exit(1); }
    apply_css();
    let win = Window::new(gtk::WindowType::Toplevel);
    win.set_title(&format!("7-Zip 文件管理器 Rust 原生版 {}", VERSION)); win.set_default_size(1120, 720); win.set_position(gtk::WindowPosition::Center);
    let hb = HeaderBar::new(); hb.set_show_close_button(true); hb.set_title(Some("7-Zip 文件管理器")); hb.set_subtitle(Some(&format!("纯 Rust + GTK3 · 内置官方 7zz 26.02 · v{}", VERSION)));
    let badge = Label::new(Some("文件系统")); badge.style_context().add_class("badge"); hb.pack_end(&badge); win.set_titlebar(Some(&hb));

    let root = GBox::new(Orientation::Vertical, 0);
    let bar = GBox::new(Orientation::Horizontal, 6); bar.style_context().add_class("toolbar");
    let btn_up = tb("↑ 上级", "tool"); let btn_home = tb("主目录", "tool"); let btn_refresh = tb("刷新", "tool");
    let path_entry = Entry::new(); path_entry.set_hexpand(true); path_entry.set_placeholder_text(Some("输入目录或压缩包路径"));
    let btn_go = tb("前往", "go");
    let btn_open = tb("打开压缩包…", "tool");
    let btn_add = tb("➕ 添加到压缩包…", "tool"); let btn_extract = tb("📦 解压到…", "tool"); let btn_test = tb("✓ 测试", "tool"); let btn_info = tb("ℹ 信息", "tool");
    for w in [&btn_up, &btn_home, &btn_refresh] { bar.pack_start(w, false, false, 0); }
    bar.pack_start(&path_entry, true, true, 0); bar.pack_start(&btn_go, false, false, 0);
    for w in [&btn_open, &btn_add, &btn_extract, &btn_test, &btn_info] { bar.pack_start(w, false, false, 0); }
    root.pack_start(&bar, false, false, 0);

    let store = ListStore::new(&[gtk::glib::Type::STRING, gtk::glib::Type::STRING, gtk::glib::Type::STRING, gtk::glib::Type::STRING]);
    let tree = TreeView::with_model(&store); tree.set_headers_visible(true);
    tree.selection().set_mode(SelectionMode::Multiple);
    for (i, (title, expand)) in [("名称", true), ("大小", false), ("修改时间", false), ("属性", false)].iter().enumerate() {
        let r = CellRendererText::new(); let c = TreeViewColumn::new(); c.set_title(title); gtk::prelude::CellLayoutExt::pack_start(&c, &r, true); gtk::prelude::CellLayoutExt::add_attribute(&c, &r, "text", i as i32); if *expand { c.set_expand(true); } tree.append_column(&c);
    }
    let sw = ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>); sw.set_policy(PolicyType::Automatic, PolicyType::Automatic); sw.add(&tree); sw.set_vexpand(true);
    root.pack_start(&sw, true, true, 0);

    let log = TextView::new(); log.set_editable(false); log.set_cursor_visible(false); log.set_wrap_mode(WrapMode::Char); log.set_monospace(true); log.style_context().add_class("log");
    let lsw = ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>); lsw.set_policy(PolicyType::Automatic, PolicyType::Automatic); lsw.add(&log); lsw.set_size_request(-1, 150);
    root.pack_start(&lsw, false, false, 0);
    let status = Label::new(Some("就绪")); status.set_halign(Align::Start); status.set_xalign(0.0); status.style_context().add_class("status"); root.pack_start(&status, false, false, 0);
    win.add(&root);

    let app = Rc::new(App {
        win: win.clone(), path_entry: path_entry.clone(), store: store.clone(), tree: tree.clone(), log: log.clone(), status: status.clone(), badge: badge.clone(),
        cwd: RefCell::new(std::env::var("HOME").map(PathBuf::from).unwrap_or_else(|_| PathBuf::from("/"))), archive: RefCell::new(None), prefix: RefCell::new(String::new()),
        rows: RefCell::new(Vec::new()), busy: Cell::new(false), btn_add: btn_add.clone(), btn_extract: btn_extract.clone(), btn_test: btn_test.clone(), btn_info: btn_info.clone(),
    });
    app.logln(&format!("7-Zip 文件管理器 Rust 原生版 {} ｜ 引擎：{}", VERSION, engine().display()));
    if !engine().is_file() { app.logln("⚠ 未找到内置 7zz 引擎，请安装本 deb 或设置 SEVENZIP_NATIVE_BIN"); }
    app.refresh();
    for a in args.iter().skip(1) { if !a.starts_with('-') && Path::new(a).exists() { app.open_path(a); break; } }

    { let a = app.clone(); btn_refresh.connect_clicked(move |_| a.refresh()); }
    { let a = app.clone(); btn_go.connect_clicked(move |_| a.open_path(&a.path_entry.text())); }
    { let a = app.clone(); let e = path_entry.clone(); let a2 = a.clone(); let e2 = e.clone(); e.connect_activate(move |_| a2.open_path(&e2.text())); }
    { let a = app.clone(); btn_home.connect_clicked(move |_| a.list_dir(PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| "/".into())))); }
    { let a = app.clone(); btn_up.connect_clicked(move |_| {
        if let Some(arch) = a.archive.borrow().clone() {
            let mut p = a.prefix.borrow().clone(); let t = p.trim_end_matches('/').to_string();
            match t.rfind('/') { Some(i) => p = t[..=i].to_string(), None => p.clear() }
            *a.prefix.borrow_mut() = p; a.list_archive(&arch);
        } else { let d = a.cwd.borrow().clone(); if let Some(par) = d.parent() { a.list_dir(par.to_path_buf()); } }
    }); }
    { let a = app.clone(); tree.connect_row_activated(move |_, path, _| {
        if let Some(r) = a.rows.borrow().get(path.indices()[0] as usize).cloned() {
            if let Some(arch) = a.archive.borrow().clone() {
                if r.folder { *a.prefix.borrow_mut() = format!("{}/", r.path.trim_end_matches('/')); a.list_archive(&arch); }
                else { a.logln(&format!("文件：{} ｜ 大小：{} ｜ 属性：{}", r.path, human(r.size), r.attr)); }
            } else { a.open_path(&r.path); }
        }
    }); }
    { let a = app.clone(); btn_open.connect_clicked(move |_| {
        let dlg = FileChooserDialog::new(Some("选择压缩包"), Some(&a.win), FileChooserAction::Open);
        dlg.add_buttons(&[("取消", ResponseType::Cancel), ("打开", ResponseType::Accept)]);
        let f = gtk::FileFilter::new(); f.set_name(Some("压缩包 / 镜像")); for e in ARCHIVE_EXT { f.add_pattern(&format!("*.{}", e)); f.add_pattern(&format!("*.{}", e.to_ascii_uppercase())); } dlg.add_filter(f);
        let fa = gtk::FileFilter::new(); fa.set_name(Some("所有文件")); fa.add_pattern("*"); dlg.add_filter(fa);
        if dlg.run() == ResponseType::Accept { if let Some(p) = dlg.filename() { *a.prefix.borrow_mut() = String::new(); a.list_archive(&p.to_string_lossy()); } }
        dlg.close();
    }); }
    { let a = app.clone(); btn_add.connect_clicked(move |_| {
        if a.archive.borrow().is_some() { a.logln("当前正在浏览压缩包，请先点“上级/刷新”回到文件系统再添加"); return; }
        let mut files = a.selected_paths();
        if files.is_empty() { files.push(a.cwd.borrow().to_string_lossy().to_string()); }
        let dlg = FileChooserDialog::new(Some("另存压缩包（按扩展名决定格式：.7z/.zip/.tar/.tar.gz 等）"), Some(&a.win), FileChooserAction::Save);
        dlg.add_buttons(&[("取消", ResponseType::Cancel), ("添加", ResponseType::Accept)]); dlg.set_do_overwrite_confirmation(true);
        dlg.set_current_folder(a.cwd.borrow().as_path()); dlg.set_current_name("新建压缩包.7z");
        if dlg.run() == ResponseType::Accept {
            if let Some(out) = dlg.filename() {
                let mut v: Vec<String> = vec!["a".into(), "-y".into(), out.to_string_lossy().to_string()]; v.extend(files.clone());
                let a2 = a.clone(); let out2 = out.clone();
                App::run_async(&a, "添加文件到压缩包", v, Some(Box::new(move |app, ok| { if ok { let o = out2.to_string_lossy().to_string(); let _ = app; app.open_path(&o); } })));
            }
        }
        dlg.close();
    }); }
    { let a = app.clone(); btn_extract.connect_clicked(move |_| {
        let arch = match a.archive.borrow().clone() { Some(x) => x, None => { a.logln("请先双击或打开一个压缩包再解压"); return; } };
        let dlg = FileChooserDialog::new(Some("选择解压目标文件夹"), Some(&a.win), FileChooserAction::SelectFolder);
        dlg.add_buttons(&[("取消", ResponseType::Cancel), ("解压到此", ResponseType::Accept)]);
        if dlg.run() == ResponseType::Accept {
            if let Some(dest) = dlg.filename() {
                let v: Vec<String> = vec!["x".into(), "-y".into(), format!("-o{}", dest.to_string_lossy()), arch.clone()];
                let dest2 = dest.clone();
                App::run_async(&a, "解压全部内容", v, Some(Box::new(move |app, ok| { if ok { app.logln(&format!("已解压到：{}", dest2.display())); } })));
            }
        }
        dlg.close();
    }); }
    { let a = app.clone(); btn_test.connect_clicked(move |_| {
        let target = a.archive.borrow().clone().unwrap_or_else(|| a.cwd.borrow().to_string_lossy().to_string());
        App::run_async(&a, "测试完整性", vec!["t".into(), "-y".into(), target], None);
    }); }
    { let a = app.clone(); btn_info.connect_clicked(move |_| {
        let target = a.archive.borrow().clone().unwrap_or_else(|| a.cwd.borrow().to_string_lossy().to_string());
        App::run_async(&a, "查看技术信息", vec!["l".into(), "-slt".into(), "--".into(), target], None);
    }); }
    win.connect_destroy(|_| gtk::main_quit());
    win.show_all(); gtk::main();
}
