//! 合并自 aniplay-native 与 hoshiminest-native 的追番增强能力：
//! - 规则化追番订阅（关键词 + 字幕组/分辨率过滤 + 已下过去重 + 批量自动下载）
//! - Nyaa 资源搜索（HTML 解析，支持磁力/种子）
//! - MKV 轨道工坊（ffprobe 识别 + ffmpeg -c copy 无损封装字幕/轨道）
use crate::model::*;
use crate::net;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::Command;

// ───────────────────────── 规则化追番订阅（AniPlay） ─────────────────────────
#[derive(Clone, Serialize, Deserialize, Default)]
pub struct SubRule {
    #[serde(default)] pub id: u64,
    #[serde(default)] pub name: String,
    #[serde(default)] pub keyword: String,
    #[serde(default)] pub subgroup: String,
    #[serde(default)] pub resolution: String,
    #[serde(default = "d_true")] pub enabled: bool,
    #[serde(default = "d_max")] pub max_per_check: u32,
    #[serde(default)] pub seen: Vec<String>,
    #[serde(default)] pub last_check: String,
    #[serde(default)] pub last_ts: i64,
    #[serde(default)] pub download_count: u32,
}
fn d_true() -> bool { true }
fn d_max() -> u32 { 2 }

pub fn subs_path() -> PathBuf { data_dir().join("subs.json") }
pub fn load_rules() -> Vec<SubRule> {
    std::fs::read_to_string(subs_path()).ok().and_then(|s| serde_json::from_str::<Vec<SubRule>>(&s).ok()).unwrap_or_default()
}
pub fn save_rules(rules: &[SubRule]) {
    let _ = std::fs::create_dir_all(data_dir());
    if let Ok(s) = serde_json::to_string_pretty(rules) { let _ = std::fs::write(subs_path(), s); }
}

fn rule_key(it: &RssItem) -> String {
    if !it.torrent.trim().is_empty() { it.torrent.clone() } else if !it.link.trim().is_empty() { it.link.clone() } else { it.title.clone() }
}

/// 按字幕组/分辨率过滤并去重；返回新出现的资源（按顺序取前 max_per_check 条）
pub fn check_rule(rule: &SubRule, settings: &Settings) -> Result<Vec<RssItem>, String> {
    let kw = rule.keyword.trim();
    if kw.is_empty() { return Err("关键词为空".into()); }
    let (items, _base) = net::mikan_feed(settings, Some(kw))?;
    let sub_want: Vec<String> = rule.subgroup.split(|c| c == ',' || c == '，' || c == '/').map(|s| s.trim().to_lowercase()).filter(|s| !s.is_empty()).collect();
    let res_want = rule.resolution.trim().to_lowercase();
    let mut out = Vec::new();
    for it in items {
        let key = rule_key(&it);
        if rule.seen.contains(&key) { continue; }
        if !sub_want.is_empty() {
            let hay = format!("{} {} {}", it.group_name, it.author, it.title).to_lowercase();
            if !sub_want.iter().any(|w| hay.contains(w)) { continue; }
        }
        if !res_want.is_empty() {
            let hay = format!("{} {}", it.resolution, it.title).to_lowercase();
            if !hay.contains(&res_want) { continue; }
        }
        out.push(it);
        if out.len() as u32 >= rule.max_per_check.max(1).min(10) { break; }
    }
    Ok(out)
}

// ───────────────────────── Nyaa 搜索（HoshimiNest） ─────────────────────────
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct NyaaItem { pub name: String, pub magnet: String, pub size: String, pub date: String, pub seeders: i64, pub leechers: i64, pub completed: i64, pub link: String }

fn strip_tags(s: &str) -> String {
    let re = Regex::new(r"(?s)<[^>]*>").unwrap();
    let text = re.replace_all(s, " ");
    let text = text.replace("&amp;", "&").replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&#39;", "'").replace("&nbsp;", " ");
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}
fn attr(h: &str, name: &str) -> Option<String> {
    let re = Regex::new(&format!(r#"(?is)\b{}\s*=\s*["']([^"']*)["']"#, regex::escape(name))).ok()?;
    re.captures(h).map(|c| c[1].replace("&amp;", "&"))
}
fn quote(s: &str) -> String {
    let mut o = String::new();
    for b in s.as_bytes() { if b.is_ascii_alphanumeric() || matches!(*b, b'-' | b'_' | b'.' | b'~') { o.push(*b as char); } else { o.push_str(&format!("%{:02X}", b)); } }
    o
}
pub fn fetch_nyaa_html(q: &str) -> Result<String, String> {
    let base = std::env::var("HOSHIMI_NYAA_BASE").unwrap_or_else(|_| "https://nyaa.si".to_string());
    let url = format!("{base}/?q={}&c=1_2&f=0", quote(q));
    net::fetch_text(&url, 20, Some(&format!("{base}/")))
}
pub fn parse_nyaa_html(html: &str) -> Vec<NyaaItem> {
    let mut out = Vec::new();
    let tr_re = Regex::new(r"(?is)<tr[^>]*>(.*?)</tr>").unwrap();
    let td_re = Regex::new(r"(?is)<td[^>]*>(.*?)</td>").unwrap();
    for tr in tr_re.captures_iter(html) {
        let tds: Vec<&str> = td_re.captures_iter(&tr[1]).map(|c| c.get(1).unwrap().as_str()).collect();
        if tds.len() < 8 { continue; }
        let links = Regex::new(r"(?is)<a\s+([^>]*?)>(.*?)</a>").unwrap();
        let mut name = String::new(); let mut link = String::new();
        for c in links.captures_iter(tds[1]) {
            if let Some(href) = attr(&c[1], "href") {
                if href.contains("/view/") { name = strip_tags(&c[2]); link = href; break; }
            }
        }
        if name.is_empty() { name = strip_tags(tds[1]); }
        if link.starts_with('/') { link = format!("https://nyaa.si{link}"); }
        let mut magnet = String::new();
        for c in links.captures_iter(tds[2]) {
            if let Some(href) = attr(&c[1], "href") { if href.starts_with("magnet:") { magnet = href; break; } }
        }
        if magnet.is_empty() {
            if let Some(m) = Regex::new(r#"(?is)href=["'](magnet:[^"']+)["']"#).unwrap().captures(tds[2]) { magnet = m[1].replace("&amp;", "&"); }
        }
        if name.is_empty() { continue; }
        out.push(NyaaItem { name, magnet, size: strip_tags(tds[3]), date: strip_tags(tds[4]), seeders: strip_tags(tds[5]).parse().unwrap_or(0), leechers: strip_tags(tds[6]).parse().unwrap_or(0), completed: strip_tags(tds[7]).parse().unwrap_or(0), link });
    }
    out
}
pub fn nyaa_search(q: &str) -> Result<Vec<NyaaItem>, String> { Ok(parse_nyaa_html(&fetch_nyaa_html(q)?)) }

// ───────────────────────── 外部工具 / MKV 工坊（HoshimiNest） ─────────────────────────
pub fn find_in_path(name: &str) -> Option<PathBuf> {
    if let Ok(paths) = std::env::var("PATH") {
        for p in paths.split(':') { let f = PathBuf::from(p).join(name); if f.is_file() { return Some(f); } }
    }
    None
}
pub fn aria2_available() -> bool { find_in_path("aria2c").is_some() }

pub fn probe_tracks(path: &str) -> Result<String, String> {
    let p = Path::new(path);
    if !p.is_file() { return Err(format!("文件不存在：{path}")); }
    let exe = find_in_path("ffprobe").or_else(|| find_in_path("ffmpeg").map(|f| f.with_file_name("ffprobe"))).ok_or("未找到 ffprobe（请安装 ffmpeg）")?;
    let out = Command::new(exe).args(["-v", "error", "-show_entries", "stream=index,codec_type,codec_name,width,height,channels:stream_tags=language,title", "-of", "default=nw=1"]).arg(p).output().map_err(|e| format!("ffprobe 启动失败：{e}"))?;
    if !out.status.success() { return Err(String::from_utf8_lossy(&out.stderr).trim().to_string()); }
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    let mut lines: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut cur_id = String::new();
    for l in text.lines() {
        let val = l.split_once('=').map(|x| x.1.trim()).unwrap_or("");
        if l.starts_with("index=") {
            if !cur.trim().is_empty() { lines.push(cur.trim().to_string()); }
            cur.clear(); cur_id = val.to_string();
        } else if l.starts_with("codec_type=") {
            let cn = match val { "video" => "视频", "audio" => "音频", "subtitle" => "字幕", "data" => "数据", _ => val };
            cur.push_str(&format!("#{} {} ", cur_id, cn));
        } else if l.starts_with("codec_name=") { cur.push_str(&format!("[{}] ", val)); }
        else if l.starts_with("width=") { if val.parse::<u32>().is_ok() { cur.push_str(&format!("{val} ")); } }
        else if l.starts_with("height=") { if val.parse::<u32>().is_ok() { cur.push_str(&format!("x{val} ")); } }
        else if l.starts_with("channels=") { if val.parse::<u32>().is_ok() { cur.push_str(&format!("{val}ch ")); } }
        else if l.starts_with("TAG:language=") || l.starts_with("language=") { cur.push_str(&format!("lang={val} ")); }
        else if l.starts_with("TAG:title=") || l.starts_with("title=") { cur.push_str(&format!("\"{val}\" ")); }
    }
    if !cur.trim().is_empty() { lines.push(cur.trim().to_string()); }
    if lines.is_empty() { Ok("未识别到媒体轨道".into()) } else { Ok(lines.join("\n")) }
}

pub fn merge_mkv(a: &str, b: &str, out: &str) -> Result<String, String> {
    if !Path::new(a).is_file() { return Err(format!("A 版文件不存在：{a}")); }
    if !Path::new(b).is_file() { return Err(format!("B 版文件不存在：{b}")); }
    let exe = find_in_path("ffmpeg").ok_or("未找到 ffmpeg（请安装 ffmpeg 或 mkvtoolnix）")?;
    if let Some(parent) = Path::new(out).parent() { let _ = std::fs::create_dir_all(parent); }
    // 默认轨：第一条字幕设为默认；A 版保留视频/音频，B 版抽取字幕轨；-c copy 不重新编码
    let args = ["-y", "-hide_banner", "-loglevel", "error", "-i", a, "-i", b,
        "-map", "0:v?", "-map", "0:a?", "-map", "1:s?", "-c", "copy", "-disposition:s:0", "default", out];
    let res = Command::new(exe).args(args).output().map_err(|e| format!("ffmpeg 启动失败：{e}"))?;
    if res.status.success() {
        let size = std::fs::metadata(out).map(|m| m.len()).unwrap_or(0);
        Ok(format!("合并完成：{}（{}）", out, fmt_bytes(size)))
    } else {
        let err = String::from_utf8_lossy(&res.stderr);
        // B 版若是纯字幕（ass/srt），ffmpeg -c copy 不适用于文本字幕转 mkv 时回退为 ass 编码
        let ext = Path::new(b).extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
        if ["ass", "ssa", "srt", "vtt"].contains(&ext.as_str()) {
            let args2 = ["-y", "-hide_banner", "-loglevel", "error", "-i", a, "-i", b,
                "-map", "0:v?", "-map", "0:a?", "-map", "1:s?", "-c:v", "copy", "-c:a", "copy", "-c:s", "ass", out];
            let res2 = Command::new(if let Some(f) = find_in_path("ffmpeg") { f } else { PathBuf::from("ffmpeg") }).args(args2).output().map_err(|e| format!("ffmpeg 启动失败：{e}"))?;
            if res2.status.success() {
                let size = std::fs::metadata(out).map(|m| m.len()).unwrap_or(0);
                return Ok(format!("合并完成（字幕转 ASS 封装）：{}（{}）", out, fmt_bytes(size)));
            }
            return Err(format!("ffmpeg 合并失败：{}", String::from_utf8_lossy(&res2.stderr).trim()));
        }
        Err(format!("ffmpeg 合并失败：{}", err.trim()))
    }
}
