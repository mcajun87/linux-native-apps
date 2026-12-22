mod model;
mod prompt;
mod provider;
mod server;
mod sim;
mod theme;
mod ui;

use model::{Config, APP_VERSION};

fn usage() {
    println!("rmmz-npc-native {} — RMMZ_GPT_movement Linux 原生版", APP_VERSION);
    println!("用法：");
    println!("  rmmz-npc-native                         打开 GTK3 工作台（自动启动本地 :8000 服务）");
    println!("  rmmz-npc-native --serve [--port N]      仅启动兼容服务（无界面，POST /v1/completions）");
    println!("  rmmz-npc-native --provider mock|doubao|ollama|openai  指定模型提供方（仅本次运行）");
    println!("  rmmz-npc-native --export-plugin <目录>  导出 RPG Maker MZ 插件 test.js");
    println!("  rmmz-npc-native --ask <文本>            通过本地兼容服务语义直接提问一次并打印回复（调试）");
    println!("  rmmz-npc-native --version | --help");
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--help" || a == "-h") { usage(); return; }
    if args.iter().any(|a| a == "--version" || a == "-V") { println!("rmmz-npc-native {}", APP_VERSION); return; }

    let mut cfg = Config::load();
    if let Some(i) = args.iter().position(|a| a == "--provider") {
        if let Some(v) = args.get(i + 1) { cfg.provider = v.trim().to_string(); cfg.apply_provider_defaults(); }
    }
    if let Some(i) = args.iter().position(|a| a == "--port") {
        if let Some(v) = args.get(i + 1) { if let Ok(p) = v.parse::<u16>() { cfg.port = p; } }
    }
    if args.iter().any(|a| a == "--serve") {
        match server::start(cfg.clone(), cfg.port) {
            Ok(h) => {
                println!("[rmmz-npc-native] 本地兼容服务：http://127.0.0.1:{}/v1/completions", h.port);
                println!("[rmmz-npc-native] 提供方：{} · 模型：{}", cfg.provider_label(), cfg.model);
                loop { std::thread::sleep(std::time::Duration::from_secs(3600)); }
            }
            Err(e) => { eprintln!("启动失败：{}", e); std::process::exit(1); }
        }
    }
    if let Some(i) = args.iter().position(|a| a == "--export-plugin") {
        if let Some(dir) = args.get(i + 1) {
            let path = std::path::Path::new(dir).join("test.js");
            if let Some(parent) = path.parent() { let _ = std::fs::create_dir_all(parent); }
            match std::fs::write(&path, include_str!("../assets/rmmz/test.js")) {
                Ok(()) => { println!("已导出 RMMZ 插件：{}", path.display()); return; }
                Err(e) => { eprintln!("导出失败：{}", e); std::process::exit(1); }
            }
        }
    }
    if let Some(i) = args.iter().position(|a| a == "--ask") {
        if let Some(q) = args.get(i + 1) {
            let history = vec![
                model::Message { role: "system".into(), content: cfg.system_prompt.clone() },
                model::Message { role: "user".into(), content: q.clone() },
            ];
            match provider::chat(&cfg, &history) {
                Ok(text) => { let r = prompt::parse_npc_reply(&text); println!("{}", serde_json::to_string_pretty(&r).unwrap_or(text)); }
                Err(e) => { eprintln!("请求失败：{}", e); std::process::exit(1); }
            }
            return;
        }
    }
    ui_entry(cfg);
}

fn ui_entry(cfg: Config) {
    std::process::exit(ui::run(cfg));
}
