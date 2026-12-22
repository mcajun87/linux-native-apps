use crate::model::AppState;
use std::path::PathBuf;

pub fn config_dir() -> PathBuf {
    if let Ok(d) = std::env::var("FLUXDOWN_CONFIG_DIR") { if !d.trim().is_empty() { return PathBuf::from(d); } }
    let base = std::env::var("XDG_CONFIG_HOME").ok().filter(|s| !s.trim().is_empty()).map(PathBuf::from).unwrap_or_else(|| PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| "/tmp".into())).join(".config"));
    base.join("fluxdown-native")
}

pub fn state_path() -> PathBuf { config_dir().join("state.json") }
pub fn log_dir() -> PathBuf { config_dir().join("logs") }

pub fn load_state() -> AppState {
    let p = state_path();
    let mut st = match std::fs::read_to_string(&p) {
        Ok(text) => serde_json::from_str::<AppState>(&text).unwrap_or_else(|e| { eprintln!("state.json 解析失败，使用默认状态: {e}"); AppState::new() }),
        Err(_) => AppState::new(),
    };
    st.ensure_defaults();
    st
}

pub fn save_state(st: &AppState) -> Result<(), String> {
    let dir = config_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("创建配置目录失败: {e}"))?;
    let path = state_path();
    let tmp = dir.join("state.json.tmp");
    let text = serde_json::to_string_pretty(st).map_err(|e| format!("序列化状态失败: {e}"))?;
    std::fs::write(&tmp, text).map_err(|e| format!("写入状态失败: {e}"))?;
    #[cfg(unix)]
    { use std::os::unix::fs::PermissionsExt; let _ = std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600)); }
    std::fs::rename(&tmp, &path).map_err(|e| format!("保存状态失败: {e}"))?;
    Ok(())
}

pub fn log(message: &str) {
    let dir = log_dir();
    if std::fs::create_dir_all(&dir).is_ok() {
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(dir.join("app.log")) {
            let _ = writeln!(f, "[{}] {}", chrono::Local::now().format("%Y-%m-%d %H:%M:%S"), message);
        }
    }
}

pub fn assets_dir() -> PathBuf {
    if let Ok(p) = std::env::var("FLUXDOWN_ASSETS") { let pb = PathBuf::from(p); if pb.exists() { return pb; } }
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("assets"));
            if let Some(p) = dir.parent() { candidates.push(p.join("share/fluxdown-native/assets")); candidates.push(p.join("assets")); }
            if let Some(p) = dir.parent().and_then(|p| p.parent()) { candidates.push(p.join("assets")); }
        }
    }
    candidates.push(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets"));
    candidates.push(PathBuf::from("/usr/share/fluxdown-native/assets"));
    candidates.into_iter().find(|p| p.exists()).unwrap_or_else(|| PathBuf::from("assets"))
}

pub fn asset_path(rel: &str) -> PathBuf { assets_dir().join(rel) }
