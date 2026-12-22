//! Jvideo Linux 原生版主壳：按 deepfry666/jvideo 的 internal/app 骨架（顶部品牌/搜索/登录、左侧 dock、黑底卡片流）重做。
use gtk::prelude::*;
use gtk::{gdk, gdk_pixbuf::Pixbuf, glib, Align, Box as GtkBox, Button, CssProvider, Dialog, DrawingArea, Entry, EventBox, FlowBox, Image, Label, Menu, MenuButton, MenuItem, Overlay, ScrolledWindow, StyleContext};
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use crate::books::{self, Book};
use crate::icons;
use crate::media::{MusicEngine, VideoEngine};
use crate::net::{self, CardAction, CardItem, CardStyle, Episode, Playlist, SeasonDetail, Song, TopList};
use crate::theme::{self, pal, Mode};
use crate::widgets;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page { Home, Season, Video, MusicHome, Music, Reader, HgDetail }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BiliView { Pgc(usize), Hot, Rank, Search }

#[derive(Clone, Debug)]
pub struct HistoryEntry { pub kind: String, pub title: String, pub subtitle: String }

#[derive(Clone)]
pub struct LocalVideo {
    pub path: String, pub title: String, pub subtitle: String, pub desc: String, pub tint: u32, pub episodes: u32, pub category: String, pub duration: u32,
}

#[derive(Clone)]
pub struct ReaderState {
    pub book_idx: usize, pub chapter_idx: usize, pub spread_idx: usize, pub font_size: usize, pub auto: bool,
    pub bookmark: Option<(usize, usize, usize)>, pub in_wechat: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum VideoReturn { Home, Season(u64), HgDetail }

pub struct State {
    pub mode: Mode, pub dark: bool, pub gen: u64, pub page: Page,
    pub bili_view: BiliView, pub bili_tab: usize,
    pub search_active: bool, pub search_query: String,
    pub cards: Vec<CardItem>, pub season: Option<SeasonDetail>,
    pub current_ep: Option<(Episode, String, String)>, // ep, season title, cover
    pub video_return: VideoReturn,
    pub local_videos: Vec<LocalVideo>, pub video_filter: usize,
    pub books: Vec<Book>, pub book_filter: usize, pub reader: ReaderState,
    pub toplists: Vec<TopList>, pub current_toplist: u64, pub playlist: Option<Playlist>,
    pub songs: Vec<Song>, pub songs_title: String, pub songs_sub: String, pub songs_source: String,
    pub now_playing: Option<Song>, pub current_idx: usize, pub playing_wait: bool, pub liked: bool,
    pub repeat: u8, pub show_trans: bool, pub show_lyrics: bool,
    pub history: Vec<HistoryEntry>,
    pub dock_active: usize,
    pub alive_video: Option<Rc<Cell<bool>>>, pub alive_music: Option<Rc<Cell<bool>>>, pub alive_reader: Option<Rc<Cell<bool>>>,
    pub lyrics_data: Option<Rc<RefCell<net::Lyrics>>>,
    pub lyric_labels: Option<Rc<RefCell<Vec<(Label, Label)>>>>,
    pub lyrics_box: Option<Rc<GtkBox>>,
    pub lyrics_scroll: Option<Rc<ScrolledWindow>>,
    pub trans_labels: Option<Rc<RefCell<Vec<Label>>>>,
    pub music_status: Option<Label>,
    pub lyric_placeholder: Option<Label>,
    pub pinned: bool,
    pub reader_ui: Option<Rc<crate::reader::ReaderUi>>,
    // 抖音真实匿名推荐流 / 搜索（mydouyin-native 合并）
    pub dy_videos: Vec<crate::douyin::DyVideo>, pub dy_loaded_key: String, pub dy_error: Option<String>, pub dy_refresh_idx: u32,
    // 红果 / 西饭真实目录、搜索、分屏详情与下载（hongguo-native 合并）
    pub hg_series: Vec<crate::hg_model::Series>, pub hg_loaded_key: String, pub hg_error: Option<String>,
    pub hg_detail: Option<crate::hg_model::Detail>, pub hg_detail_error: Option<String>, pub hg_ep_selected: u32,
    pub hg_downloads: Vec<crate::hg_ui::HgDownloadView>,
}

pub struct App {
    pub win: gtk::ApplicationWindow,
    pub overlay: Overlay,
    pub root_box: GtkBox,
    pub brand_btn: MenuButton,
    pub brand_icon: Image,
    pub brand_label: Label,
    pub search_entry: Entry,
    pub right_box: GtkBox,
    pub header: GtkBox,
    pub sidebar: GtkBox,
    pub dock: DrawingArea,
    pub content: GtkBox,
    pub toast: Label,
    pub state: RefCell<State>,
    pub css_provider: RefCell<Option<CssProvider>>,
    pub video: Rc<VideoEngine>,
    pub music: Rc<MusicEngine>,
    pub toast_gen: Cell<u64>,
    pub assets: PathBuf,
}

pub fn assets_dir() -> PathBuf {
    if let Ok(p) = std::env::var("JVIDEO_ASSETS") { let pb = PathBuf::from(p); if pb.exists() { return pb; } }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            for rel in ["../share/jvideo-native/assets", "assets", "../assets"] {
                let p = dir.join(rel);
                if p.join("icons").exists() { return p.canonicalize().unwrap_or(p); }
            }
        }
    }
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets");
    if manifest.exists() { return manifest; }
    let cwd = std::env::current_dir().unwrap_or_default().join("assets");
    cwd
}

fn load_pixbuf(path: &std::path::Path, w: i32, h: i32) -> Option<Pixbuf> {
    Pixbuf::from_file_at_size(path, w, h).ok()
}

impl App {
    pub fn build(gtk_app: &gtk::Application) -> Rc<App> {
        let assets = assets_dir();
        let win = gtk::ApplicationWindow::new(gtk_app);
        win.set_title("Jvideo");
        win.set_default_size(1440, 920);
        win.set_size_request(1020, 660);
        if let Some(pb) = load_pixbuf(&assets.join("icons/app.png"), 128, 128) { win.set_icon(Some(&pb)); }
        if let Ok(size) = std::env::var("JVIDEO_TEST_SIZE") {
            if let Some((w, h)) = size.split_once('x') {
                if let (Ok(w), Ok(h)) = (w.parse::<i32>(), h.parse::<i32>()) { win.set_default_size(w, h); }
            }
        }

        // ---- 顶部栏 ----
        let bili_pb = load_pixbuf(&assets.join("icons/bilibili.png"), 28, 28);
        let brand_icon = Image::from_pixbuf(bili_pb.as_ref());
        let brand_label = Label::new(Some("Jvideo · B站"));
        brand_label.style_context().add_class("brand-label");
        let chev = DrawingArea::new(); chev.set_size_request(16, 16);
        chev.connect_draw(|_, cr| { icons::set_hex(cr, 0xffffff, 0.55); icons::draw(cr, "chevron", 8.0, 8.0, 13.0); gtk::glib::Propagation::Proceed });
        let brand_box = GtkBox::new(gtk::Orientation::Horizontal, 8);
        brand_box.pack_start(&brand_icon, false, false, 0);
        brand_box.pack_start(&brand_label, false, false, 0);
        brand_box.pack_start(&chev, false, false, 0);
        let brand_btn = MenuButton::new();
        brand_btn.set_child(Some(&brand_box));
        brand_btn.style_context().add_class("brand-btn");
        brand_btn.set_valign(Align::Center);

        let search_icon = DrawingArea::new(); search_icon.set_size_request(22, 22);
        search_icon.connect_draw(|_, cr| { icons::set_hex(cr, 0xffffff, 0.55); icons::draw(cr, "search", 11.0, 11.0, 17.0); gtk::glib::Propagation::Proceed });
        let search_entry = Entry::new();
        search_entry.set_placeholder_text(Some(Mode::Bili.placeholder()));
        search_entry.style_context().add_class("search-entry");
        search_entry.set_width_chars(32);
        search_entry.set_hexpand(true);
        let sb_icon = DrawingArea::new(); sb_icon.set_size_request(18, 18);
        sb_icon.connect_draw(|_, cr| { icons::set_hex(cr, 0xffffff, 0.9); icons::draw(cr, "search", 9.0, 9.0, 15.0); gtk::glib::Propagation::Proceed });
        let sb_label = Label::new(Some("搜索"));
        let sb_box = GtkBox::new(gtk::Orientation::Horizontal, 5);
        sb_box.pack_start(&sb_icon, false, false, 0); sb_box.pack_start(&sb_label, false, false, 0);
        let search_btn = Button::new();
        search_btn.add(&sb_box);
        search_btn.style_context().add_class("search-btn");
        search_btn.set_valign(Align::Center);
        let search_shell = GtkBox::new(gtk::Orientation::Horizontal, 6);
        search_shell.style_context().add_class("search-shell");
        search_shell.pack_start(&search_icon, false, false, 4);
        search_shell.pack_start(&search_entry, true, true, 0);
        search_shell.pack_end(&search_btn, false, false, 2);
        let search_holder = GtkBox::new(gtk::Orientation::Horizontal, 0);
        search_holder.set_halign(Align::Center); search_holder.set_hexpand(true);
        search_holder.set_size_request(620, -1);
        search_holder.pack_start(&search_shell, true, true, 0);

        let right_box = GtkBox::new(gtk::Orientation::Horizontal, 6);
        right_box.set_valign(Align::Center);

        let header = GtkBox::new(gtk::Orientation::Horizontal, 14);
        header.set_margin_start(34); header.set_margin_end(34); header.set_margin_top(16); header.set_margin_bottom(8);
        header.pack_start(&brand_btn, false, false, 0);
        header.pack_start(&search_holder, true, true, 0);
        header.pack_end(&right_box, false, false, 0);

        // ---- 左侧 dock + 内容区 ----
        let sidebar = GtkBox::new(gtk::Orientation::Vertical, 0);
        sidebar.set_size_request(112, -1);
        let top_sp = GtkBox::new(gtk::Orientation::Vertical, 0); top_sp.set_vexpand(true);
        let bot_sp = GtkBox::new(gtk::Orientation::Vertical, 0); bot_sp.set_vexpand(true);
        let dock = DrawingArea::new();
        dock.set_size_request(68, 416);
        dock.set_halign(Align::Center);
        dock.add_events(gdk::EventMask::BUTTON_PRESS_MASK | gdk::EventMask::POINTER_MOTION_MASK | gdk::EventMask::LEAVE_NOTIFY_MASK);
        sidebar.pack_start(&top_sp, true, true, 0);
        sidebar.pack_start(&dock, false, false, 0);
        sidebar.pack_start(&bot_sp, true, true, 0);

        let content = GtkBox::new(gtk::Orientation::Vertical, 0);
        content.set_hexpand(true); content.set_vexpand(true);
        let main_area = GtkBox::new(gtk::Orientation::Horizontal, 0);
        main_area.set_hexpand(true); main_area.set_vexpand(true);
        main_area.pack_start(&sidebar, false, false, 0);
        main_area.pack_start(&content, true, true, 0);

        let root_box = GtkBox::new(gtk::Orientation::Vertical, 0);
        root_box.style_context().add_class("app-root");
        root_box.pack_start(&header, false, false, 0);
        root_box.pack_start(&main_area, true, true, 0);

        let overlay = Overlay::new();
        overlay.add(&root_box);
        let toast = Label::new(Some(""));
        toast.style_context().add_class("toast");
        toast.set_halign(Align::Center); toast.set_valign(Align::End); toast.set_margin_bottom(38);
        toast.set_no_show_all(true);
        toast.set_visible(false);
        overlay.add_overlay(&toast);
        win.add(&overlay);

        // 本地示例短片（Jvideo 离线示例库；均可在原生播放器中真实解码播放）
        let mk = |file: &str, title: &str, desc: &str, tint: u32, cat: &str, dur: u32| LocalVideo {
            path: assets.join("video").join(file).to_string_lossy().to_string(),
            title: title.into(), subtitle: "Jvideo 离线示例".into(), desc: desc.into(), tint, episodes: 1, category: cat.into(), duration: dur,
        };
        let local_videos = vec![
            mk("sample.mp4", "赤焰信号", "雨夜霓虹里的一段离线示例短片，纯 Rust 原生视频解码渲染。", 0xFE2C55, "音乐", 12),
            mk("sample2.mp4", "星海漫游", "深蓝星海之间缓缓流动的离线示例影像。", 0x2B5CFF, "知识", 10),
            mk("sample3.mp4", "城市清晨", "青绿色晨雾笼罩城市的离线示例短片。", 0x2E9E8F, "旅行", 10),
            mk("sample4.mp4", "山野微风", "林间日光缓慢移动的离线示例短片。", 0x3F8B4F, "影视", 10),
            mk("sample5.mp4", "海边落日", "橙色落日与海面波光的离线示例短片。", 0xFF9A3C, "美食", 10),
        ];
        let books = books::builtin_books();

        let app = Rc::new(App {
            win, overlay, root_box, brand_btn, brand_icon, brand_label, search_entry, right_box, header: header.clone(), sidebar, dock, content, toast,
            state: RefCell::new(State {
                mode: Mode::Bili, dark: true, gen: 1, page: Page::Home, bili_view: BiliView::Pgc(0), bili_tab: 0,
                search_active: false, search_query: String::new(), cards: vec![], season: None, current_ep: None,
                video_return: VideoReturn::Home, local_videos, video_filter: 0, books, book_filter: 0,
                reader: ReaderState { book_idx: 0, chapter_idx: 0, spread_idx: 0, font_size: 19, auto: false, bookmark: None, in_wechat: false },
                toplists: vec![], current_toplist: 0, playlist: None, songs: vec![], songs_title: String::new(), songs_sub: String::new(), songs_source: String::new(),
                now_playing: None, current_idx: 0, playing_wait: false, liked: false, repeat: 0, show_trans: true, show_lyrics: true,
                history: vec![], dock_active: 1, alive_video: None, alive_music: None, alive_reader: None,
                lyrics_data: None, lyric_labels: None, lyrics_box: None, lyrics_scroll: None, trans_labels: None, music_status: None, lyric_placeholder: None, pinned: false, reader_ui: None,
                dy_videos: vec![], dy_loaded_key: String::new(), dy_error: None, dy_refresh_idx: 0,
                hg_series: vec![], hg_loaded_key: String::new(), hg_error: None, hg_detail: None, hg_detail_error: None, hg_ep_selected: 1, hg_downloads: vec![],
            }),
            css_provider: RefCell::new(None), video: Rc::new(VideoEngine::new()), music: Rc::new(MusicEngine::new()), toast_gen: Cell::new(0), assets,
        });
        app.wire_events();
        app.apply_theme(true);
        app.win.show_all();
        app.render_home();
        app.start_image_ticker();
        app
    }

    pub fn window_width(&self) -> i32 { let w = self.win.allocated_width(); if w > 400 { w } else { 1440 } }

    // ---------------- 主题与顶部栏 ----------------
    pub fn apply_theme(self: &Rc<Self>, rebuild_right: bool) {
        let (dark, mode) = { let s = self.state.borrow(); (s.dark, s.mode) };
        if let Some(screen) = gdk::Screen::default() {
            if let Some(old) = self.css_provider.borrow_mut().take() { StyleContext::remove_provider_for_screen(&screen, &old); }
            let p = theme::install_css(dark, mode);
            *self.css_provider.borrow_mut() = Some(p);
        }
        self.brand_label.set_text(&format!("Jvideo · {}", mode.brand()));
        if let Some(pb) = load_pixbuf(&self.assets.join("icons").join(format!("{}.png", mode.icon())), 28, 28) { self.brand_icon.set_from_pixbuf(Some(&pb)); }
        self.search_entry.set_placeholder_text(Some(mode.placeholder()));
        if rebuild_right { self.rebuild_right(); }
        self.dock.queue_draw();
        self.overlay.queue_draw();
    }

    pub fn rebuild_right(self: &Rc<Self>) {
        for c in self.right_box.children() { self.right_box.remove(&c); }
        let (dark, mode) = { let s = self.state.borrow(); (s.dark, s.mode) };
        let app = self.clone();
        match mode {
            Mode::Fanqie | Mode::Weread => {
                let a = self.clone();
                let b1 = text_button(if mode == Mode::Fanqie { "书源" } else { "导入 TXT" }, "ghost-btn", move || a.import_txt());
                self.right_box.pack_start(&b1, false, false, 0);
                let a2 = self.clone();
                let b2 = text_button("账号", "ghost-btn", move || a2.show_login_dialog());
                self.right_box.pack_start(&b2, false, false, 0);
                let a3 = self.clone();
                let g = widgets::icon_button("gear", 36, 19, false, dark, mode, None, move || a3.show_settings_dialog());
                self.right_box.pack_start(&g.area, false, false, 0);
            }
            _ => {
                // 主题切换
                let a1 = self.clone();
                let t = widgets::icon_button(if dark { "sun" } else { "moon" }, 36, 19, false, dark, mode, None, move || {
                    { let mut s = a1.state.borrow_mut(); s.dark = !s.dark; }
                    a1.apply_theme(true);
                    a1.render_home();
                });
                self.right_box.pack_start(&t.area, false, false, 0);
                // 置顶
                let a2 = self.clone();
                let pin = widgets::icon_button("pin", 36, 19, false, dark, mode, None, move || {
                    let now = !a2.state.borrow().pinned; { let mut s = a2.state.borrow_mut(); s.pinned = now; } a2.win.set_keep_above(now); a2.toast(if now { "窗口已置顶" } else { "已取消置顶" });
                });
                self.right_box.pack_start(&pin.area, false, false, 0);
                if mode == Mode::Douyin || mode == Mode::Hongguo {
                    // 刷新：清空当前缓存，抖音重新拉取匿名推荐流，红果重新拉取当前榜单/栏目或搜索结果
                    let a_ref = self.clone();
                    let refresh = text_button("刷新", "ghost-btn", move || {
                        {
                            let mut s = a_ref.state.borrow_mut();
                            if mode == Mode::Douyin { s.dy_loaded_key.clear(); s.dy_error = None; s.dy_refresh_idx = s.dy_refresh_idx.wrapping_add(1); }
                            else { s.hg_loaded_key.clear(); s.hg_error = None; }
                        }
                        a_ref.render_home();
                    });
                    self.right_box.pack_start(&refresh, false, false, 0);
                    if mode == Mode::Hongguo {
                        let a_dl = self.clone();
                        let dl = text_button("下载", "ghost-btn", move || a_dl.show_hg_downloads_dialog());
                        self.right_box.pack_start(&dl, false, false, 0);
                    }
                    let a_imp = self.clone();
                    let imp = text_button("导入", "ghost-btn", move || a_imp.import_local_video());
                    self.right_box.pack_start(&imp, false, false, 0);
                }
                // 登录胶囊
                let a3 = self.clone();
                let l_icon = DrawingArea::new(); l_icon.set_size_request(17, 17);
                l_icon.connect_draw(move |_, cr| { icons::set_hex(cr, 0xffffff, 0.82); icons::draw(cr, "user", 8.5, 8.5, 15.0); gtk::glib::Propagation::Proceed });
                let l_label = Label::new(Some("登录"));
                let lb = GtkBox::new(gtk::Orientation::Horizontal, 6);
                lb.pack_start(&l_icon, false, false, 2); lb.pack_start(&l_label, false, false, 0);
                let login = Button::new(); login.add(&lb); login.style_context().add_class("pill-btn");
                login.connect_clicked(move |_| a3.show_login_dialog());
                self.right_box.pack_start(&login, false, false, 2);
                // 设置
                let a4 = self.clone();
                let g = widgets::icon_button("gear", 36, 19, false, dark, mode, None, move || a4.show_settings_dialog());
                self.right_box.pack_start(&g.area, false, false, 0);
                let _ = app;
            }
        }
        self.right_box.show_all();
    }

    // ---------------- 事件绑定 ----------------
    pub fn wire_events(self: &Rc<Self>) {
        // 品牌下拉菜单：六模式切换
        let menu = Menu::new();
        for m in Mode::ALL {
            let mi = MenuItem::with_label(&format!("Jvideo · {}", m.brand()));
            let a = self.clone();
            mi.connect_activate(move |_| a.switch_mode(m));
            menu.append(&mi);
        }
        menu.show_all();
        self.brand_btn.set_popup(Some(&menu));

        let a = self.clone();
        self.search_entry.connect_activate(move |_| a.do_search());
        let a2 = self.clone();
        // 搜索按钮位于 search-shell 内部：通过遍历 header 查找 Button（简单直接：在构建时保存？这里用 search_entry 激活同样效果，按钮点击通过 grab_focus + activate）
        let _ = a2;
        // 找到搜索按钮并绑定
        if let Some(header) = self.root_box.children().get(0).and_then(|w| w.clone().downcast::<GtkBox>().ok()) {
            if let Some(holder) = header.children().get(1).and_then(|w| w.clone().downcast::<GtkBox>().ok()) {
                if let Some(shell) = holder.children().get(0).and_then(|w| w.clone().downcast::<GtkBox>().ok()) {
                    if let Some(btn) = shell.children().get(2).and_then(|w| w.clone().downcast::<Button>().ok()) {
                        let a3 = self.clone();
                        btn.connect_clicked(move |_| a3.do_search());
                    }
                }
            }
        }

        // dock 绘制与点击
        let hover_idx: Rc<Cell<i32>> = Rc::new(Cell::new(-1));
        let app_d = self.clone();
        let hover_d = hover_idx.clone();
        self.dock.connect_draw(move |area, cr| {
            let w = area.allocated_width() as f64; let h = area.allocated_height() as f64;
            let (dark, mode, active) = { let s = app_d.state.borrow(); (s.dark, s.mode, s.dock_active) };
            let p = pal(dark, mode);
            // 胶囊底
            widgets::rounded_path(cr, 0.0, 0.0, w, h, 30.0);
            if dark { cr.set_source_rgba(18.0 / 255.0, 19.0 / 255.0, 25.0 / 255.0, 0.94); } else { cr.set_source_rgba(1.0, 1.0, 1.0, 0.94); }
            cr.fill_preserve();
            if dark { cr.set_source_rgba(1.0, 1.0, 1.0, 0.10); } else { cr.set_source_rgba(15.0 / 255.0, 23.0 / 255.0, 42.0 / 255.0, 0.08); }
            cr.set_line_width(1.0); cr.stroke();
            let icon_names = app_d.dock_icons();
            let hi = hover_d.get();
            for (i, name) in icon_names.iter().enumerate() {
                let cy = 40.0 + i as f64 * 48.0;
                if i == active || hi == i as i32 {
                    if i == active {
                        if dark { cr.set_source_rgba(1.0, 1.0, 1.0, 0.13); } else { cr.set_source_rgba(15.0 / 255.0, 23.0 / 255.0, 42.0 / 255.0, 0.08); }
                    } else {
                        cr.set_source_rgba(p.hover.0, p.hover.1, p.hover.2, p.hover.3);
                    }
                    widgets::rounded_path(cr, w / 2.0 - 21.0, cy - 21.0, 42.0, 42.0, 13.0); cr.fill();
                }
                let col = if i == active { p.text } else { p.muted };
                cr.set_source_rgba(col.0, col.1, col.2, if i == active { 1.0 } else { 0.82 });
                icons::draw(cr, name, w / 2.0, cy, 20.0);
            }
            gtk::glib::Propagation::Proceed
        });
        let hov_m = hover_idx.clone();
        let app_m = self.clone();
        self.dock.connect_motion_notify_event(move |a, ev| {
            let (_, y) = ev.position();
            {
                let idx = ((y - 16.0) / 48.0).floor() as i32;
                let n = app_m.dock_icons().len() as i32;
                let clamped = if idx >= 0 && idx < n { idx } else { -1 };
                if hov_m.get() != clamped { hov_m.set(clamped); a.queue_draw(); }
            }
            gtk::glib::Propagation::Proceed
        });
        let hov_l = hover_idx.clone();
        self.dock.connect_leave_notify_event(move |a, _| { if hov_l.get() != -1 { hov_l.set(-1); a.queue_draw(); } gtk::glib::Propagation::Proceed });
        let app_c = self.clone();
        self.dock.connect_button_press_event(move |a, ev| {
            if ev.button() == 1 {
                let (_, y) = ev.position();
                {
                    let idx = ((y - 16.0) / 48.0).floor() as i32;
                    let n = app_c.dock_icons().len() as i32;
                    if idx >= 0 && idx < n { let _ = a; app_c.dock_click(idx as usize); }
                }
            }
            gtk::glib::Propagation::Stop
        });

        // 键盘快捷键
        self.win.add_events(gdk::EventMask::KEY_PRESS_MASK);
        let ak = self.clone();
        self.win.connect_key_press_event(move |_, ev| {
            let key = ev.keyval();
            let page = ak.state.borrow().page;
            if key == gdk::keys::constants::Escape {
                if page != Page::Home { ak.go_back(); return gtk::glib::Propagation::Stop; }
            }
            if page == Page::Video {
                if key == gdk::keys::constants::space || key == gdk::keys::constants::KP_Space { ak.video.toggle(); return gtk::glib::Propagation::Stop; }
                if key == gdk::keys::constants::Left { let p = ak.video.position() - 5.0; ak.video.seek(p.max(0.0)); return gtk::glib::Propagation::Stop; }
                if key == gdk::keys::constants::Right { let p = ak.video.position() + 5.0; ak.video.seek(p); return gtk::glib::Propagation::Stop; }
            } else if page == Page::Music {
                if key == gdk::keys::constants::space || key == gdk::keys::constants::KP_Space { ak.toggle_music_play(); return gtk::glib::Propagation::Stop; }
            } else if page == Page::Reader {
                if key == gdk::keys::constants::Right || key == gdk::keys::constants::Page_Down { ak.reader_turn(1); return gtk::glib::Propagation::Stop; }
                if key == gdk::keys::constants::Left || key == gdk::keys::constants::Page_Up { ak.reader_turn(-1); return gtk::glib::Propagation::Stop; }
            }
            gtk::glib::Propagation::Proceed
        });
    }

    pub fn start_image_ticker(self: &Rc<Self>) {
        let app = self.clone();
        glib::timeout_add_local(Duration::from_millis(110), move || {
            if net::images_dirty_take() { queue_redraw_tree(app.win.clone().upcast::<gtk::Widget>().as_ref()); }
            glib::ControlFlow::Continue
        });
    }

    pub fn dock_icons(&self) -> Vec<&'static str> {
        match self.state.borrow().mode {
            Mode::Bili => vec!["history", "compass", "person", "sparkle", "trend", "play-circle", "live", "user"],
            Mode::Douyin => vec!["history", "compass", "sparkle", "grid", "play-circle", "user"],
            Mode::Hongguo => vec!["history", "compass", "grid", "play-circle", "user"],
            Mode::Netease => vec!["history", "compass", "sparkle", "trend", "music", "list"],
            Mode::Fanqie => vec!["history", "compass", "sparkle", "book", "grid"],
            Mode::Weread => vec!["history", "compass", "book", "user"],
        }
    }

    pub fn dock_click(self: &Rc<Self>, idx: usize) {
        let mode = self.state.borrow().mode;
        let icons = self.dock_icons();
        let name = icons.get(idx).copied().unwrap_or("");
        match name {
            "history" => { self.state.borrow_mut().dock_active = idx; self.dock.queue_draw(); self.show_history_dialog(); }
            "user" | "person" => { self.show_login_dialog(); }
            "book" => { if let Some(i) = self.first_visible_book() { self.open_reader(i); } }
            "music" => { self.state.borrow_mut().dock_active = idx; self.dock.queue_draw(); let has = self.state.borrow().songs_title == "搜索"; if self.state.borrow().page != Page::Music || !has { self.render_music_home(true); } }
            "list" => { self.state.borrow_mut().dock_active = idx; self.dock.queue_draw(); self.toast("当前播放列表为空，先从榜单或搜索里选一首歌吧"); }
            "play-circle" => {
                let now = self.state.borrow().now_playing.clone();
                if now.is_some() && self.state.borrow().page == Page::MusicHome { self.open_music_player(); }
                else if mode == Mode::Douyin || mode == Mode::Hongguo { self.play_local_video(0); }
                else { self.toast("暂无正在播放的内容"); }
            }
            "grid" => {
                self.state.borrow_mut().dock_active = idx; self.dock.queue_draw();
                let not_home = self.state.borrow().page != Page::Home; if not_home { self.state.borrow_mut().mode = mode; self.render_home(); }
            }
            "compass" => {
                self.state.borrow_mut().dock_active = idx; self.dock.queue_draw();
                match mode {
                    Mode::Netease => { self.state.borrow_mut().search_active = false; self.render_music_home(true); }
                    Mode::Bili => { let mut s = self.state.borrow_mut(); s.search_active = false; s.bili_view = BiliView::Pgc(0); drop(s); self.render_home(); }
                    _ => { let mut s = self.state.borrow_mut(); s.search_active = false; s.book_filter = 0; s.video_filter = 0; drop(s); self.render_home(); }
                }
            }
            "trend" => {
                self.state.borrow_mut().dock_active = idx; self.dock.queue_draw();
                if mode == Mode::Bili { let mut s = self.state.borrow_mut(); s.search_active = false; s.bili_view = BiliView::Hot; drop(s); self.render_home(); }
                else if mode == Mode::Netease { self.state.borrow_mut().search_active = false; self.render_music_home(true); }
            }
            "sparkle" => {
                self.state.borrow_mut().dock_active = idx; self.dock.queue_draw();
                if mode == Mode::Bili { let mut s = self.state.borrow_mut(); s.search_active = false; s.bili_view = BiliView::Rank; drop(s); self.render_home(); }
                else if mode == Mode::Fanqie || mode == Mode::Weread { self.state.borrow_mut().book_filter = 1; self.render_home(); }
                else { self.toast("已为你展示本地精选内容"); }
            }
            "live" => { self.toast("直播功能需要登录态与额外协议，本 Linux 原生版暂未接入"); }
            _ => {}
        }
    }

    fn first_visible_book(&self) -> Option<usize> {
        let s = self.state.borrow();
        let q = if s.search_active { s.search_query.to_lowercase() } else { String::new() };
        s.books.iter().position(|b| q.is_empty() || b.title.to_lowercase().contains(&q) || b.author.to_lowercase().contains(&q))
    }

    // ---------------- 模式切换 ----------------
    pub fn switch_mode(self: &Rc<Self>, mode: Mode) {
        if let Some(a) = self.state.borrow_mut().alive_video.take() { a.set(false); }
        if let Some(a) = self.state.borrow_mut().alive_music.take() { a.set(false); }
        if let Some(a) = self.state.borrow_mut().alive_reader.take() { a.set(false); }
        self.video.stop();
        self.music.stop();
        {
            let mut s = self.state.borrow_mut();
            let _keep_dark = s.dark;
            s.mode = mode; s.page = Page::Home; s.bili_view = BiliView::Pgc(0); s.bili_tab = 0;
            s.search_active = false; s.search_query = String::new(); s.season = None; s.current_ep = None;
            s.video_filter = 0; s.book_filter = 0; s.now_playing = None; s.songs_title.clear(); s.songs_source.clear();
            s.toplists.clear(); s.playlist = None; s.songs.clear(); s.current_toplist = 0;
            s.hg_detail = None; s.hg_detail_error = None; s.hg_ep_selected = 1;
            s.dock_active = match mode { Mode::Netease => 1, Mode::Fanqie => 1, Mode::Weread => 1, _ => 1 };
        }
        self.search_entry.set_text("");
        self.apply_theme(true);
        self.render_home();
    }

    pub fn go_back(self: &Rc<Self>) {
        let pg = self.state.borrow().page;
        match pg {
            Page::Home => {}
            Page::Season => { self.state.borrow_mut().page = Page::Home; self.render_home(); }
            Page::Video => {
                if let Some(a) = self.state.borrow_mut().alive_video.take() { a.set(false); }
                self.video.stop();
                let ret = self.state.borrow().video_return;
                match ret {
                    VideoReturn::Season(sid) => { self.open_season(sid, false); }
                    VideoReturn::HgDetail => { self.render_hg_detail_current(); }
                    VideoReturn::Home => { self.state.borrow_mut().page = Page::Home; self.render_home(); }
                }
            }
            Page::Music => { self.state.borrow_mut().page = Page::MusicHome; self.render_music_home(false); }
            Page::MusicHome => { self.state.borrow_mut().page = Page::Home; self.render_home(); }
            Page::Reader => {
                if let Some(a) = self.state.borrow_mut().alive_reader.take() { a.set(false); }
                if let Some(a) = self.state.borrow_mut().alive_video.take() { a.set(false); }
                self.video.stop();
                self.state.borrow_mut().page = Page::Home;
                self.render_home();
            }
            Page::HgDetail => { self.state.borrow_mut().page = Page::Home; self.render_home(); }
        }
    }

    // ---------------- 提示 / 对话框 ----------------
    pub fn toast(&self, msg: &str) {
        let gen = self.toast_gen.get().wrapping_add(1);
        self.toast_gen.set(gen);
        self.toast.set_text(msg);
        self.toast.set_visible(true);
        let t = self.toast.clone(); let tg = self.toast_gen.clone();
        glib::timeout_add_local_once(Duration::from_millis(2600), move || { if tg.get() == gen { t.set_visible(false); } });
    }

    pub fn show_login_dialog(self: &Rc<Self>) {
        let mode = self.state.borrow().mode;
        let dlg = Dialog::with_buttons(Some(&format!("Jvideo · {} 账号", mode.brand())), Some(&self.win), gtk::DialogFlags::MODAL, &[("知道了", gtk::ResponseType::Close)]);
        dlg.set_default_size(460, -1);
        let area = dlg.content_area();
        let boxv = GtkBox::new(gtk::Orientation::Vertical, 12);
        boxv.set_margin_start(26); boxv.set_margin_end(26); boxv.set_margin_top(22); boxv.set_margin_bottom(18);
        let title = Label::new(Some(match mode { Mode::Bili => "B 站匿名可用", Mode::Netease => "网易云匿名可用", Mode::Fanqie | Mode::Weread => "本地模式", _ => "离线本地模式" }));
        title.set_halign(Align::Start); title.style_context().add_class("section-title");
        let desc = Label::new(Some(match mode {
            Mode::Bili => "当前版本直接使用 B 站公开匿名接口：番剧索引、番剧详情、剧集播放地址、热门、排行与 WBI 搜索均可使用，不需要登录。大会员专享剧集仍受官方权限限制。",
            Mode::Netease => "当前版本使用网易云公开匿名接口：排行榜、歌单、搜索、双语歌词与免费歌曲试听均可使用。VIP / 无版权歌曲会明确提示无法播放。",
            Mode::Fanqie => "番茄小说云端书城需要官方 App 签名与账号登录，本 Linux 原生版未伪造登录态；当前为本地书库与 TXT 书源，阅读、分页、目录、书签均为原生实现。",
            Mode::Weread => "微信读书云端书架需要微信扫码登录与私有接口，本版本未接入；当前展示本地书架并复用原生双页阅读器。",
            Mode::Douyin => "抖音匿名推荐流已接入：ttwid 匿名设备注册 + a_bogus 签名获取真实推荐视频，支持匿名搜索、封面与大图预览，点击即可用原生 ffmpeg 播放器播放；另保留本地片库与导入。需要账号登录的互动功能未伪造登录态。",
            Mode::Hongguo => "红果 / 西饭公开接口已接入：官网热播榜、真人剧/漫剧/AI剧目录、西饭官方 App 聚合目录、双源搜索、分集详情、原生播放与分集下载均可用，无需登录；锁定分集受来源权限限制。",
        }));
        desc.set_line_wrap(true); desc.set_max_width_chars(48); desc.set_halign(Align::Start); desc.style_context().add_class("detail-desc");
        boxv.pack_start(&title, false, false, 0); boxv.pack_start(&desc, false, false, 0);
        area.pack_start(&boxv, true, true, 0);
        dlg.show_all();
        let dclone = dlg.clone();
        dlg.connect_response(move |_, _| { dclone.close(); });
    }

    pub fn show_settings_dialog(self: &Rc<Self>) {
        let dlg = Dialog::with_buttons(Some("Jvideo 设置"), Some(&self.win), gtk::DialogFlags::MODAL, &[("关闭", gtk::ResponseType::Close)]);
        dlg.set_default_size(480, -1);
        let area = dlg.content_area();
        let boxv = GtkBox::new(gtk::Orientation::Vertical, 12);
        boxv.set_margin_start(26); boxv.set_margin_end(26); boxv.set_margin_top(22); boxv.set_margin_bottom(18);
        let dark = self.state.borrow().dark;
        let t = Label::new(Some("外观")); t.set_halign(Align::Start); t.style_context().add_class("empty-title");
        let row = GtkBox::new(gtk::Orientation::Horizontal, 10);
        let a1 = self.clone();
        let b_dark = text_button("深色", if dark { "accent-btn" } else { "ghost-btn" }, move || { a1.state.borrow_mut().dark = true; a1.apply_theme(true); a1.render_home(); a1.show_settings_dialog(); });
        let a2 = self.clone();
        let b_light = text_button("浅色", if !dark { "accent-btn" } else { "ghost-btn" }, move || { a2.state.borrow_mut().dark = false; a2.apply_theme(true); a2.render_home(); a2.show_settings_dialog(); });
        row.pack_start(&b_dark, false, false, 0); row.pack_start(&b_light, false, false, 0);
        let info = Label::new(Some(&format!(
            "Jvideo Linux 原生版 0.13.0\n纯 Rust + GTK3 / Cairo 原生绘制，不含 WebView / Electron / Python\n按 deepfry666/jvideo（Apache-2.0）源码与界面，合并 mydouyin-native 与 hongguo-native\n\n接口状态：B 站 / 网易云 / 抖音匿名推荐流与搜索 / 红果官网与西饭 App 目录实时可用；番茄 / 微信读书为本地模式\n媒体后端：系统 ffmpeg 解码视频帧 → Cairo 绘制；ffplay 输出声音\n主题：{} · 当前模式：{}",
            if dark { "深色" } else { "浅色" }, self.state.borrow().mode.brand()
        )));
        info.set_halign(Align::Start); info.set_line_wrap(true); info.set_max_width_chars(48); info.style_context().add_class("detail-desc");
        boxv.pack_start(&t, false, false, 0); boxv.pack_start(&row, false, false, 0); boxv.pack_start(&info, false, false, 0);
        area.pack_start(&boxv, true, true, 0);
        dlg.show_all();
        let dc = dlg.clone(); dlg.connect_response(move |_, _| { dc.close(); });
    }

    pub fn show_history_dialog(self: &Rc<Self>) {
        let dlg = Dialog::with_buttons(Some("最近观看与播放"), Some(&self.win), gtk::DialogFlags::MODAL, &[("关闭", gtk::ResponseType::Close)]);
        dlg.set_default_size(560, 420);
        let area = dlg.content_area();
        let outer = GtkBox::new(gtk::Orientation::Vertical, 10);
        outer.set_margin_start(24); outer.set_margin_end(24); outer.set_margin_top(20); outer.set_margin_bottom(16);
        let hist = self.state.borrow().history.clone();
        if hist.is_empty() {
            let l = Label::new(Some("还没有历史记录。去 B 站看一集番剧，或在网易云听一首歌吧。")); l.style_context().add_class("empty-sub"); l.set_halign(Align::Start);
            outer.pack_start(&l, false, false, 0);
        } else {
            let sw = ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE); sw.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic); sw.set_vexpand(true);
            let list = GtkBox::new(gtk::Orientation::Vertical, 8);
            for h in hist.iter().take(40) {
                let rowb = GtkBox::new(gtk::Orientation::Vertical, 2);
                rowb.set_margin_start(4); rowb.set_margin_end(4);
                let badge = Label::new(Some(&format!("[{}]  {}", h.kind, h.title))); badge.set_halign(Align::Start); badge.style_context().add_class("song-title");
                let sub = Label::new(Some(&h.subtitle)); sub.set_halign(Align::Start); sub.style_context().add_class("song-sub");
                rowb.pack_start(&badge, false, false, 0); rowb.pack_start(&sub, false, false, 0);
                list.pack_start(&rowb, false, false, 4);
            }
            sw.add(&list); outer.pack_start(&sw, true, true, 0);
        }
        area.pack_start(&outer, true, true, 0);
        dlg.show_all();
        let dc = dlg.clone(); dlg.connect_response(move |_, _| { dc.close(); });
    }

    pub fn push_history(&self, kind: &str, title: &str, subtitle: &str) {
        let mut s = self.state.borrow_mut();
        s.history.retain(|h| !(h.title == title && h.kind == kind));
        s.history.insert(0, HistoryEntry { kind: kind.into(), title: title.into(), subtitle: subtitle.into() });
        s.history.truncate(60);
    }

    // ---------------- 本地导入 ----------------
    pub fn import_local_video(self: &Rc<Self>) {
        let dlg = gtk::FileChooserDialog::with_buttons(Some("导入本地视频"), Some(&self.win), gtk::FileChooserAction::Open, &[("取消", gtk::ResponseType::Cancel), ("导入", gtk::ResponseType::Accept)]);
        let filter = gtk::FileFilter::new(); filter.set_name(Some("视频文件")); filter.add_mime_type("video/*"); filter.add_pattern("*.mp4"); filter.add_pattern("*.mkv"); filter.add_pattern("*.webm"); filter.add_pattern("*.mov"); filter.add_pattern("*.avi"); filter.add_pattern("*.flv");
        dlg.add_filter(filter);
        if dlg.run() == gtk::ResponseType::Accept {
            if let Some(path) = dlg.file().and_then(|f| f.path()) {
                let p = path.to_string_lossy().to_string();
                let stem = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "本地视频".into());
                let exists = self.state.borrow().local_videos.iter().any(|v| v.path == p);
                if exists { self.toast("该视频已在本地片库中"); }
                else {
                    let tint = widgets::tint_for(&stem, 7);
                    self.state.borrow_mut().local_videos.push(LocalVideo { path: p, title: stem, subtitle: "本地导入".into(), desc: "用户导入的本地视频（原生 ffmpeg 解码播放）".into(), tint, episodes: 1, category: "本地".into(), duration: 0 });
                    let mut s = self.state.borrow_mut(); s.video_filter = 0; s.search_active = false; drop(s);
                    self.toast("已导入本地视频，点击封面即可原生播放");
                    self.render_home();
                }
            }
        }
        dlg.close();
    }

    pub fn import_txt(self: &Rc<Self>) {
        let dlg = gtk::FileChooserDialog::with_buttons(Some("导入本地 TXT 书源"), Some(&self.win), gtk::FileChooserAction::Open, &[("取消", gtk::ResponseType::Cancel), ("导入", gtk::ResponseType::Accept)]);
        let filter = gtk::FileFilter::new(); filter.set_name(Some("文本文件")); filter.add_pattern("*.txt"); filter.add_pattern("*.md"); dlg.add_filter(filter);
        if dlg.run() == gtk::ResponseType::Accept {
            if let Some(path) = dlg.file().and_then(|f| f.path()) {
                let p = path.to_string_lossy().to_string();
                let stem = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "本地书籍".into());
                match books::parse_txt(&stem, &p) {
                    Ok(mut b) => {
                        b.words = books::count_words(&b);
                        self.state.borrow_mut().books.push(b);
                        self.toast(&format!("已导入《{}》", stem));
                        self.render_home();
                    }
                    Err(e) => self.toast(&e),
                }
            }
        }
        dlg.close();
    }

    // ---------------- 首页渲染 ----------------
    pub fn render_home(self: &Rc<Self>) {
        self.header.show_all();
        let mut old_alive = Vec::new();
        {
            let mut s = self.state.borrow_mut();
            for a in [s.alive_video.take(), s.alive_music.take(), s.alive_reader.take()] { if let Some(a) = a { old_alive.push(a); } }
        }
        for a in old_alive { a.set(false); }
        if self.state.borrow().page == Page::Video { self.video.stop(); }
        {
            let mut s = self.state.borrow_mut(); s.page = Page::Home; s.gen += 1;
        }
        self.sidebar.show_all();
        self.clear_content();
        let mode = self.state.borrow().mode;
        if mode == Mode::Netease { self.render_music_home(true); return; }
        // 统一页面骨架：顶部 tabs/chips + 滚动内容
        let page_root = GtkBox::new(gtk::Orientation::Vertical, 0);
        let page_shell = GtkBox::new(gtk::Orientation::Vertical, 0);
        page_shell.set_margin_start(26); page_shell.set_margin_end(30); page_shell.set_margin_top(2);
        let holder = GtkBox::new(gtk::Orientation::Vertical, 0);
        holder.set_hexpand(true); holder.set_vexpand(true);
        let scroll = ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
        scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
        scroll.set_vexpand(true); scroll.set_hexpand(true);
        scroll.add(&holder);

        match mode {
            Mode::Bili => {
                let tabs_wrap = GtkBox::new(gtk::Orientation::Horizontal, 0);
                tabs_wrap.set_margin_start(4); tabs_wrap.set_margin_top(6); tabs_wrap.set_margin_bottom(8);
                let view = self.state.borrow().bili_view;
                let search_active = self.state.borrow().search_active;
                if search_active {
                    let q = self.state.borrow().search_query.clone();
                    let a = self.clone();
                    let backb = text_button("‹ 返回榜单", "ghost-btn", move || { a.state.borrow_mut().search_active = false; a.state.borrow_mut().bili_view = BiliView::Pgc(0); a.render_home(); });
                    tabs_wrap.pack_start(&backb, false, false, 0);
                    let lab = Label::new(Some(&format!("搜索 “{}”", q))); lab.style_context().add_class("section-title"); lab.set_margin_start(16);
                    lab.set_valign(Align::Center);
                    tabs_wrap.pack_start(&lab, false, false, 0);
                } else {
                    let mut items: Vec<(&str, BiliView)> = Vec::new();
                    if view == BiliView::Hot { items.push(("热门", BiliView::Hot)); }
                    if view == BiliView::Rank { items.push(("排行", BiliView::Rank)); }
                    for (i, name) in ["番剧", "国创", "纪录片", "电影", "电视剧", "综艺"].iter().enumerate() { items.push((*name, BiliView::Pgc(i))); }
                    for (name, v) in items {
                        let active = v == view;
                        let label = Label::new(Some(name));
                        let btn = Button::new(); btn.add(&label);
                        btn.style_context().add_class("tab-btn");
                        if active { btn.style_context().add_class("active"); btn.set_can_focus(false); }
                        btn.set_valign(Align::Center);
                        btn.set_focus_on_click(false);
                        let a = self.clone();
                        btn.connect_clicked(move |_| {
                            { let mut s = a.state.borrow_mut(); s.search_active = false; s.bili_view = v; s.dock_active = 1; }
                            a.dock.queue_draw();
                            a.render_home();
                        });
                        tabs_wrap.pack_start(&btn, false, false, 0);
                    }
                }
                page_shell.pack_start(&tabs_wrap, false, false, 0);
                page_shell.pack_start(&scroll, true, true, 0);
                page_root.pack_start(&page_shell, true, true, 0);
                self.content.pack_start(&page_root, true, true, 0);
                page_root.show_all();
                self.load_bili_grid(holder);
            }
            Mode::Douyin => {
                let names = ["推荐", "本地片库"];
                let tabs_wrap = GtkBox::new(gtk::Orientation::Horizontal, 0);
                tabs_wrap.set_margin_start(4); tabs_wrap.set_margin_top(6); tabs_wrap.set_margin_bottom(8);
                let active_idx = self.state.borrow().video_filter.min(names.len() - 1);
                for (i, name) in names.iter().enumerate() {
                    let label = Label::new(Some(name));
                    let btn = Button::new(); btn.add(&label);
                    btn.style_context().add_class("tab-btn");
                    if i == active_idx { btn.style_context().add_class("active"); }
                    btn.set_can_focus(false); btn.set_focus_on_click(false); btn.set_valign(Align::Center);
                    let a = self.clone();
                    btn.connect_clicked(move |_| { a.state.borrow_mut().video_filter = i; a.state.borrow_mut().dock_active = 1; a.render_home(); });
                    tabs_wrap.pack_start(&btn, false, false, 0);
                }
                let hint = if self.state.borrow().search_active { format!("抖音搜索 “{}”", self.state.borrow().search_query) } else { "匿名推荐流 · ttwid + a_bogus 签名 · 点击卡片原生播放".to_string() };
                let hint_l = Label::new(Some(&hint)); hint_l.style_context().add_class("faint"); hint_l.set_valign(Align::Center); hint_l.set_margin_start(10);
                tabs_wrap.pack_start(&hint_l, false, false, 0);
                let hscroll = ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
                hscroll.set_policy(gtk::PolicyType::Automatic, gtk::PolicyType::Never);
                hscroll.set_propagate_natural_height(true);
                hscroll.set_size_request(-1, 48);
                hscroll.add(&tabs_wrap);
                page_shell.pack_start(&hscroll, false, false, 0);
                page_shell.pack_start(&scroll, true, true, 0);
                page_root.pack_start(&page_shell, true, true, 0);
                self.content.pack_start(&page_root, true, true, 0);
                page_root.show_all();
                self.fill_douyin_grid(&holder);
            }
            Mode::Hongguo => {
                let tabs_wrap = GtkBox::new(gtk::Orientation::Horizontal, 0);
                tabs_wrap.set_margin_start(4); tabs_wrap.set_margin_top(6); tabs_wrap.set_margin_bottom(8);
                let names = ["热播榜", "真人剧", "漫剧", "AI剧", "西饭目录", "本地片库"];
                let active_idx = self.state.borrow().video_filter.min(names.len() - 1);
                for (i, name) in names.iter().enumerate() {
                    let label = Label::new(Some(name));
                    let btn = Button::new(); btn.add(&label);
                    btn.style_context().add_class("tab-btn");
                    if i == active_idx { btn.style_context().add_class("active"); }
                    btn.set_can_focus(false); btn.set_focus_on_click(false); btn.set_valign(Align::Center);
                    let a = self.clone();
                    btn.connect_clicked(move |_| { a.state.borrow_mut().video_filter = i; a.state.borrow_mut().dock_active = 1; a.render_home(); });
                    tabs_wrap.pack_start(&btn, false, false, 0);
                }
                let hint = if self.state.borrow().search_active { format!("红果 + 西饭双源搜索 “{}”", self.state.borrow().search_query) } else { "红果官网公开目录 + 西饭官方 App 聚合目录".to_string() };
                let hint_l = Label::new(Some(&hint));
                hint_l.style_context().add_class("faint"); hint_l.set_valign(Align::Center); hint_l.set_margin_start(10);
                tabs_wrap.pack_start(&hint_l, false, false, 0);
                let hscroll = ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
                hscroll.set_policy(gtk::PolicyType::Automatic, gtk::PolicyType::Never);
                hscroll.set_propagate_natural_height(true);
                hscroll.set_size_request(-1, 48);
                hscroll.add(&tabs_wrap);
                page_shell.pack_start(&hscroll, false, false, 0);
                page_shell.pack_start(&scroll, true, true, 0);
                page_root.pack_start(&page_shell, true, true, 0);
                self.content.pack_start(&page_root, true, true, 0);
                page_root.show_all();
                self.fill_hongguo_grid(&holder);
            }
            Mode::Fanqie | Mode::Weread => {
                let is_wx = mode == Mode::Weread;
                let bar = GtkBox::new(gtk::Orientation::Horizontal, 0);
                bar.set_margin_start(4); bar.set_margin_top(8); bar.set_margin_bottom(12);
                let names: Vec<&str> = if is_wx { vec!["全部", "在读", "已读完"] } else { vec!["推荐", "热门", "出版", "分类"] };
                let active_idx = self.state.borrow().book_filter;
                for (i, name) in names.iter().enumerate() {
                    let label = Label::new(Some(name));
                    let btn = Button::new(); btn.add(&label);
                    btn.style_context().add_class(if is_wx { "tab-btn" } else { "chip-btn" });
                    if i == active_idx { btn.style_context().add_class("active"); }
                    btn.set_can_focus(false); btn.set_focus_on_click(false);
                    let a = self.clone();
                    btn.connect_clicked(move |_| { let mut s = a.state.borrow_mut(); s.book_filter = i; s.dock_active = 1; drop(s); a.render_home(); });
                    bar.pack_start(&btn, false, false, 0);
                }
                if is_wx {
                    let hint = Label::new(Some("本地书架 · 微信读书云端同步未接入，点击封面即可原生阅读"));
                    hint.style_context().add_class("faint"); hint.set_valign(Align::Center);
                    bar.pack_start(&hint, false, false, 12);
                } else {
                    let hint = Label::new(Some("本地书库 · 支持导入 TXT，原生双页阅读"));
                    hint.style_context().add_class("faint"); hint.set_valign(Align::Center);
                    bar.pack_end(&hint, false, false, 6);
                }
                page_shell.pack_start(&bar, false, false, 0);
                page_shell.pack_start(&scroll, true, true, 0);
                page_root.pack_start(&page_shell, true, true, 0);
                self.content.pack_start(&page_root, true, true, 0);
                page_root.show_all();
                self.fill_book_grid(&holder);
            }
            Mode::Netease => {}
        }
    }

    /// 在后台线程执行阻塞任务，再回到 GTK 主线程执行回调（不跨线程传递 Rc）。
    pub fn spawn_bg<T: Send + 'static, F, C>(self: &Rc<Self>, f: F, cb: C)
    where
        F: FnOnce() -> T + Send + 'static,
        C: FnOnce(&Rc<Self>, T) + 'static,
    {
        let (tx, rx) = std::sync::mpsc::channel::<T>();
        std::thread::spawn(move || { let _ = tx.send(f()); });
        let app = self.clone();
        let mut cb = Some(cb);
        glib::timeout_add_local(Duration::from_millis(40), move || {
            match rx.try_recv() {
                Ok(v) => { if let Some(c) = cb.take() { c(&app, v); } glib::ControlFlow::Break }
                Err(std::sync::mpsc::TryRecvError::Empty) => glib::ControlFlow::Continue,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => glib::ControlFlow::Break,
            }
        });
    }

    pub fn clear_content(&self) {
        for c in self.content.children() { self.content.remove(&c); }
    }

    // ---------------- B 站网格加载 ----------------
    pub fn load_bili_grid(self: &Rc<Self>, holder: GtkBox) {
        for c in holder.children() { holder.remove(&c); }
        let loading = Label::new(Some("正在加载 B 站内容…")); loading.style_context().add_class("loading"); loading.set_margin_top(140); loading.set_halign(Align::Center);
        holder.pack_start(&loading, false, false, 0); holder.show_all();
        let (view, token, query) = { let s = self.state.borrow(); (s.bili_view, s.gen, s.search_query.clone()) };
        self.spawn_bg(move || {
            let result = match view {
                BiliView::Pgc(idx) => {
                    let st = [1u32, 4, 3, 2, 5, 7][idx.min(5)];
                    net::bili_pgc_index(st, 1).map(|(items, _)| items)
                }
                BiliView::Hot => net::bili_popular(1).map(|(items, _)| items),
                BiliView::Rank => net::bili_ranking(0),
                BiliView::Search => net::bili_search(&query, 1),
            };
            (view, token, result)
        }, move |app, (view, token, result)| {
            if app.state.borrow().gen != token || app.state.borrow().page != Page::Home || app.state.borrow().mode != Mode::Bili { return; }
            app.fill_bili_grid(&holder, result, view);
        });
    }

    pub fn fill_bili_grid(self: &Rc<Self>, holder: &GtkBox, result: Result<Vec<CardItem>, String>, view: BiliView) {
        for c in holder.children() { holder.remove(&c); }
        match result {
            Err(e) => {
                let boxv = GtkBox::new(gtk::Orientation::Vertical, 10);
                boxv.set_margin_top(130); boxv.set_halign(Align::Center);
                let t = Label::new(Some("加载失败")); t.style_context().add_class("empty-title");
                let sub = Label::new(Some(&e)); sub.style_context().add_class("empty-sub"); sub.set_line_wrap(true); sub.set_max_width_chars(44);
                let a = self.clone(); let hv = holder.clone();
                let btn = text_button("重新加载", "ghost-btn", move || { a.load_bili_grid(hv.clone()); });
                btn.set_halign(Align::Center);
                boxv.pack_start(&t, false, false, 0); boxv.pack_start(&sub, false, false, 0); boxv.pack_start(&btn, false, false, 6);
                holder.pack_start(&boxv, false, false, 0); holder.show_all();
            }
            Ok(items) if items.is_empty() => {
                let t = Label::new(Some("没有找到内容，换个关键词或标签试试")); t.style_context().add_class("empty-sub"); t.set_margin_top(140); t.set_halign(Align::Center);
                holder.pack_start(&t, false, false, 0); holder.show_all();
            }
            Ok(items) => {
                let win_w = self.window_width() as f64;
                let total_w = (win_w - 190.0).max(900.0);
                let poster = matches!(view, BiliView::Pgc(_));
                let flow = FlowBox::new();
                flow.set_selection_mode(gtk::SelectionMode::None);
                flow.set_homogeneous(true);
                flow.set_column_spacing(16);
                flow.set_row_spacing(18);
                flow.set_valign(Align::Start);
                flow.set_halign(Align::Center);
                flow.set_margin_top(6); flow.set_margin_bottom(36);
                if poster {
                    flow.set_max_children_per_line(5);
                    let cw = ((total_w - 4.0 * 16.0 - 12.0) / 5.0).clamp(190.0, 310.0);
                    let ch = (cw * 1.32).round();
                    for it in items {
                        let card = widgets::cover_card(self, it, widgets::CardOpts::new(cw as i32, ch as i32, false));
                        flow.add(&card);
                    }
                } else {
                    flow.set_max_children_per_line(3);
                    let cw = ((total_w - 2.0 * 18.0) / 3.0).clamp(260.0, 480.0);
                    let cover_h = cw * 9.0 / 16.0;
                    for it in items {
                        let card = widgets::cover_card(self, it, widgets::CardOpts::new(cw as i32, (cover_h + 46.0) as i32, true));
                        flow.add(&card);
                    }
                }
                holder.pack_start(&flow, false, false, 0);
                holder.show_all();
            }
        }
    }

    // ---------------- 抖音 / 红果本地片库 ----------------
    fn filtered_local_videos(&self) -> Vec<usize> {
        let s = self.state.borrow();
        let mode = s.mode;
        let q = if s.search_active { s.search_query.to_lowercase() } else { String::new() };
        let filter_name: Option<String> = None;
        let _ = mode;
        let mut idxs: Vec<usize> = s.local_videos.iter().enumerate().filter(|(i, v)| {
            let ok_cat = match &filter_name {
                None => true,
                Some(f) => &v.category == f || (f == "公开课" && v.category == "知识") || (f == "本地" && v.subtitle == "本地导入") || (f == "真人剧" && (*i < 3)) || (f == "漫剧" && (*i >= 3)),
            };
            let ok_q = q.is_empty() || v.title.to_lowercase().contains(&q) || v.desc.to_lowercase().contains(&q) || v.subtitle.to_lowercase().contains(&q);
            ok_cat && ok_q
        }).map(|(i, _)| i).collect();
        idxs
    }

    fn local_card_item(&self, vi: usize) -> CardItem {
        let s = self.state.borrow();
        let v = &s.local_videos[vi];
        let mut c = CardItem::blank(&v.title);
        c.subtitle = v.subtitle.clone(); c.desc = v.desc.clone(); c.tint = v.tint; c.duration = v.duration;
        c.extra = format!("全{}集", v.episodes);
        c.style = if s.mode == Mode::Douyin { CardStyle::Landscape } else { CardStyle::Poster };
        c.action = CardAction::LocalVideo { index: vi };
        c
    }

    pub fn fill_douyin_local_grid(self: &Rc<Self>, holder: &GtkBox) {
        for c in holder.children() { holder.remove(&c); }
        let idxs = self.filtered_local_videos();
        let boxv = GtkBox::new(gtk::Orientation::Vertical, 8);
        boxv.set_halign(Align::Center);
        boxv.set_margin_top(2); boxv.set_margin_bottom(30);
        if idxs.is_empty() {
            let t = Label::new(Some("这个分类下暂无本地短片")); t.style_context().add_class("empty-title"); t.set_margin_top(120);
            let sub = Label::new(Some("点击右上角「导入」添加本地视频，或切回「全部」")); sub.style_context().add_class("empty-sub");
            boxv.pack_start(&t, false, false, 0); boxv.pack_start(&sub, false, false, 0);
        } else {
            let win_w = self.window_width() as f64;
            let total_w = (win_w - 190.0).max(900.0).min(1740.0);
            let feat_h_target = total_w * 0.34;
            let side_w = (feat_h_target * 0.62).clamp(280.0, 480.0);
            let feat_w = total_w - side_w - 16.0;
            let feat_h = feat_w * 9.0 / 16.0;
            let side_h = (feat_h - 12.0) / 2.0;
            let feature_idx = idxs[0];
            let feat = widgets::cover_card(self, self.local_card_item(feature_idx), widgets::CardOpts::new(feat_w as i32, feat_h as i32, false).feature());
            let toprow = GtkBox::new(gtk::Orientation::Horizontal, 16);
            toprow.set_halign(Align::Center);
            toprow.pack_start(&feat, false, false, 0);
            let side_col = GtkBox::new(gtk::Orientation::Vertical, 12);
            for k in 1..idxs.len().min(3) {
                let c = widgets::cover_card(self, self.local_card_item(idxs[k]), widgets::CardOpts::new(side_w as i32, (side_h) as i32, false).feature());
                side_col.pack_start(&c, false, false, 0);
            }
            if idxs.len() == 1 {
                let tip = Label::new(Some("导入更多本地视频，这里会出现双列推荐")); tip.style_context().add_class("faint"); tip.set_margin_top(40);
                side_col.pack_start(&tip, false, false, 0);
            }
            toprow.pack_start(&side_col, false, false, 0);
            boxv.pack_start(&toprow, false, false, 8);
            if idxs.len() > 3 {
                let title_row = GtkBox::new(gtk::Orientation::Horizontal, 8);
                title_row.set_halign(Align::Start); title_row.set_margin_top(18); title_row.set_margin_bottom(4);
                let t = Label::new(Some("更多推荐")); t.style_context().add_class("section-title");
                title_row.pack_start(&t, false, false, 0);
                boxv.pack_start(&title_row, false, false, 0);
                let flow = FlowBox::new();
                flow.set_selection_mode(gtk::SelectionMode::None);
                flow.set_homogeneous(true); flow.set_max_children_per_line(3);
                flow.set_column_spacing(18); flow.set_row_spacing(16);
                flow.set_halign(Align::Center); flow.set_valign(Align::Start);
                let cw = ((total_w - 2.0 * 18.0) / 3.0).clamp(260.0, 480.0);
                let ch = cw * 9.0 / 16.0 + 46.0;
                for vi in idxs.iter().skip(3) {
                    let c = widgets::cover_card(self, self.local_card_item(*vi), widgets::CardOpts::new(cw as i32, ch as i32, true));
                    flow.add(&c);
                }
                boxv.pack_start(&flow, false, false, 0);
            }
        }
        holder.pack_start(&boxv, false, false, 0); holder.show_all();
    }

    pub fn fill_hongguo_local_grid(self: &Rc<Self>, holder: &GtkBox) {
        for c in holder.children() { holder.remove(&c); }
        let idxs = self.filtered_local_videos();
        if idxs.is_empty() {
            let boxv = GtkBox::new(gtk::Orientation::Vertical, 10); boxv.set_margin_top(130); boxv.set_halign(Align::Center);
            let t = Label::new(Some("这个栏目暂无本地短剧")); t.style_context().add_class("empty-title");
            let sub = Label::new(Some("点击右上角「导入」添加本地视频，或切回「推荐」")); sub.style_context().add_class("empty-sub");
            boxv.pack_start(&t, false, false, 0); boxv.pack_start(&sub, false, false, 0);
            holder.pack_start(&boxv, false, false, 0); holder.show_all(); return;
        }
        let win_w = self.window_width() as f64;
        let total_w = (win_w - 190.0).max(900.0);
        let flow = FlowBox::new();
        flow.set_selection_mode(gtk::SelectionMode::None);
        flow.set_homogeneous(true); flow.set_max_children_per_line(5);
        flow.set_column_spacing(16); flow.set_row_spacing(22);
        flow.set_halign(Align::Center); flow.set_valign(Align::Start);
        flow.set_margin_top(4); flow.set_margin_bottom(36);
        let cw = ((total_w - 4.0 * 16.0 - 12.0) / 5.0).clamp(190.0, 310.0);
        let cover_h = (cw * 1.18).round();
        for vi in idxs {
            let mut item = self.local_card_item(vi);
            item.style = CardStyle::Poster;
            let c = widgets::cover_card(self, item, widgets::CardOpts::new(cw as i32, (cover_h + 46.0) as i32, true));
            flow.add(&c);
        }
        holder.pack_start(&flow, false, false, 0); holder.show_all();
    }

    // ---------------- 书城网格 ----------------
    fn fill_book_grid(self: &Rc<Self>, holder: &GtkBox) {
        for c in holder.children() { holder.remove(&c); }
        let (mode, filter, search_active, query, books) = { let s = self.state.borrow(); (s.mode, s.book_filter, s.search_active, s.search_query.to_lowercase(), s.books.clone()) };
        let is_wx = mode == Mode::Weread;
        let mut idxs: Vec<usize> = books.iter().enumerate().filter(|(_, b)| {
            let qok = !search_active || b.title.to_lowercase().contains(&query) || b.author.to_lowercase().contains(&query) || b.intro.to_lowercase().contains(&query) || b.category.to_lowercase().contains(&query);
            let fok = if is_wx { match filter { 1 => true, 2 => false, _ => true } } else { match filter { 1 => true, 2 => b.local_path.is_none(), _ => true } };
            qok && fok
        }).map(|(i, _)| i).collect();
        if !is_wx && filter == 1 { idxs.sort_by(|a, b| books[*b].score.cmp(&books[*a].score)); }
        if !is_wx && filter == 3 { idxs.sort_by(|a, b| books[*a].category.cmp(&books[*b].category)); }
        let top = GtkBox::new(gtk::Orientation::Vertical, 8);
        top.set_halign(Align::Center);
        top.set_margin_top(2); top.set_margin_bottom(32);
        if search_active {
            let lab = Label::new(Some(&format!("搜索 “{}” · {} 本", self.state.borrow().search_query, idxs.len())));
            lab.style_context().add_class("meta"); lab.set_halign(Align::Center);
            top.pack_start(&lab, false, false, 4);
        }
        if idxs.is_empty() {
            let t = Label::new(Some("没有找到匹配的书")); t.style_context().add_class("empty-title"); t.set_margin_top(100); t.set_halign(Align::Center);
            let sub = Label::new(Some("可以点击右上角导入本地 TXT 书源")); sub.style_context().add_class("empty-sub"); sub.set_halign(Align::Center);
            top.pack_start(&t, false, false, 0); top.pack_start(&sub, false, false, 0);
        } else {
            let win_w = self.window_width() as f64;
            let total_w = (win_w - 190.0).max(900.0);
            let flow = FlowBox::new();
            flow.set_selection_mode(gtk::SelectionMode::None);
            flow.set_homogeneous(true); flow.set_max_children_per_line(if is_wx { 5 } else { 6 });
            flow.set_column_spacing(if is_wx { 18 } else { 14 }); flow.set_row_spacing(20);
            flow.set_halign(Align::Center); flow.set_valign(Align::Start);
            let cols = if is_wx { 5.0 } else { 6.0 };
            let spacing = if is_wx { 18.0 } else { 14.0 };
            let cw = (((total_w - (cols - 1.0) * spacing - 10.0) / cols) - if is_wx { 0.0 } else { 14.0 }).clamp(140.0, 260.0);
            let cover_h = (cw * if is_wx { 1.42 } else { 1.40 }).round();
            for bi in idxs {
                let b = &books[bi];
                let mut item = CardItem::blank(&b.title);
                item.subtitle = format!("{} · {}", b.author, b.category);
                item.score = b.score.clone();
                item.tint = b.tint;
                item.style = CardStyle::Book;
                item.action = CardAction::Book { index: bi };
                item.desc = b.intro.clone();
                let card = widgets::cover_card(self, item, widgets::CardOpts { w: cw as i32, h: (cover_h + 46.0) as i32, show_title: true, feature: false, wechat: is_wx, category: false });
                flow.add(&card);
            }
            top.pack_start(&flow, false, false, 0);
        }
        holder.pack_start(&top, false, false, 0); holder.show_all();
    }

    // ---------------- 搜索 ----------------
    pub fn do_search(self: &Rc<Self>) {
        let keyword = self.search_entry.text().trim().to_string();
        let mode = self.state.borrow().mode;
        if keyword.is_empty() {
            self.state.borrow_mut().search_active = false;
            if mode == Mode::Netease { self.render_music_home(true); } else { self.render_home(); }
            return;
        }
        if mode == Mode::Bili && keyword.to_uppercase().starts_with("BV") {
            let bvid = keyword.split_whitespace().next().unwrap_or("").to_uppercase();
            if bvid.len() >= 10 {
                self.spawn_bg(move || net::bili_view(&bvid), move |a, r| {
                    match r {
                        Ok(d) => a.play_ugc(d.bvid, d.cid, d.title, d.author, d.cover, d.duration),
                        Err(e) => a.toast(&e),
                    }
                });
                return;
            }
        }
        { let mut s = self.state.borrow_mut(); s.search_active = true; s.search_query = keyword; if mode == Mode::Douyin || mode == Mode::Hongguo { s.video_filter = 0; } }
        match mode {
            Mode::Bili => { self.state.borrow_mut().bili_view = BiliView::Search; self.render_home(); }
            Mode::Netease => { self.render_music_home(true); }
            _ => { self.render_home(); }
        }
    }

    // ---------------- 卡片动作分发 ----------------
    pub fn on_card_action(self: &Rc<Self>, action: CardAction) {
        match action {
            CardAction::Pgc { season_id } => self.open_season(season_id, true),
            CardAction::Ugc { bvid, cid, title, author, cover, duration } => self.play_ugc(bvid, cid, title, author, cover, duration),
            CardAction::Episode { ep_id, cid, title, season_title, cover, duration } => {
                if let Some(season) = self.state.borrow().season.clone() {
                    if let Some(ep) = season.episodes.iter().chain(season.sections.iter().flat_map(|(_, e)| e.iter())).find(|e| e.ep_id == ep_id).cloned() {
                        self.play_episode(ep, season_title, cover);
                    } else {
                        self.play_episode(Episode { ep_id, cid, title, long_title: String::new(), cover: cover.clone(), badge: String::new(), duration }, season_title, cover);
                    }
                }
            }
            CardAction::Song { index } => self.play_song(index),
            CardAction::Book { index } => self.open_reader(index),
            CardAction::LocalVideo { index } => self.play_local_video(index),
            CardAction::DyVideo { index } => self.play_dy_video(index),
            CardAction::HgSeries { index } => self.open_hg_detail_by_index(index),
        }
    }
}

pub fn text_button(label: &str, class: &str, on_click: impl Fn() + 'static) -> Button {
    let b = Button::new();
    let l = Label::new(Some(label));
    b.add(&l);
    b.style_context().add_class(class);
    b.set_valign(Align::Center);
    b.connect_clicked(move |_| on_click());
    b
}

/// 递归重绘整棵控件树（GTK3 中对顶层 queue_draw 不会触发独立 GdkWindow 子控件重绘）
pub fn queue_redraw_tree(w: &gtk::Widget) {
    w.queue_draw();
    if let Some(c) = w.dynamic_cast_ref::<gtk::Container>() {
        for ch in c.children() { queue_redraw_tree(&ch); }
    }
}
