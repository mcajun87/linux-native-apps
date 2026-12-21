mod app;
mod model;
mod tracer;

use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc;
use std::sync::Arc;

fn usage() {
    println!("MiniHIPS 原生版 1.0.0 — Linux 进程级文件访问控制\n\n用法：\n  minihips-native                         打开 GTK3 图形界面\n  minihips-native --run <命令>            无界面监控并拦截命令（打印访问事件）\n  minihips-native --rules <路径> --run .. 使用指定规则文件\n  minihips-native --list-rules            打印当前规则\n  minihips-native --version");
}

fn main() {
    let raw: Vec<String> = std::env::args().skip(1).collect();
    if raw.iter().any(|a| a == "--help" || a == "-h") { usage(); return; }
    if raw.iter().any(|a| a == "--version" || a == "-V") { println!("MiniHIPS 原生版 1.0.0 (Rust + GTK3)"); return; }
    let mut rules_path: Option<PathBuf> = None;
    let mut command: Option<String> = None;
    let mut list_rules = false;
    let mut i = 0;
    while i < raw.len() {
        match raw[i].as_str() {
            "--rules" => { if i + 1 < raw.len() { rules_path = Some(PathBuf::from(&raw[i + 1])); i += 2; } else { i += 1; } }
            "--run" => {
                let rest = raw[i + 1..].join(" ");
                command = Some(rest);
                break;
            }
            "run" => { command = Some(raw[i + 1..].join(" ")); break; }
            "--list-rules" => { list_rules = true; i += 1; }
            _ => { i += 1; }
        }
    }
    if list_rules {
        let rules = model::load_rules(rules_path.as_ref());
        for r in rules {
            println!("[{}] {:<5} {:<40} {:<8} busy={} {}", if r.enabled { "启用" } else { "停用" }, r.action, r.path, r.access, r.process, r.note);
        }
        return;
    }
    if let Some(cmd) = command {
        if cmd.trim().is_empty() { eprintln!("--run 需要一条命令，例如：minihips-native --run \"cat /tmp/secret.txt\""); std::process::exit(2); }
        let rules = model::load_rules(rules_path.as_ref());
        let (tx, rx) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let handle = std::thread::spawn(move || tracer::run_traced(&cmd, rules, tx, stop));
        let mut exit_code = 1;
        while let Ok(msg) = rx.recv() {
            match msg {
                tracer::TraceMsg::Started { .. } => {}
                tracer::TraceMsg::Event(e) => {
                    println!("{} {:<5} {}({}) {} {}", e.time, e.action, e.process, e.pid, if e.access == "write" { "写入" } else { "读取" }, e.path);
                }
                tracer::TraceMsg::Finished { exit_code: code, error } => {
                    if let Some(err) = error { eprintln!("[{err}]"); }
                    exit_code = code;
                    break;
                }
            }
        }
        let res = handle.join().unwrap_or(Err("追踪线程崩溃".into()));
        if let Err(e) = res { eprintln!("MiniHIPS 错误：{e}"); std::process::exit(2); }
        std::process::exit(exit_code);
    }
    app::run_gui();
}
