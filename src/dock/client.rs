//! 豆包驿站原生客户端：账号核验、模型目录、额度、签到、工作模型流式对话。
//! 传输优先级：签名桥（官方客户端页面内 fetch，带官方签名）→ 直连兼容模式（ureq + rustls）。
use super::bridge::{self, Bridge};
use super::protocol::{self, DockError, FrameParser, WbConv, WorkBodyOpts};
use super::store::{self, DockAccount, DockHandle, ModelInfo, DEFAULT_BASE_URL};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::io::Read;
use std::time::{Duration, Instant};

pub const DEFAULT_UA: &str = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";
const MAX_FRAME_CHARS: usize = 8 * 1024 * 1024;

fn base_url(handle: &DockHandle) -> String {
    let s = handle.data.lock().unwrap().settings.base_url.trim().trim_end_matches('/').to_string();
    if s.is_empty() { DEFAULT_BASE_URL.into() } else { s }
}

fn cookie_value(acc: &DockAccount, name: &str) -> Option<String> {
    for pair in acc.cookie.split(';') {
        if let Some((k, v)) = pair.trim().split_once('=') {
            if k.trim() == name { return Some(v.trim().to_string()); }
        }
    }
    None
}

fn build_url(handle: &DockHandle, acc: &DockAccount, p: &str, extra: &[(&str, &str)]) -> String {
    let base = base_url(handle);
    let mut query = acc.query.clone();
    query.insert("web_tab_id".into(), store::new_id("wt"));
    if let Some(ms) = cookie_value(acc, "msToken") { query.insert("msToken".into(), ms); }
    for (k, v) in extra { query.insert((*k).to_string(), (*v).to_string()); }
    let qs: Vec<String> = query.iter().map(|(k, v)| format!("{}={}", url_encode(k), url_encode(v))).collect();
    if qs.is_empty() { format!("{}{}", base, p) } else { format!("{}{}?{}", base, p, qs.join("&")) }
}

pub fn url_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

fn use_bridge(handle: &DockHandle) -> bool {
    let (mode, port) = { let d = handle.data.lock().unwrap(); (d.settings.bridge_mode.clone(), d.settings.bridge_port) };
    if mode == "direct" { return false; }
    if mode == "bridge" { return true; }
    bridge::diagnose(port, &base_url(handle)).state == "ready"
}

fn map_transport_err(e: ureq::Error, status: u16) -> DockError {
    if status == 0 {
        if let ureq::Error::StatusCode(c) = e { return DockError::new("TRANSPORT", &format!("豆包请求返回 HTTP {}", c), c); }
    }
    DockError::new("TRANSPORT", &format!("无法连接豆包：{}", e), 502)
}

/// 发起 JSON 请求（GET 当 body 为 None，POST JSON 否则）。自动处理业务错误码与风控封装。
pub fn json_request(handle: &DockHandle, acc: &DockAccount, p: &str, body: Option<&Value>, extra_query: &[(&str, &str)]) -> Result<Value, DockError> {
    let url = build_url(handle, acc, p, extra_query);
    if use_bridge(handle) {
        let port = handle.data.lock().unwrap().settings.bridge_port;
        let base = base_url(handle);
        let mut b = Bridge::connect(port, &base)?;
        let (status, text) = b.json_request(&url, body, &base, &acc.user_id)?;
        return parse_json_response(status, &text);
    }
    let mut agent_cfg = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(30)))
        .http_status_as_error(false);
    let tls_cfg = ureq::tls::TlsConfig::builder().root_certs(ureq::tls::RootCerts::PlatformVerifier).build();
    agent_cfg = agent_cfg.tls_config(tls_cfg);
    let agent: ureq::Agent = agent_cfg.build().into();
    let ua = if acc.user_agent.is_empty() { DEFAULT_UA } else { &acc.user_agent };
    let referer = if acc.referer.is_empty() { format!("{}/chat/", base_url(handle)) } else { acc.referer.clone() };
    let mut resp = match if let Some(b) = body {
        let mut req = agent.post(&url)
            .header("User-Agent", ua).header("Referer", &referer).header("Cookie", &acc.cookie)
            .header("Accept", "*/*").header("Accept-Language", "zh-CN,zh;q=0.9")
            .header("agw-js-conv", "str").header("x-flow-trace", format!("{}-01", store::new_id("ft")))
            .header("Content-Type", "application/json").header("Origin", &base_url(handle));
        if !acc.sec_chua.is_empty() { req = req.header("sec-ch-ua", &acc.sec_chua); }
        req.send_json(b.clone())
    } else {
        let req = agent.get(&url)
            .header("User-Agent", ua).header("Referer", &referer).header("Cookie", &acc.cookie)
            .header("Accept", "application/json").header("Accept-Language", "zh-CN,zh;q=0.9")
            .header("agw-js-conv", "str").header("x-flow-trace", format!("{}-01", store::new_id("ft")));
        let req = if !acc.sec_chua.is_empty() { req.header("sec-ch-ua", &acc.sec_chua) } else { req };
        req.call()
    } {
        Ok(r) => r,
        Err(e) => return Err(map_transport_err(e, 502)),
    };
    let status = resp.status().as_u16();
    let text = resp.body_mut().read_to_string().map_err(|e| DockError::new("TRANSPORT", &format!("读取豆包响应失败：{}", e), 502))?;
    parse_json_response(status, &text)
}

fn parse_json_response(status: u16, text: &str) -> Result<Value, DockError> {
    let v: Value = serde_json::from_str(text).map_err(|_| DockError::new("INVALID_RESPONSE", &format!("豆包返回了无效 JSON（HTTP {}）。", status), 502))?;
    if !v.is_object() { return Err(DockError::new("INVALID_RESPONSE", "豆包返回了无效响应。", 502)); }
    let code = v.get("code").or_else(|| v.get("error_code")).or_else(|| v.get("status_code")).and_then(|x| match x { Value::Number(n) => n.as_i64(), Value::String(s) => s.parse().ok(), _ => None });
    if let Some(r) = protocol::classify_risk(&v, code) { return Err(r); }
    if status >= 400 {
        return Err(protocol::map_upstream_error(status, &v, "豆包请求失败"));
    }
    if let Some(c) = code {
        if c != 0 && c != 200 { return Err(protocol::map_upstream_error(status, &v, "豆包拒绝了请求")); }
    }
    Ok(v)
}

fn check_cooldown(acc: &DockAccount) -> Result<(), DockError> {
    let now = store::now_secs();
    if acc.cooldown_until > now {
        let wait = acc.cooldown_until - now;
        return Err(DockError::new("REQUEST_COOLDOWN", &format!("该账号请求正在冷却，请至少等待 {} 秒后再手动尝试；本轮未发送模型请求。", wait), 429));
    }
    Ok(())
}

fn note_error(handle: &DockHandle, acc_id: &str, e: &DockError) {
    let _ = handle.update_account(acc_id, |a| {
        a.last_error = format!("[{}] {}", e.code, e.message);
        if e.code == "REQUEST_RATE_LIMITED" || e.code == "RISK_CHALLENGE" || e.code == "REQUEST_RESTRICTED" {
            a.cooldown_until = store::now_secs() + 10;
        }
        if e.code == "AUTH" { a.logged_in = false; }
    });
}

pub fn get_identity(handle: &DockHandle, acc: &DockAccount) -> Result<(String, String), DockError> {
    let v = json_request(handle, acc, protocol::path("identity"), None, &[("aid", "497858"), ("device_platform", "web")])?;
    let d = v.get("data").cloned().unwrap_or(Value::Null);
    let uid = d.get("user_id_str").or_else(|| d.get("user_id")).or_else(|| d.get("uid")).map(bridge::json_id_string).unwrap_or_default();
    let name = d.get("name").or_else(|| d.get("nickname")).or_else(|| d.get("screen_name")).and_then(|x| x.as_str()).unwrap_or("").to_string();
    if uid.is_empty() && name.is_empty() { return Err(DockError::new("AUTH", "豆包未认可当前登录会话，请重新登录。", 401)); }
    Ok((uid, name))
}

pub fn sync_models(handle: &DockHandle, acc: &DockAccount) -> Result<Vec<ModelInfo>, DockError> {
    let v = json_request(handle, acc, protocol::path("models"), Some(&json!({"language_code":"zh","bot_id": store::DEFAULT_BOT_ID})), &[])?;
    let mut models = protocol::parse_models(&v);
    if models.is_empty() { return Err(DockError::new("DISCOVERY_FAILED", "豆包暂未返回工作模型目录，请稍后刷新，或在豆包官方页面确认账号是否可使用工作模式。", 502)); }
    let mut d = handle.data.lock().unwrap();
    for m in models.iter_mut() {
        if let Some(old) = d.models.iter().find(|x| x.id == m.id) {
            m.enabled = old.enabled;
            m.images = old.images;
            m.reasoning = old.reasoning && !m.reasoning_levels.is_empty() || old.reasoning;
            m.thinking = old.thinking.clone();
            if m.default_effort.is_empty() { m.default_effort = old.default_effort.clone(); }
        }
    }
    d.models = models.clone();
    d.models_synced_at = store::now_secs();
    drop(d);
    handle.save_now();
    Ok(models)
}

pub fn refresh_quota(handle: &DockHandle, acc: &DockAccount) -> Result<(), DockError> {
    let v = json_request(handle, acc, protocol::path("quota"), Some(&json!({"product_line":"membership"})), &[])?;
    let (available, expiring, plan, windows) = protocol::parse_quota(&v).map_err(|e| DockError::new("INVALID_RESPONSE", &e, 502))?;
    handle.update_account(&acc.id, |a| {
        a.credits = available; a.expiring = expiring; a.plan_name = plan.clone(); a.windows = windows.clone();
        a.quota_updated_at = store::now_secs();
    }).map_err(|e| DockError::new("INTERNAL", &e, 500))?;
    Ok(())
}

/// 只读检查：身份 + 额度 + 今日签到状态。
pub fn check_account(handle: &DockHandle, acc_id: &str, with_checkin: bool) -> Result<DockAccount, DockError> {
    let acc = handle.account(acc_id).ok_or_else(|| DockError::new("ACCOUNT_NOT_FOUND", "账号不存在", 404))?;
    if acc.cookie.is_empty() { return Err(DockError::new("MISSING_CREDENTIAL", "缺少豆包登录会话，请先完成浏览器登录。", 401)); }
    let res = (|| -> Result<DockAccount, DockError> {
        let (uid, name) = get_identity(handle, &acc)?;
        let _ = handle.update_account(acc_id, |a| { if !uid.is_empty() { a.user_id = uid.clone(); } if !name.is_empty() { a.nickname = name.clone(); } a.logged_in = true; });
        let acc2 = handle.account(acc_id).unwrap_or(acc.clone());
        let _ = refresh_quota(handle, &acc2);
        let mut acc3 = handle.account(acc_id).unwrap_or(acc2);
        if with_checkin {
            match query_checkin_state(handle, &acc3) {
                Ok(Some((_, checked, reward, failed))) => {
                    let reward_txt = reward.map(|r| r.to_string()).unwrap_or_default();
                    let _ = handle.update_account(acc_id, |a| {
                        a.checkin_date = store::beijing_date(); a.checkin_checked_at = store::now_secs();
                        a.checkin_status = if failed { "failed".into() } else if checked { "already".into() } else { "pending".into() };
                        a.checkin_reward = reward;
                    });
                    if failed { acc3.last_error = format!("[CHECKIN_REWARD_FAILED] 今日已签到但奖励发放失败（奖励 {}）", reward_txt); }
                }
                Ok(None) => {
                    let _ = handle.update_account(acc_id, |a| { a.checkin_date = store::beijing_date(); a.checkin_checked_at = store::now_secs(); a.checkin_status = "unavailable".into(); });
                }
                Err(e) => {
                    let _ = handle.update_account(acc_id, |a| { a.checkin_status = "failed".into(); a.checkin_checked_at = store::now_secs(); a.last_error = format!("[{}] {}", e.code, e.message); });
                }
            }
            acc3 = handle.account(acc_id).unwrap_or(acc3);
        }
        let _ = handle.update_account(acc_id, |a| { a.last_check = store::now_secs(); a.last_error.clear(); });
        Ok(handle.account(acc_id).unwrap_or(acc3))
    })();
    match res {
        Ok(a) => {
            handle.add_activity("account", "success", "检查账号", &a, &format!("登录正常 · 积分 {} · 套餐 {}", a.credits.map(|c| format!("{:.0}", c)).unwrap_or("—".into()), if a.plan_name.is_empty() { "—" } else { &a.plan_name }), "", "", None);
            Ok(a)
        }
        Err(e) => {
            note_error(handle, acc_id, &e);
            let a = handle.account(acc_id).unwrap_or(acc);
            handle.add_activity("account", "error", "检查账号", &a, &e.message, &e.code, e.suggestion(), None);
            Err(e)
        }
    }
}

pub fn query_checkin_state(handle: &DockHandle, acc: &DockAccount) -> Result<Option<(String, bool, Option<f64>, bool)>, DockError> {
    let v = json_request(handle, acc, protocol::path("campaign"), Some(&json!({"campaign_group_code": store::DAILY_CHECKIN_GROUP})), &[])?;
    protocol::parse_daily_checkin(&v).map_err(|e| DockError::new("INVALID_RESPONSE", &e, 502))
}

pub fn checkin_account(handle: &DockHandle, acc_id: &str) -> Result<(String, Option<f64>, String), DockError> {
    let acc = handle.account(acc_id).ok_or_else(|| DockError::new("ACCOUNT_NOT_FOUND", "账号不存在", 404))?;
    let out = (|| -> Result<(String, Option<f64>, String), DockError> {
        let task = query_checkin_state(handle, &acc)?;
        let Some((scene, checked, reward, failed)) = task else {
            let _ = handle.update_account(acc_id, |a| { a.checkin_date = store::beijing_date(); a.checkin_checked_at = store::now_secs(); a.checkin_status = "unavailable".into(); });
            return Ok(("unavailable".into(), None, "豆包当前未向该账号提供每日签到活动。".into()));
        };
        if checked {
            if failed { return Err(DockError::new("CHECKIN_REWARD_FAILED", "豆包已记录今日签到，但签到奖励发放失败，请在官方页面查看。", 502)); }
            let _ = handle.update_account(acc_id, |a| { a.checkin_date = store::beijing_date(); a.checkin_checked_at = store::now_secs(); a.checkin_status = "already".into(); a.checkin_reward = reward; });
            return Ok(("already".into(), reward, "今日已签到。".into()));
        }
        let v = json_request(handle, &acc, protocol::path("checkin"), Some(&json!({"scene": scene})), &[])?;
        let (status, reward2) = protocol::parse_checkin_result(&v).map_err(|e| DockError::new("CHECKIN_UNCONFIRMED", &e, 502))?;
        let confirmed = query_checkin_state(handle, &acc).map_err(|_| DockError::new("CHECKIN_UNCONFIRMED", "豆包尚未确认今日签到及奖励状态，请在官方页面检查后重试。", 502))?;
        match confirmed {
            Some((_, true, _, false)) => {}
            _ => return Err(DockError::new("CHECKIN_UNCONFIRMED", "豆包尚未确认今日签到及奖励状态，请在官方页面检查后重试。", 502)),
        }
        let reward = reward2.or(reward);
        let _ = handle.update_account(acc_id, |a| { a.checkin_date = store::beijing_date(); a.checkin_checked_at = store::now_secs(); a.checkin_status = "already".into(); a.checkin_reward = reward; });
        Ok((status, reward, "签到成功。".into()))
    })();
    match &out {
        Ok((status, reward, msg)) => {
            let outcome = if status == "already" { "success" } else { "success" };
            handle.add_activity("checkin", outcome, "一键签到", &acc, &format!("{}（{}）", msg, if status == "already" { "今日已签" } else { "新领取" }), "", "", *reward);
        }
        Err(e) => {
            note_error(handle, acc_id, e);
            handle.add_activity("checkin", "error", "一键签到", &acc, &e.message, &e.code, e.suggestion(), None);
        }
    }
    out
}

/// 依次处理全部账号的一键签到；单个失败不中止。
pub fn checkin_all(handle: &DockHandle) -> Vec<(String, Result<(String, Option<f64>, String), DockError>)> {
    let accounts: Vec<DockAccount> = handle.data.lock().unwrap().accounts.clone();
    let mut out = Vec::new();
    for a in accounts {
        if a.cookie.is_empty() { continue; }
        let r = checkin_account(handle, &a.id);
        out.push((a.id, r));
    }
    out
}

pub fn test_model(handle: &DockHandle, acc_id: &str, model_id: &str, capability: &str) -> Result<String, DockError> {
    let acc = handle.account(acc_id).ok_or_else(|| DockError::new("ACCOUNT_NOT_FOUND", "账号不存在", 404))?;
    check_cooldown(&acc)?;
    let model = handle.data.lock().unwrap().models.iter().find(|m| m.id == model_id).cloned()
        .ok_or_else(|| DockError::new("MODEL_NOT_FOUND", "请先同步在线模型目录并选择模型。", 404))?;
    let prompt = match capability {
        "reasoning" => "请启用思考模式，计算 37 × 48，只给出最终数字。",
        _ => "请仅回复 OK。不要创建文件或调用本地命令。",
    };
    let effort = model.reasoning_levels.last().map(|l| l.id.clone()).unwrap_or_default();
    let t0 = Instant::now();
    let mut text = String::new();
    let mut reasoning_seen = false;
    let mut cb = |ev: ChatEvent| {
        if !ev.text.is_empty() { text.push_str(&ev.text); }
        if !ev.reasoning.is_empty() { reasoning_seen = true; }
    };
    let r = chat_stream_inner(handle, &acc, &model, prompt, &effort, capability == "reasoning", &mut cb);
    match r {
        Ok(_) => {
            if text.trim().is_empty() { return Err(DockError::new("TEXT_OUTPUT_UNCONFIRMED", "测试未收到文本回复。", 502)); }
            let latency = t0.elapsed().as_millis();
            let detail = if capability == "reasoning" { format!("测试通过（{} ms），可见思考：{}", latency, if reasoning_seen { "是" } else { "否" }) } else { format!("测试通过（{} ms），回复：{}", latency, text.trim().chars().take(40).collect::<String>()) };
            handle.add_activity("model", "success", "测试模型", &acc, &format!("{} · {}", model.name, detail), "", "", None);
            Ok(detail)
        }
        Err(e) => {
            note_error(handle, acc_id, &e);
            handle.add_activity("model", "error", "测试模型", &acc, &format!("{} · {}", model.name, e.message), &e.code, e.suggestion(), None);
            Err(e)
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct ChatEvent {
    pub text: String,
    pub reasoning: String,
}

pub struct ChatOk { pub text: String, pub reasoning: String, pub conversation_id: String, pub frames: usize }

/// 发起一次工作模式对话（流式回调），成功后保存会话游标。
pub fn chat_stream(handle: &DockHandle, acc_id: &str, model_id: &str, prompt: &str, effort: &str, thinking: bool,
                   on_event: &mut dyn FnMut(ChatEvent)) -> Result<ChatOk, DockError> {
    let acc = handle.account(acc_id).ok_or_else(|| DockError::new("ACCOUNT_NOT_FOUND", "账号不存在", 404))?;
    check_cooldown(&acc)?;
    let model = handle.data.lock().unwrap().models.iter().find(|m| m.id == model_id).cloned()
        .or_else(|| handle.data.lock().unwrap().models.first().cloned())
        .ok_or_else(|| DockError::new("MODEL_NOT_FOUND", "模型目录为空，请先同步在线模型目录。", 404))?;
    let t0 = Instant::now();
    let mut text_all = String::new();
    let mut reasoning_all = String::new();
    let mut wrapped = |ev: ChatEvent| {
        text_all.push_str(&ev.text); reasoning_all.push_str(&ev.reasoning);
        on_event(ev);
    };
    let r = chat_stream_inner(handle, &acc, &model, prompt, effort, thinking, &mut wrapped);
    match r {
        Ok(ok) => {
            handle.add_activity("chat", "success", "工作对话", &acc, &format!("{} · {} ms · 正文 {} 字 / 思考 {} 字", model.name, t0.elapsed().as_millis(), ok.text.chars().count(), ok.reasoning.chars().count()), "", "", None);
            Ok(ok)
        }
        Err(e) => {
            note_error(handle, acc_id, &e);
            handle.add_activity("chat", "error", "工作对话", &acc, &format!("{} · {}", model.name, e.message), &e.code, e.suggestion(), None);
            Err(e)
        }
    }
}

fn chat_stream_inner(handle: &DockHandle, acc: &DockAccount, model: &ModelInfo, prompt: &str, effort: &str, thinking: bool,
                     on_event: &mut dyn FnMut(ChatEvent)) -> Result<ChatOk, DockError> {
    let cursor = handle.cursor(&acc.id);
    let conv = cursor.as_ref().filter(|c| !c.conversation_id.is_empty()).map(|c| WbConv {
        conv_id: c.conversation_id.clone(), section_id: c.section_id.clone(), msg_index: c.message_index,
    });
    let body = protocol::build_work_body(prompt, &WorkBodyOpts { model, effort: effort.to_string(), thinking_enabled: thinking, conversation: conv });
    let url = build_url(handle, acc, protocol::path("chat"), &[]);
    let mut parser = FrameParser::new(MAX_FRAME_CHARS);
    let mut state = protocol::BlockState::default();
    let mut out = ChatOk { text: String::new(), reasoning: String::new(), conversation_id: String::new(), frames: 0 };
    let mut section_id = String::new();
    let mut message_index: Option<i64> = None;
    let mut ended = false;
    let mut saw_ack = false;

    let total = { let d = handle.data.lock().unwrap(); Duration::from_secs(d.settings.total_timeout_sec.clamp(60, 7200) as u64) };
    if use_bridge(handle) {
        let port = handle.data.lock().unwrap().settings.bridge_port;
        let base = base_url(handle);
        let mut b = Bridge::connect(port, &base)?;
        let (status, ctype, text) = b.stream_request(&url, &body, &base, &acc.user_id, total, &mut |chunk| {
            feed_ignore(chunk, &mut parser, &mut state, &mut out, &mut section_id, &mut message_index, &mut ended, &mut saw_ack, on_event);
        })?;
        if status >= 400 || (ctype.contains("json") && !text.is_empty()) {
            return Err(protocol::map_upstream_error(status, &serde_json::from_str::<Value>(&text).unwrap_or(Value::Null), "豆包请求失败"));
        }
        if !text.is_empty() && !ctype.contains("event-stream") {
            feed(&text, &mut parser, &mut state, &mut out, &mut section_id, &mut message_index, &mut ended, &mut saw_ack, on_event)?;
        }
    } else {
        let mut cfg = ureq::Agent::config_builder().timeout_global(Some(total)).http_status_as_error(false);
        let tls_cfg = ureq::tls::TlsConfig::builder().root_certs(ureq::tls::RootCerts::PlatformVerifier).build();
        cfg = cfg.tls_config(tls_cfg);
        let agent: ureq::Agent = cfg.build().into();
        let ua = if acc.user_agent.is_empty() { DEFAULT_UA } else { &acc.user_agent };
        let referer = if acc.referer.is_empty() { format!("{}/chat/", base_url(handle)) } else { acc.referer.clone() };
        let mut req = agent.post(&url)
            .header("User-Agent", ua).header("Referer", &referer).header("Cookie", &acc.cookie)
            .header("Accept", "*/*").header("Accept-Language", "zh-CN,zh;q=0.9")
            .header("agw-js-conv", "str").header("x-flow-trace", format!("{}-01", store::new_id("ft")))
            .header("Content-Type", "application/json").header("Origin", &base_url(handle));
        if !acc.sec_chua.is_empty() { req = req.header("sec-ch-ua", &acc.sec_chua); }
        let mut resp = match req.send_json(body.clone()) {
            Ok(r) => r,
            Err(e) => return Err(map_transport_err(e, 502)),
        };
        let status = resp.status().as_u16();
        let ctype = resp.headers().get("content-type").and_then(|x| x.to_str().ok()).unwrap_or("").to_lowercase();
        if status >= 400 || (ctype.contains("json") && !ctype.contains("event-stream")) || !ctype.contains("event-stream") {
            let text = resp.body_mut().read_to_string().unwrap_or_default();
            if let Ok(v) = serde_json::from_str::<Value>(&text) {
                return Err(protocol::map_upstream_error(status, &v, "豆包请求失败"));
            }
            if !text.contains("data:") && !text.contains("event:") {
                return Err(DockError::new("INVALID_RESPONSE", &format!("豆包返回了非流式响应（HTTP {}，类型 {}）。", status, if ctype.is_empty() { "未知" } else { &ctype }), 502));
            }
            feed(&text, &mut parser, &mut state, &mut out, &mut section_id, &mut message_index, &mut ended, &mut saw_ack, on_event)?;
        } else {
            let mut reader = resp.body_mut().as_reader();
            let mut buf = [0u8; 16384];
            loop {
                match reader.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => {
                        let chunk = String::from_utf8_lossy(&buf[..n]);
                        feed(&chunk, &mut parser, &mut state, &mut out, &mut section_id, &mut message_index, &mut ended, &mut saw_ack, on_event)?;
                        if ended { break; }
                    }
                    Err(e) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => return Err(DockError::new("TIMEOUT", "等待豆包回复超时，请稍后重试。", 504)),
                    Err(e) => return Err(DockError::new("TRANSPORT", &format!("读取豆包流失败：{}", e), 502)),
                }
            }
        }
    }
    if !ended && out.text.is_empty() && out.reasoning.is_empty() {
        return Err(DockError::new("STREAM_CLOSED", "豆包响应流提前断开，未收到 SSE_REPLY_END，本轮未完成。", 502));
    }
    if !out.conversation_id.is_empty() {
        handle.save_cursor(store::ConversationCursor {
            account_id: acc.id.clone(), conversation_id: out.conversation_id.clone(), section_id,
            message_index: message_index.map(|n| n + 2), updated_at: store::now_secs(),
        });
    }
    Ok(out)
}

#[allow(clippy::too_many_arguments)]
fn feed_ignore(chunk: &str, parser: &mut FrameParser, state: &mut protocol::BlockState, out: &mut ChatOk, section_id: &mut String,
               message_index: &mut Option<i64>, ended: &mut bool, saw_ack: &mut bool, on_event: &mut dyn FnMut(ChatEvent)) {
    let _ = feed(chunk, parser, state, out, section_id, message_index, ended, saw_ack, on_event);
}

#[allow(clippy::too_many_arguments)]
fn feed(chunk: &str, parser: &mut FrameParser, state: &mut protocol::BlockState, out: &mut ChatOk, section_id: &mut String,
        message_index: &mut Option<i64>, ended: &mut bool, saw_ack: &mut bool, on_event: &mut dyn FnMut(ChatEvent)) -> Result<(), DockError> {
    for frame in parser.push(chunk, false) {
        out.frames += 1;
        let fo = protocol::handle_frame(&frame, state);
        if fo.ack { *saw_ack = true; }
        if !fo.conversation_id.is_empty() { out.conversation_id = fo.conversation_id.clone(); }
        if !fo.section_id.is_empty() { *section_id = fo.section_id.clone(); }
        if let Some(i) = fo.message_index { *message_index = Some(i); }
        if fo.ended { *ended = true; }
        if let Some(e) = fo.error { return Err(e); }
        if !fo.text.is_empty() || !fo.reasoning.is_empty() {
            if !fo.text.is_empty() { out.text.push_str(&fo.text); }
            if !fo.reasoning.is_empty() { out.reasoning.push_str(&fo.reasoning); }
            on_event(ChatEvent { text: fo.text, reasoning: fo.reasoning });
        }
    }
    Ok(())
}

pub fn identity_query_from_url(u: &str) -> Option<BTreeMap<String, String>> {
    let q = u.split_once('?')?.1;
    let m = protocol::sanitize_query(q);
    if m.contains_key("aid") && m.contains_key("device_id") { Some(m) } else { None }
}
