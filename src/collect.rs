use std::collections::HashMap;
use std::fs;
use std::net::{Ipv4Addr, Ipv6Addr};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Clone)]
pub struct ProcRow {
    pub name: String,
    pub pid: i32,
    pub ppid: i32,
    pub user: String,
    pub cpu: f64,
    pub mem: String,
    pub path: String,
    pub desc: String,
}

#[derive(Clone, Default)]
pub struct ProcDetails {
    pub maps: String,
    pub fds: String,
    pub threads: String,
    pub env: String,
    pub cmdline: String,
    pub status: String,
}

fn uid_map() -> HashMap<u32, String> {
    let mut m = HashMap::new();
    if let Ok(text) = fs::read_to_string("/etc/passwd") {
        for line in text.lines() {
            let p: Vec<&str> = line.split(':').collect();
            if p.len() >= 3 {
                if let Ok(uid) = p[2].parse::<u32>() { m.insert(uid, p[0].to_string()); }
            }
        }
    }
    m
}

fn read_uid(pid: i32) -> u32 {
    if let Ok(s) = fs::read_to_string(format!("/proc/{pid}/status")) {
        for line in s.lines() {
            if line.starts_with("Uid:") {
                if let Some(v) = line.split_whitespace().nth(1) {
                    if let Ok(u) = v.parse() { return u; }
                }
            }
        }
    }
    u32::MAX
}

pub fn snapshot_procs(prev: &mut HashMap<i32, (u64, u64, Instant)>) -> Vec<ProcRow> {
    let users = uid_map();
    let mut rows = Vec::new();
    let clk = 100u64;
    let page_size = unsafe { libc::sysconf(libc::_SC_PAGESIZE) } as u64;
    let now = Instant::now();
    let mut seen = Vec::new();
    if let Ok(rd) = fs::read_dir("/proc") {
        for e in rd.flatten() {
            let name = e.file_name();
            let Some(pid_s) = name.to_str() else { continue; };
            let Ok(pid) = pid_s.parse::<i32>() else { continue; };
            let Ok(stat) = fs::read_to_string(format!("/proc/{pid}/stat")) else { continue; };
            let Some(lp) = stat.rfind(')') else { continue; };
            let comm = stat[stat.find('(').map(|i| i + 1).unwrap_or(0)..lp].to_string();
            let rest: Vec<&str> = stat[lp + 2..].split_whitespace().collect();
            if rest.len() < 22 { continue; }
            let ppid = rest[1].parse::<i32>().unwrap_or(0);
            let utime = rest[11].parse::<u64>().unwrap_or(0);
            let stime = rest[12].parse::<u64>().unwrap_or(0);
            let rss = rest[21].parse::<i64>().unwrap_or(0).max(0) as u64;
            let total = utime + stime;
            let cpu = match prev.get(&pid) {
                Some((pt, _, ptm)) => {
                    let dt = ptm.elapsed().as_secs_f64();
                    if dt > 0.05 { ((total.saturating_sub(*pt)) as f64 / clk as f64 / dt * 100.0).min(100.0) } else { 0.0 }
                }
                None => 0.0,
            };
            prev.insert(pid, (total, rss, now));
            seen.push(pid);
            let path = fs::read_link(format!("/proc/{pid}/exe")).map(|p| p.to_string_lossy().to_string()).unwrap_or_else(|_| "-".into());
            let cmdline_raw = fs::read(format!("/proc/{pid}/cmdline")).unwrap_or_default();
            let cmdline = String::from_utf8_lossy(&cmdline_raw).replace('\0', " ").replace(['\n', '\r', '\t'], " ");
            let cmdline = cmdline.trim().to_string();
            let desc = if cmdline.is_empty() { format!("[{}]", comm) } else { cmdline.chars().take(110).collect() };
            let uid = read_uid(pid);
            let user = if uid == u32::MAX { "-".into() } else { users.get(&uid).cloned().unwrap_or_else(|| uid.to_string()) };
            let mem_mb = (rss * page_size) as f64 / 1024.0 / 1024.0;
            rows.push(ProcRow {
                name: comm, pid, ppid, user, cpu,
                mem: format!("{mem_mb:.1} MB"), path, desc,
            });
        }
    }
    prev.retain(|p, _| seen.contains(p));
    rows.sort_by_key(|r| r.pid);
    rows
}

pub fn proc_details(pid: i32) -> ProcDetails {
    let mut d = ProcDetails::default();
    d.cmdline = fs::read(format!("/proc/{pid}/cmdline")).unwrap_or_default()
        .split(|b| *b == 0).map(|s| String::from_utf8_lossy(s).to_string()).filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" ");
    d.status = fs::read_to_string(format!("/proc/{pid}/status")).unwrap_or_else(|e| format!("(无法读取: {e})"));
    if d.status.lines().count() > 40 { d.status = d.status.lines().take(40).collect::<Vec<_>>().join("\n"); }
    d.maps = fs::read_to_string(format!("/proc/{pid}/maps")).map(|s| s.lines().take(120).collect::<Vec<_>>().join("\n"))
        .unwrap_or_else(|e| format!("(无法读取 maps: {e})"));
    let mut fds = String::new();
    if let Ok(rd) = fs::read_dir(format!("/proc/{pid}/fd")) {
        for e in rd.flatten().take(80) {
            let fd = e.file_name().to_string_lossy().to_string();
            let target = fs::read_link(e.path()).map(|p| p.to_string_lossy().to_string()).unwrap_or_else(|_| "?".into());
            fds.push_str(&format!("{fd:>4} -> {target}\n"));
        }
    } else { fds.push_str("(无法读取 fd 目录：权限不足)\n"); }
    d.fds = fds;
    let mut th = String::new();
    if let Ok(rd) = fs::read_dir(format!("/proc/{pid}/task")) {
        for e in rd.flatten() {
            let tid = e.file_name().to_string_lossy().to_string();
            let comm = fs::read_to_string(e.path().join("comm")).unwrap_or_default();
            th.push_str(&format!("tid {tid}  {}\n", comm.trim()));
        }
    }
    d.threads = th;
    let env_raw = fs::read(format!("/proc/{pid}/environ")).unwrap_or_default();
    d.env = env_raw.split(|b| *b == 0).map(|s| String::from_utf8_lossy(s).to_string()).filter(|s| !s.is_empty()).take(120).collect::<Vec<_>>().join("\n");
    if d.env.is_empty() { d.env = "(无环境变量或权限不足)".into(); }
    d
}

pub fn kill_pid(pid: i32) -> Result<(), String> {
    if pid <= 1 { return Err("拒绝操作受保护进程".into()); }
    if pid == std::process::id() as i32 { return Err("拒绝结束自身".into()); }
    let r = unsafe { libc::kill(pid, libc::SIGTERM) };
    if r != 0 { return Err(format!("发送 SIGTERM 失败：{}", std::io::Error::last_os_error())); }
    std::thread::sleep(Duration::from_millis(180));
    if unsafe { libc::kill(pid, 0) } == 0 {
        let r2 = unsafe { libc::kill(pid, libc::SIGKILL) };
        if r2 != 0 { return Err(format!("发送 SIGKILL 失败：{}", std::io::Error::last_os_error())); }
    }
    Ok(())
}

#[derive(Clone)]
pub struct AutorunItem {
    pub name: String,
    pub category: String,
    pub path: String,
    pub status: String,
    pub detail: String,
}

fn home() -> PathBuf { PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| "/root".into())) }

fn desktop_field(text: &str, key: &str) -> Option<String> {
    for line in text.lines() {
        let l = line.trim();
        if l.starts_with('#') { continue; }
        if let Some(v) = l.strip_prefix(&format!("{key}=")) { return Some(v.to_string()); }
    }
    None
}

pub fn scan_autorun() -> Vec<AutorunItem> {
    let mut out = Vec::new();
    // 桌面自启
    let dirs = [home().join(".config/autostart"), PathBuf::from("/etc/xdg/autostart")];
    for dir in dirs {
        if let Ok(rd) = fs::read_dir(&dir) {
            for e in rd.flatten() {
                let p = e.path();
                if p.extension().and_then(|x| x.to_str()) != Some("desktop") { continue; }
                let txt = fs::read_to_string(&p).unwrap_or_default();
                let name = desktop_field(&txt, "Name").unwrap_or_else(|| e.file_name().to_string_lossy().to_string());
                let exec = desktop_field(&txt, "Exec").unwrap_or_else(|| "-".into());
                let hidden = desktop_field(&txt, "Hidden").unwrap_or_default();
                let enabled = desktop_field(&txt, "X-GNOME-Autostart-enabled").unwrap_or_else(|| "true".into());
                let status = if hidden.eq_ignore_ascii_case("true") || enabled.eq_ignore_ascii_case("false") { "已禁用" } else { "已启用" };
                out.push(AutorunItem { name, category: "桌面自启".into(), path: p.to_string_lossy().to_string(), status: status.into(), detail: format!("Exec={exec}") });
            }
        }
    }
    // systemd 启用链接
    let unit_dirs = [PathBuf::from("/etc/systemd/system/multi-user.target.wants"), PathBuf::from("/etc/systemd/system/default.target.wants"), home().join(".config/systemd/user/default.target.wants")];
    for dir in unit_dirs {
        if let Ok(rd) = fs::read_dir(&dir) {
            for e in rd.flatten() {
                let p = e.path();
                let fname = e.file_name().to_string_lossy().to_string();
                if !(fname.ends_with(".service") || fname.ends_with(".timer") || fname.ends_with(".socket")) { continue; }
                let target = fs::read_link(&p).map(|t| t.to_string_lossy().to_string()).unwrap_or_else(|_| p.to_string_lossy().to_string());
                let detail = read_unit_description(Path::new(&target)).unwrap_or_else(|| "systemd 启用单元".into());
                out.push(AutorunItem { name: fname, category: "Systemd 服务".into(), path: target, status: "已启用".into(), detail });
            }
        }
    }
    // 计划任务
    if let Ok(o) = Command::new("crontab").arg("-l").output() {
        if o.status.success() {
            for line in String::from_utf8_lossy(&o.stdout).lines() {
                let l = line.trim();
                if l.is_empty() || l.starts_with('#') { continue; }
                out.push(AutorunItem { name: "用户 crontab".into(), category: "计划任务".into(), path: "crontab -l".into(), status: "已配置".into(), detail: l.chars().take(120).collect() });
            }
        }
    }
    for p in [PathBuf::from("/etc/crontab")] {
        if let Ok(txt) = fs::read_to_string(&p) {
            for line in txt.lines() {
                let l = line.trim();
                if l.is_empty() || l.starts_with('#') { continue; }
                out.push(AutorunItem { name: "系统 crontab".into(), category: "计划任务".into(), path: p.to_string_lossy().to_string(), status: "已配置".into(), detail: l.chars().take(120).collect() });
            }
        }
    }
    if let Ok(rd) = fs::read_dir("/etc/cron.d") {
        for e in rd.flatten() {
            let p = e.path();
            if !p.is_file() { continue; }
            let lines: Vec<String> = fs::read_to_string(&p).unwrap_or_default().lines().map(|s| s.trim().to_string()).filter(|s| !s.is_empty() && !s.starts_with('#')).collect();
            let detail = lines.first().cloned().unwrap_or_else(|| "空任务文件".into());
            out.push(AutorunItem { name: e.file_name().to_string_lossy().to_string(), category: "计划任务".into(), path: p.to_string_lossy().to_string(), status: format!("已配置({} 条)", lines.len()), detail });
        }
    }
    // Shell 启动
    let shells = [home().join(".bashrc"), home().join(".profile"), home().join(".bash_profile"), home().join(".zshrc"), PathBuf::from("/etc/profile"), PathBuf::from("/etc/bash.bashrc"), PathBuf::from("/etc/profile.d")];
    for p in shells {
        if p.is_dir() { continue; }
        if let Ok(txt) = fs::read_to_string(&p) {
            let effective = txt.lines().filter(|l| { let t = l.trim(); !t.is_empty() && !t.starts_with('#') }).count();
            out.push(AutorunItem { name: p.file_name().map(|x| x.to_string_lossy().to_string()).unwrap_or_default(), category: "Shell 启动".into(), path: p.to_string_lossy().to_string(), status: "存在".into(), detail: format!("{effective} 条有效命令 / {} 字节", txt.len()) });
        }
    }
    // 动态链接预加载
    if let Ok(txt) = fs::read_to_string("/etc/ld.so.preload") {
        let lines: Vec<String> = txt.lines().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
        if !lines.is_empty() {
            for l in lines {
                out.push(AutorunItem { name: "ld.so.preload".into(), category: "动态链接".into(), path: "/etc/ld.so.preload".into(), status: "高风险".into(), detail: l });
            }
        }
    }
    if let Ok(rd) = fs::read_dir("/etc/ld.so.conf.d") {
        for e in rd.flatten() {
            let p = e.path();
            if let Ok(txt) = fs::read_to_string(&p) {
                let items: Vec<String> = txt.lines().map(|s| s.trim().to_string()).filter(|s| !s.is_empty() && !s.starts_with('#')).collect();
                out.push(AutorunItem { name: e.file_name().to_string_lossy().to_string(), category: "动态链接".into(), path: p.to_string_lossy().to_string(), status: "已配置".into(), detail: items.join(" ; ").chars().take(120).collect() });
            }
        }
    }
    // 内核模块加载配置
    if let Ok(txt) = fs::read_to_string("/etc/modules") {
        for line in txt.lines() {
            let l = line.trim();
            if l.is_empty() || l.starts_with('#') { continue; }
            out.push(AutorunItem { name: l.to_string(), category: "内核模块".into(), path: "/etc/modules".into(), status: "开机加载".into(), detail: format!("modprobe {l}") });
        }
    }
    if let Ok(rd) = fs::read_dir("/etc/modules-load.d") {
        for e in rd.flatten() {
            let p = e.path();
            if let Ok(txt) = fs::read_to_string(&p) {
                for line in txt.lines() {
                    let l = line.trim();
                    if l.is_empty() || l.starts_with('#') { continue; }
                    out.push(AutorunItem { name: l.to_string(), category: "内核模块".into(), path: p.to_string_lossy().to_string(), status: "开机加载".into(), detail: format!("modules-load.d: {l}") });
                }
            }
        }
    }
    out
}

fn read_unit_description(path: &Path) -> Option<String> {
    let txt = fs::read_to_string(path).ok()?;
    for line in txt.lines() {
        let l = line.trim();
        if let Some(v) = l.strip_prefix("Description=") { return Some(v.to_string()); }
    }
    None
}

#[derive(Clone)]
pub struct ServiceRow {
    pub name: String,
    pub state: String,
    pub startup: String,
    pub path: String,
    pub pid: String,
    pub desc: String,
}

fn unit_path(name: &str) -> Option<PathBuf> {
    for d in ["/etc/systemd/system", "/run/systemd/system", "/lib/systemd/system", "/usr/lib/systemd/system"] {
        let p = Path::new(d).join(name);
        if p.exists() { return Some(p); }
    }
    None
}

fn service_pids() -> HashMap<String, String> {
    let mut map: HashMap<String, (i32, String)> = HashMap::new();
    if let Ok(rd) = fs::read_dir("/proc") {
        for e in rd.flatten() {
            let Some(pid) = e.file_name().to_str().and_then(|s| s.parse::<i32>().ok()) else { continue; };
            let Ok(cg) = fs::read_to_string(format!("/proc/{pid}/cgroup")) else { continue; };
            for line in cg.lines() {
                if let Some(idx) = line.find(".service") {
                    let before = &line[..idx];
                    let name = before.rsplit('/').next().unwrap_or("");
                    if !name.is_empty() {
                        let full = format!("{name}.service");
                        match map.get(&full) {
                            Some((ep, _)) if *ep <= pid => {}
                            _ => { map.insert(full, (pid, pid.to_string())); }
                        }
                    }
                    break;
                }
            }
        }
    }
    map.into_iter().map(|(k, (_, v))| (k, v)).collect()
}

pub fn scan_services() -> Vec<ServiceRow> {
    let mut startup_map: HashMap<String, String> = HashMap::new();
    let mut desc_map: HashMap<String, String> = HashMap::new();
    if let Ok(o) = Command::new("systemctl").args(["list-unit-files", "--type=service", "--no-pager", "--no-legend"]).output() {
        if o.status.success() {
            for line in String::from_utf8_lossy(&o.stdout).lines() {
                let p: Vec<&str> = line.split_whitespace().collect();
                if p.len() >= 2 && p[0].ends_with(".service") {
                    startup_map.insert(p[0].to_string(), p[1].to_string());
                }
            }
        }
    }
    let mut active_map: HashMap<String, String> = HashMap::new();
    if let Ok(o) = Command::new("systemctl").args(["list-units", "--type=service", "--all", "--no-pager", "--plain", "--no-legend"]).output() {
        if o.status.success() {
            for line in String::from_utf8_lossy(&o.stdout).lines() {
                let p: Vec<&str> = line.split_whitespace().collect();
                if p.len() >= 4 && p[0].ends_with(".service") {
                    active_map.insert(p[0].to_string(), p[2].to_string());
                    if p.len() > 4 { desc_map.insert(p[0].to_string(), p[4..].join(" ")); }
                }
            }
        }
    }
    if startup_map.is_empty() && active_map.is_empty() {
        // 回退：直接从启用链接目录读取
        for d in ["/etc/systemd/system/multi-user.target.wants", "/lib/systemd/system/multi-user.target.wants", "/usr/lib/systemd/system/multi-user.target.wants"] {
            if let Ok(rd) = fs::read_dir(d) {
                for e in rd.flatten() {
                    let n = e.file_name().to_string_lossy().to_string();
                    if n.ends_with(".service") { startup_map.insert(n.clone(), "enabled".into()); active_map.entry(n).or_insert_with(|| "unknown".into()); }
                }
            }
        }
    }
    let pids = service_pids();
    let mut out = Vec::new();
    for (name, startup_raw) in startup_map {
        let active_raw = active_map.get(&name).cloned().unwrap_or_else(|| "inactive".into());
        let startup = match startup_raw.as_str() {
            "enabled" => "自动(启用)", "disabled" => "手动(禁用)", "static" => "静态", "masked" => "已屏蔽", "indirect" => "间接", "generated" => "生成", "enabled-runtime" => "运行时启用", other => other,
        };
        let state = match active_raw.as_str() {
            "active" => "运行中", "inactive" => "已停止", "failed" => "失败", "activating" => "启动中", "deactivating" => "停止中", "unknown" => "未知", other => other,
        };
        let upath = unit_path(&name);
        let mut path_s = upath.as_ref().map(|p| p.to_string_lossy().to_string()).unwrap_or_else(|| format!("(未找到单元文件) {name}"));
        if let Some(p) = &upath {
            if let Ok(txt) = fs::read_to_string(p) {
                for line in txt.lines() {
                    if let Some(v) = line.trim().strip_prefix("ExecStart=") {
                        let v = v.trim_start_matches('-').trim_start_matches('@');
                        if !v.is_empty() { path_s = format!("{}  [{v}]", p.display()); break; }
                    }
                }
            }
        }
        let desc = desc_map.get(&name).cloned().or_else(|| upath.as_ref().and_then(|p| read_unit_description(p))).unwrap_or_else(|| name.clone());
        let pid_s = if active_raw == "active" { pids.get(&name).cloned().unwrap_or_else(|| "-".into()) } else { "-".into() };
        out.push(ServiceRow { name, state: state.into(), startup: startup.into(), path: path_s, pid: pid_s, desc });
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

pub fn service_action(action: &str, unit: &str) -> Result<String, String> {
    let o = Command::new("systemctl").arg(action).arg(unit).output().map_err(|e| format!("无法执行 systemctl：{e}"))?;
    if o.status.success() { Ok(format!("systemctl {action} {unit}：成功")) }
    else { Err(format!("{}", String::from_utf8_lossy(&o.stderr).trim().chars().take(240).collect::<String>())) }
}

#[derive(Clone)]
pub struct ModuleRow { pub name: String, pub size: String, pub refs: String, pub used_by: String, pub state: String }

pub fn scan_modules() -> Vec<ModuleRow> {
    let mut out = Vec::new();
    if let Ok(txt) = fs::read_to_string("/proc/modules") {
        for line in txt.lines() {
            let p: Vec<&str> = line.split_whitespace().collect();
            if p.len() < 5 { continue; }
            let size_kb: u64 = p[1].parse().unwrap_or(0);
            let size = if size_kb >= 1024 { format!("{} KB ({:.1} MB)", size_kb, size_kb as f64 / 1024.0) } else { format!("{size_kb} KB") };
            out.push(ModuleRow {
                name: p[0].into(), size, refs: p[2].into(),
                used_by: if p[3] == "-" { "—".into() } else { p[3].into() },
                state: if p[4] == "Live" { "已加载".into() } else { p[4].into() },
            });
        }
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

#[derive(Clone)]
pub struct DeviceRow { pub name: String, pub kind: String, pub info: String, pub mount: String, pub status: String }

pub fn scan_devices() -> Vec<DeviceRow> {
    let mut mounts: HashMap<String, String> = HashMap::new();
    if let Ok(txt) = fs::read_to_string("/proc/mounts") {
        for line in txt.lines() {
            let p: Vec<&str> = line.split_whitespace().collect();
            if p.len() >= 2 { mounts.insert(p[0].to_string(), p[1].to_string()); }
        }
    }
    let mut out = Vec::new();
    let mut block_mounted = Vec::new();
    if let Ok(rd) = fs::read_dir("/sys/block") {
        let mut names: Vec<String> = rd.flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect();
        names.sort();
        for n in names {
            if ["loop", "ram", "zram", "fd", "sr"].iter().any(|p| n.starts_with(p)) { continue; }
            let base = PathBuf::from("/sys/block").join(&n);
            let model = fs::read_to_string(base.join("device/model")).unwrap_or_default().trim().to_string();
            let sectors: u64 = fs::read_to_string(base.join("size")).unwrap_or_default().trim().parse().unwrap_or(0);
            let bytes = sectors * 512;
            let size_s = if bytes >= 1_073_741_824 { format!("{:.1} GB", bytes as f64 / 1_073_741_824.0) } else { format!("{:.1} MB", bytes as f64 / 1_048_576.0) };
            let info = if model.is_empty() { size_s } else { format!("{model} · {size_s}") };
            let dev_path = format!("/dev/{n}");
            let mount = mounts.get(&dev_path).cloned().or_else(|| mounts.iter().find(|(k, _)| k.starts_with(&dev_path)).map(|(_, v)| v.clone())).unwrap_or_else(|| "未挂载".into());
            if mount != "未挂载" { block_mounted.push(mount.clone()); }
            out.push(DeviceRow { name: n.clone(), kind: "块设备".into(), info, mount, status: "在线".into() });
        }
    }
    if let Ok(txt) = fs::read_to_string("/proc/mounts") {
        for line in txt.lines() {
            let p: Vec<&str> = line.split_whitespace().collect();
            if p.len() < 3 { continue; }
            let src = p[0]; let mp = p[1]; let fs_type = p[2];
            if src == "tmpfs" || src == "devtmpfs" || src == "proc" || src == "sysfs" || src == "devpts" || src == "cgroup2" || src == "mqueue" || src == "securityfs" || src == "debugfs" || src == "tracefs" || src == "pstore" || src == "bpf" || src == "autofs" || src == "hugetlbfs" { continue; }
            let opts = p[3];
            if block_mounted.iter().any(|m| m == mp) { continue; }
            out.push(DeviceRow { name: src.into(), kind: format!("文件系统({fs_type})"), info: format!("挂载选项：{opts}"), mount: mp.into(), status: "已挂载".into() });
        }
    }
    out
}

#[derive(Clone)]
pub struct NetRow {
    pub proc_name: String,
    pub pid: i32,
    pub proto: String,
    pub laddr: String,
    pub raddr: String,
    pub state: String,
    pub mode: String,
    pub safety: String,
}

fn hex_ip4(s: &str) -> String {
    let Ok(v) = u32::from_str_radix(s, 16) else { return s.into(); };
    let b = v.to_le_bytes();
    Ipv4Addr::new(b[0], b[1], b[2], b[3]).to_string()
}
fn hex_ip6(s: &str) -> String {
    if s.len() != 32 { return s.into(); }
    let mut bytes = [0u8; 16];
    for w in 0..4 {
        let chunk = &s[w * 8..w * 8 + 8];
        if let Ok(v) = u32::from_str_radix(chunk, 16) {
            let b = v.to_le_bytes();
            bytes[w * 4..w * 4 + 4].copy_from_slice(&b);
        }
    }
    Ipv6Addr::from(bytes).to_string()
}
fn split_addr(s: &str, v6: bool) -> String {
    if let Some((ip, port)) = s.split_once(':') {
        let ip_s = if v6 { hex_ip6(ip) } else { hex_ip4(ip) };
        let p = u16::from_str_radix(port, 16).unwrap_or(0);
        format!("{ip_s}:{p}")
    } else { s.into() }
}

fn socket_inode_pid() -> HashMap<String, (i32, String)> {
    let mut map = HashMap::new();
    if let Ok(rd) = fs::read_dir("/proc") {
        for e in rd.flatten() {
            let Some(pid) = e.file_name().to_str().and_then(|s| s.parse::<i32>().ok()) else { continue; };
            if let Ok(fds) = fs::read_dir(format!("/proc/{pid}/fd")) {
                for fd in fds.flatten() {
                    if let Ok(target) = fs::read_link(fd.path()) {
                        let t = target.to_string_lossy();
                        if let Some(inode) = t.strip_prefix("socket:[").and_then(|x| x.strip_suffix(']')) {
                            let comm = fs::read_to_string(format!("/proc/{pid}/comm")).map(|s| s.trim().to_string()).unwrap_or_default();
                            map.entry(inode.to_string()).or_insert((pid, comm));
                        }
                    }
                }
            }
        }
    }
    map
}

fn tcp_state(code: &str) -> &'static str {
    match code {
        "01" => "ESTABLISHED", "02" => "SYN_SENT", "03" => "SYN_RECV", "04" => "FIN_WAIT1", "05" => "FIN_WAIT2",
        "06" => "TIME_WAIT", "07" => "CLOSE", "08" => "CLOSE_WAIT", "09" => "LAST_ACK", "0A" => "LISTEN", "0B" => "CLOSING",
        _ => "UNKNOWN",
    }
}

pub fn scan_network() -> Vec<NetRow> {
    let inodes = socket_inode_pid();
    let mut out = Vec::new();
    for (file, proto, v6) in [("/proc/net/tcp", "TCP", false), ("/proc/net/tcp6", "TCP6", true), ("/proc/net/udp", "UDP", false), ("/proc/net/udp6", "UDP6", true)] {
        let Ok(txt) = fs::read_to_string(file) else { continue; };
        for (i, line) in txt.lines().enumerate() {
            if i == 0 { continue; }
            let p: Vec<&str> = line.split_whitespace().collect();
            if p.len() < 10 { continue; }
            let local = split_addr(p[1], v6);
            let remote = split_addr(p[2], v6);
            let code = p[3];
            let state = if proto.starts_with("UDP") { "UDP" } else { tcp_state(code) };
            let inode = p[9];
            let (pid, proc_name) = inodes.get(inode).cloned().unwrap_or((0, "—".into()));
            let mode = if state == "LISTEN" { "被动监听" } else if proto.starts_with("UDP") { "数据报套接字" } else { "主动连接" };
            let remote_unset = remote.starts_with("0.0.0.0:0") || remote.starts_with(":::0") || remote.starts_with("[::]:0");
            let safety = if pid == 0 { "属主不可见".to_string() } else if !remote_unset && !remote.starts_with("127.") && !remote.starts_with("::1") && state != "LISTEN" { "外连(正常)".into() } else { "正常".into() };
            out.push(NetRow { proc_name, pid, proto: proto.into(), laddr: local, raddr: remote, state: state.into(), mode: mode.into(), safety });
        }
    }
    let rank = |state: &str| match state { "LISTEN" => 0, "ESTABLISHED" => 1, "UDP" => 2, "SYN_SENT" => 3, "CLOSE_WAIT" => 4, "TIME_WAIT" => 9, _ => 5 };
    out.sort_by(|a, b| (rank(&a.state), a.pid == 0, &a.proto, &a.laddr, &a.raddr).cmp(&(rank(&b.state), b.pid == 0, &b.proto, &b.laddr, &b.raddr)));
    out
}

// ---------------- 系统诊断 ----------------

#[derive(Clone)]
pub struct DiagCheck {
    pub name: String,
    pub level: String, // pass / info / risk
    pub detail: String,
}

fn file_mode(p: &Path) -> Option<u32> { fs::metadata(p).ok().map(|m| m.mode()) }

pub fn run_diag(cancel: &Arc<AtomicBool>) -> Vec<DiagCheck> {
    let mut checks = Vec::new();
    let mut push = |name: &str, level: &str, detail: String| { checks.push(DiagCheck { name: name.into(), level: level.into(), detail }); };
    let paused = |ms: u64| { let t = Instant::now(); while t.elapsed() < Duration::from_millis(ms) { if cancel.load(Ordering::Relaxed) { return true; } std::thread::sleep(Duration::from_millis(10)); } false };
    // 1 动态链接预加载
    if cancel.load(Ordering::Relaxed) { return checks; }
    if let Ok(txt) = fs::read_to_string("/etc/ld.so.preload") {
        let items: Vec<&str> = txt.lines().map(|s| s.trim()).filter(|s| !s.is_empty()).collect();
        if items.is_empty() { push("动态链接预加载 (ld.so.preload)", "pass", "未配置任何预加载库".into()); }
        else { push("动态链接预加载 (ld.so.preload)", "risk", format!("发现 {} 个预加载库，可能劫持进程动态链接：{}", items.len(), items.join("、"))); }
    } else { push("动态链接预加载 (ld.so.preload)", "pass", "文件不存在，无预加载劫持".into()); }
    if paused(35) { return checks; }
    // 2 SUID/SGID
    let mut suid = Vec::new();
    for d in ["/usr/bin", "/usr/sbin", "/bin", "/sbin", "/usr/local/bin"] {
        if let Ok(rd) = fs::read_dir(d) {
            for e in rd.flatten() {
                let p = e.path();
                if let Some(m) = fs::symlink_metadata(&p).ok().map(|m| m.mode()) {
                    if m & 0o6000 != 0 {
                        let name = p.to_string_lossy().to_string();
                        if !suid.contains(&name) { suid.push(name); }
                    }
                }
            }
        }
    }
    if suid.is_empty() { push("SUID/SGID 提权位程序", "pass", "常见可执行目录中未发现 setuid/setgid 程序".into()); }
    else {
        suid.sort();
        let show: Vec<&str> = suid.iter().take(6).map(|s| s.as_str()).collect();
        push("SUID/SGID 提权位程序", "info", format!("发现 {} 个 setuid/setgid 程序，需人工核对是否为合法工具：{}{}", suid.len(), show.join("、"), if suid.len() > 6 { " 等" } else { "" }));
    }
    if paused(35) { return checks; }
    // 3 /etc 全局可写
    let mut ww = Vec::new();
    if let Ok(rd) = fs::read_dir("/etc") {
        for e in rd.flatten() {
            if let Some(m) = fs::symlink_metadata(e.path()).ok().map(|m| m.mode()) {
                if m & 0o002 != 0 && e.path().is_file() { ww.push(e.file_name().to_string_lossy().to_string()); }
            }
        }
    }
    if ww.is_empty() { push("/etc 全局可写配置", "pass", "/etc 顶层未发现世界可写文件".into()); }
    else { push("/etc 全局可写配置", "risk", format!("发现 {} 个全局可写文件：{}", ww.len(), ww.join("、"))); }
    if paused(35) { return checks; }
    // 4 特权账号
    let mut root_like = Vec::new();
    if let Ok(txt) = fs::read_to_string("/etc/passwd") {
        for line in txt.lines() {
            let p: Vec<&str> = line.split(':').collect();
            if p.len() >= 3 && p[2] == "0" { root_like.push(p[0].to_string()); }
        }
    }
    if root_like.len() <= 1 { push("特权账号 (UID 0)", "pass", format!("仅存在标准 root 账号：{}", root_like.join("、"))); }
    else { push("特权账号 (UID 0)", "risk", format!("发现 {} 个 UID 0 特权账号：{}", root_like.len(), root_like.join("、"))); }
    if paused(35) { return checks; }
    // 5 sshd 配置
    if let Ok(txt) = fs::read_to_string("/etc/ssh/sshd_config") {
        let mut root_login = None; let mut pwd_auth = None;
        for line in txt.lines() {
            let l = line.trim();
            if l.starts_with('#') { continue; }
            let low = l.to_ascii_lowercase();
            if low.starts_with("permitrootlogin") { root_login = l.split_whitespace().nth(1).map(|s| s.to_string()); }
            if low.starts_with("passwordauthentication") { pwd_auth = l.split_whitespace().nth(1).map(|s| s.to_string()); }
        }
        if root_login.as_deref().map(|s| s.eq_ignore_ascii_case("yes")).unwrap_or(false) {
            push("SSH 服务配置", "risk", "sshd_config 中 PermitRootLogin yes：允许 root 直接远程登录".into());
        } else if pwd_auth.as_deref().map(|s| s.eq_ignore_ascii_case("yes")).unwrap_or(false) {
            push("SSH 服务配置", "info", format!("PermitRootLogin {}；PasswordAuthentication yes（密码登录开启）", root_login.unwrap_or_else(|| "未显式设置".into())));
        } else {
            push("SSH 服务配置", "pass", format!("PermitRootLogin={} · PasswordAuthentication={}", root_login.unwrap_or_else(|| "默认".into()), pwd_auth.unwrap_or_else(|| "默认".into())));
        }
    } else { push("SSH 服务配置", "info", "未发现 /etc/ssh/sshd_config，跳过 SSH 加固检查".into()); }
    if paused(35) { return checks; }
    // 6 监听端口
    let mut ports: Vec<String> = Vec::new();
    for (file, v6) in [("/proc/net/tcp", false), ("/proc/net/tcp6", true)] {
        if let Ok(txt) = fs::read_to_string(file) {
            for line in txt.lines().skip(1) {
                let p: Vec<&str> = line.split_whitespace().collect();
                if p.len() >= 4 && p[3] == "0A" {
                    let addr = split_addr(p[1], v6);
                    let port = addr.rsplit(':').next().unwrap_or("").to_string();
                    if !ports.contains(&port) { ports.push(port); }
                }
            }
        }
    }
    if ports.is_empty() { push("网络监听端口", "pass", "未发现 TCP 监听端口".into()); }
    else { push("网络监听端口", "info", format!("发现 {} 个 TCP 监听端口：{}（请核对是否为已知服务）", ports.len(), ports.join("、"))); }
    if paused(35) { return checks; }
    // 7 计划任务
    let mut cron_items: Vec<String> = Vec::new();
    if let Ok(o) = Command::new("crontab").arg("-l").output() {
        if o.status.success() {
            for l in String::from_utf8_lossy(&o.stdout).lines() { let t = l.trim(); if !t.is_empty() && !t.starts_with('#') { cron_items.push(t.to_string()); } }
        }
    }
    if let Ok(txt) = fs::read_to_string("/etc/crontab") {
        for l in txt.lines() { let t = l.trim(); if !t.is_empty() && !t.starts_with('#') && !t.contains('=') { cron_items.push(t.to_string()); } }
    }
    if let Ok(rd) = fs::read_dir("/etc/cron.d") {
        for e in rd.flatten() {
            if let Ok(txt) = fs::read_to_string(e.path()) {
                for l in txt.lines() { let t = l.trim(); if !t.is_empty() && !t.starts_with('#') && !t.contains('=') { cron_items.push(format!("cron.d/{}: {}", e.file_name().to_string_lossy(), t)); } }
            }
        }
    }
    if cron_items.is_empty() { push("计划任务 (Cron)", "pass", "未发现用户或系统计划任务".into()); }
    else {
        let show: Vec<String> = cron_items.iter().take(3).map(|s| s.chars().take(70).collect()).collect();
        push("计划任务 (Cron)", "info", format!("发现 {} 条计划任务，需核对命令来源：{}{}", cron_items.len(), show.join(" | "), if cron_items.len() > 3 { " …" } else { "" }));
    }
    if paused(35) { return checks; }
    // 8 临时目录可执行/脚本
    let mut tmp_exec = Vec::new();
    for d in ["/tmp", "/var/tmp", "/dev/shm"] {
        if let Ok(rd) = fs::read_dir(d) {
            for e in rd.flatten() {
                let p = e.path();
                if let Ok(md) = fs::metadata(&p) {
                    if !md.is_file() { continue; }
                    let ext = p.extension().and_then(|x| x.to_str()).unwrap_or("");
                    if md.mode() & 0o111 != 0 || ["sh", "bash", "py", "pl", "elf", "bin"].contains(&ext) {
                        let name = p.to_string_lossy().to_string();
                        if !name.contains("hrsword-native") && !tmp_exec.contains(&name) { tmp_exec.push(name); }
                    }
                }
            }
        }
    }
    if tmp_exec.is_empty() { push("临时目录可疑文件", "pass", "/tmp、/var/tmp、/dev/shm 未发现可执行文件或脚本".into()); }
    else {
        let show: Vec<&str> = tmp_exec.iter().take(5).map(|s| s.as_str()).collect();
        push("临时目录可疑文件", "risk", format!("在临时目录发现 {} 个可执行文件/脚本，需排查来源：{}{}", tmp_exec.len(), show.join("、"), if tmp_exec.len() > 5 { " 等" } else { "" }));
    }
    if paused(35) { return checks; }
    // 9 失败服务
    if let Ok(o) = Command::new("systemctl").args(["--failed", "--no-legend", "--plain", "--no-pager"]).output() {
        if o.status.success() {
            let stdout = String::from_utf8_lossy(&o.stdout).to_string();
            let lines: Vec<&str> = stdout.lines().map(|s| s.trim()).filter(|s| !s.is_empty()).collect();
            if lines.is_empty() { push("Systemd 失败服务", "pass", "当前无失败的 systemd 服务单元".into()); }
            else { push("Systemd 失败服务", "risk", format!("发现 {} 个失败单元：{}", lines.len(), lines.iter().take(3).cloned().collect::<Vec<_>>().join("；"))); }
        } else { push("Systemd 失败服务", "info", "systemd 不可用（容器或非 init 环境），跳过失败服务检查".into()); }
    } else { push("Systemd 失败服务", "info", "systemctl 不可用，跳过失败服务检查".into()); }
    if paused(35) { return checks; }
    // 10 核心文件权限
    let mut bad_perm = Vec::new();
    for f in ["/etc/passwd", "/etc/shadow", "/etc/group", "/etc/sudoers", "/etc/ssh/sshd_config"] {
        if let Some(m) = file_mode(Path::new(f)) {
            if m & 0o002 != 0 { bad_perm.push(format!("{f}（{:o}）", m & 0o777)); }
        }
    }
    if bad_perm.is_empty() { push("核心系统文件权限", "pass", "/etc/passwd、/etc/shadow、/etc/group、/etc/sudoers 等无全局写权限".into()); }
    else { push("核心系统文件权限", "risk", format!("以下核心文件可被任意用户写入：{}", bad_perm.join("、"))); }
    if paused(35) { return checks; }
    // 11 Hosts 异常映射
    let mut hosts_info = Vec::new();
    if let Ok(txt) = fs::read_to_string("/etc/hosts") {
        for l in txt.lines() {
            let l = l.split('#').next().unwrap_or("").trim();
            if l.is_empty() { continue; }
            let p: Vec<&str> = l.split_whitespace().collect();
            if p.len() < 2 { continue; }
            let ip = p[0];
            let is_local = ip == "127.0.0.1" || ip == "::1" || ip == "255.255.255.255" || ip.starts_with("127.");
            let local_names = ["localhost", "localhost.localdomain", "ip6-localhost", "ip6-loopback", "broadcasthost"];
            if !is_local {
                hosts_info.push(l.chars().take(80).collect::<String>());
            } else {
                for h in &p[1..] {
                    if !local_names.contains(h) && !h.contains("localhost") { hosts_info.push(format!("{ip} -> {h}")); }
                }
            }
        }
    }
    if hosts_info.is_empty() { push("Hosts 异常映射", "pass", "/etc/hosts 未发现自定义域名或磁盘映射劫持".into()); }
    else { push("Hosts 异常映射", "info", format!("发现 {} 条自定义 hosts 映射，需确认来源：{}", hosts_info.len(), hosts_info.iter().take(4).cloned().collect::<Vec<_>>().join("；"))); }
    checks
}

pub fn system_summary() -> Vec<(String, String)> {
    let mut v = Vec::new();
    let os = fs::read_to_string("/etc/os-release").unwrap_or_default();
    let get = |k: &str| os.lines().find_map(|l| l.strip_prefix(&format!("{k}="))).map(|s| s.trim_matches('"').to_string()).unwrap_or_default();
    v.push(("操作系统".into(), format!("{} {}", get("NAME"), get("VERSION")).trim().to_string()));
    v.push(("内核版本".into(), fs::read_to_string("/proc/sys/kernel/osrelease").unwrap_or_default().trim().to_string()));
    v.push(("主机名".into(), fs::read_to_string("/proc/sys/kernel/hostname").unwrap_or_default().trim().to_string()));
    let uptime = fs::read_to_string("/proc/uptime").unwrap_or_default();
    let secs: f64 = uptime.split_whitespace().next().and_then(|s| s.parse().ok()).unwrap_or(0.0);
    v.push(("运行时间".into(), format!("{} 天 {} 小时 {} 分钟", (secs / 86400.0) as u64, ((secs % 86400.0) / 3600.0) as u64, ((secs % 3600.0) / 60.0) as u64)));
    let mem = fs::read_to_string("/proc/meminfo").unwrap_or_default();
    let mem_kb = |k: &str| mem.lines().find_map(|l| { if l.starts_with(k) { l.split_whitespace().nth(1).and_then(|s| s.parse::<f64>().ok()) } else { None } }).unwrap_or(0.0);
    v.push(("物理内存".into(), format!("总计 {:.1} GB · 可用 {:.1} GB", mem_kb("MemTotal:") / 1048576.0, mem_kb("MemAvailable:") / 1048576.0)));
    let cpus = fs::read_to_string("/proc/cpuinfo").unwrap_or_default().matches("processor\t:").count();
    v.push(("逻辑处理器".into(), format!("{cpus} 个")));
    let threads = fs::read_dir("/proc").map(|rd| rd.flatten().filter(|e| e.file_name().to_string_lossy().chars().all(|c| c.is_ascii_digit())).count()).unwrap_or(0);
    v.push(("当前进程数".into(), format!("{threads} 个")));
    v.push(("当前用户 / UID".into(), format!("{} ({})", std::env::var("USER").unwrap_or_else(|_| std::env::var("LOGNAME").unwrap_or_else(|_| "unknown".into())), unsafe { libc::getuid() })));
    v.push(("架构 / 字节序".into(), format!("{} / {} 位", std::env::consts::OS, 64)));
    v.push(("桌面会话".into(), format!("DISPLAY={} · XDG_SESSION_TYPE={}", std::env::var("DISPLAY").unwrap_or_else(|_| "无".into()), std::env::var("XDG_SESSION_TYPE").unwrap_or_else(|_| "未知".into()))));
    v
}

pub fn hardware_info() -> Vec<(String, String)> {
    let mut v = Vec::new();
    let read = |p: &str| fs::read_to_string(p).map(|s| s.trim().to_string()).ok().filter(|s| !s.is_empty() && s != "None" && s != "Not Specified").unwrap_or_else(|| "—".into());
    v.push(("设备厂商".into(), read("/sys/class/dmi/id/sys_vendor")));
    v.push(("设备型号".into(), read("/sys/class/dmi/id/product_name")));
    v.push(("主板厂商 / 型号".into(), format!("{} / {}", read("/sys/class/dmi/id/board_vendor"), read("/sys/class/dmi/id/board_name"))));
    v.push(("BIOS 厂商 / 版本".into(), format!("{} / {}", read("/sys/class/dmi/id/bios_vendor"), read("/sys/class/dmi/id/bios_version"))));
    v.push(("BIOS 日期".into(), read("/sys/class/dmi/id/bios_date")));
    let cpu = fs::read_to_string("/proc/cpuinfo").unwrap_or_default();
    let model = cpu.lines().find_map(|l| l.strip_prefix("model name")).and_then(|s| s.split(':').nth(1)).map(|s| s.trim().to_string()).unwrap_or_else(|| "—".into());
    let cores = cpu.matches("processor\t:").count();
    v.push(("处理器型号".into(), model));
    v.push(("处理器核心".into(), format!("{cores} 逻辑核心")));
    let mem = fs::read_to_string("/proc/meminfo").unwrap_or_default();
    let total = mem.lines().find_map(|l| if l.starts_with("MemTotal:") { l.split_whitespace().nth(1).and_then(|s| s.parse::<f64>().ok()) } else { None }).unwrap_or(0.0);
    v.push(("内存总量".into(), format!("{:.2} GB", total / 1048576.0)));
    if let Ok(rd) = fs::read_dir("/sys/block") {
        let mut disks = Vec::new();
        for e in rd.flatten() {
            let n = e.file_name().to_string_lossy().to_string();
            let base = e.path();
            let model = fs::read_to_string(base.join("device/model")).unwrap_or_default().trim().to_string();
            let sectors: u64 = fs::read_to_string(base.join("size")).unwrap_or_default().trim().parse().unwrap_or(0);
            disks.push(format!("{n} {} {:.1}GB", if model.is_empty() { "(虚拟/未知型号)".into() } else { model }, sectors as f64 * 512.0 / 1_073_741_824.0));
        }
        v.push(("存储设备".into(), if disks.is_empty() { "未发现块设备".into() } else { disks.join("；") }));
    }
    v.push(("图形显示".into(), std::env::var("DISPLAY").map(|d| format!("X11 显示 {d}")).unwrap_or_else(|_| "无显示服务".into())));
    v
}

pub fn net_config_text() -> String {
    let mut s = String::new();
    s.push_str("── 网络接口 ──\n");
    if let Ok(rd) = fs::read_dir("/sys/class/net") {
        let mut names: Vec<String> = rd.flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect();
        names.sort();
        for n in names {
            let base = PathBuf::from("/sys/class/net").join(&n);
            let mac = fs::read_to_string(base.join("address")).unwrap_or_default().trim().to_string();
            let state = fs::read_to_string(base.join("operstate")).unwrap_or_default().trim().to_string();
            let speed = fs::read_to_string(base.join("speed")).unwrap_or_default().trim().to_string();
            s.push_str(&format!("{n}: MAC={mac} 状态={state} 速率={}Mb/s\n", if speed.is_empty() { "?" } else { &speed }));
        }
    }
    if let Ok(o) = Command::new("ip").args(["-o", "-4", "addr", "show"]).output() {
        if o.status.success() { s.push_str("\n── IPv4 地址 ──\n"); s.push_str(&String::from_utf8_lossy(&o.stdout)); }
    }
    if let Ok(o) = Command::new("ip").arg("route").output() {
        if o.status.success() { s.push_str("\n── 路由表 ──\n"); s.push_str(&String::from_utf8_lossy(&o.stdout)); }
    }
    s.push_str("\n── DNS (/etc/resolv.conf) ──\n");
    s.push_str(&fs::read_to_string("/etc/resolv.conf").unwrap_or_else(|e| format!("(无法读取: {e})\n")));
    s.push_str("\n── Hosts 条目数 ──\n");
    let hosts_n = fs::read_to_string("/etc/hosts").map(|t| t.lines().filter(|l| !l.trim().is_empty() && !l.trim().starts_with('#')).count()).unwrap_or(0);
    s.push_str(&format!("{hosts_n} 条有效映射\n"));
    s
}

#[derive(Clone)]
pub struct PackageRow { pub name: String, pub version: String, pub summary: String }

pub fn scan_packages() -> Vec<PackageRow> {
    let mut out = Vec::new();
    if let Ok(txt) = fs::read_to_string("/var/lib/dpkg/status") {
        let mut name = None; let mut version = None; let mut desc = None; let mut status_ok = false;
        let mut flush = |name: &mut Option<String>, version: &mut Option<String>, desc: &mut Option<String>, status_ok: &mut bool| {
            if *status_ok {
                if let Some(n) = name.take() {
                    out.push(PackageRow { name: n, version: version.take().unwrap_or_default(), summary: desc.take().unwrap_or_default() });
                }
            }
            *name = None; *version = None; *desc = None; *status_ok = false;
        };
        for line in txt.lines() {
            if line.is_empty() { flush(&mut name, &mut version, &mut desc, &mut status_ok); continue; }
            if let Some(v) = line.strip_prefix("Package: ") { name = Some(v.to_string()); }
            else if let Some(v) = line.strip_prefix("Version: ") { version = Some(v.to_string()); }
            else if let Some(v) = line.strip_prefix("Description: ") { desc = Some(v.to_string()); }
            else if let Some(v) = line.strip_prefix("Status: ") { status_ok = v.contains("install ok installed"); }
        }
        flush(&mut name, &mut version, &mut desc, &mut status_ok);
    }
    if out.is_empty() {
        if let Ok(rd) = fs::read_dir("/usr/share/applications") {
            for e in rd.flatten() {
                if e.path().extension().and_then(|x| x.to_str()) != Some("desktop") { continue; }
                let txt = fs::read_to_string(e.path()).unwrap_or_default();
                let n = desktop_field(&txt, "Name").unwrap_or_else(|| e.file_name().to_string_lossy().to_string());
                let c = desktop_field(&txt, "Comment").unwrap_or_default();
                out.push(PackageRow { name: n, version: "-".into(), summary: c });
            }
        }
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

pub fn read_hosts() -> String { fs::read_to_string("/etc/hosts").unwrap_or_else(|e| format!("# 无法读取 /etc/hosts: {e}\n")) }
pub fn write_hosts(content: &str) -> Result<(), String> { fs::write("/etc/hosts", content).map_err(|e| e.to_string()) }

// ---------------- 实时系统监控事件 ----------------

#[derive(Clone)]
pub struct MonEvt {
    pub time: String,
    pub pid: i32,
    pub proc_name: String,
    pub kind: String,   // 执行 / 文件 / 网络 / 退出
    pub action: String,
    pub param: String,
    pub path: String,
    pub result: String,
}

fn now_time() -> String { chrono::Local::now().format("%H:%M:%S").to_string() }

fn read_proc_info(pid: i32) -> (String, String, String) {
    let comm = fs::read_to_string(format!("/proc/{pid}/comm")).unwrap_or_default().trim().to_string();
    let exe = fs::read_link(format!("/proc/{pid}/exe")).map(|p| p.to_string_lossy().to_string()).unwrap_or_else(|_| "-".into());
    let raw = fs::read(format!("/proc/{pid}/cmdline")).unwrap_or_default();
    let cmd = String::from_utf8_lossy(&raw).replace('\0', " ").replace(['\n', '\r', '\t'], " ").trim().to_string();
    (comm, exe, cmd.chars().take(180).collect())
}

fn list_pids() -> Vec<i32> {
    let mut v = Vec::new();
    if let Ok(rd) = fs::read_dir("/proc") {
        for e in rd.flatten() {
            if let Ok(pid) = e.file_name().to_string_lossy().parse::<i32>() { v.push(pid); }
        }
    }
    v
}

fn net_conn_keys() -> Vec<(String, String, String, String)> {
    // (inode, proto, local, remote)
    let mut out = Vec::new();
    for (file, proto) in [("/proc/net/tcp", "TCP"), ("/proc/net/tcp6", "TCP6")] {
        let v6 = proto == "TCP6";
        if let Ok(txt) = fs::read_to_string(file) {
            for line in txt.lines().skip(1) {
                let p: Vec<&str> = line.split_whitespace().collect();
                if p.len() < 10 { continue; }
                let remote = split_addr(p[2], v6);
                if remote.starts_with("0.0.0.0:0") || remote.starts_with("[::]:0") { continue; }
                out.push((p[9].to_string(), proto.to_string(), split_addr(p[1], v6), remote));
            }
        }
    }
    out
}

pub fn spawn_monitor(tx: std::sync::mpsc::Sender<MonEvt>, running: Arc<AtomicBool>) {
    std::thread::spawn(move || {
        let watch_dirs: Vec<String> = std::env::var("HRSWORD_WATCH_DIRS").unwrap_or_else(|_| {
            format!("{}:{}:/etc/cron.d", home().join(".config/autostart").display(), home().join(".local/bin").display())
        }).split(':').filter(|s| !s.is_empty()).map(|s| s.to_string()).collect();
        let baseline_pids: std::collections::HashSet<i32> = list_pids().into_iter().collect();
        let mut prev_pids = baseline_pids.clone();
        let mut prev_net: std::collections::HashSet<String> = net_conn_keys().into_iter().map(|x| x.0).collect();
        let mut file_snap: HashMap<String, (u64, i64)> = HashMap::new();
        for d in &watch_dirs {
            if let Ok(rd) = fs::read_dir(d) {
                for e in rd.flatten() {
                    if let Ok(md) = fs::metadata(e.path()) {
                        if md.is_file() { file_snap.insert(e.path().to_string_lossy().to_string(), (md.len(), md.mtime())); }
                    }
                }
            }
        }
        let mut tick: u64 = 0;
        while running.load(Ordering::Relaxed) {
            std::thread::sleep(Duration::from_millis(200));
            tick += 1;
            if !running.load(Ordering::Relaxed) { break; }
            // 进程创建 / 退出
            let pids = list_pids();
            let cur: std::collections::HashSet<i32> = pids.iter().copied().collect();
            for pid in &pids {
                if !prev_pids.contains(pid) {
                    let (comm, exe, cmd) = read_proc_info(*pid);
                    if comm.is_empty() && exe == "-" { continue; }
                    let _ = tx.send(MonEvt { time: now_time(), pid: *pid, proc_name: comm, kind: "执行".into(), action: "进程创建".into(), param: cmd, path: exe, result: "成功".into() });
                }
            }
            for pid in prev_pids.difference(&cur) {
                if *pid > 1 && !baseline_pids.contains(pid) {
                    let _ = tx.send(MonEvt { time: now_time(), pid: *pid, proc_name: "—".into(), kind: "退出".into(), action: "进程退出".into(), param: format!("PID {pid} 已退出"), path: "-".into(), result: "完成".into() });
                }
            }
            prev_pids = cur;
            // 网络新连接（每 ~400ms）
            if tick % 2 == 0 {
                let conns = net_conn_keys();
                let cur_inodes: std::collections::HashSet<String> = conns.iter().map(|x| x.0.clone()).collect();
                for (inode, proto, local, remote) in &conns {
                    if !prev_net.contains(inode) {
                        let map = socket_inode_pid();
                        let (pid, name) = map.get(inode).cloned().unwrap_or((0, "—".into()));
                        let _ = tx.send(MonEvt { time: now_time(), pid, proc_name: name, kind: "网络".into(), action: "新建连接".into(), param: format!("{proto} {local} -> {remote}"), path: format!("socket:[{inode}]"), result: "成功".into() });
                    }
                }
                prev_net = cur_inodes;
            }
            // 文件变更（每 400ms）
            if tick % 2 == 1 {
                let mut cur_snap: HashMap<String, (u64, i64)> = HashMap::new();
                for d in &watch_dirs {
                    if let Ok(rd) = fs::read_dir(d) {
                        for e in rd.flatten() {
                            let p = e.path();
                            if let Ok(md) = fs::metadata(&p) {
                                if md.is_file() {
                                    let key = p.to_string_lossy().to_string();
                                    let meta = (md.len(), md.mtime());
                                    cur_snap.insert(key.clone(), meta);
                                    match file_snap.get(&key) {
                                        None => { let _ = tx.send(MonEvt { time: now_time(), pid: std::process::id() as i32, proc_name: "文件监控".into(), kind: "文件".into(), action: "新建文件".into(), param: format!("{} 字节", meta.0), path: key, result: "成功".into() }); }
                                        Some(old) if *old != meta => { let _ = tx.send(MonEvt { time: now_time(), pid: std::process::id() as i32, proc_name: "文件监控".into(), kind: "文件".into(), action: "修改文件".into(), param: format!("{} -> {} 字节", old.0, meta.0), path: key, result: "成功".into() }); }
                                        _ => {}
                                    }
                                }
                            }
                        }
                    }
                }
                for (old_path, meta) in &file_snap {
                    if !cur_snap.contains_key(old_path) {
                        let _ = tx.send(MonEvt { time: now_time(), pid: std::process::id() as i32, proc_name: "文件监控".into(), kind: "文件".into(), action: "删除文件".into(), param: format!("原 {} 字节", meta.0), path: old_path.clone(), result: "成功".into() });
                    }
                }
                file_snap = cur_snap;
            }
        }
    });
}

/// 无 GUI / 诊断自检用入口
pub fn collect_selftest() -> String {
    let mut prev = HashMap::new();
    let procs = snapshot_procs(&mut prev);
    let mut prev2 = HashMap::new();
    let _ = snapshot_procs(&mut prev2);
    let autorun = scan_autorun();
    let services = scan_services();
    let modules = scan_modules();
    let devices = scan_devices();
    let net = scan_network();
    let pkgs = scan_packages();
    let cancel = Arc::new(AtomicBool::new(false));
    let diag = run_diag(&cancel);
    let risks = diag.iter().filter(|d| d.level == "risk").count();
    format!("procs={} autorun={} services={} modules={} devices={} net={} packages={} diag={} risks={}",
        procs.len(), autorun.len(), services.len(), modules.len(), devices.len(), net.len(), pkgs.len(), diag.len(), risks)
}