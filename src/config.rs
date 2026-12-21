use chrono::{DateTime, FixedOffset, Timelike, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

pub const EXAMPLE_JSON: &str = include_str!("../assets/apps_config.example.json");

pub fn bj_now() -> DateTime<FixedOffset> {
    let off = FixedOffset::east_opt(8 * 3600).unwrap();
    Utc::now().with_timezone(&off)
}
pub fn today_bj() -> String { bj_now().format("%Y-%m-%d").to_string() }
pub fn now_str() -> String { bj_now().format("%Y-%m-%d %H:%M:%S").to_string() }
pub fn now_hms() -> String { bj_now().format("%H:%M:%S").to_string() }

/// 配置/日志根目录：默认 ~/.config/daily-checkin，可用 DAILY_CHECKIN_HOME 覆盖。
pub fn home_dir() -> PathBuf {
    if let Ok(h) = std::env::var("DAILY_CHECKIN_HOME") {
        if !h.trim().is_empty() { return PathBuf::from(h); }
    }
    let base = std::env::var("XDG_CONFIG_HOME").ok().filter(|s| !s.trim().is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| ".".into())).join(".config"));
    base.join("daily-checkin")
}
pub fn cfg_path() -> PathBuf { home_dir().join("apps_config.json") }
pub fn log_dir() -> PathBuf { home_dir().join("logs") }
pub fn log_path() -> PathBuf { log_dir().join("checkin.log") }
pub fn stamp_path(name: &str) -> PathBuf { log_dir().join(format!("lastrun_{}.txt", safe_name(name))) }
pub fn lock_path() -> PathBuf { log_dir().join("_run.lock") }
pub fn labels_path() -> PathBuf { log_dir().join("_labels.json") }
pub fn dist_dir() -> PathBuf { home_dir().join("dist") }

pub fn safe_name(n: &str) -> String {
    let mut out = String::new();
    for c in n.chars() {
        if c.is_whitespace() || matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|') { out.push('_'); }
        else { out.push(c); }
    }
    out
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct AppEntry {
    pub name: String,
    #[serde(default)] pub enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub note: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub process: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub exe: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub port: Option<u32>,
    #[serde(default, rename = "waitSeconds", skip_serializing_if = "Option::is_none")] pub wait_seconds: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub retries: Option<u32>,
    #[serde(default, rename = "notfoundRecheck", skip_serializing_if = "Option::is_none")] pub notfound_recheck: Option<u32>,
    #[serde(default, rename = "keepRunning", skip_serializing_if = "Option::is_none")] pub keep_running: Option<bool>,
    #[serde(default, rename = "refreshAt", skip_serializing_if = "Option::is_none")] pub refresh_at: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")] pub openers: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")] pub actions: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")] pub done: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub bubble: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub webview2: Option<bool>,
    #[serde(default, rename = "lsKey", skip_serializing_if = "Option::is_none")] pub ls_key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub uia: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub panel: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub clickcard: Option<bool>,
    #[serde(default, rename = "winTitle", skip_serializing_if = "Option::is_none")] pub win_title: Option<String>,
    #[serde(flatten)] pub extra: Map<String, Value>,
}

impl AppEntry {
    pub fn port(&self) -> u16 { self.port.unwrap_or(0) as u16 }
    pub fn wait_seconds(&self) -> u64 { self.wait_seconds.unwrap_or(50) as u64 }
    pub fn retries(&self) -> u32 { self.retries.unwrap_or(1).max(1) }
    pub fn keep_running(&self) -> bool { self.keep_running.unwrap_or(false) }
    pub fn process_name(&self) -> &str { self.process.as_deref().unwrap_or("") }
    pub fn exe_path(&self) -> &str { self.exe.as_deref().unwrap_or("") }
    pub fn note_text(&self) -> &str { self.note.as_deref().unwrap_or("") }
    pub fn refresh_at_text(&self) -> &str { self.refresh_at.as_deref().unwrap_or("") }
    pub fn bubble_on(&self) -> bool { self.bubble.unwrap_or(false) }
    pub fn webview2_on(&self) -> bool { self.webview2.unwrap_or(false) }
    pub fn ls_key_text(&self) -> &str { self.ls_key.as_deref().unwrap_or("") }
    pub fn uia_on(&self) -> bool { self.uia.unwrap_or(false) }
    pub fn panel_on(&self) -> bool { self.panel.unwrap_or(false) }
    pub fn clickcard_on(&self) -> bool { self.clickcard.unwrap_or(false) }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Config {
    #[serde(default, skip_serializing_if = "Option::is_none")] pub comment: Option<String>,
    #[serde(default)] pub apps: Vec<AppEntry>,
    #[serde(flatten)] pub extra: Map<String, Value>,
}

pub fn load_config() -> Result<Config, String> {
    let p = cfg_path();
    let raw = fs::read_to_string(&p).map_err(|e| format!("读取配置失败 {}: {}", p.display(), e))?;
    serde_json::from_str(&raw).map_err(|e| format!("解析配置失败 {}: {}", p.display(), e))
}
pub fn save_config(cfg: &Config) -> Result<(), String> {
    let p = cfg_path();
    if let Some(parent) = p.parent() { fs::create_dir_all(parent).map_err(|e| e.to_string())?; }
    let text = serde_json::to_string_pretty(cfg).map_err(|e| e.to_string())?;
    let tmp = p.with_extension("json.tmp");
    fs::write(&tmp, text + "\n").map_err(|e| e.to_string())?;
    fs::rename(&tmp, &p).map_err(|e| e.to_string())?;
    Ok(())
}

/// 将示例配置写到配置目录（仅在缺失时）。
pub fn ensure_example_file() {
    let dir = home_dir();
    let _ = fs::create_dir_all(&dir);
    let p = dir.join("apps_config.example.json");
    if !p.exists() { let _ = fs::write(&p, EXAMPLE_JSON); }
}

pub fn parse_list_text(s: &str) -> Vec<String> {
    s.split(|c| c == ',' || c == '，' || c == '\n' || c == '\r')
        .map(|x| x.trim().to_string())
        .filter(|x| !x.is_empty())
        .collect()
}

#[derive(Clone, Debug, Default)]
pub struct Patch {
    pub enabled: Option<bool>,
    pub actions: Option<String>,
    pub done: Option<String>,
    pub openers: Option<String>,
    pub refresh_at: Option<String>,
    pub retries: Option<u32>,
    pub wait_seconds: Option<u32>,
    pub keep_running: Option<bool>,
    pub note: Option<String>,
    pub port: Option<u32>,
    pub bubble: Option<bool>,
    pub webview2: Option<bool>,
    pub ls_key: Option<String>,
}

pub fn apply_patch(app: &mut AppEntry, p: &Patch) {
    if let Some(v) = p.enabled { app.enabled = v; }
    if let Some(v) = &p.actions { app.actions = parse_list_text(v); }
    if let Some(v) = &p.done { app.done = parse_list_text(v); }
    if let Some(v) = &p.openers { app.openers = parse_list_text(v); }
    if let Some(v) = &p.refresh_at {
        let t = v.trim().to_string();
        if t.is_empty() { app.refresh_at = None; } else { app.refresh_at = Some(t); }
    }
    if let Some(v) = p.retries { app.retries = Some(v); }
    if let Some(v) = p.wait_seconds { app.wait_seconds = Some(v); }
    if let Some(v) = p.keep_running { app.keep_running = Some(v); }
    if let Some(v) = &p.note {
        if v.is_empty() { app.note = None; } else { app.note = Some(v.clone()); }
    }
    if let Some(v) = p.port { app.port = Some(v); }
    if let Some(v) = p.bubble { app.bubble = Some(v); }
    if let Some(v) = p.webview2 { app.webview2 = Some(v); }
    if let Some(v) = &p.ls_key {
        if v.is_empty() { app.ls_key = None; } else { app.ls_key = Some(v.clone()); }
    }
}

pub fn read_stamp(name: &str) -> Option<String> {
    fs::read_to_string(stamp_path(name)).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

/// 读取日志里每个 App 最近一次 RESULT 行。
pub fn last_results() -> HashMap<String, String> {
    let mut map = HashMap::new();
    let Ok(text) = fs::read_to_string(log_path()) else { return map; };
    for ln in text.lines() {
        let ln = ln.trim_end_matches('\r');
        // [ts] RESULT <app>: <result>
        let Some(rest) = ln.strip_prefix('[') else { continue };
        let Some(pos) = rest.find("] ") else { continue };
        let rest = &rest[pos + 2..];
        let Some(rest) = rest.strip_prefix("RESULT ") else { continue };
        let Some(colon) = rest.find(": ") else { continue };
        let name = rest[..colon].to_string();
        let result = rest[colon + 2..].to_string();
        map.insert(name, result);
    }
    map
}

/// 读取日志尾部 N 行（去掉可能的 BOM）。
pub fn read_log_tail(n: usize) -> String {
    let Ok(raw) = fs::read_to_string(log_path()) else { return String::new(); };
    let raw = raw.trim_start_matches('\u{feff}');
    let lines: Vec<&str> = raw.lines().collect();
    let start = lines.len().saturating_sub(n);
    lines[start..].join("\n")
}

pub fn check_refresh_reached(refresh_at: &str) -> bool {
    let t = refresh_at.trim();
    let parts: Vec<&str> = t.split(':').collect();
    if parts.len() != 2 { return true; }
    let (Ok(h), Ok(m)) = (parts[0].parse::<u32>(), parts[1].parse::<u32>()) else { return true; };
    let now = bj_now();
    let cut = now.date_naive().and_hms_opt(h, m, 0);
    match cut {
        Some(c) => now.naive_local() >= c,
        None => now.hour() >= h,
    }
}

/// 构造发给 cdp 的 labels JSON（字段名与原版一致）。
pub fn labels_json(app: &AppEntry) -> Value {
    let openers: Vec<String> = app.openers.iter().filter(|s| !s.trim().is_empty()).cloned().collect();
    serde_json::json!({
        "actions": app.actions,
        "done": app.done,
        "openers": openers,
        "bubble": app.bubble_on(),
        "lsKey": app.ls_key_text(),
    })
}

/// 前端卡片展示所需的应用状态（对齐 server.js appState）。
#[derive(Serialize, Clone)]
pub struct AppState {
    pub name: String,
    pub enabled: bool,
    pub port: u16,
    pub exe: String,
    pub refresh_at: String,
    pub retries: u32,
    pub wait_seconds: u32,
    pub keep_running: bool,
    pub bubble: bool,
    pub webview2: bool,
    pub ls_key: String,
    pub note: String,
    pub actions: Vec<String>,
    pub done: Vec<String>,
    pub openers: Vec<String>,
    pub stamp: Option<String>,
    pub uia: bool,
    pub panel: bool,
    pub clickcard: bool,
}

pub fn app_state(a: &AppEntry) -> AppState {
    AppState {
        name: a.name.clone(),
        enabled: a.enabled,
        port: a.port(),
        exe: a.exe_path().to_string(),
        refresh_at: a.refresh_at_text().to_string(),
        retries: a.retries.unwrap_or(0),
        wait_seconds: a.wait_seconds.unwrap_or(50),
        keep_running: a.keep_running(),
        bubble: a.bubble_on(),
        webview2: a.webview2_on(),
        ls_key: a.ls_key_text().to_string(),
        note: a.note_text().to_string(),
        actions: a.actions.clone(),
        done: a.done.clone(),
        openers: a.openers.clone(),
        stamp: read_stamp(&a.name),
        uia: a.uia_on(),
        panel: a.panel_on(),
        clickcard: a.clickcard_on(),
    }
}
