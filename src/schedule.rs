//! 开机 / 每日定时运行（对应 install.ps1 注册计划任务）。
//! Linux 原生实现：systemd --user service + timer，登录时由 XDG autostart 触发。

use crate::config;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::Command;

fn config_base() -> PathBuf {
    std::env::var("XDG_CONFIG_HOME").ok().filter(|s| !s.trim().is_empty()).map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| ".".into())).join(".config"))
}
fn systemd_dir() -> PathBuf { config_base().join("systemd/user") }
fn autostart_dir() -> PathBuf { config_base().join("autostart") }
fn exe_path() -> String {
    std::env::current_exe().ok().and_then(|p| p.canonicalize().ok()).unwrap_or_else(|| PathBuf::from("daily-checkin"))
        .to_string_lossy().to_string()
}
fn valid_hhmm(s: &str) -> bool {
    let parts: Vec<&str> = s.trim().split(':').collect();
    if parts.len() != 2 { return false; }
    matches!((parts[0].parse::<u32>(), parts[1].parse::<u32>()), (Ok(h), Ok(m)) if h < 24 && m < 60)
}
fn quote_systemd(s: &str) -> String { format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\"")) }
fn quote_desktop(s: &str) -> String { format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\"")) }

fn run_systemctl(args: &[&str]) -> String {
    match Command::new("systemctl").args(args).output() {
        Ok(o) => {
            let out = format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
            let t = out.trim();
            if o.status.success() { "ok".into() } else { t.lines().next().unwrap_or("failed").to_string() }
        }
        Err(e) => e.to_string(),
    }
}

fn link_force(link: &Path, target: &Path) {
    if let Some(parent) = link.parent() { let _ = fs::create_dir_all(parent); }
    if link.exists() || fs::symlink_metadata(link).is_ok() { let _ = fs::remove_file(link); }
    let _ = symlink(target, link);
}

pub fn install(custom_time: Option<&str>, refresh_time: &str) -> Result<Vec<String>, String> {
    let exe = exe_path();
    let home = config::home_dir();
    let sd = systemd_dir();
    fs::create_dir_all(&sd).map_err(|e| e.to_string())?;
    let service_path = sd.join("daily-checkin.service");
    let timer_path = sd.join("daily-checkin.timer");
    let env_line = if std::env::var("DAILY_CHECKIN_HOME").is_ok() {
        format!("Environment=\"DAILY_CHECKIN_HOME={}\"\n", home.display())
    } else { String::new() };
    let service = format!(
        "[Unit]\nDescription=Daily Checkin (每日自动签到 / 领积分)\nAfter=network-online.target\nWants=network-online.target\n\n[Service]\nType=oneshot\nExecStart={} --mode run\n{}TimeoutStartSec=600\n",
        quote_systemd(&exe), env_line
    );
    fs::write(&service_path, service).map_err(|e| e.to_string())?;

    let timer_cal = if let Some(t) = custom_time {
        if !valid_hhmm(t) { return Err(format!("时间格式无效（应为 HH:MM）：{}", t)); }
        format!("*-*-* {}:00", t.trim())
    } else {
        if !valid_hhmm(refresh_time) { return Err(format!("刷新时间格式无效（应为 HH:MM）：{}", refresh_time)); }
        format!("*-*-* {}:00", refresh_time.trim())
    };
    let timer = format!(
        "[Unit]\nDescription=Daily Checkin daily trigger\n\n[Timer]\nOnCalendar={}\nPersistent=true\nAccuracySec=1min\n\n[Install]\nWantedBy=timers.target\n",
        timer_cal
    );
    fs::write(&timer_path, timer).map_err(|e| e.to_string())?;

    // 启用 timer（固定时间模式）或 timer + 登录自启（默认）
    link_force(&sd.join("timers.target.wants/daily-checkin.timer"), &timer_path);
    let login_link = sd.join("default.target.wants/daily-checkin.service");
    let auto_path = autostart_dir().join("daily-checkin.desktop");
    let mut lines = Vec::new();
    let desc;
    if custom_time.is_some() {
        let _ = fs::remove_file(&login_link);
        let _ = fs::remove_file(&auto_path);
        desc = format!("Runs daily at {}.", custom_time.unwrap().trim());
    } else {
        link_force(&login_link, &service_path);
        fs::create_dir_all(autostart_dir()).map_err(|e| e.to_string())?;
        let exec = if std::env::var("DAILY_CHECKIN_HOME").is_ok() {
            format!("env DAILY_CHECKIN_HOME={} {} --mode run", quote_desktop(&home.to_string_lossy()), quote_desktop(&exe))
        } else { format!("{} --mode run", quote_desktop(&exe)) };
        let desktop = format!(
            "[Desktop Entry]\nType=Application\nName=每日自动签到\nComment=daily_checkin 登录时自动运行\nExec={}\nTerminal=false\nNoDisplay=true\nX-GNOME-Autostart-enabled=true\n",
            exec
        );
        fs::write(&auto_path, desktop).map_err(|e| e.to_string())?;
        desc = format!("Runs at user logon (XDG autostart) and daily at {}.", refresh_time.trim());
    }
    let _ = run_systemctl(&["--user", "daemon-reload"]);
    let st = run_systemctl(&["--user", "enable", "--now", "daily-checkin.timer"]);
    if st != "ok" { lines.push(format!("systemctl --user enable 未成功（{}），已写入 unit 文件，登录后系统会自动加载。", st)); }
    lines.push(format!("已注册 systemd --user 定时任务 'daily-checkin' -> {}", desc));
    lines.push(format!("Service: {}", service_path.display()));
    lines.push(format!("Timer:   {}", timer_path.display()));
    if custom_time.is_none() { lines.push(format!("Autostart: {}", auto_path.display())); }
    lines.push(format!("Log file: {}", config::log_path().display()));
    lines.push("立即测试: daily-checkin --mode run --force".into());
    lines.push("移除:     daily-checkin --uninstall".into());
    Ok(lines)
}

pub fn uninstall() -> Vec<String> {
    let sd = systemd_dir();
    let auto_path = autostart_dir().join("daily-checkin.desktop");
    let _ = run_systemctl(&["--user", "disable", "--now", "daily-checkin.timer"]);
    let mut removed = false;
    for p in [
        sd.join("daily-checkin.service"), sd.join("daily-checkin.timer"),
        sd.join("timers.target.wants/daily-checkin.timer"), sd.join("default.target.wants/daily-checkin.service"),
        auto_path,
    ] {
        if fs::symlink_metadata(&p).is_ok() {
            if fs::remove_file(&p).is_ok() { removed = true; }
        }
    }
    let _ = run_systemctl(&["--user", "daemon-reload"]);
    if removed {
        vec!["Removed daily-checkin systemd timer/service and autostart entry.".into()]
    } else {
        vec!["daily-checkin systemd timer/service not found.".into()]
    }
}
