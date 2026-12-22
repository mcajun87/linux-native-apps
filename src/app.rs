//! BangumiToday 原生桌面壳体：纯 Rust + GTK3，不含 Electron / Flutter / WebView / WebKit / Python / 网页壳。
//! 视觉对照上游 Fluent UI 深色界面：紧凑侧栏、放送日历卡片、排行榜、条目详情、RSS/BMF、下载、播放与设置。
use crate::model::*;
use crate::net;
use gtk::prelude::*;
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::Duration;

#[derive(Clone, PartialEq, Debug)]
pub enum Page { Home, Search, Rss, Downloads, Collection, Playback, Settings, Nyaa, Subscribe, Mkv, Detail(i64) }

pub enum UiMsg {
    Image { url: String, res: Result<Vec<u8>, String> },
    Calendar { token: u64, res: Result<CalendarData, String> },
    Ranking { token: u64, res: Result<BrowsePage, String> },
    Search { token: u64, res: Result<SearchPage, String> },
    Detail { token: u64, id: i64, res: Result<DetailBundle, String> },
    Rss { token: u64, tab: String, res: Result<Vec<RssItem>, String>, base: String },
    Ag { token: u64, page: u32, res: Result<(Vec<AgItem>, u32), String> },
    BmfSub { id: u64, res: Result<Vec<RssItem>, String> },
    BmfDone,
    Download { id: u64, fin: Option<Result<u64, String>> },
    Account { ok: bool, msg: String, acc: Option<AccountInfo> },
    Sync { ok: bool, msg: String, entries: Vec<CollectionEntry> },
    Toast(String),
    Nyaa { token: u64, res: Result<Vec<crate::extra::NyaaItem>, String> },
    SubCheck { id: u64, res: Result<Vec<RssItem>, String> },
    MkvDone { res: Result<String, String> },
}

pub struct Ui {
    pub cal: Option<CalendarData>,
    pub cal_loading: bool,
    pub cal_err: String,
    pub cal_token: u64,
    pub cal_day: i32,
    pub cal_only_collected: bool,
    pub night_mode: bool,
    pub cal_src: String,

    pub show_ranking: bool,
    pub rank_sort: String,
    pub rank_page: u32,
    pub rank_year: Option<i32>,
    pub rank_month: Option<i32>,
    pub rank: Option<BrowsePage>,
    pub rank_loading: bool,
    pub rank_err: String,
    pub rank_token: u64,

    pub search: SearchQuery,
    pub search_page: u32,
    pub search_total: u32,
    pub search_data: Option<SearchPage>,
    pub search_loading: bool,
    pub search_err: String,
    pub search_token: u64,
    pub search_searched: bool,
    pub search_started: bool,

    pub detail: Option<DetailBundle>,
    pub detail_id: i64,
    pub detail_loading: bool,
    pub detail_err: String,
    pub detail_token: u64,
    pub detail_expanded_ep: Option<i64>,

    pub rss_tab: String,
    pub rss_query: String,
    pub rss_loading: bool,
    pub rss_err: String,
    pub rss_data: Vec<RssItem>,
    pub rss_base: String,
    pub rss_token: u64,
    pub rss_loaded_tab: String,
    pub ag_data: Vec<AgItem>,
    pub ag_pages: u32,
    pub ag_page: u32,
    pub ag_loading: bool,
    pub ag_err: String,
    pub ag_token: u64,
    pub comicat_cat: String,
    pub bmf_loading: bool,
    pub bmf_err: String,
    pub bmf_items: HashMap<u64, Vec<RssItem>>,
    pub rss_auto_loaded: bool,

    pub collection_filter: u8,
    pub playback_tab: String,
    pub playback_query: String,
    pub local_dir: String,
    pub local_files: Vec<String>,
    pub dl_query: String,
    pub settings_note: String,
    pub nyaa_query: String,
    pub nyaa_loading: bool,
    pub nyaa_err: String,
    pub nyaa_data: Vec<crate::extra::NyaaItem>,
    pub nyaa_token: u64,
    pub nyaa_searched: bool,
}
impl Default for Ui {
    fn default() -> Self {
        Ui { cal: None, cal_loading: false, cal_err: String::new(), cal_token: 0, cal_day: 0,
            cal_only_collected: false, night_mode: false, cal_src: String::new(),
            show_ranking: false, rank_sort: "trends".into(), rank_page: 1, rank_year: None, rank_month: None,
            rank: None, rank_loading: false, rank_err: String::new(), rank_token: 0,
            search: SearchQuery::default(), search_page: 1, search_total: 0, search_data: None,
            search_loading: false, search_err: String::new(), search_token: 0, search_searched: false, search_started: false,
            detail: None, detail_id: 0, detail_loading: false, detail_err: String::new(), detail_token: 0, detail_expanded_ep: None,
            rss_tab: "bmf".into(), rss_query: String::new(), rss_loading: false, rss_err: String::new(),
            rss_data: Vec::new(), rss_base: String::new(), rss_token: 0, rss_loaded_tab: String::new(),
            ag_data: Vec::new(), ag_pages: 1, ag_page: 1, ag_loading: false, ag_err: String::new(), ag_token: 0,
            comicat_cat: "全部".into(), bmf_loading: false, bmf_err: String::new(), bmf_items: HashMap::new(),
            rss_auto_loaded: false, collection_filter: 0, playback_tab: "history".into(), playback_query: String::new(),
            local_dir: String::new(), local_files: Vec::new(),
            dl_query: String::new(), settings_note: String::new(),
            nyaa_query: String::new(), nyaa_loading: false, nyaa_err: String::new(), nyaa_data: Vec::new(), nyaa_token: 0, nyaa_searched: false }
    }
}

pub struct App {
    pub window: gtk::Window,
    pub sidebar: gtk::Box,
    pub content: gtk::Box,
    pub css: gtk::CssProvider,
    pub state: RefCell<State>,
    pub page: RefCell<Page>,
    pub back: RefCell<Vec<Page>>,
    pub ui: RefCell<Ui>,
    pub tx: Sender<UiMsg>,
    pub rx: RefCell<Receiver<UiMsg>>,
    pub images: RefCell<HashMap<String, gdk_pixbuf::Pixbuf>>,
    pub image_widgets: RefCell<HashMap<String, Vec<(gtk::Image, i32, i32)>>>,
    pub image_pending: RefCell<HashSet<String>>,
    pub toast: gtk::Label,
    pub toast_gen: Cell<u32>,
    pub pinned: Cell<bool>,
    pub sub_rules: RefCell<Vec<crate::extra::SubRule>>,
    pub sub_running: RefCell<HashSet<u64>>,
}

fn hex_rgb(hex: &str) -> (u8, u8, u8) {
    let h = hex.trim().trim_start_matches('#');
    if h.len() >= 6 { (u8::from_str_radix(&h[0..2], 16).unwrap_or(96), u8::from_str_radix(&h[2..4], 16).unwrap_or(205), u8::from_str_radix(&h[4..6], 16).unwrap_or(255)) }
    else { (96, 205, 255) }
}
fn rgba(hex: &str, a: f32) -> String { let (r, g, b) = hex_rgb(hex); format!("rgba({r},{g},{b},{a:.2})") }
fn darken(hex: &str, f: f32) -> String {
    let (r, g, b) = hex_rgb(hex);
    format!("#{:02x}{:02x}{:02x}", (r as f32 * (1.0 - f)) as u8, (g as f32 * (1.0 - f)) as u8, (b as f32 * (1.0 - f)) as u8)
}
fn lighten(hex: &str, f: f32) -> String {
    let (r, g, b) = hex_rgb(hex);
    format!("#{:02x}{:02x}{:02x}", (r as f32 + (255.0 - r as f32) * f) as u8, (g as f32 + (255.0 - g as f32) * f) as u8, (b as f32 + (255.0 - b as f32) * f) as u8)
}

pub fn css_for(theme: &str, accent_hex: &str) -> String {
    let dark = theme != "light";
    let (bg, side, card, hover, elev, input, border, text, muted, dim) = if dark {
        ("#202020", "#1c1c1c", "#2b2b2b", "#333333", "#383838", "#1b1b1b", "#3c3c3c", "#ffffff", "#b9b9b9", "#858585")
    } else {
        ("#f3f3f3", "#ebebeb", "#ffffff", "#f5f5f5", "#eeeeee", "#ffffff", "#d7d7d7", "#1a1a1a", "#5b5b5b", "#8a8a8a")
    };
    let accent = accent_hex.to_string();
    let accent_hover = if dark { lighten(&accent, 0.15) } else { darken(&accent, 0.1) };
    let accent_text = if dark { accent.clone() } else { darken(&accent, 0.42) };
    let accent_fg = if dark { "#0b1d26".to_string() } else { "#ffffff".to_string() };
    let soft = rgba(&accent, if dark { 0.18 } else { 0.16 });
    let soft2 = rgba(&accent, if dark { 0.26 } else { 0.22 });
    format!(r#"
* {{ font-family: "Noto Sans CJK SC", "Noto Sans SC", "Microsoft YaHei UI", "Segoe UI", sans-serif; font-size: 13px; }}
window {{ background-color: {bg}; color: {text}; }}
button {{ box-shadow: none; text-shadow: none; outline: none; -gtk-icon-shadow: none; background-image: none; border: 1px solid transparent; min-height: 0; }}
button:focus {{ outline: none; }}
label {{ color: {text}; }}
label:disabled {{ color: {dim}; }}
.sidebar {{ background-color: {side}; border-right: 1px solid {border}; padding: 10px 6px 10px 6px; }}
.brand {{ font-size: 9px; color: {dim}; font-weight: 700; }}
.nav-btn {{ background: transparent; border: none; border-radius: 8px; padding: 8px 2px 7px 2px; color: {muted}; font-size: 11px; }}
.nav-btn:hover {{ background-color: {hover}; color: {text}; }}
.nav-btn label {{ color: {muted}; font-size: 11px; }}
.nav-btn:hover label {{ color: {text}; }}
.nav-btn-active {{ background-color: {soft}; border-left: 3px solid {accent}; border-radius: 8px; }}
.nav-btn-active label {{ color: {accent_text}; font-weight: 700; }}
.nav-glyph {{ font-size: 19px; }}
.nav-glyph label {{ font-size: 19px; }}
.nav-active-glyph label {{ color: {accent_text}; }}
.content {{ padding: 18px 24px 36px 24px; }}
.title {{ font-size: 23px; font-weight: 700; color: {text}; }}
.subtitle {{ font-size: 16px; font-weight: 600; color: {text}; }}
.h3 {{ font-size: 15px; font-weight: 700; color: {text}; }}
.caption {{ font-size: 12px; color: {muted}; }}
.muted {{ color: {muted}; font-size: 12px; }}
.dim {{ color: {dim}; font-size: 11px; }}
.accent-label {{ color: {accent_text}; font-weight: 700; }}
.card {{ background-color: {card}; border: 1px solid {border}; border-radius: 10px; }}
.pad-card {{ background-color: {card}; border: 1px solid {border}; border-radius: 10px; padding: 14px 16px; }}
.subcard {{ background-color: {elev}; border: 1px solid {border}; border-radius: 8px; padding: 12px 14px; }}
.item-card {{ background-color: {card}; border: 1px solid {border}; border-radius: 10px; padding: 12px; }}
.item-card:hover {{ background-color: {hover}; border-color: {soft2}; }}
.row-card {{ background-color: {card}; border: 1px solid {border}; border-radius: 8px; padding: 10px 12px; }}
.row-card:hover {{ background-color: {hover}; }}
.btn {{ background-color: {elev}; border: 1px solid {border}; border-radius: 6px; padding: 6px 12px; color: {text}; font-size: 12px; }}
.btn:hover {{ background-color: {hover}; border-color: {muted}; }}
.btn-primary {{ background-color: {accent}; border: 1px solid {accent}; border-radius: 6px; padding: 6px 14px; color: {accent_fg}; font-weight: 700; font-size: 12px; }}
.btn-primary label {{ color: {accent_fg}; font-weight: 700; font-size: 12px; }}
.btn-primary:hover {{ background-color: {accent_hover}; }}
.btn-soft {{ background-color: {soft}; border: 1px solid {soft2}; border-radius: 6px; padding: 5px 11px; color: {accent_text}; font-size: 12px; }}
.btn-soft label {{ color: {accent_text}; font-size: 12px; }}
.btn-soft:hover {{ background-color: {soft2}; }}
.btn-icon {{ background-color: {soft}; border: 1px solid {soft2}; border-radius: 6px; padding: 6px 9px; color: {accent_text}; font-size: 14px; min-width: 20px; }}
.btn-icon label {{ color: {accent_text}; font-size: 14px; }}
.btn-icon:hover {{ background-color: {soft2}; }}
.btn-ghost {{ background-color: transparent; border: 1px solid {border}; border-radius: 6px; padding: 5px 10px; color: {muted}; font-size: 12px; }}
.btn-ghost label {{ color: {muted}; font-size: 12px; }}
.btn-ghost:hover {{ background-color: {hover}; color: {text}; }}
.btn-ghost:hover label {{ color: {text}; }}
.btn-danger {{ background-color: transparent; border: 1px solid {border}; border-radius: 6px; padding: 5px 10px; color: #e06c68; font-size: 12px; }}
.btn-danger label {{ color: #e06c68; font-size: 12px; }}
.btn-danger:hover {{ background-color: {hover}; border-color: #e06c68; }}
.tab {{ background: transparent; border: none; border-radius: 0; padding: 9px 10px; color: {muted}; font-size: 14px; border-bottom: 2px solid transparent; }}
.tab label {{ color: {muted}; font-size: 14px; }}
.tab:hover {{ color: {text}; }}
.tab:hover label {{ color: {text}; }}
.tab-active {{ color: {accent_text}; font-weight: 700; border-bottom: 2px solid {accent}; }}
.tab-active label {{ color: {accent_text}; font-weight: 700; }}
.seg {{ background-color: {elev}; border: 1px solid {border}; border-radius: 6px; padding: 6px 13px; color: {muted}; font-size: 12px; }}
.seg label {{ color: {muted}; font-size: 12px; }}
.seg:hover {{ background-color: {hover}; }}
.seg-active {{ background-color: {soft}; border: 1px solid {accent}; color: {accent_text}; font-weight: 700; }}
.seg-active label {{ color: {accent_text}; font-weight: 700; }}
.input {{ background-color: {input}; border: 1px solid {border}; border-radius: 6px; padding: 6px 10px; color: {text}; font-size: 13px; caret-color: {accent_text}; }}
.input:focus {{ border-color: {accent}; }}
.input selection {{ background-color: {accent}; color: {accent_fg}; }}
.entry-small {{ padding: 4px 8px; font-size: 12px; }}
.combo {{ background-color: {input}; border: 1px solid {border}; border-radius: 6px; padding: 2px 6px; color: {text}; min-height: 28px; }}
.combo button {{ padding: 1px 8px; color: {text}; background: transparent; border: none; }}
.combo label {{ color: {text}; font-size: 12px; }}
.chip {{ background-color: {elev}; border: 1px solid {border}; border-radius: 999px; padding: 4px 10px; color: {muted}; font-size: 11px; }}
.chip label {{ color: {muted}; font-size: 11px; }}
.chip:hover {{ background-color: {hover}; }}
.chip-active {{ background-color: {soft}; border: 1px solid {accent}; border-radius: 999px; padding: 4px 10px; color: {accent_text}; font-size: 11px; }}
.chip-active label {{ color: {accent_text}; font-size: 11px; }}
.badge {{ border-radius: 4px; padding: 2px 7px; font-size: 10px; font-weight: 700; }}
.badge-wish {{ background-color: #3b4a6b; color: #cfe0ff; }}
.badge-done2 {{ background-color: #1f5d3a; color: #c9f5d9; }}
.badge-doing {{ background-color: {soft2}; color: {accent_text}; }}
.badge-hold {{ background-color: #5b4a2b; color: #ffe2b0; }}
.badge-drop {{ background-color: #5c2c2c; color: #ffd0d0; }}
.badge-ghost {{ background-color: {elev}; border: 1px solid {border}; color: {muted}; }}
.badge-hot {{ background-color: {accent}; color: {accent_fg}; }}
.badge-src {{ background-color: {elev}; border: 1px solid {border}; color: {muted}; }}
.stars {{ color: #60cdff; font-size: 13px; letter-spacing: 1px; }}
.score-num {{ font-size: 18px; font-weight: 700; color: {text}; }}
.meta-pill {{ background-color: {elev}; border-radius: 4px; padding: 2px 6px; color: {muted}; font-size: 11px; }}
.banner-info {{ background-color: {elev}; border: 1px solid {border}; border-radius: 8px; padding: 9px 12px; color: {muted}; font-size: 12px; }}
.banner-info label {{ color: {muted}; font-size: 12px; }}
.banner-error {{ background-color: rgba(209,52,56,0.16); border: 1px solid #a33a3a; border-radius: 8px; padding: 10px 14px; color: #ffb3b0; font-size: 12px; }}
.banner-error label {{ color: #ffb3b0; font-size: 12px; }}
.banner-accent {{ background-color: {soft}; border: 1px solid {soft2}; border-radius: 8px; padding: 9px 12px; color: {accent_text}; font-size: 12px; }}
.banner-accent label {{ color: {accent_text}; font-size: 12px; }}
.empty-title {{ font-size: 20px; font-weight: 700; color: {text}; }}
.section-title {{ font-size: 17px; font-weight: 700; color: {text}; }}
.day-num {{ font-size: 28px; font-weight: 700; color: {text}; }}
.day-pill {{ background-color: {soft}; border-radius: 4px; padding: 2px 7px; color: {accent_text}; font-size: 11px; font-weight: 700; }}
.day-pill label {{ color: {accent_text}; font-size: 11px; font-weight: 700; }}
.divider {{ background-color: {border}; min-height: 1px; }}
dialog, dialog.background, dialog .dialog-vbox {{ background-color: {bg}; color: {text}; }}
dialog label {{ color: {text}; }}
dialog button {{ background-color: {elev}; border: 1px solid {border}; border-radius: 6px; padding: 6px 14px; color: {text}; font-size: 12px; }}
dialog button label {{ color: {text}; }}
dialog button:hover {{ background-color: {hover}; }}
dialog button.suggested-action {{ background-color: {accent}; border-color: {accent}; }}
dialog button.suggested-action label {{ color: {accent_fg}; font-weight: 700; }}
textview, textview text {{ background-color: {input}; color: {text}; }}
dialog scrolledwindow {{ background-color: {input}; border: 1px solid {border}; border-radius: 6px; }}
.toast {{ background-color: {elev}; border: 1px solid {border}; border-radius: 8px; padding: 8px 16px; color: {text}; font-size: 12px; }}
.progress trough {{ background-color: {elev}; border-radius: 4px; min-height: 6px; border: 1px solid {border}; }}
.progress progress {{ background-color: {accent}; border-radius: 4px; min-height: 6px; }}
.setting-card {{ background-color: {card}; border: 1px solid {border}; border-radius: 10px; padding: 16px 18px; }}
.setting-title {{ font-size: 15px; font-weight: 700; color: {text}; }}
.setting-sub {{ font-size: 12px; color: {muted}; }}
.swatch {{ border-radius: 999px; min-width: 22px; min-height: 22px; padding: 0; border: 1px solid {border}; }}
.swatch-active {{ border: 2px solid {text}; }}
.app-badge {{ background-color: {accent}; border-radius: 12px; padding: 18px; }}
.app-badge label {{ color: #ffffff; }}
.badge-btn {{ background-color: rgba(255,255,255,0.16); border-radius: 6px; padding: 5px 10px; color: #ffffff; font-size: 12px; }}
.badge-btn label {{ color: #ffffff; font-size: 12px; }}
.badge-btn:hover {{ background-color: rgba(255,255,255,0.28); }}
.desc-box {{ background-color: {card}; border: 1px solid {border}; border-radius: 8px; padding: 12px 14px; }}
.desc-box label {{ color: {muted}; font-size: 13px; }}
.link {{ background: transparent; border: none; padding: 0; color: {accent_text}; font-size: 12px; }}
.link label {{ color: {accent_text}; font-size: 12px; }}
.hour-bar {{ background-color: {accent}; border-radius: 3px; min-height: 8px; }}
.rank-no {{ color: {accent_text}; font-weight: 800; font-size: 15px; }}
.rss-title {{ font-size: 13px; font-weight: 600; color: {text}; }}
.rss-meta {{ font-size: 11px; color: {dim}; }}
.cover-fallback {{ background-color: {elev}; border-radius: 6px; }}
.detail-score {{ font-size: 34px; font-weight: 700; color: {text}; }}
.flat-link {{ background: transparent; border: none; padding: 0; }}
.fab {{ background-color: {accent}; border-radius: 999px; padding: 10px 16px; color: {accent_fg}; font-weight: 700; }}
.fab label {{ color: {accent_fg}; font-weight: 700; }}
.fab:hover {{ background-color: {accent_hover}; }}
"#)
}

pub fn effective_theme(pref: &str) -> &'static str {
    if pref == "light" { return "light"; }
    if pref == "dark" { return "dark"; }
    if let Ok(v) = std::env::var("GTK_THEME") { if v.to_lowercase().contains("dark") { return "dark"; } }
    if let Some(s) = gtk::Settings::default() { if let Some(n) = s.gtk_theme_name() { if n.to_lowercase().contains("dark") { return "dark"; } } }
    "light"
}

pub fn lbl(text: &str, class: &str) -> gtk::Label {
    let l = gtk::Label::new(Some(text));
    l.set_xalign(0.0);
    l.set_line_wrap(true);
    for c in class.split_whitespace() { l.style_context().add_class(c); }
    l
}
pub fn lbl_selectable(text: &str, class: &str) -> gtk::Label {
    let l = lbl(text, class);
    l.set_selectable(true);
    l
}
pub fn btn(text: &str, class: &str) -> gtk::Button {
    let b = gtk::Button::with_label(text);
    for c in class.split_whitespace() { b.style_context().add_class(c); }
    b.set_halign(gtk::Align::Start);
    b
}
pub fn vbox(spacing: i32) -> gtk::Box { gtk::Box::new(gtk::Orientation::Vertical, spacing) }
pub fn hbox(spacing: i32) -> gtk::Box { gtk::Box::new(gtk::Orientation::Horizontal, spacing) }
pub fn spacer() -> gtk::Box { let b = gtk::Box::new(gtk::Orientation::Horizontal, 0); b.set_hexpand(true); b }
pub fn clear(container: &gtk::Container) { while let Some(child) = container.children().first().cloned() { container.remove(&child); } }
pub fn entry(text: &str, placeholder: &str, class: &str) -> gtk::Entry {
    let e = gtk::Entry::new();
    e.set_text(text);
    e.set_placeholder_text(Some(placeholder));
    for c in class.split_whitespace() { e.style_context().add_class(c); }
    e.set_hexpand(true);
    e
}
pub fn make_combo(items: &[&str], active: usize) -> gtk::ComboBoxText {
    let c = gtk::ComboBoxText::new();
    for it in items { c.append_text(it); }
    c.set_active(Some(active as u32));
    c.style_context().add_class("combo");
    c
}
pub fn divider() -> gtk::Box { let b = vbox(0); b.style_context().add_class("divider"); b.set_size_request(-1, 1); b }
pub fn badge(text: &str, class: &str) -> gtk::Label {
    let l = gtk::Label::new(Some(text));
    l.set_xalign(0.5);
    for c in class.split_whitespace() { l.style_context().add_class(c); }
    l
}
pub fn placeholder_pixbuf(w: i32, h: i32) -> gdk_pixbuf::Pixbuf {
    let pb = gdk_pixbuf::Pixbuf::new(gdk_pixbuf::Colorspace::Rgb, false, 8, w.max(1), h.max(1)).unwrap();
    pb.fill(0x2e2e34ff);
    pb
}
pub fn strip_newlines(s: &str) -> String { s.split_whitespace().collect::<Vec<_>>().join(" ") }

impl App {
    pub fn new() -> Rc<App> {
        let state = State::load();
        net::set_api_base(&state.settings.api_base);
        let accent = state.settings.accent.clone();
        let theme = effective_theme(&state.settings.theme);
        let css = gtk::CssProvider::new();
        if let Err(e) = css.load_from_data(css_for(theme, &accent).as_bytes()) { eprintln!("CSS ERROR: {e}"); }
        if let Some(screen) = gtk::gdk::Screen::default() {
            gtk::StyleContext::add_provider_for_screen(&screen, &css, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
        }
        let window = gtk::Window::new(gtk::WindowType::Toplevel);
        window.set_title("BangumiToday");
        window.set_default_size(1280, 820);
        window.set_size_request(1060, 680);
        if let Ok(pb) = gdk_pixbuf::Pixbuf::from_read(&include_bytes!("../assets/app-icon.png")[..]) { window.set_icon(Some(&pb)); }
        let root = gtk::Grid::new();
        root.set_hexpand(true); root.set_vexpand(true);
        let sidebar = vbox(4);
        sidebar.set_size_request(92, -1);
        sidebar.set_halign(gtk::Align::Start);
        sidebar.style_context().add_class("sidebar");
        let right = vbox(0);
        right.set_hexpand(true);
        let scroll = gtk::ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
        scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
        scroll.set_vexpand(true); scroll.set_hexpand(true);
        let content = vbox(14);
        content.style_context().add_class("content");
        content.set_hexpand(true);
        let viewport = gtk::Viewport::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
        viewport.add(&content);
        scroll.add(&viewport);
        let toast = lbl("", "toast");
        toast.set_halign(gtk::Align::Center);
        toast.set_margin_top(6); toast.set_margin_bottom(10);
        toast.set_no_show_all(true); toast.set_visible(false);
        right.pack_start(&scroll, true, true, 0);
        right.pack_start(&toast, false, false, 0);
        root.attach(&sidebar, 0, 0, 1, 1);
        root.attach(&right, 1, 0, 1, 1);
        window.add(&root);
        let (tx, rx) = channel();
        let app = Rc::new(App {
            window, sidebar, content, css, state: RefCell::new(state), page: RefCell::new(Page::Home),
            back: RefCell::new(Vec::new()), ui: RefCell::new(Ui::default()), tx, rx: RefCell::new(rx),
            images: RefCell::new(HashMap::new()), image_widgets: RefCell::new(HashMap::new()),
            image_pending: RefCell::new(HashSet::new()), toast, toast_gen: Cell::new(0), pinned: Cell::new(false),
            sub_rules: RefCell::new(crate::extra::load_rules()), sub_running: RefCell::new(HashSet::new()),
        });
        {
            let a = app.clone();
            app.window.connect_key_press_event(move |_, ev| {
                let key = ev.keyval().name().map(|n| n.to_string().to_lowercase()).unwrap_or_default();
                if key == "escape" { a.go_back(); return gtk::glib::Propagation::Stop; }
                gtk::glib::Propagation::Proceed
            });
        }
        app.build_sidebar();
        app.render();
        app.window.show_all();
        app.install_pump();
        app.install_sub_timer();
        app.load_calendar(false);
        app
    }

    pub fn apply_theme(&self) {
        let st = self.state.borrow();
        let theme = effective_theme(&st.settings.theme);
        if let Err(e) = self.css.load_from_data(css_for(theme, &st.settings.accent).as_bytes()) { eprintln!("CSS ERROR: {e}"); }
    }

    pub fn toast(&self, msg: &str) {
        self.toast.set_text(msg);
        self.toast.set_visible(true);
        let gen = self.toast_gen.get() + 1; self.toast_gen.set(gen);
        let t = self.toast.clone(); let g = self.toast_gen.clone();
        gtk::glib::timeout_add_local_once(Duration::from_millis(3200), move || { if g.get() == gen { t.set_visible(false); } });
    }

    pub fn go_back(self: &Rc<Self>) {
        let prev = self.back.borrow_mut().pop();
        if let Some(p) = prev { self.page.replace(p); self.render(); }
    }

    pub fn navigate(self: &Rc<Self>, page: Page) {
        let cur = self.page.borrow().clone();
        if cur == page { return; }
        if !matches!(cur, Page::Detail(_)) { self.back.borrow_mut().push(cur); }
        self.page.replace(page.clone());
        if matches!(page, Page::Home) {
            let ui = self.ui.borrow();
            let need = ui.cal.is_none() && !ui.cal_loading;
            drop(ui);
            if need { self.load_calendar(false); }
        }
        if matches!(page, Page::Rss) {
            let ui = self.ui.borrow();
            let need = !ui.rss_auto_loaded;
            drop(ui);
            if need { self.ui.borrow_mut().rss_auto_loaded = true; self.load_bmf(); }
        }
        if matches!(page, Page::Collection) {
            self.collection_enter();
        }
        self.render();
    }

    pub fn build_sidebar(self: &Rc<Self>) {
        clear(self.sidebar.upcast_ref::<gtk::Container>());
        let logo = gtk::Image::from_pixbuf(Some(&gdk_pixbuf::Pixbuf::from_read(&include_bytes!("../assets/icon.png")[..]).unwrap()));
        logo.set_margin_top(4); logo.set_margin_bottom(5); logo.set_halign(gtk::Align::Center);
        self.sidebar.pack_start(&logo, false, false, 0);
        let page = self.page.borrow().clone();
        let active_home = matches!(page, Page::Home);
        let active_rss = matches!(page, Page::Rss);
        let active_dl = matches!(page, Page::Downloads);
        let active_col = matches!(page, Page::Collection) || matches!(page, Page::Detail(_)) && false;
        let active_play = matches!(page, Page::Playback);
        let active_set = matches!(page, Page::Settings);
        let active_nyaa = matches!(page, Page::Nyaa);
        let active_sub = matches!(page, Page::Subscribe);
        let active_mkv = matches!(page, Page::Mkv);
        let col_label = self.state.borrow().account.as_ref().map(|a| if a.nickname.is_empty() { a.username.clone() } else { a.nickname.clone() }).unwrap_or_else(|| "未登录".into());
        let col_short: String = col_label.chars().take(5).collect();
        let entries: Vec<(&str, &str, Page, bool)> = vec![
            ("▦", "Bangumi", Page::Home, active_home),
            ("◎", "RSS & BMF", Page::Rss, active_rss),
            ("⇩", "下载管理", Page::Downloads, active_dl),
            ("◉", &col_short, Page::Collection, active_col),
            ("▶", "播放", Page::Playback, active_play),
            ("⌕", "Nyaa 资源", Page::Nyaa, active_nyaa),
            ("☍", "追番订阅", Page::Subscribe, active_sub),
            ("⇄", "MKV 工坊", Page::Mkv, active_mkv),
        ];
        for (glyph, text, target, active) in entries {
            let b = gtk::Button::new();
            b.set_relief(gtk::ReliefStyle::None);
            b.style_context().add_class("nav-btn");
            if active { b.style_context().add_class("nav-btn-active"); }
            let vb = vbox(3);
            vb.set_halign(gtk::Align::Center);
            let g = lbl(glyph, "nav-glyph");
            g.set_xalign(0.5);
            if active { g.style_context().add_class("nav-active-glyph"); }
            let t = lbl(text, "");
            t.set_xalign(0.5);
            t.set_ellipsize(gtk::pango::EllipsizeMode::End);
            t.set_max_width_chars(12);
            vb.pack_start(&g, false, false, 0);
            vb.pack_start(&t, false, false, 0);
            b.add(&vb);
            let a = self.clone();
            let target2 = target.clone();
            b.connect_clicked(move |_| a.navigate(target2.clone()));
            self.sidebar.pack_start(&b, false, false, 0);
        }
        let sp = vbox(0); sp.set_vexpand(true); self.sidebar.pack_start(&sp, true, true, 0);
        // 主题模式
        let mode = self.state.borrow().settings.theme.clone();
        let (mglyph, mlabel) = match mode.as_str() { "light" => ("☀", "浅色模式"), "dark" => ("☾", "深色模式"), _ => ("◐", "跟随系统") };
        let tb = gtk::Button::new();
        tb.set_relief(gtk::ReliefStyle::None); tb.style_context().add_class("nav-btn");
        let tvb = vbox(3); tvb.set_halign(gtk::Align::Center);
        let tg = lbl(mglyph, "nav-glyph"); tg.set_xalign(0.5);
        let tl = lbl(mlabel, ""); tl.set_xalign(0.5);
        tvb.pack_start(&tg, false, false, 0); tvb.pack_start(&tl, false, false, 0); tb.add(&tvb);
        { let a = self.clone(); tb.connect_clicked(move |_| {
            let next = match a.state.borrow().settings.theme.as_str() { "dark" => "light", "light" => "system", _ => "dark" };
            a.state.borrow_mut().settings.theme = next.to_string(); a.state.borrow().save(); a.apply_theme(); a.build_sidebar(); a.render();
            let label = match next { "dark" => "已切换为深色模式", "light" => "已切换为浅色模式", _ => "已切换为跟随系统" };
            a.toast(label);
        }); }
        self.sidebar.pack_start(&tb, false, false, 0);
        let sb = gtk::Button::new();
        sb.set_relief(gtk::ReliefStyle::None); sb.style_context().add_class("nav-btn");
        if active_set { sb.style_context().add_class("nav-btn-active"); }
        let svb = vbox(3); svb.set_halign(gtk::Align::Center);
        let sg = lbl("⚙", "nav-glyph"); sg.set_xalign(0.5);
        if active_set { sg.style_context().add_class("nav-active-glyph"); }
        let sl = lbl("应用设置", ""); sl.set_xalign(0.5);
        svb.pack_start(&sg, false, false, 0); svb.pack_start(&sl, false, false, 0); sb.add(&svb);
        { let a = self.clone(); sb.connect_clicked(move |_| a.navigate(Page::Settings)); }
        self.sidebar.pack_start(&sb, false, false, 0);
        self.sidebar.show_all();
    }

    pub fn render(self: &Rc<Self>) {
        self.image_widgets.borrow_mut().clear();
        self.build_sidebar();
        let ui = self.ui.borrow();
        // 只在页面重建时清空内容
        clear(self.content.upcast_ref::<gtk::Container>());
        drop(ui);
        let page = self.page.borrow().clone();
        match page {
            Page::Home => self.render_home(),
            Page::Search => self.render_search(),
            Page::Rss => self.render_rss(),
            Page::Downloads => self.render_downloads(),
            Page::Collection => self.render_collection(),
            Page::Playback => self.render_playback(),
            Page::Settings => self.render_settings(),
            Page::Nyaa => self.render_nyaa(),
            Page::Subscribe => self.render_subscribe(),
            Page::Mkv => self.render_mkv(),
            Page::Detail(id) => self.render_detail(id),
        }
        self.content.show_all();
    }

    pub fn page_header(&self, title: &str, subtitle: &str) -> gtk::Box {
        let row = hbox(12);
        let vb = vbox(2);
        vb.pack_start(&lbl(title, "title"), false, false, 0);
        if !subtitle.is_empty() { vb.pack_start(&lbl(subtitle, "caption"), false, false, 0); }
        row.pack_start(&vb, false, false, 0);
        row
    }

    pub fn attach_cover(&self, image: &gtk::Image, url: &str, w: i32, h: i32) {
        if url.trim().is_empty() { image.set_from_pixbuf(Some(&placeholder_pixbuf(w, h))); return; }
        if let Some(pb) = self.images.borrow().get(url) {
            let scaled = pb.scale_simple(w, h, gdk_pixbuf::InterpType::Bilinear).unwrap_or_else(|| pb.clone());
            image.set_from_pixbuf(Some(&scaled)); return;
        }
        image.set_from_pixbuf(Some(&placeholder_pixbuf(w, h)));
        self.image_widgets.borrow_mut().entry(url.to_string()).or_default().push((image.clone(), w, h));
        let mut pending = self.image_pending.borrow_mut();
        if !pending.contains(url) {
            pending.insert(url.to_string());
            let url2 = url.to_string(); let tx = self.tx.clone();
            drop(pending);
            std::thread::spawn(move || { let res = net::fetch_cover(&url2); let _ = tx.send(UiMsg::Image { url: url2, res }); });
        }
    }

    pub fn cover_image(&self, url: &str, w: i32, h: i32) -> gtk::Image {
        let img = gtk::Image::new();
        img.set_size_request(w, h);
        img.set_halign(gtk::Align::Start);
        img.set_valign(gtk::Align::Start);
        self.attach_cover(&img, url, w, h);
        img
    }

    pub fn install_pump(self: &Rc<App>) {
        let a = self.clone();
        gtk::glib::timeout_add_local(Duration::from_millis(70), move || { a.pump(); gtk::glib::ControlFlow::Continue });
    }

    /// 每 60 秒检查一次到期的订阅规则（默认 30 分钟轮询一次，对应 AniPlay 的自动追番）
    pub fn install_sub_timer(self: &Rc<App>) {
        let a = self.clone();
        gtk::glib::timeout_add_local(Duration::from_secs(60), move || {
            let now = chrono::Utc::now().timestamp();
            let due: Vec<u64> = a.sub_rules.borrow().iter().filter(|r| r.enabled && (r.last_ts == 0 || now - r.last_ts >= 1800)).map(|r| r.id).collect();
            for id in due { a.spawn_sub_check(id); }
            gtk::glib::ControlFlow::Continue
        });
    }

    pub fn spawn_sub_check(self: &Rc<App>, id: u64) {
        if !self.sub_running.borrow_mut().insert(id) { return; }
        let Some(rule) = self.sub_rules.borrow().iter().find(|r| r.id == id).cloned() else { self.sub_running.borrow_mut().remove(&id); return; };
        let settings = self.state.borrow().settings.clone();
        let tx = self.tx.clone();
        std::thread::spawn(move || { let res = crate::extra::check_rule(&rule, &settings); let _ = tx.send(UiMsg::SubCheck { id, res }); });
    }

    pub fn pump(self: &Rc<Self>) {
        let msgs: Vec<UiMsg> = { let rx = self.rx.borrow(); let mut v = Vec::new(); while let Ok(m) = rx.try_recv() { v.push(m); } v };
        if msgs.is_empty() { return; }
        let mut need_render = false;
        let mut need_sidebar = false;
        for msg in msgs {
            match msg {
                UiMsg::Image { url, res } => {
                    self.image_pending.borrow_mut().remove(&url);
                    if let Ok(bytes) = res {
                        if let Ok(pb) = gdk_pixbuf::Pixbuf::from_read(std::io::Cursor::new(bytes)) {
                            self.images.borrow_mut().insert(url.clone(), pb.clone());
                            if let Some(list) = self.image_widgets.borrow_mut().remove(&url) {
                                for (img, w, h) in list {
                                    if let Some(s) = pb.scale_simple(w, h, gdk_pixbuf::InterpType::Bilinear) { img.set_from_pixbuf(Some(&s)); }
                                }
                            }
                        }
                    }
                }
                UiMsg::Calendar { token, res } => {
                    let mut ui = self.ui.borrow_mut();
                    if token != ui.cal_token { continue; }
                    ui.cal_loading = false;
                    match res {
                        Ok(mut data) => {
                            ui.cal_src = data.source.clone();
                            data.days.sort_by_key(|d| d.weekday);
                            ui.cal = Some(data);
                            ui.cal_err.clear();
                            if ui.cal_day == 0 { ui.cal_day = current_weekday(ui.night_mode); }
                        }
                        Err(e) => { ui.cal_err = e; }
                    }
                    drop(ui); need_render = true;
                }
                UiMsg::Ranking { token, res } => {
                    let mut ui = self.ui.borrow_mut();
                    if token != ui.rank_token { continue; }
                    ui.rank_loading = false;
                    match res { Ok(d) => { ui.rank = Some(d); ui.rank_err.clear(); } Err(e) => { ui.rank_err = e; } }
                    drop(ui); need_render = true;
                }
                UiMsg::Search { token, res } => {
                    let mut ui = self.ui.borrow_mut();
                    if token != ui.search_token { continue; }
                    ui.search_loading = false;
                    match res {
                        Ok(d) => { ui.search_total = d.total; ui.search_data = Some(d); ui.search_err.clear(); }
                        Err(e) => { ui.search_err = e; ui.search_data = None; }
                    }
                    drop(ui); need_render = true;
                }
                UiMsg::Detail { token, id, res } => {
                    let mut ui = self.ui.borrow_mut();
                    if token != ui.detail_token { continue; }
                    ui.detail_loading = false;
                    if ui.detail_id == id {
                        match res { Ok(b) => { ui.detail = Some(b); ui.detail_err.clear(); } Err(e) => { ui.detail = None; ui.detail_err = e; } }
                    }
                    drop(ui); need_render = true;
                }
                UiMsg::Rss { token, tab, res, base } => {
                    let mut ui = self.ui.borrow_mut();
                    if token != ui.rss_token || tab != ui.rss_tab { continue; }
                    ui.rss_loading = false;
                    match res { Ok(items) => { ui.rss_data = items; ui.rss_base = base; ui.rss_err.clear(); } Err(e) => { ui.rss_data.clear(); ui.rss_err = e; } }
                    ui.rss_loaded_tab = tab;
                    drop(ui); need_render = true;
                }
                UiMsg::Ag { token, page, res } => {
                    let mut ui = self.ui.borrow_mut();
                    if token != ui.ag_token { continue; }
                    ui.ag_loading = false; ui.ag_page = page;
                    match res { Ok((items, pages)) => { ui.ag_data = items; ui.ag_pages = pages.max(1); ui.ag_err.clear(); } Err(e) => { ui.ag_data.clear(); ui.ag_err = e; } }
                    drop(ui); need_render = true;
                }
                UiMsg::BmfSub { id, res } => {
                    if let Ok(items) = res {
                        self.ui.borrow_mut().bmf_items.insert(id, items.clone());
                        let mut st = self.state.borrow_mut();
                        let now = chrono::Local::now().format("%Y-%m-%d %H:%M").to_string();
                        if let Some(sub) = st.subscriptions.iter_mut().find(|s| s.id == id) {
                            sub.latest = items.into_iter().take(30).collect();
                            sub.last_fetch = now;
                        }
                        st.save();
                    }
                }
                UiMsg::BmfDone => { self.ui.borrow_mut().bmf_loading = false; need_render = true; }
                UiMsg::Download { id, fin } => {
                    if let Some(res) = fin {
                        let mut st = self.state.borrow_mut();
                        if let Some(t) = st.downloads.iter_mut().find(|t| t.id == id) {
                            match res {
                                Ok(bytes) => { t.status = "done".into(); t.total_bytes = bytes; t.note = if t.kind == "magnet" { "已完成 · aria2c 磁力任务结束（文件在下载目录）".into() } else { format!("已完成 · {}", fmt_bytes(bytes)) }; }
                                Err(e) => { t.status = "failed".into(); t.note = e; }
                            }
                        }
                        st.save();
                        drop(st);
                        self.toast("下载任务已结束");
                        if matches!(*self.page.borrow(), Page::Downloads) { need_render = true; }
                    }
                }
                UiMsg::Account { ok, msg, acc } => {
                    if ok { if let Some(a) = acc { self.state.borrow_mut().account = Some(a); self.state.borrow().save(); need_sidebar = true; } }
                    self.toast(&msg);
                    need_render = true;
                }
                UiMsg::Nyaa { token, res } => {
                    let mut ui = self.ui.borrow_mut();
                    if token == ui.nyaa_token {
                        ui.nyaa_loading = false; ui.nyaa_searched = true;
                        match res { Ok(v) => { ui.nyaa_data = v; ui.nyaa_err.clear(); } Err(e) => { ui.nyaa_data.clear(); ui.nyaa_err = e; } }
                    }
                    drop(ui); need_render = true;
                }
                UiMsg::SubCheck { id, res } => {
                    self.sub_running.borrow_mut().remove(&id);
                    let now = chrono::Local::now().format("%Y-%m-%d %H:%M").to_string();
                    let ts = chrono::Utc::now().timestamp();
                    match res {
                        Ok(items) => {
                            let mut downloads: Vec<(String, String)> = Vec::new();
                            {
                                let mut rules = self.sub_rules.borrow_mut();
                                if let Some(r) = rules.iter_mut().find(|r| r.id == id) {
                                    for it in &items {
                                        let key = if !it.torrent.trim().is_empty() { it.torrent.clone() } else if !it.link.trim().is_empty() { it.link.clone() } else { it.title.clone() };
                                        if !r.seen.contains(&key) { r.seen.push(key); }
                                        let url = if !it.torrent.trim().is_empty() { it.torrent.clone() } else if it.magnet.starts_with("magnet:") { it.magnet.clone() } else { it.link.clone() };
                                        if !url.is_empty() { downloads.push((it.title.clone(), url)); }
                                    }
                                    r.last_check = now.clone(); r.last_ts = ts; r.download_count += items.len() as u32;
                                }
                                crate::extra::save_rules(&rules);
                            }
                            for (title, url) in downloads { self.start_download(&title, &url, if url.starts_with("magnet:") { "magnet" } else { "torrent" }, &format!("{}.torrent", sanitize_name(&title))); }
                            if matches!(*self.page.borrow(), Page::Subscribe) { need_render = true; }
                        }
                        Err(e) => { self.toast(&format!("订阅检查失败：{e}")); }
                    }
                }
                UiMsg::MkvDone { res } => {
                    match res { Ok(msg) => self.toast(&msg), Err(e) => self.toast(&format!("合并失败：{e}")) }
                }
                UiMsg::Toast(msg) => { self.toast(&msg); }
                UiMsg::Sync { ok, msg, entries } => {
                    if ok {
                        let mut st = self.state.borrow_mut();
                        for e in entries {
                            let key = e.subject_id.to_string();
                            let watched = st.collections.get(&key).map(|c| c.watched.clone()).unwrap_or_default();
                            let mut ne = e; ne.watched = watched;
                            st.collections.insert(key, ne);
                        }
                        st.save();
                    }
                    drop(ok);
                    self.toast(&msg);
                    need_render = true;
                }
            }
        }
        if need_sidebar { self.build_sidebar(); }
        if need_render { self.render(); }
    }
}

pub fn current_weekday(night_mode: bool) -> i32 {
    use chrono::{Datelike, Timelike};
    let now = chrono::Local::now();
    let mut d = now.weekday().num_days_from_monday() as i32 + 1;
    if night_mode && now.hour() < 6 { d -= 1; if d == 0 { d = 7; } }
    d
}
pub fn weekday_cn(d: i32) -> &'static str { match d { 1 => "周一", 2 => "周二", 3 => "周三", 4 => "周四", 5 => "周五", 6 => "周六", 7 => "周日", _ => "" } }
pub fn week_date(d: i32) -> chrono::NaiveDate {
    use chrono::{Datelike, Duration};
    let today = chrono::Local::now().date_naive();
    let mon = today - Duration::days(today.weekday().num_days_from_monday() as i64);
    mon + Duration::days((d.max(1) - 1) as i64)
}