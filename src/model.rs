//! 数据模型、内置平台/模型模板、配置持久化与安全导入导出（对应 src/types、modelTemplates、configSchema、promptLibrary）
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use chrono::TimeZone;
use std::path::PathBuf;

pub const APP_VERSION: &str = "1.3.1";
pub const MODES: &[(&str, &str)] = &[
    ("text", "文生视频"),
    ("image", "图生视频"),
    ("imageTail", "首尾帧"),
    ("multiImage", "多图生成"),
    ("multiModal", "多模态参考"),
];

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct Endpoints {
    #[serde(rename = "createVideo", alias = "create_video")]
    pub create_video: String,
    #[serde(rename = "queryTask", alias = "query_task")]
    pub query_task: String,
    #[serde(rename = "queryTaskList", alias = "query_task_list", default, skip_serializing_if = "Option::is_none")]
    pub query_task_list: Option<String>,
    #[serde(rename = "deleteTask", alias = "delete_task", default, skip_serializing_if = "Option::is_none")]
    pub delete_task: Option<String>,
    #[serde(rename = "downloadVideo", alias = "download_video", default, skip_serializing_if = "Option::is_none")]
    pub download_video: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelDef {
    pub id: String,
    #[serde(default)]
    pub platform_id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub price: String,
    #[serde(default)]
    pub modes: Vec<String>,
    #[serde(default = "default_fmt")]
    pub api_format: String,
    #[serde(default)]
    pub extra: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disabled: Option<bool>,
}
fn default_fmt() -> String { "unified".into() }

#[derive(Clone, Debug)]
pub struct PlatformDef {
    pub id: String,
    pub name: String,
    pub default_base_url: String,
    pub endpoints: Endpoints,
    pub default_model: String,
    pub models: Vec<ModelDef>,
    pub builtin: bool,
    pub tag: String,
    pub api_format: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlatformCfg {
    pub platform_id: String,
    #[serde(default)]
    pub api_key: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_url: Option<String>,
    #[serde(default)]
    pub disabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub endpoints: Option<Endpoints>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image_upload_mode: Option<String>,
    #[serde(default)]
    pub extra_models: Vec<ModelDef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_model: Option<String>,
    #[serde(default)]
    pub disabled_models: Vec<String>,
    #[serde(default)]
    pub param_overrides: HashMap<String, Value>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomPlatformCfg {
    pub id: String,
    pub name: String,
    pub base_url: String,
    #[serde(default)]
    pub api_key: String,
    #[serde(default)]
    pub disabled: bool,
    #[serde(default)]
    pub endpoints: Endpoints,
    #[serde(default = "default_fmt")]
    pub api_format: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image_upload_mode: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_model: Option<String>,
    #[serde(default)]
    pub models: Vec<ModelDef>,
    #[serde(default)]
    pub disabled_models: Vec<String>,
    #[serde(default)]
    pub param_overrides: HashMap<String, Value>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppConfig {
    #[serde(default = "default_schema")]
    pub schema_version: u32,
    #[serde(default = "default_platform")]
    pub active_platform_id: String,
    #[serde(default)]
    pub platforms: Vec<PlatformCfg>,
    #[serde(default)]
    pub download_path: String,
    #[serde(default = "default_true")]
    pub auto_download: bool,
    #[serde(default)]
    pub use_system_proxy: bool,
    #[serde(default)]
    pub http_proxy: String,
    #[serde(default)]
    pub upload_ck: String,
    #[serde(default)]
    pub image_upload_mode: Option<String>,
    #[serde(default)]
    pub custom_platforms: Vec<CustomPlatformCfg>,
}
fn default_schema() -> u32 { 2 }
fn default_platform() -> String { "seedance".into() }
fn default_true() -> bool { true }

impl Default for AppConfig {
    fn default() -> Self {
        let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".into());
        AppConfig {
            schema_version: 2,
            active_platform_id: "seedance".into(),
            platforms: Vec::new(),
            download_path: format!("{home}/Downloads/AIVideoForge"),
            auto_download: true,
            use_system_proxy: false,
            http_proxy: String::new(),
            upload_ck: String::new(),
            image_upload_mode: None,
            custom_platforms: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct MediaItem { pub src: String, pub is_local: bool }

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Task {
    pub id: String,
    #[serde(default)]
    pub remote_id: Option<String>,
    pub platform_id: String,
    #[serde(default)]
    pub platform_name: String,
    pub model: String,
    #[serde(default)]
    pub model_label: String,
    pub mode: String,
    pub prompt: String,
    #[serde(default = "one")]
    pub count: u32,
    pub status: String,
    #[serde(default)]
    pub video_url: Option<String>,
    pub created_at: i64,
    #[serde(default)]
    pub updated_at: i64,
    #[serde(default)]
    pub error_message: Option<String>,
    #[serde(default)]
    pub poll_count: u32,
    #[serde(default)]
    pub downloaded: bool,
    #[serde(default)]
    pub download_path: Option<String>,
    #[serde(default)]
    pub download_status: Option<String>,
    #[serde(default)]
    pub retry_count: u32,
    #[serde(default)]
    pub auto_download: bool,
    #[serde(default)]
    pub saved: Option<SavedParams>,
}
fn one() -> u32 { 1 }

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct SavedParams {
    #[serde(default)]
    pub aspect_ratio: Option<String>,
    #[serde(default)]
    pub resolution: Option<String>,
    #[serde(default)]
    pub duration: Option<i64>,
    #[serde(default)]
    pub generate_audio: bool,
    #[serde(default)]
    pub tools_web_search: bool,
    #[serde(default)]
    pub images: Vec<MediaItem>,
    #[serde(default)]
    pub image_tail: Vec<MediaItem>,
    #[serde(default)]
    pub videos: Vec<MediaItem>,
    #[serde(default)]
    pub audios: Vec<MediaItem>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PromptItem { pub id: String, pub category: String, pub text: String, #[serde(default)] pub builtin: bool }

pub fn data_dir() -> PathBuf {
    if let Ok(d) = std::env::var("AIVIDEOFORGE_HOME") { let p = PathBuf::from(d); let _ = std::fs::create_dir_all(&p); return p; }
    let base = std::env::var("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or_else(|_| PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| "/tmp".into())).join(".config"));
    let p = base.join("aivideo-forge-native");
    let _ = std::fs::create_dir_all(&p);
    p
}

fn templates_json() -> Value { serde_json::from_str(include_str!("../assets/models.json")).unwrap_or(Value::Null) }

fn load_models(pid: &str, fmt: &str, modes_default: &[&str]) -> Vec<ModelDef> {
    let v = templates_json();
    let arr = v.get(pid).and_then(|x| x.as_array()).cloned().unwrap_or_default();
    arr.into_iter().filter_map(|m| {
        let mut md: ModelDef = serde_json::from_value(m).ok()?;
        md.platform_id = pid.to_string();
        if md.api_format.is_empty() { md.api_format = fmt.to_string(); }
        if md.modes.is_empty() { md.modes = modes_default.iter().map(|s| s.to_string()).collect(); }
        Some(md)
    }).collect()
}

/// PLATFORM_DEFS：仅展示 4 个内置平台模板（seedance / geekai / apizzz / kling），与源码一致
pub fn builtin_platforms() -> Vec<PlatformDef> {
    vec![
        PlatformDef {
            id: "seedance".into(), name: "火山方舟 / 豆包官方".into(),
            default_base_url: "https://ark.cn-beijing.volces.com/api/v3".into(),
            endpoints: Endpoints { create_video: "/contents/generations/tasks".into(), query_task: "/contents/generations/tasks/{id}".into(), query_task_list: Some("/contents/generations/tasks".into()), delete_task: Some("/contents/generations/tasks/{id}".into()), download_video: None },
            default_model: "doubao-seedance-2-0-260128".into(),
            models: load_models("seedance", "seedance", &["text", "image", "imageTail", "multiImage", "multiModal"]),
            builtin: true, tag: "火山方舟".into(), api_format: "seedance".into(),
        },
        PlatformDef {
            id: "geekai".into(), name: "极客智坊".into(),
            default_base_url: "https://geekai.co/api".into(),
            endpoints: Endpoints { create_video: "/v1/videos/generations".into(), query_task: "/v1/videos/{id}".into(), query_task_list: None, delete_task: None, download_video: None },
            default_model: "veo-3.1-fast-generate-preview".into(),
            models: load_models("geekai", "unified", &["text", "image", "imageTail", "multiImage"]),
            builtin: true, tag: "极客智坊".into(), api_format: "unified".into(),
        },
        PlatformDef {
            id: "apizzz".into(), name: "APIZZZ".into(),
            default_base_url: "https://apizzz.com".into(),
            endpoints: Endpoints { create_video: "/v1/video/create".into(), query_task: "/v1/video/query".into(), query_task_list: None, delete_task: None, download_video: None },
            default_model: "veo_3_1-components-4K".into(),
            models: load_models("apizzz", "openai", &["text", "image", "imageTail", "multiImage"]),
            builtin: true, tag: "APIZZZ".into(), api_format: "openai".into(),
        },
        PlatformDef {
            id: "kling".into(), name: "快手可灵 (Kling)".into(),
            default_base_url: "https://api.klingai.com".into(),
            endpoints: Endpoints { create_video: "/v1/videos/text2video".into(), query_task: "/v1/videos/tasks/{id}".into(), query_task_list: None, delete_task: None, download_video: None },
            default_model: "kling-v2-master".into(),
            models: load_models("kling", "unified", &["text", "image", "imageTail"]),
            builtin: true, tag: "可灵".into(), api_format: "unified".into(),
        },
    ]
}

impl AppConfig {
    pub fn load() -> Self {
        let p = data_dir().join("config.json");
        std::fs::read_to_string(p).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }
    pub fn save(&self) -> Result<(), String> {
        let p = data_dir().join("config.json");
        std::fs::write(&p, serde_json::to_string_pretty(self).map_err(|e| e.to_string())?).map_err(|e| format!("写入配置失败：{e}"))
    }
    pub fn platform_cfg(&self, pid: &str) -> PlatformCfg {
        if let Some(p) = self.platforms.iter().find(|p| p.platform_id == pid) { return p.clone(); }
        if let Some(c) = self.custom_platforms.iter().find(|c| c.id == pid) {
            return PlatformCfg { platform_id: pid.into(), api_key: c.api_key.clone(), base_url: Some(c.base_url.clone()), disabled: c.disabled, endpoints: Some(c.endpoints.clone()), image_upload_mode: c.image_upload_mode.clone(), extra_models: c.models.clone(), default_model: c.default_model.clone(), disabled_models: c.disabled_models.clone(), param_overrides: c.param_overrides.clone() };
        }
        PlatformCfg { platform_id: pid.into(), ..Default::default() }
    }
    pub fn platform_cfg_mut(&mut self, pid: &str) -> &mut PlatformCfg {
        if let Some(i) = self.platforms.iter().position(|p| p.platform_id == pid) { return &mut self.platforms[i]; }
        self.platforms.push(PlatformCfg { platform_id: pid.into(), ..Default::default() });
        self.platforms.last_mut().unwrap()
    }
    pub fn all_platforms(&self) -> Vec<PlatformDef> {
        let mut out = builtin_platforms();
        for c in &self.custom_platforms {
            let mut models = c.models.clone();
            for m in &mut models { m.platform_id = c.id.clone(); if m.api_format.is_empty() { m.api_format = c.api_format.clone(); } }
            out.push(PlatformDef { id: c.id.clone(), name: c.name.clone(), default_base_url: c.base_url.clone(), endpoints: c.endpoints.clone(), default_model: c.default_model.clone().or_else(|| models.first().map(|m| m.id.clone())).unwrap_or_default(), models, builtin: false, tag: "自定义".into(), api_format: c.api_format.clone() });
        }
        out
    }
    pub fn platform_def(&self, pid: &str) -> Option<PlatformDef> { self.all_platforms().into_iter().find(|p| p.id == pid) }
    pub fn resolved_models(&self, pid: &str) -> Vec<ModelDef> {
        let Some(def) = self.platform_def(pid) else { return Vec::new() };
        let cfg = self.platform_cfg(pid);
        let mut out = def.models;
        for m in cfg.extra_models { let mut m = m; m.extra = true; if m.platform_id.is_empty() { m.platform_id = pid.into(); } if m.api_format.is_empty() { m.api_format = def.api_format.clone(); } out.push(m); }
        out
    }
    pub fn active_model(&self, pid: &str) -> Option<ModelDef> {
        let cfg = self.platform_cfg(pid);
        let models = self.resolved_models(pid);
        let enabled: Vec<&ModelDef> = models.iter().filter(|m| !cfg.disabled_models.contains(&m.id)).collect();
        let default_id = cfg.default_model.clone().or_else(|| self.platform_def(pid).map(|d| d.default_model.clone()));
        if let Some(dm) = default_id {
            if let Some(m) = enabled.iter().find(|m| m.id == dm) { return Some((*m).clone()); }
        }
        enabled.first().map(|m| (*m).clone()).or_else(|| models.first().cloned())
    }
    pub fn resolved_base_url(&self, pid: &str) -> String {
        let cfg = self.platform_cfg(pid);
        cfg.base_url.filter(|s| !s.trim().is_empty()).unwrap_or_else(|| self.platform_def(pid).map(|d| d.default_base_url).unwrap_or_default()).trim_end_matches('/').to_string()
    }
    pub fn resolved_endpoints(&self, pid: &str) -> Endpoints {
        let cfg = self.platform_cfg(pid);
        let base = self.platform_def(pid).map(|d| d.endpoints).unwrap_or_default();
        if let Some(e) = cfg.endpoints {
            Endpoints {
                create_video: if e.create_video.trim().is_empty() { base.create_video } else { e.create_video },
                query_task: if e.query_task.trim().is_empty() { base.query_task } else { e.query_task },
                query_task_list: e.query_task_list.or(base.query_task_list),
                delete_task: e.delete_task.or(base.delete_task),
                download_video: e.download_video.or(base.download_video),
            }
        } else { base }
    }
    pub fn resolved_upload_mode(&self, pid: &str) -> String {
        self.platform_cfg(pid).image_upload_mode.or_else(|| self.image_upload_mode.clone()).unwrap_or_else(|| "geekai".into())
    }

    /// 安全导出：剔除 API Key、上传 Cookie 等敏感字段（对应 createSafeExportConfig）
    pub fn safe_export_json(&self) -> String {
        let mut v = serde_json::to_value(self).unwrap_or(Value::Null);
        if let Some(o) = v.as_object_mut() {
            let mut keep = serde_json::Map::new();
            for (k, val) in o.iter() {
                if k == "uploadCk" { continue; }
                if k == "platforms" {
                    let arr: Vec<Value> = val.as_array().map(|a| a.iter().filter_map(|p| { let mut p = p.clone(); if let Some(po) = p.as_object_mut() { po.remove("apiKey"); } Some(p) }).collect()).unwrap_or_default();
                    keep.insert(k.clone(), Value::Array(arr));
                } else if k == "customPlatforms" {
                    let arr: Vec<Value> = val.as_array().map(|a| a.iter().filter_map(|p| { let mut p = p.clone(); if let Some(po) = p.as_object_mut() { po.remove("apiKey"); } Some(p) }).collect()).unwrap_or_default();
                    keep.insert(k.clone(), Value::Array(arr));
                } else { keep.insert(k.clone(), val.clone()); }
            }
            *o = keep;
        }
        serde_json::to_string_pretty(&v).unwrap_or_default()
    }

    /// 安全导入：合并平台/模型/参数覆盖，保留本机系统设置与当前密钥（对应 createImportedConfig + buildImportSummary）
    pub fn import_safe(&mut self, raw: &str) -> Result<String, String> {
        let val: Value = serde_json::from_str(raw).map_err(|_| "文件格式错误，请选择有效且安全的 JSON 配置文件".to_string())?;
        if !val.is_object() { return Err("文件格式错误，请选择有效且安全的 JSON 配置文件".into()); }
        let parsed: AppConfig = serde_json::from_value(val.clone()).map_err(|_| "文件格式错误：配置字段不符合 AIVideoForge schema".to_string())?;
        let mut imported_platforms = 0usize; let mut imported_custom = 0usize; let mut custom_models = 0usize; let mut overrides = 0usize; let mut ignored = 0usize;
        if let Some(o) = val.as_object() {
            if let Some(ck) = o.get("uploadCk").and_then(|x| x.as_str()) { if !ck.trim().is_empty() { ignored += 1; } }
        }
        for rp in parsed.platforms {
            if !rp.api_key.trim().is_empty() { ignored += 1; }
            if rp.platform_id.is_empty() { continue; }
            imported_platforms += 1;
            custom_models += rp.extra_models.len();
            overrides += rp.param_overrides.len();
            let dst = self.platform_cfg_mut(&rp.platform_id);
            if !rp.disabled_models.is_empty() { dst.disabled_models = rp.disabled_models; }
            if rp.default_model.is_some() { dst.default_model = rp.default_model; }
            if !rp.extra_models.is_empty() { dst.extra_models = rp.extra_models; }
            if !rp.param_overrides.is_empty() { dst.param_overrides.extend(rp.param_overrides); }
            if rp.base_url.is_some() { dst.base_url = rp.base_url; }
            if rp.endpoints.is_some() { dst.endpoints = rp.endpoints; }
            if rp.image_upload_mode.is_some() { dst.image_upload_mode = rp.image_upload_mode; }
            // 不导入 apiKey，保留本机已有密钥
        }
        for mut cp in parsed.custom_platforms {
            if !cp.api_key.trim().is_empty() { ignored += 1; }
            if cp.id.is_empty() { continue; }
            imported_custom += 1; custom_models += cp.models.len();
            cp.api_key = self.custom_platforms.iter().find(|c| c.id == cp.id).map(|c| c.api_key.clone()).unwrap_or_default();
            if let Some(i) = self.custom_platforms.iter().position(|c| c.id == cp.id) { self.custom_platforms[i] = cp; } else { self.custom_platforms.push(cp); }
        }
        let mut parts = Vec::new();
        if imported_platforms > 0 { parts.push(format!("内置平台配置 {imported_platforms} 个")); }
        if imported_custom > 0 { parts.push(format!("自定义平台 {imported_custom} 个")); }
        if custom_models > 0 { parts.push(format!("自定义模型 {custom_models} 个")); }
        if overrides > 0 { parts.push(format!("参数覆盖 {overrides} 项")); }
        let imported_text = if parts.is_empty() { "未发现可导入的配置，已保留当前配置".to_string() } else { parts.join("、") };
        let ignored_text = if ignored > 0 { format!("已忽略文件中的 {ignored} 个敏感字段。") } else { String::new() };
        Ok(format!("配置已导入：{imported_text}。文件中的系统设置已保留本机当前值，未导入。{ignored_text}导入不会恢复 API Key / uploadCk，需要在配置页重新填写。"))
    }

    pub fn clear_secrets(&mut self) {
        self.upload_ck.clear();
        for p in &mut self.platforms { p.api_key.clear(); }
        for c in &mut self.custom_platforms { c.api_key.clear(); }
    }
}

pub fn model_modes(model: &ModelDef) -> Vec<&'static str> {
    MODES.iter().filter(|(k, _)| model.modes.iter().any(|m| m == k)).map(|(k, _)| *k).collect()
}
pub fn model_options(model: &ModelDef) -> (Vec<String>, Vec<String>, Vec<String>) {
    let id = model.id.to_ascii_lowercase();
    if model.api_format == "seedance" || model.platform_id == "seedance" {
        let ratios = vec!["16:9","9:16","3:4","4:3","1:1","21:9","adaptive"].into_iter().map(String::from).collect();
        let res: Vec<String> = if id.contains("mini") || id.contains("fast") || id.contains("1-0") { vec!["480p","720p"] } else { vec!["480p","720p","1080p","4k"] }.into_iter().map(String::from).collect();
        let mut dur: Vec<String> = vec!["5","6","8","10","12","15","-1"].into_iter().map(String::from).collect();
        if id.contains("1-0") { dur = vec!["4","5","6","8","10","12"].into_iter().map(String::from).collect(); }
        return (ratios, res, dur);
    }
    if model.api_format == "openai" {
        return (vec!["16:9","9:16","1:1","4:3","3:4","21:9"].into_iter().map(String::from).collect(), vec!["720p","1080p","4k"].into_iter().map(String::from).collect(), vec!["4","5","6","8","10"].into_iter().map(String::from).collect());
    }
    (vec!["16:9","9:16","1:1","4:3","3:4"].into_iter().map(String::from).collect(), vec!["480p","720p","1080p","4k"].into_iter().map(String::from).collect(), vec!["4","5","6","8","10","12"].into_iter().map(String::from).collect())
}

// ---------- Prompt library ----------
pub fn builtin_prompts() -> Vec<PromptItem> {
    let v: Value = serde_json::from_str(include_str!("../assets/builtin_prompts.json")).unwrap_or(Value::Null);
    v.as_array().cloned().unwrap_or_default().into_iter().filter_map(|x| { let mut p: PromptItem = serde_json::from_value(x).ok()?; p.builtin = true; Some(p) }).collect()
}
pub fn load_custom_prompts() -> Vec<PromptItem> {
    let p = data_dir().join("prompt_library.json");
    let mut out: Vec<PromptItem> = std::fs::read_to_string(p).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    out.retain(|x| !x.text.trim().is_empty());
    for x in &mut out { x.builtin = false; x.text = x.text.chars().take(2000).collect(); x.category = x.category.chars().take(80).collect(); if x.category.trim().is_empty() { x.category = "自定义".into(); } }
    out.truncate(200);
    out
}
pub fn save_custom_prompts(list: &[PromptItem]) -> Result<(), String> {
    let p = data_dir().join("prompt_library.json");
    std::fs::write(p, serde_json::to_string_pretty(list).unwrap_or_default()).map_err(|e| e.to_string())
}

pub fn load_tasks() -> Vec<Task> {
    let p = data_dir().join("tasks.json");
    std::fs::read_to_string(p).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}
pub fn save_tasks(tasks: &[Task]) {
    let p = data_dir().join("tasks.json");
    let _ = std::fs::write(p, serde_json::to_string_pretty(tasks).unwrap_or_default());
}

pub fn status_cn(s: &str) -> &'static str {
    match s { "pending" => "排队中", "running" => "生成中", "succeed" => "已完成", "failed" => "失败", "cancelled" => "已取消", _ => "排队中" }
}
pub fn status_color(s: &str) -> u32 {
    match s { "succeed" => 0x12a66a, "running" => 0x1277d9, "failed" => 0xdb3b55, "cancelled" => 0x8792a8, _ => 0xd98612 }
}
pub fn mode_cn(s: &str) -> &'static str { MODES.iter().find(|(k, _)| *k == s).map(|(_, v)| *v).unwrap_or("文生视频") }
pub fn now_ms() -> i64 { chrono::Utc::now().timestamp_millis() }
pub fn fmt_time(ms: i64) -> String {
    if ms <= 0 { return "-".into(); }
    chrono::Local.timestamp_millis_opt(ms).single().map(|d| d.format("%m-%d %H:%M:%S").to_string()).unwrap_or_else(|| "-".into())
}