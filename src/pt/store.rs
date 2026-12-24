//! 本地状态持久化：~/.config/ptmate-native/state.json（语义对齐上游 storage_service 的存储键）
use crate::pt::model::*;
use crate::pt::sites;

pub fn config_dir() -> std::path::PathBuf {
    if let Ok(d) = std::env::var("PTMATE_CONFIG_DIR") { if !d.trim().is_empty() { return std::path::PathBuf::from(d); } }
    let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".into());
    std::path::PathBuf::from(home).join(".config").join("ptmate-native")
}
pub fn state_path() -> std::path::PathBuf { config_dir().join("state.json") }
pub fn log_path() -> std::path::PathBuf { config_dir().join("logs").join("app.log") }

pub fn log_line(state: &AppState, msg: &str) {
    if !state.prefs.log_to_file { return; }
    let p = log_path();
    if let Some(parent) = p.parent() { let _ = std::fs::create_dir_all(parent); }
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&p) {
        let _ = writeln!(f, "[{}] {}", now_str(), msg);
        // 控制日志体积在 ~1MB 内：超过后截断重建（不是备份文件，不进入源码树）
        if f.metadata().map(|m| m.len() > 1_500_000).unwrap_or(false) { drop(f); let _ = std::fs::write(&p, format!("[{}] 日志已轮转\n", now_str())); }
    }
}

pub fn default_state() -> AppState {
    let mut st = AppState::default();
    st.prefs = Prefs::default();
    st.sites = sites::load_presets();
    st.active_site_id = st.sites.first().map(|s| s.id.clone()).unwrap_or_default();
    st.device_id = format!("ptmate-{:016x}", rand::random::<u64>());
    st
}

pub fn load() -> AppState {
    let p = state_path();
    if let Ok(txt) = std::fs::read_to_string(&p) {
        if let Ok(mut st) = serde_json::from_str::<AppState>(&txt) {
            if st.device_id.is_empty() { st.device_id = format!("ptmate-{:016x}", rand::random::<u64>()); }
            // 预设站点在新版本中可能增加：把尚未出现的预设补齐（不覆盖已有凭据）
            for p in sites::load_presets() { if !st.sites.iter().any(|s| s.id == p.id) { st.sites.push(p); } }
            st.sites.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
            if st.active_site_id.is_empty() || !st.sites.iter().any(|s| s.id == st.active_site_id) { st.active_site_id = st.sites.first().map(|s| s.id.clone()).unwrap_or_default(); }
            return st;
        }
    }
    default_state()
}

pub fn save(state: &AppState) -> Result<(), String> {
    let dir = config_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("创建配置目录失败: {e}"))?;
    let txt = serde_json::to_string_pretty(state).map_err(|e| format!("序列化状态失败: {e}"))?;
    let tmp = dir.join("state.json.tmp");
    std::fs::write(&tmp, txt).map_err(|e| format!("写入状态失败: {e}"))?;
    std::fs::rename(&tmp, state_path()).map_err(|e| format!("保存状态失败: {e}"))?;
    #[cfg(unix)] { use std::os::unix::fs::PermissionsExt; let _ = std::fs::set_permissions(state_path(), std::fs::Permissions::from_mode(0o600)); }
    Ok(())
}