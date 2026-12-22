//! 本地配置：账号与令牌、接口地址、外观设置、最近访问。
//! 配置保存在用户配置目录（Linux：~/.config/macang-native/store.json，Windows：%APPDATA%\macang-native\store.json）。
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub const APP_VER: &str = "5.30.0";

#[derive(Clone, Serialize, Deserialize, Default)]
pub struct Account {
    pub login: String,
    pub token: String,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Settings {
    #[serde(default = "d_theme")]
    pub theme: String,
    #[serde(default = "d_api")]
    pub api: String,
    #[serde(default = "d_upload")]
    pub upload: String,
    #[serde(default = "d_timeout")]
    pub timeout: u64,
    #[serde(default)]
    pub accounts: Vec<Account>,
    #[serde(default)]
    pub current: String,
    #[serde(default)]
    pub scopes: String,
    #[serde(default)]
    pub recent: Vec<String>,
    #[serde(default = "d_zh")]
    pub zh: bool,
    #[serde(default)]
    pub accent: String,
    #[serde(default = "d_fs")]
    pub fs: String,
    #[serde(default = "d_fs")]
    pub density: String,
    #[serde(default)]
    pub mono: String,
    #[serde(default = "d_true")]
    pub hl: bool,
}

fn d_theme() -> String { "light".into() }
fn d_api() -> String { "https://api.github.com".into() }
fn d_upload() -> String { "https://uploads.github.com".into() }
fn d_timeout() -> u64 { 20 }
fn d_zh() -> bool { true }
fn d_true() -> bool { true }
fn d_fs() -> String { "m".into() }

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: d_theme(),
            api: d_api(),
            upload: d_upload(),
            timeout: d_timeout(),
            accounts: Vec::new(),
            current: String::new(),
            scopes: String::new(),
            recent: Vec::new(),
            zh: true,
            accent: String::new(),
            fs: d_fs(),
            density: d_fs(),
            mono: String::new(),
            hl: true,
        }
    }
}

impl Settings {
    pub fn token(&self) -> &str {
        self.accounts.iter().find(|a| a.login == self.current).map(|a| a.token.as_str()).unwrap_or("")
    }
    pub fn user(&self) -> &str {
        &self.current
    }
    pub fn is_default_api(&self) -> bool {
        self.api.trim_end_matches('/') == "https://api.github.com"
    }
    pub fn api_base(&self) -> String {
        let a = self.api.trim();
        if a.is_empty() { "https://api.github.com".into() } else { a.trim_end_matches('/').to_string() }
    }
    pub fn upload_base(&self) -> String {
        let a = self.upload.trim();
        if a.is_empty() { "https://uploads.github.com".into() } else { a.trim_end_matches('/').to_string() }
    }
    pub fn add_account(&mut self, login: &str, token: &str) {
        if let Some(a) = self.accounts.iter_mut().find(|a| a.login == login) {
            a.token = token.to_string();
        } else {
            self.accounts.push(Account { login: login.to_string(), token: token.to_string() });
        }
        self.current = login.to_string();
    }
    pub fn touch_recent(&mut self, full: &str) {
        self.recent.retain(|r| r != full);
        self.recent.insert(0, full.to_string());
        self.recent.truncate(8);
    }
}

pub struct Store {
    pub path: PathBuf,
    pub s: Settings,
}

impl Store {
    pub fn load() -> Self {
        let dir = dirs_config();
        let path = dir.join("store.json");
        let s = std::fs::read_to_string(&path)
            .ok()
            .and_then(|t| serde_json::from_str::<Settings>(&t).ok())
            .unwrap_or_default();
        Self { path, s }
    }
    pub fn save(&self) {
        if let Some(p) = self.path.parent() {
            let _ = std::fs::create_dir_all(p);
        }
        if let Ok(t) = serde_json::to_string_pretty(&self.s) {
            let _ = std::fs::write(&self.path, t);
        }
    }
}

fn dirs_config() -> PathBuf {
    if let Some(p) = std::env::var_os("MACANG_CONFIG_DIR") {
        return PathBuf::from(p);
    }
    if cfg!(windows) {
        if let Some(p) = std::env::var_os("APPDATA") {
            return PathBuf::from(p).join("macang-native");
        }
    }
    if let Some(p) = std::env::var_os("XDG_CONFIG_HOME") {
        return PathBuf::from(p).join("macang-native");
    }
    if let Some(h) = std::env::var_os("HOME") {
        return PathBuf::from(h).join(".config").join("macang-native");
    }
    PathBuf::from(".macang-native")
}
