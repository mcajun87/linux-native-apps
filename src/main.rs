mod bili;
mod cloud139;
mod danmaku;
mod engine;
mod model;
mod nfo;
mod qrcode;
mod theme;
mod ui;

#[cfg(test)]
mod tests;

use model::*;
use serde_json::Value;
use std::time::Duration;

fn help() {
    println!("Bili Sync Linux 原生版 v{} — B站视频同步到移动云盘 139 / 本地媒体库", APP_VERSION);
    println!();
    println!("用法: bilisync-native [选项]");
    println!("  (无参数)                         启动 GTK3 桌面界面");
    println!("  --version, -V                    显示版本");
    println!("  --help, -h                       显示帮助");
    println!("  --sync                           无界面执行一次同步（使用已保存配置）");
    println!("  --list-sources                   列出已配置的视频源");
    println!("  --list-videos                    列出视频记录");
    println!("  --export-logs <file.csv>         导出运行日志为 CSV");
    println!("  --add-source <type> <id> [name]  添加视频源（name 缺省时自动解析）");
    println!("  --resolve <type> <id>            查询并打印视频源名称");
    println!("  --set <key> <value>              修改一项设置并保存");
    println!("  --dump-schema                    输出设置 schema JSON");
    println!("  --dump-css [dark|light]          输出当前 GTK3 主题 CSS");
    println!("  --dump-state                     输出 state.json 内容");
    println!();
    println!("环境变量: BILI_SYNC_CONFIG_DIR / BILI_SYNC_DOWNLOAD_DIR / BILI_SYNC_BILI_BASE /");
    println!("          BILI_SYNC_PASSPORT_BASE / BILI_SYNC_139_BASE / BILI_SYNC_139_LOGIN_URL");
}
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cmd = args.first().map(|s| s.as_str()).unwrap_or("");
    match cmd {
        "--version" | "-V" => { println!("{} {}", APP_NAME, APP_VERSION); }
        "--help" | "-h" => help(),
        "--dump-schema" => { println!("{}", serde_json::to_string_pretty(&schema()).unwrap_or_default()); }
        "--dump-css" => {
            let st = load_state();
            let dark = match args.get(1).map(|s| s.as_str()) { Some("dark") => true, Some("light") => false, _ => theme::is_dark(&st.s("theme")) };
            print!("{}", theme::css(dark));
        }
        "--dump-state" => { let st = load_state(); println!("{}", serde_json::to_string_pretty(&st).unwrap_or_default()); }
        "--list-sources" => { let st = load_state(); if st.sources.is_empty() { println!("（暂无视频源）"); } for s in &st.sources { println!("{}\t{}\t{}\t{}\t{}\t{}", s.id, s.kind, s.name, s.source_id, if s.enabled { "enabled" } else { "disabled" }, s.rel_dir(&st.settings)); } }
        "--list-videos" => { let st = load_state(); if st.videos.is_empty() { println!("（暂无视频记录）"); } for v in &st.videos { println!("{}\t{}\t{}\t{}\t{}", v.id, v.status, v.source_name, v.item_key, v.title); } }
        "--export-logs" => {
            let Some(path) = args.get(1) else { eprintln!("用法: --export-logs <file.csv>"); std::process::exit(2); };
            let st = load_state();
            let esc = |s: &str| format!("\"{}\"", s.replace('"', "\"\""));
            let mut out = String::from("\u{FEFF}时间,级别,来源,消息(Double quote for escaping)\n");
            for l in &st.logs { out.push_str(&format!("{},{},{},{}\n", esc(&l.created_at), esc(&l.level), esc(&l.target), esc(&l.message))); }
            match std::fs::write(path, out) { Ok(_) => println!("已导出 {} 条日志到 {}", st.logs.len(), path), Err(e) => { eprintln!("导出失败: {}", e); std::process::exit(1); } }
        }
        "--resolve" => {
            let (Some(kind), Some(id)) = (args.get(1), args.get(2)) else { eprintln!("用法: --resolve <type> <id>"); std::process::exit(2); };
            let st = load_state(); let c = bili::BiliClient::new(None, bili::BiliClient::cookie_from_settings(&st));
            match c.resolve_source_name(kind, id) { Ok(n) => println!("{}", n), Err(e) => { eprintln!("解析失败: {}", e); std::process::exit(1); } }
        }
        "--add-source" => {
            if args.len() < 3 { eprintln!("用法: --add-source <type> <id> [name]"); std::process::exit(2); }
            let kind = &args[1]; let sid = &args[2]; let mut name = args.get(3).cloned().unwrap_or_default();
            let mut st = load_state();
            if name.is_empty() { let c = bili::BiliClient::new(None, bili::BiliClient::cookie_from_settings(&st)); name = c.resolve_source_name(kind, sid).unwrap_or_else(|_| format!("{} {}", kind, sid)); }
            let id = st.new_id(); let s = Source::new(id, kind, &name, sid); println!("添加视频源 #{} {} ({}) -> {}", id, name, kind, s.rel_dir(&st.settings));
            st.sources.push(s); if let Err(e) = save_state(&st) { eprintln!("保存失败: {}", e); std::process::exit(1); }
        }
        "--set" => {
            if args.len() < 3 { eprintln!("用法: --set <key> <value>"); std::process::exit(2); }
            let key = &args[1]; let raw = args[2..].join(" "); let mut st = load_state();
            let old = st.settings.get(key).cloned().unwrap_or(Value::String(String::new()));
            let val = match old { Value::Bool(_) => Value::Bool(matches!(raw.as_str(), "true" | "1" | "yes" | "on")), Value::Number(_) => raw.parse::<f64>().map(|n| if n.fract() == 0.0 { Value::from(n as i64) } else { Value::from(n) }).unwrap_or(old.clone()), _ => Value::String(raw.clone()) };
            st.settings.insert(key.clone(), val); if let Err(e) = save_state(&st) { eprintln!("保存失败: {}", e); std::process::exit(1); } println!("已设置 {} = {}", key, raw);
        }
        "--sync" => {
            let st = load_state(); let (tx, _rx) = std::sync::mpsc::channel();
            let ctx = engine::AppCtx::new(st, tx);
            match engine::trigger_sync(&ctx, "cli") {
                Ok(id) => {
                    while ctx.is_running() { std::thread::sleep(Duration::from_millis(100)); }
                    let st = ctx.state.lock().unwrap();
                    if let Some(j) = st.jobs.iter().find(|j| j.id == id) { println!("同步任务 #{} 状态: {}，{}", j.id, j.status_label(), j.summary_text()); if !j.error.is_empty() { eprintln!("错误: {}", j.error); } if j.status != "success" { std::process::exit(1); } }
                }
                Err(e) => { eprintln!("启动同步失败: {}", e); std::process::exit(1); }
            }
        }
        "" => { run_gui(); }
        other => { eprintln!("未知参数: {}\n使用 --help 查看帮助", other); std::process::exit(2); }
    }
}

fn run_gui() {
    let st = load_state(); let (tx, rx) = std::sync::mpsc::channel();
    let ctx = engine::AppCtx::new(st, tx);
    // 把 rx 存入线程，转发到 glib 主循环不可行；UI 自己轮询 rx。这里需要让 ui 能访问 rx。
    // AppCtx 只保存 Sender；改为由 ui::run_ui 接收 Receiver。
    let code = ui::run_ui_with_rx(ctx, rx);
    std::process::exit(code);
}
