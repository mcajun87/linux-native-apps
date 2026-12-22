//! 红果 / 西饭短剧界面：真实目录与搜索、分集详情、原生分集播放、后台下载与下载管理。
//! 合并自 hongguo-native 的 model / parser / net 核心能力，界面与卡片复用 jvideo 现有框架。
use gtk::prelude::*;
use gtk::{glib, Align, Box as GtkBox, Dialog, FlowBox, Grid, Label, ScrolledWindow};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

use crate::app::{text_button, App, Page, VideoReturn};
use crate::hg_model::{Detail, Episode, Series};
use crate::hg_net;
use crate::net::{CardAction, CardItem, CardStyle};
use crate::theme::Mode;
use crate::widgets;

#[derive(Clone, Default)]
pub struct HgDownloadShared {
    pub status: String,
    pub got: u64,
    pub total: u64,
    pub speed: String,
    pub error: String,
    pub file: String,
}

#[derive(Clone)]
pub struct HgDownloadView {
    pub title: String,
    pub ep: u32,
    pub shared: Arc<Mutex<HgDownloadShared>>,
}

fn downloads_dir() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".into());
    let dir = PathBuf::from(home).join("Downloads").join("红果短剧");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

fn sanitize_name(s: &str) -> String {
    let cleaned: String = s.chars().map(|c| if matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' | '\n' | '\r') { '_' } else { c }).collect();
    let t = cleaned.trim().trim_matches('.').to_string();
    if t.is_empty() { "未命名短剧".into() } else { t.chars().take(80).collect() }
}

fn hg_card_item(s: &Series, index: usize) -> CardItem {
    let mut c = CardItem::blank(&s.title);
    let ep = if !s.episode_label.is_empty() { s.episode_label.clone() } else if s.episode_count > 0 { format!("全 {} 集", s.episode_count) } else { String::new() };
    c.cover = s.cover.clone();
    c.subtitle = format!("{} · {}", s.source_name(), if ep.is_empty() { "短剧" } else { &ep });
    c.extra = if ep.is_empty() { format!("{} 短剧", s.source_name()) } else { ep };
    c.desc = s.description.clone();
    c.style = CardStyle::Poster;
    c.action = CardAction::HgSeries { index };
    c.tint = widgets::tint_for(&s.id, 11);
    c
}

impl App {
    pub fn fill_hongguo_grid(self: &Rc<Self>, holder: &GtkBox) {
        for c in holder.children() { holder.remove(&c); }
        let (search_active, query, filter, desired_key, loaded_key, has_err, err) = {
            let s = self.state.borrow();
            let key = if s.search_active { format!("search:{}", s.search_query) } else { format!("tab:{}", s.video_filter) };
            (s.search_active, s.search_query.clone(), s.video_filter, key, s.hg_loaded_key.clone(), s.hg_error.is_some(), s.hg_error.clone())
        };
        if filter == 5 && !search_active {
            self.fill_hongguo_local_grid(holder);
            return;
        }
        if loaded_key == desired_key {
            if has_err { self.show_hongguo_error(holder, err.unwrap_or_default()); return; }
            self.render_hongguo_cards(holder);
            return;
        }
        let loading = Label::new(Some(if search_active { "正在搜索红果与西饭短剧…" } else { "正在加载红果短剧目录…" }));
        loading.style_context().add_class("loading"); loading.set_margin_top(140); loading.set_halign(Align::Center);
        holder.pack_start(&loading, false, false, 0); holder.show_all();
        let token = self.state.borrow().gen;
        let q = query.clone();
        let holder_c = holder.clone();
        self.spawn_bg(move || -> Result<Vec<Series>, String> {
            if search_active {
                let hg = hg_net::search_hongguo(&q, 1);
                let xf = hg_net::search_xifan(&q, 1);
                match (hg, xf) {
                    (Ok((mut a, _)), Ok((b, _))) => {
                        for s in b { if !a.iter().any(|x| x.title == s.title || x.id == s.id) { a.push(s); } }
                        Ok(a)
                    }
                    (Ok((a, _)), Err(_)) => Ok(a),
                    (Err(_), Ok((b, _))) => Ok(b),
                    (Err(e1), Err(e2)) => Err(format!("红果：{e1}；西饭：{e2}")),
                }
            } else {
                let res = match filter {
                    0 => hg_net::browse("hongguo", "hot-drama", "", 1),
                    1 => hg_net::browse("hongguo", "real-drama", "", 1),
                    2 => hg_net::browse("hongguo", "comic-drama", "", 1),
                    3 => hg_net::browse("hongguo", "ai-drama", "", 1),
                    4 => hg_net::browse("xifan", "", "", 1),
                    _ => hg_net::browse("hongguo", "hot-drama", "", 1),
                }?;
                if res.results.is_empty() && !res.message.is_empty() { return Err(res.message); }
                Ok(res.results)
            }
        }, move |app, res| {
            if app.state.borrow().mode != Mode::Hongguo || app.state.borrow().page != Page::Home || app.state.borrow().gen != token { return; }
            {
                let mut s = app.state.borrow_mut();
                s.hg_loaded_key = desired_key.clone();
                match res { Ok(list) => { s.hg_series = list; s.hg_error = None; } Err(e) => { s.hg_series.clear(); s.hg_error = Some(e); } }
            }
            app.fill_hongguo_grid(&holder_c);
        });
    }

    fn show_hongguo_error(self: &Rc<Self>, holder: &GtkBox, msg: String) {
        let boxv = GtkBox::new(gtk::Orientation::Vertical, 10);
        boxv.set_margin_top(120); boxv.set_halign(Align::Center);
        let t = Label::new(Some("红果短剧加载失败")); t.style_context().add_class("empty-title");
        let sub = Label::new(Some(&msg)); sub.style_context().add_class("empty-sub"); sub.set_line_wrap(true); sub.set_max_width_chars(52); sub.set_justify(gtk::Justification::Center);
        let hint = Label::new(Some("可点击「刷新」重试，或切换「西饭目录 / 本地片库」")); hint.style_context().add_class("faint");
        let a = self.clone();
        let retry = text_button("重新加载", "ghost-btn", move || { { let mut s = a.state.borrow_mut(); s.hg_loaded_key.clear(); s.hg_error = None; } a.render_home(); });
        retry.set_halign(Align::Center);
        boxv.pack_start(&t, false, false, 0); boxv.pack_start(&sub, false, false, 0); boxv.pack_start(&hint, false, false, 2); boxv.pack_start(&retry, false, false, 6);
        holder.pack_start(&boxv, false, false, 0); holder.show_all();
    }

    fn render_hongguo_cards(self: &Rc<Self>, holder: &GtkBox) {
        let (list, search_active, query, filter) = { let s = self.state.borrow(); (s.hg_series.clone(), s.search_active, s.search_query.clone(), s.video_filter) };
        if list.is_empty() {
            let boxv = GtkBox::new(gtk::Orientation::Vertical, 8); boxv.set_halign(Align::Center); boxv.set_margin_top(130);
            let t = Label::new(Some(if search_active { "没有找到相关短剧" } else { "该栏目暂无内容" })); t.style_context().add_class("empty-title");
            let sub = Label::new(Some(if search_active { "换个剧名或关键词再试试" } else { "点击右上角「刷新」或切换其他栏目" })); sub.style_context().add_class("empty-sub");
            boxv.pack_start(&t, false, false, 0); boxv.pack_start(&sub, false, false, 0);
            holder.pack_start(&boxv, false, false, 0); holder.show_all();
            return;
        }
        let win_w = self.window_width() as f64;
        let total_w = (win_w - 190.0).max(900.0);
        let boxv = GtkBox::new(gtk::Orientation::Vertical, 8);
        boxv.set_halign(Align::Center); boxv.set_margin_top(2); boxv.set_margin_bottom(30);
        let header = if search_active {
            format!("红果 + 西饭双源搜索 “{}” · {} 部", query, list.len())
        } else {
            let n = ["热播榜", "真人剧", "漫剧", "AI剧", "西饭目录", "本地片库"].get(filter).copied().unwrap_or("红果短剧");
            if filter == 4 { format!("西饭官方 App 聚合目录 · {} 部", list.len()) } else { format!("红果{} · {} 部", n, list.len()) }
        };
        let lab = Label::new(Some(&header)); lab.style_context().add_class("meta"); lab.set_halign(Align::Center);
        boxv.pack_start(&lab, false, false, 2);
        let flow = FlowBox::new();
        flow.set_selection_mode(gtk::SelectionMode::None);
        flow.set_homogeneous(true); flow.set_max_children_per_line(5);
        flow.set_column_spacing(16); flow.set_row_spacing(22);
        flow.set_halign(Align::Center); flow.set_valign(Align::Start);
        flow.set_margin_top(4); flow.set_margin_bottom(36);
        let cw = ((total_w - 4.0 * 16.0 - 12.0) / 5.0).clamp(190.0, 310.0);
        let cover_h = (cw * 1.32).round();
        for (idx, s) in list.iter().enumerate() {
            let c = widgets::cover_card(self, hg_card_item(s, idx), widgets::CardOpts::new(cw as i32, (cover_h + 46.0) as i32, true));
            flow.add(&c);
        }
        boxv.pack_start(&flow, false, false, 0);
        holder.pack_start(&boxv, false, false, 0); holder.show_all();
    }

    pub fn open_hg_detail_by_index(self: &Rc<Self>, index: usize) {
        let Some(series) = self.state.borrow().hg_series.get(index).cloned() else { self.toast("该短剧已不在当前列表中"); return; };
        self.open_hg_detail_series(series);
    }

    fn open_hg_detail_series(self: &Rc<Self>, series: Series) {
        if let Some(a) = self.state.borrow_mut().alive_video.take() { a.set(false); }
        self.video.stop();
        self.music.stop();
        let token = {
            let mut s = self.state.borrow_mut();
            s.page = Page::HgDetail; s.gen += 1; s.now_playing = None; s.current_ep = None;
            s.hg_detail = None; s.hg_detail_error = None; s.hg_ep_selected = 1; s.gen
        };
        self.clear_content();
        self.sidebar.show_all();
        let root = GtkBox::new(gtk::Orientation::Vertical, 0);
        let top = GtkBox::new(gtk::Orientation::Horizontal, 10);
        top.set_margin_start(26); top.set_margin_end(30); top.set_margin_top(12); top.set_margin_bottom(4);
        let a = self.clone();
        let back = text_button("‹ 返回", "ghost-btn", move || { a.go_back(); });
        top.pack_start(&back, false, false, 0);
        let hint = Label::new(Some(&format!("短剧详情 · {}", series.source_name()))); hint.style_context().add_class("meta"); hint.set_valign(Align::Center);
        top.pack_start(&hint, false, false, 8);
        root.pack_start(&top, false, false, 0);
        let loading = Label::new(Some("正在加载短剧详情与分集列表…")); loading.style_context().add_class("loading"); loading.set_vexpand(true);
        root.pack_start(&loading, true, true, 0);
        self.content.pack_start(&root, true, true, 0);
        root.show_all();
        let sid = series.id.clone();
        let (tx, rx) = mpsc::channel::<Result<Detail, String>>();
        std::thread::spawn(move || { let _ = tx.send(hg_net::detail(&sid)); });
        let app = self.clone(); let root_c = root.clone(); let series_c = series.clone();
        glib::timeout_add_local(Duration::from_millis(80), move || {
            match rx.try_recv() {
                Ok(Ok(detail)) => {
                    if app.state.borrow().page == Page::HgDetail && app.state.borrow().gen == token {
                        let first = detail.episodes.iter().find(|e| !e.locked).or_else(|| detail.episodes.first()).map(|e| e.index).unwrap_or(1);
                        { let mut s = app.state.borrow_mut(); s.hg_ep_selected = first; s.hg_detail = Some(detail.clone()); s.hg_detail_error = None; }
                        for c in root_c.children() { root_c.remove(&c); }
                        app.render_hg_detail_page(&root_c, &detail);
                    }
                    glib::ControlFlow::Break
                }
                Ok(Err(e)) => {
                    if app.state.borrow().page == Page::HgDetail && app.state.borrow().gen == token {
                        app.state.borrow_mut().hg_detail_error = Some(e.clone());
                        app.render_hg_detail_error(&root_c, &series_c, &e);
                    }
                    glib::ControlFlow::Break
                }
                Err(mpsc::TryRecvError::Empty) => glib::ControlFlow::Continue,
                Err(mpsc::TryRecvError::Disconnected) => glib::ControlFlow::Break,
            }
        });
    }

    fn render_hg_detail_error(self: &Rc<Self>, root: &GtkBox, series: &Series, err: &str) {
        for c in root.children() { root.remove(&c); }
        let top = GtkBox::new(gtk::Orientation::Horizontal, 10);
        top.set_margin_start(26); top.set_margin_end(30); top.set_margin_top(12); top.set_margin_bottom(4);
        let a = self.clone();
        let back = text_button("‹ 返回", "ghost-btn", move || { a.go_back(); });
        top.pack_start(&back, false, false, 0);
        let hint = Label::new(Some(if series.id.starts_with("xifan:") { "西饭短剧详情" } else { "红果短剧详情" })); hint.style_context().add_class("meta"); hint.set_valign(Align::Center);
        top.pack_start(&hint, false, false, 8);
        root.pack_start(&top, false, false, 0);
        let boxv = GtkBox::new(gtk::Orientation::Vertical, 10); boxv.set_halign(Align::Center); boxv.set_margin_top(120);
        let t = Label::new(Some("短剧详情加载失败")); t.style_context().add_class("empty-title");
        let sub = Label::new(Some(err)); sub.style_context().add_class("empty-sub"); sub.set_line_wrap(true); sub.set_max_width_chars(50); sub.set_justify(gtk::Justification::Center);
        let a2 = self.clone(); let s2 = series.clone();
        let retry = text_button("重试", "ghost-btn", move || { a2.open_hg_detail_series(s2.clone()); });
        retry.set_halign(Align::Center);
        boxv.pack_start(&t, false, false, 0); boxv.pack_start(&sub, false, false, 0); boxv.pack_start(&retry, false, false, 6);
        root.pack_start(&boxv, false, false, 0);
        root.show_all();
    }

    pub fn render_hg_detail_current(self: &Rc<Self>) {
        self.video.stop();
        let detail = self.state.borrow().hg_detail.clone();
        let Some(detail) = detail else { self.state.borrow_mut().page = Page::Home; self.render_home(); return; };
        { let mut s = self.state.borrow_mut(); s.page = Page::HgDetail; s.gen += 1; s.now_playing = None; s.current_ep = None; }
        self.clear_content();
        self.sidebar.show_all();
        let root = GtkBox::new(gtk::Orientation::Vertical, 0);
        self.content.pack_start(&root, true, true, 0);
        root.show_all();
        self.render_hg_detail_page(&root, &detail);
    }

    fn render_hg_detail_page(self: &Rc<Self>, root: &GtkBox, detail: &Detail) {
        for c in root.children() { root.remove(&c); }
        let dark = self.state.borrow().dark;
        let selected = self.state.borrow().hg_ep_selected;
        let series = &detail.series;
        let is_xifan = series.id.starts_with("xifan:");
        let cover_ref = if is_xifan { "" } else { "https://hongguoduanju.com/" };

        let top = GtkBox::new(gtk::Orientation::Horizontal, 10);
        top.set_margin_start(26); top.set_margin_end(30); top.set_margin_top(12); top.set_margin_bottom(4);
        let a = self.clone();
        let back = text_button("‹ 返回", "ghost-btn", move || { a.go_back(); });
        top.pack_start(&back, false, false, 0);
        let hint = Label::new(Some(&format!("短剧详情 · {} · {} 集", series.source_name(), detail.episodes.len()))); hint.style_context().add_class("meta"); hint.set_valign(Align::Center);
        top.pack_start(&hint, false, false, 8);
        let a_dl = self.clone();
        let dl_btn = text_button("下载管理", "ghost-btn", move || a_dl.show_hg_downloads_dialog());
        top.pack_end(&dl_btn, false, false, 0);
        root.pack_start(&top, false, false, 0);

        let scroll = ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
        scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
        scroll.set_vexpand(true);
        let body = GtkBox::new(gtk::Orientation::Vertical, 16);
        body.set_margin_start(34); body.set_margin_end(40); body.set_margin_top(8); body.set_margin_bottom(42);

        let hero = GtkBox::new(gtk::Orientation::Horizontal, 28);
        hero.set_halign(Align::Start);
        let tint = widgets::tint_for(&series.id, 11);
        let cover = widgets::cover_image(&series.cover, 236, 320, 14.0, &series.title, tint, dark, cover_ref);
        hero.pack_start(&cover, false, false, 0);
        let info = GtkBox::new(gtk::Orientation::Vertical, 10);
        info.set_hexpand(true);
        let title = Label::new(Some(&series.title));
        title.style_context().add_class("detail-title"); title.set_halign(Align::Start); title.set_line_wrap(true); title.set_max_width_chars(26); title.set_xalign(0.0);
        info.pack_start(&title, false, false, 0);
        let meta_row = GtkBox::new(gtk::Orientation::Horizontal, 10);
        let src = Label::new(Some(series.source_name())); src.style_context().add_class("badge-pink"); src.set_valign(Align::Center);
        meta_row.pack_start(&src, false, false, 0);
        let ep_label = if !series.episode_label.is_empty() { series.episode_label.clone() } else if series.episode_count > 0 { format!("全 {} 集", series.episode_count) } else { format!("共 {} 集", detail.episodes.len()) };
        let ep_l = Label::new(Some(&ep_label)); ep_l.style_context().add_class("meta"); ep_l.set_valign(Align::Center);
        meta_row.pack_start(&ep_l, false, false, 0);
        let comp = match series.completion.as_str() { "completed" => "已完结", "ongoing" => "连载中", "unknown" | "" => "", other => other };
        if !comp.is_empty() { let c = Label::new(Some(comp)); c.style_context().add_class("meta"); c.set_valign(Align::Center); meta_row.pack_start(&c, false, false, 0); }
        if let Some(r) = detail.rating { let rl = Label::new(Some(&format!("{:.1} 分", r))); rl.style_context().add_class("badge-amber"); rl.set_valign(Align::Center); meta_row.pack_start(&rl, false, false, 0); }
        info.pack_start(&meta_row, false, false, 0);
        if !series.tags.is_empty() {
            let tags = Label::new(Some(&series.tags.join(" · "))); tags.style_context().add_class("meta"); tags.set_halign(Align::Start); tags.set_line_wrap(true); tags.set_max_width_chars(46); tags.set_xalign(0.0);
            info.pack_start(&tags, false, false, 0);
        }
        let desc_text = if series.description.trim().is_empty() { "暂无简介".to_string() } else { series.description.clone() };
        let desc = Label::new(Some(&desc_text)); desc.style_context().add_class("detail-desc"); desc.set_halign(Align::Start); desc.set_line_wrap(true); desc.set_max_width_chars(52); desc.set_xalign(0.0);
        info.pack_start(&desc, true, true, 2);
        if !detail.note.is_empty() {
            let note = Label::new(Some(&detail.note)); note.style_context().add_class("faint"); note.set_halign(Align::Start); note.set_line_wrap(true); note.set_max_width_chars(56); note.set_xalign(0.0);
            info.pack_start(&note, false, false, 2);
        }
        let sel_l = Label::new(Some(&format!("已选：第 {} 集", selected))); sel_l.style_context().add_class("meta"); sel_l.set_halign(Align::Start);
        info.pack_start(&sel_l, false, false, 2);
        let actions = GtkBox::new(gtk::Orientation::Horizontal, 10);
        let a_play = self.clone(); let d_play = detail.clone();
        let play = text_button(&format!("▷  播放第 {} 集", selected), "accent-btn", move || a_play.play_hg_selected(&d_play));
        actions.pack_start(&play, false, false, 0);
        let a_down = self.clone(); let d_down = detail.clone();
        let down = text_button(&format!("⇩  下载第 {} 集", selected), "ghost-btn", move || a_down.start_hg_download_selected(&d_down));
        actions.pack_start(&down, false, false, 0);
        if !is_xifan {
            let url = format!("https://hongguoduanju.com/detail?series_id={}", series.id);
            let a_open = self.clone();
            let open = text_button("打开来源页面", "ghost-btn", move || {
                match std::process::Command::new("xdg-open").arg(&url).spawn() { Ok(_) => {}, Err(e) => a_open.toast(&format!("无法打开浏览器：{e}")) }
            });
            actions.pack_start(&open, false, false, 0);
        }
        info.pack_start(&actions, false, false, 6);
        hero.pack_start(&info, true, true, 0);
        body.pack_start(&hero, false, false, 0);

        let ep_title = Label::new(Some(&format!("选集 · 共 {} 集（单击选择，再按播放或下载）", detail.episodes.len())));
        ep_title.style_context().add_class("section-title"); ep_title.set_halign(Align::Start);
        body.pack_start(&ep_title, false, false, 2);
        if detail.episodes.is_empty() {
            let l = Label::new(Some("暂无可播放分集（可能来源页未公开目录，请切换西饭目录搜索同剧）")); l.style_context().add_class("empty-sub"); l.set_halign(Align::Start);
            body.pack_start(&l, false, false, 0);
        } else {
            let grid = Grid::new();
            grid.set_column_homogeneous(true);
            grid.set_column_spacing(10); grid.set_row_spacing(10);
            grid.set_hexpand(true);
            grid.set_halign(Align::Start); grid.set_valign(Align::Start);
            let cols: i32 = 10;
            for (i, ep) in detail.episodes.iter().enumerate() {
                let mut txt = format!("第{}集", ep.index);
                if ep.locked { txt.push_str(" · 锁"); }
                let label = Label::new(Some(&txt));
                let btn = gtk::Button::new(); btn.add(&label);
                btn.style_context().add_class("ep-btn");
                if ep.index == selected { btn.style_context().add_class("active"); }
                let a = self.clone(); let d = detail.clone(); let r = root.clone(); let idx = ep.index;
                btn.connect_clicked(move |_| {
                    a.state.borrow_mut().hg_ep_selected = idx;
                    a.render_hg_detail_page(&r, &d);
                });
                grid.attach(&btn, (i as i32) % cols, (i as i32) / cols, 1, 1);
            }
            body.pack_start(&grid, false, false, 0);
        }
        scroll.add(&body);
        root.pack_start(&scroll, true, true, 0);
        root.show_all();
    }

    fn play_hg_selected(self: &Rc<Self>, detail: &Detail) {
        let idx = self.state.borrow().hg_ep_selected;
        let Some(ep) = detail.episodes.iter().find(|e| e.index == idx).cloned() else { self.toast("找不到所选分集"); return; };
        if ep.locked { self.toast("该集当前锁定/未开放，受来源权限限制"); return; }
        let series = detail.series.clone();
        let sid = series.id.clone();
        let ep_c = ep.clone();
        self.toast("正在解析播放地址…");
        self.spawn_bg(move || -> Result<(String, f64), String> {
            let url = hg_net::resolve_play(&sid, &ep_c.vid, &ep_c.play_url)?;
            let referer = if sid.starts_with("xifan:") { "" } else { "https://hongguoduanju.com/" };
            let dur = crate::media::probe_duration(&url, referer);
            Ok((url, dur))
        }, move |app, res| {
            match res {
                Ok((url, dur)) => {
                    if app.state.borrow().page != Page::HgDetail { return; }
                    let is_xifan = series.id.starts_with("xifan:");
                    let referer = if is_xifan { "" } else { "https://hongguoduanju.com/" };
                    let title = format!("{} · 第{}集", series.title, ep.index);
                    let sub = format!("{} · 原生播放器", series.source_name());
                    let kind = if is_xifan { "西饭短剧" } else { "红果短剧" };
                    app.play_remote_video(&title, &sub, &url, referer, dur, Mode::Hongguo, kind, &series.title, VideoReturn::HgDetail);
                }
                Err(e) => app.toast(&format!("播放失败：{e}")),
            }
        });
    }

    fn start_hg_download_selected(self: &Rc<Self>, detail: &Detail) {
        let idx = self.state.borrow().hg_ep_selected;
        let Some(ep) = detail.episodes.iter().find(|e| e.index == idx).cloned() else { self.toast("找不到所选分集"); return; };
        if ep.locked { self.toast("该集当前锁定/未开放，无法下载"); return; }
        let series = detail.series.clone();
        let dir = downloads_dir();
        let final_path = dir.join(format!("{} - 第{}集.mp4", sanitize_name(&series.title), ep.index));
        let final_s = final_path.to_string_lossy().to_string();
        if std::fs::metadata(&final_path).map(|m| m.len() > 0).unwrap_or(false) {
            self.toast(&format!("该集已下载：{}", final_s));
            return;
        }
        let shared = Arc::new(Mutex::new(HgDownloadShared { status: "解析播放地址…".into(), ..Default::default() }));
        self.state.borrow_mut().hg_downloads.push(HgDownloadView { title: series.title.clone(), ep: ep.index, shared: shared.clone() });
        self.toast(&format!("已开始下载：《{}》第 {} 集（右上角「下载」查看进度）", series.title, ep.index));
        let sid = series.id.clone();
        let part_s = format!("{final_s}.part");
        std::thread::spawn(move || {
            let resolved = if sid.starts_with("xifan:") {
                if ep.play_url.is_empty() { Err("西饭未提供有效播放地址".into()) } else { Ok(ep.play_url.clone()) }
            } else {
                hg_net::resolve_play(&sid, &ep.vid, &ep.play_url)
            };
            let url = match resolved {
                Ok(u) => u,
                Err(e) => { if let Ok(mut g) = shared.lock() { g.status = "失败".into(); g.error = e; } return; }
            };
            if let Ok(mut g) = shared.lock() { g.status = "下载中".into(); }
            let referer_owned = if sid.starts_with("xifan:") { None } else { Some("https://hongguoduanju.com/".to_string()) };
            let sh_cb = shared.clone();
            let start = Instant::now();
            let res = hg_net::download_to(&url, referer_owned.as_deref(), &part_s, move |got, total| {
                if let Ok(mut g) = sh_cb.lock() {
                    g.got = got; g.total = total;
                    let secs = start.elapsed().as_secs_f64().max(0.001);
                    g.speed = format!("{:.2} MB/s", got as f64 / 1048576.0 / secs);
                }
                true
            });
            match res {
                Ok(bytes) => {
                    let _ = std::fs::rename(&part_s, &final_s);
                    if let Ok(mut g) = shared.lock() { g.status = "已完成".into(); g.got = bytes; g.total = bytes; g.speed.clear(); g.file = final_s; g.error.clear(); }
                }
                Err(e) => {
                    let _ = std::fs::remove_file(&part_s);
                    if let Ok(mut g) = shared.lock() { g.status = "失败".into(); g.speed.clear(); g.error = e; }
                }
            }
        });
    }

    pub fn show_hg_downloads_dialog(self: &Rc<Self>) {
        let dlg = Dialog::with_buttons(Some("红果短剧 · 下载管理"), Some(&self.win), gtk::DialogFlags::MODAL, &[("关闭", gtk::ResponseType::Close)]);
        dlg.set_default_size(680, 480);
        let area = dlg.content_area();
        let outer = GtkBox::new(gtk::Orientation::Vertical, 10);
        outer.set_margin_start(24); outer.set_margin_end(24); outer.set_margin_top(18); outer.set_margin_bottom(14);
        let dialog_title = Label::new(Some("红果短剧 · 下载管理")); dialog_title.style_context().add_class("section-title"); dialog_title.set_halign(Align::Start);
        outer.pack_start(&dialog_title, false, false, 2);
        let head = GtkBox::new(gtk::Orientation::Horizontal, 10);
        let dir = downloads_dir();
        let path_l = Label::new(Some(&format!("下载目录：{}", dir.to_string_lossy()))); path_l.style_context().add_class("meta"); path_l.set_halign(Align::Start); path_l.set_hexpand(true); path_l.set_ellipsize(gtk::pango::EllipsizeMode::Middle);
        head.pack_start(&path_l, true, true, 0);
        let dir_c = dir.clone();
        let open = text_button("打开目录", "ghost-btn", move || { let _ = std::process::Command::new("xdg-open").arg(&dir_c).spawn(); });
        head.pack_end(&open, false, false, 0);
        outer.pack_start(&head, false, false, 0);
        let sw = ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
        sw.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic); sw.set_vexpand(true);
        let list = GtkBox::new(gtk::Orientation::Vertical, 10);
        sw.add(&list);
        outer.pack_start(&sw, true, true, 0);
        area.pack_start(&outer, true, true, 0);
        dlg.show_all();
        rebuild_dl_list(self, &list, &dlg);
        let app_t = self.clone(); let list_t = list.clone(); let dlg_t = dlg.clone();
        glib::timeout_add_local(Duration::from_millis(450), move || {
            if !dlg_t.is_visible() { return glib::ControlFlow::Break; }
            rebuild_dl_list(&app_t, &list_t, &dlg_t);
            glib::ControlFlow::Continue
        });
        let dc = dlg.clone();
        dlg.connect_response(move |d, _| { d.close(); dc.close(); });
    }
}

fn rebuild_dl_list(app: &Rc<App>, list: &GtkBox, dlg: &Dialog) {
    for c in list.children() { list.remove(&c); }
    let views = app.state.borrow().hg_downloads.clone();
    if views.is_empty() {
        let t = Label::new(Some("还没有下载任务")); t.style_context().add_class("empty-title"); t.set_halign(Align::Center); t.set_margin_top(30);
        let sub = Label::new(Some("在短剧详情页选集后点击「下载第 N 集」，任务会在这里显示进度")); sub.style_context().add_class("empty-sub"); sub.set_halign(Align::Center);
        list.pack_start(&t, false, false, 0); list.pack_start(&sub, false, false, 0);
        list.show_all();
        return;
    }
    for v in views.iter().rev() {
        let g = v.shared.lock().unwrap().clone();
        let row = GtkBox::new(gtk::Orientation::Vertical, 4);
        row.style_context().add_class("card");
        row.set_margin_start(4); row.set_margin_end(4);
        let title = Label::new(Some(&format!("《{}》 · 第{}集", v.title, v.ep))); title.style_context().add_class("song-title"); title.set_halign(Align::Start); title.set_ellipsize(gtk::pango::EllipsizeMode::End);
        row.pack_start(&title, false, false, 0);
        let mut line = format!("{}", if g.status.is_empty() { "等待中" } else { &g.status });
        if g.status == "下载中" {
            if g.total > 0 { line.push_str(&format!(" · {:.1}% · {:.1}/{:.1} MB", g.got as f64 / g.total as f64 * 100.0, g.got as f64 / 1048576.0, g.total as f64 / 1048576.0)); }
            else { line.push_str(&format!(" · {:.1} MB", g.got as f64 / 1048576.0)); }
            if !g.speed.is_empty() { line.push_str(&format!(" · {}", g.speed)); }
        }
        if !g.error.is_empty() { line.push_str(&format!(" · {}", g.error)); }
        let st = Label::new(Some(&line)); st.style_context().add_class("song-sub"); st.set_halign(Align::Start); st.set_line_wrap(true); st.set_max_width_chars(76); st.set_xalign(0.0);
        row.pack_start(&st, false, false, 0);
        if !g.file.is_empty() {
            let fp = Label::new(Some(&g.file)); fp.style_context().add_class("faint"); fp.set_halign(Align::Start); fp.set_ellipsize(gtk::pango::EllipsizeMode::Middle);
            row.pack_start(&fp, false, false, 0);
            let btns = GtkBox::new(gtk::Orientation::Horizontal, 8);
            let a = app.clone(); let title_s = v.title.clone(); let ep = v.ep; let file = g.file.clone(); let dlg_c = dlg.clone();
            let play = text_button("▷ 播放文件", "accent-btn", move || {
                dlg_c.close();
                let disp = format!("{} · 第{}集", title_s, ep);
                let dur = crate::media::probe_duration(&file, "");
                a.play_remote_video(&disp, "红果短剧 · 已下载文件 · 原生播放器", &file, "", dur, Mode::Hongguo, "红果下载", &file, VideoReturn::Home);
            });
            btns.pack_start(&play, false, false, 0);
            let a2 = app.clone(); let title_s2 = v.title.clone(); let ep2 = v.ep; let file2 = g.file.clone();
            let replay = text_button("重新下载", "ghost-btn", move || {
                if let Some(d) = a2.state.borrow().hg_detail.clone() {
                    if d.series.title == title_s2 {
                        if let Some(e) = d.episodes.iter().find(|e| e.index == ep2).cloned() {
                            let _ = std::fs::remove_file(&file2);
                            a2.state.borrow_mut().hg_ep_selected = ep2;
                            a2.start_hg_download_selected(&d);
                            return;
                        }
                    }
                }
                a2.toast("请先在对应短剧详情页选集后再下载");
            });
            btns.pack_start(&replay, false, false, 0);
            row.pack_start(&btns, false, false, 4);
        }
        list.pack_start(&row, false, false, 0);
    }
    list.show_all();
}

#[allow(dead_code)]
fn _keep_episode(_: Episode) {}
