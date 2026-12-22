//! 应用状态与共享逻辑（设置/主题/登录/播放控制/下载调度/提示）
use crate::audio::AudioHandle;
use crate::db;
use crate::download::{self, Quality};
use crate::library;
use crate::model::*;
use crate::net;
use crate::theme::{self, ThemeKey};
use gtk::prelude::*;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;
use std::time::Instant;

#[derive(Clone, Debug, Default)]
pub struct PlayTrack {
    pub path: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub cover: Option<String>,
    pub lyric: Option<String>,
    pub fmt: String,
    pub source: String,
}
impl PlayTrack {
    pub fn key(&self) -> String { self.path.clone() }
    pub fn duration_known(&self) -> i64 { 0 }
}

pub const VIEWS: [(&str, &str); 6] = [
    ("search", "🔍  搜索下载"), ("recent", "🕘  最近播放"), ("library", "🎵  本地音乐"),
    ("playlist", "🎶  我的歌单"), ("queue", "⬇  下载队列"), ("settings", "⚙  设置"),
];

pub fn cfg_file(name: &str) -> std::path::PathBuf { net::cfg_dir().join(name) }
pub fn load_json<T: serde::de::DeserializeOwned + Default>(name: &str) -> T {
    std::fs::read_to_string(cfg_file(name)).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}
pub fn save_json<T: serde::Serialize>(name: &str, v: &T) {
    let _ = std::fs::create_dir_all(net::cfg_dir());
    if let Ok(s) = serde_json::to_string_pretty(v) { let _ = std::fs::write(cfg_file(name), s); }
}

pub enum BgEvent {
    SearchDone { seq: u64, source: String, qtype: i32, page: i32, kw: String, append: bool, result: Result<(Vec<Song>, i64, i64), String> },
    Progress { id: String, dl: u64, total: u64 },
    TaskDone { id: String, result: Result<UnlockResult, String> },
    PlaylistsLoaded { source: String, result: Result<Vec<(String, String, String, i64, String)>, String> },
    ImportDone { pid: i64, name: String, saved_cover: String, source: String, result: Result<Vec<Song>, String> },
    NeLoginDone { ne: NeLogin, from_dialog: bool },
    CoverReady { url: String },
}

thread_local! {
    static PREFETCHING: RefCell<std::collections::HashSet<String>> = RefCell::new(std::collections::HashSet::new());
}

/// 把封面地址解析为本地文件：本地路径直接返回；http(s) 命中封面缓存直接返回；
/// 未命中则在后台线程预取一次（本地缓存），完成后通过 BgEvent::CoverReady 刷新界面。
pub fn resolve_cover_src(url: &str) -> Option<String> {
    let u = url.trim();
    if u.is_empty() { return None; }
    if Path::new(u).is_file() { return Some(u.to_string()); }
    if !(u.starts_with("http://") || u.starts_with("https://")) { return None; }
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    u.hash(&mut h);
    let dir = net::cfg_dir().join("cover_cache");
    let _ = std::fs::create_dir_all(&dir);
    let fp = dir.join(format!("{:016x}.img", h.finish()));
    if fp.is_file() && std::fs::metadata(&fp).map(|m| m.len() > 0).unwrap_or(false) {
        return Some(fp.to_string_lossy().to_string());
    }
    let spawn = PREFETCHING.with(|c| {
        if c.borrow().contains(u) { false } else { c.borrow_mut().insert(u.to_string()); true }
    });
    if spawn {
        let url2 = u.to_string();
        let tx = crate::ui::bg_sender();
        std::thread::spawn(move || {
            let referer = if url2.contains("qq.com") || url2.contains("gtimg") || url2.contains("127.0.0.1") { "https://y.qq.com/" } else { "https://music.163.com/" };
            if let Ok(bytes) = net::fetch_bytes(&url2, "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0 Safari/537.36", referer) {
                if !bytes.is_empty() { let tmp = fp.with_extension("tmp"); if std::fs::write(&tmp, &bytes).is_ok() { let _ = std::fs::rename(&tmp, &fp); } }
            }
            let _ = tx.send(BgEvent::CoverReady { url: url2 });
        });
    }
    None
}

pub struct App {
    pub window: gtk::ApplicationWindow,
    pub root_stack: gtk::Stack,
    pub nav_buttons: Vec<(String, gtk::Button, gtk::Label)>,
    pub sidebar: gtk::Box,
    pub theme_btn: gtk::Button,
    pub qq_dot: gtk::Label, pub qq_title: gtk::Label, pub qq_sub: gtk::Label,
    pub ne_dot: gtk::Label, pub ne_title: gtk::Label, pub ne_sub: gtk::Label,
    pub current_page: String,
    pub theme_idx: usize,
    pub css_provider: gtk::CssProvider,
    pub bg_provider: gtk::CssProvider,
    pub settings: Settings,
    // 搜索
    pub source: String,
    pub search_type: i32,
    pub search_quality_qq: i32,
    pub search_quality_ne: i32,
    pub search_keyword: String,
    pub search_results: Vec<Song>,
    pub search_page: i32,
    pub search_total: i64,
    pub search_has_next: bool,
    pub search_loading: bool,
    pub search_seq: u64,
    pub search_history: Vec<String>,
    pub search_source_qq: gtk::Button, pub search_source_ne: gtk::Button, pub search_source_kuwo: gtk::Button,
    pub search_entry: gtk::Entry, pub search_btn: gtk::Button,
    pub search_chips_box: gtk::Box, pub search_quality_box: gtk::Box,
    pub search_history_box: gtk::Box, pub search_meta: gtk::Label,
    pub search_results_box: gtk::Box, pub search_gate: gtk::Box, pub search_more_btn: gtk::Button,
    // 登录
    pub qq_login: LoginState, pub ne_login: NeLogin,
    pub qq_ts: Option<Instant>, pub ne_ts: Option<Instant>,
    // 下载队列
    pub tasks: Vec<DownloadTask>,
    pub queue_sub: gtk::Label, pub queue_box: gtk::Box, pub queue_clear: gtk::Button,
    // 本地音乐
    pub lib_tracks: Vec<LocalTrack>,
    pub lib_filter: String,
    pub lib_group: bool,
    pub lib_sub: gtk::Label, pub lib_filter_entry: gtk::Entry, pub lib_list_box: gtk::Box, pub lib_group_chk: gtk::CheckButton,
    // 歌单
    pub pl_stack: gtk::Stack, pub pl_home_box: gtk::Box, pub pl_detail_box: gtk::Box,
    pub pl_current: Option<i64>, pub pl_name: String, pub pl_filter: String,
    // 最近
    pub recent: Vec<PlayTrack>, pub recent_box: gtk::Box, pub recent_sub: gtk::Label,
    // 设置
    pub settings_box: gtk::Box,
    // 播放器
    pub audio: AudioHandle,
    pub play_queue: Vec<PlayTrack>,
    pub play_index: Option<usize>,
    pub play_mode: u8,
    pub resume: HashMap<String, f64>,
    pub pb_cover: gtk::Image, pub pb_cover_fb: gtk::Label, pub pb_title: gtk::Label, pub pb_artist: gtk::Label, pub pb_dot: gtk::Label,
    pub pb_play_btn: gtk::Button, pub pb_mode_btn: gtk::Button, pub pb_queue_btn: gtk::Button,
    pub pb_progress: gtk::Scale, pub pb_time: gtk::Label, pub pb_volume: gtk::Scale,
    // 全屏播放页
    pub pv_box: gtk::Box, pub pv_cover: gtk::Image, pub pv_cover_fb: gtk::Label,
    pub pv_title: gtk::Label, pub pv_artist: gtk::Label, pub pv_album: gtk::Label,
    pub pv_chip_status: gtk::Label, pub pv_chip_fmt: gtk::Label, pub pv_chip_lyric: gtk::Label,
    pub pv_lyric_box: gtk::Box, pub pv_lyric_scroll: gtk::ScrolledWindow,
    pub pv_lyrics: Vec<(f64, String, gtk::Label)>,
    pub pv_lyric_idx: i64,
    pub pv_progress: gtk::Scale, pub pv_time: gtk::Label, pub pv_play_btn: gtk::Button,
    pub pv_mode_btn: gtk::Button, pub pv_volume: gtk::Scale, pub pv_font: i32,
    // 队列弹层
    pub queue_pop: gtk::Popover, pub queue_pop_box: gtk::Box,
    // toast
    pub toast: gtk::Label, pub toast_src: Rc<Cell<u32>>,
    // 播放器状态缓存
    pub ui_playing: bool,
    pub progress_dragging: bool,
    pub bg_image: String,
    pub last_resume_flush: Instant,
    pub play_dur: f64,
}

impl App {
    // ─────────── 提示 ───────────
    pub fn toast(&self, msg: &str) {
        self.toast.set_text(msg);
        self.toast.set_visible(true);
        let gen = self.toast_src.get().wrapping_add(1);
        self.toast_src.set(gen);
        let toast = self.toast.clone();
        let cell = self.toast_src.clone();
        glib::timeout_add_local(std::time::Duration::from_millis(2200), move || {
            if cell.get() == gen { toast.set_visible(false); }
            glib::ControlFlow::Break
        });
    }

    // ─────────── 设置 ───────────
    pub fn save_settings(&self) { save_json("settings.json", &self.settings); }
    pub fn load_settings() -> Settings { load_json::<Settings>("settings.json") }

    // ─────────── 主题 ───────────
    pub fn apply_theme(&mut self, idx: usize) {
        self.theme_idx = idx % theme::THEMES.len();
        let p = theme::palette(theme::THEMES[self.theme_idx].key);
        let css = theme::build_css(p);
        self.css_provider.load_from_data(css.as_bytes());
        { let c = self.sidebar.style_context(); c.remove_class("sidebar-light"); if p.is_light { c.add_class("sidebar-light"); } }
        let name = p.name;
        self.theme_btn.set_label(&format!("🎨 {} 主题 · 切换", name));
        if self.settings.background_ink < 0 { self.settings.background_ink = if p.is_light { 0 } else { 100 }; }
        self.apply_bg_css();
        save_json("ui_state.json", &serde_json::json!({ "theme": theme::key_name(p.key), "source": self.source, "qq_quality": self.search_quality_qq, "ne_quality": self.search_quality_ne }));
        // 图标/标签引用的图片无需刷新；重新渲染当前可能是动态样式的文本
        self.refresh_playing_styles();
    }
    pub fn apply_bg_css(&self) {
        let img = &self.settings.background_image;
        let css = if !img.is_empty() && Path::new(img).is_file() {
            let dim = (self.settings.background_dim.clamp(0, 85) as f32) / 100.0;
            let fade = (self.settings.background_fade.clamp(0, 95) as f32) / 100.0;
            let p = theme::palette(theme::THEMES[self.theme_idx].key);
            format!(r#".root {{ background-image: linear-gradient(rgba(10,8,16,{a}), rgba(10,8,16,{b})), url("file://{uri}"); background-size: cover; background-position: center; }}"#,
                a = dim, b = (dim + fade * 0.6).min(1.0), uri = img.replace('"', "%22").replace(' ', "%20"))
                .replace("rgba(10,8,16", if p.is_light { "rgba(250,245,255" } else { "rgba(10,8,16" })
        } else { ".root { background-image: none; }".into() };
        self.bg_provider.load_from_data(css.as_bytes());
    }
    pub fn set_bg_provider(&self) {
        let screen = gtk::gdk::Screen::default();
        if let Some(s) = screen { gtk::StyleContext::add_provider_for_screen(&s, &self.bg_provider, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION + 1); }
    }

    // ─────────── 登录状态 ───────────
    pub fn any_ready(&self) -> bool { (self.qq_login.found && self.qq_active()) || (self.ne_login.found && self.ne_active()) }
    pub fn qq_active(&self) -> bool { self.qq_login.found && self.qq_ts.map(|t| t.elapsed().as_secs() < 30 * 60).unwrap_or(true) }
    pub fn ne_active(&self) -> bool { self.ne_login.found && self.ne_ts.map(|t| t.elapsed().as_secs() < 30 * 60).unwrap_or(true) }
    pub fn refresh_login_ui(&self) {
        let qq_ok = self.qq_active(); let ne_ok = self.ne_active();
        if qq_ok {
            self.qq_title.set_text(if self.qq_login.vip { "QQ 音乐 · VIP" } else { "QQ 音乐 · 已登录" });
            self.qq_sub.set_text(&format!("uin {} · 点击重新检测", self.qq_login.uin));
        } else if self.qq_login.found {
            self.qq_dot.set_text("●"); self.qq_title.set_text("QQ 音乐 · 登录失效");
            self.qq_sub.set_text("超过 30 分钟，点击重新检测");
        } else {
            self.qq_dot.set_text("○"); self.qq_title.set_text("QQ 音乐 · 未登录");
            self.qq_sub.set_text(if self.qq_login.message.is_empty() { "点击手动配置登录态" } else { &self.qq_login.message });
        }
        if ne_ok {
            self.ne_dot.set_text("●"); self.ne_title.set_text(&format!("网易云 · {}", self.ne_login.nickname));
            self.ne_sub.set_text(&format!("{} · 点击重新检测", if self.ne_login.vip_type > 0 { "VIP" } else { "已登录" }));
        } else if self.ne_login.found {
            self.ne_dot.set_text("●"); self.ne_title.set_text("网易云 · 登录失效");
            self.ne_sub.set_text("超过 30 分钟，点击重新检测");
        } else {
            self.ne_dot.set_text("○"); self.ne_title.set_text("网易云 · 未登录");
            self.ne_sub.set_text(if self.ne_login.message.is_empty() { "点击手动配置登录态" } else { &self.ne_login.message });
        }
        // 统一颜色
        for (dot, ok) in [(&self.qq_dot, qq_ok), (&self.ne_dot, ne_ok)] {
            let ctx = dot.style_context(); ctx.remove_class("dot-ok"); ctx.remove_class("dot-off"); ctx.add_class(if ok { "dot-ok" } else { "dot-off" });
        }
    }
    pub fn detect_qq_login(&mut self) {
        let st = net::qq_login_state();
        self.qq_login = st;
        self.qq_ts = if self.qq_login.found { Some(Instant::now()) } else { None };
        self.refresh_login_ui();
        self.refresh_search_gate();
    }
    pub fn detect_ne_login(&mut self) {
        let st = net::ne_login_state();
        self.ne_login = st;
        self.ne_ts = if self.ne_login.found { Some(Instant::now()) } else { None };
        self.refresh_login_ui();
        self.refresh_search_gate();
    }
    pub fn expire_logins_if_needed(&mut self) {
        let mut changed = false;
        if self.qq_login.found && self.qq_ts.map(|t| t.elapsed().as_secs() >= 30 * 60).unwrap_or(false) {
            self.qq_login = net::qq_login_state();
            if !self.qq_login.found { self.qq_ts = None; } else { self.qq_ts = Some(Instant::now()); }
            changed = true;
        }
        if self.ne_login.found && self.ne_ts.map(|t| t.elapsed().as_secs() >= 30 * 60).unwrap_or(false) {
            self.ne_login = net::ne_login_state();
            if !self.ne_login.found { self.ne_ts = None; } else { self.ne_ts = Some(Instant::now()); }
            changed = true;
        }
        if changed { self.refresh_login_ui(); self.refresh_search_gate(); }
    }

    // ─────────── 页面切换 ───────────
    pub fn switch_page(&mut self, name: &str) {
        self.current_page = name.to_string();
        self.root_stack.set_visible_child_name(name);
        for (n, btn, _) in &self.nav_buttons {
            let c = btn.style_context(); c.remove_class("nav-active");
            if n == name { c.add_class("nav-active"); }
        }
        match name {
            "queue" => self.rebuild_queue(),
            "library" => self.reload_library(),
            "playlist" => self.rebuild_playlists_home(),
            "recent" => self.rebuild_recent(),
            "settings" => self.rebuild_settings(),
            "search" => { self.refresh_search_gate(); self.refresh_search_source_ui(); }
            _ => {}
        }
    }

    // ─────────── 搜索 UI ───────────
    pub fn refresh_search_source_ui(&mut self) {
        let qq = &self.source == "qq";
        let ne = &self.source == "netease";
        let kuwo = &self.source == "kuwo";
        for (b, on) in [(&self.search_source_qq, qq), (&self.search_source_ne, ne), (&self.search_source_kuwo, kuwo)] {
            let c = b.style_context(); c.remove_class("chip-active"); if on { c.add_class("chip-active"); }
        }
        self.search_source_qq.set_label(if self.qq_active() { "QQ 音乐" } else { "QQ 音乐 · 未登录" });
        self.search_source_ne.set_label(if self.ne_active() { "网易云音乐" } else { "网易云音乐 · 未登录" });
        self.search_source_kuwo.set_label("酷我音乐");
        self.search_entry.set_placeholder_text(Some(if qq { "在 QQ 音乐搜索歌曲、歌手、专辑…" } else if ne { "在 网易云音乐搜索歌曲…" } else { "在 酷我音乐搜索歌曲、歌手、专辑…" }));
        self.rebuild_search_chips();
        self.rebuild_search_history();
        self.refresh_search_gate();
    }
    pub fn rebuild_search_chips(&mut self) {
        if let Some(ch) = self.search_chips_box.children().first() { let _ = ch; }
        for c in self.search_chips_box.children() { self.search_chips_box.remove(&c); }
        if self.source == "qq" {
            for (code, name) in [(0, "单曲"), (1, "歌手"), (2, "专辑"), (3, "歌单")] {
                let b = gtk::Button::with_label(name);
                b.style_context().add_class("chip");
                if self.search_type == code { b.style_context().add_class("chip-active"); }
                let rc = crate::ui::app_ref();
                b.connect_clicked(move |_| {
                    let mut a = rc.borrow_mut();
                    a.search_type = code;
                    a.rebuild_search_chips();
                });
                self.search_chips_box.pack_start(&b, false, false, 0);
            }
        } else if self.source == "netease" {
            let l = gtk::Label::new(Some("网易云音乐按单曲搜索"));
            l.style_context().add_class("small"); l.style_context().add_class("dim");
            self.search_chips_box.pack_start(&l, false, false, 0);
        } else {
            let l = gtk::Label::new(Some("酷我音乐按单曲搜索 · 匿名可用 · MP3 直链"));
            l.style_context().add_class("small"); l.style_context().add_class("dim");
            self.search_chips_box.pack_start(&l, false, false, 0);
        }
        for c in self.search_quality_box.children() { self.search_quality_box.remove(&c); }
        let l = gtk::Label::new(Some("音质"));
        l.style_context().add_class("small"); l.style_context().add_class("dim");
        self.search_quality_box.pack_start(&l, false, false, 4);
        let combo = gtk::ComboBoxText::new();
        if self.source == "qq" {
            let opts = [("SQ 无损品质 (FLAC)", 0), ("HQ 高品质 (320k OGG)", 1), ("标准品质 (192k OGG)", 2)];
            for (i, (name, _)) in opts.iter().enumerate() { combo.append(Some(&i.to_string()), name); }
            let cur = opts.iter().position(|(_, v)| *v == self.search_quality_qq).unwrap_or(1);
            combo.set_active(Some(cur as u32));
            let rc = crate::ui::app_ref();
            combo.connect_changed(move |c| {
                if let Some(i) = c.active() { let vals = [0, 1, 2]; if let Some(&v) = vals.get(i as usize) { rc.borrow_mut().search_quality_qq = v; } }
            });
        } else if self.source == "kuwo" {
            let l2 = gtk::Label::new(Some("MP3 直链"));
            l2.style_context().add_class("small"); l2.style_context().add_class("dim");
            self.search_quality_box.pack_start(&l2, false, false, 0);
        } else {
            let opts = [("高清臻音", 4), ("高解析度无损 HiRes", 3), ("无损 FLAC", 2), ("极高 320K", 1), ("标准 128K", 0)];
            for (i, (name, _)) in opts.iter().enumerate() { combo.append(Some(&i.to_string()), name); }
            let cur = opts.iter().position(|(_, v)| *v == self.search_quality_ne).unwrap_or(3);
            combo.set_active(Some(cur as u32));
            let rc = crate::ui::app_ref();
            combo.connect_changed(move |c| {
                if let Some(i) = c.active() { let vals = [4, 3, 2, 1, 0]; if let Some(&v) = vals.get(i as usize) { rc.borrow_mut().search_quality_ne = v; } }
            });
        }
        if self.source != "kuwo" { self.search_quality_box.pack_start(&combo, false, false, 0); }
    }
    pub fn rebuild_search_history(&mut self) {
        for c in self.search_history_box.children() { self.search_history_box.remove(&c); }
        if self.search_history.is_empty() { self.search_history_box.hide(); return; }
        self.search_history_box.show();
        let l = gtk::Label::new(Some("最近搜索"));
        l.style_context().add_class("small"); l.style_context().add_class("dim");
        self.search_history_box.pack_start(&l, false, false, 0);
        for kw in self.search_history.clone().into_iter().take(10) {
            let b = gtk::Button::with_label(&format!("↺ {kw}"));
            b.style_context().add_class("chip");
            let rc = crate::ui::app_ref();
            let k = kw.clone();
            b.connect_clicked(move |_| {
                let entry = rc.borrow().search_entry.clone();
                entry.set_text(&k);
                crate::ui::do_search(&rc, &k, true);
            });
            self.search_history_box.pack_start(&b, false, false, 0);
        }
        let clear = gtk::Button::with_label("清空");
        clear.style_context().add_class("chip");
        let rc = crate::ui::app_ref();
        clear.connect_clicked(move |_| { { let mut a = rc.borrow_mut(); a.search_history.clear(); save_json("search_history.json", &a.search_history); a.rebuild_search_history(); } });
        self.search_history_box.pack_start(&clear, false, false, 0);
    }
    pub fn push_search_history(&mut self, kw: &str) {
        let k = kw.trim(); if k.is_empty() { return; }
        self.search_history.retain(|x| x != k);
        self.search_history.insert(0, k.to_string());
        self.search_history.truncate(12);
        save_json("search_history.json", &self.search_history);
        self.rebuild_search_history();
    }
    pub fn refresh_search_gate(&self) {
        for c in self.search_gate.children() { self.search_gate.remove(&c); }
        if self.source == "kuwo" || self.any_ready() { self.search_gate.hide(); return; }
        let box_ = gtk::Box::new(gtk::Orientation::Vertical, 10);
        box_.style_context().add_class("gate-box");
        let expired = self.qq_login.found || self.ne_login.found;
        let icon = gtk::Label::new(Some(if expired { "🎧" } else { "🍊" }));
        icon.set_markup(&format!("<span size='36000'>{}</span>", if expired { "🎧" } else { "🍊" }));
        let t = gtk::Label::new(Some(if expired { "登录态已失效（超过 30 分钟）" } else { "需要至少一个客户端登录" }));
        t.style_context().add_class("section-title");
        let d = gtk::Label::new(Some("Linux 版不支持扫描 Windows 客户端进程内存，请点击下方按钮手动粘贴 authst / uin 或网易云 MUSIC_U；也可在登录对话框里清除或重新检测。"));
        d.set_line_wrap(true); d.set_max_width_chars(64); d.set_justify(gtk::Justification::Center); d.style_context().add_class("small"); d.style_context().add_class("dim");
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        let b1 = gtk::Button::with_label("检测 QQ 音乐");
        b1.style_context().add_class("primary");
        let rc = crate::ui::app_ref();
        b1.connect_clicked(move |_| { rc.borrow_mut().detect_qq_login(); });
        let rc = crate::ui::app_ref();
        let b2 = gtk::Button::with_label("检测 网易云音乐");
        b2.style_context().add_class("primary");
        b2.connect_clicked(move |_| { rc.borrow_mut().detect_ne_login(); });
        let rc = crate::ui::app_ref();
        let b3 = gtk::Button::with_label("手动登录…");
        b3.style_context().add_class("ghost");
        b3.connect_clicked(move |_| { crate::dialogs::show_login_dialog(&rc, ""); });
        row.pack_start(&b1, true, true, 0); row.pack_start(&b2, true, true, 0); row.pack_start(&b3, false, false, 0);
        let note = gtk::Label::new(Some("本地音乐、我的歌单、设置不需要登录"));
        note.style_context().add_class("small"); note.style_context().add_class("dim");
        box_.pack_start(&icon, false, false, 0); box_.pack_start(&t, false, false, 0); box_.pack_start(&d, false, false, 0); box_.pack_start(&row, false, false, 4); box_.pack_start(&note, false, false, 0);
        self.search_gate.pack_start(&box_, true, true, 0);
        self.search_gate.show_all();
    }

    // ─────────── 搜索 ───────────
    pub fn clear_search_results(&mut self) {
        for c in self.search_results_box.children() { self.search_results_box.remove(&c); }
    }
    pub fn search_finished(&mut self, songs: Vec<Song>, total: i64, nextpage: i64, kw: String) {
        self.search_loading = false;
        self.search_btn.set_label("搜索");
        self.search_keyword = kw;
        self.search_results = songs;
        self.search_total = total;
        self.search_has_next = nextpage > 0;
        if self.search_page <= 1 { self.clear_search_results(); }
        self.render_search_results(true);
    }
    pub fn render_search_results(&mut self, rebuild_meta: bool) {
        if rebuild_meta {
            for c in self.search_results_box.children() { self.search_results_box.remove(&c); }
        }
        self.search_meta.set_visible(!self.search_results.is_empty());
        if self.search_results.is_empty() {
            self.search_more_btn.hide();
            let box_ = gtk::Box::new(gtk::Orientation::Vertical, 8);
            box_.set_valign(gtk::Align::Center);
            let icon = gtk::Label::new(None); icon.set_markup("<span size='42000'>🎧</span>");
            let t = gtk::Label::new(Some(if self.search_keyword.is_empty() { "输入关键词开始搜索" } else { "没有找到相关歌曲" }));
            t.style_context().add_class("section-title");
            let d = gtk::Label::new(Some(if self.search_keyword.is_empty() { "支持 QQ 音乐 与 网易云音乐 双音源" } else { "换个关键词试试，或切换音源" }));
            d.style_context().add_class("small"); d.style_context().add_class("dim");
            box_.pack_start(&icon, false, false, 0); box_.pack_start(&t, false, false, 0); box_.pack_start(&d, false, false, 0);
            self.search_results_box.pack_start(&box_, true, true, 30);
            self.search_results_box.show_all();
            return;
        }
        let src_name = if self.source == "qq" { "QQ 音乐" } else { "网易云音乐" };
        self.search_meta.set_text(&format!("找到 {} 条结果 · 来自{} · 点封面播放会自动下载并打开播放页", self.search_total.max(self.search_results.len() as i64), src_name));
        self.search_meta.show();
        let start = if rebuild_meta { 0 } else { self.search_results_box.children().len() };
        let _ = start;
        for s in self.search_results.clone() {
            let row = crate::ui::build_song_row(&s, self);
            self.search_results_box.pack_start(&row, false, false, 0);
        }
        self.search_results_box.show_all();
        self.search_more_btn.set_visible(self.search_has_next && !self.search_loading);
        // 行状态刷新在点击后单独处理：重建整表最简单
        let _ = &self.search_meta;
    }
    pub fn update_song_rows(&mut self) {
        if self.search_results.is_empty() { return; }
        for c in self.search_results_box.children() { self.search_results_box.remove(&c); }
        for s in self.search_results.clone() { let row = crate::ui::build_song_row(&s, self); self.search_results_box.pack_start(&row, false, false, 0); }
        self.search_results_box.show_all();
        self.search_more_btn.set_visible(self.search_has_next && !self.search_loading);
    }

    // ─────────── 下载调度 ───────────
    pub fn find_task(&self, key: &str) -> Option<&DownloadTask> { self.tasks.iter().find(|t| t.id == key) }
    pub fn task_state_for(&self, s: &Song) -> (String, String) {
        let id = format!("{}:{}", s.source, s.mid);
        if let Some(t) = self.tasks.iter().find(|t| t.id == id) {
            match t.status {
                TaskStatus::Queued => ("排队中…".into(), "warn".into()),
                TaskStatus::Downloading => (format!("下载中{}", if t.total > 0 { format!(" {}%", (t.downloaded * 100 / t.total).min(100)) } else { String::new() }), "warn".into()),
                TaskStatus::Done => ("已下载".into(), "ok".into()),
                TaskStatus::Error => ("失败".into(), "err".into()),
            }
        } else { (String::new(), String::new()) }
    }
    pub fn enqueue_download(&mut self, song: Song, autoplay: bool) {
        let id = format!("{}:{}", song.source, song.mid);
        if let Some(t) = self.tasks.iter_mut().find(|t| t.id == id) {
            match t.status {
                TaskStatus::Done => {
                    let pt = track_from_unlock(&song, &t.output_path, &t.cover_path, &t.lyric_path, "");
                    crate::ui::start_play(self, pt, Some(song), autoplay);
                    return;
                }
                TaskStatus::Downloading | TaskStatus::Queued => { self.toast("该歌曲已在下载队列中，完成后将自动播放"); return; }
                TaskStatus::Error => { t.status = TaskStatus::Queued; t.message = "等待中".into(); t.downloaded = 0; t.total = 0; }
            }
        } else {
            let q = if song.source == "netease" { self.search_quality_ne } else if song.source == "kuwo" { 0 } else { self.search_quality_qq };
            let total = song.quality_size(q).max(0) as u64;
            let id_task = id.clone();
            self.tasks.push(DownloadTask { id: id_task, song, singer_name: String::new(), status: TaskStatus::Queued, message: "排队中".into(), downloaded: 0, total, output_path: String::new(), cover_path: String::new(), lyric_path: String::new() });
        }
        // 自动播放：下载完成后触发
        if autoplay { save_json("autoplay_requests.json", &id); }
        self.pump_downloads();
        self.update_song_rows();
        self.rebuild_queue();
        self.update_nav_badge();
    }
    pub fn update_nav_badge(&mut self) {
        let active = self.tasks.iter().filter(|t| matches!(t.status, TaskStatus::Queued | TaskStatus::Downloading)).count();
        for (n, _, badge) in &self.nav_buttons {
            if n == "queue" {
                badge.set_text(&active.to_string());
                badge.set_visible(active > 0);
            } else {
                badge.set_visible(false);
            }
        }
    }
    pub fn pump_downloads(&mut self) {
        let max = self.settings.max_concurrent.clamp(1, 10) as usize;
        let running = self.tasks.iter().filter(|t| t.status == TaskStatus::Downloading).count();
        let mut slots = max.saturating_sub(running);
        if slots == 0 { return; }
        let ids: Vec<String> = self.tasks.iter().filter(|t| t.status == TaskStatus::Queued).map(|t| t.id.clone()).collect();
        for id in ids {
            if slots == 0 { break; }
            slots -= 1;
            self.start_task(&id);
        }
    }
    fn start_task(&mut self, id: &str) {
        let Some(t) = self.tasks.iter_mut().find(|t| t.id == id) else { return; };
        t.status = TaskStatus::Downloading; t.message = "连接中…".into();
        let song = t.song.clone();
        let singer = song.singer_names();
        t.singer_name = singer.clone();
        let id_owned = id.to_string();
        let output_dir = self.settings.output_dir.clone();
        let save_cover = self.settings.save_cover;
        let qq_q = self.search_quality_qq;
        let ne_q = self.search_quality_ne;
        let mut qq_auth = self.qq_login.authst.clone(); let mut qq_uin = self.qq_login.uin.clone();
        let mut ne_mu = self.ne_login.music_u.clone();
        if qq_auth.is_empty() { qq_auth = std::env::var("YOUZI_QQ_AUTHST").unwrap_or_default(); }
        if qq_uin.is_empty() { qq_uin = std::env::var("YOUZI_QQ_UIN").unwrap_or_default(); }
        if ne_mu.is_empty() { ne_mu = std::env::var("YOUZI_NE_MUSIC_U").unwrap_or_default(); }
        let tx = crate::ui::bg_sender();
        std::thread::spawn(move || {
            let txp = tx.clone(); let idp = id_owned.clone();
            let mut last_emit = Instant::now() - std::time::Duration::from_secs(1);
            let mut progress = move |dl: u64, total: u64| {
                if last_emit.elapsed().as_millis() < 110 && dl != total && dl > 0 { return; }
                last_emit = Instant::now();
                let _ = txp.send(BgEvent::Progress { id: idp.clone(), dl, total });
            };
            let cancel = std::sync::atomic::AtomicBool::new(false);
            let res = if song.source == "netease" {
                download::download_netease(&song, &singer, &output_dir, save_cover, &ne_mu, ne_q, &mut progress, &cancel)
            } else if song.source == "kuwo" {
                download::download_kuwo(&song, &singer, &output_dir, save_cover, &mut progress, &cancel)
            } else {
                download::download_qq_with_auth(&song, &singer, &output_dir, save_cover, &qq_auth, &qq_uin, qq_q, &mut progress, &cancel)
            };
            let _ = tx.send(BgEvent::TaskDone { id: id_owned, result: res });
        });
    }
    pub fn retry_task(&mut self, id: &str) {
        if let Some(t) = self.tasks.iter_mut().find(|t| t.id == id) {
            let song = t.song.clone(); let _ = song;
            t.status = TaskStatus::Queued; t.message = "等待中".into(); t.downloaded = 0;
        }
        self.pump_downloads(); self.rebuild_queue(); self.update_nav_badge();
    }

    // ─────────── 下载队列 UI ───────────
    pub fn rebuild_queue(&mut self) {
        if !self.window.is_visible() { return; }
        let active = self.tasks.iter().filter(|t| matches!(t.status, TaskStatus::Queued | TaskStatus::Downloading)).count();
        self.queue_sub.set_text(&if active > 0 { format!("进行中 {active} 项") } else { "全部完成".into() });
        for c in self.queue_box.children() { self.queue_box.remove(&c); }
        if self.tasks.is_empty() {
            let b = gtk::Box::new(gtk::Orientation::Vertical, 8); b.set_valign(gtk::Align::Center);
            let i = gtk::Label::new(None); i.set_markup("<span size='42000'>📥</span>");
            let t = gtk::Label::new(Some("暂无下载任务")); t.style_context().add_class("section-title");
            let d = gtk::Label::new(Some("去「搜索」页点击下载，任务会出现在这里")); d.style_context().add_class("small"); d.style_context().add_class("dim");
            b.pack_start(&i, false, false, 0); b.pack_start(&t, false, false, 0); b.pack_start(&d, false, false, 0);
            self.queue_box.pack_start(&b, true, true, 30); self.queue_box.show_all(); return;
        }
        let tasks = self.tasks.clone();
        for t in &tasks {
            let row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
            row.style_context().add_class("row-card");
            let cover = cover_button(Some(&t.song.cover()), 48, &t.song.name);
            row.pack_start(&cover, false, false, 0);
            let info = gtk::Box::new(gtk::Orientation::Vertical, 4);
            let title = gtk::Label::new(Some(&t.song.name)); title.set_halign(gtk::Align::Start); title.set_ellipsize(gtk::pango::EllipsizeMode::End); title.set_max_width_chars(34);
            title.style_context().add_class("section-title");
            let sub_txt = if t.song.album.name.is_empty() { t.song.singer_slash() } else { format!("{} · {}", t.song.singer_slash(), t.song.album.name) };
            let sub = gtk::Label::new(Some(&sub_txt)); sub.set_halign(gtk::Align::Start); sub.style_context().add_class("small"); sub.style_context().add_class("dim"); sub.set_ellipsize(gtk::pango::EllipsizeMode::End); sub.set_max_width_chars(40);
            let pb = gtk::ProgressBar::new(); pb.set_fraction(if t.total > 0 { (t.downloaded as f64 / t.total as f64).min(1.0) } else if t.status == TaskStatus::Done { 1.0 } else { 0.0 }); pb.set_size_request(260, -1);
            let stat = gtk::Label::new(Some(&match t.status {
                TaskStatus::Queued => format!("排队中 · {}", t.message),
                TaskStatus::Downloading => t.message.clone(),
                TaskStatus::Done => format!("已完成 · {} · {}", if t.total > 0 { format!("{:.1} MB", t.total as f64 / 1048576.0) } else { String::new() }, t.message),
                TaskStatus::Error => format!("失败：{}", t.message),
            }));
            stat.set_halign(gtk::Align::Start); stat.set_line_wrap(true); stat.set_max_width_chars(50);
            stat.style_context().add_class(match t.status { TaskStatus::Done => "status-ok", TaskStatus::Error => "status-err", _ => "status-warn" });
            info.pack_start(&title, false, false, 0); info.pack_start(&sub, false, false, 0); info.pack_start(&pb, false, false, 0); info.pack_start(&stat, false, false, 0);
            row.pack_start(&info, true, true, 0);
            let dur = gtk::Label::new(Some(&fmt_duration(t.song.interval))); dur.style_context().add_class("small"); dur.style_context().add_class("dim"); row.pack_start(&dur, false, false, 0);
            let pb_btn = gtk::Button::with_label("▶"); pb_btn.style_context().add_class("icon-btn"); pb_btn.set_valign(gtk::Align::Center); pb_btn.set_tooltip_text(Some("播放并打开播放页")); pb_btn.set_sensitive(t.status == TaskStatus::Done);
            let rc = crate::ui::app_ref(); let task = t.clone();
            pb_btn.connect_clicked(move |_| {
                let mut a = rc.borrow_mut();
                if task.status == TaskStatus::Done {
                    let pt = track_from_unlock(&task.song, &task.output_path, &task.cover_path, &task.lyric_path, "");
                    crate::ui::start_play(&mut a, pt, Some(task.song.clone()), true);
                }
            });
            row.pack_start(&pb_btn, false, false, 0);
            if t.status == TaskStatus::Error {
                let rb = gtk::Button::with_label("重试"); rb.style_context().add_class("ghost"); rb.set_valign(gtk::Align::Center);
                let rc = crate::ui::app_ref(); let id = t.id.clone();
                rb.connect_clicked(move |_| { rc.borrow_mut().retry_task(&id); });
                row.pack_start(&rb, false, false, 0);
            }
            self.queue_box.pack_start(&row, false, false, 0);
        }
        let has_done = self.tasks.iter().any(|t| matches!(t.status, TaskStatus::Done | TaskStatus::Error));
        self.queue_clear.set_sensitive(has_done);
        self.queue_box.show_all();
    }
    pub fn clear_finished_tasks(&mut self) {
        self.tasks.retain(|t| matches!(t.status, TaskStatus::Queued | TaskStatus::Downloading));
        self.rebuild_queue(); self.update_nav_badge();
    }

    // ─────────── 本地音乐 ───────────
    pub fn reload_library(&mut self) {
        match library::scan(&self.settings.output_dir) {
            Ok(mut tracks) => {
                let order = db::load_order();
                library::sort_tracks(&mut tracks, &order);
                // 回填 added_at 到数据库
                for t in &tracks { db::save_added(&t.path, t.added_at); }
                db::rebuild_local_index(&tracks);
                self.lib_tracks = tracks;
            }
            Err(e) => { self.lib_tracks = Vec::new(); self.toast(&e); }
        }
        self.lib_sub.set_text(&self.settings.output_dir.clone());
        self.render_library();
    }
    pub fn render_library(&mut self) {
        for c in self.lib_list_box.children() { self.lib_list_box.remove(&c); }
        let filter = self.lib_filter.trim().to_lowercase();
        let tracks: Vec<LocalTrack> = self.lib_tracks.iter().filter(|t| {
            if filter.is_empty() { return true; }
            let (artist, title) = library::track_title_artist(&t.path, &t.name, "");
            format!("{} {} {}", t.name, artist, title).to_lowercase().contains(&filter)
        }).cloned().collect();
        if self.lib_tracks.is_empty() {
            let b = gtk::Box::new(gtk::Orientation::Vertical, 8); b.set_valign(gtk::Align::Center);
            let i = gtk::Label::new(None); i.set_markup("<span size='42000'>🎵</span>");
            let t = gtk::Label::new(Some("本地音乐还是空的")); t.style_context().add_class("section-title");
            let d = gtk::Label::new(Some("去「搜索下载」下载歌曲，或把音频放进下载目录的 music 文件夹")); d.style_context().add_class("small"); d.style_context().add_class("dim");
            b.pack_start(&i, false, false, 0); b.pack_start(&t, false, false, 0); b.pack_start(&d, false, false, 0);
            self.lib_list_box.pack_start(&b, true, true, 30); self.lib_list_box.show_all(); return;
        }
        if tracks.is_empty() {
            let b = gtk::Box::new(gtk::Orientation::Vertical, 8); b.set_valign(gtk::Align::Center);
            let t = gtk::Label::new(Some("没有匹配的歌曲")); t.style_context().add_class("section-title");
            let d = gtk::Label::new(Some("清空筛选词试试")); d.style_context().add_class("small"); d.style_context().add_class("dim");
            b.pack_start(&t, false, false, 0); b.pack_start(&d, false, false, 0);
            self.lib_list_box.pack_start(&b, true, true, 30); self.lib_list_box.show_all(); return;
        }
        if self.lib_group {
            use std::collections::BTreeMap;
            let mut groups: BTreeMap<String, Vec<LocalTrack>> = BTreeMap::new();
            for t in &tracks {
                let (artist, _) = library::track_title_artist(&t.path, &t.name, "");
                let artist = if artist.trim().is_empty() { "未知歌手".to_string() } else { artist };
                groups.entry(artist).or_default().push(t.clone());
            }
            for (artist, list) in groups {
                let h = gtk::Label::new(None);
                h.set_markup(&format!("<b>{}</b>  <span size='small'>{}</span>", glib::markup_escape_text(&artist), format!("{} 首", list.len())));
                h.set_halign(gtk::Align::Start); h.style_context().add_class("dim");
                self.lib_list_box.pack_start(&h, false, false, 4);
                for t in &list { let row = crate::ui::build_local_row(t, &tracks); self.lib_list_box.pack_start(&row, false, false, 0); }
            }
        } else {
            for t in &tracks { let row = crate::ui::build_local_row(t, &tracks); self.lib_list_box.pack_start(&row, false, false, 0); }
        }
        self.lib_list_box.show_all();
    }
    pub fn move_local_track(&mut self, from: usize, to: usize) {
        if from >= self.lib_tracks.len() || to >= self.lib_tracks.len() || from == to { return; }
        let it = self.lib_tracks.remove(from); self.lib_tracks.insert(to, it);
        let paths: Vec<String> = self.lib_tracks.iter().map(|t| t.path.clone()).collect();
        db::save_order(&paths);
        self.render_library();
    }
    pub fn delete_local(&mut self, path: &str) {
        match library::delete_track(path) {
            Ok(removed) => { self.toast(&format!("已删除 {} 个文件", removed.len())); self.reload_library(); }
            Err(e) => self.toast(&e),
        }
    }
    pub fn local_duplicates_report(&self) -> (usize, usize, Vec<DupGroup>) {
        let g = library::find_duplicates(&self.lib_tracks);
        let files: usize = g.iter().map(|x| x.files.len()).sum();
        (g.len(), files, g)
    }

    // ─────────── 最近播放 ───────────
    pub fn push_recent(&mut self, pt: &PlayTrack) {
        self.recent.retain(|x| x.path != pt.path);
        self.recent.insert(0, pt.clone());
        self.recent.truncate(200);
        save_json("recent.json", &self.recent_vec_json());
        if self.current_page == "recent" { self.rebuild_recent(); }
    }
    fn recent_vec_json(&self) -> Vec<serde_json::Value> {
        self.recent.iter().map(|t| serde_json::json!({ "path": t.path, "title": t.title, "artist": t.artist, "album": t.album, "cover": t.cover, "lyric": t.lyric, "fmt": t.fmt, "source": t.source })).collect()
    }
    pub fn load_recent_from_json(v: Vec<serde_json::Value>) -> Vec<PlayTrack> {
        v.into_iter().map(|x| PlayTrack { path: x["path"].as_str().unwrap_or("").into(), title: x["title"].as_str().unwrap_or("").into(), artist: x["artist"].as_str().unwrap_or("").into(), album: x["album"].as_str().unwrap_or("").into(), cover: x["cover"].as_str().map(|s| s.to_string()), lyric: x["lyric"].as_str().map(|s| s.to_string()), fmt: x["fmt"].as_str().unwrap_or("").into(), source: x["source"].as_str().unwrap_or("").into() }).collect()
    }
    pub fn rebuild_recent(&mut self) {
        for c in self.recent_box.children() { self.recent_box.remove(&c); }
        self.recent_sub.set_text(&format!("最近播放 {} 首 · 自动记住每首的续播进度", self.recent.len()));
        if self.recent.is_empty() {
            let b = gtk::Box::new(gtk::Orientation::Vertical, 8); b.set_valign(gtk::Align::Center);
            let i = gtk::Label::new(None); i.set_markup("<span size='42000'>🕘</span>");
            let t = gtk::Label::new(Some("还没有播放记录")); t.style_context().add_class("section-title");
            let d = gtk::Label::new(Some("播放任意歌曲后会出现在这里，点击可继续播放")); d.style_context().add_class("small"); d.style_context().add_class("dim");
            b.pack_start(&i, false, false, 0); b.pack_start(&t, false, false, 0); b.pack_start(&d, false, false, 0);
            self.recent_box.pack_start(&b, true, true, 30); self.recent_box.show_all(); return;
        }
        let list = self.recent.clone();
        for (i, t) in list.iter().enumerate() {
            let row = gtk::Box::new(gtk::Orientation::Horizontal, 12); row.style_context().add_class("row-card");
            let cover = cover_button(Some(t.cover.as_deref().unwrap_or("")), 44, &t.title);
            row.pack_start(&cover, false, false, 0);
            let info = gtk::Box::new(gtk::Orientation::Vertical, 2); info.set_valign(gtk::Align::Center);
            let title = gtk::Label::new(Some(&t.title)); title.set_halign(gtk::Align::Start); title.set_ellipsize(gtk::pango::EllipsizeMode::End); title.set_max_width_chars(36);
            let sub_text = match self.resume.get(&t.path) { Some(pos) if *pos > 0.5 => format!("{} · 上次播放到 {}", t.artist, fmt_duration(*pos as i64)), _ => format!("{} · {}", t.artist, if t.fmt.is_empty() { "本地" } else { &t.fmt }) };
            let sub = gtk::Label::new(Some(&sub_text)); sub.set_halign(gtk::Align::Start); sub.style_context().add_class("small"); sub.style_context().add_class("dim");
            info.pack_start(&title, false, false, 0); info.pack_start(&sub, false, false, 0);
            row.pack_start(&info, true, true, 0);
            let idx = gtk::Label::new(Some(&format!("{}", i + 1))); idx.style_context().add_class("small"); idx.style_context().add_class("dim"); row.pack_start(&idx, false, false, 0);
            let rc = crate::ui::app_ref(); let track = t.clone();
            let click = gtk::Button::with_label("▶"); click.style_context().add_class("icon-btn");
            click.connect_clicked(move |_| {
                let mut a = rc.borrow_mut();
                let q = a.recent.clone();
                let i = q.iter().position(|x| x.path == track.path).unwrap_or(0);
                a.play_queue = q; a.play_index = Some(i);
                crate::ui::play_queue_index(&mut a, i, true);
            });
            row.pack_start(&click, false, false, 0);
            let clean = gtk::Button::with_label("✕"); clean.style_context().add_class("icon-btn"); clean.set_tooltip_text(Some("从最近播放移除"));
            let rc = crate::ui::app_ref(); let path = t.path.clone();
            clean.connect_clicked(move |_| { let mut a = rc.borrow_mut(); a.recent.retain(|x| x.path != path); save_json("recent.json", &a.recent_vec_json()); a.rebuild_recent(); });
            row.pack_start(&clean, false, false, 0);
            self.recent_box.pack_start(&row, false, false, 0);
        }
        self.recent_box.show_all();
    }

    // ─────────── 歌单页面（重建入口在 views.rs） ───────────
    pub fn open_playlist(&mut self, pid: i64) {
        let pls = db::list_playlists();
        if let Some(p) = pls.iter().find(|p| p.id == pid) { self.pl_name = p.name.clone(); }
        self.pl_current = Some(pid);
        self.pl_filter.clear();
        crate::views::build_playlist_detail(self);
        self.pl_stack.set_visible_child_name("detail");
    }
    pub fn rebuild_playlists_home(&mut self) {
        self.pl_current = None;
        crate::views::build_playlist_home(self);
        self.pl_stack.set_visible_child_name("home");
    }

    // ─────────── 设置页面（在 views.rs） ───────────
    pub fn rebuild_settings(&mut self) { crate::views::build_settings(self); }
    pub fn rebuild_settings_if_needed(&mut self) { if self.current_page == "settings" && self.window.is_visible() { self.rebuild_settings(); } }

    // ─────────── 播放器 ───────────
    pub fn current_track(&self) -> Option<&PlayTrack> { self.play_index.and_then(|i| self.play_queue.get(i)) }
    pub fn refresh_playing_styles(&self) {
        let playing = self.ui_playing;
        for (i, (_, _, _)) in self.pv_lyrics.iter().enumerate() { let _ = i; }
        let ctx = self.pb_dot.style_context(); ctx.remove_class("dot-ok"); ctx.remove_class("dot-off"); ctx.add_class(if playing && self.current_track().is_some() { "dot-ok" } else { "dot-off" });
        self.pb_dot.set_text(if playing && self.current_track().is_some() { "●" } else { "○" });
        let mode_txt = match self.play_mode { 0 => "🔁 顺序", 1 => "🔀 随机", _ => "🔂 单曲" };
        self.pb_mode_btn.set_label(mode_txt);
        self.pv_mode_btn.set_label(mode_txt);
        let icon = if playing { "⏸" } else { "▶" };
        self.pb_play_btn.set_label(icon); self.pv_play_btn.set_label(icon);
    }
    pub fn mode_name(&self) -> String { match self.play_mode { 0 => "顺序播放".into(), 1 => "随机播放".into(), _ => "单曲循环".into() } }
    pub fn cycle_mode(&mut self) {
        self.play_mode = (self.play_mode + 1) % 3;
        save_json("ui_state.json", &serde_json::json!({ "theme": theme::key_name(theme::THEMES[self.theme_idx].key), "source": self.source, "qq_quality": self.search_quality_qq, "ne_quality": self.search_quality_ne, "mode": match self.play_mode { 1 => "shuffle", 2 => "repeat", _ => "order" } }));
        self.refresh_playing_styles();
        self.toast(&format!("播放模式：{}", self.mode_name()));
    }
    pub fn next_index(&self, auto: bool) -> Option<usize> {
        let len = self.play_queue.len(); if len == 0 { return None; }
        let cur = self.play_index.unwrap_or(0);
        match self.play_mode {
            2 if auto => Some(cur),
            1 => {
                if len == 1 { return Some(0); }
                let mut n = cur; let mut tries = 0;
                while n == cur && tries < 32 { n = (rand::random::<usize>()) % len; tries += 1; }
                Some(n)
            }
            _ => if cur + 1 < len { Some(cur + 1) } else { None },
        }
    }
    pub fn prev_index(&self) -> Option<usize> {
        let len = self.play_queue.len(); if len == 0 { return None; }
        let cur = self.play_index.unwrap_or(0);
        if self.play_mode == 1 { return Some(rand::random::<usize>() % len); }
        if cur > 0 { Some(cur - 1) } else { Some(len - 1) }
    }
    pub fn next_track(&mut self, auto: bool) {
        if let Some(cur) = self.current_track() {
            let snap = self.audio.snapshot();
            let p = if snap.duration > 0.0 && snap.position >= snap.duration - 0.5 { 0.0 } else { snap.position };
            self.resume.insert(cur.path.clone(), p); save_json("resume.json", &self.resume);
        }
        if let Some(i) = self.next_index(auto) { crate::ui::play_queue_index(self, i, false); }
        else if auto { self.audio.stop(); self.ui_playing = false; self.pb_progress.set_value(0.0); self.pb_time.set_text("0:00 / 0:00"); self.refresh_playing_styles(); for _ in self.pv_lyrics.iter() { break; } }
    }
    pub fn prev_track(&mut self) {
        if let Some(i) = self.prev_index() { crate::ui::play_queue_index(self, i, false); }
    }
    pub fn toggle_play(&mut self) {
        if self.current_track().is_none() { return; }
        let s = self.audio.snapshot();
        if s.ended { let i = self.play_index.unwrap_or(0); crate::ui::play_queue_index(self, i, false); return; }
        self.audio.toggle();
        self.ui_playing = !self.ui_playing;
        self.refresh_playing_styles();
    }
}

pub fn track_from_unlock(song: &Song, output_path: &str, cover_path: &str, lyric_path: &str, fmt: &str) -> PlayTrack {
    let stem = Path::new(output_path).file_stem().and_then(|s| s.to_str()).unwrap_or(&song.name);
    let (artist, title) = stem.split_once(" - ").map(|(a, b)| (a.trim().to_string(), b.trim().to_string())).unwrap_or_else(|| (song.singer_slash(), song.name.clone()));
    PlayTrack { path: output_path.to_string(), title, artist, album: song.album.name.clone(), cover: Some(cover_path.to_string()).filter(|s| !s.is_empty()), lyric: Some(lyric_path.to_string()).filter(|s| !s.is_empty()), fmt: fmt.to_string(), source: song.source.clone() }
}
pub fn track_from_local(t: &LocalTrack) -> PlayTrack {
    let (artist, title) = library::track_title_artist(&t.path, &t.name, "");
    PlayTrack { path: t.path.clone(), title, artist, album: String::new(), cover: t.cover.clone(), lyric: t.lyric.clone(), fmt: t.ext.clone(), source: t.source.clone() }
}
pub fn cover_button(url: Option<&str>, size: i32, alt: &str) -> gtk::Button {
    let b = gtk::Button::new();
    b.style_context().add_class("cover-frame");
    b.set_size_request(size, size);
    let mut loaded = false;
    if let Some(u) = url { if let Some(local) = resolve_cover_src(u) {
        if let Ok(pb) = gdk_pixbuf::Pixbuf::from_file_at_scale(&local, size, size, false) {
            let img = gtk::Image::from_pixbuf(Some(&pb)); b.add(&img); loaded = true;
        }
    } }
    if !loaded {
        let l = gtk::Label::new(Some(&alt.chars().next().map(|c| c.to_string()).unwrap_or_else(|| "♪".into())));
        l.style_context().add_class("cover-fallback"); l.set_size_request(size, size);
        b.add(&l);
    }
    b
}
pub fn load_image_into(img: &gtk::Image, fb: &gtk::Label, url: Option<&str>, size: i32, alt: &str) {
    let mut ok = false;
    if let Some(u) = url { if let Some(local) = resolve_cover_src(u) {
        if let Ok(pb) = gdk_pixbuf::Pixbuf::from_file_at_scale(&local, size, size, false) { img.set_from_pixbuf(Some(&pb)); img.show(); fb.hide(); ok = true; }
    } }
    if !ok { img.clear(); img.hide(); fb.set_text(&alt.chars().next().map(|c| c.to_string()).unwrap_or_else(|| "♪".into())); fb.show(); }
}
impl App {
    pub fn handle_bg(&mut self, ev: BgEvent) {
        match ev {
            BgEvent::Progress { id, dl, total } => {
                if let Some(t) = self.tasks.iter_mut().find(|t| t.id == id) {
                    t.downloaded = dl; if total > 0 { t.total = total; }
                    t.message = if t.total > 0 { format!("{:.1} / {:.1} MB · {}%", dl as f64 / 1048576.0, t.total as f64 / 1048576.0, (dl * 100 / t.total).min(100)) } else { format!("{:.1} MB", dl as f64 / 1048576.0) };
                }
                if self.current_page == "queue" { self.rebuild_queue(); }
            }
            BgEvent::SearchDone { seq, source, qtype, page, kw, append, result } => {
                if seq != self.search_seq { return; }
                self.search_loading = false; self.search_btn.set_label("搜索");
                match result {
                    Ok((songs, total, nextpage)) => {
                        if append { self.search_results.extend(songs); } else { self.search_results = songs; }
                        self.search_page = page; self.search_keyword = kw;
                        self.search_total = total.max(self.search_results.len() as i64);
                        self.search_has_next = nextpage > 0;
                        if self.search_results.is_empty() {
                            self.clear_search_results(); self.search_meta.hide(); self.search_more_btn.hide(); self.render_search_results(true);
                        } else {
                            self.update_song_rows();
                            self.search_meta.set_text(&format!("找到 {} 条结果 · 来自{} · 点封面播放会自动下载并打开播放页", self.search_total, if source == "qq" { "QQ 音乐" } else if source == "kuwo" { "酷我音乐" } else { "网易云音乐" }));
                            self.search_meta.show();
                        }
                        let _ = qtype;
                    }
                    Err(e) => {
                        if !append { self.search_results.clear(); self.clear_search_results(); }
                        self.update_song_rows();
                        self.search_more_btn.set_visible(self.search_has_next);
                        self.toast(&format!("搜索失败: {e}"));
                    }
                }
            }
            BgEvent::TaskDone { id, result } => {
                let mut done_data: Option<(Song, String, String, String, String)> = None;
                if let Some(t) = self.tasks.iter_mut().find(|t| t.id == id) {
                    match result {
                        Ok(r) => {
                            t.status = TaskStatus::Done; t.message = r.message.clone(); t.downloaded = r.size; if t.total < r.size { t.total = r.size; }
                            t.output_path = r.output_path.clone(); t.cover_path = r.cover_path.clone(); t.lyric_path = r.lyric_path.clone();
                            done_data = Some((t.song.clone(), r.output_path.clone(), r.cover_path.clone(), r.lyric_path.clone(), r.format.clone()));
                        }
                        Err(e) => { t.status = TaskStatus::Error; t.message = e; }
                    }
                }
                if let Some((song, out_path, cover, lyric, fmt)) = done_data {
                    db::save_source(&out_path, if song.source == "netease" { "netease" } else if song.source == "kuwo" { "kuwo" } else { "qq" });
                    // 回填歌单未下载占位
                    let pls: Vec<i64> = db::list_playlists().iter().map(|p| p.id).collect();
                    let q_code = if song.source == "netease" { self.search_quality_ne } else if song.source == "kuwo" { 0 } else { self.search_quality_qq };
                    let sz = song.quality_size(q_code);
                    for pid in pls {
                        for tr in db::playlist_tracks(pid) {
                            if !tr.downloaded && tr.songmid.as_deref() == Some(song.mid.as_str()) {
                                db::mark_track_downloaded(pid, &song.mid, &out_path, Some(cover.as_str()).filter(|s| !s.is_empty()), Some(lyric.as_str()).filter(|s| !s.is_empty()), &fmt, sz);
                            }
                        }
                    }
                    // 去重：同歌手+歌名保留更高音质
                    if let Ok(tracks) = library::scan(&self.settings.output_dir) {
                        let cur_info = tracks.iter().find(|t| t.path == out_path).map(|t| (t.song_key.clone(), t.path.clone(), library::quality_rank(&t.ext, t.size as i64)));
                        if let Some((ck, cp, cur_rank)) = cur_info {
                            let dup: Vec<LocalTrack> = tracks.into_iter().filter(|t| t.song_key == ck && t.path != cp).collect();
                            for d in dup {
                                if library::quality_rank(&d.ext, d.size as i64) < cur_rank { let _ = library::delete_track(&d.path); }
                            }
                        }
                    }
                    let req: String = load_json("autoplay_requests.json");
                    let should_autoplay = req == id;
                    if should_autoplay { save_json("autoplay_requests.json", &String::new()); }
                    self.rebuild_queue(); self.update_song_rows(); self.update_nav_badge();
                    if self.current_page == "library" { self.reload_library(); }
                    if self.current_page == "playlist" { if let Some(pid) = self.pl_current { self.open_playlist(pid); } else { self.rebuild_playlists_home(); } }
                    if should_autoplay {
                        let pt = track_from_unlock(&song, &out_path, &cover, &lyric, &fmt);
                        crate::ui::start_play(self, pt, Some(song), true);
                    }
                } else {
                    self.rebuild_queue(); self.update_song_rows(); self.update_nav_badge();
                }
                self.pump_downloads();
            }
            BgEvent::PlaylistsLoaded { source, result } => {
                match result {
                    Ok(list) => {
                        glib::idle_add_local_once(move || {
                            let rc = crate::ui::app_ref();
                            crate::views::show_import_list_dialog(&rc, &source, list);
                        });
                    }
                    Err(e) => self.toast(&format!("读取歌单失败: {e}")),
                }
            }
            BgEvent::ImportDone { pid, name, saved_cover, source: _, result } => {
                if !saved_cover.is_empty() { db::set_playlist_cover(pid, Some(&saved_cover)); }
                match result {
                    Ok(songs) => {
                        let local = library::scan(&self.settings.output_dir).unwrap_or_default();
                        let mut pending = 0usize; let mut matched_local = 0usize;
                        for s in &songs {
                            let singer = s.singer_slash();
                            let _ = db::insert_pending_track(pid, s, &singer, Some(saved_cover.as_str()).filter(|c| !c.is_empty()), false);
                            let key = library::song_key(&singer, &s.name);
                            if let Some(t) = local.iter().filter(|t| t.song_key == key).max_by_key(|t| library::quality_rank(&t.ext, t.size as i64)) {
                                db::mark_track_downloaded(pid, &s.mid, &t.path, t.cover.as_deref(), t.lyric.as_deref(), &t.ext, t.size as i64);
                                db::save_source(&t.path, if s.source == "netease" { "netease" } else if s.source == "kuwo" { "kuwo" } else { "qq" });
                                matched_local += 1;
                            } else { pending += 1; }
                        }
                        self.toast(&format!("已导入「{name}」{} 首（本地已有 {matched_local}，待下载 {pending}）", songs.len()));
                        if self.current_page == "playlist" { self.open_playlist(pid); } else { self.rebuild_playlists_home(); }
                    }
                    Err(e) => self.toast(&format!("导入歌单失败: {e}")),
                }
            }
            BgEvent::NeLoginDone { ne, from_dialog } => {
                if ne.found {
                    self.ne_login = ne.clone();
                    self.ne_ts = Some(Instant::now());
                    if from_dialog { net::save_ne_cred(&ne); }
                    self.refresh_login_ui(); self.refresh_search_source_ui();
                    self.toast(&format!("网易云登录成功：{}", ne.nickname));
                } else {
                    self.ne_login = ne.clone();
                    self.ne_ts = None;
                    self.refresh_login_ui();
                    self.toast(if ne.message.is_empty() { "网易云 MUSIC_U 无效或已过期" } else { &ne.message });
                }
            }
            BgEvent::CoverReady { url } => {
                if self.current_page == "search" && !self.search_results.is_empty() && self.search_results.iter().any(|s| s.cover() == url) {
                    self.update_song_rows();
                }
                if self.current_page == "queue" && self.tasks.iter().any(|t| t.song.cover() == url) {
                    self.rebuild_queue();
                }
                if let Some(cur) = self.current_track().cloned() {
                    if cur.cover.as_deref() == Some(url.as_str()) {
                        load_image_into(&self.pb_cover, &self.pb_cover_fb, cur.cover.as_deref(), 46, &cur.title);
                        if self.pv_box.is_visible() { load_image_into(&self.pv_cover, &self.pv_cover_fb, cur.cover.as_deref(), 330, &cur.title); }
                    }
                }
            }
        }
    }
}
