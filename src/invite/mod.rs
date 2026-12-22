//! 小豆邀请码中心 · 聚合 Ss-miao/xiaodou-codes（接力豆实时看板）与
//! KEithwy1030/xiaodou-invite-code（小豆指南公开码池）的纯 Rust 原生实现。
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::time::Duration;

pub mod ui;

pub const INVITE_VERSION: &str = "1.0.0";
const SUMMARY_URL: &str = "https://jielidou.xyz/api/summary.json";
const SUMMARY_FALLBACK: &str = "https://raw.githubusercontent.com/Ss-miao/xiaodou-codes/main/data/live.json";
const CODES_URL: &str = "https://www.xiaodouzhinan.com/api/codes";
const CODES_FALLBACK: &str = "https://raw.githubusercontent.com/KEithwy1030/xiaodou-invite-code/main/data/codes.json";
const UA: &str = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

fn agent() -> ureq::Agent {
    let mut cfg = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(20))).http_status_as_error(false);
    let tls = ureq::tls::TlsConfig::builder().root_certs(ureq::tls::RootCerts::PlatformVerifier).build();
    cfg = cfg.tls_config(tls);
    cfg.build().into()
}
fn get_json(url: &str) -> Result<Value, String> {
    let ag = agent();
    let mut resp = ag.get(url).header("User-Agent", UA).header("Accept", "application/json").call().map_err(|e| format!("网络请求失败：{}", e))?;
    let st = resp.status().as_u16();
    let text = resp.body_mut().read_to_string().map_err(|e| format!("读取响应失败：{}", e))?;
    if st >= 400 { return Err(format!("HTTP {}：{}", st, text.chars().take(120).collect::<String>())); }
    serde_json::from_str(&text).map_err(|e| format!("JSON 解析失败：{}", e))
}
fn fetch_first(urls: &[&str]) -> Result<Value, String> {
    let mut err = String::new();
    for u in urls { match get_json(u) { Ok(v) => return Ok(v), Err(e) => err = format!("{}（{}）", u, e) } }
    Err(err)
}

#[derive(Clone, Debug, Serialize, Default)]
pub struct PoolProject {
    pub slug: String,
    pub name: String,
    pub badge: String,
    pub tagline: String,
    pub url: String,
    pub reward_label: String,
    pub valid_codes: i64,
    pub remaining: i64,
    pub total_activated: i64,
    pub total_completed_returns: i64,
    pub return_rate: f64,
}

#[derive(Clone, Debug, Serialize, Default)]
pub struct Activity {
    pub kind: String,
    pub number: String,
    pub nickname: String,
    pub shares: i64,
    pub at: String,
}

#[derive(Clone, Debug, Serialize, Default)]
pub struct InviteCode {
    pub code: String,
    pub found_at: String,
    pub expires_at: String,
    pub up: i64,
    pub down: i64,
    pub likely_expired: bool,
}

#[derive(Clone, Debug, Serialize, Default)]
pub struct SummaryData {
    pub site_name: String,
    pub tagline: String,
    pub target_name: String,
    pub target_official_url: String,
    pub live_valid: i64,
    pub live_remaining: i64,
    pub live_activated: i64,
    pub live_returned: i64,
    pub return_rate: f64,
    pub projects: Vec<PoolProject>,
    pub activities: Vec<Activity>,
    pub qq_group: String,
    pub updated_at: String,
    pub source: String,
}

#[derive(Clone, Debug, Serialize, Default)]
pub struct CodesData {
    pub codes: Vec<InviteCode>,
    pub updated_at: String,
    pub source: String,
}

fn s(v: &Value, k: &str) -> String { v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string() }
fn n(v: &Value, k: &str) -> i64 { v.get(k).and_then(|x| x.as_i64()).or_else(|| v.get(k).and_then(|x| x.as_f64()).map(|f| f as i64)).unwrap_or(0) }
fn f(v: &Value, k: &str) -> f64 { v.get(k).and_then(|x| x.as_f64()).unwrap_or(0.0) }

pub fn fetch_summary() -> Result<SummaryData, String> {
    let (v, source) = match get_json(SUMMARY_URL) { Ok(v) => (v, SUMMARY_URL.to_string()), Err(_) => (fetch_first(&[SUMMARY_FALLBACK])?, SUMMARY_FALLBACK.to_string()) };
    let mut out = SummaryData { source, ..Default::default() };
    out.site_name = { let a = s(&v, "name"); if a.is_empty() { "接力豆".into() } else { a } };
    out.tagline = s(&v, "tagline");
    let tp = v.get("targetProduct").cloned().unwrap_or(Value::Null);
    out.target_name = s(&tp, "name");
    out.target_official_url = s(&tp, "officialUrl");
    let lp = v.get("livePool").cloned().unwrap_or(Value::Null);
    out.live_valid = n(&lp, "validCodes");
    out.live_remaining = n(&lp, "remainingActivations");
    out.live_activated = n(&lp, "totalActivated");
    out.live_returned = n(&lp, "totalCompletedReturns");
    out.return_rate = f(&lp, "returnRatePercent");
    if let Some(arr) = v.get("projects").and_then(|x| x.as_array()) {
        for p in arr {
            out.projects.push(PoolProject { slug: s(p, "slug"), name: s(p, "name"), badge: s(p, "badge"), tagline: s(p, "tagline"), url: s(p, "url"), reward_label: s(p, "rewardLabel"), valid_codes: n(p, "validCodes"), remaining: n(p, "remainingActivations"), total_activated: n(p, "totalActivated"), total_completed_returns: n(p, "totalCompletedReturns"), return_rate: f(p, "returnRatePercent") });
        }
    }
    if let Some(arr) = v.get("recentActivity").and_then(|x| x.as_array()) {
        for a in arr {
            out.activities.push(Activity { kind: s(a, "type"), number: s(a, "number"), nickname: s(a, "nickname"), shares: n(a, "shares"), at: s(a, "at") });
        }
    }
    out.qq_group = v.pointer("/community/qqGroup").and_then(|x| x.as_str()).unwrap_or("").to_string();
    out.updated_at = s(&v, "updatedAt");
    Ok(out)
}

pub fn fetch_codes() -> Result<CodesData, String> {
    let (v, source) = match get_json(CODES_URL) { Ok(v) => (v, CODES_URL.to_string()), Err(_) => (fetch_first(&[CODES_FALLBACK])?, CODES_FALLBACK.to_string()) };
    let mut out = CodesData { source, ..Default::default() };
    out.updated_at = { let a = s(&v, "updated_at"); if a.is_empty() { s(&v, "updatedAt") } else { a } };
    let list = v.get("codes").and_then(|x| x.as_array()).cloned().unwrap_or_default();
    for c in list {
        let code = s(&c, "code");
        if code.is_empty() { continue; }
        out.codes.push(InviteCode { code, found_at: s(&c, "found_at"), expires_at: s(&c, "expires_at"), up: n(&c, "up"), down: n(&c, "down"), likely_expired: c.get("likely_expired").and_then(|x| x.as_bool()).unwrap_or(false) });
    }
    // 未过期的排前面，其次按发现时间倒序
    out.codes.sort_by(|a, b| a.likely_expired.cmp(&b.likely_expired).then_with(|| b.found_at.cmp(&a.found_at)));
    Ok(out)
}

pub fn fmt_time(raw: &str) -> String {
    chrono::DateTime::parse_from_rfc3339(raw).ok().map(|d| d.with_timezone(&chrono::FixedOffset::east_opt(8 * 3600).unwrap()).format("%m-%d %H:%M").to_string()).unwrap_or_else(|| raw.chars().take(16).collect())
}
pub fn activity_label(kind: &str) -> &'static str {
    match kind { "return" => "归还", "claim" => "领取", "donate" => "捐赠", "seed" => "放码", "join" => "加入", _ => "动态" }
}

pub fn print_help() {
    println!("小豆邀请码中心 · 两上游聚合原生版 v{}（纯 Rust + GTK3）\n", INVITE_VERSION);
    for l in [
        "  doubao-desktop --invite-open       在主程序内打开「小豆邀请码」窗口",
        "  doubao-desktop --invite-gui        仅启动小豆邀请码独立窗口",
        "  doubao-desktop --invite-summary    输出接力豆实时看板摘要（实时池/项目/最近动态）",
        "  doubao-desktop --invite-codes      输出小豆指南公开码池（[--json] 输出原始结构）",
    ] { println!("{}", l); }
    println!("\n数据源（实时）：https://jielidou.xyz/api/summary.json 、 https://www.xiaodouzhinan.com/api/codes；失败时回退 GitHub 仓库快照。");
    println!("说明：邀请码为一次性/限时码，若领取失败请点「打开领码页」查看最新页面或使用官方入口。");
}

pub fn cli(args: &[String]) -> Option<i32> {
    match args[1].as_str() {
        "--invite-help" | "--invite" => { print_help(); Some(0) }
        "--invite-open" | "--invite-gui" => None,
        "--invite-summary" => {
            match fetch_summary() {
                Ok(d) => {
                    println!("{} · {}", d.site_name, d.tagline);
                    println!("实时池：有效码 {} · 剩余名额 {} · 累计激活 {} · 已归还 {} · 归还率 {:.1}%", d.live_valid, d.live_remaining, d.live_activated, d.live_returned, d.return_rate);
                    println!("更新：{}（源：{}）", d.updated_at, d.source);
                    println!("\n项目：");
                    for p in &d.projects { println!("  [{}] {} · 有效码 {} · 剩余 {} · 奖励 {} · {}", p.slug, p.name, p.valid_codes, p.remaining, p.reward_label, p.url); }
                    println!("\n最近动态：");
                    for a in d.activities.iter().take(10) { println!("  {} {} {} {}", activity_label(&a.kind), a.number, a.nickname, fmt_time(&a.at)); }
                    Some(0)
                }
                Err(e) => { eprintln!("获取失败：{}", e); Some(2) }
            }
        }
        "--invite-codes" => {
            match fetch_codes() {
                Ok(d) => {
                    if args.iter().any(|a| a == "--json") { println!("{}", serde_json::to_string_pretty(&d).unwrap_or_default()); return Some(0); }
                    println!("小豆指南公开码池 · {} 个 · 更新 {}（源：{}）", d.codes.len(), d.updated_at, d.source);
                    for c in d.codes.iter().take(30) { println!("  {}  {}  过期={}  赞{} 踩{}{}", c.code, fmt_time(&c.found_at), fmt_time(&c.expires_at), c.up, c.down, if c.likely_expired { "  [可能已过期]" } else { "" }); }
                    Some(0)
                }
                Err(e) => { eprintln!("获取失败：{}", e); Some(2) }
            }
        }
        _ => None,
    }
}
