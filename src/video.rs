//! B 站番剧详情与原生视频播放页（Cairo 直接绘制 ffmpeg 解码帧）。
use gtk::prelude::*;
use gtk::cairo::{self, Context, Filter, Format, ImageSurface};
use gtk::{Align, Box as GtkBox, DrawingArea, FlowBox, Label, Overlay, ScrolledWindow};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::mpsc;
use std::time::Duration;

use crate::app::{text_button, App, Page, VideoReturn};
use crate::media::{self, VID_H, VID_W};
use crate::net::{self, Episode, SeasonDetail};
use crate::theme::{pal, Mode};
use crate::widgets;

impl App {
    fn clear_and_show(self: &Rc<Self>) {
        let mut old_alive = Vec::new();
        {
            let mut s = self.state.borrow_mut();
            for a in [s.alive_video.take(), s.alive_music.take(), s.alive_reader.take()] { if let Some(a) = a { old_alive.push(a); } }
        }
        for a in old_alive { a.set(false); }
        self.clear_content();
        self.sidebar.show_all();
    }

    // ---------------- 番剧详情 ----------------
    pub fn open_season(self: &Rc<Self>, season_id: u64, push_hist: bool) {
        if let Some(a) = self.state.borrow_mut().alive_video.take() { a.set(false); }
        self.video.stop();
        self.music.stop();
        { let mut s = self.state.borrow_mut(); s.page = Page::Season; s.gen += 1; s.now_playing = None; s.current_ep = None; }
        self.clear_and_show();
        // 顶部返回
        let root = GtkBox::new(gtk::Orientation::Vertical, 0);
        let top = GtkBox::new(gtk::Orientation::Horizontal, 10);
        top.set_margin_start(26); top.set_margin_end(30); top.set_margin_top(12); top.set_margin_bottom(4);
        let a = self.clone();
        let back = text_button("‹ 返回", "ghost-btn", move || { a.go_back(); });
        top.pack_start(&back, false, false, 0);
        let hint = Label::new(Some("番剧详情")); hint.style_context().add_class("meta"); hint.set_valign(Align::Center);
        top.pack_start(&hint, false, false, 8);
        root.pack_start(&top, false, false, 0);
        let loading = Label::new(Some("正在加载番剧详情…")); loading.style_context().add_class("loading"); loading.set_vexpand(true);
        root.pack_start(&loading, true, true, 0);
        self.content.pack_start(&root, true, true, 0);
        root.show_all();
        let token = self.state.borrow().gen;
        let app = self.clone(); let root_c = root.clone();
        let (tx, rx) = mpsc::channel::<Result<SeasonDetail, String>>();
        std::thread::spawn(move || { let _ = tx.send(net::bili_pgc_view(season_id)); });
        gtk::glib::timeout_add_local(Duration::from_millis(80), move || {
            match rx.try_recv() {
                Ok(Ok(detail)) => {
                    if app.state.borrow().gen == token && app.state.borrow().page == Page::Season {
                        if push_hist { app.push_history("番剧", &detail.title, &detail.index_show); }
                        app.render_season(&root_c, detail);
                    }
                    gtk::glib::ControlFlow::Break
                }
                Ok(Err(e)) => {
                    if app.state.borrow().gen == token {
                        for c in root_c.children() { root_c.remove(&c); }
                        let top2 = GtkBox::new(gtk::Orientation::Horizontal, 10);
                        top2.set_margin_start(26); top2.set_margin_top(12);
                        let a2 = app.clone();
                        let back2 = text_button("‹ 返回", "ghost-btn", move || { a2.go_back(); });
                        top2.pack_start(&back2, false, false, 0);
                        let boxv = GtkBox::new(gtk::Orientation::Vertical, 10); boxv.set_halign(Align::Center); boxv.set_margin_top(120);
                        let t = Label::new(Some("番剧详情加载失败")); t.style_context().add_class("empty-title");
                        let sub = Label::new(Some(&e)); sub.style_context().add_class("empty-sub"); sub.set_line_wrap(true); sub.set_max_width_chars(48);
                        boxv.pack_start(&t, false, false, 0); boxv.pack_start(&sub, false, false, 0);
                        root_c.pack_start(&top2, false, false, 0); root_c.pack_start(&boxv, false, false, 0);
                        root_c.show_all();
                    }
                    gtk::glib::ControlFlow::Break
                }
                Err(mpsc::TryRecvError::Empty) => gtk::glib::ControlFlow::Continue,
                Err(mpsc::TryRecvError::Disconnected) => gtk::glib::ControlFlow::Break,
            }
        });
    }

    fn render_season(self: &Rc<Self>, root: &GtkBox, detail: SeasonDetail) {
        self.state.borrow_mut().season = Some(detail.clone());
        for c in root.children() { root.remove(&c); }
        let top = GtkBox::new(gtk::Orientation::Horizontal, 10);
        top.set_margin_start(26); top.set_margin_end(30); top.set_margin_top(12); top.set_margin_bottom(4);
        let a = self.clone();
        let back = text_button("‹ 返回", "ghost-btn", move || { a.go_back(); });
        top.pack_start(&back, false, false, 0);
        let hint = Label::new(Some(&format!("番剧详情 · {}", detail.index_show))); hint.style_context().add_class("meta"); hint.set_valign(Align::Center);
        top.pack_start(&hint, false, false, 8);
        root.pack_start(&top, false, false, 0);

        let scroll = ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
        scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
        scroll.set_vexpand(true);
        let body = GtkBox::new(gtk::Orientation::Vertical, 18);
        body.set_margin_start(34); body.set_margin_end(40); body.set_margin_top(8); body.set_margin_bottom(42);

        let hero = GtkBox::new(gtk::Orientation::Horizontal, 30);
        hero.set_halign(Align::Start);
        let cover = widgets::cover_image(&detail.cover, 256, 356, 14.0, &detail.title, 0xFB7299, true, "https://www.bilibili.com/");
        hero.pack_start(&cover, false, false, 0);
        let info = GtkBox::new(gtk::Orientation::Vertical, 10);
        info.set_hexpand(true);
        let title = Label::new(Some(&detail.title));
        title.style_context().add_class("detail-title"); title.set_halign(Align::Start); title.set_line_wrap(true); title.set_max_width_chars(28); title.set_xalign(0.0);
        info.pack_start(&title, false, false, 0);
        let meta_row = GtkBox::new(gtk::Orientation::Horizontal, 10);
        if !detail.badge.is_empty() {
            let b = Label::new(Some(&detail.badge)); b.style_context().add_class("badge-pink"); b.set_valign(Align::Center);
            meta_row.pack_start(&b, false, false, 0);
        }
        if !detail.score.is_empty() {
            let s = Label::new(Some(&format!("{} 分", detail.score))); s.style_context().add_class("badge-amber"); s.set_valign(Align::Center);
            meta_row.pack_start(&s, false, false, 0);
        }
        if !detail.index_show.is_empty() {
            let s = Label::new(Some(&detail.index_show)); s.style_context().add_class("meta"); s.set_valign(Align::Center);
            meta_row.pack_start(&s, false, false, 0);
        }
        if !detail.subtitle.is_empty() {
            let s = Label::new(Some(&detail.subtitle)); s.style_context().add_class("meta"); s.set_valign(Align::Center);
            meta_row.pack_start(&s, false, false, 0);
        }
        info.pack_start(&meta_row, false, false, 0);
        let desc_text = if detail.desc.trim().is_empty() { "暂无简介".to_string() } else { detail.desc.clone() };
        let desc = Label::new(Some(&widgets::ellipsize(&desc_text.replace('\n', " "), 150)));
        desc.style_context().add_class("detail-desc"); desc.set_halign(Align::Start); desc.set_line_wrap(true); desc.set_max_width_chars(58); desc.set_xalign(0.0);
        info.pack_start(&desc, false, false, 4);
        let actions = GtkBox::new(gtk::Orientation::Horizontal, 10);
        let first_ep = detail.episodes.first().cloned().or_else(|| detail.sections.first().and_then(|(_, e)| e.first().cloned()));
        if let Some(ep) = first_ep {
            let a = self.clone(); let ep_c = ep.clone(); let st = detail.title.clone(); let cv = detail.cover.clone();
            let play = text_button(&format!("▶ 播放第 {} 集", ep.title), "accent-btn", move || { a.play_episode(ep_c.clone(), st.clone(), cv.clone()); });
            actions.pack_start(&play, false, false, 0);
        }
        let a2 = self.clone();
        let fav = text_button("收藏", "ghost-btn", move || { a2.toast("已加入本地收藏（本次会话）"); });
        actions.pack_start(&fav, false, false, 0);
        let a3 = self.clone(); let link = format!("https://www.bilibili.com/bangumi/play/ss{}", detail.season_id);
        let share = text_button("复制链接", "ghost-btn", move || { a3.toast(&format!("链接：{}", link)); });
        actions.pack_start(&share, false, false, 0);
        info.pack_start(&actions, false, false, 8);
        hero.pack_start(&info, true, true, 0);
        body.pack_start(&hero, false, false, 0);

        let ep_title = Label::new(Some("选集")); ep_title.style_context().add_class("section-title"); ep_title.set_halign(Align::Start);
        body.pack_start(&ep_title, false, false, 4);
        let make_ep_flow = |eps: &Vec<Episode>, app: &Rc<Self>, st: &str, cv: &str| -> FlowBox {
            let flow = FlowBox::new();
            flow.set_selection_mode(gtk::SelectionMode::None);
            flow.set_homogeneous(false);
            flow.set_max_children_per_line(9);
            flow.set_column_spacing(10); flow.set_row_spacing(10);
            flow.set_halign(Align::Start); flow.set_valign(Align::Start);
            for ep in eps {
                let mut txt = if ep.long_title.trim().is_empty() { format!("第{}话", ep.title) } else { format!("{}  {}", ep.title, widgets::ellipsize(&ep.long_title, 12)) };
                if !ep.badge.is_empty() { txt.push_str(&format!(" · {}", ep.badge)); }
                let label = Label::new(Some(&txt));
                let btn = gtk::Button::new(); btn.add(&label);
                btn.style_context().add_class("ep-btn");
                let a = app.clone(); let ep_c = ep.clone(); let st_c = st.to_string(); let cv_c = cv.to_string();
                btn.connect_clicked(move |_| { a.play_episode(ep_c.clone(), st_c.clone(), cv_c.clone()); });
                flow.add(&btn);
            }
            flow
        };
        if detail.episodes.is_empty() && detail.sections.is_empty() {
            let l = Label::new(Some("暂无可播放剧集（可能需要大会员，或该番剧已下架）")); l.style_context().add_class("empty-sub"); l.set_halign(Align::Start);
            body.pack_start(&l, false, false, 0);
        } else {
            let flow = make_ep_flow(&detail.episodes, self, &detail.title, &detail.cover);
            body.pack_start(&flow, false, false, 0);
        }
        for (sec_name, eps) in &detail.sections {
            let st = Label::new(Some(sec_name)); st.style_context().add_class("empty-title"); st.set_halign(Align::Start); st.set_margin_top(8);
            body.pack_start(&st, false, false, 0);
            let flow = make_ep_flow(eps, self, &detail.title, &detail.cover);
            body.pack_start(&flow, false, false, 0);
        }
        scroll.add(&body);
        root.pack_start(&scroll, true, true, 0);
        root.show_all();
    }

    // ---------------- 播放页骨架 ----------------
    fn build_video_page(self: &Rc<Self>, title: &str, subtitle: &str, mode_for_accent: Mode) -> (Label, widgets::IconButton) {
        if let Some(a) = self.state.borrow_mut().alive_video.take() { a.set(false); }
        { let mut s = self.state.borrow_mut(); s.page = Page::Video; s.gen += 1; s.dock_active = 5; }
        self.clear_content();
        self.sidebar.hide();
        let root = GtkBox::new(gtk::Orientation::Vertical, 0);
        root.style_context().add_class("app-root");
        let dark = self.state.borrow().dark;

        // 顶栏
        let top = GtkBox::new(gtk::Orientation::Horizontal, 10);
        top.set_margin_start(16); top.set_margin_end(22); top.set_margin_top(10); top.set_margin_bottom(8);
        let a = self.clone();
        let back = widgets::icon_button("back", 38, 20, false, dark, mode_for_accent, None, move || { a.go_back(); });
        top.pack_start(&back.area, false, false, 0);
        let title_col = GtkBox::new(gtk::Orientation::Vertical, 1);
        title_col.set_margin_start(4);
        let title_l = Label::new(Some(title)); title_l.set_halign(Align::Start); title_l.set_ellipsize(gtk::pango::EllipsizeMode::End); title_l.set_max_width_chars(46);
        let sub_l = Label::new(Some(subtitle)); sub_l.style_context().add_class("faint"); sub_l.set_halign(Align::Start);
        title_col.pack_start(&title_l, false, false, 0); title_col.pack_start(&sub_l, false, false, 0);
        top.pack_start(&title_col, true, true, 0);
        let tag = Label::new(Some("原生解码 · ffmpeg → Cairo")); tag.style_context().add_class("faint"); tag.set_valign(Align::Center);
        top.pack_end(&tag, false, false, 0);
        root.pack_start(&top, false, false, 0);

        // 画布 + 加载层
        let canvas = DrawingArea::new();
        canvas.set_hexpand(true); canvas.set_vexpand(true);
        canvas.add_events(gtk::gdk::EventMask::BUTTON_PRESS_MASK);
        let cache_surf: Rc<RefCell<(u64, Option<ImageSurface>)>> = Rc::new(RefCell::new((0, None)));
        let eng_draw = self.video.clone();
        let cache_draw = cache_surf.clone();
        canvas.connect_draw(move |area, cr| {
            let w = area.allocated_width() as f64; let h = area.allocated_height() as f64;
            cr.set_source_rgb(0.0, 0.0, 0.0); let _ = cr.paint();
            let (seq, frame_opt) = { let s = eng_draw.shared.lock().unwrap(); (s.seq, s.frame.clone()) };
            if let Some(frame) = frame_opt {
                let mut c = cache_draw.borrow_mut();
                if c.0 != seq || c.1.is_none() {
                    if let Ok(surf) = ImageSurface::create_for_data(frame.as_ref().clone(), Format::Rgb24, VID_W as i32, VID_H as i32, (VID_W * 4) as i32) {
                        c.0 = seq; c.1 = Some(surf);
                    }
                }
                if let Some(surf) = c.1.as_ref() {
                    let scale = (w / VID_W as f64).min(h / VID_H as f64);
                    let dw = VID_W as f64 * scale; let dh = VID_H as f64 * scale;
                    let dx = (w - dw) / 2.0; let dy = (h - dh) / 2.0;
                    cr.save(); cr.translate(dx, dy); cr.scale(scale, scale);
                    let _ = cr.set_source_surface(surf, 0.0, 0.0);
                    cr.source().set_filter(Filter::Good);
                    let _ = cr.paint(); cr.restore();
                }
            }
            gtk::glib::Propagation::Proceed
        });
        let a_click = self.clone();
        canvas.connect_button_press_event(move |_, ev| {
            if ev.button() == 1 { a_click.video.toggle(); }
            gtk::glib::Propagation::Stop
        });
        let overlay = Overlay::new();
        overlay.set_vexpand(true); overlay.set_hexpand(true);
        overlay.add(&canvas);
        let loading = Label::new(Some("正在获取播放地址…"));
        loading.set_halign(Align::Center); loading.set_valign(Align::Center);
        loading.set_markup("<span foreground='#ffffff' alpha='85%' size='x-large'>正在获取播放地址…</span>");
        loading.set_no_show_all(true);
        let _ = &loading;
        overlay.add_overlay(&loading);
        overlay.set_overlay_pass_through(&loading, true);
        loading.show();
        root.pack_start(&overlay, true, true, 0);

        // 控制区
        let controls = GtkBox::new(gtk::Orientation::Vertical, 6);
        controls.set_margin_start(26); controls.set_margin_end(26); controls.set_margin_bottom(14); controls.set_margin_top(4);
        let prow = GtkBox::new(gtk::Orientation::Horizontal, 12);
        let cur = Label::new(Some("00:00")); cur.style_context().add_class("meta"); cur.set_width_chars(6); cur.set_xalign(1.0);
        let a_seek = self.clone();
        let (pbar, frac) = widgets::progress_bar(mode_for_accent, 0.0, move |f| { let dur = a_seek.video.duration(); if dur > 0.0 { a_seek.video.seek(f * dur); } });
        pbar.set_hexpand(true);
        let total = Label::new(Some("00:00")); total.style_context().add_class("meta"); total.set_width_chars(6); total.set_xalign(0.0);
        prow.pack_start(&cur, false, false, 0); prow.pack_start(&pbar, true, true, 0); prow.pack_start(&total, false, false, 0);
        controls.pack_start(&prow, false, false, 0);

        let crow = GtkBox::new(gtk::Orientation::Horizontal, 8);
        let a_play = self.clone();
        let play_btn = widgets::icon_button("play", 46, 23, false, true, mode_for_accent, Some(mode_for_accent.accent()), move || { a_play.video.toggle(); });
        crow.pack_start(&play_btn.area, false, false, 0);
        // 上一集 / 下一集（剧集模式）
        let has_eps = self.state.borrow().season.is_some() && self.state.borrow().current_ep.is_some();
        if has_eps {
            let a_prev = self.clone();
            let prev = text_button("上一集", "ghost-btn", move || { a_prev.play_adjacent(-1); });
            crow.pack_start(&prev, false, false, 6);
            let a_next = self.clone();
            let next = text_button("下一集", "ghost-btn", move || { a_next.play_adjacent(1); });
            crow.pack_start(&next, false, false, 0);
        }
        let spacer = GtkBox::new(gtk::Orientation::Horizontal, 0); spacer.set_hexpand(true);
        crow.pack_start(&spacer, true, true, 0);
        let keyhint = Label::new(Some("空格 播放/暂停 · ← → 快退/快进 5 秒 · Esc 返回")); keyhint.style_context().add_class("faint"); keyhint.set_valign(Align::Center);
        crow.pack_end(&keyhint, false, false, 0);
        controls.pack_start(&crow, false, false, 0);
        root.pack_start(&controls, false, false, 0);
        self.content.pack_start(&root, true, true, 0);
        root.show_all();

        // 30fps 刷新与进度更新
        let alive = Rc::new(Cell::new(true));
        self.state.borrow_mut().alive_video = Some(alive.clone());
        let eng = self.video.clone();
        let canvas_t = canvas.clone();
        let pbar_t = pbar.clone();
        let frac_t = frac.clone();
        let cur_t = cur.clone();
        let total_t = total.clone();
        let loading_t = loading.clone();
        let play_t = play_btn.clone();
        let last_seq = Cell::new(0u64);
        let was_playing = Cell::new(false);
        let frame_seen = Cell::new(false);
        let last_text = Cell::new(String::new());
        gtk::glib::timeout_add_local(Duration::from_millis(33), move || {
            if !alive.get() { return gtk::glib::ControlFlow::Break; }
            let (seq, playing, pos, dur, ended, err) = {
                let s = eng.shared.lock().unwrap();
                (s.seq, s.playing, s.pos, s.duration, s.ended, s.error.clone())
            };
            if seq != last_seq.get() { last_seq.set(seq); canvas_t.queue_draw(); }
            let icon = if playing { "pause" } else { "play" };
            if playing != was_playing.get() { was_playing.set(playing); play_t.set_icon(icon, false); }
            if dur > 0.0 { frac_t.set((pos / dur).clamp(0.0, 1.0)); }
            else if !playing && !frame_seen.get() { frac_t.set(0.0); }
            pbar_t.queue_draw();
            let ct = net::fmt_duration(pos.max(0.0) as u32);
            let tt = net::fmt_duration(dur.max(0.0) as u32);
            let key = format!("{ct}|{tt}");
            if last_text.replace(key).len() > 0 { cur_t.set_text(&ct); total_t.set_text(&tt); }
            if seq > 0 && !frame_seen.get() { frame_seen.set(true); loading_t.hide(); }
            if let Some(e) = err { loading_t.set_markup(&format!("<span foreground='#ffffff' alpha='85%' size='large'>{}</span>", glib_escape(&e))); loading_t.show(); }
            else if ended && !playing && frame_seen.get() { loading_t.set_markup("<span foreground='#ffffff' alpha='80%' size='large'>播放结束 · 点击画面重播</span>"); loading_t.show(); }
            gtk::glib::ControlFlow::Continue
        });
        (loading, play_btn)
    }

    pub fn play_episode(self: &Rc<Self>, ep: Episode, season_title: String, cover: String) {
        if ep.cid == 0 { self.toast("该剧集缺少 cid，无法获取播放地址"); return; }
        self.music.stop();
        self.state.borrow_mut().now_playing = None;
        let display = if ep.long_title.trim().is_empty() { format!("{} · 第{}话", season_title, ep.title) } else { format!("{} · 第{}话 {}", season_title, ep.title, ep.long_title) };
        self.state.borrow_mut().current_ep = Some((ep.clone(), season_title.clone(), cover));
        let vret = match &self.state.borrow().season { Some(s) => VideoReturn::Season(s.season_id), None => VideoReturn::Home };
        self.state.borrow_mut().video_return = vret;
        self.push_history("番剧", &display, &format!("B站 · 第{}话", ep.title));
        let (loading, play_btn) = self.build_video_page(&display, "B 站番剧 · 匿名 html5 播放源", Mode::Bili);
        let token = self.state.borrow().gen;
        let ep_id = ep.ep_id; let cid = ep.cid;
        let app = self.clone();
        let (tx, rx) = mpsc::channel::<(Result<String, String>, f64, bool)>();
        std::thread::spawn(move || {
            let referer = format!("https://www.bilibili.com/bangumi/play/ep{ep_id}");
            match net::bili_pgc_playurl(ep_id, cid) {
                Ok((url, preview)) => {
                    let mut dur = ep.duration as f64;
                    if dur <= 0.0 { dur = media::probe_duration(&url, &referer); }
                    let _ = tx.send((Ok(url), dur, preview));
                }
                Err(e) => { let _ = tx.send((Err(e), 0.0, false)); }
            }
        });
        gtk::glib::timeout_add_local(Duration::from_millis(80), move || {
            match rx.try_recv() {
                Ok((Ok(url), dur, preview)) => {
                    if app.state.borrow().page == Page::Video && app.state.borrow().gen == token {
                        if preview { app.toast("当前剧集仅可试看片段（大会员专享）"); }
                        let referer = format!("https://www.bilibili.com/bangumi/play/ep{ep_id}");
                        loading.set_markup("<span foreground='#ffffff' alpha='85%' size='x-large'>正在缓冲视频…</span>");
                        app.video.load(&url, &referer, dur, true);
                        let _ = &play_btn;
                    }
                    gtk::glib::ControlFlow::Break
                }
                Ok((Err(e), _, _)) => {
                    if app.state.borrow().page == Page::Video && app.state.borrow().gen == token {
                        loading.set_markup(&format!("<span foreground='#ffffff' alpha='90%' size='large'>{}</span>", glib_escape(&e)));
                    }
                    app.toast(&e);
                    gtk::glib::ControlFlow::Break
                }
                Err(mpsc::TryRecvError::Empty) => gtk::glib::ControlFlow::Continue,
                Err(mpsc::TryRecvError::Disconnected) => gtk::glib::ControlFlow::Break,
            }
        });
    }

    pub fn play_ugc(self: &Rc<Self>, bvid: String, cid: u64, title: String, author: String, cover: String, duration: u32) {
        self.music.stop();
        self.state.borrow_mut().now_playing = None;
        if cid == 0 {
            let app = self.clone(); let bv = bvid.clone();
            let (tx, rx) = mpsc::channel::<Result<net::UgcDetail, String>>();
            std::thread::spawn(move || { let _ = tx.send(net::bili_view(&bv)); });
            gtk::glib::timeout_add_local(Duration::from_millis(80), move || match rx.try_recv() {
                Ok(Ok(d)) => { app.play_ugc(d.bvid, d.cid, if d.title.is_empty() { title.clone() } else { d.title.clone() }, d.author, d.cover, d.duration); gtk::glib::ControlFlow::Break }
                Ok(Err(e)) => { app.toast(&e); gtk::glib::ControlFlow::Break }
                Err(mpsc::TryRecvError::Empty) => gtk::glib::ControlFlow::Continue,
                Err(_) => gtk::glib::ControlFlow::Break,
            });
            return;
        }
        let display = if title.trim().is_empty() { bvid.clone() } else { title.clone() };
        self.state.borrow_mut().current_ep = None;
        self.state.borrow_mut().video_return = VideoReturn::Home;
        self.push_history("B站视频", &display, if author.is_empty() { "B 站" } else { &author });
        let (loading, _play_btn) = self.build_video_page(&display, &format!("B 站视频 · {} · {}", if author.is_empty() { "UP主" } else { &author }, bvid), Mode::Bili);
        let token = self.state.borrow().gen;
        let app = self.clone();
        let (tx, rx) = mpsc::channel::<(Result<String, String>, f64)>();
        let bv = bvid.clone();
        std::thread::spawn(move || {
            let referer = format!("https://www.bilibili.com/video/{bv}");
            match net::bili_ugc_playurl(&bv, cid) {
                Ok(url) => {
                    let mut dur = duration as f64;
                    if dur <= 0.0 { dur = media::probe_duration(&url, &referer); }
                    let _ = tx.send((Ok(url), dur));
                }
                Err(e) => { let _ = tx.send((Err(e), 0.0)); }
            }
        });
        gtk::glib::timeout_add_local(Duration::from_millis(80), move || match rx.try_recv() {
            Ok((Ok(url), dur)) => {
                if app.state.borrow().page == Page::Video && app.state.borrow().gen == token {
                    loading.set_markup("<span foreground='#ffffff' alpha='85%' size='x-large'>正在缓冲视频…</span>");
                    let referer = format!("https://www.bilibili.com/video/{bvid}");
                    app.video.load(&url, &referer, dur, true);
                }
                gtk::glib::ControlFlow::Break
            }
            Ok((Err(e), _)) => {
                if app.state.borrow().page == Page::Video && app.state.borrow().gen == token {
                    loading.set_markup(&format!("<span foreground='#ffffff' alpha='90%' size='large'>{}</span>", glib_escape(&e)));
                }
                app.toast(&e);
                gtk::glib::ControlFlow::Break
            }
            Err(mpsc::TryRecvError::Empty) => gtk::glib::ControlFlow::Continue,
            Err(_) => gtk::glib::ControlFlow::Break,
        });
    }

    pub fn play_adjacent(self: &Rc<Self>, delta: i32) {
        let (season, cur) = { let s = self.state.borrow(); (s.season.clone(), s.current_ep.clone()) };
        let (Some(season), Some((ep, _, cover))) = (season, cur) else { return; };
        let eps = &season.episodes;
        if eps.is_empty() { return; }
        let Some(pos) = eps.iter().position(|e| e.ep_id == ep.ep_id) else { return; };
        let new_pos = pos as i32 + delta;
        if new_pos < 0 || new_pos as usize >= eps.len() { self.toast(if delta > 0 { "已经是最后一集" } else { "已经是第一集" }); return; }
        self.play_episode(eps[new_pos as usize].clone(), season.title.clone(), cover);
    }

    /// 通用远程/本地视频原生播放入口（供抖音真实推荐流、红果/西饭分集播放及已下载文件复用）。
    pub fn play_remote_video(self: &Rc<Self>, title: &str, subtitle: &str, url: &str, referer: &str, duration: f64, accent_mode: Mode, history_kind: &str, history_sub: &str, vret: VideoReturn) {
        if url.trim().is_empty() { self.toast("该视频没有可用的播放地址"); return; }
        self.music.stop();
        { let mut s = self.state.borrow_mut(); s.now_playing = None; s.current_ep = None; s.video_return = vret; }
        self.push_history(history_kind, title, history_sub);
        let (loading, _) = self.build_video_page(title, subtitle, accent_mode);
        loading.set_markup("<span foreground='#ffffff' alpha='85%' size='x-large'>正在缓冲视频…</span>");
        self.video.load(url, referer, duration.max(0.0), true);
    }

    pub fn play_local_video(self: &Rc<Self>, index: usize) {
        let v = match self.state.borrow().local_videos.get(index).cloned() { Some(v) => v, None => { self.toast("视频不存在"); return; } };
        if !std::path::Path::new(&v.path).exists() { self.toast("本地视频文件不存在，可能已被移动"); return; }
        self.music.stop();
        { let mut s = self.state.borrow_mut(); s.now_playing = None; s.current_ep = None; s.video_return = VideoReturn::Home; }
        let mode = self.state.borrow().mode;
        let accent_mode = if mode == Mode::Hongguo { Mode::Hongguo } else { Mode::Douyin };
        self.push_history("本地短片", &v.title, &v.desc);
        let (loading, _) = self.build_video_page(&v.title, &format!("{} · {} · 原生播放器", v.subtitle, v.category), accent_mode);
        let mut dur = v.duration as f64;
        if dur <= 0.0 { dur = media::probe_duration(&v.path, ""); }
        loading.set_markup("<span foreground='#ffffff' alpha='85%' size='x-large'>正在缓冲本地视频…</span>");
        self.video.load(&v.path, "", dur, true);
    }
}

fn glib_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}
