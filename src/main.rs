mod app;
mod engine;
mod model;

fn usage() {
    println!("SSZ 原生版 1.0.0 — Linux 原生行为检测 EDR\n\n用法：\n  ssz-native                    启动图形界面（告警/设置，自动连接或拉起引擎）\n  ssz-native --engine           前台运行检测引擎（Unix Socket 服务）\n  ssz-native --replay <file>    回放 events.jsonl 并输出命中告警\n  ssz-native --seed             初始化数据目录中的规则 / Sigma / IOC\n  ssz-native --version");
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--help" || a == "-h") { usage(); return; }
    if args.iter().any(|a| a == "--version" || a == "-V") { println!("SSZ 原生版 1.0.0 (Rust + GTK3)"); return; }
    if args.iter().any(|a| a == "--engine") {
        engine::run_engine();
    }
    if let Some(i) = args.iter().position(|a| a == "--replay") {
        let path = args.get(i + 1).cloned().unwrap_or_default();
        if path.is_empty() { eprintln!("--replay 需要 events.jsonl 路径"); std::process::exit(2); }
        std::process::exit(engine::replay_file(&path));
    }
    if args.iter().any(|a| a == "--seed") {
        engine::seed_data_dir();
        println!("已初始化数据目录：{}", model::data_dir().display());
        return;
    }
    app::run_gui();
}
