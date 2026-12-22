//! 网络访问：ureq + 系统 TLS 栈（native-tls），含 GitHub API、镜像前缀与图片缓存。
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

pub const CATALOG_SOURCE: &str =
    "https://raw.githubusercontent.com/Setups-Works/getfoss/main/apps/web/data/catalog.json";
pub const DEFAULT_MIRROR: &str = "https://gh-proxy.com/";
pub const UA: &str = "JithubNative/0.5 (Linux; Rust+egui)";

pub fn agent(timeout_secs: u64) -> ureq::Agent {
    let connector = native_tls::TlsConnector::builder().build().expect("native-tls init");
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(15))
        .timeout_read(Duration::from_secs(timeout_secs))
        .user_agent(UA)
        .tls_connector(Arc::new(connector))
        .build()
}

/// 拼接镜像地址：前缀（保证以 / 结尾）+ 原始 URL
pub fn mirror_url(prefix: &str, url: &str) -> String {
    let p = prefix.trim();
    if p.is_empty() {
        return url.to_string();
    }
    if p.ends_with('/') {
        format!("{p}{url}")
    } else {
        format!("{p}/{url}")
    }
}

pub fn is_github_url(url: &str) -> bool {
    url.starts_with("https://github.com/") || url.starts_with("https://raw.githubusercontent.com/") || url.starts_with("https://objects.githubusercontent.com/")
}

fn read_body(resp: ureq::Response, max: u64) -> Result<Vec<u8>, String> {
    let mut buf = Vec::new();
    let mut r = resp.into_reader().take(max + 1);
    r.read_to_end(&mut buf).map_err(|e| format!("读取响应失败：{e}"))?;
    if buf.len() as u64 > max {
        return Err("响应超过大小限制".into());
    }
    Ok(buf)
}

/// GET 文本，支持自定义请求头。失败返回中文错误。
pub fn get_string(url: &str, headers: &[(&str, &str)], timeout_secs: u64) -> Result<String, String> {
    let a = agent(timeout_secs);
    let mut req = a.get(url);
    for (k, v) in headers {
        req = req.set(k, v);
    }
    match req.call() {
        Ok(resp) => {
            let bytes = read_body(resp, 16 * 1024 * 1024)?;
            Ok(String::from_utf8_lossy(&bytes).into_owned())
        }
        Err(ureq::Error::Status(code, _)) => Err(format!("HTTP {code}")),
        Err(e) => Err(format!("连接失败：{e}")),
    }
}

pub fn get_bytes(url: &str, headers: &[(&str, &str)], timeout_secs: u64) -> Result<Vec<u8>, String> {
    let a = agent(timeout_secs);
    let mut req = a.get(url);
    for (k, v) in headers {
        req = req.set(k, v);
    }
    match req.call() {
        Ok(resp) => read_body(resp, 32 * 1024 * 1024),
        Err(ureq::Error::Status(code, _)) => Err(format!("HTTP {code}")),
        Err(e) => Err(format!("连接失败：{e}")),
    }
}

/// POST JSON 并返回响应文本
pub fn post_json(url: &str, headers: &[(&str, &str)], body: &str, timeout_secs: u64) -> Result<String, String> {
    let a = agent(timeout_secs);
    let mut req = a.post(url);
    for (k, v) in headers {
        req = req.set(k, v);
    }
    match req.send_string(body) {
        Ok(resp) => {
            let bytes = read_body(resp, 8 * 1024 * 1024)?;
            Ok(String::from_utf8_lossy(&bytes).into_owned())
        }
        Err(ureq::Error::Status(code, resp)) => {
            let txt = resp.into_string().unwrap_or_default();
            let short: String = txt.chars().take(160).collect();
            Err(format!("HTTP {code} {short}"))
        }
        Err(e) => Err(format!("连接失败：{e}")),
    }
}

fn hash_name(url: &str) -> String {
    let mut h = DefaultHasher::new();
    url.hash(&mut h);
    format!("{:016x}", h.finish())
}

pub fn image_cache_path(cache_dir: &Path, url: &str) -> PathBuf {
    cache_dir.join("img").join(format!("{}.img", hash_name(url)))
}

/// 拉取图片字节（磁盘缓存优先；支持镜像回退）
pub fn fetch_image(cache_dir: &Path, url: &str, mirror: Option<&str>) -> Result<Vec<u8>, String> {
    let path = image_cache_path(cache_dir, url);
    if let Ok(b) = std::fs::read(&path) {
        if !b.is_empty() {
            return Ok(b);
        }
    }
    let mut last = String::new();
    let mut urls = vec![url.to_string()];
    if let Some(m) = mirror {
        if is_github_url(url) && !m.trim().is_empty() {
            urls.push(mirror_url(m, url));
        }
    }
    for u in urls {
        match get_bytes(&u, &[], 40) {
            Ok(b) if !b.is_empty() => {
                if let Some(dir) = path.parent() {
                    let _ = std::fs::create_dir_all(dir);
                }
                let _ = std::fs::write(&path, &b);
                return Ok(b);
            }
            Ok(_) => last = "空响应".into(),
            Err(e) => last = e,
        }
    }
    Err(last)
}

/// 在文件末尾追加写入一段字节（供断点续传使用）
pub fn append_file(path: &Path, data: &[u8]) -> std::io::Result<()> {
    let mut f = std::fs::OpenOptions::new().create(true).append(true).open(path)?;
    f.write_all(data)
}

pub fn open_external(url: &str) {
    let _ = std::process::Command::new("xdg-open").arg(url).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn();
}

pub fn open_path(path: &str) {
    open_external(path);
}