//! foobar2000 Plus Linux 原生版 2.0.0 —— 纯 Rust + GTK3。
//! 界面按官方 foobar2000 v2.25.10 汉化版（foobox 浅色布局）重做：顶部菜单栏、左侧播放列表标签、
//! 过滤框、右侧按专辑分组的播放列表（绿色专辑标题、封面/状态/#/标题/艺术家列）。
//! 播放/探测/标签/转换/响度分析仍由本机 ffplay / ffmpeg / ffprobe 完成，无 Electron / WebView / Python。
use gtk::prelude::*;
use gtk::{Align, Box as GBox, Button, ComboBoxText, Dialog, DialogFlags, Entry, FileChooserAction, FileChooserDialog, FileFilter, HeaderBar, Image, Label, Orientation, PolicyType, Popover, ProgressBar, ResponseType, ScrolledWindow, TextView, Window, WrapMode};
use serde_json::Value;
use std::cell::{Cell, RefCell};
use std::fs;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::rc::Rc;
use std::sync::mpsc;
use std::time::{Duration, Instant};

const VERSION: &str = "2.0.0";
const EXTS: &[&str] = &["mp3","flac","wav","ape","ogg","opus","aac","m4a","wma","dsf","aiff","alac","wv","mpc","tak","tta","dff"];

fn is_audio(p: &Path) -> bool { p.extension().and_then(|e| e.to_str()).map(|e| EXTS.contains(&e.to_ascii_lowercase().as_str())).unwrap_or(false) }
fn human_time(s: f64) -> String { let s = s.max(0.0) as u64; format!("{}:{:02}", s / 60, s % 60) }

fn asset_path(rel: &str) -> PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            for base in [dir.join("../../assets"), dir.join("../share/foobar2000-plus-native")] {
                let p = base.join(rel); if p.exists() { return p; }
            }
        }
    }
    let p = PathBuf::from("/usr/share/foobar2000-plus-native").join(rel);
    if p.exists() { return p; }
    PathBuf::from("assets").join(rel)
}

fn apply_css() {
    let css = b"
    window { background: #ffffff; padding: 0; margin: 0; border: none; }
    headerbar { background: #f3f3f3; color: #111111; border: none; box-shadow: none; min-height: 40px; padding: 0 6px; }
    headerbar label { color: #111111; }
    headerbar button { background: transparent; border: none; box-shadow: none; padding: 3px 8px; min-height: 24px; }
    .topbar { background: #f3f3f3; }
    .top-title { color: #333333; font-size: 15px; margin-left: 8px; }
    button.topmenu { background: transparent; border: none; box-shadow: none; padding: 4px 11px; border-radius: 2px; }
    button.topmenu:hover { background: #e6e6e6; }
    .topmenu label { font-size: 15px; color: #111111; }
    .side { background: #ffffff; border-right: 1px solid #d2d2d2; }
    .side-head { background: #f0f0f0; border-bottom: 1px solid #e0e0e0; padding: 6px 10px; }
    .side-head label { color: #555555; font-size: 14px; }
    .filter-row { background: #ffffff; border-bottom: 1px solid #e2e2e2; padding: 4px 12px 4px 12px; min-height: 38px; }
    .filter-entry { background: transparent; border: none; border-bottom: 1px solid #b5b5b5; border-radius: 0; box-shadow: none; padding: 2px 2px; min-height: 22px; font-size: 14px; color: #111111; }
    .filter-entry:focus { border-bottom-color: #666666; box-shadow: none; }
    .filter-count { color: #333333; font-size: 13px; }
    button.nav-tab { background: #ffffff; border: none; border-radius: 0; border-bottom: 1px solid #e3e3e3; box-shadow: none; padding: 0 16px; min-height: 48px; }
    button.nav-tab:hover { background: #f7f7f7; }
    button.nav-tab.sel { background: #d4d4d4; }
    .nav-name { font-size: 15px; color: #111111; }
    .nav-name.bold { font-weight: 700; font-size: 16px; }
    .nav-count { font-size: 13px; color: #333333; }
    .list-head { background: #f0f0f0; border-bottom: 1px solid #d6d6d6; min-height: 42px; padding: 0; }
    .list-head label { font-size: 15px; font-weight: 700; color: #111111; }
    .list-area { background: #ffffff; }
    .group-head { padding: 6px 0 4px 8px; }
    .group-title { color: #2f8f2f; font-size: 15px; }
    .group-line { background-color: #56a356; min-height: 1px; margin-top: 9px; }
    button.track-row { background: #ffffff; border: none; border-radius: 0; box-shadow: none; padding: 0; min-height: 0; border-bottom: 1px solid #ededed; }
    button.track-row:hover { background: #f6f6f6; }
    button.track-row.sel { background: #dfe9f5; }
    .track-title { font-size: 15px; color: #111111; }
    .track-sub { font-size: 14px; color: #222222; }
    .cover-ph { background: #efefef; }
    .status-sq { background: #efefef; border-radius: 2px; }
    .playbar { background: #f0f0f0; border-top: 1px solid #d2d2d2; padding: 4px 10px; min-height: 40px; }
    button.pb { background: transparent; border: none; box-shadow: none; padding: 3px 7px; min-height: 26px; }
    button.pb:hover { background: #e2e2e2; border-radius: 3px; }
    .now { font-size: 13px; color: #111111; }
    .now-time { font-size: 12px; color: #444444; }
    progressbar trough { background: #d8d8d8; border-radius: 2px; min-height: 8px; }
    progressbar progress { background: #4b8b3b; border-radius: 2px; min-height: 8px; }
    dialog { background: #f0f0f0; }
    dialog label { color: #111111; }
    .dlg-title { font-size: 15px; font-weight: 700; }
    entry, combobox button { background: #ffffff; color: #111111; border: 1px solid #b9b9b9; border-radius: 2px; padding: 4px 6px; }
    button.dlg-btn { min-height: 28px; min-width: 78px; padding: 0 12px; border-radius: 3px; border: 1px solid #adadad; background: #e1e1e1; color: #111111; box-shadow: none; }
    button.dlg-btn:hover { background: #e5f1fb; border-color: #0078d7; }
    button.accent-btn { min-height: 28px; min-width: 96px; padding: 0 14px; border-radius: 3px; border: 1px solid #2f7d2f; background: #3c8f3c; color: #ffffff; box-shadow: none; }
    button.accent-btn:hover { background: #327a32; }
    button.accent-btn label { color: #ffffff; }
    textview, textview text { font-family: monospace; font-size: 11.5px; background: #ffffff; color: #111111; }
    .menu-pop { background: #ffffff; border: 1px solid #b8b8b8; padding: 3px; }
    .menu-pop button { background: transparent; border: none; box-shadow: none; padding: 6px 24px 6px 12px; }
    .menu-pop button:hover { background: #e5f3ff; }
    .menu-pop label { color: #111111; font-size: 13px; }
    ";
    if let Some(s) = gtk::gdk::Screen::default() {
        let p = gtk::CssProvider::new();
        let _ = p.load_from_data(css);
        gtk::StyleContext::add_provider_for_screen(&s, &p, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
    }
}

#[derive(Clone)]
struct Track { path: String, title: String, artist: String, album: String, track_no: u32, duration: f64, fmt: String }

fn probe(path: &str) -> Track {
    let name = Path::new(path).file_stem().and_then(|x| x.to_str()).unwrap_or("未知").to_string();
    let fmt = Path::new(path).extension().and_then(|x| x.to_str()).unwrap_or("?").to_ascii_uppercase();
    let mut t = Track { path: path.into(), title: name.clone(), artist: "未知艺术家".into(), album: "未知专辑".into(), track_no: 0, duration: 0.0, fmt };
    if let Ok(o) = Command::new("ffprobe").args(["-v", "quiet", "-print_format", "json", "-show_format", "-show_streams", path]).output() {
        if let Ok(v) = serde_json::from_slice::<Value>(&o.stdout) {
            if let Some(f) = v.get("format") {
                let tags = f.get("tags");
                let get = |k: &str| tags.and_then(|x| x.get(k)).or_else(|| tags.and_then(|x| x.get(k.to_ascii_uppercase()))).or_else(|| tags.and_then(|x| x.get(k.to_ascii_lowercase()))).and_then(|x| x.as_str()).map(|s| s.to_string());
                if let Some(x) = get("title") { t.title = x; }
                if let Some(x) = get("artist") { t.artist = x; }
                if let Some(x) = get("album") { t.album = x; }
                if let Some(x) = get("track") { t.track_no = x.split('/').next().and_then(|s| s.trim().parse().ok()).unwrap_or(0); }
                if let Some(s) = f.get("duration").and_then(|x| x.as_str()).and_then(|x| x.parse::<f64>().ok()) { t.duration = s; }
            }
        }
    }
    t
}

fn find_cover(path: &str) -> Option<String> {
    let dir = Path::new(path).parent()?;
    for n in ["cover.jpg", "cover.jpeg", "cover.png", "Cover.jpg", "folder.jpg", "Folder.jpg", "front.jpg", "album.jpg"] {
        let p = dir.join(n); if p.is_file() { return Some(p.to_string_lossy().to_string()); }
    }
    None
}

struct App {
    win: Window, list_box: GBox, tracks: RefCell<Vec<Track>>, tab: Cell<u8>, filter: Entry, filter_count: Label,
    nav_buttons: Vec<Button>, nav_counts: Vec<Label>,
    idx: Cell<isize>, selected: Cell<isize>, last_click: RefCell<(isize, Option<Instant>)>,
    child: RefCell<Option<Child>>, paused: Cell<bool>, play_start: RefCell<Option<(Instant, f64)>>, paused_pos: Cell<f64>,
    playbar: GBox, now_label: Label, time_label: Label, pbar: ProgressBar, btn_play_pause: Button,
    rows: RefCell<Vec<(usize, Button)>>,
}

impl App {
    fn add_paths(&self, paths: &[String]) {
        self.tracks.borrow_mut().retain(|t| fs::metadata(&t.path).is_ok());
        let mut tr = self.tracks.borrow_mut();
        for p in paths {
            let pb = PathBuf::from(p);
            if pb.is_dir() {
                let mut files = Vec::new();
                fn walk(dir: &Path, out: &mut Vec<PathBuf>, depth: u32) {
                    if depth > 4 { return; }
                    if let Ok(rd) = fs::read_dir(dir) {
                        for e in rd.flatten() {
                            let x = e.path();
                            if x.is_dir() { walk(&x, out, depth + 1); } else if x.is_file() && is_audio(&x) { out.push(x); }
                        }
                    }
                }
                walk(&pb, &mut files, 0); files.sort();
                for x in files { let s = x.to_string_lossy().to_string(); if !tr.iter().any(|t| t.path == s) { tr.push(probe(&s)); } }
            } else if pb.is_file() && is_audio(&pb) && !tr.iter().any(|t| t.path == *p) { tr.push(probe(p)); }
        }
        drop(tr);
        self.rebuild_playlist();
    }
    fn artist_count(&self) -> usize {
        let tr = self.tracks.borrow();
        let mut v: Vec<String> = tr.iter().filter(|t| t.artist != "未知艺术家").map(|t| t.artist.clone()).collect();
        v.sort(); v.dedup(); v.len()
    }
    fn rebuild_playlist(&self) {
        while let Some(ch) = self.list_box.children().first() { self.list_box.remove(ch); }
        self.rows.borrow_mut().clear();
        let filter = self.filter.text().trim().to_lowercase();
        let tab = self.tab.get();
        let all = self.tracks.borrow().clone();
        let mut matched: Vec<usize> = all.iter().enumerate().filter(|(_, t)| {
            let ok_tab = match tab { 0 | 2 => true, 1 => t.artist != "未知艺术家", 3 => t.album != "未知专辑", _ => true };
            let hay = format!("{} {} {} {}", t.title, t.artist, t.album, Path::new(&t.path).file_name().and_then(|x| x.to_str()).unwrap_or("")).to_lowercase();
            ok_tab && (filter.is_empty() || hay.contains(&filter))
        }).map(|(i, _)| i).collect();
        if tab == 1 { matched.sort_by(|&a, &b| all[a].artist.cmp(&all[b].artist)); }
        self.filter_count.set_text(&matched.len().to_string());
        // 同步左侧计数
        if let Some(l) = self.nav_counts.get(0) { l.set_text(&all.len().to_string()); }
        if let Some(l) = self.nav_counts.get(1) { l.set_text(&self.artist_count().to_string()); }
        if let Some(l) = self.nav_counts.get(2) { l.set_text(&all.iter().filter(|t| t.album != "未知专辑").count().to_string()); }
        if let Some(l) = self.nav_counts.get(3) { l.set_text("0"); }

        // 按专辑分组（保持首次出现顺序）
        let mut keys: Vec<(String, String)> = Vec::new();
        for &i in &matched {
            let k = (all[i].album.clone(), all[i].artist.clone());
            if !keys.contains(&k) { keys.push(k); }
        }
        for (album, artist) in keys {
            let group: Vec<usize> = matched.iter().copied().filter(|&i| all[i].album == album && all[i].artist == artist).collect();
            if group.is_empty() { continue; }
            // 绿色分组标题
            let gh = GBox::new(Orientation::Horizontal, 0); gh.style_context().add_class("group-head");
            let gl = Label::new(Some(&format!("{} | {}", album, artist))); gl.style_context().add_class("group-title"); gl.set_halign(Align::Start);
            gh.pack_start(&gl, false, false, 0);
            let line = GBox::new(Orientation::Horizontal, 0); line.style_context().add_class("group-line"); line.set_hexpand(true); line.set_valign(Align::Center); line.set_margin_start(6);
            gh.pack_start(&line, true, true, 0);
            self.list_box.pack_start(&gh, false, false, 0);
            let cover = find_cover(&all[group[0]].path);
            for (pos, &i) in group.iter().enumerate() {
                let t = &all[i];
                let btn = Button::new(); btn.set_relief(gtk::ReliefStyle::None); btn.style_context().add_class("track-row"); btn.set_focus_on_click(false);
                if self.selected.get() == i as isize { btn.style_context().add_class("sel"); }
                let row = GBox::new(Orientation::Horizontal, 0); row.set_size_request(-1, if pos == 0 { 140 } else { 50 });
                // 封面列
                let cover_box = GBox::new(Orientation::Vertical, 0); cover_box.set_size_request(150, -1); cover_box.set_halign(Align::Start);
                if pos == 0 {
                    let mut shown = false;
                    if let Some(ref cp) = cover {
                        if let Ok(pb) = gtk::gdk_pixbuf::Pixbuf::from_file_at_scale(cp, 136, 136, false) {
                            let img = Image::from_pixbuf(Some(&pb)); img.set_margin_start(8); img.set_margin_top(4); cover_box.pack_start(&img, false, false, 0); shown = true;
                        }
                    }
                    if !shown {
                        let ph = GBox::new(Orientation::Vertical, 0); ph.style_context().add_class("cover-ph"); ph.set_size_request(136, 136); ph.set_margin_start(8); ph.set_margin_top(4); cover_box.pack_start(&ph, false, false, 0);
                    }
                }
                row.pack_start(&cover_box, false, false, 0);
                // 状态列
                let status_box = GBox::new(Orientation::Horizontal, 0); status_box.set_size_request(62, -1); status_box.set_valign(Align::Center);
                let sq = GBox::new(Orientation::Vertical, 0); sq.style_context().add_class("status-sq"); sq.set_size_request(28, 28); sq.set_halign(Align::Center); sq.set_valign(Align::Center); status_box.pack_start(&sq, true, true, 0);
                row.pack_start(&status_box, false, false, 0);
                // # 列
                let num = if t.track_no > 0 { t.track_no.to_string() } else { (i + 1).to_string() };
                let nl = Label::new(Some(&num)); nl.style_context().add_class("track-sub"); nl.set_size_request(34, -1); nl.set_halign(Align::Center); nl.set_valign(Align::Center);
                row.pack_start(&nl, false, false, 0);
                // 标题列
                let tl = Label::new(Some(&t.title)); tl.style_context().add_class("track-title"); tl.set_halign(Align::Start); tl.set_xalign(0.0); tl.set_ellipsize(gtk::pango::EllipsizeMode::End); tl.set_hexpand(true); tl.set_valign(Align::Center); tl.set_margin_start(8);
                row.pack_start(&tl, true, true, 0);
                // 艺术家列
                let al = Label::new(Some(&t.artist)); al.style_context().add_class("track-sub"); al.set_size_request(130, -1); al.set_halign(Align::Start); al.set_xalign(0.0); al.set_ellipsize(gtk::pango::EllipsizeMode::End); al.set_valign(Align::Center);
                row.pack_end(&al, false, false, 0);
                btn.add(&row);
                // 行点击由 ROW_CLICK 静态回调分发到当前 App
                attach_row(&btn, i);
                self.list_box.pack_start(&btn, false, false, 0);
                self.rows.borrow_mut().push((i, btn));
            }
        }
        // 同步左侧按钮选中态
        for (i, b) in self.nav_buttons.iter().enumerate() {
            let c = b.style_context(); if i as u8 == tab { c.add_class("sel"); } else { c.remove_class("sel"); }
        }
        self.list_box.show_all();
    }
    fn handle_click(&self, i: usize) {
        let now = Instant::now();
        let mut lc = self.last_click.borrow_mut();
        let dbl = lc.0 == i as isize && lc.1.map(|t| now.duration_since(t) < Duration::from_millis(420)).unwrap_or(false);
        *lc = (i as isize, Some(now));
        if dbl { drop(lc); self.play_index(i as isize); return; }
        self.selected.set(i as isize);
        for (idx, b) in self.rows.borrow().iter() {
            if *idx == i { b.style_context().add_class("sel"); } else { b.style_context().remove_class("sel"); }
        }
    }
    fn stop_child(&self) { if let Some(mut c) = self.child.borrow_mut().take() { let _ = c.kill(); let _ = c.wait(); } self.paused.set(false); self.play_start.replace(None); self.paused_pos.set(0.0); }
    fn play_index(&self, i: isize) {
        let tracks = self.tracks.borrow().clone(); if tracks.is_empty() { return; }
        let i = if i < 0 { 0 } else if i as usize >= tracks.len() { 0 } else { i };
        self.idx.set(i); self.selected.set(i);
        for (idx, b) in self.rows.borrow().iter() { if *idx == i as usize { b.style_context().add_class("sel"); } else { b.style_context().remove_class("sel"); } }
        let t = tracks[i as usize].clone(); self.stop_child();
        self.now_label.set_text(&format!("{} — {}", t.artist, t.title));
        self.time_label.set_text(&format!("0:00 / {}", human_time(t.duration)));
        self.pbar.set_fraction(0.0);
        let mut cmd = Command::new("ffplay"); cmd.args(["-nodisp", "-autoexit", "-loglevel", "error", "-window_title", "foobar2000-plus-native"]).arg(&t.path).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).process_group(0);
        match cmd.spawn() {
            Ok(c) => { *self.child.borrow_mut() = Some(c); self.play_start.replace(Some((Instant::now(), t.duration))); self.paused.set(false); self.paused_pos.set(0.0); self.playbar.set_no_show_all(false); self.playbar.show_all(); self.btn_play_pause.set_label("⏸"); }
            Err(e) => { self.now_label.set_text(&format!("无法启动 ffplay（需要 ffmpeg）：{}", e)); self.playbar.set_no_show_all(false); self.playbar.show_all(); }
        }
    }
    fn selected_track(&self) -> Option<(usize, Track)> {
        let i = self.selected.get(); if i < 0 { return None; }
        self.tracks.borrow().get(i as usize).cloned().map(|t| (i as usize, t))
    }
}

// 静态行点击回调注册表：保持 rebuild 的简单性，不把 Rc<App> 强行转换为裸指针。
thread_local! { static ROW_CLICK: RefCell<Option<Rc<dyn Fn(usize)>>> = const { RefCell::new(None) }; }
fn attach_row(btn: &Button, i: usize) {
    btn.connect_clicked(move |_| { ROW_CLICK.with(|f| { if let Some(cb) = f.borrow().as_ref() { cb(i); } }); });
}

fn popover_menu(btn: &Button, items: Vec<(&'static str, Box<dyn Fn() + 'static>)>) {
    let pop = Popover::new(Some(btn));
    pop.style_context().add_class("menu-pop");
    let v = GBox::new(Orientation::Vertical, 0);
    for (label, f) in items {
        let b = Button::with_label(label); b.set_halign(Align::Fill);
        let pop2 = pop.clone(); b.connect_clicked(move |_| { pop2.popdown(); f(); });
        v.pack_start(&b, false, false, 0);
    }
    v.show_all(); pop.add(&v);
    let p2 = pop.clone(); let btn_w = btn.clone(); let btn_c = btn_w.clone();
    btn_w.connect_clicked(move |_| { p2.set_relative_to(Some(&btn_c)); p2.popup(); });
}

fn dlg_button(label: &str, cls: &str) -> Button { let b = Button::with_label(label); b.style_context().add_class(cls); b }

fn read_tag_field(path: &str, key: &str) -> String {
    if let Ok(o) = Command::new("ffprobe").args(["-v", "quiet", "-print_format", "json", "-show_format", path]).output() {
        if let Ok(v) = serde_json::from_slice::<Value>(&o.stdout) {
            if let Some(tags) = v.pointer("/format/tags") {
                return tags.get(key).or_else(|| tags.get(&key.to_ascii_uppercase())).or_else(|| tags.get(&key.to_ascii_lowercase())).and_then(|x| x.as_str()).unwrap_or("").to_string();
            }
        }
    }
    String::new()
}

fn open_tag_dialog(a: &Rc<App>) {
    let Some((idx0, t)) = a.selected_track() else { let d = gtk::MessageDialog::new(Some(&a.win), DialogFlags::MODAL, gtk::MessageType::Info, gtk::ButtonsType::Ok, "请先在播放列表中选择一首曲目。"); d.run(); d.close(); return; };
    let dlg = Dialog::with_buttons(Some("标签编辑 — foobar2000"), Some(&a.win), DialogFlags::MODAL, &[("关闭", ResponseType::Close)]);
    dlg.set_default_size(620, 620);
    let area = dlg.content_area(); area.set_border_width(12);
    let title = Label::new(Some(&format!("{}  ({})", Path::new(&t.path).file_name().and_then(|x| x.to_str()).unwrap_or(""), t.fmt))); title.style_context().add_class("dlg-title"); title.set_halign(Align::Start); area.pack_start(&title, false, false, 6);
    let grid = gtk::Grid::new(); grid.set_column_spacing(12); grid.set_row_spacing(8);
    let names = ["标题 Title", "艺术家 Artist", "专辑 Album", "流派 Genre", "年份 Date", "音轨 Track", "备注 Comment"];
    let keys = ["title", "artist", "album", "genre", "date", "track", "comment"];
    let mut entries = Vec::new();
    for (i, (n, k)) in names.iter().zip(keys.iter()).enumerate() {
        let l = Label::new(Some(n)); l.set_halign(Align::Start); let e = Entry::new(); e.set_hexpand(true); e.set_text(&read_tag_field(&t.path, k));
        grid.attach(&l, 0, i as i32, 1, 1); grid.attach(&e, 1, i as i32, 1, 1); entries.push(e);
    }
    area.pack_start(&grid, false, false, 4);
    let btns = GBox::new(Orientation::Horizontal, 8); let b_read = dlg_button("重新读取", "dlg-btn"); let b_write = dlg_button("写入标签（无损重封装）", "accent-btn");
    btns.pack_start(&b_read, false, false, 0); btns.pack_start(&b_write, false, false, 0); area.pack_start(&btns, false, false, 6);
    let log = TextView::new(); log.set_editable(false); log.set_monospace(true); log.set_wrap_mode(WrapMode::Char);
    let sw = ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>); sw.set_policy(PolicyType::Automatic, PolicyType::Automatic); sw.add(&log); sw.set_vexpand(true); area.pack_start(&sw, true, true, 4);
    let es = entries.clone(); let tv = log.clone(); let tpath = t.path.clone();
    b_read.connect_clicked(move |_| { for (e, k) in es.iter().zip(keys.iter()) { e.set_text(&read_tag_field(&tpath, k)); } let b = tv.buffer().unwrap(); b.set_text("已从文件重新读取标签。\n"); });
    let a3 = a.clone(); let es2 = entries.clone(); let tv2 = log.clone(); let tp = t.path.clone(); let idx_save = idx0;
    b_write.connect_clicked(move |_| {
        let p = PathBuf::from(&tp); let ext = p.extension().and_then(|x| x.to_str()).unwrap_or("tmp");
        let tmp = p.parent().unwrap_or(Path::new(".")).join(format!(".{}.tagtmp.{}", p.file_stem().and_then(|x| x.to_str()).unwrap_or("track"), ext));
        let mut cmd = Command::new("ffmpeg"); cmd.args(["-y", "-v", "error", "-i"]).arg(&p).args(["-map", "0", "-c", "copy"]);
        for (e, k) in es2.iter().zip(keys.iter()) { let v = e.text().trim().to_string(); if !v.is_empty() { cmd.args(["-metadata", &format!("{}={}", k, v)]); } }
        cmd.arg(&tmp);
        match cmd.output() {
            Ok(o) if o.status.success() => {
                match fs::rename(&tmp, &p) {
                    Ok(_) => { let nt = probe(&tp); if let Some(slot) = a3.tracks.borrow_mut().get_mut(idx_save) { *slot = nt; } a3.rebuild_playlist(); tv2.buffer().unwrap().set_text("✔ 标签已写入并刷新播放列表。\n"); }
                    Err(e) => { let _ = fs::remove_file(&tmp); tv2.buffer().unwrap().set_text(&format!("替换原文件失败：{e}\n")); }
                }
            }
            Ok(o) => { let _ = fs::remove_file(&tmp); tv2.buffer().unwrap().set_text(&format!("写入失败：{}\n", String::from_utf8_lossy(&o.stderr))); }
            Err(e) => { tv2.buffer().unwrap().set_text(&format!("无法运行 ffmpeg：{e}\n")); }
        }
    });
    dlg.show_all(); dlg.run(); dlg.close();
}

fn open_convert_dialog(a: &Rc<App>) {
    let dlg = Dialog::with_buttons(Some("格式转换 — foobar2000"), Some(&a.win), DialogFlags::MODAL, &[("关闭", ResponseType::Close)]);
    dlg.set_default_size(700, 560);
    let area = dlg.content_area(); area.set_border_width(12);
    let title = Label::new(Some("转换器（ffmpeg 编码引擎）")); title.style_context().add_class("dlg-title"); title.set_halign(Align::Start); area.pack_start(&title, false, false, 6);
    let row = GBox::new(Orientation::Horizontal, 8);
    let cfmt = ComboBoxText::new(); for (id, t) in [("flac","FLAC 无损"),("mp3","MP3"),("wav","WAV PCM 16bit"),("ogg","OGG Vorbis"),("opus","Opus"),("aac","AAC M4A")] { cfmt.append(Some(id), t); } cfmt.set_active_id(Some("flac"));
    let cq = ComboBoxText::new(); for (id, t) in [("128k","128 kbps"),("192k","192 kbps"),("256k","256 kbps"),("320k","320 kbps"),("q6","Vorbis q6"),("q8","Vorbis q8")] { cq.append(Some(id), t); } cq.set_active_id(Some("320k"));
    let dir = Entry::new(); dir.set_hexpand(true); dir.set_placeholder_text(Some("输出目录（留空=源文件同目录）")); let bdir = dlg_button("浏览…", "dlg-btn");
    let bstart = dlg_button("开始转换选中项", "accent-btn");
    row.pack_start(&cfmt, false, false, 0); row.pack_start(&cq, false, false, 0); row.pack_start(&dir, true, true, 0); row.pack_start(&bdir, false, false, 0); row.pack_start(&bstart, false, false, 0);
    area.pack_start(&row, false, false, 4);
    let pbar = ProgressBar::new(); pbar.set_show_text(true); pbar.set_text(Some("等待转换")); area.pack_start(&pbar, false, false, 4);
    let log = TextView::new(); log.set_editable(false); log.set_monospace(true);
    let sw = ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>); sw.add(&log); sw.set_vexpand(true); area.pack_start(&sw, true, true, 4);
    let a1 = a.clone(); let dir1 = dir.clone();
    bdir.connect_clicked(move |_| { let d = FileChooserDialog::new(Some("选择输出目录"), Some(&a1.win), FileChooserAction::SelectFolder); d.add_buttons(&[("取消", ResponseType::Cancel), ("选择", ResponseType::Accept)]); if d.run() == ResponseType::Accept { if let Some(p) = d.filename() { dir1.set_text(&p.to_string_lossy()); } } d.close(); });
    let a2 = a.clone(); let fmt1 = cfmt.clone(); let q1 = cq.clone(); let dir2 = dir.clone(); let bar2 = pbar.clone(); let log2 = log.clone();
    bstart.connect_clicked(move |_| {
        let sel = a2.selected_track().map(|(_, t)| t.path.clone());
        let list: Vec<Track> = if let Some(sp) = sel { a2.tracks.borrow().iter().filter(|t| t.path == sp).cloned().collect() } else { a2.tracks.borrow().clone() };
        if list.is_empty() { log2.buffer().unwrap().set_text("播放列表为空。\n"); return; }
        let fmt = fmt1.active_id().map(|s| s.to_string()).unwrap_or_else(|| "flac".into());
        let q = q1.active_id().map(|s| s.to_string()).unwrap_or_else(|| "320k".into());
        let outdir = dir2.text().trim().to_string();
        let (tx, rx) = mpsc::channel::<String>(); let total = list.len();
        log2.buffer().unwrap().set_text(&format!("开始转换 {} 个文件 → {}（{}）\n", total, fmt.to_uppercase(), q));
        std::thread::spawn(move || {
            let mut okc = 0usize;
            for (i, t) in list.iter().enumerate() {
                let p = PathBuf::from(&t.path); let stem = p.file_stem().unwrap_or_default().to_string_lossy();
                let out_ext = match fmt.as_str() { "aac" => "m4a", "ogg" => "ogg", "opus" => "opus", x => x };
                let d = if outdir.is_empty() { p.parent().unwrap_or(Path::new(".")).to_path_buf() } else { PathBuf::from(&outdir) };
                let _ = fs::create_dir_all(&d); let mut out = d.join(format!("{}.{}", stem, out_ext));
                if out == p || out.exists() { let mut n = 1u32; loop { let cand = d.join(if n == 1 { format!("{} (converted).{}", stem, out_ext) } else { format!("{} (converted {}).{}", stem, n, out_ext) }); if cand != p && !cand.exists() { out = cand; break; } n += 1; } }
                let mut cmd = Command::new("ffmpeg"); cmd.args(["-y", "-v", "error", "-i"]).arg(&p).arg("-vn");
                match fmt.as_str() {
                    "flac" => { cmd.args(["-c:a", "flac", "-compression_level", "5"]); },
                    "wav" => { cmd.args(["-c:a", "pcm_s16le"]); },
                    "mp3" => { cmd.args(["-c:a", "libmp3lame", "-b:a", &q]); },
                    "ogg" => { cmd.args(["-c:a", "libvorbis", "-q:a", if q.starts_with('q') { &q[1..] } else { "6" }]); },
                    "opus" => { cmd.args(["-c:a", "libopus", "-b:a", if q.ends_with('k') { &q } else { "192k" }]); },
                    _ => { cmd.args(["-c:a", "aac", "-b:a", if q.ends_with('k') { &q } else { "256k" }]); }
                }
                cmd.arg(&out);
                let _ = tx.send(format!("[{}/{}] {} → {}", i + 1, total, p.file_name().unwrap_or_default().to_string_lossy(), out.display()));
                match cmd.output() {
                    Ok(o) if o.status.success() => { okc += 1; let _ = tx.send("    ✔ 完成".into()); },
                    Ok(o) => { let _ = tx.send(format!("    ✘ 失败：{}", String::from_utf8_lossy(&o.stderr))); },
                    Err(e) => { let _ = tx.send(format!("    ✘ 无法启动 ffmpeg：{}", e)); }
                }
                let _ = tx.send(format!("__P__{:.3}", (i + 1) as f64 / total as f64));
            }
            let _ = tx.send(format!("__DONE__✔ 转换结束：成功 {}/{}", okc, total));
        });
        let bar3 = bar2.clone(); let log3 = log2.clone();
        gtk::glib::timeout_add_local(Duration::from_millis(80), move || {
            while let Ok(m) = rx.try_recv() {
                if let Some(p) = m.strip_prefix("__P__") { if let Ok(v) = p.parse::<f64>() { bar3.set_fraction(v); bar3.set_text(Some(&format!("转换中 {:.0}%", v * 100.0))); } }
                else if let Some(d) = m.strip_prefix("__DONE__") { bar3.set_fraction(1.0); bar3.set_text(Some("转换完成")); let b = log3.buffer().unwrap(); b.insert(&mut b.end_iter(), &format!("{d}\n")); return gtk::glib::ControlFlow::Break; }
                else { let b = log3.buffer().unwrap(); b.insert(&mut b.end_iter(), &format!("{m}\n")); }
            }
            gtk::glib::ControlFlow::Continue
        });
    });
    dlg.show_all(); dlg.run(); dlg.close();
}

fn open_analysis_dialog(a: &Rc<App>) {
    let Some((_, t)) = a.selected_track() else { let d = gtk::MessageDialog::new(Some(&a.win), DialogFlags::MODAL, gtk::MessageType::Info, gtk::ButtonsType::Ok, "请先在播放列表中选择一首曲目。"); d.run(); d.close(); return; };
    let dlg = Dialog::with_buttons(Some("音频分析 — foobar2000"), Some(&a.win), DialogFlags::MODAL, &[("关闭", ResponseType::Close)]);
    dlg.set_default_size(760, 540);
    let area = dlg.content_area(); area.set_border_width(12);
    let row = GBox::new(Orientation::Horizontal, 8); let title = Label::new(Some(&format!("{}", Path::new(&t.path).file_name().and_then(|x| x.to_str()).unwrap_or("")))); title.style_context().add_class("dlg-title"); title.set_halign(Align::Start);
    let bgo = dlg_button("分析 EBU R128 响度与完整信息", "accent-btn"); row.pack_start(&title, true, true, 0); row.pack_start(&bgo, false, false, 0); area.pack_start(&row, false, false, 6);
    let log = TextView::new(); log.set_editable(false); log.set_monospace(true); log.set_wrap_mode(WrapMode::Char);
    let sw = ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>); sw.add(&log); sw.set_vexpand(true); area.pack_start(&sw, true, true, 4);
    let path = t.path.clone(); let log2 = log.clone();
    bgo.connect_clicked(move |_| {
        log2.buffer().unwrap().set_text("正在分析（需要完整解码一次）…\n");
        let path = path.clone(); let (tx, rx) = mpsc::channel::<String>();
        std::thread::spawn(move || {
            let probe_txt = Command::new("ffprobe").args(["-hide_banner", "-v", "error", "-show_format", "-show_streams", &path]).output().map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default();
            let out = Command::new("ffmpeg").args(["-hide_banner", "-nostats", "-i", &path, "-af", "loudnorm=I=-16:TP=-1.5:LRA=11:print_format=json", "-f", "null", "-"]).output();
            let err = out.map(|o| String::from_utf8_lossy(&o.stderr).to_string()).unwrap_or_default();
            let mut report = String::from("════════ 响度分析（EBU R128 / loudnorm 目标 -16 LUFS）════════\n");
            if let Some(i) = err.rfind("\"input_i\"") {
                let tail = &err[i.saturating_sub(2)..];
                let iend = tail.rfind('}').map(|x| x + 1).unwrap_or(tail.len());
                let js = format!("{{{}}}", tail[..iend].trim_start_matches('{').trim_end_matches('}'));
                if let Ok(v) = serde_json::from_str::<Value>(&js) {
                    for (label, key, unit) in [("综合响度 Integrated", "input_i", "LUFS"), ("响度范围 LRA", "input_lra", "LU"), ("真峰值 True Peak", "input_tp", "dBTP"), ("阈值", "input_thresh", "LUFS")] {
                        if let Some(x) = v.get(key) { report.push_str(&format!("  {}：{} {}\n", label, x.as_str().unwrap_or("?"), unit)); }
                    }
                }
            }
            report.push_str("\n════════ ffprobe 详细信息 ════════\n"); report.push_str(&probe_txt);
            let _ = tx.send(report);
        });
        let log3 = log2.clone();
        gtk::glib::timeout_add_local(Duration::from_millis(100), move || { if let Ok(r) = rx.try_recv() { log3.buffer().unwrap().set_text(&r); return gtk::glib::ControlFlow::Break; } gtk::glib::ControlFlow::Continue });
    });
    dlg.show_all(); dlg.run(); dlg.close();
}

fn open_prefs_dialog(a: &Rc<App>) {
    let dlg = Dialog::with_buttons(Some("首选项 — foobar2000"), Some(&a.win), DialogFlags::MODAL, &[("确定", ResponseType::Ok)]);
    dlg.set_default_size(560, 420);
    let area = dlg.content_area(); area.set_border_width(16);
    let title = Label::new(Some("显示 / 媒体库 / 播放")); title.style_context().add_class("dlg-title"); title.set_halign(Align::Start); area.pack_start(&title, false, false, 8);
    let note = Label::new(Some("界面风格：官方 foobar2000 v2.25.10 汉化版 · foobox8 浅色布局（本地原生 GTK3 重做）\n\n播放引擎：ffplay（SIGSTOP/SIGCONT 暂停）\n元数据/探测：ffprobe\n格式转换与响度分析：ffmpeg（FLAC/MP3/WAV/OGG/Opus/AAC；EBU R128）\n\n本版本不加载 Windows 专用组件（ASIO/DSD processor/在线歌词等），也不伪造上述能力。\n支持格式：MP3/FLAC/WAV/APE/OGG/OPUS/AAC/M4A/WMA/DSF/AIFF/TAK/TTA 等（取决于本机 ffmpeg）。"));
    note.set_halign(Align::Start); note.set_xalign(0.0); note.set_line_wrap(true); note.set_max_width_chars(70); area.pack_start(&note, true, true, 0);
    dlg.show_all(); dlg.run(); dlg.close();
}

fn top_menu_button(hb: &HeaderBar, label: &str, items: Vec<(&'static str, Box<dyn Fn() + 'static>)>) {
    let b = Button::with_label(label); b.set_relief(gtk::ReliefStyle::None); b.style_context().add_class("topmenu"); b.set_focus_on_click(false);
    popover_menu(&b, items); hb.pack_start(&b);
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--version") { println!("foobar2000-plus-native {} (Rust GTK3 UI styled after foobar2000 2.25.10 / foobox8 light)", VERSION); return; }
    if gtk::init().is_err() { eprintln!("failed to init GTK3"); std::process::exit(1); }
    apply_css();
    let win = Window::new(gtk::WindowType::Toplevel); win.set_title("foobar2000 v2.25.10"); win.set_default_size(1220, 760); win.set_position(gtk::WindowPosition::Center);

    let hb = HeaderBar::new(); hb.set_show_close_button(true); hb.set_decoration_layout(Some(":minimize,maximize,close"));
    let icon_path = asset_path("icon.png");
    if let Ok(pb) = gtk::gdk_pixbuf::Pixbuf::from_file_at_scale(&icon_path, 28, 28, true) { let img = Image::from_pixbuf(Some(&pb)); img.set_margin_end(2); hb.pack_start(&img); }
    // 菜单按钮在 App 创建后填充
    let menu_btns: Rc<RefCell<Vec<(String, Button)>>> = Rc::new(RefCell::new(Vec::new()));
    for label in ["文件", "编辑", "视图", "播放", "媒体库", "帮助"] {
        let b = Button::with_label(label); b.set_relief(gtk::ReliefStyle::None); b.style_context().add_class("topmenu"); b.set_focus_on_click(false);
        hb.pack_start(&b); menu_btns.borrow_mut().push((label.to_string(), b));
    }
    let brand = Label::new(Some("foobar2000 v2.25.10")); brand.style_context().add_class("top-title"); brand.set_halign(Align::Start); brand.set_xalign(0.0);
    hb.set_custom_title(Some(&brand));
    win.set_titlebar(Some(&hb));
    win.set_title("foobar2000 v2.25.10");

    let root = GBox::new(Orientation::Vertical, 0);
    let body = GBox::new(Orientation::Horizontal, 0);
    // 左侧栏
    let side = GBox::new(Orientation::Vertical, 0); side.style_context().add_class("side"); side.set_size_request(310, -1);
    let sh = GBox::new(Orientation::Horizontal, 6); sh.style_context().add_class("side-head"); let shl = Label::new(Some("▢  搜索媒体库")); shl.set_halign(Align::Start); sh.pack_start(&shl, false, false, 0); side.pack_start(&sh, false, false, 0);
    let frow = GBox::new(Orientation::Horizontal, 6); frow.style_context().add_class("filter-row");
    let filter = Entry::new(); filter.style_context().add_class("filter-entry"); filter.set_placeholder_text(Some("过滤")); filter.set_hexpand(true); filter.set_width_chars(14);
    let fcount = Label::new(Some("0")); fcount.style_context().add_class("filter-count"); frow.pack_start(&filter, true, true, 0); frow.pack_start(&fcount, false, false, 0); side.pack_start(&frow, false, false, 0);
    let mut nav_buttons = Vec::new(); let mut nav_counts = Vec::new();
    for (i, (name, bold)) in [("默认列表", false), ("艺术家", true), ("综合", true), ("其他", true)].iter().enumerate() {
        let b = Button::new(); b.set_relief(gtk::ReliefStyle::None); b.style_context().add_class("nav-tab"); b.set_focus_on_click(false);
        let row = GBox::new(Orientation::Horizontal, 4); row.set_border_width(0);
        let nl = Label::new(Some(name)); nl.style_context().add_class("nav-name"); if *bold { nl.style_context().add_class("bold"); } nl.set_halign(Align::Start); nl.set_hexpand(true);
        let cl = Label::new(Some("0")); cl.style_context().add_class("nav-count"); cl.set_halign(Align::End);
        row.pack_start(&nl, true, true, 0); row.pack_start(&cl, false, false, 0); b.add(&row);
        side.pack_start(&b, false, false, 0); nav_buttons.push(b); nav_counts.push(cl);
        let _ = i;
    }
    body.set_vexpand(true);
    side.set_vexpand(true); side.set_hexpand(false);
    body.pack_start(&side, false, false, 0);
    // 右侧播放列表
    let right = GBox::new(Orientation::Vertical, 0); right.set_hexpand(true); right.set_vexpand(true);
    let head = GBox::new(Orientation::Horizontal, 0); head.style_context().add_class("list-head"); head.set_size_request(-1, 42);
    for (t, w, exp) in [("封面", 150, false), ("状态", 62, false), ("#", 34, false), ("标题", 290, true), ("艺术家", 145, false)] {
        let l = Label::new(Some(t)); l.style_context().add_class("list-head-label"); l.set_size_request(w, 42); l.set_hexpand(exp); if exp { l.set_halign(Align::Fill); l.set_xalign(0.0); l.set_margin_start(8); } else { l.set_halign(Align::Start); l.set_xalign(0.5); } l.set_valign(Align::Center); head.pack_start(&l, exp, exp, 0);
    }
    right.pack_start(&head, false, false, 0);
    let list_scroll = ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>); list_scroll.set_policy(PolicyType::Automatic, PolicyType::Automatic);
    let list_box = GBox::new(Orientation::Vertical, 0); list_box.style_context().add_class("list-area");
    list_scroll.add(&list_box); right.pack_start(&list_scroll, true, true, 0);
    body.pack_start(&right, true, true, 0);
    root.pack_start(&body, true, true, 0);

    // 底部播放控制栏（未播放时隐藏，保持官方空白播放列表外观）
    let playbar = GBox::new(Orientation::Horizontal, 6); playbar.style_context().add_class("playbar"); playbar.set_no_show_all(true);
    let btn_prev = Button::with_label("⏮"); let btn_play_pause = Button::with_label("▶"); let btn_stop = Button::with_label("⏹"); let btn_next = Button::with_label("⏭");
    for b in [&btn_prev, &btn_play_pause, &btn_stop, &btn_next] { b.set_relief(gtk::ReliefStyle::None); b.style_context().add_class("pb"); b.set_focus_on_click(false); playbar.pack_start(b, false, false, 0); }
    let now_label = Label::new(Some("")); now_label.style_context().add_class("now"); now_label.set_halign(Align::Start); now_label.set_xalign(0.0); now_label.set_ellipsize(gtk::pango::EllipsizeMode::End); now_label.set_hexpand(true); playbar.pack_start(&now_label, true, true, 6);
    let time_label = Label::new(Some("")); time_label.style_context().add_class("now-time"); playbar.pack_start(&time_label, false, false, 4);
    let pbar = ProgressBar::new(); pbar.set_size_request(160, 8); pbar.set_valign(Align::Center); playbar.pack_start(&pbar, false, false, 4);
    root.pack_start(&playbar, false, false, 0);
    win.add(&root);

    let app = Rc::new(App {
        win: win.clone(), list_box: list_box.clone(), tracks: RefCell::new(Vec::new()), tab: Cell::new(0),
        filter: filter.clone(), filter_count: fcount.clone(), nav_buttons: nav_buttons.clone(), nav_counts: nav_counts.clone(),
        idx: Cell::new(-1), selected: Cell::new(-1), last_click: RefCell::new((-1, None)),
        child: RefCell::new(None), paused: Cell::new(false), play_start: RefCell::new(None), paused_pos: Cell::new(0.0),
        playbar: playbar.clone(), now_label: now_label.clone(), time_label: time_label.clone(), pbar: pbar.clone(), btn_play_pause: btn_play_pause.clone(), rows: RefCell::new(Vec::new()),
    });
    ROW_CLICK.with(|f| { let a = app.clone(); *f.borrow_mut() = Some(Rc::new(move |i: usize| a.handle_click(i))); });

    // 过滤器
    { let a = app.clone(); filter.connect_changed(move |_| a.rebuild_playlist()); }
    // 左侧标签点击
    for (i, b) in nav_buttons.iter().enumerate() {
        let a = app.clone();
        b.connect_clicked(move |_| { a.tab.set(i as u8); a.rebuild_playlist(); });
    }

    // 添加文件/文件夹
    let do_add: Rc<dyn Fn(bool)> = { let a = app.clone(); Rc::new(move |folder: bool| {
        if folder {
            let d = FileChooserDialog::new(Some("添加文件夹"), Some(&a.win), FileChooserAction::SelectFolder); d.add_buttons(&[("取消", ResponseType::Cancel), ("添加", ResponseType::Accept)]);
            if d.run() == ResponseType::Accept { if let Some(p) = d.filename() { a.add_paths(&[p.to_string_lossy().to_string()]); } } d.close();
        } else {
            let d = FileChooserDialog::new(Some("添加音频文件"), Some(&a.win), FileChooserAction::Open); d.add_buttons(&[("取消", ResponseType::Cancel), ("添加", ResponseType::Accept)]); d.set_select_multiple(true);
            let f = FileFilter::new(); f.set_name(Some("音频文件")); for e in EXTS { f.add_pattern(&format!("*.{}", e)); f.add_pattern(&format!("*.{}", e.to_ascii_uppercase())); } d.add_filter(f);
            let fa = FileFilter::new(); fa.set_name(Some("所有文件")); fa.add_pattern("*"); d.add_filter(fa);
            if d.run() == ResponseType::Accept { a.add_paths(&d.filenames().iter().map(|p| p.to_string_lossy().to_string()).collect::<Vec<_>>()); } d.close();
        }
    }) };

    // 菜单内容
    let menus = menu_btns.borrow().clone();
    for (label, b) in menus {
        match label.as_str() {
            "文件" => { let f1 = do_add.clone(); let f2 = do_add.clone(); let a1 = app.clone(); let a2 = app.clone(); let a3 = app.clone();
                popover_menu(&b, vec![
                    ("添加文件…", Box::new(move || f1(false))),
                    ("添加文件夹…", Box::new(move || f2(true))),
                    ("清空播放列表", Box::new(move || { a1.stop_child(); a1.tracks.borrow_mut().clear(); a1.selected.set(-1); a1.idx.set(-1); a1.playbar.set_visible(false); a1.rebuild_playlist(); })),
                    ("格式转换…", Box::new(move || open_convert_dialog(&a2))),
                    ("退出", Box::new(move || a3.win.close())),
                ]); }
            "编辑" => { let a1 = app.clone(); let a2 = app.clone();
                popover_menu(&b, vec![("标签编辑…", Box::new(move || open_tag_dialog(&a1))), ("首选项…", Box::new(move || open_prefs_dialog(&a2)))]); }
            "视图" => { let a1 = app.clone(); let a2 = app.clone();
                popover_menu(&b, vec![("音频分析（EBU R128）…", Box::new(move || open_analysis_dialog(&a1))), ("显示播放控制栏", Box::new(move || { a2.playbar.set_no_show_all(false); a2.playbar.show_all(); }))]); }
            "播放" => { let a1 = app.clone(); let a2 = app.clone(); let a3 = app.clone(); let a4 = app.clone(); let a5 = app.clone();
                popover_menu(&b, vec![
                    ("播放选中项", Box::new(move || { let i = a1.selected.get(); a1.play_index(if i >= 0 { i } else { 0 }); })),
                    ("暂停 / 继续", Box::new(move || { if let Some(pid) = a2.child.borrow().as_ref().map(|c| c.id() as i32) { let sig = if a2.paused.get() { libc::SIGCONT } else { libc::SIGSTOP }; unsafe { libc::kill(pid, sig); } a2.paused.set(!a2.paused.get()); if a2.paused.get() { let pos = a2.play_start.borrow().as_ref().map(|(st, _)| st.elapsed().as_secs_f64()); if let Some(pos) = pos { a2.paused_pos.set(pos); } } else { let dur = a2.play_start.borrow().as_ref().map(|(_, d)| *d); if let Some(dur) = dur { let p = a2.paused_pos.get(); a2.play_start.replace(Some((Instant::now() - Duration::from_secs_f64(p), dur))); } } a2.btn_play_pause.set_label(if a2.paused.get() { "▶" } else { "⏸" }); } })),
                    ("停止", Box::new(move || { a3.stop_child(); a3.pbar.set_fraction(0.0); a3.time_label.set_text(""); a3.btn_play_pause.set_label("▶"); })),
                    ("上一首", Box::new(move || a4.play_index(a4.idx.get() - 1))),
                    ("下一首", Box::new(move || a5.play_index(a5.idx.get() + 1))),
                ]); }
            "媒体库" => { let a1 = app.clone(); let a2 = app.clone();
                popover_menu(&b, vec![("重新加载播放列表标签", Box::new(move || { let ps: Vec<String> = a1.tracks.borrow().iter().map(|t| t.path.clone()).collect(); a1.tracks.borrow_mut().clear(); a1.add_paths(&ps); })), ("音频分析（EBU R128）…", Box::new(move || open_analysis_dialog(&a2)))]); }
            _ => { let a1 = app.clone(); let a2 = app.clone();
                popover_menu(&b, vec![("首选项…", Box::new(move || open_prefs_dialog(&a1))), ("关于 foobar2000 Plus", Box::new(move || { let d = gtk::MessageDialog::new(Some(&a2.win), DialogFlags::MODAL, gtk::MessageType::Info, gtk::ButtonsType::Ok, &format!("foobar2000 Plus Linux 原生版 {}\n\n界面按官方 foobar2000 v2.25.10 汉化版（foobox8 浅色布局）重做。\n纯 Rust + GTK3；播放调用 ffplay，标签/转换/分析调用 ffmpeg/ffprobe。\n无 Electron、WebView、Python。\n\nASIO、DSD Processor、在线歌词等 Windows 专用组件未接入。", VERSION)); d.set_title("关于 foobar2000 Plus"); d.run(); d.close(); }))]); }
        }
    }

    // 播放控制栏事件
    { let a = app.clone(); btn_prev.connect_clicked(move |_| a.play_index(a.idx.get() - 1)); }
    { let a = app.clone(); btn_next.connect_clicked(move |_| a.play_index(a.idx.get() + 1)); }
    { let a = app.clone(); btn_stop.connect_clicked(move |_| { a.stop_child(); a.pbar.set_fraction(0.0); a.time_label.set_text(""); a.btn_play_pause.set_label("▶"); a.playbar.set_visible(false); }); }
    { let a = app.clone(); btn_play_pause.connect_clicked(move |_| {
        if a.child.borrow().is_none() { let i = a.selected.get(); a.play_index(if i >= 0 { i } else { 0 }); return; }
        if let Some(pid) = a.child.borrow().as_ref().map(|c| c.id() as i32) {
            let sig = if a.paused.get() { libc::SIGCONT } else { libc::SIGSTOP }; unsafe { libc::kill(pid, sig); }
            a.paused.set(!a.paused.get());
            if a.paused.get() { let pos = a.play_start.borrow().as_ref().map(|(st, _)| st.elapsed().as_secs_f64()); if let Some(pos) = pos { a.paused_pos.set(pos); } }
            else { let dur = a.play_start.borrow().as_ref().map(|(_, d)| *d); if let Some(dur) = dur { let p = a.paused_pos.get(); a.play_start.replace(Some((Instant::now() - Duration::from_secs_f64(p), dur))); } }
            a.btn_play_pause.set_label(if a.paused.get() { "▶" } else { "⏸" });
        }
    }); }

    // 播放进度 / 自动下一首
    { let a = app.clone(); gtk::glib::timeout_add_local(Duration::from_millis(200), move || {
        let finished = { let mut ch = a.child.borrow_mut(); if let Some(c) = ch.as_mut() { matches!(c.try_wait(), Ok(Some(_))) } else { false } };
        if finished { a.child.borrow_mut().take(); a.play_start.replace(None); a.paused.set(false); a.pbar.set_fraction(0.0);
            let next = a.idx.get() + 1; if next >= 0 && (next as usize) < a.tracks.borrow().len() { a.play_index(next); } else { a.btn_play_pause.set_label("▶"); a.time_label.set_text("播放结束"); }
        } else if let Some((st, dur)) = *a.play_start.borrow() {
            let pos = if a.paused.get() { a.paused_pos.get() } else { st.elapsed().as_secs_f64() };
            if dur > 0.0 { a.pbar.set_fraction((pos / dur).clamp(0.0, 1.0)); a.time_label.set_text(&format!("{} / {}", human_time(pos), human_time(dur))); }
        }
        gtk::glib::ControlFlow::Continue
    }); }

    for f in args.iter().skip(1) { if !f.starts_with('-') && Path::new(f).exists() { app.add_paths(&[f.clone()]); } }
    app.rebuild_playlist();
    win.connect_destroy(|_| gtk::main_quit());
    win.show_all();
    playbar.hide();
    gtk::main();
}