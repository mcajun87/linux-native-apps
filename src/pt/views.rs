//! 页面渲染：首页 / 聚合搜索 / 下载管理 / 站点配置 / 设置（外观·网络·Cookie Cloud·备份·下载器·关于）/ 详情
use crate::pt::app::*;
use crate::pt::downloader;
use crate::pt::model::*;
use crate::pt::sites;
use crate::pt::ui::*;
use crate::pt::theme::ThemeKey;
use gtk::prelude::*;

const DEFAULT_VISIBLE_TAGS: [TagType; 12] = [TagType::Hot, TagType::Official, TagType::Chinese, TagType::ChineseTraditional, TagType::Mandarin, TagType::Diy, TagType::Complete, TagType::FourK, TagType::H265, TagType::WebDl, TagType::Dovi, TagType::BluRay];

fn scroll_reset(app: &App, top: bool) { if top { let _ = app.scroll.vadjustment().set_value(0.0); } }

fn discount_chip_text(it: &TorrentItem) -> String {
    let d = it.discount.display(); if d.is_empty() { return String::new(); }
    let mut s = d.to_string();
    if !it.discount_end_time.is_empty() {
        if let Ok(dt) = chrono::NaiveDateTime::parse_from_str(&it.discount_end_time, "%Y-%m-%d %H:%M:%S") {
            let mins = (dt - chrono::Local::now().naive_local()).num_minutes();
            if mins > 0 { if mins >= 60 { s.push_str(&format!(" {}h", mins / 60)); } else { s.push_str(&format!(" {}m", mins.max(1))); } } else { s.push_str(" 已结束"); }
        }
    }
    s
}

impl App {
    // ═══════════════════════ 顶栏 / 侧栏 ═══════════════════════
    pub fn render_header(&mut self) {
        self.update_header();
        let page = self.page;
        for (p, b, _) in &self.nav_buttons {
            let sc = b.style_context(); sc.remove_class("nav-active"); sc.remove_class("nav-btn");
            if *p == page || (page == Page::Detail && *p == Page::Home) { sc.add_class("nav-active"); } else { sc.add_class("nav-btn"); }
        }
    }

    pub fn render_sidebar(&mut self) {
        let active = self.page;
        for (p, b, _) in &self.nav_buttons {
            let sc = b.style_context(); sc.remove_class("nav-active"); sc.remove_class("nav-btn");
            if *p == active || (active == Page::Detail && *p == Page::Home) { sc.add_class("nav-active"); } else { sc.add_class("nav-btn"); }
        }
        clear_box(&self.sidebar_profile);
        let site = match self.active_site_owned() { Some(s) => s, None => { self.sidebar_profile.pack_start(&lbl("未选择站点", &["small", "dim"]), false, false, 0); self.sidebar_profile.show_all(); return; } };
        let card = gtk::Box::new(gtk::Orientation::Vertical, 4); card.style_context().add_class("subcard"); card.set_margin_top(4);
        let head = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        if let Some(p) = sites::site_icon(&site) { if let Ok(pb) = gdk_pixbuf::Pixbuf::from_file_at_scale(&p, 26, 26, true) { head.pack_start(&gtk::Image::from_pixbuf(Some(&pb)), false, false, 0); } }
        head.pack_start(&lbl(&site.name, &["h3"]), true, true, 0);
        let health_ok = self.state.health.get(&site.id).map(|h| h.status == "healthy").unwrap_or(false);
        let hdot = lbl(if health_ok { "● 正常" } else if self.state.health.contains_key(&site.id) { "● 异常" } else { "○ 未检测" }, &["tiny", if health_ok { "stat-up" } else { "dim" }]); head.pack_start(&hdot, false, false, 0);
        card.pack_start(&head, false, false, 0);
        if let Some(p) = self.state.profiles.get(&site.id) {
            card.pack_start(&lbl(&format!("👤 {}", if p.username.is_empty() { "未知用户" } else { &p.username }), &["small", "dim"]), false, false, 0);
            card.pack_start(&lbl(&format!("上传 {}  下载 {}", p.uploaded_text(), p.downloaded_text()), &["tiny"]), false, false, 0);
            let rcls = if p.share_rate >= 1.0 { "rate-good" } else { "rate-bad" };
            let rrow = gtk::Box::new(gtk::Orientation::Horizontal, 6);
            rrow.pack_start(&lbl(&format!("分享率 {:.2}", p.share_rate), &["small", rcls]), false, false, 0);
            rrow.pack_start(&lbl(&format!("魔力 {:.0}", p.bonus), &["small", "dim"]), false, false, 0);
            card.pack_start(&rrow, false, false, 0);
            if p.bonus_per_hour > 0.0 { card.pack_start(&lbl(&format!("时魔 {:.1}/h · 做种 {}", p.bonus_per_hour, fmt_bytes(p.seeding_size_bytes)), &["tiny", "dim"]), false, false, 0); }
        } else {
            card.pack_start(&lbl(&format!("{} · 尚未获取资料", site.site_type.as_str()), &["tiny", "dim"]), false, false, 0);
        }
        let btn = btn_with("刷新资料", &["soft-pill"]); btn.set_margin_top(4);
        let sid = site.id.clone();
        btn.connect_clicked(move |_| { with_app(|a| a.refresh_profile(&sid, false)); });
        card.pack_start(&btn, false, false, 0);
        self.sidebar_profile.pack_start(&card, false, false, 0);
        self.sidebar_profile.show_all();
    }

    // ═══════════════════════ 内容分发 ═══════════════════════
    pub fn render_content(&mut self) {
        clear_box(&self.content);
        let page = self.page;
        match page {
            Page::Home => self.page_home(),
            Page::Aggregate => self.page_aggregate(),
            Page::Downloads => self.page_downloads(),
            Page::Sites => self.page_sites(),
            Page::Settings => self.page_settings(),
            Page::Detail => self.page_detail(),
        }
        self.content.show_all();
    }

    pub fn pigeon_image(&self, width: i32) -> gtk::Image {
        let p = sites::pigeon_path(self.theme.name());
        if let Ok(pb) = gdk_pixbuf::Pixbuf::from_file(&p) { let h = (pb.height() as f64 * width as f64 / pb.width() as f64) as i32; if let Some(sc) = pb.scale_simple(width, h.max(10), gdk_pixbuf::InterpType::Bilinear) { return gtk::Image::from_pixbuf(Some(&sc)); } }
        gtk::Image::new()
    }

    // ═══════════════════════ 首页 ═══════════════════════
    fn page_home(&mut self) {
        let site = match self.active_site_owned() { Some(s) => s, None => { self.content.pack_start(&lbl("尚无站点配置", &["h2"]), false, false, 0); return; } };
        // 分类 + 收藏 + 标签行
        let top = gtk::Box::new(gtk::Orientation::Vertical, 10);
        let row1 = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let cat_name = self.home_category.and_then(|i| site.search_categories.get(i)).map(|c| if c.display_name.is_empty() { c.id.clone() } else { c.display_name.clone() }).unwrap_or_else(|| "综合".into());
        let catbtn = btn_with(&format!("▤ {} ▾", cat_name), &[if self.home_category.is_some() { "gold-pill" } else { "gold-pill" }]);
        let cats = site.search_categories.clone();
        catbtn.connect_clicked(move |b| { show_category_popover(b, cats.clone()); });
        row1.pack_start(&catbtn, false, false, 0);
        let favbtn = btn_with(if self.home_only_fav { "♥ 收藏" } else { "♡ 收藏" }, &[if self.home_only_fav { "gold-pill" } else { "soft-pill" }]);
        favbtn.connect_clicked(move |_| { with_app(|a| { a.home_only_fav = !a.home_only_fav; a.home_page = 1; a.search_home(); }); });
        row1.pack_start(&favbtn, false, false, 0);
        let sort_hint = lbl(&format!("{} 个分类 · 共 {} 条结果", site.search_categories.len(), self.home_result.as_ref().map(|r| r.total).unwrap_or(0)), &["small", "dim"]); sort_hint.set_valign(gtk::Align::Center); row1.pack_start(&sort_hint, false, false, 0);
        let refresh_btn = btn_with("↻ 刷新资料", &["soft-pill"]); let sid = site.id.clone();
        refresh_btn.connect_clicked(move |_| { with_app(|a| a.refresh_profile(&sid, false)); });
        row1.pack_end(&refresh_btn, false, false, 0);
        top.pack_start(&row1, false, false, 0);

        // 标签筛选
        let visible: Vec<TagType> = if self.state.prefs.visible_tags.is_empty() { DEFAULT_VISIBLE_TAGS.to_vec() } else { { let mut v: Vec<TagType> = self.state.prefs.visible_tags.iter().filter_map(|k| TagType::ALL.iter().copied().find(|t| t.key() == k)).collect(); if v.is_empty() { v = DEFAULT_VISIBLE_TAGS.to_vec(); } v } };
        let flow = gtk::FlowBox::new(); flow.set_selection_mode(gtk::SelectionMode::None); flow.set_max_children_per_line(14); flow.set_min_children_per_line(1); flow.set_column_spacing(6); flow.set_row_spacing(6);
        for t in visible {
            let selected = self.home_selected_tags.contains(&t);
            let b = btn_with(&format!("{} {}", t.content(), if selected { "✓" } else { "" }), &["chip", "tag-btn", &format!("tag-{}", t.key())]);
            if selected { b.style_context().add_class("tag-selected"); }
            else { b.style_context().add_class("tag-unselected"); }
            let tt = t;
            b.connect_clicked(move |_| { with_app(|a| { if !a.home_selected_tags.remove(&tt) { a.home_selected_tags.insert(tt); } a.render_content(); }); });
            flow.add(&b);
        }
        top.pack_start(&flow, false, false, 0);
        self.content.pack_start(&top, false, false, 0);

        // 资料卡片
        self.content.pack_start(&self.build_profile_card(&site), false, false, 0);

        // 结果
        if self.home_loading {
            let box_ = gtk::Box::new(gtk::Orientation::Horizontal, 10); box_.style_context().add_class("card"); box_.set_margin_top(4);
            let sp = gtk::Spinner::new(); sp.start(); box_.pack_start(&sp, false, false, 0);
            box_.pack_start(&lbl(&format!("正在搜索「{}」{}…", if self.home_keyword.is_empty() { site.name.clone() } else { self.home_keyword.clone() }, if self.home_only_fav { "（仅收藏）" } else { "" }), &["mid"]), false, false, 0);
            self.content.pack_start(&box_, false, false, 0);
            return;
        }
        if !self.home_error.is_empty() {
            let err = self.home_error.clone();
            let box_ = gtk::Box::new(gtk::Orientation::Horizontal, 10); box_.style_context().add_class("tip-card");
            let l = wrap_label(&format!("⚠ {}", err), &["mid"], 72); l.set_hexpand(true); box_.pack_start(&l, true, true, 0);
            let retry = btn_with("重试", &["orange-pill"]); retry.connect_clicked(move |_| { with_app(|a| a.search_home()); }); box_.pack_end(&retry, false, false, 0);
            self.content.pack_start(&box_, false, false, 0);
            return;
        }
        let result = match self.home_result.clone() { Some(r) => r, None => {
            let empty = gtk::Box::new(gtk::Orientation::Vertical, 8); empty.set_halign(gtk::Align::Center); empty.set_valign(gtk::Align::Center); empty.set_margin_top(36);
            let img = self.pigeon_image(200); img.set_halign(gtk::Align::Center); empty.pack_start(&img, false, false, 0);
            let l1 = lbl("输入关键词后按回车，开始搜索种子", &["h2"]); l1.set_halign(gtk::Align::Center); empty.pack_start(&l1, false, false, 0);
            let l2 = lbl(&format!("当前站点：{}（{}）· {} 个结果页", site.name, site.site_type.as_str(), if site.cred().trim().is_empty() { "未配置凭证" } else { "已配置凭证" }), &["small", "dim"]); l2.set_halign(gtk::Align::Center); empty.pack_start(&l2, false, false, 0);
            self.content.pack_start(&empty, false, false, 0);
            return;
        } };
        // 本地筛选与排序
        let mut items: Vec<TorrentItem> = result.items.clone();
        if !self.home_selected_tags.is_empty() { items.retain(|it| self.home_selected_tags.iter().all(|t| it.tags.contains(t))); }
        match self.home_sort { SortKey::Seeders => items.sort_by(|a, b| b.seeders.cmp(&a.seeders)), SortKey::Leechers => items.sort_by(|a, b| b.leechers.cmp(&a.leechers)), SortKey::Size => items.sort_by(|a, b| b.size_bytes.cmp(&a.size_bytes)), SortKey::Comments => items.sort_by(|a, b| b.comments.cmp(&a.comments)), SortKey::Default => {} }
        let sum = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        sum.pack_start(&lbl(&format!("共 {} 条结果 · 第 {} / {} 页{}", result.total, result.page_number, result.total_pages, if !self.home_selected_tags.is_empty() { format!(" · 已筛选 {} 条", items.len()) } else { String::new() }), &["small", "dim"]), false, false, 0);
        if items.len() > 40 { sum.pack_start(&lbl(&format!("（当前页 {} 条）", items.len()), &["small", "dim"]), false, false, 0); }
        self.content.pack_start(&sum, false, false, 0);
        if items.is_empty() {
            let l = wrap_label(&format!("没有找到匹配的种子。{}", if !self.home_selected_tags.is_empty() { "试试取消部分标签筛选，或检查站点分类参数。" } else { "可以更换关键词、切换分类或站点后再试。" }), &["mid", "dim"], 70); l.set_margin_top(20); self.content.pack_start(&l, false, false, 0);
        } else {
            let g = self.build_card_grid(&items, 2);
            self.content.pack_start(&g, false, false, 0);
        }
        // 分页
        let pager = gtk::Box::new(gtk::Orientation::Horizontal, 10); pager.set_halign(gtk::Align::Center); pager.set_margin_top(4);
        let prev = btn_with("← 上一页", &["soft-pill"]); prev.set_sensitive(result.page_number > 1 && !self.home_loading);
        prev.connect_clicked(move |_| { with_app(|a| { if a.home_page > 1 { a.home_page -= 1; a.search_home(); } }); });
        let next = btn_with("下一页 →", &["soft-pill"]); next.set_sensitive(result.page_number < result.total_pages);
        next.connect_clicked(move |_| { with_app(|a| { a.home_page += 1; a.search_home(); }); });
        pager.pack_start(&prev, false, false, 0); pager.pack_start(&lbl(&format!("第 {} / {} 页", result.page_number, result.total_pages.max(1)), &["mid"]), false, false, 0); pager.pack_end(&next, false, false, 0);
        self.content.pack_start(&pager, false, false, 0);
    }

    fn build_profile_card(&self, site: &SiteConfig) -> gtk::Box {
        let card = gtk::Box::new(gtk::Orientation::Horizontal, 16); card.style_context().add_class("card");
        let left = gtk::Box::new(gtk::Orientation::Horizontal, 8); left.set_size_request(170, -1);
        if let Some(p) = sites::site_icon(site) { if let Ok(pb) = gdk_pixbuf::Pixbuf::from_file_at_scale(&p, 38, 38, true) { left.pack_start(&gtk::Image::from_pixbuf(Some(&pb)), false, false, 0); } }
        let lv = gtk::Box::new(gtk::Orientation::Vertical, 0);
        lv.pack_start(&lbl(&site.name, &["h2"]), false, false, 0); lv.pack_start(&lbl(site.site_type.as_str(), &["tiny", "dim"]), false, false, 0); left.pack_start(&lv, false, false, 0);
        card.pack_start(&left, false, false, 0);
        match self.state.profiles.get(&site.id) {
            Some(p) => {
                let grid = gtk::Grid::new(); grid.set_column_spacing(22); grid.set_row_spacing(2); grid.set_hexpand(true);
                let metric = |title: &str, value: &str, cls: &str| -> gtk::Box { let v = gtk::Box::new(gtk::Orientation::Vertical, 0); v.pack_start(&lbl(value, &["h3", cls]), false, false, 0); v.pack_start(&lbl(title, &["tiny", "dim"]), false, false, 0); v };
                grid.attach(&metric("上传量", &p.uploaded_text(), "stat-up"), 0, 0, 1, 1);
                grid.attach(&metric("下载量", &p.downloaded_text(), "stat-down"), 1, 0, 1, 1);
                grid.attach(&metric("分享率", &format!("{:.2}", p.share_rate), if p.share_rate >= 1.0 { "rate-good" } else { "rate-bad" }), 2, 0, 1, 1);
                grid.attach(&metric("魔力值", &format!("{:.1}", p.bonus), ""), 3, 0, 1, 1);
                grid.attach(&metric("时魔", &format!("{:.1}/h", p.bonus_per_hour), ""), 4, 0, 1, 1);
                grid.attach(&metric("做种体积", &fmt_bytes(p.seeding_size_bytes), ""), 5, 0, 1, 1);
                grid.attach(&metric("最后访问", &short_time(&p.last_access).chars().take(16).collect::<String>(), ""), 6, 0, 1, 1);
                card.pack_start(&grid, true, true, 0);
                let rt = gtk::Box::new(gtk::Orientation::Vertical, 1); rt.set_valign(gtk::Align::Center);
                rt.pack_start(&lbl(&format!("👤 {}", p.username), &["small", "dim"]), false, false, 0);
                rt.pack_start(&lbl(&format!("更新于 {}", short_time(&p.fetched_at)), &["tiny", "dim"]), false, false, 0);
                card.pack_end(&rt, false, false, 0);
            }
            None => {
                let l = lbl("尚未获取站点资料 · 点击「刷新资料」从站点读取用户名 / 上传下载 / 魔力值 / 分享率", &["mid", "dim"]); l.set_hexpand(true); card.pack_start(&l, true, true, 0);
            }
        }
        card
    }

    pub fn build_card_grid(&mut self, items: &[TorrentItem], cols: i32) -> gtk::Grid {
        let grid = gtk::Grid::new(); grid.set_column_spacing(12); grid.set_row_spacing(12); grid.set_column_homogeneous(true);
        for (i, it) in items.iter().enumerate() {
            if !it.cover.is_empty() { let c = it.cover.clone(); self.ensure_cover(&c); }
            let card = self.build_torrent_card(it);
            card.set_hexpand(true);
            grid.attach(&card, (i as i32) % cols, (i as i32) / cols, 1, 1);
        }
        grid
    }

    pub fn build_torrent_card(&mut self, it: &TorrentItem) -> gtk::Box {
        let card = gtk::Box::new(gtk::Orientation::Horizontal, 12); card.style_context().add_class("card");
        // 封面
        if let Some(pb) = self.cover_pixbuf(&it.cover, 108, 146) {
            let img = gtk::Image::from_pixbuf(Some(&pb)); img.set_size_request(108, 146); img.set_valign(gtk::Align::Start); card.pack_start(&img, false, false, 0);
        } else {
            let ph = gtk::Overlay::new(); ph.set_size_request(108, 146); ph.set_valign(gtk::Align::Start);
            let bg = gtk::Box::new(gtk::Orientation::Vertical, 0); bg.style_context().add_class("cover-placeholder"); bg.set_size_request(108, 146);
            let l = lbl(if it.site_name.is_empty() { "PT" } else { &it.site_name }, &[]); l.set_halign(gtk::Align::Center); l.set_valign(gtk::Align::Center); l.set_line_wrap(true); l.set_justify(gtk::Justification::Center); l.set_max_width_chars(8); bg.set_center_widget(Some(&l)); ph.add(&bg);
            card.pack_start(&ph, false, false, 0);
        }
        let col = gtk::Box::new(gtk::Orientation::Vertical, 4); col.set_hexpand(true);
        // 标签行
        let chips = gtk::FlowBox::new(); chips.set_selection_mode(gtk::SelectionMode::None); chips.set_max_children_per_line(8); chips.set_min_children_per_line(1); chips.set_column_spacing(5); chips.set_row_spacing(3); chips.set_valign(gtk::Align::Start);
        if it.is_top { chips.add(&lbl("置顶", &["chip", "chip-yellow"])); }
        let dtext = discount_chip_text(it);
        if !dtext.is_empty() { chips.add(&lbl(&dtext, &["chip", &format!("chip-{}", it.discount.color_kind())])); }
        for t in it.tags.iter().take(6) { chips.add(&lbl(t.content(), &["chip", &format!("tag-{}", t.key())])); }
        if !it.download_status.is_empty() { chips.add(&lbl(if it.download_status == "completed" { "已下载" } else { "下载中" }, &["state-seeding"])); }
        col.pack_start(&chips, false, false, 0);
        // 标题
        let title = wrap_label(&it.name, &["title", "card-title"], 34); title.set_lines(2); title.set_ellipsize(gtk::pango::EllipsizeMode::End); title.set_tooltip_text(Some(&it.name)); title.set_margin_top(2); col.pack_start(&title, false, false, 0);
        if !it.small_descr.is_empty() { let sub = lbl(&it.small_descr, &["small", "dim"]); sub.set_ellipsize(gtk::pango::EllipsizeMode::End); sub.set_max_width_chars(40); sub.set_tooltip_text(Some(&it.small_descr)); col.pack_start(&sub, false, false, 0); }
        // 统计行
        let stats = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        stats.pack_start(&lbl(&format!("↑ {}", fmt_count(it.seeders)), &["small", "stat-up"]), false, false, 0);
        stats.pack_start(&lbl(&format!("↓ {}", fmt_count(it.leechers)), &["small", "stat-down"]), false, false, 0);
        stats.pack_start(&lbl(&it.size_text(), &["small"]), false, false, 0);
        let ago = human_ago(&it.created_date); if !ago.is_empty() { stats.pack_start(&lbl(&ago, &["small", "dim"]), false, false, 0); }
        stats.pack_start(&lbl(&format!("评论 {}", it.comments), &["small", "dim"]), false, false, 0);
        col.pack_start(&stats, false, false, 0);
        // 操作行
        let actions = gtk::Box::new(gtk::Orientation::Horizontal, 6); actions.set_margin_top(2);
        let detail = btn_with("查看详情", &["soft-pill"]); { let item = it.clone(); detail.connect_clicked(move |_| { with_app(|a| a.open_detail(item.clone())); }); }
        let heart = btn_with(if it.collection { "♥ 已收藏" } else { "♡ 收藏" }, &["heart"]); { let item = it.clone(); heart.connect_clicked(move |_| { with_app(|a| a.toggle_favorite(item.clone())); }); }
        let dl = btn_with("⇩ 下载", &["orange-pill"]); { let item = it.clone(); dl.connect_clicked(move |_| { with_app(|a| a.show_download_dialog(item.clone())); }); }
        actions.pack_start(&detail, false, false, 0); actions.pack_start(&heart, false, false, 0); actions.pack_end(&dl, false, false, 0);
        col.pack_start(&actions, false, false, 0);
        card.pack_start(&col, true, true, 0);
        card
    }

    // ═══════════════════════ 聚合搜索 ═══════════════════════
    fn page_aggregate(&mut self) {
        let top = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        top.pack_start(&lbl("聚合搜索", &["h2"]), false, false, 0);
        let cfgs = self.state.aggregate.search_configs.clone();
        for (i, c) in cfgs.iter().enumerate() {
            let b = btn_with(&format!("{} {}", if i == self.agg_config_idx { "●" } else { "○" }, c.name), &[if i == self.agg_config_idx { "gold-pill" } else { "soft-pill" }]);
            b.connect_clicked(move |_| { with_app(|a| { a.agg_config_idx = i; a.agg_items.clear(); a.agg_expected = 0; a.render_content(); }); });
            top.pack_start(&b, false, false, 0);
        }
        let setb = btn_with("聚合设置", &["soft-pill"]); setb.connect_clicked(move |_| { with_app(|a| a.show_aggregate_settings()); }); top.pack_end(&setb, false, false, 0);
        self.content.pack_start(&top, false, false, 0);
        let all_sites = self.agg_sites();
        let info = if self.agg_loading { format!("正在并发搜索 {} 个站点（{} 线程），已完成 {} 个…", self.agg_expected, self.state.aggregate.search_threads, self.agg_items.len()) }
            else if self.agg_items.is_empty() { format!("当前方案可用站点 {} 个。在上方搜索框输入关键词回车，将同时搜索多个站点。", all_sites.len()) }
            else { let ok = self.agg_items.iter().filter(|(_, _, r)| r.is_ok()).count(); let total: i64 = self.agg_items.iter().filter_map(|(_, _, r)| r.as_ref().ok().map(|x| x.total)).sum(); format!("共 {} 个站点响应（成功 {} / 失败 {}），合计约 {} 条结果", self.agg_items.len(), ok, self.agg_items.len() - ok, total) };
        let info_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        info_row.pack_start(&lbl(&info, &["small", "dim"]), true, true, 0);
        if self.agg_loading { let sp = gtk::Spinner::new(); sp.start(); info_row.pack_end(&sp, false, false, 0); }
        self.content.pack_start(&info_row, false, false, 0);
        if self.agg_items.is_empty() {
            let empty = gtk::Box::new(gtk::Orientation::Vertical, 8); empty.set_halign(gtk::Align::Center); empty.set_margin_top(30);
            let img = self.pigeon_image(180); img.set_halign(gtk::Align::Center); empty.pack_start(&img, false, false, 0);
            let l = lbl(&format!("搜索关键词：{}", if self.agg_keyword.is_empty() { "（尚未搜索）" } else { &self.agg_keyword }), &["mid", "dim"]); l.set_halign(gtk::Align::Center); empty.pack_start(&l, false, false, 0);
            let tips = lbl(&format!("可用站点：{}{}", all_sites.iter().take(8).map(|s| s.name.clone()).collect::<Vec<_>>().join("、"), if all_sites.len() > 8 { " 等" } else { "" }), &["small", "dim"]); tips.set_halign(gtk::Align::Center); tips.set_line_wrap(true); tips.set_max_width_chars(70); empty.pack_start(&tips, false, false, 0);
            self.content.pack_start(&empty, false, false, 0);
            return;
        }
        let mut entries = self.agg_items.clone();
        entries.sort_by(|a, b| a.1.cmp(&b.1));
        for (sid, sname, res) in entries {
            let sec = gtk::Box::new(gtk::Orientation::Vertical, 8);
            let head = gtk::Box::new(gtk::Orientation::Horizontal, 8);
            if let Some(s) = self.state.site_by_id(&sid) { if let Some(p) = sites::site_icon(s) { if let Ok(pb) = gdk_pixbuf::Pixbuf::from_file_at_scale(&p, 24, 24, true) { head.pack_start(&gtk::Image::from_pixbuf(Some(&pb)), false, false, 0); } } }
            head.pack_start(&lbl(&sname, &["h3"]), false, false, 0);
            match &res {
                Ok(r) => {
                    head.pack_start(&lbl(&format!("· {} 条结果（第 {} / {} 页）", r.total, r.page_number, r.total_pages.max(1)), &["small", "dim"]), false, false, 0);
                    sec.pack_start(&head, false, false, 0);
                    if r.items.is_empty() { sec.pack_start(&lbl("该站点没有匹配结果", &["small", "dim"]), false, false, 0); }
                    else {
                        let shown: Vec<TorrentItem> = r.items.iter().take(12).cloned().collect();
                        let g = self.build_card_grid(&shown, 2);
                        sec.pack_start(&g, false, false, 0);
                        if r.items.len() > 12 { sec.pack_start(&lbl(&format!("该站点仅展示前 12 / {} 条，更多请切到单站首页搜索", r.items.len()), &["tiny", "dim"]), false, false, 0); }
                    }
                }
                Err(e) => {
                    head.pack_start(&lbl("· 请求失败", &["small", "warn"]), false, false, 0);
                    sec.pack_start(&head, false, false, 0);
                    let l = wrap_label(&format!("⚠ {}", e), &["small", "dim"], 76); sec.pack_start(&l, false, false, 0);
                }
            }
            let wrap = gtk::Box::new(gtk::Orientation::Vertical, 0); wrap.style_context().add_class("section"); wrap.pack_start(&sec, true, true, 0);
            self.content.pack_start(&wrap, false, false, 0);
        }
    }

    // ═══════════════════════ 下载管理 ═══════════════════════
    fn page_downloads(&mut self) {
        let top = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        top.pack_start(&lbl("下载管理", &["h2"]), false, false, 0);
        let dls = self.state.downloaders.clone();
        let cur_id = self.selected_downloader().map(|d| d.id).unwrap_or_default();
        for d in &dls {
            let b = btn_with(&format!("{} {}", if d.id == cur_id { "●" } else { "○" }, d.name), &[if d.id == cur_id { "gold-pill" } else { "soft-pill" }]);
            let id = d.id.clone();
            b.connect_clicked(move |_| { with_app(|a| { a.dl_selected = id.clone(); a.dl_tasks.clear(); a.dl_error.clear(); a.refresh_downloads(); a.render_content(); }); });
            top.pack_start(&b, false, false, 0);
        }
        let add = btn_with("＋ 添加下载器", &["orange-pill"]); add.connect_clicked(move |_| { with_app(|a| a.show_downloader_dialog(None)); }); top.pack_end(&add, false, false, 0);
        let cfgbtn = btn_with("⚙ 下载器设置", &["soft-pill"]); cfgbtn.connect_clicked(move |_| { with_app(|a| { a.settings_tab = SettingsTab::Downloaders; a.page = Page::Settings; a.render_all(); }); }); top.pack_end(&cfgbtn, false, false, 0);
        let rbtn = btn_with("↻ 刷新", &["soft-pill"]); rbtn.connect_clicked(move |_| { with_app(|a| a.refresh_downloads()); }); top.pack_end(&rbtn, false, false, 0);
        self.content.pack_start(&top, false, false, 0);
        if dls.is_empty() {
            let card = gtk::Box::new(gtk::Orientation::Vertical, 8); card.style_context().add_class("card"); card.set_halign(gtk::Align::Center); card.set_margin_top(30);
            card.pack_start(&lbl("还没有下载器", &["h2"]), false, false, 0);
            card.pack_start(&lbl("支持 qBittorrent Web API v2、Transmission JSON-RPC、ruTorrent httprpc。\n添加后即可在种子卡片上一键推送下载。", &["mid", "dim"]), false, false, 0);
            let b = btn_with("＋ 添加下载器", &["orange-pill"]); b.set_halign(gtk::Align::Center); b.connect_clicked(move |_| { with_app(|a| a.show_downloader_dialog(None)); }); card.pack_start(&b, false, false, 0);
            self.content.pack_start(&card, false, false, 0); return;
        }
        let dl = self.selected_downloader().unwrap_or_else(|| dls[0].clone());
        let st = self.dl_server.clone();
        let srow = gtk::Box::new(gtk::Orientation::Horizontal, 18); srow.style_context().add_class("card");
        srow.pack_start(&lbl(&format!("{} · {}", dl.kind.display(), if st.version.is_empty() { "未连接".into() } else { format!("v{}", st.version.trim_start_matches('v')) }), &["h3"]), false, false, 0);
        srow.pack_start(&lbl(&format!("↑ {}", downloader::speed_text(st.up_speed)), &["mid", "stat-up"]), false, false, 0);
        srow.pack_start(&lbl(&format!("↓ {}", downloader::speed_text(st.dl_speed)), &["mid", "stat-down"]), false, false, 0);
        srow.pack_start(&lbl(&format!("剩余空间 {}", if st.free_space > 0 { fmt_bytes(st.free_space) } else { "--".into() }), &["mid"]), false, false, 0);
        let cnt = downloader::summarize(&self.dl_tasks);
        srow.pack_end(&lbl(&format!("任务 {} · 下载中 {} · 做种中 {} · 已暂停 {}", self.dl_tasks.len(), cnt.get("downloading").copied().unwrap_or(0), cnt.get("seeding").copied().unwrap_or(0), cnt.get("paused").copied().unwrap_or(0)), &["small", "dim"]), false, false, 0);
        self.content.pack_start(&srow, false, false, 0);
        if !self.dl_error.is_empty() {
            let err = gtk::Box::new(gtk::Orientation::Horizontal, 8); err.style_context().add_class("tip-card");
            let l = wrap_label(&format!("⚠ {}", self.dl_error), &["mid"], 70); l.set_hexpand(true); err.pack_start(&l, true, true, 0);
            let rb = btn_with("重试", &["orange-pill"]); rb.connect_clicked(move |_| { with_app(|a| { a.dl_loading = false; a.refresh_downloads(); }); }); err.pack_end(&rb, false, false, 0);
            self.content.pack_start(&err, false, false, 0);
        }
        if self.dl_tasks.is_empty() { if self.dl_error.is_empty() { let l = lbl(if self.dl_loading { "正在获取任务列表…" } else { "暂无下载任务" }, &["mid", "dim"]); l.set_margin_top(20); self.content.pack_start(&l, false, false, 0); } return; }
        let header = gtk::Box::new(gtk::Orientation::Horizontal, 10); header.set_margin_start(4); header.set_margin_end(4);
        let hcell = |t: &str, w: i32| -> gtk::Label { let l = lbl(t, &["tiny", "dim"]); if w > 0 { l.set_size_request(w, -1); } l };
        let n = lbl("名称", &["tiny", "dim"]); n.set_hexpand(true); header.pack_start(&n, true, true, 0);
        header.pack_start(&hcell("状态", 76), false, false, 0); header.pack_start(&hcell("进度", 170), false, false, 0); header.pack_start(&hcell("大小", 86), false, false, 0); header.pack_start(&hcell("下载速度", 96), false, false, 0); header.pack_start(&hcell("上传速度", 96), false, false, 0); header.pack_start(&hcell("操作", 146), false, false, 0);
        self.content.pack_start(&header, false, false, 0);
        for t in self.dl_tasks.clone() {
            let row = gtk::Box::new(gtk::Orientation::Horizontal, 10); row.style_context().add_class("card");
            let namev = gtk::Box::new(gtk::Orientation::Vertical, 1); namev.set_hexpand(true); namev.set_valign(gtk::Align::Center);
            let nl = lbl(&t.name, &["mid"]); nl.set_ellipsize(gtk::pango::EllipsizeMode::End); nl.set_tooltip_text(Some(&format!("{}\n保存路径：{}\n分类：{}  标签：{}", t.name, t.save_path, t.category, t.tags))); namev.pack_start(&nl, false, false, 0);
            let sub = if t.category.is_empty() { format!("#{}", &t.hash[..t.hash.len().min(10)]) } else { format!("{} · #{}", t.category, &t.hash[..t.hash.len().min(10)]) };
            namev.pack_start(&lbl(&sub, &["tiny", "dim"]), false, false, 0);
            row.pack_start(&namev, true, true, 0);
            let stl = lbl(&t.state_label, &[match t.state_kind.as_str() { "downloading" => "state-downloading", "paused" => "state-paused", "seeding" => "state-seeding", _ => "state-other" }]); stl.set_size_request(76, -1); stl.set_valign(gtk::Align::Center); row.pack_start(&stl, false, false, 0);
            let pb = gtk::ProgressBar::new(); pb.set_fraction(t.progress.clamp(0.0, 1.0)); pb.set_show_text(true); pb.set_size_request(170, -1); pb.set_valign(gtk::Align::Center); pb.set_text(Some(&format!("{:.1}%", t.progress * 100.0))); row.pack_start(&pb, false, false, 0);
            let sz = lbl(&fmt_bytes(t.size), &["small"]); sz.set_size_request(86, -1); sz.set_valign(gtk::Align::Center); row.pack_start(&sz, false, false, 0);
            let dl_l = lbl(&downloader::speed_text(t.dlspeed), &["small", "stat-down"]); dl_l.set_size_request(96, -1); dl_l.set_valign(gtk::Align::Center); row.pack_start(&dl_l, false, false, 0);
            let ul_l = lbl(&downloader::speed_text(t.upspeed), &["small", "stat-up"]); ul_l.set_size_request(96, -1); ul_l.set_valign(gtk::Align::Center); row.pack_start(&ul_l, false, false, 0);
            let acts = gtk::Box::new(gtk::Orientation::Horizontal, 4); acts.set_size_request(146, -1); acts.set_valign(gtk::Align::Center);
            let toggle = btn_with(if t.state_kind == "paused" { "继续" } else { "暂停" }, &["soft-pill"]);
            let hash = t.hash.clone(); let act = if t.state_kind == "paused" { "resume" } else { "pause" }; let dlc = dl.clone();
            toggle.connect_clicked(move |_| { with_app(|a| { let prefs = a.state.prefs.clone(); let cfg = dlc.clone(); let h = hash.clone(); let action = act; spawn_worker(move || { let _ = downloader::task_action(&prefs, &cfg, &[h], action, false); BgEvent::Tick }); a.toast(if action == "pause" { "正在暂停任务…" } else { "正在继续任务…" }); }); });
            acts.pack_start(&toggle, false, false, 0);
            let del = btn_with("删除", &["soft-pill"]); del.style_context().add_class("danger-btn"); let name = t.name.clone(); let hash = t.hash.clone(); let dlc = dl.clone();
            del.connect_clicked(move |_| { with_app(|a| { if !a.confirm_dialog("删除任务", &format!("确定删除任务吗？\n{}\n\n将同时删除已下载的数据文件（不可恢复）。", name), "删除任务和数据") { return; } let prefs = a.state.prefs.clone(); let cfg = dlc.clone(); let h = hash.clone(); spawn_worker(move || { let r = downloader::task_action(&prefs, &cfg, &[h], "delete", true); match r { Ok(()) => BgEvent::Toast { message: "任务已删除".into(), kind: 1 }, Err(e) => BgEvent::Toast { message: e, kind: 2 } } }); a.toast("正在删除任务…"); }); });
            acts.pack_start(&del, false, false, 0);
            row.pack_start(&acts, false, false, 0);
            self.content.pack_start(&row, false, false, 0);
        }
    }

    // ═══════════════════════ 站点配置 ═══════════════════════
    fn page_sites(&mut self) {
        let top = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let enabled = self.state.sites.iter().filter(|s| s.is_active).count();
        let configured = self.state.sites.iter().filter(|s| !s.cred().trim().is_empty()).count();
        let tv = gtk::Box::new(gtk::Orientation::Vertical, 0);
        tv.pack_start(&lbl("站点配置", &["h2"]), false, false, 0);
        tv.pack_start(&lbl(&format!("内置 {} 个站点预设 · 已启用 {} 个 · 已配置凭证 {} 个", self.state.sites.len(), enabled, configured), &["small", "dim"]), false, false, 0);
        top.pack_start(&tv, true, true, 0);
        let syncb = btn_with("☁ Cookie Cloud", &["soft-pill"]); syncb.connect_clicked(move |_| { with_app(|a| { a.settings_tab = SettingsTab::CookieCloud; a.page = Page::Settings; a.render_all(); }); }); top.pack_end(&syncb, false, false, 0);
        let addb = btn_with("＋ 添加站点", &["orange-pill"]); addb.connect_clicked(move |_| { with_app(|a| a.show_site_dialog(None)); }); top.pack_end(&addb, false, false, 0);
        self.content.pack_start(&top, false, false, 0);
        // 表头
        let header = gtk::Box::new(gtk::Orientation::Horizontal, 8); header.set_margin_start(8); header.set_margin_end(8);
        let hn = lbl("站点", &["tiny", "dim"]); hn.set_hexpand(true); header.pack_start(&hn, true, true, 0);
        for (t, w) in [("启用", 50), ("上传", 78), ("下载", 78), ("魔力值", 62), ("分享率", 54), ("最后访问", 128), ("状态", 58), ("操作", 132)] { let l = lbl(t, &["tiny", "dim"]); l.set_size_request(w, -1); header.pack_start(&l, false, false, 0); }
        self.content.pack_start(&header, false, false, 0);
        let list = sites_by_name(&self.state);
        for s in list {
            let row = gtk::Box::new(gtk::Orientation::Horizontal, 8); row.style_context().add_class("subcard");
            // 站点
            let sbox = gtk::Box::new(gtk::Orientation::Horizontal, 7); sbox.set_hexpand(true);
            if let Some(p) = sites::site_icon(&s) { if let Ok(pb) = gdk_pixbuf::Pixbuf::from_file_at_scale(&p, 28, 28, true) { let im = gtk::Image::from_pixbuf(Some(&pb)); im.set_valign(gtk::Align::Center); sbox.pack_start(&im, false, false, 0); } }
            let nv = gtk::Box::new(gtk::Orientation::Vertical, 0); nv.set_valign(gtk::Align::Center);
            let nrow = gtk::Box::new(gtk::Orientation::Horizontal, 5); nrow.pack_start(&lbl(&s.name, &["h3"]), false, false, 0);
            if s.id == self.state.active_site_id { nrow.pack_start(&lbl("当前", &["chip", "chip-yellow"]), false, false, 0); }
            if s.id.starts_with("custom-") { nrow.pack_start(&lbl("自定义", &["chip", "chip-plain"]), false, false, 0); }
            nv.pack_start(&nrow, false, false, 0);
            let has = !s.cred().trim().is_empty();
            nv.pack_start(&lbl(&format!("{} · {}{}", s.site_type.as_str(), s.host(), if has { "" } else { " · 未配置凭证" }), &["tiny", "dim"]), false, false, 0);
            sbox.pack_start(&nv, true, true, 0);
            row.pack_start(&sbox, true, true, 0);
            // 启用开关
            let sw = gtk::Switch::new(); sw.set_active(s.is_active); sw.set_valign(gtk::Align::Center); sw.set_size_request(50, -1); let sid = s.id.clone();
            sw.connect_state_set(move |_, v| { with_app(|a| { if let Some(x) = a.state.sites.iter_mut().find(|x| x.id == sid) { x.is_active = v; } a.persist(); }); glib::Propagation::Proceed });
            let sw_wrap = gtk::Box::new(gtk::Orientation::Horizontal, 0); sw_wrap.set_size_request(50, -1); sw_wrap.set_valign(gtk::Align::Center); sw_wrap.pack_start(&sw, false, false, 0); row.pack_start(&sw_wrap, false, false, 0);
            let p = self.state.profiles.get(&s.id).cloned();
            let val = |t: &str, w: i32, cls: &str| -> gtk::Label { let l = lbl(t, &["small", cls]); l.set_size_request(w, -1); l.set_valign(gtk::Align::Center); l.set_ellipsize(gtk::pango::EllipsizeMode::End); l };
            match &p {
                Some(p) => {
                    row.pack_start(&val(&p.uploaded_text(), 78, "stat-up"), false, false, 0); row.pack_start(&val(&p.downloaded_text(), 78, "stat-down"), false, false, 0);
                    row.pack_start(&val(&format!("{:.0}", p.bonus), 62, ""), false, false, 0);
                    row.pack_start(&val(&format!("{:.2}", p.share_rate), 54, if p.share_rate >= 1.0 { "rate-good" } else { "rate-bad" }), false, false, 0);
                    row.pack_start(&val(&short_time(&p.last_access).chars().take(16).collect::<String>(), 128, "dim"), false, false, 0);
                }
                None => { for w in [78, 78, 62, 54, 128] { row.pack_start(&val("—", w, "dim"), false, false, 0); } }
            }
            let health = self.state.health.get(&s.id).cloned();
            let (ht, hc) = match &health { Some(h) if h.status == "healthy" => ("● 正常", "stat-up"), Some(_) => ("● 异常", "warn"), None => ("○ 未检测", "dim") };
            let hl = lbl(ht, &["small", hc]); hl.set_size_request(58, -1); hl.set_valign(gtk::Align::Center); hl.set_tooltip_text(health.as_ref().map(|h| format!("{} {}", h.checked_at, h.message)).as_deref()); row.pack_start(&hl, false, false, 0);
            let acts = gtk::Box::new(gtk::Orientation::Horizontal, 4); acts.set_size_request(132, -1); acts.set_valign(gtk::Align::Center);
            let edit = btn_with("编辑", &["soft-pill"]); { let sc = s.clone(); edit.connect_clicked(move |_| { with_app(|a| a.show_site_dialog(Some(sc.clone()))); }); }
            let rf = btn_with("刷新", &["soft-pill"]); { let id = s.id.clone(); rf.connect_clicked(move |_| { with_app(|a| { a.refresh_profile(&id, false); a.render_content(); }); }); }
            let useb = btn_with("使用", &["soft-pill"]); { let id = s.id.clone(); useb.set_sensitive(s.id != self.state.active_site_id && s.is_active); useb.connect_clicked(move |_| { with_app(|a| { a.state.active_site_id = id.clone(); a.home_category = None; a.home_page = 1; a.home_result = None; a.home_gen += 1; a.persist(); a.navigate(Page::Home); if !a.state.prefs.auto_load_images || true { a.search_home(); } a.refresh_profile(&id, true); }); }); }
            acts.pack_start(&edit, false, false, 0); acts.pack_start(&rf, false, false, 0); acts.pack_start(&useb, false, false, 0);
            row.pack_start(&acts, false, false, 0);
            self.content.pack_start(&row, false, false, 0);
        }
    }

    // ═══════════════════════ 设置 ═══════════════════════
    fn page_settings(&mut self) {
        let top = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        top.pack_start(&lbl("设置", &["h2"]), false, false, 0);
        let tabs = gtk::Box::new(gtk::Orientation::Horizontal, 6); tabs.set_margin_start(14);
        for t in SettingsTab::all() {
            let b = btn_with(t.title(), &[if t == self.settings_tab { "gold-pill" } else { "soft-pill" }]);
            b.connect_clicked(move |_| { with_app(|a| { a.settings_tab = t; a.render_content(); let _ = a.scroll.vadjustment().set_value(0.0); }); });
            tabs.pack_start(&b, false, false, 0);
        }
        top.pack_start(&tabs, false, false, 0);
        self.content.pack_start(&top, false, false, 0);
        match self.settings_tab {
            SettingsTab::Appearance => self.settings_appearance(),
            SettingsTab::Network => self.settings_network(),
            SettingsTab::CookieCloud => self.settings_cc(),
            SettingsTab::Backup => self.settings_backup(),
            SettingsTab::Downloaders => self.settings_downloaders(),
            SettingsTab::About => self.settings_about(),
        }
    }

    fn section(&self, title: &str) -> (gtk::Box, gtk::Box) {
        let outer = gtk::Box::new(gtk::Orientation::Vertical, 8); outer.style_context().add_class("section");
        outer.pack_start(&lbl(title, &["section-title"]), false, false, 0);
        let inner = gtk::Box::new(gtk::Orientation::Vertical, 8); outer.pack_start(&inner, false, false, 0);
        (outer, inner)
    }

    fn switch_row(&self, title: &str, desc: &str, active: bool, cb: impl Fn(bool) + 'static) -> gtk::Box {
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        let tv = gtk::Box::new(gtk::Orientation::Vertical, 0); tv.set_hexpand(true);
        tv.pack_start(&lbl(title, &["h3"]), false, false, 0); if !desc.is_empty() { let dl = lbl(desc, &["small", "dim"]); dl.set_line_wrap(true); dl.set_max_width_chars(60); dl.set_xalign(0.0); tv.pack_start(&dl, false, false, 0); }
        row.pack_start(&tv, true, true, 0);
        let sw = gtk::Switch::new(); sw.set_active(active); sw.set_valign(gtk::Align::Center);
        sw.connect_state_set(move |_, v| { cb(v); glib::Propagation::Proceed });
        row.pack_end(&sw, false, false, 0);
        row
    }

    fn settings_appearance(&mut self) {
        let p = self.state.prefs.clone();
        let (sec, inner) = self.section("深色模式");
        inner.pack_start(&self.switch_row("跟随系统深色模式", "开启后：系统深色→月夜主题，系统浅色→晴空主题；关闭后使用下方手动选择的主题", p.follow_system_dark, |v| { with_app(|a| { a.state.prefs.follow_system_dark = v; a.persist(); a.theme = effective_theme(&a.state); a.render_all(); }); }), false, false, 0);
        self.content.pack_start(&sec, false, false, 0);
        let (sec2, inner2) = self.section("主题（晴空 / 蓝天 / 月夜）");
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 14); row.set_homogeneous(true);
        for k in [ThemeKey::Sunny, ThemeKey::Blue, ThemeKey::Moon] {
            let sel = self.theme == k;
            let b = gtk::Button::new(); b.style_context().add_class("theme-card"); if sel { b.style_context().add_class("theme-selected"); }
            let v = gtk::Box::new(gtk::Orientation::Vertical, 6);
            let preview = gtk::Box::new(gtk::Orientation::Vertical, 0); preview.style_context().add_class(match k { ThemeKey::Sunny => "theme-sunny", ThemeKey::Blue => "theme-blue", ThemeKey::Moon => "theme-moon" }); preview.set_size_request(-1, 78);
            v.pack_start(&preview, false, false, 0);
            let name_row = gtk::Box::new(gtk::Orientation::Horizontal, 6); name_row.pack_start(&lbl(k.display(), &["h3"]), false, false, 0);
            if sel { let ck = lbl("✓ 当前", &["small", "link"]); name_row.pack_end(&ck, false, false, 0); }
            v.pack_start(&name_row, false, false, 0);
            v.pack_start(&lbl(k.desc(), &["small", "dim"]), false, false, 0);
            b.add(&v);
            b.connect_clicked(move |_| { with_app(|a| { a.state.prefs.follow_system_dark = false; a.state.prefs.theme_mode = k.name().to_string(); a.theme = k; a.persist(); a.render_all(); a.toast(&format!("已切换主题：{}", k.display())); }); });
            row.pack_start(&b, true, true, 0);
        }
        inner2.pack_start(&row, false, false, 0);
        self.content.pack_start(&sec2, false, false, 0);
        let (sec3, inner3) = self.section("显示与日志");
        inner3.pack_start(&self.switch_row("自动加载封面图片", "从种子封面地址下载并缓存到 ~/.config/ptmate-native/covers（关闭后不发起任何图片请求）", p.auto_load_images, |v| { with_app(|a| { a.state.prefs.auto_load_images = v; a.persist(); a.render_content(); }); }), false, false, 0);
        inner3.pack_start(&self.switch_row("显示封面区域", "关闭后卡片只显示文字信息与站点色占位图", p.show_cover, |v| { with_app(|a| { a.state.prefs.show_cover = v; a.persist(); a.render_content(); }); }), false, false, 0);
        inner3.pack_start(&self.switch_row("写运行日志到文件", "~/.config/ptmate-native/logs/app.log", p.log_to_file, |v| { with_app(|a| { a.state.prefs.log_to_file = v; a.persist(); }); }), false, false, 0);
        self.content.pack_start(&sec3, false, false, 0);
        // 可见标签
        let (sec4, inner4) = self.section("首页可见标签");
        inner4.pack_start(&lbl("勾选要在首页标签栏显示的标签（未勾选时不显示；点击首页标签可筛选当前结果）", &["small", "dim"]), false, false, 0);
        let flow = gtk::FlowBox::new(); flow.set_selection_mode(gtk::SelectionMode::None); flow.set_max_children_per_line(10); flow.set_column_spacing(8); flow.set_row_spacing(6);
        let cur: Vec<String> = if p.visible_tags.is_empty() { DEFAULT_VISIBLE_TAGS.iter().map(|t| t.key().to_string()).collect() } else { p.visible_tags.clone() };
        for t in TagType::ALL {
            let cb = gtk::CheckButton::new(); let l = lbl(t.content(), &["mid"]); cb.add(&l); cb.set_active(cur.iter().any(|k| k == t.key()));
            cb.connect_toggled(move |c| { with_app(|a| { let key = t.key().to_string(); let mut v = a.state.prefs.visible_tags.clone(); if v.is_empty() { v = DEFAULT_VISIBLE_TAGS.iter().map(|x| x.key().to_string()).collect(); } if c.is_active() { if !v.contains(&key) { v.push(key.clone()); } } else { v.retain(|x| x != &key); } a.state.prefs.visible_tags = v; a.persist(); }); });
            flow.add(&cb);
        }
        inner4.pack_start(&flow, false, false, 0);
        self.content.pack_start(&sec4, false, false, 0);
    }

    fn form_row(grid: &gtk::Grid, y: i32, label: &str, w: &impl IsA<gtk::Widget>) { let l = lbl(label, &["small", "dim"]); l.set_valign(gtk::Align::Center); grid.attach(&l, 0, y, 1, 1); grid.attach(w, 1, y, 1, 1); }
    fn save_btn(label: &str) -> gtk::Button { btn_with(label, &["orange-pill"]) }

    fn settings_network(&mut self) {
        let p = self.state.prefs.clone();
        let (sec, inner) = self.section("代理与超时");
        let grid = gtk::Grid::new(); grid.set_row_spacing(8); grid.set_column_spacing(12); grid.set_hexpand(true);
        let en = gtk::Switch::new(); en.set_active(p.proxy_enabled); en.set_halign(gtk::Align::Start);
        let host = gtk::Entry::new(); host.set_text(&p.proxy_host); host.set_placeholder_text(Some("127.0.0.1"));
        let port = gtk::SpinButton::with_range(1.0, 65535.0, 1.0); port.set_value(p.proxy_port as f64);
        let user = gtk::Entry::new(); user.set_text(&p.proxy_username);
        let pass = gtk::Entry::new(); pass.set_visibility(false); pass.set_text(&p.proxy_password); pass.set_placeholder_text(Some("代理密码（可选）"));
        let bl = gtk::Switch::new(); bl.set_active(p.proxy_bypass_lan); bl.set_halign(gtk::Align::Start);
        let rules = gtk::Entry::new(); rules.set_text(&p.proxy_bypass_rules); rules.set_placeholder_text(Some("逗号分隔，如 localhost,127.0.0.1,192.168.0.0/16"));
        let ct = gtk::SpinButton::with_range(3.0, 300.0, 1.0); ct.set_value(p.connect_timeout_secs as f64);
        let rt = gtk::SpinButton::with_range(5.0, 300.0, 1.0); rt.set_value(p.receive_timeout_secs as f64);
        Self::form_row(&grid, 0, "启用代理", &en); Self::form_row(&grid, 1, "代理主机", &host); Self::form_row(&grid, 2, "代理端口", &port); Self::form_row(&grid, 3, "代理用户名", &user); Self::form_row(&grid, 4, "代理密码", &pass);
        Self::form_row(&grid, 5, "绕过局域网", &bl); Self::form_row(&grid, 6, "绕过规则", &rules); Self::form_row(&grid, 7, "连接超时（秒）", &ct); Self::form_row(&grid, 8, "接收超时（秒）", &rt);
        inner.pack_start(&grid, false, false, 0);
        let note = lbl("代理用于全部站点 API/HTML 请求与封面下载（HTTP 代理，形如 http://host:port）。修改后立即生效并持久化。", &["tiny", "dim"]); note.set_line_wrap(true); note.set_max_width_chars(80); inner.pack_start(&note, false, false, 0);
        let sv = Self::save_btn("保存网络设置");
        { let en = en.clone(); let host = host.clone(); let port = port.clone(); let user = user.clone(); let pass = pass.clone(); let bl = bl.clone(); let rules = rules.clone(); let ct = ct.clone(); let rt = rt.clone();
            sv.connect_clicked(move |_| { with_app(|a| { let p = &mut a.state.prefs; p.proxy_enabled = en.is_active(); p.proxy_host = host.text().trim().to_string(); p.proxy_port = port.value() as u16; p.proxy_username = user.text().trim().to_string(); p.proxy_password = pass.text().to_string(); p.proxy_bypass_lan = bl.is_active(); p.proxy_bypass_rules = rules.text().trim().to_string(); p.connect_timeout_secs = ct.value() as u64; p.receive_timeout_secs = rt.value() as u64; a.persist(); a.show_toast("网络设置已保存", 1); }); }); }
        inner.pack_start(&sv, false, false, 4);
        self.content.pack_start(&sec, false, false, 0);
        let (sec2, inner2) = self.section("超时说明");
        let t = wrap_label("部分私有站点响应较慢，可适当调大接收超时（默认 30 秒）。连接失败时首页/聚合会显示具体错误，不会静默吞掉。", &["mid", "dim"], 80); inner2.pack_start(&t, false, false, 0);
        self.content.pack_start(&sec2, false, false, 0);
    }

    fn settings_cc(&mut self) {
        let cc = self.state.cookie_cloud.clone();
        let (sec, inner) = self.section("Cookie Cloud 配置");
        let intro = wrap_label("Cookie Cloud（https://github.com/easychen/CookieCloud）会把浏览器 Cookie 端到端加密后存到你的服务端。填写地址、UUID、密码后点击「测试并预览同步」：程序拉取 /get/{uuid} 并按上游算法（Salted__ OpenSSL EVP_BytesToKey AES-256-CBC，或 MD5 固定密钥 AES-128-CBC）解密，按域名匹配预设站点后更新 Cookie 或新增站点。", &["small", "dim"], 84); inner.pack_start(&intro, false, false, 0);
        let grid = gtk::Grid::new(); grid.set_row_spacing(8); grid.set_column_spacing(12);
        let url = gtk::Entry::new(); url.set_text(&cc.url); url.set_placeholder_text(Some("例如 http://localhost:8088")); url.set_hexpand(true);
        let uuid = gtk::Entry::new(); uuid.set_text(&cc.uuid);
        let pass = gtk::Entry::new(); pass.set_visibility(false); pass.set_text(&cc.password);
        let auto = gtk::Switch::new(); auto.set_active(cc.auto_sync); auto.set_halign(gtk::Align::Start);
        let interval = gtk::SpinButton::with_range(5.0, 10080.0, 5.0); interval.set_value(cc.sync_interval_minutes.max(1) as f64);
        Self::form_row(&grid, 0, "服务器地址", &url); Self::form_row(&grid, 1, "UUID", &uuid); Self::form_row(&grid, 2, "密码", &pass); Self::form_row(&grid, 3, "自动同步", &auto); Self::form_row(&grid, 4, "同步间隔（分钟）", &interval);
        inner.pack_start(&grid, false, false, 0);
        let btns = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let save = Self::save_btn("保存配置");
        { let url = url.clone(); let uuid = uuid.clone(); let pass = pass.clone(); let auto = auto.clone(); let interval = interval.clone();
            save.connect_clicked(move |_| { with_app(|a| { a.state.cookie_cloud.url = url.text().trim().to_string(); a.state.cookie_cloud.uuid = uuid.text().trim().to_string(); a.state.cookie_cloud.password = pass.text().to_string(); a.state.cookie_cloud.auto_sync = auto.is_active(); a.state.cookie_cloud.sync_interval_minutes = interval.value().max(1.0) as u32; a.persist(); a.show_toast("Cookie Cloud 配置已保存", 1); }); }); }
        let preview = btn_with("🔍 测试并预览同步", &["soft-pill"]);
        { let url = url.clone(); let uuid = uuid.clone(); let pass = pass.clone(); let auto = auto.clone(); let interval = interval.clone();
            preview.connect_clicked(move |_| { with_app(|a| { a.state.cookie_cloud.url = url.text().trim().to_string(); a.state.cookie_cloud.uuid = uuid.text().trim().to_string(); a.state.cookie_cloud.password = pass.text().to_string(); a.state.cookie_cloud.auto_sync = auto.is_active(); a.state.cookie_cloud.sync_interval_minutes = interval.value().max(1.0) as u32; a.start_cookie_preview(); }); }); }
        let sync = btn_with("☁ 立即同步", &["orange-pill"]);
        { let url = url.clone(); let uuid = uuid.clone(); let pass = pass.clone(); let auto = auto.clone(); let interval = interval.clone();
            sync.connect_clicked(move |_| { with_app(|a| { a.state.cookie_cloud.url = url.text().trim().to_string(); a.state.cookie_cloud.uuid = uuid.text().trim().to_string(); a.state.cookie_cloud.password = pass.text().to_string(); a.state.cookie_cloud.auto_sync = auto.is_active(); a.state.cookie_cloud.sync_interval_minutes = interval.value().max(1.0) as u32; if a.confirm_dialog("Cookie Cloud 同步", "将拉取远端 Cookie 并直接应用到本地站点（更新已有站点 Cookie、按预设新增站点）。是否继续？", "开始同步") { a.start_cookie_sync(true); } }); }); }
        btns.pack_start(&save, false, false, 0); btns.pack_start(&preview, false, false, 0); btns.pack_start(&sync, false, false, 0);
        inner.pack_start(&btns, false, false, 4);
        let last = if cc.last_sync_at.is_empty() { "尚未同步".to_string() } else { format!("上次同步：{} · {}", cc.last_sync_at, cc.last_sync_summary) };
        inner.pack_start(&lbl(&last, &["small", "dim"]), false, false, 0);
        self.content.pack_start(&sec, false, false, 0);
    }

    fn settings_backup(&mut self) {
        let (sec, inner) = self.section("本地备份与恢复");
        inner.pack_start(&wrap_label("导出为 JSON 文件（备份版本 1.4.0，结构与上游 pt_mate 兼容，包含站点凭证、下载器密码、Cookie Cloud 配置与偏好设置）。导入时优先识别本应用的原生状态，也兼容上游导出的备份文件。", &["small", "dim"], 84), false, false, 0);
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let exp = Self::save_btn("⬇ 导出备份到文件"); exp.connect_clicked(move |_| { with_app(|a| a.export_to_file()); });
        let imp = btn_with("⬆ 从备份文件恢复", &["soft-pill"]); imp.connect_clicked(move |_| { with_app(|a| a.import_from_file()); });
        row.pack_start(&exp, false, false, 0); row.pack_start(&imp, false, false, 0);
        inner.pack_start(&row, false, false, 4);
        let warn = lbl("⚠ 备份文件包含明文 Cookie / API Key / 密码，请妥善保管，不要上传到公开位置。", &["small", "warn"]); inner.pack_start(&warn, false, false, 0);
        self.content.pack_start(&sec, false, false, 0);

        let cur = self.state.webdav_configs.first().cloned().unwrap_or_else(|| WebdavConfig { id: "default".into(), name: "WebDAV".into(), server_url: String::new(), username: String::new(), password: String::new(), remote_path: "/pt_mate_backup".into(), max_backups: 5, is_default: true, last_sync: String::new() });
        let (sec2, inner2) = self.section("WebDAV 云备份");
        let grid = gtk::Grid::new(); grid.set_row_spacing(8); grid.set_column_spacing(12);
        let url = gtk::Entry::new(); url.set_text(&cur.server_url); url.set_placeholder_text(Some("例如 https://dav.example.com/dav/")); url.set_hexpand(true);
        let user = gtk::Entry::new(); user.set_text(&cur.username);
        let pass = gtk::Entry::new(); pass.set_visibility(false); pass.set_text(&cur.password); pass.set_placeholder_text(Some("WebDAV 密码 / 应用专用密码"));
        let path = gtk::Entry::new(); path.set_text(&cur.remote_path); path.set_placeholder_text(Some("/pt_mate_backup"));
        let maxb = gtk::SpinButton::with_range(1.0, 100.0, 1.0); maxb.set_value(cur.max_backups as f64);
        Self::form_row(&grid, 0, "服务器地址", &url); Self::form_row(&grid, 1, "用户名", &user); Self::form_row(&grid, 2, "密码", &pass); Self::form_row(&grid, 3, "远程目录", &path); Self::form_row(&grid, 4, "最多保留备份数", &maxb);
        inner2.pack_start(&grid, false, false, 0);
        let btns = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let save = Self::save_btn("保存配置");
        { let url = url.clone(); let user = user.clone(); let pass = pass.clone(); let path = path.clone(); let maxb = maxb.clone(); let base = cur.clone();
            save.connect_clicked(move |_| { with_app(|a| { let mut c = base.clone(); c.server_url = url.text().trim().to_string(); c.username = user.text().trim().to_string(); c.password = pass.text().to_string(); c.remote_path = path.text().trim().to_string(); c.max_backups = maxb.value() as u32; c.is_default = true; a.save_webdav_config(c); a.show_toast("WebDAV 配置已保存", 1); }); }); }
        let test = btn_with("测试连接", &["soft-pill"]);
        { let url = url.clone(); let user = user.clone(); let pass = pass.clone(); let path = path.clone(); let base = cur.clone();
            let urlt = url.clone(); let usert = user.clone(); let passt = pass.clone(); let patht = path.clone();
            test.connect_clicked(move |_| { let mut c = base.clone(); c.server_url = urlt.text().trim().to_string(); c.remote_path = patht.text().trim().to_string(); c.username = usert.text().trim().to_string(); c.password = passt.text().to_string(); with_app(|a| { let prefs = a.state.prefs.clone(); spawn_worker(move || { let res = crate::pt::backup::test_connection(&prefs, &c).map(|_| "认证通过，服务器可访问".to_string()); BgEvent::TestDone { label: "WebDAV".into(), result: res } }); a.toast("正在测试 WebDAV 连接…"); }); }); }
        let up = btn_with("☁ 上传备份", &["orange-pill"]);
        { let url = url.clone(); let user = user.clone(); let pass = pass.clone(); let path = path.clone(); let maxb = maxb.clone(); let base = cur.clone();
            up.connect_clicked(move |_| { with_app(|a| { let mut c = base.clone(); c.server_url = url.text().trim().to_string(); c.username = user.text().trim().to_string(); c.password = pass.text().to_string(); c.remote_path = path.text().trim().to_string(); c.max_backups = maxb.value() as u32; a.save_webdav_config(c); a.webdav_upload_now(); }); }); }
        let down = btn_with("↓ 恢复最新备份", &["soft-pill"]);
        { let url = url.clone(); let user = user.clone(); let pass = pass.clone(); let path = path.clone(); let maxb = maxb.clone(); let base = cur.clone();
            down.connect_clicked(move |_| { with_app(|a| { let mut c = base.clone(); c.server_url = url.text().trim().to_string(); c.username = user.text().trim().to_string(); c.password = pass.text().to_string(); c.remote_path = path.text().trim().to_string(); c.max_backups = maxb.value() as u32; a.save_webdav_config(c.clone()); if a.confirm_dialog("恢复 WebDAV 备份", "将下载远端目录中最新的 .json 备份并覆盖本地站点/下载器/偏好配置，确定继续？", "恢复最新备份") { a.state.webdav_configs = vec![c]; a.persist(); a.webdav_restore_latest(); } }); }); }
        btns.pack_start(&save, false, false, 0); btns.pack_start(&test, false, false, 0); btns.pack_start(&up, false, false, 0); btns.pack_start(&down, false, false, 0);
        inner2.pack_start(&btns, false, false, 4);
        inner2.pack_start(&lbl("支持 Nextcloud / OwnCloud / Nutstore 等标准 WebDAV（PROPFIND / MKCOL / PUT / GET / DELETE）。上传文件名形如 pt_mate_backup_<毫秒时间戳>.json，超出保留数量后自动清理最旧备份。", &["tiny", "dim"]), false, false, 0);
        self.content.pack_start(&sec2, false, false, 0);
    }

    fn settings_downloaders(&mut self) {
        let (sec, inner) = self.section("下载器");
        let top = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let add = Self::save_btn("＋ 添加下载器"); add.connect_clicked(move |_| { with_app(|a| a.show_downloader_dialog(None)); });
        top.pack_end(&add, false, false, 0);
        top.pack_start(&lbl("支持 qBittorrent（Web API v2）、Transmission（JSON-RPC）、ruTorrent（httprpc）。密码同样保存在本机 state.json（600 权限）。", &["small", "dim"]), true, true, 0);
        inner.pack_start(&top, false, false, 0);
        self.content.pack_start(&sec, false, false, 0);
        if self.state.downloaders.is_empty() {
            let l = wrap_label("尚未添加下载器。点击右上角「添加下载器」，填写主机端口与账号密码，测试连接成功后保存即可。", &["mid", "dim"], 80); l.set_margin_top(8); self.content.pack_start(&l, false, false, 0); return;
        }
        let def_id = self.state.default_downloader().map(|d| d.id.clone()).unwrap_or_default();
        for d in self.state.downloaders.clone() {
            let row = gtk::Box::new(gtk::Orientation::Horizontal, 10); row.style_context().add_class("card");
            let tv = gtk::Box::new(gtk::Orientation::Vertical, 1); tv.set_hexpand(true);
            let nrow = gtk::Box::new(gtk::Orientation::Horizontal, 6);
            nrow.pack_start(&lbl(&d.name, &["h3"]), false, false, 0);
            nrow.pack_start(&lbl(d.kind.display(), &["chip", "chip-plain"]), false, false, 0);
            if d.id == def_id { nrow.pack_start(&lbl("默认下载器", &["chip", "chip-yellow"]), false, false, 0); }
            tv.pack_start(&nrow, false, false, 0);
            let target = if !d.config.url_base.is_empty() { d.config.url_base.clone() } else { format!("{}:{}", d.host(), d.port()) };
            tv.pack_start(&lbl(&format!("地址 {} · 用户 {}", target, if d.config.username.is_empty() { "（未设置）" } else { &d.config.username }), &["small", "dim"]), false, false, 0);
            row.pack_start(&tv, true, true, 0);
            let test = btn_with("测试连接", &["soft-pill"]); { let cfg = d.clone(); test.connect_clicked(move |_| { let cfg = cfg.clone(); with_app(|a| { let prefs = a.state.prefs.clone(); spawn_worker(move || { let name = cfg.name.clone(); match downloader::test_connection(&prefs, &cfg) { Ok(v) => BgEvent::TestDone { label: name, result: Ok(format!("版本 {}", v)) }, Err(e) => BgEvent::TestDone { label: cfg.name.clone(), result: Err(e) } } }); a.toast("正在测试下载器连接…"); }); }); }
            let setdef = btn_with(if d.id == def_id { "已是默认" } else { "设为默认" }, &["soft-pill"]); setdef.set_sensitive(d.id != def_id); { let id = d.id.clone(); setdef.connect_clicked(move |_| { with_app(|a| { a.state.prefs.default_downloader_id = id.clone(); a.dl_selected = id.clone(); a.persist(); a.show_toast("已设为默认下载器", 1); a.render_content(); }); }); }
            let edit = btn_with("编辑", &["soft-pill"]); { let cfg = d.clone(); edit.connect_clicked(move |_| { with_app(|a| a.show_downloader_dialog(Some(cfg.clone()))); }); }
            let del = btn_with("删除", &["soft-pill"]); del.style_context().add_class("danger-btn"); { let cfg = d.clone(); del.connect_clicked(move |_| { with_app(|a| { if !a.confirm_dialog("删除下载器", &format!("确定删除下载器配置「{}」吗？不会影响下载器里已有的任务。", cfg.name), "删除") { return; } a.state.downloaders.retain(|x| x.id != cfg.id); if a.state.prefs.default_downloader_id == cfg.id { a.state.prefs.default_downloader_id = a.state.downloaders.first().map(|x| x.id.clone()).unwrap_or_default(); } if a.dl_selected == cfg.id { a.dl_selected.clear(); } a.persist(); a.show_toast("下载器已删除", 1); if a.page == Page::Settings { a.render_content(); } }); }); }
            row.pack_end(&del, false, false, 0); row.pack_end(&edit, false, false, 0); row.pack_end(&setdef, false, false, 0); row.pack_end(&test, false, false, 0);
            self.content.pack_start(&row, false, false, 0);
        }
    }

    fn settings_about(&mut self) {
        let hero = gtk::Box::new(gtk::Orientation::Horizontal, 18); hero.style_context().add_class("about-hero"); hero.set_margin_top(2);
        let hl = gtk::Box::new(gtk::Orientation::Vertical, 4); hl.set_margin_start(24); hl.set_margin_top(18); hl.set_margin_bottom(18); hl.set_hexpand(true);
        hl.pack_start(&lbl("PT Mate · PT伴侣", &["h1"]), false, false, 0);
        hl.pack_start(&lbl("Linux 原生版 3.0.0", &["h3"]), false, false, 0);
        hl.pack_start(&wrap_label("按 JustLookAtNow/pt_mate 3.0.0+199 源码语义重做的私有 PT 站点桌面客户端：纯 Rust + GTK3 原生控件，不含 Electron / WebView / WebKit / Python / 网页壳。", &["mid"], 64), false, false, 0);
        hl.pack_start(&lbl("信鸽 · 晴空 / 蓝天 / 月夜", &["small", "dim"]), false, false, 0);
        hero.pack_start(&hl, true, true, 0);
        let pigeon = self.pigeon_image(240); pigeon.set_valign(gtk::Align::End); pigeon.set_margin_end(8); hero.pack_end(&pigeon, false, false, 0);
        self.content.pack_start(&hero, false, false, 0);

        let (sec, inner) = self.section("关于与更新");
        let grid = gtk::Grid::new(); grid.set_column_spacing(10); grid.set_row_spacing(8); grid.set_column_homogeneous(true);
        let mut add_btn = |grid: &gtk::Grid, col: i32, row: i32, text: &str, primary: bool, cb: Box<dyn Fn(&gtk::Button)>| { let b = btn_with(text, &[if primary { "orange-pill" } else { "soft-pill" }]); cb(&b); grid.attach(&b, col, row, 1, 1); };
        add_btn(&grid, 0, 0, "检查更新", true, Box::new(|_| { with_app(|a| a.show_toast("当前已是最新版本 3.0.0（Linux 原生版不上游自更新服务）", 1)); }));
        add_btn(&grid, 1, 0, "GitHub 仓库", false, Box::new(|_| open_external("https://github.com/mcajun87/linux-native-apps")));
        add_btn(&grid, 0, 1, "版本选项", false, Box::new(|_| with_app(|a| a.show_text_dialog("版本选项", "当前版本：PT Mate Linux 原生版 3.0.0\n\n上游对应版本：PT Mate（PT伴侣）3.0.0+199（Flutter）\n备份格式版本：1.4.0\n\n已实现：M-Team / NexusPHP API / NexusPHPWeb(infoFinder) / RousiPro / Unit3D / Gazelle 适配；下载器 qBittorrent / Transmission / ruTorrent；Cookie Cloud；本地与 WebDAV 备份；三套主题。\n\n未移植：Go 更新/统计后端（server/）、应用自更新下载器、Android/iOS 专有特性与本地浏览器中转下载。"))));
        add_btn(&grid, 1, 1, "开源协议", false, Box::new(|_| with_app(|a| a.show_text_dialog("开源协议", "MIT License\n\nCopyright (c) 2025 PT-Meta Flutter Application（上游 JustLookAtNow/pt_mate）\nCopyright (c) 2026 linux-native-apps contributors（Linux 原生重做版）\n\nPermission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the \"Software\"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:\n\nThe above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.\n\nTHE SOFTWARE IS PROVIDED \"AS IS\" WITHOUT WARRANTY OF ANY KIND."))));
        add_btn(&grid, 0, 2, "使用指南", false, Box::new(|_| with_app(|a| a.show_help_dialog())));
        add_btn(&grid, 1, 2, "上游社区链接", false, Box::new(|_| open_external("https://github.com/JustLookAtNow/pt_mate")));
        inner.pack_start(&grid, false, false, 0);
        self.content.pack_start(&sec, false, false, 0);

        let (sec2, inner2) = self.section("本机数据");
        inner2.pack_start(&lbl("状态文件：~/.config/ptmate-native/state.json（权限 600）", &["small", "dim"]), false, false, 0);
        inner2.pack_start(&lbl("封面缓存：~/.config/ptmate-native/covers/ · 日志：~/.config/ptmate-native/logs/app.log", &["small", "dim"]), false, false, 0);
        inner2.pack_start(&lbl(&format!("设备标识：{} · 已保存站点 {} 个 · 下载器 {} 个 · 备份格式 {}", if self.state.device_id.len() > 14 { &self.state.device_id[..14] } else { &self.state.device_id }, self.state.sites.len(), self.state.downloaders.len(), crate::pt::backup::BACKUP_VERSION), &["small", "dim"]), false, false, 0);
        self.content.pack_start(&sec2, false, false, 0);
        let (sec3, inner3) = self.section("安全提示");
        inner3.pack_start(&wrap_label("Cookie / API Key 属于高敏感凭据：本应用只保存在本机配置文件与备份文件中，不会上传到任何第三方（除你配置的站点与 Cookie Cloud / WebDAV 服务器）。请勿把 state.json 或备份 JSON 分享给他人。", &["mid", "dim"], 82), false, false, 0);
        self.content.pack_start(&sec3, false, false, 0);
    }

    // ═══════════════════════ 种子详情 ═══════════════════════
    fn page_detail(&mut self) {
        let item = match self.detail_item.clone() { Some(i) => i, None => { self.content.pack_start(&lbl("没有选中的种子", &["h2"]), false, false, 0); return; } };
        let top = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let back = btn_with("← 返回", &["soft-pill"]); back.connect_clicked(move |_| { with_app(|a| { let p = a.prev_page; a.navigate(p); }); }); top.pack_start(&back, false, false, 0);
        top.pack_start(&lbl("种子详情", &["h2"]), false, false, 0);
        top.pack_start(&lbl(&format!("{} · {}", item.site_name, item.site_id), &["small", "dim"]), false, false, 0);
        self.content.pack_start(&top, false, false, 0);
        let head = gtk::Box::new(gtk::Orientation::Horizontal, 16); head.style_context().add_class("section");
        if let Some(pb) = self.cover_pixbuf(&item.cover, 190, 270) { let img = gtk::Image::from_pixbuf(Some(&pb)); img.set_size_request(190, 270); img.set_valign(gtk::Align::Start); head.pack_start(&img, false, false, 0); }
        else { let ph = gtk::Overlay::new(); ph.set_size_request(190, 270); ph.set_valign(gtk::Align::Start); let bg = gtk::Box::new(gtk::Orientation::Vertical, 0); bg.style_context().add_class("cover-placeholder"); bg.set_size_request(190, 270); let l = lbl(&format!("{}\n{}", item.site_name, item.site_type_hint()), &[]); l.set_halign(gtk::Align::Center); l.set_valign(gtk::Align::Center); l.set_justify(gtk::Justification::Center); l.set_line_wrap(true); l.set_max_width_chars(10); bg.set_center_widget(Some(&l)); ph.add(&bg); head.pack_start(&ph, false, false, 0); if !item.cover.is_empty() { let c = item.cover.clone(); self.ensure_cover(&c); } }
        let info = gtk::Box::new(gtk::Orientation::Vertical, 8); info.set_hexpand(true);
        let chips = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        if item.is_top { chips.pack_start(&lbl("置顶", &["chip", "chip-yellow"]), false, false, 0); }
        let dtext = discount_chip_text(&item); if !dtext.is_empty() { chips.pack_start(&lbl(&dtext, &["chip", &format!("chip-{}", item.discount.color_kind())]), false, false, 0); }
        for t in &item.tags { chips.pack_start(&lbl(t.content(), &["chip", &format!("tag-{}", t.key())]), false, false, 0); }
        info.pack_start(&chips, false, false, 0);
        let title = wrap_label(&item.name, &["h1"], 54); info.pack_start(&title, false, false, 0);
        if !item.small_descr.is_empty() { info.pack_start(&wrap_label(&item.small_descr, &["mid", "dim"], 58), false, false, 0); }
        let stats = gtk::Box::new(gtk::Orientation::Horizontal, 18); 
        stats.pack_start(&lbl(&format!("↑ 做种 {}", fmt_count(item.seeders)), &["stat-up"]), false, false, 0);
        stats.pack_start(&lbl(&format!("↓ 下载 {}", fmt_count(item.leechers)), &["stat-down"]), false, false, 0);
        stats.pack_start(&lbl(&format!("大小 {}", item.size_text()), &["mid"]), false, false, 0);
        stats.pack_start(&lbl(&format!("评论 {}", item.comments), &["mid"]), false, false, 0);
        if !item.created_date.is_empty() { stats.pack_start(&lbl(&format!("发布于 {}", short_time(&item.created_date)), &["mid", "dim"]), false, false, 0); }
        info.pack_start(&stats, false, false, 0);
        if !item.discount_end_time.is_empty() { info.pack_start(&lbl(&format!("优惠结束时间：{}", item.discount_end_time), &["small", "dim"]), false, false, 0); }
        if !item.douban_rating.is_empty() || !item.imdb_rating.is_empty() { info.pack_start(&lbl(&format!("豆瓣 {} · IMDb {}", if item.douban_rating.is_empty() { "—" } else { &item.douban_rating }, if item.imdb_rating.is_empty() { "—" } else { &item.imdb_rating }), &["small", "dim"]), false, false, 0); }
        let acts = gtk::Box::new(gtk::Orientation::Horizontal, 8); acts.set_margin_top(6);
        let dl = btn_with("⇩ 下载种子", &["orange-pill"]); { let it = item.clone(); dl.connect_clicked(move |_| { with_app(|a| a.show_download_dialog(it.clone())); }); }
        let fav = btn_with(if item.collection { "♥ 已收藏（点击取消）" } else { "♡ 收藏" }, &["soft-pill"]); { let it = item.clone(); fav.connect_clicked(move |_| { with_app(|a| a.toggle_favorite(it.clone())); }); }
        let open = btn_with("↗ 在浏览器打开", &["soft-pill"]); { let url = item.detail_url.clone(); open.set_sensitive(!url.is_empty()); open.connect_clicked(move |_| open_external(&url)); }
        acts.pack_start(&dl, false, false, 0); acts.pack_start(&fav, false, false, 0); acts.pack_start(&open, false, false, 0);
        info.pack_start(&acts, false, false, 0);
        head.pack_start(&info, true, true, 0);
        self.content.pack_start(&head, false, false, 0);

        let (sec, inner) = self.section("简介");
        if self.detail_loading { let row = gtk::Box::new(gtk::Orientation::Horizontal, 8); let sp = gtk::Spinner::new(); sp.start(); row.pack_start(&sp, false, false, 0); row.pack_start(&lbl("正在加载种子详情…", &["mid", "dim"]), false, false, 0); inner.pack_start(&row, false, false, 0); }
        else if !self.detail_error.is_empty() { inner.pack_start(&wrap_label(&format!("⚠ 加载详情失败：{}", self.detail_error), &["mid", "warn"], 82), false, false, 0); }
        else {
            let text = if !self.detail_desc.trim().is_empty() { self.detail_desc.trim().to_string() } else if !item.description.trim().is_empty() { item.description.trim().to_string() } else { "该种子没有提供简介内容。".to_string() };
            let clip: String = if text.chars().count() > 16000 { format!("{}…（内容过长，已截断）", text.chars().take(16000).collect::<String>()) } else { text };
            inner.pack_start(&wrap_label(&clip, &["descr"], 88), false, false, 0);
        }
        self.content.pack_start(&sec, false, false, 0);
        let tip = lbl(&format!("种子 ID：{} · 详情链接：{}", item.id, if item.detail_url.is_empty() { "—" } else { &item.detail_url }), &["tiny", "dim"]); tip.set_ellipsize(gtk::pango::EllipsizeMode::End); self.content.pack_start(&tip, false, false, 0);
    }
}

impl TorrentItem {
    pub fn site_type_hint(&self) -> String { self.created_date.chars().take(10).collect() }
}

fn fmt_count(n: i64) -> String { if n >= 10000 { format!("{:.1}w", n as f64 / 10000.0) } else if n >= 1000 { format!("{:.1}k", n as f64 / 1000.0) } else { n.to_string() } }

fn show_category_popover(anchor: &gtk::Button, cats: Vec<SearchCategoryConfig>) {
    let pop = gtk::Popover::new(Some(anchor));
    let vb = gtk::Box::new(gtk::Orientation::Vertical, 4); vb.set_margin_start(10); vb.set_margin_end(10); vb.set_margin_top(10); vb.set_margin_bottom(10);
    vb.pack_start(&lbl("选择分类", &["h3"]), false, false, 0);
    let make_btn = |text: &str, idx: Option<usize>| -> gtk::Button {
        let b = btn_with(text, &["pop-btn"]); b.set_halign(gtk::Align::Fill);
        let pop2 = pop.clone(); b.connect_clicked(move |_| { pop2.popdown(); with_app(|a| { a.home_category = idx; a.home_page = 1; a.search_home(); }); });
        b
    };
    vb.pack_start(&make_btn("综合（默认 / 不指定分类）", None), false, false, 0);
    for (i, c) in cats.iter().enumerate() { vb.pack_start(&make_btn(&format!("{}  ({})", if c.display_name.is_empty() { c.id.clone() } else { c.display_name.clone() }, c.id), Some(i)), false, false, 0); }
    pop.add(&vb); vb.show_all(); pop.popup();
}
