//! yt-dlp 视频引擎 + m3u8dl:// 协议解析（并入自 htdlp-native，兼容 QW Ghost/XDM 引擎入口）
use crate::events::BgEvent;
use crate::model::*;
use regex::Regex;
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::sync::mpsc;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

#[derive(Clone, Debug, Default)]
pub struct ProtocolTask {
    pub url: String,
    pub save_name: String,
    pub save_dir: String,
    pub headers: BTreeMap<String, String>,
}

fn percent_decode(s: &str) -> Option<String> {
    let b = s.as_bytes(); let mut out = Vec::with_capacity(b.len()); let mut i = 0;
    let hex = |c: u8| -> Option<u8> { match c { b'0'..=b'9' => Some(c - b'0'), b'a'..=b'f' => Some(c - b'a' + 10), b'A'..=b'F' => Some(c - b'A' + 10), _ => None } };
    while i < b.len() {
        if b[i] == b'%' { if i + 2 >= b.len() { return None; } out.push((hex(b[i + 1])? << 4) | hex(b[i + 2])?); i += 3; }
        else { out.push(b[i]); i += 1; }
    }
    String::from_utf8(out).ok()
}

/// 只解码协议信封，保留 URL 内部的 %xx 编码（对齐 htdlp-native protocol.ts）
pub fn decode_args_preserving_url(args: &str) -> String {
    let Some(re_http) = Regex::new(r"(?i)https?://").ok() else { return args.to_string(); };
    if let Some(m) = re_http.find(args) {
        let start = m.start();
        let rest = &args[start..];
        let before = &args[..start];
        let enc_q = before.ends_with("%22") || before.ends_with("%27");
        let quoted = before.ends_with('"') || before.ends_with('\'');
        let end = if enc_q {
            let q = if before.ends_with("%22") { "%22" } else { "%27" };
            rest.find(q).map(|p| start + p)
        } else if quoted {
            let q = if before.ends_with('"') { "\"" } else { "'" };
            rest.find(q).map(|p| start + p)
        } else { None };
        let end = end.unwrap_or_else(|| {
            let enc_space = rest.find("%20").map(|p| start + p);
            let ws = Regex::new(r"\s").ok().and_then(|re| re.find(rest).map(|m| start + m.start()));
            match (enc_space, ws) { (Some(a), Some(b)) => a.min(b), (Some(a), None) | (None, Some(a)) => a, (None, None) => args.len() }
        });
        let url = &args[start..end.min(args.len())];
        let re_pct = Regex::new(r"%[0-9a-fA-F]{2}").unwrap();
        let mut saved: Vec<String> = Vec::new();
        let protected = re_pct.replace_all(url, |c: &regex::Captures| { let ph = format!("__M3U8DL_PCT_{}__", saved.len()); saved.push(c[0].to_string()); ph });
        let combined = format!("{}{}{}", &args[..start], protected, &args[end.min(args.len())..]);
        let mut decoded = percent_decode(&combined).unwrap_or_else(|| combined.clone());
        for (i, enc) in saved.iter().enumerate() { decoded = decoded.replacen(&format!("__M3U8DL_PCT_{i}__"), enc, 1); }
        decoded
    } else { percent_decode(args).unwrap_or_else(|| args.to_string()) }
}

pub fn tokenize(input: &str) -> Vec<String> {
    let mut tokens = Vec::new(); let mut cur = String::new(); let mut quoted = false; let mut qc = '\0';
    for ch in input.chars() {
        if quoted { if ch == qc { quoted = false; } else { cur.push(ch); } }
        else if ch == '"' || ch == '\'' { quoted = true; qc = ch; }
        else if ch == ' ' || ch == '\t' || ch == '\n' || ch == '\r' { if !cur.is_empty() { tokens.push(std::mem::take(&mut cur)); } }
        else { cur.push(ch); }
    }
    if !cur.is_empty() { tokens.push(cur); }
    tokens
}

fn derive_name(url: &str) -> String {
    let no_q = url.split(['?', '#']).next().unwrap_or(url);
    let last = no_q.trim_end_matches('/').rsplit('/').next().unwrap_or("");
    let stem = match last.rsplit_once('.') { Some((s, _)) if !s.is_empty() => s, _ => last };
    if stem.is_empty() { "video".into() } else { stem.to_string() }
}

/// 解析 `m3u8dl://... --save-name ... --save-dir ... --headers "A: B"` 协议链接
pub fn parse_m3u8dl(raw: &str) -> Option<ProtocolTask> {
    let trimmed = raw.trim().trim_matches(|c| c == '"' || c == '\'');
    let rest = if let Some(r) = trimmed.strip_prefix("m3u8dl://") { r }
        else if let Some(r) = trimmed.strip_prefix("m3u8dl:%2F%2F") { r }
        else if let Some(r) = trimmed.strip_prefix("m3u8dl:%2f%2f") { r }
        else if let Some(r) = trimmed.strip_prefix("m3u8dl:") { r } else { return None; };
    let decoded = if trimmed.starts_with("m3u8dl://") { let d = decode_args_preserving_url(rest); if percent_decode(rest).as_deref() == Some(d.as_str()) { d } else { percent_decode(rest).unwrap_or(d) } } else { decode_args_preserving_url(rest) };
    let tokens = tokenize(&decoded);
    let mut t = ProtocolTask::default();
    let mut i = 0usize;
    while i < tokens.len() {
        let tok = &tokens[i];
        match tok.as_str() {
            "--save-name" | "--saveName" | "-o" => { i += 1; t.save_name = tokens.get(i).cloned().unwrap_or_default(); }
            "--save-dir" | "--workDir" => { i += 1; t.save_dir = tokens.get(i).cloned().unwrap_or_default(); }
            "--headers" | "--header" | "-H" => { i += 1; if let Some(v) = tokens.get(i) { if let Some((k, val)) = v.split_once(':') { t.headers.insert(k.trim().to_string(), val.trim().to_string()); } } }
            "--webpage-url" | "--url" => { i += 1; }
            _ if !tok.starts_with('-') && t.url.is_empty() => { t.url = tok.clone(); }
            _ => {}
        }
        i += 1;
    }
    if t.url.is_empty() && !tokens.is_empty() { t.url = tokens[0].clone(); }
    if t.url.is_empty() { return None; }
    if t.save_name.is_empty() { t.save_name = derive_name(&t.url); }
    Some(t)
}

pub fn headers_to_text(h: &BTreeMap<String, String>) -> String {
    h.iter().map(|(k, v)| format!("{k}: {v}")).collect::<Vec<_>>().join("\n")
}

pub fn check_ytdlp(path: &str) -> (bool, String) {
    let p = if path.trim().is_empty() { "yt-dlp" } else { path.trim() };
    match Command::new(p).arg("--version").stdin(Stdio::null()).output() {
        Ok(o) if o.status.success() => (true, String::from_utf8_lossy(&o.stdout).trim().to_string()),
        _ => (false, String::new()),
    }
}

fn parse_human_bytes(s: &str) -> u64 {
    let s = s.trim().replace(' ', "");
    let mut num = String::new(); let mut unit = String::new();
    for ch in s.chars() { if ch.is_ascii_digit() || ch == '.' { if unit.is_empty() { num.push(ch); } } else { unit.push(ch); } }
    let n: f64 = num.parse().unwrap_or(0.0);
    let u = unit.to_ascii_lowercase();
    let mult: f64 = if u.starts_with("tib") || u == "tb" { 1024f64.powi(4) }
        else if u.starts_with("gib") || u == "gb" { 1024f64.powi(3) }
        else if u.starts_with("mib") || u == "mb" { 1024f64.powi(2) }
        else if u.starts_with("kib") || u == "kb" { 1024.0 }
        else { 1.0 };
    (n * mult) as u64
}

fn regexes() -> &'static (Regex, Regex) {
    static RE: OnceLock<(Regex, Regex)> = OnceLock::new();
    RE.get_or_init(|| (
        Regex::new(r"\[download\]\s+([\d.]+)%\s+of\s+~?\s*([\d.]+\s*[A-Za-z]+)\s+at\s+([\d.]+\s*[A-Za-z]+/s)\s+ETA\s+(\S+)\s*(?:\(frag\s+(\d+)/(\d+)\))?").unwrap(),
        Regex::new(r"\[download\]\s+100%\s+of\s+~?\s*([\d.]+\s*[A-Za-z]+)").unwrap(),
    ))
}

#[derive(Debug, Clone)]
pub enum LineEvent { Progress { pct: f64, total: u64, speed: u64, frag: Option<(u32, u32)> }, Done(u64), PostProcess }

pub fn parse_line(line: &str) -> Option<LineEvent> {
    let t = line.trim();
    if t.is_empty() { return None; }
    let (rp, rd) = regexes();
    if let Some(c) = rp.captures(t) {
        let pct = c.get(1).and_then(|m| m.as_str().parse::<f64>().ok()).unwrap_or(0.0);
        let total = c.get(2).map(|m| parse_human_bytes(m.as_str())).unwrap_or(0);
        let speed = c.get(3).map(|m| parse_human_bytes(m.as_str().trim_end_matches("/s"))).unwrap_or(0);
        let frag = match (c.get(5), c.get(6)) { (Some(a), Some(b)) => Some((a.as_str().parse().unwrap_or(0), b.as_str().parse().unwrap_or(0))), _ => None };
        return Some(LineEvent::Progress { pct, total, speed, frag });
    }
    if let Some(c) = rd.captures(t) { return Some(LineEvent::Done(c.get(1).map(|m| parse_human_bytes(m.as_str())).unwrap_or(0))); }
    if t.starts_with("[Merger]") || t.starts_with("[FixupM3u8]") || t.starts_with("[VideoRemuxer]") || t.starts_with("[Mux]") { return Some(LineEvent::PostProcess); }
    None
}

fn locate_output(dir: &Path, stem: &str, expected: &Path) -> Option<PathBuf> {
    if expected.is_file() && expected.metadata().map(|m| m.len() > 0).unwrap_or(false) { return Some(expected.to_path_buf()); }
    for ext in ["mp4", "mkv", "webm", "mov", "flv", "ts", "m4a", "mp3", "opus"] {
        let p = dir.join(format!("{stem}.{ext}"));
        if p.is_file() && p.metadata().map(|m| m.len() > 0).unwrap_or(false) { return Some(p); }
    }
    None
}

/// 运行外部 yt-dlp 下载视频/音频页面。支持暂停/取消（终止子进程，重试时 yt-dlp 自动续传 .part）。
pub fn run_ytdlp(task: &DownloadTask, settings: &Settings, queue: Option<&QueueConfig>, pause: Arc<AtomicBool>, cancel: Arc<AtomicBool>, tx: &glib::Sender<BgEvent>) -> Result<(), String> {
    let exe = if settings.ytdlp_path.trim().is_empty() { "yt-dlp" } else { settings.ytdlp_path.trim() };
    if !check_ytdlp(exe).0 { return Err(format!("未找到可执行的 yt-dlp：{exe}（请在 设置→下载 中填写路径，或 apt/pip 安装 yt-dlp）")); }
    let (dir, file_path_str) = crate::engine::resolve_paths(task, &task.name)?;
    let dir_p = Path::new(&dir);
    let file_path = PathBuf::from(&file_path_str);
    let file_name = file_path.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| task.name.clone());
    let stem = match file_name.rsplit_once('.') { Some((s, e)) if matches!(e.to_ascii_lowercase().as_str(), "mp4" | "mkv" | "webm" | "mov" | "flv" | "ts" | "m4a" | "mp3" | "opus") => s.to_string(), _ => file_name.clone() };
    let expected = dir_p.join(format!("{stem}.mp4"));
    let template = dir_p.join(format!("{stem}.%(ext)s"));
    let mut cmd = Command::new(exe);
    cmd.arg("-o").arg(&template);
    if !task.user_agent.trim().is_empty() { cmd.arg("--user-agent").arg(task.user_agent.trim()); }
    for line in task.headers.lines() {
        if let Some((k, v)) = line.split_once(':') { if !k.trim().is_empty() { cmd.arg("--add-header").arg(format!("{}: {}", k.trim(), v.trim())); } }
    }
    if !settings.proxy_enabled && matches!(settings.proxy_type.as_str(), "http" | "socks5") {
        // 未启用应用代理时沿用系统环境变量，不额外传参
    } else if settings.proxy_enabled && matches!(settings.proxy_type.as_str(), "http" | "socks5") {
        let scheme = if settings.proxy_type == "socks5" { "socks5" } else { "http" };
        cmd.arg("--proxy").arg(format!("{scheme}://{}:{}", settings.proxy_host.trim(), settings.proxy_port.max(1)));
    }
    cmd.args(["--newline", "--no-colors", "--no-playlist", "-N"]).arg(task.connections.clamp(1, 16).to_string())
        .args(["--merge-output-format", "mp4", "--remux-video", "mp4"]).arg(&task.url);
    cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = cmd.spawn().map_err(|e| format!("启动 yt-dlp 失败：{e}"))?;
    let (ltx, lrx) = mpsc::channel::<String>();
    if let Some(out) = child.stdout.take() { let t = ltx.clone(); std::thread::spawn(move || { let mut br = BufReader::new(out); let mut s = String::new(); loop { s.clear(); match br.read_line(&mut s) { Ok(0) | Err(_) => break, Ok(_) => { let _ = t.send(s.trim_end_matches(['\r','\n']).to_string()); } } } }); }
    if let Some(err) = child.stderr.take() { let t = ltx.clone(); std::thread::spawn(move || { let mut br = BufReader::new(err); let mut s = String::new(); loop { s.clear(); match br.read_line(&mut s) { Ok(0) | Err(_) => break, Ok(_) => { let _ = t.send(s.trim_end_matches(['\r','\n']).to_string()); } } } }); }
    drop(ltx);
    let start = Instant::now();
    let mut last_pct = task.hls_done.min(100); let mut last_total = task.size_bytes; let mut last_dl = task.downloaded_bytes;
    let mut log_tail: Vec<String> = Vec::new();
    let send = |state: TaskState, pct: u32, total: u64, dl: u64, speed: u64, path: &str, tx: &glib::Sender<BgEvent>| {
        let _ = tx.send(BgEvent::TaskUpdate { id: task.id.clone(), state, downloaded: dl, size_bytes: total, speed_bps: speed, segments: vec![], hls_done: pct, hls_total: 100, file_path: path.to_string(), name: file_name.clone(), supports_range: false, resumable: true, final_url: task.url.clone(), content_type: "video/mp4".into() });
    };
    send(TaskState::Downloading, last_pct, last_total, last_dl, 0, &expected.to_string_lossy(), tx);
    let mut last_emit = Instant::now();
    loop {
        if pause.load(Ordering::SeqCst) || cancel.load(Ordering::SeqCst) {
            let _ = child.kill(); let _ = child.wait();
            if pause.load(Ordering::SeqCst) { send(TaskState::Paused, last_pct, last_total, last_dl, 0, &expected.to_string_lossy(), tx); }
            return Ok(());
        }
        match lrx.recv_timeout(Duration::from_millis(150)) {
            Ok(line) => {
                if !line.trim().is_empty() { log_tail.push(line.clone()); if log_tail.len() > 12 { log_tail.remove(0); } }
                crate::store::log(&format!("[yt-dlp {}] {}", task.id, line));
                match parse_line(&line) {
                    Some(LineEvent::Progress { pct, total, speed, frag }) => {
                        let total = if total > 0 { total } else { last_total };
                        let dl = if total > 0 { (pct / 100.0 * total as f64) as u64 } else { last_dl };
                        let pct_i = pct.round().clamp(0.0, 100.0) as u32;
                        let _ = frag;
                        last_pct = pct_i; last_total = total; last_dl = dl;
                        if last_emit.elapsed() >= Duration::from_millis(200) {
                            last_emit = Instant::now();
                            send(TaskState::Downloading, last_pct, last_total, last_dl, speed, &expected.to_string_lossy(), tx);
                        }
                    }
                    Some(LineEvent::PostProcess) => { last_dl = last_total.max(last_dl); send(TaskState::Downloading, 100, last_total, last_dl, 0, &expected.to_string_lossy(), tx); }
                    Some(LineEvent::Done(total)) => { if total > 0 { last_total = total; } last_dl = last_total.max(last_dl); }
                    None => {}
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
    }
    let status = child.wait().map_err(|e| format!("等待 yt-dlp 退出失败：{e}"))?;
    if cancel.load(Ordering::SeqCst) { return Ok(()); }
    if !status.success() {
        let tail = log_tail.iter().rev().find(|l| l.to_lowercase().contains("error") || l.trim_start().starts_with("ERROR")).cloned().unwrap_or_else(|| log_tail.last().cloned().unwrap_or_default());
        return Err(format!("yt-dlp 退出码 {:?}：{}", status.code(), tail.chars().take(240).collect::<String>()));
    }
    let Some(out_path) = locate_output(dir_p, &stem, &expected) else { return Err("yt-dlp 已完成但未找到输出文件".into()); };
    let size = out_path.metadata().map(|m| m.len()).unwrap_or(0);
    let final_path = out_path.to_string_lossy().to_string();
    let final_name = out_path.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or(file_name);
    if !task.checksum.trim().is_empty() { crate::engine::verify_checksum(&final_path, &task.checksum)?; }
    let _ = queue;
    let _ = start;
    let _ = tx.send(BgEvent::TaskFinished { id: task.id.clone(), state: TaskState::Completed, error: String::new(), size_bytes: size, downloaded: size, file_path: final_path, name: final_name });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn protocol_and_progress() {
        let p = parse_m3u8dl("m3u8dl:%22https%3A%2F%2Fexample.com%2Fvideo%2Fdemo.m3u8%3Ftoken%3Dabc%2520x%22%20--save-name%20%22Encoded%20Title%22").unwrap();
        assert_eq!(p.url, "https://example.com/video/demo.m3u8?token=abc%20x");
        assert_eq!(p.save_name, "Encoded Title");
        match parse_line("[download]  45.2% of ~50.00MiB at 2.50MiB/s ETA 00:11 (frag 59/1865)").unwrap() {
            LineEvent::Progress { pct, total, speed, frag } => { assert!((pct - 45.2).abs() < 1e-6); assert_eq!(total, 50 * 1024 * 1024); assert!(speed > 2_000_000); assert_eq!(frag, Some((59, 1865))); }
            _ => panic!(),
        }
    }
}
