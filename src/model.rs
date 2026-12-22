use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

pub const APP_NAME: &str = "Bili Sync";
pub const APP_VERSION: &str = "1.0.0";
const SCHEMA_JSON: &str = include_str!("../assets/settings_schema.json");

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct FieldDef { pub key: String, pub label: String, #[serde(rename="type")] pub kind: String, #[serde(default)] pub def: Value }
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct GroupDef { pub id: String, pub name: String, #[serde(default)] pub ico: String, pub fields: Vec<FieldDef> }

pub fn schema() -> Vec<GroupDef> {
    serde_json::from_str(SCHEMA_JSON).unwrap_or_default()
}

pub fn default_settings() -> Map<String, Value> {
    let mut m = Map::new();
    for g in schema() {
        for f in g.fields {
            let v = match f.kind.as_str() {
                "bool" => Value::Bool(f.def.as_str().map(|s| s == "true").unwrap_or(false)),
                "number" => f.def.as_str().and_then(|s| s.parse::<f64>().ok()).map(|n| {
                    if n.fract() == 0.0 { Value::from(n as i64) } else { Value::from(n) }
                }).unwrap_or(Value::from(0)),
                _ => Value::String(f.def.as_str().unwrap_or("").to_string()),
            };
            m.insert(f.key, v);
        }
    }
    // desktop-only extension settings (kept in the same map)
    for (k, v) in [
        ("local_download_dir", Value::String(default_download_dir().to_string_lossy().to_string())),
        ("keep_local_files", Value::Bool(true)),
    ] { m.entry(k.to_string()).or_insert(v); }
    m
}

pub fn sval(v: &Value) -> String {
    match v { Value::String(s) => s.clone(), Value::Null => String::new(), Value::Bool(b) => b.to_string(),
        Value::Number(n) => n.to_string(), other => other.to_string() }
}
pub fn bval(v: &Value) -> bool { match v { Value::Bool(b) => *b, Value::Number(n) => n.as_i64().unwrap_or(0) != 0,
    Value::String(s) => matches!(s.as_str(), "true" | "1" | "yes" | "on"), _ => false } }
pub fn ival(v: &Value) -> i64 { match v { Value::Number(n) => n.as_i64().or_else(|| n.as_f64().map(|f| f as i64)).unwrap_or(0),
    Value::String(s) => s.trim().parse::<f64>().map(|f| f as i64).unwrap_or(0), Value::Bool(b) => if *b {1} else {0}, _ => 0 } }
pub fn fval(v: &Value) -> f64 { match v { Value::Number(n) => n.as_f64().unwrap_or(0.0),
    Value::String(s) => s.trim().parse::<f64>().unwrap_or(0.0), Value::Bool(b) => if *b {1.0} else {0.0}, _ => 0.0 } }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppState {
    #[serde(default)] pub sources: Vec<Source>,
    #[serde(default)] pub settings: Map<String, Value>,
    #[serde(default)] pub jobs: Vec<Job>,
    #[serde(default)] pub cloud_files: Vec<CloudFile>,
    #[serde(default)] pub videos: Vec<Video>,
    #[serde(default)] pub logs: Vec<LogEntry>,
    #[serde(default)] pub queues: Queues,
    #[serde(default)] pub ai_history: Vec<AiHist>,
    #[serde(default)] pub last_sync_at: i64,
    #[serde(default)] pub adaptive_next_interval: i64,
    #[serde(default)] pub next_id: u64,
}
impl Default for AppState {
    fn default() -> Self { Self { sources: vec![], settings: default_settings(), jobs: vec![], cloud_files: vec![],
        videos: vec![], logs: vec![], queues: Queues::default(), ai_history: vec![], last_sync_at: 0, adaptive_next_interval: 0, next_id: 1 } }
}
impl AppState {
    pub fn new_id(&mut self) -> u64 { let id = self.next_id.max(1); self.next_id = id + 1; id }
    pub fn get(&self, key: &str) -> Value { self.settings.get(key).cloned().unwrap_or(Value::Null) }
    pub fn s(&self, key: &str) -> String { sval(&self.get(key)) }
    pub fn b(&self, key: &str) -> bool { bval(&self.get(key)) }
    pub fn i(&self, key: &str) -> i64 { ival(&self.get(key)) }
    pub fn f(&self, key: &str) -> f64 { fval(&self.get(key)) }
    pub fn set(&mut self, key: &str, val: Value) { self.settings.insert(key.to_string(), val); }
    pub fn add_log(&mut self, level: &str, job_id: Option<u64>, msg: impl Into<String>) {
        let id = self.new_id();
        let e = LogEntry { id, level: level.to_string(), job_id, message: msg.into(), created_at: now_str(), target: "sync".into() };
        self.logs.push(e);
        if self.logs.len() > 5000 { let cut = self.logs.len() - 5000; self.logs.drain(0..cut); }
    }
    pub fn add_download_task(&mut self, job_id: u64, src: &Source, bvid: &str, title: &str, status: &str, error: &str) -> u64 {
        let id = self.new_id(); let now = now_str();
        self.queues.download_tasks.push(DownloadTask { id, job_id, source_id: src.id, source_name: src.name.clone(),
            bvid: bvid.to_string(), title: title.to_string(), status: status.to_string(), error: error.to_string(),
            created_at: now.clone(), updated_at: now });
        let n = self.queues.download_tasks.len();
        if n > 500 { self.queues.download_tasks.drain(0..n-500); }
        id
    }
    pub fn update_download_task(&mut self, id: u64, status: &str, error: &str) {
        if let Some(t) = self.queues.download_tasks.iter_mut().find(|t| t.id == id) {
            t.status = status.to_string(); if !error.is_empty() { t.error = error.to_string(); }
            t.updated_at = now_str();
        }
    }
    pub fn stats(&self) -> DbStats {
        DbStats { sources: self.sources.len(), videos: self.videos.len(), files: self.cloud_files.len(), jobs: self.jobs.len(), logs: self.logs.len() }
    }
    pub fn cleanup(&mut self, what: &str) -> String {
        match what {
            "logs" => { let n = self.logs.len(); self.logs.clear(); format!("已清理 {} 条日志", n) }
            "jobs" => { let n = self.jobs.len(); self.jobs.clear(); format!("已清理 {} 条任务记录", n) }
            "queue_history" => { let n = self.queues.download_tasks.len(); self.queues.download_tasks.clear(); format!("已清理 {} 条下载历史", n) }
            "ai_history" => { let n = self.ai_history.len(); self.ai_history.clear(); format!("已清理 {} 条 AI 历史", n) }
            "orphan_files" => { let n0 = self.videos.len(); self.videos.retain(|v| v.status != "deleted"); format!("已清理 {} 条孤立/墓碑视频记录", n0 - self.videos.len()) }
            "vacuum" => { self.videos.shrink_to_fit(); self.logs.shrink_to_fit(); "已优化本地存储".to_string() }
            "all" => { let n = self.logs.len() + self.jobs.len() + self.queues.download_tasks.len() + self.ai_history.len();
                self.logs.clear(); self.jobs.clear(); self.queues.download_tasks.clear(); self.ai_history.clear(); format!("已清理 {} 条记录（保留视频源、视频与云盘映射）", n) }
            _ => "未知清理项".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Queues {
    #[serde(default)] pub deletions: Vec<DeleteItem>,
    #[serde(default)] pub danmaku: Vec<DanmakuItem>,
    #[serde(default)] pub source_moves: Vec<SourceMove>,
    #[serde(default)] pub download_tasks: Vec<DownloadTask>,
    #[serde(default)] pub source_deletions: Vec<SourceDeletion>,
}
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct DeleteItem { pub id: u64, pub video_key: String, pub title: String, pub created_at: String }
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct DanmakuItem { pub id: u64, pub bvid: String, pub title: String, pub created_at: String }
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SourceMove { pub id: u64, pub source_id: u64, pub name: String, pub old_rel_dir: String, pub new_rel_dir: String, pub created_at: String, pub updated_at: String }
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SourceDeletion { pub id: u64, pub source_id: u64, pub name: String, pub r#type: String, pub rel_dir: String, pub created_at: String }
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct DownloadTask { pub id: u64, pub job_id: u64, pub source_id: u64, pub source_name: String, pub bvid: String, pub title: String, pub status: String, pub error: String, pub created_at: String, pub updated_at: String }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AiHist { pub id: u64, pub source_id: u64, pub role: String, pub content: String, pub created_at: String }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Source {
    pub id: u64, #[serde(rename="type")] pub kind: String, pub name: String, #[serde(default="d_true")] pub enabled: bool,
    #[serde(default)] pub source_id: String, #[serde(default)] pub path: String, #[serde(default)] pub cloud_dir: String,
    #[serde(default)] pub property: String,
    #[serde(default)] pub scan_deleted_videos: bool, #[serde(default)] pub scan_deleted_once: bool,
    #[serde(default)] pub keyword_filters: String, #[serde(default)] pub blacklist_keywords: String, #[serde(default)] pub whitelist_keywords: String,
    #[serde(default)] pub min_duration: i64, #[serde(default)] pub max_duration: i64,
    #[serde(default="d_true")] pub download_subtitle: bool, #[serde(default="d_true")] pub download_danmaku: bool,
    #[serde(default)] pub audio_only: bool, #[serde(default)] pub flat_folder: bool,
    #[serde(default)] pub ai_rename: bool, #[serde(default)] pub ai_rename_prompt: String,
    #[serde(default="d_true")] pub season_structure: bool, #[serde(default)] pub subtitle_language: String,
    #[serde(default="d_zhcn")] pub ai_subtitle_language: String,
    #[serde(default)] pub generate_image_post_video: bool, #[serde(default)] pub published_after: String, #[serde(default)] pub published_before: String,
    #[serde(default)] pub audio_only_m4a_only: bool, #[serde(default)] pub download_ai_subtitle: bool, #[serde(default)] pub download_charge_videos: bool,
    #[serde(default)] pub split_chapters_after_download: bool, #[serde(default)] pub use_dynamic_api: bool,
    #[serde(default)] pub collection_aggregate_enabled: bool, #[serde(default)] pub download_all_seasons: bool,
    #[serde(default)] pub collection_type: String, #[serde(default)] pub cover: String,
    #[serde(default)] pub ai_rename_video_prompt: String, #[serde(default)] pub ai_rename_audio_prompt: String,
    #[serde(default)] pub filter_option: String, #[serde(default)] pub selected_seasons: String, #[serde(default)] pub selected_videos: String,
    #[serde(default)] pub ai_rename_enable_multi_page: bool, #[serde(default)] pub ai_rename_enable_collection: bool,
    #[serde(default)] pub ai_rename_enable_bangumi: bool, #[serde(default)] pub ai_rename_rename_parent_dir: bool,
    #[serde(default)] pub created_at: String, #[serde(default)] pub updated_at: String,
}
fn d_true() -> bool { true }
fn d_zhcn() -> String { "zh-CN".into() }
impl Source {
    pub fn new(id: u64, kind: &str, name: &str, sid: &str) -> Self {
        let now = now_str();
        Self { id, kind: kind.to_string(), name: name.to_string(), enabled: true, source_id: sid.to_string(), path: String::new(),
            cloud_dir: String::new(), property: "{}".into(), scan_deleted_videos: false, scan_deleted_once: false,
            keyword_filters: String::new(), blacklist_keywords: String::new(), whitelist_keywords: String::new(), min_duration: 0, max_duration: 0,
            download_subtitle: true, download_danmaku: true, audio_only: false, flat_folder: false, ai_rename: false, ai_rename_prompt: String::new(),
            season_structure: true, subtitle_language: String::new(), ai_subtitle_language: "zh-CN".into(), generate_image_post_video: false,
            published_after: String::new(), published_before: String::new(), audio_only_m4a_only: false, download_ai_subtitle: false,
            download_charge_videos: false, split_chapters_after_download: false, use_dynamic_api: false, collection_aggregate_enabled: false,
            download_all_seasons: false, collection_type: String::new(), cover: String::new(), ai_rename_video_prompt: String::new(),
            ai_rename_audio_prompt: String::new(), filter_option: String::new(), selected_seasons: String::new(), selected_videos: String::new(),
            ai_rename_enable_multi_page: false, ai_rename_enable_collection: false, ai_rename_enable_bangumi: false, ai_rename_rename_parent_dir: false,
            created_at: now.clone(), updated_at: now }
    }
    pub fn platform(&self) -> &'static str {
        match self.kind.as_str() {
            "submission"|"favorite"|"watch_later"|"collection"|"bangumi" => "B站",
            "youtube" => "YouTube", "douyin" => "抖音", "tiktok" => "TikTok", "manga" => "B站漫画", "pugv" => "B站课程", _ => "B站",
        }
    }
    pub fn type_label(&self) -> &'static str {
        match self.kind.as_str() {
            "submission" => "UP主投稿", "favorite" => "收藏夹", "watch_later" => "稍后再看", "collection" => "合集/系列",
            "bangumi" => "番剧", "youtube" => "YouTube", "douyin" => "抖音", "tiktok" => "TikTok", "manga" => "B站漫画", "pugv" => "B站课程", _ => "其他",
        }
    }
    pub fn type_ico(&self) -> &'static str {
        match self.kind.as_str() {
            "submission" => "UP", "favorite" => "★", "watch_later" => "◷", "collection" => "❏", "bangumi" => "▶",
            "youtube" => "YT", "douyin" => "♪", "tiktok" => "TT", "manga" => "漫", "pugv" => "课", _ => "源",
        }
    }
    pub fn rel_dir(&self, settings: &Map<String, Value>) -> String {
        if !self.cloud_dir.trim().is_empty() { return clean_rel(&self.cloud_dir); }
        let key = match self.kind.as_str() { "submission" => "submission_quick_path", "favorite" => "favorite_quick_path",
            "collection" => "collection_quick_path", "bangumi" => "bangumi_quick_path", "youtube" => "qp_yt_channel",
            "douyin" => "qp_dy_author", "manga" => "manga_quick_path", "pugv" => "pugv_quick_path", _ => "" };
        let tpl = settings.get(key).map(sval).unwrap_or_default();
        if tpl.is_empty() { return format!("/Downloads/{}", self.platform()); }
        let s = tpl.replace("{{name}}", &self.name).replace("{{upper_name}}", "");
        clean_rel(&s)
    }
}
pub fn clean_rel(s: &str) -> String {
    let re = regex::Regex::new(r"/+").unwrap();
    let s = re.replace_all(s.trim(), "/");
    let s = s.trim_matches('/');
    if s.is_empty() { String::new() } else { format!("/{}", s) }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Video {
    pub id: u64, pub source_id: u64, pub item_key: String, pub title: String,
    #[serde(default="d_synced")] pub status: String, #[serde(default)] pub remote_dir: String,
    #[serde(default)] pub cover: String, #[serde(default)] pub upload_date: String, #[serde(default)] pub duration: i64,
    #[serde(default)] pub created_at: String, #[serde(default)] pub updated_at: String,
    #[serde(default)] pub source_name: String, #[serde(default)] pub source_type: String, #[serde(default)] pub upper_name: String,
    #[serde(default)] pub error: String, #[serde(default)] pub local_paths: Vec<String>, #[serde(default)] pub platform: String,
}
fn d_synced() -> String { "synced".into() }
impl Video {
    pub fn bvid(&self) -> String {
        let base = self.item_key.split(' ').last().unwrap_or(&self.item_key);
        base.split('_').next().unwrap_or(base).to_string()
    }
    pub fn page(&self) -> u32 { self.item_key.split("_p").nth(1).and_then(|s| s.parse().ok()).unwrap_or(1) }
    pub fn status_label(&self) -> &'static str {
        match self.status.as_str() { "synced" => "已同步", "pending" => "待处理", "failed" => "失败", "deleted" => "已删除", "uploading" => "上传中", _ => "未知" }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CloudFile {
    pub id: u64, pub local_path: String, pub remote_path: String, pub remote_file_id: String, pub file_name: String,
    #[serde(default)] pub size: i64, #[serde(default)] pub video_key: String, #[serde(default)] pub source_id: u64, pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Job {
    pub id: u64, pub status: String, pub trigger: String, #[serde(default)] pub started_at: String,
    #[serde(default)] pub finished_at: String, #[serde(default)] pub summary: Value, #[serde(default)] pub error: String,
    #[serde(default)] pub progress_text: String, #[serde(default)] pub progress_current: i64, #[serde(default)] pub progress_total: i64,
}
impl Job {
    pub fn status_label(&self) -> &'static str {
        match self.status.as_str() { "pending" => "排队中", "running" => "运行中", "success" => "成功", "failed" => "失败", "cancelled" => "已取消", _ => "未知" }
    }
    pub fn summary_text(&self) -> String {
        let s = &self.summary; let mut parts = vec![];
        if let Some(n) = s.get("uploaded").and_then(|v| v.as_i64()) { if n > 0 { parts.push(format!("上传{}", n)); } }
        if let Some(n) = s.get("local").and_then(|v| v.as_i64()) { if n > 0 { parts.push(format!("本地{}", n)); } }
        if let Some(n) = s.get("deleted").and_then(|v| v.as_i64()) { if n > 0 { parts.push(format!("删除{}", n)); } }
        if let Some(n) = s.get("failed").and_then(|v| v.as_i64()) { if n > 0 { parts.push(format!("失败{}", n)); } }
        if let Some(arr) = s.get("videos").and_then(|v| v.as_array()) { let v: Vec<String> = arr.iter().map(sval).filter(|x| !x.is_empty()).take(3).collect(); if !v.is_empty() { parts.push(v.join("、")); } }
        if parts.is_empty() { "-".into() } else { parts.join(" · ") }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct LogEntry { pub id: u64, pub level: String, #[serde(default)] pub job_id: Option<u64>, pub message: String, pub created_at: String, #[serde(default)] pub target: String }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct DbStats { pub sources: usize, pub videos: usize, pub files: usize, pub jobs: usize, pub logs: usize }

pub fn now_str() -> String { chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string() }
pub fn today_ymd() -> String { chrono::Local::now().format("%Y%m%d").to_string() }
pub fn config_dir() -> PathBuf {
    if let Ok(d) = std::env::var("BILI_SYNC_CONFIG_DIR") { if !d.trim().is_empty() { return PathBuf::from(d); } }
    let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".into());
    PathBuf::from(home).join(".config/bili-sync-native")
}
pub fn state_path() -> PathBuf { config_dir().join("state.json") }
pub fn default_download_dir() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".into());
    if let Ok(d) = std::env::var("BILI_SYNC_DOWNLOAD_DIR") { if !d.trim().is_empty() { return PathBuf::from(d); } }
    PathBuf::from(home).join("Videos/BiliSync")
}
pub fn logs_dir() -> PathBuf { config_dir().join("logs") }
pub fn covers_dir() -> PathBuf { config_dir().join("covers") }

pub fn load_state() -> AppState {
    let p = state_path();
    let mut st: AppState = match fs::read_to_string(&p).ok().and_then(|s| serde_json::from_str(&s).ok()) {
        Some(s) => s, None => AppState::default(),
    };
    let d = default_settings();
    for (k, v) in d { st.settings.entry(k).or_insert(v); }
    let max_id = st.sources.iter().map(|x| x.id).chain(st.jobs.iter().map(|x| x.id)).chain(st.videos.iter().map(|x| x.id))
        .chain(st.logs.iter().map(|x| x.id)).chain(st.cloud_files.iter().map(|x| x.id))
        .chain(st.queues.deletions.iter().map(|x| x.id)).chain(st.queues.danmaku.iter().map(|x| x.id))
        .chain(st.queues.source_moves.iter().map(|x| x.id)).chain(st.queues.download_tasks.iter().map(|x| x.id))
        .chain(st.queues.source_deletions.iter().map(|x| x.id)).chain(st.ai_history.iter().map(|x| x.id)).max().unwrap_or(0);
    if st.next_id <= max_id { st.next_id = max_id + 1; }
    st
}
pub fn save_state(st: &AppState) -> Result<(), String> {
    let dir = config_dir(); fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let p = state_path();
    let tmp = dir.join("state.json.tmp");
    let data = serde_json::to_string_pretty(st).map_err(|e| e.to_string())?;
    fs::write(&tmp, data).map_err(|e| e.to_string())?;
    #[cfg(unix)] { use std::os::unix::fs::PermissionsExt; let _ = fs::set_permissions(&tmp, fs::Permissions::from_mode(0o600)); }
    fs::rename(&tmp, &p).map_err(|e| e.to_string())?;
    Ok(())
}

pub fn keyword_match(src: &Source, title: &str) -> bool {
    let t = title.to_lowercase();
    let split = |s: &str| s.split(|c: char| c == ',' || c == '，' || c == ';' || c == '\n').map(|x| x.trim().to_lowercase()).filter(|x| !x.is_empty()).collect::<Vec<_>>();
    let inc = split(&src.keyword_filters); if !inc.is_empty() && !inc.iter().any(|k| t.contains(k)) { return false; }
    let black = split(&src.blacklist_keywords); if black.iter().any(|k| t.contains(k)) { return false; }
    let white = split(&src.whitelist_keywords); if !white.is_empty() && !white.iter().any(|k| t.contains(k)) { return false; }
    true
}

pub fn settings_group_order() -> Vec<String> { schema().into_iter().map(|g| g.id).collect() }
pub fn settings_snapshot_map(st: &AppState) -> BTreeMap<String, String> {
    st.settings.iter().map(|(k, v)| (k.clone(), sval(v))).collect()
}
