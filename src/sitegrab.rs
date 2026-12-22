//! 站点抓取 / 通配符批量下载（并入自 lensing-native）：BFS 抓取 HTML 同站链接，按扩展名过滤资源并镜像保存。
use crate::engine;
use crate::model::Settings;
use regex::Regex;
use std::collections::{HashSet, VecDeque};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

#[derive(Clone, Debug)]
pub struct GrabOptions {
    pub url: String,
    pub depth: i32,
    pub accept: String,
    pub save_dir: String,
    pub max_files: usize,
}

#[derive(Clone, Debug, Default)]
pub struct GrabSummary { pub pages: usize, pub files: usize, pub skipped: usize, pub failed: usize, pub bytes: u64 }

const HTML_EXTS: [&str; 8] = ["html", "htm", "shtml", "xhtml", "php", "asp", "aspx", "jsp"];
const DEFAULT_EXTS: [&str; 20] = ["zip", "7z", "rar", "tar", "gz", "xz", "iso", "apk", "deb", "rpm", "bin", "pdf", "epub", "mp4", "mkv", "mp3", "flac", "png", "jpg", "webp"];

fn ext_of(url: &url::Url) -> String {
    let path = url.path();
    let last = path.rsplit('/').next().unwrap_or("");
    last.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default()
}
fn is_html_url(url: &url::Url) -> bool {
    let e = ext_of(url);
    e.is_empty() || HTML_EXTS.contains(&e.as_str())
}

fn local_path_for(root: &Path, url: &url::Url) -> PathBuf {
    let mut p = root.to_path_buf();
    for seg in url.path().split('/') {
        if seg.is_empty() { continue; }
        let clean: String = seg.chars().map(|c| if c.is_control() || c == '\\' || c == ':' || c == '*' || c == '?' || c == '"' || c == '<' || c == '>' || c == '|' { '_' } else { c }).collect();
        if clean == "." || clean == ".." || clean.is_empty() { continue; }
        p.push(clean);
    }
    if url.path().ends_with('/') { p.push("index.html"); }
    p
}

/// 同步执行站点抓取；`log` 回调用于 UI/CLI 输出进度。返回摘要。
pub fn run_grab(opts: &GrabOptions, settings: &Settings, mut log: impl FnMut(String)) -> Result<GrabSummary, String> {
    let start = url::Url::parse(opts.url.trim()).map_err(|e| format!("URL 无效: {e}"))?;
    if !matches!(start.scheme(), "http" | "https") { return Err("站点抓取仅支持 http/https 链接".into()); }
    let client = engine::build_client(settings, &settings.default_user_agent)?;
    let timeout = Duration::from_secs(settings.receive_timeout_secs.clamp(10, 120));
    let start_host = start.host_str().unwrap_or("").to_string();
    let save_base = if opts.save_dir.trim().is_empty() { format!("{}/grab", settings.default_save_dir) } else { opts.save_dir.trim().to_string() };
    let root = Path::new(&save_base).join(format!("{}_{}", start_host.replace(['.', ':'], "_"), start.port().unwrap_or(if start.scheme() == "https" { 443 } else { 80 })));
    std::fs::create_dir_all(&root).map_err(|e| format!("无法创建保存目录 {}: {e}", root.display()))?;
    let accept: Vec<String> = if opts.accept.trim().is_empty() { DEFAULT_EXTS.iter().map(|s| s.to_string()).collect() }
        else { opts.accept.split(',').map(|s| s.trim().trim_start_matches('.').to_ascii_lowercase()).filter(|s| !s.is_empty()).collect() };
    let re = Regex::new(r#"(?i)(?:href|src)\s*=\s*["']([^"'#]+)["']"#).unwrap();
    let max_depth = opts.depth.clamp(0, 8);
    let max_files = opts.max_files.clamp(1, 2000);
    let mut summary = GrabSummary::default();
    let mut visited_pages: HashSet<String> = HashSet::new();
    let mut seen_files: HashSet<String> = HashSet::new();
    let mut queue: VecDeque<(url::Url, i32)> = VecDeque::new();
    queue.push_back((start.clone(), 0));
    log(format!("站点抓取开始：{}（深度 {}，扩展名过滤：{}）", start, max_depth, accept.join(",")));

    // 初始链接直接指向资源文件时，作为文件处理
    if !is_html_url(&start) {
        if accept.contains(&ext_of(&start)) { seen_files.insert(start.to_string()); }
        queue.clear();
    }

    let mut pages_fetched = 0usize;
    while let Some((url, depth)) = queue.pop_front() {
        let key = { let mut u = url.clone(); u.set_fragment(None); u.to_string() };
        if !visited_pages.insert(key.clone()) { continue; }
        if pages_fetched >= 60 { log("已达到最大页面数 60，停止继续抓取页面".into()); break; }
        pages_fetched += 1;
        log(format!("页面 [深度 {}] GET {}", depth, key));
        let resp = match client.get(&key).timeout(timeout).send() { Ok(r) => r, Err(e) => { summary.failed += 1; log(format!("  失败：{e}")); continue; } };
        if !resp.status().is_success() { summary.failed += 1; log(format!("  失败：HTTP {}", resp.status().as_u16())); continue; }
        let ct = resp.headers().get(reqwest::header::CONTENT_TYPE).and_then(|v| v.to_str().ok()).unwrap_or("").to_ascii_lowercase();
        let final_u = resp.url().clone();
        let is_html = ct.contains("html") || ct.contains("xml") || is_html_url(&final_u) && opt_is_page(&key, &accept);
        if !is_html {
            if accept.contains(&ext_of(&final_u)) { seen_files.insert(final_u.to_string()); }
            continue;
        }
        let body = match resp.text() { Ok(t) => t, Err(e) => { log(format!("  读取失败：{e}")); summary.failed += 1; continue; } };
        summary.pages += 1;
        for cap in re.captures_iter(&body) {
            let raw = cap.get(1).map(|m| m.as_str()).unwrap_or("").trim();
            if raw.is_empty() || raw.to_ascii_lowercase().starts_with("javascript:") || raw.to_ascii_lowercase().starts_with("mailto:") || raw.starts_with("data:") { continue; }
            let Ok(mut child) = final_u.join(raw) else { continue; };
            if !matches!(child.scheme(), "http" | "https") || child.host_str() != Some(start_host.as_str()) { continue; }
            child.set_fragment(None);
            let ext = ext_of(&child);
            if is_html_url(&child) {
                if depth + 1 <= max_depth && !visited_pages.contains(child.as_str()) { queue.push_back((child, depth + 1)); }
            } else if accept.contains(&ext) {
                seen_files.insert(child.to_string());
                if seen_files.len() >= max_files { log(format!("已达到最大文件数 {max_files}")); break; }
            }
        }
        if seen_files.len() >= max_files { break; }
    }

    for file_url in seen_files {
        if summary.files + summary.skipped + summary.failed >= max_files { break; }
        let Ok(u) = url::Url::parse(&file_url) else { continue; };
        let dest = local_path_for(&root, &u);
        if dest.is_file() && dest.metadata().map(|m| m.len() > 0).unwrap_or(false) {
            summary.skipped += 1; log(format!("跳过已存在：{}", dest.display())); continue;
        }
        if let Some(parent) = dest.parent() { let _ = std::fs::create_dir_all(parent); }
        log(format!("文件 GET {}", file_url));
        match client.get(&file_url).timeout(timeout).send() {
            Ok(mut resp) if resp.status().is_success() => {
                let tmp = dest.with_extension("part");
                let mut f = match std::fs::File::create(&tmp) { Ok(f) => f, Err(e) => { summary.failed += 1; log(format!("  写入失败：{e}")); continue; } };
                let mut buf = [0u8; 64 * 1024]; let mut n_total = 0u64; let mut err: Option<String> = None;
                loop {
                    match resp.read(&mut buf) {
                        Ok(0) => break,
                        Ok(n) => { if let Err(e) = f.write_all(&buf[..n]) { err = Some(e.to_string()); break; } n_total += n as u64; }
                        Err(e) => { err = Some(e.to_string()); break; }
                    }
                }
                drop(f);
                if let Some(e) = err { let _ = std::fs::remove_file(&tmp); summary.failed += 1; log(format!("  下载失败：{e}")); }
                else if std::fs::rename(&tmp, &dest).is_ok() {
                    summary.files += 1; summary.bytes += n_total;
                    log(format!("  已保存 {}（{} 字节）", dest.display(), n_total));
                } else { let _ = std::fs::remove_file(&tmp); summary.failed += 1; log("  保存失败".into()); }
            }
            Ok(r) => { summary.failed += 1; log(format!("  失败：HTTP {}", r.status().as_u16())); }
            Err(e) => { summary.failed += 1; log(format!("  失败：{e}")); }
        }
    }
    if summary.files == 0 && summary.pages == 0 && summary.failed == 0 { log("没有匹配到可下载的资源（检查深度或 --accept 扩展名过滤）".into()); }
    log(format!("站点抓取完成：页面 {} · 文件 {} · 跳过 {} · 失败 {} · 共 {} 字节", summary.pages, summary.files, summary.skipped, summary.failed, summary.bytes));
    Ok(summary)
}

fn opt_is_page(url: &str, accept: &[String]) -> bool {
    let e = url.rsplit('?').next().unwrap_or(url).rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    e.is_empty() || HTML_EXTS.contains(&e.as_str()) || !accept.contains(&e)
}
