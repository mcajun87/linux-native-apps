//! 7-Zip 文件管理器（Linux 原生版）—— 纯 Rust + GTK3 界面。
//! 界面结构、工具栏图标、对话框字段和压缩格式图标均对照官方 7-Zip 26.06 7zFM；
//! 压缩/解压引擎为随包附带的官方 7-Zip 26.06 Linux 版 7zz，不加载网页/Electron/WebView。
use gtk::prelude::*;
use gtk::{Align, Box as GBox, Button, CellRendererPixbuf, CellRendererText, CheckButton, ComboBoxText, Dialog, DialogFlags, Entry, FileChooserAction, FileChooserDialog, Grid, Image, Label, ListStore, Menu, MenuBar, MenuItem, MessageDialog, MessageType, Orientation, PolicyType, ProgressBar, ResponseType, ScrolledWindow, SelectionMode, SeparatorMenuItem, ShadowType, SortType, TextView, TreePath, TreeView, TreeViewColumn, Window, WrapMode};
use gtk::gdk;
use gtk::gdk::keys::constants as key;
use gtk::gdk_pixbuf::{Colorspace, InterpType, Pixbuf};
use std::cell::{Cell, RefCell};
use std::fs;
use std::io;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::rc::Rc;
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, SystemTime};

const VERSION: &str = "2.0.0";
const ENGINE_VERSION_FALLBACK: &str = "26.06";
const ARCHIVE_EXT: &[&str] = &["7z","zip","tar","gz","tgz","xz","txz","bz2","tbz2","rar","iso","deb","rpm","wim","cab","ar","zst","lz4","lzma","apk","jar","img","dmg","squashfs","vhd","vmdk"];
const KNOWN_EXT: &[&str] = &[".7z",".zip",".tar",".gz",".tgz",".bz2",".tbz2",".xz",".txz",".wim"];

fn engine() -> PathBuf {
    if let Ok(p) = std::env::var("SEVENZIP_NATIVE_BIN") { return PathBuf::from(p); }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            for c in [dir.join("7zz"), dir.join("../../assets/7zz"), dir.parent().unwrap_or(dir).join("lib/sevenzip-native/7zz")] {
                if c.is_file() { return c; }
            }
        }
    }
    for c in ["/usr/lib/sevenzip-native/7zz", "/usr/bin/7zz", "/usr/local/bin/7zz"] {
        let p = PathBuf::from(c); if p.is_file() { return p; }
    }
    PathBuf::from("7zz")
}

fn assets_root() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("SEVENZIP_NATIVE_ASSETS") {
        let pb = PathBuf::from(p); if pb.join("icons").is_dir() { return Some(pb); }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            for c in [dir.join("assets"), dir.join("../../assets"), dir.parent().unwrap_or(dir).join("share/sevenzip-native"), PathBuf::from("/usr/share/sevenzip-native")] {
                if c.join("icons").is_dir() { return Some(c); }
            }
        }
    }
    let p = PathBuf::from("/usr/share/sevenzip-native");
    if p.join("icons").is_dir() { Some(p) } else { None }
}

fn icon_file(rel: &str) -> Option<PathBuf> {
    let root = assets_root()?;
    let p = root.join("icons").join(rel);
    if p.is_file() { Some(p) } else { None }
}

fn load_icon(rel: &str) -> Option<Pixbuf> {
    let p = icon_file(rel)?;
    Pixbuf::from_file(&p).ok()
}

fn fallback_pixbuf() -> Pixbuf {
    Pixbuf::new(Colorspace::Rgb, true, 8, 24, 24).unwrap_or_else(|| {
        Pixbuf::new(Colorspace::Rgb, true, 8, 1, 1).expect("pixbuf")
    })
}

fn is_archive(p: &Path) -> bool {
    p.extension().and_then(|e| e.to_str()).map(|e| ARCHIVE_EXT.contains(&e.to_ascii_lowercase().as_str())).unwrap_or(false)
}

fn archive_ext(p: &Path) -> String {
    p.extension().and_then(|e| e.to_str()).map(|s| s.to_ascii_lowercase()).unwrap_or_default()
}

fn icon_for(folder: bool, archive_file: bool, name: &str) -> Pixbuf {
    if folder { return load_icon("folder.png").unwrap_or_else(fallback_pixbuf); }
    if archive_file {
        let ext = archive_ext(Path::new(name));
        if let Some(p) = load_icon(&format!("format/{}.png", ext)) { return p; }
        if let Some(p) = load_icon("format/7z.png") { return p; }
    }
    load_icon("file.png").unwrap_or_else(fallback_pixbuf)
}

fn human(n: u64) -> String {
    if n < 1024 { return format!("{} 字节", n); }
    let units = ["KB","MB","GB","TB"]; let mut v = n as f64 / 1024.0; let mut i = 0;
    while v >= 1024.0 && i < units.len()-1 { v /= 1024.0; i += 1; }
    format!("{:.1} {}", v, units[i])
}

fn fmt_time(t: Option<SystemTime>) -> String {
    let Some(t) = t else { return String::new() };
    let secs = t.duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) as i64;
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    unsafe { libc::localtime_r(&secs, &mut tm) };
    format!("{:04}-{:02}-{:02} {:02}:{:02}", tm.tm_year + 1900, tm.tm_mon + 1, tm.tm_mday, tm.tm_hour, tm.tm_min)
}

fn short_time(s: &str) -> String {
    let t = s.trim();
    if t.len() >= 16 { t[..16].to_string() } else { t.to_string() }
}

fn apply_css() {
    let css = b"
    window { background: #f0f0f0; color: #000000; font-family: 'Source Han Sans CN','Noto Sans CJK SC','Microsoft YaHei',sans-serif; font-size: 13px; }
    menubar { background: #f0f0f0; border-bottom: 1px solid #d4d4d4; padding: 0; box-shadow: none; min-height: 22px; }
    menubar > menuitem { padding: 3px 8px; border-radius: 0; }
    menubar > menuitem:hover { background: #cce8ff; color: #000000; }
    menu menuitem { padding: 4px 18px; min-height: 18px; }
    .toolbar { background: #f0f0f0; border-bottom: 1px solid #d4d4d4; padding: 2px 4px; }
    button.tool { background: #f0f0f0; border: 1px solid transparent; border-radius: 2px; padding: 1px 4px 2px 4px; box-shadow: none; min-width: 52px; }
    button.tool:hover { background: #e5f3ff; border-color: #8cc4f0; }
    button.tool:active { background: #cce8ff; }
    button.tool label { font-size: 12px; }
    .pathbar { background: #f0f0f0; border-bottom: 1px solid #d4d4d4; padding: 2px 4px; }
    button.pathbtn { background: #f0f0f0; border: 1px solid transparent; border-radius: 2px; padding: 1px 6px; min-width: 24px; box-shadow: none; font-size: 15px; }
    button.pathbtn:hover { background: #e5f3ff; border-color: #8cc4f0; }
    entry.pathbox { background: #ffffff; color: #000000; border: 1px solid #7a7a7a; border-radius: 0; padding: 2px 5px; box-shadow: none; min-height: 22px; }
    scrolledwindow.listframe { border: 1px solid #a0a0a0; }
    treeview.view { background: #ffffff; color: #000000; }
    treeview.view:selected { background: #cce8ff; color: #000000; }
    treeview.view header button { background: #f0f0f0; color: #000000; border: 1px solid #c8c8c8; border-radius: 0; padding: 2px 6px; font-weight: normal; box-shadow: none; }
    .statusbar { background: #f0f0f0; border-top: 1px solid #d4d4d4; padding: 1px 6px; font-size: 12px; }
    .statusbar label { padding: 1px 4px; }
    dialog { background: #f0f0f0; }
    dialog button { border-radius: 2px; min-width: 70px; padding: 4px 12px; }
    .dlg-hint { color: #555555; font-size: 12px; }
    ";
    if let Some(screen) = gdk::Screen::default() {
        let p = gtk::CssProvider::new();
        let _ = p.load_from_data(css);
        gtk::StyleContext::add_provider_for_screen(&screen, &p, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Loc { archive: Option<String>, path: String }

impl Loc {
    fn fs(p: impl Into<String>) -> Self { Self { archive: None, path: p.into() } }
    fn arc(a: impl Into<String>, p: impl Into<String>) -> Self { Self { archive: Some(a.into()), path: p.into() } }
}

fn loc_display(loc: &Loc) -> String {
    if let Some(a) = &loc.archive {
        let p = loc.path.trim_matches('/');
        if p.is_empty() { format!("{}/", a) } else { format!("{}/{}", a, p) }
    } else {
        let s = loc.path.trim_end_matches('/');
        if s.is_empty() { "/".into() } else { format!("{}/", s) }
    }
}

#[derive(Clone, Debug)]
struct Config {
    show_hidden: bool,
    temp_dir: String,
    last: Option<Loc>,
    bookmarks: Vec<Loc>,
}

fn home_dir() -> PathBuf {
    std::env::var("HOME").map(PathBuf::from).unwrap_or_else(|_| PathBuf::from("/"))
}

fn config_path() -> PathBuf {
    let base = std::env::var("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or_else(|_| home_dir().join(".config"));
    base.join("sevenzip-native").join("config.conf")
}

impl Default for Config {
    fn default() -> Self {
        Self { show_hidden: false, temp_dir: "/tmp".into(), last: Some(Loc::fs(home_dir().to_string_lossy().to_string())), bookmarks: Vec::new() }
    }
}

fn load_config() -> Config {
    let mut c = Config::default();
    let Ok(text) = fs::read_to_string(config_path()) else { return c };
    for line in text.lines() {
        if let Some(v) = line.strip_prefix("show_hidden=") { c.show_hidden = v == "1"; }
        else if let Some(v) = line.strip_prefix("temp_dir=") { if !v.trim().is_empty() { c.temp_dir = v.to_string(); } }
        else if let Some(v) = line.strip_prefix("last_fs=") { c.last = Some(Loc::fs(v)); }
        else if let Some(v) = line.strip_prefix("last_arc=") {
            let (a, p) = match v.split_once('\t') { Some((a,b)) => (a.to_string(), b.to_string()), None => (v.to_string(), String::new()) };
            c.last = Some(Loc::arc(a, p));
        } else if let Some(v) = line.strip_prefix("bookmark_fs=") { c.bookmarks.push(Loc::fs(v)); }
        else if let Some(v) = line.strip_prefix("bookmark_arc=") {
            let (a, p) = match v.split_once('\t') { Some((a,b)) => (a.to_string(), b.to_string()), None => (v.to_string(), String::new()) };
            c.bookmarks.push(Loc::arc(a, p));
        }
    }
    c
}

fn write_config(c: &Config) -> io::Result<()> {
    let p = config_path();
    if let Some(d) = p.parent() { fs::create_dir_all(d)?; }
    let mut s = format!("show_hidden={}\ntemp_dir={}\n", if c.show_hidden { 1 } else { 0 }, c.temp_dir);
    if let Some(l) = &c.last {
        if let Some(a) = &l.archive { s.push_str(&format!("last_arc={}\t{}\n", a, l.path)); }
        else { s.push_str(&format!("last_fs={}\n", l.path)); }
    }
    for l in &c.bookmarks {
        if let Some(a) = &l.archive { s.push_str(&format!("bookmark_arc={}\t{}\n", a, l.path)); }
        else { s.push_str(&format!("bookmark_fs={}\n", l.path)); }
    }
    fs::write(p, s)
}

#[derive(Clone, Debug)]
struct Row {
    name: String,
    path: String,
    size: u64,
    size_text: String,
    modified: String,
    created: String,
    attributes: String,
    comment: String,
    folder: bool,
    archive_file: bool,
}

struct App {
    win: Window,
    path_entry: Entry,
    store: ListStore,
    tree: TreeView,
    columns: RefCell<Vec<TreeViewColumn>>,
    status_left: Label,
    cwd: RefCell<PathBuf>,
    archive: RefCell<Option<String>>,
    prefix: RefCell<String>,
    archive_password: RefCell<Option<String>>,
    rows: RefCell<Vec<Row>>,
    sort_col: Cell<i32>,
    sort_asc: Cell<bool>,
    busy: Cell<bool>,
    config: RefCell<Config>,
    bookmarks_menu: Menu,
    history: RefCell<Vec<Loc>>,
    hist_idx: Cell<usize>,
    engine_ver: RefCell<String>,
}

impl App {
    fn current_loc(&self) -> Loc {
        if let Some(a) = self.archive.borrow().clone() { Loc::arc(a, self.prefix.borrow().clone()) }
        else { Loc::fs(self.cwd.borrow().to_string_lossy().to_string()) }
    }
    fn display_current(&self) -> String { loc_display(&self.current_loc()) }
    fn set_status(&self, s: &str) { self.status_left.set_text(s); }
    fn update_location_ui(&self) {
        let disp = self.display_current();
        self.path_entry.set_text(&disp);
        self.win.set_title(&disp);
    }
    fn update_selection_status(&self) {
        let total = self.rows.borrow().len();
        let sel = self.selected_rows();
        if sel.is_empty() {
            self.status_left.set_text(&format!("{} 个对象", total));
        } else {
            let bytes: u64 = sel.iter().filter(|r| !r.folder).map(|r| r.size).sum();
            self.status_left.set_text(&format!("已选择 {} 个对象，{} 字节", sel.len(), bytes));
        }
    }
    fn selected_rows(&self) -> Vec<Row> {
        let (paths, _) = self.tree.selection().selected_rows();
        let rows = self.rows.borrow();
        let mut out = Vec::new();
        for p in paths { if let Some(i) = p.indices().first() { if let Some(r) = rows.get(*i as usize) { out.push(r.clone()); } } }
        out
    }
    fn on_sort(&self, col: i32) {
        if self.sort_col.get() == col { self.sort_asc.set(!self.sort_asc.get()); }
        else { self.sort_col.set(col); self.sort_asc.set(true); }
        for (i, c) in self.columns.borrow().iter().enumerate() {
            if i as i32 == col {
                c.set_sort_indicator(true);
                c.set_sort_order(if self.sort_asc.get() { SortType::Ascending } else { SortType::Descending });
            } else { c.set_sort_indicator(false); }
        }
        let mut rows = self.rows.borrow().clone();
        sort_rows(&mut rows, col, self.sort_asc.get());
        self.display_rows(rows);
    }
    fn display_rows(&self, rows: Vec<Row>) {
        self.store.clear();
        for r in &rows {
            let pix = icon_for(r.folder, r.archive_file, &r.name);
            let size = if r.folder { String::new() } else { r.size_text.clone() };
            self.store.set(&self.store.append(), &[
                (0, &pix), (1, &r.name), (2, &size), (3, &r.modified), (4, &r.created), (5, &r.attributes), (6, &r.comment),
            ]);
        }
        *self.rows.borrow_mut() = rows;
        self.update_selection_status();
    }
    fn set_rows(&self, mut rows: Vec<Row>) {
        sort_rows(&mut rows, self.sort_col.get(), self.sort_asc.get());
        self.display_rows(rows);
    }
    fn refresh(&self) {
        if self.busy.get() { return; }
        let cur_arch = self.archive.borrow().clone();
        if let Some(a) = cur_arch { let _ = self.list_archive(&a); }
        else { let cwd = self.cwd.borrow().clone(); let _ = self.list_dir(cwd); }
    }
    fn list_dir(&self, dir: PathBuf) -> bool {
        let dir = if dir.is_dir() { dir } else { dir.parent().map(|p| p.to_path_buf()).unwrap_or_else(|| PathBuf::from("/")) };
        let show_hidden = self.config.borrow().show_hidden;
        match fs::read_dir(&dir) {
            Ok(rd) => {
                let mut rows = Vec::new();
                for e in rd.flatten() {
                    let name = e.file_name().to_string_lossy().to_string();
                    if !show_hidden && name.starts_with('.') { continue; }
                    let p = e.path();
                    let md = fs::symlink_metadata(&p).ok();
                    let folder = p.is_dir();
                    let archive_file = !folder && is_archive(&p);
                    let size = md.as_ref().map(|m| m.len()).unwrap_or(0);
                    let modified = md.as_ref().and_then(|m| m.modified().ok()).map(|t| fmt_time(Some(t))).unwrap_or_default();
                    let created = md.as_ref().and_then(|m| m.created().ok()).map(|t| fmt_time(Some(t))).unwrap_or_default();
                    let attributes = if folder { "目录".into() } else if archive_file { "压缩包".into() } else { let mode = md.as_ref().map(|m| m.permissions().mode()).unwrap_or(0); if mode & 0o111 != 0 { "可执行".into() } else { "文件".into() } };
                    rows.push(Row { name, path: p.to_string_lossy().to_string(), size, size_text: human(size), modified, created, attributes, comment: String::new(), folder, archive_file });
                }
                *self.archive.borrow_mut() = None;
                *self.prefix.borrow_mut() = String::new();
                *self.cwd.borrow_mut() = dir;
                self.set_rows(rows);
                self.update_location_ui();
                true
            }
            Err(e) => {
                self.set_status(&format!("无法打开文件夹：{}", e));
                false
            }
        }
    }
    fn list_archive(&self, arch: &str) -> bool {
        let mut args: Vec<String> = vec!["l".into(), "-slt".into()];
        if let Some(p) = self.archive_password.borrow().clone() { if !p.is_empty() { args.push(format!("-p{}", p)); } }
        args.push("--".into()); args.push(arch.into());
        let out = Command::new(engine()).env("LC_ALL", "C.utf8").env("LANG", "C.utf8").args(&args).output();
        match out {
            Ok(o) if o.status.success() => {
                let text = String::from_utf8_lossy(&o.stdout).to_string();
                let prefix = self.prefix.borrow().clone();
                let mut rows = parse_archive_listing(&text, &prefix);
                sort_rows(&mut rows, self.sort_col.get(), self.sort_asc.get());
                *self.archive.borrow_mut() = Some(arch.to_string());
                self.display_rows(rows);
                self.update_location_ui();
                true
            }
            Ok(o) => {
                let err = String::from_utf8_lossy(&o.stderr).trim().to_string();
                let need_pwd = err.to_lowercase().contains("password") || err.to_lowercase().contains("encrypted");
                if need_pwd && self.archive_password.borrow().is_none() {
                    if let Some(p) = prompt_password(&self.win, "输入密码", &format!("“{}”已加密，请输入密码：", Path::new(arch).file_name().and_then(|x| x.to_str()).unwrap_or(arch))) {
                        *self.archive_password.borrow_mut() = Some(p);
                        return self.list_archive(arch);
                    }
                }
                self.set_status(&format!("无法打开压缩包：{}", err.lines().next().unwrap_or("未知错误")));
                false
            }
            Err(e) => { self.set_status(&format!("无法启动 7zz 引擎（{}）：{}", engine().display(), e)); false }
        }
    }
    fn navigate_loc(&self, loc: Loc) -> bool {
        if let Some(a) = loc.archive.clone() {
            if !Path::new(&a).is_file() { self.set_status(&format!("压缩包不存在：{}", a)); return false; }
            let same = { let cur = self.archive.borrow(); cur.as_deref() == Some(a.as_str()) };
            if !same { *self.archive_password.borrow_mut() = None; }
            *self.archive.borrow_mut() = Some(a.clone());
            *self.prefix.borrow_mut() = loc.path;
            self.list_archive(&a)
        } else {
            *self.archive.borrow_mut() = None;
            *self.prefix.borrow_mut() = String::new();
            *self.archive_password.borrow_mut() = None;
            self.list_dir(PathBuf::from(loc.path))
        }
    }
    fn push_history(&self, loc: Loc) {
        let mut h = self.history.borrow_mut();
        let idx = self.hist_idx.get();
        if idx + 1 < h.len() { h.truncate(idx + 1); }
        if h.last() != Some(&loc) { h.push(loc); self.hist_idx.set(h.len() - 1); }
    }
    fn save_last(&self) {
        let cur = self.current_loc();
        let mut cfg = self.config.borrow().clone();
        cfg.last = Some(cur);
        if write_config(&cfg).is_ok() { *self.config.borrow_mut() = cfg; }
    }
    fn go_loc(&self, loc: Loc, record: bool) {
        if self.navigate_loc(loc.clone()) {
            if record { self.push_history(loc); }
            self.save_last();
        }
    }
    fn go_text(&self, text: &str) {
        let t = text.trim().to_string();
        if t.is_empty() { return; }
        let cur_arch = self.archive.borrow().clone();
        if let Some(a) = cur_arch {
            let an = a.trim_end_matches('/');
            if t == an || t.starts_with(&format!("{}/", an)) {
                let mut pref = t[an.len()..].trim_start_matches('/').to_string();
                if !pref.is_empty() && !pref.ends_with('/') { pref.push('/'); }
                self.go_loc(Loc::arc(a, pref), true);
                return;
            }
        }
        let pb = PathBuf::from(&t);
        if pb.is_dir() {
            let abs = pb.canonicalize().unwrap_or(pb);
            self.go_loc(Loc::fs(abs.to_string_lossy().to_string()), true);
        } else if pb.is_file() {
            let abs = pb.canonicalize().unwrap_or(pb).to_string_lossy().to_string();
            if is_archive(Path::new(&abs)) { self.go_loc(Loc::arc(abs, String::new()), true); }
            else { self.set_status("不是文件夹或受支持的压缩包"); }
        } else { self.set_status(&format!("路径不存在：{}", t)); }
    }
    fn open_row(self: &Rc<Self>, row: Row) {
        let cur_arch = self.archive.borrow().clone();
        if let Some(arch) = cur_arch {
            if row.folder {
                let pref = format!("{}/", row.path.trim_matches('/'));
                self.go_loc(Loc::arc(arch, pref), true);
            } else {
                let temp = self.config.borrow().temp_dir.clone();
                let outdir = PathBuf::from(temp.trim_end_matches('/')).join("sevenzip-native-preview");
                if let Err(e) = fs::create_dir_all(&outdir) { show_error(&self.win, "打开失败", &format!("无法创建临时文件夹：{}", e)); return; }
                let mut args = vec!["x".to_string(), "-y".into(), format!("-o{}", outdir.to_string_lossy())];
                if let Some(p) = self.archive_password.borrow().clone() { if !p.is_empty() { args.push(format!("-p{}", p)); } }
                args.push(arch); args.push("--".into()); args.push(row.path.clone());
                let outpath = outdir.join(&row.path);
                let temp2 = temp.clone();
                start_task(self, "打开压缩包内文件", false, Some(Box::new(move |_app, _out| {
                    let _ = Command::new("xdg-open").arg(&outpath).spawn();
                })), move || run_7zz_cmd(&temp2, &args, None).map(|s| tail(&s, 500)));
            }
        } else if row.folder {
            self.go_loc(Loc::fs(row.path), true);
        } else if row.archive_file {
            self.go_loc(Loc::arc(row.path, String::new()), true);
        } else {
            let _ = Command::new("xdg-open").arg(&row.path).spawn();
        }
    }
    fn up(&self) {
        let cur_arch = self.archive.borrow().clone();
        if let Some(arch) = cur_arch {
            let pref = self.prefix.borrow().clone();
            let trimmed = pref.trim_end_matches('/').to_string();
            if !trimmed.is_empty() {
                let parent = trimmed.rfind('/').map(|i| pref[..=i].to_string()).unwrap_or_default();
                self.go_loc(Loc::arc(arch, parent), true);
            } else {
                let parent = Path::new(&arch).parent().map(|p| p.to_path_buf()).unwrap_or_else(|| PathBuf::from("/"));
                self.go_loc(Loc::fs(parent.to_string_lossy().to_string()), true);
            }
        } else {
            let cwd = self.cwd.borrow().clone();
            if let Some(p) = cwd.parent() { self.go_loc(Loc::fs(p.to_string_lossy().to_string()), true); }
        }
    }
    fn back(&self) {
        let idx = self.hist_idx.get();
        if idx > 0 {
            let nidx = idx - 1;
            let loc = self.history.borrow()[nidx].clone();
            if self.navigate_loc(loc) { self.hist_idx.set(nidx); self.save_last(); }
        }
    }
    fn forward(&self) {
        let idx = self.hist_idx.get();
        let len = self.history.borrow().len();
        if idx + 1 < len {
            let nidx = idx + 1;
            let loc = self.history.borrow()[nidx].clone();
            if self.navigate_loc(loc) { self.hist_idx.set(nidx); self.save_last(); }
        }
    }
}

fn sort_rows(rows: &mut Vec<Row>, col: i32, asc: bool) {
    rows.sort_by(|a, b| {
        if a.folder != b.folder { return b.folder.cmp(&a.folder); }
        let ord = match col {
            1 => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
            2 => a.size.cmp(&b.size),
            3 => a.modified.cmp(&b.modified),
            4 => a.created.cmp(&b.created),
            5 => a.attributes.cmp(&b.attributes),
            6 => a.comment.cmp(&b.comment),
            _ => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
        };
        if asc { ord } else { ord.reverse() }
    });
}

fn parse_archive_listing(text: &str, prefix: &str) -> Vec<Row> {
    let prefix_norm = prefix.trim_matches('/');
    let mut rows: Vec<Row> = Vec::new();
    let mut in_items = false;
    let mut cur: Vec<(String, String)> = Vec::new();
    let flush = |cur: &mut Vec<(String, String)>, rows: &mut Vec<Row>| {
        let get = |k: &str| cur.iter().find(|(a, _)| a == k).map(|(_, b)| b.clone()).unwrap_or_default();
        let raw = get("Path").replace('\\', "/");
        let raw_trim = raw.trim_end_matches('/');
        let raw_norm = raw_trim.trim_start_matches('/').to_string();
        if !raw_norm.is_empty() {
            let is_dir = get("Folder").trim() == "+" || get("Attributes").trim_start().starts_with('D') || raw.ends_with('/');
            let rest = if prefix_norm.is_empty() { Some(raw_norm.as_str()) }
                else if raw_norm == prefix_norm { Some("") }
                else { raw_norm.strip_prefix(&format!("{}/", prefix_norm)) };
            if let Some(rest) = rest {
                let mut parts = rest.split('/');
                let first = parts.next().unwrap_or("");
                let deeper = parts.next().is_some();
                if !first.is_empty() {
                    let child_folder = is_dir || deeper;
                    let full = if prefix_norm.is_empty() { first.to_string() } else { format!("{}/{}", prefix_norm, first) };
                    if !rows.iter().any(|r| r.path == full) {
                        let size = if child_folder { 0 } else { get("Size").trim().parse::<u64>().unwrap_or(0) };
                        let name = first.to_string();
                        rows.push(Row {
                            archive_file: is_archive(Path::new(&name)),
                            name,
                            path: full,
                            size,
                            size_text: human(size),
                            modified: short_time(&get("Modified")),
                            created: short_time(&get("Created")),
                            attributes: get("Attributes").trim().to_string(),
                            comment: get("Comment").trim().to_string(),
                            folder: child_folder,
                        });
                    }
                }
            }
        }
        cur.clear();
    };
    for line in text.lines() {
        if line == "----------" { in_items = true; continue; }
        if !in_items { continue; }
        if line.trim().is_empty() { flush(&mut cur, &mut rows); continue; }
        if let Some((k, v)) = line.split_once(" = ") { cur.push((k.trim().to_string(), v.trim_end().to_string())); }
    }
    flush(&mut cur, &mut rows);
    rows
}

fn tail(s: &str, n: usize) -> String {
    let chars: Vec<char> = s.chars().collect();
    if chars.len() <= n { s.to_string() } else { chars[chars.len() - n..].iter().collect() }
}

fn run_7zz_cmd(temp_dir: &str, args: &[String], cwd: Option<PathBuf>) -> Result<String, String> {
    let mut c = Command::new(engine());
    c.env("LC_ALL", "C.utf8").env("LANG", "C.utf8");
    if !temp_dir.trim().is_empty() { c.env("TMPDIR", temp_dir).env("TMP", temp_dir).env("TEMP", temp_dir); }
    if let Some(d) = cwd { c.current_dir(d); }
    c.args(args).stdout(Stdio::piped()).stderr(Stdio::piped());
    let out = c.output().map_err(|e| format!("无法启动 7zz 引擎（{}）：{}", engine().display(), e))?;
    let mut text = String::from_utf8_lossy(&out.stdout).to_string();
    let err = String::from_utf8_lossy(&out.stderr).to_string();
    if !err.trim().is_empty() { if !text.is_empty() { text.push('\n'); } text.push_str(&err); }
    if out.status.success() { Ok(text) } else { Err(format!("7zz 退出码 {}：{}\n{}", out.status.code().unwrap_or(-1), args.join(" "), tail(&text, 2600))) }
}

fn start_task<F>(app: &Rc<App>, title: &str, refresh_after: bool, after: Option<Box<dyn Fn(&Rc<App>, String)>>, work: F)
where F: FnOnce() -> Result<String, String> + Send + 'static {
    if app.busy.get() { return; }
    app.busy.set(true);
    app.set_status(&format!("{}…", title));
    let (tx, rx) = mpsc::channel::<Result<String, String>>();
    thread::spawn(move || { let _ = tx.send(work()); });

    let dlg = Dialog::with_buttons(Some(title), Some(&app.win), DialogFlags::MODAL | DialogFlags::DESTROY_WITH_PARENT, &[]);
    dlg.set_default_size(480, -1);
    dlg.set_resizable(false);
    let vb = GBox::new(Orientation::Vertical, 10);
    vb.set_margin_top(14); vb.set_margin_bottom(14); vb.set_margin_start(14); vb.set_margin_end(14);
    let lbl = Label::new(Some(&format!("{}…", title)));
    lbl.set_xalign(0.0);
    let pbar = ProgressBar::new();
    pbar.set_pulse_step(0.08);
    pbar.set_show_text(false);
    vb.pack_start(&lbl, false, false, 0);
    vb.pack_start(&pbar, false, false, 0);
    dlg.content_area().pack_start(&vb, true, true, 0);
    dlg.show_all();

    let a = app.clone();
    let title_owned = title.to_string();
    gtk::glib::timeout_add_local(Duration::from_millis(90), move || {
        pbar.pulse();
        match rx.try_recv() {
            Ok(res) => {
                unsafe { dlg.destroy(); };
                a.busy.set(false);
                match res {
                    Ok(out) => {
                        a.set_status("完成");
                        if let Some(f) = &after { f(&a, out); }
                        else if refresh_after { a.refresh(); }
                    }
                    Err(msg) => {
                        a.set_status("失败");
                        show_error(&a.win, &format!("{}失败", title_owned), &msg);
                    }
                }
                gtk::glib::ControlFlow::Break
            }
            Err(mpsc::TryRecvError::Empty) => gtk::glib::ControlFlow::Continue,
            Err(mpsc::TryRecvError::Disconnected) => {
                unsafe { dlg.destroy(); }; a.busy.set(false); a.set_status("失败");
                show_error(&a.win, &format!("{}失败", title_owned), "后台任务意外结束");
                gtk::glib::ControlFlow::Break
            }
        }
    });
}

fn run_7zz_task(app: &Rc<App>, title: &str, args: Vec<String>, cwd: Option<PathBuf>, refresh_after: bool, after: Option<Box<dyn Fn(&Rc<App>, String)>>) {
    let temp = app.config.borrow().temp_dir.clone();
    start_task(app, title, refresh_after, after, move || run_7zz_cmd(&temp, &args, cwd));
}

fn show_error(parent: &Window, title: &str, msg: &str) {
    let d = MessageDialog::new(Some(parent), DialogFlags::MODAL | DialogFlags::DESTROY_WITH_PARENT, MessageType::Error, gtk::ButtonsType::Ok, msg);
    d.set_title(title);
    d.run();
    unsafe { d.destroy(); };
}

fn confirm(parent: &Window, title: &str, msg: &str) -> bool {
    let d = MessageDialog::new(Some(parent), DialogFlags::MODAL | DialogFlags::DESTROY_WITH_PARENT, MessageType::Question, gtk::ButtonsType::YesNo, msg);
    d.set_title(title);
    let r = d.run();
    unsafe { d.destroy(); };
    r == ResponseType::Yes
}

fn show_info_text(parent: &Window, title: &str, text: &str) {
    let d = Dialog::with_buttons(Some(title), Some(parent), DialogFlags::MODAL | DialogFlags::DESTROY_WITH_PARENT, &[("关闭", ResponseType::Close)]);
    d.set_default_size(860, 540);
    let sw = ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>);
    sw.set_policy(PolicyType::Automatic, PolicyType::Automatic);
    let tv = TextView::new();
    tv.set_editable(false);
    tv.set_cursor_visible(false);
    tv.set_monospace(true);
    tv.set_wrap_mode(WrapMode::Char);
    if let Some(buf) = tv.buffer() { buf.set_text(text); }
    sw.add(&tv);
    d.content_area().pack_start(&sw, true, true, 0);
    d.show_all();
    d.run();
    unsafe { d.destroy(); };
}

fn form_dialog(parent: &Window, title: &str, width: i32) -> (Dialog, Grid) {
    let d = Dialog::with_buttons(Some(title), Some(parent), DialogFlags::MODAL | DialogFlags::DESTROY_WITH_PARENT, &[("取消", ResponseType::Cancel), ("确定", ResponseType::Ok)]);
    d.set_default_response(ResponseType::Ok);
    d.set_default_size(width, -1);
    let g = Grid::new();
    g.set_row_spacing(6); g.set_column_spacing(8);
    g.set_margin_top(12); g.set_margin_bottom(12); g.set_margin_start(12); g.set_margin_end(12);
    d.content_area().add(&g);
    (d, g)
}

fn add_label(grid: &Grid, row: i32, text: &str) {
    let l = Label::new(Some(text));
    l.set_halign(Align::Start);
    l.set_xalign(0.0);
    grid.attach(&l, 0, row, 1, 1);
}

fn attach_widget<W: IsA<gtk::Widget>>(grid: &Grid, row: i32, w: &W) {
    grid.attach(w, 1, row, 1, 1);
}

fn prompt_password(parent: &Window, title: &str, prompt: &str) -> Option<String> {
    let (d, g) = form_dialog(parent, title, 380);
    let l = Label::new(Some(prompt)); l.set_halign(Align::Start); l.set_xalign(0.0);
    g.attach(&l, 0, 0, 2, 1);
    let e = Entry::new(); e.set_visibility(false); e.set_activates_default(true);
    g.attach(&e, 0, 1, 2, 1);
    let show = CheckButton::with_label("显示密码");
    let e2 = e.clone(); show.connect_toggled(move |c| e2.set_visibility(c.is_active()));
    g.attach(&show, 0, 2, 2, 1);
    d.show_all();
    let r = d.run();
    let out = if r == ResponseType::Ok { Some(e.text().to_string()) } else { None };
    unsafe { d.destroy(); };
    out
}

fn text_input_dialog(parent: &Window, title: &str, prompt: &str, initial: &str) -> Option<String> {
    let (d, g) = form_dialog(parent, title, 420);
    let l = Label::new(Some(prompt)); l.set_halign(Align::Start); l.set_xalign(0.0);
    g.attach(&l, 0, 0, 2, 1);
    let e = Entry::new(); e.set_text(initial); e.set_activates_default(true);
    g.attach(&e, 0, 1, 2, 1);
    d.show_all();
    let r = d.run();
    let out = if r == ResponseType::Ok { let t = e.text().to_string(); if t.trim().is_empty() { None } else { Some(t) } } else { None };
    unsafe { d.destroy(); };
    out
}

fn show_about(app: &Rc<App>) {
    let d = Dialog::with_buttons(Some("关于 7-Zip"), Some(&app.win), DialogFlags::MODAL | DialogFlags::DESTROY_WITH_PARENT, &[("确定", ResponseType::Ok)]);
    d.set_default_size(420, -1);
    let v = GBox::new(Orientation::Vertical, 8);
    v.set_margin_top(18); v.set_margin_bottom(14); v.set_margin_start(18); v.set_margin_end(18);
    if let Some(p) = load_icon("logo.png") {
        let scaled = p.scale_simple(220, 126, InterpType::Bilinear).unwrap_or(p);
        let img = Image::from_pixbuf(Some(&scaled));
        v.pack_start(&img, false, false, 0);
    }
    let t1 = Label::new(None);
    t1.set_markup(&format!("<span size='x-large' weight='bold'>7-Zip {} (x64)</span>", app.engine_ver.borrow()));
    let t2 = Label::new(Some("Copyright (c) 1999-2026 Igor Pavlov"));
    let t3 = Label::new(Some(&format!("Linux 原生文件管理器 · 纯 Rust + GTK3 v{}", VERSION)));
    let t4 = Label::new(Some("压缩/解压引擎：随包官方 7zz 26.06，不含 Electron / WebView"));
    t4.set_line_wrap(true); t4.set_justify(gtk::Justification::Center);
    v.pack_start(&t1, false, false, 0);
    v.pack_start(&t2, false, false, 0);
    v.pack_start(&t3, false, false, 0);
    v.pack_start(&t4, false, false, 0);
    d.content_area().pack_start(&v, true, true, 0);
    d.show_all();
    d.run();
    unsafe { d.destroy(); };
}

fn show_open_dialog(app: &Rc<App>) {
    let d = FileChooserDialog::new(Some("打开压缩包"), Some(&app.win), FileChooserAction::Open);
    d.add_buttons(&[("取消", ResponseType::Cancel), ("打开", ResponseType::Accept)]);
    let f = gtk::FileFilter::new(); f.set_name(Some("压缩包 / 镜像"));
    for e in ARCHIVE_EXT { f.add_pattern(&format!("*.{}", e)); f.add_pattern(&format!("*.{}", e.to_ascii_uppercase())); }
    d.add_filter(f);
    let fa = gtk::FileFilter::new(); fa.set_name(Some("所有文件")); fa.add_pattern("*"); d.add_filter(fa);
    let start = if let Some(a) = app.archive.borrow().clone() { Path::new(&a).parent().map(|p| p.to_path_buf()).unwrap_or_else(|| app.cwd.borrow().clone()) } else { app.cwd.borrow().clone() };
    d.set_current_folder(&start);
    let resp = d.run();
    let chosen = if resp == ResponseType::Accept || resp == ResponseType::Accept { d.filename() } else { None };
    unsafe { d.destroy(); };
    if let Some(p) = chosen {
        if p.is_dir() { app.go_loc(Loc::fs(p.to_string_lossy().to_string()), true); }
        else if is_archive(&p) { app.go_loc(Loc::arc(p.to_string_lossy().to_string(), String::new()), true); }
        else { show_error(&app.win, "打开失败", "所选文件不是受支持的压缩包"); }
    }
}

fn fill_methods(fmt: &str, combo: &ComboBoxText) {
    let old = combo.active_id().map(|s| s.to_string());
    combo.remove_all();
    let methods: &[(&str, &str)] = match fmt {
        "7z" => &[("auto","自动"),("LZMA2","LZMA2"),("LZMA","LZMA"),("PPMd","PPMd"),("BZip2","BZip2"),("Deflate","Deflate"),("Copy","Copy")],
        "zip" => &[("auto","自动"),("Deflate","Deflate"),("Deflate64","Deflate64"),("BZip2","BZip2"),("LZMA","LZMA"),("PPMd","PPMd"),("Copy","Copy")],
        _ => &[("auto","自动"),("Copy","Copy")],
    };
    let mut found = false;
    for (id, text) in methods {
        combo.append(Some(id), text);
        if old.as_deref() == Some(*id) { found = true; }
    }
    if found { combo.set_active_id(old.as_deref()); } else { combo.set_active(Some(0)); }
}

fn show_add_dialog(app: &Rc<App>) {
    if app.archive.borrow().is_some() { show_error(&app.win, "添加到压缩包", "当前正在浏览压缩包，请先返回文件系统再添加文件。"); return; }
    let cwd = app.cwd.borrow().clone();
    let selected = app.selected_rows();
    let default_archive = if selected.len() == 1 {
        cwd.join(&selected[0].name).with_extension("7z")
    } else {
        let base = cwd.file_name().and_then(|x| x.to_str()).unwrap_or("archive").to_string();
        cwd.join(format!("{}.7z", base))
    };

    let (d, g) = form_dialog(&app.win, "添加到压缩包", 640);
    add_label(&g, 0, "压缩包(_A):");
    let archive_entry = Entry::new();
    archive_entry.set_text(&default_archive.to_string_lossy());
    archive_entry.set_hexpand(true);
    let browse = Button::with_label("...");
    let hb = GBox::new(Orientation::Horizontal, 4);
    hb.pack_start(&archive_entry, true, true, 0);
    hb.pack_start(&browse, false, false, 0);
    attach_widget(&g, 0, &hb);

    add_label(&g, 1, "压缩格式(_F):");
    let fmt_combo = ComboBoxText::new();
    for (id, text) in [("7z","7z"),("zip","zip"),("tar","tar"),("gz","gzip"),("bz2","bzip2"),("xz","xz"),("wim","wim")] { fmt_combo.append(Some(id), text); }
    fmt_combo.set_active(Some(0));
    attach_widget(&g, 1, &fmt_combo);

    add_label(&g, 2, "压缩等级(_L):");
    let level_combo = ComboBoxText::new();
    for (id, text) in [("0","存储"),("1","最快"),("3","快"),("5","普通"),("7","最大"),("9","极限")] { level_combo.append(Some(id), text); }
    level_combo.set_active_id(Some("5"));
    attach_widget(&g, 2, &level_combo);

    add_label(&g, 3, "压缩方法(_M):");
    let method_combo = ComboBoxText::new();
    fill_methods("7z", &method_combo);
    attach_widget(&g, 3, &method_combo);

    add_label(&g, 4, "字典大小(_D):");
    let dict_combo = ComboBoxText::new();
    for (id, text) in [("auto","自动"),("64k","64 KB"),("256k","256 KB"),("1m","1 MB"),("4m","4 MB"),("16m","16 MB"),("32m","32 MB"),("64m","64 MB"),("128m","128 MB"),("256m","256 MB"),("512m","512 MB"),("1024m","1024 MB"),("1536m","1536 MB")] {
        dict_combo.append(Some(id), text);
    }
    dict_combo.set_active_id(Some("auto"));
    attach_widget(&g, 4, &dict_combo);

    add_label(&g, 5, "单词大小(_W):");
    let word_combo = ComboBoxText::new();
    for (id, text) in [("auto","自动"),("32","32"),("64","64"),("96","96"),("128","128"),("192","192"),("273","273")] { word_combo.append(Some(id), text); }
    word_combo.set_active_id(Some("auto"));
    attach_widget(&g, 5, &word_combo);

    add_label(&g, 6, "固实压缩块大小:");
    let solid_combo = ComboBoxText::new();
    for (id, text) in [("auto","自动"),("64m","64 MB"),("256m","256 MB"),("1g","1 GB"),("2g","2 GB"),("4g","4 GB"),("8g","8 GB"),("16g","16 GB"),("32g","32 GB"),("off","无固实")] { solid_combo.append(Some(id), text); }
    solid_combo.set_active_id(Some("auto"));
    attach_widget(&g, 6, &solid_combo);

    add_label(&g, 7, "CPU 线程数(_T):");
    let threads_combo = ComboBoxText::new();
    for (id, text) in [("auto","自动"),("1","1"),("2","2"),("4","4"),("8","8"),("16","16"),("32","32")] { threads_combo.append(Some(id), text); }
    threads_combo.set_active_id(Some("auto"));
    attach_widget(&g, 7, &threads_combo);

    add_label(&g, 8, "分卷大小(字节):");
    let split_entry = Entry::new();
    split_entry.set_placeholder_text(Some("例如 10M（留空表示不分卷）"));
    attach_widget(&g, 8, &split_entry);

    add_label(&g, 9, "参数:");
    let params_entry = Entry::new();
    params_entry.set_placeholder_text(Some("额外 7zz 参数，例如 -mtc=on"));
    attach_widget(&g, 9, &params_entry);

    add_label(&g, 10, "输入密码:");
    let pwd1 = Entry::new(); pwd1.set_visibility(false);
    attach_widget(&g, 10, &pwd1);
    add_label(&g, 11, "重新输入密码:");
    let pwd2 = Entry::new(); pwd2.set_visibility(false);
    attach_widget(&g, 11, &pwd2);
    let show_pwd = CheckButton::with_label("显示密码");
    let p1 = pwd1.clone(); let p2 = pwd2.clone();
    show_pwd.connect_toggled(move |c| { p1.set_visibility(c.is_active()); p2.set_visibility(c.is_active()); });
    attach_widget(&g, 12, &show_pwd);

    add_label(&g, 13, "加密方法:");
    let enc_combo = ComboBoxText::new();
    for (id, text) in [("AES-256","AES-256"),("AES-192","AES-192"),("AES-128","AES-128"),("ZipCrypto","ZipCrypto")] { enc_combo.append(Some(id), text); }
    enc_combo.set_active_id(Some("AES-256"));
    attach_widget(&g, 13, &enc_combo);

    let enc_names = CheckButton::with_label("加密文件名");
    attach_widget(&g, 14, &enc_names);

    let hint = Label::new(Some("压缩/解压由随包官方 7zz 26.06 执行；格式与压缩选项对应 7-Zip 官方对话框。"));
    hint.style_context().add_class("dlg-hint");
    hint.set_xalign(0.0);
    g.attach(&hint, 0, 15, 2, 1);

    {
        let mc = method_combo.clone(); let sc = solid_combo.clone(); let dc = dict_combo.clone(); let wc = word_combo.clone();
        let ae = archive_entry.clone();
        fmt_combo.connect_changed(move |c| {
            let fmt = c.active_id().map(|s| s.to_string()).unwrap_or_else(|| "7z".into());
            fill_methods(&fmt, &mc);
            let is7z = fmt == "7z";
            let is_zip = fmt == "zip";
            sc.set_sensitive(is7z);
            dc.set_sensitive(is7z || is_zip);
            wc.set_sensitive(is7z || is_zip);
            let ext = match fmt.as_str() { "7z" => ".7z", "zip" => ".zip", "tar" => ".tar", "gz" => ".gz", "bz2" => ".bz2", "xz" => ".xz", "wim" => ".wim", _ => ".7z" };
            let cur = ae.text().to_string();
            if let Some(old) = KNOWN_EXT.iter().find(|e| cur.to_ascii_lowercase().ends_with(**e)) {
                let stem = &cur[..cur.len() - old.len()];
                ae.set_text(&format!("{}{}", stem, ext));
            }
        });
    }

    {
        let ae = archive_entry.clone();
        let parent_win = app.win.clone();
        browse.connect_clicked(move |_| {
            let dlg = FileChooserDialog::new(Some("另存压缩包"), Some(&parent_win), FileChooserAction::Save);
            dlg.add_buttons(&[("取消", ResponseType::Cancel), ("保存", ResponseType::Accept)]);
            dlg.set_do_overwrite_confirmation(true);
            let cur = ae.text().to_string();
            let p = PathBuf::from(&cur);
            if let Some(parent) = p.parent() { if parent.is_dir() { dlg.set_current_folder(parent); } }
            if let Some(name) = p.file_name().and_then(|x| x.to_str()) { dlg.set_current_name(name); }
            if dlg.run() == ResponseType::Accept { if let Some(f) = dlg.filename() { ae.set_text(&f.to_string_lossy()); } }
            unsafe { dlg.destroy(); };
        });
    }

    d.show_all();
    if d.run() != ResponseType::Ok { unsafe { d.destroy(); }; return; }
    let archive_path = archive_entry.text().trim().to_string();
    let fmt = fmt_combo.active_id().map(|s| s.to_string()).unwrap_or_else(|| "7z".into());
    let level = level_combo.active_id().map(|s| s.to_string()).unwrap_or_else(|| "5".into());
    let method = method_combo.active_id().map(|s| s.to_string()).unwrap_or_else(|| "auto".into());
    let dict = dict_combo.active_id().map(|s| s.to_string()).unwrap_or_else(|| "auto".into());
    let word = word_combo.active_id().map(|s| s.to_string()).unwrap_or_else(|| "auto".into());
    let solid = solid_combo.active_id().map(|s| s.to_string()).unwrap_or_else(|| "auto".into());
    let threads = threads_combo.active_id().map(|s| s.to_string()).unwrap_or_else(|| "auto".into());
    let split = split_entry.text().trim().to_string();
    let params = params_entry.text().trim().to_string();
    let p1 = pwd1.text().to_string();
    let p2 = pwd2.text().to_string();
    let enc = enc_combo.active_id().map(|s| s.to_string()).unwrap_or_else(|| "AES-256".into());
    let enc_names_on = enc_names.is_active();
    unsafe { d.destroy(); };

    if archive_path.is_empty() { show_error(&app.win, "添加到压缩包", "请输入压缩包路径。"); return; }
    if p1 != p2 { show_error(&app.win, "添加到压缩包", "两次输入的密码不一致。"); return; }
    let out_path = { let p = PathBuf::from(&archive_path); if p.is_absolute() { p } else { cwd.join(p) } };
    if let Some(parent) = out_path.parent() { if !parent.is_dir() { show_error(&app.win, "添加到压缩包", &format!("目标文件夹不存在：{}", parent.display())); return; } }
    let out_str = out_path.to_string_lossy().to_string();

    let sources: Vec<String> = if selected.is_empty() { vec![".".to_string()] } else { selected.iter().map(|r| r.name.clone()).collect() };
    let mut args: Vec<String> = vec!["a".into(), "-y".into(), format!("-t{}", fmt), format!("-mx={}", level)];
    if method != "auto" && (fmt == "7z" || fmt == "zip") { args.push(format!("-m0={}", method)); }
    if dict != "auto" && (fmt == "7z" || fmt == "zip") { args.push(format!("-md={}", dict)); }
    if word != "auto" && (fmt == "7z" || fmt == "zip") { args.push(format!("-mfb={}", word)); }
    if fmt == "7z" && solid != "auto" { args.push(format!("-ms={}", solid)); }
    if threads != "auto" { args.push(format!("-mmt={}", threads)); }
    if !split.is_empty() { args.push(format!("-v{}", split)); }
    if !p1.is_empty() {
        args.push(format!("-p{}", p1));
        if fmt == "7z" { args.push(format!("-mhe={}", if enc_names_on { "on" } else { "off" })); }
        if fmt == "7z" && enc != "AES-256" { args.push(format!("-m0=7zAES:{}", enc.replace("AES-", ""))); }
    }
    for p in split_ws(&params) { args.push(p); }
    args.push(out_str);
    args.push("--".into());
    args.extend(sources);
    run_7zz_task(app, "添加到压缩包", args, Some(cwd), true, None);
}

fn split_ws(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quote = '\0';
    for ch in s.chars() {
        if quote != '\0' {
            if ch == quote { quote = '\0'; } else { cur.push(ch); }
        } else if ch == '"' || ch == '\'' { quote = ch; }
        else if ch.is_whitespace() { if !cur.is_empty() { out.push(std::mem::take(&mut cur)); } }
        else { cur.push(ch); }
    }
    if !cur.is_empty() { out.push(cur); }
    out
}

fn show_extract_dialog(app: &Rc<App>) {
    let cur_archive = app.archive.borrow().clone();
    let selected = app.selected_rows();
    let arch = if let Some(a) = cur_archive.clone() { a }
        else if selected.len() == 1 && selected[0].archive_file { selected[0].path.clone() }
        else { show_error(&app.win, "提取", "请先打开一个压缩包，或选择一个压缩包。"); return; };
    let archive_path = PathBuf::from(&arch);
    let default_dest = {
        let parent = archive_path.parent().map(|p| p.to_path_buf()).unwrap_or_else(|| app.cwd.borrow().clone());
        let stem = archive_path.file_stem().and_then(|x| x.to_str()).unwrap_or("extracted");
        parent.join(stem)
    };

    let (d, g) = form_dialog(&app.win, "提取", 560);
    add_label(&g, 0, "解压到(_E):");
    let dest_entry = Entry::new();
    dest_entry.set_text(&default_dest.to_string_lossy());
    dest_entry.set_hexpand(true);
    let browse = Button::with_label("...");
    let hb = GBox::new(Orientation::Horizontal, 4);
    hb.pack_start(&dest_entry, true, true, 0);
    hb.pack_start(&browse, false, false, 0);
    attach_widget(&g, 0, &hb);

    add_label(&g, 1, "路径模式:");
    let mode_combo = ComboBoxText::new();
    mode_combo.append(Some("full"), "完整路径");
    mode_combo.append(Some("flat"), "无路径");
    mode_combo.set_active(Some(0));
    attach_widget(&g, 1, &mode_combo);

    add_label(&g, 2, "覆盖模式:");
    let over_combo = ComboBoxText::new();
    over_combo.append(Some("-aoa"), "覆盖所有文件");
    over_combo.append(Some("-aos"), "跳过已存在的文件");
    over_combo.append(Some("-aou"), "自动重命名解压的文件");
    over_combo.append(Some("-aot"), "自动重命名现有文件");
    over_combo.set_active(Some(0));
    attach_widget(&g, 2, &over_combo);

    let elim = CheckButton::with_label("消除重复的根文件夹");
    attach_widget(&g, 3, &elim);

    add_label(&g, 4, "密码:");
    let pwd_entry = Entry::new(); pwd_entry.set_visibility(false);
    if let Some(p) = app.archive_password.borrow().clone() { pwd_entry.set_text(&p); }
    attach_widget(&g, 4, &pwd_entry);

    let show_pwd = CheckButton::with_label("显示密码");
    let pe = pwd_entry.clone();
    show_pwd.connect_toggled(move |c| pe.set_visibility(c.is_active()));
    attach_widget(&g, 5, &show_pwd);

    let hint_text = if selected.is_empty() { "未选中条目：将解压压缩包全部内容。" } else { "已选中条目：将只解压选中的条目。" };
    let hint = Label::new(Some(hint_text));
    hint.style_context().add_class("dlg-hint");
    hint.set_halign(Align::Start);
    g.attach(&hint, 0, 6, 2, 1);

    {
        let de = dest_entry.clone();
        let parent_win = app.win.clone();
        browse.connect_clicked(move |_| {
            let dlg = FileChooserDialog::new(Some("选择解压目标文件夹"), Some(&parent_win), FileChooserAction::SelectFolder);
            dlg.add_buttons(&[("取消", ResponseType::Cancel), ("选择", ResponseType::Accept)]);
            let cur = de.text().to_string();
            if Path::new(&cur).is_dir() { dlg.set_current_folder(&cur); }
            if dlg.run() == ResponseType::Accept { if let Some(f) = dlg.filename() { de.set_text(&f.to_string_lossy()); } }
            unsafe { dlg.destroy(); };
        });
    }

    d.show_all();
    let resp = d.run();
    eprintln!("[dbg] extract dialog response={:?}", resp);
    if resp != ResponseType::Ok { unsafe { d.destroy(); }; return; }
    let dest = dest_entry.text().trim().to_string();
    let mode = mode_combo.active_id().map(|s| s.to_string()).unwrap_or_else(|| "full".into());
    let over = over_combo.active_id().map(|s| s.to_string()).unwrap_or_else(|| "-aoa".into());
    let elim_on = elim.is_active();
    let pwd = pwd_entry.text().to_string();
    unsafe { d.destroy(); };
    eprintln!("[dbg] extract dialog closed, dest={}", dest);
    if dest.is_empty() { show_error(&app.win, "提取", "请输入解压目标文件夹。"); return; }
    if let Err(e) = fs::create_dir_all(&dest) { show_error(&app.win, "提取", &format!("无法创建目标文件夹：{}", e)); return; }
    if !pwd.is_empty() { *app.archive_password.borrow_mut() = Some(pwd.clone()); }

    let mut args: Vec<String> = vec![if mode == "flat" { "e".into() } else { "x".into() }, "-y".into(), format!("-o{}", dest), over];
    if elim_on { args.push("-spe".into()); }
    if !pwd.is_empty() { args.push(format!("-p{}", pwd)); }
    args.push(arch.clone());
    if cur_archive.is_some() && !selected.is_empty() {
        args.push("--".into());
        for r in &selected { args.push(r.path.clone()); }
    }
    run_7zz_task(app, "提取", args, None, true, None);
}

fn show_copy_dialog(app: &Rc<App>, is_move: bool) {
    let selected = app.selected_rows();
    if selected.is_empty() { show_error(&app.win, if is_move { "移动到" } else { "复制到" }, "请选择要操作的项目。"); return; }
    let title = if is_move { "移动到" } else { "复制到" };
    let d = FileChooserDialog::new(Some(&format!("{} — 选择目标文件夹", title)), Some(&app.win), FileChooserAction::SelectFolder);
    d.add_buttons(&[("取消", ResponseType::Cancel), ("确定", ResponseType::Accept)]);
    let start = if let Some(a) = app.archive.borrow().clone() { Path::new(&a).parent().map(|p| p.to_path_buf()).unwrap_or_else(|| app.cwd.borrow().clone()) } else { app.cwd.borrow().clone() };
    d.set_current_folder(&start);
    let resp = d.run();
    let dest = if resp == ResponseType::Accept { d.filename() } else { None };
    unsafe { d.destroy(); };
    let Some(dest) = dest else { return; };
    let dest_str = dest.to_string_lossy().to_string();

    if let Some(arch) = app.archive.borrow().clone() {
        let mut xargs: Vec<String> = vec!["x".into(), "-y".into(), format!("-o{}", dest_str)];
        if let Some(p) = app.archive_password.borrow().clone() { if !p.is_empty() { xargs.push(format!("-p{}", p)); } }
        xargs.push(arch.clone());
        if !selected.is_empty() { xargs.push("--".into()); for r in &selected { xargs.push(r.path.clone()); } }
        let mut dargs: Vec<String> = vec!["d".into(), "-y".into()];
        if let Some(p) = app.archive_password.borrow().clone() { if !p.is_empty() { dargs.push(format!("-p{}", p)); } }
        dargs.push(arch.clone());
        dargs.push("--".into());
        for r in &selected { dargs.push(r.path.clone()); }
        let temp = app.config.borrow().temp_dir.clone();
        start_task(app, title, true, None, move || {
            let out = run_7zz_cmd(&temp, &xargs, None)?;
            if is_move { run_7zz_cmd(&temp, &dargs, None)?; }
            Ok(out)
        });
        return;
    }

    let paths: Vec<String> = selected.iter().map(|r| r.path.clone()).collect();
    let names: Vec<String> = selected.iter().map(|r| r.name.clone()).collect();
    start_task(app, title, true, None, move || {
        for (src, name) in paths.iter().zip(names.iter()) {
            let dst = Path::new(&dest_str).join(name);
            if dst.exists() { return Err(format!("目标已存在：{}", dst.display())); }
            if is_move { move_path(Path::new(src), &dst)?; } else { copy_path(Path::new(src), &dst)?; }
        }
        Ok(format!("已{} {} 个项目到 {}", if is_move { "移动" } else { "复制" }, paths.len(), dest_str))
    });
}

fn copy_path(src: &Path, dst: &Path) -> Result<(), String> {
    let md = fs::symlink_metadata(src).map_err(|e| format!("读取 {} 失败：{}", src.display(), e))?;
    if md.file_type().is_symlink() {
        let target = fs::read_link(src).map_err(|e| e.to_string())?;
        symlink(target, dst).map_err(|e| format!("创建符号链接 {} 失败：{}", dst.display(), e))?;
        return Ok(());
    }
    if md.is_dir() {
        fs::create_dir_all(dst).map_err(|e| format!("创建文件夹 {} 失败：{}", dst.display(), e))?;
        for e in fs::read_dir(src).map_err(|e| e.to_string())?.flatten() {
            copy_path(&e.path(), &dst.join(e.file_name()))?;
        }
        let _ = fs::set_permissions(dst, md.permissions());
    } else {
        if let Some(p) = dst.parent() { fs::create_dir_all(p).map_err(|e| e.to_string())?; }
        fs::copy(src, dst).map_err(|e| format!("复制 {} 失败：{}", src.display(), e))?;
    }
    Ok(())
}

fn remove_path(src: &Path) -> Result<(), String> {
    let md = fs::symlink_metadata(src).map_err(|e| format!("读取 {} 失败：{}", src.display(), e))?;
    if md.is_dir() && !md.file_type().is_symlink() { fs::remove_dir_all(src).map_err(|e| e.to_string()) }
    else { fs::remove_file(src).map_err(|e| e.to_string()) }
}

fn move_path(src: &Path, dst: &Path) -> Result<(), String> {
    if let Some(p) = dst.parent() { fs::create_dir_all(p).map_err(|e| e.to_string())?; }
    match fs::rename(src, dst) {
        Ok(_) => Ok(()),
        Err(_) => { copy_path(src, dst)?; remove_path(src) }
    }
}

fn do_delete(app: &Rc<App>) {
    let selected = app.selected_rows();
    if selected.is_empty() { app.set_status("请选择要删除的项目"); return; }
    let names: Vec<String> = selected.iter().take(8).map(|r| r.name.clone()).collect();
    let more = if selected.len() > 8 { format!("\n…以及另外 {} 个项目", selected.len() - 8) } else { String::new() };
    let msg = format!("确定要删除选中的 {} 个项目吗？\n\n{}{}", selected.len(), names.join("\n"), more);
    if !confirm(&app.win, "删除", &msg) { return; }
    if let Some(arch) = app.archive.borrow().clone() {
        let mut args: Vec<String> = vec!["d".into(), "-y".into()];
        if let Some(p) = app.archive_password.borrow().clone() { if !p.is_empty() { args.push(format!("-p{}", p)); } }
        args.push(arch);
        args.push("--".into());
        for r in &selected { args.push(r.path.clone()); }
        run_7zz_task(app, "删除", args, None, true, None);
    } else {
        let paths: Vec<String> = selected.iter().map(|r| r.path.clone()).collect();
        start_task(app, "删除", true, None, move || {
            for p in &paths { remove_path(Path::new(p))?; }
            Ok(String::new())
        });
    }
}

fn do_test(app: &Rc<App>) {
    let selected = app.selected_rows();
    let target = if let Some(a) = app.archive.borrow().clone() { a }
        else if selected.len() == 1 { selected[0].path.clone() }
        else { show_error(&app.win, "测试", "请先打开或选择一个压缩包。"); return; };
    let mut args: Vec<String> = vec!["t".into(), "-y".into()];
    if let Some(p) = app.archive_password.borrow().clone() { if !p.is_empty() { args.push(format!("-p{}", p)); } }
    args.push(target);
    run_7zz_task(app, "测试", args, None, false, Some(Box::new(move |a, out| {
        show_info_text(&a.win, "测试结果", &tail(&out, 5000));
    })));
}

fn do_info(app: &Rc<App>) {
    if let Some(arch) = app.archive.borrow().clone() {
        let mut args: Vec<String> = vec!["l".into(), "-slt".into()];
        if let Some(p) = app.archive_password.borrow().clone() { if !p.is_empty() { args.push(format!("-p{}", p)); } }
        args.push("--".into()); args.push(arch);
        run_7zz_task(app, "信息", args, None, false, Some(Box::new(move |a, out| {
            show_info_text(&a.win, "压缩包技术信息", &tail(&out, 30000));
        })));
    } else {
        show_properties(app);
    }
}

fn show_properties(app: &Rc<App>) {
    let selected = app.selected_rows();
    if let Some(r) = selected.first() {
        let kind = if r.folder { "文件夹" } else if r.archive_file { "压缩包" } else { "文件" };
        let path_disp = if let Some(a) = app.archive.borrow().clone() { format!("{} / {}", a, r.path) } else { r.path.clone() };
        let comment = if r.comment.is_empty() { "无".to_string() } else { r.comment.clone() };
        let text = format!("名称：{}\n类型：{}\n位置：{}\n大小：{} 字节（{}）\n修改时间：{}\n创建时间：{}\n属性：{}\n注释：{}",
            r.name, kind, path_disp, r.size, human(r.size), r.modified, r.created, r.attributes, comment);
        show_info_text(&app.win, "属性", &text);
    } else {
        let cur_arch = app.archive.borrow().clone();
        if let Some(a) = cur_arch {
        let md = fs::metadata(&a).ok();
        let size = md.as_ref().map(|m| m.len()).unwrap_or(0);
        let name = Path::new(&a).file_name().and_then(|x| x.to_str()).unwrap_or(&a).to_string();
        let modified = md.and_then(|m| m.modified().ok()).map(|t| fmt_time(Some(t))).unwrap_or_default();
        let text = format!("名称：{}\n类型：压缩包\n位置：{}\n大小：{} 字节（{}）\n修改时间：{}\n", name, a, size, human(size), modified);
        show_info_text(&app.win, "属性", &text);
        } else { app.set_status("请选择要查看属性的对象"); }
    }
}

fn show_hash_dialog(app: &Rc<App>) {
    let selected = app.selected_rows();
    let targets: Vec<String> = if let Some(a) = app.archive.borrow().clone() {
        if selected.is_empty() { vec![a] } else { show_error(&app.win, "计算校验值", "请先把压缩包内文件解压到文件系统，再计算校验值。"); return; }
    } else if selected.is_empty() {
        show_error(&app.win, "计算校验值", "请选择要计算校验值的文件。"); return;
    } else { selected.iter().map(|r| r.path.clone()).collect() };
    let (d, g) = form_dialog(&app.win, "计算校验值", 440);
    add_label(&g, 0, "校验算法:");
    let combo = ComboBoxText::new();
    for (id, text) in [("CRC32","CRC32"),("CRC64","CRC64"),("SHA1","SHA-1"),("SHA256","SHA-256"),("SHA384","SHA-384"),("SHA512","SHA-512"),("MD5","MD5"),("SHA3-256","SHA3-256"),("BLAKE2sp","BLAKE2sp"),("XXH64","XXH64")] { combo.append(Some(id), text); }
    combo.set_active_id(Some("SHA256"));
    attach_widget(&g, 0, &combo);
    let info = Label::new(Some(&format!("将计算 {} 个对象的校验值。", targets.len())));
    info.set_halign(Align::Start); info.style_context().add_class("dlg-hint");
    g.attach(&info, 0, 1, 2, 1);
    d.show_all();
    if d.run() != ResponseType::Ok { unsafe { d.destroy(); }; return; }
    let alg = combo.active_id().map(|s| s.to_string()).unwrap_or_else(|| "SHA256".into());
    unsafe { d.destroy(); };
    let mut args: Vec<String> = vec!["h".into(), format!("-scrc{}", alg), "--".into()];
    args.extend(targets);
    run_7zz_task(app, "计算校验值", args, None, false, Some(Box::new(move |a, out| {
        show_info_text(&a.win, "校验值结果", &tail(&out, 8000));
    })));
}

fn show_create_folder(app: &Rc<App>) {
    if app.archive.borrow().is_some() { show_error(&app.win, "创建文件夹", "压缩包内不能创建文件夹，请先返回文件系统。"); return; }
    let Some(name) = text_input_dialog(&app.win, "创建文件夹", "文件夹名称：", "新建文件夹") else { return; };
    let p = app.cwd.borrow().join(&name);
    match fs::create_dir(&p) {
        Ok(_) => { app.refresh(); app.set_status(&format!("已创建文件夹：{}", name)); }
        Err(e) => show_error(&app.win, "创建文件夹失败", &e.to_string()),
    }
}

fn show_create_file(app: &Rc<App>) {
    if app.archive.borrow().is_some() { show_error(&app.win, "创建文件", "压缩包内不能创建文件，请先返回文件系统。"); return; }
    let Some(name) = text_input_dialog(&app.win, "创建文件", "文件名称：", "新建文件.txt") else { return; };
    let p = app.cwd.borrow().join(&name);
    match fs::OpenOptions::new().write(true).create_new(true).open(&p) {
        Ok(_) => { app.refresh(); app.set_status(&format!("已创建文件：{}", name)); }
        Err(e) => show_error(&app.win, "创建文件失败", &e.to_string()),
    }
}

fn show_rename_dialog(app: &Rc<App>) {
    if app.archive.borrow().is_some() { show_error(&app.win, "重命名", "压缩包内暂不支持直接重命名，请先解压到文件系统。"); return; }
    let selected = app.selected_rows();
    if selected.len() != 1 { show_error(&app.win, "重命名", "请选择一个文件或文件夹。"); return; }
    let row = &selected[0];
    let Some(new_name) = text_input_dialog(&app.win, "重命名", "新名称：", &row.name) else { return; };
    if new_name.contains('/') { show_error(&app.win, "重命名", "名称不能包含 /。"); return; }
    let src = PathBuf::from(&row.path);
    let dst = src.parent().map(|p| p.join(&new_name)).unwrap_or_else(|| PathBuf::from(&new_name));
    if dst.exists() { show_error(&app.win, "重命名", "目标名称已存在。"); return; }
    match fs::rename(&src, &dst) {
        Ok(_) => { app.refresh(); app.set_status("重命名完成"); }
        Err(e) => show_error(&app.win, "重命名失败", &e.to_string()),
    }
}

fn show_options(app: &Rc<App>) {
    let (d, g) = form_dialog(&app.win, "选项", 520);
    let cfg = app.config.borrow().clone();
    let show_hidden = CheckButton::with_label("显示隐藏文件");
    show_hidden.set_active(cfg.show_hidden);
    g.attach(&show_hidden, 0, 0, 2, 1);
    add_label(&g, 1, "临时文件夹:");
    let tmp_entry = Entry::new();
    tmp_entry.set_text(&cfg.temp_dir);
    tmp_entry.set_hexpand(true);
    let browse = Button::with_label("...");
    let hb = GBox::new(Orientation::Horizontal, 4);
    hb.pack_start(&tmp_entry, true, true, 0);
    hb.pack_start(&browse, false, false, 0);
    attach_widget(&g, 1, &hb);
    let te = tmp_entry.clone();
    let parent_win = app.win.clone();
    browse.connect_clicked(move |_| {
        let dlg = FileChooserDialog::new(Some("选择临时文件夹"), Some(&parent_win), FileChooserAction::SelectFolder);
        dlg.add_buttons(&[("取消", ResponseType::Cancel), ("选择", ResponseType::Accept)]);
        let t = te.text().to_string();
        if Path::new(&t).is_dir() { dlg.set_current_folder(&t); }
        if dlg.run() == ResponseType::Accept { if let Some(f) = dlg.filename() { te.set_text(&f.to_string_lossy()); } }
        unsafe { dlg.destroy(); };
    });
    let note = Label::new(Some("选项会保存到 ~/.config/sevenzip-native/config.conf。"));
    note.set_halign(Align::Start); note.style_context().add_class("dlg-hint");
    g.attach(&note, 0, 2, 2, 1);
    d.show_all();
    if d.run() != ResponseType::Ok { unsafe { d.destroy(); }; return; }
    let old_hidden = cfg.show_hidden;
    let new_hidden = show_hidden.is_active();
    let tmp = tmp_entry.text().trim().to_string();
    unsafe { d.destroy(); };
    if !tmp.is_empty() {
        if let Err(e) = fs::create_dir_all(&tmp) { show_error(&app.win, "选项", &format!("无法创建临时文件夹：{}", e)); return; }
    }
    let mut cfg2 = app.config.borrow().clone();
    cfg2.show_hidden = new_hidden;
    if !tmp.is_empty() { cfg2.temp_dir = tmp; }
    if write_config(&cfg2).is_ok() { *app.config.borrow_mut() = cfg2; }
    if old_hidden != new_hidden { app.refresh(); }
    app.set_status("选项已保存");
}

fn show_temp_dialog(app: &Rc<App>) {
    let cur = app.config.borrow().temp_dir.clone();
    let Some(tmp) = text_input_dialog(&app.win, "临时文件夹", "临时文件夹路径：", &cur) else { return; };
    if let Err(e) = fs::create_dir_all(&tmp) { show_error(&app.win, "临时文件夹", &format!("无法创建文件夹：{}", e)); return; }
    let mut cfg = app.config.borrow().clone(); cfg.temp_dir = tmp;
    if write_config(&cfg).is_ok() { *app.config.borrow_mut() = cfg; app.set_status("临时文件夹已更新"); }
}

fn run_benchmark(app: &Rc<App>) {
    run_7zz_task(app, "基准测试", vec!["b".into()], None, false, Some(Box::new(move |a, out| {
        show_info_text(&a.win, "7-Zip 基准测试", &tail(&out, 12000));
    })));
}

fn show_help_topic(app: &Rc<App>) {
    run_7zz_task(app, "7-Zip 帮助", vec!["-h".into()], None, false, Some(Box::new(move |a, out| {
        show_info_text(&a.win, "7-Zip 26.06 命令行帮助", &tail(&out, 20000));
    })));
}

fn add_bookmark(app: &Rc<App>) {
    let cur = app.current_loc();
    let mut cfg = app.config.borrow().clone();
    if cfg.bookmarks.contains(&cur) { app.set_status("当前文件夹已在书签中"); return; }
    cfg.bookmarks.push(cur);
    if write_config(&cfg).is_ok() {
        *app.config.borrow_mut() = cfg;
        rebuild_bookmarks_menu(app);
        app.set_status("已添加到书签");
    }
}

fn rebuild_bookmarks_menu(app: &Rc<App>) {
    let menu = app.bookmarks_menu.clone();
    for child in menu.children() { menu.remove(&child); }
    let add = MenuItem::with_label("添加到书签");
    { let a = app.clone(); add.connect_activate(move |_| add_bookmark(&a)); }
    menu.append(&add);
    let items = app.config.borrow().bookmarks.clone();
    if !items.is_empty() {
        menu.append(&SeparatorMenuItem::new());
        for loc in items {
            let item = MenuItem::with_label(&loc_display(&loc));
            let a = app.clone(); let l = loc.clone();
            item.connect_activate(move |_| { a.go_loc(l.clone(), true); });
            menu.append(&item);
        }
    }
    menu.show_all();
}

fn mi(menu: &Menu, label: &str, cb: impl Fn() + 'static) {
    let item = MenuItem::with_label(label);
    item.connect_activate(move |_| cb());
    menu.append(&item);
}

fn populate_menus(app: &Rc<App>, bar: &MenuBar) {
    let file_menu = Menu::new();
    { let a = app.clone(); mi(&file_menu, "打开压缩包(_O)…", move || show_open_dialog(&a)); }
    { let a = app.clone(); mi(&file_menu, "打开父文件夹", move || a.up()); }
    file_menu.append(&SeparatorMenuItem::new());
    { let a = app.clone(); mi(&file_menu, "重命名(_N)…", move || show_rename_dialog(&a)); }
    { let a = app.clone(); mi(&file_menu, "复制到(_C)…", move || show_copy_dialog(&a, false)); }
    { let a = app.clone(); mi(&file_menu, "移动到(_M)…", move || show_copy_dialog(&a, true)); }
    { let a = app.clone(); mi(&file_menu, "删除(_D)", move || do_delete(&a)); }
    file_menu.append(&SeparatorMenuItem::new());
    { let a = app.clone(); mi(&file_menu, "属性(_P)", move || show_properties(&a)); }
    { let a = app.clone(); mi(&file_menu, "计算校验值(_H)…", move || show_hash_dialog(&a)); }
    file_menu.append(&SeparatorMenuItem::new());
    { let a = app.clone(); mi(&file_menu, "创建文件夹(_F)…", move || show_create_folder(&a)); }
    { let a = app.clone(); mi(&file_menu, "创建文件(_T)…", move || show_create_file(&a)); }
    file_menu.append(&SeparatorMenuItem::new());
    { let a = app.clone(); mi(&file_menu, "退出(_X)", move || { a.save_last(); a.win.close(); }); }
    let file_item = MenuItem::with_label("文件(_F)"); file_item.set_submenu(Some(&file_menu)); bar.append(&file_item);

    let edit_menu = Menu::new();
    { let a = app.clone(); mi(&edit_menu, "全选(_A)", move || { a.tree.selection().select_all(); a.update_selection_status(); }); }
    { let a = app.clone(); mi(&edit_menu, "取消全选", move || { a.tree.selection().unselect_all(); a.update_selection_status(); }); }
    { let a = app.clone(); mi(&edit_menu, "反选(_I)", move || {
        let selected: std::collections::HashSet<usize> = a.tree.selection().selected_rows().0.into_iter().filter_map(|p| p.indices().first().map(|i| *i as usize)).collect();
        let n = a.rows.borrow().len();
        a.tree.selection().unselect_all();
        for i in 0..n { if !selected.contains(&i) { a.tree.selection().select_path(&TreePath::from_string(&i.to_string())); } }
        a.update_selection_status();
    }); }
    let edit_item = MenuItem::with_label("编辑(_E)"); edit_item.set_submenu(Some(&edit_menu)); bar.append(&edit_item);

    let view_menu = Menu::new();
    { let a = app.clone(); mi(&view_menu, "刷新(_R)", move || a.refresh()); }
    { let a = app.clone(); mi(&view_menu, "打开父文件夹", move || a.up()); }
    view_menu.append(&SeparatorMenuItem::new());
    { let a = app.clone(); mi(&view_menu, "后退", move || a.back()); }
    { let a = app.clone(); mi(&view_menu, "前进", move || a.forward()); }
    let view_item = MenuItem::with_label("查看(_V)"); view_item.set_submenu(Some(&view_menu)); bar.append(&view_item);

    let bookmarks_item = MenuItem::with_label("书签(_A)");
    bookmarks_item.set_submenu(Some(&app.bookmarks_menu));
    bar.append(&bookmarks_item);

    let tools_menu = Menu::new();
    { let a = app.clone(); mi(&tools_menu, "选项(_O)…", move || show_options(&a)); }
    { let a = app.clone(); mi(&tools_menu, "计算校验值(_H)…", move || show_hash_dialog(&a)); }
    { let a = app.clone(); mi(&tools_menu, "基准测试(_B)", move || run_benchmark(&a)); }
    tools_menu.append(&SeparatorMenuItem::new());
    { let a = app.clone(); mi(&tools_menu, "临时文件夹(_T)…", move || show_temp_dialog(&a)); }
    let tools_item = MenuItem::with_label("工具(_T)"); tools_item.set_submenu(Some(&tools_menu)); bar.append(&tools_item);

    let help_menu = Menu::new();
    { let a = app.clone(); mi(&help_menu, "帮助主题(_H)", move || show_help_topic(&a)); }
    { let a = app.clone(); mi(&help_menu, "关于 7-Zip(_A)…", move || show_about(&a)); }
    let help_item = MenuItem::with_label("帮助(_H)"); help_item.set_submenu(Some(&help_menu)); bar.append(&help_item);
}

fn tool_button(name: &str, label: &str, tip: &str, cb: impl Fn() + 'static) -> Button {
    let b = Button::new();
    b.style_context().add_class("tool");
    b.set_relief(gtk::ReliefStyle::None);
    b.set_focus_on_click(false);
    b.set_tooltip_text(Some(tip));
    let vb = GBox::new(Orientation::Vertical, 0);
    let pix = load_icon(&format!("toolbar/{}.png", name)).unwrap_or_else(fallback_pixbuf);
    let img = Image::from_pixbuf(Some(&pix));
    let lbl = Label::new(Some(label));
    vb.pack_start(&img, false, false, 0);
    vb.pack_start(&lbl, false, false, 0);
    b.add(&vb);
    b.connect_clicked(move |_| cb());
    b
}

fn populate_toolbar(app: &Rc<App>, bar: &GBox) {
    let items: Vec<Button> = vec![
        { let a = app.clone(); tool_button("Add", "添加", "添加文件到压缩包", move || show_add_dialog(&a)) },
        { let a = app.clone(); tool_button("Extract", "解压", "从压缩包提取文件", move || show_extract_dialog(&a)) },
        { let a = app.clone(); tool_button("Test", "测试", "测试压缩包完整性", move || do_test(&a)) },
        { let a = app.clone(); tool_button("Copy", "复制", "复制选中的项目", move || show_copy_dialog(&a, false)) },
        { let a = app.clone(); tool_button("Move", "移动", "移动选中的项目", move || show_copy_dialog(&a, true)) },
        { let a = app.clone(); tool_button("Delete", "删除", "删除选中的项目", move || do_delete(&a)) },
        { let a = app.clone(); tool_button("Info", "信息", "显示压缩包技术信息或属性", move || do_info(&a)) },
    ];
    for b in items { bar.pack_start(&b, false, false, 0); }
}

fn detect_engine_version() -> String {
    if let Ok(o) = Command::new(engine()).arg("i").output() {
        let text = String::from_utf8_lossy(&o.stdout);
        if let Some(first) = text.lines().next() {
            for tok in first.split_whitespace() {
                if tok.chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false) && tok.contains('.') {
                    return tok.to_string();
                }
            }
        }
    }
    ENGINE_VERSION_FALLBACK.to_string()
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--version") {
        println!("sevenzip-native {} (7-Zip {} Rust GTK3 GUI)", VERSION, ENGINE_VERSION_FALLBACK);
        return;
    }
    if let Some(i) = args.iter().position(|a| a == "--list") {
        let arch = args.get(i + 1).cloned().unwrap_or_default();
        match Command::new(engine()).env("LC_ALL", "C.utf8").args(["l", "-slt", "--", &arch]).output() {
            Ok(o) => { print!("{}", String::from_utf8_lossy(&o.stdout)); std::process::exit(if o.status.success() { 0 } else { 1 }); }
            Err(e) => { eprintln!("无法启动 7zz：{}", e); std::process::exit(2); }
        }
    }
    if gtk::init().is_err() { eprintln!("无法初始化 GTK3 图形界面"); std::process::exit(1); }
    apply_css();
    let win = Window::new(gtk::WindowType::Toplevel);
    win.set_title("7-Zip 文件管理器");
    win.set_default_size(1120, 720);
    win.set_position(gtk::WindowPosition::Center);
    if let Some(p) = icon_file("app.png") { let _ = win.set_icon_from_file(&p); }

    let root = GBox::new(Orientation::Vertical, 0);
    win.add(&root);

    let menubar = MenuBar::new();
    root.pack_start(&menubar, false, false, 0);

    let toolbar = GBox::new(Orientation::Horizontal, 0);
    toolbar.style_context().add_class("toolbar");
    root.pack_start(&toolbar, false, false, 0);

    let pathbar = GBox::new(Orientation::Horizontal, 4);
    pathbar.style_context().add_class("pathbar");
    let btn_up = Button::with_label("↑");
    btn_up.style_context().add_class("pathbtn");
    btn_up.set_tooltip_text(Some("打开父文件夹"));
    let path_entry = Entry::new();
    path_entry.style_context().add_class("pathbox");
    path_entry.set_hexpand(true);
    pathbar.pack_start(&btn_up, false, false, 0);
    pathbar.pack_start(&path_entry, true, true, 0);
    root.pack_start(&pathbar, false, false, 0);

    let store = ListStore::new(&[
        Pixbuf::static_type(), gtk::glib::Type::STRING, gtk::glib::Type::STRING, gtk::glib::Type::STRING,
        gtk::glib::Type::STRING, gtk::glib::Type::STRING, gtk::glib::Type::STRING,
    ]);
    let tree = TreeView::with_model(&store);
    tree.set_headers_visible(true);
    tree.set_enable_search(true);
    tree.set_search_column(1);
    tree.selection().set_mode(SelectionMode::Multiple);

    let mut columns_vec: Vec<TreeViewColumn> = Vec::new();
    let name_col = TreeViewColumn::new();
    name_col.set_title("名称");
    name_col.set_resizable(true);
    name_col.set_expand(true);
    let rpix = CellRendererPixbuf::new();
    TreeViewColumnExt::pack_start(&name_col, &rpix, false);
    TreeViewColumnExt::add_attribute(&name_col, &rpix, "pixbuf", 0);
    let rtext = CellRendererText::new();
    TreeViewColumnExt::pack_start(&name_col, &rtext, true);
    TreeViewColumnExt::add_attribute(&name_col, &rtext, "text", 1);
    tree.append_column(&name_col);
    columns_vec.push(name_col);

    for (title, width) in [("大小", 92), ("修改时间", 128), ("创建时间", 128), ("属性", 88), ("注释", 150)] {
        let col = TreeViewColumn::new();
        col.set_title(title);
        col.set_resizable(true);
        col.set_sizing(gtk::TreeViewColumnSizing::Fixed);
        col.set_fixed_width(width);
        let r = CellRendererText::new();
        TreeViewColumnExt::pack_start(&col, &r, true);
        TreeViewColumnExt::add_attribute(&col, &r, "text", (columns_vec.len() + 1) as i32);
        tree.append_column(&col);
        columns_vec.push(col);
    }

    let sw = ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>);
    sw.style_context().add_class("listframe");
    sw.set_shadow_type(ShadowType::In);
    sw.set_policy(PolicyType::Automatic, PolicyType::Automatic);
    sw.add(&tree);
    sw.set_vexpand(true);
    root.pack_start(&sw, true, true, 0);

    let statusbar = GBox::new(Orientation::Horizontal, 0);
    statusbar.style_context().add_class("statusbar");
    let status_left = Label::new(Some("就绪"));
    status_left.set_halign(Align::Start);
    status_left.set_xalign(0.0);
    status_left.set_hexpand(true);
    let status_right = Label::new(Some("7-Zip 26.06 (x64)"));
    status_right.set_halign(Align::End);
    statusbar.pack_start(&status_left, true, true, 0);
    statusbar.pack_end(&status_right, false, false, 0);
    root.pack_start(&statusbar, false, false, 0);

    let bookmarks_menu = Menu::new();
    let cfg = load_config();
    let app = Rc::new(App {
        win: win.clone(), path_entry: path_entry.clone(), store: store.clone(), tree: tree.clone(), columns: RefCell::new(columns_vec),
        status_left: status_left.clone(),
        cwd: RefCell::new(home_dir()), archive: RefCell::new(None), prefix: RefCell::new(String::new()), archive_password: RefCell::new(None),
        rows: RefCell::new(Vec::new()), sort_col: Cell::new(1), sort_asc: Cell::new(true), busy: Cell::new(false),
        config: RefCell::new(cfg.clone()), bookmarks_menu: bookmarks_menu.clone(),
        history: RefCell::new(Vec::new()), hist_idx: Cell::new(0), engine_ver: RefCell::new(ENGINE_VERSION_FALLBACK.to_string()),
    });

    populate_menus(&app, &menubar);
    populate_toolbar(&app, &toolbar);
    rebuild_bookmarks_menu(&app);

    for (i, c) in app.columns.borrow().iter().enumerate() {
        let a = app.clone();
        let idx = i as i32;
        c.connect_clicked(move |_| a.on_sort(idx));
    }
    { let a = app.clone(); tree.selection().connect_changed(move |_| a.update_selection_status()); }
    { let a = app.clone(); tree.connect_row_activated(move |_, path, _| {
        let idx = path.indices()[0] as usize;
        let row_opt = { a.rows.borrow().get(idx).cloned() };
        if let Some(row) = row_opt { a.open_row(row); }
    }); }
    { let a = app.clone(); tree.connect_key_press_event(move |tree, ev| {
        let k = ev.keyval();
        if k == key::F5 { a.refresh(); return gtk::glib::Propagation::Stop; }
        if k == key::BackSpace { a.up(); return gtk::glib::Propagation::Stop; }
        if k == key::Delete { do_delete(&a); return gtk::glib::Propagation::Stop; }
        if ev.state().contains(gdk::ModifierType::CONTROL_MASK) && (k == key::a || k == key::A) {
            tree.selection().select_all(); a.update_selection_status(); return gtk::glib::Propagation::Stop;
        }
        gtk::glib::Propagation::Proceed
    }); }
    { let a = app.clone(); btn_up.connect_clicked(move |_| a.up()); }
    { let a = app.clone(); let e = path_entry.clone(); path_entry.clone().connect_activate(move |_| { let t = e.text().to_string(); a.go_text(&t); }); }

    let ver = detect_engine_version();
    *app.engine_ver.borrow_mut() = ver.clone();
    status_right.set_text(&format!("7-Zip {} (x64)", ver));

    let mut initial = cfg.last.clone().unwrap_or_else(|| Loc::fs(home_dir().to_string_lossy().to_string()));
    if let Some(arg) = args.iter().skip(1).find(|a| !a.starts_with('-')) {
        let pb = PathBuf::from(arg);
        if pb.is_dir() { initial = Loc::fs(pb.to_string_lossy().to_string()); }
        else if pb.is_file() && is_archive(&pb) { initial = Loc::arc(pb.to_string_lossy().to_string(), String::new()); }
    }
    app.go_loc(initial, true);
    if app.history.borrow().is_empty() {
        app.go_loc(Loc::fs(home_dir().to_string_lossy().to_string()), true);
    }

    win.connect_destroy(|_| gtk::main_quit());
    win.show_all();
    gtk::main();
}