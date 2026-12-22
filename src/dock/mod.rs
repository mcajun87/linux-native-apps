//! 豆包驿站 · dsh-doubao-dock 原生移植（纯 Rust + GTK3，不内嵌网页、不含 Node/Python）。
//! 账号池（独立 Chromium 登录采集 / 备份导入）、模型目录与偏好、额度与签到、
//! 工作模式模型流式对话（可见思考）、签名桥（官方客户端 CDP）与直连兼容、活动记录。
pub mod bridge;
pub mod client;
pub mod login;
pub mod protocol;
pub mod store;
pub mod ui;

use serde_json::json;
use std::collections::BTreeMap;
use chrono::TimeZone;
use std::time::{Duration, Instant};

pub use store::{DockHandle, DOCK_VERSION};

pub fn global() -> DockHandle { store::global() }

fn arg_after(args: &[String], flag: &str) -> Option<String> {
    args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1).cloned())
}
fn has_flag(args: &[String], flag: &str) -> bool { args.iter().any(|a| a == flag) }

fn require_account(h: &DockHandle, args: &[String]) -> Option<store::DockAccount> {
    if let Some(id) = arg_after(args, "--account") {
        if let Some(a) = h.account(&id) { return Some(a); }
        if let Some(a) = h.data.lock().unwrap().accounts.iter().find(|a| a.name == id).cloned() { return Some(a); }
    }
    if let Some(id) = arg_after(args, "--id") { return h.account(&id); }
    h.selected()
}

pub fn print_help() {
    println!("豆包驿站 · Linux 原生版 v{}（纯 Rust + GTK3）\n", DOCK_VERSION);
    println!("用法：");
    for l in [
        "  doubao-desktop --dock-open                         在主程序内打开「豆包驿站」原生窗口",
        "  doubao-desktop --dock-gui                          仅启动豆包驿站独立窗口（调试/测试）",
        "  doubao-desktop --dock-list                         查看账号池、模型目录、签名桥与设置",
        "  doubao-desktop --dock-login NAME                   打开独立 Chromium 窗口登录豆包工作账号（需在工作模式发一条消息）",
        "  doubao-desktop --dock-add-account NAME --cookie C --query 'aid=..&device_id=..' [--ua U] [--sec-chua S]",
        "  doubao-desktop --dock-remove-account ID            删除账号",
        "  doubao-desktop --dock-select ID                    切换当前账号",
        "  doubao-desktop --dock-check [--account ID]         核验登录身份、刷新额度与今日签到状态（只读）",
        "  doubao-desktop --dock-models [--sync] [--account ID]  查看/同步在线工作模型目录",
        "  doubao-desktop --dock-checkin --all | --account ID 一键签到（逐个账号，失败不中止）",
        "  doubao-desktop --dock-chat PROMPT [--account ID] [--model ID] [--effort 5] [--no-thinking] [--new]",
        "  doubao-desktop --dock-test-model ID [--capability text|reasoning] [--account ID]",
        "  doubao-desktop --dock-set-route auto|bridge|direct [--bridge-port 9222] [--base-url URL]",
        "  doubao-desktop --dock-export-backup FILE           导出全部账号备份（含明文 Cookie，请妥善保管）",
        "  doubao-desktop --dock-import-backup FILE           导入备份并逐项核验身份",
        "  doubao-desktop --dock-status                       输出 JSON 状态（供脚本/测试）",
    ] { println!("{}", l); }
    println!("\n传输：auto=有官方客户端签名桥则走桥否则直连兼容；bridge=严格签名桥（默认端口 9222）；direct=仅直连。");
    println!("数据：~/.config/doubao-desktop/dock.json（0600，可用 DOUBAO_DOCK_DIR 指定目录）。");
}

pub fn cli(args: &[String]) -> Option<i32> {
    match args[1].as_str() {
        "--dock-help" | "--dock" => { print_help(); Some(0) }
        "--dock-open" | "--dock-gui" => None,
        "--dock-list" => {
            let h = global();
            let d = h.data.lock().unwrap().clone();
            println!("豆包驿站 v{} · 账号 {} 个 · 当前账号 {}", DOCK_VERSION, d.accounts.len(), if d.selected_account.is_empty() { "无" } else { &d.selected_account });
            let diag = login::bridge_diag(&h);
            println!("签名桥（{}）：{}", diag.state, diag.message);
            println!("传输模式：{} · 基础地址：{}", d.settings.bridge_mode, d.settings.base_url);
            println!("\n账号：");
            for a in &d.accounts {
                println!("  {}  {}  uid={}  登录={}  积分={}  套餐={}  签到={}{}",
                    a.id, a.name, if a.user_id.is_empty() { "—" } else { &a.user_id }, if a.logged_in { "已登录" } else { "未登录" },
                    a.credits.map(|c| format!("{:.0}", c)).unwrap_or("—".into()), if a.plan_name.is_empty() { "—" } else { &a.plan_name },
                    if a.checkin_status.is_empty() { "待检查" } else { &a.checkin_status },
                    if a.last_error.is_empty() { String::new() } else { format!("  最近错误：{}", a.last_error) });
            }
            println!("\n模型目录（{} 个，同步于 {}）：", d.models.len(), if d.models_synced_at == 0 { "从未".into() } else { chrono::Local.timestamp_opt(d.models_synced_at, 0).single().map(|t| t.format("%m-%d %H:%M").to_string()).unwrap_or_default() });
            for m in &d.models {
                let pref = d.accounts.iter().find(|a| a.id == d.selected_account).map(|a| a.prefs(m)).unwrap_or(store::ModelPref { enabled: m.enabled, images: m.images, reasoning: m.reasoning, reasoning_effort: m.default_effort.clone(), context_window: m.context_window });
                println!("  {}  {}  [{}]  档位={}  {}{}", m.id, m.name, if pref.enabled { "已启用" } else { "未启用" }, if m.reasoning_levels.is_empty() { "—".into() } else { m.reasoning_levels.iter().map(|l| format!("{}:{}", l.id, l.name)).collect::<Vec<_>>().join(",") }, if m.subscription_required { "订阅专享 " } else { "" }, m.badge);
            }
            Some(0)
        }
        "--dock-status" => {
            let h = global();
            let d = h.data.lock().unwrap().clone();
            let diag = login::bridge_diag(&h);
            let v = json!({
                "version": DOCK_VERSION, "accounts": d.accounts.len(), "selected": d.selected_account,
                "models": d.models.len(), "modelsSyncedAt": d.models_synced_at,
                "bridge": diag, "settings": d.settings, "activities": d.activities.len(),
            });
            println!("{}", serde_json::to_string_pretty(&v).unwrap_or_default());
            Some(0)
        }
        "--dock-login" => {
            let h = global();
            let name = args.get(2).cloned().unwrap_or_else(|| "豆包工作账号".into());
            match login::start_login(&h, &name) {
                Ok(sess) => {
                    println!("已打开独立登录浏览器（调试端口 {}）。", sess.port);
                    println!("请在窗口中登录豆包，然后切到「工作」模式并手动发送任意一条消息（用于采集请求身份参数）。");
                    let wait = std::env::var("DOUBAO_DOCK_LOGIN_WAIT").ok().and_then(|v| v.parse::<u64>().ok()).unwrap_or(300);
                    let deadline = Instant::now() + Duration::from_secs(wait);
                    let mut last_msg = String::new();
                    loop {
                        match login::capture_login(&sess) {
                            Ok(_) => match login::finish_login(&h, &sess) {
                                Ok(a) => { println!("登录成功：{}（{}）uid={}", a.name, a.id, a.user_id); return Some(0); }
                                Err(e) => { eprintln!("保存账号失败：{}", e); login::cancel_login(&sess); return Some(2); }
                            },
                            Err(msg) => {
                                if msg != last_msg { println!("等待中：{}", msg); last_msg = msg.clone(); }
                            }
                        }
                        if Instant::now() > deadline { eprintln!("等待登录超时：{}", last_msg); login::cancel_login(&sess); return Some(2); }
                        std::thread::sleep(Duration::from_millis(900));
                    }
                }
                Err(e) => { eprintln!("{}", e); Some(2) }
            }
        }
        "--dock-add-account" => {
            let h = global();
            let name = args.get(2).cloned().unwrap_or_else(|| "豆包工作账号".into());
            let cookie = arg_after(args, "--cookie").unwrap_or_default();
            let query = arg_after(args, "--query").unwrap_or_default();
            let ua = arg_after(args, "--ua").unwrap_or_default();
            let sec = arg_after(args, "--sec-chua").unwrap_or_default();
            let platform = arg_after(args, "--platform").unwrap_or_else(|| "doubao".into());
            match login::import_session(&h, &name, &cookie, &query, &ua, &sec, &platform) {
                Ok(a) => { println!("已添加账号：{}（{}）uid={} 请求参数 {} 项", a.name, a.id, a.user_id, a.query.len()); Some(0) }
                Err(e) => { eprintln!("添加失败：[{}] {}", e.code, e.message); Some(2) }
            }
        }
        "--dock-remove-account" => {
            let h = global();
            let id = args.get(2).cloned().unwrap_or_default();
            match h.remove_account(&id) { Ok(()) => { println!("已删除账号 {}", id); Some(0) } Err(e) => { eprintln!("{}", e); Some(2) } }
        }
        "--dock-select" => {
            let h = global();
            let id = args.get(2).cloned().unwrap_or_default();
            match h.select_account(&id) { Ok(()) => { println!("当前账号已切换：{}", id); Some(0) } Err(e) => { eprintln!("{}", e); Some(2) } }
        }
        "--dock-check" => {
            let h = global();
            let Some(acc) = require_account(&h, args) else { eprintln!("没有账号，请先 --dock-login / --dock-add-account"); return Some(2) };
            let with_checkin = !has_flag(args, "--no-checkin");
            match client::check_account(&h, &acc.id, with_checkin) {
                Ok(a) => {
                    println!("账号：{}（uid {}）", a.name, a.user_id);
                    println!("登录：{} · 积分：{} · 7 天内到期：{} · 套餐：{}", if a.logged_in { "正常" } else { "失效" }, a.credits.map(|c| format!("{:.0}", c)).unwrap_or("—".into()), a.expiring.map(|c| format!("{:.0}", c)).unwrap_or("—".into()), if a.plan_name.is_empty() { "—" } else { &a.plan_name });
                    for w in &a.windows { println!("  额度窗口：{} 剩余 {} / {} {} {}", w.name, w.remaining.map(|v| format!("{:.0}", v)).unwrap_or("—".into()), w.total.map(|v| format!("{:.0}", v)).unwrap_or("—".into()), w.unit, if w.reset_at.is_empty() { String::new() } else { format!("（重置 {}）", w.reset_at) }); }
                    println!("签到：{}（{}）{}", if a.checkin_status.is_empty() { "待检查" } else { &a.checkin_status }, if a.checkin_date.is_empty() { "—" } else { &a.checkin_date }, a.checkin_reward.map(|r| format!(" 奖励 {:.0}", r)).unwrap_or_default());
                    Some(0)
                }
                Err(e) => { eprintln!("检查失败：[{}] {}（{}）", e.code, e.message, e.suggestion()); Some(2) }
            }
        }
        "--dock-models" => {
            let h = global();
            let Some(acc) = require_account(&h, args) else { eprintln!("没有账号，请先登录或导入账号"); return Some(2) };
            if has_flag(args, "--sync") {
                match client::sync_models(&h, &acc) {
                    Ok(_) => println!("在线模型目录同步成功。"),
                    Err(e) => { eprintln!("同步失败：[{}] {}（{}）", e.code, e.message, e.suggestion()); return Some(2); }
                }
            }
            let d = h.data.lock().unwrap().clone();
            if d.models.is_empty() { println!("模型目录为空，请加 --sync 同步。"); return Some(0); }
            for m in &d.models {
                let pref = acc.prefs(m);
                println!("{}  {}  [{}]  {}  {}", m.id, m.name, if pref.enabled { "已启用" } else { "未启用" }, if m.badge.is_empty() { "—" } else { &m.badge }, if m.subscription_required { "（订阅专享）" } else { "" });
                if !m.reasoning_levels.is_empty() { println!("    思考档位：{}  默认：{}", m.reasoning_levels.iter().map(|l| format!("{}={}({})", l.id, l.name, l.level)).collect::<Vec<_>>().join(" / "), m.effort_or_default(&pref)); }
            }
            Some(0)
        }
        "--dock-checkin" => {
            let h = global();
            if has_flag(args, "--all") {
                let res = client::checkin_all(&h);
                if res.is_empty() { println!("没有可签到的账号。"); return Some(0); }
                let mut any_err = false;
                for (id, r) in res {
                    let name = h.account(&id).map(|a| a.name).unwrap_or(id);
                    match r {
                        Ok((status, reward, msg)) => println!("{}：{} {} {}", name, if status == "already" { "今日已签" } else { "签到成功" }, reward.map(|r| format!("+{:.0} 积分", r)).unwrap_or_default(), msg),
                        Err(e) => { any_err = true; println!("{}：失败 [{}] {}（{}）", name, e.code, e.message, e.suggestion()); }
                    }
                }
                Some(if any_err { 2 } else { 0 })
            } else {
                let Some(acc) = require_account(&h, args) else { eprintln!("没有账号"); return Some(2) };
                match client::checkin_account(&h, &acc.id) {
                    Ok((status, reward, msg)) => { println!("{}：{} {} {}", acc.name, if status == "already" { "今日已签" } else { "签到成功" }, reward.map(|r| format!("+{:.0} 积分", r)).unwrap_or_default(), msg); Some(0) }
                    Err(e) => { eprintln!("签到失败：[{}] {}（{}）", e.code, e.message, e.suggestion()); Some(2) }
                }
            }
        }
        "--dock-chat" => {
            let h = global();
            let Some(acc) = require_account(&h, args) else { eprintln!("没有账号"); return Some(2) };
            let prompt = args.get(2).cloned().unwrap_or_default();
            if prompt.trim().is_empty() { eprintln!("缺少提示词"); return Some(2); }
            if has_flag(args, "--new") { h.clear_cursor(&acc.id); }
            let d = h.data.lock().unwrap().clone();
            if d.models.is_empty() { eprintln!("模型目录为空，请先 --dock-models --sync"); return Some(2); }
            let model_id = arg_after(args, "--model").unwrap_or_else(|| d.models.iter().find(|m| acc.prefs(m).enabled).map(|m| m.id.clone()).unwrap_or_else(|| d.models[0].id.clone()));
            let Some(model) = d.models.iter().find(|m| m.id == model_id || m.name == model_id).cloned() else { eprintln!("模型不存在：{}", model_id); return Some(2); };
            let pref = acc.prefs(&model);
            let effort = arg_after(args, "--effort").unwrap_or_else(|| model.effort_or_default(&pref));
            let thinking = !has_flag(args, "--no-thinking") && model.reasoning;
            let mut printed_r = false;
            let mut printed_t = false;
            let res = client::chat_stream(&h, &acc.id, &model.id, &prompt, &effort, thinking, &mut |ev| {
                if !ev.reasoning.is_empty() {
                    if !printed_r { eprintln!("--- 思考 ---"); printed_r = true; }
                    eprint!("{}", ev.reasoning);
                }
                if !ev.text.is_empty() {
                    if printed_r && !printed_t { eprintln!("\n--- 正文 ---"); }
                    if !printed_t && !printed_r { println!("--- 正文 ---"); }
                    printed_t = true;
                    print!("{}", ev.text);
                    use std::io::Write; let _ = std::io::stdout().flush();
                }
            });
            match res {
                Ok(ok) => { println!("\n--- 完成 ---\n模型：{} · 会话：{} · 帧数：{} · 正文 {} 字 / 思考 {} 字", model.name, if ok.conversation_id.is_empty() { "未返回" } else { &ok.conversation_id }, ok.frames, ok.text.chars().count(), ok.reasoning.chars().count()); Some(0) }
                Err(e) => { eprintln!("\n对话失败：[{}] {}（{}）", e.code, e.message, e.suggestion()); Some(2) }
            }
        }
        "--dock-test-model" => {
            let h = global();
            let Some(acc) = require_account(&h, args) else { eprintln!("没有账号"); return Some(2) };
            let model_id = args.get(2).cloned().unwrap_or_default();
            let cap = arg_after(args, "--capability").unwrap_or_else(|| "text".into());
            match client::test_model(&h, &acc.id, &model_id, &cap) {
                Ok(msg) => { println!("{}", msg); Some(0) }
                Err(e) => { eprintln!("测试失败：[{}] {}（{}）", e.code, e.message, e.suggestion()); Some(2) }
            }
        }
        "--dock-set-route" => {
            let h = global();
            let mode = args.get(2).cloned().unwrap_or_else(|| "auto".into());
            if !["auto", "bridge", "direct"].contains(&mode.as_str()) { eprintln!("传输模式必须为 auto / bridge / direct"); return Some(2); }
            let port = arg_after(args, "--bridge-port").and_then(|v| v.parse::<u16>().ok());
            let base = arg_after(args, "--base-url");
            {
                let mut d = h.data.lock().unwrap();
                d.settings.bridge_mode = mode.clone();
                if let Some(p) = port { d.settings.bridge_port = p; }
                if let Some(b) = base { d.settings.base_url = b.trim_end_matches('/').to_string(); }
            }
            h.save_now();
            let (pp, bb) = { let d = h.data.lock().unwrap(); (d.settings.bridge_port, d.settings.base_url.clone()) };
            println!("已设置传输模式：{} · 签名桥端口：{} · 基础地址：{}", mode, pp, bb);
            Some(0)
        }
        "--dock-export-backup" => {
            let h = global();
            let Some(file) = args.get(2) else { eprintln!("缺少导出文件路径"); return Some(2) };
            let v = h.export_backup();
            let s = serde_json::to_string_pretty(&v).unwrap_or_default();
            if let Err(e) = std::fs::write(file, s) { eprintln!("导出失败：{}", e); return Some(2); }
            #[cfg(unix)] { use std::os::unix::fs::PermissionsExt; let _ = std::fs::set_permissions(file, std::fs::Permissions::from_mode(0o600)); }
            println!("已导出 {} 个账号到 {}（备份包含明文 Cookie，请妥善保管，勿分享或上传）", v.pointer("/accounts").and_then(|x| x.as_array()).map(|a| a.len()).unwrap_or(0), file);
            Some(0)
        }
        "--dock-import-backup" => {
            let h = global();
            let Some(file) = args.get(2) else { eprintln!("缺少备份文件路径"); return Some(2) };
            let text = match std::fs::read_to_string(file) { Ok(t) => t, Err(e) => { eprintln!("读取备份失败：{}", e); return Some(2); } };
            let v: serde_json::Value = match serde_json::from_str(&text) { Ok(v) => v, Err(e) => { eprintln!("备份不是有效 JSON：{}", e); return Some(2); } };
            match login::import_backup(&h, &v) {
                Ok(list) => { let mut err = false; for (label, msg) in list { println!("{}：{}", label, msg); if msg.starts_with("导入失败") { err = true; } } Some(if err { 2 } else { 0 }) }
                Err(e) => { eprintln!("{}", e); Some(2) }
            }
        }
        _ => None,
    }
}

/// 自动签到后台线程（默认关闭；开启后每天北京时间 09:00 起补签，每分钟检查一次）。
pub fn boot_background() {
    let h = global();
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_secs(60));
        let (enabled, date) = { let d = h.data.lock().unwrap(); (d.settings.auto_checkin, store::beijing_date()) };
        if !enabled { continue; }
        let hm = store::beijing_hm();
        if hm.as_str() < "09:00" { continue; }
        {
            let d = h.data.lock().unwrap();
            if d.auto_checkin_date == date { continue; }
            if !d.accounts.iter().any(|a| !a.cookie.is_empty() && a.checkin_status != "failed") { continue; }
        }
        h.log("自动签到开始检查");
        let accounts: Vec<store::DockAccount> = h.data.lock().unwrap().accounts.clone();
        let mut ok = true;
        for a in accounts {
            if a.cookie.is_empty() { continue; }
            if a.checkin_status == "failed" { continue; }
            if a.checkin_date == date && a.checkin_status == "already" { continue; }
            if a.checkin_date == date && a.checkin_status == "unavailable" { continue; }
            // 先只读查询：已签/无活动跳过；未知结果不自动提交
            match client::query_checkin_state(&h, &a) {
                Ok(Some((_, true, reward, false))) => {
                    let _ = h.update_account(&a.id, |x| { x.checkin_date = date.clone(); x.checkin_checked_at = store::now_secs(); x.checkin_status = "already".into(); x.checkin_reward = reward; });
                }
                Ok(Some((_, false, _, _))) => {
                    match client::checkin_account(&h, &a.id) {
                        Ok(_) => {}
                        Err(e) => { h.add_activity("checkin", "error", "自动签到", &a, &e.message, &e.code, e.suggestion(), None); ok = false; }
                    }
                }
                Ok(Some((_, true, _, true))) => {
                    let _ = h.update_account(&a.id, |x| { x.checkin_date = date.clone(); x.checkin_checked_at = store::now_secs(); x.checkin_status = "failed".into(); });
                    ok = false;
                }
                Ok(None) => { let _ = h.update_account(&a.id, |x| { x.checkin_date = date.clone(); x.checkin_checked_at = store::now_secs(); x.checkin_status = "unavailable".into(); }); }
                Err(e) => { ok = false; h.add_activity("checkin", "error", "自动签到检查", &a, &e.message, &e.code, e.suggestion(), None); }
            }
        }
        if ok { h.update_auto_checkin_date(&date); }
    });
}

/// 测试辅助：直接设置（不暴露给 UI）。
pub fn set_route(handle: &DockHandle, mode: &str, port: Option<u16>, base_url: Option<&str>) {
    let mut d = handle.data.lock().unwrap();
    d.settings.bridge_mode = mode.to_string();
    if let Some(p) = port { d.settings.bridge_port = p; }
    if let Some(b) = base_url { d.settings.base_url = b.trim_end_matches('/').to_string(); }
    drop(d);
    handle.save_now();
}

pub fn add_account_for_test(handle: &DockHandle, name: &str, cookie: &str, query: &str, ua: &str, uid: &str, nickname: &str) -> store::DockAccount {
    let q: BTreeMap<String, String> = protocol::sanitize_query(query);
    handle.add_account_from_session(name, cookie, if ua.is_empty() { client::DEFAULT_UA } else { ua }, "", "http://127.0.0.1/chat/", q, uid, nickname, "doubao")
}
