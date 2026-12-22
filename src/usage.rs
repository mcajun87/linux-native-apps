//! 真实额度查询与额度路由（移植自 AustinPerfect/Fusion fusion-hub/src/usage.mjs）
//! - Codex：启动本机 `codex app-server --listen stdio://`，JSON-RPC 调用 `account/rateLimits/read`
//! - Antigravity：执行 `agy usage --json`，解析 Gemini 5 小时 / 每周窗口
//! - DeepSeek 豆包 CLI：官方未提供可核验额度接口，如实标记为不可用
//! 纯 Rust 实现（std::process + serde_json），不引入 Node.js 运行时；只保留脱敏后的窗口与积分。
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::{mpsc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

const LOW: f64 = 10.0;

fn utc_iso(now_ms: i64) -> String {
    chrono::DateTime::from_timestamp_millis(now_ms)
        .unwrap_or_else(chrono::Utc::now)
        .format("%Y-%m-%dT%H:%M:%S%.3fZ")
        .to_string()
}

fn numeric(value: Option<&Value>) -> Option<f64> {
    let v = value?;
    let n = match v {
        Value::Number(n) => n.as_f64(),
        Value::String(s) if !s.trim().is_empty() => s.trim().parse::<f64>().ok(),
        _ => None,
    }?;
    if n.is_finite() { Some(n) } else { None }
}

fn bool_field(v: &Value, key: &str) -> Option<bool> {
    v.get(key).and_then(|x| x.as_bool())
}

fn timestamp(value: Option<&Value>) -> Option<String> {
    let v = value?;
    if let Some(n) = numeric(Some(v)) {
        let ms = if n < 1e12 { n * 1000.0 } else { n };
        let ms = ms.round() as i64;
        if ms > 0 { return Some(utc_iso(ms)); }
        return None;
    }
    if let Some(s) = v.as_str() {
        if let Ok(dt) = chrono::DateTime::parse_from_rfc3339(s) {
            return Some(dt.with_timezone(&chrono::Utc).format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string());
        }
    }
    None
}

fn parse_iso_ms(s: &str) -> Option<i64> {
    chrono::DateTime::parse_from_rfc3339(s).ok().map(|d| d.timestamp_millis())
}

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub struct QuotaWindow {
    pub id: String,
    pub label: String,
    pub short_label: String,
    pub summary: bool,
    pub duration_seconds: Option<u64>,
    pub resets_at: Option<String>,
    pub remaining_pct: Option<f64>,
    pub used_pct: Option<f64>,
    pub tone: String,
}

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub struct QuotaBalance {
    pub id: String,
    pub label: String,
    pub unit: String,
    pub remaining: Option<f64>,
    pub unlimited: bool,
    pub has_credits: Option<bool>,
    pub expires_at: Option<String>,
    pub tone: String,
}

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub struct AccountReport {
    pub id: String,
    pub provider_label: String,
    pub harness: String,
    pub provider: String,
    pub fetched_at: String,
    pub observed_at: Option<String>,
    pub status: String,
    #[serde(default)] pub windows: Vec<QuotaWindow>,
    #[serde(default)] pub balances: Vec<QuotaBalance>,
    #[serde(default)] pub details: Vec<String>,
    pub error: Option<String>,
    #[serde(default)] pub plan_label: Option<String>,
    #[serde(default)] pub spending_blocked: bool,
    #[serde(default)] pub allowance_blocked: bool,
}

fn definition(provider: &str) -> (&'static str, &'static str, &'static str) {
    match provider {
        "codex" => ("codex-local", "GPT · Codex", "Codex"),
        "antigravity" => ("antigravity-local", "Gemini", "Antigravity"),
        _ => ("deepseek-doubao-local", "DeepSeek", "豆包 CLI"),
    }
}

fn report(provider: &str, now: &str, error: Option<String>) -> AccountReport {
    let (id, label, harness) = definition(provider);
    AccountReport {
        id: id.into(), provider_label: label.into(), harness: harness.into(), provider: provider.into(),
        fetched_at: now.into(), observed_at: if error.is_some() { None } else { Some(now.into()) },
        status: if error.is_some() { "unavailable".into() } else { "available".into() },
        windows: vec![], balances: vec![], details: vec![], error,
        plan_label: None, spending_blocked: false, allowance_blocked: false,
    }
}

fn window_report(id: String, label: String, mins: Option<u64>, remaining: Option<f64>, reset: Option<String>, summary: bool) -> QuotaWindow {
    let pct = remaining.filter(|v| (0.0..=100.0).contains(v));
    let short_label = if mins == Some(300) { "5h".to_string() } else if mins == Some(10080) { "周".to_string() } else { label.clone() };
    let tone = match pct { None => "default", Some(v) if v == 0.0 => "danger", Some(v) if v <= LOW => "warning", _ => "ok" }.to_string();
    QuotaWindow {
        id, label, short_label, summary,
        duration_seconds: mins.map(|m| m * 60),
        resets_at: reset,
        remaining_pct: pct,
        used_pct: pct.map(|v| 100.0 - v),
        tone,
    }
}

/// 解析 Codex `account/rateLimits/read` 返回。主套餐取 codex bucket；重置券不计入购买积分。
pub fn codex_quota(data: &Value, now: &str) -> AccountReport {
    let buckets = data.get("rateLimitsByLimitId").and_then(|v| v.as_object());
    let mut main: Option<&Value> = buckets.and_then(|b| b.get("codex"));
    if main.is_none() {
        if let Some(b) = buckets {
            main = b.values().find(|v| v.get("limitId").and_then(|x| x.as_str()) == Some("codex"));
        }
    }
    if main.is_none() { main = data.get("rateLimits").filter(|v| v.is_object()); }
    let main = match main {
        Some(v) => v,
        None => return report("codex", now, Some("未获取 GPT 额度，请检查 Codex 登录状态。".into())),
    };
    let mut account = report("codex", now, None);
    let plan = main.get("planType").filter(|v| v.is_string()).or_else(|| data.get("rateLimits").and_then(|r| r.get("planType")).filter(|v| v.is_string()));
    account.plan_label = plan.and_then(|v| v.as_str()).map(|s| s.to_string());
    account.spending_blocked = main.get("spendControlReached").and_then(|v| v.as_bool()) == Some(true);
    account.allowance_blocked = data.get("ordinaryUsageAllowed").and_then(|v| v.as_bool()) == Some(false) || account.spending_blocked;
    let main_key = main.get("limitId").and_then(|v| v.as_str()).unwrap_or("codex").to_string();
    let mut entries: Vec<(String, &Value)> = vec![(main_key.clone(), main)];
    if let Some(b) = buckets {
        for (key, bucket) in b {
            if !bucket.is_object() { continue; }
            let same_key = key == &main_key;
            let same_ptr = std::ptr::eq(bucket, main);
            if !same_key && !same_ptr { entries.push((key.clone(), bucket)); }
        }
    }
    for (key, bucket) in entries {
        for name in ["primary", "secondary"] {
            let Some(w) = bucket.get(name).filter(|v| v.is_object()) else { continue };
            let mins_f = numeric(w.get("windowDurationMins"));
            let mins = mins_f.filter(|v| *v >= 0.0).map(|v| v.round() as u64);
            let label = if mins == Some(300) { "5 小时".to_string() }
                else if mins == Some(10080) { "每周".to_string() }
                else if let Some(m) = mins { format!("{} 分钟", m) }
                else if name == "primary" { "主额度".to_string() } else { "附加额度".to_string() };
            let used = numeric(w.get("usedPercent"));
            let remaining = used.map(|u| 100.0 - u);
            let bucket_is_main = std::ptr::eq(bucket, main);
            let full_label = if bucket_is_main {
                label
            } else {
                let prefix = bucket.get("limitName").and_then(|v| v.as_str()).filter(|s| !s.is_empty()).unwrap_or(&key);
                format!("{} · {}", prefix, label)
            };
            account.windows.push(window_report(format!("{}-{}", key, name), full_label, mins, remaining, timestamp(w.get("resetsAt")), bucket_is_main));
        }
    }
    let credits = main.get("credits").filter(|v| v.is_object())
        .or_else(|| data.get("rateLimits").and_then(|r| r.get("credits")).filter(|v| v.is_object()));
    if let Some(c) = credits {
        let balance = numeric(c.get("balance"));
        let unlimited = c.get("unlimited").and_then(|v| v.as_bool()) == Some(true);
        let has_credits = c.get("hasCredits").and_then(|v| v.as_bool());
        account.balances.push(QuotaBalance {
            id: "codex-credits".into(), label: "可用积分".into(), unit: "credits".into(),
            remaining: if unlimited { None } else { balance },
            unlimited, has_credits,
            expires_at: timestamp(c.get("expiresAt")),
            tone: if balance == Some(0.0) && !unlimited { "warning".into() } else { "default".into() },
        });
    }
    if account.windows.is_empty() && credits.is_none() && !account.allowance_blocked {
        return report("codex", now, Some("Codex 未返回额度信息。".into()));
    }
    account
}

fn contains_word_ci(haystack: &str, word: &str) -> bool {
    let h = haystack.to_ascii_lowercase();
    let w = word.to_ascii_lowercase();
    let is_word = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let bytes = h.as_bytes();
    let mut start = 0;
    while let Some(pos) = h[start..].find(&w) {
        let i = start + pos;
        let before_ok = i == 0 || !is_word(bytes[i - 1] as char);
        let after = i + w.len();
        let after_ok = after >= bytes.len() || !is_word(bytes[after] as char);
        if before_ok && after_ok { return true; }
        start = i + w.len().max(1);
    }
    false
}

fn is_gemini_models_group(name: &str) -> bool {
    let n = name.trim().to_ascii_lowercase();
    n == "gemini model" || n == "gemini models"
}

/// 解析 `agy usage --json`：只纳入 Gemini 分组或 id 以 gemini- 开头的桶。
pub fn gemini_quota(data: &Value, now: &str) -> AccountReport {
    let groups = data.pointer("/command/data/groups").filter(|v| v.is_array())
        .or_else(|| data.get("groups").filter(|v| v.is_array()));
    let mut account = report("antigravity", now, None);
    if let Some(groups) = groups {
        for group in groups.as_array().unwrap() {
            let Some(buckets) = group.get("buckets").and_then(|v| v.as_array()) else { continue };
            let group_name = group.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let gemini = contains_word_ci(group_name, "gemini");
            for b in buckets {
                let Some(id) = b.get("id").and_then(|v| v.as_str()) else {
                    if !gemini { continue; }
                    // 仍允许没有 id 的 Gemini 桶使用兜底 id。
                    let window_kind = b.get("window").and_then(|v| v.as_str()).unwrap_or("");
                    let mins = if window_kind == "weekly" { Some(10080) } else if window_kind == "5h" { Some(300) } else { None };
                    let label = if mins == Some(300) { "5 小时".into() } else if mins == Some(10080) { "每周".into() } else { b.get("name").and_then(|v| v.as_str()).unwrap_or("模型额度").to_string() };
                    let frac = numeric(b.get("remaining_fraction"));
                    let prefix = if is_gemini_models_group(group_name) || !gemini { String::new() } else { format!("{} · ", group_name) };
                    let wid = format!("gemini-{}", account.windows.len());
                    account.windows.push(window_report(wid, format!("{}{}", prefix, label), mins, frac.map(|f| f * 100.0), timestamp(b.get("reset_time")), true));
                    continue;
                };
                if !gemini && !id.to_ascii_lowercase().starts_with("gemini-") { continue; }
                let window_kind = b.get("window").and_then(|v| v.as_str()).unwrap_or("");
                let mins = if window_kind == "weekly" { Some(10080) } else if window_kind == "5h" { Some(300) } else { None };
                let label = if mins == Some(300) { "5 小时".to_string() } else if mins == Some(10080) { "每周".to_string() } else { b.get("name").and_then(|v| v.as_str()).filter(|s| !s.is_empty()).unwrap_or("模型额度").to_string() };
                let frac = numeric(b.get("remaining_fraction"));
                let prefix = if is_gemini_models_group(group_name) || !gemini { String::new() } else { format!("{} · ", group_name) };
                let wid = if id.is_empty() { format!("gemini-{}", account.windows.len()) } else { id.to_string() };
                account.windows.push(window_report(wid, format!("{}{}", prefix, label), mins, frac.map(|f| f * 100.0), timestamp(b.get("reset_time")), true));
            }
        }
    }
    account.windows.sort_by_key(|w| w.duration_seconds.unwrap_or(u64::MAX));
    if account.windows.is_empty() { return report("antigravity", now, Some("Antigravity 未返回 Gemini 额度。".into())); }
    account
}

fn pressure(account: Option<&AccountReport>, now_ms: i64) -> &'static str {
    let Some(a) = account else { return "unknown" };
    if a.status != "available" { return "unknown"; }
    if a.allowance_blocked { return "empty"; }
    let summary_windows: Vec<&QuotaWindow> = a.windows.iter().filter(|w| w.summary).collect();
    let current: Vec<&QuotaWindow> = summary_windows.iter().copied().filter(|w| {
        w.remaining_pct.is_some() && w.resets_at.as_deref().and_then(parse_iso_ms).map(|t| t > now_ms).unwrap_or(true)
    }).collect();
    if current.is_empty() { return "unknown"; }
    let lowest = current.iter().filter_map(|w| w.remaining_pct).fold(f64::INFINITY, f64::min);
    if lowest == 0.0 { return "empty"; }
    if lowest <= LOW { return "low"; }
    if current.len() == summary_windows.len() { "ok" } else { "unknown" }
}

#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct RoutingPreferences {
    #[serde(default)] pub credits: String,
}
impl Default for RoutingPreferences {
    fn default() -> Self { RoutingPreferences { credits: "follow".into() } }
}

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub struct QuotaRouting {
    pub gpt: String,
    pub gemini: String,
    pub gpt_allowance: String,
    pub prefer: Option<String>,
    pub may_spend_credits: bool,
    pub advice: String,
}

/// 仅输出定性路由信号，不包含余额、账号 ID 或原始 CLI 输出。
pub fn quota_routing(accounts: &[AccountReport], now_ms: i64, prefs: &RoutingPreferences) -> QuotaRouting {
    let codex = accounts.iter().find(|a| a.provider == "codex");
    let allowance = pressure(codex, now_ms);
    let gemini = pressure(accounts.iter().find(|a| a.provider == "antigravity"), now_ms);
    let credits = codex.and_then(|a| a.balances.iter().find(|b| b.unit == "credits"));
    let expired = credits.and_then(|c| c.expires_at.as_deref()).and_then(parse_iso_ms).map(|t| t <= now_ms).unwrap_or(false);
    let available = credits.map(|c| {
        !expired && (c.unlimited || (c.has_credits != Some(false) && (c.remaining.map(|r| r > 0.0).unwrap_or(c.has_credits == Some(true)))))
    }).unwrap_or(false);
    let depleted = expired || credits.and_then(|c| c.has_credits) == Some(false)
        || credits.and_then(|c| c.remaining).map(|r| r <= 0.0).unwrap_or(false);
    // ordinaryUsageAllowed 只描述套餐；积分是独立的容量来源。
    let mut gpt: &str = allowance;
    if codex.map(|c| c.spending_blocked).unwrap_or(false) {
        gpt = "empty";
    } else if allowance == "empty" {
        gpt = if available { "credits" } else if depleted { "empty" } else { "unknown" };
    } else if allowance == "low" && available {
        gpt = "ok";
    }
    let mut prefer: Option<&str> = None;
    let paid_credits = gpt == "credits" && !credits.map(|c| c.unlimited).unwrap_or(false);
    if gpt == "empty" && (gemini == "ok" || gemini == "low") { prefer = Some("antigravity"); }
    else if paid_credits && prefs.credits == "prefer" && (gemini == "ok" || gemini == "low") { prefer = Some("antigravity"); }
    if gemini == "empty" && (gpt == "ok" || gpt == "low" || gpt == "credits") { prefer = Some("codex-worker"); }
    let mut reasons: Vec<String> = Vec::new();
    if gpt == "credits" {
        if credits.map(|c| c.unlimited).unwrap_or(false) { reasons.push("GPT 可继续使用，积分不限量。".into()); }
        else if prefs.credits == "prefer" { reasons.push("GPT 套餐已用完且已设置尽量保留积分，适合的任务优先使用 Gemini 或 DeepSeek。".into()); }
        else if prefs.credits == "allow" { reasons.push("GPT 套餐已用完，已允许继续使用可用积分。".into()); }
        else { reasons.push("GPT 仍可用，继续使用可能扣积分。".into()); }
    }
    if codex.map(|c| c.spending_blocked).unwrap_or(false) { reasons.push("GPT 已达到消费限制。".into()); }
    else if gpt == "empty" { reasons.push("GPT 暂无可用套餐额度或积分。".into()); }
    if gemini == "empty" { reasons.push("Gemini 暂无可用额度。".into()); }
    if let Some(p) = prefer {
        if !(paid_credits && prefs.credits == "prefer") {
            reasons.push(format!("可用{}处理适合的任务。", if p == "antigravity" { " Gemini" } else { " GPT" }));
        }
    }
    if gpt == "unknown" || gemini == "unknown" { reasons.push("未确认的余量不作为换模型的依据。".into()); }
    QuotaRouting {
        gpt: gpt.into(), gemini: gemini.into(), gpt_allowance: allowance.into(),
        prefer: prefer.map(|s| s.to_string()), may_spend_credits: paid_credits, advice: reasons.join(""),
    }
}

#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct UsageSnapshot {
    pub fetched_at: String,
    pub accounts: Vec<AccountReport>,
    pub routing: QuotaRouting,
}

fn locate(cmd: &str) -> Option<String> {
    let c = cmd.trim();
    if c.is_empty() { return None; }
    if c.contains('/') { return if PathBuf::from(c).is_file() { Some(c.to_string()) } else { None }; }
    let out = Command::new("sh").args(["-c", &format!("command -v -- '{}' 2>/dev/null", c.replace('\'', "'\\''"))])
        .env("LC_ALL", "C").output().ok()?;
    let p = String::from_utf8_lossy(&out.stdout).trim().lines().next().unwrap_or("").to_string();
    if out.status.success() && !p.is_empty() { Some(p) } else { None }
}

fn resolve(env_key: &str, default_cmd: &str) -> Option<String> {
    if let Ok(v) = std::env::var(env_key) {
        let v = v.trim();
        if !v.is_empty() { return locate(v).or_else(|| Some(v.to_string())); }
    }
    locate(default_cmd)
}

/// 通过 Codex app-server 的 JSON-RPC stdio 接口读取真实额度。
pub fn fetch_codex_rate_limits() -> Result<Value, String> {
    let bin = resolve("FUSION_CODEX_BIN", "codex").ok_or_else(|| "未找到 codex 命令".to_string())?;
    let mut child = Command::new(&bin)
        .args(["app-server", "--listen", "stdio://"])
        .env("CODEX_THREAD_ID", "").env("FUSION_ORIGIN_RUN", "")
        .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null())
        .spawn().map_err(|e| format!("无法启动 Codex CLI：{}", e))?;
    let stdout = child.stdout.take().ok_or_else(|| "无法读取 Codex 输出".to_string())?;
    let (tx, rx) = mpsc::channel::<String>();
    thread::spawn(move || {
        let reader = BufReader::new(stdout);
        for line in reader.lines().map_while(Result::ok) {
            if tx.send(line).is_err() { break; }
        }
    });
    let mut stdin = child.stdin.take().ok_or_else(|| "无法写入 Codex 输入".to_string())?;
    let send = |stdin: &mut std::process::ChildStdin, v: Value| -> Result<(), String> {
        writeln!(stdin, "{}", v).and_then(|_| stdin.flush()).map_err(|e| format!("Codex 连接已断开：{}", e))
    };
    let result = (|| -> Result<Value, String> {
        send(&mut stdin, json!({"id": 1, "method": "initialize", "params": {"clientInfo": {"name": "deepseek_harness_native", "title": "DeepSeek Harness Desktop", "version": crate::VERSION}}}))?;
        // 等待 initialize 响应（最长 12 秒），期间礼貌拒绝服务端主动请求，避免卡住。
        let init_deadline = Instant::now() + Duration::from_millis(12_000);
        loop {
            let remain = init_deadline.saturating_duration_since(Instant::now());
            if remain.is_zero() { return Err("Codex 初始化超时".into()); }
            let line = match rx.recv_timeout(remain) { Ok(l) => l, Err(mpsc::RecvTimeoutError::Timeout) => return Err("Codex 初始化超时".into()), Err(_) => return Err("Codex 连接已断开".into()) };
            let Ok(msg) = serde_json::from_str::<Value>(&line) else { continue };
            if msg.get("method").is_some() && msg.get("id").is_some() {
                let _ = send(&mut stdin, json!({"id": msg.get("id"), "error": {"code": -32601, "message": "This client does not implement this server request."}}));
                continue;
            }
            if msg.get("id").and_then(|v| v.as_i64()) == Some(1) {
                if let Some(err) = msg.get("error") { return Err(format!("Codex 初始化失败：{}", err.get("message").and_then(|v| v.as_str()).unwrap_or("未知错误"))); }
                break;
            }
        }
        send(&mut stdin, json!({"method": "initialized", "params": {}}))?;
        send(&mut stdin, json!({"id": 2, "method": "account/rateLimits/read", "params": {}}))?;
        let deadline = Instant::now() + Duration::from_millis(9_500);
        loop {
            let remain = deadline.saturating_duration_since(Instant::now());
            if remain.is_zero() { return Err("Codex 额度查询超时".into()); }
            let line = match rx.recv_timeout(remain) { Ok(l) => l, Err(mpsc::RecvTimeoutError::Timeout) => return Err("Codex 额度查询超时".into()), Err(_) => return Err("Codex 连接已断开".into()) };
            let Ok(msg) = serde_json::from_str::<Value>(&line) else { continue };
            if msg.get("method").is_some() && msg.get("id").is_some() && msg.get("result").is_none() {
                let _ = send(&mut stdin, json!({"id": msg.get("id"), "error": {"code": -32601, "message": "This client does not implement this server request."}}));
                continue;
            }
            if msg.get("id").and_then(|v| v.as_i64()) == Some(2) {
                if let Some(err) = msg.get("error") { return Err(format!("Codex 额度查询失败：{}", err.get("message").and_then(|v| v.as_str()).unwrap_or("未知错误"))); }
                return Ok(msg.get("result").cloned().unwrap_or(Value::Null));
            }
        }
    })();
    let _ = child.kill();
    let _ = child.wait();
    result
}

/// 执行 `agy usage --json`（9.5 秒超时，NO_COLOR=1）。
pub fn fetch_gemini_usage() -> Result<Value, String> {
    let bin = resolve("FUSION_AGY_BIN", "agy").ok_or_else(|| "未找到 agy 命令".to_string())?;
    let mut child = Command::new(&bin)
        .args(["usage", "--json"]).env("NO_COLOR", "1")
        .stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null())
        .spawn().map_err(|e| format!("无法启动 agy：{}", e))?;
    let mut stdout = child.stdout.take().ok_or_else(|| "无法读取 agy 输出".to_string())?;
    let reader = thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = stdout.read_to_end(&mut buf);
        String::from_utf8_lossy(&buf).to_string()
    });
    let start = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(st)) => break st,
            Ok(None) if start.elapsed() > Duration::from_millis(9_500) => {
                let _ = child.kill(); let _ = child.wait(); return Err("agy usage 超时".into());
            }
            Ok(None) => thread::sleep(Duration::from_millis(40)),
            Err(e) => return Err(format!("等待 agy 失败：{}", e)),
        }
    };
    let text = reader.join().unwrap_or_default();
    if !status.success() { return Err(format!("agy usage 退出码 {}", status.code().unwrap_or(-1))); }
    serde_json::from_str::<Value>(text.trim()).map_err(|e| format!("agy usage 输出不是有效 JSON：{}", e))
}

pub fn read_snapshot() -> UsageSnapshot {
    let codex_handle = thread::spawn(|| {
        let now = utc_iso(chrono::Utc::now().timestamp_millis());
        match fetch_codex_rate_limits() { Ok(data) => codex_quota(&data, &now), Err(_) => report("codex", &now, Some("暂时无法读取 GPT 额度，请检查 Codex 登录或稍后刷新。".into())) }
    });
    let gemini_handle = thread::spawn(|| {
        let now = utc_iso(chrono::Utc::now().timestamp_millis());
        match fetch_gemini_usage() { Ok(data) => gemini_quota(&data, &now), Err(_) => report("antigravity", &now, Some("暂时无法读取 Gemini 额度，请检查 agy 登录和版本。".into())) }
    });
    let codex = codex_handle.join().unwrap_or_else(|_| { let now = utc_iso(chrono::Utc::now().timestamp_millis()); report("codex", &now, Some("额度读取线程异常。".into())) });
    let gemini = gemini_handle.join().unwrap_or_else(|_| { let now = utc_iso(chrono::Utc::now().timestamp_millis()); report("antigravity", &now, Some("额度读取线程异常。".into())) });
    let now_ms = chrono::Utc::now().timestamp_millis();
    let now = utc_iso(now_ms);
    let mut accounts = vec![codex, gemini];
    let doubao_installed = match std::env::var("FUSION_DOUBAO_BIN") {
        Ok(v) if !v.trim().is_empty() => locate(v.trim()).is_some(),
        _ => locate("doubao").is_some(),
    };
    accounts.push(report("deepseek-harness", &now, Some(if doubao_installed { "已安装，豆包 CLI 未提供可核验的额度。".into() } else { "未检测到豆包 CLI。".into() })));
    let routing = quota_routing(&accounts, now_ms, &RoutingPreferences::default());
    UsageSnapshot { fetched_at: now, accounts, routing }
}

static CACHE: Mutex<Option<(Instant, UsageSnapshot)>> = Mutex::new(None);

/// 全局额度缓存：成功缓存 60 秒，任一失败缓存 15 秒；force=true 时强制刷新并更新缓存。
pub fn snapshot_cached(force: bool) -> UsageSnapshot {
    let now = Instant::now();
    if !force {
        if let Ok(guard) = CACHE.lock() {
            if let Some((until, snap)) = guard.as_ref() {
                if now < *until { return snap.clone(); }
            }
        }
    }
    let snap = read_snapshot();
    if let Ok(mut guard) = CACHE.lock() {
        let fail = snap.accounts.iter().any(|a| a.error.is_some());
        let mut ttl = Duration::from_secs(if fail { 15 } else { 60 });
        if let Some(min_ms) = snap.accounts.iter().flat_map(|a| a.windows.iter().filter_map(|w| w.resets_at.as_deref()).chain(a.balances.iter().filter_map(|b| b.expires_at.as_deref())))
            .filter_map(parse_iso_ms).filter(|t| *t > chrono::Utc::now().timestamp_millis()).min() {
            let wait = (min_ms - chrono::Utc::now().timestamp_millis()).max(0) as u64;
            ttl = ttl.min(Duration::from_millis(wait));
        }
        *guard = Some((now + ttl, snap.clone()));
    }
    snap
}

pub fn invalidate_cache() { if let Ok(mut g) = CACHE.lock() { *g = None; } }

/// 在后台预热额度缓存，最多等待 wait_ms；超时后不阻塞调用方，读取结果仍会写入缓存。
pub fn warm_cache(wait_ms: u64) -> Option<UsageSnapshot> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || { let snap = snapshot_cached(false); let _ = tx.send(snap); });
    rx.recv_timeout(Duration::from_millis(wait_ms)).ok()
}

/// 仅查看已缓存额度（不触发外部 CLI，供派发时注入定性路由建议）。
pub fn peek_cached() -> Option<UsageSnapshot> {
    CACHE.lock().ok().and_then(|g| g.as_ref().map(|(_, snap)| snap.clone()))
}

fn fmt_pct(v: Option<f64>) -> String {
    match v { Some(x) => format!("{:.1}%", x), None => "—".into() }
}

fn tone_mark(t: &str) -> &'static str {
    match t { "danger" => "●", "warning" => "▲", "ok" => "●", _ => "○" }
}

fn account_report_lines(a: &AccountReport, out: &mut Vec<String>) {
    let head = format!("{}（{} · {}） — {}", a.provider_label, a.id, a.harness, if a.status == "available" { "可用" } else { "不可用" });
    out.push(head);
    if let Some(plan) = a.plan_label.as_deref().filter(|s| !s.is_empty()) { out.push(format!("  套餐：{}", plan)); }
    for w in &a.windows {
        let reset = w.resets_at.as_deref().map(|s| s.replace('T', " ").trim_end_matches('Z').get(0..19).unwrap_or(s).to_string()).unwrap_or_else(|| "—".into());
        out.push(format!("  {} {} 剩余 {}（已用 {}），重置 {} {}", tone_mark(&w.tone), w.label, fmt_pct(w.remaining_pct), fmt_pct(w.used_pct), reset, if w.summary { "" } else { "· 附加" }));
    }
    for b in &a.balances {
        let amount = if b.unlimited { "不限量".to_string() } else { b.remaining.map(|v| format!("{:.2}", v)).unwrap_or_else(|| "未知".into()) };
        let exp = b.expires_at.as_deref().map(|s| format!("，到期 {}", s.get(0..10).unwrap_or(s))).unwrap_or_default();
        let flag = match b.has_credits { Some(true) => "，有积分", Some(false) => "，无购买积分", None => "" };
        out.push(format!("  ◆ {}：{}{}{}", b.label, amount, flag, exp));
    }
    if a.allowance_blocked { out.push("  ▲ 套餐额度已用尽/受消费限制（积分可能仍可用）".into()); }
    if let Some(e) = a.error.as_deref().filter(|s| !s.is_empty()) { out.push(format!("  说明：{}", e)); }
}

pub fn format_snapshot_plain(snap: &UsageSnapshot) -> String {
    let mut out = vec![format!("Fusion 真实额度 · 读取时间 {} UTC", snap.fetched_at.replace('T', " ").trim_end_matches('Z').to_string())];
    for a in &snap.accounts { account_report_lines(a, &mut out); }
    out.push(format!("额度路由：GPT={}（套餐 {}） · Gemini={} · 建议模型={} · 可能消耗付费积分={}",
        snap.routing.gpt, snap.routing.gpt_allowance, snap.routing.gemini,
        snap.routing.prefer.as_deref().unwrap_or("不切换"), if snap.routing.may_spend_credits { "是" } else { "否" }));
    if !snap.routing.advice.is_empty() { out.push(format!("建议：{}", snap.routing.advice)); }
    out.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn now_iso() -> String { "2026-06-01T12:00:00.000Z".into() }
    fn ms() -> i64 { chrono::DateTime::parse_from_rfc3339(&now_iso()).unwrap().timestamp_millis() }
    fn reset() -> f64 { (ms() + 35_000) as f64 / 1000.0 }
    fn gpt(used: Option<f64>, weekly: Option<f64>) -> Value {
        json!({"limitId":"codex","primary":{"windowDurationMins":300,"usedPercent":used,"resetsAt":reset()},
            "secondary":{"windowDurationMins":10080,"usedPercent":weekly,"resetsAt":reset()+86400.0},
            "credits":{"balance":"123.450000","hasCredits":true,"unlimited":false}})
    }
    fn gem(left: Option<f64>, weekly: f64) -> Value {
        json!({"command":{"data":{"groups":[
            {"name":"Claude and GPT models","buckets":[{"id":"3p-5h","window":"5h","remaining_fraction":0}]},
            {"name":"Gemini Models","buckets":[
                {"id":"gemini-weekly","window":"weekly","remaining_fraction":weekly},
                {"id":"gemini-5h","window":"5h","remaining_fraction":left,"reset_time":"2026-06-01T12:00:35Z"}]}]}}})
    }

    #[test]
    fn codex_primary_bucket_and_credits() {
        let account = codex_quota(&json!({
            "accountId":"private-marker",
            "rateLimitsByLimitId":{"codex":gpt(Some(100.0),Some(30.0)),"other":{ "limitId":"other", "primary":{"windowDurationMins":300,"usedPercent":0.0}}},
            "rateLimits":gpt(Some(0.0),Some(0.0)),
            "rateLimitResetCredits":{"availableCount":3,"credits":[{"expiresAt":reset()}]}
        }), &now_iso());
        let sums: Vec<f64> = account.windows.iter().filter(|w| w.summary).filter_map(|w| w.remaining_pct).collect();
        assert_eq!(sums, vec![0.0, 70.0]);
        assert_eq!(account.windows[0].resets_at.as_deref(), Some("2026-06-01T12:00:35.000Z"));
        assert_eq!(account.balances.len(), 1);
        assert_eq!(account.balances[0].remaining, Some(123.45));
        assert_eq!(account.balances[0].expires_at, None);
        assert!(!serde_json::to_string(&account).unwrap().contains("private-marker"));
    }

    #[test]
    fn codex_legacy_and_unknown_values() {
        let mut legacy = gpt(None, Some(0.0)); legacy["credits"] = json!({"balance":"0","hasCredits":false});
        let a = codex_quota(&json!({"rateLimits": legacy}), &now_iso());
        assert_eq!(a.windows[0].used_pct, None);
        assert_eq!(a.windows[1].remaining_pct, Some(100.0));
        assert_eq!(a.balances[0].remaining, Some(0.0));
        let mut unlimited = gpt(Some(15.0), Some(30.0)); unlimited["credits"] = json!({"balance":null,"unlimited":true});
        let b = codex_quota(&json!({"rateLimits": unlimited}), &now_iso());
        assert_eq!(b.balances[0].remaining, None);
        assert!(b.balances[0].unlimited);
        assert_eq!(codex_quota(&json!({"rateLimits":{}}), &now_iso()).status, "unavailable");
    }

    #[test]
    fn gemini_shared_group_and_order() {
        let a = gemini_quota(&gem(Some(0.992), 0.0), &now_iso());
        let rem: Vec<f64> = a.windows.iter().filter_map(|w| w.remaining_pct).collect();
        assert_eq!(rem, vec![99.2, 0.0]);
        let dur: Vec<u64> = a.windows.iter().filter_map(|w| w.duration_seconds).collect();
        assert_eq!(dur, vec![18000, 604800]);
        assert_eq!(a.windows[1].resets_at, None);
        assert_eq!(gemini_quota(&gem(None, 0.5), &now_iso()).windows[0].remaining_pct, None);
        assert_eq!(gemini_quota(&json!({"response":"SUCCESS"}), &now_iso()).status, "unavailable");
    }

    #[test]
    fn routing_credits_and_pressure() {
        let target = gemini_quota(&gem(Some(0.9), 0.62), &now_iso());
        for used in [90.0, 100.0] {
            for credits in [json!({"balance":"21500.25","hasCredits":true}), json!({"balance":"2.5"}), json!({"hasCredits":true}), json!({"unlimited":true,"balance":"0"})] {
                let mut rl = gpt(Some(used), Some(30.0)); rl["credits"] = credits.clone();
                let account = codex_quota(&json!({"ordinaryUsageAllowed":false,"rateLimits":rl}), &now_iso());
                let r = quota_routing(&[account.clone(), target.clone()], ms(), &RoutingPreferences::default());
                assert_eq!(r.prefer, None);
                assert_eq!(r.gpt, "credits");
                assert_eq!(r.gpt_allowance, "empty");
                assert!(!r.advice.contains("21500"));
                assert_eq!(r.may_spend_credits, credits.get("unlimited").is_none());
            }
        }
        let route = |c: Value, g: Value| { let now = now_iso(); quota_routing(&[codex_quota(&json!({"rateLimits":c}), &now), gemini_quota(&g, &now)], ms(), &RoutingPreferences::default()) };
        assert_eq!(route(gpt(Some(100.0), Some(30.0)), gem(Some(0.9), 0.62)).gpt, "credits");
        assert_eq!(route(gpt(Some(0.0), Some(90.0)), gem(Some(0.9), 0.62)).prefer, None);
        assert_eq!(route(gpt(Some(100.0), Some(30.0)), gem(Some(0.0), 0.0)).prefer.as_deref(), Some("codex-worker"));
        assert_eq!(route(gpt(Some(100.0), Some(30.0)), json!({})).prefer, None);
        let mut no_credits = gpt(Some(100.0), Some(30.0)); no_credits["credits"] = Value::Null;
        assert_eq!(route(no_credits, gem(Some(0.9), 0.62)).gpt, "unknown");
    }

    #[test]
    fn routing_spending_limits_and_expired_credits() {
        let target = gemini_quota(&gem(Some(0.9), 0.62), &now_iso());
        let mut rl = gpt(Some(15.0), Some(30.0)); rl["spendControlReached"] = json!(true);
        let restricted = codex_quota(&json!({"rateLimits":rl}), &now_iso());
        assert_eq!(quota_routing(&[restricted, target.clone()], ms(), &RoutingPreferences::default()).prefer.as_deref(), Some("antigravity"));
        let mut stale_rl = gpt(Some(100.0), Some(30.0)); stale_rl["credits"]["expiresAt"] = json!(ms() - 1);
        let stale = codex_quota(&json!({"rateLimits":stale_rl}), &now_iso());
        let r = quota_routing(&[stale, target.clone()], ms(), &RoutingPreferences::default());
        assert_eq!(r.prefer.as_deref(), Some("antigravity"));
        assert!(!r.may_spend_credits);
    }
}