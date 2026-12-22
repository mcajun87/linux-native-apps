//! Fusion Mars 0.8.3 多模型协作能力（原生移植自 AustinPerfect/Fusion）
//! 依据上游 fusion-hub/src/{state,workers,model-options,server}.mjs：
//! - 多个本机 CLI 节点共享上下文并行协作：Codex 主控/执行节点、Antigravity(agy)、DeepSeek V4.1 Flash(豆包 CLI)
//! - 共享上下文、计划/任务状态、活动日志、模型调度设置持久化到 fusion.json
//! 纯 Rust 逻辑模块，不依赖 WebView / Node.js 运行时。
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashSet;
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::os::unix::fs::PermissionsExt;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

pub const FUSION_VERSION: &str = "Mars 0.8.3";
const MAX_RUNS: usize = 30;
const MAX_EVENTS: usize = 120;
const MAX_PLANS: usize = 60;

fn home_dir() -> PathBuf { PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| "/home/user".into())) }
fn cfg_dir() -> PathBuf { home_dir().join(".config/deepseek-harness-native") }
pub fn fusion_path() -> PathBuf { cfg_dir().join("fusion.json") }
fn now_iso() -> String { chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string() }

#[derive(Clone, Serialize, Deserialize)]
pub struct FusionNode {
    pub id: String,
    pub title: String,
    pub backend: String,
    pub role: String,
    pub model: String,
    pub effort: String,
    pub cmd: String,
    pub enabled: bool,
    pub description: String,
    #[serde(default)] pub accent: String,
}
impl Default for FusionNode {
    fn default() -> Self {
        FusionNode { id: "codex-worker".into(), title: "Codex 执行节点".into(), backend: "codex".into(),
            role: "worker".into(), model: "gpt-6.2-sol".into(), effort: "high".into(), cmd: "codex".into(),
            enabled: true, description: String::new(), accent: "amber".into() }
    }
}

fn default_nodes() -> Vec<FusionNode> {
    vec![
        FusionNode {
            id: "codex-orchestrator".into(), title: "Codex 桌面主控".into(), backend: "codex".into(),
            role: "orchestrator".into(), model: "gpt-6.2-sol".into(), effort: "high".into(),
            cmd: "codex".into(), enabled: true,
            description: "负责拆解需求、共享上下文、调用 Codex 插件并分配任务给各模型。".into(),
            accent: "emerald".into(),
        },
        FusionNode {
            id: "antigravity".into(), title: "Antigravity".into(), backend: "antigravity".into(),
            role: "worker".into(), model: "gemini-4-neon-high".into(), effort: "high".into(),
            cmd: "agy".into(), enabled: true,
            description: "Google Antigravity 代理节点，擅长复杂代码理解、多步推理、前端与工具协作。".into(),
            accent: "blue".into(),
        },
        FusionNode {
            id: "deepseek-v4-1-flash".into(), title: "DeepSeek V4.1 Flash (豆包 CLI)".into(),
            backend: "deepseek-harness".into(), role: "worker".into(),
            model: "person-deepseek-v4-1-flash-261017".into(), effort: "medium".into(),
            cmd: "doubao".into(), enabled: true,
            description: "通过豆包 CLI 调用的 DeepSeek V4.1 Flash，高速并行检索、草稿实现、批量改写与辅助验证。".into(),
            accent: "violet".into(),
        },
        FusionNode {
            id: "codex-worker".into(), title: "Codex 执行节点".into(), backend: "codex".into(),
            role: "worker".into(), model: "gpt-6.2-sol".into(), effort: "high".into(),
            cmd: "codex".into(), enabled: true,
            description: "复刻本机 Codex 配置与插件的子执行节点，负责精准代码修改、测试与插件同步。".into(),
            accent: "amber".into(),
        },
    ]
}

#[derive(Clone, Serialize, Deserialize, Default)]
pub struct SharedNote {
    #[serde(default)] pub key: String,
    #[serde(default)] pub title: String,
    #[serde(default)] pub value: String,
    #[serde(default)] pub author: String,
    #[serde(default)] pub updated_at: String,
}

#[derive(Clone, Serialize, Deserialize, Default)]
pub struct NodeOutput {
    #[serde(default)] pub node_id: String,
    #[serde(default)] pub title: String,
    #[serde(default)] pub status: String,
    #[serde(default)] pub model: String,
    #[serde(default)] pub effort: String,
    #[serde(default)] pub duration_ms: u64,
    #[serde(default)] pub output: String,
    #[serde(default)] pub error: String,
    #[serde(default)] pub commands: Vec<String>,
    #[serde(default)] pub changed_files: Vec<String>,
}

#[derive(Clone, Serialize, Deserialize, Default)]
pub struct FusionRun {
    #[serde(default)] pub id: String,
    #[serde(default)] pub prompt: String,
    #[serde(default)] pub workspace: String,
    #[serde(default)] pub created_at: String,
    #[serde(default)] pub finished_at: String,
    #[serde(default)] pub status: String,
    #[serde(default)] pub selected_nodes: Vec<String>,
    #[serde(default)] pub outputs: Vec<NodeOutput>,
}

#[derive(Clone, Serialize, Deserialize, Default)]
pub struct PlanItem {
    #[serde(default)] pub id: String,
    #[serde(default)] pub run_id: String,
    #[serde(default)] pub title: String,
    #[serde(default)] pub assignee: String,
    #[serde(default)] pub status: String,
    #[serde(default)] pub detail: String,
    #[serde(default)] pub updated_at: String,
}

#[derive(Clone, Serialize, Deserialize, Default)]
pub struct FeedEvent {
    #[serde(default)] pub time: String,
    #[serde(default)] pub kind: String,
    #[serde(default)] pub title: String,
    #[serde(default)] pub detail: String,
    #[serde(default)] pub severity: String,
}

fn d_project() -> String { "Fusion 多模型协同".into() }
fn d_primary() -> String { "codex-orchestrator".into() }
fn d_strategy() -> String { "智能均衡".into() }
fn d_true() -> bool { true }

#[derive(Clone, Serialize, Deserialize)]
pub struct FusionSettings {
    #[serde(default = "d_project")] pub project_name: String,
    #[serde(default = "d_primary")] pub primary_model: String,
    #[serde(default = "d_true")] pub smart_detection: bool,
    #[serde(default = "d_strategy")] pub routing_strategy: String,
    #[serde(default = "d_true")] pub inject_to_chat: bool,
    #[serde(default)] pub selected_nodes: Vec<String>,
    #[serde(default)] pub nodes: Vec<FusionNode>,
    #[serde(default)] pub shared_context: Vec<SharedNote>,
    #[serde(default)] pub runs: Vec<FusionRun>,
    #[serde(default)] pub plans: Vec<PlanItem>,
    #[serde(default)] pub events: Vec<FeedEvent>,
}
impl Default for FusionSettings {
    fn default() -> Self {
        let ts = now_iso();
        FusionSettings {
            project_name: d_project(), primary_model: d_primary(), smart_detection: true,
            routing_strategy: d_strategy(), inject_to_chat: true,
            selected_nodes: vec!["antigravity".into(), "deepseek-v4-1-flash".into(), "codex-worker".into()],
            nodes: default_nodes(),
            shared_context: vec![SharedNote {
                key: "workspace_goal".into(), title: "当前协作目标".into(),
                value: "以 Codex (gpt-6.2-sol high) 为主对话入口与调度器，共享上下文协同 Antigravity、Codex 执行节点和豆包 DeepSeek V4.1 Flash，并在主控制面板实时展示进度、文件改动与插件调用。".into(),
                author: "system".into(), updated_at: ts,
            }],
            runs: vec![],
            plans: vec![],
            events: vec![FeedEvent {
                time: now_iso(), kind: "agent_update".into(), title: "多模型协同引擎已启动".into(),
                detail: "Antigravity (agy)、DeepSeek V4.1 Flash (doubao) 与 Codex 执行节点已接入共享上下文总线，等待分配任务。".into(),
                severity: "success".into(),
            }],
        }
    }
}

fn ensure_nodes(s: &mut FusionSettings) {
    if s.nodes.is_empty() { s.nodes = default_nodes(); return; }
    for d in default_nodes() {
        if !s.nodes.iter().any(|n| n.id == d.id) { s.nodes.push(d); }
    }
    for n in s.nodes.iter_mut() {
        if n.cmd.trim().is_empty() {
            n.cmd = match n.backend.as_str() { "antigravity" => "agy", "deepseek-harness" => "doubao", _ => "codex" }.into();
        }
        if n.effort.trim().is_empty() { n.effort = "medium".into(); }
        if n.model.trim().is_empty() {
            n.model = match n.id.as_str() {
                "antigravity" => "gemini-4-neon-high", "deepseek-v4-1-flash" => "person-deepseek-v4-1-flash-261017",
                _ => "gpt-6.2-sol",
            }.into();
        }
    }
    if s.selected_nodes.is_empty() {
        s.selected_nodes = s.nodes.iter().filter(|n| n.role == "worker" && n.enabled).map(|n| n.id.clone()).collect();
    }
    let known: HashSet<String> = s.nodes.iter().map(|n| n.id.clone()).collect();
    s.selected_nodes.retain(|id| known.contains(id));
    let enabled: HashSet<String> = s.nodes.iter().filter(|n| n.enabled).map(|n| n.id.clone()).collect();
    s.selected_nodes.retain(|id| enabled.contains(id));
    if s.selected_nodes.is_empty() {
        s.selected_nodes = s.nodes.iter().filter(|n| n.role == "worker" && n.enabled).map(|n| n.id.clone()).collect();
    }
}

pub fn load_fusion() -> FusionSettings {
    let mut s: FusionSettings = fs::read_to_string(fusion_path()).ok()
        .and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    ensure_nodes(&mut s);
    s
}

pub fn save_fusion(s: &FusionSettings) {
    let p = fusion_path();
    if let Some(d) = p.parent() { let _ = fs::create_dir_all(d); let _ = fs::set_permissions(d, fs::Permissions::from_mode(0o700)); }
    if fs::write(&p, serde_json::to_string_pretty(s).unwrap_or_default()).is_ok() {
        let _ = fs::set_permissions(&p, fs::Permissions::from_mode(0o600));
    }
}

fn env_override(backend: &str) -> Option<String> {
    let var = match backend { "antigravity" => "FUSION_AGY_BIN", "deepseek-harness" => "FUSION_DOUBAO_BIN", _ => "FUSION_CODEX_BIN" };
    std::env::var(var).ok().map(|v| v.trim().to_string()).filter(|v| !v.is_empty())
}

fn shell_quote(s: &str) -> String { format!("'{}'", s.replace('\'', "'\\''")) }

fn locate_command(cmd: &str) -> Option<String> {
    let c = cmd.trim();
    if c.is_empty() { return None; }
    if c.contains('/') {
        return if PathBuf::from(c).is_file() { Some(c.to_string()) } else { None };
    }
    let out = Command::new("sh").args(["-c", &format!("command -v -- {} 2>/dev/null", shell_quote(c))])
        .env("LC_ALL", "C").output().ok()?;
    let p = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if out.status.success() && !p.is_empty() { Some(p.lines().next().unwrap_or("").to_string()) } else { None }
}

pub fn resolve_bin(node: &FusionNode) -> Option<String> {
    if let Some(o) = env_override(&node.backend) { return locate_command(&o).or(Some(o)); }
    locate_command(&node.cmd)
}

pub fn node_cli_status(node: &FusionNode) -> (bool, String) {
    match resolve_bin(node) {
        Some(p) => (true, p), None => (false, format!("未找到命令 {}", node.cmd)),
    }
}

pub fn clean_text(s: &str, limit: usize) -> String {
    let mut t = s.trim().to_string();
    if t.chars().count() > limit {
        t = t.chars().take(limit).collect::<String>() + "\n…（已截断）";
    }
    t
}

fn build_args(node: &FusionNode, prompt: &str, workspace: &str) -> Vec<String> {
    let model = node.model.trim();
    let effort = node.effort.trim();
    match node.backend.as_str() {
        "antigravity" => {
            let mut a = vec!["-p".to_string(), prompt.to_string(), "--output-format".into(), "stream-json".into(),
                "--mode".into(), "auto".into(), "--add-dir".into(), workspace.to_string()];
            if !model.is_empty() { a.push("--model".into()); a.push(model.into()); }
            if !effort.is_empty() { a.push("--effort".into()); a.push(effort.into()); }
            a
        }
        "deepseek-harness" => {
            let mut a = vec!["-C".to_string(), workspace.to_string(), "--model".into(),
                if model.is_empty() { "person-deepseek-v4-1-flash-261017".into() } else { model.into() },
                "--output-format".into(), "stream-json".into(), "--permission-mode".into(), "always_allow".into()];
            if !effort.is_empty() { a.push("--effort".into()); a.push(effort.into()); }
            a.push("-p".into()); a.push(prompt.to_string());
            a
        }
        _ => {
            let mut a = vec!["exec".to_string(), "-C".to_string(), workspace.to_string(),
                "--json".into(), "--skip-git-repo-check".into(),
                "-m".into(), if model.is_empty() { "gpt-6.2-sol".into() } else { model.into() }];
            if !effort.is_empty() {
                a.push("-c".into()); a.push(format!("model_reasoning_effort={}", serde_json::json!(effort)));
            }
            a.push(prompt.to_string());
            a
        }
    }
}

fn extract_strings(v: &Value, out: &mut Vec<String>, depth: usize) {
    if depth > 8 { return; }
    match v {
        Value::String(s) => { if !s.trim().is_empty() { out.push(s.trim().to_string()); } }
        Value::Array(a) => { for x in a { extract_strings(x, out, depth + 1); } }
        Value::Object(m) => {
            // 优先读取常见文本字段，避免把元数据字段（type/role/session_id 等）当正文
            for key in ["result", "response", "text", "delta", "output_text"] {
                if let Some(x) = m.get(key) { extract_strings(x, out, depth + 1); }
            }
            if !m.contains_key("result") && !m.contains_key("response") && !m.contains_key("text") && !m.contains_key("delta") {
                for key in ["content", "message", "assistant", "item"] {
                    if let Some(x) = m.get(key) { extract_strings(x, out, depth + 1); }
                }
            }
            if let Some(parts) = m.get("parts") { extract_strings(parts, out, depth + 1); }
        }
        _ => {}
    }
}

fn collect_activity(v: &Value, commands: &mut Vec<String>, files: &mut Vec<String>, depth: usize) {
    if depth > 8 { return; }
    match v {
        Value::Array(a) => { for x in a { collect_activity(x, commands, files, depth + 1); } }
        Value::Object(m) => {
            for (k, val) in m {
                let kl = k.to_lowercase();
                if let Value::String(s) = val {
                    if (kl == "command" || kl == "cmd" || kl == "command_line") && !s.trim().is_empty() {
                        let s = s.trim().to_string();
                        if !commands.contains(&s) { commands.push(s); }
                    }
                    if (kl == "path" || kl == "file_path" || kl == "filename") && !s.trim().is_empty() {
                        let s = s.trim().to_string();
                        if !files.contains(&s) { files.push(s); }
                    }
                } else {
                    collect_activity(val, commands, files, depth + 1);
                }
            }
        }
        _ => {}
    }
}

pub fn parse_cli_output(raw: &str) -> (String, Vec<String>, Vec<String>) {
    let mut texts: Vec<String> = Vec::new();
    let mut commands: Vec<String> = Vec::new();
    let mut files: Vec<String> = Vec::new();
    let mut non_json: Vec<String> = Vec::new();
    let mut saw_json = false;
    for line in raw.lines() {
        let t = line.trim();
        if t.is_empty() { continue; }
        if t.starts_with('{') || t.starts_with('[') {
            if let Ok(v) = serde_json::from_str::<Value>(t) {
                saw_json = true;
                collect_activity(&v, &mut commands, &mut files, 0);
                let mut found = Vec::new();
                extract_strings(&v, &mut found, 0);
                for s in found {
                    // 跳过纯状态/元信息短字符串
                    if s.len() <= 1 { continue; }
                    if texts.last().map(|x| x == &s).unwrap_or(false) { continue; }
                    if !texts.contains(&s) { texts.push(s); }
                }
                continue;
            }
        }
        non_json.push(t.to_string());
    }
    let mut out = texts.join("\n").trim().to_string();
    if !non_json.is_empty() {
        let raw_tail = non_json.join("\n");
        if out.is_empty() || !saw_json { out = raw_tail; }
        else if out.len() < 40 && raw_tail.len() > out.len() { out = raw_tail; }
    }
    // 如果流式 JSON 内容重复拼接，尽量保留最后完整结果；否则保持拼接文本
    (out.trim().to_string(), commands, files)
}

#[derive(Clone, Default)]
struct ProcResult { ok: bool, code: Option<i32>, timed_out: bool, stdout: String, stderr: String }

fn run_process(bin: &str, args: &[String], workspace: &str, timeout_secs: u64) -> Result<ProcResult, String> {
    let mut child = Command::new(bin).args(args).current_dir(workspace)
        .env("LC_ALL", "C").stdout(Stdio::piped()).stderr(Stdio::piped())
        .spawn().map_err(|e| format!("无法启动 {}：{}", bin, e))?;
    let out_pipe = child.stdout.take().ok_or_else(|| "无法读取 stdout".to_string())?;
    let err_pipe = child.stderr.take().ok_or_else(|| "无法读取 stderr".to_string())?;
    let out_thread = thread::spawn(move || {
        let mut s = String::new();
        for line in BufReader::new(out_pipe).lines().map_while(Result::ok) {
            s.push_str(&line); s.push('\n');
        }
        s
    });
    let err_thread = thread::spawn(move || {
        let mut s = String::new();
        for line in BufReader::new(err_pipe).lines().map_while(Result::ok) {
            s.push_str(&line); s.push('\n');
        }
        s
    });
    let start = Instant::now();
    let mut status = None;
    let mut timed_out = false;
    while start.elapsed() < Duration::from_secs(timeout_secs) {
        match child.try_wait() {
            Ok(Some(st)) => { status = Some(st); break; }
            Ok(None) => thread::sleep(Duration::from_millis(40)),
            Err(e) => return Err(format!("等待 {} 失败：{}", bin, e)),
        }
    }
    if status.is_none() {
        timed_out = true;
        let _ = child.kill();
        status = child.wait().ok();
    }
    let stdout = out_thread.join().unwrap_or_default();
    let stderr = err_thread.join().unwrap_or_default();
    let ok = !timed_out && status.map(|s| s.success()).unwrap_or(false);
    Ok(ProcResult { ok, code: status.and_then(|s| s.code()), timed_out, stdout, stderr })
}

pub fn context_prompt(settings: &FusionSettings, prompt: &str) -> String {
    context_prompt_with_routing(settings, prompt, None)
}

pub fn context_prompt_with_routing(settings: &FusionSettings, prompt: &str, routing: Option<&crate::usage::QuotaRouting>) -> String {
    let mut prefix = String::new();
    if let Some(r) = routing {
        if !r.advice.is_empty() || r.prefer.is_some() {
            prefix.push_str(&format!("【Fusion 额度路由建议（仅定性信号，不含余额/账号信息）】\nGPT={} · Gemini={} · 建议={}{}\n\n",
                r.gpt, r.gemini, r.prefer.as_deref().unwrap_or("不切换"),
                if r.advice.is_empty() { String::new() } else { format!(" · {}", r.advice) }));
        }
    }
    if settings.shared_context.is_empty() { return format!("{}{}", prefix, prompt.trim()); }
    let notes = settings.shared_context.iter().map(|n| {
        let title = if n.title.trim().is_empty() { &n.key } else { &n.title };
        format!("- {}（{}）: {}", title, if n.author.trim().is_empty() { "system" } else { &n.author }, n.value.trim())
    }).collect::<Vec<_>>().join("\n");
    format!("{}【Fusion 共享上下文】\n{}\n\n【本轮任务】\n{}", prefix, notes, prompt.trim())
}

/// 在智能建议基础上应用真实额度路由：优先模型有可用节点时置顶并收敛到该节点；未确认余量不改变选择。
pub fn suggest_nodes_with_routing(settings: &FusionSettings, prompt: &str, routing: Option<&crate::usage::QuotaRouting>) -> (Vec<String>, String) {
    let base = suggest_nodes(settings, prompt);
    let Some(r) = routing else { return (base, String::new()) };
    let backend_hint = match r.prefer.as_deref() {
        Some("antigravity") => Some("antigravity"),
        Some("codex-worker") => None,
        _ => None,
    };
    if r.prefer.is_none() { return (base, r.advice.clone()); }
    let target = settings.nodes.iter().filter(|n| n.enabled && n.role == "worker").find(|n| {
        match r.prefer.as_deref() {
            Some("antigravity") => n.backend == "antigravity" || backend_hint == Some("antigravity") && n.id.contains("antigravity"),
            Some("codex-worker") => n.id == "codex-worker" || n.backend == "codex",
            _ => false,
        }
    });
    if let Some(n) = target {
        let mut next = vec![n.id.clone()];
        for id in base { if id != n.id { next.push(id); } }
        return (next, format!("{}（额度路由优先：{}）", r.advice, n.title));
    }
    (base, r.advice.clone())
}

pub fn is_light_task(prompt: &str) -> bool {
    let p = prompt.to_lowercase();
    let light_kw = ["翻译", "润色", "改写", "解释一下", "简短解释", "总结一下", "translate", "rewrite", "proofread"];
    let heavy_kw = ["代码", "实现", "修复", "调试", "bug", "架构", "重构", "```", "compile", "deploy", "测试"];
    let has_light = light_kw.iter().any(|k| p.contains(k));
    let has_heavy = heavy_kw.iter().any(|k| p.contains(k));
    has_light && !has_heavy && prompt.chars().count() <= 240
}

pub fn suggest_nodes(settings: &FusionSettings, prompt: &str) -> Vec<String> {
    let workers: Vec<&FusionNode> = settings.nodes.iter().filter(|n| n.role == "worker" && n.enabled).collect();
    if workers.is_empty() { return vec!["antigravity".into(), "deepseek-v4-1-flash".into()]; }
    if settings.smart_detection && is_light_task(prompt) {
        if let Some(n) = workers.iter().find(|n| n.backend == "deepseek-harness" || n.id.contains("deepseek"))
            .or_else(|| workers.iter().find(|n| n.id.contains("deepseek"))) {
            return vec![n.id.clone()];
        }
    }
    match settings.routing_strategy.as_str() {
        "原生优先" | "性能优先" => vec![settings.primary_model.clone()],
        _ => workers.iter().map(|n| n.id.clone()).collect(),
    }
}

fn node_by_id<'a>(settings: &'a FusionSettings, id: &str) -> Option<FusionNode> {
    settings.nodes.iter().find(|n| n.id == id).cloned()
}

pub fn execute_dispatch(settings: &FusionSettings, prompt: &str, node_ids: &[String], workspace: &str) -> FusionRun {
    let id = format!("run_{}", chrono::Local::now().format("%Y%m%d%H%M%S%.3f"));
    let created = now_iso();
    let mut ids: Vec<String> = Vec::new();
    for x in node_ids {
        let x = x.trim();
        if !x.is_empty() && !ids.iter().any(|v| v == x) { ids.push(x.to_string()); }
    }
    if ids.is_empty() { ids = settings.selected_nodes.clone(); }
    let cached_routing = crate::usage::peek_cached().map(|s| s.routing);
    let full_prompt = context_prompt_with_routing(settings, prompt, cached_routing.as_ref());
    let ws = if workspace.trim().is_empty() { home_dir().display().to_string() } else { workspace.to_string() };
    let shared_settings = Arc::new(settings.clone());
    let shared_prompt = Arc::new(full_prompt);
    let shared_ws = Arc::new(ws.clone());
    let mut handles = Vec::new();
    for nid in &ids {
        let node = match node_by_id(settings, nid) { Some(n) => n, None => continue };
        let st = shared_settings.clone(); let pr = shared_prompt.clone(); let w = shared_ws.clone();
        let nid2 = nid.clone();
        handles.push(thread::spawn(move || -> NodeOutput {
            let _ = &st;
            let mut out = NodeOutput { node_id: nid2, title: node.title.clone(), status: "running".into(),
                model: node.model.clone(), effort: node.effort.clone(), ..Default::default() };
            let t0 = Instant::now();
            let bin = match resolve_bin(&node) {
                Some(b) => b,
                None => {
                    out.status = "error".into();
                    out.error = format!("未找到节点命令「{}」。请安装对应 CLI，或在「节点设置」中填写可执行文件路径。", node.cmd);
                    out.duration_ms = t0.elapsed().as_millis() as u64;
                    return out;
                }
            };
            let args = build_args(&node, &pr, &w);
            match run_process(&bin, &args, &w, 300) {
                Ok(r) => {
                    let (text, cmds, files) = parse_cli_output(&r.stdout);
                    out.commands = cmds; out.changed_files = files;
                    out.duration_ms = t0.elapsed().as_millis() as u64;
                    if r.timed_out {
                        out.status = "timeout".into();
                        out.error = "执行超时（300 秒）".into();
                        out.output = clean_text(&text, 12000);
                    } else if r.ok {
                        out.status = "completed".into();
                        out.output = if text.trim().is_empty() { "(节点未返回文本内容)".into() } else { clean_text(&text, 12000) };
                    } else {
                        out.status = "error".into();
                        let err = if !r.stderr.trim().is_empty() { r.stderr.clone() } else if !text.trim().is_empty() { text.clone() } else { format!("退出码 {:?}", r.code) };
                        out.error = clean_text(&err, 4000);
                        if !text.trim().is_empty() { out.output = clean_text(&text, 4000); }
                    }
                }
                Err(e) => { out.status = "error".into(); out.error = e; out.duration_ms = t0.elapsed().as_millis() as u64; }
            }
            out
        }));
    }
    let mut outputs = Vec::new();
    for h in handles { if let Ok(o) = h.join() { outputs.push(o); } }
    if outputs.is_empty() {
        outputs.push(NodeOutput { node_id: "orchestrator".into(), title: "Fusion 调度".into(), status: "error".into(),
            error: "没有选择有效的协作节点。".into(), ..Default::default() });
    }
    let all_ok = outputs.iter().all(|o| o.status == "completed");
    let any_ok = outputs.iter().any(|o| o.status == "completed");
    FusionRun {
        id, prompt: prompt.trim().to_string(), workspace: ws, created_at: created,
        finished_at: now_iso(), status: if all_ok { "completed" } else if any_ok { "partial" } else { "error" }.into(),
        selected_nodes: outputs.iter().map(|o| o.node_id.clone()).collect(), outputs,
    }
}

pub fn format_run_summary(run: &FusionRun) -> String {
    let mut s = format!("【Fusion 多模型协作】{}\n任务：{}\n状态：{}\n", FUSION_VERSION, run.prompt, run.status);
    for o in &run.outputs {
        s.push_str(&format!("\n── {}（{} / {} · {} · {}ms）──\n", o.title, o.model, o.effort, o.status, o.duration_ms));
        if !o.error.is_empty() { s.push_str(&format!("[错误] {}\n", o.error)); }
        if !o.output.is_empty() { s.push_str(o.output.trim()); s.push('\n'); }
        if !o.commands.is_empty() {
            s.push_str(&format!("[命令] {}\n", o.commands.iter().take(6).cloned().collect::<Vec<_>>().join(" ; ")));
        }
        if !o.changed_files.is_empty() {
            s.push_str(&format!("[文件] {}\n", o.changed_files.iter().take(8).cloned().collect::<Vec<_>>().join(" ; ")));
        }
    }
    s.trim_end().to_string()
}

pub fn format_run_plain(run: &FusionRun) -> String {
    let mut s = format!("Fusion {} · {}\n任务：{}\n状态：{}\n", FUSION_VERSION, run.created_at, run.prompt, run.status);
    for o in &run.outputs {
        s.push_str(&format!("\n--- {} [{}] {} ---\n", o.title, o.status, o.model));
        if !o.error.is_empty() { s.push_str(&format!("[错误] {}\n", o.error)); }
        if !o.output.is_empty() { s.push_str(o.output.trim()); s.push('\n'); }
    }
    s.trim_end().to_string()
}

pub fn apply_run(settings: &mut FusionSettings, run: &FusionRun) {
    settings.runs.insert(0, run.clone());
    settings.runs.truncate(MAX_RUNS);
    let ts = now_iso();
    // 更新本轮计划项
    settings.plans.retain(|p| p.run_id != run.id);
    for o in &run.outputs {
        let detail = if !o.error.is_empty() {
            clean_text(&o.error, 300)
        } else if o.output.is_empty() {
            "节点未返回文本".into()
        } else {
            clean_text(&o.output.replace('\n', " "), 220)
        };
        settings.plans.insert(0, PlanItem {
            id: format!("plan_{}_{}", run.id.trim_start_matches("run_"), o.node_id),
            run_id: run.id.clone(), title: clean_text(&run.prompt.replace('\n', " "), 70),
            assignee: o.title.clone(), status: o.status.clone(), detail, updated_at: ts.clone(),
        });
    }
    settings.plans.truncate(MAX_PLANS);
    settings.events.insert(0, FeedEvent {
        time: ts.clone(), kind: "delegation_update".into(),
        title: format!("协作任务{}", match run.status.as_str() { "completed" => "已完成", "partial" => "部分完成", _ => "失败" }),
        detail: format!("{} · 节点：{}", clean_text(&run.prompt, 100), run.outputs.iter().map(|o| format!("{}={}", o.title, o.status)).collect::<Vec<_>>().join("，")),
        severity: if run.status == "completed" { "success".into() } else if run.status == "partial" { "warning".into() } else { "danger".into() },
    });
    for o in &run.outputs {
        settings.events.insert(0, FeedEvent {
            time: ts.clone(), kind: "worker_update".into(),
            title: format!("{} · {}", o.title, o.status),
            detail: if !o.error.is_empty() { clean_text(&o.error.replace('\n', " "), 240) }
                    else { format!("模型 {} · {}ms · {}", o.model, o.duration_ms, clean_text(&o.output.replace('\n', " "), 160)) },
            severity: if o.status == "completed" { "success".into() } else { "danger".into() },
        });
    }
    settings.events.truncate(MAX_EVENTS);
    save_fusion(settings);
}

pub fn upsert_note(settings: &mut FusionSettings, key: &str, title: &str, value: &str) {
    let k = key.trim(); let t = title.trim(); let v = value.trim();
    if k.is_empty() && t.is_empty() { return; }
    let key_final = if k.is_empty() { t.to_lowercase().replace(' ', "_") } else { k.to_string() };
    let ts = now_iso();
    if let Some(n) = settings.shared_context.iter_mut().find(|n| n.key == key_final) {
        n.title = if t.is_empty() { key_final.clone() } else { t.to_string() };
        n.value = v.to_string(); n.author = "user".into(); n.updated_at = ts;
    } else {
        settings.shared_context.push(SharedNote {
            key: key_final.clone(), title: if t.is_empty() { key_final } else { t.to_string() },
            value: v.to_string(), author: "user".into(), updated_at: ts,
        });
    }
    save_fusion(settings);
}

pub fn delete_note(settings: &mut FusionSettings, key: &str) {
    settings.shared_context.retain(|n| n.key != key);
    save_fusion(settings);
}

pub fn status_report(settings: &FusionSettings, workspace: &str) -> String {
    let mut s = format!("DeepSeek Harness Native Fusion {}\n项目：{}\n主控：{}\n智能检测：{} · 策略：{}\n工作区：{}\n共享上下文：{} 条 · 任务计划：{} 条 · 最近协作：{} 次\n\n节点状态：\n",
        FUSION_VERSION, settings.project_name, settings.primary_model,
        if settings.smart_detection { "开" } else { "关" }, settings.routing_strategy,
        workspace, settings.shared_context.len(), settings.plans.len(), settings.runs.len());
    for n in &settings.nodes {
        let (ok, p) = node_cli_status(n);
        s.push_str(&format!("- {} [{}] {} · {} / {} · {} · {}\n", n.title, n.id, n.role,
            n.model, n.effort, if ok { "可用" } else { "未安装" }, p));
    }
    if let Some(r) = settings.runs.first() {
        s.push_str(&format!("\n最近一次协作：{} · {}\n{}\n", r.created_at, r.status, clean_text(&r.prompt.replace('\n', " "), 120)));
    }
    s.trim_end().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::usage::{AccountReport, QuotaRouting};

    fn routing(prefer: Option<&str>) -> QuotaRouting {
        QuotaRouting { gpt: "empty".into(), gemini: "ok".into(), gpt_allowance: "empty".into(),
            prefer: prefer.map(|s| s.to_string()), may_spend_credits: false, advice: "可用 Gemini 处理适合的任务。".into() }
    }

    #[test]
    fn routing_prefers_available_model_node() {
        let s = FusionSettings::default();
        let (nodes, advice) = suggest_nodes_with_routing(&s, "帮我实现一个 Rust 解析器", Some(&routing(Some("antigravity"))));
        assert_eq!(nodes.first().map(|x| x.as_str()), Some("antigravity"));
        assert!(advice.contains("额度路由优先"));
        assert!(nodes.contains(&"deepseek-v4-1-flash".to_string()), "其余可用节点保留为后备");
    }

    #[test]
    fn unknown_or_none_routing_does_not_change_base_suggestion() {
        let s = FusionSettings::default();
        let base = suggest_nodes(&s, "简短总结一下这段话");
        let (nodes, advice) = suggest_nodes_with_routing(&s, "简短总结一下这段话", Some(&routing(None)));
        assert_eq!(nodes, base);
        assert!(advice.contains("未确认") == false && advice.contains("Gemini"));
        let (nodes2, _) = suggest_nodes_with_routing(&s, "简短总结一下这段话", None);
        assert_eq!(nodes2, base);
        let _ = std::mem::size_of::<AccountReport>();
    }
}
