use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Device {
    pub vendor: String, pub product: String, pub version: String, pub bios_version: String,
    pub bios_date: String, pub board: String, pub cpu_model: String, pub cpu_cores: usize,
    pub os_name: String, pub kernel: String, pub arch: String, pub hostname: String,
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Battery {
    pub present: bool, pub name: String, pub capacity: f64, pub status: String,
    pub health: Option<f64>, pub cycles: Option<f64>, pub voltage: Option<f64>,
    pub conservation_path: Option<String>, pub conservation: Option<bool>,
    pub end_path: Option<String>, pub start_path: Option<String>,
    pub end_threshold: Option<f64>, pub start_threshold: Option<f64>,
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Platform {
    pub available: bool, pub current: String, pub choices: Vec<String>, pub path: String,
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Sensor { pub chip: String, pub label: String, pub value: f64 }

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Sensors { pub temps: Vec<Sensor>, pub fans: Vec<Sensor> }

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct AutoItem { pub file: String, pub path: String, pub name: String, pub exec: String, pub comment: String, pub enabled: bool }

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Overview {
    pub cpu_pct: f64, pub mem_pct: f64, pub mem_used_kb: u64, pub mem_total_kb: u64,
    pub disk_pct: f64, pub disk_used: u64, pub disk_total: u64, pub disk_free: u64,
    pub device: Device, pub battery: Battery, pub platform: Platform, pub sensors: Sensors,
    pub autostart: Vec<AutoItem>, pub uptime: f64,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Settings { pub interval_ms: u64 }
impl Default for Settings { fn default() -> Self { Self { interval_ms: 2000 } } }

pub fn home_dir() -> String { std::env::var("HOME").unwrap_or_else(|_| "/home".into()) }
pub fn settings_path() -> String { format!("{}/.config/thinkpad-pc-manager-native/settings.json", home_dir()) }
pub fn load_settings() -> Settings {
    fs::read_to_string(settings_path()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}
pub fn save_settings(s: &Settings) {
    if let Some(p) = Path::new(&settings_path()).parent() { let _ = fs::create_dir_all(p); }
    if let Ok(t) = serde_json::to_string_pretty(s) { let _ = fs::write(settings_path(), t); }
}

pub fn read_text(p: &str) -> String { fs::read_to_string(p).map(|s| s.trim().to_string()).unwrap_or_default() }
pub fn read_num(p: &str) -> Option<f64> { read_text(p).parse::<f64>().ok() }
pub fn exists(p: &str) -> bool { Path::new(p).exists() }

fn list_candidates(dirs: &[&str], leaf: &str) -> Vec<String> {
    let mut out = Vec::new();
    for d in dirs {
        if let Ok(rd) = fs::read_dir(d) {
            for e in rd.flatten() {
                let p = e.path().join(leaf);
                if p.exists() { out.push(p.to_string_lossy().to_string()); }
            }
        }
    }
    out
}

static CPU_STATE: OnceLock<Mutex<(u64, u64, f64, u64)>> = OnceLock::new();

pub fn sample_cpu() -> f64 {
    let m = CPU_STATE.get_or_init(|| Mutex::new((0, 0, 0.0, 0)));
    let mut st = m.lock().unwrap();
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as u64;
    if st.3 != 0 && now.saturating_sub(st.3) < 300 { return st.2; }
    if let Ok(txt) = fs::read_to_string("/proc/stat") {
        if let Some(line) = txt.lines().next() {
            let parts: Vec<u64> = line.split_whitespace().skip(1).filter_map(|x| x.parse().ok()).collect();
            if parts.len() >= 4 {
                let idle = parts[3] + parts.get(4).copied().unwrap_or(0);
                let total: u64 = parts.iter().sum();
                if st.0 != 0 {
                    let dt = total.saturating_sub(st.0);
                    let di = idle.saturating_sub(st.1);
                    if dt > 0 { st.2 = (100.0 * (dt.saturating_sub(di)) as f64 / dt as f64).clamp(0.0, 100.0); }
                }
                st.0 = total; st.1 = idle;
            }
        }
    }
    st.3 = now;
    st.2
}

pub fn sample_mem() -> (f64, u64, u64) {
    let txt = read_text("/proc/meminfo");
    let mut map = std::collections::HashMap::new();
    for l in txt.lines() {
        let mut it = l.split_whitespace();
        if let (Some(k), Some(v)) = (it.next(), it.next()) {
            if let Ok(n) = v.parse::<u64>() { map.insert(k.trim_end_matches(':').to_string(), n); }
        }
    }
    let total = *map.get("MemTotal").unwrap_or(&0);
    let avail = *map.get("MemAvailable").unwrap_or(&(*map.get("MemFree").unwrap_or(&0) + map.get("Buffers").unwrap_or(&0) + map.get("Cached").unwrap_or(&0)));
    let used = total.saturating_sub(avail);
    (if total > 0 { 100.0 * used as f64 / total as f64 } else { 0.0 }, used, total)
}

pub fn get_disk() -> (f64, u64, u64, u64) {
    let mut st: libc::statvfs = unsafe { std::mem::zeroed() };
    let c = std::ffi::CString::new("/").unwrap();
    let r = unsafe { libc::statvfs(c.as_ptr(), &mut st) };
    if r != 0 { return (0.0, 0, 0, 0); }
    let total = st.f_blocks as u64 * st.f_frsize as u64;
    let free = st.f_bavail as u64 * st.f_frsize as u64;
    let used = total.saturating_sub(free);
    (if total > 0 { 100.0 * used as f64 / total as f64 } else { 0.0 }, used, total, free)
}

pub fn get_device() -> Device {
    let dmi = "/sys/class/dmi/id";
    let os = read_text("/etc/os-release");
    let os_name = os.lines().find(|l| l.starts_with("PRETTY_NAME="))
        .map(|l| l.trim_start_matches("PRETTY_NAME=").trim_matches('"').to_string()).unwrap_or_else(|| "Linux".into());
    let cpu_model = read_text("/proc/cpuinfo").lines().find(|l| l.starts_with("model name")).and_then(|l| l.split(':').nth(1)).map(|s| s.trim().to_string()).unwrap_or_default();
    let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1);
    let uname = read_text("/proc/sys/kernel/osrelease");
    let arch = std::env::consts::ARCH.to_string();
    let hostname = read_text("/etc/hostname");
    Device {
        vendor: read_text(&format!("{}/sys_vendor", dmi)), product: read_text(&format!("{}/product_name", dmi)),
        version: read_text(&format!("{}/product_version", dmi)), bios_version: read_text(&format!("{}/bios_version", dmi)),
        bios_date: read_text(&format!("{}/bios_date", dmi)), board: read_text(&format!("{}/board_name", dmi)),
        cpu_model, cpu_cores: cores, os_name, kernel: uname, arch, hostname,
    }
}

pub fn get_battery() -> Battery {
    let mut names: Vec<String> = Vec::new();
    if let Ok(rd) = fs::read_dir("/sys/class/power_supply") {
        for e in rd.flatten() {
            let n = e.file_name().to_string_lossy().to_string();
            if n.to_lowercase().starts_with("bat") || n.to_lowercase().contains("battery") { names.push(n); }
        }
    }
    names.sort();
    if names.is_empty() { return Battery::default(); }
    let name = names[0].clone();
    let base = format!("/sys/class/power_supply/{}", name);
    let typ = read_text(&format!("{}/type", base)).to_lowercase();
    if !typ.is_empty() && typ != "battery" { return Battery::default(); }
    let capacity = read_num(&format!("{}/capacity", base)).unwrap_or(0.0);
    let status = read_text(&format!("{}/status", base));
    let full = read_num(&format!("{}/energy_full", base)).or_else(|| read_num(&format!("{}/charge_full", base)));
    let design = read_num(&format!("{}/energy_full_design", base)).or_else(|| read_num(&format!("{}/charge_full_design", base)));
    let cycles = read_num(&format!("{}/cycle_count", base));
    let voltage = read_num(&format!("{}/voltage_now", base)).map(|v| v / 1e6);
    let health = match (full, design) { (Some(f), Some(d)) if d > 0.0 => Some((f / d * 100.0).min(100.0)), _ => None };
    let dirs = ["/sys/bus/platform/drivers/ideapad_acpi", "/sys/bus/platform/devices", "/sys/devices/platform"];
    let mut cons_path = list_candidates(&dirs, "conservation_mode").into_iter().next();
    let own_cons = format!("{}/conservation_mode", base);
    if cons_path.is_none() && exists(&own_cons) { cons_path = Some(own_cons); }
    let mut end_path = None;
    let cand = format!("{}/charge_control_end_threshold", base);
    if exists(&cand) { end_path = Some(cand); } else { end_path = list_candidates(&dirs, "charge_control_end_threshold").into_iter().next(); }
    let mut start_path = None;
    let cands = format!("{}/charge_control_start_threshold", base);
    if exists(&cands) { start_path = Some(cands); } else { start_path = list_candidates(&dirs, "charge_control_start_threshold").into_iter().next(); }
    let conservation = cons_path.as_ref().map(|p| read_num(p).unwrap_or(0.0) == 1.0);
    let end_threshold = end_path.as_ref().and_then(|p| read_num(p));
    let start_threshold = start_path.as_ref().and_then(|p| read_num(p));
    Battery { present: true, name, capacity, status, health, cycles, voltage, conservation_path: cons_path, conservation, end_path, start_path, end_threshold, start_threshold }
}

pub fn get_platform() -> Platform {
    let cur = read_text("/sys/firmware/acpi/platform_profile");
    if cur.is_empty() { return Platform::default(); }
    let ch = read_text("/sys/firmware/acpi/platform_profile_choices");
    let mut choices: Vec<String> = ch.split_whitespace().map(|s| s.to_string()).collect();
    if choices.is_empty() { choices = vec!["low-power".into(), "balanced".into(), "performance".into()]; }
    Platform { available: true, current: cur, choices, path: "/sys/firmware/acpi/platform_profile".into() }
}

pub fn get_sensors() -> Sensors {
    let mut temps = Vec::new();
    let mut fans = Vec::new();
    if let Ok(rd) = fs::read_dir("/sys/class/hwmon") {
        for e in rd.flatten() {
            let base = e.path();
            let chip = fs::read_to_string(base.join("name")).map(|s| s.trim().to_string()).unwrap_or_default();
            let dname = e.file_name().to_string_lossy().to_string();
            if let Ok(ents) = fs::read_dir(&base) {
                for f in ents.flatten() {
                    let fnm = f.file_name().to_string_lossy().to_string();
                    if fnm.starts_with("temp") && fnm.ends_with("_input") {
                        let idx = &fnm[4..fnm.len() - 6];
                        if let Some(v) = read_num(&base.join(&fnm).to_string_lossy()) {
                            if v > -40000.0 && v < 150000.0 {
                                let label = { let s = read_text(&base.join(format!("temp{}_label", idx)).to_string_lossy()); if s.is_empty() { if chip.is_empty() { format!("temp{}", idx) } else { chip.clone() } } else { s } };
                                temps.push(Sensor { chip: if chip.is_empty() { dname.clone() } else { chip.clone() }, label, value: (v / 1000.0).round() });
                            }
                        }
                    } else if fnm.starts_with("fan") && fnm.ends_with("_input") {
                        let idx = &fnm[3..fnm.len() - 6];
                        if let Some(v) = read_num(&base.join(&fnm).to_string_lossy()) {
                            if v >= 0.0 {
                                let label = { let s = read_text(&base.join(format!("fan{}_label", idx)).to_string_lossy()); if s.is_empty() { format!("{} 风扇 {}", if chip.is_empty() { dname.clone() } else { chip.clone() }, idx) } else { s } };
                                fans.push(Sensor { chip: if chip.is_empty() { dname.clone() } else { chip.clone() }, label, value: v.round() });
                            }
                        }
                    }
                }
            }
        }
    }
    temps.sort_by(|a, b| b.value.partial_cmp(&a.value).unwrap_or(std::cmp::Ordering::Equal));
    temps.truncate(12); fans.truncate(8);
    Sensors { temps, fans }
}

fn parse_desktop(content: &str) -> (String, String, String, bool) {
    let mut name = String::new(); let mut exec = String::new(); let mut comment = String::new(); let mut hidden = false; let mut in_entry = false;
    for line in content.lines() {
        let t = line.trim();
        if t.starts_with('[') { in_entry = t == "[Desktop Entry]"; continue; }
        if !in_entry { continue; }
        if let Some(v) = t.strip_prefix("Name=") { name = v.to_string(); }
        else if let Some(v) = t.strip_prefix("Exec=") { exec = v.to_string(); }
        else if let Some(v) = t.strip_prefix("Comment=") { comment = v.to_string(); }
        else if let Some(v) = t.strip_prefix("Hidden=") { hidden = v.eq_ignore_ascii_case("true"); }
    }
    (name, exec, comment, hidden)
}

pub fn list_autostart() -> Vec<AutoItem> {
    let dir = format!("{}/.config/autostart", home_dir());
    let mut out = Vec::new();
    if let Ok(rd) = fs::read_dir(&dir) {
        let mut items: Vec<_> = rd.flatten().collect();
        items.sort_by_key(|e| e.file_name());
        for e in items {
            let f = e.file_name().to_string_lossy().to_string();
            if !f.ends_with(".desktop") { continue; }
            let p = e.path();
            let (name, exec, comment, hidden) = parse_desktop(&fs::read_to_string(&p).unwrap_or_default());
            out.push(AutoItem { file: f.clone(), path: p.to_string_lossy().to_string(), name: if name.is_empty() { f.trim_end_matches(".desktop").to_string() } else { name }, exec, comment, enabled: !hidden });
        }
    }
    out
}

pub fn toggle_autostart(file: &str, enabled: bool) -> Result<(), String> {
    if file.contains('/') || file.contains('\\') || file.contains("..") || !file.ends_with(".desktop") { return Err("非法文件名".into()); }
    let p = format!("{}/.config/autostart/{}", home_dir(), file);
    let content = fs::read_to_string(&p).map_err(|e| e.to_string())?;
    let mut lines: Vec<String> = content.lines().filter(|l| !l.trim_start().to_lowercase().starts_with("hidden=")).map(|s| s.to_string()).collect();
    if !enabled { lines.push("Hidden=true".into()); }
    fs::write(&p, lines.join("\n")).map_err(|e| e.to_string())
}

pub fn is_allowed_sys(p: &str) -> bool {
    if p.contains("..") || p.contains('\n') || p.contains('\r') { return false; }
    let prefixes = ["/sys/class/power_supply/", "/sys/bus/platform/", "/sys/firmware/acpi/platform_profile", "/sys/devices/platform/", "/sys/class/hwmon/"];
    prefixes.iter().any(|pre| p.starts_with(pre))
}

pub fn write_sys(path: &str, value: &str) -> Result<bool, String> {
    if !is_allowed_sys(path) { return Err("不允许的路径".into()); }
    if value.is_empty() || value.len() > 32 || !value.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') { return Err("非法参数".into()); }
    match fs::write(path, value) {
        Ok(_) => Ok(true),
        Err(e) => {
            let denied = matches!(e.raw_os_error(), Some(libc::EACCES) | Some(libc::EPERM) | Some(libc::EROFS));
            if !denied { return Err(e.to_string()); }
            if std::env::var("DISPLAY").is_err() && std::env::var("WAYLAND_DISPLAY").is_err() { return Err("需要管理员权限（请在桌面会话中操作）".into()); }
            let cmd = format!("printf '%s' '{}' > '{}'", value, path.replace('\'', ""));
            match std::process::Command::new("pkexec").arg("sh").arg("-c").arg(&cmd).status() {
                Ok(st) if st.success() => Ok(false),
                Ok(st) => Err(format!("pkexec 退出码 {}", st.code().unwrap_or(-1))),
                Err(err) => Err(format!("无法调用 pkexec：{}（可手动执行：echo {} | sudo tee {}）", err, value, path)),
            }
        }
    }
}

pub fn uptime_secs() -> f64 {
    fs::read_to_string("/proc/uptime").ok().and_then(|s| s.split_whitespace().next().and_then(|x| x.parse::<f64>().ok())).unwrap_or(0.0)
}

pub fn collect() -> Overview {
    let (cpu_pct, mem_used_kb, mem_total_kb) = { let c = sample_cpu(); let (p, u, t) = sample_mem(); (c, u, t) };
    let (disk_pct, disk_used, disk_total, disk_free) = get_disk();
    Overview { cpu_pct, mem_pct: if mem_total_kb > 0 { 100.0 * mem_used_kb as f64 / mem_total_kb as f64 } else { 0.0 }, mem_used_kb, mem_total_kb, disk_pct, disk_used, disk_total, disk_free, device: get_device(), battery: get_battery(), platform: get_platform(), sensors: get_sensors(), autostart: list_autostart(), uptime: uptime_secs() }
}
