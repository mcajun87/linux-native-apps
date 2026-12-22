//! 本地状态：设置、收藏、下载记录，保存在 ~/.config/jithub-native/。
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Settings {
    /// system | light | dark
    pub theme: String,
    pub download_dir: String,
    pub use_mirror: bool,
    pub mirror_prefix: String,
    pub gh_token: String,
    pub ai_base: String,
    pub ai_key: String,
    pub ai_model: String,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            theme: "system".into(),
            download_dir: default_download_dir().to_string_lossy().to_string(),
            use_mirror: false,
            mirror_prefix: "https://gh-proxy.com/".into(),
            gh_token: String::new(),
            ai_base: "https://api.openai.com/v1".into(),
            ai_key: String::new(),
            ai_model: "gpt-4o-mini".into(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Transfer {
    pub id: u64,
    pub repo: String,
    pub title: String,
    pub name: String,
    pub url: String,
    pub size: u64,
    pub done: u64,
    /// queued | downloading | paused | complete | failed | cancelled
    pub status: String,
    pub path: String,
    pub message: String,
    pub created: i64,
    pub tag: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Store {
    pub settings: Settings,
    pub favorites: Vec<String>,
    pub history: Vec<Transfer>,
    pub next_id: u64,
}

impl Default for Store {
    fn default() -> Self {
        Store { settings: Settings::default(), favorites: Vec::new(), history: Vec::new(), next_id: 1 }
    }
}

pub fn home_dir() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."))
}

pub fn default_download_dir() -> PathBuf {
    home_dir().join("Downloads").join("Jithub")
}

#[derive(Clone)]
pub struct Paths {
    pub config_dir: PathBuf,
    pub cache_dir: PathBuf,
    pub assets_dir: PathBuf,
}

impl Paths {
    pub fn new() -> Self {
        let cfg = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| home_dir().join(".config"))
            .join("jithub-native");
        let cache = std::env::var_os("XDG_CACHE_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| home_dir().join(".cache"))
            .join("jithub-native");
        let assets = assets_dir();
        let _ = std::fs::create_dir_all(&cfg);
        let _ = std::fs::create_dir_all(&cache);
        Paths { config_dir: cfg, cache_dir: cache, assets_dir: assets }
    }
    pub fn store_file(&self) -> PathBuf {
        self.config_dir.join("store.json")
    }
    pub fn catalog_file(&self) -> PathBuf {
        self.config_dir.join("catalog.json")
    }
    pub fn img_dir(&self) -> PathBuf {
        self.cache_dir.join("img")
    }
    pub fn icons_dir(&self) -> PathBuf {
        self.assets_dir.join("icons")
    }
    pub fn icon_file(&self, full_name: &str) -> PathBuf {
        self.icons_dir().join(format!("{}.png", full_name.replace('/', "__")))
    }
}

fn assets_dir() -> PathBuf {
    if let Some(p) = std::env::var_os("JITHUB_ASSETS") {
        let p = PathBuf::from(p);
        if p.exists() {
            return p;
        }
    }
    let installed = PathBuf::from("/usr/share/jithub/assets");
    if installed.exists() {
        return installed;
    }
    let dev = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets");
    if dev.exists() {
        return dev;
    }
    PathBuf::from("/usr/share/jithub/assets")
}

impl Store {
    pub fn load(paths: &Paths) -> Store {
        std::fs::read_to_string(paths.store_file())
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }
    pub fn save(&self, paths: &Paths) {
        if let Ok(s) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(paths.store_file(), s);
        }
    }
    pub fn is_favorite(&self, full_name: &str) -> bool {
        self.favorites.iter().any(|f| f.eq_ignore_ascii_case(full_name))
    }
    pub fn toggle_favorite(&mut self, full_name: &str) -> bool {
        if self.is_favorite(full_name) {
            self.favorites.retain(|f| !f.eq_ignore_ascii_case(full_name));
            false
        } else {
            self.favorites.push(full_name.to_string());
            true
        }
    }
}