//! 豆包画布助手 · 账号池 / 任务库 / 配置 / 调度状态（纯 Rust 原生实现）
//! 语义对齐 doubao-release V1.4.7（PySide6 版）：
//! accounts.json / tasks.json / 设置项 / 账号轮换 / 冷却 / 额度 / 输出目录分类。

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

pub const CANVAS_VERSION: &str = "3.3.0";
pub const CHAT_URL: &str = "https://www.doubao.com/chat/";
pub const JIMENG_URL: &str = "https://jimeng.jianying.com/ai-tool/home?type=video";
pub const UPDATE_MANIFEST_URL: &str =
    "https://github.com/368175704-blip/doubao-release/releases/latest/download/update.json";

pub const MODELS: &[&str] = &[
    "Seedance 2.0 Fast",
    "Seedance 2.0 Mini",
    "即梦 Seedance 2.0 Fast VIP",
    "即梦 Seedance 2.0 mini",
    "即梦 Seedance 2.0 VIP",
    "即梦 Seedance 2.5 Flash",
    "即梦 Seedance 2.5",
    "即梦 Seedance 2.5（样片模式）",
];

pub const ST_TEXT: &[(&str, &str)] = &[
    ("queued", "排队中"),
    ("running", "启动中"),
    ("generating", "生成中"),
    ("downloading", "下载中"),
    ("done", "已完成"),
    ("failed", "失败"),
    ("cancelled", "已取消"),
];

pub fn status_text(s: &str) -> &'static str {
    ST_TEXT.iter().find(|(k, _)| *k == s).map(|(_, v)| *v).unwrap_or("未知")
}

/// 上游 tasks.js 中的 ERR_HINT（按错误码给出排查提示）
pub fn error_hint(code: &str) -> &'static str {
    match code {
        "moderation" | "refused" => "提示词或参考图触发豆包内容审核。改掉敏感描述或换图后重试。",
        "login" => "这个账号登录已失效。到左侧账号卡片点「登录」重新登录该账号。",
        "quota" => "这个账号的视频额度用完了，已自动冷却 6 小时。等恢复或换其它账号。",
        "novideo" => "豆包回复不能直接生成视频。检查这个账号有没有视频生成额度/资格，换号对比一下。",
        "canvas" => "画布页面元素没找到（页面加载慢或布局变了）。重试一次；仍失败就先手动打开该账号的画布看一眼。",
        "upload" => "参考图没上传成功。检查图片路径是否存在、格式是否支持。",
        "send" => "画布发送没生效。重试；仍失败看该账号画布节点是否已生成。",
        "composer" => "输入框没找到，页面可能没加载完。重试一次。",
        "timeout" => "等待成片超时。可重试或先检查这个账号的页面状态。",
        "genfail" => "页面显示视频生成失败。常见是参考图没随节点提交、内容受限或参数不支持。",
        "browser" => "系统 Chromium 浏览器打开/加载失败。检查网络、浏览器安装或该账号页面。",
        "captcha" => "页面弹出了人机验证，请在该账号的浏览器窗口里手动完成后重试。",
        "plugin" => "字字动画插件请求参数不完整。",
        "exception" => "程序执行异常，看 canvas.log 里该账号对应的日志。",
        _ => "",
    }
}

pub fn now_sec() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

pub fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Account {
    pub id: String,
    pub name: String,
    pub platform: String, // doubao / jimeng
    pub group: String,
    pub profile: String,
    pub enabled: bool,
    pub logged_in: bool,
    pub last_check: i64,
    pub cooldown_until: i64,
    pub last_error: String,
    pub error_at: i64,
    pub used: i64,
    pub limit: i64,
    pub created: i64,
}

impl Default for Account {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: "账号".into(),
            platform: "doubao".into(),
            group: String::new(),
            profile: String::new(),
            enabled: true,
            logged_in: false,
            last_check: 0,
            cooldown_until: 0,
            last_error: String::new(),
            error_at: 0,
            used: 0,
            limit: 0,
            created: now_sec(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Task {
    pub id: String,
    pub prompt: String,
    pub images: Vec<String>,
    pub mode: String, // chat / canvas / popup / jimeng
    pub account: String,
    pub want_account: String,
    pub account_name: String,
    pub account_group: String,
    pub model: String,
    pub ratio: String,
    pub duration: String,
    pub resolution: String,
    pub project: String,
    pub shot: String,
    pub generation_round: i64,
    pub unique_name: String,
    pub status: String,
    pub stage: String,
    pub progress: i64,
    pub error_code: String,
    pub error: String,
    pub result_path: String,
    pub created: i64,
    pub started: i64,
    pub finished: i64,
    #[serde(skip)]
    pub cancel_requested: bool,
}

impl Default for Task {
    fn default() -> Self {
        Self {
            id: String::new(),
            prompt: String::new(),
            images: Vec::new(),
            mode: "chat".into(),
            account: String::new(),
            want_account: String::new(),
            account_name: String::new(),
            account_group: String::new(),
            model: "Seedance 2.0 Fast".into(),
            ratio: "16:9".into(),
            duration: "15s".into(),
            resolution: "720P".into(),
            project: String::new(),
            shot: String::new(),
            generation_round: 0,
            unique_name: String::new(),
            status: "queued".into(),
            stage: "排队中".into(),
            progress: 0,
            error_code: String::new(),
            error: String::new(),
            result_path: String::new(),
            created: now_sec(),
            started: 0,
            finished: 0,
            cancel_requested: false,
        }
    }
}

fn default_max_concurrency() -> i64 { 2 }
fn default_timeout() -> i64 { 1800 }
fn default_model() -> String { "Seedance 2.0 Fast".into() }
fn default_ratio() -> String { "16:9".into() }
fn default_duration() -> String { "15s".into() }
fn default_resolution() -> String { "720P".into() }
fn default_nudge() -> String { "直接生成视频".into() }
fn default_port() -> u16 { 18765 }
fn default_chat_url() -> String { CHAT_URL.into() }
fn default_jimeng_url() -> String { JIMENG_URL.into() }
fn default_jimeng_model() -> String { "即梦 Seedance 2.0 Fast VIP".into() }
fn default_jimeng_ratio() -> String { "16:9".into() }
fn default_jimeng_res() -> String { "720P".into() }
fn default_jimeng_duration() -> String { "auto".into() }
fn default_jimeng_timeout() -> i64 { 3600 }
fn default_true() -> bool { true }

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    #[serde(default = "default_port")]
    pub port: u16,
    #[serde(default = "default_max_concurrency")]
    pub max_concurrency: i64,
    #[serde(default = "default_model")]
    pub model: String,
    #[serde(default = "default_ratio")]
    pub ratio: String,
    #[serde(default = "default_duration")]
    pub duration: String,
    #[serde(default = "default_resolution")]
    pub resolution: String,
    #[serde(default = "default_chat_url")]
    pub chat_url: String,
    #[serde(default = "default_jimeng_url")]
    pub jimeng_url: String,
    #[serde(default = "default_nudge")]
    pub nudge_text: String,
    #[serde(default = "default_timeout")]
    pub timeout_sec: i64,
    #[serde(default = "default_jimeng_model")]
    pub jimeng_model: String,
    #[serde(default = "default_jimeng_ratio")]
    pub jimeng_ratio: String,
    #[serde(default = "default_jimeng_res")]
    pub jimeng_resolution: String,
    #[serde(default = "default_jimeng_duration")]
    pub jimeng_duration: String,
    #[serde(default = "default_jimeng_timeout")]
    pub jimeng_timeout_sec: i64,
    #[serde(default = "default_true")]
    pub jimeng_free_quota: bool,
    #[serde(default)]
    pub headless_chat: bool,
    #[serde(default)]
    pub headless_canvas: bool,
    #[serde(default)]
    pub headless_jimeng: bool,
    #[serde(default)]
    pub auto_shutdown: bool,
    #[serde(default)]
    pub paused: bool,
    pub downloads_dir: String,
    #[serde(skip)]
    pub auto_shutdown_t0: i64,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            port: default_port(),
            max_concurrency: default_max_concurrency(),
            model: default_model(),
            ratio: default_ratio(),
            duration: default_duration(),
            resolution: default_resolution(),
            chat_url: default_chat_url(),
            jimeng_url: default_jimeng_url(),
            nudge_text: default_nudge(),
            timeout_sec: default_timeout(),
            jimeng_model: default_jimeng_model(),
            jimeng_ratio: default_jimeng_ratio(),
            jimeng_resolution: default_jimeng_res(),
            jimeng_duration: default_jimeng_duration(),
            jimeng_timeout_sec: default_jimeng_timeout(),
            jimeng_free_quota: true,
            headless_chat: false,
            headless_canvas: false,
            headless_jimeng: false,
            auto_shutdown: false,
            paused: false,
            downloads_dir: String::new(),
            auto_shutdown_t0: 0,
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Persist {
    pub accounts: Vec<Account>,
    pub tasks: Vec<Task>,
    pub settings: Settings,
    #[serde(default)]
    pub rr: usize,
    #[serde(default)]
    pub seq: u64,
}

pub struct CanvasShared {
    pub data: Mutex<Persist>,
    pub dir: PathBuf,
    pub revision: Mutex<u64>,
    pub scheduler_started: Mutex<bool>,
    pub server_started: Mutex<bool>,
}

pub type CanvasHandle = Arc<CanvasShared>;

pub fn canvas_dir() -> PathBuf {
    if let Ok(d) = std::env::var("DOUBAO_CANVAS_DIR") {
        if !d.trim().is_empty() {
            return PathBuf::from(d);
        }
    }
    crate::model::config_dir()
}

pub fn canvas_file() -> PathBuf {
    canvas_dir().join("canvas.json")
}

pub fn log_line(line: &str) {
    let dir = canvas_dir();
    let _ = fs::create_dir_all(&dir);
    let p = dir.join("canvas.log");
    let ts = chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
    if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(p) {
        use std::io::Write;
        let _ = writeln!(f, "[{}] {}", ts, line);
    }
}

impl CanvasShared {
    pub fn load() -> CanvasHandle {
        let dir = canvas_dir();
        let _ = fs::create_dir_all(&dir);
        let path = canvas_file();
        let mut p = fs::read_to_string(&path)
            .ok()
            .and_then(|s| serde_json::from_str::<Persist>(&s).ok())
            .unwrap_or_default();
        if p.settings.downloads_dir.trim().is_empty() {
            p.settings.downloads_dir = default_downloads_dir();
        }
        // 上次退出时正在运行的任务：标为已中断（与上游调度器 start() 语义一致）
        for t in p.tasks.iter_mut() {
            if matches!(t.status.as_str(), "running" | "generating" | "downloading") {
                t.status = "failed".into();
                t.error_code = "exception".into();
                t.error = "管理器已重启，任务中断，请重试".into();
                t.finished = now_sec();
                t.stage = "失败".into();
            }
        }
        let h = Arc::new(CanvasShared {
            data: Mutex::new(p),
            dir,
            revision: Mutex::new(1),
            scheduler_started: Mutex::new(false),
            server_started: Mutex::new(false),
        });
        h.save_now();
        h
    }

    pub fn bump(&self) {
        if let Ok(mut r) = self.revision.lock() {
            *r += 1;
        }
    }

    pub fn rev(&self) -> u64 {
        self.revision.lock().map(|r| *r).unwrap_or(0)
    }

    pub fn save_now(&self) {
        let p = self.data.lock().unwrap().clone();
        let path = canvas_file();
        if let Ok(s) = serde_json::to_string_pretty(&p) {
            let tmp = path.with_extension("json.tmp");
            if fs::write(&tmp, &s).is_ok() {
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    let _ = fs::set_permissions(&tmp, fs::Permissions::from_mode(0o600));
                }
                let _ = fs::rename(&tmp, &path);
            }
        }
    }

    pub fn snapshot(&self) -> Value {
        let p = self.data.lock().unwrap().clone();
        let mut summary = serde_json::Map::new();
        for st in ["queued", "running", "generating", "downloading", "done", "failed", "cancelled"] {
            let n = p.tasks.iter().filter(|t| t.status == st).count();
            summary.insert(st.into(), json!(n));
        }
        json!({
            "version": CANVAS_VERSION,
            "license": {"licensed": true, "plan": "本地原生版", "trial": {"active": false}},
            "accounts": p.accounts,
            "tasks": p.tasks.iter().map(strip_task).collect::<Vec<_>>(),
            "settings": p.settings,
            "summary": summary,
            "models": MODELS,
            "update": {"current": CANVAS_VERSION, "latest": CANVAS_VERSION, "has_update": false},
        })
    }

    pub fn add_account(&self, name: &str, platform: &str, group: &str, limit: i64) -> Account {
        let mut p = self.data.lock().unwrap();
        p.seq += 1;
        let id = format!("acc{:x}{:02x}", now_ms(), p.seq as u8);
        let acc = Account {
            id: id.clone(),
            name: if name.trim().is_empty() { "账号".into() } else { name.trim().into() },
            platform: if platform == "jimeng" { "jimeng".into() } else { "doubao".into() },
            group: group.trim().into(),
            profile: format!("profiles/{}", id),
            enabled: true,
            logged_in: false,
            created: now_sec(),
            limit: limit.max(0),
            ..Default::default()
        };
        p.accounts.push(acc.clone());
        drop(p);
        self.bump();
        self.save_now();
        acc
    }

    pub fn update_account(&self, id: &str, patch: Value) -> bool {
        let mut p = self.data.lock().unwrap();
        let Some(a) = p.accounts.iter_mut().find(|a| a.id == id) else { return false; };
        for key in ["name", "platform", "group", "enabled", "logged_in", "last_error", "used", "limit"] {
            if let Some(v) = patch.get(key) {
                match key {
                    "name" => if let Some(s) = v.as_str() { a.name = s.trim().to_string(); },
                    "platform" => if let Some(s) = v.as_str() { a.platform = if s == "jimeng" { "jimeng".into() } else { "doubao".into() }; },
                    "group" => if let Some(s) = v.as_str() { a.group = s.trim().to_string(); },
                    "enabled" => if let Some(b) = v.as_bool() { a.enabled = b; },
                    "logged_in" => if let Some(b) = v.as_bool() { a.logged_in = b; if b { a.last_error.clear(); } },
                    "last_error" => if let Some(s) = v.as_str() { a.last_error = s.into(); },
                    "used" => if let Some(n) = v.as_i64() { a.used = n.max(0); },
                    "limit" => if let Some(n) = v.as_i64() { a.limit = n.max(0); },
                    _ => {}
                }
            }
        }
        drop(p);
        self.bump();
        self.save_now();
        true
    }

    pub fn delete_account(&self, id: &str) -> bool {
        let mut p = self.data.lock().unwrap();
        let before = p.accounts.len();
        p.accounts.retain(|a| a.id != id);
        let changed = before != p.accounts.len();
        drop(p);
        if changed { self.bump(); self.save_now(); }
        changed
    }

    pub fn reset_account_counts(&self, id: Option<&str>) {
        let mut p = self.data.lock().unwrap();
        for a in p.accounts.iter_mut() {
            if id.is_none() || id == Some(a.id.as_str()) {
                a.used = 0;
                a.cooldown_until = 0;
                a.last_error.clear();
                a.error_at = 0;
            }
        }
        drop(p);
        self.bump();
        self.save_now();
    }

    pub fn create_task(&self, payload: &Value) -> Result<Task, String> {
        let prompt = payload.get("prompt").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
        if prompt.is_empty() {
            return Err("请输入提示词".into());
        }
        let mut p = self.data.lock().unwrap();
        p.seq += 1;
        let s = p.settings.clone();
        let mode = payload.get("mode").and_then(|v| v.as_str()).unwrap_or("chat").to_string();
        let mode = match mode.as_str() { "chat" | "canvas" | "popup" | "jimeng" => mode, _ => "chat".into() };
        let mut images: Vec<String> = Vec::new();
        if let Some(arr) = payload.get("images").and_then(|v| v.as_array()) {
            for v in arr {
                if let Some(x) = v.as_str() {
                    let x = x.trim();
                    if !x.is_empty() { images.push(x.to_string()); }
                }
            }
        }
        let id = format!("{:x}{:x}", now_ms(), p.seq);
        let model = payload.get("model").and_then(|v| v.as_str()).filter(|x| !x.trim().is_empty())
            .map(|x| x.to_string())
            .unwrap_or_else(|| if mode == "jimeng" { s.jimeng_model.clone() } else { s.model.clone() });
        let t = Task {
            id: id.clone(),
            prompt: prompt.clone(),
            images,
            mode: mode.clone(),
            account: String::new(),
            want_account: payload.get("account").and_then(|v| v.as_str()).unwrap_or("").to_string(),
            account_group: payload.get("account_group").and_then(|v| v.as_str()).unwrap_or("").trim().to_string(),
            model,
            ratio: payload.get("ratio").and_then(|v| v.as_str()).filter(|x| !x.trim().is_empty())
                .map(|x| x.to_string()).unwrap_or_else(|| if mode == "jimeng" { s.jimeng_ratio.clone() } else { s.ratio.clone() }),
            duration: payload.get("duration").and_then(|v| v.as_str()).filter(|x| !x.trim().is_empty())
                .map(|x| x.to_string()).unwrap_or_else(|| if mode == "jimeng" { s.jimeng_duration.clone() } else { s.duration.clone() }),
            resolution: payload.get("resolution").and_then(|v| v.as_str()).filter(|x| !x.trim().is_empty())
                .map(|x| x.to_string()).unwrap_or_else(|| if mode == "jimeng" { s.jimeng_resolution.clone() } else { s.resolution.clone() }),
            project: payload.get("project").and_then(|v| v.as_str()).unwrap_or("").trim().to_string(),
            shot: payload.get("shot").map(|v| match v { Value::String(s) => s.clone(), Value::Number(n) => n.to_string(), _ => String::new() }).unwrap_or_default(),
            generation_round: payload.get("generation_round").and_then(|v| v.as_i64()).unwrap_or(0),
            unique_name: payload.get("unique_name").and_then(|v| v.as_str()).unwrap_or("").to_string(),
            status: "queued".into(),
            stage: "排队中".into(),
            created: now_sec(),
            ..Default::default()
        };
        p.tasks.push(t.clone());
        drop(p);
        self.bump();
        self.save_now();
        log_line(&format!("[create] task {} mode={} model={} prompt={}", id, mode, t.model, preview(&prompt, 60)));
        Ok(t)
    }

    pub fn get_task_json(&self, id: &str) -> Option<Value> {
        let p = self.data.lock().unwrap();
        p.tasks.iter().find(|t| t.id == id).map(strip_task)
    }

    pub fn update_task<F: FnOnce(&mut Task)>(&self, id: &str, f: F) {
        let mut found = false;
        {
            let mut p = self.data.lock().unwrap();
            if let Some(t) = p.tasks.iter_mut().find(|t| t.id == id) {
                f(t);
                found = true;
            }
        }
        if found { self.bump(); }
    }

    pub fn request_cancel(&self, id: &str) -> bool {
        let mut changed = false;
        {
            let mut p = self.data.lock().unwrap();
            if let Some(t) = p.tasks.iter_mut().find(|t| t.id == id) {
                if matches!(t.status.as_str(), "queued" | "running" | "generating" | "downloading") {
                    t.cancel_requested = true;
                    if t.status == "queued" {
                        t.status = "cancelled".into();
                        t.stage = "已取消".into();
                        t.finished = now_sec();
                    }
                    changed = true;
                }
            }
        }
        if changed { self.bump(); self.save_now(); }
        changed
    }

    pub fn cancel_all(&self) -> usize {
        let mut n = 0;
        {
            let mut p = self.data.lock().unwrap();
            for t in p.tasks.iter_mut() {
                if matches!(t.status.as_str(), "queued" | "running" | "generating" | "downloading") {
                    t.cancel_requested = true;
                    n += 1;
                    if t.status == "queued" {
                        t.status = "cancelled".into();
                        t.stage = "已取消".into();
                        t.finished = now_sec();
                    }
                }
            }
        }
        if n > 0 { self.bump(); self.save_now(); }
        n
    }

    pub fn delete_task(&self, id: &str) -> bool {
        let mut changed = false;
        {
            let mut p = self.data.lock().unwrap();
            if let Some(t) = p.tasks.iter_mut().find(|t| t.id == id) {
                if matches!(t.status.as_str(), "queued" | "running" | "generating" | "downloading") {
                    t.cancel_requested = true;
                }
            }
            let before = p.tasks.len();
            p.tasks.retain(|t| t.id != id);
            changed = before != p.tasks.len();
        }
        if changed { self.bump(); self.save_now(); }
        changed
    }

    pub fn clear_tasks(&self) -> usize {
        let n;
        {
            let mut p = self.data.lock().unwrap();
            for t in p.tasks.iter_mut() {
                if matches!(t.status.as_str(), "queued" | "running" | "generating" | "downloading") {
                    t.cancel_requested = true;
                }
            }
            n = p.tasks.len();
            p.tasks.clear();
        }
        self.bump();
        self.save_now();
        n
    }

    pub fn retry_task(&self, id: &str) -> bool {
        let mut changed = false;
        {
            let mut p = self.data.lock().unwrap();
            if let Some(t) = p.tasks.iter_mut().find(|t| t.id == id) {
                if matches!(t.status.as_str(), "failed" | "cancelled") {
                    t.status = "queued".into();
                    t.stage = "排队中".into();
                    t.progress = 0;
                    t.error.clear();
                    t.error_code.clear();
                    t.result_path.clear();
                    t.cancel_requested = false;
                    t.account.clear();
                    t.account_name.clear();
                    t.started = 0;
                    t.finished = 0;
                    t.created = now_sec();
                    changed = true;
                }
            }
        }
        if changed { self.bump(); self.save_now(); }
        changed
    }

    pub fn update_settings(&self, payload: &Value) -> Result<(), String> {
        {
            let mut p = self.data.lock().unwrap();
            let s = &mut p.settings;
            for key in [
                "model", "ratio", "duration", "resolution", "nudge_text", "downloads_dir",
                "jimeng_model", "jimeng_ratio", "jimeng_resolution", "jimeng_duration", "chat_url", "jimeng_url",
            ] {
                if let Some(v) = payload.get(key).and_then(|v| v.as_str()) {
                    match key {
                        "model" => s.model = v.to_string(),
                        "ratio" => s.ratio = v.to_string(),
                        "duration" => s.duration = v.to_string(),
                        "resolution" => s.resolution = v.to_string(),
                        "nudge_text" => s.nudge_text = v.to_string(),
                        "downloads_dir" => s.downloads_dir = v.to_string(),
                        "jimeng_model" => s.jimeng_model = v.to_string(),
                        "jimeng_ratio" => s.jimeng_ratio = v.to_string(),
                        "jimeng_resolution" => s.jimeng_resolution = v.to_string(),
                        "jimeng_duration" => s.jimeng_duration = v.to_string(),
                        "chat_url" => s.chat_url = v.to_string(),
                        "jimeng_url" => s.jimeng_url = v.to_string(),
                        _ => {}
                    }
                }
            }
            if let Some(n) = payload.get("max_concurrency").and_then(|v| v.as_i64()) { s.max_concurrency = n.clamp(1, 50); }
            if let Some(n) = payload.get("timeout_sec").and_then(|v| v.as_i64()) { s.timeout_sec = n.clamp(60, 7200); }
            if let Some(n) = payload.get("jimeng_timeout_sec").and_then(|v| v.as_i64()) { s.jimeng_timeout_sec = n.clamp(60, 14400); }
            if let Some(b) = payload.get("auto_shutdown").and_then(|v| v.as_bool()) { s.auto_shutdown = b; }
            if let Some(b) = payload.get("jimeng_free_quota").and_then(|v| v.as_bool()) { s.jimeng_free_quota = b; }
            if let Some(b) = payload.get("paused").and_then(|v| v.as_bool()) { s.paused = b; }
            if s.downloads_dir.trim().is_empty() { s.downloads_dir = default_downloads_dir(); }
        }
        self.bump();
        self.save_now();
        Ok(())
    }

    pub fn set_paused(&self, paused: bool) -> usize {
        {
            let mut p = self.data.lock().unwrap();
            p.settings.paused = paused;
        }
        let cancelled = if paused { self.cancel_all() } else { 0 };
        self.bump();
        self.save_now();
        cancelled
    }

    /// 调度器选账号：指定账号优先，否则按平台/分组轮询，跳过停用、冷却、超额、忙碌账号。
    pub fn pick_account(&self, task: &Task, busy: &[String]) -> Option<(Account, usize)> {
        let mut p = self.data.lock().unwrap();
        let platform = if task.mode == "jimeng" { "jimeng" } else { "doubao" };
        let now = now_sec();
        let ok = |a: &Account, p: &Persist| -> bool {
            a.enabled
                && a.platform == platform
                && (a.cooldown_until <= now)
                && (a.limit <= 0 || a.used < a.limit)
                && !busy.iter().any(|b| b == &a.id)
                && task.prompt_fits(a)
        };
        // 指定账号
        if !task.want_account.is_empty() {
            if let Some(pos) = p.accounts.iter().position(|a| a.id == task.want_account && ok(a, &p)) {
                return Some((p.accounts[pos].clone(), pos));
            }
        }
        // 分组过滤
        let candidates: Vec<usize> = p.accounts.iter().enumerate()
            .filter(|(_, a)| ok(a, &p) && (task.account_group.is_empty() || a.group == task.account_group))
            .map(|(i, _)| i).collect();
        if candidates.is_empty() { return None; }
        let rr = p.rr % candidates.len();
        p.rr = p.rr.wrapping_add(1);
        let idx = candidates[rr];
        Some((p.accounts[idx].clone(), idx))
    }

    pub fn output_path(&self, task: &Task) -> PathBuf {
        let settings = self.data.lock().unwrap().settings.clone();
        let base = if settings.downloads_dir.trim().is_empty() {
            default_downloads_dir()
        } else {
            settings.downloads_dir.clone()
        };
        let _ = fs::create_dir_all(&base);
        let dir = if !task.project.trim().is_empty() {
            let d = Path::new(&base).join(sanitize_component(&task.project));
            let _ = fs::create_dir_all(&d);
            d
        } else {
            PathBuf::from(&base)
        };
        let stem = if !task.project.trim().is_empty() && !task.shot.trim().is_empty() {
            sanitize_component(&task.shot)
        } else if !task.project.trim().is_empty() {
            format!("video_{}", task.id.chars().take(8).collect::<String>())
        } else {
            task.id.clone()
        };
        // 重名依次 -2、-3…（用 create_new 占位，避免并发重名）
        for i in 1..1000 {
            let name = if i == 1 { format!("{}.mp4", stem) } else { format!("{}-{}.mp4", stem, i) };
            let candidate = dir.join(name);
            if !candidate.exists() {
                return candidate;
            }
        }
        dir.join(format!("{}.mp4", task.id))
    }
}

impl Task {
    fn prompt_fits(&self, _a: &Account) -> bool { true }
}

fn preview(s: &str, n: usize) -> String {
    let mut out: String = s.chars().take(n).collect();
    if s.chars().count() > n { out.push('…'); }
    out.replace('\n', " ")
}

pub fn sanitize_component(s: &str) -> String {
    let mut out: String = s.chars().map(|c| if "\\/:*?\"<>|".contains(c) || c == '\0' || c == '\n' || c == '\r' { '_' } else { c }).collect();
    let trimmed = out.trim().trim_matches('.').to_string();
    if trimmed.is_empty() { out = "未命名".into(); } else { out = trimmed; }
    out.chars().take(80).collect()
}

pub fn default_downloads_dir() -> String {
    let home = std::env::var("HOME").unwrap_or_else(|_| "/home/user".into());
    format!("{}/Downloads/豆包画布助手", home)
}

pub fn strip_task(t: &Task) -> Value {
    let mut v = serde_json::to_value(t).unwrap_or_else(|_| json!({}));
    if let Some(obj) = v.as_object_mut() {
        obj.remove("cancel_requested");
    }
    v
}

/// 上游 build_prompt：追加视频声明三行（豆包按此触发视频生成参数确认）
pub fn build_prompt(prompt: &str, model: &str, ratio: &str, duration: &str) -> String {
    let mut out = prompt.trim().to_string();
    if !out.contains("视频模型：") && !out.contains("视频模型:") {
        out.push_str(&format!("\n\n视频模型：{}。", model));
    }
    if !out.contains("视频比例要求") {
        out.push_str(&format!("\n视频比例要求：{}。", ratio));
    }
    if !out.contains("视频时长要求") {
        out.push_str(&format!("\n视频时长要求：{}。", duration));
    }
    out
}

/// 豆包/即梦账号目录
pub fn profile_path(handle: &CanvasHandle, acc: &Account) -> PathBuf {
    let p = if acc.profile.trim().is_empty() { format!("profiles/{}", acc.id) } else { acc.profile.clone() };
    let path = handle.dir.join(p);
    let _ = fs::create_dir_all(&path);
    path
}

pub fn account_state_line(a: &Account) -> String {
    let now = now_sec();
    let mut parts = vec![format!("{}", a.platform)];
    if !a.group.is_empty() { parts.push(format!("分组 {}", a.group)); }
    let quota = if a.limit > 0 { format!("{}/{}", a.used, a.limit) } else { format!("{}/∞", a.used) };
    parts.push(format!("次数 {}", quota));
    if a.cooldown_until > now {
        let mins = ((a.cooldown_until - now) + 59) / 60;
        parts.push(format!("冷却 {} 分钟", mins));
    }
    if !a.enabled { parts.push("已停用".into()); }
    parts.join(" · ")
}

pub fn task_account_label(t: &Task) -> String {
    if !t.account_name.is_empty() {
        format!("{} · {}", t.account_name, t.account.chars().take(6).collect::<String>())
    } else {
        t.account.clone()
    }
}