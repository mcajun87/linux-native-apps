//! 站点预设：读取上游 assets/sites_manifest.json + assets/sites/*.json + assets/site_configs.json
//! （defaultTemplates 按站点类型补齐 features / discountMapping / tagMapping / infoFinder / request）。
use crate::pt::model::*;
use serde_json::Value;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::OnceLock;

pub fn assets_dir() -> PathBuf {
    if let Ok(d) = std::env::var("PTMATE_ASSETS") { if !d.trim().is_empty() { return PathBuf::from(d); } }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            for c in [dir.join("assets/pt"), dir.join("assets"), dir.join("../share/ptmate-native/assets"), dir.join("../../assets"), dir.join("../../assets/pt")] {
                if c.join("sites_manifest.json").exists() { return c; }
            }
        }
    }
    let dev = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets/pt");
    if dev.join("sites_manifest.json").exists() { return dev; }
    PathBuf::from("/usr/share/ptmate-native/assets")
}

pub fn icon_path(icon: &str) -> Option<PathBuf> {
    if icon.is_empty() { return None; }
    let name = icon.rsplit('/').next().unwrap_or(icon);
    let p = assets_dir().join("sites_icon").join(name);
    if p.exists() { Some(p) } else { None }
}
pub fn site_icon(cfg: &SiteConfig) -> Option<PathBuf> {
    if !cfg.icon.is_empty() { if let Some(p) = icon_path(&cfg.icon) { return Some(p); } }
    icon_path(&format!("{}.png", cfg.id)).or_else(|| icon_path(&format!("_{}.png", match cfg.site_type { SiteType::MTeam => "default_mteam", _ => "default_nexusphp" })))
}
pub fn pigeon_path(theme: &str) -> PathBuf {
    let name = match theme { "moon" => "moon.png", "blue" => "sky.png", _ => "light.png" };
    assets_dir().join("pigeon").join(name)
}

static TEMPLATES: OnceLock<HashMap<String, Value>> = OnceLock::new();
pub fn templates() -> &'static HashMap<String, Value> {
    TEMPLATES.get_or_init(|| {
        let txt = std::fs::read_to_string(assets_dir().join("site_configs.json")).unwrap_or_else(|_| r#"{"defaultTemplates":{}}"#.into());
        let v: Value = serde_json::from_str(&txt).unwrap_or(Value::Null);
        let mut m = HashMap::new();
        if let Some(o) = v.get("defaultTemplates").and_then(|t| t.as_object()) {
            for (k, val) in o { m.insert(k.clone(), val.clone()); }
        }
        m
    })
}
pub fn template_for(site_type: &str) -> Option<&'static Value> { templates().get(site_type) }

fn s(v: &Value, k: &str) -> String { v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string() }
fn b(v: &Value, k: &str) -> Option<bool> { v.get(k).and_then(|x| x.as_bool()) }
fn map_str(v: Option<&Value>) -> HashMap<String, String> {
    v.and_then(|x| x.as_object()).map(|o| o.iter().map(|(k, val)| (k.clone(), val.as_str().map(|s| s.to_string()).unwrap_or_else(|| val.to_string()))).collect()).unwrap_or_default()
}
fn parse_cats(v: Option<&Value>) -> Vec<SearchCategoryConfig> {
    v.and_then(|x| x.as_array()).map(|arr| arr.iter().filter_map(|c| {
        let id = c.get("id").map(|x| x.as_str().map(|s| s.to_string()).unwrap_or_else(|| x.to_string())).unwrap_or_default();
        if id.is_empty() { return None; }
        let dn = s(c, "displayName"); let dn = if dn.is_empty() { s(c, "name") } else { dn };
        let params = c.get("parameters").map(|x| if let Some(st) = x.as_str() { st.to_string() } else { x.to_string() }).unwrap_or_default();
        Some(SearchCategoryConfig { id, display_name: if dn.is_empty() { String::new() } else { dn }, parameters: params })
    }).collect()).unwrap_or_default()
}

/// 解析单个预设站点 JSON（assets/sites/<id>.json）
pub fn preset_from_json(d: &Value) -> Option<SiteConfig> {
    let id = s(d, "id");
    if id.is_empty() { return None; }
    let site_type_s = { let t = s(d, "siteType"); if t.is_empty() { "NexusPHPWeb".into() } else { t } };
    let site_type = SiteType::from_str(&site_type_s);
    let tpl = template_for(site_type.as_str());
    let base_url = { let u = s(d, "primaryUrl"); if u.is_empty() { d.get("baseUrls").and_then(|x| x.as_array()).and_then(|a| a.first()).and_then(|x| x.as_str()).unwrap_or("").to_string() } else { u } };
    let mut cats = parse_cats(d.get("searchCategories"));
    if cats.is_empty() { if let Some(t) = tpl { cats = parse_cats(t.get("searchCategories")); } }
    let f = d.get("features").cloned().unwrap_or(Value::Null);
    let tf = tpl.and_then(|t| t.get("features"));
    let fb = |k: &str, def: bool| b(&f, k).or_else(|| tf.and_then(|x| b(x, k))).unwrap_or(def);
    let features = FeatureFlags {
        support_member_profile: fb("userProfile", true), torrent_search: fb("torrentSearch", true), torrent_detail: fb("torrentDetail", true),
        download: fb("download", true), favorites: fb("favorites", false), category_search: fb("categorySearch", site_type == SiteType::NexusPHPWeb),
        advanced_search: fb("advancedSearch", false), native_detail: fb("nativeDetail", site_type == SiteType::NexusPHPWeb), download_history: fb("downloadHistory", false),
    };
    let mut discount = map_str(tpl.and_then(|t| t.get("discountMapping")));
    discount.extend(map_str(d.get("discountMapping")));
    let mut tag_map = map_str(tpl.and_then(|t| t.get("tagMapping")));
    tag_map.extend(map_str(d.get("tagMapping")));
    let info_finder = d.get("infoFinder").cloned().or_else(|| tpl.and_then(|t| t.get("infoFinder")).cloned());
    let request = d.get("request").cloned().or_else(|| tpl.and_then(|t| t.get("request")).cloned());
    let op = d.get("operationIntervalMs").and_then(|x| x.as_u64()).or_else(|| tpl.and_then(|t| t.get("operationIntervalMs")).and_then(|x| x.as_u64())).unwrap_or(500);
    Some(SiteConfig {
        id: id.clone(), name: { let n = s(d, "name"); if n.is_empty() { id.clone() } else { n } },
        base_url, api_key: String::new(), pass_key: String::new(), auth_key: String::new(), cookie: String::new(), user_id: String::new(),
        template_id: site_type.as_str().to_string(), site_type, is_active: true, search_categories: cats, features,
        site_color: s(d, "siteColor"), operation_interval_ms: op, info_finder, request, discount_mapping: discount, tag_mapping: tag_map,
        icon: s(d, "logo"), username: String::new(),
    })
}

pub fn load_presets() -> Vec<SiteConfig> {
    let dir = assets_dir();
    let manifest = std::fs::read_to_string(dir.join("sites_manifest.json")).unwrap_or_default();
    let v: Value = serde_json::from_str(&manifest).unwrap_or(Value::Null);
    let mut out = Vec::new();
    let mut files: Vec<String> = v.get("sites").and_then(|x| x.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(|s| s.to_string())).collect()).unwrap_or_default();
    if files.is_empty() {
        if let Ok(rd) = std::fs::read_dir(dir.join("sites")) {
            for e in rd.flatten() { if let Some(n) = e.file_name().to_str() { if n.ends_with(".json") { files.push(n.to_string()); } } }
        }
        files.sort();
    }
    for f in files {
        if let Ok(txt) = std::fs::read_to_string(dir.join("sites").join(&f)) {
            if let Ok(j) = serde_json::from_str::<Value>(&txt) { if let Some(c) = preset_from_json(&j) { out.push(c); } }
        }
    }
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    out
}

/// 从 Cookie Cloud 得到的 Cookie 字符串中提取 uid / passkey / authkey 等（用于 NexusPHPWeb / Gazelle）
pub fn parse_cookie_kv(cookie: &str) -> HashMap<String, String> {
    let mut m = HashMap::new();
    for part in cookie.split(|c| c == ';' || c == '\n') {
        let p = part.trim();
        if let Some(eq) = p.find('=') { m.insert(p[..eq].trim().to_string(), p[eq + 1..].trim().to_string()); }
    }
    m
}

/// 生成带凭据的下载链接（NexusPHP API 的 JWT downhash 在 adapters 中单独实现）
pub fn build_download_url(cfg: &SiteConfig, torrent_id: &str, pass_key: &str, user_id: &str) -> String {
    let base = cfg.base();
    match cfg.site_type {
        SiteType::NexusPHPWeb => {
            if !pass_key.is_empty() {
                format!("{}/download.php?id={}&passkey={}", base, torrent_id, pass_key)
            } else if let Some(pk) = parse_cookie_kv(cfg.cred()).get("passkey") { format!("{}/download.php?id={}&passkey={}", base, torrent_id, pk) } else { format!("{}/download.php?id={}", base, torrent_id) }
        }
        SiteType::Gazelle => {
            let kv = parse_cookie_kv(cfg.cred());
            let ak = if !cfg.auth_key.is_empty() { cfg.auth_key.clone() } else { kv.get("authkey").cloned().unwrap_or_default() };
            let pk = if !pass_key.is_empty() { pass_key.to_string() } else if !cfg.pass_key.is_empty() { cfg.pass_key.clone() } else { kv.get("passkey").or_else(|| kv.get("torrent_pass")).cloned().unwrap_or_default() };
            let mut u = format!("{}/torrents.php?action=download&id={}", base, torrent_id);
            if !ak.is_empty() { u.push_str(&format!("&authkey={}", ak)); }
            if !pk.is_empty() { u.push_str(&format!("&torrent_pass={}", pk)); }
            u
        }
        _ => {
            let pk = if !pass_key.is_empty() { pass_key.to_string() } else if !cfg.pass_key.is_empty() { cfg.pass_key.clone() } else { parse_cookie_kv(cfg.cred()).get("passkey").cloned().unwrap_or_default() };
            let uid = if !user_id.is_empty() { user_id.to_string() } else { cfg.user_id.clone() };
            let mut u = format!("{}/download.php?id={}", base, torrent_id);
            if !pk.is_empty() { u.push_str(&format!("&passkey={}", pk)); }
            if !uid.is_empty() { u.push_str(&format!("&uid={}", uid)); }
            u
        }
    }
}

/// 把上游“中文/英文单位文本”转换为字节数（upload/download/seed）
pub fn parse_size_value(v: &Value) -> i64 {
    match v { Value::Number(n) => n.as_i64().or_else(|| n.as_f64().map(|f| f as i64)).unwrap_or(0), Value::String(s) => parse_size(s), _ => 0 }
}
pub fn parse_f64_value(v: &Value) -> f64 {
    match v { Value::Number(n) => n.as_f64().unwrap_or(0.0), Value::String(s) => s.trim().parse().unwrap_or(0.0), _ => 0.0 }
}