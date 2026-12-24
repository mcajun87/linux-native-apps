//! Cookie Cloud 同步：对应上游 lib/services/network/cookie_cloud_service.dart
use crate::pt::adapters::client_for;
use crate::pt::model::*;
use crate::pt::sites;
use aes::cipher::{block_padding::Pkcs7, BlockDecryptMut, KeyIvInit};
use base64::Engine;
use md5::{Digest, Md5};
use serde_json::{json, Value};
use std::collections::HashMap;

fn md5_bytes(data: &[u8]) -> [u8; 16] { let d = Md5::digest(data); let mut o = [0u8; 16]; o.copy_from_slice(&d); o }

/// EVP_BytesToKey（MD5 迭代）
pub fn derive_openssl_key_iv(password: &[u8], salt: &[u8]) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new(); let mut prev: Vec<u8> = Vec::new();
    while out.len() < 48 { let mut data = prev.clone(); data.extend_from_slice(password); data.extend_from_slice(salt); let dg = md5_bytes(&data); out.extend_from_slice(&dg); prev = dg.to_vec(); }
    out.truncate(48); out
}

pub fn decrypt_payload(encrypted_text: &str, uuid: &str, password: &str) -> Result<String, String> {
    let seed_full = format!("{:x}", Md5::digest(format!("{}-{}", uuid, password).as_bytes()));
    let key_seed = &seed_full[..16];
    let enc = encrypted_text.trim();
    let bytes = base64::engine::general_purpose::STANDARD.decode(enc).or_else(|_| base64::engine::general_purpose::STANDARD_NO_PAD.decode(enc)).map_err(|e| format!("Cookie Cloud 密文不是有效 Base64: {e}"))?;
    if bytes.len() > 16 && &bytes[..8] == b"Salted__" {
        let salt = &bytes[8..16]; let ct = &bytes[16..];
        let keyiv = derive_openssl_key_iv(key_seed.as_bytes(), salt);
        if let Ok(d) = cbc::Decryptor::<aes::Aes256>::new_from_slices(&keyiv[..32], &keyiv[32..48]) {
            let mut buf = ct.to_vec();
            if let Ok(sl) = d.decrypt_padded_mut::<Pkcs7>(&mut buf) { if let Ok(s) = String::from_utf8(sl.to_vec()) { return Ok(s); } }
        }
    }
    let fixed = md5_bytes(key_seed.as_bytes());
    let zero_iv = [0u8; 16];
    let d = cbc::Decryptor::<aes::Aes128>::new_from_slices(&fixed, &zero_iv).map_err(|e| format!("AES 初始化失败: {e}"))?;
    let mut buf = bytes.clone();
    let pt = d.decrypt_padded_mut::<Pkcs7>(&mut buf).map_err(|e| format!("Cookie Cloud 解密失败: {e}"))?.to_vec();
    String::from_utf8(pt).map_err(|e| format!("Cookie Cloud 明文不是 UTF-8: {e}"))
}

fn normalize_domain(d: &str) -> String {
    let mut s = d.trim().to_lowercase();
    while s.starts_with('.') { s = s[1..].to_string(); }
    s.trim_end_matches('.').to_string()
}
fn cookie_value_to_string(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.trim().to_string()),
        Value::Array(arr) => {
            let mut parts = Vec::new();
            for item in arr {
                if let Some(s) = item.as_str() { if s.contains('=') { parts.push(s.split(';').next().unwrap_or("").trim().to_string()); } }
                else if let Some(o) = item.as_object() { if let (Some(n), Some(val)) = (o.get("name").map(|x| x.as_str().unwrap_or("")), o.get("value").map(|x| x.as_str().unwrap_or(""))) { parts.push(format!("{}={}", n, val)); } }
            }
            if parts.is_empty() { None } else { Some(parts.join("; ")) }
        }
        Value::Object(o) => o.get("cookieString").or_else(|| o.get("cookie")).and_then(|x| x.as_str()).map(|s| s.trim().to_string()),
        _ => None,
    }
}
fn collect_cookies(v: &Value, out: &mut HashMap<String, String>) -> bool {
    match v {
        Value::Object(o) => {
            for (k, val) in o {
                let host = normalize_domain(k);
                if let Some(c) = cookie_value_to_string(val) { if !host.is_empty() && !c.is_empty() { out.insert(host, c); } else { collect_cookies(val, out); } }
                else { collect_cookies(val, out); }
            }
        }
        Value::Array(a) => { for it in a { collect_cookies(it, out); } }
        _ => {}
    }
    !out.is_empty()
}
pub fn extract_cookies_by_host(json: &Value) -> HashMap<String, String> {
    let mut out = HashMap::new();
    for cand in [json.get("cookie_data"), json.get("cookies"), json.get("data"), Some(json)] {
        if let Some(c) = cand { if collect_cookies(c, &mut out) && !out.is_empty() { break; } }
    }
    out
}
fn extract_encrypted_text(body: &Value) -> Option<String> {
    for k in ["encrypted", "encrypted_data", "cookie_data", "data", "payload"] {
        if let Some(s) = body.get(k).and_then(|x| x.as_str()) { if !s.trim().is_empty() { return Some(s.trim().to_string()); } }
    }
    if let Some(nested) = body.get("data").filter(|x| x.is_object()) { return extract_encrypted_text(nested); }
    None
}

pub fn fetch_remote(prefs: &Prefs, cfg: &CookieCloudConfig) -> Result<HashMap<String, String>, String> {
    if !cfg.is_configured() { return Err("Cookie Cloud 配置不完整（需要服务器地址与 UUID）".into()); }
    let c = client_for(prefs, false)?;
    let base = cfg.url.trim().trim_end_matches('/');
    let uuid = cfg.uuid.trim();
    let url = format!("{}/get/{}", base, percent_encoding::utf8_percent_encode(uuid, percent_encoding::NON_ALPHANUMERIC));
    let r = c.post(&url).json(&json!({"password": cfg.password})).send().map_err(|e| format!("请求 Cookie Cloud 失败: {e}"))?;
    if !r.status().is_success() { return Err(format!("Cookie Cloud 返回 HTTP {}", r.status().as_u16())); }
    let body: Value = r.json().map_err(|e| format!("Cookie Cloud 响应不是 JSON: {e}"))?;
    if let Some(enc) = extract_encrypted_text(&body) {
        let plain = decrypt_payload(&enc, uuid, &cfg.password)?;
        let decoded: Value = serde_json::from_str(&plain).map_err(|e| format!("Cookie Cloud 明文不是 JSON: {e}"))?;
        return Ok(extract_cookies_by_host(&decoded));
    }
    Ok(extract_cookies_by_host(&body))
}

#[derive(Clone, Debug, PartialEq)]
pub enum CandidateKind { UpdateExisting, AddPreset, Unknown }
#[derive(Clone, Debug)]
pub struct SyncCandidate { pub kind: CandidateKind, pub site_id: String, pub site_name: String, pub host: String, pub cookie: String, pub base_url: String }
#[derive(Clone, Debug, Default)]
pub struct SyncPlan { pub candidates: Vec<SyncCandidate>, pub cookies: HashMap<String, String> }
impl SyncPlan {
    pub fn count(&self, k: &CandidateKind) -> usize { self.candidates.iter().filter(|c| &c.kind == k).count() }
}

fn domain_covers(domain: &str, host: &str) -> bool { host == domain || host.ends_with(&format!(".{}", domain)) }
fn priority(domain: &str, host: &str) -> usize { if domain == host { 1000 } else { domain.len() } }
fn cookie_for(host: &str, cookies: &HashMap<String, String>) -> Option<(String, String)> {
    let mut best: Option<(usize, String, String)> = None;
    for (d, c) in cookies { if domain_covers(d, host) { let p = priority(d, host); if best.as_ref().map(|b| p > b.0).unwrap_or(true) { best = Some((p, d.clone(), c.clone())); } } }
    best.map(|(_, d, c)| (d, c))
}
fn site_host(cfg: &SiteConfig) -> String { normalize_domain(&cfg.host()) }

pub fn build_plan(state: &AppState, cookies: &HashMap<String, String>, presets: &[SiteConfig]) -> SyncPlan {
    let mut plan = SyncPlan { candidates: vec![], cookies: cookies.clone() };
    let mut known_domains: Vec<String> = Vec::new();
    for s in &state.sites {
        let h = site_host(s); if h.is_empty() { continue; }
        known_domains.push(h.clone());
        if let Some((d, c)) = cookie_for(&h, cookies) { known_domains.push(d.clone()); plan.candidates.push(SyncCandidate { kind: CandidateKind::UpdateExisting, site_id: s.id.clone(), site_name: s.name.clone(), host: d, cookie: c, base_url: s.base_url.clone() }); }
    }
    for p in presets {
        let h = site_host(p); if h.is_empty() { continue; }
        if state.sites.iter().any(|s| site_host(s) == h) { continue; }
        if let Some((d, c)) = cookie_for(&h, cookies) { known_domains.push(d.clone()); plan.candidates.push(SyncCandidate { kind: CandidateKind::AddPreset, site_id: p.id.clone(), site_name: p.name.clone(), host: d, cookie: c, base_url: p.base_url.clone() }); }
    }
    let mut unknown: Vec<SyncCandidate> = Vec::new();
    for (d, c) in cookies {
        if c.trim().is_empty() { continue; }
        let dom = normalize_domain(d);
        if known_domains.iter().any(|k| domain_covers(&dom, k) || domain_covers(k, &dom)) { continue; }
        unknown.push(SyncCandidate { kind: CandidateKind::Unknown, site_id: String::new(), site_name: dom.clone(), host: dom.clone(), cookie: c.clone(), base_url: format!("https://{}/", dom) });
    }
    unknown.sort_by(|a, b| a.host.cmp(&b.host));
    plan.candidates.extend(unknown);
    plan
}

/// 应用同步计划：更新已有站点 Cookie（并刷新 uid/passkey/authkey），按预设新增站点
pub fn apply_plan(state: &mut AppState, plan: &SyncPlan) -> (usize, usize) {
    let mut updated = 0usize; let mut added = 0usize;
    for c in &plan.candidates {
        match c.kind {
            CandidateKind::UpdateExisting => {
                if let Some(s) = state.sites.iter_mut().find(|s| s.id == c.site_id) {
                    s.cookie = c.cookie.clone();
                    let kv = sites::parse_cookie_kv(&c.cookie);
                    if let Some(uid) = kv.get("uid").or_else(|| kv.get("cw_uid")) { if s.user_id.is_empty() || matches!(s.site_type, SiteType::NexusPHPWeb | SiteType::Gazelle) { s.user_id = uid.clone(); } }
                    if let Some(pk) = kv.get("passkey").or_else(|| kv.get("torrent_pass")) { if matches!(s.site_type, SiteType::NexusPHPWeb | SiteType::Gazelle | SiteType::NexusPHP) { s.pass_key = pk.clone(); } }
                    if let Some(ak) = kv.get("authkey") { s.auth_key = ak.clone(); }
                    if matches!(s.site_type, SiteType::NexusPHP | SiteType::RousiPro | SiteType::Unit3D | SiteType::MTeam | SiteType::PigGo) && !s.api_key.is_empty() && s.cookie.is_empty() { /* keep api key */ }
                    updated += 1;
                }
            }
            CandidateKind::AddPreset => {
                if state.sites.iter().any(|s| s.id == c.site_id) { if let Some(s) = state.sites.iter_mut().find(|s| s.id == c.site_id) { s.cookie = c.cookie.clone(); updated += 1; } continue; }
                let presets = sites::load_presets();
                if let Some(mut p) = presets.into_iter().find(|p| p.id == c.site_id) {
                    p.base_url = c.base_url.clone(); p.cookie = c.cookie.clone();
                    let kv = sites::parse_cookie_kv(&c.cookie);
                    if let Some(uid) = kv.get("uid").or_else(|| kv.get("cw_uid")) { p.user_id = uid.clone(); }
                    if let Some(pk) = kv.get("passkey").or_else(|| kv.get("torrent_pass")) { p.pass_key = pk.clone(); }
                    if let Some(ak) = kv.get("authkey") { p.auth_key = ak.clone(); }
                    state.sites.push(p); added += 1;
                }
            }
            CandidateKind::Unknown => {}
        }
    }
    if state.active_site_id.is_empty() || !state.sites.iter().any(|s| s.id == state.active_site_id) { state.active_site_id = state.sites.first().map(|s| s.id.clone()).unwrap_or_default(); }
    (updated, added)
}

pub fn format_summary(plan: &SyncPlan, updated: usize, added: usize) -> String { format!("更新 {} 个站点，新增 {} 个站点（候选：可更新 {} / 可新增 {} / 未知 {}）", updated, added, plan.count(&CandidateKind::UpdateExisting), plan.count(&CandidateKind::AddPreset), plan.count(&CandidateKind::Unknown)) }