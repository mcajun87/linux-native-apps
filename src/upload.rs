//! 媒体上传与下载：对应源码 imageUpload.ts / geekaiAssets.ts / cloudreveUpload.ts 的原生实现
//! 支持 GeekAI CDN（MD5 秒传 → /api/cos/credential → COS SHA1 签名 PUT → /api/block 记录）、base64 内联、公网 URL
use crate::model::AppConfig;
use base64::Engine;
use hmac::{Hmac, Mac};
use md5::{Digest as Md5Digest, Md5};
use serde_json::Value;
use sha1::Sha1;
use std::io::Write;
use std::path::Path;
use std::time::Duration;
use ureq::ResponseExt;

type HmacSha1 = Hmac<Sha1>;
pub const GEEKAI_BUCKET: &str = "geekai-1317767639.cos.ap-shanghai.myqcloud.com";
pub const GEEKAI_SITE: &str = "https://geekai.co";
pub const GEEKAI_PREFIX: &str = "https://static.geekai.co";

pub fn agent(timeout: u64) -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(timeout)))
        .timeout_connect(Some(Duration::from_secs(10)))
        .http_status_as_error(false)
        .user_agent("Mozilla/5.0 (X11; Linux x86_64) AIVideoForge-Native/1.3.1")
        .build().into()
}

pub fn mime_of(path: &str) -> &'static str {
    let e = Path::new(path).extension().and_then(|s| s.to_str()).unwrap_or("").to_ascii_lowercase();
    match e.as_str() {
        "png" => "image/png", "gif" => "image/gif", "webp" => "image/webp", "jpg" | "jpeg" => "image/jpeg",
        "mp4" => "video/mp4", "webm" => "video/webm", "mov" => "video/quicktime", "m4v" => "video/x-m4v", "avi" => "video/x-msvideo",
        "mp3" => "audio/mpeg", "wav" => "audio/wav", "m4a" => "audio/mp4", "aac" => "audio/aac", "ogg" => "audio/ogg",
        _ => "application/octet-stream",
    }
}

pub fn data_url_for_file(path: &str, limit_mb: usize) -> Result<String, String> {
    let meta = std::fs::metadata(path).map_err(|e| format!("无法读取文件 {path}：{e}"))?;
    if meta.len() as usize > limit_mb * 1024 * 1024 { return Err(format!("文件超过 {limit_mb}MB 限制")); }
    let bytes = std::fs::read(path).map_err(|e| format!("读取文件失败：{e}"))?;
    Ok(format!("data:{};base64,{}", mime_of(path), base64::engine::general_purpose::STANDARD.encode(bytes)))
}

fn hex(bytes: &[u8]) -> String { bytes.iter().map(|b| format!("{b:02x}")).collect() }

fn hmac_sha1(key: &[u8], data: &[u8]) -> Vec<u8> {
    let mut mac = HmacSha1::new_from_slice(key).expect("hmac key");
    mac.update(data);
    mac.finalize().into_bytes().to_vec()
}
fn sha1_hex(data: &[u8]) -> String { let mut h = Sha1::new(); use sha1::Digest; h.update(data); hex(&h.finalize()) }

fn json_field<'a>(v: &'a Value, keys: &[&str]) -> Option<&'a Value> {
    let mut cur = v;
    for _ in 0..3 {
        if let Some(d) = cur.get("data") { if !d.is_null() { cur = d; continue; } }
        break;
    }
    for k in keys { if let Some(x) = cur.get(*k) { if !x.is_null() { return Some(x); } } }
    for k in keys { if let Some(x) = v.get(*k) { if !x.is_null() { return Some(x); } } }
    None
}

/// 上传本地文件到 GeekAI CDN，返回 https://static.geekai.co/... URL；ck 为空时返回明确错误
pub fn geekai_upload(path: &str, ck: &str, kind: &str) -> Result<String, String> {
    if ck.trim().is_empty() { return Err("图片上传方式为 GeekAI CDN，但尚未填写上传 Cookie(ck)".into()); }
    let bytes = std::fs::read(path).map_err(|e| format!("读取本地文件失败：{e}"))?;
    let size = bytes.len();
    let name = Path::new(path).file_name().and_then(|s| s.to_str()).unwrap_or("upload.bin").to_string();
    let ext = Path::new(path).extension().and_then(|s| s.to_str()).unwrap_or("bin").to_ascii_lowercase();
    let mime = mime_of(path);
    let mut h = Md5::new(); h.update(&bytes); let md5hex = hex(&h.finalize());
    let ag = agent(120);
    // 1) 秒传查询
    let check_url = format!("{GEEKAI_SITE}/api/block/{md5hex}");
    if let Ok(mut r) = ag.get(&check_url).header("Accept", "application/json").call() {
        if let Ok(t) = r.body_mut().read_to_string() {
            if let Ok(v) = serde_json::from_str::<Value>(&t) {
                let url = v.pointer("/data/url").and_then(|x| x.as_str()).or_else(|| v.get("url").and_then(|x| x.as_str())).map(|s| s.to_string());
                if let Some(u) = url {
                    let full = if u.starts_with("http") { u.clone() } else { format!("{GEEKAI_PREFIX}/{}", u.trim_start_matches('/')) };
                    if let Ok(mut head) = ag.head(&full).call() {
                        let ct = head.headers().get("content-type").and_then(|x| x.to_str().ok()).unwrap_or("").to_ascii_lowercase();
                        if head.status().is_success() && !ct.contains("text/html") { return Ok(u); }
                    }
                }
            }
        }
    }
    // 2) 获取 COS 临时凭据
    let cred_url = format!("{GEEKAI_SITE}/api/cos/credential");
    let mut resp = ag.get(&cred_url).header("Cookie", ck).header("Accept", "application/json").header("Referer", "https://geekai.co/").call().map_err(|e| format!("获取 COS 凭据失败：{e}"))?;
    let text = resp.body_mut().read_to_string().map_err(|e| format!("读取 COS 凭据失败：{e}"))?;
    if resp.status().as_u16() != 200 { return Err(format!("获取 COS 凭据失败（HTTP {}），请检查上传 Cookie(ck) 是否有效", resp.status().as_u16())); }
    let cv: Value = serde_json::from_str(&text).map_err(|_| "COS 凭据响应不是有效 JSON".to_string())?;
    let sid = json_field(&cv, &["secret_id", "secretId", "tmpSecretId"]).and_then(|x| x.as_str()).unwrap_or("").to_string();
    let skey = json_field(&cv, &["secret_key", "secretKey", "tmpSecretKey"]).and_then(|x| x.as_str()).unwrap_or("").to_string();
    let token = json_field(&cv, &["token", "sessionToken", "session_token"]).and_then(|x| x.as_str()).unwrap_or("").to_string();
    if sid.is_empty() || skey.is_empty() || token.is_empty() { return Err(format!("COS 凭据缺少字段：{}", text.chars().take(160).collect::<String>())); }
    // 3) COS PUT 签名上传
    let now = chrono::Utc::now();
    let dir = if kind == "image" { "image" } else { "file" };
    let seq = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let cos_key = format!("{dir}/{}/{}/{}_{}_{}.{ext}", now.format("%Y"), now.format("%m"), now.format("%d"), md5hex.chars().take(12).collect::<String>(), seq % 1_000_000_000);
    let start = now.timestamp() - 60; let end = now.timestamp() + 900;
    let key_time = format!("{start};{end}");
    let sign_key = hmac_sha1(skey.as_bytes(), key_time.as_bytes());
    let http_string = format!("put\n/{cos_key}\n\nhost={GEEKAI_BUCKET}\n");
    let string_to_sign = format!("sha1\n{key_time}\n{}\n", sha1_hex(http_string.as_bytes()));
    let signature = hex(&hmac_sha1(&sign_key, string_to_sign.as_bytes()));
    let auth = format!("q-sign-algorithm=sha1&q-ak={sid}&q-sign-time={key_time}&q-key-time={key_time}&q-header-list=host&q-url-param-list=&q-signature={signature}");
    let put_url = format!("https://{GEEKAI_BUCKET}/{cos_key}");
    let mut put = ag.put(&put_url).header("Authorization", &auth).header("Content-Type", mime).header("x-cos-security-token", &token).header("Referer", "https://geekai.co/");
    let mut pr = put.send(&bytes[..]).map_err(|e| format!("上传到 COS 失败：{e}"))?;
    let pst = pr.status().as_u16();
    if pst != 200 && pst != 204 {
        let t = pr.body_mut().read_to_string().unwrap_or_default();
        return Err(format!("上传到 COS 失败（HTTP {pst}）：{}", t.chars().take(160).collect::<String>()));
    }
    // 4) 登记资源
    let file_url = format!("{GEEKAI_PREFIX}/{cos_key}");
    let payload = serde_json::json!({"md5": md5hex, "name": name, "type": mime, "size": size, "url": file_url, "channel": if kind == "image" { "dati" } else { "chat" }});
    let mut rr = ag.post(&format!("{GEEKAI_SITE}/api/block")).header("Cookie", ck).header("Content-Type", "application/json").header("Referer", "https://geekai.co/").send(payload.to_string()).map_err(|e| format!("登记上传资源失败：{e}"))?;
    let rt = rr.body_mut().read_to_string().unwrap_or_default();
    if let Ok(v) = serde_json::from_str::<Value>(&rt) {
        if let Some(u) = json_field(&v, &["url"]).and_then(|x| x.as_str()) { return Ok(u.to_string()); }
    }
    // 即使登记响应异常，COS 对象已上传，回退返回对象 URL
    Ok(file_url)
}

/// 根据平台配置解析单个媒体项；本地文件按上传方式处理
pub fn resolve_media(item_src: &str, is_local: bool, cfg: &AppConfig, pid: &str, kind: &str) -> Result<String, String> {
    if !is_local { return Ok(item_src.to_string()); }
    let mode = cfg.resolved_upload_mode(pid);
    match mode.as_str() {
        "base64" => {
            if kind != "image" { return geekai_upload(item_src, &cfg.upload_ck, kind); }
            data_url_for_file(item_src, 15)
        }
        "url" => Err("当前图片上传方式为「仅使用公网 URL」，请粘贴可公开访问的 URL 而不是上传本地文件".into()),
        "cloudreve" => Err("Cloudreve 上传需在配置页填写 Cloudreve 服务端；本原生版已实现 GeekAI / base64 / URL 三种方式".into()),
        _ => geekai_upload(item_src, &cfg.upload_ck, kind),
    }
}

/// 下载视频文件（流式写盘，支持断点前清理；对应 electron download-file）
pub fn download_file(url: &str, save_path: &str, headers: &[(String, String)]) -> Result<String, String> {
    if let Some(parent) = Path::new(save_path).parent() { std::fs::create_dir_all(parent).map_err(|e| format!("创建下载目录失败：{e}"))?; }
    let ag = agent(600);
    let mut req = ag.get(url);
    for (k, v) in headers { req = req.header(k, v); }
    let mut resp = req.call().map_err(|e| format!("下载失败：{e}"))?;
    let st = resp.status().as_u16();
    if !(200..300).contains(&st) { return Err(format!("下载失败（HTTP {st}）")); }
    let mut f = std::fs::File::create(save_path).map_err(|e| format!("创建文件失败：{e}"))?;
    let mut rdr = resp.body_mut().as_reader();
    std::io::copy(&mut rdr, &mut f).map_err(|e| format!("写入文件失败：{e}"))?;
    let _ = f.flush();
    Ok(save_path.to_string())
}