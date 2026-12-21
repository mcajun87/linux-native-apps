//! Linux 版客户端探测（对应 detect_apps.ps1）。
//! 顺序：运行中进程 → 常见安装目录/PATH → .desktop 快捷方式。

use crate::config::{self, AppEntry};
use crate::engine::find_procs;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

struct Info {
    proc_name: &'static str,
    exe_names: &'static [&'static str],
}

fn info_for(app: &AppEntry) -> Option<Info> {
    let table: [(&str, Info); 5] = [
        ("Trae CN", Info { proc_name: "Trae CN", exe_names: &["Trae CN", "trae-cn", "trae"] }),
        ("Tuanjie Cowork", Info { proc_name: "cowork", exe_names: &["cowork", "Tuanjie Cowork", "tuanjie-cowork"] }),
        ("WorkBuddy", Info { proc_name: "WorkBuddy", exe_names: &["WorkBuddy", "workbuddy"] }),
        ("Doubao", Info { proc_name: "Doubao", exe_names: &["Doubao", "doubao"] }),
        ("Qoder CN", Info { proc_name: "Qoder CN", exe_names: &["Qoder CN", "qoder-cn", "qoder"] }),
    ];
    for (k, v) in &table {
        if app.name == *k || app.process_name().eq_ignore_ascii_case(v.proc_name) {
            return Some(Info { proc_name: v.proc_name, exe_names: v.exe_names });
        }
    }
    None
}

fn is_exec_file(p: &Path) -> bool {
    match fs::metadata(p) {
        Ok(m) => m.is_file() && (m.permissions().mode() & 0o111 != 0),
        Err(_) => false,
    }
}

fn home() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| ".".into()))
}

fn install_roots() -> Vec<PathBuf> {
    let h = home();
    let mut roots = vec![
        h.join(".local/bin"), h.join("bin"), h.join("Applications"), h.join(".local/share/Applications"),
        PathBuf::from("/usr/local/bin"), PathBuf::from("/usr/bin"), PathBuf::from("/opt"), PathBuf::from("/snap/bin"),
    ];
    if let Ok(path) = std::env::var("PATH") {
        for p in path.split(':') { if !p.trim().is_empty() { roots.push(PathBuf::from(p)); } }
    }
    let mut seen = std::collections::HashSet::new();
    roots.into_iter().filter(|p| seen.insert(p.clone())).collect()
}

fn normalize_doubao(app: &AppEntry, info: &Info, path: PathBuf) -> PathBuf {
    if info.proc_name == "Doubao" || app.name.eq_ignore_ascii_case("Doubao") {
        if let Some(parent) = path.parent() {
            if parent.file_name().and_then(|x| x.to_str()) != Some("app") {
                for n in info.exe_names {
                    let inner = parent.join("app").join(n);
                    if inner.is_file() { return inner; }
                }
            }
        }
    }
    path
}

fn find_from_process(app: &AppEntry, info: &Info) -> Option<PathBuf> {
    for pid in find_procs(info.proc_name) {
        let raw = fs::read(format!("/proc/{}/cmdline", pid)).ok()?;
        let args: Vec<String> = raw.split(|b| *b == 0).filter(|s| !s.is_empty()).map(|s| String::from_utf8_lossy(s).to_string()).collect();
        for a in args.iter().take(2) {
            let p = PathBuf::from(a);
            if p.is_file() {
                let base = p.file_name().and_then(|x| x.to_str()).unwrap_or("");
                if info.exe_names.iter().any(|n| base.eq_ignore_ascii_case(n)) || p.is_absolute() {
                    return Some(normalize_doubao(app, info, p));
                }
            }
        }
    }
    None
}

fn find_from_dirs(app: &AppEntry, info: &Info) -> Option<PathBuf> {
    for root in install_roots() {
        for n in info.exe_names {
            let direct = root.join(n);
            if is_exec_file(&direct) { return Some(normalize_doubao(app, info, direct)); }
            let sub = root.join(n).join(n);
            if is_exec_file(&sub) { return Some(normalize_doubao(app, info, sub)); }
        }
    }
    None
}

fn parse_exec_line(line: &str) -> Option<PathBuf> {
    let rest = line.trim().strip_prefix("Exec=")?;
    let rest = rest.trim();
    let path_str = if let Some(stripped) = rest.strip_prefix('"') {
        stripped.split('"').next().unwrap_or("").to_string()
    } else {
        rest.split_whitespace().next().unwrap_or("").to_string()
    };
    if path_str.is_empty() { return None; }
    Some(PathBuf::from(path_str))
}

fn collect_desktop_files(dir: &Path, out: &mut Vec<PathBuf>, depth: u32) {
    if depth > 3 { return; }
    let Ok(rd) = fs::read_dir(dir) else { return; };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() { collect_desktop_files(&p, out, depth + 1); }
        else if p.extension().and_then(|x| x.to_str()) == Some("desktop") { out.push(p); }
    }
}

fn find_from_desktop(app: &AppEntry, info: &Info) -> Option<PathBuf> {
    let h = home();
    let dirs = vec![
        h.join(".local/share/applications"), PathBuf::from("/usr/share/applications"),
        PathBuf::from("/var/lib/flatpak/exports/share/applications"),
        h.join(".local/share/flatpak/exports/share/applications"),
    ];
    let mut files = Vec::new();
    for d in &dirs { collect_desktop_files(d, &mut files, 0); }
    for f in files {
        let Ok(txt) = fs::read_to_string(&f) else { continue; };
        for ln in txt.lines() {
            if let Some(p) = parse_exec_line(ln) {
                if !p.is_file() { continue; }
                let base = p.file_name().and_then(|x| x.to_str()).unwrap_or("");
                if info.exe_names.iter().any(|n| base.eq_ignore_ascii_case(n)) {
                    return Some(normalize_doubao(app, info, p));
                }
            }
        }
    }
    None
}

fn find_app_exe(app: &AppEntry) -> Option<(PathBuf, &'static str)> {
    let info = info_for(app)?;
    if let Some(p) = find_from_process(app, &info) { return Some((p, "process")); }
    if let Some(p) = find_from_dirs(app, &info) { return Some((p, "dirs")); }
    if let Some(p) = find_from_desktop(app, &info) { return Some((p, "desktop")); }
    None
}

pub struct DetectResult {
    pub lines: Vec<String>,
    pub missing: Vec<String>,
    pub changed: bool,
    pub config_written: bool,
}

pub fn detect_apps() -> Result<DetectResult, String> {
    let cfg_path = config::cfg_path();
    let is_new = !cfg_path.exists();
    let mut cfg = if is_new {
        let v: config::Config = serde_json::from_str(config::EXAMPLE_JSON).map_err(|e| format!("解析示例配置失败: {}", e))?;
        v
    } else {
        config::load_config()?
    };
    let _ = fs::create_dir_all(config::home_dir());
    config::ensure_example_file();
    let mut lines = Vec::new();
    let mut changed = is_new;
    let mut missing: Vec<String> = Vec::new();
    for a in cfg.apps.iter_mut() {
        let exe = a.exe_path().to_string();
        if !exe.is_empty() && Path::new(&exe).is_file() {
            lines.push(format!("OK      {}: {}", a.name, exe));
            continue;
        }
        match find_app_exe(a) {
            Some((p, via)) => {
                let ps = p.to_string_lossy().to_string();
                a.exe = Some(ps.clone());
                a.enabled = true;
                changed = true;
                lines.push(format!("FOUND   {}: {}  [{}]", a.name, ps, via));
            }
            None => {
                if is_new { a.enabled = false; changed = true; }
                missing.push(a.name.clone());
                lines.push(format!("MISSING {}: not installed or not recognized (skipped)", a.name));
            }
        }
    }
    let mut config_written = false;
    if changed {
        config::save_config(&cfg)?;
        config_written = true;
        lines.push(format!("Config written: {}", cfg_path.display()));
    } else {
        lines.push(format!("Config unchanged: {}", cfg_path.display()));
    }
    if !missing.is_empty() {
        lines.push(format!("Not detected: {}. Edit {} manually if you install them later, or re-run this program.", missing.join(", "), cfg_path.display()));
    }
    Ok(DetectResult { lines, missing, changed, config_written })
}

/// 首次打开 GUI 时若没有配置，生成示例并执行探测。
pub fn ensure_config_for_gui() -> Result<Option<DetectResult>, String> {
    if config::cfg_path().exists() { return Ok(None); }
    detect_apps().map(Some)
}
