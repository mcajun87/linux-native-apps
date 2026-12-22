//! 数据模型（对齐上游 youjmusic 的 Rust 后端 / TypeScript 类型语义）
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Singer { pub mid: String, pub name: String }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Album { pub mid: String, pub name: String, pub pmid: String }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SongFile {
    pub media_mid: String,
    pub size_flac: i64,
    pub size_320mp3: i64,
    pub size_192ogg: i64,
    pub size_128mp3: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Song {
    pub mid: String,
    pub name: String,
    pub subtitle: String,
    pub interval: i64,
    pub singer: Vec<Singer>,
    pub album: Album,
    pub file: SongFile,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub cover_url: String,
}

impl Song {
    pub fn singer_names(&self) -> String {
        let s = self.singer.iter().map(|x| x.name.clone()).collect::<Vec<_>>().join("、");
        if s.is_empty() { "未知歌手".into() } else { s }
    }
    pub fn singer_slash(&self) -> String {
        let s = self.singer.iter().map(|x| x.name.clone()).collect::<Vec<_>>().join(" / ");
        if s.is_empty() { "未知歌手".into() } else { s }
    }
    pub fn cover(&self) -> String {
        if matches!(self.source.as_str(), "netease" | "kuwo") && !self.cover_url.is_empty() { return self.cover_url.clone(); }
        if self.album.mid.is_empty() { return String::new(); }
        format!("{}/T002R500x500M000{}.jpg", net_base_cover(), self.album.mid)
    }
    pub fn quality_size(&self, q_code: i32) -> i64 {
        if self.source == "netease" {
            let br = match q_code { 0 => 128000, 1 => 320000, 2 => 955304, 3 => 1724414, 4 => 2938050, _ => 320000 };
            return br * self.interval / 8;
        }
        if self.source == "kuwo" {
            if self.file.size_320mp3 > 0 { return self.file.size_320mp3; }
            return 128000 * self.interval / 8;
        }
        match q_code { 0 => self.file.size_flac, 1 => if self.file.size_320mp3 > 0 { self.file.size_320mp3 } else { self.file.size_192ogg }, _ => if self.file.size_192ogg > 0 { self.file.size_192ogg } else { self.file.size_128mp3 } }
    }
}

fn env_base(k: &str, def: &str) -> String { std::env::var(k).ok().filter(|v| !v.trim().is_empty()).unwrap_or_else(|| def.to_string()).trim_end_matches('/').to_string() }
pub fn net_base_cover() -> String { env_base("YOUZI_QQ_COVER_BASE", "https://y.qq.com/music/photo_new") }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchResult { pub sum: i64, pub nextpage: i64, pub curpage: i64, pub songs: Vec<Song> }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct DownloadInfo { pub purl: String, pub result: i64, pub filename: String, pub songmid: String, pub ekey: String }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct LoginState {
    pub authst: String,
    pub uin: String,
    pub found: bool,
    pub vip: bool,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct NeLogin {
    pub found: bool,
    pub nickname: String,
    pub user_id: i64,
    pub vip_type: i64,
    pub music_u: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QqPlaylist { pub id: String, pub name: String, pub cover: String, pub song_count: i64, pub kind: String }
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NePlaylist { pub id: String, pub name: String, pub cover: String, pub song_count: i64, pub kind: String }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Settings {
    #[serde(default = "default_output_dir")]
    pub output_dir: String,
    #[serde(default = "default_true")]
    pub save_cover: bool,
    #[serde(default = "default_quality")]
    pub quality: i32,
    #[serde(default = "default_quality")]
    pub netease_quality: i32,
    #[serde(default)]
    pub background_image: String,
    #[serde(default)]
    pub background_fade: i32,
    #[serde(default)]
    pub background_dim: i32,
    #[serde(default = "default_minus_one")]
    pub background_ink: i32,
    #[serde(default = "default_concurrent")]
    pub max_concurrent: i32,
}
fn default_true() -> bool { true }
fn default_quality() -> i32 { 1 }
fn default_minus_one() -> i32 { -1 }
fn default_concurrent() -> i32 { 5 }
pub fn default_output_dir() -> String {
    let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".into());
    format!("{}/Music/youzi_music", home)
}
impl Default for Settings {
    fn default() -> Self {
        Self { output_dir: default_output_dir(), save_cover: true, quality: 1, netease_quality: 1, background_image: String::new(), background_fade: 0, background_dim: 0, background_ink: -1, max_concurrent: 5 }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalTrack {
    pub path: String,
    pub name: String,
    pub size: u64,
    pub ext: String,
    pub cover: Option<String>,
    pub lyric: Option<String>,
    pub source: String,
    pub mtime: i64,
    pub added_at: i64,
    pub song_key: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DupFile { pub path: String, pub size: i64, pub fmt: String }
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DupGroup { pub title: String, pub files: Vec<DupFile> }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Playlist {
    pub id: i64,
    pub name: String,
    pub track_count: i64,
    pub created_at: i64,
    pub cover: Option<String>,
    pub source: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlaylistTrack {
    pub id: i64,
    pub playlist_id: i64,
    pub path: String,
    pub title: String,
    pub artist: String,
    pub cover: Option<String>,
    pub added_at: i64,
    pub downloaded: bool,
    pub songmid: Option<String>,
    pub media_mid: Option<String>,
    pub album_mid: Option<String>,
    pub source: String,
    pub lyric: Option<String>,
    pub format: Option<String>,
    pub size: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct UnlockResult {
    pub success: bool,
    pub output_path: String,
    pub format: String,
    pub quality: String,
    pub downgraded: bool,
    pub size: u64,
    pub cover_path: String,
    pub lyric_path: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum TaskStatus { Queued, Downloading, Done, Error }
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadTask {
    pub id: String,
    pub song: Song,
    pub singer_name: String,
    pub status: TaskStatus,
    pub message: String,
    pub downloaded: u64,
    pub total: u64,
    pub output_path: String,
    pub cover_path: String,
    pub lyric_path: String,
}

pub fn fmt_duration(sec: i64) -> String { let s = sec.max(0); format!("{}:{:02}", s / 60, s % 60) }
pub fn fmt_size(n: u64) -> String {
    if n >= 1048576 { format!("{:.1} MB", n as f64 / 1048576.0) }
    else if n >= 1024 { format!("{:.0} KB", n as f64 / 1024.0) }
    else { format!("{} B", n) }
}