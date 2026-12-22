//! 数据模型与本地状态（收藏、观看进度、BMF 订阅、下载任务、播放记录、设置）。
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

pub const VERSION: &str = "2.0.0";
pub const UPSTREAM_VERSION: &str = "1.4.0+27";
pub const DEFAULT_API: &str = "https://api.bgm.tv";
pub const DEFAULT_SITE: &str = "https://bangumi.vip";
pub const DEFAULT_IMAGE: &str = "https://bgmimg.anibt.net";
pub const DEFAULT_MIKAN: &str = "https://mikanani.kas.pub";

pub fn data_dir() -> PathBuf {
    if let Ok(d) = std::env::var("BANGUMITODAY_DATA_DIR") {
        if !d.trim().is_empty() { return PathBuf::from(d); }
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".into());
    PathBuf::from(home).join(".local/share/bangumitoday-native")
}
pub fn covers_dir() -> PathBuf { data_dir().join("covers") }
pub fn downloads_dir() -> PathBuf { data_dir().join("downloads") }
pub fn state_path() -> PathBuf { data_dir().join("state.json") }

#[derive(Clone, Serialize, Deserialize)]
pub struct Settings {
    #[serde(default = "d_theme")]
    pub theme: String,
    #[serde(default = "d_accent")]
    pub accent: String,
    #[serde(default = "d_api")]
    pub api_base: String,
    #[serde(default = "d_site")]
    pub site_base: String,
    #[serde(default = "d_image")]
    pub image_base: String,
    #[serde(default = "d_mikan")]
    pub mikan_base: String,
    #[serde(default = "d_player")]
    pub player: String,
}
fn d_theme() -> String { "dark".into() }
fn d_accent() -> String { "#60cdff".into() }
fn d_api() -> String { DEFAULT_API.into() }
fn d_site() -> String { DEFAULT_SITE.into() }
fn d_image() -> String { DEFAULT_IMAGE.into() }
fn d_mikan() -> String { DEFAULT_MIKAN.into() }
fn d_player() -> String { "ffplay".into() }
impl Default for Settings {
    fn default() -> Self {
        Settings { theme: d_theme(), accent: d_accent(), api_base: d_api(), site_base: d_site(),
            image_base: d_image(), mikan_base: d_mikan(), player: d_player() }
    }
}

#[derive(Clone, Serialize, Deserialize, Default)]
pub struct CollectionEntry {
    pub subject_id: i64,
    pub title: String,
    pub name: String,
    pub cover: String,
    pub score: f64,
    pub date: String,
    pub platform: String,
    /// 0 未收藏，1 想看，2 看过，3 在看，4 搁置，5 抛弃
    pub status: u8,
    pub total_eps: i64,
    pub watched: Vec<i64>,
    pub updated_at: String,
}

#[derive(Clone, Serialize, Deserialize, Default)]
pub struct RssItem {
    pub title: String,
    pub link: String,
    pub torrent: String,
    pub magnet: String,
    pub pub_date: String,
    pub size: u64,
    pub author: String,
    pub category: String,
    pub group_name: String,
    pub resolution: String,
    pub language: String,
    pub subtitle: String,
    pub format: String,
    pub bgm_id: i64,
    pub release_id: String,
    pub source: String,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct BmfSub {
    pub id: u64,
    #[serde(default)]
    pub subject_id: i64,
    pub title: String,
    pub cover: String,
    pub rss_urls: Vec<String>,
    pub local_dir: String,
    #[serde(default = "d_true")]
    pub enabled: bool,
    #[serde(default)]
    pub last_fetch: String,
    #[serde(default)]
    pub latest: Vec<RssItem>,
}
fn d_true() -> bool { true }

#[derive(Clone, Serialize, Deserialize)]
pub struct DownloadTask {
    pub id: u64,
    pub title: String,
    pub url: String,
    pub kind: String,
    /// queued / running / done / failed / magnet
    pub status: String,
    pub path: String,
    pub total_bytes: u64,
    pub note: String,
    pub created_at: String,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct PlayRecord {
    pub subject_id: i64,
    pub subject_title: String,
    pub cover: String,
    pub ep: i64,
    pub file: String,
    pub title: String,
    pub updated_at: String,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct AccountInfo {
    pub token: String,
    pub user_id: i64,
    pub username: String,
    pub nickname: String,
    pub avatar: String,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct State {
    #[serde(default)]
    pub settings: Settings,
    #[serde(default)]
    pub collections: HashMap<String, CollectionEntry>,
    #[serde(default)]
    pub subscriptions: Vec<BmfSub>,
    #[serde(default)]
    pub downloads: Vec<DownloadTask>,
    #[serde(default)]
    pub history: Vec<PlayRecord>,
    #[serde(default)]
    pub account: Option<AccountInfo>,
}
impl Default for State {
    fn default() -> Self {
        State { settings: Settings::default(), collections: HashMap::new(), subscriptions: Vec::new(),
            downloads: Vec::new(), history: Vec::new(), account: None }
    }
}
impl State {
    pub fn load() -> State {
        let dir = data_dir();
        let _ = fs::create_dir_all(&dir);
        let _ = fs::create_dir_all(covers_dir());
        let _ = fs::create_dir_all(downloads_dir());
        fs::read_to_string(state_path()).ok()
            .and_then(|s| serde_json::from_str::<State>(&s).ok())
            .unwrap_or_default()
    }
    pub fn save(&self) {
        let _ = fs::create_dir_all(data_dir());
        if let Ok(s) = serde_json::to_string_pretty(self) {
            let tmp = state_path().with_extension("json.tmp");
            if fs::write(&tmp, s).is_ok() { let _ = fs::rename(tmp, state_path()); }
        }
    }
    pub fn collection(&self, id: i64) -> Option<&CollectionEntry> {
        self.collections.get(&id.to_string())
    }
    pub fn ensure_collection(&mut self, id: i64, title: &str, name: &str, cover: &str, score: f64,
                            date: &str, platform: &str, total_eps: i64) -> &mut CollectionEntry {
        let key = id.to_string();
        let now = chrono::Local::now().format("%Y-%m-%d %H:%M").to_string();
        self.collections.entry(key).or_insert_with(|| CollectionEntry {
            subject_id: id, title: title.to_string(), name: name.to_string(), cover: cover.to_string(),
            score, date: date.to_string(), platform: platform.to_string(), status: 1, total_eps,
            watched: Vec::new(), updated_at: now.clone(),
        })
    }
    pub fn watched_count(&self, id: i64) -> usize {
        self.collection(id).map(|c| c.watched.len()).unwrap_or(0)
    }
    pub fn is_watched(&self, id: i64, ep_id: i64) -> bool {
        self.collection(id).map(|c| c.watched.contains(&ep_id)).unwrap_or(false)
    }
    pub fn toggle_watched(&mut self, id: i64, ep_id: i64, meta: Option<(&str, &str, &str, f64, &str, &str, i64)>) {
        let exists = self.collection(id).is_some();
        if exists {
            let c = self.collections.get_mut(&id.to_string()).unwrap();
            if let Some(pos) = c.watched.iter().position(|x| *x == ep_id) { c.watched.remove(pos); }
            else {
                c.watched.push(ep_id);
                if c.status == 0 || c.status == 1 { c.status = 3; }
            }
            c.updated_at = chrono::Local::now().format("%Y-%m-%d %H:%M").to_string();
        } else if let Some((title, name, cover, score, date, platform, total)) = meta {
            let c = self.ensure_collection(id, title, name, cover, score, date, platform, total);
            c.status = 3;
            c.watched.push(ep_id);
        }
    }
    pub fn add_history(&mut self, rec: PlayRecord) {
        self.history.retain(|h| h.file != rec.file);
        self.history.insert(0, rec);
        if self.history.len() > 200 { self.history.truncate(200); }
    }
}

#[derive(Clone, Default, Debug)]
pub struct CalItem {
    pub id: i64, pub name: String, pub name_cn: String, pub summary: String,
    pub air_date: String, pub air_weekday: i32, pub score: f64, pub rating_total: i64,
    pub rank: i64, pub cover: String, pub doing: i64, pub total_eps: i64, pub eps: i64,
}
#[derive(Clone, Default, Debug)]
pub struct CalDay { pub weekday: i32, pub items: Vec<CalItem> }
#[derive(Clone, Default, Debug)]
pub struct CalendarData { pub days: Vec<CalDay>, pub source: String }

#[derive(Clone, Default, Debug)]
pub struct SubjectItem {
    pub id: i64, pub name: String, pub name_cn: String, pub short_summary: String,
    pub date: String, pub cover: String, pub eps: i64, pub total_eps: i64,
    pub score: f64, pub rating_total: i64, pub rank: i64, pub doing: i64,
    pub tags: Vec<String>, pub platform: String,
}
#[derive(Clone, Default, Debug)]
pub struct BrowsePage { pub total_pages: u32, pub items: Vec<SubjectItem>, pub source: String }

#[derive(Clone, Debug)]
pub struct SearchQuery {
    pub keyword: String, pub sort: String, pub types: Vec<i64>, pub tags: Vec<String>,
    pub date_from: String, pub date_to: String, pub rating_from: String, pub rating_to: String,
    pub rank_from: String, pub rank_to: String, pub nsfw: bool,
}
impl Default for SearchQuery {
    fn default() -> Self {
        SearchQuery { keyword: String::new(), sort: "match".into(), types: vec![2], tags: Vec::new(),
            date_from: String::new(), date_to: String::new(), rating_from: String::new(),
            rating_to: String::new(), rank_from: String::new(), rank_to: String::new(), nsfw: false }
    }
}
#[derive(Clone, Default, Debug)]
pub struct SearchPage { pub total: u32, pub items: Vec<SubjectItem>, pub source: String }

#[derive(Clone, Default, Debug)]
pub struct InfoboxItem { pub key: String, pub value: String }
#[derive(Clone, Default, Debug)]
pub struct Episode {
    pub id: i64, pub ep: f64, pub sort: f64, pub title: String, pub name: String,
    pub name_cn: String, pub airdate: String, pub duration: String, pub desc: String, pub ep_type: i64,
}
#[derive(Clone, Default, Debug)]
pub struct Relation { pub id: i64, pub relation: String, pub name: String, pub name_cn: String, pub cover: String, pub type_id: i64 }
#[derive(Clone, Default, Debug)]
pub struct Character { pub id: i64, pub name: String, pub relation: String, pub actors: String, pub cover: String }
#[derive(Clone, Default, Debug)]
pub struct SubjectDetail {
    pub id: i64, pub name: String, pub name_cn: String, pub summary: String, pub date: String,
    pub platform: String, pub cover: String, pub eps: i64, pub total_eps: i64,
    pub score: f64, pub rating_total: i64, pub rank: i64, pub scores: Vec<(i32, i64)>,
    pub infobox: Vec<InfoboxItem>, pub tags: Vec<(String, i64)>, pub collection_counts: Vec<(String, i64)>,
    pub nsfw: bool,
}
#[derive(Clone, Default, Debug)]
pub struct DetailBundle {
    pub detail: SubjectDetail, pub episodes: Vec<Episode>, pub relations: Vec<Relation>, pub characters: Vec<Character>,
}
#[derive(Clone, Default, Debug)]
pub struct AgItem {
    pub id: String, pub title: String, pub href: String, pub magnet: String, pub size: i64,
    pub created_at: String, pub fansub: String, pub publisher: String, pub kind: String,
}

pub fn status_label(s: u8) -> &'static str {
    match s { 1 => "想看", 2 => "看过", 3 => "在看", 4 => "搁置", 5 => "抛弃", _ => "未收藏" }
}
pub fn status_class(s: u8) -> &'static str {
    match s { 1 => "badge-wish", 2 => "badge-done2", 3 => "badge-doing", 4 => "badge-hold", 5 => "badge-drop", _ => "badge-ghost" }
}
pub fn rate_label(score: f64) -> &'static str {
    let labels = ["不忍直视", "很差", "差", "较差", "不过不失", "还行", "推荐", "力荐", "神作", "超神作"];
    let mut idx = score.floor() as i32 - 1;
    if idx < 0 { idx = 0; }
    if idx > 9 { idx = 9; }
    labels[idx as usize]
}
pub fn stars(score: f64) -> String {
    if score <= 0.0 { return "☆☆☆☆☆".into(); }
    let n = ((score / 10.0 * 5.0).round() as i32).clamp(0, 5) as usize;
    format!("{}{}", "★".repeat(n), "☆".repeat(5 - n))
}
pub fn fmt_bytes(b: u64) -> String {
    if b >= 1 << 30 { format!("{:.2} GB", b as f64 / (1u64 << 30) as f64) }
    else if b >= 1 << 20 { format!("{:.1} MB", b as f64 / (1u64 << 20) as f64) }
    else if b >= 1 << 10 { format!("{:.1} KB", b as f64 / 1024.0) }
    else if b == 0 { "—".into() } else { format!("{b} B") }
}
pub fn sanitize_name(s: &str) -> String {
    let cleaned: String = s.chars().map(|c| if matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' | '\n' | '\r') { '_' } else { c }).collect();
    let t = cleaned.trim().trim_matches('.').to_string();
    if t.is_empty() { "未命名".into() } else { t.chars().take(72).collect() }
}
pub fn strip_html(s: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    for c in s.chars() {
        match c { '<' => in_tag = true, '>' => in_tag = false, _ if !in_tag => out.push(c), _ => {} }
    }
    out.replace("&amp;", "&").replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&#39;", "'").replace("&nbsp;", " ")
        .split_whitespace().collect::<Vec<_>>().join(" ")
}
pub fn display_title(name: &str, name_cn: &str) -> String {
    if !name_cn.trim().is_empty() { name_cn.trim().to_string() } else { name.trim().to_string() }
}
pub fn video_ext_ok(path: &std::path::Path) -> bool {
    matches!(path.extension().and_then(|e| e.to_str()).map(|s| s.to_lowercase()).as_deref(),
        Some("mkv") | Some("mp4") | Some("avi") | Some("webm") | Some("mov") | Some("ts") | Some("flv") | Some("m4v"))
}
/// 扫描订阅目录（递归两层）获得本地视频文件。
pub fn scan_local_videos(dir: &str) -> Vec<PathBuf> {
    let mut out = Vec::new();
    fn walk(p: &std::path::Path, depth: u8, out: &mut Vec<PathBuf>) {
        if depth > 3 { return; }
        let Ok(rd) = fs::read_dir(p) else { return; };
        for e in rd.flatten() {
            let path = e.path();
            if path.is_dir() { walk(&path, depth + 1, out); }
            else if video_ext_ok(&path) { out.push(path); }
        }
    }
    let root = PathBuf::from(dir);
    if root.is_dir() { walk(&root, 0, &mut out); }
    out.sort();
    out
}
pub fn episode_number_from_name(name: &str) -> i64 {
    let re = regex::Regex::new(r"(?i)(?:E|EP|第)\s*(\d{1,3})(?:\s*[集话話])?").unwrap();
    if let Some(c) = re.captures(name) { if let Some(m) = c.get(1) { if let Ok(n) = m.as_str().parse::<i64>() { return n; } } }
    let re2 = regex::Regex::new(r"\[(\d{1,3})(?:v\d)?\]").unwrap();
    if let Some(c) = re2.captures(name) { if let Some(m) = c.get(1) { if let Ok(n) = m.as_str().parse::<i64>() { return n; } } }
    0
}