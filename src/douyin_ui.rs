//! 抖音模式界面：匿名推荐流（ttwid + a_bogus 签名）、匿名搜索、远程封面与原生播放。
//! 合并自 mydouyin-native 的 douyin.rs / sign.rs 核心能力，复用 jvideo 的声音与卡片框架。
use gtk::prelude::*;
use gtk::{Align, Box as GtkBox, FlowBox, Label};
use std::rc::Rc;

use crate::app::{text_button, App, Page, VideoReturn};
use crate::douyin::{self, DyVideo};
use crate::net::{CardAction, CardItem, CardStyle};
use crate::theme::Mode;
use crate::widgets;

fn dy_card_item(v: &DyVideo, index: usize) -> CardItem {
    let mut c = CardItem::blank(if v.desc.trim().is_empty() { "抖音视频" } else { v.desc.trim() });
    c.subtitle = format!("@{}", if v.author.is_empty() { "抖音用户" } else { &v.author });
    c.cover = if !v.cover.is_empty() { v.cover.clone() } else { v.poster.clone() };
    c.extra = format!("{} 赞", douyin::fmt_count(v.likes));
    c.desc = if v.desc.trim().is_empty() { "点击播放抖音视频".to_string() } else { v.desc.trim().replace('\n', " ") };
    c.duration = (v.duration_ms / 1000) as u32;
    c.style = CardStyle::Landscape;
    c.action = CardAction::DyVideo { index };
    c.tint = widgets::tint_for(&v.id, 9);
    c
}

impl App {
    pub fn fill_douyin_grid(self: &Rc<Self>, holder: &GtkBox) {
        for c in holder.children() { holder.remove(&c); }
        let (search_active, query, filter, desired_key, loaded_key, has_err, err) = {
            let s = self.state.borrow();
            let key = if s.search_active { format!("search:{}", s.search_query) } else { format!("feed:{}", s.dy_refresh_idx) };
            (s.search_active, s.search_query.clone(), s.video_filter, key, s.dy_loaded_key.clone(), s.dy_error.is_some(), s.dy_error.clone())
        };
        if filter == 1 && !search_active {
            self.fill_douyin_local_grid(holder);
            return;
        }
        if loaded_key == desired_key {
            if has_err { self.show_douyin_error(holder, err.unwrap_or_default()); return; }
            self.render_douyin_cards(holder);
            return;
        }
        // 尚未加载当前 key：显示加载中并异步请求
        let loading = Label::new(Some(if search_active { "正在搜索抖音视频…" } else { "正在加载抖音匿名推荐流…" }));
        loading.style_context().add_class("loading"); loading.set_margin_top(140); loading.set_halign(Align::Center);
        holder.pack_start(&loading, false, false, 0); holder.show_all();
        let token = self.state.borrow().gen;
        let refresh_idx = self.state.borrow().dy_refresh_idx;
        let q = query.clone();
        let holder_c = holder.clone();
        self.spawn_bg(move || {
            if search_active { douyin::search_videos(&q, 0) } else { douyin::feed(refresh_idx) }
        }, move |app, res| {
            if app.state.borrow().mode != Mode::Douyin || app.state.borrow().page != Page::Home || app.state.borrow().gen != token { return; }
            {
                let mut s = app.state.borrow_mut();
                s.dy_loaded_key = desired_key.clone();
                match res {
                    Ok(list) => { s.dy_videos = list; s.dy_error = None; }
                    Err(e) => { s.dy_videos.clear(); s.dy_error = Some(e); }
                }
            }
            app.fill_douyin_grid(&holder_c);
        });
    }

    fn show_douyin_error(self: &Rc<Self>, holder: &GtkBox, msg: String) {
        let boxv = GtkBox::new(gtk::Orientation::Vertical, 10);
        boxv.set_margin_top(120); boxv.set_halign(Align::Center);
        let t = Label::new(Some("抖音匿名接口暂时不可用")); t.style_context().add_class("empty-title");
        let sub = Label::new(Some(&msg)); sub.style_context().add_class("empty-sub"); sub.set_line_wrap(true); sub.set_max_width_chars(48); sub.set_justify(gtk::Justification::Center);
        let hint = Label::new(Some("可点击「刷新」重试；需要登录的搜索会明确提示，仍可在「本地片库」播放导入视频")); hint.style_context().add_class("faint"); hint.set_line_wrap(true); hint.set_max_width_chars(50);
        let a = self.clone();
        let retry = text_button("重新加载", "ghost-btn", move || {
            { let mut s = a.state.borrow_mut(); s.dy_loaded_key.clear(); s.dy_error = None; s.dy_refresh_idx = s.dy_refresh_idx.wrapping_add(1); }
            a.render_home();
        });
        retry.set_halign(Align::Center);
        boxv.pack_start(&t, false, false, 0); boxv.pack_start(&sub, false, false, 0); boxv.pack_start(&hint, false, false, 2); boxv.pack_start(&retry, false, false, 6);
        holder.pack_start(&boxv, false, false, 0); holder.show_all();
    }

    fn render_douyin_cards(self: &Rc<Self>, holder: &GtkBox) {
        let (videos, search_active, query) = { let s = self.state.borrow(); (s.dy_videos.clone(), s.search_active, s.search_query.clone()) };
        if videos.is_empty() {
            let boxv = GtkBox::new(gtk::Orientation::Vertical, 8); boxv.set_halign(Align::Center); boxv.set_margin_top(130);
            let t = Label::new(Some(if search_active { "没有找到相关抖音视频" } else { "推荐流暂时为空" })); t.style_context().add_class("empty-title");
            let sub = Label::new(Some(if search_active { "换个关键词再试试" } else { "点击右上角「刷新」重新拉取推荐流" })); sub.style_context().add_class("empty-sub");
            boxv.pack_start(&t, false, false, 0); boxv.pack_start(&sub, false, false, 0);
            holder.pack_start(&boxv, false, false, 0); holder.show_all();
            return;
        }
        let boxv = GtkBox::new(gtk::Orientation::Vertical, 8);
        boxv.set_halign(Align::Center);
        boxv.set_margin_top(2); boxv.set_margin_bottom(30);
        if search_active {
            let lab = Label::new(Some(&format!("抖音搜索 “{}” · {} 条结果（匿名可用）", query, videos.len())));
            lab.style_context().add_class("meta"); lab.set_halign(Align::Center);
            boxv.pack_start(&lab, false, false, 4);
        }
        let win_w = self.window_width() as f64;
        let total_w = (win_w - 190.0).max(900.0).min(1740.0);
        let feat_h_target = total_w * 0.34;
        let side_w = (feat_h_target * 0.62).clamp(280.0, 480.0);
        let feat_w = total_w - side_w - 16.0;
        let feat_h = feat_w * 9.0 / 16.0;
        let side_h = (feat_h - 12.0) / 2.0;
        let feat = widgets::cover_card(self, dy_card_item(&videos[0], 0), widgets::CardOpts::new(feat_w as i32, feat_h as i32, false).feature());
        let toprow = GtkBox::new(gtk::Orientation::Horizontal, 16);
        toprow.set_halign(Align::Center);
        toprow.pack_start(&feat, false, false, 0);
        let side_col = GtkBox::new(gtk::Orientation::Vertical, 12);
        for k in 1..videos.len().min(3) {
            let c = widgets::cover_card(self, dy_card_item(&videos[k], k), widgets::CardOpts::new(side_w as i32, side_h as i32, false).feature());
            side_col.pack_start(&c, false, false, 0);
        }
        if videos.len() == 1 {
            let tip = Label::new(Some("刷新或搜索可加载更多抖音视频")); tip.style_context().add_class("faint"); tip.set_margin_top(40);
            side_col.pack_start(&tip, false, false, 0);
        }
        toprow.pack_start(&side_col, false, false, 0);
        boxv.pack_start(&toprow, false, false, 8);
        if videos.len() > 3 {
            let title_row = GtkBox::new(gtk::Orientation::Horizontal, 8);
            title_row.set_halign(Align::Start); title_row.set_margin_top(18); title_row.set_margin_bottom(4);
            let t = Label::new(Some(if search_active { "搜索结果" } else { "更多推荐" })); t.style_context().add_class("section-title");
            title_row.pack_start(&t, false, false, 0);
            boxv.pack_start(&title_row, false, false, 0);
            let flow = FlowBox::new();
            flow.set_selection_mode(gtk::SelectionMode::None);
            flow.set_homogeneous(true); flow.set_max_children_per_line(3);
            flow.set_column_spacing(18); flow.set_row_spacing(16);
            flow.set_halign(Align::Center); flow.set_valign(Align::Start);
            let cw = ((total_w - 2.0 * 18.0) / 3.0).clamp(260.0, 480.0);
            let ch = cw * 9.0 / 16.0 + 46.0;
            for (idx, v) in videos.iter().enumerate().skip(3) {
                let c = widgets::cover_card(self, dy_card_item(v, idx), widgets::CardOpts::new(cw as i32, ch as i32, true));
                flow.add(&c);
            }
            boxv.pack_start(&flow, false, false, 0);
        }
        holder.pack_start(&boxv, false, false, 0); holder.show_all();
    }

    pub fn play_dy_video(self: &Rc<Self>, index: usize) {
        let Some(v) = self.state.borrow().dy_videos.get(index).cloned() else { self.toast("该抖音视频已不在当前列表中"); return; };
        let Some(url) = v.play_urls.first().cloned() else { self.toast("该视频没有可用的播放地址"); return; };
        let clean_desc = v.desc.trim().replace('\n', " ").replace('\r', " ");
        let display = if clean_desc.is_empty() { format!("抖音视频 {}", v.id) } else { widgets::ellipsize(&clean_desc, 46) };
        let author = if v.author.is_empty() { "抖音用户".to_string() } else { format!("@{}", v.author) };
        let subtitle = format!("抖音 · {} · {} 赞 · {} 评论", author, douyin::fmt_count(v.likes), douyin::fmt_count(v.comments));
        self.play_remote_video(&display, &subtitle, &url, "https://www.douyin.com/", v.duration(), Mode::Douyin, "抖音视频", &author, VideoReturn::Home);
    }
}
