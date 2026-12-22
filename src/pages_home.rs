//! 首页（放送日历 / 排行榜）、搜索页与条目详情页。
use crate::app::*;
use crate::model::*;
use crate::net;
use gtk::prelude::*;
use chrono::Timelike;
use std::rc::Rc;

fn flat_click(child: &impl IsA<gtk::Widget>, cb: impl Fn() + 'static) -> gtk::Button {
    let b = gtk::Button::new();
    b.set_relief(gtk::ReliefStyle::None);
    b.style_context().add_class("flat-link");
    b.add(child);
    b.connect_clicked(move |_| cb());
    b
}

fn url_enc(s: &str) -> String {
    let mut out = String::new();
    for b in s.as_bytes() {
        match *b { b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(*b as char), _ => out.push_str(&format!("%{b:02X}")) }
    }
    out
}

impl App {
    pub fn site_subject_url(&self, id: i64) -> String {
        let base = self.state.borrow().settings.site_base.trim_end_matches('/').to_string();
        format!("{base}/subject/{id}")
    }

    pub fn load_calendar(self: &Rc<Self>, _force: bool) {
        let token = { let mut ui = self.ui.borrow_mut(); ui.cal_token += 1; ui.cal_loading = true; ui.cal_err.clear(); ui.cal_token };
        if matches!(*self.page.borrow(), Page::Home) && !self.ui.borrow().show_ranking { self.render(); }
        let settings = self.state.borrow().settings.clone();
        let tx = self.tx.clone();
        std::thread::spawn(move || { let res = net::calendar(&settings); let _ = tx.send(UiMsg::Calendar { token, res }); });
    }

    pub fn load_ranking(self: &Rc<Self>) {
        let token;
        let (sort, page, year, month) = {
            let mut ui = self.ui.borrow_mut();
            ui.rank_token += 1; ui.rank_loading = true; ui.rank_err.clear(); token = ui.rank_token;
            (ui.rank_sort.clone(), ui.rank_page, ui.rank_year, ui.rank_month)
        };
        if matches!(*self.page.borrow(), Page::Home) && self.ui.borrow().show_ranking { self.render(); }
        let tx = self.tx.clone();
        std::thread::spawn(move || { let res = net::browse(&sort, page, year, month); let _ = tx.send(UiMsg::Ranking { token, res }); });
    }

    pub fn open_detail(self: &Rc<Self>, id: i64) {
        let cur = self.page.borrow().clone();
        if !matches!(cur, Page::Detail(_)) { self.back.borrow_mut().push(cur); }
        self.page.replace(Page::Detail(id));
        {
            let mut ui = self.ui.borrow_mut();
            ui.detail = None; ui.detail_id = id; ui.detail_loading = true; ui.detail_err.clear(); ui.detail_expanded_ep = None;
        }
        self.load_detail(id);
        self.render();
    }

    pub fn load_detail(self: &Rc<Self>, id: i64) {
        let token = { let mut ui = self.ui.borrow_mut(); ui.detail_token += 1; ui.detail_loading = true; ui.detail_err.clear(); ui.detail_token };
        if matches!(*self.page.borrow(), Page::Detail(_)) { self.render(); }
        let tx = self.tx.clone();
        std::thread::spawn(move || { let res = net::subject_bundle(id); let _ = tx.send(UiMsg::Detail { token, id, res }); });
    }

    /// 收藏按钮：未收藏→想看；已收藏→在看→看过→搁置→抛弃→移除→想看。
    pub fn cycle_collect(&self, id: i64, title: &str, name: &str, cover: &str, score: f64, date: &str, platform: &str, total_eps: i64) {
        let mut st = self.state.borrow_mut();
        let key = id.to_string();
        if let Some(c) = st.collections.get_mut(&key) {
            let next = c.status + 1;
            if next > 5 { st.collections.remove(&key); }
            else { c.status = next; c.updated_at = chrono::Local::now().format("%Y-%m-%d %H:%M").to_string(); }
        } else {
            let c = st.ensure_collection(id, title, name, cover, score, date, platform, total_eps);
            c.status = 1;
        }
        let label = st.collection(id).map(|c| status_label(c.status).to_string()).unwrap_or_else(|| "未收藏".into());
        st.save();
        drop(st);
        self.toast(&format!("《{}》收藏状态：{}", title, label));
    }

    pub fn jump_rss_search(self: &Rc<Self>, tab: &str, query: &str) {
        {
            let mut ui = self.ui.borrow_mut();
            ui.rss_tab = tab.to_string();
            ui.rss_query = query.to_string();
            ui.rss_data.clear();
            ui.rss_err.clear();
            ui.ag_data.clear();
            ui.ag_err.clear();
            ui.rss_loaded_tab.clear();
            ui.rss_auto_loaded = true;
        }
        self.navigate(Page::Rss);
        self.load_rss_current();
    }

    pub fn add_bmf_subscription(self: &Rc<Self>, subject_id: i64, title: &str, cover: &str) {
        let mut st = self.state.borrow_mut();
        if let Some(existing) = st.subscriptions.iter().find(|s| s.subject_id == subject_id) {
            let t = existing.title.clone();
            drop(st);
            self.toast(&format!("《{}》已在 BMF 工作台订阅中", t));
            return;
        }
        let id = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(1);
        let rss = format!("https://anibt.net/rss/magnets.xml?q={}", url_enc(title));
        let dir = downloads_dir().join(sanitize_name(title));
        st.subscriptions.push(BmfSub {
            id, subject_id, title: title.to_string(), cover: cover.to_string(), rss_urls: vec![rss],
            local_dir: dir.to_string_lossy().to_string(), enabled: true, last_fetch: String::new(), latest: Vec::new(),
        });
        st.save();
        drop(st);
        self.toast(&format!("已加入 BMF 工作台：《{}》", title));
    }

    // ---------------- 首页 ----------------

    pub fn render_home(self: &Rc<Self>) {
        let show_rank = self.ui.borrow().show_ranking;
        let mut header = self.page_header(if show_rank { "排行榜" } else { "Bangumi 今日放送" },
            if show_rank { "按 Bangumi 趋势热度 / 综合排名浏览番剧" } else { "放送日历 · 按周查看今日与本周新番" });
        let b_search = btn("⌕ 搜索", "btn-soft");
        { let a = self.clone(); b_search.connect_clicked(move |_| a.navigate(Page::Search)); }
        header.pack_end(&b_search, false, false, 0);
        let refresh = btn("↻ 刷新", "btn-soft");
        { let a = self.clone(); let rank = show_rank; refresh.connect_clicked(move |_| { if rank { a.load_ranking(); } else { a.load_calendar(true); } }); }
        header.pack_end(&refresh, false, false, 0);
        if show_rank {
            let back_cal = btn("◧ 放送日历", "btn");
            { let a = self.clone(); back_cal.connect_clicked(move |_| { a.ui.borrow_mut().show_ranking = false; a.render(); }); }
            header.pack_end(&back_cal, false, false, 0);
        } else {
            let to_rank = btn("🏆 排行榜", "btn");
            { let a = self.clone(); to_rank.connect_clicked(move |_| { a.ui.borrow_mut().show_ranking = true; a.render(); a.load_ranking(); }); }
            header.pack_end(&to_rank, false, false, 0);
        }
        self.content.pack_start(&header, false, false, 0);
        if show_rank { self.render_ranking_body(); } else { self.render_calendar_body(); }
    }

    fn render_calendar_body(self: &Rc<Self>) {
        let (loading, err, data, day, only_col, night, src) = {
            let ui = self.ui.borrow();
            (ui.cal_loading, ui.cal_err.clone(), ui.cal.clone(), ui.cal_day, ui.cal_only_collected, ui.night_mode, ui.cal_src.clone())
        };
        // 工具栏
        let bar = hbox(8);
        let today = chrono::Local::now().format("%Y年%m月%d日").to_string();
        bar.pack_start(&lbl(&format!("{today} · 共 {} 部在放", data.as_ref().map(|d| d.days.iter().map(|x| x.items.len()).sum::<usize>()).unwrap_or(0)), "caption"), false, false, 0);
        if !src.is_empty() { bar.pack_start(&badge(&format!("数据源 {src}"), "badge badge-src"), false, false, 0); }
        bar.pack_start(&spacer(), true, true, 0);
        let b_only = btn(if only_col { "☑ 只看收藏与订阅" } else { "☐ 只看收藏与订阅" }, if only_col { "seg seg-active" } else { "seg" });
        { let a = self.clone(); b_only.connect_clicked(move |_| { let v = { let mut ui = a.ui.borrow_mut(); ui.cal_only_collected = !ui.cal_only_collected; ui.cal_only_collected }; let _ = v; a.render(); }); }
        bar.pack_end(&b_only, false, false, 0);
        let b_night = btn(if night { "☾ 修仙模式：开" } else { "☾ 修仙模式" }, if night { "seg seg-active" } else { "seg" });
        { let a = self.clone(); b_night.connect_clicked(move |_| {
            let now_night = { let mut ui = a.ui.borrow_mut(); ui.night_mode = !ui.night_mode; ui.cal_day = current_weekday(ui.night_mode); ui.night_mode };
            a.render();
            a.toast(if now_night { "修仙模式已开启：凌晨 6 点前视作前一日（24:00–29:59）" } else { "修仙模式已关闭：按自然日显示" });
        }); }
        bar.pack_end(&b_night, false, false, 0);
        self.content.pack_start(&bar, false, false, 0);

        if !err.is_empty() {
            let eb = vbox(6); eb.style_context().add_class("banner-error");
            eb.pack_start(&lbl(&format!("放送日历加载失败：{err}"), ""), false, false, 0);
            eb.pack_start(&lbl("提示：可在「应用设置 → 网络与镜像」切换 Bangumi API 镜像（默认官方超时后会自动回退到 bgmapi.anibt.net）。", ""), false, false, 0);
            let retry = btn("重试", "btn-soft");
            { let a = self.clone(); retry.connect_clicked(move |_| a.load_calendar(true)); }
            eb.pack_start(&retry, false, false, 0);
            self.content.pack_start(&eb, false, false, 0);
        }

        // 星期 tabs
        let tabs = hbox(0);
        tabs.set_homogeneous(true);
        let day_shift = if night && Timelike::hour(&chrono::Local::now()) < 6 { 1 } else { 0 };
        for d in 1..=7i32 {
            let date = week_date(d) - chrono::Duration::days(day_shift as i64);
            let text = format!("{}\n{}", weekday_cn(d), date.format("%m/%d"));
            let active = data.is_some() && d == day;
            let b = btn(&text, if active { "tab tab-active" } else { "tab" });
            if let Some(l) = b.children().first().and_then(|w| w.downcast_ref::<gtk::Label>()) { l.set_justify(gtk::Justification::Center); l.set_xalign(0.5); }
            b.set_size_request(-1, 52);
            let a = self.clone();
            b.connect_clicked(move |_| {
                { let mut ui = a.ui.borrow_mut(); if ui.cal.is_some() { ui.cal_day = d; } }
                a.render();
            });
            tabs.pack_start(&b, true, true, 0);
        }
        self.content.pack_start(&tabs, false, false, 0);

        if data.is_none() {
            if loading {
                let boxw = vbox(8); boxw.set_margin_top(60);
                let l = lbl("正在加载放送日历…", "subtitle"); l.set_xalign(0.5);
                boxw.pack_start(&l, false, false, 0);
                let sub = lbl("首次请求官方 api.bgm.tv 若超时会自动切换到可用镜像", "muted"); sub.set_xalign(0.5);
                boxw.pack_start(&sub, false, false, 0);
                self.content.pack_start(&boxw, false, false, 0);
            }
            return;
        }
        let data = data.unwrap();
        let day_data = data.days.iter().find(|x| x.weekday == day).cloned().unwrap_or(CalDay { weekday: day, items: Vec::new() });
        let st = self.state.borrow();
        let mut items: Vec<CalItem> = day_data.items.into_iter().filter(|it| {
            if !only_col { return true; }
            st.collections.contains_key(&it.id.to_string()) || st.subscriptions.iter().any(|s| s.subject_id == it.id)
        }).collect();
        items.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal));
        drop(st);

        let meta_row = hbox(8);
        let date = week_date(day) - chrono::Duration::days(day_shift as i64);
        meta_row.pack_start(&lbl(&format!("{} · {}", date.format("%m月%d日"), weekday_cn(day)), "section-title"), false, false, 0);
        meta_row.pack_start(&lbl(&format!("共 {} 部", items.len()), "caption"), false, false, 0);
        if let Some(l) = items.iter().max_by(|a, b| a.score.partial_cmp(&b.score).unwrap_or(std::cmp::Ordering::Equal)) {
            if l.score > 0.0 { meta_row.pack_start(&badge(&format!("本日最高 {:.1} {}", l.score, display_title(&l.name, &l.name_cn)), "badge badge-hot"), false, false, 0); }
        }
        if night { meta_row.pack_start(&badge("修仙模式 · 24:00–29:59", "badge badge-src"), false, false, 0); }
        if loading { meta_row.pack_end(&lbl("正在刷新…", "muted"), false, false, 0); }
        self.content.pack_start(&meta_row, false, false, 0);

        if items.is_empty() {
            let eb = vbox(6); eb.set_margin_top(30);
            let t = lbl(if only_col { "本日没有已收藏或 BMF 订阅的番剧" } else { "本日暂无放送番剧" }, "empty-title"); t.set_xalign(0.5);
            let s = lbl(if only_col { "关闭「只看收藏与订阅」可查看全部；也可在条目详情加入 BMF 工作台。" } else { "可切换到其他星期查看，或点击右上角刷新。" }, "muted"); s.set_xalign(0.5);
            eb.pack_start(&t, false, false, 0); eb.pack_start(&s, false, false, 0);
            self.content.pack_start(&eb, false, false, 0);
        } else {
            let grid = gtk::Grid::new();
            grid.set_column_spacing(14); grid.set_row_spacing(14);
            grid.set_column_homogeneous(true);
            for (idx, it) in items.iter().enumerate() {
                let card = self.cal_card(it);
                card.set_hexpand(true);
                grid.attach(&card, (idx % 2) as i32, (idx / 2) as i32, 1, 1);
            }
            self.content.pack_start(&grid, false, false, 0);
        }
        // 底部 FAB 切换排行榜
        let fab_row = hbox(0); fab_row.set_margin_top(6);
        fab_row.pack_start(&spacer(), true, true, 0);
        let fab = btn("🏆 排行榜  →", "fab");
        { let a = self.clone(); fab.connect_clicked(move |_| { a.ui.borrow_mut().show_ranking = true; a.render(); a.load_ranking(); }); }
        fab_row.pack_end(&fab, false, false, 0);
        self.content.pack_start(&fab_row, false, false, 0);
    }

    fn cal_card(self: &Rc<Self>, it: &CalItem) -> gtk::Box {
        let title = display_title(&it.name, &it.name_cn);
        let card = hbox(12);
        card.style_context().add_class("item-card");
        card.set_hexpand(true);
        // 封面按钮
        let cover_btn = flat_click(&self.cover_image(&it.cover, 104, 146), { let a = self.clone(); let id = it.id; move || a.open_detail(id) });
        cover_btn.set_valign(gtk::Align::Start);
        card.pack_start(&cover_btn, false, false, 0);

        let info = vbox(4);
        info.set_hexpand(true);
        let title_btn = flat_click(&{
            let l = lbl(&title, "subtitle");
            l.set_max_width_chars(24);
            l.set_ellipsize(gtk::pango::EllipsizeMode::End);
            l.set_lines(2);
            l
        }, { let a = self.clone(); let id = it.id; move || a.open_detail(id) });
        title_btn.set_halign(gtk::Align::Start);
        info.pack_start(&title_btn, false, false, 0);
        if !it.name_cn.is_empty() && !it.name.is_empty() {
            let sub = lbl(&it.name, "muted");
            sub.set_max_width_chars(26); sub.set_ellipsize(gtk::pango::EllipsizeMode::End);
            info.pack_start(&sub, false, false, 0);
        }
        let score_row = hbox(6);
        score_row.pack_start(&lbl(&stars(it.score), "stars"), false, false, 0);
        score_row.pack_start(&lbl(&if it.score > 0.0 { format!("{:.1}", it.score) } else { "暂无评分".into() }, "accent-label"), false, false, 0);
        if it.score > 0.0 { score_row.pack_start(&badge(rate_label(it.score), "badge badge-src"), false, false, 0); }
        if it.rank > 0 { score_row.pack_start(&lbl(&format!("#{}", it.rank), "dim"), false, false, 0); }
        info.pack_start(&score_row, false, false, 0);
        let mut meta_bits: Vec<String> = Vec::new();
        if it.total_eps > 0 { meta_bits.push(format!("全 {} 集", it.total_eps)); }
        if it.rating_total > 0 { meta_bits.push(format!("{} 人评分", it.rating_total)); }
        if it.doing > 0 { meta_bits.push(format!("{} 人在看", it.doing)); }
        if it.air_date.len() >= 10 { meta_bits.push(format!("首播 {}", &it.air_date[..10])); }
        let meta = lbl(&meta_bits.join(" · "), "caption");
        meta.set_max_width_chars(30); meta.set_ellipsize(gtk::pango::EllipsizeMode::End);
        info.pack_start(&meta, false, false, 0);
        let syn = if it.summary.trim().is_empty() { "暂无简介".to_string() } else { strip_newlines(&strip_html(&it.summary)) };
        let syn_l = lbl(&syn, "muted");
        syn_l.set_max_width_chars(30); syn_l.set_ellipsize(gtk::pango::EllipsizeMode::End); syn_l.set_lines(2);
        info.pack_start(&syn_l, false, false, 0);
        info.pack_start(&spacer(), true, true, 0);

        // 操作行
        let actions = hbox(5);
        let cur_status = self.state.borrow().collection(it.id).map(|c| c.status).unwrap_or(0);
        let (ctext, cclass) = if cur_status == 0 { ("☆ 收藏".to_string(), "btn-soft") } else { (format!("★ {}", status_label(cur_status)), "btn-primary") };
        let bcol = btn(&ctext, cclass);
        {
            let a = self.clone(); let id = it.id; let t = title.clone(); let n = it.name.clone(); let c = it.cover.clone(); let d = it.air_date.clone(); let eps = it.total_eps; let sc = it.score;
            bcol.connect_clicked(move |_| {
                a.cycle_collect(id, &t, &n, &c, sc, &d, "", eps);
                a.render();
            });
        }
        actions.pack_start(&bcol, false, false, 0);
        let brss = btn("RSS", "btn-icon");
        { let a = self.clone(); let q = title.clone(); brss.set_tooltip_text(Some("搜索该番剧的 RSS 资源")); brss.connect_clicked(move |_| a.jump_rss_search("anibt", &q)); }
        actions.pack_start(&brss, false, false, 0);
        let bweb = btn("↗", "btn-icon"); bweb.set_tooltip_text(Some("在浏览器打开条目页"));
        { let url = self.site_subject_url(it.id); bweb.connect_clicked(move |_| { if let Err(e) = net::open_external(&url) { eprintln!("{e}"); } }); }
        actions.pack_start(&bweb, false, false, 0);
        let bdet = btn("详情", "btn-icon");
        { let a = self.clone(); let id = it.id; bdet.connect_clicked(move |_| a.open_detail(id)); }
        actions.pack_start(&bdet, false, false, 0);
        info.pack_start(&actions, false, false, 0);
        card.pack_start(&info, true, true, 0);
        card
    }

    fn render_ranking_body(self: &Rc<Self>) {
        let (sort, page, year, month, data, loading, err) = {
            let ui = self.ui.borrow();
            (ui.rank_sort.clone(), ui.rank_page, ui.rank_year, ui.rank_month, ui.rank.clone(), ui.rank_loading, ui.rank_err.clone())
        };
        let bar = hbox(8);
        let b_trend = btn("趋势热度", if sort == "trends" { "seg seg-active" } else { "seg" });
        { let a = self.clone(); b_trend.connect_clicked(move |_| { { let mut ui = a.ui.borrow_mut(); if ui.rank_sort != "trends" { ui.rank_sort = "trends".into(); ui.rank_page = 1; } } a.render(); a.load_ranking(); }); }
        let b_rank = btn("评分排行", if sort == "rank" { "seg seg-active" } else { "seg" });
        { let a = self.clone(); b_rank.connect_clicked(move |_| { { let mut ui = a.ui.borrow_mut(); if ui.rank_sort != "rank" { ui.rank_sort = "rank".into(); ui.rank_page = 1; } } a.render(); a.load_ranking(); }); }
        bar.pack_start(&b_trend, false, false, 0); bar.pack_start(&b_rank, false, false, 0);
        bar.pack_start(&lbl(if sort == "rank" { "按 Bangumi 综合排名排序" } else { "按 Bangumi 近期热度排序" }, "caption"), false, false, 0);
        bar.pack_start(&spacer(), true, true, 0);
        // 年份
        let mut years: Vec<String> = vec!["全部时间".into()]; for y in (1990..=2026).rev() { years.push(y.to_string()); }
        let year_active = year.map(|y| years.iter().position(|s| s == &y.to_string()).unwrap_or(0)).unwrap_or(0);
        let ycombo = make_combo(&years.iter().map(|s| s.as_str()).collect::<Vec<_>>(), year_active);
        ycombo.set_size_request(118, -1);
        {
            let a = self.clone();
            ycombo.connect_changed(move |c| {
                let idx = c.active().unwrap_or(0);
                if idx == 0 { a.ui.borrow_mut().rank_year = None; }
                else { let y: i32 = c.active_text().unwrap_or_default().parse().unwrap_or(2026); let mut ui = a.ui.borrow_mut(); ui.rank_year = Some(y); if ui.rank_month.is_none() { ui.rank_month = None; } }
                a.ui.borrow_mut().rank_page = 1; a.render(); a.load_ranking();
            });
        }
        bar.pack_start(&ycombo, false, false, 0);
        let mut months: Vec<String> = vec!["全部月份".into()]; for m in 1..=12 { months.push(format!("{m}月")); }
        let month_active = month.unwrap_or(0) as usize;
        let mcombo = make_combo(&months.iter().map(|s| s.as_str()).collect::<Vec<_>>(), month_active);
        mcombo.set_size_request(100, -1);
        if year.is_none() { mcombo.set_sensitive(false); }
        { let a = self.clone(); mcombo.connect_changed(move |c| {
            let idx = c.active().unwrap_or(0);
            if a.ui.borrow().rank_year.is_none() { return; }
            a.ui.borrow_mut().rank_month = if idx == 0 { None } else { Some(idx as i32) };
            a.ui.borrow_mut().rank_page = 1; a.render(); a.load_ranking();
        }); }
        bar.pack_start(&mcombo, false, false, 0);
        self.content.pack_start(&bar, false, false, 0);
        if !err.is_empty() {
            let eb = vbox(4); eb.style_context().add_class("banner-error");
            eb.pack_start(&lbl(&format!("排行榜加载失败：{err}"), ""), false, false, 0);
            let retry = btn("重试", "btn-soft"); { let a = self.clone(); retry.connect_clicked(move |_| a.load_ranking()); }
            eb.pack_start(&retry, false, false, 0);
            self.content.pack_start(&eb, false, false, 0);
        }
        if data.is_none() {
            if loading {
                let l = lbl("正在加载排行榜…", "subtitle"); l.set_xalign(0.5); l.set_margin_top(50);
                self.content.pack_start(&l, false, false, 0);
            }
            return;
        }
        let data = data.unwrap();
        let info = hbox(8);
        info.pack_start(&lbl(&format!("第 {} / {} 页 · 数据源 {}", page, data.total_pages, data.source), "caption"), false, false, 0);
        if loading { info.pack_start(&lbl("正在刷新…", "muted"), false, false, 0); }
        info.pack_start(&spacer(), true, true, 0);
        let prev = btn("← 上一页", "btn"); prev.set_sensitive(page > 1);
        { let a = self.clone(); prev.connect_clicked(move |_| { let mut ui = a.ui.borrow_mut(); ui.rank_page = ui.rank_page.saturating_sub(1).max(1); drop(ui); a.render(); a.load_ranking(); }); }
        let next = btn("下一页 →", "btn"); next.set_sensitive(page < data.total_pages);
        { let a = self.clone(); let tp = data.total_pages; next.connect_clicked(move |_| { let mut ui = a.ui.borrow_mut(); if ui.rank_page < tp { ui.rank_page += 1; } drop(ui); a.render(); a.load_ranking(); }); }
        info.pack_end(&next, false, false, 0); info.pack_end(&prev, false, false, 0);
        self.content.pack_start(&info, false, false, 0);
        if data.items.is_empty() { let l = lbl("该筛选条件下暂无条目", "empty-title"); l.set_xalign(0.5); l.set_margin_top(30); self.content.pack_start(&l, false, false, 0); return; }
        for (i, it) in data.items.iter().enumerate() {
            let rank_no = ((page - 1) * 24) as usize + i + 1;
            let card = self.subject_row_card(it, Some(rank_no));
            self.content.pack_start(&card, false, false, 0);
        }
        let bottom = hbox(8);
        bottom.pack_start(&spacer(), true, true, 0);
        let prev2 = btn("← 上一页", "btn"); prev2.set_sensitive(page > 1);
        { let a = self.clone(); prev2.connect_clicked(move |_| { let mut ui = a.ui.borrow_mut(); ui.rank_page = ui.rank_page.saturating_sub(1).max(1); drop(ui); a.render(); a.load_ranking(); }); }
        let next2 = btn("下一页 →", "btn"); next2.set_sensitive(page < data.total_pages);
        { let a = self.clone(); let tp = data.total_pages; next2.connect_clicked(move |_| { let mut ui = a.ui.borrow_mut(); if ui.rank_page < tp { ui.rank_page += 1; } drop(ui); a.render(); a.load_ranking(); }); }
        bottom.pack_end(&next2, false, false, 0); bottom.pack_end(&prev2, false, false, 0);
        self.content.pack_start(&bottom, false, false, 0);
    }

    pub fn subject_row_card(self: &Rc<Self>, it: &SubjectItem, rank_no: Option<usize>) -> gtk::Box {
        let title = display_title(&it.name, &it.name_cn);
        let card = hbox(12);
        card.style_context().add_class("row-card");
        if let Some(n) = rank_no { let rl = lbl(&format!("#{n}"), "rank-no"); rl.set_size_request(46, -1); card.pack_start(&rl, false, false, 0); }
        let cbtn = flat_click(&self.cover_image(&it.cover, 70, 98), { let a = self.clone(); let id = it.id; move || a.open_detail(id) });
        cbtn.set_valign(gtk::Align::Start);
        card.pack_start(&cbtn, false, false, 0);
        let info = vbox(4); info.set_hexpand(true);
        let tbtn = flat_click(&lbl(&title, "subtitle"), { let a = self.clone(); let id = it.id; move || a.open_detail(id) });
        tbtn.set_halign(gtk::Align::Start);
        info.pack_start(&tbtn, false, false, 0);
        if !it.name_cn.is_empty() && !it.name.is_empty() { let sub = lbl(&it.name, "muted"); sub.set_ellipsize(gtk::pango::EllipsizeMode::End); info.pack_start(&sub, false, false, 0); }
        let sr = hbox(6);
        sr.pack_start(&lbl(&stars(it.score), "stars"), false, false, 0);
        sr.pack_start(&lbl(&if it.score > 0.0 { format!("{:.1} {}", it.score, rate_label(it.score)) } else { "暂无评分".into() }, "accent-label"), false, false, 0);
        if it.rating_total > 0 { sr.pack_start(&lbl(&format!("· {} 人评分", it.rating_total), "caption"), false, false, 0); }
        if it.rank > 0 { sr.pack_start(&lbl(&format!("· 排名 #{}", it.rank), "caption"), false, false, 0); }
        info.pack_start(&sr, false, false, 0);
        let mut metas = Vec::new();
        if !it.date.is_empty() { metas.push(it.date.clone()); }
        if !it.platform.is_empty() { metas.push(it.platform.clone()); }
        if it.total_eps > 0 { metas.push(format!("全 {} 集", it.total_eps)); }
        if it.doing > 0 { metas.push(format!("{} 人在看", it.doing)); }
        if !metas.is_empty() { info.pack_start(&lbl(&metas.join(" · "), "caption"), false, false, 0); }
        if !it.tags.is_empty() { info.pack_start(&lbl(&it.tags.iter().take(6).map(|t| format!("#{t}")).collect::<Vec<_>>().join("  "), "dim"), false, false, 0); }
        if !it.short_summary.trim().is_empty() {
            let s = lbl(&strip_newlines(&strip_html(&it.short_summary)), "muted");
            s.set_max_width_chars(60); s.set_ellipsize(gtk::pango::EllipsizeMode::End); s.set_lines(1);
            info.pack_start(&s, false, false, 0);
        }
        card.pack_start(&info, true, true, 0);
        // 操作
        let st = self.state.borrow().collection(it.id).map(|c| c.status).unwrap_or(0);
        let bcol = btn(&if st == 0 { "☆ 收藏".into() } else { format!("★ {}", status_label(st)) }, if st == 0 { "btn-soft" } else { "btn-primary" });
        {
            let a = self.clone(); let t = title.clone(); let (id, n, c, sc, d, p, eps) = (it.id, it.name.clone(), it.cover.clone(), it.score, it.date.clone(), it.platform.clone(), it.total_eps);
            bcol.connect_clicked(move |_| { a.cycle_collect(id, &t, &n, &c, sc, &d, &p, eps); a.render(); });
        }
        let brss = btn("RSS", "btn-icon"); { let a = self.clone(); let q = title.clone(); brss.connect_clicked(move |_| a.jump_rss_search("anibt", &q)); }
        let bweb = btn("↗", "btn-icon"); { let url = self.site_subject_url(it.id); bweb.connect_clicked(move |_| { let _ = net::open_external(&url); }); }
        let bdet = btn("详情", "btn-soft"); { let a = self.clone(); let id = it.id; bdet.connect_clicked(move |_| a.open_detail(id)); }
        let act = hbox(6); act.set_valign(gtk::Align::Center);
        act.pack_start(&bcol, false, false, 0); act.pack_start(&brss, false, false, 0); act.pack_start(&bweb, false, false, 0); act.pack_start(&bdet, false, false, 0);
        card.pack_end(&act, false, false, 0);
        card
    }

    // ---------------- 搜索页 ----------------

    pub fn do_search(self: &Rc<Self>, q: SearchQuery, page: u32) {
        let token = { let mut ui = self.ui.borrow_mut(); ui.search_token += 1; ui.search_loading = true; ui.search_err.clear(); ui.search_searched = true; ui.search_started = true; ui.search_page = page; ui.search = q.clone(); ui.search_token };
        if matches!(*self.page.borrow(), Page::Search) { self.render(); }
        let tx = self.tx.clone();
        let offset = (page.max(1) - 1) * 20;
        std::thread::spawn(move || { let res = net::search(&q, offset); let _ = tx.send(UiMsg::Search { token, res }); });
    }

    pub fn render_search(self: &Rc<Self>) {
        let data_src = self.ui.borrow().search_data.as_ref().map(|d| d.source.clone()).unwrap_or_default();
        let header = self.page_header("搜索条目", &if data_src.is_empty() { "POST /v0/search/subjects · 支持关键词、类型、标签、日期、评分、排名与 NSFW 过滤".into() } else { format!("POST /v0/search/subjects · 数据源 {data_src}") });
        self.content.pack_start(&header, false, false, 0);

        let q = self.ui.borrow().search.clone();
        let form = vbox(10); form.style_context().add_class("pad-card"); form.set_margin_top(2);
        // 行 1：关键词 + 排序 + 按钮
        let row1 = hbox(8);
        let kw = entry(&q.keyword, "输入条目关键词，留空可浏览全部（按排序/筛选）", "input");
        let sort_items = ["匹配度 match", "收藏人数 heat", "排名 rank", "评分 score"];
        let sort_vals = ["match", "heat", "rank", "score"];
        let sort_idx = sort_vals.iter().position(|s| *s == q.sort).unwrap_or(0);
        let sortc = make_combo(&sort_items, sort_idx);
        sortc.set_size_request(140, -1);
        let sb = btn("⌕ 搜索", "btn-primary");
        row1.pack_start(&kw, true, true, 0); row1.pack_start(&sortc, false, false, 0); row1.pack_start(&sb, false, false, 0);
        form.pack_start(&row1, false, false, 0);

        // 行 2：类型 + nsfw
        let row2 = hbox(8);
        let type_defs: [(&str, i64); 5] = [("书籍", 1), ("动画", 2), ("音乐", 3), ("游戏", 4), ("三次元", 6)];
        let mut type_checks: Vec<(i64, gtk::CheckButton)> = Vec::new();
        row2.pack_start(&lbl("类型", "caption"), false, false, 4);
        for (name, code) in type_defs {
            let cb = gtk::CheckButton::with_label(name);
            cb.set_active(q.types.contains(&code));
            row2.pack_start(&cb, false, false, 0);
            type_checks.push((code, cb));
        }
        row2.pack_start(&spacer(), true, true, 0);
        let nsfw = gtk::CheckButton::with_label("包含 NSFW");
        nsfw.set_active(q.nsfw);
        row2.pack_end(&nsfw, false, false, 0);
        form.pack_start(&row2, false, false, 0);

        // 行 3：标签 / 日期 / 评分 / 排名
        let row3 = hbox(10);
        let tags = entry(&q.tags.join(","), "标签（逗号分隔）如：奇幻,恋爱", "input entry-small");
        tags.set_tooltip_text(Some("普通标签或公共 meta_tags，多个标签逗号分隔"));
        row3.pack_start(&tags, true, true, 0);
        let df = entry(&q.date_from, "开播起 2025-01-01", "input entry-small"); df.set_size_request(138, -1);
        let dt = entry(&q.date_to, "开播止 2025-12-31", "input entry-small"); dt.set_size_request(138, -1);
        row3.pack_start(&df, false, false, 0); row3.pack_start(&dt, false, false, 0);
        form.pack_start(&row3, false, false, 0);
        let row4 = hbox(10);
        let rf = entry(&q.rating_from, "评分 ≥", "input entry-small"); rf.set_size_request(92, -1);
        let rt = entry(&q.rating_to, "评分 ≤", "input entry-small"); rt.set_size_request(92, -1);
        let kf = entry(&q.rank_from, "排名 ≥", "input entry-small"); kf.set_size_request(92, -1);
        let kt = entry(&q.rank_to, "排名 ≤", "input entry-small"); kt.set_size_request(92, -1);
        row4.pack_start(&lbl("评分范围", "caption"), false, false, 0); row4.pack_start(&rf, false, false, 0); row4.pack_start(&rt, false, false, 0);
        row4.pack_start(&lbl("排名范围", "caption"), false, false, 4); row4.pack_start(&kf, false, false, 0); row4.pack_start(&kt, false, false, 0);
        let hint = lbl("日期 YYYY-MM-DD · 标签逗号分隔", "dim"); row4.pack_end(&hint, false, false, 0);
        form.pack_start(&row4, false, false, 0);
        self.content.pack_start(&form, false, false, 0);

        // 搜索动作
        {
            let a = self.clone();
            let kw2 = kw.clone(); let kw_activate = kw.clone(); let sortc2 = sortc.clone(); let tags2 = tags.clone();
            let (df2, dt2, rf2, rt2, kf2, kt2) = (df.clone(), dt.clone(), rf.clone(), rt.clone(), kf.clone(), kt.clone());
            let nsfw2 = nsfw.clone(); let type_checks2: Vec<(i64, gtk::CheckButton)> = type_checks.clone();
            let run = move || {
                let mut types = Vec::new();
                for (code, cb) in &type_checks2 { if cb.is_active() { types.push(*code); } }
                let tag_list: Vec<String> = tags2.text().to_string().split(|c| c == ',' || c == '，' || c == ';' || c == ' ').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
                let sort = sort_vals[sortc2.active().unwrap_or(0) as usize % 4].to_string();
                let nq = SearchQuery {
                    keyword: kw2.text().to_string(), sort, types, tags: tag_list,
                    date_from: df2.text().to_string().trim().to_string(), date_to: dt2.text().to_string().trim().to_string(),
                    rating_from: rf2.text().to_string().trim().to_string(), rating_to: rt2.text().to_string().trim().to_string(),
                    rank_from: kf2.text().to_string().trim().to_string(), rank_to: kt2.text().to_string().trim().to_string(),
                    nsfw: nsfw2.is_active(),
                };
                a.do_search(nq, 1);
            };
            let run2 = run.clone(); sb.connect_clicked(move |_| run2());
            kw_activate.connect_activate(move |_| run());
        }

        let (loading, err, data, total, page, searched, started) = {
            let ui = self.ui.borrow();
            (ui.search_loading, ui.search_err.clone(), ui.search_data.clone(), ui.search_total, ui.search_page, ui.search_searched, ui.search_started)
        };
        if !err.is_empty() {
            let eb = vbox(4); eb.style_context().add_class("banner-error");
            eb.pack_start(&lbl(&format!("搜索失败：{err}"), ""), false, false, 0);
            let retry = btn("重试", "btn-soft"); { let a = self.clone(); let q2 = self.ui.borrow().search.clone(); let p = page; retry.connect_clicked(move |_| a.do_search(q2.clone(), p)); }
            eb.pack_start(&retry, false, false, 0);
            self.content.pack_start(&eb, false, false, 0);
        }
        if started && loading {
            let l = lbl("正在搜索 Bangumi 条目库…", "subtitle"); l.set_xalign(0.5); l.set_margin_top(36);
            self.content.pack_start(&l, false, false, 0);
        }
        if !started && !searched {
            let tip = vbox(6); tip.set_margin_top(18);
            tip.pack_start(&lbl("输入关键词或直接点击「搜索」，即可检索 Bangumi 条目库。", "muted"), false, false, 0);
            tip.pack_start(&lbl("• 排序：match 匹配度 / heat 收藏人数 / rank 排名 / score 评分", "muted"), false, false, 0);
            tip.pack_start(&lbl("• 类型可多选；标签、开播日期范围、评分范围、排名范围可与关键词组合过滤", "muted"), false, false, 0);
            let quick = btn("直接浏览全部动画（按热度）", "btn-soft");
            quick.set_halign(gtk::Align::Start);
            { let a = self.clone(); quick.connect_clicked(move |_| { let mut q2 = a.ui.borrow().search.clone(); q2.sort = "heat".into(); q2.types = vec![2]; a.do_search(q2, 1); }); }
            tip.pack_start(&quick, false, false, 0);
            self.content.pack_start(&tip, false, false, 0);
        }
        if let Some(d) = data {
            let total_pages = ((total + 19) / 20).max(1);
            let info = hbox(8);
            info.pack_start(&lbl(&format!("共 {} 部 · 第 {} / {} 页", total, page, total_pages), "caption"), false, false, 0);
            info.pack_start(&spacer(), true, true, 0);
            let prev = btn("← 上一页", "btn"); prev.set_sensitive(page > 1);
            { let a = self.clone(); let q2 = self.ui.borrow().search.clone(); prev.connect_clicked(move |_| { let p = a.ui.borrow().search_page.saturating_sub(1).max(1); a.do_search(q2.clone(), p); }); }
            let next = btn("下一页 →", "btn"); next.set_sensitive(page < total_pages);
            { let a = self.clone(); let q2 = self.ui.borrow().search.clone(); next.connect_clicked(move |_| { let p = a.ui.borrow().search_page + 1; a.do_search(q2.clone(), p); }); }
            info.pack_end(&next, false, false, 0); info.pack_end(&prev, false, false, 0);
            self.content.pack_start(&info, false, false, 0);
            if d.items.is_empty() {
                let l = lbl("没有找到符合条件的条目，试试减少筛选条件或更换关键词。", "muted"); l.set_margin_top(20);
                self.content.pack_start(&l, false, false, 0);
            } else {
                let grid = gtk::Grid::new(); grid.set_column_spacing(14); grid.set_row_spacing(14); grid.set_column_homogeneous(true);
                for (i, it) in d.items.iter().enumerate() {
                    let card = self.search_card(it);
                    grid.attach(&card, (i % 2) as i32, (i / 2) as i32, 1, 1);
                }
                self.content.pack_start(&grid, false, false, 0);
            }
        }
    }

    fn search_card(self: &Rc<Self>, it: &SubjectItem) -> gtk::Box {
        let title = display_title(&it.name, &it.name_cn);
        let card = vbox(8); card.style_context().add_class("item-card"); card.set_hexpand(true);
        let top = hbox(10);
        let cbtn = flat_click(&self.cover_image(&it.cover, 86, 120), { let a = self.clone(); let id = it.id; move || a.open_detail(id) });
        cbtn.set_valign(gtk::Align::Start);
        top.pack_start(&cbtn, false, false, 0);
        let info = vbox(3); info.set_hexpand(true);
        let tbtn = flat_click(&lbl(&title, "subtitle"), { let a = self.clone(); let id = it.id; move || a.open_detail(id) });
        tbtn.set_halign(gtk::Align::Start);
        info.pack_start(&tbtn, false, false, 0);
        if !it.name_cn.is_empty() && !it.name.is_empty() && it.name != it.name_cn { let s = lbl(&it.name, "muted"); s.set_ellipsize(gtk::pango::EllipsizeMode::End); info.pack_start(&s, false, false, 0); }
        let sr = hbox(5);
        sr.pack_start(&lbl(&stars(it.score), "stars"), false, false, 0);
        sr.pack_start(&lbl(&if it.score > 0.0 { format!("{:.1} {}", it.score, rate_label(it.score)) } else { "暂无评分".into() }, "accent-label"), false, false, 0);
        info.pack_start(&sr, false, false, 0);
        let mut metas = Vec::new();
        if !it.date.is_empty() { metas.push(it.date.clone()); }
        if !it.platform.is_empty() { metas.push(it.platform.clone()); }
        if it.total_eps > 0 { metas.push(format!("全 {} 集", it.total_eps)); }
        if it.rating_total > 0 { metas.push(format!("{} 人评分", it.rating_total)); }
        if it.rank > 0 { metas.push(format!("排名 #{}", it.rank)); }
        info.pack_start(&lbl(&metas.join(" · "), "caption"), false, false, 0);
        if !it.tags.is_empty() { let tl = lbl(&it.tags.iter().take(5).map(|t| format!("#{t}")).collect::<Vec<_>>().join(" "), "dim"); tl.set_ellipsize(gtk::pango::EllipsizeMode::End); info.pack_start(&tl, false, false, 0); }
        top.pack_start(&info, true, true, 0);
        card.pack_start(&top, false, false, 0);
        if !it.short_summary.trim().is_empty() {
            let s = lbl(&strip_newlines(&strip_html(&it.short_summary)), "muted");
            s.set_max_width_chars(36); s.set_ellipsize(gtk::pango::EllipsizeMode::End); s.set_lines(2);
            card.pack_start(&s, false, false, 0);
        }
        let row = hbox(6);
        let st = self.state.borrow().collection(it.id).map(|c| c.status).unwrap_or(0);
        let bcol = btn(&if st == 0 { "☆ 收藏".into() } else { format!("★ {}", status_label(st)) }, if st == 0 { "btn-soft" } else { "btn-primary" });
        {
            let a = self.clone(); let t = title.clone(); let (id, n, c, sc, d, p, eps) = (it.id, it.name.clone(), it.cover.clone(), it.score, it.date.clone(), it.platform.clone(), it.total_eps);
            bcol.connect_clicked(move |_| { a.cycle_collect(id, &t, &n, &c, sc, &d, &p, eps); a.render(); });
        }
        let brss = btn("RSS", "btn-icon"); { let a = self.clone(); let q = title.clone(); brss.connect_clicked(move |_| a.jump_rss_search("anibt", &q)); }
        let bweb = btn("↗ 浏览", "btn-icon"); { let url = self.site_subject_url(it.id); bweb.connect_clicked(move |_| { let _ = net::open_external(&url); }); }
        let bdet = btn("查看详情", "btn-soft"); { let a = self.clone(); let id = it.id; bdet.connect_clicked(move |_| a.open_detail(id)); }
        row.pack_start(&bcol, false, false, 0); row.pack_start(&brss, false, false, 0); row.pack_start(&bweb, false, false, 0);
        row.pack_end(&bdet, false, false, 0);
        card.pack_start(&row, false, false, 0);
        card
    }

    // ---------------- 条目详情 ----------------

    pub fn render_detail(self: &Rc<Self>, id: i64) {
        let top = hbox(8);
        let bback = btn("← 返回", "btn-ghost");
        { let a = self.clone(); bback.connect_clicked(move |_| a.go_back()); }
        top.pack_start(&bback, false, false, 0);
        top.pack_start(&lbl(&format!("条目详情 · Bangumi #{id}"), "caption"), false, false, 0);
        top.pack_start(&spacer(), true, true, 0);
        let refresh = btn("↻ 刷新", "btn-ghost"); { let a = self.clone(); refresh.connect_clicked(move |_| a.load_detail(id)); }
        top.pack_end(&refresh, false, false, 0);
        let web = btn("↗ 在浏览器打开", "btn-ghost"); { let url = self.site_subject_url(id); web.connect_clicked(move |_| { let _ = net::open_external(&url); }); }
        top.pack_end(&web, false, false, 0);
        self.content.pack_start(&top, false, false, 0);

        let (loading, err, bundle) = {
            let ui = self.ui.borrow();
            (ui.detail_loading, ui.detail_err.clone(), if ui.detail_id == id { ui.detail.clone() } else { None })
        };
        if !err.is_empty() {
            let eb = vbox(4); eb.style_context().add_class("banner-error");
            eb.pack_start(&lbl(&format!("条目详情加载失败：{err}"), ""), false, false, 0);
            let retry = btn("重试", "btn-soft"); { let a = self.clone(); retry.connect_clicked(move |_| a.load_detail(id)); }
            eb.pack_start(&retry, false, false, 0);
            self.content.pack_start(&eb, false, false, 0);
        }
        let Some(bundle) = bundle else {
            if loading || err.is_empty() {
                let l = lbl("正在加载条目详情、剧集、关联与角色…", "subtitle"); l.set_xalign(0.5); l.set_margin_top(60);
                self.content.pack_start(&l, false, false, 0);
            }
            return;
        };
        let d = &bundle.detail;
        let title = display_title(&d.name, &d.name_cn);
        let cur_status = self.state.borrow().collection(d.id).map(|c| c.status).unwrap_or(0);
        let watched_n = self.state.borrow().watched_count(d.id);

        // 主信息卡
        let main = hbox(18); main.style_context().add_class("card"); main.set_margin_top(2);
        main.pack_start(&self.cover_image(&d.cover, 186, 262), false, false, 0);
        let info = vbox(7); info.set_hexpand(true);
        let title_row = hbox(8);
        title_row.pack_start(&lbl(&title, "title"), false, false, 0);
        if d.nsfw { title_row.pack_start(&badge("NSFW", "badge badge-drop"), false, false, 0); }
        title_row.pack_start(&badge(&format!("Bangumi {}", d.id), "badge badge-ghost"), false, false, 0);
        title_row.pack_start(&badge(status_label(cur_status), &format!("badge {}", if cur_status == 0 { "badge-ghost" } else { status_class(cur_status) })), false, false, 0);
        info.pack_start(&title_row, false, false, 0);
        if !d.name.is_empty() && d.name != d.name_cn { info.pack_start(&lbl(&d.name, "muted"), false, false, 0); }
        let mut metas = Vec::new();
        if !d.date.is_empty() { metas.push(format!("首播 {}", d.date)); }
        if !d.platform.is_empty() { metas.push(d.platform.clone()); }
        if d.total_eps > 0 { metas.push(format!("全 {} 集", d.total_eps)); } else if d.eps > 0 { metas.push(format!("{} 集", d.eps)); }
        info.pack_start(&lbl(&metas.join(" · "), "caption"), false, false, 0);
        let srow = hbox(8);
        let score_l = lbl(&if d.score > 0.0 { format!("{:.1}", d.score) } else { "—".into() }, "detail-score");
        srow.pack_start(&score_l, false, false, 0);
        let sv = vbox(1);
        sv.pack_start(&lbl(if d.score > 0.0 { rate_label(d.score) } else { "暂无评分" }, "accent-label"), false, false, 0);
        sv.pack_start(&lbl(&stars(d.score), "stars"), false, false, 0);
        srow.pack_start(&sv, false, false, 0);
        let mut extra = Vec::new();
        if d.rating_total > 0 { extra.push(format!("{} 人评分", d.rating_total)); }
        if d.rank > 0 { extra.push(format!("排名 #{}", d.rank)); }
        if !extra.is_empty() { let el = lbl(&extra.join(" · "), "caption"); el.set_valign(gtk::Align::End); srow.pack_start(&el, false, false, 0); }
        info.pack_start(&srow, false, false, 0);
        // 收藏状态按钮
        let status_row = hbox(6);
        status_row.pack_start(&lbl("我的收藏", "caption"), false, false, 4);
        let entry = CollectionEntry { subject_id: d.id, title: title.clone(), name: d.name.clone(), cover: d.cover.clone(), score: d.score, date: d.date.clone(), platform: d.platform.clone(), status: 0, total_eps: d.total_eps, watched: Vec::new(), updated_at: String::new() };
        for s in 1u8..=5 {
            let b = btn(status_label(s), if cur_status == s { "seg seg-active" } else { "seg" });
            let a = self.clone(); let e2 = entry.clone();
            b.connect_clicked(move |_| {
                {
                    let mut st = a.state.borrow_mut();
                    let c = st.ensure_collection(e2.subject_id, &e2.title, &e2.name, &e2.cover, e2.score, &e2.date, &e2.platform, e2.total_eps);
                    c.status = s; c.updated_at = chrono::Local::now().format("%Y-%m-%d %H:%M").to_string();
                    st.save();
                }
                a.toast(&format!("已将《{}》标记为「{}」", e2.title, status_label(s)));
                a.render();
            });
            status_row.pack_start(&b, false, false, 0);
        }
        let progress_text = if d.total_eps > 0 { format!("观看进度：{} / {} 集", watched_n, d.total_eps) } else { format!("观看进度：已标记 {} 集", watched_n) };
        status_row.pack_start(&lbl(&progress_text, "caption"), false, false, 8);
        info.pack_start(&status_row, false, false, 0);
        // 操作按钮
        let ops = hbox(6);
        let brss = btn("◎ 搜索 RSS 资源", "btn-soft");
        { let a = self.clone(); let q = title.clone(); brss.connect_clicked(move |_| a.jump_rss_search("anibt", &q)); }
        let bbmf = btn("＋ 加入 BMF 工作台", "btn-soft");
        { let a = self.clone(); let (sid, t, c) = (d.id, title.clone(), d.cover.clone()); bbmf.connect_clicked(move |_| a.add_bmf_subscription(sid, &t, &c)); }
        let bmikan = btn("Mikan 搜索", "btn-soft");
        { let a = self.clone(); let q = title.clone(); bmikan.connect_clicked(move |_| a.jump_rss_search("mikan", &q)); }
        let bag = btn("Anime Garden", "btn-soft");
        { let a = self.clone(); let q = title.clone(); bag.connect_clicked(move |_| a.jump_rss_search("animegarden", &q)); }
        let bmore = btn("⋯ 关联条目 / 角色", "btn-ghost");
        { let a = self.clone(); bmore.connect_clicked(move |_| a.toast("关联条目、角色与制作人员信息见下方区域")); }
        ops.pack_start(&brss, false, false, 0); ops.pack_start(&bbmf, false, false, 0); ops.pack_start(&bmikan, false, false, 0); ops.pack_start(&bag, false, false, 0); ops.pack_start(&bmore, false, false, 0);
        info.pack_start(&ops, false, false, 0);
        // 标签
        if !d.tags.is_empty() {
            let flow = gtk::FlowBox::new();
            flow.set_selection_mode(gtk::SelectionMode::None);
            flow.set_max_children_per_line(14); flow.set_row_spacing(5); flow.set_column_spacing(6);
            for (t, c) in d.tags.iter().take(18) {
                let b = btn(&format!("{t} {}", c), "chip");
                let a = self.clone(); let tag = t.clone();
                b.connect_clicked(move |_| { let mut q = a.ui.borrow().search.clone(); q.tags = vec![tag.clone()]; q.keyword.clear(); a.navigate(Page::Search); a.do_search(q, 1); });
                flow.add(&b);
            }
            info.pack_start(&flow, false, false, 0);
        }
        main.pack_start(&info, true, true, 0);
        self.content.pack_start(&main, false, false, 0);

        // 评分分布
        if !d.scores.is_empty() {
            let card = vbox(5); card.style_context().add_class("subcard");
            card.pack_start(&lbl(&format!("评分分布（{} 人评分）", d.rating_total), "h3"), false, false, 0);
            let maxc = d.scores.iter().map(|(_, c)| *c).max().unwrap_or(1).max(1);
            for (score, count) in &d.scores {
                let row = hbox(8);
                let sl = lbl(&format!("{score:>2} 分  {count} 人  {}", if *count > 0 { rate_label(*score as f64) } else { "" }), "caption");
                sl.set_size_request(170, -1);
                row.pack_start(&sl, false, false, 0);
                let pb = gtk::ProgressBar::new();
                pb.set_fraction(*count as f64 / maxc as f64);
                pb.set_size_request(240, -1);
                pb.style_context().add_class("progress");
                pb.set_valign(gtk::Align::Center);
                row.pack_start(&pb, false, false, 0);
                card.pack_start(&row, false, false, 0);
            }
            self.content.pack_start(&card, false, false, 0);
        }
        // 简介
        let desc = vbox(6); desc.style_context().add_class("desc-box");
        desc.pack_start(&lbl("简介", "h3"), false, false, 0);
        let summary = if d.summary.trim().is_empty() { "暂无简介".to_string() } else { d.summary.trim().to_string() };
        desc.pack_start(&lbl_selectable(&summary, ""), false, false, 0);
        self.content.pack_start(&desc, false, false, 0);

        // Infobox
        if !d.infobox.is_empty() {
            let card = vbox(7); card.style_context().add_class("subcard");
            card.pack_start(&lbl("详细信息", "h3"), false, false, 0);
            let grid = gtk::Grid::new(); grid.set_column_spacing(14); grid.set_row_spacing(5);
            for (i, item) in d.infobox.iter().enumerate() {
                let k = lbl(&item.key, "caption"); k.set_size_request(112, -1); k.set_valign(gtk::Align::Start);
                let v = lbl_selectable(&item.value, "");
                v.set_max_width_chars(80);
                grid.attach(&k, 0, i as i32, 1, 1);
                grid.attach(&v, 1, i as i32, 1, 1);
            }
            card.pack_start(&grid, false, false, 0);
            self.content.pack_start(&card, false, false, 0);
        }
        // 收藏分布
        if d.collection_counts.iter().any(|(_, c)| *c > 0) {
            let row = hbox(8);
            row.pack_start(&lbl("Bangumi 收藏分布", "caption"), false, false, 4);
            for (label, count) in &d.collection_counts {
                row.pack_start(&badge(&format!("{label} {count}"), "badge badge-src"), false, false, 0);
            }
            self.content.pack_start(&row, false, false, 0);
        }

        // 剧集列表
        let ep_card = vbox(8); ep_card.style_context().add_class("subcard");
        let eps_title = hbox(8);
        eps_title.pack_start(&lbl(&format!("剧集列表（共 {} 集）", bundle.episodes.len()), "h3"), false, false, 0);
        eps_title.pack_start(&spacer(), true, true, 0);
        eps_title.pack_start(&lbl("点击「看过」标记单集进度，自动计入收藏与观看进度", "dim"), false, false, 0);
        ep_card.pack_start(&eps_title, false, false, 0);
        if bundle.episodes.is_empty() {
            ep_card.pack_start(&lbl("暂无剧集数据", "muted"), false, false, 0);
        } else {
            let expanded = self.ui.borrow().detail_expanded_ep;
            let mut last_type = -99i64;
            for ep in &bundle.episodes {
                if ep.ep_type != last_type {
                    last_type = ep.ep_type;
                    let tl = lbl(ep_type_label(ep.ep_type), "caption");
                    tl.set_margin_top(4);
                    ep_card.pack_start(&tl, false, false, 0);
                }
                let watched = self.state.borrow().is_watched(d.id, ep.id);
                let row = hbox(8); row.style_context().add_class("row-card");
                let mark = btn(if watched { "✓ 已看" } else { "○ 看过" }, if watched { "btn-primary" } else { "btn-soft" });
                mark.set_size_request(74, -1);
                {
                    let a = self.clone(); let eid = ep.id; let did = d.id;
                    let meta = (title.clone(), d.name.clone(), d.cover.clone(), d.score, d.date.clone(), d.platform.clone(), d.total_eps);
                    mark.connect_clicked(move |_| {
                        {
                            let mut st = a.state.borrow_mut();
                            st.toggle_watched(did, eid, Some((&meta.0, &meta.1, &meta.2, meta.3, &meta.4, &meta.5, meta.6)));
                            st.save();
                        }
                        a.render();
                    });
                }
                row.pack_start(&mark, false, false, 0);
                let num = if ep.ep > 0.0 { format!("{:.0}", ep.ep) } else if ep.sort > 0.0 { format!("{:.0}", ep.sort) } else { "—".into() };
                let nl = lbl(&format!("#{num}"), "accent-label"); nl.set_size_request(42, -1);
                row.pack_start(&nl, false, false, 0);
                let names = if ep.name_cn.trim().is_empty() { ep.name.clone() } else if ep.name.trim().is_empty() || ep.name == ep.name_cn { ep.name_cn.clone() } else { format!("{} / {}", ep.name_cn, ep.name) };
                let tl = lbl(&if names.trim().is_empty() { "（未命名剧集）".to_string() } else { names.trim().to_string() }, "rss-title");
                tl.set_hexpand(true); tl.set_ellipsize(gtk::pango::EllipsizeMode::End);
                row.pack_start(&tl, true, true, 0);
                let mut extra = Vec::new();
                if !ep.airdate.is_empty() { extra.push(ep.airdate.clone()); }
                if !ep.duration.is_empty() { extra.push(ep.duration.clone()); }
                if !extra.is_empty() { row.pack_end(&lbl(&extra.join(" · "), "rss-meta"), false, false, 0); }
                if !ep.desc.trim().is_empty() || !ep.name.is_empty() {
                    let is_exp = expanded == Some(ep.id);
                    let eb = btn(if is_exp { "收起" } else { "简介" }, "btn-ghost");
                    let a = self.clone(); let eid = ep.id;
                    eb.connect_clicked(move |_| { let cur = a.ui.borrow().detail_expanded_ep; a.ui.borrow_mut().detail_expanded_ep = if cur == Some(eid) { None } else { Some(eid) }; a.render(); });
                    row.pack_end(&eb, false, false, 0);
                }
                ep_card.pack_start(&row, false, false, 0);
                if expanded == Some(ep.id) {
                    let detail_box = vbox(3);
                    detail_box.set_margin_start(90); detail_box.set_margin_bottom(4);
                    if !ep.name.is_empty() && ep.name != ep.name_cn { detail_box.pack_start(&lbl(&format!("原名：{}", ep.name), "caption"), false, false, 0); }
                    if !ep.desc.trim().is_empty() { let dl = lbl_selectable(&ep.desc.trim().replace("\\n", "\n"), "muted"); detail_box.pack_start(&dl, false, false, 0); }
                    if detail_box.children().is_empty() { detail_box.pack_start(&lbl("暂无更多简介", "muted"), false, false, 0); }
                    ep_card.pack_start(&detail_box, false, false, 0);
                }
            }
        }
        self.content.pack_start(&ep_card, false, false, 0);

        // 关联条目
        if !bundle.relations.is_empty() {
            let card = vbox(8); card.style_context().add_class("subcard");
            card.pack_start(&lbl(&format!("关联条目（{}）", bundle.relations.len()), "h3"), false, false, 0);
            let grid = gtk::Grid::new(); grid.set_column_spacing(10); grid.set_row_spacing(8); grid.set_column_homogeneous(true);
            for (i, r) in bundle.relations.iter().enumerate() {
                let row = hbox(8);
                let cbtn = flat_click(&self.cover_image(&r.cover, 42, 58), { let a = self.clone(); let id = r.id; move || a.open_detail(id) });
                row.pack_start(&cbtn, false, false, 0);
                let vb = vbox(2); vb.set_hexpand(true);
                let tbtn = flat_click(&lbl(&display_title(&r.name, &r.name_cn), "rss-title"), { let a = self.clone(); let id = r.id; move || a.open_detail(id) });
                tbtn.set_halign(gtk::Align::Start);
                vb.pack_start(&tbtn, false, false, 0);
                vb.pack_start(&lbl(&format!("{} · 条目标识 {}", r.relation, r.id), "caption"), false, false, 0);
                row.pack_start(&vb, true, true, 0);
                let cell = hbox(0); cell.style_context().add_class("row-card"); cell.pack_start(&row, true, true, 0);
                grid.attach(&cell, (i % 2) as i32, (i / 2) as i32, 1, 1);
            }
            card.pack_start(&grid, false, false, 0);
            self.content.pack_start(&card, false, false, 0);
        }
        // 角色
        if !bundle.characters.is_empty() {
            let card = vbox(8); card.style_context().add_class("subcard");
            card.pack_start(&lbl(&format!("角色与声优（{}）", bundle.characters.len()), "h3"), false, false, 0);
            let grid = gtk::Grid::new(); grid.set_column_spacing(10); grid.set_row_spacing(6); grid.set_column_homogeneous(true);
            for (i, c) in bundle.characters.iter().take(12).enumerate() {
                let row = hbox(8);
                row.pack_start(&self.cover_image(&c.cover, 40, 40), false, false, 0);
                let vb = vbox(1); vb.set_hexpand(true);
                let n = lbl(&format!("{} · {}", c.name, c.relation), "rss-title"); n.set_ellipsize(gtk::pango::EllipsizeMode::End);
                vb.pack_start(&n, false, false, 0);
                vb.pack_start(&lbl(&if c.actors.is_empty() { "声优未知".into() } else { c.actors.clone() }, "caption"), false, false, 0);
                row.pack_start(&vb, true, true, 0);
                grid.attach(&row, (i % 2) as i32, (i / 2) as i32, 1, 1);
            }
            card.pack_start(&grid, false, false, 0);
            self.content.pack_start(&card, false, false, 0);
        }
    }
}

fn ep_type_label(t: i64) -> &'static str {
    match t { 0 => "本篇", 1 => "特别篇", 2 => "OP / 片头曲", 3 => "ED / 片尾曲", 4 => "预告 / 广告", 5 => "其他", 6 => "主题曲", _ => "剧集" }
}