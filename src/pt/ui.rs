//! 主窗口组装、事件循环分发与各类对话框
use crate::pt::adapters;
use crate::pt::app::*;
use crate::pt::backup;
use crate::pt::cookiecloud;
use crate::pt::downloader;
use crate::pt::model::*;
use crate::pt::sites;
use crate::pt::store;
use crate::pt::theme;
use gtk::prelude::*;
use std::cell::RefCell;
use std::collections::HashSet;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

// ═══════════════════════ 小工具 ═══════════════════════
pub fn lbl(text: &str, classes: &[&str]) -> gtk::Label { let l = gtk::Label::new(Some(text)); for c in classes { l.style_context().add_class(c); } l.set_xalign(0.0); l }
pub fn wrap_label(text: &str, classes: &[&str], width_chars: i32) -> gtk::Label { let l = lbl(text, classes); l.set_line_wrap(true); l.set_line_wrap_mode(gtk::pango::WrapMode::WordChar); l.set_max_width_chars(width_chars); l }
pub fn clear_box(b: &gtk::Box) { let mut c = b.children(); for w in c.drain(..) { unsafe { w.destroy(); } } }
fn add_class(w: &impl IsA<gtk::Widget>, c: &str) { w.style_context().add_class(c); }
pub fn btn_with(text: &str, classes: &[&str]) -> gtk::Button { let b = gtk::Button::with_label(text); for c in classes { b.style_context().add_class(c); } b }
pub fn sep_h() -> gtk::Box { let b = gtk::Box::new(gtk::Orientation::Vertical, 0); b.style_context().add_class("sep"); b.set_size_request(-1, 1); b }

// ═══════════════════════ 启动 ═══════════════════════
pub fn open_window(gtk_app: &gtk::Application) {
    if APP.with(|c| c.borrow().is_some()) { if let Some(w) = APP.with(|c| c.borrow().as_ref().map(|a| a.borrow().ui_window())) { w.present(); } return; }
    build_main(gtk_app);
}

#[allow(dead_code)]
pub fn run_app() {
    let app = gtk::Application::new(Some("io.github.mcajun87.ptmate"), gtk::gio::ApplicationFlags::empty());
    app.connect_activate(|app| {
        if APP.with(|c| c.borrow().is_some()) { if let Some(w) = APP.with(|c| c.borrow().as_ref().map(|a| a.borrow().ui_window())) { w.present(); } return; }
        build_main(app);
    });
    app.run();
}

trait UiWindow { fn ui_window(&self) -> gtk::ApplicationWindow; }
impl UiWindow for App { fn ui_window(&self) -> gtk::ApplicationWindow { self.window.clone() } }

fn header_logo(size: i32) -> gtk::Image {
    let p = sites::assets_dir().join("logo.png");
    if let Ok(pb) = gdk_pixbuf::Pixbuf::from_file_at_scale(&p, size, size, true) { gtk::Image::from_pixbuf(Some(&pb)) } else { gtk::Image::from_icon_name(Some("network-workgroup"), gtk::IconSize::LargeToolbar) }
}

pub fn build_main(gtk_app: &gtk::Application) {
    let state = store::load();
    let th = effective_theme(&state);
    let css_provider = gtk::CssProvider::new();
    if let Err(e) = css_provider.load_from_data(theme::build_css(th).as_bytes()) { eprintln!("CSS load error: {:?}", e); }
    if let Some(screen) = gtk::gdk::Screen::default() { gtk::StyleContext::add_provider_for_screen(&screen, &css_provider, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION); }

    let window = gtk::ApplicationWindow::new(gtk_app);
    window.set_title("PT Mate · PT伴侣");
    window.set_default_size(1340, 880);
    window.set_size_request(1080, 700);
    let _ = window.set_icon_from_file(sites::assets_dir().join("app-icon.png"));

    // ── 顶部栏 ──
    let header = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    header.style_context().add_class("header");
    header.set_size_request(-1, 88);
    let hwrap = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    hwrap.set_margin_start(20); hwrap.set_margin_end(20); hwrap.set_margin_top(12); hwrap.set_margin_bottom(14);
    let brand = gtk::Box::new(gtk::Orientation::Horizontal, 8); brand.set_valign(gtk::Align::Center);
    brand.pack_start(&header_logo(52), false, false, 0);
    let btext = gtk::Box::new(gtk::Orientation::Vertical, 0); btext.set_valign(gtk::Align::Center);
    let header_title = lbl("PT Mate", &["logo-title"]); let bsub = lbl("PT伴侣 · Linux 原生版", &["tiny", "dim"]); btext.pack_start(&header_title, false, false, 0); btext.pack_start(&bsub, false, false, 0);
    brand.pack_start(&btext, false, false, 0);
    hwrap.pack_start(&brand, false, false, 0);
    let site_btn = btn_with("站点 ▾", &["header-btn"]); site_btn.set_valign(gtk::Align::Center); site_btn.set_tooltip_text(Some("切换当前站点")); hwrap.pack_start(&site_btn, false, false, 0);
    let search_entry = gtk::Entry::new(); search_entry.set_placeholder_text(Some("搜索资源…")); search_entry.set_valign(gtk::Align::Center); search_entry.set_hexpand(true); search_entry.set_max_width_chars(48); search_entry.set_width_chars(34); hwrap.pack_start(&search_entry, true, true, 0);
    let sort_btn = btn_with("☰ 排序", &["orange-pill"]); sort_btn.set_valign(gtk::Align::Center); hwrap.pack_start(&sort_btn, false, false, 0);
    let stats_box = gtk::Box::new(gtk::Orientation::Vertical, 1); stats_box.set_valign(gtk::Align::Center); stats_box.set_margin_start(8);
    let stats_up = lbl("↑ 0 B/s", &["mid"]); let stats_down = lbl("↓ 0 B/s", &["mid"]); let stats_free = lbl("剩余空间 --", &["small", "dim"]);
    stats_up.style_context().add_class("stat-up"); stats_down.style_context().add_class("stat-down");
    stats_box.pack_start(&stats_up, false, false, 0); stats_box.pack_start(&stats_down, false, false, 0); stats_box.pack_start(&stats_free, false, false, 0);
    hwrap.pack_start(&stats_box, false, false, 0);
    header.pack_start(&hwrap, true, true, 0);

    // ── 主体 ──
    let body = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    let sidebar = gtk::Box::new(gtk::Orientation::Vertical, 4);
    sidebar.style_context().add_class("sidebar"); sidebar.set_size_request(206, -1); sidebar.set_margin_start(16); sidebar.set_margin_top(14); sidebar.set_margin_bottom(14); sidebar.set_valign(gtk::Align::Fill);
    let sidebar_profile = gtk::Box::new(gtk::Orientation::Vertical, 3);
    body.pack_start(&sidebar, false, false, 0);
    let scroll = gtk::ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
    scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic); scroll.set_hexpand(true); scroll.set_vexpand(true); scroll.set_shadow_type(gtk::ShadowType::None);
    let content = gtk::Box::new(gtk::Orientation::Vertical, 12); content.set_margin_start(16); content.set_margin_end(18); content.set_margin_top(14); content.set_margin_bottom(18);
    scroll.add(&content);
    body.pack_start(&scroll, true, true, 0);

    let toast_label = lbl("", &["toast"]); toast_label.set_halign(gtk::Align::Center);
    let toast = gtk::Revealer::new(); toast.set_transition_type(gtk::RevealerTransitionType::SlideUp); toast.set_transition_duration(180); toast.set_reveal_child(false);
    let _ = &toast;
    toast.set_halign(gtk::Align::Center); toast.set_valign(gtk::Align::End); toast.set_margin_bottom(18);
    toast.add(&toast_label);
    toast_label.style_context().add_class("popup-message");

    let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
    root.pack_start(&header, false, false, 0);
    root.pack_start(&body, true, true, 0);
    root.pack_start(&toast, false, false, 0);
    window.add(&root);

    let (tx, rx) = glib::MainContext::channel::<BgEvent>(glib::Priority::default());
    BG_TX.with(|c| { *c.borrow_mut() = Some(tx.clone()); });
    let (http_tx, http_rx) = std::sync::mpsc::channel::<(String, BgEvent)>();
    let _ = http_rx; let _ = &http_tx; // 预留的本地回环通道

    let toast_init = toast.clone();
    let app_struct = App {
        theme: th, state, page: Page::Home, prev_page: Page::Home, settings_tab: SettingsTab::Appearance,
        window: window.clone(), root, header: header.clone(), header_title, site_btn: site_btn.clone(), search_entry: search_entry.clone(), sort_btn: sort_btn.clone(),
        stats_up, stats_down, stats_free, body, sidebar, sidebar_profile, nav_buttons: vec![], scroll, content, toast, toast_label, css_provider,
        last_toast_token: 0,
        home_keyword: String::new(), home_category: None, home_only_fav: false, home_sort: SortKey::Default, home_page: 1, home_result: None, home_loading: false, home_error: String::new(), home_gen: 0, home_param_error: String::new(), home_selected_tags: HashSet::new(), home_scroll_top: false,
        agg_keyword: String::new(), agg_config_idx: 0, agg_loading: false, agg_gen: 0, agg_items: vec![], agg_expected: 0,
        detail_item: None, detail_desc: String::new(), detail_loading: false, detail_error: String::new(), detail_gen: 0,
        dl_tasks: vec![], dl_server: ServerState::default(), dl_error: String::new(), dl_loading: false, dl_gen: 0, dl_selected: String::new(), dl_last_refresh: None,
        detail_fav_busy: false, cover_pending: HashSet::new(), profiles_loading: HashSet::new(), cookie_plan: None, webdav_backups: vec![],
        http_tx, http_rx, auto_sync_attempt: None,
    };
    let rc = Rc::new(RefCell::new(app_struct));
    APP.with(|c| { *c.borrow_mut() = Some(rc.clone()); });

    // 导航按钮
    {
        let mut a = rc.borrow_mut();
        for p in Page::all() {
            let b = gtk::Button::new();
            let l = gtk::Label::new(Some(&format!("{}  {}", p.icon(), p.title()))); l.set_xalign(0.0);
            b.add(&l); b.style_context().add_class("nav-btn"); b.set_tooltip_text(Some(p.title()));
            let rcc = rc.clone();
            b.connect_clicked(move |_| { let mut a = rcc.borrow_mut(); a.navigate(p); });
            a.sidebar.pack_start(&b, false, false, 0);
            a.nav_buttons.push((p, b, l));
        }
        let sp = gtk::Box::new(gtk::Orientation::Vertical, 0); sp.set_vexpand(true); a.sidebar.pack_start(&sp, true, true, 0);
        a.sidebar_profile.set_margin_top(10); a.sidebar.pack_end(&a.sidebar_profile, false, false, 0);
    }

    // 顶部交互
    {
        let rcc = rc.clone();
        search_entry.connect_activate(move |e| {
            let _ = e; let mut a = rcc.borrow_mut();
            if a.page == Page::Aggregate { a.search_aggregate(); }
            else { if a.page != Page::Home { a.page = Page::Home; a.home_page = 1; a.render_sidebar(); } a.home_page = 1; a.search_home(); }
        });
        let rcc = rc.clone();
        sort_btn.connect_clicked(move |_| { let mut a = rcc.borrow_mut(); a.home_sort = a.home_sort.next(); let sl = a.home_sort.label().to_string(); a.toast(&format!("排序方式：{}", sl)); a.render_header(); if a.page == Page::Home { a.render_content(); } });
        let rcc = rc.clone();
        site_btn.connect_clicked(move |_| { let mut a = rcc.borrow_mut(); a.show_site_popover(); });
    }
    // 后台事件
    let rcc = rc.clone();
    rx.attach(None, move |ev| { if let Ok(mut a) = rcc.try_borrow_mut() { a.handle_event(ev); } glib::ControlFlow::Continue });
    // 窗口关闭保存
    { let rcc = rc.clone(); window.connect_delete_event(move |_, _| { if let Ok(a) = rcc.try_borrow() { a.persist(); } glib::Propagation::Proceed }); }

    // 首次渲染
    {
        let mut a = rc.borrow_mut();
        a.render_all();
        a.update_header();
    }
    window.show_all();
    toast_init.set_reveal_child(false);

    // 周期任务
    let rcc = rc.clone();
    glib::timeout_add_local(Duration::from_secs(3), move || { if let Ok(mut a) = rcc.try_borrow_mut() { a.handle_tick(); } glib::ControlFlow::Continue });

    // 启动后的延迟自动动作
    let rcc = rc.clone();
    glib::timeout_add_local_once(Duration::from_millis(350), move || {
        let mut a = rcc.borrow_mut();
        if let Some(s) = a.active_site_owned() {
            if !s.cred().trim().is_empty() || s.site_type == SiteType::Unit3D { a.refresh_profile(&s.id.clone(), true); }
            if !s.cred().trim().is_empty() && !a.state.prefs.auto_load_images { /* 不自动搜索 */ }
            if !s.cred().trim().is_empty() { a.search_home(); }
        }
        if a.selected_downloader().is_some() { a.refresh_downloads(); }
    });
}

impl App {
    pub fn handle_tick(&mut self) {
        if self.page == Page::Downloads && !self.dl_loading {
            let due = self.dl_last_refresh.map(|t| t.elapsed() > Duration::from_millis(2600)).unwrap_or(true);
            if due { self.refresh_downloads(); }
        }
        // Cookie Cloud 自动同步
        let cc = &self.state.cookie_cloud;
        if cc.auto_sync && cc.is_configured() && self.cookie_plan.is_none() {
            let due = match chrono::NaiveDateTime::parse_from_str(&cc.last_sync_at, "%Y-%m-%d %H:%M:%S") {
                Ok(dt) => chrono::Local::now().naive_local().signed_duration_since(dt).num_minutes() >= cc.sync_interval_minutes.max(1) as i64,
                Err(_) => cc.last_sync_at.is_empty(),
            };
            let attempt_ok = self.auto_sync_attempt.map(|t| t.elapsed() > Duration::from_secs(600)).unwrap_or(true);
            if due && attempt_ok { self.auto_sync_attempt = Some(Instant::now()); self.start_cookie_sync(false); }
        }
    }

    pub fn update_header(&mut self) {
        let up = downloader::speed_text(self.dl_server.up_speed); let down = downloader::speed_text(self.dl_server.dl_speed);
        self.stats_up.set_text(&format!("↑ {}", up)); self.stats_down.set_text(&format!("↓ {}", down));
        let free = if self.dl_server.free_space > 0 { fmt_bytes(self.dl_server.free_space) } else { "--".into() };
        self.stats_free.set_text(&format!("剩余空间 {}", free));
        let site_name = self.active_site_owned().map(|s| s.name).unwrap_or_else(|| "未选择站点".into());
        self.site_btn.set_label(&format!("{} ▾", site_name));
        self.sort_btn.set_label(&format!("☰ {}", self.home_sort.label()));
        let ph = match self.page {
            Page::Aggregate => "聚合搜索全部已启用站点…".to_string(),
            Page::Home | Page::Detail => format!("搜索 {} 的资源（按回车）…", site_name),
            _ => "搜索资源（按回车回到首页搜索）…".to_string(),
        };
        self.search_entry.set_placeholder_text(Some(&ph));
    }

    pub fn handle_event(&mut self, ev: BgEvent) {
        match ev {
            BgEvent::Toast { message, kind } => self.show_toast(&message, kind),
            BgEvent::SearchDone { gen, site_id, result } => {
                if gen != self.home_gen || site_id != self.state.active_site_id { return; }
                self.home_loading = false;
                match result {
                    Ok(r) => {
                        self.home_error.clear();
                        for it in &r.items { if !it.cover.is_empty() { let c = it.cover.clone(); self.ensure_cover(&c); } }
                        let covers: Vec<String> = r.items.iter().map(|i| i.cover.clone()).filter(|c| !c.is_empty()).collect();
                        self.home_result = Some(r);
                        for c in covers { self.ensure_cover(&c); }
                    }
                    Err(e) => { self.home_result = None; self.home_error = e; }
                }
                if self.page == Page::Home { self.render_content(); }
            }
            BgEvent::AggSiteDone { gen, site_id, site_name, result } => {
                if gen != self.agg_gen { return; }
                if let Ok(r) = &result { for it in r.items.clone() { let c = it.cover.clone(); if !c.is_empty() { self.ensure_cover(&c); } } }
                self.agg_items.push((site_id, site_name, result));
                if self.agg_items.len() >= self.agg_expected { self.agg_loading = false; }
                if self.page == Page::Aggregate { self.render_content(); }
            }
            BgEvent::ProfileDone { site_id, result } => {
                self.profiles_loading.remove(&site_id);
                match result {
                    Ok(p) => {
                        let pk = p.pass_key.clone(); let uid = p.user_id.clone(); let ak = p.auth_key.clone();
                        self.state.profiles.insert(site_id.clone(), p);
                        self.state.health.insert(site_id.clone(), HealthStatus { status: "healthy".into(), latency_ms: 0, checked_at: now_str(), message: "正常".into() });
                        if let Some(s) = self.state.sites.iter_mut().find(|s| s.id == site_id) {
                            if !uid.is_empty() && s.user_id.is_empty() { s.user_id = uid; }
                            if !pk.is_empty() && s.pass_key.is_empty() { s.pass_key = pk; }
                            if !ak.is_empty() && s.auth_key.is_empty() { s.auth_key = ak; }
                        }
                    }
                    Err(e) => { self.state.health.insert(site_id.clone(), HealthStatus { status: "error".into(), latency_ms: 0, checked_at: now_str(), message: e.clone() }); if self.page == Page::Sites || site_id == self.state.active_site_id { self.show_toast(&format!("资料刷新失败：{}", e.chars().take(120).collect::<String>()), 2); } }
                }
                self.persist();
                self.render_sidebar();
                if self.page == Page::Home || self.page == Page::Sites || self.page == Page::Detail { self.render_content(); }
            }
            BgEvent::DetailDone { gen, result } => {
                if gen != self.detail_gen { return; }
                self.detail_loading = false;
                match result { Ok(s) => { self.detail_desc = s; self.detail_error.clear(); } Err(e) => { self.detail_error = e; } }
                if self.page == Page::Detail { self.render_content(); }
            }
            BgEvent::FavDone { site_id, id, make } => {
                let mut upd = |items: &mut Vec<TorrentItem>| { for it in items.iter_mut() { if it.id == id && it.site_id == site_id { it.collection = make; } } };
                if let Some(r) = self.home_result.as_mut() { upd(&mut r.items); }
                for (_, _, r) in self.agg_items.iter_mut() { if let Ok(r) = r { upd(&mut r.items); } }
                if let Some(d) = self.detail_item.as_mut() { if d.id == id && d.site_id == site_id { d.collection = make; } }
                if self.page == Page::Home || self.page == Page::Detail || self.page == Page::Aggregate { self.render_content(); }
            }
            BgEvent::AddDone { result } => {
                match result { Ok(m) => self.show_toast(&format!("已提交下载：{}", m), 1), Err(e) => self.show_toast(&format!("下载失败：{}", e), 2) }
                if self.page == Page::Downloads { self.refresh_downloads(); }
            }
            BgEvent::DlSnapshot { gen, result } => {
                if gen != self.dl_gen { return; }
                self.dl_loading = false;
                match result {
                    Ok(s) => { self.dl_tasks = s.tasks; self.dl_server = s.server; self.dl_error.clear(); }
                    Err(e) => { self.dl_error = e; if self.dl_tasks.is_empty() { self.dl_server = ServerState::default(); } }
                }
                self.update_header();
                if self.page == Page::Downloads { self.render_content(); }
            }
            BgEvent::CoverReady { url } => {
                self.cover_pending.remove(&url);
                if self.page == Page::Home || self.page == Page::Aggregate || self.page == Page::Detail { self.render_content(); }
            }
            BgEvent::CookiePreview { result } => {
                match result {
                    Ok(plan) => { self.cookie_plan = Some(plan); self.show_cookie_preview_dialog(); }
                    Err(e) => self.show_toast(&format!("Cookie Cloud 同步失败：{}", e), 2),
                }
            }
            BgEvent::CookieSyncDone { result } => {
                match result {
                    Ok((plan, updated, added)) => {
                        let summary = cookiecloud::format_summary(&plan, updated, added);
                        self.state.cookie_cloud.last_sync_at = now_str(); self.state.cookie_cloud.last_sync_summary = summary.clone();
                        self.persist();
                        self.show_toast(&format!("Cookie Cloud：{}", summary), 1);
                        self.render_all();
                    }
                    Err(e) => self.show_toast(&format!("Cookie Cloud 同步失败：{}", e), 2),
                }
            }
            BgEvent::BackupDone { message, ok, new_state } => {
                let mut restored = false;
                if let Some(ns) = new_state { self.state = *ns; restored = true; self.theme = effective_theme(&self.state); self.persist(); self.prev_page = Page::Home; self.page = Page::Home; self.home_result = None; self.home_page = 1; self.home_error.clear(); self.render_all(); }
                self.show_toast(&message, if ok { 1 } else { 2 });
                if restored { let has = self.active_site_owned().map(|s| !s.cred().trim().is_empty()).unwrap_or(false); if has { self.refresh_profile(&self.state.active_site_id.clone(), true); self.search_home(); } }
                else if ok && self.page == Page::Settings { self.render_content(); }
            }
            BgEvent::TestDone { label, result } => {
                match result { Ok(m) => self.show_toast(&format!("{}：连接成功 {}", label, m), 1), Err(e) => self.show_toast(&format!("{}：{}", label, e), 2) }
            }
            BgEvent::Tick => { if self.page == Page::Downloads { self.refresh_downloads(); } }
        }
    }

    // ═══════════════════════ 站点切换 ═══════════════════════
    pub fn show_site_popover(&mut self) {
        let pop = gtk::Popover::new(Some(&self.site_btn));
        let vb = gtk::Box::new(gtk::Orientation::Vertical, 4); vb.set_margin_start(10); vb.set_margin_end(10); vb.set_margin_top(10); vb.set_margin_bottom(10);
        vb.pack_start(&lbl("切换站点", &["h3"]), false, false, 0);
        let sw = gtk::ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE); sw.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic); sw.set_min_content_width(260); sw.set_max_content_height(380); sw.set_propagate_natural_height(true);
        let list = gtk::Box::new(gtk::Orientation::Vertical, 3);
        let mut sites = self.state.sites.clone(); sites.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        for s in sites {
            let has_cred = !s.cred().trim().is_empty() || s.site_type == SiteType::Unit3D;
            let mark = if s.id == self.state.active_site_id { "● " } else { "" };
            let text = format!("{}{}  ·  {}{}", mark, s.name, s.site_type.as_str(), if has_cred { "" } else { "（未配置）" });
            let b = btn_with(&text, &["pop-btn"]); b.set_halign(gtk::Align::Fill);
            let id = s.id.clone(); let pop2 = pop.clone();
            b.connect_clicked(move |_| { pop2.popdown(); with_app(|a| { if a.state.active_site_id != id { a.state.active_site_id = id.clone(); a.home_category = None; a.home_page = 1; a.home_result = None; a.home_error.clear(); a.home_gen += 1; a.home_selected_tags.clear(); a.persist(); a.navigate(Page::Home); a.search_home(); } }); });
            list.pack_start(&b, false, false, 0);
        }
        sw.add(&list); vb.pack_start(&sw, true, true, 0);
        pop.add(&vb); vb.show_all(); pop.popup();
    }

    // ═══════════════════════ Cookie Cloud 对话框 ═══════════════════════
    pub fn start_cookie_preview(&mut self) {
        self.persist();
        let prefs = self.state.prefs.clone(); let cc = self.state.cookie_cloud.clone(); let state = self.state.clone();
        spawn_worker(move || {
            let res = (|| { let cookies = cookiecloud::fetch_remote(&prefs, &cc)?; let presets = sites::load_presets(); Ok(cookiecloud::build_plan(&state, &cookies, &presets)) })();
            BgEvent::CookiePreview { result: res }
        });
        self.show_toast("正在从 Cookie Cloud 拉取并解密…", 1);
    }
    pub fn start_cookie_sync(&mut self, direct: bool) {
        self.persist();
        let prefs = self.state.prefs.clone(); let cc = self.state.cookie_cloud.clone(); let state = self.state.clone();
        spawn_worker(move || {
            let res = (|| { let cookies = cookiecloud::fetch_remote(&prefs, &cc)?; let presets = sites::load_presets(); let plan = cookiecloud::build_plan(&state, &cookies, &presets); let mut st2 = state.clone(); let (u, a) = cookiecloud::apply_plan(&mut st2, &plan); Ok((plan, u, a, st2)) })();
            match res {
                Ok((plan, u, a, _st2)) => BgEvent::CookieSyncDone { result: Ok((plan, u, a)) },
                Err(e) => BgEvent::CookieSyncDone { result: Err(e) },
            }
        });
        let _ = direct;
    }

    pub fn show_cookie_preview_dialog(&mut self) {
        let plan = match self.cookie_plan.clone() { Some(p) => p, None => return };
        let dlg = gtk::Dialog::with_buttons(Some("Cookie Cloud 同步预览"), Some(&self.window), gtk::DialogFlags::MODAL | gtk::DialogFlags::DESTROY_WITH_PARENT, &[("取消", gtk::ResponseType::Cancel), ("应用同步", gtk::ResponseType::Accept)]);
        dlg.set_default_size(620, 520);
        let area = dlg.content_area(); area.set_spacing(8); area.set_margin_start(16); area.set_margin_end(16); area.set_margin_top(12); area.set_margin_bottom(12);
        let total = plan.candidates.len();
        area.pack_start(&lbl(&format!("共发现 {} 个候选 Cookie（可更新 {} · 可新增预设 {} · 未知域名 {}）", total, plan.count(&cookiecloud::CandidateKind::UpdateExisting), plan.count(&cookiecloud::CandidateKind::AddPreset), plan.count(&cookiecloud::CandidateKind::Unknown)), &["h3"]), false, false, 0);
        area.pack_start(&lbl("可更新：将覆盖已有站点的 Cookie 并刷新 uid / passkey / authkey；可新增预设：按内置站点预设添加；未知域名仅列出不处理。", &["small", "dim"]), false, false, 0);
        let sw = gtk::ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE); sw.set_vexpand(true);
        let list = gtk::Box::new(gtk::Orientation::Vertical, 4);
        for c in &plan.candidates {
            let (tag, cls) = match c.kind { cookiecloud::CandidateKind::UpdateExisting => ("更新已有", "chip-green"), cookiecloud::CandidateKind::AddPreset => ("新增预设", "chip-yellow"), cookiecloud::CandidateKind::Unknown => ("未知域名", "chip-plain") };
            let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
            let l1 = lbl(tag, &["chip", cls]); row.pack_start(&l1, false, false, 0);
            let l2 = lbl(&format!("{}  ·  {}", c.site_name, c.host), &["mid"]); l2.set_ellipsize(gtk::pango::EllipsizeMode::End); l2.set_hexpand(true); row.pack_start(&l2, true, true, 0);
            let l3 = lbl(&format!("Cookie {} 字符", c.cookie.len()), &["small", "dim"]); row.pack_start(&l3, false, false, 0);
            list.pack_start(&row, false, false, 0);
        }
        sw.add(&list); area.pack_start(&sw, true, true, 0);
        dlg.show_all();
        let resp = dlg.run();
        unsafe { dlg.destroy(); }
        if resp == gtk::ResponseType::Accept {
            let mut updated = 0; let mut added = 0;
            let (u, a) = cookiecloud::apply_plan(&mut self.state, &plan); updated += u; added += a;
            let summary = cookiecloud::format_summary(&plan, updated, added);
            self.state.cookie_cloud.last_sync_at = now_str(); self.state.cookie_cloud.last_sync_summary = summary.clone();
            self.persist(); self.show_toast(&summary, 1); self.render_all();
        }
        self.cookie_plan = None;
    }

    // ═══════════════════════ 种子下载对话框 ═══════════════════════
    pub fn show_download_dialog(&mut self, item: TorrentItem) {
        if self.state.downloaders.is_empty() {
            let ns = self.confirm_dialog("尚未配置下载器", "还没有添加 qBittorrent / Transmission / ruTorrent 下载器。\n是否现在前往「设置 → 下载器」添加？", "前往添加");
            if ns { self.page = Page::Settings; self.settings_tab = SettingsTab::Downloaders; self.render_all(); }
            return;
        }
        let dlg = gtk::Dialog::with_buttons(Some("下载种子"), Some(&self.window), gtk::DialogFlags::MODAL | gtk::DialogFlags::DESTROY_WITH_PARENT, &[("取消", gtk::ResponseType::Cancel), ("开始下载", gtk::ResponseType::Accept)]);
        dlg.set_default_size(560, 380);
        let area = dlg.content_area(); area.set_spacing(8); area.set_margin_start(16); area.set_margin_end(16); area.set_margin_top(12); area.set_margin_bottom(12);
        area.pack_start(&wrap_label(&item.name, &["h3"], 56), false, false, 0);
        area.pack_start(&lbl(&format!("{} · {} · {}", item.site_name, item.size_text(), if item.discount.display().is_empty() { "普通".into() } else { item.discount.display().to_string() }), &["small", "dim"]), false, false, 0);
        let grid = gtk::Grid::new(); grid.set_row_spacing(8); grid.set_column_spacing(10); grid.set_hexpand(true);
        let combo = gtk::ComboBoxText::new();
        for d in &self.state.downloaders { combo.append(Some(&d.id), &format!("{}（{} · {}:{}）", d.name, d.kind.display(), d.host(), d.port())); }
        if let Some(d) = self.selected_downloader() { combo.set_active_id(Some(&d.id)); } else { combo.set_active(Some(0)); }
        grid.attach(&lbl("下载器", &["small", "dim"]), 0, 0, 1, 1); grid.attach(&combo, 1, 0, 1, 1);
        let save_entry = gtk::Entry::new(); save_entry.set_text(&self.state.prefs.default_save_path); save_entry.set_placeholder_text(Some("留空使用下载器默认保存路径")); grid.attach(&lbl("保存路径", &["small", "dim"]), 0, 1, 1, 1); grid.attach(&save_entry, 1, 1, 1, 1);
        let cat_entry = gtk::Entry::new(); cat_entry.set_text(&self.state.prefs.default_category); cat_entry.set_placeholder_text(Some("分类（qBittorrent category / Transmission label）")); grid.attach(&lbl("分类", &["small", "dim"]), 0, 2, 1, 1); grid.attach(&cat_entry, 1, 2, 1, 1);
        let tags_entry = gtk::Entry::new(); tags_entry.set_text(&self.state.prefs.default_tags); tags_entry.set_placeholder_text(Some("标签，逗号分隔")); grid.attach(&lbl("标签", &["small", "dim"]), 0, 3, 1, 1); grid.attach(&tags_entry, 1, 3, 1, 1);
        let paused = gtk::CheckButton::with_label("添加后暂停（不自动开始下载）"); paused.set_active(self.state.prefs.default_start_paused); grid.attach(&paused, 1, 4, 1, 1);
        area.pack_start(&grid, false, false, 4);
        let mut extra_tags = Vec::new();
        if item.discount != DiscountType::Normal { extra_tags.push(format!("discount={}", item.discount.code())); }
        area.pack_start(&lbl(&format!("将自动附加 {} 个标签（站点/优惠）", extra_tags.len() + usize::from(self.state.prefs.auto_add_site_tag)), &["tiny", "dim"]), false, false, 0);
        dlg.show_all();
        let resp = dlg.run();
        let dl_id = combo.active_id().map(|s| s.to_string()).unwrap_or_default();
        let save_path = save_entry.text().trim().to_string(); let category = cat_entry.text().trim().to_string(); let tags_raw = tags_entry.text().to_string(); let start_paused = paused.is_active();
        unsafe { dlg.destroy(); }
        if resp != gtk::ResponseType::Accept { return; }
        let dl = match self.state.downloaders.iter().find(|d| d.id == dl_id).cloned().or_else(|| self.selected_downloader()) { Some(d) => d, None => { self.toast("未找到下载器"); return; } };
        let mut tags: Vec<String> = tags_raw.split(|c| c == ',' || c == '，').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
        for t in extra_tags { if !tags.contains(&t) { tags.push(t); } }
        if self.state.prefs.auto_add_site_tag && !item.site_name.is_empty() && !tags.contains(&item.site_name) { tags.push(item.site_name.clone()); }
        if dl.kind == DownloaderType::Rutorrent { /* ruTorrent 仅支持 custom1 分类标签 */ if tags.len() > 1 { tags.truncate(1); } }
        let params = AddTaskParams { url: item.download_url.clone(), save_path: if save_path.is_empty() { None } else { Some(save_path) }, category: if category.is_empty() { None } else { Some(category) }, tags, start_paused };
        self.show_toast("正在解析下载链接并提交到下载器…", 1);
        self.download_item(item, params, dl);
    }

    pub fn confirm_dialog(&self, title: &str, msg: &str, ok_label: &str) -> bool {
        let dlg = gtk::Dialog::with_buttons(Some(title), Some(&self.window), gtk::DialogFlags::MODAL | gtk::DialogFlags::DESTROY_WITH_PARENT, &[("取消", gtk::ResponseType::Cancel), (ok_label, gtk::ResponseType::Accept)]);
        let area = dlg.content_area(); area.set_spacing(10); area.set_margin_start(18); area.set_margin_end(18); area.set_margin_top(16); area.set_margin_bottom(14);
        area.pack_start(&wrap_label(msg, &["mid"], 46), true, true, 0);
        dlg.show_all(); let r = dlg.run(); unsafe { dlg.destroy(); }
        r == gtk::ResponseType::Accept
    }

    // ═══════════════════════ 站点编辑对话框 ═══════════════════════
    pub fn show_site_dialog(&mut self, existing: Option<SiteConfig>) {
        let is_new = existing.is_none();
        let cur = existing.clone().unwrap_or_else(|| SiteConfig { id: format!("custom-{:06x}", rand::random::<u32>() & 0xffffff), name: String::new(), base_url: "https://".into(), api_key: String::new(), pass_key: String::new(), auth_key: String::new(), cookie: String::new(), user_id: String::new(), site_type: SiteType::NexusPHPWeb, is_active: true, search_categories: vec![], features: FeatureFlags { support_member_profile: true, torrent_search: true, torrent_detail: true, download: true, favorites: false, category_search: true, advanced_search: false, native_detail: true, download_history: false }, template_id: "NexusPHPWeb".into(), site_color: String::new(), operation_interval_ms: 500, info_finder: None, request: None, discount_mapping: Default::default(), tag_mapping: Default::default(), icon: String::new(), username: String::new() });
        let dlg = gtk::Dialog::with_buttons(Some(if is_new { "添加站点" } else { "编辑站点" }), Some(&self.window), gtk::DialogFlags::MODAL | gtk::DialogFlags::DESTROY_WITH_PARENT, &[("取消", gtk::ResponseType::Cancel), ("测试连接", gtk::ResponseType::Apply), ("保存", gtk::ResponseType::Accept)]);
        dlg.set_default_size(620, 520);
        let area = dlg.content_area(); area.set_spacing(8); area.set_margin_start(16); area.set_margin_end(16); area.set_margin_top(12); area.set_margin_bottom(12);
        let grid = gtk::Grid::new(); grid.set_row_spacing(8); grid.set_column_spacing(10); grid.set_hexpand(true);
        let name_e = gtk::Entry::new(); name_e.set_text(&cur.name); name_e.set_placeholder_text(Some("例如 M-Team / 我的站点"));
        let url_e = gtk::Entry::new(); url_e.set_text(&cur.base_url); url_e.set_placeholder_text(Some("https://example.com/"));
        let type_combo = gtk::ComboBoxText::new(); for t in SiteType::all_names() { type_combo.append(Some(t), t); } type_combo.set_active_id(Some(cur.site_type.as_str()));
        let cred_label = lbl(cur.site_type.credential_label(), &["small", "dim"]); let cred_label_c = cred_label.clone();
        let cred_e = gtk::Entry::new(); cred_e.set_hexpand(true); cred_e.set_placeholder_text(Some("粘贴凭据")); cred_e.set_text(if cur.site_type.credential_field() == "apiKey" { &cur.api_key } else { &cur.cookie });
        { type_combo.connect_changed(move |c| { if let Some(id) = c.active_id() { let st = SiteType::from_str(&id); cred_label_c.set_text(st.credential_label()); } }); }
        let uid_e = gtk::Entry::new(); uid_e.set_text(&cur.user_id); uid_e.set_placeholder_text(Some("可选，NexusPHPWeb/Gazelle 自动从 Cookie 解析"));
        let pk_e = gtk::Entry::new(); pk_e.set_text(&cur.pass_key); pk_e.set_placeholder_text(Some("可选 PassKey / torrent_pass"));
        let ak_e = gtk::Entry::new(); ak_e.set_text(&cur.auth_key); ak_e.set_placeholder_text(Some("可选 AuthKey（Gazelle）"));
        let interval = gtk::SpinButton::with_range(0.0, 10000.0, 100.0); interval.set_value(cur.operation_interval_ms as f64);
        let active_sw = gtk::Switch::new(); active_sw.set_active(cur.is_active); active_sw.set_halign(gtk::Align::Start);
        fattach(&grid, 0, "站点名称", &name_e); fattach(&grid, 1, "站点地址", &url_e); fattach(&grid, 2, "站点类型", &type_combo); fattach(&grid, 3, "凭据", &cred_e);
        fattach(&grid, 4, "用户 ID（可选）", &uid_e); fattach(&grid, 5, "PassKey（可选）", &pk_e); fattach(&grid, 6, "AuthKey（可选）", &ak_e); fattach(&grid, 7, "操作间隔 ms", &interval); fattach(&grid, 8, "启用站点", &active_sw);
        let note = lbl("提示：API 类站点填 API Key（x-api-key / Bearer / paaskey）；NexusPHPWeb / Gazelle / PigGo 填浏览器 Cookie。凭证仅保存在本机 ~/.config/ptmate-native/state.json（权限 600）。", &["tiny", "dim"]); note.set_line_wrap(true); note.set_max_width_chars(64);
        area.pack_start(&grid, false, false, 0); area.pack_start(&cred_label, false, false, 0); area.pack_start(&note, false, false, 0);
        let test_msg = lbl("", &["small", "dim"]); test_msg.set_line_wrap(true); area.pack_start(&test_msg, false, false, 0);
        dlg.show_all();
        loop {
            let resp = dlg.run();
            if resp == gtk::ResponseType::Apply {
                let mut cfg = cur.clone();
                cfg.base_url = url_e.text().trim().to_string(); cfg.site_type = SiteType::from_str(type_combo.active_id().as_deref().unwrap_or("NexusPHPWeb"));
                let st = cfg.site_type.clone(); if st.credential_field() == "apiKey" { cfg.api_key = cred_e.text().trim().to_string(); } else { cfg.cookie = cred_e.text().trim().to_string(); }
                if cfg.site_type.as_str() != cur.site_type.as_str() { cfg.template_id = cfg.site_type.as_str().to_string(); }
                if cfg.info_finder.is_none() { if let Some(t) = sites::template_for(cfg.site_type.as_str()) { cfg.info_finder = t.get("infoFinder").cloned(); cfg.request = t.get("request").cloned(); } }
                let prefs = self.state.prefs.clone(); let tx = bg_sender(); let cfg2 = cfg.clone();
                test_msg.set_text("正在测试连接…");
                std::thread::spawn(move || { let res = adapters::fetch_profile(&prefs, &cfg2).map(|p| format!("{}（上传 {} / 下载 {} / 分享率 {:.2}）", p.username, p.uploaded_text(), p.downloaded_text(), p.share_rate)); let _ = tx.send(BgEvent::TestDone { label: format!("{} 连接测试", cfg2.name), result: res }); });
                continue;
            }
            if resp == gtk::ResponseType::Accept {
                let mut cfg = cur.clone();
                cfg.name = name_e.text().trim().to_string(); cfg.base_url = url_e.text().trim().trim_end_matches('/').to_string();
                if cfg.name.is_empty() || !cfg.base_url.starts_with("http") { test_msg.set_text("请填写站点名称与以 http(s):// 开头的站点地址"); continue; }
                cfg.site_type = SiteType::from_str(type_combo.active_id().as_deref().unwrap_or("NexusPHPWeb"));
                let st = cfg.site_type.clone(); if st.credential_field() == "apiKey" { cfg.api_key = cred_e.text().trim().to_string(); } else { cfg.cookie = cred_e.text().trim().to_string(); }
                cfg.user_id = uid_e.text().trim().to_string(); cfg.pass_key = pk_e.text().trim().to_string(); cfg.auth_key = ak_e.text().trim().to_string(); cfg.operation_interval_ms = interval.value() as u64; cfg.is_active = active_sw.is_active();
                if cfg.site_type.as_str() != cur.site_type.as_str() || cfg.info_finder.is_none() { cfg.template_id = cfg.site_type.as_str().to_string(); if let Some(t) = sites::template_for(cfg.site_type.as_str()) { if is_new || cfg.site_type.as_str() != cur.site_type.as_str() { cfg.info_finder = t.get("infoFinder").cloned(); cfg.request = t.get("request").cloned(); } let f = t.get("features"); if let Some(f) = f { cfg.features = FeatureFlags { support_member_profile: f.get("userProfile").and_then(|x| x.as_bool()).unwrap_or(true), torrent_search: f.get("torrentSearch").and_then(|x| x.as_bool()).unwrap_or(true), torrent_detail: f.get("torrentDetail").and_then(|x| x.as_bool()).unwrap_or(true), download: f.get("download").and_then(|x| x.as_bool()).unwrap_or(true), favorites: f.get("favorites").and_then(|x| x.as_bool()).unwrap_or(false), category_search: f.get("categorySearch").and_then(|x| x.as_bool()).unwrap_or(true), advanced_search: f.get("advancedSearch").and_then(|x| x.as_bool()).unwrap_or(false), native_detail: f.get("nativeDetail").and_then(|x| x.as_bool()).unwrap_or(true), download_history: f.get("downloadHistory").and_then(|x| x.as_bool()).unwrap_or(false) }; } if is_new { if let Some(c) = t.get("searchCategories") { cfg.search_categories = c.as_array().map(|arr| arr.iter().filter_map(|c| { let id = c.get("id")?.as_str()?.to_string(); Some(SearchCategoryConfig { id, display_name: c.get("displayName").and_then(|x| x.as_str()).unwrap_or("").to_string(), parameters: c.get("parameters").map(|x| x.as_str().map(|s| s.to_string()).unwrap_or_else(|| x.to_string())).unwrap_or_default() }) }).collect()).unwrap_or_default(); } } } }
                // 自动从 Cookie 解析 uid/passkey/authkey
                if matches!(cfg.site_type, SiteType::NexusPHPWeb | SiteType::Gazelle | SiteType::PigGo | SiteType::Web) { let kv = sites::parse_cookie_kv(&cfg.cookie); if cfg.user_id.is_empty() { if let Some(v) = kv.get("uid") { cfg.user_id = v.clone(); } } if cfg.pass_key.is_empty() { if let Some(v) = kv.get("passkey").or_else(|| kv.get("torrent_pass")) { cfg.pass_key = v.clone(); } } if cfg.auth_key.is_empty() { if let Some(v) = kv.get("authkey") { cfg.auth_key = v.clone(); } } }
                if is_new { self.state.sites.push(cfg.clone()); } else if let Some(pos) = self.state.sites.iter().position(|s| s.id == cfg.id) { self.state.sites[pos] = cfg.clone(); }
                if self.state.active_site_id.is_empty() { self.state.active_site_id = cfg.id.clone(); }
                self.persist(); unsafe { dlg.destroy(); }
                self.show_toast("站点配置已保存", 1);
                if self.page == Page::Sites { self.render_content(); self.render_sidebar(); self.render_header(); }
                if cfg.id == self.state.active_site_id { self.home_result = None; self.home_gen += 1; self.navigate(Page::Home); if !cfg.cred().trim().is_empty() { self.search_home(); } self.refresh_profile(&cfg.id.clone(), true); }
                return;
            }
            unsafe { dlg.destroy(); }
            return;
        }
    }

    // ═══════════════════════ 下载器编辑对话框 ═══════════════════════
    pub fn show_downloader_dialog(&mut self, existing: Option<DownloaderConfig>) {
        let is_new = existing.is_none();
        let cur = existing.clone().unwrap_or_else(|| { let kind = DownloaderType::Qbittorrent; let p = kind.default_port(); DownloaderConfig { id: format!("dl-{:06x}", rand::random::<u32>() & 0xffffff), name: String::new(), kind: kind.clone(), config: DownloaderDetails { port: p, ..Default::default() }, password: String::new() } });
        let dlg = gtk::Dialog::with_buttons(Some(if is_new { "添加下载器" } else { "编辑下载器" }), Some(&self.window), gtk::DialogFlags::MODAL | gtk::DialogFlags::DESTROY_WITH_PARENT, &[("取消", gtk::ResponseType::Cancel), ("测试连接", gtk::ResponseType::Apply), ("保存", gtk::ResponseType::Accept)]);
        dlg.set_default_size(560, 440);
        let area = dlg.content_area(); area.set_spacing(8); area.set_margin_start(16); area.set_margin_end(16); area.set_margin_top(12); area.set_margin_bottom(12);
        let grid = gtk::Grid::new(); grid.set_row_spacing(8); grid.set_column_spacing(10);
        let name_e = gtk::Entry::new(); name_e.set_text(&cur.name); name_e.set_placeholder_text(Some("例如 家里的 qBittorrent"));
        let type_c = gtk::ComboBoxText::new(); for (id, t) in [("qbittorrent", "qBittorrent"), ("transmission", "Transmission"), ("rutorrent", "ruTorrent")] { type_c.append(Some(id), t); } type_c.set_active_id(Some(cur.kind.as_str()));
        let host_e = gtk::Entry::new(); host_e.set_text(&cur.config.host); host_e.set_placeholder_text(Some("127.0.0.1 或 局域网 IP"));
        let port_s = gtk::SpinButton::with_range(1.0, 65535.0, 1.0); port_s.set_value(cur.port() as f64);
        { let port_s2 = port_s.clone(); type_c.connect_changed(move |c| { if let Some(id) = c.active_id() { let k = DownloaderType::from_str(&id); port_s2.set_value(k.default_port() as f64); } }); }
        let user_e = gtk::Entry::new(); user_e.set_text(&cur.config.username);
        let pass_e = gtk::Entry::new(); pass_e.set_visibility(false); pass_e.set_text(&cur.secret()); pass_e.set_placeholder_text(Some("仅保存在本机"));
        let urlbase_e = gtk::Entry::new(); urlbase_e.set_text(&cur.config.url_base); urlbase_e.set_placeholder_text(Some("可选：反向代理 / 完整地址（如 https://qb.example.com）"));
        let ss = gtk::Switch::new(); ss.set_active(cur.config.allow_self_signed_cert); ss.set_halign(gtk::Align::Start);
        fattach(&grid, 0, "名称", &name_e); fattach(&grid, 1, "类型", &type_c); fattach(&grid, 2, "主机", &host_e); fattach(&grid, 3, "端口", &port_s); fattach(&grid, 4, "用户名", &user_e); fattach(&grid, 5, "密码", &pass_e); fattach(&grid, 6, "自定义地址（可选）", &urlbase_e); fattach(&grid, 7, "允许自签名证书", &ss);
        let note = lbl("qBittorrent 默认端口 8080（Web UI），Transmission 默认 9091（RPC），ruTorrent 为 Web 根地址。连接使用 HTTP 原生接口，无 WebView。", &["tiny", "dim"]); note.set_line_wrap(true); note.set_max_width_chars(58);
        let msg = lbl("", &["small", "dim"]);
        area.pack_start(&grid, false, false, 0); area.pack_start(&note, false, false, 0); area.pack_start(&msg, false, false, 0);
        dlg.show_all();
        loop {
            let resp = dlg.run();
            let mut cfg = cur.clone();
            cfg.name = { let n = name_e.text().trim().to_string(); if n.is_empty() { format!("{} 下载器", DownloaderType::from_str(type_c.active_id().as_deref().unwrap_or("qbittorrent")).display()) } else { n } };
            cfg.kind = DownloaderType::from_str(type_c.active_id().as_deref().unwrap_or("qbittorrent")); cfg.config.host = host_e.text().trim().to_string(); cfg.config.port = port_s.value() as u16;
            cfg.config.username = user_e.text().trim().to_string(); let pw = pass_e.text().to_string(); cfg.config.password = pw.clone(); cfg.password = pw;
            let current_secret = cfg.secret();
            cfg.config.url_base = urlbase_e.text().trim().to_string(); cfg.config.allow_self_signed_cert = ss.is_active();
            if resp == gtk::ResponseType::Apply {
                if cfg.config.host.is_empty() { msg.set_text("请填写主机地址"); continue; }
                let prefs = self.state.prefs.clone(); let tx = bg_sender(); let c2 = cfg.clone(); msg.set_text("正在测试连接…");
                let _ = current_secret;
                std::thread::spawn(move || { let res = downloader::test_connection(&prefs, &c2); let _ = tx.send(BgEvent::TestDone { label: format!("{} 测试连接", c2.name), result: res }); });
                continue;
            }
            if resp == gtk::ResponseType::Accept {
                if cfg.config.host.is_empty() { msg.set_text("请填写主机地址"); continue; }
                if is_new { self.state.downloaders.push(cfg.clone()); if self.state.prefs.default_downloader_id.is_empty() { self.state.prefs.default_downloader_id = cfg.id.clone(); } }
                else if let Some(pos) = self.state.downloaders.iter().position(|d| d.id == cfg.id) { self.state.downloaders[pos] = cfg.clone(); }
                self.persist(); unsafe { dlg.destroy(); }
                self.show_toast("下载器配置已保存", 1);
                if self.page == Page::Settings { self.render_content(); }
                if self.page == Page::Downloads { self.dl_selected = cfg.id.clone(); self.refresh_downloads(); self.render_content(); }
                return;
            }
            unsafe { dlg.destroy(); } return;
        }
    }

    // ═══════════════════════ 聚合设置对话框 ═══════════════════════
    pub fn show_aggregate_settings(&mut self) {
        let idx = self.agg_config_idx.min(self.state.aggregate.search_configs.len().saturating_sub(1));
        let cur = self.state.aggregate.search_configs.get(idx).cloned().unwrap_or_else(|| AggregateSearchConfig { id: "all".into(), name: "全站聚合".into(), kind: "all".into(), enabled_sites: vec![], is_active: true });
        let dlg = gtk::Dialog::with_buttons(Some("聚合搜索设置"), Some(&self.window), gtk::DialogFlags::MODAL | gtk::DialogFlags::DESTROY_WITH_PARENT, &[("取消", gtk::ResponseType::Cancel), ("保存", gtk::ResponseType::Accept)]);
        dlg.set_default_size(560, 560);
        let area = dlg.content_area(); area.set_spacing(8); area.set_margin_start(16); area.set_margin_end(16); area.set_margin_top(12); area.set_margin_bottom(12);
        let grid = gtk::Grid::new(); grid.set_row_spacing(8); grid.set_column_spacing(10);
        let name_e = gtk::Entry::new(); name_e.set_text(&cur.name); grid.attach(&lbl("方案名称", &["small", "dim"]), 0, 0, 1, 1); grid.attach(&name_e, 1, 0, 1, 1);
        let kind_c = gtk::ComboBoxText::new(); kind_c.append(Some("all"), "全部已启用站点"); kind_c.append(Some("custom"), "自定义站点"); kind_c.set_active_id(Some(&cur.kind)); grid.attach(&lbl("范围", &["small", "dim"]), 0, 1, 1, 1); grid.attach(&kind_c, 1, 1, 1, 1);
        let thr = gtk::SpinButton::with_range(1.0, 12.0, 1.0); thr.set_value(self.state.aggregate.search_threads as f64); grid.attach(&lbl("并发线程数", &["small", "dim"]), 0, 2, 1, 1); grid.attach(&thr, 1, 2, 1, 1);
        area.pack_start(&grid, false, false, 0);
        area.pack_start(&lbl("自定义方案勾选的站点：", &["small", "dim"]), false, false, 0);
        let sw = gtk::ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE); sw.set_vexpand(true);
        let list = gtk::Box::new(gtk::Orientation::Vertical, 2);
        let mut checks: Vec<(String, gtk::CheckButton)> = Vec::new();
        for s in &self.state.sites { let cb = gtk::CheckButton::with_label(&format!("{}（{}）", s.name, s.site_type.as_str())); cb.set_active(cur.enabled_sites.iter().any(|e| e.id == s.id)); list.pack_start(&cb, false, false, 0); checks.push((s.id.clone(), cb)); }
        sw.add(&list); area.pack_start(&sw, true, true, 0);
        dlg.show_all();
        let resp = dlg.run();
        if resp == gtk::ResponseType::Accept {
            let kind = kind_c.active_id().map(|s| s.to_string()).unwrap_or_else(|| "all".into());
            let enabled: Vec<AggregateSiteRef> = checks.iter().filter(|(_, c)| c.is_active()).map(|(id, _)| AggregateSiteRef { id: id.clone(), additional_params: Default::default() }).collect();
            let newcfg = AggregateSearchConfig { id: if cur.id.is_empty() { format!("cfg-{:06x}", rand::random::<u32>() & 0xffffff) } else { cur.id.clone() }, name: { let n = name_e.text().trim().to_string(); if n.is_empty() { "聚合方案".into() } else { n } }, kind, enabled_sites: enabled, is_active: true };
            if self.state.aggregate.search_configs.is_empty() { self.state.aggregate.search_configs.push(newcfg); self.agg_config_idx = 0; }
            else if let Some(slot) = self.state.aggregate.search_configs.get_mut(idx) { *slot = newcfg; }
            self.state.aggregate.search_threads = thr.value().max(1.0) as u32;
            self.persist(); self.agg_items.clear(); self.agg_expected = 0;
            unsafe { dlg.destroy(); }
            self.show_toast("聚合搜索设置已保存", 1); self.render_content();
        } else { unsafe { dlg.destroy(); } }
    }

    // ═══════════════════════ 指南 / 关于对话框 ═══════════════════════
    pub fn show_help_dialog(&mut self) {
        let text = "1. 站点配置：内置 41 个站点预设（assets/sites）。API 站点直接填 API Key；NexusPHPWeb / Gazelle 等填浏览器 Cookie，或配置 Cookie Cloud 一键同步。\n\n2. 首页：右上角搜索框输入关键词回车；分类按钮按站点模板传参；标签可按标题/副标题/站点标签筛选；卡片右下角可查看详情、收藏、下载。\n\n3. 下载：先到「设置 → 下载器」添加 qBittorrent / Transmission / ruTorrent；下载对话框可设置保存路径、分类、标签与是否暂停。\n\n4. 聚合搜索：在「聚合搜索」页配置方案（全部或自定义站点）与并发线程数，一次查询多个站点。\n\n5. 备份：设置 → 备份与恢复，可导出/导入 JSON（与上游 pt_mate 1.4.0 备份结构兼容），或配置 WebDAV 自动上传/恢复最新备份。\n\n6. 快捷键：在任意非输入状态，Ctrl+1..5 切换页面（可作为后续扩展）。所有数据保存在 ~/.config/ptmate-native/。";
        self.show_text_dialog("使用指南", &text);
    }
    pub fn show_text_dialog(&mut self, title: &str, text: &str) {
        let dlg = gtk::Dialog::with_buttons(Some(title), Some(&self.window), gtk::DialogFlags::MODAL | gtk::DialogFlags::DESTROY_WITH_PARENT, &[("知道了", gtk::ResponseType::Close)]);
        dlg.set_default_size(620, 460);
        let area = dlg.content_area(); area.set_margin_start(16); area.set_margin_end(16); area.set_margin_top(12); area.set_margin_bottom(12);
        let sw = gtk::ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE); sw.set_vexpand(true);
        let l = wrap_label(text, &["mid"], 70); l.set_margin_end(10); l.set_margin_start(4); l.set_margin_top(6); sw.add(&l);
        area.pack_start(&sw, true, true, 0);
        dlg.show_all(); dlg.run(); unsafe { dlg.destroy(); }
    }

    // ═══════════════════════ WebDAV / 本地备份 ═══════════════════════
    pub fn export_to_file(&mut self) {
        let dlg = gtk::FileChooserDialog::with_buttons(Some("导出备份"), Some(&self.window), gtk::FileChooserAction::Save, &[("取消", gtk::ResponseType::Cancel), ("保存", gtk::ResponseType::Accept)]);
        dlg.set_do_overwrite_confirmation(true);
        dlg.set_current_name(&format!("pt_mate_backup_{}.json", chrono::Local::now().format("%Y%m%d_%H%M%S")));
        dlg.show_all();
        let resp = dlg.run();
        let path = dlg.filename().map(|f| PathBuf::from(f.to_string_lossy().to_string()));
        unsafe { dlg.destroy(); }
        if resp != gtk::ResponseType::Accept { return; }
        let path = match path { Some(p) => p, None => return };
        let json = backup::export_json(&self.state);
        match std::fs::write(&path, json) { Ok(_) => self.show_toast(&format!("已导出备份：{}", path.display()), 1), Err(e) => self.show_toast(&format!("导出失败：{}", e), 2) }
    }
    pub fn import_from_file(&mut self) {
        let dlg = gtk::FileChooserDialog::with_buttons(Some("导入备份"), Some(&self.window), gtk::FileChooserAction::Open, &[("取消", gtk::ResponseType::Cancel), ("打开", gtk::ResponseType::Accept)]);
        let filter = gtk::FileFilter::new(); filter.set_name(Some("PT Mate 备份 (*.json)")); filter.add_pattern("*.json"); dlg.add_filter(filter);
        dlg.show_all();
        let resp = dlg.run();
        let path = dlg.filename().map(|f| PathBuf::from(f.to_string_lossy().to_string()));
        unsafe { dlg.destroy(); }
        if resp != gtk::ResponseType::Accept { return; }
        let path = match path { Some(p) => p, None => return };
        match std::fs::read_to_string(&path).map_err(|e| e.to_string()).and_then(|t| backup::import_json(&t)) {
            Ok(ns) => { if !self.confirm_dialog("恢复备份", &format!("将用备份文件覆盖当前配置：\n{}\n\n站点 {} 个，下载器 {} 个。已保存的 Cookie / API Key 也会被替换，确定继续？", path.display(), ns.sites.len(), ns.downloaders.len()), "覆盖恢复") { return; } self.state = ns; self.theme = effective_theme(&self.state); self.home_result = None; self.home_gen += 1; self.persist(); self.show_toast("备份恢复成功", 1); self.agg_items.clear(); self.navigate(Page::Home); }
            Err(e) => self.show_toast(&format!("导入失败：{}", e), 2),
        }
    }
    pub fn save_webdav_config(&mut self, cfg: WebdavConfig) {
        if let Some(pos) = self.state.webdav_configs.iter().position(|w| w.id == cfg.id) { self.state.webdav_configs[pos] = cfg; } else { self.state.webdav_configs.push(cfg); }
        self.persist();
    }
    pub fn webdav_upload_now(&mut self) {
        let cfg = match self.state.webdav_configs.first().cloned() { Some(c) if !c.server_url.trim().is_empty() => c, _ => { self.toast("请先填写并保存 WebDAV 服务器地址"); return; } };
        self.persist();
        let json = backup::export_json(&self.state); let prefs = self.state.prefs.clone(); let cfg2 = cfg.clone();
        self.show_toast("正在上传备份到 WebDAV…", 1);
        spawn_worker(move || {
            match backup::upload_backup(&prefs, &cfg2, &json, None) {
                Ok(name) => { let pruned = backup::prune_old(&prefs, &cfg2, cfg2.max_backups); BgEvent::BackupDone { message: format!("WebDAV 备份已上传：{}（清理旧备份 {} 个）", name, pruned), ok: true, new_state: None } }
                Err(e) => BgEvent::BackupDone { message: format!("WebDAV 上传失败：{}", e), ok: false, new_state: None },
            }
        });
    }
    pub fn webdav_restore_latest(&mut self) {
        let cfg = match self.state.webdav_configs.first().cloned() { Some(c) if !c.server_url.trim().is_empty() => c, _ => { self.toast("请先填写并保存 WebDAV 服务器地址"); return; } };
        self.persist();
        let prefs = self.state.prefs.clone();
        self.show_toast("正在从 WebDAV 下载最新备份…", 1);
        spawn_worker(move || {
            match backup::download_latest(&prefs, &cfg) {
                Ok((name, text)) => match backup::import_json(&text) {
                    Ok(ns) => BgEvent::BackupDone { message: format!("已从 WebDAV 恢复备份：{}", name), ok: true, new_state: Some(Box::new(ns)) },
                    Err(e) => BgEvent::BackupDone { message: format!("远端备份解析失败：{}", e), ok: false, new_state: None },
                },
                Err(e) => BgEvent::BackupDone { message: format!("WebDAV 恢复失败：{}", e), ok: false, new_state: None },
            }
        });
    }
}

pub fn sites_by_name(state: &AppState) -> Vec<SiteConfig> { let mut v = state.sites.clone(); v.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase())); v }
pub fn fattach(grid: &gtk::Grid, y: i32, label: &str, w: &impl IsA<gtk::Widget>) {
    let l = lbl(label, &["small", "dim"]); l.set_valign(gtk::Align::Center);
    grid.attach(&l, 0, y, 1, 1); grid.attach(w, 1, y, 1, 1);
}
