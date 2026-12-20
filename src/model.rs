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
}

pub const MODELS: &[ModelInfo] = &[
    ModelInfo { name: "豆包 2.2 Turbo", rate: "0.05x", badge: "限时优惠", badge_cls: "green", desc: "豆包高效工作模型，适合日常办公与多步骤任务" },
    ModelInfo { name: "DeepSeek V4.1 Flash", rate: "0.01x", badge: "1214 更新", badge_cls: "blue", desc: "2026.12.14 更新的 DeepSeek 高效模型，适合编程、3D 建模和多步骤自动化任务" },
    ModelInfo { name: "豆包 2.1 Lite", rate: "0.01x", badge: "限时优惠", badge_cls: "green", desc: "轻量豆包模型，响应快，适合简单问答与资料整理" },
    ModelInfo { name: "豆包 2.1 Pro", rate: "0.65x", badge: "升级", badge_cls: "blue", desc: "豆包旗舰模型，适合复杂写作、分析与规划" },
    ModelInfo { name: "Kimi K3.1 Pro 高速", rate: "1.44x", badge: "", badge_cls: "", desc: "Kimi 高速版模型，适合长文档与代码任务" },
    ModelInfo { name: "Kimi K3.1 Pro", rate: "0.95x", badge: "", badge_cls: "", desc: "Kimi 专业模型，擅长长上下文处理" },
    ModelInfo { name: "Qwen 4 Max", rate: "0.47x", badge: "", badge_cls: "", desc: "Qwen 旗舰模型，综合能力强" },
    ModelInfo { name: "GLM 5.4", rate: "0.80x", badge: "", badge_cls: "", desc: "GLM 通用大模型" },
    ModelInfo { name: "DeepSeek V4 Pro", rate: "0.46x", badge: "", badge_cls: "", desc: "DeepSeek 专业模型，适合复杂推理" },
    ModelInfo { name: "Kimi K3", rate: "1.48x", badge: "", badge_cls: "", desc: "Kimi K3 模型" },
    ModelInfo { name: "GLM 5.3", rate: "0.80x", badge: "", badge_cls: "", desc: "GLM 5.3 模型" },
    ModelInfo { name: "GLM 5.3 Flash", rate: "0.08x", badge: "", badge_cls: "", desc: "GLM 轻量高速模型" },
    ModelInfo { name: "Qwen 3.8 Max", rate: "0.74x", badge: "", badge_cls: "", desc: "Qwen 3.8 旗舰模型" },
    ModelInfo { name: "Qwen 3.8 Flash", rate: "0.05x", badge: "", badge_cls: "", desc: "Qwen 轻量高速模型" },
    ModelInfo { name: "MiniMax M4", rate: "0.38x", badge: "", badge_cls: "", desc: "MiniMax M4 模型" },
    ModelInfo { name: "MiniMax M4 高速", rate: "0.76x", badge: "", badge_cls: "", desc: "MiniMax M4 高速版" },
    ModelInfo { name: "MiMo V2.6 Pro", rate: "0.07x", badge: "", badge_cls: "", desc: "MiMo V2.6 专业模型" },
    ModelInfo { name: "MiMo V2.6 Flash", rate: "0.03x", badge: "", badge_cls: "", desc: "MiMo V2.6 轻量高速模型" },
    ModelInfo { name: "Step 5", rate: "0.10x", badge: "", badge_cls: "", desc: "Step 5 模型" },
];

pub const REASON_LEVELS: &[&str] = &["低", "中", "高", "极高", "最高"];
pub const CONTEXT_SIZES: &[&str] = &["256K", "300K", "1M"];

pub fn model_info(name: &str) -> &'static ModelInfo {
    MODELS.iter().find(|m| m.name == name).unwrap_or(&MODELS[1])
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
}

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
            account_name: "秉烛夜游".into(),
            account_id: "user_9xy…".into(),
            model_name: "DeepSeek V4.1 Flash".into(),
            model_reasoning: "高".into(),
            model_context: "300K".into(),
            model_quick: String::new(),
            api_key: String::new(),
            api_url: "https://ark.cn-beijing.volces.com/api/v3/chat/completions".into(),
            api_model: "doubao-seed-1-6-250615".into(),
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
pub struct AppData {
    pub settings: Settings,
    pub history: Vec<Record>,
    pub projects: Vec<Project>,
    pub active_project: Option<String>,
    pub chat: Vec<ChatMsg>,
}

pub fn config_dir() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_else(|_| "/home/user".into());
    PathBuf::from(home).join(".config").join("doubao-desktop")
}

pub fn state_file() -> PathBuf {
    config_dir().join("state.json")
}

pub fn load_data() -> AppData {
    match fs::read_to_string(state_file()) {
        Ok(s) => serde_json::from_str::<AppData>(&s).unwrap_or_default(),
        Err(_) => AppData::default(),
    }
}

pub fn save_data(data: &AppData) {
    let p = state_file();
    if let Some(parent) = p.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(s) = serde_json::to_string_pretty(data) {
        let _ = fs::write(p, s);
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
