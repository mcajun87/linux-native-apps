//! 应用状态、事件循环与后台任务调度
use crate::pt::adapters;
use crate::pt::cookiecloud;
use crate::pt::downloader;
use crate::pt::model::*;
use crate::pt::store;
use md5::Digest;
use crate::pt::theme::{self, ThemeKey};
use gtk::prelude::*;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::mpsc;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page { Home, Aggregate, Downloads, Sites, Settings, Detail }
impl Page { pub fn all() -> [Page; 5] { [Page::Home, Page::Aggregate, Page::Downloads, Page::Sites, Page::Settings] }
    pub fn title(&self) -> &'static str { match self { Page::Home => "首页", Page::Aggregate => "聚合搜索", Page::Downloads => "下载管理", Page::Sites => "站点配置", Page::Settings => "设置", Page::Detail => "种子详情" } }
    pub fn icon(&self) -> &'static str { match self { Page::Home => "⌂", Page::Aggregate => "⌕", Page::Downloads => "⇩", Page::Sites => "◈", Page::Settings => "⚙", Page::Detail => "↩" } } }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SettingsTab { Appearance, Network, CookieCloud, Backup, Downloaders, About }
impl SettingsTab {
    pub fn all() -> [SettingsTab; 6] { [SettingsTab::Appearance, SettingsTab::Network, SettingsTab::CookieCloud, SettingsTab::Backup, SettingsTab::Downloaders, SettingsTab::About] }
    pub fn title(&self) -> &'static str { match self { SettingsTab::Appearance => "外观", SettingsTab::Network => "网络", SettingsTab::CookieCloud => "Cookie Cloud", SettingsTab::Backup => "备份与恢复", SettingsTab::Downloaders => "下载器", SettingsTab::About => "关于" } }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SortKey { Default, Seeders, Leechers, Size, Comments }
impl SortKey {
    pub fn next(&self) -> SortKey { match self { SortKey::Default => SortKey::Seeders, SortKey::Seeders => SortKey::Leechers, SortKey::Leechers => SortKey::Size, SortKey::Size => SortKey::Comments, SortKey::Comments => SortKey::Default } }
    pub fn label(&self) -> &'static str { match self { SortKey::Default => "综合排序", SortKey::Seeders => "按做种数", SortKey::Leechers => "按下载数", SortKey::Size => "按大小", SortKey::Comments => "按评论数" } }
}

pub enum BgEvent {
    SearchDone { gen: u64, site_id: String, result: Result<TorrentSearchResult, String> },
    AggSiteDone { gen: u64, site_id: String, site_name: String, result: Result<TorrentSearchResult, String> },
    ProfileDone { site_id: String, result: Result<MemberProfile, String> },
    DetailDone { gen: u64, result: Result<String, String> },
    FavDone { site_id: String, id: String, make: bool },
    AddDone { result: Result<String, String> },
    DlSnapshot { gen: u64, result: Result<downloader::Snapshot, String> },
    CoverReady { url: String },
    CookiePreview { result: Result<cookiecloud::SyncPlan, String> },
    CookieSyncDone { result: Result<(cookiecloud::SyncPlan, usize, usize), String> },
    BackupDone { message: String, ok: bool, new_state: Option<Box<AppState>> },
    TestDone { label: String, result: Result<String, String> },
    Toast { message: String, kind: u8 }, // 0 info 1 success 2 error
    Tick,
}

pub struct App {
    pub state: AppState,
    pub theme: ThemeKey,
    pub page: Page,
    pub prev_page: Page,
    pub settings_tab: SettingsTab,
    // UI 引用
    pub window: gtk::ApplicationWindow,
    pub root: gtk::Box,
    pub header: gtk::Box,
    pub header_title: gtk::Label,
    pub site_btn: gtk::Button,
    pub search_entry: gtk::Entry,
    pub sort_btn: gtk::Button,
    pub stats_up: gtk::Label,
    pub stats_down: gtk::Label,
    pub stats_free: gtk::Label,
    pub body: gtk::Box,
    pub sidebar: gtk::Box,
    pub sidebar_profile: gtk::Box,
    pub nav_buttons: Vec<(Page, gtk::Button, gtk::Label)>,
    pub scroll: gtk::ScrolledWindow,
    pub content: gtk::Box,
    pub toast: gtk::Revealer,
    pub toast_label: gtk::Label,
    pub css_provider: gtk::CssProvider,
    pub last_toast_token: u64,
    // 首页
    pub home_keyword: String,
    pub home_category: Option<usize>,
    pub home_only_fav: bool,
    pub home_sort: SortKey,
    pub home_page: i64,
    pub home_result: Option<TorrentSearchResult>,
    pub home_loading: bool,
    pub home_error: String,
    pub home_gen: u64,
    pub home_param_error: String,
    pub home_selected_tags: HashSet<TagType>,
    pub home_scroll_top: bool,
    // 聚合
    pub agg_keyword: String,
    pub agg_config_idx: usize,
    pub agg_loading: bool,
    pub agg_gen: u64,
    pub agg_items: Vec<(String, String, Result<TorrentSearchResult, String>)>,
    pub agg_expected: usize,
    // 详情
    pub detail_item: Option<TorrentItem>,
    pub detail_desc: String,
    pub detail_loading: bool,
    pub detail_error: String,
    pub detail_gen: u64,
    // 下载
    pub dl_tasks: Vec<DownloadTask>,
    pub dl_server: ServerState,
    pub dl_error: String,
    pub dl_loading: bool,
    pub dl_gen: u64,
    pub dl_selected: String,
    pub dl_last_refresh: Option<Instant>,
    pub auto_sync_attempt: Option<Instant>,
    // 其他
    pub detail_fav_busy: bool,
    pub cover_pending: HashSet<String>,
    pub profiles_loading: HashSet<String>,
    pub cookie_plan: Option<cookiecloud::SyncPlan>,
    pub webdav_backups: Vec<(String, String)>,
    pub http_tx: mpsc::Sender<(String, BgEvent)>,
    pub http_rx: mpsc::Receiver<(String, BgEvent)>,
}

thread_local! {
    pub static APP: RefCell<Option<Rc<RefCell<App>>>> = const { RefCell::new(None) };
    pub static BG_TX: RefCell<Option<glib::Sender<BgEvent>>> = const { RefCell::new(None) };
    pub static PENDING_HTTP: RefCell<HashMap<String, glib::Sender<BgEvent>>> = RefCell::new(HashMap::new());
}
pub fn app_ref() -> Rc<RefCell<App>> { APP.with(|c| c.borrow().clone().expect("App 尚未初始化")) }
pub fn with_app(f: impl FnOnce(&mut App)) { APP.with(|c| { let rc = c.borrow().clone(); if let Some(rc) = rc { if let Ok(mut a) = rc.try_borrow_mut() { f(&mut a); } } }); }
pub fn bg_sender() -> glib::Sender<BgEvent> { BG_TX.with(|c| c.borrow().clone().expect("后台通道尚未初始化")) }

pub fn effective_theme(state: &AppState) -> ThemeKey {
    if state.prefs.follow_system_dark {
        let dark = gtk::Settings::default().map(|s| s.is_gtk_application_prefer_dark_theme()).unwrap_or(false);
        if dark { ThemeKey::Moon } else { ThemeKey::Sunny }
    } else { ThemeKey::from_name(&state.prefs.theme_mode) }
}

pub fn cover_cache_path(url: &str) -> std::path::PathBuf {
    let h = format!("{:x}", md5::Md5::digest(url.as_bytes()));
    store::config_dir().join("covers").join(format!("{}.img", &h[..24]))
}

impl App {
    pub fn persist(&self) { if let Err(e) = store::save(&self.state) { eprintln!("保存状态失败: {e}"); } }

    pub fn toast(&mut self, msg: &str) { self.show_toast(msg, 0); }
    pub fn show_toast(&mut self, msg: &str, kind: u8) {
        self.last_toast_token += 1; let token = self.last_toast_token;
        let l = &self.toast_label;
        for c in ["toast", "success-toast", "error-toast"] { l.style_context().remove_class(c); }
        l.style_context().add_class(match kind { 1 => "success-toast", 2 => "error-toast", _ => "toast" });
        l.set_text(msg); self.toast.set_reveal_child(true);
        let rev = self.toast.clone();
        glib::timeout_add_local_once(Duration::from_millis(if kind == 2 { 5200 } else { 3200 }), move || { rev.set_reveal_child(false); });
        let _ = token;
    }

    /// 根据当前有效主题刷新 CSS 并重新渲染
    pub fn apply_theme(&mut self) {
        if let Err(e) = self.css_provider.load_from_data(theme::build_css(self.theme).as_bytes()) { eprintln!("CSS load error: {:?}", e); }
        let root_cls = self.root.style_context();
        if self.theme.is_dark() { root_cls.add_class("moon"); } else { root_cls.remove_class("moon"); }
        let cls = self.header.style_context();
        if self.theme.is_dark() { cls.add_class("moon"); } else { cls.remove_class("moon"); }
    }

    pub fn active_site_owned(&self) -> Option<SiteConfig> { self.state.sites.iter().find(|s| s.id == self.state.active_site_id).or_else(|| self.state.sites.first()).cloned() }

    // ═══════════════════════ 导航 ═══════════════════════
    pub fn navigate(&mut self, page: Page) {
        if page == self.page { self.render_content(); return; }
        if page != Page::Detail && self.page != Page::Detail { self.prev_page = self.page; }
        self.page = page;
        self.home_scroll_top = true;
        match page { Page::Home | Page::Detail => self.search_entry.set_text(&self.home_keyword), Page::Aggregate => self.search_entry.set_text(&self.agg_keyword), _ => {} }
        self.render_all();
        if page == Page::Downloads { self.refresh_downloads(); }
        if page == Page::Sites { self.render_content(); }
        if page == Page::Settings && matches!(self.settings_tab, SettingsTab::About) { self.render_content(); }
    }

    pub fn render_all(&mut self) {
        self.apply_theme();
        self.render_header();
        self.render_sidebar();
        self.render_content();
        let _ = self.scroll.vadjustment().set_value(0.0);
    }

    // ═══════════════════════ 搜索：单站 ═══════════════════════
    pub fn home_additional_params(&mut self) -> HashMap<String, String> {
        let mut add = HashMap::new(); self.home_param_error.clear();
        let site = match self.active_site_owned() { Some(s) => s, None => { self.home_param_error = "没有可用站点，请先在站点配置中添加".into(); return add; } };
        if let Some(idx) = self.home_category {
            if let Some(cat) = site.search_categories.get(idx) {
                if let Ok(serde_json::Value::Object(o)) = serde_json::from_str::<serde_json::Value>(if cat.parameters.trim().is_empty() { "{}" } else { &cat.parameters }) {
                    for (k, v) in o { let vs = if let Some(s) = v.as_str() { s.to_string() } else { v.to_string() }; add.insert(k, vs); }
                } else if !cat.parameters.trim().is_empty() { self.home_param_error = format!("分类 {} 的参数不是有效 JSON：{}", cat.display_name, cat.parameters); }
                if cat.id != "normal" && site.site_type == SiteType::NexusPHPWeb { add.entry("category".into()).or_insert_with(|| format!("{}#", cat.id)); }
                if site.site_type == SiteType::NexusPHPWeb && cat.id.starts_with("special") { add.insert("category".into(), cat.id.clone()); }
            }
        }
        add
    }

    pub fn search_home(&mut self) {
        let kw = self.search_entry_owner_kw();
        self.home_keyword = kw.clone();
        let site = match self.active_site_owned() { Some(s) => s, None => { self.home_error = "请先配置站点".into(); self.render_content(); return; } };
        let add = self.home_additional_params();
        if !self.home_param_error.is_empty() { let e = self.home_param_error.clone(); self.home_error = e; self.home_result = None; self.render_content(); return; }
        if site.cred().trim().is_empty() && site.site_type != SiteType::Unit3D {
            self.home_error = format!("站点「{}」尚未配置 {}，请在「站点配置」中填写凭证（或使用 Cookie Cloud 同步）", site.name, site.site_type.credential_label());
            self.home_result = None; self.home_loading = false; self.render_content(); return;
        }
        self.home_gen += 1; let gen = self.home_gen; self.home_loading = true; self.home_error.clear();
        let prefs = self.state.prefs.clone(); let page = self.home_page; let only_fav = self.home_only_fav;
        let tx = bg_sender(); let sid = site.id.clone();
        self.render_content();
        std::thread::spawn(move || {
            let res = adapters::search_site(&prefs, &site, &kw, page, only_fav, &add);
            let _ = tx.send(BgEvent::SearchDone { gen, site_id: sid, result: res });
        });
    }
    fn search_entry_owner_kw(&self) -> String { self.search_entry.text().to_string().trim().to_string() }

    // ═══════════════════════ 聚合搜索 ═══════════════════════
    pub fn agg_sites(&self) -> Vec<SiteConfig> {
        let cfg = self.state.aggregate.search_configs.get(self.agg_config_idx).cloned().unwrap_or_else(|| self.state.aggregate.search_configs.first().cloned().unwrap_or_default());
        let mut out: Vec<SiteConfig> = Vec::new();
        if cfg.kind == "custom" && !cfg.enabled_sites.is_empty() {
            for r in &cfg.enabled_sites { if let Some(s) = self.state.sites.iter().find(|s| s.id == r.id) { if s.is_active { out.push(s.clone()); } } }
        } else { for s in &self.state.sites { if s.is_active { out.push(s.clone()); } } }
        out.retain(|s| s.features.torrent_search && (!s.cred().trim().is_empty() || s.site_type == SiteType::Unit3D));
        out
    }
    pub fn search_aggregate(&mut self) {
        let kw = self.search_entry.text().to_string().trim().to_string();
        self.agg_keyword = kw.clone();
        let sites = self.agg_sites();
        if sites.is_empty() { self.agg_items.clear(); self.agg_expected = 0; self.agg_loading = false; self.toast("没有可用于聚合搜索的已启用站点（需填写凭证）"); self.render_content(); return; }
        self.agg_gen += 1; let gen = self.agg_gen; self.agg_loading = true; self.agg_items.clear(); self.agg_expected = sites.len();
        let prefs = self.state.prefs.clone();
        let threads = self.state.aggregate.search_threads.max(1) as usize;
        let tx = bg_sender();
        let add = HashMap::new();
        // 按线程数分组并发
        let mut buckets: Vec<Vec<SiteConfig>> = (0..threads.min(sites.len())).map(|_| Vec::new()).collect();
        let nb = buckets.len().max(1);
        for (i, s) in sites.into_iter().enumerate() { buckets[i % nb].push(s); }
        self.render_content();
        for bucket in buckets {
            let tx = tx.clone(); let prefs = prefs.clone(); let kw = kw.clone(); let add = add.clone();
            std::thread::spawn(move || {
                for s in bucket {
                    let res = adapters::search_site(&prefs, &s, &kw, 1, false, &add);
                    let _ = tx.send(BgEvent::AggSiteDone { gen, site_id: s.id.clone(), site_name: s.name.clone(), result: res });
                }
            });
        }
    }

    // ═══════════════════════ 资料 / 健康 ═══════════════════════
    pub fn refresh_profile(&mut self, site_id: &str, silent: bool) {
        let site = match self.state.sites.iter().find(|s| s.id == site_id).cloned() { Some(s) => s, None => return };
        if self.profiles_loading.contains(site_id) { return; }
        if site.cred().trim().is_empty() && site.site_type != SiteType::Unit3D { if !silent { self.toast(&format!("{} 尚未配置凭证", site.name)); } return; }
        self.profiles_loading.insert(site_id.to_string());
        let prefs = self.state.prefs.clone(); let tx = bg_sender(); let sid = site_id.to_string();
        std::thread::spawn(move || {
            let res = adapters::fetch_profile(&prefs, &site);
            let _ = tx.send(BgEvent::ProfileDone { site_id: sid, result: res });
        });
    }

    // ═══════════════════════ 详情 / 收藏 ═══════════════════════
    pub fn open_detail(&mut self, item: TorrentItem) {
        self.prev_page = if self.page == Page::Detail { self.prev_page } else { self.page };
        self.detail_item = Some(item.clone()); self.detail_desc.clear(); self.detail_error.clear(); self.detail_loading = true; self.detail_gen += 1; let gen = self.detail_gen;
        self.page = Page::Detail; self.home_scroll_top = true; self.render_all();
        let site = self.state.site_by_id(&item.site_id).cloned(); let prefs = self.state.prefs.clone(); let tx = bg_sender();
        std::thread::spawn(move || {
            let res = match site { Some(s) => adapters::fetch_detail(&prefs, &s, &item).unwrap_or_else(|e| format!("__ERR__{}", e)), None => "__ERR__站点不存在".into() };
            let _ = tx.send(BgEvent::DetailDone { gen, result: if res.starts_with("__ERR__") { Err(res[7..].to_string()) } else { Ok(res) } });
        });
    }

    pub fn toggle_favorite(&mut self, mut item: TorrentItem) {
        let site = match self.state.site_by_id(&item.site_id).cloned() { Some(s) => s, None => { self.toast("站点不存在"); return; } };
        if !site.features.favorites { self.toast(&format!("{} 不支持收藏", site.name)); return; }
        let make = !item.collection;
        let prefs = self.state.prefs.clone(); let id = item.id.clone(); let sid = item.site_id.clone();
        let tx = bg_sender();
        std::thread::spawn(move || {
            match adapters::toggle_collection(&prefs, &site, &id, make) {
                Ok(()) => { let _ = tx.send(BgEvent::FavDone { site_id: sid.clone(), id: id.clone(), make }); let _ = tx.send(BgEvent::Toast { message: if make { "已加入收藏".into() } else { "已取消收藏".into() }, kind: 1 }); }
                Err(e) => { let _ = tx.send(BgEvent::Toast { message: e, kind: 2 }); }
            }
        });
        item.collection = make;
    }

    // ═══════════════════════ 下载管理 ═══════════════════════
    pub fn selected_downloader(&self) -> Option<DownloaderConfig> {
        if !self.dl_selected.is_empty() { if let Some(d) = self.state.downloaders.iter().find(|d| d.id == self.dl_selected) { return Some(d.clone()); } }
        self.state.default_downloader().cloned()
    }
    pub fn refresh_downloads(&mut self) {
        let dl = match self.selected_downloader() { Some(d) => d, None => { self.dl_tasks.clear(); self.dl_server = ServerState::default(); self.dl_error.clear(); self.dl_loading = false; return; } };
        if self.dl_loading { return; }
        self.dl_loading = true; self.dl_gen += 1; let gen = self.dl_gen;
        self.dl_last_refresh = Some(Instant::now());
        let prefs = self.state.prefs.clone(); let tx = bg_sender();
        std::thread::spawn(move || { let res = downloader::snapshot(&prefs, &dl); let _ = tx.send(BgEvent::DlSnapshot { gen, result: res }); });
    }

    pub fn download_item(&mut self, item: TorrentItem, params: AddTaskParams, downloader_cfg: DownloaderConfig) {
        let prefs = self.state.prefs.clone(); let tx = bg_sender();
        let site = self.state.site_by_id(&item.site_id).cloned(); let profile = self.state.profiles.get(&item.site_id).cloned();
        std::thread::spawn(move || {
            let res: Result<String, String> = (|| {
                let mut url = item.download_url.trim().to_string();
                if url.starts_with("##") || url.is_empty() || !url.starts_with("http") {
                    let site = site.ok_or("站点配置不存在")?;
                    url = adapters::gen_dl_token(&prefs, &site, &item, profile.as_ref())?;
                }
                let allow_ss = downloader_cfg.config.allow_self_signed_cert;
                let bytes = if url.starts_with("magnet:") { None } else { Some(downloader::http_get(&prefs, &url, allow_ss)?) };
                let p = AddTaskParams { url: url.clone(), ..params };
                downloader::add_torrent(&prefs, &downloader_cfg, &p, bytes.as_deref())?;
                Ok(format!("{} · {}", downloader_cfg.name, item.name.chars().take(46).collect::<String>()))
            })();
            let _ = tx.send(BgEvent::AddDone { result: res });
            let _ = tx.send(BgEvent::Tick);
        });
    }

    // ═══════════════════════ 封面加载（线程池） ═══════════════════════
    pub fn ensure_cover(&mut self, url: &str) {
        if url.trim().is_empty() || !self.state.prefs.auto_load_images || !self.state.prefs.show_cover { return; }
        let p = cover_cache_path(url);
        if p.exists() || self.cover_pending.contains(url) { return; }
        self.cover_pending.insert(url.to_string());
        let url = url.to_string();
        let tx = bg_sender();
        spawn_image_load(url, tx);
    }
    pub fn cover_pixbuf(&self, url: &str, w: i32, h: i32) -> Option<gdk_pixbuf::Pixbuf> {
        if url.trim().is_empty() || !self.state.prefs.auto_load_images || !self.state.prefs.show_cover { return None; }
        let p = cover_cache_path(url);
        let pb = gdk_pixbuf::Pixbuf::from_file(&p).ok()?;
        Some(fit_pixbuf(&pb, w, h))
    }
}

pub fn fit_pixbuf(pb: &gdk_pixbuf::Pixbuf, w: i32, h: i32) -> gdk_pixbuf::Pixbuf {
    let sw = pb.width().max(1); let sh = pb.height().max(1);
    let scale = (w as f64 / sw as f64).max(h as f64 / sh as f64);
    let nw = (sw as f64 * scale).ceil() as i32; let nh = (sh as f64 * scale).ceil() as i32;
    let scaled = pb.scale_simple(nw, nh, gdk_pixbuf::InterpType::Bilinear).unwrap_or_else(|| pb.clone());
    let x = ((nw - w) / 2).max(0); let y = ((nh - h) / 2).max(0);
    scaled.new_subpixbuf(x, y, w.min(nw), h.min(nh))
}

/// 最多 4 个并发请求的封面下载队列
pub fn spawn_image_load(url: String, tx: glib::Sender<BgEvent>) {
    use std::sync::{Arc, Condvar, Mutex, OnceLock};
    type Job = (String, glib::Sender<BgEvent>);
    struct Pool { q: Mutex<std::collections::VecDeque<Job>>, cv: Condvar }
    static POOL: OnceLock<Arc<Pool>> = OnceLock::new();
    let pool = POOL.get_or_init(|| {
        let pool = Arc::new(Pool { q: Mutex::new(std::collections::VecDeque::new()), cv: Condvar::new() });
        for _ in 0..4 {
            let p = pool.clone();
            std::thread::spawn(move || loop {
                let job = { let mut g = p.q.lock().unwrap(); loop { if let Some(j) = g.pop_front() { break j; } g = p.cv.wait(g).unwrap(); } };
                let (url, tx) = job;
                let ok = (|| -> Option<()> {
                    let c = reqwest::blocking::Client::builder().connect_timeout(Duration::from_secs(8)).timeout(Duration::from_secs(20)).user_agent(adapters::UA).build().ok()?;
                    let r = c.get(&url).send().ok()?; if !r.status().is_success() { return None; }
                    let bytes = r.bytes().ok()?; if bytes.len() > 12_000_000 { return None; }
                    let loader = gdk_pixbuf::PixbufLoader::new();
                    gdk_pixbuf::prelude::PixbufLoaderExt::write(&loader, &bytes).ok()?;
                    gdk_pixbuf::prelude::PixbufLoaderExt::close(&loader).ok()?;
                    let pb = gdk_pixbuf::prelude::PixbufLoaderExt::pixbuf(&loader)?;
                    // 缩略图落盘（最大宽 360）
                    let pb = if pb.width() > 360 { pb.scale_simple(360, (pb.height() as f64 * 360.0 / pb.width() as f64).round() as i32, gdk_pixbuf::InterpType::Bilinear)? } else { pb };
                    let p = cover_cache_path(&url); if let Some(parent) = p.parent() { std::fs::create_dir_all(parent).ok()?; }
                    pb.savev(&p, "png", &[]).ok()?; Some(())
                })().is_some();
                let _ = ok;
                let _ = tx.send(BgEvent::CoverReady { url });
            });
        }
        pool
    });
    let mut g = pool.q.lock().unwrap(); g.push_back((url, tx)); pool.cv.notify_one();
}

pub fn spawn_worker(f: impl FnOnce() -> BgEvent + Send + 'static) { let tx = bg_sender(); std::thread::spawn(move || { let ev = f(); let _ = tx.send(ev); }); }

pub fn fmt_speed(bps: i64) -> String { downloader::speed_text(bps) }
pub fn fmt_eta(eta: i64) -> String { if eta <= 0 || eta >= 8640000 { "∞".into() } else if eta >= 3600 { format!("{}时{}分", eta / 3600, (eta % 3600) / 60) } else if eta >= 60 { format!("{}分{}秒", eta / 60, eta % 60) } else { format!("{}秒", eta) } }
pub fn short_time(s: &str) -> String {
    if s.len() >= 16 { s[5..16].to_string() } else { s.to_string() }
}
pub fn human_ago(created: &str) -> String {
    if created.is_empty() { return String::new(); }
    let dt = chrono::NaiveDateTime::parse_from_str(created, "%Y-%m-%d %H:%M:%S").ok();
    if let Some(dt) = dt {
        let now = chrono::Local::now().naive_local(); let secs = (now - dt).num_seconds();
        if secs >= 0 && secs < 86400 * 365 {
            if secs < 60 { return "刚刚".into(); } if secs < 3600 { return format!("{} 分钟前", secs / 60); } if secs < 86400 { return format!("{} 小时前", secs / 3600); } return format!("{} 天前", secs / 86400);
        }
    }
    short_time(&created.replace("T", " "))
}

pub fn open_external(url: &str) { let _ = std::process::Command::new("xdg-open").arg(url).spawn(); }
