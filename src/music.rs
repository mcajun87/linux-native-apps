//! 网易云音乐：真实匿名接口的榜单/歌单/搜索页 + 全屏双语滚动歌词播放器（原生控件 + Cairo 封面/进度条）。
use gtk::prelude::*;
use gtk::cairo::{self, Format, ImageSurface};
use gtk::{Align, Box as GtkBox, Button, DrawingArea, EventBox, Label, Overlay, ScrolledWindow};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::mpsc;
use std::time::Duration;

use crate::app::{text_button, App, Page};
use crate::net::{self, LyricLine, Lyrics, Playlist, Song, TopList};
use crate::theme::Mode;
use crate::widgets;

fn wait_channel<T: Send + 'static>(rx: mpsc::Receiver<T>, mut cb: impl FnMut(T) + 'static) {
    gtk::glib::timeout_add_local(Duration::from_millis(80), move || match rx.try_recv() {
        Ok(v) => { cb(v); gtk::glib::ControlFlow::Break }
        Err(mpsc::TryRecvError::Empty) => gtk::glib::ControlFlow::Continue,
        Err(mpsc::TryRecvError::Disconnected) => gtk::glib::ControlFlow::Break,
    });
}

impl App {
    // ====================== 网易云发现页 ======================
    pub fn render_music_home(self: &Rc<Self>, _reload: bool) {
        self.header.show_all();
        if let Some(a) = self.state.borrow_mut().alive_music.take() { a.set(false); }
        { let mut s = self.state.borrow_mut(); s.page = Page::MusicHome; s.gen += 1; }
        self.sidebar.show_all();
        self.clear_content();
        let token = self.state.borrow().gen;

        let page = GtkBox::new(gtk::Orientation::Vertical, 0);
        let shell = GtkBox::new(gtk::Orientation::Vertical, 0);
        shell.set_margin_start(14); shell.set_margin_end(30); shell.set_margin_top(2); shell.set_margin_bottom(8);
        shell.set_vexpand(true);
        let main_row = GtkBox::new(gtk::Orientation::Horizontal, 18);
        main_row.set_vexpand(true);
        // 左侧榜单栏
        let left_box = GtkBox::new(gtk::Orientation::Vertical, 8);
        left_box.set_size_request(238, -1);
        let ltitle = Label::new(Some("排行榜")); ltitle.style_context().add_class("section-title"); ltitle.set_halign(Align::Start); ltitle.set_margin_start(6);
        left_box.pack_start(&ltitle, false, false, 6);
        let left_scroll = ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
        left_scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic); left_scroll.set_vexpand(true);
        let left_holder = GtkBox::new(gtk::Orientation::Vertical, 4);
        left_scroll.add(&left_holder);
        left_box.pack_start(&left_scroll, true, true, 0);
        main_row.pack_start(&left_box, false, false, 0);
        // 右侧歌单/歌曲
        let right_holder = GtkBox::new(gtk::Orientation::Vertical, 0);
        right_holder.set_hexpand(true); right_holder.set_vexpand(true);
        main_row.pack_start(&right_holder, true, true, 0);
        shell.pack_start(&main_row, true, true, 0);
        page.pack_start(&shell, true, true, 0);

        // 底部迷你播放条（音乐播放中时显示）
        let now_playing = self.state.borrow().now_playing.clone();
        if let Some(song) = now_playing {
            let mini = self.build_mini_bar(&song);
            page.pack_end(&mini, false, false, 0);
        }
        self.content.pack_start(&page, true, true, 0);
        page.show_all();

        // 1) 榜单列表
        let have_top = !self.state.borrow().toplists.is_empty();
        if have_top {
            self.fill_toplists(&left_holder);
        } else {
            let l = Label::new(Some("正在加载网易云排行榜…")); l.style_context().add_class("loading"); l.set_margin_top(14); l.set_halign(Align::Center);
            left_holder.pack_start(&l, false, false, 0); left_holder.show_all();
            let app = self.clone(); let lh = left_holder.clone(); let rh = right_holder.clone();
            let (tx, rx) = mpsc::channel::<Result<Vec<TopList>, String>>();
            std::thread::spawn(move || { let _ = tx.send(net::ne_toplist()); });
            wait_channel(rx, move |r| {
                if app.state.borrow().gen != token || app.state.borrow().page != Page::MusicHome { return; }
                match r {
                    Ok(list) => {
                        { let mut s = app.state.borrow_mut(); s.toplists = list.clone(); if s.current_toplist == 0 { s.current_toplist = list.first().map(|t| t.id).unwrap_or(0); } }
                        app.fill_toplists(&lh);
                        let not_search = !app.state.borrow().search_active; if not_search { app.load_music_playlist(&rh); }
                    }
                    Err(e) => { show_empty(&lh, "排行榜加载失败", &e); }
                }
            });
        }

        // 2) 搜索或当前榜单歌单
        let is_search_active = self.state.borrow().search_active;
        if is_search_active {
            let q = self.state.borrow().search_query.clone();
            show_loading(&right_holder, &format!("正在搜索 “{}”…", q));
            let app = self.clone(); let rh = right_holder.clone();
            let (tx, rx) = mpsc::channel::<Result<Vec<Song>, String>>();
            let q_thread = q.clone();
            std::thread::spawn(move || { let _ = tx.send(net::ne_search(&q_thread)); });
            wait_channel(rx, move |r| {
                if app.state.borrow().gen != token || app.state.borrow().page != Page::MusicHome { return; }
                match r {
                    Ok(songs) => {
                        { let mut s = app.state.borrow_mut(); s.songs = songs; s.songs_title = "搜索".into(); s.songs_sub = format!("搜索 “{}” 的结果", q); s.songs_source = "search".into(); s.playlist = None; }
                        app.fill_music_right(&rh);
                    }
                    Err(e) => show_empty(&rh, "搜索失败", &e),
                }
            });
        } else if have_top || self.state.borrow().current_toplist != 0 {
            // 若榜单也在加载中，等榜单回调再触发；这里只在已有榜单时加载
            if have_top {
                let need = { let s = self.state.borrow(); s.playlist.as_ref().map(|p| p.id != s.current_toplist).unwrap_or(true) || s.songs.is_empty() };
                if need {
                    self.load_music_playlist(&right_holder);
                } else {
                    self.fill_music_right(&right_holder);
                }
            }
        }
    }

    fn fill_toplists(self: &Rc<Self>, holder: &GtkBox) {
        for c in holder.children() { holder.remove(&c); }
        let (list, cur) = { let s = self.state.borrow(); (s.toplists.clone(), s.current_toplist) };
        for tl in list {
            let btn = Button::new();
            btn.style_context().add_class("tl-row");
            btn.set_focus_on_click(false);
            let row = GtkBox::new(gtk::Orientation::Horizontal, 10);
            let cover = widgets::cover_image(&tl.cover, 44, 44, 8.0, &tl.name, 0xEC4141, true, "https://music.163.com/");
            let col = GtkBox::new(gtk::Orientation::Vertical, 1);
            col.set_valign(Align::Center);
            let name = Label::new(Some(&tl.name)); name.style_context().add_class("tl-name"); name.set_halign(Align::Start); name.set_ellipsize(gtk::pango::EllipsizeMode::End); name.set_max_width_chars(10);
            let upd = Label::new(Some(if tl.update.is_empty() { "网易云榜单" } else { &tl.update })); upd.style_context().add_class("tl-sub"); upd.set_halign(Align::Start);
            col.pack_start(&name, false, false, 0); col.pack_start(&upd, false, false, 0);
            row.pack_start(&cover, false, false, 0); row.pack_start(&col, true, true, 0);
            btn.add(&row);
            if tl.id == cur && !self.state.borrow().search_active { btn.style_context().add_class("active"); }
            let a = self.clone(); let id = tl.id;
            btn.connect_clicked(move |_| {
                { let mut s = a.state.borrow_mut(); s.current_toplist = id; s.search_active = false; s.playlist = None; s.search_query.clear(); }
                a.search_entry.set_text("");
                a.render_music_home(false);
            });
            holder.pack_start(&btn, false, false, 0);
        }
        holder.show_all();
    }

    fn load_music_playlist(self: &Rc<Self>, right_holder: &GtkBox) {
        let token = self.state.borrow().gen;
        let id = self.state.borrow().current_toplist;
        if id == 0 { return; }
        show_loading(right_holder, "正在加载歌单…");
        let app = self.clone(); let rh = right_holder.clone();
        let (tx, rx) = mpsc::channel::<Result<Playlist, String>>();
        std::thread::spawn(move || { let _ = tx.send(net::ne_playlist(id)); });
        wait_channel(rx, move |r| {
            if app.state.borrow().gen != token || app.state.borrow().page != Page::MusicHome { return; }
            match r {
                Ok(pl) => {
                    {
                        let mut s = app.state.borrow_mut();
                        s.songs = pl.tracks.clone();
                        s.songs_title = pl.name.clone();
                        let cnt = pl.tracks.len();
                        s.songs_sub = format!("网易云排行榜 · {} 首歌曲", cnt);
                        s.songs_source = "playlist".into();
                        s.playlist = Some(pl);
                    }
                    app.fill_music_right(&rh);
                }
                Err(e) => show_empty(&rh, "歌单加载失败", &e),
            }
        });
    }

    fn fill_music_right(self: &Rc<Self>, holder: &GtkBox) {
        for c in holder.children() { holder.remove(&c); }
        let (title, sub, cover, songs, now_id, source) = {
            let s = self.state.borrow();
            let cover = s.playlist.as_ref().map(|p| p.cover.clone()).unwrap_or_default();
            (s.songs_title.clone(), s.songs_sub.clone(), cover, s.songs.clone(), s.now_playing.as_ref().map(|x| x.id), s.songs_source.clone())
        };
        // 头部
        let header = GtkBox::new(gtk::Orientation::Horizontal, 18);
        header.set_margin_start(8); header.set_margin_end(8); header.set_margin_top(4); header.set_margin_bottom(14);
        if !cover.is_empty() {
            let cov = widgets::cover_image(&cover, 112, 112, 12.0, &title, 0xEC4141, true, "https://music.163.com/");
            header.pack_start(&cov, false, false, 0);
        }
        let col = GtkBox::new(gtk::Orientation::Vertical, 6);
        col.set_valign(Align::Center); col.set_hexpand(true);
        let tl = Label::new(Some(&title)); tl.style_context().add_class("music-head-title"); tl.set_halign(Align::Start); tl.set_ellipsize(gtk::pango::EllipsizeMode::End); tl.set_max_width_chars(30);
        let sl = Label::new(Some(&sub)); sl.style_context().add_class("meta"); sl.set_halign(Align::Start);
        let btns = GtkBox::new(gtk::Orientation::Horizontal, 10);
        let a = self.clone();
        let playall = text_button(&format!("▶ 播放全部（{} 首）", songs.len()), "accent-btn", move || { if !a.state.borrow().songs.is_empty() { a.play_song(0); } });
        btns.pack_start(&playall, false, false, 0);
        let a2 = self.clone();
        let refresh = text_button("刷新", "ghost-btn", move || {
            let mut s = a2.state.borrow_mut(); s.toplists.clear(); s.playlist = None; s.songs.clear(); s.current_toplist = 0; drop(s);
            a2.render_music_home(true);
        });
        btns.pack_start(&refresh, false, false, 0);
        col.pack_start(&tl, false, false, 0); col.pack_start(&sl, false, false, 0); col.pack_start(&btns, false, false, 4);
        header.pack_start(&col, true, true, 0);
        holder.pack_start(&header, false, false, 0);

        if songs.is_empty() {
            let boxv = GtkBox::new(gtk::Orientation::Vertical, 8); boxv.set_halign(Align::Center); boxv.set_margin_top(90);
            let t = Label::new(Some(if source == "search" { "没有找到相关歌曲" } else { "歌单暂时没有可播放的歌曲" })); t.style_context().add_class("empty-title");
            let s2 = Label::new(Some("换一个关键词，或从左侧选择其他榜单")); s2.style_context().add_class("empty-sub");
            boxv.pack_start(&t, false, false, 0); boxv.pack_start(&s2, false, false, 0);
            holder.pack_start(&boxv, true, true, 0); holder.show_all(); return;
        }
        let scroll = ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
        scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
        scroll.set_vexpand(true);
        let list = GtkBox::new(gtk::Orientation::Vertical, 2);
        list.set_margin_bottom(24);
        for (i, song) in songs.iter().enumerate() {
            let btn = Button::new();
            btn.style_context().add_class("song-row");
            btn.set_focus_on_click(false);
            let row = GtkBox::new(gtk::Orientation::Horizontal, 12);
            let idx = Label::new(Some(&format!("{:02}", i + 1)));
            idx.style_context().add_class("song-index"); idx.set_width_chars(3); idx.set_xalign(1.0); idx.set_valign(Align::Center);
            row.pack_start(&idx, false, false, 0);
            if !song.cover.is_empty() {
                let cov = widgets::cover_image(&song.cover, 38, 38, 6.0, &song.name, 0xEC4141, true, "https://music.163.com/");
                row.pack_start(&cov, false, false, 0);
            }
            let col = GtkBox::new(gtk::Orientation::Vertical, 1);
            col.set_valign(Align::Center); col.set_hexpand(true);
            let name = Label::new(Some(&song.name)); name.style_context().add_class("song-title"); name.set_halign(Align::Start); name.set_ellipsize(gtk::pango::EllipsizeMode::End); name.set_max_width_chars(34);
            let art = Label::new(Some(&format!("{} · {}", song.artists, song.album))); art.style_context().add_class("song-sub"); art.set_halign(Align::Start); art.set_ellipsize(gtk::pango::EllipsizeMode::End); art.set_max_width_chars(44);
            col.pack_start(&name, false, false, 0); col.pack_start(&art, false, false, 0);
            row.pack_start(&col, true, true, 0);
            if song.fee == 1 || song.fee == 4 {
                let vip = Label::new(Some("VIP")); vip.style_context().add_class("faint"); vip.set_valign(Align::Center);
                row.pack_start(&vip, false, false, 0);
            }
            let dur = Label::new(Some(&song.duration_text())); dur.style_context().add_class("meta"); dur.set_valign(Align::Center); dur.set_width_chars(6); dur.set_xalign(1.0);
            row.pack_end(&dur, false, false, 6);
            btn.add(&row);
            if Some(song.id) == now_id { btn.style_context().add_class("playing"); }
            let a = self.clone(); let si = i;
            btn.connect_clicked(move |_| { a.play_song(si); });
            list.pack_start(&btn, false, false, 0);
        }
        scroll.add(&list);
        holder.pack_start(&scroll, true, true, 0);
        holder.show_all();
    }

    fn build_mini_bar(self: &Rc<Self>, song: &Song) -> GtkBox {
        let bar = GtkBox::new(gtk::Orientation::Horizontal, 12);
        bar.style_context().add_class("banner");
        bar.set_margin_start(14); bar.set_margin_end(30); bar.set_margin_bottom(10);
        bar.set_margin_top(4);
        let cov = widgets::cover_image(&song.cover, 40, 40, 7.0, &song.name, 0xEC4141, true, "https://music.163.com/");
        bar.pack_start(&cov, false, false, 0);
        let col = GtkBox::new(gtk::Orientation::Vertical, 1); col.set_valign(Align::Center);
        let t = Label::new(Some(&song.name)); t.style_context().add_class("song-title"); t.set_halign(Align::Start);
        let a = Label::new(Some(&format!("{} · 点击打开全屏播放器", song.artists))); a.style_context().add_class("song-sub"); a.set_halign(Align::Start);
        col.pack_start(&t, false, false, 0); col.pack_start(&a, false, false, 0);
        let ev = EventBox::new(); ev.add(&col); ev.set_hexpand(true);
        let a_open = self.clone();
        ev.connect_button_press_event(move |_, _| { a_open.open_music_player(); gtk::glib::Propagation::Stop });
        bar.pack_start(&ev, true, true, 4);
        let a_play = self.clone();
        let play = widgets::icon_button(if self.music.is_playing() { "pause" } else { "play" }, 38, 18, false, true, Mode::Netease, None, move || { a_play.toggle_music_play(); });
        bar.pack_end(&play.area, false, false, 0);
        let a_next = self.clone();
        let next = widgets::icon_button("next", 38, 18, false, true, Mode::Netease, None, move || { a_next.play_next(1); });
        bar.pack_end(&next.area, false, false, 0);
        // 迷你条状态刷新
        let alive = Rc::new(Cell::new(true));
        self.state.borrow_mut().alive_music = Some(alive.clone());
        let mus = self.music.clone();
        let was = Cell::new(mus.is_playing());
        gtk::glib::timeout_add_local(Duration::from_millis(350), move || {
            if !alive.get() { return gtk::glib::ControlFlow::Break; }
            let p = mus.is_playing();
            if p != was.get() { was.set(p); play.set_icon(if p { "pause" } else { "play" }, false); }
            gtk::glib::ControlFlow::Continue
        });
        bar
    }

    pub fn toggle_music_play(self: &Rc<Self>) {
        if self.state.borrow().now_playing.is_none() { self.toast("还没有正在播放的歌曲"); return; }
        if !self.music.has_url() { self.toast("当前歌曲暂无可播放音源（可能是 VIP / 无版权歌曲）"); return; }
        let playing = self.music.toggle();
        let _ = playing;
    }

    pub fn play_next(self: &Rc<Self>, delta: i32) {
        let (songs, cur, repeat) = { let s = self.state.borrow(); (s.songs.clone(), s.current_idx, s.repeat) };
        if songs.is_empty() { return; }
        let n = songs.len();
        let next = if repeat == 2 && n > 1 {
            let mut x = (cur + 1 + (std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.subsec_nanos() as usize).unwrap_or(0) % (n - 1))) % n;
            if x == cur { x = (cur + 1) % n; }
            x
        } else if delta >= 0 { (cur + 1) % n } else { (cur + n - 1) % n };
        self.play_song(next);
    }

    // ====================== 全屏歌词播放器 ======================
    pub fn open_music_player(self: &Rc<Self>) {
        let Some(song) = self.state.borrow().now_playing.clone() else { self.toast("还没有正在播放的歌曲"); return; };
        if !self.music.has_url() { let idx = self.state.borrow().current_idx; self.play_song(idx); return; }
        // 已有音源：仅重建页面与歌词，不打断正在进行的播放
        if let Some(a) = self.state.borrow_mut().alive_music.take() { a.set(false); }
        { let mut s = self.state.borrow_mut(); s.page = Page::Music; s.gen += 1; }
        self.build_music_player(&song, true);
    }

    pub fn play_song(self: &Rc<Self>, index: usize) {
        let song = match self.state.borrow().songs.get(index).cloned() { Some(s) => s, None => { self.toast("歌曲不存在"); return; } };
        if let Some(a) = self.state.borrow_mut().alive_music.take() { a.set(false); }
        self.video.stop();
        {
            let mut s = self.state.borrow_mut();
            s.current_idx = index; s.now_playing = Some(song.clone()); s.liked = false; s.playing_wait = true; s.page = Page::Music; s.gen += 1;
        }
        self.push_history("网易云音乐", &song.name, &format!("{} · {}", song.artists, song.album));
        let token = self.state.borrow().gen;
        self.build_music_player(&song, false);
        let app = self.clone();
        let sid = song.id;
        let (tx, rx) = mpsc::channel::<(u64, Result<(String, f64), String>, Lyrics)>();
        std::thread::spawn(move || {
            let url_res = match net::ne_song_url(sid) {
                Ok(url) => {
                    let mut dur = 0.0f64;
                    if dur <= 0.0 { dur = crate::media::probe_duration(&url, "https://music.163.com/"); }
                    Ok((url, dur))
                }
                Err(e) => Err(e),
            };
            let lyr = net::ne_lyric(sid).unwrap_or_default();
            let _ = tx.send((sid, url_res, lyr));
        });
        wait_channel(rx, move |(id, url_res, lyr)| {
            let ok = { let s = app.state.borrow(); s.gen == token && s.page == Page::Music && s.now_playing.as_ref().map(|x| x.id) == Some(id) };
            if !ok { return; }
            app.apply_lyrics_for_current(&lyr);
            match url_res {
                Ok((url, dur)) => {
                    let dur = if dur > 0.0 { dur } else { app.state.borrow().now_playing.as_ref().map(|s| s.duration_sec()).unwrap_or(0.0) };
                    app.state.borrow_mut().playing_wait = false;
                    app.music.load(&url, dur, true);
                    app.set_music_status("正在播放 · 网易云匿名音源");
                }
                Err(e) => {
                    app.state.borrow_mut().playing_wait = false;
                    app.set_music_status(&e);
                    app.toast(&e);
                }
            }
        });
    }

    fn build_music_player(self: &Rc<Self>, song: &Song, reuse_audio: bool) {
        self.clear_content();
        self.sidebar.hide();
        self.header.hide();
        let root = GtkBox::new(gtk::Orientation::Vertical, 0);
        root.style_context().add_class("music-bg");
        let overlay = Overlay::new(); overlay.set_hexpand(true); overlay.set_vexpand(true);
        // 背景渐变
        let bg = DrawingArea::new(); bg.set_hexpand(true); bg.set_vexpand(true);
        let accent_hex = Mode::Netease.accent();
        bg.connect_draw(move |area, cr| {
            let w = area.allocated_width() as f64; let h = area.allocated_height() as f64;
            let g = cairo::LinearGradient::new(0.0, 0.0, w * 0.8, h);
            g.add_color_stop_rgb(0.0, 0.075, 0.030, 0.034);
            g.add_color_stop_rgb(0.45, 0.022, 0.018, 0.022);
            g.add_color_stop_rgb(1.0, 0.008, 0.008, 0.010);
            cr.set_source(&g); let _ = cr.paint();
            let rad = cairo::RadialGradient::new(w * 0.24, h * 0.38, 10.0, w * 0.24, h * 0.38, h * 0.75);
            let (r, gg, b, _) = crate::icons::rgba(accent_hex, 1.0);
            rad.add_color_stop_rgba(0.0, r, gg, b, 0.16); rad.add_color_stop_rgba(1.0, r, gg, b, 0.0);
            cr.set_source(&rad); let _ = cr.paint();
            gtk::glib::Propagation::Proceed
        });
        overlay.add(&bg);

        let main = GtkBox::new(gtk::Orientation::Vertical, 0);
        main.set_margin_start(46); main.set_margin_end(46); main.set_margin_top(14); main.set_margin_bottom(16);
        main.set_hexpand(true); main.set_vexpand(true);

        // 顶栏
        let top = GtkBox::new(gtk::Orientation::Horizontal, 10);
        let a_back = self.clone();
        let back = widgets::icon_button("chevron-left", 40, 22, false, true, Mode::Netease, None, move || { a_back.go_back(); });
        top.pack_start(&back.area, false, false, 0);
        let hint = Label::new(Some("网易云音乐 · 原生全屏歌词播放器")); hint.style_context().add_class("faint"); hint.set_valign(Align::Center);
        top.pack_start(&hint, false, false, 6);
        let sp = GtkBox::new(gtk::Orientation::Horizontal, 0); sp.set_hexpand(true);
        top.pack_start(&sp, true, true, 0);
        // 译 开关
        let trans_labels: Rc<RefCell<Vec<Label>>> = Rc::new(RefCell::new(Vec::new()));
        let a_tr = self.clone(); let tr_labels_c = trans_labels.clone();
        let tr_btn = text_button("译", "ghost-btn", move || {
            let now = { let mut s = a_tr.state.borrow_mut(); s.show_trans = !s.show_trans; s.show_trans };
            for l in tr_labels_c.borrow().iter() { l.set_visible(now); }
            a_tr.toast(if now { "已开启双语歌词" } else { "已关闭翻译歌词" });
        });
        top.pack_end(&tr_btn, false, false, 2);
        main.pack_start(&top, false, false, 0);

        // 主体：左封面信息 + 右歌词
        let body = GtkBox::new(gtk::Orientation::Horizontal, 70);
        body.set_vexpand(true); body.set_hexpand(true);
        body.set_margin_top(10);
        // 左
        let left = GtkBox::new(gtk::Orientation::Vertical, 0);
        left.set_size_request(480, -1);
        left.set_valign(Align::Center);
        let cover_holder = GtkBox::new(gtk::Orientation::Horizontal, 0);
        cover_holder.set_halign(Align::Center);
        let cover = widgets::cover_image(&song.cover, 412, 412, 18.0, &song.name, 0xEC4141, true, "https://music.163.com/");
        cover_holder.pack_start(&cover, false, false, 0);
        left.pack_start(&cover_holder, false, false, 0);
        let title = Label::new(Some(&song.name));
        title.style_context().add_class("music-title"); title.set_halign(Align::Start); title.set_xalign(0.0); title.set_ellipsize(gtk::pango::EllipsizeMode::End); title.set_max_width_chars(22);
        title.set_margin_top(26); title.set_margin_start(8);
        let artist = Label::new(Some(&song.artists));
        artist.style_context().add_class("music-artist"); artist.set_halign(Align::Start); artist.set_xalign(0.0); artist.set_ellipsize(gtk::pango::EllipsizeMode::End); artist.set_max_width_chars(28);
        artist.set_margin_top(8); artist.set_margin_start(8);
        let album = Label::new(Some(&format!("专辑 · {}", song.album)));
        album.style_context().add_class("music-album"); album.set_halign(Align::Start); album.set_xalign(0.0); album.set_ellipsize(gtk::pango::EllipsizeMode::End); album.set_max_width_chars(32);
        album.set_margin_top(4); album.set_margin_start(8);
        let status = Label::new(Some(if reuse_audio { "" } else { "正在获取音频地址与歌词…" }));
        status.style_context().add_class("music-quality"); status.set_halign(Align::Start); status.set_xalign(0.0); status.set_margin_start(8); status.set_margin_top(10); status.set_line_wrap(true); status.set_max_width_chars(32);
        left.pack_start(&title, false, false, 0); left.pack_start(&artist, false, false, 0); left.pack_start(&album, false, false, 0); left.pack_start(&status, false, false, 0);
        body.pack_start(&left, false, false, 0);

        // 右：歌词滚动区
        let lyrics_pane = GtkBox::new(gtk::Orientation::Vertical, 0);
        lyrics_pane.set_hexpand(true); lyrics_pane.set_vexpand(true);
        let lscroll = ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
        lscroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
        lscroll.set_vexpand(true); lscroll.set_hexpand(true);
        lscroll.set_max_content_height(360);
        lscroll.set_min_content_height(180);
        let lyrics_box = GtkBox::new(gtk::Orientation::Vertical, 12);
        lyrics_box.set_margin_start(14); lyrics_box.set_margin_end(14); lyrics_box.set_margin_top(40); lyrics_box.set_margin_bottom(120);
        let l_placeholder = Label::new(Some(if reuse_audio { "正在加载歌词…" } else { "正在加载歌词…" }));
        l_placeholder.style_context().add_class("lyric-empty"); l_placeholder.set_halign(Align::Start); l_placeholder.set_margin_top(30);
        lyrics_box.pack_start(&l_placeholder, false, false, 0);
        lscroll.add(&lyrics_box);
        lyrics_pane.pack_start(&lscroll, true, true, 0);
        body.pack_start(&lyrics_pane, true, true, 0);
        main.pack_start(&body, true, true, 0);

        // 底部控制区
        let bottom = GtkBox::new(gtk::Orientation::Vertical, 2);
        bottom.set_margin_top(6);
        let prow = GtkBox::new(gtk::Orientation::Horizontal, 12);
        let cur_l = Label::new(Some("00:00")); cur_l.style_context().add_class("music-time"); cur_l.set_width_chars(5); cur_l.set_xalign(1.0);
        let a_seek = self.clone();
        let (pbar, frac) = widgets::progress_bar(Mode::Netease, 0.0, move |f| {
            let dur = a_seek.state.borrow().now_playing.as_ref().map(|s| s.duration_sec()).unwrap_or(0.0);
            if dur > 0.0 { a_seek.music.seek(f * dur); }
        });
        let total_l = Label::new(Some(&song.duration_text())); total_l.style_context().add_class("music-time"); total_l.set_width_chars(5); total_l.set_xalign(0.0);
        prow.pack_start(&cur_l, false, false, 0); prow.pack_start(&pbar, true, true, 0); prow.pack_start(&total_l, false, false, 0);
        bottom.pack_start(&prow, false, false, 0);

        let crow = GtkBox::new(gtk::Orientation::Horizontal, 10);
        crow.set_margin_top(4);
        // 小封面 + 歌名
        let mini_cover = widgets::cover_image(&song.cover, 46, 46, 8.0, &song.name, 0xEC4141, true, "https://music.163.com/");
        crow.pack_start(&mini_cover, false, false, 0);
        let mini_col = GtkBox::new(gtk::Orientation::Vertical, 1); mini_col.set_valign(Align::Center); mini_col.set_size_request(150, -1);
        let mt = Label::new(Some(&song.name)); mt.style_context().add_class("song-title"); mt.set_halign(Align::Start); mt.set_ellipsize(gtk::pango::EllipsizeMode::End); mt.set_max_width_chars(12);
        let ma = Label::new(Some(&song.artists)); ma.style_context().add_class("faint"); ma.set_halign(Align::Start); ma.set_ellipsize(gtk::pango::EllipsizeMode::End); ma.set_max_width_chars(14);
        mini_col.pack_start(&mt, false, false, 0); mini_col.pack_start(&ma, false, false, 0);
        crow.pack_start(&mini_col, false, false, 2);
        let sp1 = GtkBox::new(gtk::Orientation::Horizontal, 0); sp1.set_hexpand(true); crow.pack_start(&sp1, true, true, 0);

        // 喜欢
        let a_like = self.clone();
        let like_ref: Rc<RefCell<Option<widgets::IconButton>>> = Rc::new(RefCell::new(None));
        let like_btn = widgets::icon_button(if self.state.borrow().liked { "heart-fill" } else { "heart" }, 38, 19, self.state.borrow().liked, true, Mode::Netease, None, {
            let lr = like_ref.clone(); let app = a_like.clone();
            move || {
                let liked = { let mut s = app.state.borrow_mut(); s.liked = !s.liked; s.liked };
                if let Some(h) = lr.borrow().as_ref() { h.set_icon(if liked { "heart-fill" } else { "heart" }, liked); }
                app.toast(if liked { "已喜欢这首歌曲（本地会话）" } else { "已取消喜欢" });
            }
        });
        *like_ref.borrow_mut() = Some(like_btn.clone());
        crow.pack_start(&like_btn.area, false, false, 0);

        // 循环模式
        let a_rep = self.clone();
        let repeat_handle_ref: Rc<RefCell<Option<widgets::IconButton>>> = Rc::new(RefCell::new(None));
        let rep_btn = widgets::icon_button(match self.state.borrow().repeat { 0 => "repeat", 1 => "repeat-one", _ => "shuffle" }, 38, 19, false, true, Mode::Netease, None, {
            let r_ref = repeat_handle_ref.clone(); let app = a_rep.clone();
            move || {
                let mode = { let mut s = app.state.borrow_mut(); s.repeat = (s.repeat + 1) % 3; s.repeat };
                if let Some(h) = r_ref.borrow().as_ref() { h.set_icon(match mode { 0 => "repeat", 1 => "repeat-one", _ => "shuffle" }, mode != 0); }
                app.toast(match mode { 0 => "列表循环", 1 => "单曲循环", _ => "随机播放" });
            }
        });
        *repeat_handle_ref.borrow_mut() = Some(rep_btn.clone());
        crow.pack_start(&rep_btn.area, false, false, 0);
        // 上一首 / 播放 / 下一首
        let a_prev = self.clone();
        let prev = widgets::icon_button("prev", 40, 20, false, true, Mode::Netease, None, move || { a_prev.play_next(-1); });
        crow.pack_start(&prev.area, false, false, 2);
        let a_play = self.clone();
        let play_btn = widgets::icon_button(if reuse_audio && self.music.is_playing() { "pause" } else { "play" }, 52, 26, false, true, Mode::Netease, Some(Mode::Netease.accent()), move || { a_play.toggle_music_play(); });
        crow.pack_start(&play_btn.area, false, false, 2);
        let a_next = self.clone();
        let next = widgets::icon_button("next", 40, 20, false, true, Mode::Netease, None, move || { a_next.play_next(1); });
        crow.pack_start(&next.area, false, false, 2);
        // 词
        let a_lyric_toggle = self.clone(); let lp = lyrics_pane.clone(); let lscroll_c = lscroll.clone();
        let lyr_btn = text_button("词", "ghost-btn", move || {
            let vis = !lp.is_visible();
            lp.set_visible(vis);
            if let Some(p) = lscroll_c.parent() { let _ = p; }
            let _ = &a_lyric_toggle;
        });
        crow.pack_start(&lyr_btn, false, false, 6);
        // 常规歌词按钮用 IconButton 风格更贴近原图（在「词」后面放简洁图标亦可省略）
        let sp2 = GtkBox::new(gtk::Orientation::Horizontal, 0); sp2.set_hexpand(true); crow.pack_start(&sp2, true, true, 0);
        let quality = Label::new(Some("标准音质")); quality.style_context().add_class("music-quality"); quality.set_valign(Align::Center);
        crow.pack_start(&quality, false, false, 4);
        let a_vol = self.clone();
        let vol_btn_ref: Rc<RefCell<Option<widgets::IconButton>>> = Rc::new(RefCell::new(None));
        let vol_btn = widgets::icon_button("volume", 38, 19, false, true, Mode::Netease, None, {
            let vref = vol_btn_ref.clone(); let app = a_vol.clone();
            move || {
                let v = app.music.cycle_volume();
                if let Some(h) = vref.borrow().as_ref() { h.set_icon(if v == 0 { "volume-mute" } else { "volume" }, false); }
                app.toast(&format!("音量 {}%", v));
            }
        });
        *vol_btn_ref.borrow_mut() = Some(vol_btn.clone());
        crow.pack_start(&vol_btn.area, false, false, 0);
        let a_list = self.clone();
        let list_count = self.state.borrow().songs.len();
        let list_icon = widgets::icon_button("list", 38, 19, false, true, Mode::Netease, None, move || { a_list.show_queue_dialog(); });
        crow.pack_start(&list_icon.area, false, false, 0);
        let cnt = Label::new(Some(&format!("{}", list_count))); cnt.style_context().add_class("music-quality"); cnt.set_valign(Align::Center);
        crow.pack_start(&cnt, false, false, 0);
        bottom.pack_start(&crow, false, false, 0);
        main.pack_start(&bottom, false, false, 0);
        overlay.add_overlay(&main);
        root.pack_start(&overlay, true, true, 0);
        self.content.pack_start(&root, true, true, 0);
        root.show_all();
        if !reuse_audio { status.show(); } else if reuse_audio { status.set_text(if self.music.is_playing() { "正在播放" } else { "已暂停" }); }
        self.state.borrow_mut().music_status = Some(status.clone());

        // 歌词数据与标签集合（供异步填充与 ticker 使用）
        let lyrics_data: Rc<RefCell<Lyrics>> = Rc::new(RefCell::new(Lyrics::default()));
        let line_labels: Rc<RefCell<Vec<(Label, Label)>>> = Rc::new(RefCell::new(Vec::new()));
        let lyrics_box_rc = Rc::new(lyrics_box.clone());
        let lscroll_rc = Rc::new(lscroll.clone());
        let placeholder = l_placeholder.clone();
        {
            let mut st = self.state.borrow_mut();
            st.lyrics_data = Some(lyrics_data.clone());
            st.lyric_labels = Some(line_labels.clone());
            st.lyrics_box = Some(lyrics_box_rc.clone());
            st.lyrics_scroll = Some(lscroll_rc.clone());
            st.lyric_placeholder = Some(placeholder.clone());
            st.trans_labels = Some(trans_labels.clone());
        }

        // 状态标签引用（用于把失败原因显示到封面下方）
        // ticker 100ms：进度、时间、歌词高亮、自动下一首
        let alive = Rc::new(Cell::new(true));
        self.state.borrow_mut().alive_music = Some(alive.clone());
        let app_t = self.clone();
        let mus = self.music.clone();
        let pbar_t = pbar.clone(); let frac_t = frac.clone(); let cur_t = cur_l.clone(); let total_t = total_l.clone();
        let play_t = play_btn.clone();
        let ld = lyrics_data.clone(); let ll = line_labels.clone();
        let last_idx = Cell::new(-2i32);
        let was_playing = Cell::new(self.music.is_playing());
        let last_time = Cell::new(String::new());
        let ended = Cell::new(false);
        gtk::glib::timeout_add_local(Duration::from_millis(100), move || {
            if !alive.get() { return gtk::glib::ControlFlow::Break; }
            let song_now = app_t.state.borrow().now_playing.clone();
            let dur = song_now.as_ref().map(|s| s.duration_sec()).unwrap_or(0.0);
            let has = mus.has_url();
            let playing = mus.is_playing();
            let mut pos = mus.position();
            if playing != was_playing.get() { was_playing.set(playing); play_t.set_icon(if playing { "pause" } else { "play" }, false); }
            if playing && has && dur > 0.5 && pos >= dur - 0.12 && !ended.get() {
                ended.set(true);
                let repeat = app_t.state.borrow().repeat;
                if repeat == 1 { mus.seek(0.0); ended.set(false); pos = 0.0; }
                else { app_t.play_next(1); return gtk::glib::ControlFlow::Break; }
            }
            if playing && pos < dur - 0.5 { ended.set(false); }
            let f = if dur > 0.0 { (pos / dur).clamp(0.0, 1.0) } else { 0.0 };
            frac_t.set(f); pbar_t.queue_draw();
            let key = format!("{:.1}", pos);
            if last_time.replace(key.clone()) != key {
                cur_t.set_text(&net::fmt_duration(pos.max(0.0) as u32));
                total_t.set_text(&net::fmt_duration(dur.max(0.0) as u32));
            }
            // 歌词高亮
            if let Ok(data) = ld.try_borrow() {
                if !data.lines.is_empty() {
                    let ms = (pos * 1000.0) as i64;
                    let mut idx = -1i32;
                    for (i, line) in data.lines.iter().enumerate() { if line.time_ms <= ms { idx = i as i32; } else { break; } }
                    if idx != last_idx.get() {
                        last_idx.set(idx);
                        if let Ok(labels) = ll.try_borrow() {
                            for (i, (main, trans)) in labels.iter().enumerate() {
                                let active = i as i32 == idx;
                                let ctx = main.style_context();
                                if active { ctx.remove_class("lyric-idle"); ctx.add_class("lyric-active"); } else { ctx.remove_class("lyric-active"); ctx.add_class("lyric-idle"); }
                                if !active { trans.style_context().remove_class("lyric-trans-active"); trans.style_context().add_class("lyric-trans"); }
                                else { trans.style_context().remove_class("lyric-trans"); trans.style_context().add_class("lyric-trans-active"); }
                            }
                            if idx >= 0 && (idx as usize) < labels.len() {
                                let y = labels[idx as usize].0.allocation().y() as f64;
                                let adj = lscroll_rc.vadjustment();
                                let target = (y - adj.page_size() * 0.34).clamp(0.0, (adj.upper() - adj.page_size()).max(0.0));
                                adj.set_value(target);
                            }
                        }
                    }
                }
            }
            gtk::glib::ControlFlow::Continue
        });
    }

    fn apply_lyrics_for_current(self: &Rc<Self>, lyrics: &Lyrics) {
        let (labels_ref, box_ref, ph_ref) = {
            let s = self.state.borrow();
            (s.lyric_labels.clone(), s.lyrics_box.clone(), s.lyric_placeholder.clone())
        };
        let (Some(labels_ref), Some(box_ref), Some(ph_ref)) = (labels_ref, box_ref, ph_ref) else { return; };
        // 清空旧内容
        for c in box_ref.children() { box_ref.remove(&c); }
        labels_ref.borrow_mut().clear();
        if let Some(st) = self.state.borrow().lyrics_data.clone() { *st.borrow_mut() = lyrics.clone(); }
        if lyrics.lines.is_empty() {
            let l = Label::new(Some(if lyrics.instrumental { "纯音乐，请欣赏" } else { "暂无歌词" }));
            l.style_context().add_class("lyric-empty"); l.set_halign(Align::Start); l.set_margin_top(20);
            box_ref.pack_start(&l, false, false, 0); box_ref.show_all();
            return;
        }
        let show_trans = self.state.borrow().show_trans;
        for line in &lyrics.lines {
            let ev = EventBox::new();
            let col = GtkBox::new(gtk::Orientation::Vertical, 3);
            let main = Label::new(Some(&line.text));
            main.style_context().add_class("lyric-idle"); main.set_halign(Align::Start); main.set_xalign(0.0); main.set_line_wrap(true); main.set_line_wrap_mode(gtk::pango::WrapMode::WordChar); main.set_max_width_chars(26);
            col.pack_start(&main, false, false, 0);
            let trans = Label::new(Some(&line.trans));
            trans.style_context().add_class("lyric-trans"); trans.set_halign(Align::Start); trans.set_xalign(0.0); trans.set_line_wrap(true); trans.set_max_width_chars(34);
            trans.set_visible(show_trans && !line.trans.is_empty());
            if !line.trans.is_empty() { col.pack_start(&trans, false, false, 0); }
            ev.add(&col);
            let a = self.clone(); let t_ms = line.time_ms;
            ev.connect_button_press_event(move |_, _| { a.music.seek((t_ms as f64 / 1000.0).max(0.0)); gtk::glib::Propagation::Stop });
            box_ref.pack_start(&ev, false, false, 0);
            labels_ref.borrow_mut().push((main, trans));
        }
        box_ref.show_all();
        let _ = ph_ref;
    }

    fn set_music_status(self: &Rc<Self>, msg: &str) {
        if let Some(l) = self.state.borrow().music_status.clone() { l.set_text(msg); }
    }

    fn show_queue_dialog(self: &Rc<Self>) {
        let songs = self.state.borrow().songs.clone();
        let cur = self.state.borrow().current_idx;
        let dlg = gtk::Dialog::with_buttons(Some(&format!("播放列表 · {} 首", songs.len())), Some(&self.win), gtk::DialogFlags::MODAL, &[("关闭", gtk::ResponseType::Close)]);
        dlg.set_default_size(560, 520);
        let area = dlg.content_area();
        let scroll = ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
        scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic); scroll.set_vexpand(true);
        let list = GtkBox::new(gtk::Orientation::Vertical, 2);
        list.set_margin_start(16); list.set_margin_end(16); list.set_margin_top(12); list.set_margin_bottom(12);
        let dlg_c = dlg.clone();
        for (i, s) in songs.iter().enumerate() {
            let btn = Button::new(); btn.style_context().add_class("song-row"); btn.set_focus_on_click(false);
            let row = GtkBox::new(gtk::Orientation::Horizontal, 10);
            let idx = Label::new(Some(&format!("{:02}", i + 1))); idx.style_context().add_class("song-index"); idx.set_width_chars(3); idx.set_valign(Align::Center);
            let col = GtkBox::new(gtk::Orientation::Vertical, 1); col.set_hexpand(true); col.set_valign(Align::Center);
            let n = Label::new(Some(&s.name)); n.style_context().add_class("song-title"); n.set_halign(Align::Start); n.set_ellipsize(gtk::pango::EllipsizeMode::End); n.set_max_width_chars(30);
            let a = Label::new(Some(&s.artists)); a.style_context().add_class("song-sub"); a.set_halign(Align::Start);
            col.pack_start(&n, false, false, 0); col.pack_start(&a, false, false, 0);
            let dur = Label::new(Some(&s.duration_text())); dur.style_context().add_class("meta"); dur.set_valign(Align::Center);
            row.pack_start(&idx, false, false, 0); row.pack_start(&col, true, true, 0); row.pack_end(&dur, false, false, 4);
            btn.add(&row);
            if i == cur { btn.style_context().add_class("playing"); }
            let app = self.clone(); let dc = dlg_c.clone();
            btn.connect_clicked(move |_| { dc.close(); app.play_song(i); });
            list.pack_start(&btn, false, false, 0);
        }
        scroll.add(&list);
        area.pack_start(&scroll, true, true, 0);
        dlg.show_all();
        let dc = dlg.clone(); dlg.connect_response(move |_, _| { dc.close(); });
    }
}

fn show_loading(holder: &GtkBox, msg: &str) {
    for c in holder.children() { holder.remove(&c); }
    let l = Label::new(Some(msg)); l.style_context().add_class("loading"); l.set_margin_top(120); l.set_halign(Align::Center);
    holder.pack_start(&l, false, false, 0); holder.show_all();
}

fn show_empty(holder: &GtkBox, title: &str, sub: &str) {
    for c in holder.children() { holder.remove(&c); }
    let boxv = GtkBox::new(gtk::Orientation::Vertical, 8); boxv.set_halign(Align::Center); boxv.set_margin_top(110);
    let t = Label::new(Some(title)); t.style_context().add_class("empty-title");
    let s = Label::new(Some(sub)); s.style_context().add_class("empty-sub"); s.set_line_wrap(true); s.set_max_width_chars(42);
    boxv.pack_start(&t, false, false, 0); boxv.pack_start(&s, false, false, 0);
    holder.pack_start(&boxv, false, false, 0); holder.show_all();
}
