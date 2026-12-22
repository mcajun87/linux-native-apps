//! 数据模型与本地持久化结构。对应上游 HongGuo-PC 的 series / episode / download task / watch history 结构。
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize, Default, PartialEq)]
pub struct Series {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub cover: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub episode_count: u32,
    #[serde(default)]
    pub episode_label: String,
    #[serde(default)]
    pub completion: String,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub rank: u32,
    #[serde(default)]
    pub heat: String,
    #[serde(default)]
    pub url: String,
}
impl Series {
    pub fn source_name(&self) -> &'static str {
        match self.source.as_str() { "xifan" => "西饭", "hongguo" => "红果", _ => "来源" }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct Episode {
    pub index: u32,
    #[serde(default)]
    pub title: String,
    pub vid: String,
    #[serde(default)]
    pub locked: bool,
    #[serde(default)]
    pub play_url: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct Detail {
    pub series: Series,
    pub episodes: Vec<Episode>,
    pub accessible: Option<u32>,
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub rating: Option<f64>,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct BrowseResult {
    pub results: Vec<Series>,
    pub page: u32,
    pub total: u32,
    pub total_pages: u32,
    pub genres: Vec<(String, String)>,
    #[serde(default)]
    pub page_title: String,
    #[serde(default)]
    pub updated: String,
    #[serde(default)]
    pub message: String,
    #[serde(default)]
    pub has_more: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default, PartialEq)]
pub struct Task {
    pub id: String,
    pub series_id: String,
    pub title: String,
    #[serde(default)]
    pub cover: String,
    pub episode_index: u32,
    #[serde(default)]
    pub episode_vid: String,
    #[serde(default)]
    pub source: String,
    /// queued | running | done | failed | stopped
    pub status: String,
    #[serde(default)]
    pub progress: f64,
    #[serde(default)]
    pub bytes: u64,
    #[serde(default)]
    pub total: u64,
    #[serde(default)]
    pub file: String,
    #[serde(default)]
    pub error: String,
    #[serde(default)]
    pub created: String,
    #[serde(default)]
    pub speed: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default, PartialEq)]
pub struct HistoryItem {
    pub series_id: String,
    pub title: String,
    #[serde(default)]
    pub cover: String,
    pub episode_index: u32,
    #[serde(default)]
    pub episode_total: u32,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub updated_at: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Settings {
    /// dark | light
    pub theme: String,
    /// small | standard | large
    pub poster_size: String,
    /// hongguo | xifan
    pub source: String,
    /// web（官网完整目录公开页）| xifan
    pub catalog_line: String,
    pub download_dir: String,
    pub concurrency: u32,
    pub auto_retry: bool,
    pub preferred_quality: String,
    pub playback_speed: String,
    pub player_cmd: String,
    pub hongguo_enabled: bool,
    pub xifan_enabled: bool,
    pub auto_add_library: bool,
    pub sidebar_collapsed: bool,
}
impl Default for Settings {
    fn default() -> Self {
        let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
        Settings {
            theme: "dark".into(),
            poster_size: "standard".into(),
            source: "hongguo".into(),
            catalog_line: "web".into(),
            download_dir: format!("{home}/Downloads/红果短剧"),
            concurrency: 2,
            auto_retry: true,
            preferred_quality: "自动（最高可用）".into(),
            playback_speed: "1.0x".into(),
            player_cmd: "自动（mpv → ffplay → 系统默认）".into(),
            hongguo_enabled: true,
            xifan_enabled: true,
            auto_add_library: true,
            sidebar_collapsed: false,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct AppState {
    #[serde(default)]
    pub settings: Settings,
    #[serde(default)]
    pub library: Vec<Series>,
    #[serde(default)]
    pub favorites: Vec<String>,
    #[serde(default)]
    pub history: Vec<HistoryItem>,
    #[serde(default)]
    pub tasks: Vec<Task>,
    #[serde(default)]
    pub search_history: Vec<String>,
}

impl AppState {
    pub fn default_state() -> Self {
        AppState { settings: Settings::default(), ..Default::default() }
    }
    pub fn data_dir() -> std::path::PathBuf {
        if let Ok(p) = std::env::var("HONGGUO_DATA_DIR") { return std::path::PathBuf::from(p); }
        let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
        let base = std::env::var("XDG_DATA_HOME").unwrap_or_else(|_| format!("{home}/.local/share"));
        std::path::PathBuf::from(base).join("hongguo-native")
    }
    pub fn path() -> std::path::PathBuf { Self::data_dir().join("state.json") }
    pub fn load() -> Self {
        if let Ok(raw) = std::fs::read_to_string(Self::path()) {
            if let Ok(mut s) = serde_json::from_str::<AppState>(&raw) {
                if s.settings.download_dir.is_empty() { s.settings = Settings::default(); }
                return s;
            }
        }
        Self::default_state()
    }
    pub fn save(&self) {
        let _ = std::fs::create_dir_all(Self::data_dir());
        if let Ok(raw) = serde_json::to_string_pretty(self) { let _ = std::fs::write(Self::path(), raw); }
    }
    pub fn add_library(&mut self, s: &Series) {
        if let Some(existing) = self.library.iter_mut().find(|x| x.id == s.id) {
            if !s.description.is_empty() { existing.description = s.description.clone(); }
            if !s.cover.is_empty() { existing.cover = s.cover.clone(); }
            if s.episode_count > existing.episode_count { existing.episode_count = s.episode_count; }
            if !s.tags.is_empty() { existing.tags = s.tags.clone(); }
        } else {
            let mut item = s.clone();
            if item.source.is_empty() { item.source = if item.id.starts_with("xifan:") { "xifan".into() } else { "hongguo".into() }; }
            self.library.insert(0, item);
        }
    }
    pub fn touch_history(&mut self, d: &Detail, ep: &Episode) {
        let now = chrono::Local::now().format("%Y-%m-%d %H:%M").to_string();
        self.history.retain(|h| h.series_id != d.series.id);
        self.history.insert(0, HistoryItem {
            series_id: d.series.id.clone(), title: d.series.title.clone(), cover: d.series.cover.clone(),
            episode_index: ep.index, episode_total: d.series.episode_count.max(d.episodes.len() as u32),
            source: d.series.source.clone(), updated_at: now,
        });
        if self.history.len() > 100 { self.history.truncate(100); }
    }
}