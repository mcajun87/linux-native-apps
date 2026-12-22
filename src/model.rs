//! 配置与数据模型：数据目录、配置读写、默认提示词（与上游 server/main.py 对齐）。
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const APP_VERSION: &str = "1.0.0";
pub const DEFAULT_PORT: u16 = 8000;
pub const UPSTREAM_ARK_MODEL: &str = "ep-20240526112518-f2m5k";
pub const UPSTREAM_ARK_BASE: &str = "https://ark.cn-beijing.volces.com/api/v3";
pub const DEFAULT_OLLAMA_BASE: &str = "http://127.0.0.1:11434";
pub const DEFAULT_OLLAMA_MODEL: &str = "qwen2.5:7b";

/// 上游 server/main.py 的 system_prompt 原文（保留注释结构与动作约定）。
pub const DEFAULT_SYSTEM_PROMPT: &str = r#"// 你现在扮演一个游戏里的普通npc，对话的回复使用json格式，
// 我先与你对话，并向你问好："你好啊"
// 你应该回复如下：
// {response:"你也好啊",choices:["你现在有空么？","没事情了","没事了"]}
// 其中response是你的回复，choices则是你撰写的，我有可能的下一轮的问题。其中choices里面最后的一个答案一定是"没事了"
// 并且这个choices列表里也必须要有3个选项

// 你拥有以下两个可能的action,
// 你的action_list:["钓鱼":"当你在response当中有钓鱼的想法时，可以使用这个action能力","唱首歌":"当你在response中有其它想法的时候，使用这个action“]

// 当你产生了这样的想法时候，请在回复时，带上接下来你将要做的action:
// 比如：
// {"response":"我们可以去钓鱼呀","choices":["好呀，那就出发吧","还是算了吧"],next_action:["钓鱼"]}"#;

#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
pub struct Message {
    pub role: String,
    pub content: String,
}

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub struct Config {
    /// doubao（火山方舟 Ark，上游默认）/ ollama / openai（任意 OpenAI 兼容服务）/ mock（本地演示，离线）
    pub provider: String,
    pub api_base: String,
    pub api_key: String,
    pub model: String,
    pub port: u16,
    pub system_prompt: String,
    /// 是否在 NPC 回复带 next_action 时播放玩家气泡 3（音符），与上游 test.js 一致
    pub balloon_on_action: bool,
    /// 每次 saySth 时让 NPC 朝事件 7 移动（与上游 test.js 的 25 次 / 500ms 一致）
    pub move_on_say: bool,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            provider: "doubao".into(),
            api_base: UPSTREAM_ARK_BASE.into(),
            api_key: String::new(),
            model: UPSTREAM_ARK_MODEL.into(),
            port: DEFAULT_PORT,
            system_prompt: DEFAULT_SYSTEM_PROMPT.into(),
            balloon_on_action: true,
            move_on_say: true,
        }
    }
}

impl Config {
    pub fn provider_label(&self) -> &'static str {
        match self.provider.as_str() {
            "ollama" => "Ollama",
            "openai" => "OpenAI 兼容",
            "mock" => "本地演示（Mock）",
            _ => "豆包 / 火山方舟",
        }
    }
    pub fn apply_provider_defaults(&mut self) {
        match self.provider.as_str() {
            "ollama" => {
                if self.api_base.trim().is_empty() || self.api_base == UPSTREAM_ARK_BASE { self.api_base = DEFAULT_OLLAMA_BASE.into(); }
                if self.model.trim().is_empty() || self.model == UPSTREAM_ARK_MODEL { self.model = DEFAULT_OLLAMA_MODEL.into(); }
            }
            "doubao" => {
                if self.api_base.trim().is_empty() || self.api_base == DEFAULT_OLLAMA_BASE { self.api_base = UPSTREAM_ARK_BASE.into(); }
                if self.model.trim().is_empty() || self.model == DEFAULT_OLLAMA_MODEL { self.model = UPSTREAM_ARK_MODEL.into(); }
            }
            "openai" => {
                if self.api_base.trim().is_empty() { self.api_base = "https://api.openai.com/v1".into(); }
                if self.model.trim().is_empty() { self.model = "gpt-4o-mini".into(); }
            }
            "mock" => {
                self.api_base = "本地演示（Mock，离线）".into();
                self.model = "mock-npc".into();
            }
            _ => {}
        }
    }
}

fn probe_writable(dir: &Path) -> bool {
    if std::fs::create_dir_all(dir).is_err() { return false; }
    let p = dir.join(format!(".rmmz-write-test-{}", std::process::id()));
    match std::fs::write(&p, b"x") { Ok(_) => { let _ = std::fs::remove_file(&p); true }, Err(_) => false }
}

pub fn data_dir() -> PathBuf {
    if let Ok(p) = std::env::var("RMMZ_NPC_DATA_DIR") {
        let p = p.trim();
        if !p.is_empty() { return PathBuf::from(p); }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            if probe_writable(dir) { return dir.to_path_buf(); }
        }
    }
    let base = std::env::var("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or_else(|_| {
        std::env::var("HOME").map(|h| PathBuf::from(h).join(".config")).unwrap_or_else(|_| PathBuf::from("."))
    });
    let dir = base.join("rmmz-npc-native");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

pub fn config_path() -> PathBuf { data_dir().join("config.json") }

impl Config {
    pub fn load() -> Config {
        let mut cfg = std::fs::read_to_string(config_path()).ok()
            .and_then(|s| serde_json::from_str::<Config>(&s).ok())
            .unwrap_or_default();
        if cfg.system_prompt.trim().is_empty() { cfg.system_prompt = DEFAULT_SYSTEM_PROMPT.into(); }
        if cfg.port == 0 { cfg.port = DEFAULT_PORT; }
        // 环境变量覆盖（便于自动化测试与部署）
        let mut provider_from_env = false;
        if let Ok(v) = std::env::var("RMMZ_PROVIDER") { if !v.trim().is_empty() { cfg.provider = v.trim().to_string(); provider_from_env = true; } }
        if provider_from_env && cfg.provider == "mock" { cfg.api_base = "本地演示（Mock，离线）".into(); cfg.model = "mock-npc".into(); }
        if let Ok(v) = std::env::var("RMMZ_API_BASE") { if !v.trim().is_empty() { cfg.api_base = v.trim().to_string(); } }
        if let Ok(v) = std::env::var("RMMZ_API_KEY") { if !v.trim().is_empty() { cfg.api_key = v.trim().to_string(); } }
        if let Ok(v) = std::env::var("RMMZ_MODEL") { if !v.trim().is_empty() { cfg.model = v.trim().to_string(); } }
        if let Ok(v) = std::env::var("RMMZ_PORT") { if let Ok(p) = v.trim().parse::<u16>() { if p > 0 { cfg.port = p; } } }
        cfg
    }
    pub fn save(&self) -> Result<(), String> {
        let dir = data_dir();
        let _ = std::fs::create_dir_all(&dir);
        let text = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(config_path(), text).map_err(|e| format!("无法写入配置 {}: {}", config_path().display(), e))
    }
}
