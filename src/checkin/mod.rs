//! 签到中心 · AIcivilization/dsh-checkin-all 1.5.12 的纯 Rust 原生实现。
//! 覆盖 11 个可手动配置凭据的内置服务（豆包、WPS 灵犀、百度 DuMate、AStudio、Qoder 国内/国际、
//! Trae、腾讯 WorkBuddy 国内/国际、商汤小浣熊、天翼 AI、有道 LobsterAI、华为 CodeArts）、
//! DIY 自定义 HTTP 签到服务、Epic 每周免费游戏清单；多账号独立记账。
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::PathBuf;
use std::time::Duration;

pub mod ui;

pub const CHECKIN_VERSION: &str = "1.0.0";
const UA_WIN: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Account {
    pub id: String,
    pub provider: String,
    #[serde(default)]
    pub name: String,
    /// Cookie / Token / PAT / AK,SK[,ST] / AStudio 的 accountId,token[,sso] / DIY JSON
    #[serde(default)]
    pub credential: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub last_outcome: String,
    #[serde(default)]
    pub last_message: String,
    #[serde(default)]
    pub last_points: i64,
    #[serde(default)]
    pub last_day: String,
    #[serde(default)]
    pub streak: i64,
}
fn default_true() -> bool { true }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Record {
    pub account_id: String,
    pub provider: String,
    pub name: String,
    pub day: String,
    pub outcome: String,
    pub points: i64,
    pub message: String,
    pub at: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CheckinData {
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default = "default_time")]
    pub time: String,
    #[serde(default = "default_true")]
    pub notify: bool,
    #[serde(default)]
    pub accounts: Vec<Account>,
    #[serde(default)]
    pub history: Vec<Record>,
}
fn default_time() -> String { "09:00".into() }
impl Default for CheckinData {
    fn default() -> Self { Self { enabled: true, time: default_time(), notify: true, accounts: vec![], history: vec![] } }
}

#[derive(Clone, Debug)]
pub struct ProviderMeta {
    pub id: &'static str,
    pub name: &'static str,
    pub short: &'static str,
    pub color: &'static str,
    pub hint: &'static str,
}
pub fn providers() -> Vec<ProviderMeta> {
    vec![
        ProviderMeta { id: "doubao", name: "豆包", short: "豆包", color: "#3B82F6", hint: "可留空使用豆包驿站当前账号；也可粘贴完整 Cookie" },
        ProviderMeta { id: "lingxi", name: "WPS 灵犀", short: "灵犀", color: "#E5484D", hint: "粘贴 Cookie 里的 wps_sid（或整段 Cookie）" },
        ProviderMeta { id: "dumate", name: "百度 DuMate", short: "DuMate", color: "#2563EB", hint: "粘贴含 bce-user-info 的完整 Cookie（Web+桌面端各领一次）" },
        ProviderMeta { id: "astudio", name: "讯飞 AStudio", short: "AStudio", color: "#0EA5E9", hint: "格式：accountId,token[,ssoSessionId]（每日登录积分弹窗）" },
        ProviderMeta { id: "qoder", name: "Qoder（国内版）", short: "Qoder", color: "#E05A1A", hint: "个人访问令牌 PAT；每天北京时间 10:00 刷新轮次" },
        ProviderMeta { id: "qoder-intl", name: "Qoder（国际版）", short: "Qoder Intl", color: "#D9480F", hint: "个人访问令牌 PAT（openapi.qoder.sh）" },
        ProviderMeta { id: "trae", name: "Trae", short: "Trae", color: "#6B3FA0", hint: "Cloud-IDE-JWT 令牌（可带前缀，会自动去掉）" },
        ProviderMeta { id: "buddy", name: "腾讯 WorkBuddy 国内版", short: "WorkBuddy", color: "#0052D9", hint: "access_token（copilot.tencent.com）" },
        ProviderMeta { id: "buddy-intl", name: "腾讯 WorkBuddy 国际版", short: "WorkBuddy Intl", color: "#366EF4", hint: "access_token（www.workbuddy.ai）" },
        ProviderMeta { id: "xiaohuanxiong", name: "商汤小浣熊", short: "小浣熊", color: "#F97316", hint: "xhx_token（或整段 Cookie / 裸 token）" },
        ProviderMeta { id: "teleagent", name: "天翼 AI（TeleAgent）", short: "TeleAgent", color: "#2B6CF6", hint: "Cookie 里的 operationToken（或整段 Cookie）" },
        ProviderMeta { id: "lobsterai", name: "有道 LobsterAI", short: "LobsterAI", color: "#F43F5E", hint: "accessToken（Bearer 后的 JWT，30 天有效）" },
        ProviderMeta { id: "codearts", name: "华为云 CodeArts", short: "CodeArts", color: "#C7000B", hint: "华为云 AK,SK[,SecurityToken]（逗号分隔）" },
        ProviderMeta { id: "custom", name: "DIY 自定义服务", short: "DIY", color: "#8B5CF6", hint: "粘贴自定义服务 JSON 定义（见说明）" },
    ]
}
pub fn provider_meta(id: &str) -> ProviderMeta {
    providers().into_iter().find(|p| p.id == id).unwrap_or(ProviderMeta { id: "custom", name: "自定义服务", short: "DIY", color: "#8B5CF6", hint: "" })
}

pub fn data_dir() -> PathBuf {
    if let Ok(d) = std::env::var("DOUBAO_CHECKIN_DIR") { if !d.trim().is_empty() { return PathBuf::from(d); } }
    let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".into());
    PathBuf::from(home).join(".config/doubao-desktop")
}
pub fn store_path() -> PathBuf { data_dir().join("checkin.json") }
pub fn load() -> CheckinData {
    fs::read_to_string(store_path()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}
pub fn save(data: &CheckinData) -> Result<(), String> {
    let dir = data_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("创建数据目录失败：{}", e))?;
    let text = serde_json::to_string_pretty(data).map_err(|e| e.to_string())?;
    let mut f = fs::OpenOptions::new().create(true).truncate(true).write(true).mode(0o600).open(store_path()).map_err(|e| format!("写入失败：{}", e))?;
    f.write_all(text.as_bytes()).map_err(|e| e.to_string())?;
    // 已存在的旧文件 mode(0o600) 不会生效：统一收紧为仅当前用户可读写，避免 Cookie/Token 泄露
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(store_path(), fs::Permissions::from_mode(0o600)).map_err(|e| format!("设置权限失败：{}", e))?;
    }
    Ok(())
}

pub fn beijing_day() -> String { beijing_fmt("%Y-%m-%d") }
pub fn beijing_time() -> String { beijing_fmt("%H:%M:%S") }
fn beijing_fmt(f: &str) -> String {
    use chrono::Utc;
    let off = chrono::FixedOffset::east_opt(8 * 3600).unwrap();
    Utc::now().with_timezone(&off).format(f).to_string()
}
pub fn new_id() -> String {
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    format!("ck_{:x}", t as u64)
}

#[derive(Clone, Debug, Serialize)]
pub struct RunResult {
    pub account_id: String,
    pub provider: String,
    pub name: String,
    /// claimed / already_claimed / no_task / not_yet / needs_login / dry-run / failed
    pub outcome: String,
    pub points: i64,
    pub message: String,
    pub day: String,
}
impl RunResult {
    pub fn ok(&self) -> bool { matches!(self.outcome.as_str(), "claimed" | "already_claimed" | "no_task" | "not_yet" | "dry-run") }
}

fn agent() -> ureq::Agent {
    let mut cfg = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(25))).http_status_as_error(false);
    let tls = ureq::tls::TlsConfig::builder().root_certs(ureq::tls::RootCerts::PlatformVerifier).build();
    cfg = cfg.tls_config(tls);
    cfg.build().into()
}

fn http(method: &str, url: &str, headers: &[(&str, String)], body: Option<&str>) -> Result<(u16, String), String> {
    let ag = agent();
    let out = if method.eq_ignore_ascii_case("GET") {
        let mut req = ag.get(url);
        for (k, v) in headers { req = req.header(*k, v.as_str()); }
        req.call()
    } else {
        let mut req = if method.eq_ignore_ascii_case("PUT") { ag.put(url) } else { ag.post(url) };
        for (k, v) in headers { req = req.header(*k, v.as_str()); }
        let req = req.header("Content-Type", "application/json");
        req.send(body.unwrap_or(""))
    };
    match out {
        Ok(mut r) => { let st = r.status().as_u16(); let s = r.body_mut().read_to_string().unwrap_or_default(); Ok((st, s)) }
        Err(e) => Err(format!("网络请求失败：{}", e)),
    }
}
fn truthy(v: Option<&Value>) -> bool { match v { Some(Value::Bool(true)) => true, Some(Value::String(s)) => s == "true", _ => false } }
fn parse_json(s: &str) -> Value { serde_json::from_str::<Value>(s).unwrap_or(Value::Null) }
fn jstr(v: &Value, path: &str) -> String { json_path(v, path).map(|x| match x { Value::String(s) => s.clone(), other => other.to_string() }).unwrap_or_default() }
fn jnum(v: &Value, path: &str) -> i64 {
    match json_path(v, path) { Some(Value::Number(n)) => n.as_i64().or_else(|| n.as_f64().map(|f| f as i64)).unwrap_or(0), Some(Value::String(s)) => s.parse().unwrap_or(0), _ => 0 }
}
fn jbool(v: &Value, path: &str) -> bool { matches!(json_path(v, path), Some(Value::Bool(true))) }
/// 支持 a.b.c 与 a.0.b 的简易 JSON 路径
pub fn json_path<'a>(v: &'a Value, path: &str) -> Option<&'a Value> {
    let mut cur = v;
    for seg in path.split('.') { if seg.is_empty() { continue; }
        cur = match cur {
            Value::Object(m) => m.get(seg)?,
            Value::Array(a) => a.get(seg.parse::<usize>().ok()?)?,
            _ => return None,
        };
    }
    Some(cur)
}

fn res(account: &Account, outcome: &str, points: i64, message: impl Into<String>) -> RunResult {
    RunResult { account_id: account.id.clone(), provider: account.provider.clone(), name: account.name.clone(), outcome: outcome.into(), points, message: message.into(), day: beijing_day() }
}
fn fail(account: &Account, msg: impl Into<String>) -> RunResult { res(account, "failed", 0, msg) }

pub fn run_account(account: &Account, dry_run: bool) -> RunResult {
    if dry_run { return res(account, "dry-run", 0, "干跑，不发起领取请求"); }
    match account.provider.as_str() {
        "doubao" => run_doubao(account),
        "lingxi" => run_lingxi(account),
        "dumate" => run_dumate(account),
        "astudio" => run_astudio(account),
        "qoder" | "qoder-intl" => run_qoder(account),
        "trae" => run_trae(account),
        "buddy" | "buddy-intl" => run_buddy(account),
        "xiaohuanxiong" => run_xhx(account),
        "teleagent" => run_teleagent(account),
        "lobsterai" => run_lobsterai(account),
        "codearts" => run_codearts(account),
        "custom" => run_custom(account),
        p => fail(account, format!("未知服务：{}", p)),
    }
}

pub fn run_one_stored(id: &str, dry_run: bool) -> Option<RunResult> {
    let mut data = load();
    let idx = data.accounts.iter().position(|a| a.id == id)?;
    let r = run_account(&data.accounts[idx], dry_run);
    record_result(&mut data, idx, &r);
    let _ = save(&data);
    Some(r)
}

pub fn run_all(dry_run: bool) -> Vec<RunResult> {
    let mut data = load();
    let mut out = Vec::new();
    let n = data.accounts.len();
    for i in 0..n {
        if !data.accounts[i].enabled { continue; }
        let r = run_account(&data.accounts[i], dry_run);
        record_result(&mut data, i, &r);
        out.push(r);
    }
    let _ = save(&data);
    out
}

fn record_result(data: &mut CheckinData, idx: usize, r: &RunResult) {
    if r.outcome == "dry-run" { return; }
    let a = &mut data.accounts[idx];
    a.last_outcome = r.outcome.clone();
    a.last_message = r.message.clone();
    a.last_points = r.points;
    a.last_day = r.day.clone();
    if r.outcome == "claimed" { a.streak += 1; } else if r.outcome == "failed" || r.outcome == "needs_login" { /* 保留连续天数 */ }
    data.history.push(Record { account_id: r.account_id.clone(), provider: r.provider.clone(), name: r.name.clone(), day: r.day.clone(), outcome: r.outcome.clone(), points: r.points, message: r.message.clone(), at: format!("{} {}", beijing_day(), beijing_time()) });
    if data.history.len() > 400 { let cut = data.history.len() - 400; data.history.drain(0..cut); }
}

// ───────────── 各服务实现 ─────────────

fn run_doubao(account: &Account) -> RunResult {
    let seed = if account.credential.trim().is_empty() { account.id.clone() } else { account.credential.clone() };
    let digest = Sha256::digest(format!("doubao-dev:{}", seed).as_bytes());
    let hex: String = digest.iter().map(|b| format!("{:02x}", b)).collect();
    let web_id = format!("76{}", hex.chars().filter(|c| c.is_ascii_digit()).collect::<String>().chars().cycle().take(8).collect::<String>());
    let tea_uuid: String = hex.chars().filter(|c| c.is_ascii_digit()).collect::<String>().chars().cycle().take(16).collect();
    let query = format!("version_code=20800&language=zh&device_platform=web&doubao_device_platform=web&aid=497858&real_aid=497858&pkg_type=release_version&pc_version=2.32.6&doubao_pc_version=5.72.66&samantha_web=1&web_platform=desktop&use-olympus-account=1&web_tab_id=0&web_id={}&tea_uuid={}&device_id=", web_id, tea_uuid);
    let cookie = if account.credential.trim().is_empty() {
        let h = crate::dock::global();
        let sel = h.selected();
        sel.map(|a| a.cookie).unwrap_or_default()
    } else { account.credential.trim().to_string() };
    if cookie.trim().is_empty() { return res(account, "needs_login", 0, "未找到豆包登录态：请先在「豆包驿站」登录账号，或为本账号填写 Cookie"); }
    let ua = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/147.0.7727.149 Safari/537.36 DoubaoDesktop/2.32.6";
    let headers = vec![("User-Agent", ua.to_string()), ("Cookie", cookie), ("Referer", "https://www.doubao.com/pc/agent-explore".into()), ("Origin", "https://www.doubao.com".into()), ("Accept", "application/json".into())];
    let (st, text) = match http("POST", &format!("https://www.doubao.com/alice/ug/campaign/v3/detail/?{}", query), &headers, Some(r#"{"campaign_group_code":"pc_incentive_task_mvp_v3"}"#)) { Ok(x) => x, Err(e) => return fail(account, e) };
    if st >= 400 { return res(account, "needs_login", 0, format!("豆包接口 HTTP {}", st)); }
    let v = parse_json(&text);
    let code = jnum(&v, "code");
    if code == 710012001 { return res(account, "needs_login", 0, "豆包登录已失效，请重新登录"); }
    if code == 710010702 { return res(account, "no_task", 0, "当前豆包账号没有签到活动（工作版/企业号无此玩法）"); }
    if code != 0 { return fail(account, format!("豆包活动详情失败：{}", jstr(&v, "msg"))); }
    let tasks = v.pointer("/data/tasks").and_then(|t| t.as_array()).cloned().unwrap_or_default();
    let sign = tasks.iter().find(|t| t.get("task_kind").and_then(|x| x.as_str()) == Some("daily_signin"));
    let Some(sign) = sign else { return res(account, "no_task", 0, "没有找到每日签到任务"); };
    let daily = sign.get("daily_checkin").unwrap_or(&Value::Null);
    let checked = daily.get("checked_in_today").and_then(|x| x.as_bool()).unwrap_or(false) || sign.get("checked_in_today").and_then(|x| x.as_bool()).unwrap_or(false);
    let days = daily.get("continuous_days").and_then(|x| x.as_i64()).unwrap_or(0);
    if checked { return res(account, "already_claimed", 0, format!("今天已签到（连续 {} 天）", days)); }
    let (st2, text2) = match http("POST", &format!("https://www.doubao.com/alice/ug/campaign/landing/checkin?{}", query), &headers, Some(r#"{"scene":"pc_incentive_task_mvp_v3"}"#)) { Ok(x) => x, Err(e) => return fail(account, e) };
    if st2 >= 400 { return fail(account, format!("豆包签到 HTTP {}", st2)); }
    let v2 = parse_json(&text2);
    let c2 = jnum(&v2, "code");
    if c2 == 710012001 { return res(account, "needs_login", 0, "豆包登录已失效"); }
    if c2 == 710010702 { return res(account, "no_task", 0, "当前账号没有签到活动"); }
    if c2 != 0 { return fail(account, format!("豆包签到失败：{}", jstr(&v2, "msg"))); }
    let reward = jnum(&v2, "data.reward_amount");
    if jbool(&v2, "data.idempotent") { return res(account, "already_claimed", reward, "今天已签到（幂等返回）"); }
    res(account, "claimed", reward, format!("签到成功 +{} 积分", reward))
}

fn cookie_header_from_sid(cred: &str, name: &str) -> String {
    let c = cred.trim();
    if c.contains('=') { c.to_string() } else { format!("{}={}", name, c) }
}

fn run_lingxi(account: &Account) -> RunResult {
    if account.credential.trim().is_empty() { return res(account, "needs_login", 0, "请填写 wps_sid"); }
    let cookie = cookie_header_from_sid(&account.credential, "wps_sid");
    let headers = vec![("User-Agent", format!("Mozilla/5.0 WPSLingxi/1.3.31 Chrome/120.0.0.0 Safari/537.36")), ("Cookie", cookie), ("Accept", "application/json".into()), ("Referer", "https://lingxi.wps.cn/".into())];
    let (st, text) = match http("GET", "https://lingxi.wps.cn/api/public/v1/tasks", &headers, None) { Ok(x) => x, Err(e) => return fail(account, e) };
    if st == 401 || st == 403 { return res(account, "needs_login", 0, format!("WPS 灵犀登录失效（HTTP {}）", st)); }
    let v = parse_json(&text);
    if jstr(&v, "result") != "ok" { return fail(account, format!("灵犀接口错误：{}", { let h = jstr(&v, "hint"); if h.is_empty() { jstr(&v, "msg") } else { h } })); }
    let tasks = v.pointer("/data/tasks").and_then(|t| t.as_array()).cloned().unwrap_or_default();
    let task = tasks.iter().find(|t| t.get("task_key").and_then(|x| x.as_str()) == Some("daily_check_in"));
    let Some(task) = task else { return res(account, "no_task", 0, "没有找到每日签到任务"); };
    let today = beijing_day();
    let days = task.pointer("/extra/check_in_days").and_then(|x| x.as_array()).cloned().unwrap_or_default();
    let today_cell = days.iter().find(|d| d.get("date").and_then(|x| x.as_str()) == Some(today.as_str()));
    let today_status = today_cell.and_then(|d| d.get("status")).and_then(|x| x.as_str()).unwrap_or("");
    let status = task.get("status").and_then(|x| x.as_str()).unwrap_or("");
    if today_status == "claimed" || matches!(status, "claimed" | "completed" | "done") {
        return res(account, "already_claimed", jnum(task, "extra.today_reward"), format!("今天已签到（连续 {} 天）", jnum(task, "extra.consecutive_days")));
    }
    let (st2, text2) = match http("POST", "https://lingxi.wps.cn/api/public/v1/tasks/daily_check_in/claim", &headers, Some("{}")) { Ok(x) => x, Err(e) => return fail(account, e) };
    let v2 = parse_json(&text2);
    if st2 == 401 || st2 == 403 { return res(account, "needs_login", 0, "WPS 灵犀登录已失效"); }
    if jstr(&v2, "result") != "ok" { return fail(account, format!("灵犀签到失败：{}", { let h = jstr(&v2, "hint"); if h.is_empty() { jstr(&v2, "msg") } else { h } })); }
    let pts = jnum(&v2, "data.reward_amount");
    res(account, "claimed", pts, format!("签到成功 +{} 积分（连续 {} 天）", pts, jnum(task, "extra.consecutive_days")))
}

fn unquote(s: &str) -> String { s.trim().trim_matches('"').to_string() }
fn cookie_value(cookie: &str, name: &str) -> String {
    cookie.split(';').filter_map(|p| p.trim().split_once('=')).find(|(k, _)| k.trim() == name).map(|(_, v)| unquote(v)).unwrap_or_default()
}

fn run_dumate(account: &Account) -> RunResult {
    let cookie = account.credential.trim().to_string();
    if !cookie.contains("bce-user-info") { return res(account, "needs_login", 0, "DuMate Cookie 必须包含 bce-user-info，请粘贴完整 Cookie"); }
    let csrf = cookie_value(&cookie, "bce-user-info");
    let mut signed = 0; let mut already = 0; let mut pts = 0i64; let mut msgs = Vec::new();
    for ct in ["web", "desktop"] {
        let mut headers = vec![("Cookie", cookie.clone()), ("Accept", "application/json".into()), ("Referer", "https://console.bce.baidu.com/".into()), ("x-dumate-client-type", ct.to_string())];
        if !csrf.is_empty() { headers.push(("csrftoken", csrf.clone())); }
        if ct == "desktop" { headers.push(("dumate-version", "1.0.99".into())); headers.push(("x-dumate-channel", "default".into())); }
        let (st, text) = match http("GET", "https://console.bce.baidu.com/api/dumate/points/loginBonusInfo", &headers, None) { Ok(x) => x, Err(e) => { msgs.push(e); continue; } };
        if st == 401 || st == 403 { return res(account, "needs_login", 0, "DuMate 登录已失效"); }
        let v = parse_json(&text);
        if v.get("success").and_then(|x| x.as_bool()) == Some(false) { msgs.push(format!("{}: {}", ct, jstr(&v, "message"))); continue; }
        if jbool(&v, "result.hasIssued") { already += 1; msgs.push(format!("{}端已领", if ct == "web" { "Web" } else { "桌面" })); continue; }
        let before = jnum(&v, "result.totalPoints");
        let (st2, text2) = match http("POST", "https://console.bce.baidu.com/api/dumate/points/loginBonus", &headers, Some("{}")) { Ok(x) => x, Err(e) => { msgs.push(e); continue; } };
        if st2 == 401 || st2 == 403 { return res(account, "needs_login", 0, "DuMate 登录已失效"); }
        let v2 = parse_json(&text2);
        if v2.get("success").and_then(|x| x.as_bool()) == Some(false) { msgs.push(format!("{}: {}", ct, jstr(&v2, "message"))); continue; }
        signed += 1;
        let (_, t3) = http("GET", "https://console.bce.baidu.com/api/dumate/points/loginBonusInfo", &headers, None).unwrap_or((0, "".into()));
        let after = jnum(&parse_json(&t3), "result.totalPoints");
        let got = if after > before { after - before } else { 0 };
        pts += got;
        msgs.push(format!("{}端 +{} 积分", if ct == "web" { "Web" } else { "桌面" }, got));
    }
    if signed > 0 { return res(account, "claimed", pts, format!("DuMate 签到：{}", msgs.join("；"))); }
    if already == 2 { return res(account, "already_claimed", 0, "DuMate 今天双端都已领取"); }
    if already > 0 { return res(account, "already_claimed", 0, format!("DuMate 部分端已领：{}", msgs.join("；"))); }
    fail(account, format!("DuMate 签到失败：{}", msgs.join("；")))
}

fn run_astudio(account: &Account) -> RunResult {
    let parts: Vec<&str> = account.credential.trim().split(',').map(|s| s.trim()).collect();
    if parts.len() < 2 || parts[0].is_empty() || parts[1].is_empty() { return res(account, "needs_login", 0, "格式应为 accountId,token[,ssoSessionId]"); }
    let (acc_id, token, sso) = (parts[0], parts[1], parts.get(2).copied().unwrap_or(""));
    let cookie = format!("{}account_id={}; token={}", if sso.is_empty() { String::new() } else { format!("ssoSessionId={}; sso_sessionid={}; ", sso, sso) }, acc_id, token);
    let headers = vec![("Accept", "application/json".into()), ("Cookie", cookie), ("clientType", "22".into()), ("studioVersion", "3.5.5".into())];
    let base = "https://agent.xfyun.cn/xingchen-studio/";
    let call = |p: &str| http("GET", &format!("{}{}", base, p), &headers, None);
    let (_, balance_text) = match call("points/balance") { Ok(x) => x, Err(e) => return fail(account, e) };
    let vb = parse_json(&balance_text);
    if vb.get("flag").and_then(|x| x.as_bool()) != Some(true) || jnum(&vb, "code") != 0 {
        let code = jnum(&vb, "code");
        if code == 1002 || code == 1005 { return res(account, "needs_login", 0, "AStudio 登录已失效，请更新凭据"); }
        return fail(account, format!("AStudio 接口错误：{}", { let d = jstr(&vb, "desc"); if d.is_empty() { jstr(&vb, "message") } else { d } }));
    }
    let total = jnum(&vb, "data.totalBalance");
    let (_, popup_text) = call("client-popups/pending").unwrap_or((0, "{}".into()));
    let vp = parse_json(&popup_text);
    let mut popup: Option<Value> = None;
    fn find_popup(v: &Value) -> Option<Value> {
        match v { Value::Array(a) => a.iter().find_map(find_popup), Value::Object(m) => {
            if m.get("componentType").and_then(|x| x.as_str()) == Some("DAILY_REWARD_DIALOG") { return Some(v.clone()); }
            for x in m.values() { if let Some(f) = find_popup(x) { return Some(f); } } None }, _ => None }
    }
    popup = find_popup(vp.get("data").unwrap_or(&vp));
    let Some(popup) = popup else { return res(account, "already_claimed", 0, format!("AStudio 今日登录积分已自动到账（通用积分 {}）", total)); };
    let popup_id = { let a = jstr(&popup, "popupId"); if a.is_empty() { jstr(&popup, "id") } else { a } };
    let instance = jstr(&popup, "instanceKey");
    let body = json!({"popupId": popup_id, "instanceKey": instance}).to_string();
    let (st, text) = match http("POST", &format!("{}{}", base, "client-popups/complete"), &headers, Some(&body)) { Ok(x) => x, Err(e) => return fail(account, e) };
    let vc = parse_json(&text);
    if st >= 400 || vc.get("flag").and_then(|x| x.as_bool()) != Some(true) { return fail(account, format!("AStudio 领取失败：{}", jstr(&vc, "desc"))); }
    let pts = { let p = jnum(&popup, "payload.points"); if p > 0 { p } else { 0 } };
    res(account, "claimed", pts, format!("AStudio 领取成功 +{} 积分（通用积分 {}）", pts, total))
}

fn run_qoder(account: &Account) -> RunResult {
    use chrono::{Timelike, Utc, Datelike};
    let off = chrono::FixedOffset::east_opt(8 * 3600).unwrap();
    let now = Utc::now().with_timezone(&off);
    if now.hour() < 10 { return res(account, "not_yet", 0, "Qoder 每天北京时间 10:00 刷新活动轮次，请稍后再试"); }
    let pat = account.credential.trim().to_string();
    if pat.is_empty() { return res(account, "needs_login", 0, "请填写 Qoder 个人访问令牌 PAT"); }
    let intl = account.provider == "qoder-intl";
    let open = if intl { "https://openapi.qoder.sh" } else { "https://openapi.qoder.com.cn" };
    let (st, text) = match http("POST", &format!("{}/api/v1/jobToken/exchange", open), &[("accept", "application/json".into()), ("cosy-clienttype", "5".into()), ("cosy-version", "1.0.1".into()), ("user-agent", "Qoder".into())], Some(&json!({"personal_token": pat}).to_string())) { Ok(x) => x, Err(e) => return fail(account, e) };
    let vt = parse_json(&text);
    let token = jstr(&vt, "token");
    if st >= 400 || token.is_empty() { return res(account, "needs_login", 0, format!("Qoder PAT 无效或已过期（HTTP {}）", st)); }
    let headers = vec![("accept", "application/json".into()), ("authorization", format!("Bearer {}", token)), ("cosy-clienttype", "10".into()), ("user-agent", "Qoder".into())];
    let (st2, text2) = match http("GET", &format!("{}/sash/api/v1/me/campaigns", open), &headers, None) { Ok(x) => x, Err(e) => return fail(account, e) };
    if st2 == 401 || st2 == 403 { return res(account, "needs_login", 0, format!("Qoder 登录无效（HTTP {}）", st2)); }
    if st2 >= 400 { return fail(account, format!("Qoder 活动列表 HTTP {}", st2)); }
    let v = parse_json(&text2);
    let list = v.get("campaigns").or_else(|| v.pointer("/data/campaigns")).and_then(|x| x.as_array()).cloned().unwrap_or_default();
    let round_start = now.date_naive().and_hms_opt(10, 0, 0).unwrap().and_local_timezone(off).unwrap().timestamp();
    let mut claimable: Option<Value> = None; let mut claimed: Option<Value> = None;
    for c in &list {
        if c.get("actionType").and_then(|x| x.as_str()) != Some("CLAIM_BENEFIT") { continue; }
        let end = c.get("endAt").and_then(|x| x.as_str()).and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok()).map(|d| d.timestamp()).unwrap_or(i64::MAX);
        if end <= round_start { continue; }
        let cs = c.get("claimStatus").and_then(|x| x.as_str()).unwrap_or("");
        if cs.is_empty() || cs == "CLAIMABLE" { claimable = Some(c.clone()); } else if cs == "CLAIMED" { claimed = Some(c.clone()); }
        if claimable.is_some() { break; }
    }
    if let Some(c) = claimable {
        let id = { let a = jstr(&c, "campaignId"); if a.is_empty() { jstr(&c, "id") } else { a } };
        let mut h2 = headers.clone(); h2.push(("content-type", "application/json".into()));
        let (st3, text3) = match http("POST", &format!("{}/sash/api/v1/me/campaigns/{}/claim", open, id), &h2, Some("{}")) { Ok(x) => x, Err(e) => return fail(account, e) };
        let vc = parse_json(&text3);
        if st3 >= 400 { return fail(account, format!("Qoder 领取失败（HTTP {}）：{}", st3, jstr(&vc, "message"))); }
        if jbool(&vc, "data.replayed") { return res(account, "already_claimed", 0, "Qoder 今天已领取（replayed）"); }
        let status = jstr(&vc, "data.status");
        if status != "CLAIMED" && vc.get("data.success").and_then(|x| x.as_bool()) != Some(true) && status != "CLAIMED" && vc.get("success").and_then(|x| x.as_bool()) != Some(true) {
            // 上游部分网关直接在顶层返回 CLAIMED
            if vc.get("status").and_then(|x| x.as_str()) != Some("CLAIMED") { return fail(account, format!("Qoder 签到返回异常：{}", text3.chars().take(160).collect::<String>())); }
        }
        let pts = { let a = jnum(&vc, "data.benefit.amount"); if a > 0 { a } else { jnum(&c, "benefit.amount") } };
        return res(account, "claimed", pts, format!("Qoder 签到成功 +{} 积分", pts));
    }
    if let Some(c) = claimed {
        let pts = jnum(&c, "benefit.amount");
        return res(account, "already_claimed", pts, format!("Qoder 今天已签到 +{} 积分", pts));
    }
    res(account, "no_task", 0, "当前 Qoder 账号没有可领取的签到活动（可在官方客户端登录一次以开通）")
}

fn random_hex(n: usize) -> String {
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let seed = format!("{}-{}", t, std::process::id());
    let h: String = Sha256::digest(seed.as_bytes()).iter().map(|b| format!("{:02x}", b)).collect();
    h.chars().cycle().take(n).collect()
}

fn run_trae(account: &Account) -> RunResult {
    let raw = account.credential.trim();
    let token = raw.strip_prefix("Cloud-IDE-JWT ").or_else(|| raw.strip_prefix("Bearer ")).unwrap_or(raw).trim();
    if token.is_empty() { return res(account, "needs_login", 0, "请填写 Trae JWT 令牌"); }
    let make_headers = || vec![
        ("authorization", format!("Cloud-IDE-JWT {}", token)), ("user-agent", "VSCode 1.107.1 (TRAE SOLO CN)".into()),
        ("x-user-region", "CN".into()), ("package-type", "stable_cn".into()), ("x-lscbd-aid", "787976".into()),
        ("x-lscbd-platform", "windows".into()), ("app-version", "0.1.51".into()), ("accept", "*/*".into()),
        ("x-request-id", random_hex(32)), ("x-device-brand", "To be filled by O.E.M.".into()),
        ("x-device-type", "windows".into()), ("x-lgw-req-sdk-type", "3".into()),
    ];
    let (st, text) = match http("POST", "https://api.trae.cn/trae/api/v2/ug/checkin_credits/status", &make_headers(), Some("{}")) { Ok(x) => x, Err(e) => return fail(account, e) };
    if st == 401 || st == 403 { return res(account, "needs_login", 0, format!("Trae 登录无效或已过期（HTTP {}）", st)); }
    let v = parse_json(&text);
    let code = jnum(&v, "code");
    if code != 0 { return fail(account, format!("Trae 查询签到状态失败（code {}）：{}", code, jstr(&v, "message"))); }
    let d = if v.get("data").map(|x| x.is_object()).unwrap_or(false) { v.get("data").unwrap() } else { &v };
    let credits = d.get("credits").and_then(|x| x.as_i64()).unwrap_or(0) + d.get("extra_credits").and_then(|x| x.as_i64()).unwrap_or(0);
    if d.get("checked_in").and_then(|x| x.as_bool()) == Some(true) { return res(account, "already_claimed", credits, format!("Trae 今天已签到（+{} 积分）", credits)); }
    let (st2, text2) = match http("POST", "https://api.trae.cn/trae/api/v2/ug/checkin_credits/claim", &make_headers(), Some("{}")) { Ok(x) => x, Err(e) => return fail(account, e) };
    let vc = parse_json(&text2);
    if jnum(&vc, "code") != 0 { return fail(account, format!("Trae 签到失败（code {}：{}）", jnum(&vc, "code"), jstr(&vc, "message"))); }
    res(account, "claimed", credits, format!("Trae 签到成功 +{} 积分", credits))
}

fn run_buddy(account: &Account) -> RunResult {
    let token = account.credential.trim().trim_start_matches("Bearer ").to_string();
    if token.is_empty() { return res(account, "needs_login", 0, "请填写 WorkBuddy access_token"); }
    let intl = account.provider == "buddy-intl";
    let (endpoint, domain, pcode, ua) = if intl { ("https://www.workbuddy.ai", "www.workbuddy.ai", "workbuddy", "WorkBuddy/5.5.2 WorkBuddy AI/5.5.2 CLI/5.5.2") } else { ("https://copilot.tencent.com", "copilot.tencent.com", "codebuddy", "CodeBuddyIDE/1.106.1") };
    let headers = vec![("Authorization", format!("Bearer {}", token)), ("Accept", "application/json".into()), ("X-Domain", domain.into()), ("X-Product", "SaaS".into()), ("X-Product-Code", pcode.into()), ("User-Agent", ua.into())];
    let (st, text) = match http("POST", &format!("{}/v2/billing/meter/checkin-activity-status", endpoint), &headers, Some("{}")) { Ok(x) => x, Err(e) => return fail(account, e) };
    if st == 401 || st == 403 { return res(account, "needs_login", 0, format!("WorkBuddy 登录已失效（HTTP {}）", st)); }
    let v = parse_json(&text);
    if jnum(&v, "code") != 0 { return fail(account, format!("WorkBuddy 状态查询失败：{}", jstr(&v, "msg"))); }
    if v.pointer("/data/active").and_then(|x| x.as_bool()) == Some(false) { return res(account, "no_task", 0, "WorkBuddy 当前没有进行中的签到活动"); }
    if jbool(&v, "data.today_checked_in") { return res(account, "already_claimed", 0, format!("WorkBuddy 今天已签到（连续 {} 天）", jnum(&v, "data.streak_days"))); }
    let (_, text2) = match http("POST", &format!("{}/v2/billing/meter/daily-checkin", endpoint), &headers, Some("{}")) { Ok(x) => x, Err(e) => return fail(account, e) };
    let v2 = parse_json(&text2);
    let code = jnum(&v2, "code");
    let msg = { let a = jstr(&v2, "msg"); if a.is_empty() { jstr(&v2, "message") } else { a } };
    match code { 0 => { let credit = jnum(&v2, "data.credit"); res(account, "claimed", credit, format!("WorkBuddy 签到成功 +{} 积分", credit)) }, 10001 | 1001 => res(account, "already_claimed", 0, "WorkBuddy 今天已签到"), 1002 | 1003 => res(account, "no_task", 0, if msg.is_empty() { "当前无领取资格或活动已结束".into() } else { msg }), _ => fail(account, format!("WorkBuddy 领取失败（code {}）：{}", code, msg)) }
}

fn run_xhx(account: &Account) -> RunResult {
    let cred = account.credential.trim();
    if cred.is_empty() { return res(account, "needs_login", 0, "请填写 xhx_token 或 Cookie"); }
    let cookie = if cred.contains('=') { cred.to_string() } else { format!("xhx_token={}", cred) };
    let token = cookie_value(&cookie, "xhx_token");
    let token = if token.is_empty() { cookie.split(';').filter_map(|p| p.trim().split_once('=')).find(|(k, _)| k.trim().ends_with("raccoon_token")).map(|(_, v)| unquote(v)).unwrap_or_default() } else { token };
    let mut headers = vec![("accept", "application/json".into()), ("origin", "https://xiaohuanxiong.com".into()), ("referer", "https://xiaohuanxiong.com/work/home".into()), ("user-agent", UA_WIN.into()), ("cookie", cookie), ("x-client-platform", "web".into()), ("x-client-version", "v1.3.3".into()), ("x-client-device-id", format!("{}-{}-{}-{}-{}", &random_hex(8), &random_hex(4), &random_hex(4), &random_hex(4), &random_hex(12)))];
    if !token.is_empty() { headers.push(("authorization", format!("Bearer {}", token))); }
    let (st, text) = match http("GET", "https://xiaohuanxiong.com/api/web/points/v1/balance", &headers, None) { Ok(x) => x, Err(e) => return fail(account, e) };
    let vb = parse_json(&text);
    let code = jnum(&vb, "code");
    if st == 401 || code == 200001 || code == 200003 { return res(account, "needs_login", 0, "小浣熊登录已失效，请更新 xhx_token"); }
    if st >= 400 { return fail(account, format!("小浣熊余额接口异常（HTTP {}）", st)); }
    let available = jnum(&vb, "data.available_points");
    let (_, bills_text) = http("GET", "https://xiaohuanxiong.com/api/web/points/v2/bills?paging.limit=20&type=all", &headers, None).unwrap_or((0, "{}".into()));
    let bills = parse_json(&bills_text);
    let today = beijing_day();
    let has_grant = bills.pointer("/data/items").and_then(|x| x.as_array()).map(|items| items.iter().any(|it| {
        it.get("biz_type").and_then(|x| x.as_str()) == Some("daily_grant") && it.get("created_at").or_else(|| it.get("grant_at")).and_then(|x| x.as_str()).map(|s| s.starts_with(&today)).unwrap_or(false)
    })).unwrap_or(false);
    if has_grant { return res(account, "already_claimed", 0, format!("小浣熊今天积分已到账（可用 {}）", available)); }
    // 第一步：setting_info 激活当日 Web 会话
    let _ = http("GET", "https://xiaohuanxiong.com/api/web/office/v3/setting_info", &headers, None);
    // 第二步：grant
    let (st2, text2) = match http("POST", "https://xiaohuanxiong.com/api/web/desktop/v1/login/points/grant", &headers, Some("{}")) { Ok(x) => x, Err(e) => return fail(account, e) };
    let vg = parse_json(&text2);
    let c2 = jnum(&vg, "code");
    if st2 == 401 || c2 == 200001 || c2 == 200003 { return res(account, "needs_login", 0, "小浣熊登录已失效"); }
    if !(st2 < 400 && (c2 == 0 || c2 == 200)) { return fail(account, format!("小浣熊领取失败（HTTP {}，code {}）", st2, c2)); }
    let granted = vg.pointer("/data/granted").and_then(|x| x.as_bool()).unwrap_or(false);
    let pts = { let p = jnum(&vg, "data.popup.points"); if p > 0 { p } else { jnum(&vg, "data.points") } };
    if granted { res(account, "claimed", if pts > 0 { pts } else { 300 }, format!("小浣熊每日积分领取成功 +{}（可用 {}）", if pts > 0 { pts } else { 300 }, available)) }
    else { res(account, "already_claimed", 0, "小浣熊今天已领过（幂等返回 granted=false）") }
}

fn run_teleagent(account: &Account) -> RunResult {
    let cred = account.credential.trim();
    if cred.is_empty() { return res(account, "needs_login", 0, "请填写 operationToken 或 Cookie"); }
    let cookie = if cred.contains('=') { cred.to_string() } else { format!("operationToken={}", cred) };
    let token = { let t = cookie_value(&cookie, "operationToken"); if t.is_empty() { cookie_value(&cookie, "user_token") } else { t } };
    let origin = "https://agent.teleai.com.cn";
    let make_headers = || { let mut h = vec![("accept", "application/json".into()), ("origin", origin.into()), ("referer", format!("{}/teleagent", origin)), ("user-agent", UA_WIN.into()), ("x-app-version", "1.0.0".into()), ("x-os-type", "web".into()), ("x-channel-id", "web".into()), ("x-runtime-env", "prod".into()), ("x-timestamp", chrono::Utc::now().timestamp().to_string()), ("x-nonce", format!("{}-{}", random_hex(8), random_hex(8))), ("cookie", cookie.clone())]; if !token.is_empty() { h.push(("x-token", token.clone())); } h };
    let get_both = |rest: &str| -> Result<Value, String> {
        for p in [format!("/meter/super-agent/user/portal{}", rest), format!("/superCowork/sapi/user/portal{}", rest)] {
            match http("GET", &format!("{}{}", origin, p), &make_headers(), None) { Ok((st, t)) if st < 400 && t.trim_start().starts_with('{') => return Ok(parse_json(&t)), Ok((st, _)) if st == 401 => return Ok(json!({"__unauthorized": true})), Ok(_) => continue, Err(e) => return Err(e) }
        }
        Err("TeleAgent 接口无响应".into())
    };
    let uc = match get_both("/companyStore/userCenter") { Ok(v) => v, Err(e) => return fail(account, e) };
    if uc.get("__unauthorized").is_some() { return res(account, "needs_login", 0, "TeleAgent 登录已失效"); }
    let balance = { let a = jnum(&uc, "data.current_points_balance"); if a != 0 { a } else { jnum(&uc, "data.points_balance") } };
    let task = match get_both("/companyStore/v3/checkDayTask?theme=light") { Ok(v) => v, Err(e) => return fail(account, e) };
    if task.get("__unauthorized").is_some() { return res(account, "needs_login", 0, "TeleAgent 登录已失效"); }
    let activities = task.pointer("/data/activity_data").and_then(|x| x.as_array()).cloned().unwrap_or_default();
    let status_of = |it: &Value| -> String {
        let s = { let a = jstr(it, "action_status"); if a.is_empty() { jstr(it, "status") } else { a } }.to_lowercase();
        if ["completed", "claimed", "received", "done"].contains(&s.as_str()) { return "claimed".into(); }
        if ["incomplete", "not_joined", "fixed"].contains(&s.as_str()) { return "claimable".into(); }
        let txt = { let a = jstr(it, "action_text"); if a.is_empty() { jstr(it, "button_text") } else { a } };
        if txt.contains("已领") || txt.contains("已完成") || txt.contains("明日再来") { "claimed".into() } else if txt.contains("领取") || txt.contains("未领取") { "claimable".into() } else { "other".into() }
    };
    let pts_of = |it: &Value| -> i64 { for k in ["points_amount", "points", "reward_points", "points_value", "amount"] { let n = it.get(k).and_then(|x| x.as_i64()).unwrap_or(0); if n > 0 { return n; } } 0 };
    let mut claimed_titles = Vec::new(); let mut pts = 0; let mut any_claimed = false; let mut has_other = false;
    for it in &activities {
        if it.get("visible").and_then(|x| x.as_bool()) == Some(false) { continue; }
        if jstr(it, "action_type").to_lowercase() == "web" { continue; }
        let stt = status_of(it);
        if stt == "claimed" { any_claimed = true; has_other = true; continue; }
        if stt != "claimable" { has_other = true; continue; }
        let jump = jstr(it, "jump_url");
        if jump.is_empty() { continue; }
        let mut path = if jump.starts_with("http") { jump.clone() } else { jump.chars().skip_while(|c| *c != '/').collect::<String>() };
        if let Some(rest) = path.strip_prefix("/superCowork/sapi") { path = rest.to_string(); }
        let candidates = if jump.starts_with("http") { vec![jump.clone()] } else { vec![format!("{}/superCowork/sapi{}", origin, path), format!("{}/meter/super-agent{}", origin, path), format!("{}{}", origin, path)] };
        let mut done = false;
        for url in candidates {
            if let Ok((st, t)) = http("GET", &url, &make_headers(), None) {
                if st == 401 { return res(account, "needs_login", 0, "TeleAgent 登录已失效"); }
                if st < 400 && t.trim_start().starts_with('{') {
                    let vj = parse_json(&t);
                    if vj.get("success").map(|x| x.as_bool() == Some(false)).unwrap_or(false) { continue; }
                    let p = { let a = pts_of(it); if a > 0 { a } else { pts_of(vj.get("data").unwrap_or(&Value::Null)) } };
                    pts += p; claimed_titles.push(jstr(it, "activity_title")); any_claimed = true; done = true; break;
                }
            }
        }
        if !done { has_other = true; }
    }
    if !claimed_titles.is_empty() { return res(account, "claimed", pts, format!("TeleAgent 领取成功：{} +{} 积分（余额 {}）", claimed_titles.join("、"), pts, balance)); }
    if any_claimed { return res(account, "already_claimed", 0, format!("TeleAgent 今天的奖励已领（余额 {}）", balance)); }
    if has_other { return res(account, "not_yet", 0, "TeleAgent 有活动但暂不可领或未拿到结果，稍后再试"); }
    res(account, "no_task", 0, "TeleAgent 当前没有可领取的福利社活动")
}

fn run_lobsterai(account: &Account) -> RunResult {
    let raw = account.credential.trim().trim_start_matches("Bearer ").to_string();
    if raw.is_empty() { return res(account, "needs_login", 0, "请填写 LobsterAI accessToken"); }
    let base = "https://lobsterai-server.youdao.com";
    let api = |path: &str, method: &str, body: Option<&str>| -> Result<(u16, Value), String> {
        let mut h = vec![("Accept", "application/json".into()), ("Cache-Control", "no-store".into()), ("Authorization", format!("Bearer {}", raw))];
        if method == "POST" { h.push(("Content-Type", "application/json".into())); }
        let x = http(method, &format!("{}{}", base, path), &h, body)?;
        Ok((x.0, parse_json(&x.1)))
    };
    let version = "2026.12.17";
    let (st, vs) = match api(&format!("/api/client-activities/slot?placement=desktop_sidebar&clientVersion={}&containerApiVersion=2&platform=linux", version), "GET", None) { Ok(x) => x, Err(e) => return fail(account, e) };
    if jnum(&vs, "code") != 0 { return fail(account, format!("读取 LobsterAI 活动位失败（HTTP {}）：{}", st, jstr(&vs, "message"))); }
    if jstr(&vs, "data.slotState") != "available" || !vs.pointer("/data/activity").map(|x| x.is_object()).unwrap_or(false) { return res(account, "no_task", 0, "LobsterAI 当前没有进行中的签到活动"); }
    let code = jstr(&vs, "data.activity.activityCode");
    let rev = jnum(&vs, "data.activity.configRevision");
    let (st2, vc) = match api(&format!("/api/client-activities/{}/context?configRevision={}", code, rev), "GET", None) { Ok(x) => x, Err(e) => return fail(account, e) };
    if st2 == 401 || jnum(&vc, "code") == 40100 || vc.pointer("/data/authenticated").and_then(|x| x.as_bool()) == Some(false) { return res(account, "needs_login", 0, "LobsterAI 登录已过期，请更新 accessToken"); }
    if st2 >= 400 || jnum(&vc, "code") != 0 { return fail(account, format!("LobsterAI 读取签到状态失败：{}", jstr(&vc, "message"))); }
    let lifecycle = jstr(&vc, "data.lifecycleState");
    if lifecycle == "not_started" { return res(account, "not_yet", 0, "LobsterAI 今天这轮签到还没开始，稍后再试"); }
    if !lifecycle.is_empty() && lifecycle != "active" { return res(account, "no_task", 0, "LobsterAI 当前没有进行中的签到活动"); }
    let state = vc.pointer("/data/state").cloned().unwrap_or(Value::Null);
    let reward = jnum(&state, "rewardCredits");
    let claimed_days = jnum(&state, "claimedDays");
    if jbool(&state, "claimedToday") { return res(account, "already_claimed", 0, format!("LobsterAI 今天已签（累计 {} 天）", claimed_days)); }
    if jbool(&state, "completed") { return res(account, "already_claimed", 0, "LobsterAI 活动已完成"); }
    if let Some(actions) = vc.pointer("/data/actions").and_then(|x| x.as_array()) { if !actions.iter().any(|a| a.as_str() == Some("check_in")) { return res(account, "not_yet", 0, "LobsterAI 今天暂时还不能领，稍后再试"); } }
    let ctx_rev = { let r = jnum(&vc, "data.configRevision"); if r > 0 { r } else { rev } };
    let body = json!({"configRevision": ctx_rev, "idempotencyKey": format!("lobsterai-{}", random_hex(32)), "payload": {}}).to_string();
    let (st3, va) = match api(&format!("/api/client-activities/{}/actions/check_in", code), "POST", Some(&body)) { Ok(x) => x, Err(e) => return fail(account, e) };
    let c3 = jnum(&va, "code");
    if st3 == 401 || c3 == 40100 || c3 == 51102 { return res(account, "needs_login", 0, "LobsterAI 登录已过期，请重新登录"); }
    if c3 == 51104 || jbool(&va, "data.replayed") { return res(account, "already_claimed", 0, "LobsterAI 今天已签（replayed）"); }
    if c3 == 51101 || c3 == 51100 { return res(account, "no_task", 0, "LobsterAI 当前没有进行中的签到活动"); }
    if st3 >= 400 || c3 != 0 { return fail(account, format!("LobsterAI 签到失败：{}", jstr(&va, "message"))); }
    let pts = { let a = jnum(&va, "data.result.creditsGranted"); if a > 0 { a } else { reward } };
    res(account, "claimed", pts, format!("LobsterAI 签到成功 +{} 积分", pts))
}

// ── 华为云 SDK-HMAC-SHA256 ──
fn sha256_hex(data: &[u8]) -> String { Sha256::digest(data).iter().map(|b| format!("{:02x}", b)).collect() }
fn hmac_sha256(key: &[u8], data: &[u8]) -> Vec<u8> {
    let mut k = [0u8; 64];
    if key.len() > 64 { let d = Sha256::digest(key); k[..32].copy_from_slice(&d); } else { k[..key.len()].copy_from_slice(key); }
    let mut ipad = [0x36u8; 64]; let mut opad = [0x5cu8; 64];
    for i in 0..64 { ipad[i] ^= k[i]; opad[i] ^= k[i]; }
    let mut inner = Sha256::new(); inner.update(ipad); inner.update(data); let ih = inner.finalize();
    let mut outer = Sha256::new(); outer.update(opad); outer.update(ih); outer.finalize().to_vec()
}
fn codearts_request(ak: &str, sk: &str, st: &str, method: &str, url: &str, body: Option<&str>) -> Result<(u16, String), String> {
    let u: ureq::http::Uri = url.parse().map_err(|e| format!("URL 错误：{}", e))?;
    let host = u.authority().map(|a| a.to_string()).unwrap_or_default();
    let path = u.path_and_query().map(|p| p.path().to_string()).unwrap_or_else(|| "/".into());
    let query = u.query().unwrap_or("");
    let mut uri = path.clone(); if !uri.ends_with('/') { uri.push('/'); }
    let date = chrono::Utc::now().format("%Y%m%dT%H%M%SZ").to_string();
    let payload_hash = sha256_hex(body.unwrap_or("").as_bytes());
    let mut signed: Vec<(String, String)> = vec![("host".into(), host), ("x-sdk-content-sha256".into(), payload_hash.clone()), ("x-sdk-date".into(), date.clone()), ("x-security-token".into(), st.to_string())];
    if !method.eq_ignore_ascii_case("GET") { signed.push(("content-type".into(), "application/json".into())); }
    signed.sort_by(|a, b| a.0.cmp(&b.0));
    let canon_headers = signed.iter().map(|(k, v)| format!("{}:{}", k, v)).collect::<Vec<_>>().join("\n");
    let signed_headers = signed.iter().map(|(k, _)| k.clone()).collect::<Vec<_>>().join(";");
    let canonical = format!("{}\n{}\n{}\n{}\n\n{}\n{}", method, uri, query, canon_headers, signed_headers, payload_hash);
    let string_to_sign = format!("SDK-HMAC-SHA256\n{}\n{}", date, sha256_hex(canonical.as_bytes()));
    let sig = hmac_sha256(sk.as_bytes(), string_to_sign.as_bytes()).iter().map(|b| format!("{:02x}", b)).collect::<String>();
    let auth = format!("SDK-HMAC-SHA256 Access={},SignedHeaders={},Signature={}", ak, signed_headers, sig);
    let mut headers: Vec<(&str, String)> = vec![("Authorization", auth), ("Agent-Type", "PromptCenter".into()), ("X-Language", "zh-cn".into()), ("content-type", "application/json".into())];
    for (k, v) in &signed { if k == "x-sdk-date" || k == "x-sdk-content-sha256" || k == "x-security-token" { headers.push((k.as_str(), v.clone())); } }
    http(method, url, &headers, body)
}
fn codearts_unwrap(v: &Value) -> Result<Value, String> {
    let code = v.get("code").and_then(|x| x.as_i64()).unwrap_or(0);
    if code != 0 { return Err(format!("CodeArts 业务码 {}：{}", code, jstr(v, "message"))); }
    Ok(v.get("data").cloned().unwrap_or_else(|| v.clone()))
}
fn run_codearts(account: &Account) -> RunResult {
    let parts: Vec<&str> = account.credential.trim().split(',').map(|s| s.trim()).collect();
    if parts.len() < 2 || parts[0].is_empty() || parts[1].is_empty() { return res(account, "needs_login", 0, "格式应为 AK,SK[,SecurityToken]"); }
    let (ak, sk, st) = (parts[0], parts[1], parts.get(2).copied().unwrap_or(""));
    let base = "https://snap-access.cn-north-4.myhuaweicloud.com";
    let (status, text) = match codearts_request(ak, sk, st, "GET", &format!("{}/snap-manager/v1/statistics/plugin", base), None) { Ok(x) => x, Err(e) => return fail(account, e) };
    if status == 401 || status == 403 { return res(account, "needs_login", 0, format!("CodeArts 凭据无效（HTTP {}）", status)); }
    let v = parse_json(&text);
    let info = match codearts_unwrap(&v) { Ok(x) => x, Err(e) => return fail(account, e) };
    let is_credit = truthy(info.pointer("/package/is_credit_package"));
    let is_token = truthy(info.pointer("/package/is_token_package"));
    if !is_credit { return res(account, "no_task", 0, if is_token { "Token 计费账户，不在积分活动范围" } else { "非积分计费账户，不在积分活动范围" }); }
    let (status, text) = match codearts_request(ak, sk, st, "GET", &format!("{}/v1/ops/delivery?channel=IDE", base), None) { Ok(x) => x, Err(e) => return fail(account, e) };
    if status == 401 || status == 403 { return res(account, "needs_login", 0, "CodeArts 凭据无效"); }
    let v = parse_json(&text);
    let data = match codearts_unwrap(&v) { Ok(x) => x, Err(e) => return fail(account, e) };
    let items = data.get("items").and_then(|x| x.as_array()).cloned().unwrap_or_default();
    let Some(act) = items.iter().find(|it| it.get("type").and_then(|x| x.as_str()) == Some("USER_LOGIN")) else { return res(account, "no_task", 0, "未找到 CodeArts 每日签到活动"); };
    let claimable = act.get("claimable").and_then(|x| x.as_bool()).unwrap_or(false);
    let status_s = act.get("status").and_then(|x| x.as_str()).unwrap_or("");
    let campaign = act.get("campaignId").map(|x| match x { Value::String(s) => s.clone(), other => other.to_string() }).unwrap_or_default();
    if !claimable { return if ["CLAIMED", "CONFIRMED", "CONSUMED"].contains(&status_s) { res(account, "already_claimed", 0, "CodeArts 今天已签到") } else { res(account, "no_task", 0, format!("CodeArts 当前不可领取（status={}）", status_s)) }; }
    if campaign.is_empty() || campaign == "null" { return fail(account, "CodeArts 活动缺少 campaignId"); }
    let cbody = json!({"campaignId": campaign, "channel": "IDE"}).to_string();
    let (status, text) = match codearts_request(ak, sk, st, "POST", &format!("{}/v1/ops/claim", base), Some(&cbody)) { Ok(x) => x, Err(e) => return fail(account, e) };
    let v = parse_json(&text);
    let claim = match codearts_unwrap(&v) { Ok(x) => x, Err(e) => return fail(account, e) };
    if let Some(bid) = claim.get("id") { if !bid.is_null() { let fbody = json!({"campaignId": campaign}).to_string(); let _ = codearts_request(ak, sk, st, "POST", &format!("{}/v1/ops/confirm", base), Some(&fbody)); } }
    let pts = { let mut p = 0; for k in ["benefitAmount", "credit", "credits", "creditAmount", "amount"] { p = claim.get(k).and_then(|x| x.as_i64()).unwrap_or(0); if p > 0 { break; } } if p > 0 { p } else { act.get("benefitAmount").or_else(|| act.get("amount")).or_else(|| act.get("creditAmount")).and_then(|x| x.as_i64()).unwrap_or(0) } };
    res(account, "claimed", pts, format!("CodeArts 签到成功 +{} 积分", pts))
}

fn run_custom(account: &Account) -> RunResult {
    let v: Value = match serde_json::from_str(account.credential.trim()) { Ok(v) => v, Err(e) => return fail(account, format!("DIY 定义不是合法 JSON：{}", e)) };
    let url = jstr(&v, "checkin.url");
    if url.is_empty() { return fail(account, "DIY 定义缺少 checkin.url"); }
    let method = { let m = jstr(&v, "checkin.method").to_uppercase(); if m.is_empty() { "POST".into() } else { m } };
    let mut headers: Vec<(String, String)> = vec![];
    if let Some(hm) = v.pointer("/checkin/headers").and_then(|x| x.as_object()) {
        for (k, hv) in hm { let mut s = match hv { Value::String(s) => s.clone(), other => other.to_string() }; s = s.replace("{{cookie}}", &account.credential); headers.push((k.clone(), s)); }
    }
    // 如果 status.claimedPath 表明今天已领，先查状态
    if let Some(surl) = { let s = jstr(&v, "status.url"); if s.is_empty() { None } else { Some(s) } } {
        let cp = jstr(&v, "status.claimedPath");
        if !cp.is_empty() {
            let hdrs: Vec<(&str, String)> = headers.iter().map(|(k, val)| (k.as_str(), val.clone())).collect();
            if let Ok((st, t)) = http("GET", &surl, &hdrs, None) {
                if st < 400 {
                    let sv = parse_json(&t);
                    if json_path(&sv, &cp).map(|x| x == &Value::Bool(true) || x.as_i64() == Some(1)).unwrap_or(false) {
                        let pp = jstr(&v, "status.pointsPath");
                        let pts = if pp.is_empty() { 0 } else { jnum(&sv, &pp) };
                        return res(account, "already_claimed", pts, format!("DIY 服务今日已签到{}", if pts > 0 { format!(" +{}", pts) } else { String::new() }));
                    }
                }
            }
        }
    }
    let hdrs: Vec<(&str, String)> = headers.iter().map(|(k, val)| (k.as_str(), val.clone())).collect();
    let body = v.get("checkin.body").map(|b| if let Some(s) = b.as_str() { s.to_string() } else { b.to_string() });
    let (st, text) = match http(&method, &url, &hdrs, body.as_deref()) { Ok(x) => x, Err(e) => return fail(account, e) };
    if st >= 400 { return fail(account, format!("DIY 签到 HTTP {}", st)); }
    let rv = parse_json(&text);
    if rv.is_null() { return fail(account, "DIY 签到返回非 JSON"); }
    let sp = jstr(&v, "successPath");
    if !sp.is_empty() {
        let want = v.get("successValue").cloned().unwrap_or(Value::Null);
        let got = json_path(&rv, &sp).cloned().unwrap_or(Value::Null);
        if got.to_string() != want.to_string() && got.as_str() != want.as_str() { return fail(account, format!("DIY 签到未成功：{}={}", sp, got)); }
    }
    let mut pts = 0;
    for k in ["data.points", "data.reward", "points", "reward"] { pts = jnum(&rv, k); if pts > 0 { break; } }
    res(account, "claimed", pts, format!("DIY 签到成功{}", if pts > 0 { format!(" +{} 积分", pts) } else { String::new() }))
}

// ── Epic 每周免费游戏（公共接口，无需登录） ──
#[derive(Clone, Debug, Serialize)]
pub struct EpicGame { pub title: String, pub description: String, pub url: String, pub end: String, pub original_price: String }
pub fn epic_free_games() -> Result<Vec<EpicGame>, String> {
    let url = "https://store-site-backend-static-ipv4.ak.epicgames.com/freeGamesPromotions?locale=zh-CN&country=CN&allowCountries=CN";
    let (st, text) = http("GET", url, &[("Accept", "application/json".into()), ("User-Agent", UA_WIN.into())], None)?;
    if st >= 400 { return Err(format!("Epic 接口 HTTP {}", st)); }
    let v = parse_json(&text);
    let list = v.pointer("/data/Catalog/searchStoreElements/elements").and_then(|x| x.as_array()).cloned().unwrap_or_default();
    let mut out = vec![];
    for el in list {
        let title = el.get("title").and_then(|x| x.as_str()).unwrap_or("").to_string();
        if title.is_empty() { continue; }
        let current = el.pointer("/promotions/promotionalOffers").and_then(|x| x.as_array()).map(|a| !a.is_empty()).unwrap_or(false);
        if !current { continue; }
        let offer = el.pointer("/promotions/promotionalOffers/0/promotionalOffers/0");
        let start = offer.and_then(|o| o.get("startDate")).and_then(|x| x.as_str()).unwrap_or("");
        let end_raw = offer.and_then(|o| o.get("endDate")).and_then(|x| x.as_str()).unwrap_or("");
        // 只展示当前正在赠送的（start <= now < end）
        let now = chrono::Utc::now();
        let in_window = chrono::DateTime::parse_from_rfc3339(start).ok().map(|d| d.with_timezone(&chrono::Utc) <= now).unwrap_or(true)
            && chrono::DateTime::parse_from_rfc3339(end_raw).ok().map(|d| d.with_timezone(&chrono::Utc) > now).unwrap_or(true);
        if !in_window { continue; }
        let desc = el.get("description").and_then(|x| x.as_str()).unwrap_or("").chars().take(140).collect::<String>();
        let orig = el.pointer("/price/totalPrice/discountPrice").and_then(|x| x.as_i64()).unwrap_or(0);
        let slug = el.get("productSlug").or_else(|| el.get("urlSlug")).and_then(|x| x.as_str()).unwrap_or("").to_string();
        let url = if slug.is_empty() { "https://store.epicgames.com/zh-CN/free-games".into() } else { format!("https://store.epicgames.com/zh-CN/p/{}", slug) };
        let end = chrono::DateTime::parse_from_rfc3339(end_raw).ok().map(|d| d.with_timezone(&chrono::FixedOffset::east_opt(8 * 3600).unwrap()).format("%m-%d %H:%M").to_string()).unwrap_or_default();
        out.push(EpicGame { title, description: desc, url, end, original_price: if orig > 0 { format!("¥{:.0}", orig as f64 / 100.0) } else { "原价未知".into() } });
    }
    Ok(out)
}

pub fn print_help() {
    println!("签到中心 · dsh-checkin-all 原生移植 v{}（纯 Rust + GTK3）\n", CHECKIN_VERSION);
    for l in [
        "  doubao-desktop --checkin-open                         在主程序内打开「签到中心」窗口",
        "  doubao-desktop --checkin-gui                          仅启动签到中心独立窗口",
        "  doubao-desktop --checkin-list                         查看账号池与最近结果",
        "  doubao-desktop --checkin-providers                    列出内置服务及凭据格式",
        "  doubao-desktop --checkin-add PROVIDER NAME CREDENTIAL 添加账号（doubao 的 CREDENTIAL 可为空串）",
        "  doubao-desktop --checkin-remove ID                    删除账号",
        "  doubao-desktop --checkin-run [--all|--account ID] [--dry-run]  执行签到",
        "  doubao-desktop --checkin-history [N]                  查看最近 N 条签到记录",
        "  doubao-desktop --checkin-epic                         查看 Epic 本周免费游戏",
    ] { println!("{}", l); }
    println!("\n数据：~/.config/doubao-desktop/checkin.json（0600，可用 DOUBAO_CHECKIN_DIR 指定目录）。");
    println!("说明：MiniMax Code 与 OfficeAce 的凭据/签名为 OAuth 设备码与 DPoP，需要交互式登录流程，本版暂未内置。");
}

fn arg_after(args: &[String], flag: &str) -> Option<String> { args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1).cloned()) }

pub fn cli(args: &[String]) -> Option<i32> {
    match args[1].as_str() {
        "--checkin-help" | "--checkin" => { print_help(); Some(0) }
        "--checkin-open" | "--checkin-gui" => None,
        "--checkin-providers" => { for p in providers() { println!("{}\t{}\t{}", p.id, p.name, p.hint); } Some(0) }
        "--checkin-add" => {
            let provider = args.get(2).cloned().unwrap_or_default();
            let name = args.get(3).cloned().unwrap_or_default();
            let cred = args.get(4).cloned().unwrap_or_default();
            if !providers().iter().any(|p| p.id == provider) || name.is_empty() { eprintln!("用法：--checkin-add PROVIDER NAME CREDENTIAL（PROVIDER 见 --checkin-providers）"); return Some(2); }
            let mut data = load();
            let a = Account { id: new_id(), provider, name: name.clone(), credential: cred, enabled: true, last_outcome: String::new(), last_message: String::new(), last_points: 0, last_day: String::new(), streak: 0 };
            println!("已添加账号：{}（{}）", a.name, a.id);
            data.accounts.push(a);
            if let Err(e) = save(&data) { eprintln!("保存失败：{}", e); return Some(2); }
            Some(0)
        }
        "--checkin-remove" => {
            let id = args.get(2).cloned().unwrap_or_default();
            let mut data = load();
            let before = data.accounts.len(); data.accounts.retain(|a| a.id != id);
            if data.accounts.len() == before { eprintln!("未找到账号 {}", id); return Some(2); }
            let _ = save(&data); println!("已删除 {}", id); Some(0)
        }
        "--checkin-list" => {
            let data = load();
            println!("签到中心 v{} · 账号 {} 个 · 自动签到={} · 时间={}", CHECKIN_VERSION, data.accounts.len(), if data.enabled { "开" } else { "关" }, data.time);
            for a in &data.accounts {
                let p = provider_meta(&a.provider);
                println!("  {}  {}（{}）  启用={}  最近={}  {}  积分={}  连续={}  {}", a.id, a.name, p.name, if a.enabled { "是" } else { "否" }, if a.last_outcome.is_empty() { "未运行" } else { &a.last_outcome }, a.last_day, a.last_points, a.streak, a.last_message);
            }
            Some(0)
        }
        "--checkin-run" => {
            let dry = args.iter().any(|a| a == "--dry-run");
            let results = if let Some(id) = arg_after(args, "--account") {
                match run_one_stored(&id, dry) { Some(r) => vec![r], None => { eprintln!("未找到账号 {}", id); return Some(2); } }
            } else { run_all(dry) };
            let mut claimed = 0; let mut already = 0; let mut bad = 0;
            for r in &results {
                println!("[{}] {}（{}）{} {}", r.outcome, r.name, provider_meta(&r.provider).name, if r.points > 0 { format!("+{}", r.points) } else { String::new() }, r.message);
                match r.outcome.as_str() { "claimed" => claimed += 1, "already_claimed" => already += 1, "failed" | "needs_login" => bad += 1, _ => {} }
            }
            println!("\n汇总：成功签到 {}，今日已签 {}，失败/需登录 {}，共 {}", claimed, already, bad, results.len());
            Some(if bad > 0 && claimed + already == 0 { 2 } else { 0 })
        }
        "--checkin-history" => {
            let n = args.get(2).and_then(|s| s.parse::<usize>().ok()).unwrap_or(20);
            let data = load();
            for r in data.history.iter().rev().take(n) { println!("{}  {}（{}）  {}  +{}  {}", r.at, r.name, provider_meta(&r.provider).name, r.outcome, r.points, r.message); }
            Some(0)
        }
        "--checkin-epic" => {
            match epic_free_games() {
                Ok(list) => { println!("Epic 本周免费游戏（{} 款）：", list.len()); for g in list { println!("  {}  原价 {}  截止 {}  {}\n    {}", g.title, g.original_price, g.end, g.url, g.description); } Some(0) }
                Err(e) => { eprintln!("Epic 查询失败：{}", e); Some(2) }
            }
        }
        _ => None,
    }
}
