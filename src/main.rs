mod model;
mod store;
mod dash;
mod ytdlp;
mod sitegrab;
mod mcp;
mod series;
mod export;
mod events;
mod rss;
mod webhook;
mod engine;
mod theme;
mod app;
mod views;
mod ui;
mod pt;
#[cfg(test)]
mod tests;

use model::*;

fn print_help() {
    println!("FluxDown Linux 原生版 {}（纯 Rust + GTK3）\n\n用法:\n  fluxdown-native                       启动桌面界面\n  fluxdown-native --version | -V        显示版本\n  fluxdown-native --list [--json]       列出已保存任务\n  fluxdown-native --add <URL> [选项]    向队列添加链接（下次启动界面或再次 --run 时下载）\n      --dir <目录>        保存目录\n      --name <文件名>     文件名\n      --queue <id>        队列 id（默认 main）\n      --category <分类>   分类\n      --connections <N>   连接/分段数（1-32）\n      --limit-kib <N>     单任务限速 KiB/s（0=不限）\n      --checksum <值>     校验值（sha256:.../sha1:.../md5:...）\n      --paused            添加后暂停\n  fluxdown-native --export-txt <文件>   导出全部任务信息（TSV）\n  fluxdown-native --dump-css            输出当前主题 CSS\n  fluxdown-native --help               显示帮助\n\n支持协议: HTTP/HTTPS（动态分段 + 慢段接管 + 断点续传）、FTP（PASV + REST 续传）、HLS/m3u8（AES-128 解密）、DASH/MPD、yt-dlp 视频。
  新增选项:
      --engine <id>       引擎入口: fluxdown/qw_builtin/mdm/ghost/gopeed/ab/fluxdown_ext/xdm/jdownloader/motrix/persepolis/dlman/risuko/idm/ytdlp
  fluxdown-native --grab <URL> [--depth N] [--accept png,zip] [--dir 目录]     同步站点抓取（并入自 lensing-native）
  fluxdown-native --mcp                 启动 MCP stdio JSON-RPC 工具服务（并入自 sluice/qwdownload）
  fluxdown-native --ytdlp-check         检测 yt-dlp 是否可用并输出版本
  fluxdown-native 'm3u8dl://...'        解析 htdlp 协议链接加入队列并打开界面\n说明: 当前 Linux 原生精简版未内置 BitTorrent/eD2K P2P 引擎。", APP_VERSION);
}

fn find_opt(args: &[String], key: &str) -> Option<String> {
    args.iter().position(|a| a == key).and_then(|i| args.get(i + 1)).cloned()
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--version" || a == "-V") { println!("fluxdown-native {}", APP_VERSION); return; }
    if args.iter().any(|a| a == "--mcp") { mcp::run_mcp(); return; }
    if args.iter().any(|a| a == "--ytdlp-check") {
        let st = store::load_state();
        let (ok, ver) = ytdlp::check_ytdlp(&st.settings.ytdlp_path);
        println!("yt-dlp: {} ({}{})", st.settings.ytdlp_path, if ok { "可用 " } else { "不可用" }, ver);
        std::process::exit(if ok { 0 } else { 1 });
    }
    if let Some(gurl) = find_opt(&args, "--grab") {
        let st = store::load_state();
        let opts = sitegrab::GrabOptions {
            url: gurl,
            depth: find_opt(&args, "--depth").and_then(|v| v.parse().ok()).unwrap_or(1),
            accept: find_opt(&args, "--accept").unwrap_or_default(),
            save_dir: find_opt(&args, "--dir").unwrap_or_else(|| format!("{}/grab", st.settings.default_save_dir)),
            max_files: find_opt(&args, "--max-files").and_then(|v| v.parse().ok()).unwrap_or(200),
        };
        match sitegrab::run_grab(&opts, &st.settings, |l| println!("{l}")) {
            Ok(s) => { if s.failed > 0 && s.files == 0 { std::process::exit(1); } return; }
            Err(e) => { eprintln!("站点抓取失败: {e}"); std::process::exit(1); }
        }
    }
    if !args.iter().any(|a| a == "--add") {
    if let Some(proto) = args.iter().find(|a| a.trim_matches(|c| c == '"' || c == '\'').starts_with("m3u8dl:")) {
        let mut st = store::load_state();
        if let Some(p) = ytdlp::parse_m3u8dl(proto) {
            let dir = if p.save_dir.trim().is_empty() { st.settings.default_save_dir.clone() } else { p.save_dir.clone() };
            let _ = std::fs::create_dir_all(&dir);
            let t = DownloadTask { id: new_id("task"), name: if p.save_name.is_empty() { "video".into() } else { p.save_name.clone() }, url: p.url.clone(), kind: TaskKind::Ytdlp, state: if st.settings.auto_start { TaskState::Queued } else { TaskState::Paused }, save_dir: dir, connections: 4, queue_id: MAIN_QUEUE_ID.into(), category: "视频".into(), created_at: now_str(), user_agent: st.settings.default_user_agent.clone(), engine: EngineId::Ghost, headers: ytdlp::headers_to_text(&p.headers), ..Default::default() };
            st.tasks.insert(0, t);
            let _ = store::save_state(&st);
            println!("已解析 m3u8dl:// 协议链接: {}", p.url);
        }
        if args.len() == 1 { ui::run_app(); }
        return;
    }
    }
    if args.iter().any(|a| a == "--help" || a == "-h") { print_help(); return; }
    if args.iter().any(|a| a == "--dump-css") {
        let st = store::load_state();
        let t = theme::resolve(st.settings.theme_mode, &st.settings.theme_preset, st.settings.accent);
        print!("{}", theme::build_css(&t));
        return;
    }
    if args.iter().any(|a| a == "--list") {
        let st = store::load_state();
        if args.iter().any(|a| a == "--json") {
            println!("{}", serde_json::to_string_pretty(&serde_json::json!({
                "version": APP_VERSION, "tasks": st.tasks, "queues": st.queues,
            })).unwrap_or_default());
        } else {
            println!("{:<8} {:<10} {:>9} {:<12} {:<20} {}", "状态", "进度", "大小", "类型", "队列", "名称");
            for t in &st.tasks {
                println!("{:<8} {:>8.1}% {:>9} {:<12} {:<20} {}", t.state.label(), t.progress() * 100.0, t.size_text(), t.kind.label(), st.queue_name(&t.queue_id), t.name);
            }
            println!("\n共 {} 个任务（{} 个进行中）", st.tasks.len(), st.tasks.iter().filter(|t| t.state.is_active()).count());
        }
        return;
    }
    if let Some(path) = find_opt(&args, "--export-txt") {
        let st = store::load_state();
        let refs: Vec<&DownloadTask> = st.tasks.iter().collect();
        let text = export::task_info_text(&refs, false);
        if let Err(e) = std::fs::write(&path, format!("{text}\n")) { eprintln!("导出失败: {e}"); std::process::exit(1); }
        println!("已导出 {} 个任务到 {}", st.tasks.len(), path);
        return;
    }
    if args.iter().any(|a| a == "--add") {
        let mut st = store::load_state();
        let urls: Vec<String> = args.iter().enumerate().filter(|(i, a)| *a == "--add" && args.get(i + 1).is_some()).map(|(i, _)| args[i + 1].clone()).collect();
        if urls.is_empty() { eprintln!("缺少 URL"); std::process::exit(2); }
        let dir = find_opt(&args, "--dir").unwrap_or_else(|| st.settings.default_save_dir.clone());
        let queue = find_opt(&args, "--queue").unwrap_or_else(|| MAIN_QUEUE_ID.into());
        let category = find_opt(&args, "--category").unwrap_or_else(|| "未分类".into());
        let connections: u32 = find_opt(&args, "--connections").and_then(|v| v.parse().ok()).unwrap_or(st.settings.default_connections).clamp(1, 32);
        let limit_kib: f64 = find_opt(&args, "--limit-kib").and_then(|v| v.parse().ok()).unwrap_or(0.0);
        let paused = args.iter().any(|a| a == "--paused") || !st.settings.auto_start;
        let name_override = find_opt(&args, "--name").unwrap_or_default();
        let checksum = find_opt(&args, "--checksum").unwrap_or_default();
        let mut entries: Vec<export::LinkEntry> = Vec::new();
        let mut plain_urls: Vec<String> = Vec::new();
        for u in &urls {
            let t = u.trim();
            if t.to_lowercase().starts_with("m3u8dl:") {
                entries.push(export::LinkEntry { url: t.to_string(), name: String::new(), size: None, checksum: String::new(), file_name_prefilled: false });
            } else if !t.is_empty() { plain_urls.push(t.to_string()); }
        }
        if !plain_urls.is_empty() { entries.extend(export::parse_entries(&plain_urls.join("\n"))); }
        if entries.is_empty() { eprintln!("未找到有效链接"); std::process::exit(2); }
        let single = entries.len() == 1;
        let mut added = 0;
        let engine_arg = find_opt(&args, "--engine").unwrap_or_default();
        let mut headers_override = String::new();
        for e in entries {
            let mut url = e.url.clone();
            let mut name_override_e = name_override.clone();
            let mut dir_e = dir.clone();
            let mut from_protocol = false;
            if url.trim().to_lowercase().starts_with("m3u8dl:") {
                from_protocol = true;
                let Some(p) = ytdlp::parse_m3u8dl(&url) else { eprintln!("m3u8dl:// 链接解析失败，已跳过"); continue; };
                url = p.url;
                if name_override_e.trim().is_empty() { name_override_e = p.save_name; }
                if !p.save_dir.trim().is_empty() { dir_e = p.save_dir.clone(); }
                headers_override = ytdlp::headers_to_text(&p.headers);
            }
            let mut kind = if from_protocol { TaskKind::Ytdlp } else { TaskKind::from_url(&url) };
            let engine = if from_protocol || engine_arg == "ytdlp" { kind = TaskKind::Ytdlp; EngineId::Ghost }
                else if engine_arg.is_empty() || engine_arg == "auto" { st.settings.default_engine }
                else { EngineId::parse(&engine_arg) };
            let mut name = if single && !name_override_e.trim().is_empty() { name_override_e.clone() } else if !e.name.is_empty() { e.name.clone() } else { export::link_name(&url) };
            if name.is_empty() { name = "download.bin".into(); }
            let _ = std::fs::create_dir_all(&dir_e);
            let p2p = kind.is_p2p();
            let t = DownloadTask {
                id: new_id("task"), name, url: url.clone(), kind, state: if p2p { TaskState::Failed } else if paused { TaskState::Paused } else { TaskState::Queued },
                save_dir: dir_e.clone(), file_path: String::new(), size_bytes: e.size.unwrap_or(0), downloaded_bytes: 0, speed_bps: 0,
                connections, queue_id: queue.clone(), category: category.clone(), created_at: now_str(), completed_at: String::new(),
                error: if p2p { format!("当前 Linux 原生精简版未内置 {} P2P 引擎", kind.label()) } else { String::new() },
                supports_range: kind == TaskKind::Ftp, resumable: kind != TaskKind::Http, segments: vec![],
                checksum: if !e.checksum.is_empty() { e.checksum } else if single { checksum.clone() } else { String::new() },
                user_agent: st.settings.default_user_agent.clone(), speed_limit_bps: parse_bps_from_kib(limit_kib), paused_by_user: paused,
                hls_done: 0, hls_total: 0, final_url: String::new(), content_type: String::new(), verify_failed: false,
                engine, headers: if !headers_override.is_empty() { headers_override.clone() } else { String::new() },
            };
            println!("已添加: {} [{} · {}] -> {}", t.name, t.kind.label(), t.engine.short(), PathDisplay::of(&dir_e));
            st.tasks.insert(0, t); added += 1;
        }
        if let Err(e) = store::save_state(&st) { eprintln!("{e}"); std::process::exit(1); }
        println!("共添加 {added} 个任务（配置: {}）", store::state_path().display());
        return;
    }
    ui::run_app();
}

struct PathDisplay;
impl PathDisplay { fn of(s: &str) -> String { s.to_string() } }
