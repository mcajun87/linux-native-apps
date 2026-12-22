//! 豆包工作协议（按 Jensen0925/dsh-doubao-dock MIT 语义移植到纯 Rust）：
//! 模型目录、额度、签到、工作模式请求体、SSE 帧解析、思考/正文收集、风控错误分类。
use super::store::{DockAccount, ModelInfo, QuotaWindow, ReasoningLevel, DAILY_CHECKIN_GROUP, DEFAULT_BOT_ID, DEFAULT_CONTEXT_WINDOW};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, HashMap, HashSet};

pub const PATHS: &[(&str, &str)] = &[
    ("chat", "/chat/completion"),
    ("identity", "/passport/account/info/v2/"),
    ("models", "/alice/slot/action_bar_v3/brief_list"),
    ("quota", "/alice/commerce/sale/subscription/quota/summary/"),
    ("campaign", "/alice/ug/campaign/v3/detail/"),
    ("checkin", "/alice/ug/campaign/landing/checkin"),
    ("projectList", "/im/project/list"),
    ("projectCreate", "/im/project/create"),
    ("breakStream", "/im/message/break_stream_msg"),
];

pub fn path(name: &str) -> &'static str {
    PATHS.iter().find(|(k, _)| *k == name).map(|(_, v)| *v).unwrap_or("")
}

fn rec(v: &Value) -> Option<&Map<String, Value>> { v.as_object() }
fn s<'a>(v: &'a Value, k: &str) -> Option<&'a str> { v.get(k).and_then(|x| x.as_str()).filter(|x| !x.is_empty()) }
fn num(v: &Value) -> Option<f64> {
    match v {
        Value::Number(n) => n.as_f64().filter(|x| x.is_finite() && *x >= 0.0),
        Value::String(t) => {
            let clean: String = t.chars().filter(|c| *c != ',').collect();
            if clean.is_empty() || !clean.chars().all(|c| c.is_ascii_digit() || c == '.') { return None; }
            clean.parse::<f64>().ok().filter(|x| x.is_finite() && *x >= 0.0)
        }
        _ => None,
    }
}
fn vnum(v: &Value) -> Option<i64> {
    match v {
        Value::Number(n) => n.as_i64().or_else(|| n.as_f64().map(|f| f as i64)),
        Value::String(t) => t.parse::<i64>().ok(),
        _ => None,
    }
}
fn menu_label(v: &Value, max: usize) -> Option<String> {
    let t = v.as_str()?.trim();
    if t.is_empty() || t.chars().count() > max || t.chars().any(|c| (c as u32) < 0x20 || ((c as u32) >= 0x7f && (c as u32) <= 0x9f)) { return None; }
    Some(t.to_string())
}

pub fn requires_subscription(name: &str) -> bool {
    let n = name.trim().to_lowercase().replace('\u{ff0e}', ".");
    (n.starts_with("豆包") || n.starts_with("doubao")) && n.contains("2.1") && n.ends_with("pro")
}

pub fn parse_models(payload: &Value) -> Vec<ModelInfo> {
    let mut rows = Vec::new();
    let mut seen = HashSet::new();
    let entries = payload.pointer("/data/entry_list").and_then(|x| x.as_array()).cloned().unwrap_or_default();
    for raw_entry in entries {
        let active = raw_entry.get("active_switch_conf");
        let menu = active.and_then(|x| x.get("menu_conf_v2"));
        let legacy = active.and_then(|x| x.get("menu_conf"));
        let items = menu.and_then(|m| m.pointer("/model_list/item_list")).and_then(|x| x.as_array())
            .or_else(|| legacy.and_then(|x| x.get("item_list")).and_then(|x| x.as_array()));
        let Some(items) = items else { continue };
        for item in items {
            let Some(id) = s(item, "model_item_key") else { continue };
            if id.is_empty() || id.len() > 200 { continue; }
            if !id.chars().next().map(|c| c.is_ascii_alphanumeric()).unwrap_or(false) { continue; }
            if !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') { continue; }
            let Some(name_v) = item.get("name").and_then(|x| menu_label(x, 100)) else { continue };
            let name = name_v;
            let dm = item.get("default_mode");
            let dm3 = dm.and_then(vnum) == Some(3) || dm.and_then(|x| x.as_str()) == Some("3");
            if !dm3 && !name.starts_with("工作任务") { continue; }
            if id == "4" || name.contains("即将下线") || name.contains("已下线") { continue; }
            if !seen.insert(id.to_string()) { continue; }
            let mut levels: Vec<ReasoningLevel> = Vec::new();
            if let Some(opts) = item.pointer("/reasoning_effort_config/option_list").and_then(|x| x.as_array()) {
                for opt in opts {
                    let Some(level) = opt.get("level").and_then(num).map(|f| f as i64) else { continue };
                    let Some(label) = opt.get("name").and_then(|x| menu_label(x, 40)) else { continue };
                    if levels.iter().any(|l| l.level == level) { continue; }
                    levels.push(ReasoningLevel { id: level.to_string(), name: label, level });
                }
            }
            let mut badge_parts: Vec<String> = Vec::new();
            if let Some(tags) = item.get("tag_list").and_then(|x| x.as_array()) {
                for tag in tags {
                    if let Some(label) = tag.get("text").and_then(|x| menu_label(x, 100)) {
                        if badge_parts.contains(&label) { continue; }
                        let next = if badge_parts.is_empty() { label.clone() } else { format!("{} · {}", badge_parts.join(" · "), label) };
                        if next.chars().count() <= 100 { badge_parts.push(label); }
                    }
                }
            }
            let reasoning = !levels.is_empty();
            let sub = requires_subscription(&name);
            rows.push(ModelInfo {
                id: id.to_string(), name, model_item_key: id.to_string(), badge: badge_parts.join(" · "),
                subscription_required: sub, reasoning_levels: levels.clone(), default_effort: levels.last().map(|l| l.id.clone()).unwrap_or_default(),
                enabled: false, images: false, reasoning, thinking: if reasoning { "enabled".into() } else { "disabled".into() },
                context_window: DEFAULT_CONTEXT_WINDOW, max_tokens: 8192,
            });
        }
    }
    if rows.iter().any(|m| sub_is_image_gen(m)) {
        rows.push(ModelInfo {
            id: "image-gen".into(), name: "豆包 生图（Seedream）".into(), model_item_key: "image-gen".into(),
            badge: "Seedream".into(), subscription_required: false, reasoning_levels: vec![], default_effort: String::new(),
            enabled: false, images: false, reasoning: false, thinking: "disabled".into(),
            context_window: DEFAULT_CONTEXT_WINDOW, max_tokens: 8192,
        });
    }
    rows
}

fn sub_is_image_gen(m: &ModelInfo) -> bool {
    // 目录里出现 Seedream/生图 模型时提供 image-gen 别名（与上游保持一致）
    m.name.contains("Seedream") || m.name.contains("Seedream") || m.name.contains("生图")
}

pub fn default_models_fallback() -> Vec<ModelInfo> {
    vec![
        ModelInfo { id: "seed-2.0-fast".into(), name: "Doubao-Seed-2.0-Fast".into(), model_item_key: "seed-2.0-fast".into(),
            badge: "".into(), subscription_required: false, reasoning_levels: vec![],
            default_effort: String::new(), enabled: false, images: false, reasoning: false, thinking: "disabled".into(),
            context_window: DEFAULT_CONTEXT_WINDOW, max_tokens: 8192 },
    ]
}

pub fn parse_quota(payload: &Value) -> Result<(Option<f64>, Option<f64>, String, Vec<QuotaWindow>), String> {
    let data = payload.get("data").and_then(rec).ok_or("额度响应缺少数据。")?;
    let now_ms = chrono::Utc::now().timestamp_millis() as f64;
    let mut windows = Vec::new();
    let mut available: Option<f64> = None;
    let mut expiring: Option<f64> = None;
    for section_key in ["window_limit_section", "enterprise_window_limit_section", "incentive_quota_section"] {
        let Some(section) = data.get(section_key).and_then(rec) else { continue };
        let groups = section.get("window_limit_groups").and_then(|x| x.as_array()).cloned().unwrap_or_default();
        for raw_group in groups {
            let Some(group) = raw_group.as_object() else { continue };
            let group_name = group.get("feature_group_name").and_then(|x| menu_label(x, 200));
            let Some(limits) = group.get("window_limits").and_then(|x| x.as_array()) else { continue };
            for raw_window in limits {
                let Some(limit) = raw_window.as_object() else { continue };
                let ty = limit.get("window_type").and_then(num).map(|f| f as i64);
                let name = group_name.clone().unwrap_or_else(|| match ty {
                    Some(1) => "5 小时额度".into(), Some(2) => "每周额度".into(), Some(3) => "活动赠送额度".into(),
                    Some(4) => "套餐积分".into(), _ => "可用额度".into(),
                });
                let total = limit.get("total_amount").and_then(num);
                let used = limit.get("used_amount").and_then(num);
                let percent = limit.get("used_percent").and_then(num);
                let end = limit.get("end_time").and_then(num);
                let actual = total.is_some() && used.is_some();
                let remaining = if actual { Some((total.unwrap() - used.unwrap()).max(0.0)) } else { percent.map(|p| (100.0 - p.min(100.0)).max(0.0)) };
                if actual && (ty == Some(3) || ty == Some(4)) {
                    let rem = remaining.unwrap_or(0.0);
                    available = Some(available.unwrap_or(0.0) + rem);
                }
                if section_key == "incentive_quota_section" && ty == Some(3) && actual {
                    if let Some(end_v) = end {
                        let end_ms = if end_v < 1e12 { end_v * 1000.0 } else { end_v };
                        if end_ms > now_ms && end_ms <= now_ms + 7.0 * 86400.0 * 1000.0 {
                            expiring = Some(expiring.unwrap_or(0.0) + remaining.unwrap_or(0.0));
                        }
                    }
                }
                let reset_at = match end {
                    Some(e) if e > 0.0 => {
                        let ms = if e < 1e12 { e * 1000.0 } else { e };
                        if ms <= 8.64e15 {
                            use chrono::TimeZone;
                            chrono::Local.timestamp_millis_opt(ms as i64).single().map(|d| d.to_rfc3339()).unwrap_or_default()
                        } else { String::new() }
                    }
                    _ => String::new(),
                };
                windows.push(QuotaWindow {
                    name,
                    total: if actual { total } else if percent.is_some() { Some(100.0) } else { None },
                    used: if actual { used } else { percent.map(|p| p.min(100.0)) },
                    remaining,
                    unit: if actual { "积分".into() } else if percent.is_some() { "%".into() } else { String::new() },
                    reset_at,
                });
            }
        }
    }
    let sub = payload.pointer("/data/current_subscription/display");
    let plan = sub.and_then(|x| x.get("short_name")).and_then(|x| menu_label(x, 200))
        .or_else(|| sub.and_then(|x| x.get("product_name")).and_then(|x| menu_label(x, 200)))
        .unwrap_or_default();
    Ok((available, expiring, plan, windows))
}

pub fn parse_daily_checkin(payload: &Value) -> Result<Option<(String, bool, Option<f64>, bool)>, String> {
    let data = payload.get("data").and_then(rec).ok_or("豆包签到活动响应缺少有效任务列表。")?;
    let tasks = data.get("tasks").and_then(|x| x.as_array()).ok_or("豆包签到活动响应缺少有效任务列表。")?;
    if tasks.iter().any(|t| t.as_object().is_none()) { return Err("豆包签到活动响应缺少有效任务列表。".into()); }
    let group = data.get("campaign_group_code").and_then(|x| x.as_str()).or_else(|| data.get("campaign_code").and_then(|x| x.as_str())).unwrap_or("");
    if group != DAILY_CHECKIN_GROUP { return Err("豆包签到活动响应未确认当前活动。".into()); }
    let task = tasks.iter().find(|t| t.get("campaign_code").and_then(|x| x.as_str()) == Some("daily_signin") || t.get("task_kind").and_then(|x| x.as_str()) == Some("daily_signin"));
    let Some(task) = task else { return Ok(None) };
    let scene = task.get("campaign_group_code").and_then(|x| x.as_str()).unwrap_or(group).to_string();
    if scene != group { return Err("豆包签到任务状态尚未确认。".into()); }
    let daily = task.get("daily_checkin").and_then(rec).ok_or("豆包签到任务状态尚未确认。")?;
    let checked = daily.get("checked_in_today").and_then(|x| x.as_bool()).ok_or("豆包签到任务状态尚未确认。")?;
    let reward = daily.get("reward").and_then(|x| x.get("reward_amount")).and_then(num);
    let failed = daily.get("reward_status").and_then(vnum) == Some(4);
    Ok(Some((scene, checked, reward, failed)))
}

pub fn parse_checkin_result(payload: &Value) -> Result<(String, Option<f64>), String> {
    let data = payload.get("data").and_then(rec).ok_or("豆包未确认签到完成。")?;
    if data.get("checked_in").and_then(|x| x.as_bool()) != Some(true) { return Err("豆包未确认签到完成。".into()); }
    if data.get("reward_status").and_then(vnum) == Some(4) { return Err("豆包已记录签到，但签到奖励发放失败。".into()); }
    let reward = data.get("reward_amount").and_then(num);
    let status = if data.get("idempotent").and_then(|x| x.as_bool()) == Some(true) { "already" } else { "success" };
    Ok((status.into(), reward))
}

pub struct WbConv { pub conv_id: String, pub section_id: String, pub msg_index: Option<i64> }

pub struct WorkBodyOpts<'a> {
    pub model: &'a ModelInfo,
    pub effort: String,
    pub thinking_enabled: bool,
    pub conversation: Option<WbConv>,
}

pub fn build_work_body(prompt: &str, opts: &WorkBodyOpts) -> Value {
    let model = opts.model;
    let conv = &opts.conversation;
    let local_id = super::store::new_id("lm");
    let msg_id = super::store::new_id("blk");
    let effort: i64 = opts.effort.parse().unwrap_or_else(|_| {
        match opts.effort.as_str() { "low" => 3, "medium" | "mid" => 4, "high" => 5, "xhigh" => 6, "max" => 7, _ => model.reasoning_levels.last().map(|l| l.level).unwrap_or(5) }
    });
    let thinking = if opts.thinking_enabled && model.reasoning { 10001 } else { 0 };
    let init_ext = json!({"model_item_key": model.model_item_key, "reasoning_effort": effort.to_string(), "mode_id": "3"});
    let mut option = Map::new();
    option.insert("send_message_scene".into(), json!(""));
    option.insert("create_time_ms".into(), json!(chrono::Utc::now().timestamp_millis()));
    option.insert("collect_id".into(), json!(""));
    option.insert("is_audio".into(), json!(false));
    option.insert("answer_with_suggest".into(), json!(false));
    option.insert("agent_mode".into(), json!(1));
    option.insert("tts_switch".into(), json!(false));
    option.insert("need_deep_think".into(), json!(thinking));
    option.insert("from_suggest".into(), json!(false));
    option.insert("is_regen".into(), json!(false));
    option.insert("is_replace".into(), json!(false));
    option.insert("is_from_click_option".into(), json!(false));
    option.insert("is_from_click_softlink".into(), json!(false));
    option.insert("disable_sse_cache".into(), json!(false));
    option.insert("is_select_text".into(), json!(false));
    option.insert("resend_for_regen".into(), json!(false));
    option.insert("scene_type".into(), json!(0));
    option.insert("unique_key".into(), json!(super::store::new_id("uk")));
    option.insert("start_seq".into(), json!(0));
    option.insert("need_create_conversation".into(), json!(conv.is_none()));
    if conv.is_none() {
        option.insert("conversation_init_option".into(), json!({"need_ack_conversation": true}));
        option.insert("conversation_mode".into(), json!(2));
        option.insert("conversation_init_ext".into(), init_ext);
    }
    option.insert("regen_query_id".into(), json!([]));
    option.insert("edit_query_id".into(), json!([]));
    option.insert("regen_instruction".into(), json!(""));
    option.insert("no_replace_for_regen".into(), json!(false));
    option.insert("message_from".into(), json!(0));
    option.insert("shared_app_name".into(), json!(""));
    option.insert("shared_app_id".into(), json!(""));
    option.insert("sse_recv_event_options".into(), json!({"support_chunk_delta": true}));
    option.insert("support_lazy_fetch_stream".into(), json!(false));
    option.insert("is_ai_playground".into(), json!(false));
    option.insert("is_old_user".into(), json!(true));
    option.insert("conversation_mode".into(), json!(2));
    option.insert("recovery_option".into(), json!({"is_recovery": false, "req_create_time_sec": chrono::Utc::now().timestamp(), "append_sse_event_scene": 0}));
    option.insert("message_storage_type".into(), json!(0));
    option.insert("related_deleted_message_ids".into(), json!({}));
    option.insert("connector_info_list".into(), json!([]));
    let mut model_extra = Map::new();
    model_extra.insert("input_token_limit".into(), json!("256k"));
    if model.model_item_key == "seed-lite-7b" {
        let se = match effort { 3 => "low", 4 => "mid", 5 => "high", _ => "high" };
        model_extra.insert("reasoning_effort".into(), json!(se));
    }
    option.insert("model_config".into(), json!({
        "model_item_key": model.model_item_key, "reasoning_effort": effort,
        "model_extra_params": Value::Object(model_extra)
    }));
    option.insert("aggregate_params".into(), json!({
        "mention_skill_list": "[]", "mention_plugin_list": "[]", "mention_ext": "[{}]", "conversation_mode": "2",
        "mode_id": "3", "model_item_key": model.model_item_key, "agent_mode": "1", "reasoning_effort": effort.to_string(), "provider_id": ""
    }));

    let mut client_meta = Map::new();
    if conv.is_none() { client_meta.insert("local_conversation_id".into(), json!(format!("local_{}", super::store::new_id("c")))); }
    client_meta.insert("conversation_id".into(), json!(conv.as_ref().map(|c| c.conv_id.clone()).unwrap_or_default()));
    client_meta.insert("bot_id".into(), json!(DEFAULT_BOT_ID));
    client_meta.insert("last_section_id".into(), json!(conv.as_ref().map(|c| c.section_id.clone()).unwrap_or_default()));
    client_meta.insert("last_message_index".into(), json!(conv.as_ref().and_then(|c| c.msg_index)));
    client_meta.insert("local_permissions".into(), json!([]));

    let mut ext = Map::new();
    ext.insert("agent_mode".into(), json!("1"));
    ext.insert("use_deep_think".into(), json!(thinking.to_string()));
    ext.insert("sub_conv_firstmet_type".into(), json!("1"));
    ext.insert("collection_id".into(), json!(""));
    ext.insert("is_finish".into(), json!("1"));
    if conv.is_none() { ext.insert("conversation_init_option".into(), json!("{\"need_ack_conversation\":true}")); }
    ext.insert("commerce_credit_config_enable".into(), json!("0"));

    json!({
        "messages": [{
            "local_message_id": local_id, "message_status": 0,
            "content_block": [{
                "block_type": 10000, "block_id": msg_id, "parent_id": "", "meta_info": [], "append_fields": [],
                "content": { "text_block": { "text": prompt, "icon_url": "", "icon_url_dark": "", "summary": "" }, "pc_event_block": "" }
            }]
        }],
        "option": Value::Object(option),
        "client_meta": Value::Object(client_meta),
        "user_context": [],
        "ext": Value::Object(ext),
    })
}

#[derive(Clone, Debug, Default)]
pub struct DockFrame { pub id: String, pub event: String, pub data: String }

pub struct FrameParser {
    buf: String,
    max_chars: usize,
}

impl FrameParser {
    pub fn new(max_chars: usize) -> Self { FrameParser { buf: String::new(), max_chars } }
    pub fn rest(&self) -> &str { &self.buf }

    pub fn push(&mut self, chunk: &str, _final: bool) -> Vec<DockFrame> {
        self.buf.push_str(chunk);
        let mut frames = Vec::new();
        loop {
            let sep = find_sep(&self.buf);
            let Some((idx, sep_len)) = sep else { break };
            let block: String = self.buf[..idx].to_string();
            self.buf.drain(..idx + sep_len);
            if block.chars().count() > self.max_chars { continue; }
            if let Some(f) = parse_frame(&block) { frames.push(f); }
        }
        frames
    }
}

fn find_sep(s: &str) -> Option<(usize, usize)> {
    let bytes = s.as_bytes();
    let mut i = 0;
    while i + 1 < bytes.len() {
        if bytes[i] == b'\n' && bytes[i + 1] == b'\n' { return Some((i, 2)); }
        if i + 3 < bytes.len() && bytes[i] == b'\r' && bytes[i + 1] == b'\n' && bytes[i + 2] == b'\r' && bytes[i + 3] == b'\n' { return Some((i, 4)); }
        i += 1;
    }
    None
}

fn parse_frame(block: &str) -> Option<DockFrame> {
    let mut f = DockFrame::default();
    let mut data: Vec<&str> = Vec::new();
    for line in block.split('\n') {
        let line = line.strip_suffix('\r').unwrap_or(line);
        if line.is_empty() || line.starts_with(':') { continue; }
        let (field, value) = match line.find(':') {
            Some(i) => (&line[..i], line[i + 1..].strip_prefix(' ').unwrap_or(&line[i + 1..])),
            None => (line, ""),
        };
        match field {
            "event" => f.event = value.to_string(),
            "id" => f.id = value.to_string(),
            "data" => data.push(value),
            _ => {}
        }
    }
    f.data = data.join("\n");
    if f.event.is_empty() && f.data.is_empty() { None } else { Some(f) }
}

#[derive(Default)]
struct ThinkingRoot { closed: bool }

#[derive(Default)]
pub struct BlockState {
    thinking_roots: HashMap<String, ThinkingRoot>,
    active: Option<String>, // text | reasoning
    active_thinking: Option<String>,
    titles: HashSet<String>,
    titles_by_block: HashMap<String, String>,
    suppressed_summary: HashMap<String, String>,
    summary_emitted: HashSet<String>,
    text_by_block: HashMap<String, String>,
}

const PLACEHOLDER: &[&str] = &["正在思考", "正在思考中", "思考中", "深度思考", "深度思考中", "思考完成", "正在生成图片", "正在生图", "已完成图片生成", "已完成生图", "thinking", "thought"];

fn is_placeholder(t: &str) -> bool {
    let l = t.trim().trim_end_matches(|c| c == '.' || c == '。' || c == '…').to_lowercase();
    if PLACEHOLDER.contains(&l.as_str()) { return true; }
    if l.starts_with("已思考") || l.starts_with("已完成思考") || l.starts_with("已完成深度思考") || l.starts_with("已深度思考") { return true; }
    false
}

fn record<'a>(v: Option<&'a Value>) -> Option<&'a Map<String, Value>> { v.and_then(|x| x.as_object()) }
fn st(v: Option<&Value>, k: &str) -> Option<String> { v.and_then(|x| x.as_str()).filter(|x| !x.is_empty()).map(|x| x.to_string()) }

impl BlockState {
    fn block_text(&mut self, value: &str, id: Option<&str>, channel: &str, field: &str) -> String {
        let Some(id) = id else { return value.to_string() };
        let key = format!("{}\u{1}{}\u{1}{}", id, channel, field);
        let prior = self.text_by_block.get(&key).cloned().unwrap_or_default();
        self.text_by_block.insert(key, format!("{}{}", prior, value));
        value.to_string()
    }
}

pub fn collect_text(node: &Value, state: &mut BlockState) -> (String, String) {
    let mut text = String::new();
    let mut reasoning = String::new();
    collect_text_inner(node, state, 0, &mut text, &mut reasoning);
    (text, reasoning)
}

fn collect_text_inner(node: &Value, state: &mut BlockState, depth: usize, text: &mut String, reasoning: &mut String) {
    if depth > 40 { return; }
    if let Some(arr) = node.as_array() {
        for v in arr { collect_text_inner(v, state, depth + 1, text, reasoning); }
        return;
    }
    let Some(item) = node.as_object() else { return };
    if let Some(bt) = item.get("block_type").and_then(vnum) {
        let id = item.get("block_id").and_then(|x| x.as_str()).filter(|x| !x.is_empty()).map(|x| x.to_string());
        let parent = item.get("parent_id").and_then(|x| x.as_str()).filter(|x| !x.is_empty()).map(|x| x.to_string());
        let is_root = bt == 10040;
        let mut root_id: Option<String> = parent.as_ref().and_then(|p| if state.thinking_roots.contains_key(p) { Some(p.clone()) } else { None });
        if is_root {
            if let Some(idr) = &id {
                root_id = Some(idr.clone());
                let closed = item.get("is_finish").and_then(|x| x.as_bool()) == Some(true);
                state.thinking_roots.entry(idr.clone()).or_default().closed = closed;
            }
        }
        let thinking = is_root || root_id.is_some();
        if let (Some(idr), Some(rid)) = (&id, &root_id) { state.thinking_roots.insert(idr.clone(), ThinkingRoot { closed: state.thinking_roots.get(rid).map(|r| r.closed).unwrap_or(false) }); }
        let content = item.get("content").and_then(rec);
        let text_block = content.and_then(|c| c.get("text_block")).and_then(rec);
        let thinking_block = content.and_then(|c| c.get("thinking_block")).and_then(rec);
        let value = text_block.and_then(|tb| tb.get("text")).and_then(|x| x.as_str());
        let summary = text_block.and_then(|tb| tb.get("summary")).and_then(|x| x.as_str());
        if let Some(v) = value.filter(|v| !v.is_empty()) {
            let out = state.block_text(v, id.as_deref(), if thinking { "reasoning" } else { "text" }, "text");
            if thinking { reasoning.push_str(&out); } else { text.push_str(&out); }
        } else if thinking {
            if let Some(sm) = summary.filter(|sm| !is_placeholder(sm)) {
                let out = state.block_text(sm, id.as_deref(), "reasoning", "summary");
                let title = id.as_ref().and_then(|i| state.titles_by_block.get(i).cloned())
                    .or_else(|| parent.as_ref().and_then(|p| state.titles_by_block.get(p).cloned()))
                    .or_else(|| root_id.as_ref().and_then(|r| state.titles_by_block.get(r).cloned()));
                let normalized = sm.trim().to_string();
                let suppressed = id.as_ref().and_then(|i| state.suppressed_summary.get(i).cloned());
                let emitted = id.as_ref().map(|i| state.summary_emitted.contains(i)).unwrap_or(false);
                let finish = item.get("is_finish").and_then(|x| x.as_bool()) == Some(true);
                if id.is_some() && title.as_deref() == Some(normalized.as_str()) && (!emitted || finish) {
                    state.suppressed_summary.insert(id.clone().unwrap(), normalized.clone());
                } else if id.is_some() && !emitted && suppressed.as_deref() == Some(normalized.as_str()) {
                    // echo
                } else {
                    reasoning.push_str(&out);
                    if let Some(i) = &id { state.summary_emitted.insert(i.clone()); }
                }
                state.titles.insert(normalized);
            }
        }
        if thinking {
            if let Some(tb) = thinking_block {
                if tb.get("empty_disable_click").and_then(|x| x.as_bool()) != Some(true) {
                    let title = ["finish_title", "unfold_streaming_title", "streaming_title"].iter()
                        .filter_map(|k| tb.get(*k).and_then(|x| x.as_str()))
                        .map(|t| t.trim()).find(|t| !t.is_empty() && !is_placeholder(t));
                    if let Some(t) = title {
                        let t = t.to_string();
                        if let Some(i) = &id { state.titles_by_block.insert(i.clone(), t.clone()); }
                        if state.titles.insert(t.clone()) {
                            if !reasoning.is_empty() { reasoning.push_str("\n\n"); }
                            reasoning.push_str(&t); reasoning.push_str("\n\n");
                        }
                    }
                }
            }
        }
        if !thinking && text_block.is_some() {
            if let Some(i) = &id { state.thinking_roots.remove(i); }
            if id.is_some() { state.active_thinking = None; }
            state.active = Some("text".into());
        } else if is_root && item.get("is_finish").and_then(|x| x.as_bool()) == Some(true) && state.active.as_deref() == Some("reasoning") && state.active_thinking.as_deref() == root_id.as_deref() {
            state.active = None; state.active_thinking = None;
        } else if thinking && item.get("is_finish").and_then(|x| x.as_bool()) != Some(true) {
            if let Some(cur) = &state.active_thinking { if Some(cur) != root_id.as_ref() { if let Some(r) = state.thinking_roots.get_mut(cur) { r.closed = true; } } }
            state.active = Some("reasoning".into());
            state.active_thinking = root_id;
        }
        if let Some(c) = content {
            for (ck, cv) in c {
                if ck != "text_block" && ck != "thinking_block" { collect_text_inner(cv, state, depth + 1, text, reasoning); }
            }
        }
        for (k, v) in item {
            if k == "content" || k == "block_type" || k == "block_id" || k == "parent_id" || !v.is_object() && !v.is_array() { continue; }
            collect_text_inner(v, state, depth + 1, text, reasoning);
        }
    } else if let Some(txt) = item.get("text").and_then(|x| x.as_str()) {
        if item.contains_key("content_block") || item.contains_key("message") { return; }
        let id = item.get("id").and_then(|x| x.as_str()).map(|x| x.to_string());
        let thinking = id.as_ref().map(|i| state.thinking_roots.contains_key(i)).unwrap_or(state.active.as_deref() == Some("reasoning"));
        if let Some(i) = &id { if !thinking { state.active = Some("text".into()); state.active_thinking = None; let _ = i; } }
        let out = state.block_text(txt, id.as_deref(), if thinking { "reasoning" } else { "text" }, "text");
        if thinking { reasoning.push_str(&out); } else { text.push_str(&out); }
    } else {
        for v in item.values() { if v.is_object() || v.is_array() { collect_text_inner(v, state, depth + 1, text, reasoning); } }
    }
}

pub fn content_blocks(content: &Value) -> Value {
    if let Some(newer) = content.get("content_blocks_v2").and_then(|x| x.as_array()) {
        if !newer.is_empty() { return Value::Array(newer.clone()); }
    }
    content.get("content_block").cloned().or_else(|| content.get("content_blocks_v2").cloned()).unwrap_or(Value::Null)
}

pub fn chunk_content(payload: &Value) -> Value {
    if let Some(ops) = payload.get("patch_op").and_then(|x| x.as_array()) {
        let mut blocks: Vec<Value> = Vec::new();
        for op in ops {
            let patch = op.get("patch_value").and_then(rec);
            let Some(patch) = patch else { blocks.push(op.clone()); continue };
            if patch.contains_key("content_block") || patch.contains_key("content_blocks_v2") {
                let selected = content_blocks(&Value::Object(patch.clone()));
                if let Some(arr) = selected.as_array() { blocks.extend(arr.clone()); } else if !selected.is_null() { blocks.push(selected); }
            } else {
                blocks.push(Value::Object(patch.clone()));
            }
        }
        return Value::Array(blocks);
    }
    let cb = content_blocks(payload);
    if !cb.is_null() { cb } else { payload.clone() }
}

#[derive(Clone, Debug, Default)]
pub struct FrameOut {
    pub text: String,
    pub reasoning: String,
    pub conversation_id: String,
    pub section_id: String,
    pub message_index: Option<i64>,
    pub ended: bool,
    pub ack: bool,
    pub error: Option<DockError>,
}

#[derive(Clone, Debug)]
pub struct DockError { pub code: String, pub message: String, pub status: u16, pub upstream_code: Option<i64> }

impl DockError {
    pub fn new(code: &str, msg: &str, status: u16) -> Self { DockError { code: code.into(), message: msg.into(), status, upstream_code: None } }
    pub fn suggestion(&self) -> &'static str {
        match self.code.as_str() {
            "BRIDGE_UNAVAILABLE" | "BRIDGE_ACCOUNT_MISMATCH" | "BRIDGE_IDENTITY_UNCONFIRMED" => "打开启用调试端口的豆包官方客户端（默认 9222）并登录与所选账号相同的账号；或在设置中切换直连兼容模式。",
            "RISK_CHALLENGE" | "REQUEST_RESTRICTED" => "到豆包官方页面手动完成验证并确认登录态后重试；不要频繁重放。",
            "REQUEST_RATE_LIMITED" => "稍等片刻再试；同一账号已进入 10/30/120 秒递进冷却。",
            "AUTH" => "重新登录该账号（浏览器登录并同步工作模式身份）。",
            "QUOTA_EXHAUSTED" => "检查账号积分/套餐；等待额度窗口重置或切换账号。",
            "CONTENT_REFUSED" => "调整提示词或输入内容后重试。",
            "TIMEOUT" => "稍后重试，或在设置中增大首段/空闲/总超时。",
            "STREAM_CLOSED" | "INVALID_RESPONSE" => "网络或上游异常，稍后重试。",
            _ => "查看活动记录详情并重试。",
        }
    }
}

pub fn classify_risk(payload: &Value, upstream: Option<i64>) -> Option<DockError> {
    fn code_of(v: &Value) -> Option<i64> {
        match v {
            Value::Number(n) => n.as_i64().filter(|x| *x > 0),
            Value::String(t) if t.chars().all(|c| c.is_ascii_digit()) => t.parse::<i64>().ok().filter(|x| *x > 0),
            _ => None,
        }
    }
    let mut codes = Vec::new();
    if let Some(c) = upstream { codes.push(c); }
    let mut restricted = upstream == Some(710022004);
    let mut challenge = false;
    let mut rate = false;
    let mut queue: Vec<&Value> = vec![payload];
    let mut seen = 0;
    while let Some(v) = queue.pop() {
        seen += 1;
        if seen > 32 { break; }
        let Some(o) = v.as_object() else { continue };
        for f in ["code", "error_code", "status_code"] {
            if let Some(c) = o.get(f).and_then(code_of) { codes.push(c); if c == 710022004 { restricted = true; } }
        }
        let decisions = [o.get("extra").and_then(|e| e.get("decision")), o.get("decision")];
        for d in decisions.into_iter().flatten() {
            let parsed: Option<Value> = match d {
                Value::String(t) if t.len() <= 16384 => serde_json::from_str(t).ok(),
                Value::Object(_) => Some(d.clone()),
                _ => None,
            };
            if let Some(p) = parsed {
                if p.get("type").and_then(|x| x.as_str()) == Some("verify") {
                    let sub = p.get("subtype").and_then(|x| x.as_str()).unwrap_or("");
                    let l = sub.to_lowercase();
                    if l.contains("rate") || l.contains("limit") || l.contains("frequency") || l.contains("speed") { rate = true; } else { challenge = true; }
                }
            }
        }
        for f in ["error", "error_detail", "error_details"] {
            if let Some(c) = o.get(f) { if c.is_object() { queue.push(c); } }
        }
    }
    let code = if challenge { "RISK_CHALLENGE" } else if rate { "REQUEST_RATE_LIMITED" } else if restricted { "REQUEST_RESTRICTED" } else { return None };
    let msg = match code {
        "RISK_CHALLENGE" => "豆包未接受本次请求的安全校验。官方客户端正常时，请核对请求环境；仅在官方页面实际出现验证时手动完成。",
        "REQUEST_RATE_LIMITED" => "豆包暂时限制了本次请求频率，请降低并发并稍后重试；如官网页面出现验证，请手动完成。",
        _ => "豆包暂时限制了本次请求，具体原因尚未确认。请先检查豆包官方页面状态；若出现人机验证，请手动完成后再试。",
    };
    let mut e = DockError::new(code, msg, 429);
    e.upstream_code = codes.first().copied();
    Some(e)
}

pub fn map_upstream_error(status: u16, payload: &Value, fallback: &str) -> DockError {
    let code = payload.get("code").or_else(|| payload.get("error_code")).or_else(|| payload.get("status_code")).and_then(vnum);
    let msg = payload.get("message").or_else(|| payload.get("msg")).or_else(|| payload.get("error_msg")).and_then(|x| x.as_str()).unwrap_or(fallback);
    if let Some(r) = classify_risk(payload, code) { return r; }
    match code {
        Some(710012001) => { let mut e = DockError::new("AUTH", "豆包登录态已失效，请重新登录。", 401); e.upstream_code = code; return e; }
        Some(710010702) => { let mut e = DockError::new("TASK_RUNTIME_UNAVAILABLE", "豆包工作服务未能完成本轮操作，请稍后重试。", 502); e.upstream_code = code; return e; }
        Some(710020202) => { let mut e = DockError::new("INVALID_PARAM", "豆包拒绝了本轮请求参数（上游错误码 710020202），可新开会话或缩短内容后重试。", 400); e.upstream_code = code; return e; }
        _ => {}
    }
    if msg.contains("涉嫌违反") || msg.contains("内容审核") || msg.contains("使用规范") {
        let mut e = DockError::new("CONTENT_REFUSED", "豆包内容审核拦截了本轮请求。", 422); e.upstream_code = code; return e;
    }
    if msg.contains("额度") || msg.contains("积分不足") {
        let mut e = DockError::new("QUOTA_EXHAUSTED", "豆包工作账号额度不足，请检查该账号积分。", 429); e.upstream_code = code; return e;
    }
    let mut e = DockError::new(if status == 429 { "REQUEST_RATE_LIMITED" } else { "UPSTREAM_ERROR" }, &format!("豆包拒绝了本轮请求（{}）。请核对模型及请求参数。", code.map(|c| c.to_string()).unwrap_or_else(|| status.to_string())), if status == 0 { 502 } else { status });
    e.upstream_code = code;
    e
}

pub fn handle_frame(frame: &DockFrame, state: &mut BlockState) -> FrameOut {
    let value: Value = serde_json::from_str(&frame.data).unwrap_or(Value::Null);
    let mut out = FrameOut::default();
    // conversation metadata
    for row in [value.get("ack_client_meta"), value.get("message"), value.get("meta")].into_iter().flatten() {
        if let Some(id) = row.get("conversation_id").and_then(|x| x.as_str()) {
            if !id.is_empty() && id != "0" { if out.conversation_id.is_empty() || out.conversation_id != id { out.conversation_id = id.to_string(); out.section_id.clear(); out.message_index = None; } }
        }
        if !out.conversation_id.is_empty() {
            if let Some(sec) = row.get("section_id").and_then(|x| x.as_str()) { if !sec.is_empty() { out.section_id = sec.to_string(); } }
            if let Some(idx) = row.get("index_in_conv").and_then(vnum) { out.message_index = Some(idx); }
        }
    }
    match frame.event.as_str() {
        "SSE_ACK" => {
            out.ack = true;
            if let Some(q) = value.get("query_list").and_then(|x| x.as_array()).and_then(|a| a.first()) {
                if let Some(id) = q.get("question_id").and_then(|x| x.as_str()) { let _ = id; }
            }
        }
        "SSE_REPLY_END" => {
            if value.get("end_type").and_then(vnum) == Some(3) { out.ended = true; }
        }
        "STREAM_ERROR" => {
            let code = value.get("error_code").or_else(|| value.get("code"));
            let payload = json!({"code": code, "message": value.get("error_msg").or_else(|| value.get("msg")).or_else(|| value.get("message"))});
            out.error = Some(map_upstream_error(200, &payload, "豆包流式返回错误"));
        }
        "STREAM_MSG_NOTIFY" => {
            let content = value.get("content").cloned().unwrap_or(Value::Null);
            let blocks = content_blocks(&content);
            let (t, r) = collect_text(&blocks, state);
            out.text = t; out.reasoning = r;
        }
        "STREAM_CHUNK" | "CHUNK_DELTA" => {
            let content = if frame.event == "STREAM_CHUNK" { chunk_content(&value) } else { value.clone() };
            let (t, r) = collect_text(&content, state);
            out.text = t; out.reasoning = r;
        }
        _ => {}
    }
    out
}

pub fn sanitize_query(raw: &str) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for pair in raw.split('&') {
        let Some((k, v)) = pair.split_once('=') else { continue };
        let key = k.trim();
        let val = v.trim();
        if key.is_empty() || val.is_empty() || key.len() > 80 || val.len() > 1024 { continue; }
        if !key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') { continue; }
        let lk = key.to_lowercase();
        if lk == "mstoken" || lk == "ms_token" || lk == "x-tt-token" || lk == "web_tab_id" || lk == "fp" || lk == "web_id" || lk == "tea_uuid"
            || lk.contains("token") || lk.contains("secret") || lk.contains("password") || lk.contains("cookie")
            || lk.contains("authorization") || lk.contains("api_key") || lk.contains("apikey") || lk.contains("sessionid") { continue; }
        out.insert(key.to_string(), val.to_string());
    }
    out
}
