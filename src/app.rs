//! JithubApp：应用状态、事件循环、侧边栏/顶栏与通用控件。
use crate::data::{self, App, Avail, Catalog, Issue, SortMode, Topic};
use crate::detail::Detail;
use crate::download::{DlManager, Job};
use crate::icons;
use crate::net;
use crate::store::{Paths, Store, Transfer};
use crate::theme::{self, Palette};
use eframe::egui::{
    self, Align, Align2, Color32, CursorIcon, FontId, Frame, Layout, Margin, Rect, Response, Rounding, Sense, Stroke, TextureHandle, Ui, Vec2,
};
use std::collections::HashMap;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Explore,
    Apps,
    Alts,
    Assistant,
    Charts,
    Monthly,
    Favorites,
    Downloads,
    Library,
    Settings,
}

impl Page {
    pub fn title(self) -> &'static str {
        match self {
            Page::Explore => "发现",
            Page::Apps => "应用分类",
            Page::Alts => "开源替代",
            Page::Assistant => "AI 助手",
            Page::Charts => "热门排行",
            Page::Monthly => "每月精选",
            Page::Favorites => "我的收藏",
            Page::Downloads => "下载中心",
            Page::Library => "软件库",
            Page::Settings => "设置",
        }
    }
    pub fn icon(self) -> &'static str {
        match self {
            Page::Explore => "compass",
            Page::Apps => "grid",
            Page::Alts => "swap",
            Page::Assistant => "sparkle",
            Page::Charts => "chart",
            Page::Monthly => "book",
            Page::Favorites => "heart",
            Page::Downloads => "download",
            Page::Library => "library",
            Page::Settings => "gear",
        }
    }
}

pub enum Ev {
    Image { url: String, res: Result<Vec<u8>, String> },
    Readme { key: String, res: Result<String, String> },
    Release { key: String, res: Result<crate::detail::RelInfo, String> },
    Ai { res: Result<String, String> },
    Catalog { res: Result<Catalog, String> },
    Installed(Vec<InstalledPkg>),
}

pub struct InstalledPkg {
    pub name: String,
    pub version: String,
    pub summary: String,
}

pub enum TexState {
    Loading,
    Ready(TextureHandle, Vec2),
    Failed,
}

#[derive(Clone)]
pub struct AiMsg {
    pub user: bool,
    pub text: String,
    pub apps: Vec<String>,
}

pub struct JithubApp {
    pub paths: Paths,
    pub store: Store,
    pub catalog: Catalog,
    pub topics: Vec<Topic>,
    pub issues: Vec<Issue>,
    pub index: HashMap<String, usize>,
    pub page: Page,
    pub detail: Option<Detail>,
    pub query: String,
    pub focus_search: bool,
    pub cat_filter: Option<String>,
    pub avail: Avail,
    pub sort: SortMode,
    pub hero: usize,
    pub hero_at: Instant,
    pub dl: DlManager,
    pub dl_sig: String,
    pub speed_sample: HashMap<u64, (u64, Instant)>,
    pub tx: Sender<Ev>,
    pub rx: Receiver<Ev>,
    pub icon_tex: HashMap<String, Option<TextureHandle>>,
    pub img_tex: HashMap<String, TexState>,
    pub logo: Option<TextureHandle>,
    pub toast: Option<(String, Instant)>,
    pub syncing: bool,
    pub pal: Palette,
    pub applied_dark: Option<bool>,
    pub ai_messages: Vec<AiMsg>,
    pub ai_input: String,
    pub ai_busy: bool,
    pub ai_scroll: bool,
    pub charts_tab: u8,
    pub monthly_sel: usize,
    pub lib_tab: u8,
    pub installed: Vec<InstalledPkg>,
    pub installed_loading: bool,
    pub lib_filter: String,
    pub started: Instant,
    pub sys_dark: bool,
}

impl JithubApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        setup_fonts(&cc.egui_ctx);
        let paths = Paths::new();
        let store = Store::load(&paths);
        let catalog = load_catalog(&paths);
        let issues = data::load_monthly();
        let dl = DlManager::new();
        // 恢复历史记录；上次未完成的标记为已中断
        {
            let mut hist = store.history.clone();
            for t in hist.iter_mut() {
                if t.status == "downloading" || t.status == "queued" {
                    t.status = "paused".into();
                    t.message = "上次退出时已中断，可点「继续」续传".into();
                }
            }
            if let Ok(mut g) = dl.state.lock() {
                *g = hist;
            }
        }
        let (tx, rx) = channel();
        let mut app = JithubApp {
            paths,
            store,
            catalog,
            topics: data::load_topics(),
            issues,
            index: HashMap::new(),
            page: Page::Explore,
            detail: None,
            query: String::new(),
            focus_search: false,
            cat_filter: None,
            avail: Avail::All,
            sort: SortMode::Stars,
            hero: 0,
            hero_at: Instant::now(),
            dl,
            dl_sig: String::new(),
            speed_sample: HashMap::new(),
            tx,
            rx,
            icon_tex: HashMap::new(),
            img_tex: HashMap::new(),
            logo: None,
            toast: None,
            syncing: false,
            pal: theme::palette(false),
            applied_dark: None,
            ai_messages: Vec::new(),
            ai_input: String::new(),
            ai_busy: false,
            ai_scroll: false,
            charts_tab: 0,
            monthly_sel: 0,
            lib_tab: 0,
            installed: Vec::new(),
            installed_loading: false,
            lib_filter: String::new(),
            started: Instant::now(),
            sys_dark: detect_system_dark(),
        };
        app.rebuild_index();
        app
    }

    pub fn rebuild_index(&mut self) {
        self.index = self.catalog.index();
    }

    pub fn persist(&self) {
        self.store.save(&self.paths);
    }

    pub fn toast(&mut self, msg: impl Into<String>) {
        self.toast = Some((msg.into(), Instant::now()));
    }

    pub fn open_detail(&mut self, ctx: &egui::Context, full_name: &str) {
        let Some(idx) = self.index.get(&full_name.to_lowercase()).copied() else {
            self.toast("目录中找不到这个项目");
            return;
        };
        let app = self.catalog.apps[idx].clone();
        let platforms = app.platforms();
        let platform = if app.dl("linux").is_some() {
            "linux".to_string()
        } else if !platforms.is_empty() {
            platforms[0].0.to_string()
        } else {
            "web".to_string()
        };
        let token = self.store.settings.gh_token.clone();
        crate::detail::spawn_readme(self.tx.clone(), ctx.clone(), app.full_name.clone(), token.clone());
        crate::detail::spawn_release(self.tx.clone(), ctx.clone(), app.full_name.clone(), token);
        self.detail = Some(Detail {
            full: app.full_name.clone(),
            platform,
            tab: 0,
            readme: crate::detail::Fetch::Loading,
            release: crate::detail::Fetch::Loading,
            translated: None,
        });
        ctx.request_repaint();
    }

    pub fn start_download(&mut self, ctx: &egui::Context, app: &App, platform: &str) {
        let Some(dl) = app.dl(platform) else {
            if let Some(w) = app.web_url() {
                net::open_external(w);
                self.toast("已用系统浏览器打开 Web 版");
            } else {
                self.toast("这个平台没有可下载的安装包");
            }
            return;
        };
        let id = self.store.next_id;
        self.store.next_id += 1;
        self.persist();
        let s = &self.store.settings;
        let dest = std::path::PathBuf::from(&s.download_dir);
        let job = Job {
            id,
            repo: app.full_name.clone(),
            title: app.title.clone(),
            url: dl.url.clone(),
            name: dl.name.clone(),
            size: dl.size,
            dest_dir: dest,
            mirror: if s.use_mirror { Some(s.mirror_prefix.clone()) } else { None },
            token: if s.gh_token.is_empty() { None } else { Some(s.gh_token.clone()) },
            tag: app.version.clone(),
        };
        self.dl.resume(ctx.clone(), job);
        self.toast(format!("已开始下载 · {}", dl.name));
    }

    /// 移除一条下载记录（不会删除已下载的文件）
    pub fn remove_transfer(&mut self, id: u64) {
        self.dl.remove(id);
        self.store.history.retain(|t| t.id != id);
        self.speed_sample.remove(&id);
        self.dl_sig.clear();
        self.persist();
    }

    pub fn resume_transfer(&mut self, ctx: &egui::Context, id: u64) {
        let snap = self.dl.snapshot();
        let Some(t) = snap.into_iter().find(|t| t.id == id) else { return };
        let s = &self.store.settings;
        let dest = std::path::PathBuf::from(&s.download_dir);
        let job = Job {
            id: t.id,
            repo: t.repo.clone(),
            title: t.title.clone(),
            url: t.url.clone(),
            name: t.name.clone(),
            size: t.size,
            dest_dir: dest,
            mirror: if s.use_mirror { Some(s.mirror_prefix.clone()) } else { None },
            token: if s.gh_token.is_empty() { None } else { Some(s.gh_token.clone()) },
            tag: t.tag.clone(),
        };
        self.dl.resume(ctx.clone(), job);
    }

    /// 从 GitHub 同步最新目录（合并到内置中文标题/分类），写入配置目录
    pub fn sync_catalog(&mut self, ctx: &egui::Context) {
        if self.syncing {
            return;
        }
        self.syncing = true;
        let tx = self.tx.clone();
        let ctx2 = ctx.clone();
        let token = self.store.settings.gh_token.clone();
        let embedded = self.catalog.clone();
        std::thread::spawn(move || {
            let headers: Vec<(&str, &str)> = vec![("Accept", "application/json")];
            let mut res = net::get_string(net::CATALOG_SOURCE, &headers, 30);
            if res.is_err() {
                res = net::get_string(&net::mirror_url(net::DEFAULT_MIRROR, net::CATALOG_SOURCE), &headers, 40);
            }
            let parsed: Result<Catalog, String> = res.and_then(|s| serde_json::from_str::<Catalog>(&s).map_err(|e| format!("目录解析失败：{e}"))).and_then(|fresh| {
                if fresh.apps.len() < 50 {
                    return Err("目录内容过少，已拒绝".into());
                }
                // 合并：沿用内置中文标题/简介/分类/图标标记
                let mut apps = Vec::with_capacity(fresh.apps.len());
                for mut a in fresh.apps {
                    if let Some(old) = embedded.find(&a.full_name) {
                        a.title = old.title.clone();
                        a.summary = old.summary.clone();
                        a.groups = old.groups.clone();
                        a.local_icon = old.local_icon;
                    } else {
                        if a.title.is_empty() {
                            a.title = a.name.clone();
                        }
                        if a.summary.is_empty() {
                            a.summary = a.description.clone();
                        }
                        if a.groups.is_empty() {
                            a.groups = vec!["other".into()];
                        }
                    }
                    apps.push(a);
                }
                apps.sort_by(|x, y| y.stars.cmp(&x.stars));
                let _ = &token;
                Ok(Catalog { generated_at: fresh.generated_at, labels: fresh.labels, apps })
            });
            let _ = tx.send(Ev::Catalog { res: parsed });
            ctx2.request_repaint();
        });
    }

    pub fn request_image(&mut self, ctx: &egui::Context, url: &str) {
        if self.img_tex.contains_key(url) {
            return;
        }
        self.img_tex.insert(url.to_string(), TexState::Loading);
        let cache = self.paths.cache_dir.clone();
        let mirror = if self.store.settings.use_mirror || true { Some(self.store.settings.mirror_prefix.clone()) } else { None };
        let tx = self.tx.clone();
        let ctx2 = ctx.clone();
        let url2 = url.to_string();
        std::thread::spawn(move || {
            let res = net::fetch_image(&cache, &url2, mirror.as_deref());
            let _ = tx.send(Ev::Image { url: url2, res });
            ctx2.request_repaint();
        });
    }

    fn handle_events(&mut self, ctx: &egui::Context) {
        while let Ok(ev) = self.rx.try_recv() {
            match ev {
                Ev::Image { url, res } => {
                    match res {
                        Ok(bytes) => match image::load_from_memory(&bytes) {
                            Ok(img) => {
                                let rgba = img.to_rgba8();
                                let (w, h) = rgba.dimensions();
                                let ci = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], rgba.as_raw());
                                let tex = ctx.load_texture(format!("img:{url}"), ci, egui::TextureOptions::LINEAR);
                                self.img_tex.insert(url, TexState::Ready(tex, Vec2::new(w as f32, h as f32)));
                            }
                            Err(_) => {
                                self.img_tex.insert(url, TexState::Failed);
                            }
                        },
                        Err(_) => {
                            self.img_tex.insert(url, TexState::Failed);
                        }
                    }
                }
                Ev::Readme { key, res } => {
                    if let Some(d) = self.detail.as_mut() {
                        if d.full == key {
                            d.readme = match res {
                                Ok(t) => crate::detail::Fetch::Done(t),
                                Err(e) => crate::detail::Fetch::Err(e),
                            };
                        }
                    }
                }
                Ev::Release { key, res } => {
                    if let Some(d) = self.detail.as_mut() {
                        if d.full == key {
                            d.release = match res {
                                Ok(r) => crate::detail::Fetch::Done(r),
                                Err(e) => crate::detail::Fetch::Err(e),
                            };
                        }
                    }
                }
                Ev::Ai { res } => {
                    self.ai_busy = false;
                    self.ai_scroll = true;
                    match res {
                        Ok(text) => self.ai_messages.push(AiMsg { user: false, text, apps: Vec::new() }),
                        Err(e) => self.ai_messages.push(AiMsg { user: false, text: format!("AI 请求失败：{e}。可以清空 API Key 改用内置本地助手。"), apps: Vec::new() }),
                    }
                }
                Ev::Catalog { res } => {
                    self.syncing = false;
                    match res {
                        Ok(mut c) => {
                            if c.labels.is_empty() {
                                c.labels = self.catalog.labels.clone();
                            }
                            let n = c.apps.len();
                            if let Ok(s) = serde_json::to_string(&c) {
                                let _ = std::fs::write(self.paths.catalog_file(), s);
                            }
                            self.catalog = c;
                            self.rebuild_index();
                            self.icon_tex.clear();
                            self.toast(format!("目录已同步 · {n} 个应用 · {}", data::date_cn(&self.catalog.generated_at.clone())));
                        }
                        Err(e) => self.toast(format!("同步失败：{e}")),
                    }
                }
                Ev::Installed(list) => {
                    self.installed = list;
                    self.installed_loading = false;
                }
            }
        }
    }

    fn poll_downloads(&mut self) {
        let snap = self.dl.snapshot();
        let mut sig = String::new();
        for t in &snap {
            sig.push_str(&format!("{}:{}:{};", t.id, t.status, t.done / 1024));
        }
        if sig != self.dl_sig {
            // 只在状态变化或每 2MB 进度时写盘
            let status_changed = self.dl_sig.split(';').zip(sig.split(';')).any(|(a, b)| a.split(':').take(2).ne(b.split(':').take(2)));
            if status_changed || self.dl_sig.is_empty() {
                self.dl_sig = sig;
                self.store.history = snap.clone();
                self.persist();
            } else {
                self.dl_sig = sig;
            }
        }
        self.store.history = snap;
    }

    pub fn fmt_speed(&self, t: &Transfer) -> String {
        if let Some((d0, at)) = self.speed_sample.get(&t.id) {
            let dt = at.elapsed().as_secs_f64();
            if dt > 0.05 && t.done >= *d0 {
                let bps = (t.done - d0) as f64 / dt;
                if bps > 1024.0 {
                    return format!("{}/s", data::bytes(bps as u64));
                }
            }
        }
        String::new()
    }
}

fn detect_system_dark() -> bool {
    if let Some(v) = std::env::var_os("JITHUB_THEME") {
        let v = v.to_string_lossy().to_lowercase();
        if v == "dark" {
            return true;
        }
        if v == "light" {
            return false;
        }
    }
    if let Ok(o) = std::process::Command::new("gsettings").args(["get", "org.gnome.desktop.interface", "color-scheme"]).output() {
        let s = String::from_utf8_lossy(&o.stdout);
        if s.contains("prefer-dark") {
            return true;
        }
    }
    if let Ok(v) = std::env::var("GTK_THEME") {
        if v.to_lowercase().contains("dark") {
            return true;
        }
    }
    false
}

fn load_catalog(paths: &Paths) -> Catalog {
    if let Ok(s) = std::fs::read_to_string(paths.catalog_file()) {
        if let Ok(c) = serde_json::from_str::<Catalog>(&s) {
            if c.apps.len() >= 50 {
                return c;
            }
        }
    }
    Catalog::load_bundled()
}

fn setup_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert("sj_reg".into(), egui::FontData::from_static(include_bytes!("../assets/SourceHanSansCN-Regular.otf")).into());
    fonts.font_data.insert("sj_bold".into(), egui::FontData::from_static(include_bytes!("../assets/SourceHanSansCN-Bold.otf")).into());
    fonts.families.entry(egui::FontFamily::Proportional).or_default().insert(0, "sj_reg".into());
    fonts.families.entry(egui::FontFamily::Monospace).or_default().push("sj_reg".into());
    // 粗体族后面挂上默认比例字体作为回退，补齐思源子集里缺失的标点（· → 等）
    let prop_list = fonts.families.entry(egui::FontFamily::Proportional).or_default().clone();
    let mut bold_list: Vec<String> = vec!["sj_bold".into(), "sj_reg".into()];
    for f in prop_list {
        if !bold_list.contains(&f) {
            bold_list.push(f);
        }
    }
    fonts.families.insert(egui::FontFamily::Name("bold".into()), bold_list);
    ctx.set_fonts(fonts);
}

impl eframe::App for JithubApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        ctx.request_repaint_after(Duration::from_millis(200));
        self.handle_events(ctx);
        self.poll_downloads();

        // 主题：system/light/dark
        let sys_dark = self.sys_dark;
        let dark = match self.store.settings.theme.as_str() {
            "dark" => true,
            "light" => false,
            _ => sys_dark,
        };
        if self.applied_dark != Some(dark) {
            self.pal = theme::palette(dark);
            theme::apply_visuals(ctx, &self.pal);
            self.applied_dark = Some(dark);
        }

        // 快捷键
        let (ctrl_k, esc) = ctx.input(|i| ((i.modifiers.command || i.modifiers.ctrl) && i.key_pressed(egui::Key::K), i.key_pressed(egui::Key::Escape)));
        if ctrl_k {
            self.page = Page::Explore;
            self.detail = None;
            self.focus_search = true;
        }
        if esc {
            if self.detail.is_some() {
                self.detail = None;
            } else if !self.query.is_empty() {
                self.query.clear();
            }
        }

        self.sidebar(ctx);
        egui::CentralPanel::default().frame(Frame::none().fill(self.pal.bg)).show(ctx, |ui| {
            if self.detail.is_some() {
                self.detail_view(ui);
            } else {
                self.topbar(ui);
                self.dispatch_page(ui);
            }
        });
        self.toast_view(ctx);
    }
}

impl JithubApp {
    fn sidebar(&mut self, ctx: &egui::Context) {
        let pal = self.pal;
        egui::SidePanel::left("nav")
            .resizable(false)
            .exact_width(238.0)
            .frame(Frame::none().fill(pal.sidebar).inner_margin(Margin::symmetric(14.0, 18.0)))
            .show(ctx, |ui| {
                // 品牌
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 9.0;
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(34.0), Sense::hover());
                    if self.logo.is_none() {
                        if let Ok(bytes) = std::fs::read(self.paths.assets_dir.join("icon.png")) {
                            if let Ok(img) = image::load_from_memory(&bytes) {
                                let rgba = img.to_rgba8();
                                let (w, h) = rgba.dimensions();
                                let ci = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], rgba.as_raw());
                                self.logo = Some(ctx.load_texture("logo", ci, egui::TextureOptions::LINEAR));
                            }
                        }
                    }
                    if let Some(t) = &self.logo {
                        ui.painter().image(t.id(), rect, Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
                    } else {
                        ui.painter().rect_filled(rect, Rounding::same(9.0), pal.accent);
                        ui.painter().text(rect.center(), Align2::CENTER_CENTER, "J", FontId::new(20.0, theme::bold_family()), Color32::WHITE);
                    }
                    ui.add_space(2.0);
                    ui.label(theme::txt("Jithub", 23.0, pal.text, true));
                });
                ui.add_space(20.0);
                for pg in [Page::Explore, Page::Apps, Page::Alts, Page::Assistant, Page::Charts, Page::Monthly] {
                    self.nav_item(ui, pg);
                }
                ui.add_space(12.0);
                let (line, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
                ui.painter().rect_filled(line, Rounding::ZERO, pal.border);
                ui.add_space(12.0);
                for pg in [Page::Favorites, Page::Downloads, Page::Library] {
                    self.nav_item(ui, pg);
                }
                ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                    self.nav_item(ui, Page::Settings);
                });
            });
    }

    fn nav_item(&mut self, ui: &mut Ui, page: Page) {
        let pal = self.pal;
        let active = self.page == page && self.detail.is_none() && self.query.trim().is_empty();
        let w = ui.available_width();
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 42.0), Sense::click());
        let p = ui.painter();
        if active {
            p.rect_filled(rect, Rounding::same(10.0), pal.accent_soft);
        } else if resp.hovered() {
            let hb = if pal.dark { Color32::from_rgba_unmultiplied(255, 255, 255, 10) } else { Color32::from_rgba_unmultiplied(0, 0, 0, 8) };
            p.rect_filled(rect, Rounding::same(10.0), hb);
        }
        let col = if active { pal.accent } else { pal.text2 };
        let ir = Rect::from_center_size(egui::pos2(rect.left() + 22.0, rect.center().y), Vec2::splat(19.0));
        if page == Page::Favorites && !self.store.favorites.is_empty() {
            icons::draw(p, "heart", ir, if active { pal.accent } else { pal.red });
        } else {
            icons::draw(p, page.icon(), ir, col);
        }
        p.text(egui::pos2(rect.left() + 44.0, rect.center().y), Align2::LEFT_CENTER, page.title(), FontId::new(15.5, if active { theme::bold_family() } else { egui::FontFamily::Proportional }), col);
        // 计数角标
        let badge = match page {
            Page::Favorites if !self.store.favorites.is_empty() => Some(self.store.favorites.len().to_string()),
            Page::Downloads => {
                let n = self.store.history.iter().filter(|t| t.status == "downloading" || t.status == "queued" || t.status == "paused").count();
                if n > 0 { Some(n.to_string()) } else { None }
            }
            _ => None,
        };
        if let Some(b) = badge {
            ui.painter().text(egui::pos2(rect.right() - 12.0, rect.center().y), Align2::RIGHT_CENTER, b, FontId::new(12.0, theme::bold_family()), if active { pal.accent } else { pal.muted });
        }
        if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
            self.page = page;
            self.detail = None;
            self.query.clear();
        }
    }

    fn topbar(&mut self, ui: &mut Ui) {
        let pal = self.pal;
        ui.add_space(14.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            let right_w = 128.0;
            let search_w = (ui.available_width() - right_w).max(260.0);
            let mut query = std::mem::take(&mut self.query);
            let mut want_focus = self.focus_search;
            self.focus_search = false;
            let frame = Frame::none().fill(pal.card).stroke(Stroke::new(1.0, pal.border)).rounding(Rounding::same(12.0)).inner_margin(Margin::symmetric(14.0, 7.0));
            let resp = frame.show(ui, |ui| {
                ui.set_width(search_w - 28.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 9.0;
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(19.0), Sense::hover());
                    icons::draw(ui.painter(), "search", r, pal.muted);
                    let te = egui::TextEdit::singleline(&mut query).frame(false).hint_text(theme::txt("搜索应用、分类或 GitHub 仓库", 15.0, pal.muted, false)).desired_width(search_w - 28.0 - 19.0 - 9.0 - 52.0).vertical_align(Align::Center);
                    let r = ui.add(te);
                    if want_focus {
                        r.request_focus();
                        want_focus = false;
                    }
                    // Ctrl K 提示
                    let (pr, _) = ui.allocate_exact_size(Vec2::new(46.0, 22.0), Sense::hover());
                    ui.painter().rect_filled(pr, Rounding::same(6.0), pal.card2);
                    ui.painter().text(pr.center(), Align2::CENTER_CENTER, "Ctrl K", FontId::new(11.5, egui::FontFamily::Proportional), pal.muted);
                });
            });
            let _ = resp;
            self.query = query;
            // 同步目录
            let label = if self.syncing { "同步中…" } else { "同步目录" };
            let bw = 112.0;
            let (rect, r2) = ui.allocate_exact_size(Vec2::new(bw, 36.0), Sense::click());
            if r2.hovered() {
                ui.painter().rect_filled(rect, Rounding::same(10.0), pal.card);
            }
            let ir = Rect::from_center_size(egui::pos2(rect.left() + 22.0, rect.center().y), Vec2::splat(18.0));
            icons::draw(ui.painter(), "refresh", ir, if self.syncing { pal.muted } else { pal.text2 });
            ui.painter().text(egui::pos2(rect.left() + 38.0, rect.center().y), Align2::LEFT_CENTER, label, FontId::new(14.0, egui::FontFamily::Proportional), if self.syncing { pal.muted } else { pal.text2 });
            if r2.on_hover_cursor(CursorIcon::PointingHand).clicked() && !self.syncing {
                self.sync_catalog(ui.ctx());
            }
        });
        ui.add_space(10.0);
    }

    fn dispatch_page(&mut self, ui: &mut Ui) {
        if !self.query.trim().is_empty() {
            self.page_search(ui);
            return;
        }
        match self.page {
            Page::Explore => self.page_explore(ui),
            Page::Apps => self.page_apps(ui),
            Page::Alts => self.page_alts(ui),
            Page::Assistant => self.page_assistant(ui),
            Page::Charts => self.page_charts(ui),
            Page::Monthly => self.page_monthly(ui),
            Page::Favorites => self.page_favorites(ui),
            Page::Downloads => self.page_downloads(ui),
            Page::Library => self.page_library(ui),
            Page::Settings => self.page_settings(ui),
        }
    }

    fn toast_view(&mut self, ctx: &egui::Context) {
        if let Some((msg, at)) = self.toast.clone() {
            if at.elapsed().as_secs_f32() > 3.6 {
                self.toast = None;
                return;
            }
            let pal = self.pal;
            egui::Area::new(egui::Id::new("jithub-toast"))
                .anchor(Align2::CENTER_BOTTOM, Vec2::new(0.0, -26.0))
                .order(egui::Order::Foreground)
                .show(ctx, |ui| {
                    Frame::none().fill(if pal.dark { Color32::from_rgb(0x2b, 0x35, 0x48) } else { Color32::from_rgb(0x1f, 0x29, 0x3a) }).rounding(Rounding::same(10.0)).inner_margin(Margin::symmetric(18.0, 10.0)).show(ui, |ui| {
                        ui.label(theme::txt(msg, 14.0, Color32::WHITE, false));
                    });
                });
        }
    }
}

// ============ 通用控件 ============

pub fn blend(a: Color32, b: Color32, t: f32) -> Color32 {
    let f = |x: u8, y: u8| (x as f32 * (1.0 - t) + y as f32 * t).round().clamp(0.0, 255.0) as u8;
    Color32::from_rgba_unmultiplied(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b()), a.a())
}

pub fn is_dark(c: Color32) -> bool {
    let l = 0.299 * c.r() as f32 + 0.587 * c.g() as f32 + 0.114 * c.b() as f32;
    l < 140.0
}

pub fn card_frame(pal: &Palette) -> Frame {
    Frame::none().fill(pal.card).rounding(Rounding::same(14.0)).stroke(Stroke::new(1.0, pal.border)).inner_margin(Margin::symmetric(14.0, 12.0))
}

pub fn soft_frame(pal: &Palette) -> Frame {
    Frame::none().fill(pal.card2).rounding(Rounding::same(12.0)).inner_margin(Margin::symmetric(14.0, 12.0))
}

/// 自绘圆角按钮
pub fn round_button(ui: &mut Ui, text: &str, font: FontId, color: Color32, fill: Color32, border: Option<Color32>, size: Vec2, rounding: f32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let hover = resp.hovered();
    let mut f = fill;
    if hover {
        f = if fill.a() < 8 {
            Color32::from_rgba_unmultiplied(128, 128, 128, 20)
        } else if is_dark(fill) {
            blend(fill, Color32::WHITE, 0.12)
        } else {
            blend(fill, Color32::BLACK, 0.07)
        };
    }
    let p = ui.painter();
    if f.a() > 0 {
        p.rect_filled(rect, Rounding::same(rounding), f);
    }
    if let Some(b) = border {
        p.rect_stroke(rect, Rounding::same(rounding), Stroke::new(1.0, if hover { blend(b, color, 0.35) } else { b }));
    }
    p.text(rect.center(), Align2::CENTER_CENTER, text, font, color);
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

pub fn accent_button(ui: &mut Ui, text: &str, size: Vec2, pal: &Palette) -> Response {
    round_button(ui, text, FontId::new(14.0, theme::bold_family()), Color32::WHITE, pal.accent, None, size, 9.0)
}

pub fn soft_button(ui: &mut Ui, text: &str, size: Vec2, pal: &Palette) -> Response {
    round_button(ui, text, FontId::new(14.0, theme::bold_family()), pal.accent, pal.accent_soft, None, size, 9.0)
}

pub fn ghost_button(ui: &mut Ui, text: &str, size: Vec2, pal: &Palette) -> Response {
    round_button(ui, text, FontId::new(13.5, egui::FontFamily::Proportional), pal.text2, pal.card, Some(pal.border), size, 9.0)
}

pub fn pill(ui: &mut Ui, text: &str, fg: Color32, bg: Color32, size: f32) -> Response {
    let font = FontId::new(size, egui::FontFamily::Proportional);
    let galley = ui.painter().layout_no_wrap(text.to_string(), font.clone(), fg);
    let w = galley.size().x + 16.0;
    let h = galley.size().y + 6.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());
    ui.painter().rect_filled(rect, Rounding::same(h / 2.0), bg);
    ui.painter().galley(egui::pos2(rect.center().x - galley.size().x / 2.0, rect.center().y - galley.size().y / 2.0), galley, fg);
    resp
}

pub fn icon_button(ui: &mut Ui, icon: &str, size: f32, color: Color32, hover_bg: Color32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(rect, Rounding::same(8.0), hover_bg);
    }
    let r = Rect::from_center_size(rect.center(), Vec2::splat(size * 0.52));
    icons::draw(ui.painter(), icon, r, color);
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

/// 在指定矩形内绘制按钮（不参与布局，用于行内右侧控制区）
pub fn button_at(ui: &mut Ui, rect: Rect, text: &str, size: f32, bold: bool, fg: Color32, fill: Color32, border: Option<Color32>) -> bool {
    let id = ui.id().with(("btn-at", rect.left().round() as i32, rect.top().round() as i32, text));
    let resp = ui.interact(rect, id, Sense::click());
    let hover = resp.hovered();
    let mut f = fill;
    if hover {
        f = if is_dark(fill) { blend(fill, Color32::WHITE, 0.12) } else { blend(fill, Color32::BLACK, 0.07) };
    }
    let fam = if bold { theme::bold_family() } else { egui::FontFamily::Proportional };
    let p = ui.painter();
    p.rect_filled(rect, Rounding::same(9.0), f);
    if let Some(b) = border {
        p.rect_stroke(rect, Rounding::same(9.0), Stroke::new(1.0, if hover { blend(b, fg, 0.35) } else { b }));
    }
    p.text(rect.center(), Align2::CENTER_CENTER, text, FontId::new(size, fam), fg);
    resp.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

/// 在指定矩形内绘制图标按钮
pub fn icon_button_at(ui: &mut Ui, rect: Rect, icon: &str, color: Color32, hover_bg: Color32) -> bool {
    let id = ui.id().with(("iconbtn-at", rect.left().round() as i32, rect.top().round() as i32, icon));
    let resp = ui.interact(rect, id, Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(rect, Rounding::same(8.0), hover_bg);
    }
    let r = Rect::from_center_size(rect.center(), Vec2::splat(rect.width().min(rect.height()) * 0.52));
    icons::draw(ui.painter(), icon, r, color);
    resp.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

pub fn link_text(ui: &mut Ui, text: &str, color: Color32, size: f32) -> Response {
    let font = FontId::new(size, egui::FontFamily::Proportional);
    let galley = ui.painter().layout_no_wrap(text.to_string(), font, color);
    let sz = galley.size();
    let (rect, resp) = ui.allocate_exact_size(sz, Sense::click());
    ui.painter().galley(rect.min, galley, color);
    if resp.hovered() {
        ui.painter().line_segment([egui::pos2(rect.left(), rect.bottom() + 1.0), egui::pos2(rect.right(), rect.bottom() + 1.0)], Stroke::new(1.0, color));
    }
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

pub fn section_title(ui: &mut Ui, title: &str, pal: &Palette) {
    ui.label(theme::txt(title, 21.0, pal.text, true));
}

/// 应用图标：优先加载 assets/icons/{owner}__{name}.png 纹理，缺失则绘制首字母圆角块
impl JithubApp {
    pub fn ensure_icon(&mut self, ctx: &egui::Context, full_name: &str) {
        if self.icon_tex.contains_key(full_name) {
            return;
        }
        let path = self.paths.icon_file(full_name);
        let tex = std::fs::read(&path).ok().and_then(|b| image::load_from_memory(&b).ok()).map(|img| {
            let rgba = img.to_rgba8();
            let (w, h) = rgba.dimensions();
            let ci = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], rgba.as_raw());
            ctx.load_texture(format!("icon:{full_name}"), ci, egui::TextureOptions::LINEAR)
        });
        self.icon_tex.insert(full_name.to_string(), tex);
    }

    pub fn app_icon(&mut self, ui: &mut Ui, full_name: &str, title: &str, size: f32) -> Response {
        let ctx = ui.ctx().clone();
        self.ensure_icon(&ctx, full_name);
        let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
        let pal = self.pal;
        let mut painted = false;
        if let Some(Some(tex)) = self.icon_tex.get(full_name) {
            ui.painter().image(tex.id(), rect, Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
            painted = true;
        }
        if !painted {
            let p = ui.painter();
            p.rect_filled(rect, Rounding::same(size * 0.22), pal.accent_soft);
            let ch: String = title.chars().next().unwrap_or('?').to_uppercase().collect();
            p.text(rect.center(), Align2::CENTER_CENTER, ch, FontId::new(size * 0.42, theme::bold_family()), pal.accent);
        }
        resp
    }

    /// 远程图片（截图等），按比例适配到 rect 内
    pub fn remote_image(&mut self, ui: &mut Ui, url: &str, box_size: Vec2, radius: f32) -> Response {
        let ctx = ui.ctx().clone();
        let pal = self.pal;
        let key = url.to_string();
        self.request_image(&ctx, &key);
        let (rect, resp) = ui.allocate_exact_size(box_size, Sense::hover());
        let state = self.img_tex.get(&key);
        match state {
            Some(TexState::Ready(tex, dim)) => {
                let scale = (box_size.x / dim.x).min(box_size.y / dim.y);
                let draw = Vec2::new(dim.x * scale, dim.y * scale);
                let target = Rect::from_center_size(rect.center(), draw);
                ui.painter().rect_filled(rect, Rounding::same(radius), pal.card2);
                ui.painter().image(tex.id(), target, Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
            }
            Some(TexState::Failed) => {
                ui.painter().rect_filled(rect, Rounding::same(radius), pal.card2);
                ui.painter().text(rect.center(), Align2::CENTER_CENTER, "截图无法加载", FontId::new(13.0, egui::FontFamily::Proportional), pal.muted);
            }
            _ => {
                ui.painter().rect_filled(rect, Rounding::same(radius), pal.card2);
                ui.painter().text(rect.center(), Align2::CENTER_CENTER, "图片加载中…", FontId::new(13.0, egui::FontFamily::Proportional), pal.muted);
            }
        }
        resp
    }

    /// 标题行：大标题 + 右侧「查看全部 ›」等
    pub fn title_row(&mut self, ui: &mut Ui, title: &str, action: Option<(&str, Page)>) {
        let pal = self.pal;
        ui.horizontal(|ui| {
            ui.label(theme::txt(title, 21.0, pal.text, true));
            if let Some((text, page)) = action {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let r = ui.add(egui::Label::new(theme::txt(format!("{text} ›"), 14.0, pal.accent, false)).sense(Sense::click()));
                    if r.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                        self.page = page;
                        self.query.clear();
                    }
                });
            }
        });
    }
}