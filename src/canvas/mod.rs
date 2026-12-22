//! 豆包画布助手（doubao-release V1.4.7 语义的纯 Rust 原生实现，并入豆包电脑版 3.3.0）
//! 账号池 + 视频生成任务队列 + 豆包/即梦页面驱动（系统 Chromium CDP）+ 字字动画插件 HTTP 接口。

pub mod cdp;
pub mod scheduler;
pub mod server;
pub mod store;
pub mod ui;
pub mod worker;

pub use store::CanvasHandle;
use std::sync::OnceLock;

static GLOBAL: OnceLock<CanvasHandle> = OnceLock::new();

pub fn global() -> CanvasHandle {
    GLOBAL.get_or_init(|| store::CanvasShared::load()).clone()
}

/// 主程序启动时调用：后台启动调度器与本地插件 HTTP 服务（127.0.0.1:18765）
pub fn boot_background() -> CanvasHandle {
    let h = global();
    scheduler::start_scheduler(h.clone());
    server::start_server(h.clone());
    h
}

fn arg_after(args: &[String], key: &str) -> Option<String> {
    args.iter().position(|a| a == key).and_then(|i| args.get(i + 1)).cloned()
}

fn has_flag(args: &[String], key: &str) -> bool {
    args.iter().any(|a| a == key)
}

/// 命令行入口：返回 Some(exit_code) 表示这是画布助手子命令，不进入 GTK 界面。
pub fn cli(args: &[String]) -> Option<i32> {
    let cmd = args.get(1).map(|s| s.as_str()).unwrap_or("");
    match cmd {
        "--canvas-help" | "--canvas" => {
            println!("豆包画布助手 · Linux 原生版 v{}（纯 Rust + GTK3 + 系统 Chromium CDP）", store::CANVAS_VERSION);
            println!();
            println!("用法：");
            println!("  doubao-desktop --canvas-open                         在主程序内打开原生画布助手窗口");
            println!("  doubao-desktop --canvas-gui                          仅启动原生画布助手独立窗口（调试/测试）");
            println!("  doubao-desktop --canvas-list                         列出账号、任务、设置");
            println!("  doubao-desktop --canvas-add-account NAME [doubao|jimeng] [GROUP] [LIMIT]");
            println!("  doubao-desktop --canvas-add-task PROMPT [--mode chat|canvas|popup|jimeng] [--model M] [--ratio 16:9] [--duration 15s] [--resolution 720P] [--account ID] [--group G] [--project P] [--shot N]");
            println!("  doubao-desktop --canvas-run                          启动调度器执行队列并等待全部任务结束");
            println!("  doubao-desktop --canvas-serve                        仅启动本地插件接口(127.0.0.1:18765)与调度器");
            println!("  doubao-desktop --canvas-reset-account ID             重置账号次数/冷却");
            println!("  doubao-desktop --canvas-toggle-account ID            切换账号启用状态");
            println!();
            println!("配置/数据目录：{}（可用 DOUBAO_CANVAS_DIR 覆盖）", store::canvas_dir().display());
            println!("环境变量：DOUBAO_CANVAS_CHAT_URL / DOUBAO_CANVAS_JIMENG_URL 可覆盖页面地址（测试用），DOUBAO_CHROME 指定浏览器。");
            Some(0)
        }
        "--canvas-list" => {
            let h = global();
            let snap = h.snapshot();
            println!("豆包画布助手 v{}  数据目录：{}", store::CANVAS_VERSION, h.dir.display());
            let settings = snap.get("settings").cloned().unwrap_or(serde_json::json!({}));
            println!("设置：并发 {} ｜ 超时 {}s ｜ 默认模型 {} ｜ 比例 {} ｜ 时长 {} ｜ 清晰度 {} ｜ 暂停 {}",
                settings["max_concurrency"], settings["timeout_sec"], settings["model"].as_str().unwrap_or(""),
                settings["ratio"].as_str().unwrap_or(""), settings["duration"].as_str().unwrap_or(""),
                settings["resolution"].as_str().unwrap_or(""), settings["paused"]);
            println!("下载目录：{}", settings["downloads_dir"].as_str().unwrap_or(""));
            let accounts: Vec<store::Account> = serde_json::from_value(snap["accounts"].clone()).unwrap_or_default();
            println!("\n账号（{}）：", accounts.len());
            for a in &accounts {
                println!("  {}  {}  [{}]  {}  {}", a.id, a.name, a.platform, if a.logged_in { "已登录" } else { "未登录" }, store::account_state_line(a));
            }
            let tasks: Vec<store::Task> = serde_json::from_value(snap["tasks"].clone()).unwrap_or_default();
            println!("\n任务（{}）：", tasks.len());
            for t in &tasks {
                println!("  {}  [{}]  mode={} model={} account={}  {}", t.id, store::status_text(&t.status), t.mode, t.model, t.account_name, t.prompt.chars().take(48).collect::<String>());
                if !t.error.is_empty() { println!("      错误[{}]: {}", t.error_code, t.error); }
                if !t.result_path.is_empty() { println!("      成片: {}", t.result_path); }
            }
            Some(0)
        }
        "--canvas-add-account" => {
            let h = global();
            let name = args.get(2).cloned().unwrap_or_else(|| format!("账号 {}", h.data.lock().unwrap().accounts.len() + 1));
            let platform = args.get(3).map(|s| s.as_str()).unwrap_or("doubao");
            let group = args.get(4).map(|s| s.as_str()).unwrap_or("");
            let limit: i64 = args.get(5).and_then(|s| s.parse().ok()).unwrap_or(0);
            let acc = h.add_account(&name, platform, group, limit);
            println!("已添加账号：{}  平台={}  分组={}  上限={}  资料目录={}", acc.id, acc.platform, acc.group, acc.limit, store::profile_path(&h, &acc).display());
            Some(0)
        }
        "--canvas-reset-account" => {
            let id = args.get(2).cloned().unwrap_or_default();
            let h = global();
            h.reset_account_counts(if id.is_empty() { None } else { Some(&id) });
            println!("已重置账号次数/冷却：{}", if id.is_empty() { "全部".to_string() } else { id });
            Some(0)
        }
        "--canvas-toggle-account" => {
            let id = args.get(2).cloned().unwrap_or_default();
            let h = global();
            let en = h.data.lock().unwrap().accounts.iter().find(|a| a.id == id).map(|a| a.enabled);
            match en {
                Some(v) => { h.update_account(&id, serde_json::json!({"enabled": !v})); println!("账号 {} 启用状态：{} -> {}", id, v, !v); Some(0) }
                None => { eprintln!("账号不存在：{}", id); Some(2) }
            }
        }
        "--canvas-add-task" => {
            let h = global();
            let prompt = args.get(2).cloned().unwrap_or_default();
            if prompt.trim().is_empty() {
                eprintln!("缺少提示词：doubao-desktop --canvas-add-task \"提示词\"");
                return Some(2);
            }
            let mut payload = serde_json::json!({"prompt": prompt});
            for (flag, key) in [("--mode", "mode"), ("--model", "model"), ("--ratio", "ratio"), ("--duration", "duration"), ("--resolution", "resolution"), ("--account", "account"), ("--group", "account_group"), ("--project", "project"), ("--shot", "shot")] {
                if let Some(v) = arg_after(args, flag) {
                    payload[key] = serde_json::Value::String(v);
                }
            }
            if let Some(imgs) = arg_after(args, "--images") {
                let arr: Vec<String> = imgs.split(';').filter(|s| !s.trim().is_empty()).map(|s| s.trim().to_string()).collect();
                payload["images"] = serde_json::json!(arr);
            }
            match h.create_task(&payload) {
                Ok(t) => { println!("已创建任务：{}  状态={}", t.id, store::status_text(&t.status)); Some(0) }
                Err(e) => { eprintln!("创建失败：{}", e); Some(2) }
            }
        }
        "--canvas-run" => {
            let h = boot_background();
            println!("调度器已启动，执行队列中…（Ctrl+C 结束）");
            loop {
                let (queued, active, paused) = {
                    let p = h.data.lock().unwrap();
                    let q = p.tasks.iter().filter(|t| t.status == "queued" && !t.cancel_requested).count();
                    let a = p.tasks.iter().filter(|t| matches!(t.status.as_str(), "running" | "generating" | "downloading")).count();
                    (q, a, p.settings.paused)
                };
                if queued == 0 && active == 0 {
                    break;
                }
                if paused && queued > 0 && active == 0 {
                    println!("调度已暂停，仍有 {} 个排队任务；退出", queued);
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(400));
            }
            let snap = h.snapshot();
            println!("队列结束：{}", serde_json::to_string(&snap["summary"]).unwrap_or_default());
            let tasks: Vec<store::Task> = serde_json::from_value(snap["tasks"].clone()).unwrap_or_default();
            let mut fail = false;
            for t in tasks {
                if t.status == "done" && !t.result_path.is_empty() {
                    println!("  [done] {} -> {}", t.id, t.result_path);
                } else if t.status == "failed" {
                    println!("  [failed] {} [{}] {} ({})", t.id, t.error_code, t.error, t.prompt.chars().take(40).collect::<String>());
                    fail = true;
                }
            }
            // 释放锁线程后直接退出（后台线程为 detached）
            Some(if fail { 2 } else { 0 })
        }
        "--canvas-serve" => {
            let h = boot_background();
            let port = h.data.lock().unwrap().settings.port;
            println!("本地插件接口已监听 http://127.0.0.1:{}（Ctrl+C 结束）", port);
            loop { std::thread::sleep(std::time::Duration::from_secs(3600)); }
            #[allow(unreachable_code)]
            Some(0)
        }
        "--canvas-gui" | "--canvas-open" => None,
        _ => None,
    }
}

/// 无界面快速验证（仅测试/调试用）：用 chat 模式跑单个任务并等结束
pub fn run_headless_once() -> i32 {
    let h = boot_background();
    loop {
        let active = {
            let p = h.data.lock().unwrap();
            p.tasks.iter().filter(|t| matches!(t.status.as_str(), "running" | "generating" | "downloading")).count()
        };
        let queued = {
            let p = h.data.lock().unwrap();
            p.tasks.iter().filter(|t| t.status == "queued" && !t.cancel_requested).count()
        };
        if active == 0 && queued == 0 { break; }
        std::thread::sleep(std::time::Duration::from_millis(400));
    }
    0
}