use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

pub struct ModelInfo {
    pub name: &'static str,
    pub rate: &'static str,
    pub badge: &'static str,
    pub badge_cls: &'static str,
    pub desc: &'static str,
    /// 火山方舟官方模型 ID；空字符串表示暂未收录，需在设置中手动填写 Endpoint ID
    pub api_model: &'static str,
}

pub const MODELS: &[ModelInfo] = &[
    ModelInfo { name: "豆包 2.2 Turbo", rate: "0.05x", badge: "限时优惠", badge_cls: "green", desc: "豆包高效工作模型，适合日常办公与多步骤任务", api_model: "doubao-seed-2-2-turbo-261215" },
    ModelInfo { name: "DeepSeek V4.1 Flash", rate: "0.01x", badge: "1214 更新", badge_cls: "blue", desc: "2026.12.14 更新的 DeepSeek 高效模型，适合编程、3D 建模和多步骤自动化任务（火山方舟 deepseek-v4-1-flash-261214）", api_model: "deepseek-v4-1-flash-261214" },
    ModelInfo { name: "豆包 2.1 Lite", rate: "0.01x", badge: "限时优惠", badge_cls: "green", desc: "轻量豆包模型，响应快，适合简单问答与资料整理", api_model: "doubao-seed-2-1-lite-260915" },
    ModelInfo { name: "豆包 2.1 Pro", rate: "0.65x", badge: "升级", badge_cls: "blue", desc: "豆包旗舰模型，适合复杂写作、分析与规划", api_model: "doubao-seed-2-1-pro-260915" },
    ModelInfo { name: "Kimi K3.1 Pro 高速", rate: "1.44x", badge: "", badge_cls: "", desc: "Kimi 高速版模型，适合长文档与代码任务", api_model: "kimi-k3-1-pro-261024" },
    ModelInfo { name: "Kimi K3.1 Pro", rate: "0.95x", badge: "", badge_cls: "", desc: "Kimi 专业模型，擅长长上下文处理", api_model: "kimi-k3-1-pro-261024" },
    ModelInfo { name: "Qwen 4 Max", rate: "0.47x", badge: "", badge_cls: "", desc: "Qwen 旗舰模型，综合能力强", api_model: "" },
    ModelInfo { name: "GLM 5.4", rate: "0.80x", badge: "", badge_cls: "", desc: "GLM 通用大模型", api_model: "glm-5-4-261123" },
    ModelInfo { name: "DeepSeek V4 Pro", rate: "0.46x", badge: "", badge_cls: "", desc: "DeepSeek 专业模型，适合复杂推理（火山方舟 deepseek-v4-pro-ga-260813）", api_model: "deepseek-v4-pro-ga-260813" },
    ModelInfo { name: "Kimi K3", rate: "1.48x", badge: "", badge_cls: "", desc: "Kimi K3 模型", api_model: "" },
    ModelInfo { name: "GLM 5.3", rate: "0.80x", badge: "", badge_cls: "", desc: "GLM 5.3 模型", api_model: "" },
    ModelInfo { name: "GLM 5.3 Flash", rate: "0.08x", badge: "", badge_cls: "", desc: "GLM 轻量高速模型", api_model: "glm-5-3-flash-260828" },
    ModelInfo { name: "Qwen 3.8 Max", rate: "0.74x", badge: "", badge_cls: "", desc: "Qwen 3.8 旗舰模型", api_model: "" },
    ModelInfo { name: "Qwen 3.8 Flash", rate: "0.05x", badge: "", badge_cls: "", desc: "Qwen 轻量高速模型", api_model: "" },
    ModelInfo { name: "MiniMax M4", rate: "0.38x", badge: "", badge_cls: "", desc: "MiniMax M4 模型", api_model: "" },
    ModelInfo { name: "MiniMax M4 高速", rate: "0.76x", badge: "", badge_cls: "", desc: "MiniMax M4 高速版", api_model: "" },
    ModelInfo { name: "MiMo V2.6 Pro", rate: "0.07x", badge: "", badge_cls: "", desc: "MiMo V2.6 专业模型", api_model: "" },
    ModelInfo { name: "MiMo V2.6 Flash", rate: "0.03x", badge: "", badge_cls: "", desc: "MiMo V2.6 轻量高速模型", api_model: "" },
    ModelInfo { name: "Step 5", rate: "0.10x", badge: "", badge_cls: "", desc: "Step 5 模型", api_model: "" },
];

pub const REASON_LEVELS: &[&str] = &["低", "中", "高", "极高", "最高"];
pub const CONTEXT_SIZES: &[&str] = &["256K", "300K", "1M"];

pub fn model_info(name: &str) -> &'static ModelInfo {
    MODELS.iter().find(|m| m.name == name).unwrap_or(&MODELS[1])
}

/// 是否为火山方舟官方域名（用于判断模型 ID 应绑定的官方模型）
pub fn is_ark_url(url: &str) -> bool {
    let u = url.trim().to_ascii_lowercase();
    u.is_empty() || u.contains("volces.com") || u.contains("volcengine")
}

/// 旧版默认 Endpoint / 某个已收录模型的官方 ID（说明该值是自动绑定的，而非用户自定义外部模型名）
fn is_managed_model_value(cur: &str) -> bool {
    let cur = cur.trim();
    cur.is_empty() || cur == "doubao-seed-1-6-250615"
        || MODELS.iter().any(|m| !m.api_model.is_empty() && m.api_model == cur)
}

/// 根据界面所选模型解析实际请求使用的模型 ID：
/// - 用户手动填写 ep- 推理接入点：优先使用接入点；
/// - 界面所选模型已收录官方 Model ID，且当前值不是用户自定义的外部模型名：使用该官方 Model ID；
/// - 否则沿用用户填写的模型名（适配其他 OpenAI 兼容服务）。
pub fn resolve_api_model(s: &Settings) -> String {
    let mi = model_info(&s.model_name);
    let cur = s.api_model.trim();
    if cur.starts_with("ep-") {
        return cur.to_string();
    }
    if !mi.api_model.is_empty() && (is_ark_url(&s.api_url) || is_managed_model_value(cur)) {
        return mi.api_model.to_string();
    }
    if !cur.is_empty() { cur.to_string() } else { mi.api_model.to_string() }
}

/// 旧配置迁移：若保存的是旧版默认 Endpoint（doubao-seed-1-6-250615）或与所选模型不一致的官方模型 ID，自动同步为当前所选模型的官方 Model ID。
pub fn migrate_model_binding(s: &mut Settings) {
    let cur = s.api_model.trim().to_string();
    if cur.starts_with("ep-") {
        return;
    }
    let mi = model_info(&s.model_name);
    if mi.api_model.is_empty() {
        return;
    }
    if (is_ark_url(&s.api_url) && is_managed_model_value(&cur)) || (is_managed_model_value(&cur) && cur != mi.api_model) {
        s.api_model = mi.api_model.to_string();
    }
}

/// 补全 OpenAI 兼容的 chat/completions 地址。
pub fn normalize_api_url(raw: &str) -> String {
    let mut api_url = if raw.trim().is_empty() {
        "https://ark.cn-beijing.volces.com/api/v3/chat/completions".to_string()
    } else {
        raw.trim().to_string()
    };
    if !api_url.ends_with("/chat/completions") {
        api_url = format!("{}/chat/completions", api_url.trim_end_matches('/'));
    }
    if !api_url.starts_with("http://") && !api_url.starts_with("https://") {
        api_url = format!("https://{}", api_url);
    }
    api_url
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Settings {
    pub out_dir: String,
    pub confirm_mode: String,
    pub language: String,
    pub voice: String,
    pub auto_start: bool,
    pub open_new_chat_on_start: bool,
    pub default_open_mode: String,
    pub default_model: String,
    pub send_key: String,
    pub follow_up: String,
    pub related_video: bool,
    pub theme: String,
    pub notify_done: bool,
    pub notify_error: bool,
    pub notify_sound: bool,
    pub run_mode: String,
    pub plan_mode: bool,
    pub goal_mode: bool,
    pub account_name: String,
    pub account_id: String,
    pub model_name: String,
    pub model_reasoning: String,
    pub model_context: String,
    pub model_quick: String,
    pub api_key: String,
    pub api_url: String,
    pub api_model: String,
    #[serde(default)]
    pub official_cookie: String,
    #[serde(default)]
    pub official_user_id: String,
    #[serde(default)]
    pub official_nickname: String,
    #[serde(default)]
    pub official_device_id: String,
    #[serde(default)]
    pub official_web_id: String,
    #[serde(default)]
    pub official_logged_at: i64,
    /// 是否在对话中自动注入长期记忆；记忆本身无限条数保存在本机。
    #[serde(default = "default_true")]
    pub memory_enabled: bool,
}

pub fn default_true() -> bool { true }

impl Default for Settings {
    fn default() -> Self {
        Self {
            out_dir: String::new(),
            confirm_mode: "confirm".into(),
            language: "中文（简体）".into(),
            voice: "温柔桃子".into(),
            auto_start: false,
            open_new_chat_on_start: true,
            default_open_mode: "记忆上次".into(),
            default_model: "DeepSeek V4.1 Flash".into(),
            send_key: "Enter 发送".into(),
            follow_up: "队列".into(),
            related_video: true,
            theme: "浅色".into(),
            notify_done: true,
            notify_error: true,
            notify_sound: false,
            run_mode: "local".into(),
            plan_mode: false,
            goal_mode: false,
            account_name: String::new(),
            account_id: String::new(),
            model_name: "DeepSeek V4.1 Flash".into(),
            model_reasoning: "高".into(),
            model_context: "300K".into(),
            model_quick: String::new(),
            api_key: String::new(),
            api_url: "https://ark.cn-beijing.volces.com/api/v3/chat/completions".into(),
            api_model: "deepseek-v4-1-flash-261214".into(),
            official_cookie: String::new(),
            official_user_id: String::new(),
            official_nickname: String::new(),
            official_device_id: String::new(),
            official_web_id: String::new(),
            official_logged_at: 0,
            memory_enabled: true,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Project {
    pub id: String,
    pub name: String,
    pub path: String,
    #[serde(default)]
    pub ts: i64,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Step {
    pub text: String,
    pub status: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Confirm {
    pub message: String,
    pub pending: bool,
    #[serde(default)]
    pub answer: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Artifact {
    pub name: String,
    pub path: String,
    pub kind: String,
    #[serde(default)]
    pub size: u64,
    #[serde(default)]
    pub size_text: String,
    #[serde(default)]
    pub preview: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Record {
    pub id: String,
    pub title: String,
    pub prompt: String,
    pub ts: i64,
    pub status: String,
    pub steps: Vec<Step>,
    pub logs: Vec<String>,
    pub artifacts: Vec<Artifact>,
    pub summary: String,
    pub mode_label: String,
    pub device_label: String,
    pub confirm_label: String,
    pub plan_mode: bool,
    pub goal_mode: bool,
    pub project_name: String,
    pub context_folder: Option<String>,
    pub context_files: Vec<String>,
    pub out_dir: String,
    pub artifact_kind: String,
    pub confirm: Option<Confirm>,
    #[serde(default)]
    pub task_type: String,
    #[serde(default)]
    pub started: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct ChatMsg {
    pub role: String,
    pub content: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct ScheduledTask {
    pub id: String,
    pub name: String,
    pub prompt: String,
    /// "daily HH:MM"（每天固定时间）或 "every N"（每 N 分钟）
    pub schedule: String,
    pub enabled: bool,
    pub last_run: i64,
    pub next_run: i64,
    pub last_status: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct MemoryItem {
    pub id: String,
    pub content: String,
    pub created_at: i64,
    pub updated_at: i64,
    pub enabled: bool,
}
impl Default for MemoryItem {
    fn default() -> Self {
        Self { id: String::new(), content: String::new(), created_at: 0, updated_at: 0, enabled: true }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct AppData {
    pub settings: Settings,
    pub history: Vec<Record>,
    pub projects: Vec<Project>,
    pub active_project: Option<String>,
    pub chat: Vec<ChatMsg>,
    pub schedules: Vec<ScheduledTask>,
    /// 长期记忆：不限条数，全部保存在本机 state.json，不随官方账号 10 条限制。
    pub memories: Vec<MemoryItem>,
}

/// 生成注入对话的长期记忆上下文；不限制条数，只做 120000 字符的上下文保护。
pub fn memory_context(memories: &[MemoryItem], enabled: bool) -> String {
    if !enabled { return String::new(); }
    let active: Vec<&MemoryItem> = memories.iter().filter(|m| m.enabled && !m.content.trim().is_empty()).collect();
    if active.is_empty() { return String::new(); }
    let mut out = String::from("以下是用户保存在本机的长期记忆。请在相关时自然、准确地参考这些信息，不要逐条复述，也不要编造未记录的内容：\n");
    let budget = 120_000usize;
    let mut used = out.chars().count();
    let mut omitted = 0usize;
    for m in active.iter() {
        let line = format!("- {}\n", m.content.trim());
        let n = line.chars().count();
        if used + n > budget { omitted += 1; continue; }
        out.push_str(&line);
        used += n;
    }
    if omitted > 0 {
        out.push_str(&format!("（另有 {} 条长期记忆因单次上下文长度保护未注入，本机仍完整保留，可按需开启或精简。）\n", omitted));
    }
    out
}

pub fn config_dir() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_else(|_| "/home/user".into());
    PathBuf::from(home).join(".config").join("doubao-desktop")
}

pub fn state_file() -> PathBuf {
    config_dir().join("state.json")
}

pub fn load_data() -> AppData {
    let mut d = match fs::read_to_string(state_file()) {
        Ok(s) => serde_json::from_str::<AppData>(&s).unwrap_or_default(),
        Err(_) => AppData::default(),
    };
    // 未登录官方账号时，不保留任何占位/历史账号显示名（修复 v3.8.0 的示例账号残留）。
    let logged = !d.settings.official_cookie.trim().is_empty() && !d.settings.official_user_id.trim().is_empty();
    if !logged {
        d.settings.account_name.clear();
        d.settings.account_id.clear();
    }
    d
}

pub fn save_data(data: &AppData) {
    let p = state_file();
    if let Some(parent) = p.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(s) = serde_json::to_string_pretty(data) {
        let _ = fs::write(&p, s);
        // state.json 含 API Key 等敏感配置，必须仅当前用户可读写
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&p, fs::Permissions::from_mode(0o600));
        }
    }
}

pub fn autostart_file() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_else(|_| "/home/user".into());
    PathBuf::from(home).join(".config").join("autostart").join("doubao-desktop.desktop")
}

pub fn autostart_get() -> bool {
    match fs::read_to_string(autostart_file()) {
        Ok(s) => !s.lines().any(|l| l.trim().eq_ignore_ascii_case("Hidden=true")),
        Err(_) => false,
    }
}

pub fn autostart_set(on: bool) -> bool {
    let p = autostart_file();
    if let Some(parent) = p.parent() {
        if fs::create_dir_all(parent).is_err() {
            return false;
        }
    }
    let content = if on {
        "[Desktop Entry]\nType=Application\nName=豆包\nName[zh_CN]=豆包\nComment=豆包电脑版 Linux 原生桌面客户端\nExec=/usr/bin/doubao-desktop\nIcon=doubao-desktop\nTerminal=false\nX-GNOME-Autostart-enabled=true\n".to_string()
    } else {
        "[Desktop Entry]\nType=Application\nName=豆包\nExec=/usr/bin/doubao-desktop\nHidden=true\nX-GNOME-Autostart-enabled=false\n".to_string()
    };
    fs::write(p, content).is_ok()
}

pub fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

pub fn rel_time(ts: i64) -> String {
    let diff = now_ms() - ts;
    if diff < 60_000 { return "刚刚".into(); }
    if diff < 3_600_000 { return format!("{} 分钟前", diff / 60_000); }
    if diff < 86_400_000 { return format!("{} 小时前", diff / 3_600_000); }
    use chrono::TimeZone;
    match chrono::Local.timestamp_millis_opt(ts) {
        chrono::LocalResult::Single(d) => format!("{}/{}", d.format("%m"), d.format("%d")),
        _ => String::new(),
    }
}

pub fn kind_letter(kind: &str) -> &'static str {
    match kind {
        "word" => "W",
        "excel" => "X",
        "ppt" => "P",
        "markdown" => "M",
        "log" => "L",
        "compressed" => "Z",
        "pdf" => "PDF",
        _ => "F",
    }
}

pub fn os_name() -> String {
    if let Ok(s) = fs::read_to_string("/etc/os-release") {
        for line in s.lines() {
            if let Some(v) = line.strip_prefix("PRETTY_NAME=") {
                return v.trim().trim_matches('"').to_string();
            }
        }
    }
    "Ubuntu".into()
}

pub fn detect_tools() -> Vec<String> {
    let names = ["gcc", "g++", "make", "cmake", "ninja", "git", "python3", "node", "npm", "cargo", "rustc"];
    let path = std::env::var("PATH").unwrap_or_default();
    let dirs: Vec<&str> = path.split(':').collect();
    let mut out = Vec::new();
    for n in names {
        let found = dirs.iter().any(|d| PathBuf::from(d).join(n).is_file());
        if found { out.push(n.to_string()); }
    }
    out
}

pub fn home_dir() -> String {
    std::env::var("HOME").unwrap_or_else(|_| "/home/user".into())
}

pub fn docs_dir() -> String {
    format!("{}/Documents", home_dir())
}

pub fn default_out_base(data: &AppData) -> String {
    if !data.settings.out_dir.trim().is_empty() {
        data.settings.out_dir.clone()
    } else {
        format!("{}/豆包工作任务", docs_dir())
    }
}

pub fn env_summary(app_dir: &str, os: &str, home: &str, tools: &[String]) -> String {
    let t = if tools.is_empty() { "未检测到常用编译工具".to_string() } else { tools.join(" / ") };
    let _ = app_dir;
    format!("{} · 主目录 {} · 可调用：{}（本机真实路径，非 WSL）", os, home, t)
}

pub fn model_trigger_text(s: &Settings) -> String {
    if !s.model_quick.is_empty() { s.model_quick.clone() } else { format!("{} {}", s.model_name, s.model_reasoning) }
}

pub fn short_prompt(prompt: &str) -> String {
    let t = prompt.trim().replace('\n', " ");
    let mut chars: Vec<char> = t.chars().collect();
    if chars.len() > 26 { chars.truncate(26); format!("{}…", chars.into_iter().collect::<String>()) } else { chars.into_iter().collect() }
}

pub fn base_name(path: &str) -> String {
    std::path::Path::new(path).file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| path.to_string())
}
