//! 签到引擎（纯 Rust 移植自 checkin.ps1）。

use crate::cdp;
use crate::config::{self, AppEntry};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::net::{TcpStream, ToSocketAddrs};
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

pub type Sink = Arc<dyn Fn(String) + Send + Sync>;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RunMode { Run, Scan }

#[derive(Clone, Debug)]
pub struct RunOptions {
    pub mode: RunMode,
    pub only: Option<String>,
    pub force: bool,
    pub passive: bool,
    pub skip_net: bool,
}

impl Default for RunOptions {
    fn default() -> Self {
        Self { mode: RunMode::Run, only: None, force: false, passive: false, skip_net: false }
    }
}

pub struct Logger {
    path: std::path::PathBuf,
    sink: Option<Sink>,
}
impl Logger {
    pub fn new(sink: Option<Sink>) -> Self {
        let dir = config::log_dir();
        let _ = fs::create_dir_all(&dir);
        Self { path: config::log_path(), sink }
    }
    pub fn log(&self, msg: &str) {
        let line = format!("[{}] {}", config::now_str(), msg);
        if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(&self.path) {
            let _ = writeln!(f, "{}", line);
        }
        if let Some(s) = &self.sink { s(format!("{}\n", line)); }
    }
    pub fn raw(&self, text: &str) {
        if let Some(s) = &self.sink { s(text.to_string()); }
    }
}

// ---------------- 进程识别与清理（Linux /proc） ----------------

pub fn proc_alive(pid: i32) -> bool {
    if pid <= 0 { return false; }
    Path::new(&format!("/proc/{}", pid)).exists()
}

fn read_comm(pid: i32) -> String {
    fs::read_to_string(format!("/proc/{}/comm", pid)).unwrap_or_default().trim().to_string()
}
fn read_cmdline(pid: i32) -> Vec<String> {
    let raw = fs::read(format!("/proc/{}/cmdline", pid)).unwrap_or_default();
    raw.split(|b| *b == 0).filter(|s| !s.is_empty()).map(|s| String::from_utf8_lossy(s).to_string()).collect()
}
fn proc_state(pid: i32) -> char {
    fs::read_to_string(format!("/proc/{}/stat", pid)).ok()
        .and_then(|s| s.rsplit_once(')').map(|(_, r)| r.trim().chars().next().unwrap_or(' ')))
        .unwrap_or(' ')
}

fn cmdline_matches(args: &[String], name_lower: &str) -> bool {
    for a in args.iter().take(2) {
        // 直接可执行文件或 shebang 脚本的脚本路径
        if let Some(base) = Path::new(a).file_name().and_then(|x| x.to_str()) {
            if base.to_lowercase() == name_lower { return true; }
        }
    }
    false
}

pub fn find_procs(name: &str) -> Vec<i32> {
    if name.trim().is_empty() { return vec![]; }
    let name_lower = name.to_lowercase();
    let me = std::process::id() as i32;
    let mut out = Vec::new();
    let Ok(rd) = fs::read_dir("/proc") else { return out; };
    for ent in rd.flatten() {
        let fname = ent.file_name().to_string_lossy().to_string();
        let Ok(pid) = fname.parse::<i32>() else { continue };
        if pid == me { continue; }
        if proc_state(pid) == 'Z' { continue; }
        let comm = read_comm(pid);
        if comm.to_lowercase() == name_lower { out.push(pid); continue; }
        let args = read_cmdline(pid);
        if cmdline_matches(&args, &name_lower) { out.push(pid); }
    }
    out.sort();
    out
}

fn kill_procs(name: &str) {
    for pid in find_procs(name) {
        unsafe { libc::kill(pid, libc::SIGKILL); }
    }
}

fn spawn_app(app: &AppEntry, port: u16) -> Result<(), String> {
    let exe = app.exe_path();
    let path = Path::new(exe);
    if exe.is_empty() || !path.is_file() {
        return Err(format!("exe not found {}", exe));
    }
    let mut cmd = Command::new(exe);
    cmd.arg(format!("--remote-debugging-port={}", port));
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() { cmd.current_dir(parent); }
    }
    if app.webview2_on() {
        cmd.env("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS", format!("--remote-debugging-port={}", port));
    }
    cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    unsafe {
        cmd.pre_exec(|| { libc::setsid(); Ok(()) });
    }
    cmd.spawn().map(|_| ()).map_err(|e| e.to_string())
}

// ---------------- 单实例锁 ----------------

struct RunLock { path: std::path::PathBuf }
impl Drop for RunLock {
    fn drop(&mut self) { let _ = fs::remove_file(&self.path); }
}

fn acquire_lock(log: &Logger) -> Option<RunLock> {
    let dir = config::log_dir();
    let _ = fs::create_dir_all(&dir);
    let path = config::lock_path();
    for _ in 0..90 {
        let mut owner_alive = false;
        if let Ok(txt) = fs::read_to_string(&path) {
            let digits: String = txt.chars().skip_while(|c| !c.is_ascii_digit()).take_while(|c| c.is_ascii_digit()).collect();
            if let Ok(pid) = digits.parse::<i32>() {
                owner_alive = proc_alive(pid);
            }
        }
        if !owner_alive {
            let _ = fs::write(&path, format!("{} {}\n", std::process::id(), config::now_str()));
            return Some(RunLock { path });
        }
        thread::sleep(Duration::from_secs(1));
    }
    log.log("SKIP: another checkin run is in progress (waited 90s), exiting");
    None
}

fn network_wait(log: &Logger) {
    for ni in 0..40 {
        let ok = ("www.baidu.com", 443u16).to_socket_addrs().ok()
            .and_then(|mut it| it.next())
            .and_then(|addr| TcpStream::connect_timeout(&addr, Duration::from_secs(2)).ok())
            .is_some();
        if ok { log.log(&format!("network ready after {}s", ni)); return; }
        thread::sleep(Duration::from_secs(1));
    }
    log.log("network NOT ready after 40s, continuing anyway");
}

fn contains_word_ok(s: &str) -> bool {
    let bytes = s.as_bytes();
    let needle = b"OK";
    let mut i = 0;
    while i + 2 <= bytes.len() {
        if &bytes[i..i + 2] == needle {
            let prev_ok = i == 0 || !bytes[i - 1].is_ascii_alphanumeric();
            let next_ok = i + 2 >= bytes.len() || !bytes[i + 2].is_ascii_alphanumeric();
            if prev_ok && next_ok { return true; }
        }
        i += 1;
    }
    false
}

/// 执行一次签到/扫描。返回进程退出码（0 成功启动并跑完，1 致命错误）。
pub fn run(opts: &RunOptions, sink: Option<Sink>) -> i32 {
    let log = Logger::new(sink);
    let _ = fs::create_dir_all(config::log_dir());
    let _ = fs::create_dir_all(config::dist_dir());
    let Some(_lock) = acquire_lock(&log) else { return 0; };

    let cfg = match config::load_config() {
        Ok(c) => c,
        Err(e) => { log.log(&format!("FATAL: {}", e)); return 1; }
    };
    let today = config::today_bj();
    let mode_txt = if opts.mode == RunMode::Scan { "scan" } else { "run" };
    log.log(&format!("==== run start (mode={}) ====", mode_txt));
    let mut results: Vec<String> = Vec::new();

    if opts.mode == RunMode::Run && !opts.passive && !opts.skip_net {
        network_wait(&log);
    }

    for a in &cfg.apps {
        if let Some(only) = &opts.only {
            if &a.name != only { continue; }
        }
        let app_stamp = config::stamp_path(&a.name);
        // pending re-check state
        let mut pending: u32 = 0;
        if let Ok(raw) = fs::read_to_string(&app_stamp) {
            let raw = raw.trim();
            if let Some(rest) = raw.strip_prefix("PENDING ") {
                let parts: Vec<&str> = rest.split_whitespace().collect();
                if parts.len() == 2 && parts[0] == today {
                    pending = parts[1].parse::<u32>().unwrap_or(0);
                }
            }
        }
        let stamp_matches_today = fs::read_to_string(&app_stamp).ok().map(|s| s.trim() == today).unwrap_or(false);

        if opts.mode == RunMode::Run && opts.only.is_none() && !opts.force {
            if stamp_matches_today {
                log.log(&format!("SKIP {}: already handled today", a.name));
                results.push(format!("SKIP  {} (done today)", a.name));
                continue;
            }
            let ra = a.refresh_at_text().trim();
            if !ra.is_empty() && !config::check_refresh_reached(ra) {
                log.log(&format!("SKIP {}: before daily refresh {}, will run at/after it", a.name, ra));
                results.push(format!("SKIP  {} (before refresh)", a.name));
                continue;
            }
        }
        if !a.enabled {
            log.log(&format!("SKIP {}: disabled ({})", a.name, a.note_text()));
            results.push(format!("SKIP  {}", a.name));
            continue;
        }

        let port = a.port();
        let mut started = false;
        let proc_name = a.process_name().to_string();
        let procs = find_procs(&proc_name);

        // Passive watch mode（pending recheck 允许启动）
        if opts.passive && procs.is_empty() && pending == 0 {
            log.log(&format!("SKIP {}: passive watch, app not running", a.name));
            continue;
        }
        if opts.passive && procs.is_empty() && pending > 0 {
            log.log(&format!("RECHECK {}: pending notfound re-check, launching", a.name));
        }

        // Coordinate-click path（Windows 专用：窗口像素检测 + 坐标点击）
        if a.clickcard_on() && !procs.is_empty() && !cdp::port_up(port) {
            log.log(&format!("SKIP {}: clickcard 窗口坐标点击是 Windows 专用路径，Linux 原生版不支持（不盖章）", a.name));
            results.push(format!("SKIP  {} (clickcard unsupported on Linux)", a.name));
            continue;
        }
        // UIA path（Windows 专用）
        if a.uia_on() && !procs.is_empty() && !cdp::port_up(port) {
            log.log(&format!("SKIP {}: UIA 自动化点击是 Windows 专用路径，Linux 原生版不支持（不盖章）", a.name));
            results.push(format!("SKIP  {} (uia unsupported on Linux)", a.name));
            continue;
        }
        // Panel click path（Windows 专用）
        if a.panel_on() && procs.is_empty() {
            log.log(&format!("SKIP {}: not running - panel apps are only handled on the user's own instance", a.name));
            results.push(format!("SKIP  {} (not running)", a.name));
            continue;
        }
        if a.panel_on() && !procs.is_empty() && !cdp::port_up(port) {
            log.log(&format!("SKIP {}: panel 积分面板坐标点击是 Windows 专用路径，Linux 原生版不支持（不盖章）", a.name));
            results.push(format!("SKIP  {} (panel unsupported on Linux)", a.name));
            continue;
        }

        if !procs.is_empty() {
            if !cdp::port_up(port) {
                if opts.passive {
                    log.log(&format!("SKIP {}: passive watch, app running without debug port (not a clickcard app)", a.name));
                    results.push(format!("SKIP  {} (passive, no debug port)", a.name));
                    continue;
                }
                log.log(&format!("SKIP {}: already running without debug port (close it, the tool will start it next time)", a.name));
                results.push(format!("SKIP  {} (already running)", a.name));
                continue;
            }
            log.log(&format!("{}: already running in debug mode", a.name));
        } else {
            if a.exe_path().is_empty() || !Path::new(a.exe_path()).is_file() {
                log.log(&format!("FAIL {}: exe not found {}", a.name, a.exe_path()));
                results.push(format!("FAIL  {} (exe missing)", a.name));
                continue;
            }
            match spawn_app(a, port) {
                Ok(_) => {
                    started = true;
                    log.log(&format!("START {} (debug port {})", a.name, port));
                }
                Err(e) => {
                    log.log(&format!("FAIL {}: spawn failed {}", a.name, e));
                    results.push(format!("FAIL  {} (spawn failed)", a.name));
                    continue;
                }
            }
        }

        let deadline = Instant::now() + Duration::from_secs(a.wait_seconds());
        while !cdp::port_up(port) && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(500));
        }
        if !cdp::port_up(port) {
            log.log(&format!("FAIL {}: debug port {} never came up", a.name, port));
            results.push(format!("FAIL  {} (no debug port)", a.name));
            if started && !a.keep_running() { kill_procs(&proc_name); }
            continue;
        }
        thread::sleep(Duration::from_secs(4));

        if opts.mode == RunMode::Scan {
            match cdp::scan_lines(port) {
                Ok(dump) => {
                    log.log(&format!("SCAN {}:\n{}", a.name, dump.trim()));
                    results.push(format!("SCAN  {}", a.name));
                }
                Err(e) => {
                    log.log(&format!("SCAN {}: ERR {}", a.name, e));
                    results.push(format!("SCAN  {}", a.name));
                }
            }
        } else {
            let labels = config::labels_json(a);
            let tries = a.retries();
            let mut out = String::new();
            for i in 1..=tries {
                out = match cdp::signin(port, &labels) {
                    Ok(v) => v,
                    Err(e) => format!("ERR {}", e),
                };
                if !out.contains("NOTFOUND") { break; }
                if i < tries {
                    log.log(&format!("RETRY {}: {}/{} still NOTFOUND, waiting 5s", a.name, i, tries));
                    thread::sleep(Duration::from_secs(5));
                }
            }
            for ln in out.lines() {
                let t = ln.trim();
                if !t.is_empty() { log.log(&format!("RESULT {}: {}", a.name, t)); }
            }
            results.push(format!("{}: {}", a.name, out));

            if opts.only.is_none() {
                let is_nf = out.contains("NOTFOUND");
                let concl = (contains_word_ok(&out) || out.contains("ALREADY"))
                    || (is_nf && !a.clickcard_on() && !a.uia_on() && !a.panel_on());
                if concl {
                    let max_re = a.notfound_recheck.unwrap_or(0);
                    if is_nf && max_re > 0 && pending < max_re {
                        let _ = fs::write(&app_stamp, format!("PENDING {} {}", today, pending + 1));
                        log.log(&format!("stamp {}: PENDING {}/{} recorded (will re-check today)", a.name, pending + 1, max_re));
                    } else {
                        let _ = fs::write(&app_stamp, &today);
                        log.log(&format!("stamp {}: {} recorded", a.name, today));
                    }
                } else {
                    log.log(&format!("stamp {}: NOT set, a later trigger will retry", a.name));
                }
            }
        }

        if started && !a.keep_running() {
            thread::sleep(Duration::from_millis(300));
            kill_procs(&proc_name);
            log.log(&format!("CLOSED {}", a.name));
        }
    }

    log.log("==== run done ====");
    log.log(&results.join(" | "));
    0
}
