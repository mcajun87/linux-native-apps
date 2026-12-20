//! 看图王（Linux 原生版）—— 纯 Rust + GTK3 图片浏览器。
//! 使用 GDK-Pixbuf 原生解码常见图片格式；不包含 Electron / WebView / Python。
use gtk::gdk_pixbuf::{InterpType, Pixbuf, PixbufRotation};
use gtk::prelude::*;
use gtk::{Align, Box as GBox, Button, EventControllerScroll, EventControllerScrollFlags, FileChooserAction, FileChooserDialog, FileFilter, HeaderBar, Image, Label, ListBox, ListBoxRow, Orientation, PolicyType, ResponseType, ScrolledWindow, Window};
use std::cell::{Cell, RefCell};
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

const VERSION: &str = "1.0.0";
const EXTS: &[&str] = &["png","jpg","jpeg","jpe","webp","bmp","gif","tif","tiff","ico","svg","avif","heic","ppm","pgm","pbm","tga","xpm"];
fn is_img(p: &Path) -> bool { p.extension().and_then(|e| e.to_str()).map(|e| EXTS.contains(&e.to_ascii_lowercase().as_str()) && e.to_ascii_lowercase() != "svg").unwrap_or(false) }
fn human(n: u64) -> String { if n < 1024 { format!("{} B", n) } else { let u = ["KB","MB","GB"]; let mut v = n as f64 / 1024.0; let mut i = 0; while v >= 1024.0 && i < 2 { v /= 1024.0; i += 1; } format!("{:.1} {}", v, u[i]) } }
fn apply_css() {
    let css = b"
    window { background: #1f232b; }
    headerbar { background: #2a303c; color: #f2f5fa; border: none; box-shadow: none; }
    headerbar label { color: #f2f5fa; }
    .toolbar { background: #2a303c; border-bottom: 1px solid #363e4d; padding: 7px 10px; }
    button.tool { background: #3a4354; color: #eef3fb; border: none; border-radius: 8px; padding: 6px 10px; font-weight: 600; }
    button.tool:hover { background: #48546a; }
    button.accent { background: #2f8cff; color: #ffffff; border: none; border-radius: 8px; padding: 6px 13px; font-weight: 700; }
    .sidebar { background: #262b36; border-right: 1px solid #363e4d; }
    list { background: #262b36; color: #d8e0ee; }
    list row { padding: 6px 10px; border-radius: 6px; }
    list row:selected { background: #2f6fd0; color: #ffffff; }
    .stage { background: #171a20; }
    .status { background: #262b36; color: #b9c5d8; font-size: 12px; padding: 5px 10px; border-top: 1px solid #363e4d; }
    .zoom { background: #171a20; color: #dce6f5; font-family: monospace; font-weight: 700; padding: 3px 9px; border-radius: 6px; }
    ";
    if let Some(s) = gtk::gdk::Screen::default() { let p = gtk::CssProvider::new(); let _ = p.load_from_data(css); gtk::StyleContext::add_provider_for_screen(&s, &p, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION); }
}
fn tb(t: &str, c: &str) -> Button { let b = Button::with_label(t); b.style_context().add_class(c); b }
struct App {
    win: Window, img: Image, stage: ScrolledWindow, list: ListBox, info: Label, zoom_lbl: Label, slide_btn: Button,
    files: RefCell<Vec<PathBuf>>, index: Cell<isize>, pix: RefCell<Option<Pixbuf>>, zoom: Cell<f64>, fit: Cell<bool>, slide: Cell<bool>,
}
impl App {
    fn zoom_text(&self) -> String { if self.fit.get() { "适应窗口".into() } else { format!("{:.0}%", self.zoom.get() * 100.0) } }
    fn load_dir(&self, dir: &Path, select: Option<&Path>) {
        let mut v: Vec<PathBuf> = fs::read_dir(dir).map(|rd| rd.flatten().map(|e| e.path()).filter(|p| p.is_file() && is_img(p)).collect()).unwrap_or_default();
        v.sort_by_key(|p| p.file_name().map(|x| x.to_string_lossy().to_lowercase()).unwrap_or_default());
        for ch in self.list.children() { self.list.remove(&ch); }
        for p in &v { let name = p.file_name().map(|x| x.to_string_lossy().to_string()).unwrap_or_default(); let l = Label::new(Some(&name)); l.set_halign(Align::Start); l.set_ellipsize(gtk::pango::EllipsizeMode::Middle); let r = ListBoxRow::new(); r.add(&l); r.set_tooltip_text(Some(&p.to_string_lossy())); self.list.insert(&r, -1); }
        *self.files.borrow_mut() = v.clone();
        let idx = select.and_then(|s| v.iter().position(|p| p == s)).map(|i| i as isize).unwrap_or(if v.is_empty() { -1 } else { 0 });
        self.index.set(idx);
        if idx >= 0 { self.list.select_row(self.list.row_at_index(idx as i32).as_ref()); self.show_index(idx as usize); } else { self.image_area_msg("此文件夹没有可显示的图片（支持 PNG/JPG/WebP/BMP/GIF/TIFF/ICO 等）"); }
    }
    fn image_area_msg(&self, msg: &str) { self.img.set_from_pixbuf(None); self.pix.borrow_mut().take(); self.info.set_text(msg); self.zoom_lbl.set_text("—"); }
    fn show_index(&self, i: usize) {
        let files = self.files.borrow().clone();
        let Some(p) = files.get(i) else { return; };
        match Pixbuf::from_file(p) {
            Ok(pb) => {
                let pb = pb.apply_embedded_orientation().unwrap_or(pb);
                let (ow, oh) = (pb.width(), pb.height());
                let bytes = fs::metadata(p).map(|m| m.len()).unwrap_or(0);
                self.info.set_text(&format!("{} ｜ 原始尺寸 {} × {} ｜ {} ｜ 第 {}/{} 张", p.file_name().and_then(|x| x.to_str()).unwrap_or(""), ow, oh, human(bytes), i + 1, files.len()));
                *self.pix.borrow_mut() = Some(pb); self.fit.set(true); self.render();
                if let Some(r) = self.list.row_at_index(i as i32) { if self.list.selected_row().as_ref() != Some(&r) { self.list.select_row(Some(&r)); } }
            }
            Err(e) => { self.image_area_msg(&format!("无法解码 {}：{}", p.display(), e)); }
        }
    }
    fn render(&self) {
        let Some(base) = self.pix.borrow().as_ref().cloned() else { return; };
        let (bw, bh) = (base.width() as f64, base.height() as f64);
        let aw = (self.win.allocated_width() - 250).max(200) as f64; let ah = (self.win.allocated_height() - 140).max(160) as f64;
        let z = if self.fit.get() { (aw / bw).min(ah / bh).min(1.0) } else { self.zoom.get().clamp(0.05, 16.0) };
        let scaled = if (z - 1.0).abs() < 0.005 { base } else { base.scale_simple((bw * z).round().max(1.0) as i32, (bh * z).round().max(1.0) as i32, InterpType::Bilinear).unwrap_or(base) };
        self.img.set_from_pixbuf(Some(&scaled)); self.zoom_lbl.set_text(&self.zoom_text());
    }
    fn set_zoom(&self, z: f64) { self.fit.set(false); self.zoom.set(z.clamp(0.05, 16.0)); self.render(); }
    fn step(&self, delta: isize) {
        let files = self.files.borrow().len() as isize; if files == 0 { return; }
        let mut i = self.index.get() + delta;
        if self.slide.get() { i = (i + files) % files; } else { i = i.clamp(0, files - 1); }
        self.index.set(i); self.list.select_row(self.list.row_at_index(i as i32).as_ref()); self.show_index(i as usize);
    }
    fn transform(&self, op: &str) {
        let Some(pb) = self.pix.borrow().as_ref().cloned() else { return; };
        let new = match op { "l" => pb.rotate_simple(PixbufRotation::Counterclockwise), "r" => pb.rotate_simple(PixbufRotation::Clockwise), "h" => pb.flip(true), "v" => pb.flip(false), _ => None };
        if let Some(n) = new { *self.pix.borrow_mut() = Some(n); self.render(); }
    }
}
fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--version") { println!("image-viewer-native {}（看图王 Rust GTK3 原生版）", VERSION); return; }
    if gtk::init().is_err() { eprintln!("无法初始化 GTK3"); std::process::exit(1); }
    apply_css();
    let win = Window::new(gtk::WindowType::Toplevel); win.set_title(&format!("看图王 Rust 原生版 {}", VERSION)); win.set_default_size(1200, 780); win.set_position(gtk::WindowPosition::Center);
    let hb = HeaderBar::new(); hb.set_show_close_button(true); hb.set_title(Some("看图王")); hb.set_subtitle(Some(&format!("纯 Rust + GTK3 · 原生图片浏览器 · v{}", VERSION)));
    let zoom_lbl = Label::new(Some("—")); zoom_lbl.style_context().add_class("zoom"); hb.pack_end(&zoom_lbl); win.set_titlebar(Some(&hb));
    let root = GBox::new(Orientation::Vertical, 0);
    let bar = GBox::new(Orientation::Horizontal, 6); bar.style_context().add_class("toolbar");
    let b_open = tb("打开图片…", "accent"); let b_folder = tb("打开文件夹…", "tool"); let b_prev = tb("◀ 上一张", "tool"); let b_next = tb("下一张 ▶", "tool");
    let b_zin = tb("＋ 放大", "tool"); let b_zout = tb("－ 缩小", "tool"); let b_fit = tb("适应窗口", "tool"); let b_one = tb("1:1", "tool"); let b_l = tb("↺ 左旋", "tool"); let b_r = tb("↻ 右旋", "tool"); let b_h = tb("↔ 水平翻转", "tool"); let b_v = tb("↕ 垂直翻转", "tool"); let b_slide = tb("▶ 幻灯片", "tool");
    for w in [&b_open, &b_folder, &b_prev, &b_next, &b_zin, &b_zout, &b_fit, &b_one, &b_l, &b_r, &b_h, &b_v] { bar.pack_start(w, false, false, 0); }
    bar.pack_end(&b_slide, false, false, 0); root.pack_start(&bar, false, false, 0);
    let body = GBox::new(Orientation::Horizontal, 0); body.set_vexpand(true);
    let side = GBox::new(Orientation::Vertical, 0); side.set_size_request(235, -1); side.style_context().add_class("sidebar");
    let sl = Label::new(Some("  文件夹图片列表")); sl.set_halign(Align::Start); sl.set_margin_top(8); sl.set_margin_bottom(4); sl.set_markup("<b>文件夹图片列表</b>"); side.pack_start(&sl, false, false, 0);
    let list = ListBox::new(); let lsw = ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>); lsw.set_policy(PolicyType::Never, PolicyType::Automatic); lsw.add(&list); lsw.set_vexpand(true); side.pack_start(&lsw, true, true, 0);
    body.pack_start(&side, false, false, 0);
    let stage = ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>); stage.style_context().add_class("stage"); stage.set_policy(PolicyType::Automatic, PolicyType::Automatic); stage.set_hexpand(true); stage.set_vexpand(true);
    let img = Image::new(); img.set_halign(Align::Center); img.set_valign(Align::Center); img.set_hexpand(true); img.set_vexpand(true); stage.add(&img);
    body.pack_start(&stage, true, true, 0); root.pack_start(&body, true, true, 0);
    let info = Label::new(Some("打开一张图片或文件夹开始浏览")); info.set_halign(Align::Start); info.set_xalign(0.0); info.set_ellipsize(gtk::pango::EllipsizeMode::End); info.style_context().add_class("status"); root.pack_start(&info, false, false, 0);
    win.add(&root);
    let home = std::env::var("HOME").map(PathBuf::from).unwrap_or_else(|_| PathBuf::from("/"));
    let app = Rc::new(App { win: win.clone(), img: img.clone(), stage: stage.clone(), list: list.clone(), info: info.clone(), zoom_lbl: zoom_lbl.clone(), slide_btn: b_slide.clone(), files: RefCell::new(Vec::new()), index: Cell::new(-1), pix: RefCell::new(None), zoom: Cell::new(1.0), fit: Cell::new(true), slide: Cell::new(false) });
    { let a = app.clone(); b_open.connect_clicked(move |_| {
        let dlg = FileChooserDialog::new(Some("选择图片"), Some(&a.win), FileChooserAction::Open); dlg.add_buttons(&[("取消", ResponseType::Cancel), ("打开", ResponseType::Accept)]);
        let f = FileFilter::new(); f.set_name(Some("图片文件")); for e in EXTS { f.add_pattern(&format!("*.{}", e)); f.add_pattern(&format!("*.{}", e.to_ascii_uppercase())); } dlg.add_filter(f); let fa = FileFilter::new(); fa.set_name(Some("所有文件")); fa.add_pattern("*"); dlg.add_filter(fa);
        if dlg.run() == ResponseType::Accept { if let Some(p) = dlg.filename() { let pb = PathBuf::from(&p); a.load_dir(pb.parent().unwrap_or(Path::new("/")), Some(&pb)); } } dlg.close();
    }); }
    { let a = app.clone(); let home2 = home.clone(); b_folder.connect_clicked(move |_| {
        let dlg = FileChooserDialog::new(Some("选择图片文件夹"), Some(&a.win), FileChooserAction::SelectFolder); dlg.add_buttons(&[("取消", ResponseType::Cancel), ("打开", ResponseType::Accept)]); dlg.set_current_folder(&home2);
        if dlg.run() == ResponseType::Accept { if let Some(p) = dlg.filename() { a.load_dir(Path::new(&p), None); } } dlg.close();
    }); }
    { let a = app.clone(); b_prev.connect_clicked(move |_| a.step(-1)); }
    { let a = app.clone(); b_next.connect_clicked(move |_| a.step(1)); }
    { let a = app.clone(); b_zin.connect_clicked(move |_| { let cur = if a.fit.get() { a.zoom.get() } else { a.zoom.get() }; let n = if a.fit.get() { (a.zoom.get() * 1.25).max(1.25) } else { cur * 1.25 }; a.set_zoom(n); }); }
    { let a = app.clone(); b_zout.connect_clicked(move |_| { let n = a.zoom.get() / 1.25; a.set_zoom(n); }); }
    { let a = app.clone(); b_fit.connect_clicked(move |_| { a.fit.set(true); a.render(); }); }
    { let a = app.clone(); b_one.connect_clicked(move |_| a.set_zoom(1.0)); }
    { let a = app.clone(); b_l.connect_clicked(move |_| a.transform("l")); }
    { let a = app.clone(); b_r.connect_clicked(move |_| a.transform("r")); }
    { let a = app.clone(); b_h.connect_clicked(move |_| a.transform("h")); }
    { let a = app.clone(); b_v.connect_clicked(move |_| a.transform("v")); }
    { let a = app.clone(); b_slide.connect_clicked(move |_| { let n = !a.slide.get(); a.slide.set(n); a.slide_btn.set_label(if n { "■ 停止幻灯片" } else { "▶ 幻灯片" }); if n { let a2 = a.clone(); gtk::glib::timeout_add_local(Duration::from_secs(2), move || { if a2.slide.get() { a2.step(1); gtk::glib::ControlFlow::Continue } else { gtk::glib::ControlFlow::Break } }); } }); }
    { let a = app.clone(); list.connect_row_selected(move |_, row| { if let Some(r) = row { let i = r.index(); if i >= 0 && i != a.index.get() as i32 { a.index.set(i as isize); a.show_index(i as usize); } } }); }
    { let a = app.clone(); let sc = EventControllerScroll::new(&stage, EventControllerScrollFlags::VERTICAL); sc.connect_scroll(move |_, _dx, dy| { if dy < 0.0 { a.set_zoom(a.zoom.get() * 1.12); } else if dy > 0.0 { a.set_zoom(a.zoom.get() / 1.12); } }); }
    { let a = app.clone(); win.connect_key_press_event(move |_, k| { match k.keyval().name().as_deref() { Some("Left") | Some("Page_Up") => a.step(-1), Some("Right") | Some("Page_Down") | Some("space") => a.step(1), Some("plus") | Some("equal") | Some("KP_Add") => a.set_zoom(a.zoom.get() * 1.25), Some("minus") | Some("KP_Subtract") => a.set_zoom(a.zoom.get() / 1.25), Some("0") => { a.fit.set(true); a.render(); }, Some("1") => a.set_zoom(1.0), Some("Escape") => { if a.slide.get() { a.slide.set(false); a.slide_btn.set_label("▶ 幻灯片"); } }, _ => {} } gtk::glib::Propagation::Proceed }); }
    { let a = app.clone(); win.connect_configure_event(move |_, _| { if a.fit.get() { let f = a.fit.get(); a.fit.set(f); a.render(); } false }); }
    // 启动参数：文件或文件夹
    let mut opened = false;
    for a in args.iter().skip(1) { if a.starts_with('-') { continue; } let p = PathBuf::from(a); if p.is_file() { app.load_dir(p.parent().unwrap_or(Path::new("/")), Some(&p)); opened = true; break; } else if p.is_dir() { app.load_dir(&p, None); opened = true; break; } }
    if !opened { let pic = home.join("Pictures"); if pic.is_dir() && fs::read_dir(&pic).map(|mut r| r.next().is_some()).unwrap_or(false) { app.load_dir(&pic, None); } }
    win.connect_destroy(|_| gtk::main_quit()); win.show_all(); gtk::main();
}
