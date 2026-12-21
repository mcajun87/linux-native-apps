//! daily-checkin — 每日自动签到 / 领积分（Linux 原生纯 Rust + GTK3 版）
//! 源码对应：kgwl886/daily-checkin（checkin.ps1 + cdp.js + server.js + public/index.html）

mod cdp;
mod config;
mod css;
mod detect;
mod engine;
mod export;
mod schedule;
mod ui;

use engine::{RunMode, RunOptions};
use std::path::PathBuf;
use std::sync::Arc;

const HELP: &str = r#"daily-checkin 1.0.0 — 每日自动签到 / 领积分（Linux 原生纯 Rust + GTK3）

用法:
  daily-checkin                              打开原生暗色控制台（GTK3）
  daily-checkin --mode run|scan              无界面运行一次（run=签到, scan=列出调试目标）
        [--only NAME] [--force] [--passive] [--skip-net]
  daily-checkin --detect                     探测本机客户端并生成/修复 apps_config.json
  daily-checkin --install [--time HH:MM] [--refresh-time HH:MM]
                                             安装 systemd --user timer + 登录自启（默认 10:05）
  daily-checkin --uninstall                  移除定时任务与登录自启
  daily-checkin --export-skill [--out PATH]  导出 Trae Skill zip（默认 dist/daily-checkin-skill.zip）

配置目录: DAILY_CHECKIN_HOME 或 $XDG_CONFIG_HOME/daily-checkin 或 ~/.config/daily-checkin
文件: apps_config.json, apps_config.example.json, logs/checkin.log, logs/lastrun_<app>.txt
"#;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut mode: Option<RunMode> = None;
    let mut only: Option<String> = None;
    let mut force = false;
    let mut passive = false;
    let mut skip_net = std::env::var("DAILY_CHECKIN_SKIP_NET").map(|v| v == "1" || v.eq_ignore_ascii_case("true")).unwrap_or(false);
    let mut detect = false;
    let mut install = false;
    let mut uninstall = false;
    let mut export = false;
    let mut time: Option<String> = None;
    let mut refresh_time: Option<String> = None;
    let mut out: Option<PathBuf> = None;
    let mut ui_flag = false;
    let mut cli_any = false;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-h" | "--help" => { print!("{}", HELP); return; }
            "--ui" => { ui_flag = true; i += 1; }
            "--mode" => {
                i += 1;
                let v = args.get(i).map(|s| s.as_str()).unwrap_or("");
                mode = Some(match v { "scan" => RunMode::Scan, _ => RunMode::Run });
                cli_any = true; i += 1;
            }
            "--only" => { i += 1; only = args.get(i).cloned(); cli_any = true; i += 1; }
            "--force" => { force = true; cli_any = true; i += 1; }
            "--passive" => { passive = true; cli_any = true; i += 1; }
            "--skip-net" => { skip_net = true; cli_any = true; i += 1; }
            "--detect" => { detect = true; cli_any = true; i += 1; }
            "--install" => { install = true; cli_any = true; i += 1; }
            "--uninstall" => { uninstall = true; cli_any = true; i += 1; }
            "--export-skill" => { export = true; cli_any = true; i += 1; }
            "--time" => { i += 1; time = args.get(i).cloned(); cli_any = true; i += 1; }
            "--refresh-time" => { i += 1; refresh_time = args.get(i).cloned(); cli_any = true; i += 1; }
            "--out" => { i += 1; out = args.get(i).map(PathBuf::from); cli_any = true; i += 1; }
            other => { eprintln!("未知参数: {}\n\n{}", other, HELP); std::process::exit(2); }
        }
    }

    if uninstall {
        for l in schedule::uninstall() { println!("{}", l); }
        return;
    }
    if install {
        let rt = refresh_time.unwrap_or_else(|| "10:05".to_string());
        match schedule::install(time.as_deref(), &rt) {
            Ok(lines) => { for l in lines { println!("{}", l); } }
            Err(e) => { eprintln!("安装失败: {}", e); std::process::exit(1); }
        }
        return;
    }
    if detect {
        match detect::detect_apps() {
            Ok(res) => {
                for l in res.lines { println!("{}", l); }
            }
            Err(e) => { eprintln!("探测失败: {}", e); std::process::exit(1); }
        }
        return;
    }
    if export {
        match export::export_skill(out.as_deref()) {
            Ok((p, kb)) => println!("已导出 {} ({} KB)", p.display(), kb),
            Err(e) => { eprintln!("导出失败: {}", e); std::process::exit(1); }
        }
        return;
    }

    if cli_any && !ui_flag {
        let opts = RunOptions { mode: mode.unwrap_or(RunMode::Run), only, force, passive, skip_net };
        let sink: engine::Sink = Arc::new(|line: String| { print!("{}", line); let _ = std::io::Write::flush(&mut std::io::stdout()); });
        let code = engine::run(&opts, Some(sink));
        std::process::exit(code);
    }

    // 默认：原生 GTK3 控制台
    if let Err(e) = ui::run(ui_flag) {
        eprintln!("{}", e);
        std::process::exit(1);
    }
}
