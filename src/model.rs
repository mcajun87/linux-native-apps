use serde::{Deserialize, Serialize};

pub const APP_VERSION: &str = "3.0.0";
pub const MAIN_QUEUE_ID: &str = "main";
pub const LATER_QUEUE_ID: &str = "later";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ThemeModePref { #[default] System, Light, Dark }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum AccentScheme { #[default] Blue, Green, Violet, Rose }

impl AccentScheme {
    pub const ALL: [Self; 4] = [Self::Blue, Self::Green, Self::Violet, Self::Rose];
    pub fn label(self) -> &'static str { match self { Self::Blue => "蓝色", Self::Green => "绿色", Self::Violet => "紫色", Self::Rose => "玫瑰红" } }
    pub fn color(self) -> u32 { match self { Self::Blue => 0x3B82F6, Self::Green => 0x22C55E, Self::Violet => 0x8B5CF6, Self::Rose => 0xF43F5E } }
    pub fn id(self) -> &'static str { match self { Self::Blue => "blue", Self::Green => "green", Self::Violet => "violet", Self::Rose => "rose" } }
    pub fn parse(s: &str) -> Self { match s { "green" => Self::Green, "violet" => Self::Violet, "rose" => Self::Rose, _ => Self::Blue } }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum BuiltinThemeId {
    DefaultDark, DefaultLight, MidnightBlue, Nord, WarmLight, Graphite, #[default] GraphiteLight,
}

#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub dark: bool,
    pub background: u32,
    pub surface1: u32,
    pub surface2: u32,
    pub text_primary: u32,
    pub text_secondary: u32,
    pub border: u32,
    pub accent: u32,
    pub error: u32,
    pub success: u32,
    pub warning: u32,
    pub info: u32,
    pub accent_foreground: Option<u32>,
}

impl BuiltinThemeId {
    pub const ALL: [Self; 7] = [Self::DefaultDark, Self::DefaultLight, Self::MidnightBlue, Self::Nord, Self::WarmLight, Self::Graphite, Self::GraphiteLight];
    pub fn default_for(dark: bool) -> Self { if dark { Self::DefaultDark } else { Self::DefaultLight } }
    pub fn dark(self) -> bool { matches!(self, Self::DefaultDark | Self::MidnightBlue | Self::Nord | Self::Graphite) }
    pub fn id(self) -> &'static str { match self { Self::DefaultDark => "default-dark", Self::DefaultLight => "default-light", Self::MidnightBlue => "midnight-blue", Self::Nord => "nord", Self::WarmLight => "warm-light", Self::Graphite => "graphite", Self::GraphiteLight => "graphite-light" } }
    pub fn parse(s: &str) -> Option<Self> { Self::ALL.into_iter().find(|p| p.id() == s) }
    pub fn label(self) -> &'static str { match self { Self::DefaultDark => "默认深色", Self::DefaultLight => "默认浅色", Self::MidnightBlue => "午夜蓝", Self::Nord => "Nord 北欧", Self::WarmLight => "暖阳浅色", Self::Graphite => "石墨控制台", Self::GraphiteLight => "石墨·纸面" } }
    pub fn description(self) -> &'static str { match self {
        Self::DefaultDark => "FluxDown 默认深色 · 中性灰阶与信号蓝",
        Self::DefaultLight => "FluxDown 默认浅色 · 清爽纸面",
        Self::MidnightBlue => "藏蓝夜空 · 高对比深色阅读",
        Self::Nord => "Nord 极地色系 · 冷调低饱和",
        Self::WarmLight => "暖阳奶油底 · 玫瑰强调色",
        Self::Graphite => "近黑三层中性色 · 高密度控制台",
        Self::GraphiteLight => "石墨同款层级的浅色纸面",
    } }
    pub fn presets_for(dark: bool) -> Vec<Self> { Self::ALL.into_iter().filter(|p| p.dark() == dark).collect() }
    pub fn palette(self) -> Palette {
        match self {
            Self::DefaultDark => Palette { dark: true, background: 0x1C1C1E, surface1: 0x2C2C2E, surface2: 0x3A3A3C, text_primary: 0xF5F5F7, text_secondary: 0xA1A1A6, border: 0x48484A, accent: 0x3B82F6, error: 0xEF4444, success: 0x22C55E, warning: 0xF59E0B, info: 0x06B6D4, accent_foreground: None },
            Self::DefaultLight => Palette { dark: false, background: 0xF8F9FA, surface1: 0xFFFFFF, surface2: 0xF1F3F5, text_primary: 0x09090B, text_secondary: 0x71717A, border: 0xE4E4E7, accent: 0x3B82F6, error: 0xEF4444, success: 0x16A34A, warning: 0xD97706, info: 0x0891B2, accent_foreground: None },
            Self::MidnightBlue => Palette { dark: true, background: 0x0F172A, surface1: 0x1E293B, surface2: 0x334155, text_primary: 0xF1F5F9, text_secondary: 0x94A3B8, border: 0x334155, accent: 0x60A5FA, error: 0xEF4444, success: 0x34D399, warning: 0xFBBF24, info: 0x38BDF8, accent_foreground: None },
            Self::Nord => Palette { dark: true, background: 0x2E3440, surface1: 0x3B4252, surface2: 0x434C5E, text_primary: 0xECEFF4, text_secondary: 0xD8DEE9, border: 0x4C566A, accent: 0x88C0D0, error: 0xBF616A, success: 0xA3BE8C, warning: 0xEBCB8B, info: 0x81A1C1, accent_foreground: Some(0x2E3440) },
            Self::WarmLight => Palette { dark: false, background: 0xFFFBEB, surface1: 0xFFFFFF, surface2: 0xFEF3C7, text_primary: 0x1C1917, text_secondary: 0x78716C, border: 0xE7E5E4, accent: 0xE11D48, error: 0xDC2626, success: 0x16A34A, warning: 0xD97706, info: 0x0891B2, accent_foreground: None },
            Self::Graphite => Palette { dark: true, background: 0x0A0C10, surface1: 0x121317, surface2: 0x23262E, text_primary: 0xECEEF2, text_secondary: 0xADB4C2, border: 0x30343E, accent: 0x4E74F8, error: 0xFF5A5F, success: 0x25E192, warning: 0xFFCC56, info: 0x23C4F8, accent_foreground: None },
            Self::GraphiteLight => Palette { dark: false, background: 0xF4F5F7, surface1: 0xFFFFFF, surface2: 0xECEFF4, text_primary: 0x0B0D12, text_secondary: 0x5C6474, border: 0xD9DCE3, accent: 0x4E74F8, error: 0xDC2626, success: 0x0F9D6B, warning: 0xB45309, info: 0x0284C7, accent_foreground: None },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum TaskKind { #[default] Http, Ftp, Hls, Dash, Ytdlp, Magnet, Ed2k }
impl TaskKind {
    pub fn label(self) -> &'static str { match self { Self::Http => "HTTP", Self::Ftp => "FTP", Self::Hls => "HLS", Self::Dash => "DASH", Self::Ytdlp => "yt-dlp", Self::Magnet => "BT 磁力", Self::Ed2k => "eD2K" } }
    pub fn from_url(url: &str) -> Self {
        let l = url.trim().to_lowercase();
        if l.starts_with("ftp://") { Self::Ftp }
        else if l.starts_with("magnet:") { Self::Magnet }
        else if l.starts_with("ed2k://") { Self::Ed2k }
        else if l.starts_with("m3u8dl:") { Self::Ytdlp }
        else if l.starts_with("http://") || l.starts_with("https://") {
            let path = l.split('?').next().unwrap_or(&l);
            if path.ends_with(".m3u8") { Self::Hls } else if path.ends_with(".mpd") { Self::Dash } else { Self::Http }
        } else { Self::Http }
    }
    pub fn is_p2p(self) -> bool { matches!(self, Self::Magnet | Self::Ed2k) }
}

/// 兼容 QWDownloadManager 的 A–M 引擎入口；统一调度内核为 FluxDown 原生引擎。
/// `Ghost` 与 `Ytdlp` 视频任务走外部 yt-dlp，其余入口为统一 HTTP 兼容层（与 QW 上游一致，非 Ghost/Gopeed/XDM 同样是近似核心）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum EngineId {
    #[default] Fluxdown, QwBuiltin, Mdm, Ghost, Gopeed, Ab, FluxdownExt, Xdm, Jdownloader, Motrix, Persepolis, Dlman, Risuko, Idm,
}
impl EngineId {
    pub const ALL: [Self; 14] = [Self::Fluxdown, Self::QwBuiltin, Self::Mdm, Self::Ghost, Self::Gopeed, Self::Ab, Self::FluxdownExt, Self::Xdm, Self::Jdownloader, Self::Motrix, Self::Persepolis, Self::Dlman, Self::Risuko, Self::Idm];
    pub fn id(self) -> &'static str { match self { Self::Fluxdown => "fluxdown", Self::QwBuiltin => "qw_builtin", Self::Mdm => "mdm", Self::Ghost => "ghost", Self::Gopeed => "gopeed", Self::Ab => "ab", Self::FluxdownExt => "fluxdown_ext", Self::Xdm => "xdm", Self::Jdownloader => "jdownloader", Self::Motrix => "motrix", Self::Persepolis => "persepolis", Self::Dlman => "dlman", Self::Risuko => "risuko", Self::Idm => "idm" } }
    pub fn letter(self) -> &'static str { match self { Self::Fluxdown => "F", Self::QwBuiltin => "A", Self::Mdm => "B", Self::Ghost => "C", Self::Gopeed => "D", Self::Ab => "E", Self::FluxdownExt => "F", Self::Xdm => "G", Self::Jdownloader => "H", Self::Motrix => "I", Self::Persepolis => "J", Self::Dlman => "K", Self::Risuko => "L", Self::Idm => "M" } }
    pub fn label(self) -> &'static str { match self { Self::Fluxdown => "FluxDown 原生引擎", Self::QwBuiltin => "A · QW 内置引擎", Self::Mdm => "B · mdm", Self::Ghost => "C · Ghost Downloader（yt-dlp 执行层）", Self::Gopeed => "D · Gopeed 兼容", Self::Ab => "E · ab 兼容", Self::FluxdownExt => "F · FluxDown 兼容", Self::Xdm => "G · XDM（yt-dlp 执行层）", Self::Jdownloader => "H · JDownloader 兼容", Self::Motrix => "I · Motrix 兼容", Self::Persepolis => "J · Persepolis 兼容", Self::Dlman => "K · dlman 兼容", Self::Risuko => "L · risuko 兼容", Self::Idm => "M · IDM 兼容" } }
    pub fn short(self) -> &'static str { match self { Self::Fluxdown => "FluxDown", Self::QwBuiltin => "A·QW", Self::Mdm => "B·mdm", Self::Ghost => "C·Ghost", Self::Gopeed => "D·Gopeed", Self::Ab => "E·ab", Self::FluxdownExt => "F·FluxDown", Self::Xdm => "G·XDM", Self::Jdownloader => "H·JD", Self::Motrix => "I·Motrix", Self::Persepolis => "J·Persepolis", Self::Dlman => "K·dlman", Self::Risuko => "L·risuko", Self::Idm => "M·IDM" } }
    pub fn parse(s: &str) -> Self { Self::ALL.into_iter().find(|e| e.id() == s).unwrap_or(Self::Fluxdown) }
    pub fn uses_ytdlp(self) -> bool { matches!(self, Self::Ghost | Self::Xdm) }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum TaskState { #[default] Queued, Downloading, Paused, Completed, Failed }
impl TaskState {
    pub fn label(self) -> &'static str { match self { Self::Queued => "排队中", Self::Downloading => "下载中", Self::Paused => "已暂停", Self::Completed => "已完成", Self::Failed => "失败" } }
    pub fn is_active(self) -> bool { matches!(self, Self::Queued | Self::Downloading) }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum DownloadStatusFilter { #[default] All, Incomplete, Completed, Failed, Paused }
impl DownloadStatusFilter {
    pub const ALL: [Self; 5] = [Self::All, Self::Incomplete, Self::Completed, Self::Failed, Self::Paused];
    pub fn label(self) -> &'static str { match self { Self::All => "全部", Self::Incomplete => "下载中", Self::Completed => "已完成", Self::Failed => "失败", Self::Paused => "已暂停" } }
    pub fn matches(self, t: &DownloadTask) -> bool {
        match self {
            Self::All => true,
            Self::Incomplete => matches!(t.state, TaskState::Queued | TaskState::Downloading),
            Self::Completed => t.state == TaskState::Completed,
            Self::Failed => t.state == TaskState::Failed,
            Self::Paused => t.state == TaskState::Paused,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct Segment {
    pub start: u64,
    pub end: u64,
    pub pos: u64,
    #[serde(default)]
    pub speed_bps: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DownloadTask {
    pub id: String,
    pub name: String,
    pub url: String,
    #[serde(default)] pub kind: TaskKind,
    #[serde(default)] pub state: TaskState,
    #[serde(default)] pub save_dir: String,
    #[serde(default)] pub file_path: String,
    #[serde(default)] pub size_bytes: u64,
    #[serde(default)] pub downloaded_bytes: u64,
    #[serde(default)] pub speed_bps: u64,
    #[serde(default)] pub connections: u32,
    #[serde(default = "default_queue")] pub queue_id: String,
    #[serde(default)] pub category: String,
    #[serde(default)] pub created_at: String,
    #[serde(default)] pub completed_at: String,
    #[serde(default)] pub error: String,
    #[serde(default)] pub supports_range: bool,
    #[serde(default)] pub resumable: bool,
    #[serde(default)] pub segments: Vec<Segment>,
    #[serde(default)] pub checksum: String,
    #[serde(default)] pub user_agent: String,
    #[serde(default)] pub speed_limit_bps: u64,
    #[serde(default)] pub paused_by_user: bool,
    #[serde(default)] pub hls_done: u32,
    #[serde(default)] pub hls_total: u32,
    #[serde(default)] pub final_url: String,
    #[serde(default)] pub content_type: String,
    #[serde(default)] pub verify_failed: bool,
    #[serde(default)] pub engine: EngineId,
    #[serde(default)] pub headers: String,
}
impl Default for DownloadTask {
    fn default() -> Self { Self {
        id: String::new(), name: String::new(), url: String::new(), kind: TaskKind::default(), state: TaskState::default(), save_dir: String::new(), file_path: String::new(),
        size_bytes: 0, downloaded_bytes: 0, speed_bps: 0, connections: 8, queue_id: MAIN_QUEUE_ID.to_string(), category: String::new(), created_at: String::new(), completed_at: String::new(), error: String::new(),
        supports_range: false, resumable: false, segments: Vec::new(), checksum: String::new(), user_agent: String::new(), speed_limit_bps: 0, paused_by_user: false, hls_done: 0, hls_total: 0, final_url: String::new(), content_type: String::new(), verify_failed: false, engine: EngineId::default(), headers: String::new(),
    } }
}
fn default_queue() -> String { MAIN_QUEUE_ID.to_string() }

impl DownloadTask {
    pub fn progress(&self) -> f64 {
        if self.state == TaskState::Completed { return 1.0; }
        if matches!(self.kind, TaskKind::Hls | TaskKind::Dash | TaskKind::Ytdlp) && self.hls_total > 0 { return (self.hls_done as f64 / self.hls_total as f64).clamp(0.0, 1.0); }
        if self.size_bytes > 0 { return (self.downloaded_bytes as f64 / self.size_bytes as f64).clamp(0.0, 1.0); }
        0.0
    }
    pub fn eta_secs(&self) -> u64 {
        if self.state != TaskState::Downloading || self.speed_bps == 0 || self.size_bytes <= self.downloaded_bytes { return 0; }
        (self.size_bytes - self.downloaded_bytes) / self.speed_bps
    }
    pub fn copyable_share_url(&self) -> String {
        if self.url.starts_with("torrent-file://") || self.url.starts_with("local://") { String::new() } else { self.url.clone() }
    }
    pub fn size_text(&self) -> String {
        if self.kind == TaskKind::Ytdlp && self.hls_total > 0 && self.state == TaskState::Downloading { return format!("{}%", self.hls_done); }
        if matches!(self.kind, TaskKind::Hls | TaskKind::Dash) && self.hls_total > 0 && self.state != TaskState::Completed { return format!("分片 {}/{}", self.hls_done, self.hls_total); }
        if self.size_bytes > 0 { fmt_bytes(self.size_bytes) } else if self.state == TaskState::Completed { fmt_bytes(self.downloaded_bytes) } else { "大小未知".to_string() }
    }
    pub fn status_text(&self) -> String {
        match self.state {
            TaskState::Queued => "排队中".into(),
            TaskState::Downloading => if self.kind == TaskKind::Ytdlp && self.hls_total > 0 { format!("下载中 · {}%", self.hls_done) } else if matches!(self.kind, TaskKind::Hls | TaskKind::Dash) && self.hls_total > 0 { format!("下载中 · {}/{} 片", self.hls_done, self.hls_total) } else { "下载中".into() },
            TaskState::Paused => "已暂停".into(),
            TaskState::Completed => "已完成".into(),
            TaskState::Failed => "失败".into(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct QueueConfig {
    pub id: String,
    pub name: String,
    #[serde(default = "default_concurrency")] pub max_concurrent: u32,
    #[serde(default)] pub speed_limit_bps: u64,
    #[serde(default = "default_true")] pub enabled: bool,
    #[serde(default)] pub schedule_start: String,
    #[serde(default)] pub schedule_end: String,
    #[serde(default)] pub created_at: String,
}
fn default_concurrency() -> u32 { 3 }
fn default_connections() -> u32 { 8 }
fn default_true() -> bool { true }
impl QueueConfig {
    pub fn is_builtin(&self) -> bool { self.id == MAIN_QUEUE_ID || self.id == LATER_QUEUE_ID }
    pub fn main() -> Self { Self { id: MAIN_QUEUE_ID.into(), name: "主队列".into(), max_concurrent: 3, speed_limit_bps: 0, enabled: true, schedule_start: String::new(), schedule_end: String::new(), created_at: now_str() } }
    pub fn later() -> Self { Self { id: LATER_QUEUE_ID.into(), name: "稍后下载".into(), max_concurrent: 1, speed_limit_bps: 0, enabled: false, schedule_start: String::new(), schedule_end: String::new(), created_at: now_str() } }
    pub fn in_schedule(&self, now: chrono::NaiveTime) -> bool {
        let (Some(s), Some(e)) = (parse_hhmm(&self.schedule_start), parse_hhmm(&self.schedule_end)) else { return true; };
        if s <= e { now >= s && now <= e } else { now >= s || now <= e }
    }
}
pub fn parse_hhmm(s: &str) -> Option<chrono::NaiveTime> {
    let t = s.trim();
    if t.is_empty() { return None; }
    chrono::NaiveTime::parse_from_str(t, "%H:%M").ok()
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct RssItem { pub title: String, pub link: String, #[serde(default)] pub published: String, #[serde(default)] pub downloaded: bool }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RssFeed {
    pub id: String,
    pub name: String,
    pub url: String,
    #[serde(default)] pub include_keywords: String,
    #[serde(default)] pub exclude_keywords: String,
    #[serde(default)] pub auto_download: bool,
    #[serde(default)] pub last_fetch_at: String,
    #[serde(default)] pub last_error: String,
    #[serde(default)] pub items: Vec<RssItem>,
    #[serde(default)] pub history: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct WebhookConfig {
    pub id: String,
    pub name: String,
    pub url: String,
    #[serde(default)] pub events: Vec<String>,
    #[serde(default = "default_true")] pub enabled: bool,
    #[serde(default)] pub secret: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Settings {
    #[serde(default)] pub theme_mode: ThemeModePref,
    #[serde(default = "default_theme_preset")] pub theme_preset: String,
    #[serde(default)] pub accent: AccentScheme,
    #[serde(default = "default_save_dir")] pub default_save_dir: String,
    #[serde(default = "default_connections")] pub default_connections: u32,
    #[serde(default)] pub default_speed_limit_bps: u64,
    #[serde(default = "default_ua")] pub default_user_agent: String,
    #[serde(default = "default_true")] pub auto_start: bool,
    #[serde(default)] pub use_named_subfolder: bool,
    #[serde(default)] pub proxy_enabled: bool,
    #[serde(default = "default_proxy_host")] pub proxy_host: String,
    #[serde(default = "default_proxy_port")] pub proxy_port: u16,
    #[serde(default)] pub proxy_username: String,
    #[serde(default)] pub proxy_password: String,
    #[serde(default = "default_timeout")] pub connect_timeout_secs: u64,
    #[serde(default = "default_timeout")] pub receive_timeout_secs: u64,
    #[serde(default = "default_true")] pub rss_enabled: bool,
    #[serde(default = "default_rss_interval")] pub rss_refresh_minutes: u64,
    #[serde(default = "default_true")] pub webhooks_enabled: bool,
    #[serde(default = "default_true")] pub show_rss_nav: bool,
    #[serde(default = "default_true")] pub show_webhooks_nav: bool,
    #[serde(default)] pub verify_after_download: bool,
    #[serde(default)] pub global_speed_limit_bps: u64,
    #[serde(default = "default_proxy_type")] pub proxy_type: String,
    #[serde(default)] pub clipboard_watch: bool,
    #[serde(default = "default_engine_setting")] pub default_engine: EngineId,
    #[serde(default = "default_ytdlp_path")] pub ytdlp_path: String,
}
fn default_proxy_type() -> String { "http".into() }
fn default_engine_setting() -> EngineId { EngineId::Fluxdown }
fn default_ytdlp_path() -> String { "yt-dlp".into() }
fn default_theme_preset() -> String { "auto".into() }
fn default_save_dir() -> String { let h = std::env::var("HOME").unwrap_or_else(|_| "/tmp".into()); let d = format!("{h}/Downloads"); let _ = std::fs::create_dir_all(&d); d }
fn default_ua() -> String { format!("FluxDown/{APP_VERSION} (Linux; GTK3 Native)") }
fn default_proxy_host() -> String { "127.0.0.1".into() }
fn default_proxy_port() -> u16 { 7890 }
fn default_timeout() -> u64 { 30 }
fn default_rss_interval() -> u64 { 30 }
impl Default for Settings {
    fn default() -> Self { Self { theme_mode: ThemeModePref::System, theme_preset: default_theme_preset(), accent: AccentScheme::Blue, default_save_dir: default_save_dir(), default_connections: 8, default_speed_limit_bps: 0, default_user_agent: default_ua(), auto_start: true, use_named_subfolder: false, proxy_enabled: false, proxy_host: default_proxy_host(), proxy_port: default_proxy_port(), proxy_username: String::new(), proxy_password: String::new(), connect_timeout_secs: default_timeout(), receive_timeout_secs: default_timeout(), rss_enabled: true, rss_refresh_minutes: default_rss_interval(), webhooks_enabled: true, show_rss_nav: true, show_webhooks_nav: true, verify_after_download: false, global_speed_limit_bps: 0, proxy_type: default_proxy_type(), clipboard_watch: false, default_engine: EngineId::Fluxdown, ytdlp_path: default_ytdlp_path() } }
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct AppState {
    #[serde(default)] pub tasks: Vec<DownloadTask>,
    #[serde(default)] pub queues: Vec<QueueConfig>,
    #[serde(default)] pub rss_feeds: Vec<RssFeed>,
    #[serde(default)] pub webhooks: Vec<WebhookConfig>,
    #[serde(default)] pub settings: Settings,
}
impl AppState {
    pub fn new() -> Self {
        let mut queues = vec![QueueConfig::main(), QueueConfig::later()];
        queues[1].enabled = false;
        Self { tasks: vec![], queues, rss_feeds: vec![], webhooks: vec![], settings: Settings::default() }
    }
    pub fn ensure_defaults(&mut self) {
        if !self.queues.iter().any(|q| q.id == MAIN_QUEUE_ID) { self.queues.insert(0, QueueConfig::main()); }
        if !self.queues.iter().any(|q| q.id == LATER_QUEUE_ID) { self.queues.insert(1, QueueConfig::later()); }
        if let Some(m) = self.queues.iter_mut().find(|q| q.id == MAIN_QUEUE_ID) { m.enabled = true; m.schedule_start.clear(); m.schedule_end.clear(); }
    }
    pub fn queue(&self, id: &str) -> Option<&QueueConfig> { self.queues.iter().find(|q| q.id == id) }
    pub fn task(&self, id: &str) -> Option<&DownloadTask> { self.tasks.iter().find(|t| t.id == id) }
    pub fn queue_name(&self, id: &str) -> String { self.queue(id).map(|q| q.name.clone()).unwrap_or_else(|| "主队列".into()) }
}

pub fn now_str() -> String { chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string() }
pub fn new_id(prefix: &str) -> String {
    use rand::Rng;
    let mut rng = rand::thread_rng();
    let n: u64 = rng.gen();
    format!("{prefix}-{:x}{:04x}", chrono::Local::now().timestamp_millis(), (n & 0xffff) as u16)
}

pub fn fmt_bytes(b: u64) -> String {
    if b < 1024 { return format!("{b} B"); }
    let units = ["KB", "MB", "GB", "TB", "PB"];
    let mut v = b as f64 / 1024.0;
    let mut idx = 0usize;
    while v >= 1024.0 && idx < units.len() - 1 { v /= 1024.0; idx += 1; }
    if v >= 100.0 { format!("{:.1} {}", v, units[idx]) } else { format!("{:.2} {}", v, units[idx]) }
}
pub fn fmt_speed(bps: u64) -> String { if bps == 0 { "0 B/s".into() } else { format!("{}/s", fmt_bytes(bps)) } }
pub fn fmt_eta(secs: u64) -> String {
    if secs == 0 { return "—".into(); }
    if secs >= 3600 { format!("{}时{}分", secs / 3600, (secs % 3600) / 60) }
    else if secs >= 60 { format!("{}分{}秒", secs / 60, secs % 60) }
    else { format!("{}秒", secs) }
}
pub fn parse_bps_from_kib(kib: f64) -> u64 { if kib <= 0.0 { 0 } else { (kib * 1024.0) as u64 } }

pub fn file_icon_asset(name: &str) -> &'static str {
    let ext = name.rsplit('.').next().unwrap_or("").to_lowercase();
    match ext.as_str() {
        "mp4" | "mkv" | "avi" | "mov" | "webm" | "flv" | "wmv" | "m4v" | "ts" | "rmvb" => "video.png",
        "m3u8" | "m3u" => "videom3u8.png",
        "mp3" | "flac" | "wav" | "m4a" | "aac" | "ogg" | "ape" | "wma" => "music.png",
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "svg" | "ico" => "image.png",
        "zip" | "rar" | "7z" | "tar" | "gz" | "bz2" | "xz" | "zst" => "zip.png",
        "pdf" => "pdf.png", "txt" | "log" | "md" => "text.png", "doc" | "docx" => "word.png", "xls" | "xlsx" | "csv" => "excel.png",
        "ppt" | "pptx" => "ppt.png", "exe" | "msi" | "appimage" => "exe.png", "apk" => "apk.png", "ipa" => "ipa.png",
        "iso" | "img" => "iso.png", "dmg" => "dmg.png", "dll" => "dll.png", "html" | "htm" => "html.png",
        "epub" => "bookepub.png", "mobi" => "bookmobi.png", "chm" => "bookchm.png", "srt" | "ass" | "ssa" | "vtt" | "sub" => "captions.png",
        "torrent" => "bt.png", "pkg" | "deb" | "rpm" => "pkg.png", "key" | "pem" => "key.png", "url" => "url.png",
        _ => "unknown.png",
    }
}

pub fn file_is_video(name: &str) -> bool {
    let ext = name.rsplit('.').next().unwrap_or("").to_lowercase();
    matches!(ext.as_str(), "mp4" | "mkv" | "webm" | "avi")
}
