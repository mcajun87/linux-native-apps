//! foobar2000 Plus（Linux 原生版）—— 纯 Rust + GTK3。
//! 播放采用 ffplay，元数据/标签/转换/响度分析采用 ffmpeg/ffprobe；界面全部为原生 GTK3 控件，无网页壳。
use gtk::prelude::*;
use gtk::{Align, Box as GBox, Button, CellRendererText, ComboBoxText, Entry, FileChooserAction, FileChooserDialog, FileFilter, HeaderBar, Label, ListStore, Notebook, Orientation, PolicyType, ProgressBar, ResponseType, ScrolledWindow, SelectionMode, TextView, TreeView, TreeViewColumn, Window, WrapMode};
use serde_json::Value;
use std::cell::{Cell, RefCell};
use std::fs;
use std::io::{BufRead, BufReader};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::rc::Rc;
use std::sync::mpsc;
use std::time::{Duration, Instant};

const VERSION: &str = "1.0.0";
const EXTS: &[&str] = &["mp3","flac","wav","ape","ogg","opus","aac","m4a","wma","dsf","aiff","alac","wv","mpc"];
fn is_audio(p: &Path) -> bool { p.extension().and_then(|e| e.to_str()).map(|e| EXTS.contains(&e.to_ascii_lowercase().as_str())).unwrap_or(false) }
fn human_time(s: f64) -> String { let s = s.max(0.0) as u64; format!("{}:{:02}", s / 60, s % 60) }
fn apply_css() {
    let css = b"
    window { background: #0b1220; }
    headerbar { background: #101a2e; color: #e6efff; border-bottom: 1px solid #1d2c49; box-shadow: none; min-height: 44px; }
    headerbar label { color: #e6efff; }
    .toolbar { background: #101a2e; border-bottom: 1px solid #1d2c49; padding: 8px 10px; }
    button.tool { background: #1a2942; color: #dbe8ff; border: none; box-shadow: none; border-radius: 9px; padding: 7px 12px; font-weight: 600; }
    button.tool:hover { background: #253a5c; }
    button.play { background: #22c55e; color: #052e16; border: none; border-radius: 9px; padding: 7px 16px; font-weight: 800; }
    button.accent { background: #3b82f6; color: #ffffff; border: none; border-radius: 9px; padding: 7px 14px; font-weight: 700; }
    button.danger { background: #ef4444; color: #ffffff; border: none; border-radius: 9px; padding: 7px 12px; font-weight: 700; }
    button:disabled { opacity: 0.4; }
    notebook header { background: #101a2e; } notebook tab { padding: 7px 16px; color: #8ea6ce; font-weight: 600; } notebook tab:checked { color: #ffffff; background: #1d4ed8; border-radius: 7px 7px 0 0; }
    .nowbar { background: linear-gradient(90deg, #13203a, #1b2f55); border-radius: 12px; padding: 10px 14px; margin: 8px 10px 0 10px; }
    .nowbar label { color: #eaf2ff; }
    .title { font-size: 16px; font-weight: 800; color: #f1f6ff; }
    .muted { color: #8ea6ce; font-size: 12px; }
    treeview { background: #0f1a2e; color: #dbe7fb; } treeview:selected { background: #1d4ed8; color: #ffffff; }
    treeview header button { background: #14223a; color: #9fb7dc; border: none; padding: 6px; }
    entry, combobox button { background: #14223a; color: #e6efff; border: 1px solid #26395c; border-radius: 8px; padding: 6px 8px; }
    textview, textview text { background: #0a1120; color: #d7e5ff; font-family: monospace; font-size: 12px; }
    .card { background: #101a2e; border: 1px solid #1e3152; border-radius: 12px; padding: 12px; }
    .card label { color: #dbe8ff; }
    progressbar trough { background: #1a2942; border-radius: 6px; min-height: 9px; } progressbar progress { background: linear-gradient(90deg, #22c55e, #3b82f6); border-radius: 6px; min-height: 9px; }
    .status { background: #101a2e; color: #9fb7dc; font-size: 12px; padding: 5px 10px; border-top: 1px solid #1d2c49; }
    ";
    if let Some(s) = gtk::gdk::Screen::default() { let p = gtk::CssProvider::new(); let _ = p.load_from_data(css); gtk::StyleContext::add_provider_for_screen(&s, &p, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION); }
}
fn tb(t: &str, c: &str) -> Button { let b = Button::with_label(t); b.style_context().add_class(c); b }
#[derive(Clone)]
struct Track { path: String, title: String, artist: String, album: String, duration: f64, fmt: String }
fn probe(path: &str) -> Track {
    let name = Path::new(path).file_stem().and_then(|x| x.to_str()).unwrap_or("未知").to_string();
    let fmt = Path::new(path).extension().and_then(|x| x.to_str()).unwrap_or("?").to_ascii_uppercase();
    let mut t = Track { path: path.into(), title: name, artist: "未知艺术家".into(), album: "未知专辑".into(), duration: 0.0, fmt };
    if let Ok(o) = Command::new("ffprobe").args(["-v", "quiet", "-print_format", "json", "-show_format", "-show_streams", path]).output() {
        if let Ok(v) = serde_json::from_slice::<Value>(&o.stdout) {
            if let Some(f) = v.get("format") { let tags = f.get("tags"); let get = |k: &str| tags.and_then(|x| x.get(k)).or_else(|| tags.and_then(|x| x.get(k.to_ascii_uppercase()))).and_then(|x| x.as_str()).map(|s| s.to_string());
                if let Some(x) = get("title") { t.title = x; } if let Some(x) = get("artist") { t.artist = x; } if let Some(x) = get("album") { t.album = x; }
                if let Some(s) = f.get("duration").and_then(|x| x.as_str()).and_then(|x| x.parse::<f64>().ok()) { t.duration = s; } }
        }
    }
    t
}
struct App {
    win: Window, store: ListStore, tree: TreeView, tracks: RefCell<Vec<Track>>, idx: Cell<isize>, child: RefCell<Option<Child>>, paused: Cell<bool>, play_start: RefCell<Option<(Instant, f64)>>,
    now_title: Label, now_sub: Label, pbar: ProgressBar, status: Label, term: TextView,
    e_title: Entry, e_artist: Entry, e_album: Entry, e_genre: Entry, e_year: Entry, e_comment: Entry,
    c_conv_fmt: ComboBoxText, c_conv_q: ComboBoxText, e_conv_dir: Entry, conv_log: TextView, conv_bar: ProgressBar, ana_log: TextView,
}
impl App {
    fn log(&self, tv: &TextView, s: &str) { let b = tv.buffer().unwrap(); b.insert(&mut b.end_iter(), &format!("{}\n", s)); if let Some(m) = b.get_insert() { tv.scroll_to_mark(&m, 0.0, false, 0.0, 0.0); } }
    fn add_paths(&self, paths: &[String]) {
        self.tracks.borrow_mut().retain(|t| fs::metadata(&t.path).is_ok());
        let mut tr = self.tracks.borrow_mut();
        for p in paths { let pb = PathBuf::from(p); if pb.is_dir() { if let Ok(rd) = fs::read_dir(&pb) { for e in rd.flatten() { let x = e.path(); if x.is_file() && is_audio(&x) { let s = x.to_string_lossy().to_string(); if !tr.iter().any(|t| t.path == s) { tr.push(probe(&s)); } } } } } else if pb.is_file() && is_audio(&pb) && !tr.iter().any(|t| t.path == *p) { tr.push(probe(p)); } }
        drop(tr); self.sync_store();
    }
    fn sync_store(&self) {
        self.store.clear(); for t in self.tracks.borrow().iter() { self.store.set(&self.store.append(), &[(0, &t.title), (1, &t.artist), (2, &t.album), (3, &human_time(t.duration)), (4, &t.fmt), (5, &t.path)]); }
        self.status.set_text(&format!("播放列表：{} 首 ｜ 编码/探测：ffmpeg/ffprobe ｜ 引擎：原生 GTK3", self.tracks.borrow().len()));
    }
    fn stop_child(&self) { if let Some(mut c) = self.child.borrow_mut().take() { let _ = c.kill(); let _ = c.wait(); } self.paused.set(false); self.play_start.replace(None); }
    fn play_index(&self, i: isize) {
        let tracks = self.tracks.borrow().clone(); if tracks.is_empty() { return; }
        let i = if i < 0 { 0 } else if i as usize >= tracks.len() { 0 } else { i }; self.idx.set(i); let t = tracks[i as usize].clone(); self.stop_child();
        self.now_title.set_text(&t.title); self.now_sub.set_text(&format!("{} · {} · {} ｜ {}", t.artist, t.album, t.fmt, t.path));
        let mut cmd = Command::new("ffplay"); cmd.args(["-nodisp", "-autoexit", "-loglevel", "error", "-window_title", "foobar2000-plus-native"]).arg(&t.path).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).process_group(0);
        match cmd.spawn() { Ok(c) => { *self.child.borrow_mut() = Some(c); self.play_start.replace(Some((Instant::now(), t.duration))); self.paused.set(false); self.log(&self.term, &format!("▶ 正在播放：{} — {}", t.artist, t.title)); }, Err(e) => self.log(&self.term, &format!("启动 ffplay 失败（需要 ffmpeg 包）：{}", e)) }
    }
    fn selected_track(&self) -> Option<Track> { let (p, _) = self.tree.selection().selected_rows(); let idx = p.first().and_then(|tp| tp.indices().first().copied()); idx.and_then(|i| self.tracks.borrow().get(i as usize).cloned()) }
    fn load_tags(&self, t: &Track) {
        let mut genre = String::new(); let mut year = String::new(); let mut comment = String::new();
        if let Ok(o) = Command::new("ffprobe").args(["-v", "quiet", "-print_format", "json", "-show_format", &t.path]).output() { if let Ok(v) = serde_json::from_slice::<Value>(&o.stdout) { if let Some(tags) = v.pointer("/format/tags") { let get = |k: &str| tags.get(k).or_else(|| tags.get(k.to_ascii_uppercase())).and_then(|x| x.as_str()).unwrap_or("").to_string(); genre = get("genre"); year = get("date"); if year.is_empty() { year = get("year"); } comment = get("comment"); } } }
        self.e_title.set_text(&t.title); self.e_artist.set_text(&t.artist); self.e_album.set_text(&t.album); self.e_genre.set_text(&genre); self.e_year.set_text(&year); self.e_comment.set_text(&comment); self.log(&self.term, &format!("已读取标签：{}", Path::new(&t.path).file_name().and_then(|x| x.to_str()).unwrap_or("")));
    }
}
fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--version") { println!("foobar2000-plus-native {}（纯 Rust + GTK3 原生音频播放/标签/转换/分析）", VERSION); return; }
    if gtk::init().is_err() { eprintln!("无法初始化 GTK3"); std::process::exit(1); }
    apply_css();
    let win = Window::new(gtk::WindowType::Toplevel); win.set_title(&format!("foobar2000 Plus Rust 原生版 {}", VERSION)); win.set_default_size(1220, 800); win.set_position(gtk::WindowPosition::Center);
    let hb = HeaderBar::new(); hb.set_show_close_button(true); hb.set_title(Some("foobar2000 Plus")); hb.set_subtitle(Some(&format!("纯 Rust + GTK3 · 播放列表 / 标签 / 转换 / 响度分析 · v{}", VERSION))); win.set_titlebar(Some(&hb));
    let root = GBox::new(Orientation::Vertical, 0);
    let bar = GBox::new(Orientation::Horizontal, 6); bar.style_context().add_class("toolbar");
    let b_add = tb("＋ 添加文件", "tool"); let b_dir = tb("＋ 添加文件夹", "tool"); let b_clear = tb("清空", "tool"); let b_prev = tb("⏮", "tool"); let b_play = tb("▶ 播放", "play"); let b_pause = tb("⏸ 暂停/继续", "tool"); let b_stop = tb("⏹ 停止", "danger"); let b_next = tb("⏭", "tool");
    for w in [&b_add, &b_dir, &b_prev, &b_play, &b_pause, &b_stop, &b_next, &b_clear] { bar.pack_start(w, false, false, 0); }
    let hint = Label::new(Some("双击播放 · 支持 MP3/FLAC/WAV/APE/OGG/OPUS/AAC/M4A 等")); hint.set_halign(Align::End); hint.style_context().add_class("muted"); bar.pack_end(&hint, false, false, 0); root.pack_start(&bar, false, false, 0);
    let nowbar = GBox::new(Orientation::Vertical, 4); nowbar.style_context().add_class("nowbar"); let now_title = Label::new(Some("未播放")); now_title.set_halign(Align::Start); now_title.set_xalign(0.0); now_title.style_context().add_class("title"); let now_sub = Label::new(Some("选择音频文件加入播放列表")); now_sub.set_halign(Align::Start); now_sub.set_xalign(0.0); now_sub.set_ellipsize(gtk::pango::EllipsizeMode::Middle); now_sub.style_context().add_class("muted"); let pbar = ProgressBar::new(); pbar.set_show_text(true); pbar.set_text(Some("—")); nowbar.pack_start(&now_title, false, false, 0); nowbar.pack_start(&now_sub, false, false, 0); nowbar.pack_start(&pbar, false, false, 0); root.pack_start(&nowbar, false, false, 0);

    let nb = Notebook::new(); nb.set_vexpand(true);
    let store = ListStore::new(&[gtk::glib::Type::STRING, gtk::glib::Type::STRING, gtk::glib::Type::STRING, gtk::glib::Type::STRING, gtk::glib::Type::STRING, gtk::glib::Type::STRING]);
    let tree = TreeView::with_model(&store); tree.selection().set_mode(SelectionMode::Single);
    for (i, (t, ex)) in [("标题", true), ("艺术家", true), ("专辑", true), ("时长", false), ("格式", false), ("路径", true)].iter().enumerate() { let r = CellRendererText::new(); let c = TreeViewColumn::new(); c.set_title(t); gtk::prelude::CellLayoutExt::pack_start(&c, &r, true); gtk::prelude::CellLayoutExt::add_attribute(&c, &r, "text", i as i32); if *ex { c.set_expand(true); } tree.append_column(&c); }
    let sw = ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>); sw.set_policy(PolicyType::Automatic, PolicyType::Automatic); sw.add(&tree); sw.set_border_width(8); nb.append_page(&sw, Some(&Label::new(Some("播放列表"))));
    let term = TextView::new(); term.set_editable(false); term.set_monospace(true); let lsw = ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>); lsw.add(&term); lsw.set_size_request(-1, 105);

    // 标签页
    let tag_page = GBox::new(Orientation::Vertical, 8); tag_page.set_border_width(12);
    let tg = gtk::Grid::new(); tg.set_column_spacing(10); tg.set_row_spacing(8); let mk = |t: &str, e: &Entry| { let l = Label::new(Some(t)); l.set_halign(Align::Start); l.set_xalign(0.0); e.set_hexpand(true); (l, e.clone()) };
    let e_title = Entry::new(); let e_artist = Entry::new(); let e_album = Entry::new(); let e_genre = Entry::new(); let e_year = Entry::new(); let e_comment = Entry::new();
    for (i, (name, e)) in [("标题 Title", &e_title), ("艺术家 Artist", &e_artist), ("专辑 Album", &e_album), ("流派 Genre", &e_genre), ("年份 Year", &e_year), ("备注 Comment", &e_comment)].iter().enumerate() { let l = Label::new(Some(name)); l.set_halign(Align::Start); tg.attach(&l, 0, i as i32, 1, 1); tg.attach(*e, 1, i as i32, 1, 1); }
    tag_page.pack_start(&tg, false, false, 0); let tbtns = GBox::new(Orientation::Horizontal, 8); let b_read = tb("读取选中项标签", "tool"); let b_write = tb("写入标签（ffmpeg 无损重封装）", "accent"); tbtns.pack_start(&b_read, false, false, 0); tbtns.pack_start(&b_write, false, false, 0); tag_page.pack_start(&tbtns, false, false, 0); tag_page.pack_start(&lsw, true, true, 0); nb.append_page(&tag_page, Some(&Label::new(Some("标签编辑"))));

    // 转换页
    let conv_page = GBox::new(Orientation::Vertical, 8); conv_page.set_border_width(12); let cc = GBox::new(Orientation::Horizontal, 8); cc.style_context().add_class("card");
    let c_conv_fmt = ComboBoxText::new(); for (id, t) in [("flac","FLAC 无损"),("mp3","MP3"),("wav","WAV PCM 16bit"),("ogg","OGG Vorbis"),("opus","Opus"),("aac","AAC M4A")] { c_conv_fmt.append(Some(id), t); } c_conv_fmt.set_active_id(Some("flac"));
    let c_conv_q = ComboBoxText::new(); for (id, t) in [("128k","128 kbps"),("192k","192 kbps"),("256k","256 kbps"),("320k","320 kbps"),("q6","Vorbis q6"),("q8","Vorbis q8")] { c_conv_q.append(Some(id), t); } c_conv_q.set_active_id(Some("320k"));
    let e_conv_dir = Entry::new(); e_conv_dir.set_hexpand(true); e_conv_dir.set_placeholder_text(Some("输出目录（留空=源文件同目录）")); let b_conv_dir = tb("浏览…", "tool"); let b_conv = tb("开始转换选中项", "play");
    cc.pack_start(&c_conv_fmt, false, false, 0); cc.pack_start(&c_conv_q, false, false, 0); cc.pack_start(&e_conv_dir, true, true, 0); cc.pack_start(&b_conv_dir, false, false, 0); cc.pack_start(&b_conv, false, false, 0); conv_page.pack_start(&cc, false, false, 0);
    let conv_bar = ProgressBar::new(); conv_bar.set_show_text(true); conv_bar.set_text(Some("等待转换")); conv_page.pack_start(&conv_bar, false, false, 0);
    let conv_log = TextView::new(); conv_log.set_editable(false); conv_log.set_monospace(true); let cl_sw = ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>); cl_sw.add(&conv_log); cl_sw.set_vexpand(true); conv_page.pack_start(&cl_sw, true, true, 0); nb.append_page(&conv_page, Some(&Label::new(Some("格式转换"))));

    // 分析页
    let ana_page = GBox::new(Orientation::Vertical, 8); ana_page.set_border_width(12); let ab = GBox::new(Orientation::Horizontal, 8); let b_ana = tb("分析选中项响度（EBU R128）与完整信息", "accent"); ab.pack_start(&b_ana, false, false, 0); ana_page.pack_start(&ab, false, false, 0); let ana_log = TextView::new(); ana_log.set_editable(false); ana_log.set_monospace(true); let al_sw = ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>); al_sw.add(&ana_log); al_sw.set_vexpand(true); ana_page.pack_start(&al_sw, true, true, 0); nb.append_page(&ana_page, Some(&Label::new(Some("音频分析"))));
    root.pack_start(&nb, true, true, 0);
    let status = Label::new(Some("就绪")); status.set_halign(Align::Start); status.set_xalign(0.0); status.style_context().add_class("status"); root.pack_start(&status, false, false, 0); win.add(&root);

    let app = Rc::new(App { win: win.clone(), store: store.clone(), tree: tree.clone(), tracks: RefCell::new(Vec::new()), idx: Cell::new(-1), child: RefCell::new(None), paused: Cell::new(false), play_start: RefCell::new(None), now_title: now_title.clone(), now_sub: now_sub.clone(), pbar: pbar.clone(), status: status.clone(), term: term.clone(), e_title: e_title.clone(), e_artist: e_artist.clone(), e_album: e_album.clone(), e_genre: e_genre.clone(), e_year: e_year.clone(), e_comment: e_comment.clone(), c_conv_fmt: c_conv_fmt.clone(), c_conv_q: c_conv_q.clone(), e_conv_dir: e_conv_dir.clone(), conv_log: conv_log.clone(), conv_bar: conv_bar.clone(), ana_log: ana_log.clone() });
    { let a = app.clone(); b_add.connect_clicked(move |_| { let dlg = FileChooserDialog::new(Some("添加音频文件"), Some(&a.win), FileChooserAction::Open); dlg.add_buttons(&[("取消", ResponseType::Cancel), ("添加", ResponseType::Accept)]); dlg.set_select_multiple(true); let f = FileFilter::new(); f.set_name(Some("音频文件")); for e in EXTS { f.add_pattern(&format!("*.{}", e)); f.add_pattern(&format!("*.{}", e.to_ascii_uppercase())); } dlg.add_filter(f); let fa = FileFilter::new(); fa.set_name(Some("所有文件")); fa.add_pattern("*"); dlg.add_filter(fa); if dlg.run() == ResponseType::Accept { a.add_paths(&dlg.filenames().iter().map(|p| p.to_string_lossy().to_string()).collect::<Vec<_>>()); } dlg.close(); }); }
    { let a = app.clone(); b_dir.connect_clicked(move |_| { let dlg = FileChooserDialog::new(Some("添加文件夹"), Some(&a.win), FileChooserAction::SelectFolder); dlg.add_buttons(&[("取消", ResponseType::Cancel), ("添加", ResponseType::Accept)]); if dlg.run() == ResponseType::Accept { if let Some(p) = dlg.filename() { a.add_paths(&[p.to_string_lossy().to_string()]); } } dlg.close(); }); }
    { let a = app.clone(); b_clear.connect_clicked(move |_| { a.stop_child(); a.tracks.borrow_mut().clear(); a.sync_store(); a.now_title.set_text("未播放"); }); }
    { let a = app.clone(); tree.clone().connect_row_activated(move |_, path, _| { if let Some(i) = path.indices().first() { a.play_index(*i as isize); } }); }
    { let a = app.clone(); b_play.connect_clicked(move |_| { let i = if a.idx.get() >= 0 { a.idx.get() } else { 0 }; a.play_index(i); }); }
    { let a = app.clone(); b_pause.connect_clicked(move |_| { if let Some(pid) = a.child.borrow().as_ref().map(|c| c.id() as i32) { let sig = if a.paused.get() { libc::SIGCONT } else { libc::SIGSTOP }; unsafe { libc::kill(pid, sig); } a.paused.set(!a.paused.get()); if !a.paused.get() { if let Some((st, base)) = *a.play_start.borrow() { let _ = (st, base); } } a.log(&a.term, if a.paused.get() { "⏸ 已暂停" } else { "▶ 继续播放" }); } }); }
    { let a = app.clone(); b_stop.connect_clicked(move |_| { a.stop_child(); a.pbar.set_fraction(0.0); a.pbar.set_text(Some("已停止")); }); }
    { let a = app.clone(); b_prev.connect_clicked(move |_| { a.play_index(a.idx.get() - 1); }); }
    { let a = app.clone(); b_next.connect_clicked(move |_| { a.play_index(a.idx.get() + 1); }); }
    { let a = app.clone(); b_read.connect_clicked(move |_| { if let Some(t) = a.selected_track() { a.load_tags(&t); } else { a.log(&a.term, "请先在播放列表选中一项"); } }); }
    { let a = app.clone(); b_write.connect_clicked(move |_| { let Some(t) = a.selected_track() else { a.log(&a.term, "请先在播放列表选中一项"); return; }; let p = PathBuf::from(&t.path); let ext = p.extension().and_then(|x| x.to_str()).unwrap_or("tmp"); let tmp = p.parent().unwrap_or(Path::new(".")).join(format!(".{}.tagtmp.{}", p.file_stem().and_then(|x| x.to_str()).unwrap_or("track"), ext)); let mut cmd = Command::new("ffmpeg"); cmd.args(["-y", "-v", "error", "-i"]).arg(&p).args(["-map", "0", "-c", "copy"]); for (k, e) in [("title", &a.e_title), ("artist", &a.e_artist), ("album", &a.e_album), ("genre", &a.e_genre), ("date", &a.e_year), ("comment", &a.e_comment)] { let v = e.text().to_string(); if !v.trim().is_empty() { cmd.args(["-metadata", &format!("{}={}", k, v.trim())]); } } cmd.arg(&tmp); match cmd.output() { Ok(o) if o.status.success() => { match fs::rename(&tmp, &p) { Ok(_) => { let idx = a.idx.get(); if idx >= 0 && a.tracks.borrow().get(idx as usize).map(|x| x.path == t.path).unwrap_or(false) { a.stop_child(); } let nt = probe(&t.path); let pos = a.tracks.borrow().iter().position(|x| x.path == t.path); if let Some(i) = pos { a.tracks.borrow_mut()[i] = nt; } a.sync_store(); a.log(&a.term, "✔ 标签已写入并刷新播放列表"); } Err(e) => a.log(&a.term, &format!("替换原文件失败：{}", e)) } }, Ok(o) => { let _ = fs::remove_file(&tmp); a.log(&a.term, &format!("写入标签失败：{}", String::from_utf8_lossy(&o.stderr))); }, Err(e) => a.log(&a.term, &format!("无法运行 ffmpeg：{}", e)) } }); }
    { let a = app.clone(); b_conv_dir.connect_clicked(move |_| { let dlg = FileChooserDialog::new(Some("选择输出目录"), Some(&a.win), FileChooserAction::SelectFolder); dlg.add_buttons(&[("取消", ResponseType::Cancel), ("选择", ResponseType::Accept)]); if dlg.run() == ResponseType::Accept { if let Some(p) = dlg.filename() { a.e_conv_dir.set_text(&p.to_string_lossy()); } } dlg.close(); }); }
    { let a = app.clone(); b_conv.connect_clicked(move |_| {
        if a.tracks.borrow().is_empty() { a.log(&a.conv_log, "播放列表为空"); return; }
        let sel = a.selected_track().map(|t| t.path.clone()); let list: Vec<Track> = if let Some(sp) = sel { a.tracks.borrow().iter().filter(|t| t.path == sp).cloned().collect() } else { a.tracks.borrow().clone() };
        let fmt = a.c_conv_fmt.active_id().map(|s| s.to_string()).unwrap_or_else(|| "flac".into()); let q = a.c_conv_q.active_id().map(|s| s.to_string()).unwrap_or_else(|| "320k".into()); let outdir = a.e_conv_dir.text().trim().to_string();
        let (tx, rx) = mpsc::channel::<String>(); let total = list.len(); a.conv_bar.set_fraction(0.0); a.log(&a.conv_log, &format!("══ 开始转换 {} 个文件 → {}（{}）══", total, fmt.to_uppercase(), q));
        std::thread::spawn(move || { let mut okc = 0usize; for (i, t) in list.iter().enumerate() { let p = PathBuf::from(&t.path); let stem = p.file_stem().unwrap_or_default().to_string_lossy(); let out_ext = match fmt.as_str() { "aac" => "m4a", "ogg" => "ogg", "opus" => "opus", x => x }; let dir = if outdir.is_empty() { p.parent().unwrap_or(Path::new(".")).to_path_buf() } else { PathBuf::from(&outdir) }; let _ = fs::create_dir_all(&dir); let out = dir.join(format!("{}.{}", stem, out_ext)); let mut cmd = Command::new("ffmpeg"); cmd.args(["-y", "-v", "error", "-i"]).arg(&p).arg("-vn"); match fmt.as_str() { "flac" => { cmd.args(["-c:a", "flac", "-compression_level", "5"]); }, "wav" => { cmd.args(["-c:a", "pcm_s16le"]); }, "mp3" => { cmd.args(["-c:a", "libmp3lame", "-b:a", &q]); }, "ogg" => { cmd.args(["-c:a", "libvorbis", "-q:a", if q.starts_with('q') { &q[1..] } else { "6" }]); }, "opus" => { cmd.args(["-c:a", "libopus", "-b:a", if q.ends_with("k") { &q } else { "192k" }]); }, _ => { cmd.args(["-c:a", "aac", "-b:a", if q.ends_with("k") { &q } else { "256k" }]); } } cmd.arg(&out); let _ = tx.send(format!("[{}/{}] {} → {}", i + 1, total, p.file_name().unwrap_or_default().to_string_lossy(), out.display())); match cmd.output() { Ok(o) if o.status.success() => { okc += 1; let _ = tx.send("    ✔ 完成".into()); }, Ok(o) => { let _ = tx.send(format!("    ✘ 失败：{}", String::from_utf8_lossy(&o.stderr))); }, Err(e) => { let _ = tx.send(format!("    ✘ 无法启动 ffmpeg：{}", e)); } } let _ = tx.send(format!("__P__{:.3}", (i + 1) as f64 / total as f64)); } let _ = tx.send(format!("__DONE__✔ 转换结束：成功 {}/{}", okc, total)); });
        let a2 = a.clone(); gtk::glib::timeout_add_local(Duration::from_millis(80), move || { while let Ok(m) = rx.try_recv() { if let Some(p) = m.strip_prefix("__P__") { if let Ok(v) = p.parse::<f64>() { a2.conv_bar.set_fraction(v); a2.conv_bar.set_text(Some(&format!("转换中 {:.0}%", v * 100.0))); } } else if let Some(d) = m.strip_prefix("__DONE__") { a2.conv_bar.set_fraction(1.0); a2.conv_bar.set_text(Some("转换完成")); a2.log(&a2.conv_log, d); return gtk::glib::ControlFlow::Break; } else { a2.log(&a2.conv_log, &m); } } gtk::glib::ControlFlow::Continue });
    }); }
    { let a = app.clone(); b_ana.connect_clicked(move |_| { let Some(t) = a.selected_track() else { a.log(&a.ana_log, "请先在播放列表选中一项"); return; }; a.log(&a.ana_log, &format!("正在分析：{} …", t.path)); let path = t.path.clone(); let (tx, rx) = mpsc::channel::<String>(); std::thread::spawn(move || { let probe_txt = Command::new("ffprobe").args(["-hide_banner", "-v", "error", "-show_format", "-show_streams", &path]).output().map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default(); let out = Command::new("ffmpeg").args(["-hide_banner", "-nostats", "-i", &path, "-af", "loudnorm=I=-16:TP=-1.5:LRA=11:print_format=json", "-f", "null", "-"]).output(); let err = out.map(|o| String::from_utf8_lossy(&o.stderr).to_string()).unwrap_or_default(); let json_part = err.find("{\n").or_else(|| err.rfind('{')).map(|i| &err[i..]).unwrap_or(""); let mut report = format!("════════ 响度分析（EBU R128 / loudnorm 目标 -16 LUFS）════════\n"); if let Some(i) = err.rfind("\"input_i\"") { let tail = &err[i.saturating_sub(2)..]; let iend = tail.rfind('}').map(|x| x + 1).unwrap_or(tail.len()); let js = format!("{{{}}}", tail[..iend].trim_start_matches('{').trim_end_matches('}')); if let Ok(v) = serde_json::from_str::<Value>(&js) { for (label, key, unit) in [("综合响度 Integrated", "input_i", "LUFS"), ("响度范围 LRA", "input_lra", "LU"), ("真峰值 True Peak", "input_tp", "dBTP"), ("阈值", "input_thresh", "LUFS")] { if let Some(x) = v.get(key) { report.push_str(&format!("  {}：{} {}\n", label, x.as_str().unwrap_or("?"), unit)); } } } } let _ = json_part; report.push_str("\n════════ ffprobe 详细信息 ════════\n"); report.push_str(&probe_txt); let _ = tx.send(report); }); let a2 = a.clone(); gtk::glib::timeout_add_local(Duration::from_millis(100), move || { while let Ok(r) = rx.try_recv() { a2.ana_log.buffer().unwrap().set_text(&r); return gtk::glib::ControlFlow::Break; } gtk::glib::ControlFlow::Continue }); }); }
    // 刷新进度
    { let a = app.clone(); gtk::glib::timeout_add_local(Duration::from_millis(200), move || {
        let alive = a.child.borrow_mut().as_mut().and_then(|c| c.try_wait().ok()).map(|o| o.is_some()); if alive == Some(true) { a.child.borrow_mut().take(); a.play_start.replace(None); a.pbar.set_fraction(0.0); a.pbar.set_text(Some("播放结束")); if a.idx.get() + 1 < a.tracks.borrow().len() as isize && a.idx.get() >= 0 { a.play_index(a.idx.get() + 1); } } else if let Some((st, dur)) = *a.play_start.borrow() { if dur > 0.0 { let pos = st.elapsed().as_secs_f64(); a.pbar.set_fraction((pos / dur).clamp(0.0, 1.0)); a.pbar.set_text(Some(&format!("{} / {}  ·  {}", human_time(pos), human_time(dur), if a.paused.get() { "已暂停" } else { "播放中" }))); } }
        gtk::glib::ControlFlow::Continue }); }
    for f in args.iter().skip(1) { if !f.starts_with('-') && Path::new(f).exists() { app.add_paths(&[f.clone()]); } }
    win.connect_destroy(|_| gtk::main_quit()); win.show_all(); gtk::main();
}
