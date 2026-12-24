//! 内嵌 Monkey's Audio 无损工具模块：由 foobar2000 Plus 菜单打开，共享同一进程与官方 MAC 13.72 引擎。
//! Monkey's Audio 13.73 风格 Linux 原生桌面界面（Rust + GTK3）。
//! 界面按官方 13.73 安装目录中的 APE_Buttons.png、Monkey.png 与主窗口布局重做；
//! 编解码继续使用随包官方 MAC 引擎（mac + libMAC.so.17），无 Electron / WebView。
use gtk::prelude::*;
use gtk::{Align, Box as GBox, Button, CellRendererText, Dialog, DialogFlags, Entry, FileChooserAction, FileChooserDialog, FileFilter, HeaderBar, Image, Label, ListStore, Menu, MenuBar, MenuItem, Orientation, Overlay, PolicyType, Popover, ProgressBar, ResponseType, ScrolledWindow, SelectionMode, Separator, SeparatorMenuItem, SpinButton, TextView, TreeView, TreeViewColumn, Window, WrapMode};
use gtk::glib::value::ToValue;
use std::cell::{Cell, RefCell};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

const VERSION: &str = "2.0.0";
const LEVELS: [(u32, &str, &str); 5] = [
    (1000, "Fast", "btn_04.png"),
    (2000, "Normal", "btn_05.png"),
    (3000, "High", "btn_06.png"),
    (4000, "Extra High", "btn_07.png"),
    (5000, "Insane", "btn_08.png"),
];

fn engine() -> (PathBuf, Option<PathBuf>) {
    if let Ok(b) = std::env::var("MONKEY_AUDIO_BIN") {
        let lib = std::env::var("MONKEY_AUDIO_LIB").ok().map(PathBuf::from);
        return (PathBuf::from(b), lib);
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            for (b, l) in [
                (dir.join("../../assets/monkey/bin/mac"), dir.join("../../assets/monkey/lib")),
                (dir.join("../share/foobar2000-plus-native/monkey/bin/mac"), dir.join("../share/foobar2000-plus-native/monkey/lib")),
                (dir.join("../lib/foobar2000-plus-native/mac"), dir.join("../lib/foobar2000-plus-native")),
                (dir.join("Resources/mac"), dir.join("Resources")),
                (dir.join("Resources/monkey/mac"), dir.join("Resources/monkey")),
            ] {
                if b.is_file() { return (b, Some(l)); }
            }
        }
    }
    for (b, l) in [(PathBuf::from("/usr/lib/foobar2000-plus-native/mac"), PathBuf::from("/usr/lib/foobar2000-plus-native")), (PathBuf::from("assets/monkey/bin/mac"), PathBuf::from("assets/monkey/lib"))] {
        if b.is_file() { return (b, Some(l)); }
    }
    (PathBuf::from("mac"), None)
}

fn asset_path(rel: &str) -> PathBuf {
    if let Ok(root) = std::env::var("FOOBAR_MONKEY_ASSETS") { let p = PathBuf::from(root).join(rel); if p.exists() { return p; } }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            for base in [dir.join("../../assets/monkey/official"), dir.join("../share/foobar2000-plus-native/monkey/official"), dir.join("../../../assets/monkey/official"), dir.join("../Resources/monkey/official")] {
                let p = base.join(rel);
                if p.exists() { return p; }
            }
        }
    }
    for base in [PathBuf::from("/usr/share/foobar2000-plus-native/monkey/official"), PathBuf::from("assets/monkey/official")] {
        let p = base.join(rel); if p.exists() { return p; }
    }
    PathBuf::from("assets/monkey/official").join(rel)
}

fn load_icon(name: &str, w: i32, h: i32) -> gtk::gdk_pixbuf::Pixbuf {
    let p = asset_path("buttons").join(name);
    gtk::gdk_pixbuf::Pixbuf::from_file_at_scale(&p, w, h, true)
        .or_else(|_| gtk::gdk_pixbuf::Pixbuf::from_file(&p))
        .unwrap_or_else(|_| gtk::gdk_pixbuf::Pixbuf::new(gtk::gdk_pixbuf::Colorspace::Rgb, true, 8, 1, 1).unwrap())
}

fn icon_img(name: &str, w: i32, h: i32) -> Image { let img = Image::from_pixbuf(Some(&load_icon(name, w, h))); img.set_pixel_size(w.min(h)); img.set_halign(Align::Center); img }

fn apply_mac_css() {
    let css = b"
    .mac-menubar { background: #f0f0f0; border-bottom: 1px solid #dedede; min-height: 30px; padding: 0 2px; }
    .mac-menubar > menuitem { padding: 5px 12px; color: #111111; font-size: 13px; }
    .mac-menubar > menuitem:hover { background: #e5f3ff; }
    .mac-toolbar { background: #f0f0f0; border-bottom: 1px solid #b8b8b8; padding: 3px 4px 1px 4px; }
    button.mac-toolbtn { background: transparent; border: 1px solid transparent; box-shadow: none; border-radius: 2px; padding: 2px 5px 2px 5px; min-height: 0; }
    button.mac-toolbtn:hover { background: #e5f3ff; border-color: #cce4f7; }
    button.mac-toolbtn:checked { background: #cce8ff; border-color: #99c8ee; }
    button.mac-arrowbtn { background: transparent; border: 1px solid transparent; box-shadow: none; border-radius: 2px; padding: 0; min-width: 14px; min-height: 22px; margin-left: -3px; }
    button.mac-arrowbtn:hover { background: #e5f3ff; border-color: #cce4f7; }
    .mac-tool-label { font-size: 13px; color: #111111; }
    .mac-arrow-label { font-size: 10px; color: #333333; }
    .mac-vsep { background-color: #c8c8c8; min-width: 1px; margin: 6px 4px; }
    treeview.view { background-color: #ffffff; color: #111111; font-size: 13px; }
    treeview.view:selected { background-color: #cce8ff; color: #000000; }
    treeview.view header button { background-image: none; background-color: #f0f0f0; color: #111111; border: none; border-right: 1px solid #cfcfcf; border-bottom: 1px solid #c5c5c5; border-radius: 0; box-shadow: none; padding: 5px 8px; font-weight: 500; font-size: 12.5px; }
    treeview.view header button:hover { background-color: #e9e9e9; }
    .mac-statusbar { background: #f0f0f0; border-top: 1px solid #c8c8c8; padding: 2px 8px; }
    .mac-statusbar label { color: #222222; font-size: 12px; }
    progressbar trough { background: #d9d9d9; border-radius: 2px; min-height: 12px; }
    progressbar progress { background: #06b025; border-radius: 2px; min-height: 12px; }
    .mac-dlg-title { font-size: 14px; font-weight: 600; }
    .mac-dlg-btn { min-height: 28px; min-width: 78px; padding: 0 12px; border-radius: 3px; border: 1px solid #adadad; background: #e1e1e1; color: #111111; box-shadow: none; }
    .mac-dlg-btn:hover { background: #e5f1fb; border-color: #0078d7; }
    .mac-menu-pop { background: #ffffff; border: 1px solid #b8b8b8; padding: 3px; }
    .mac-menu-pop button { background: transparent; border: none; box-shadow: none; padding: 6px 20px 6px 10px; }
    .mac-menu-pop button:hover { background: #e5f3ff; }
    .mac-menu-pop label { color: #111111; font-size: 12.5px; }
    textview, textview text { font-family: monospace; font-size: 11.5px; background: #ffffff; color: #111111; }
    ";
    if let Some(s) = gtk::gdk::Screen::default() {
        let p = gtk::CssProvider::new();
        let _ = p.load_from_data(css);
        gtk::StyleContext::add_provider_for_screen(&s, &p, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
    }
}

fn file_kind(p: &Path) -> &'static str {
    match p.extension().and_then(|e| e.to_str()).map(|s| s.to_ascii_lowercase()).as_deref() {
        Some("ape") => "APE", Some("wav") => "WAV", _ => "FILE",
    }
}
fn mb(n: u64) -> String { format!("{:.2}", n as f64 / 1_048_576.0) }

#[derive(Clone)]
struct Options { threads: u32, outdir: String }

struct App {
    win: Window, store: ListStore, tree: TreeView, files: RefCell<Vec<PathBuf>>,
    level: Cell<u32>, busy: Cell<bool>, child: Arc<Mutex<Option<u32>>>, stop_flag: Arc<AtomicBool>,
    opts: RefCell<Options>, status: Label, pbar: ProgressBar, log: RefCell<String>,
    mode_label: RefCell<Label>, mode_icon: RefCell<Image>,
    tag_artist: RefCell<String>, tag_album: RefCell<String>, tag_title: RefCell<String>,
}

impl App {
    fn logln(&self, s: &str) {
        let mut l = self.log.borrow_mut();
        l.push_str(s); l.push('\n');
        if l.len() > 200_000 { l.clear(); l.push_str("...log truncated...\n"); }
    }
    fn add_files(&self, list: &[String]) {
        let mut files = self.files.borrow_mut();
        for p in list {
            let pb = PathBuf::from(p);
            if pb.is_dir() {
                if let Ok(rd) = fs::read_dir(&pb) {
                    let mut items: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|x| x.is_file() && matches!(x.extension().and_then(|s| s.to_str()).map(|s| s.to_ascii_lowercase()).as_deref(), Some("wav") | Some("ape"))).collect();
                    items.sort();
                    for x in items { if !files.contains(&x) { files.push(x); } }
                }
            } else if pb.is_file() && !files.contains(&pb) {
                files.push(pb);
            }
        }
        drop(files);
        self.sync_store();
    }
    fn sync_store(&self) {
        self.store.clear();
        for p in self.files.borrow().iter() {
            let sz = fs::metadata(p).map(|m| m.len()).unwrap_or(0);
            let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_uppercase();
            let (comp, ratio) = if ext == "APE" { (mb(sz), "100.0".to_string()) } else { (String::new(), String::new()) };
            let row = self.store.append();
            self.store.set(&row, &[
                (0, &p.file_name().and_then(|x| x.to_str()).unwrap_or("").to_string()),
                (1, &ext), (2, &mb(sz)), (3, &comp), (4, &ratio), (5, &String::new()), (6, &"Ready".to_string()), (7, &p.to_string_lossy().to_string()),
            ]);
        }
        self.status.set_text(&format!("{} file(s)   Mode: {}", self.files.borrow().len(), LEVELS.iter().find(|x| x.0 == self.level.get()).map(|x| x.1).unwrap_or("Normal")));
    }
    fn update_row(&self, idx: usize, col: u32, val: &str) {
        if let Some(it) = self.store.iter_nth_child(None::<&gtk::TreeIter>, idx as i32) { self.store.set_value(&it, col, &val.to_string().to_value()); }
    }
    fn selected_indices(&self) -> Vec<usize> {
        let (rows, _) = self.tree.selection().selected_rows();
        rows.iter().filter_map(|p| p.indices().first().copied()).map(|i| i as usize).collect()
    }
    fn set_level(&self, lv: u32) {
        self.level.set(lv);
        if let Some((_, name, icon)) = LEVELS.iter().find(|x| x.0 == lv) {
            self.mode_label.borrow().set_text(name);
            if let Ok(pb) = gtk::gdk_pixbuf::Pixbuf::from_file_at_scale(&asset_path("buttons").join(icon), 48, 48, true) {
                self.mode_icon.borrow().set_from_pixbuf(Some(&pb));
            }
        }
        self.status.set_text(&format!("{} file(s)   Mode: {}", self.files.borrow().len(), LEVELS.iter().find(|x| x.0 == lv).map(|x| x.1).unwrap_or("Normal")));
    }
    fn plan_one(&self, input: &Path, mode: &str) -> Option<(PathBuf, String, Vec<String>)> {
        let opt = self.opts.borrow().clone();
        let outdir = if opt.outdir.trim().is_empty() { input.parent().unwrap_or(Path::new(".")).to_path_buf() } else { PathBuf::from(opt.outdir.trim()) };
        let _ = fs::create_dir_all(&outdir);
        let stem = input.file_stem()?.to_string_lossy().to_string();
        let ext = input.extension().and_then(|e| e.to_str()).map(|s| s.to_ascii_lowercase()).unwrap_or_default();
        let out = match mode {
            "compress" => { if ext != "wav" { return None; } outdir.join(format!("{}.ape", stem)) }
            "decompress" => { if ext != "ape" { return None; } let base = outdir.join(format!("{}.wav", stem)); if base.exists() { let mut cand = outdir.join(format!("{} (decompressed).wav", stem)); let mut n = 2; while cand.exists() { cand = outdir.join(format!("{} (decompressed {}).wav", stem, n)); n += 1; } cand } else { base } }
            _ => { if ext != "ape" { return None; } outdir.join(format!("{}.verified", stem)) }
        };
        let mut args = vec![input.to_string_lossy().to_string(), out.to_string_lossy().to_string()];
        let desc = match mode {
            "compress" => {
                args.push(format!("-c{}", self.level.get()));
                args.push(format!("-threads={}", opt.threads.max(1)));
                let mut tags = Vec::new();
                for (k, v) in [("Artist", self.tag_artist.borrow().clone()), ("Album", self.tag_album.borrow().clone()), ("Name", self.tag_title.borrow().clone())] {
                    if !v.trim().is_empty() { tags.push(format!("{}={}", k, v.trim())); }
                }
                if !tags.is_empty() { args.push("-t".into()); args.push(tags.join("|")); }
                format!("Compress ({} -c{})", LEVELS.iter().find(|x| x.0 == self.level.get()).map(|x| x.1).unwrap_or("Normal"), self.level.get())
            }
            "decompress" => { args.push("-d".into()); args.push(format!("-threads={}", opt.threads.max(1))); "Decompress to WAV".into() }
            "verify" => { args.push("-v".into()); "Verify".into() }
            _ => { args.push("-V".into()); "Full Verify".into() }
        };
        Some((out, desc, args))
    }
    fn run_action(self: &Rc<Self>, action: &'static str) {
        if self.busy.get() { return; }
        if self.files.borrow().is_empty() { self.status.set_text("Please add WAV or APE files first"); return; }
        let want = if action == "compress" { "wav" } else { "ape" };
        let jobs: Vec<(usize, (PathBuf, String, Vec<String>))> = self.files.borrow().iter().enumerate().filter_map(|(i, p)| {
            let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
            let target = if action == "compress" {
                if ext != "wav" { return None; }
                p.clone()
            } else if ext == "ape" {
                p.clone()
            } else if ext == "wav" {
                let ap = p.with_extension("ape");
                if ap.is_file() { ap } else { return None; }
            } else { return None; };
            self.plan_one(&target, action).map(|j| (i, j))
        }).collect();
        if jobs.is_empty() { self.status.set_text(&format!("No .{} files in list for this operation", want)); return; }
        self.busy.set(true);
        self.pbar.set_no_show_all(false); self.pbar.set_visible(true);
        self.pbar.set_fraction(0.0);
        self.pbar.set_text(Some("Starting..."));
        let (tx, rx) = mpsc::channel::<String>();
        let (bin, lib) = engine();
        let total = jobs.len();
        let pid_shared = self.child.clone();
        let stop_shared = self.stop_flag.clone();
        stop_shared.store(false, Ordering::SeqCst);
                self.logln(&format!("=== batch start: {} file(s), engine {} ===", total, bin.display()));
        std::thread::spawn(move || {
            for (seq, (idx, (out, desc, args))) in jobs.into_iter().enumerate() {
                if stop_shared.load(Ordering::SeqCst) { let _ = tx.send("__STOPPED__".into()); break; }
                let started = Instant::now();
                let _ = tx.send(format!("__TASK__{}|{}|{}|{}", seq + 1, total, idx, desc));
                let _ = tx.send(format!("__LINE__{}|$ mac {}", idx, args.join(" ")));
                let mut cmd = Command::new(&bin);
                cmd.args(&args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
                if let Some(l) = &lib {
                    let mut cur = l.clone();
                    if let Ok(v) = std::env::var("LD_LIBRARY_PATH") { cur = PathBuf::from(format!("{}:{}", l.display(), v)); }
                    cmd.env("LD_LIBRARY_PATH", cur);
                }
                match cmd.spawn() {
                    Ok(mut ch) => {
                        *pid_shared.lock().unwrap() = Some(ch.id());
                        if let Some(stdout) = ch.stdout.take() {
                            let tx2 = tx.clone();
                            std::thread::spawn(move || { use std::io::{BufRead, BufReader}; for line in BufReader::new(stdout).lines().map_while(Result::ok) { let _ = tx2.send(format!("__LINE__{}|{}", idx, line)); } });
                        }
                        if let Some(stderr) = ch.stderr.take() {
                            let tx2 = tx.clone();
                            std::thread::spawn(move || { use std::io::{BufRead, BufReader}; for line in BufReader::new(stderr).lines().map_while(Result::ok) { let _ = tx2.send(format!("__LINE__{}|{}", idx, line)); } });
                        }
                        let status = ch.wait();
                        *pid_shared.lock().unwrap() = None;
                        let code = status.map(|s| s.code().unwrap_or(-1)).unwrap_or(-1);
                        let secs = started.elapsed().as_secs_f64();
                        let _ = tx.send(format!("__DONE__{}|{}|{}|{:.2}|{}", idx, code, out.display(), secs, action));
                    }
                    Err(e) => {
                        let _ = tx.send(format!("__LINE__{}|launch failed: {}", idx, e));
                        let _ = tx.send(format!("__DONE__{}|-1||0.00|{}", idx, action));
                    }
                }
            }
            let _ = tx.send("__ALLDONE__".into());
        });
        let a = self.clone();
        gtk::glib::timeout_add_local(Duration::from_millis(70), move || {
            while let Ok(m) = rx.try_recv() {
                if let Some(rest) = m.strip_prefix("__TASK__") {
                    let p: Vec<&str> = rest.splitn(4, '|').collect();
                    let seq = p.first().unwrap_or(&"1"); let tot = p.get(1).unwrap_or(&"1"); let idx: usize = p.get(2).and_then(|s| s.parse().ok()).unwrap_or(0);
                    a.status.set_text(&format!("Processing [{}/{}]: {}", seq, tot, p.get(3).unwrap_or(&"")));
                    a.update_row(idx, 6, "Working...");
                    a.logln(&format!("--- [{}/{}] {} ---", seq, tot, p.get(3).unwrap_or(&"")));
                } else if let Some(rest) = m.strip_prefix("__LINE__") {
                    let line = rest.splitn(2, '|').nth(1).unwrap_or("");
                    if let Some(pct) = line.split("Progress:").nth(1).and_then(|s| s.split('%').next()).and_then(|s| s.trim().parse::<f64>().ok()) {
                        a.pbar.set_fraction((pct / 100.0).clamp(0.0, 1.0)); a.pbar.set_text(Some(&format!("{:.0}%", pct)));
                    }
                    if !line.trim().is_empty() { a.logln(line.trim()); }
                } else if let Some(rest) = m.strip_prefix("__DONE__") {
                    let p: Vec<&str> = rest.splitn(5, '|').collect();
                    let idx: usize = p.first().and_then(|s| s.parse().ok()).unwrap_or(0);
                    let code: i32 = p.get(1).and_then(|s| s.parse().ok()).unwrap_or(-1);
                    let out = p.get(2).unwrap_or(&"").to_string();
                    let secs = p.get(3).unwrap_or(&"0").to_string();
                    let action = p.get(4).unwrap_or(&"").to_string();
                    a.update_row(idx, 5, &secs);
                    if code == 0 {
                        let st = if action == "verify" { "Verified" } else if action == "fullverify" { "Full Verified" } else { "Done" };
                        a.update_row(idx, 6, st);
                        if action == "compress" {
                            let im_len = a.files.borrow().get(idx).and_then(|p| fs::metadata(p).ok()).map(|m| m.len()).unwrap_or(0);
                        let om_len = fs::metadata(&out).map(|m| m.len()).unwrap_or(0);
                        if im_len > 0 && om_len > 0 {
                                let ratio = om_len as f64 * 100.0 / im_len as f64;
                                a.update_row(idx, 3, &mb(om_len));
                                a.update_row(idx, 4, &format!("{:.1}", ratio));
                            }
                        }
                        a.logln(&format!("OK: {}", out));
                    } else {
                        a.update_row(idx, 6, if code == -2 { "Stopped" } else { "Error" });
                        a.logln(&format!("FAILED: exit code {}", code));
                    }
                } else if m == "__ALLDONE__" || m == "__STOPPED__" {
                    a.busy.set(false);
                    a.pbar.set_fraction(1.0);
                    a.pbar.set_text(Some(if m == "__STOPPED__" { "Stopped" } else { "Done" }));
                    let n = a.files.borrow().len();
                    a.status.set_text(&format!("{} file(s)   Mode: {}", n, LEVELS.iter().find(|x| x.0 == a.level.get()).map(|x| x.1).unwrap_or("Normal")));
                    return gtk::glib::ControlFlow::Break;
                }
            }
            gtk::glib::ControlFlow::Continue
        });
    }
}

fn popover_menu(btn: &Button, items: Vec<(&'static str, Box<dyn Fn() + 'static>)>) {
    let pop = Popover::new(Some(btn));
    pop.style_context().add_class("mac-menu-pop");
    let v = GBox::new(Orientation::Vertical, 0);
    for (label, f) in items {
        let b = Button::with_label(label);
        b.set_halign(Align::Fill);
        let pop2 = pop.clone();
        b.connect_clicked(move |_| { pop2.popdown(); f(); });
        v.pack_start(&b, false, false, 0);
    }
    v.show_all();
    pop.add(&v);
    pop.connect_show(|_| {});
    let p2 = pop.clone();
    let btn_w = btn.clone(); let btn_c = btn_w.clone();
    btn_w.connect_clicked(move |_| { p2.set_relative_to(Some(&btn_c)); p2.popup(); });
}

fn build_info_dialog(a: &Rc<App>) {
    let sel: Vec<usize> = a.selected_indices();
    let idx = if sel.is_empty() { a.tree.selection().selected_rows().0.first().and_then(|p| p.indices().first().copied()).map(|x| x as usize) } else { sel.first().copied() };
    let dlg = Dialog::with_buttons(Some("File Info"), Some(&a.win), DialogFlags::MODAL, &[("OK", ResponseType::Ok)]);
    dlg.set_default_size(520, 300);
    let area = dlg.content_area();
    let tv = TextView::new(); tv.set_editable(false); tv.set_wrap_mode(WrapMode::WordChar); tv.set_border_width(10);
    let text = if let Some(i) = idx {
        if let Some(p) = a.files.borrow().get(i) {
            let sz = fs::metadata(p).map(|m| m.len()).unwrap_or(0);
            let out_sz = if file_kind(p) == "WAV" { p.with_extension("ape") } else { p.clone() };
            let comp = fs::metadata(&out_sz).map(|m| m.len()).unwrap_or(0);
            let ratio = if sz > 0 && file_kind(p) == "WAV" && comp > 0 { format!("{:.1}", comp as f64 * 100.0 / sz as f64) } else { "-".to_string() };
            format!("File Name:\t{}\nPath:\t{}\nExtension:\t{}\nOriginal (MB):\t{}\nCompressed (MB):\t{}\nRatio (%):\t{}\nEngine:\t{}\nCompression Mode:\t{}\nThreads:\t{}",
                p.file_name().and_then(|x| x.to_str()).unwrap_or(""), p.display(), file_kind(p), mb(sz), if comp > 0 { mb(comp) } else { "-".into() }, ratio, engine().0.display(),
                LEVELS.iter().find(|x| x.0 == a.level.get()).map(|x| x.1).unwrap_or("Normal"), a.opts.borrow().threads)
        } else { "No file selected".to_string() }
    } else { "No file selected. Add files, then select one to view its information.".to_string() };
    tv.buffer().unwrap().set_text(&text);
    let sw = ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>); sw.set_policy(PolicyType::Automatic, PolicyType::Automatic); sw.add(&tv); area.pack_start(&sw, true, true, 0);
    dlg.show_all(); dlg.run(); dlg.close();
}

fn build_options_dialog(a: &Rc<App>) {
    let dlg = Dialog::with_buttons(Some("Options"), Some(&a.win), DialogFlags::MODAL, &[("Cancel", ResponseType::Cancel), ("OK", ResponseType::Ok)]);
    dlg.set_default_size(500, 360);
    let area = dlg.content_area(); area.set_border_width(14);
    let grid = gtk::Grid::new(); grid.set_column_spacing(12); grid.set_row_spacing(10);
    let title = Label::new(Some("General")); title.set_halign(Align::Start); title.style_context().add_class("mac-dlg-title"); area.pack_start(&title, false, false, 8);
    let l1 = Label::new(Some("Threads")); l1.set_halign(Align::Start);
    let spin = SpinButton::with_range(1.0, 64.0, 1.0); spin.set_value(a.opts.borrow().threads as f64);
    grid.attach(&l1, 0, 0, 1, 1); grid.attach(&spin, 1, 0, 1, 1);
    let l2 = Label::new(Some("Output folder (blank = same as source)")); l2.set_halign(Align::Start);
    let out = Entry::new(); out.set_hexpand(true); out.set_text(&a.opts.borrow().outdir);
    let bdir = Button::with_label("..."); bdir.style_context().add_class("mac-dlg-btn");
    let outrow = GBox::new(Orientation::Horizontal, 4); outrow.pack_start(&out, true, true, 0); outrow.pack_start(&bdir, false, false, 0);
    grid.attach(&l2, 0, 1, 1, 1); grid.attach(&outrow, 1, 1, 1, 1);
    area.pack_start(&grid, false, false, 6);
    let sep = Separator::new(Orientation::Horizontal); area.pack_start(&sep, false, false, 8);
    let t2 = Label::new(Some("Tagging (optional, written when compressing)")); t2.set_halign(Align::Start); t2.style_context().add_class("mac-dlg-title"); area.pack_start(&t2, false, false, 4);
    let g2 = gtk::Grid::new(); g2.set_column_spacing(12); g2.set_row_spacing(8);
    let ea = Entry::new(); ea.set_text(&a.tag_artist.borrow()); let eb = Entry::new(); eb.set_text(&a.tag_album.borrow()); let et = Entry::new(); et.set_text(&a.tag_title.borrow());
    for (i, (n, e)) in [("Artist", &ea), ("Album", &eb), ("Title", &et)].iter().enumerate() {
        let l = Label::new(Some(n)); l.set_halign(Align::Start); e.set_hexpand(true);
        g2.attach(&l, 0, i as i32, 1, 1); g2.attach(*e, 1, i as i32, 1, 1);
    }
    area.pack_start(&g2, false, false, 4);
    let note = Label::new(Some("Engine: official MAC 13.72 console front end (bundled with this app).\nLinux GUI 2.0.0 mirrors Monkey's Audio 13.73 layout and official button artwork.")); note.set_halign(Align::Start); note.set_line_wrap(true); note.set_margin_top(8);
    area.pack_start(&note, false, false, 0);
    let a2 = a.clone(); let out2 = out.clone();
    bdir.connect_clicked(move |_| {
        let fc = FileChooserDialog::new(Some("Select Output Folder"), Some(&a2.win), FileChooserAction::SelectFolder);
        fc.add_buttons(&[("Cancel", ResponseType::Cancel), ("Select", ResponseType::Accept)]);
        if fc.run() == ResponseType::Accept { if let Some(p) = fc.filename() { out2.set_text(&p.to_string_lossy()); } }
        fc.close();
    });
    dlg.show_all();
    if dlg.run() == ResponseType::Ok {
        let mut o = a.opts.borrow_mut();
        o.threads = spin.value_as_int().max(1) as u32;
        o.outdir = out.text().trim().to_string();
        a.tag_artist.replace(ea.text().trim().to_string());
        a.tag_album.replace(eb.text().trim().to_string());
        a.tag_title.replace(et.text().trim().to_string());
    }
    dlg.close();
}

fn build_log_dialog(a: &Rc<App>) {
    let dlg = Dialog::with_buttons(Some("Task Log"), Some(&a.win), DialogFlags::MODAL, &[("Close", ResponseType::Close)]);
    dlg.set_default_size(760, 460);
    let tv = TextView::new(); tv.set_editable(false); tv.set_monospace(true); tv.set_wrap_mode(WrapMode::Char);
    tv.buffer().unwrap().set_text(&a.log.borrow());
    let sw = ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>); sw.add(&tv);
    let area = dlg.content_area(); area.pack_start(&sw, true, true, 0);
    dlg.show_all(); dlg.run(); dlg.close();
}

fn tool_button(icon: &str, text: &str, arrow: bool) -> (Button, Option<Button>) {
    let btn = Button::new(); btn.set_relief(gtk::ReliefStyle::None); btn.style_context().add_class("mac-toolbtn"); btn.set_focus_on_click(false);
    let col = GBox::new(Orientation::Vertical, 0); col.set_halign(Align::Center);
    let top = GBox::new(Orientation::Horizontal, 0); top.set_halign(Align::Center);
    let img = icon_img(icon, 50, 50); top.pack_start(&img, false, false, 0);
    col.pack_start(&top, false, false, 0);
    let l = Label::new(Some(text)); l.style_context().add_class("mac-tool-label"); l.set_margin_top(1); col.pack_start(&l, false, false, 0);
    btn.add(&col);
    let arrow_btn = if arrow {
        let ab = Button::with_label("▾"); ab.set_relief(gtk::ReliefStyle::None); ab.style_context().add_class("mac-arrowbtn"); ab.set_valign(Align::Center); ab.set_margin_top(18); ab.set_focus_on_click(false);
        Some(ab)
    } else { None };
    (btn, arrow_btn)
}

pub fn open(parent: &Window) {
    apply_mac_css();

    let win = Window::new(gtk::WindowType::Toplevel);
    win.set_title("Monkey's Audio 13.73 — foobar2000 Plus");
    win.set_default_size(1200, 720);
    win.set_position(gtk::WindowPosition::CenterOnParent); win.set_transient_for(Some(parent));

    let hb = HeaderBar::new();
    hb.set_show_close_button(true);
    hb.set_decoration_layout(Some(":minimize,maximize,close"));
    let title_box = GBox::new(Orientation::Horizontal, 6);
    let app_icon = Image::from_pixbuf(Some(&gtk::gdk_pixbuf::Pixbuf::from_file_at_scale(asset_path("app.png"), 20, 20, true).unwrap_or_else(|_| load_icon("btn_00.png", 20, 20))));
    let title_lbl = Label::new(Some("Monkey's Audio 13.73"));
    title_box.pack_start(&app_icon, false, false, 0); title_box.pack_start(&title_lbl, false, false, 0);
    hb.set_custom_title(Some(&title_box));
    win.set_titlebar(Some(&hb));

    let root = GBox::new(Orientation::Vertical, 0);
    let menubar = MenuBar::new(); menubar.style_context().add_class("menubar"); root.pack_start(&menubar, false, false, 0);
    let toolbar = GBox::new(Orientation::Horizontal, 0); toolbar.style_context().add_class("toolbar"); root.pack_start(&toolbar, false, false, 0);

    // 官方图标精灵按钮
    let (b_compress, a_compress) = tool_button("btn_00.png", "Compress", true);
    let (b_mode, a_mode) = tool_button("btn_05.png", "Normal", true);
    let (b_add, a_add) = tool_button("btn_10.png", "Add Files", true);
    let (b_folder, a_folder_arrow) = tool_button("btn_11.png", "Add Folder", true);
    let (b_remove, _) = tool_button("btn_12.png", "Remove Files", false);
    let (b_clear, _) = tool_button("btn_13.png", "Clear Files", false);
    let (b_info, _) = tool_button("btn_30.png", "File Info", false);
    let (b_opts, _) = tool_button("btn_14.png", "Options", false);
    fn add_tool(toolbar: &GBox, w: &impl IsA<gtk::Widget>, sep: bool) {
        toolbar.pack_start(w, false, false, 0);
        if sep { let s = Separator::new(Orientation::Vertical); s.style_context().add_class("vsep"); s.set_size_request(1, 62); toolbar.pack_start(&s, false, false, 0); }
    }
    add_tool(&toolbar, &b_compress, false);
    if let Some(a) = &a_compress { add_tool(&toolbar, a, false); }
    add_tool(&toolbar, &b_mode, false);
    if let Some(a) = &a_mode { add_tool(&toolbar, a, true); }
    add_tool(&toolbar, &b_add, false);
    if let Some(a) = &a_add { add_tool(&toolbar, a, false); }
    add_tool(&toolbar, &b_folder, false);
    if let Some(a) = &a_folder_arrow { add_tool(&toolbar, a, true); }
    add_tool(&toolbar, &b_remove, true);
    add_tool(&toolbar, &b_clear, true);
    add_tool(&toolbar, &b_info, true);
    add_tool(&toolbar, &b_opts, false);

    // 列表 + 底部猴子水印
    let list_overlay = Overlay::new();
    let store = ListStore::new(&[gtk::glib::Type::STRING, gtk::glib::Type::STRING, gtk::glib::Type::STRING, gtk::glib::Type::STRING, gtk::glib::Type::STRING, gtk::glib::Type::STRING, gtk::glib::Type::STRING, gtk::glib::Type::STRING]);
    let tree = TreeView::with_model(&store); tree.selection().set_mode(SelectionMode::Multiple); tree.set_headers_clickable(false); tree.set_enable_search(false);
    for (i, (t, w)) in [("File Name", 260), ("Extension", 135), ("Original (MB)", 135), ("Compressed (MB)", 145), ("%", 75), ("Time (s)", 90), ("Status", 180)].iter().enumerate() {
        let r = CellRendererText::new(); r.set_property("ypad", 5u32); r.set_property("ellipsize", gtk::pango::EllipsizeMode::End);
        let c = TreeViewColumn::new(); c.set_title(t); c.set_resizable(true); c.set_sizing(gtk::TreeViewColumnSizing::Fixed);
        c.set_fixed_width(*w); if i == 0 { c.set_expand(false); }
        gtk::prelude::CellLayoutExt::pack_start(&c, &r, true); gtk::prelude::CellLayoutExt::add_attribute(&c, &r, "text", i as i32);
        tree.append_column(&c);
    }
    let sw = ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>); sw.set_policy(PolicyType::Automatic, PolicyType::Automatic); sw.add(&tree);
    list_overlay.add(&sw);
    let wm_path = asset_path("monkey_watermark.png");
    if let Ok(pb) = gtk::gdk_pixbuf::Pixbuf::from_file_at_scale(&wm_path, 240, 240, true) {
        let wm = Image::from_pixbuf(Some(&pb)); wm.set_halign(Align::End); wm.set_valign(Align::End); wm.set_margin_end(8); wm.set_margin_bottom(4); wm.set_opacity(0.42);
        list_overlay.add_overlay(&wm); list_overlay.set_overlay_pass_through(&wm, true);
    }
    root.pack_start(&list_overlay, true, true, 0);

    // 状态栏 + 进度条
    let statusbar = GBox::new(Orientation::Horizontal, 8); statusbar.style_context().add_class("statusbar");
    let status = Label::new(Some("0 file(s)   Mode: Normal")); status.set_halign(Align::Start); status.set_xalign(0.0); statusbar.pack_start(&status, true, true, 0);
    let pbar = ProgressBar::new(); pbar.set_size_request(210, 14); pbar.set_valign(Align::Center); pbar.set_no_show_all(true); pbar.set_visible(false); statusbar.pack_end(&pbar, false, false, 0);
    root.pack_start(&statusbar, false, false, 0);
    win.add(&root);

    let app = Rc::new(App {
        win: win.clone(), store: store.clone(), tree: tree.clone(), files: RefCell::new(Vec::new()),
        level: Cell::new(2000), busy: Cell::new(false), child: Arc::new(Mutex::new(None)), stop_flag: Arc::new(AtomicBool::new(false)),
        opts: RefCell::new(Options { threads: std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).min(16) as u32, outdir: String::new() }),
        status: status.clone(), pbar: pbar.clone(), log: RefCell::new(String::new()),
        mode_label: RefCell::new(Label::new(Some("Normal"))), mode_icon: RefCell::new(Image::from_pixbuf(Some(&load_icon("btn_05.png", 48, 48)))),
        tag_artist: RefCell::new(String::new()), tag_album: RefCell::new(String::new()), tag_title: RefCell::new(String::new()),
    });
    app.logln(&format!("Monkey's Audio GUI {} | engine {}", VERSION, engine().0.display()));

    // 菜单栏
    let mk_menu = |mb: &MenuBar, title: &str| -> Menu { let mi = MenuItem::with_mnemonic(title); let m = Menu::new(); mi.set_submenu(Some(&m)); mb.append(&mi); m };
    let file_m = mk_menu(&menubar, "_File");
    let mode_m = mk_menu(&menubar, "_Mode");
    let tools_m = mk_menu(&menubar, "_Tools");
    let help_m = mk_menu(&menubar, "_Help");
    let mi_open = MenuItem::with_label("Add Files..."); file_m.append(&mi_open);
    let mi_dir = MenuItem::with_label("Add Folder..."); file_m.append(&mi_dir);
    file_m.append(&SeparatorMenuItem::new());
    let mi_rem = MenuItem::with_label("Remove Files"); file_m.append(&mi_rem);
    let mi_clr = MenuItem::with_label("Clear Files"); file_m.append(&mi_clr);
    file_m.append(&SeparatorMenuItem::new());
    let mi_info = MenuItem::with_label("File Info"); file_m.append(&mi_info);
    file_m.append(&SeparatorMenuItem::new());
    let mi_exit = MenuItem::with_label("Exit"); file_m.append(&mi_exit);
    for (lv, name, _) in LEVELS {
        let mi = MenuItem::with_label(name);
        let a = app.clone(); mi.connect_activate(move |_| a.set_level(lv)); mode_m.append(&mi);
    }
    let mi_verify = MenuItem::with_label("Verify"); tools_m.append(&mi_verify);
    let mi_fverify = MenuItem::with_label("Full Verify"); tools_m.append(&mi_fverify);
    let mi_decomp = MenuItem::with_label("Decompress to WAV"); tools_m.append(&mi_decomp);
    tools_m.append(&SeparatorMenuItem::new());
    let mi_log = MenuItem::with_label("View Log..."); tools_m.append(&mi_log);
    let mi_opt = MenuItem::with_label("Options..."); tools_m.append(&mi_opt);
    let mi_about = MenuItem::with_label("About Monkey's Audio..."); help_m.append(&mi_about);

    // 文件选择
    let do_add = { let a = app.clone(); Rc::new(move |folder: bool| {
        if folder {
            let dlg = FileChooserDialog::new(Some("Add Folder"), Some(&a.win), FileChooserAction::SelectFolder); dlg.add_buttons(&[("Cancel", ResponseType::Cancel), ("Add", ResponseType::Accept)]);
            if dlg.run() == ResponseType::Accept { if let Some(p) = dlg.filename() { a.add_files(&[p.to_string_lossy().to_string()]); } } dlg.close();
        } else {
            let dlg = FileChooserDialog::new(Some("Add Files"), Some(&a.win), FileChooserAction::Open); dlg.add_buttons(&[("Cancel", ResponseType::Cancel), ("Add", ResponseType::Accept)]); dlg.set_select_multiple(true);
            let f = FileFilter::new(); f.set_name(Some("Monkey's Audio / WAV (*.ape, *.wav)")); f.add_pattern("*.ape"); f.add_pattern("*.APE"); f.add_pattern("*.wav"); f.add_pattern("*.WAV"); dlg.add_filter(f);
            let fa = FileFilter::new(); fa.set_name(Some("All files")); fa.add_pattern("*"); dlg.add_filter(fa);
            if dlg.run() == ResponseType::Accept { a.add_files(&dlg.filenames().iter().map(|p| p.to_string_lossy().to_string()).collect::<Vec<_>>()); } dlg.close();
        }
    }) };
    { let f = do_add.clone(); b_add.connect_clicked(move |_| f(false)); }
    { let f = do_add.clone(); b_folder.connect_clicked(move |_| f(true)); }
    for mi in [&mi_open] { let f = do_add.clone(); mi.connect_activate(move |_| f(false)); }
    { let f = do_add.clone(); mi_dir.connect_activate(move |_| f(true)); }

    { let a = app.clone(); b_remove.connect_clicked(move |_| { let sel = a.selected_indices(); if sel.is_empty() { return; } let mut f = a.files.borrow_mut(); for &i in sel.iter().rev() { if i < f.len() { f.remove(i); } } drop(f); a.sync_store(); }); }
    { let a = app.clone(); mi_rem.connect_activate(move |_| { let sel = a.selected_indices(); if sel.is_empty() { return; } let mut f = a.files.borrow_mut(); for &i in sel.iter().rev() { if i < f.len() { f.remove(i); } } drop(f); a.sync_store(); }); }
    { let a = app.clone(); b_clear.connect_clicked(move |_| { a.files.borrow_mut().clear(); a.sync_store(); }); }
    { let a = app.clone(); mi_clr.connect_activate(move |_| { a.files.borrow_mut().clear(); a.sync_store(); }); }
    { let a = app.clone(); b_info.connect_clicked(move |_| build_info_dialog(&a)); }
    { let a = app.clone(); mi_info.connect_activate(move |_| build_info_dialog(&a)); }
    { let a = app.clone(); b_opts.connect_clicked(move |_| build_options_dialog(&a)); }
    { let a = app.clone(); mi_opt.connect_activate(move |_| build_options_dialog(&a)); }
    { let a = app.clone(); mi_log.connect_activate(move |_| build_log_dialog(&a)); }
    { let a = app.clone(); b_compress.connect_clicked(move |_| a.run_action("compress")); }
    { let a = app.clone(); mi_verify.connect_activate(move |_| a.run_action("verify")); }
    { let a = app.clone(); mi_fverify.connect_activate(move |_| a.run_action("fullverify")); }
    { let a = app.clone(); mi_decomp.connect_activate(move |_| a.run_action("decompress")); }
    { let a = app.clone(); b_mode.connect_clicked(move |_| { let cur = a.level.get(); let nxt = LEVELS.iter().position(|x| x.0 == cur).map(|i| (i + 1) % LEVELS.len()).unwrap_or(1); a.set_level(LEVELS[nxt].0); }); }
    { let a = app.clone(); mi_about.connect_activate(move |_| { let d = gtk::MessageDialog::new(Some(&a.win), DialogFlags::MODAL, gtk::MessageType::Info, gtk::ButtonsType::Ok, &format!("Monkey's Audio 13.73 Linux GUI {}\n\nOfficially styled Rust + GTK3 desktop front end.\nBundled engine: official MAC 13.72 console front end (mac + libMAC.so.17).\n\nLossless WAV <-> APE compression, verification and tagging.\nNo Electron, Node.js or WebView.", VERSION)); d.set_title("About Monkey's Audio"); d.run(); d.close(); }); }
    { let a = app.clone(); mi_exit.connect_activate(move |_| { a.win.close(); }); }

    // 下拉菜单
    if let Some(ab) = a_compress {
        let a1 = app.clone(); let a2 = app.clone(); let a3 = app.clone(); let a4 = app.clone();
        popover_menu(&ab, vec![
            ("Compress", Box::new(move || a1.run_action("compress"))),
            ("Decompress to WAV", Box::new(move || a2.run_action("decompress"))),
            ("Verify", Box::new(move || a3.run_action("verify"))),
            ("Full Verify", Box::new(move || a4.run_action("fullverify"))),
        ]);
    }
    if let Some(ab) = a_mode {
        let mut items: Vec<(&'static str, Box<dyn Fn()>)> = Vec::new();
        for (lv, name, _) in LEVELS { let a = app.clone(); items.push((name, Box::new(move || a.set_level(lv)))); }
        popover_menu(&ab, items);
    }
    if let Some(ab) = a_add { let f = do_add.clone(); popover_menu(&ab, vec![("Add Files...", Box::new(move || f(false))), ("Add Folder...", { let f2 = do_add.clone(); Box::new(move || f2(true)) })]); }
    if let Some(ab) = a_folder_arrow { let f = do_add.clone(); popover_menu(&ab, vec![("Add Folder...", Box::new(move || f(true))), ("Add Files...", { let f2 = do_add.clone(); Box::new(move || f2(false)) })]); }

    { let a = app.clone(); tree.connect_row_activated(move |_, _, _| build_info_dialog(&a)); }
    app.sync_store();
    { let a = app.clone(); win.connect_destroy(move |_| {
        a.stop_flag.store(true, Ordering::SeqCst);
        let pid = *a.child.lock().unwrap();
        if let Some(pid) = pid { unsafe { libc::kill(pid as i32, libc::SIGKILL); } }
    }); }
    win.show_all();
    win.present();
}

