//! 豆包驿站（dsh-doubao-dock 原生版）数据模型与持久化。
//! 对齐上游：账号池、会话凭据、模型目录与偏好、额度快照、签到状态、活动记录、超时设置。
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};

pub const DOCK_VERSION: &str = "3.4.0";
pub const DEFAULT_BASE_URL: &str = "https://www.doubao.com";
pub const DEFAULT_BOT_ID: &str = "7338286299411103781";
pub const DAILY_CHECKIN_GROUP: &str = "pc_incentive_task_mvp_v3";
pub const DEFAULT_CONTEXT_WINDOW: i64 = 128_000;
const MAX_ACTIVITIES: usize = 200;

static ID_SEQ: AtomicU64 = AtomicU64::new(1);

pub fn now_secs() -> i64 {
    chrono::Utc::now().timestamp()
}

pub fn new_id(prefix: &str) -> String {
    let n = ID_SEQ.fetch_add(1, Ordering::Relaxed);
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    format!("{}_{:x}{:03x}", prefix, t as u64, n & 0xfff)
}

pub fn beijing_date() -> String {
    let off = chrono::FixedOffset::east_opt(8 * 3600).unwrap();
    chrono::Utc::now().with_timezone(&off).format("%Y-%m-%d").to_string()
}

pub fn beijing_hm() -> String {
    let off = chrono::FixedOffset::east_opt(8 * 3600).unwrap();
    chrono::Utc::now().with_timezone(&off).format("%H:%M").to_string()
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize, Default)]
pub struct ReasoningLevel {
    pub id: String,
    pub name: String,
    pub level: i64,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize, Default)]
pub struct ModelInfo {
    pub id: String,
    pub name: String,
    pub model_item_key: String,
    #[serde(default)]
    pub badge: String,
    #[serde(default)]
    pub subscription_required: bool,
    #[serde(default)]
    pub reasoning_levels: Vec<ReasoningLevel>,
    #[serde(default)]
    pub default_effort: String,
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub images: bool,
    #[serde(default)]
    pub reasoning: bool,
    #[serde(default)]
    pub thinking: String,
    #[serde(default = "default_ctx")]
    pub context_window: i64,
    #[serde(default = "default_max_tokens")]
    pub max_tokens: i64,
}

fn default_ctx() -> i64 { DEFAULT_CONTEXT_WINDOW }
fn default_max_tokens() -> i64 { 8192 }

impl ModelInfo {
    pub fn effort_or_default(&self, pref: &ModelPref) -> String {
        if !pref.reasoning_effort.is_empty() {
            return pref.reasoning_effort.clone();
        }
        if !self.default_effort.is_empty() {
            return self.default_effort.clone();
        }
        self.reasoning_levels.last().map(|l| l.id.clone()).unwrap_or_else(|| "5".into())
    }
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize, Default)]
pub struct ModelPref {
    pub enabled: bool,
    pub images: bool,
    pub reasoning: bool,
    pub reasoning_effort: String,
    pub context_window: i64,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize, Default)]
pub struct QuotaWindow {
    pub name: String,
    #[serde(default)]
    pub total: Option<f64>,
    #[serde(default)]
    pub used: Option<f64>,
    #[serde(default)]
    pub remaining: Option<f64>,
    #[serde(default)]
    pub unit: String,
    #[serde(default)]
    pub reset_at: String,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize, Default)]
pub struct DockAccount {
    pub id: String,
    pub name: String,
    #[serde(default = "default_platform")]
    pub platform: String,
    #[serde(default)]
    pub user_id: String,
    #[serde(default)]
    pub nickname: String,
    #[serde(default)]
    pub cookie: String,
    #[serde(default)]
    pub user_agent: String,
    #[serde(default)]
    pub sec_chua: String,
    #[serde(default)]
    pub referer: String,
    #[serde(default)]
    pub query: BTreeMap<String, String>,
    #[serde(default)]
    pub logged_in: bool,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub credits: Option<f64>,
    #[serde(default)]
    pub expiring: Option<f64>,
    #[serde(default)]
    pub plan_name: String,
    #[serde(default)]
    pub windows: Vec<QuotaWindow>,
    #[serde(default)]
    pub quota_updated_at: i64,
    /// pending | already | unavailable | failed | unknown
    #[serde(default)]
    pub checkin_status: String,
    #[serde(default)]
    pub checkin_reward: Option<f64>,
    #[serde(default)]
    pub checkin_date: String,
    #[serde(default)]
    pub checkin_checked_at: i64,
    #[serde(default)]
    pub last_check: i64,
    #[serde(default)]
    pub last_error: String,
    #[serde(default)]
    pub login_at: i64,
    #[serde(default)]
    pub cooldown_until: i64,
    #[serde(default)]
    pub model_prefs: BTreeMap<String, ModelPref>,
}

fn default_platform() -> String { "doubao".into() }
fn default_true() -> bool { true }

impl DockAccount {
    pub fn prefs(&self, m: &ModelInfo) -> ModelPref {
        self.model_prefs.get(&m.id).cloned().unwrap_or_else(|| ModelPref {
            enabled: m.enabled,
            images: m.images,
            reasoning: m.reasoning,
            reasoning_effort: m.default_effort.clone(),
            context_window: m.context_window,
        })
    }
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct DockSettings {
    #[serde(default = "default_base_url")]
    pub base_url: String,
    #[serde(default = "default_bridge_port")]
    pub bridge_port: u16,
    /// auto：有官方客户端签名桥则走桥，否则直连（本地兼容）；bridge：严格签名桥；direct：仅直连
    #[serde(default = "default_bridge_mode")]
    pub bridge_mode: String,
    #[serde(default)]
    pub auto_checkin: bool,
    #[serde(default = "default_timeout")]
    pub first_timeout_sec: i64,
    #[serde(default = "default_timeout")]
    pub idle_timeout_sec: i64,
    #[serde(default = "default_total_timeout")]
    pub total_timeout_sec: i64,
    #[serde(default = "default_ctx")]
    pub context_window: i64,
}

fn default_base_url() -> String { DEFAULT_BASE_URL.into() }
fn default_bridge_port() -> u16 { 9222 }
fn default_bridge_mode() -> String { "auto".into() }
fn default_timeout() -> i64 { 180 }
fn default_total_timeout() -> i64 { 1800 }

impl Default for DockSettings {
    fn default() -> Self {
        DockSettings {
            base_url: default_base_url(), bridge_port: default_bridge_port(), bridge_mode: default_bridge_mode(),
            auto_checkin: false, first_timeout_sec: default_timeout(), idle_timeout_sec: default_timeout(),
            total_timeout_sec: default_total_timeout(), context_window: DEFAULT_CONTEXT_WINDOW,
        }
    }
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize, Default)]
pub struct Activity {
    pub id: String,
    pub time: String,
    pub ts: i64,
    /// checkin | account | model | quota | connection | chat
    pub category: String,
    /// success | error | partial | info
    pub outcome: String,
    pub action: String,
    pub account: String,
    pub account_id: String,
    pub detail: String,
    pub error_code: String,
    pub suggestion: String,
    pub reward: Option<f64>,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct ConversationCursor {
    pub account_id: String,
    pub conversation_id: String,
    pub section_id: String,
    pub message_index: Option<i64>,
    pub updated_at: i64,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct DockData {
    pub version: String,
    #[serde(default)]
    pub accounts: Vec<DockAccount>,
    #[serde(default)]
    pub selected_account: String,
    #[serde(default)]
    pub models: Vec<ModelInfo>,
    #[serde(default)]
    pub models_synced_at: i64,
    #[serde(default)]
    pub settings: DockSettings,
    #[serde(default)]
    pub activities: Vec<Activity>,
    #[serde(default)]
    pub conversations: Vec<ConversationCursor>,
    #[serde(default)]
    pub auto_checkin_date: String,
}

impl Default for DockData {
    fn default() -> Self {
        DockData {
            version: DOCK_VERSION.into(), accounts: vec![], selected_account: String::new(), models: vec![],
            models_synced_at: 0, settings: DockSettings::default(), activities: vec![],
            conversations: vec![], auto_checkin_date: String::new(),
        }
    }
}

pub type DockHandle = std::sync::Arc<DockState>;

pub struct DockState {
    pub dir: PathBuf,
    pub data: Mutex<DockData>,
    pub rev: AtomicU64,
}

impl DockState {
    pub fn data_path(&self) -> PathBuf { self.dir.join("dock.json") }
    pub fn log_path(&self) -> PathBuf { self.dir.join("dock.log") }

    pub fn save_now(&self) {
        let data = self.data.lock().unwrap().clone();
        let _ = fs::create_dir_all(&self.dir);
        let path = self.data_path();
        let tmp = self.dir.join("dock.json.tmp");
        if let Ok(s) = serde_json::to_string_pretty(&data) {
            if let Ok(mut f) = fs::File::create(&tmp) {
                let _ = f.write_all(s.as_bytes());
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    let _ = fs::set_permissions(&tmp, fs::Permissions::from_mode(0o600));
                }
                let _ = f.flush();
                drop(f);
                let _ = fs::rename(&tmp, &path);
            }
        }
        self.rev.fetch_add(1, Ordering::Relaxed);
    }

    pub fn touch(&self) { self.rev.fetch_add(1, Ordering::Relaxed); }

    pub fn log(&self, msg: &str) {
        let _ = fs::create_dir_all(&self.dir);
        if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(self.log_path()) {
            let _ = writeln!(f, "[{}] {}", chrono::Local::now().format("%m-%d %H:%M:%S"), msg);
        }
    }

    pub fn add_activity(&self, category: &str, outcome: &str, action: &str, account: &DockAccount, detail: &str, code: &str, suggestion: &str, reward: Option<f64>) {
        let mut d = self.data.lock().unwrap();
        let mut list = d.activities.clone();
        let a = Activity {
            id: new_id("act"), time: beijing_hm(), ts: now_secs(), category: category.into(), outcome: outcome.into(),
            action: action.into(), account: account.name.clone(), account_id: account.id.clone(),
            detail: detail.chars().take(400).collect(), error_code: code.into(), suggestion: suggestion.into(), reward,
        };
        list.insert(0, a);
        d.activities = list.into_iter().take(MAX_ACTIVITIES).collect();
        drop(d);
        self.save_now();
    }

    pub fn select_account(&self, id: &str) -> Result<(), String> {
        let mut d = self.data.lock().unwrap();
        if !d.accounts.iter().any(|a| a.id == id) { return Err("账号不存在".into()); }
        d.selected_account = id.into();
        drop(d);
        self.save_now();
        Ok(())
    }

    pub fn selected(&self) -> Option<DockAccount> {
        let d = self.data.lock().unwrap();
        if !d.selected_account.is_empty() {
            if let Some(a) = d.accounts.iter().find(|a| a.id == d.selected_account) { return Some(a.clone()); }
        }
        d.accounts.first().cloned()
    }

    pub fn account(&self, id: &str) -> Option<DockAccount> {
        self.data.lock().unwrap().accounts.iter().find(|a| a.id == id).cloned()
    }

    pub fn upsert_account(&self, acc: DockAccount) -> DockAccount {
        let mut d = self.data.lock().unwrap();
        if let Some(pos) = d.accounts.iter().position(|a| a.id == acc.id) {
            d.accounts[pos] = acc.clone();
        } else {
            d.accounts.push(acc.clone());
        }
        if d.selected_account.is_empty() { d.selected_account = acc.id.clone(); }
        drop(d);
        self.save_now();
        acc
    }

    pub fn add_account_from_session(&self, name: &str, cookie: &str, ua: &str, sec_chua: &str, referer: &str,
                                    query: BTreeMap<String, String>, user_id: &str, nickname: &str, platform: &str) -> DockAccount {
        let mut d = self.data.lock().unwrap();
        // 同一 userId 再次登录：更新已有会话（对齐上游）
        if !user_id.is_empty() {
            if let Some(pos) = d.accounts.iter().position(|a| a.user_id == user_id && a.platform == platform) {
                let a = &mut d.accounts[pos];
                a.name = if name.trim().is_empty() { a.name.clone() } else { name.trim().to_string() };
                a.cookie = cookie.into(); a.user_agent = ua.into(); a.sec_chua = sec_chua.into();
                if !referer.is_empty() { a.referer = referer.into(); }
                if !query.is_empty() { a.query = query; }
                a.logged_in = true; a.login_at = now_secs(); a.last_error.clear(); a.cooldown_until = 0;
                let out = a.clone();
                drop(d);
                self.save_now();
                return out;
            }
        }
        let id = new_id("acc");
        let acc = DockAccount {
            id: id.clone(), name: if name.trim().is_empty() { "豆包工作账号".into() } else { name.trim().to_string() },
            platform: platform.into(), user_id: user_id.into(), nickname: nickname.into(), cookie: cookie.into(),
            user_agent: ua.into(), sec_chua: sec_chua.into(), referer: referer.into(), query, logged_in: true,
            enabled: true, checkin_status: "pending".into(), login_at: now_secs(), ..Default::default()
        };
        d.accounts.push(acc.clone());
        if d.selected_account.is_empty() { d.selected_account = id; }
        drop(d);
        self.save_now();
        acc
    }

    pub fn remove_account(&self, id: &str) -> Result<(), String> {
        let mut d = self.data.lock().unwrap();
        d.accounts.retain(|a| a.id != id);
        if d.selected_account == id { d.selected_account = d.accounts.first().map(|a| a.id.clone()).unwrap_or_default(); }
        d.conversations.retain(|c| c.account_id != id);
        drop(d);
        self.save_now();
        Ok(())
    }

    pub fn update_account<F: FnOnce(&mut DockAccount)>(&self, id: &str, f: F) -> Result<DockAccount, String> {
        let mut d = self.data.lock().unwrap();
        let pos = d.accounts.iter().position(|a| a.id == id).ok_or("账号不存在")?;
        f(&mut d.accounts[pos]);
        let out = d.accounts[pos].clone();
        drop(d);
        self.save_now();
        Ok(out)
    }

    pub fn cursor(&self, account_id: &str) -> Option<ConversationCursor> {
        self.data.lock().unwrap().conversations.iter().find(|c| c.account_id == account_id).cloned()
    }

    pub fn save_cursor(&self, c: ConversationCursor) {
        let mut d = self.data.lock().unwrap();
        d.conversations.retain(|x| x.account_id != c.account_id);
        d.conversations.push(c);
        drop(d);
        self.save_now();
    }

    pub fn clear_cursor(&self, account_id: &str) {
        let mut d = self.data.lock().unwrap();
        d.conversations.retain(|c| c.account_id != account_id);
        drop(d);
        self.save_now();
    }

    pub fn update_auto_checkin_date(&self, date: &str) {
        { let mut d = self.data.lock().unwrap(); d.auto_checkin_date = date.to_string(); }
        self.save_now();
    }

    pub fn export_backup(&self) -> Value {
        let d = self.data.lock().unwrap();
        let accounts: Vec<Value> = d.accounts.iter().map(|a| json!({
            "label": a.name,
            "session": {
                "cookie": a.cookie, "userAgent": a.user_agent, "referer": a.referer,
                "secChUa": a.sec_chua, "query": a.query,
            }
        })).collect();
        json!({
            "format": "dsh-doubao-dock.accounts", "version": 1,
            "exportedAt": chrono::Local::now().to_rfc3339(), "accounts": accounts,
        })
    }
}

pub fn data_dir() -> PathBuf {
    if let Ok(v) = std::env::var("DOUBAO_DOCK_DIR") {
        if !v.trim().is_empty() { return PathBuf::from(v); }
    }
    let base = std::env::var("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or_else(|_| {
        PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| "/tmp".into())).join(".config")
    });
    base.join("doubao-desktop")
}

static GLOBAL: OnceLock<DockHandle> = OnceLock::new();

pub fn global() -> DockHandle {
    GLOBAL.get_or_init(|| {
        let dir = data_dir();
        let data = fs::read_to_string(dir.join("dock.json")).ok()
            .and_then(|s| serde_json::from_str::<DockData>(&s).ok())
            .unwrap_or_default();
        std::sync::Arc::new(DockState { dir, data: Mutex::new(data), rev: AtomicU64::new(1) })
    }).clone()
}

/// 仅测试/CLI 指定目录时重新加载一个独立 handle（不污染全局）。
pub fn open_at(dir: PathBuf) -> DockHandle {
    let data = fs::read_to_string(dir.join("dock.json")).ok()
        .and_then(|s| serde_json::from_str::<DockData>(&s).ok())
        .unwrap_or_default();
    std::sync::Arc::new(DockState { dir, data: Mutex::new(data), rev: AtomicU64::new(1) })
}

/// 解析导入备份（本软件导出格式 / 上游格式），返回 (label, session) 列表。
pub fn parse_backup(v: &Value) -> Result<Vec<(String, BTreeMap<String, String>)>, String> {
    let format = v.get("format").and_then(|x| x.as_str()).unwrap_or("");
    if format != "dsh-doubao-dock.accounts" || v.get("version").and_then(|x| x.as_i64()) != Some(1) {
        return Err("不是有效的豆包驿站账号备份（format/version 不匹配）".into());
    }
    let arr = v.get("accounts").and_then(|x| x.as_array()).ok_or("备份缺少 accounts")?;
    if arr.len() > 50 { return Err("单个备份最多 50 个账号".into()); }
    let mut out = Vec::new();
    for it in arr {
        let label = it.get("label").and_then(|x| x.as_str()).unwrap_or("导入账号").to_string();
        let s = it.get("session").ok_or("备份账号缺少 session")?;
        let mut m = BTreeMap::new();
        for (k, dst) in [("cookie", "cookie"), ("userAgent", "ua"), ("referer", "referer"), ("secChUa", "sec"), ("query", "query")] {
            if let Some(val) = s.get(k) {
                match val {
                    Value::String(t) => { m.insert(dst.into(), t.clone()); }
                    Value::Object(o) => {
                        let mut parts: Vec<String> = vec![];
                        for (qk, qv) in o { if let Some(qs) = qv.as_str() { parts.push(format!("{}={}", qk, qs)); } }
                        m.insert(dst.into(), parts.join("&"));
                    }
                    _ => {}
                }
            }
        }
        if !m.get("cookie").map(|c| c.contains("sessionid=")).unwrap_or(false) {
            return Err(format!("账号「{}」的会话缺少 sessionid", label));
        }
        out.push((label, m));
    }
    Ok(out)
}
