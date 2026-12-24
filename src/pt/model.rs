//! 数据模型：对应上游 lib/models/app_models.dart（TorrentItem / MemberProfile / SiteConfig /
//! DownloadTask / AggregateSearchSettings / CookieCloudConfig / WebDAVConfig 等）。
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;

fn d_true() -> bool { true }
fn d_500() -> u64 { 500 }
fn d_60() -> u32 { 60 }

// ═══════════════ 优惠类型 ═══════════════
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum DiscountType {
    Normal, Free, TwoXUp, TwoXFree, TwoX50, Zero,
    P10, P20, P30, P40, P50, P60, P70, P80, P90,
}
impl Default for DiscountType { fn default() -> Self { DiscountType::Normal } }
impl DiscountType {
    pub fn code(&self) -> &'static str {
        match self {
            DiscountType::Normal => "NORMAL", DiscountType::Free => "FREE", DiscountType::TwoXUp => "2xUP",
            DiscountType::TwoXFree => "2xFREE", DiscountType::TwoX50 => "2x50%", DiscountType::Zero => "ZERO",
            DiscountType::P10 => "PERCENT_10", DiscountType::P20 => "PERCENT_20", DiscountType::P30 => "PERCENT_30",
            DiscountType::P40 => "PERCENT_40", DiscountType::P50 => "PERCENT_50", DiscountType::P60 => "PERCENT_60",
            DiscountType::P70 => "PERCENT_70", DiscountType::P80 => "PERCENT_80", DiscountType::P90 => "PERCENT_90",
        }
    }
    pub fn display(&self) -> &'static str {
        match self {
            DiscountType::Normal => "", DiscountType::Free => "FREE", DiscountType::TwoXUp => "2xUP",
            DiscountType::TwoXFree => "2xFREE", DiscountType::TwoX50 => "2x50%", DiscountType::Zero => "0",
            DiscountType::P10 => "10%", DiscountType::P20 => "20%", DiscountType::P30 => "30%", DiscountType::P40 => "40%",
            DiscountType::P50 => "50%", DiscountType::P60 => "60%", DiscountType::P70 => "70%", DiscountType::P80 => "80%", DiscountType::P90 => "90%",
        }
    }
    /// green / yellow / blue / none —— 对应上游 DiscountColorType
    pub fn color_kind(&self) -> &'static str {
        match self {
            DiscountType::Normal => "none",
            DiscountType::Free | DiscountType::TwoXUp | DiscountType::TwoXFree => "green",
            DiscountType::Zero => "blue",
            _ => "yellow",
        }
    }
    /// 兼容 NexusPHP / M-Team / NexusPHP API 的促销文本
    pub fn parse(raw: &str) -> DiscountType {
        let s = raw.trim();
        let l = s.to_lowercase();
        if s.is_empty() { return DiscountType::Normal; }
        match s {
            "FREE" => return DiscountType::Free, "2xUP" => return DiscountType::TwoXUp,
            "2xFREE" | "Free*2" | "2XFREE" => return DiscountType::TwoXFree,
            "2x50%" => return DiscountType::TwoX50, "ZERO" => return DiscountType::Zero, "NORMAL" => return DiscountType::Normal,
            "PERCENT_10" => return DiscountType::P10, "PERCENT_20" => return DiscountType::P20, "PERCENT_30" => return DiscountType::P30,
            "PERCENT_40" => return DiscountType::P40, "PERCENT_50" => return DiscountType::P50, "PERCENT_60" => return DiscountType::P60,
            "PERCENT_70" => return DiscountType::P70, "PERCENT_80" => return DiscountType::P80, "PERCENT_90" => return DiscountType::P90,
            _ => {}
        }
        if l == "normal" || l == "普通" || l == "none" || l == "-" { return DiscountType::Normal; }
        if l.contains("2x") && (l.contains("free") || l.contains("免费")) { return DiscountType::TwoXFree; }
        if l.contains("2x") && l.contains("50") { return DiscountType::TwoX50; }
        if l == "2x" || l.contains("2xup") || l.contains("2x上传") { return DiscountType::TwoXUp; }
        if l.contains("free") || l.contains("免费") { return DiscountType::Free; }
        if l.contains("30%") || l.contains("70%off") { return DiscountType::P30; }
        if l.contains("50%") { return DiscountType::P50; }
        if l == "0" || l.contains("0%") || l.contains("zero") { return DiscountType::Zero; }
        for (n, d) in [(10, DiscountType::P10), (20, DiscountType::P20), (40, DiscountType::P40), (60, DiscountType::P60), (70, DiscountType::P70), (80, DiscountType::P80), (90, DiscountType::P90)] {
            if l.contains(&format!("{n}%")) { return d; }
        }
        DiscountType::Normal
    }
}

// ═══════════════ 标签 ═══════════════
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum TagType { Hot, Official, Chinese, ChineseTraditional, Mandarin, Diy, Complete, Zero, Ep, FourK, EightK, R1080p, Hdr, Vr, H265, WebDl, Dovi, BluRay }
impl TagType {
    pub const ALL: [TagType; 18] = [TagType::Hot, TagType::Official, TagType::Chinese, TagType::ChineseTraditional, TagType::Mandarin, TagType::Diy,
        TagType::Complete, TagType::Zero, TagType::Ep, TagType::FourK, TagType::EightK, TagType::R1080p, TagType::Hdr, TagType::Vr, TagType::H265, TagType::WebDl, TagType::Dovi, TagType::BluRay];
    pub fn key(&self) -> &'static str {
        match self {
            TagType::Hot => "hot", TagType::Official => "official", TagType::Chinese => "chinese", TagType::ChineseTraditional => "chinese_traditional",
            TagType::Mandarin => "mandarin", TagType::Diy => "diy", TagType::Complete => "complete", TagType::Zero => "zero", TagType::Ep => "ep",
            TagType::FourK => "4k", TagType::EightK => "8k", TagType::R1080p => "1080p", TagType::Hdr => "hdr", TagType::Vr => "vr", TagType::H265 => "h265",
            TagType::WebDl => "webdl", TagType::Dovi => "dovi", TagType::BluRay => "bluray",
        }
    }
    pub fn content(&self) -> &'static str {
        match self {
            TagType::Hot => "HOT", TagType::Official => "官方", TagType::Chinese => "中字", TagType::ChineseTraditional => "繁体",
            TagType::Mandarin => "国语", TagType::Diy => "DIY", TagType::Complete => "完结", TagType::Zero => "零魔", TagType::Ep => "分集",
            TagType::FourK => "4K", TagType::EightK => "8K", TagType::R1080p => "1080p", TagType::Hdr => "HDR", TagType::Vr => "VR", TagType::H265 => "H265",
            TagType::WebDl => "WEB-DL", TagType::Dovi => "DOVI", TagType::BluRay => "Blu-ray",
        }
    }
    pub fn color(&self) -> &'static str {
        match self {
            TagType::Hot => "#FF803B", TagType::Official => "#4C82AF", TagType::Chinese | TagType::ChineseTraditional => "#2E9E5B",
            TagType::Mandarin => "#3178D6", TagType::Diy => "#8D5B3A", TagType::Complete | TagType::Ep => "#6E08CE",
            TagType::Zero => "#04A4EF", TagType::FourK => "#F08A24", TagType::EightK => "#19B5C9", TagType::R1080p => "#3178D6",
            TagType::Hdr => "#8352D6", TagType::Vr => "#5B5BD6", TagType::H265 => "#33A2D9", TagType::WebDl => "#A229B2",
            TagType::Dovi => "#E24B8A", TagType::BluRay => "#D94848",
        }
    }
    pub fn pattern(&self) -> Option<&'static str> {
        Some(match self {
            TagType::Hot | TagType::Official | TagType::Mandarin | TagType::Diy | TagType::Zero => return None,
            TagType::Chinese => r"中字|中文字幕|簡繁|简繁",
            TagType::ChineseTraditional => r"繁体|繁體|繁中",
            TagType::Complete => r"\b完结\b|全[^\s]+集",
            TagType::Ep => r"\bEP\d*\b|S\d+E\d+|E\d+\-E\d+|第[^\s]+集",
            TagType::FourK => r"\b4K\b|\b2160p\b",
            TagType::EightK => r"\b8K\b",
            TagType::R1080p => r"\b1080p\b|(?:\d+)?x1080",
            TagType::Hdr => r"\bHDR\b|\bHDR10\b",
            TagType::Vr => r"(?i)【vr】|［vr］|\[vr\]|\bvr\b",
            TagType::H265 => r"(?i)\bH\.?265\b|\bHEVC\b|\bx265\b",
            TagType::WebDl => r"(?i)\bWEB-DL\b|\bWEBDL\b|\bWEB\.DL\b",
            TagType::Dovi => r"\bDOVI\b|Dolby Vision|\bDV\b|杜比",
            TagType::BluRay => r"(?i)\bblu-ray\b|\bbluray\b",
        })
    }
    pub fn match_text(text: &str, mapping: Option<&HashMap<String, String>>) -> Vec<TagType> {
        let mut out = Vec::new();
        for t in Self::ALL {
            if t == TagType::Hot || t == TagType::Official { continue; }
            if let Some(p) = t.pattern() {
                if regex::Regex::new(p).map(|r| r.is_match(text)).unwrap_or(false) { out.push(t); }
            }
        }
        if let Some(m) = mapping {
            for (k, v) in m {
                if text.contains(k.as_str()) {
                    if let Some(t) = Self::from_map_value(v) { if !out.contains(&t) { out.push(t); } }
                }
            }
        }
        out
    }
    pub fn from_map_value(v: &str) -> Option<TagType> {
        let l = v.to_lowercase();
        for t in Self::ALL {
            if t.key() == l || t.content().to_lowercase() == l { return Some(t); }
        }
        None
    }
}

// ═══════════════ 站点类型 ═══════════════
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SiteType { #[serde(rename = "M-Team")] MTeam, NexusPHP, NexusPHPWeb, Web, RousiPro, Gazelle, Unit3D, PigGo }
impl Default for SiteType { fn default() -> Self { SiteType::NexusPHPWeb } }
impl SiteType {
    pub fn from_str(s: &str) -> SiteType {
        match s.trim() { "M-Team" => SiteType::MTeam, "NexusPHP" => SiteType::NexusPHP, "NexusPHPWeb" => SiteType::NexusPHPWeb, "Web" => SiteType::Web,
            "RousiPro" => SiteType::RousiPro, "Gazelle" => SiteType::Gazelle, "Unit3D" => SiteType::Unit3D, "PigGo" => SiteType::PigGo, _ => SiteType::NexusPHPWeb }
    }
    pub fn as_str(&self) -> &'static str {
        match self { SiteType::MTeam => "M-Team", SiteType::NexusPHP => "NexusPHP", SiteType::NexusPHPWeb => "NexusPHPWeb", SiteType::Web => "Web",
            SiteType::RousiPro => "RousiPro", SiteType::Gazelle => "Gazelle", SiteType::Unit3D => "Unit3D", SiteType::PigGo => "PigGo" }
    }
    pub fn all_names() -> [&'static str; 8] { ["NexusPHPWeb", "M-Team", "NexusPHP", "RousiPro", "Gazelle", "Unit3D", "PigGo", "Web"] }
    /// 凭据标签（与上游凭据输入框一致）
    pub fn credential_label(&self) -> &'static str {
        match self { SiteType::MTeam => "API Key（x-api-key）", SiteType::NexusPHP => "API 访问令牌（Bearer）", SiteType::NexusPHPWeb => "Cookie（包含 uid/passkey 等）",
            SiteType::Web => "Cookie", SiteType::RousiPro => "paaskey / API Key", SiteType::Gazelle => "Cookie（包含 uid/passkey/authkey）", SiteType::Unit3D => "API Key（Bearer）", SiteType::PigGo => "存取令牌" }
    }
    pub fn credential_field(&self) -> &'static str { match self { SiteType::MTeam | SiteType::RousiPro | SiteType::Unit3D | SiteType::PigGo => "apiKey", _ => "cookie" } }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct FeatureFlags {
    #[serde(default = "d_true", alias = "userProfile")] pub support_member_profile: bool,
    #[serde(default = "d_true")] pub torrent_search: bool,
    #[serde(default = "d_true")] pub torrent_detail: bool,
    #[serde(default = "d_true")] pub download: bool,
    #[serde(default = "d_true")] pub favorites: bool,
    #[serde(default = "d_true")] pub category_search: bool,
    #[serde(default = "d_true")] pub advanced_search: bool,
    #[serde(default = "d_true")] pub native_detail: bool,
    #[serde(default)] pub download_history: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct SearchCategoryConfig {
    #[serde(default)] pub id: String,
    #[serde(default)] pub display_name: String,
    #[serde(default)] pub parameters: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SiteConfig {
    pub id: String,
    pub name: String,
    #[serde(default)] pub base_url: String,
    #[serde(default)] pub api_key: String,
    #[serde(default)] pub pass_key: String,
    #[serde(default)] pub auth_key: String,
    #[serde(default)] pub cookie: String,
    #[serde(default)] pub user_id: String,
    #[serde(default)] pub site_type: SiteType,
    #[serde(default = "d_true")] pub is_active: bool,
    #[serde(default)] pub search_categories: Vec<SearchCategoryConfig>,
    #[serde(default)] pub features: FeatureFlags,
    #[serde(default)] pub template_id: String,
    #[serde(default)] pub site_color: String,
    #[serde(default = "d_500")] pub operation_interval_ms: u64,
    #[serde(default)] pub info_finder: Option<Value>,
    #[serde(default)] pub request: Option<Value>,
    #[serde(default)] pub discount_mapping: HashMap<String, String>,
    #[serde(default)] pub tag_mapping: HashMap<String, String>,
    #[serde(default)] pub icon: String,
    #[serde(default)] pub username: String,
}
impl SiteConfig {
    pub fn base(&self) -> String { self.base_url.trim().trim_end_matches('/').to_string() }
    pub fn host(&self) -> String {
        let b = self.base();
        let b = b.split("://").nth(1).unwrap_or(&b);
        let h = b.split('/').next().unwrap_or("");
        if let Some(rest) = h.strip_prefix('[') { if let Some(end) = rest.find(']') { return rest[..end].to_string(); } }
        match h.rfind(':') { Some(i) if h.matches(':').count() == 1 => h[..i].to_string(), _ => h.to_string() }
    }
    pub fn cred(&self) -> &str {
        match self.site_type { SiteType::MTeam | SiteType::RousiPro | SiteType::Unit3D | SiteType::PigGo => if !self.api_key.is_empty() { &self.api_key } else { &self.cookie }, SiteType::NexusPHP => if !self.api_key.is_empty() { &self.api_key } else { &self.cookie }, _ => if !self.cookie.is_empty() { &self.cookie } else { &self.api_key } }
    }
}

// ═══════════════ 种子 / 资料 ═══════════════
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct TorrentItem {
    pub id: String, pub name: String, #[serde(default)] pub small_descr: String,
    #[serde(default)] pub discount: DiscountType, #[serde(default)] pub discount_end_time: String,
    #[serde(default)] pub download_url: String, #[serde(default)] pub detail_url: String, #[serde(default)] pub description: String,
    #[serde(default)] pub seeders: i64, #[serde(default)] pub leechers: i64, #[serde(default)] pub size_bytes: i64,
    #[serde(default)] pub image_list: Vec<String>, #[serde(default)] pub cover: String,
    #[serde(default)] pub download_status: String, // "" | downloading | completed
    #[serde(default)] pub collection: bool, #[serde(default)] pub created_date: String,
    #[serde(default)] pub douban_rating: String, #[serde(default)] pub imdb_rating: String,
    #[serde(default)] pub is_top: bool, #[serde(default)] pub tags: Vec<TagType>,
    #[serde(default)] pub comments: i64, #[serde(default)] pub site_id: String, #[serde(default)] pub site_name: String,
}
impl TorrentItem {
    pub fn size_text(&self) -> String { fmt_bytes(self.size_bytes) }
}
pub fn fmt_bytes(b: i64) -> String {
    if b <= 0 { return "0 B".into(); }
    let units = ["B", "KB", "MB", "GB", "TB", "PB"];
    let mut v = b as f64; let mut i = 0;
    while v >= 1024.0 && i < units.len() - 1 { v /= 1024.0; i += 1; }
    if i == 0 { format!("{} {}", b, units[0]) } else { format!("{:.2} {}", v, units[i]) }
}
pub fn parse_size(s: &str) -> i64 {
    let t = s.trim().replace(',', "");
    let re = regex::Regex::new(r"(?i)([0-9]+(?:\.[0-9]+)?)\s*(PB|TB|GB|MB|KB|B|TiB|GiB|MiB|KiB)").unwrap();
    if let Some(c) = re.captures(&t) {
        let v: f64 = c[1].parse().unwrap_or(0.0);
        let m = match c[2].to_uppercase().chars().next().unwrap_or('B') { 'P' => 1024f64.powi(5), 'T' => 1024f64.powi(4), 'G' => 1024f64.powi(3), 'M' => 1024f64.powi(2), 'K' => 1024f64, _ => 1.0 };
        return (v * m) as i64;
    }
    t.parse().unwrap_or(0)
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct TorrentSearchResult { pub page_number: i64, pub page_size: i64, pub total: i64, pub total_pages: i64, pub items: Vec<TorrentItem> }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct MemberProfile {
    pub username: String, pub bonus: f64, pub share_rate: f64,
    pub uploaded_bytes: i64, pub downloaded_bytes: i64,
    pub user_id: String, pub pass_key: String, pub auth_key: String,
    pub last_access: String, pub bonus_per_hour: f64, pub seeding_size_bytes: i64,
    #[serde(default)] pub fetched_at: String,
}
impl MemberProfile {
    pub fn uploaded_text(&self) -> String { fmt_bytes(self.uploaded_bytes) }
    pub fn downloaded_text(&self) -> String { fmt_bytes(self.downloaded_bytes) }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct TorrentComment { pub author: String, pub content: String, pub time: String }

// ═══════════════ 下载器 ═══════════════
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum DownloaderType { #[serde(rename = "qbittorrent")] Qbittorrent, #[serde(rename = "transmission")] Transmission, #[serde(rename = "rutorrent")] Rutorrent }
impl Default for DownloaderType { fn default() -> Self { DownloaderType::Qbittorrent } }
impl DownloaderType {
    pub fn as_str(&self) -> &'static str { match self { DownloaderType::Qbittorrent => "qbittorrent", DownloaderType::Transmission => "transmission", DownloaderType::Rutorrent => "rutorrent" } }
    pub fn display(&self) -> &'static str { match self { DownloaderType::Qbittorrent => "qBittorrent", DownloaderType::Transmission => "Transmission", DownloaderType::Rutorrent => "ruTorrent" } }
    pub fn default_port(&self) -> u16 { match self { DownloaderType::Qbittorrent => 8080, DownloaderType::Transmission => 9091, DownloaderType::Rutorrent => 80 } }
    pub fn from_str(s: &str) -> Self { match s.trim().to_lowercase().as_str() { "transmission" => DownloaderType::Transmission, "rutorrent" => DownloaderType::Rutorrent, _ => DownloaderType::Qbittorrent } }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DownloaderDetails {
    #[serde(default)] pub host: String, #[serde(default = "default_port_8080")] pub port: u16,
    #[serde(default)] pub username: String, #[serde(default)] pub password: String,
    #[serde(default)] pub use_local_relay: bool, #[serde(default)] pub allow_self_signed_cert: bool, #[serde(default)] pub version: String,
    #[serde(default)] pub url_base: String,
}
fn default_port_8080() -> u16 { 8080 }
impl Default for DownloaderDetails { fn default() -> Self { Self { host: "127.0.0.1".into(), port: 8080, username: String::new(), password: String::new(), use_local_relay: false, allow_self_signed_cert: false, version: String::new(), url_base: String::new() } } }
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DownloaderConfig {
    pub id: String, pub name: String, #[serde(rename = "type", default)] pub kind: DownloaderType,
    #[serde(default)] pub config: DownloaderDetails, #[serde(default)] pub password: String,
}
impl DownloaderConfig {
    pub fn port(&self) -> u16 { if self.config.port == 0 { self.kind.default_port() } else { self.config.port } }
    pub fn host(&self) -> String { if self.config.host.trim().is_empty() { "127.0.0.1".into() } else { self.config.host.trim().to_string() } }
    pub fn secret(&self) -> String { if !self.config.password.is_empty() { self.config.password.clone() } else { self.password.clone() } }
    pub fn base_url(&self) -> String {
        if !self.config.url_base.trim().is_empty() { return self.config.url_base.trim().trim_end_matches('/').to_string(); }
        format!("http://{}:{}", self.host(), self.port())
    }
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct DownloadTask {
    pub hash: String, pub name: String, pub state: String, pub size: i64, pub progress: f64,
    pub dlspeed: i64, pub upspeed: i64, pub eta: i64, pub category: String, pub tags: String,
    pub save_path: String, pub added_on: i64, pub amount_left: i64, pub ratio: f64,
    pub uploaded: i64, pub state_label: String, pub state_kind: String, // downloading/paused/seeding/other
}
impl DownloadTask {
    pub fn label_for(state: &str) -> (&'static str, &'static str) {
        let s = state.to_lowercase();
        match s.as_str() {
            "downloading" | "forceddl" | "metadl" | "stalldl" | "queueddl" | "checkingdl" | "allocating" => ("下载中", "downloading"),
            "pauseddl" | "pausedup" | "stopped" | "stoppeddl" | "stoppedup" => ("已暂停", "paused"),
            "uploading" | "forcedup" | "stalledup" | "queuedup" | "checkingup" | "seeding" | "checkingresumedata" => ("做种中", "seeding"),
            "error" | "missingfiles" => ("错误", "other"),
            "moving" => ("校验中", "other"),
            _ => ("其他", "other"),
        }
    }
}
#[derive(Clone, Debug, Default)]
pub struct ServerState { pub free_space: i64, pub up_speed: i64, pub dl_speed: i64, pub version: String }
#[derive(Clone, Debug, Default)]
pub struct AddTaskParams { pub url: String, pub save_path: Option<String>, pub category: Option<String>, pub tags: Vec<String>, pub start_paused: bool }

// ═══════════════ 聚合搜索 ═══════════════
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct AggregateSiteRef { pub id: String, #[serde(default)] pub additional_params: HashMap<String, String> }
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct AggregateSearchConfig { pub id: String, pub name: String, #[serde(rename = "type", default = "d_all")] pub kind: String, #[serde(default)] pub enabled_sites: Vec<AggregateSiteRef>, #[serde(default)] pub is_active: bool }
fn d_all() -> String { "all".into() }
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AggregateSearchSettings { #[serde(default)] pub search_configs: Vec<AggregateSearchConfig>, #[serde(default = "d_three")] pub search_threads: u32 }
fn d_three() -> u32 { 3 }
impl Default for AggregateSearchSettings { fn default() -> Self { Self { search_configs: vec![AggregateSearchConfig { id: "all".into(), name: "全站聚合".into(), kind: "all".into(), enabled_sites: vec![], is_active: true }], search_threads: 3 } } }

// ═══════════════ Cookie Cloud / WebDAV ═══════════════
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CookieCloudConfig {
    #[serde(default)] pub url: String, #[serde(default)] pub uuid: String, #[serde(default)] pub password: String,
    #[serde(default)] pub auto_sync: bool, #[serde(default = "d_60")] pub sync_interval_minutes: u32,
    #[serde(default)] pub last_sync_at: String, #[serde(default)] pub last_sync_summary: String,
}
impl Default for CookieCloudConfig { fn default() -> Self { Self { url: String::new(), uuid: String::new(), password: String::new(), auto_sync: false, sync_interval_minutes: 60, last_sync_at: String::new(), last_sync_summary: String::new() } } }
impl CookieCloudConfig { pub fn is_configured(&self) -> bool { !self.url.trim().is_empty() && !self.uuid.trim().is_empty() } }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct WebdavConfig {
    pub id: String, #[serde(default)] pub name: String, #[serde(default)] pub server_url: String,
    #[serde(default)] pub username: String, #[serde(default)] pub password: String,
    #[serde(default)] pub remote_path: String, #[serde(default = "d_five")] pub max_backups: u32,
    #[serde(default)] pub is_default: bool, #[serde(default)] pub last_sync: String,
}
fn d_five() -> u32 { 5 }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Prefs {
    #[serde(default = "d_true")] pub follow_system_dark: bool, #[serde(default = "d_sunny")] pub theme_mode: String,
    #[serde(default = "d_true")] pub auto_load_images: bool, #[serde(default = "d_true")] pub show_cover: bool, #[serde(default = "d_true")] pub log_to_file: bool,
    #[serde(default)] pub visible_tags: Vec<String>,
    #[serde(default)] pub default_category: String, #[serde(default)] pub default_tags: String,
    #[serde(default)] pub auto_add_site_tag: bool, #[serde(default)] pub default_save_path: String, #[serde(default)] pub default_start_paused: bool,
    #[serde(default)] pub default_downloader_id: String,
    #[serde(default)] pub proxy_enabled: bool, #[serde(default)] pub proxy_host: String, #[serde(default = "d_8080")] pub proxy_port: u16,
    #[serde(default)] pub proxy_username: String, #[serde(default)] pub proxy_password: String, #[serde(default = "d_true")] pub proxy_bypass_lan: bool,
    #[serde(default)] pub proxy_bypass_rules: String,
    #[serde(default = "d_30")] pub connect_timeout_secs: u64, #[serde(default = "d_30")] pub receive_timeout_secs: u64,
}
fn d_sunny() -> String { "sunny".into() }
fn d_8080() -> u16 { 8080 }
fn d_30() -> u64 { 30 }
impl Default for Prefs { fn default() -> Self { Self { follow_system_dark: true, theme_mode: "sunny".into(), auto_load_images: true, show_cover: true, log_to_file: true, visible_tags: vec![], default_category: String::new(), default_tags: String::new(), auto_add_site_tag: false, default_save_path: String::new(), default_start_paused: false, default_downloader_id: String::new(), proxy_enabled: false, proxy_host: String::new(), proxy_port: 8080, proxy_username: String::new(), proxy_password: String::new(), proxy_bypass_lan: true, proxy_bypass_rules: String::new(), connect_timeout_secs: 30, receive_timeout_secs: 30 } } }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HealthStatus { pub status: String, #[serde(default)] pub latency_ms: i64, #[serde(default)] pub checked_at: String, #[serde(default)] pub message: String }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct AppState {
    #[serde(default)] pub sites: Vec<SiteConfig>, #[serde(default)] pub active_site_id: String,
    #[serde(default)] pub downloaders: Vec<DownloaderConfig>, #[serde(default)] pub prefs: Prefs,
    #[serde(default)] pub aggregate: AggregateSearchSettings,
    #[serde(default)] pub cookie_cloud: CookieCloudConfig,
    #[serde(default)] pub webdav_configs: Vec<WebdavConfig>,
    #[serde(default)] pub health: HashMap<String, HealthStatus>,
    #[serde(default)] pub profiles: HashMap<String, MemberProfile>,
    #[serde(default)] pub device_id: String,
    #[serde(default)] pub favorites: Vec<String>,
    #[serde(default)] pub last_sync_ts: i64,
    #[serde(default)] pub window_width: i32, #[serde(default)] pub window_height: i32,
}
impl AppState {
    pub fn active_site(&self) -> Option<&SiteConfig> { self.sites.iter().find(|s| s.id == self.active_site_id).or_else(|| self.sites.first()) }
    pub fn site_by_id(&self, id: &str) -> Option<&SiteConfig> { self.sites.iter().find(|s| s.id == id) }
    pub fn default_downloader(&self) -> Option<&DownloaderConfig> {
        if !self.prefs.default_downloader_id.is_empty() { if let Some(d) = self.downloaders.iter().find(|d| d.id == self.prefs.default_downloader_id) { return Some(d); } }
        self.downloaders.first()
    }
}

pub fn now_str() -> String { chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string() }
pub fn now_ms() -> i64 { chrono::Local::now().timestamp_millis() }

/// 解析上游多种时间格式：unix 秒/毫秒字符串、ISO8601、yyyy-MM-dd HH:mm:ss
pub fn parse_time_str(v: &Value) -> String {
    if v.is_null() { return String::new(); }
    if let Some(n) = v.as_i64() { return from_unix(n); }
    if let Some(f) = v.as_f64() { return from_unix(f as i64); }
    let s = v.as_str().unwrap_or("").trim().to_string();
    if s.is_empty() { return String::new(); }
    if let Ok(n) = s.parse::<i64>() { return from_unix(n); }
    if let Ok(dt) = chrono::DateTime::parse_from_rfc3339(&s) { return dt.with_timezone(&chrono::Local).format("%Y-%m-%d %H:%M:%S").to_string(); }
    for f in ["%Y-%m-%d %H:%M:%S", "%Y-%m-%dT%H:%M:%S", "%Y-%m-%d %H:%M", "%Y-%m-%d"] {
        if let Ok(d) = chrono::NaiveDateTime::parse_from_str(&s, f) { return d.format("%Y-%m-%d %H:%M:%S").to_string(); }
        if let Ok(d) = chrono::NaiveDate::parse_from_str(&s, f) { return d.format("%Y-%m-%d 00:00:00").to_string(); }
    }
    s
}
pub fn from_unix(n: i64) -> String {
    let n = if n > 100_000_000_000 { n / 1000 } else { n };
    chrono::DateTime::from_timestamp(n, 0).map(|d| d.with_timezone(&chrono::Local).format("%Y-%m-%d %H:%M:%S").to_string()).unwrap_or_default()
}
pub fn parse_time_ts(v: &Value) -> i64 {
    if let Some(n) = v.as_i64() { return if n > 100_000_000_000 { n / 1000 } else { n }; }
    if let Some(f) = v.as_f64() { let n = f as i64; return if n > 100_000_000_000 { n / 1000 } else { n }; }
    let s = v.as_str().unwrap_or("");
    if let Ok(n) = s.parse::<i64>() { return if n > 100_000_000_000 { n / 1000 } else { n }; }
    chrono::NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M:%S").ok().and_then(|d| d.and_local_timezone(chrono::Local).single()).map(|d| d.timestamp()).unwrap_or(0)
}