use crate::events::{BgEvent, ProbeInfo};
use crate::model::*;
use aes::cipher::{block_padding::Pkcs7, BlockDecryptMut, KeyIvInit};
use reqwest::blocking::{Client, Response};
use reqwest::header::{ACCEPT_RANGES, CONTENT_DISPOSITION, CONTENT_LENGTH, CONTENT_RANGE, CONTENT_TYPE, RANGE};
use sha2::Digest;
use std::collections::HashMap;
use std::fs::{File, OpenOptions};
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::net::TcpStream;
use std::os::unix::fs::FileExt;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

const MIN_SEG: u64 = 128 * 1024;
const MIN_STEAL: u64 = 512 * 1024;

#[derive(Clone)]
pub struct RunControl { pub pause: Arc<AtomicBool>, pub cancel: Arc<AtomicBool> }

fn runs() -> &'static Mutex<HashMap<String, RunControl>> { static RUNS: OnceLock<Mutex<HashMap<String, RunControl>>> = OnceLock::new(); RUNS.get_or_init(|| Mutex::new(HashMap::new())) }
pub fn is_running(id: &str) -> bool { runs().lock().map(|m| m.contains_key(id)).unwrap_or(false) }
pub fn request_pause(id: &str) { if let Ok(m) = runs().lock() { if let Some(c) = m.get(id) { c.pause.store(true, Ordering::SeqCst); } } }
pub fn request_cancel(id: &str) { if let Ok(m) = runs().lock() { if let Some(c) = m.get(id) { c.cancel.store(true, Ordering::SeqCst); c.pause.store(false, Ordering::SeqCst); } } }

pub fn start_task(task: DownloadTask, settings: Settings, queue: Option<QueueConfig>, tx: glib::Sender<BgEvent>) {
    let id = task.id.clone();
    let ctl = RunControl { pause: Arc::new(AtomicBool::new(false)), cancel: Arc::new(AtomicBool::new(false)) };
    {
        let mut map = match runs().lock() { Ok(m) => m, Err(_) => return };
        if map.contains_key(&id) { return; }
        map.insert(id.clone(), ctl.clone());
    }
    std::thread::spawn(move || {
        let mut task = task;
        let pause = ctl.pause.clone(); let cancel = ctl.cancel.clone();
        let res: Result<(), String> = (|| {
            if task.kind.is_p2p() { return Err(format!("当前 Linux 原生精简版未内置 {} P2P 引擎（BitTorrent DHT/eD2K Kad），仅支持 HTTP/HTTPS、FTP、HLS、DASH 与 yt-dlp 视频", task.kind.label())); }
            let url_path = task.url.to_lowercase().split('?').next().unwrap_or("").to_string();
            if task.kind == TaskKind::Ytdlp || task.engine.uses_ytdlp() || url_path.ends_with(".mpd") && task.kind != TaskKind::Http {
                return crate::ytdlp::run_ytdlp(&task, &settings, queue.as_ref(), pause.clone(), cancel.clone(), &tx);
            }
            if task.engine.uses_ytdlp() && task.kind != TaskKind::Ftp && task.kind != TaskKind::Hls && task.kind != TaskKind::Dash {
                return crate::ytdlp::run_ytdlp(&task, &settings, queue.as_ref(), pause.clone(), cancel.clone(), &tx);
            }
            if task.kind == TaskKind::Dash || (task.kind != TaskKind::Http && url_path.ends_with(".mpd")) {
                let client = build_client(&settings, &task.user_agent)?;
                return crate::dash::run_dash(&task, &settings, queue.as_ref(), &client, pause.clone(), cancel.clone(), &tx);
            }
            if task.kind == TaskKind::Ftp { return run_ftp(&task, &settings, queue.as_ref(), pause.clone(), cancel.clone(), &tx); }
            let client = build_client(&settings, &task.user_agent)?;
            if task.kind == TaskKind::Hls || url_path.ends_with(".m3u8") {
                return run_hls(&task, &settings, queue.as_ref(), &client, pause.clone(), cancel.clone(), &tx);
            }
            let probe = if task.segments.is_empty() || !task.supports_range {
                match probe_url_with_client(&client, &task.url) { Ok(p) => p, Err(e) => return Err(e) }
            } else { ProbeInfo { name: task.name.clone(), size: Some(task.size_bytes), supports_range: true, content_type: task.content_type.clone(), final_url: task.final_url.clone() } };
            let default_nm = crate::export::link_name(&task.url);
            if !probe.name.trim().is_empty() && (task.name.trim().is_empty() || task.name == default_nm) { task.name = probe.name.clone(); }
            let ct = probe.content_type.to_lowercase();
            if ct.contains("mpegurl") || ct.contains("m3u8") || probe.final_url.to_lowercase().split('?').next().unwrap_or("").ends_with(".m3u8") {
                if task.final_url.is_empty() && !probe.final_url.is_empty() { task.final_url = probe.final_url.clone(); }
                if task.name.trim().is_empty() && !probe.name.trim().is_empty() { task.name = probe.name.clone(); }
                return run_hls(&task, &settings, queue.as_ref(), &client, pause.clone(), cancel.clone(), &tx);
            }
            if probe.supports_range && probe.size.unwrap_or(0) > 0 {
                run_ranged(&task, &settings, queue.as_ref(), &client, &probe, pause.clone(), cancel.clone(), &tx)
            } else {
                run_single(&task, &settings, queue.as_ref(), &client, &probe, pause.clone(), cancel.clone(), &tx)
            }
        })();
        if let Err(e) = res {
            let failed = crate::events::BgEvent::TaskFinished { id: id.clone(), state: TaskState::Failed, error: e.clone(), size_bytes: task.size_bytes, downloaded: task.downloaded_bytes, file_path: task.file_path.clone(), name: task.name.clone() };
            let _ = tx.send(failed);
            crate::store::log(&format!("任务 {} 失败: {}", id, e));
        }
        if let Ok(mut map) = runs().lock() { map.remove(&id); }
        let _ = tx.send(BgEvent::Wake);
    });
}

pub fn build_client(settings: &Settings, ua: &str) -> Result<Client, String> {
    let mut b = Client::builder()
        .user_agent(if ua.trim().is_empty() { format!("FluxDown/{APP_VERSION} (Linux; GTK3 Native)") } else { ua.trim().to_string() })
        .connect_timeout(Duration::from_secs(settings.connect_timeout_secs.clamp(5, 120)))
        .redirect(reqwest::redirect::Policy::limited(10));
    if settings.proxy_enabled && !settings.proxy_host.trim().is_empty() {
        let scheme = match settings.proxy_type.as_str() { "socks5" => "socks5h", "http" => "http", _ => "http" };
        let mut proxy = reqwest::Proxy::all(format!("{scheme}://{}:{}", settings.proxy_host.trim(), settings.proxy_port.max(1))).map_err(|e| format!("代理地址无效: {e}"))?;
        if !settings.proxy_username.trim().is_empty() { proxy = proxy.basic_auth(settings.proxy_username.trim(), &settings.proxy_password); }
        b = b.proxy(proxy);
    } else if settings.proxy_enabled && settings.proxy_type == "system" {
        // 跟随系统环境变量（HTTP_PROXY / HTTPS_PROXY / ALL_PROXY / NO_PROXY），reqwest 默认启用
    } else if !settings.proxy_enabled {
        // 未启用代理：显式不读取环境变量（直连）
        b = b.no_proxy();
    }
    b.build().map_err(|e| format!("创建 HTTP 客户端失败: {e}"))
}

pub fn probe_url(url: &str, settings: &Settings, ua: &str) -> Result<ProbeInfo, String> {
    let client = build_client(settings, ua)?;
    probe_url_with_client(&client, url)
}

fn filename_from_disposition(v: &str) -> Option<String> {
    for part in v.split(';') {
        let p = part.trim();
        if let Some(v) = p.strip_prefix("filename*=") {
            if let Some(idx) = v.find("''") { return Some(crate::export::percent_decode(&v[idx + 2..])); }
        }
        if let Some(v) = p.strip_prefix("filename=") {
            return Some(v.trim_matches('"').to_string());
        }
    }
    None
}

fn parse_content_range_total(v: &str) -> Option<u64> { v.rsplit('/').next()?.trim().parse::<u64>().ok() }

pub fn probe_url_with_client(client: &Client, url: &str) -> Result<ProbeInfo, String> {
    let timeout = Duration::from_secs(25);
    let mut info = ProbeInfo { final_url: url.to_string(), ..Default::default() };
    let mut got_any = false;
    if let Ok(resp) = client.head(url).timeout(timeout).send() {
        let st = resp.status();
        if st.is_success() || st.as_u16() == 206 {
            got_any = true;
            info.final_url = resp.url().to_string();
            info.content_type = resp.headers().get(CONTENT_TYPE).and_then(|v| v.to_str().ok()).unwrap_or("").to_string();
            if let Some(cl) = resp.headers().get(CONTENT_LENGTH).and_then(|v| v.to_str().ok()).and_then(|v| v.trim().parse::<u64>().ok()) { if cl > 0 { info.size = Some(cl); } }
            if let Some(ar) = resp.headers().get(ACCEPT_RANGES).and_then(|v| v.to_str().ok()) { if ar.to_lowercase().contains("bytes") { info.supports_range = true; } }
            if let Some(cd) = resp.headers().get(CONTENT_DISPOSITION).and_then(|v| v.to_str().ok()) { info.name = filename_from_disposition(cd).unwrap_or_default(); }
        }
    }
    let need_get = !got_any || info.size.is_none();
    if need_get {
        let mut req = client.get(url).header(RANGE, "bytes=0-0").timeout(timeout);
        if got_any { req = req.header(RANGE, "bytes=0-0"); }
        match req.send() {
            Ok(resp) => {
                let st = resp.status();
                if !(st.is_success() || st.as_u16() == 206) { if !got_any { return Err(format!("服务器返回 HTTP {}", st.as_u16())); } }
                else {
                    info.final_url = resp.url().to_string();
                    if info.content_type.is_empty() { info.content_type = resp.headers().get(CONTENT_TYPE).and_then(|v| v.to_str().ok()).unwrap_or("").to_string(); }
                    if st.as_u16() == 206 {
                        info.supports_range = true;
                        if let Some(total) = resp.headers().get(CONTENT_RANGE).and_then(|v| v.to_str().ok()).and_then(parse_content_range_total) { if total > 0 { info.size = Some(total); } }
                    } else {
                        if let Some(cl) = resp.headers().get(CONTENT_LENGTH).and_then(|v| v.to_str().ok()).and_then(|v| v.trim().parse::<u64>().ok()) { if cl > 0 && info.size.is_none() { info.size = Some(cl); } }
                        if let Some(ar) = resp.headers().get(ACCEPT_RANGES).and_then(|v| v.to_str().ok()) { if ar.to_lowercase().contains("bytes") { info.supports_range = true; } }
                    }
                    if info.name.is_empty() {
                        if let Some(cd) = resp.headers().get(CONTENT_DISPOSITION).and_then(|v| v.to_str().ok()) { info.name = filename_from_disposition(cd).unwrap_or_default(); }
                    }
                }
            }
            Err(e) => { if !got_any { return Err(format!("连接失败: {e}")); } }
        }
    }
    if info.name.is_empty() { info.name = crate::export::link_name(url); }
    Ok(info)
}

// ═══════════════════ 全局限速 token bucket ═══════════════════
pub struct TokenBucket { rate: u64, tokens: f64, last: Instant }
impl TokenBucket {
    fn new(rate: u64) -> Self { Self { rate, tokens: rate as f64, last: Instant::now() } }
    fn set_rate(&mut self, rate: u64) { if self.rate != rate { self.rate = rate; self.tokens = self.tokens.min(rate as f64); } }
    fn acquire(&mut self, bytes: u64) {
        if self.rate == 0 { return; }
        let now = Instant::now();
        let elapsed = now.duration_since(self.last).as_secs_f64();
        self.last = now;
        self.tokens = (self.tokens + elapsed * self.rate as f64).min(self.rate as f64);
        self.tokens -= bytes as f64;
        if self.tokens < 0.0 {
            let wait = (-self.tokens / self.rate as f64).min(2.0);
            if wait > 0.002 { std::thread::sleep(Duration::from_secs_f64(wait)); }
        }
    }
}
fn limiters() -> &'static Mutex<HashMap<String, Arc<Mutex<TokenBucket>>>> { static L: OnceLock<Mutex<HashMap<String, Arc<Mutex<TokenBucket>>>>> = OnceLock::new(); L.get_or_init(|| Mutex::new(HashMap::new())) }
pub fn apply_limit(key: &str, rate: u64, bytes: u64) {
    if rate == 0 { return; }
    let bucket = {
        let mut map = match limiters().lock() { Ok(m) => m, Err(_) => return };
        let b = map.entry(key.to_string()).or_insert_with(|| Arc::new(Mutex::new(TokenBucket::new(rate)))).clone();
        if let Ok(mut tb) = b.lock() { tb.set_rate(rate); }
        b
    };
    let mut guard = bucket.lock().ok();
    if let Some(tb) = guard.as_mut() { tb.acquire(bytes); }
    drop(guard);
}
fn throttle(task_id: &str, queue_id: &str, task_limit: u64, queue_limit: u64, global_limit: u64, bytes: u64) {
    if task_limit > 0 { apply_limit(&format!("task:{task_id}"), task_limit, bytes); }
    if queue_limit > 0 { apply_limit(&format!("queue:{queue_id}"), queue_limit, bytes); }
    if global_limit > 0 { apply_limit("global", global_limit, bytes); }
}

fn sanitize_file_name(name: &str) -> String {
    let base = name.rsplit(['/', '\\']).next().unwrap_or(name);
    let cleaned: String = base.chars().map(|c| if c.is_control() || matches!(c, ':' | '*' | '?' | '"' | '<' | '>' | '|') { '_' } else { c }).collect();
    let t = cleaned.trim().trim_matches('.').to_string();
    if t.is_empty() { "download.bin".into() } else { t }
}

pub fn unique_path(dir: &std::path::Path, file_name: &str) -> std::path::PathBuf {
    let base = sanitize_file_name(file_name);
    let mut p = dir.join(&base);
    if !p.exists() { return p; }
    let (stem, ext) = match base.rsplit_once('.') { Some((s, e)) if !s.is_empty() => (s.to_string(), format!(".{e}")), _ => (base.clone(), String::new()) };
    for i in 1..10000 {
        p = dir.join(format!("{stem} ({i}){ext}"));
        if !p.exists() { return p; }
    }
    p
}

pub(crate) fn resolve_paths(task: &DownloadTask, probe_name: &str) -> Result<(String, String), String> {
    let dir = if task.save_dir.trim().is_empty() { Settings::default().default_save_dir } else { task.save_dir.clone() };
    let dir_path = std::path::Path::new(&dir);
    std::fs::create_dir_all(dir_path).map_err(|e| format!("无法创建保存目录 {}: {e}", dir))?;
    let mut name = if !task.name.trim().is_empty() { task.name.clone() } else if !probe_name.trim().is_empty() { probe_name.to_string() } else { crate::export::link_name(&task.url) };
    if name.trim().is_empty() { name = "download.bin".into(); }
    let file_name = sanitize_file_name(&name);
    if !task.name.is_empty() && task.file_path.is_empty() && sanitize_file_name(&task.name) != task.name { name = file_name.clone(); }
    let file_path = if !task.file_path.trim().is_empty() { task.file_path.clone() } else {
        let p = dir_path.join(&file_name);
        if p.exists() { unique_path(dir_path, &file_name).to_string_lossy().to_string() } else { p.to_string_lossy().to_string() }
    };
    Ok((dir, file_path))
}

fn send_update(tx: &glib::Sender<BgEvent>, task: &DownloadTask, state: TaskState, downloaded: u64, size_bytes: u64, speed_bps: u64, segments: Vec<Segment>, hls_done: u32, hls_total: u32, file_path: &str, name: &str, supports_range: bool, resumable: bool, final_url: &str, content_type: &str) {
    let _ = tx.send(BgEvent::TaskUpdate { id: task.id.clone(), state, downloaded, size_bytes, speed_bps, segments, hls_done, hls_total, file_path: file_path.to_string(), name: name.to_string(), supports_range, resumable, final_url: final_url.to_string(), content_type: content_type.to_string() });
}

// ═══════════════════ 多分段 + 慢段接管（动态分段）═══════════════════
#[derive(Clone)]
struct RtSeg { id: u64, start: u64, end: u64, pos: u64, speed_bps: u64, owner: Option<usize> }

struct RangedShared {
    segs: Mutex<Vec<RtSeg>>,
    downloaded: AtomicU64,
    failed: AtomicBool,
    error: Mutex<Option<String>>,
    pause: Arc<AtomicBool>,
    cancel: Arc<AtomicBool>,
    file: File,
    client: Client,
    url: String,
    task_id: String,
    queue_id: String,
    task_limit: u64,
    queue_limit: u64,
    global_limit: u64,
}

impl RangedShared {
    fn claim(&self, worker: usize) -> Option<RtSeg> {
        let mut g = match self.segs.lock() { Ok(g) => g, Err(_) => return None };
        if let Some(s) = g.iter_mut().find(|s| s.owner.is_none() && s.pos < s.end) { s.owner = Some(worker); return Some(s.clone()); }
        // 空闲 worker 接管最慢分段的后半段（动态拆分 / 慢速分段救援）
        let mut candidate: Option<(usize, u64)> = None;
        for (i, s) in g.iter().enumerate() {
            if s.owner.is_some() && s.owner != Some(worker) {
                let remaining = s.end.saturating_sub(s.pos);
                if remaining > MIN_STEAL {
                    match candidate { None => candidate = Some((i, s.speed_bps)), Some((_, sp)) if s.speed_bps < sp => candidate = Some((i, s.speed_bps)), _ => {} }
                }
            }
        }
        let (idx, _) = candidate?;
        let max_id = g.iter().map(|s| s.id).max().unwrap_or(0);
        let old_end = g[idx].end; let old_pos = g[idx].pos;
        let mid = old_pos + (old_end - old_pos) / 2;
        g[idx].end = mid;
        let new_seg = RtSeg { id: max_id + 1, start: mid, end: old_end, pos: mid, speed_bps: 0, owner: Some(worker) };
        g.push(new_seg.clone());
        Some(new_seg)
    }
}

fn ranged_worker(shared: Arc<RangedShared>, wid: usize) -> Result<(), String> {
    let mut buf = vec![0u8; 64 * 1024];
    'worker: loop {
        if shared.pause.load(Ordering::SeqCst) || shared.cancel.load(Ordering::SeqCst) || shared.failed.load(Ordering::SeqCst) { break; }
        let Some(seg) = shared.claim(wid) else { break; };
        let mut pos = seg.pos.max(seg.start);
        let mut retries = 0u32;
        'segment: loop {
            if shared.pause.load(Ordering::SeqCst) || shared.cancel.load(Ordering::SeqCst) || shared.failed.load(Ordering::SeqCst) { break 'worker; }
            let (exists, cur_end) = { let g = shared.segs.lock().map_err(|_| "分段状态锁失败".to_string())?; match g.iter().find(|s| s.id == seg.id) { Some(s) => (true, s.end), None => (false, seg.end) } };
            if !exists || pos >= cur_end { break 'segment; }
            let resp = shared.client.get(&shared.url).header(RANGE, format!("bytes={}-{}", pos, cur_end - 1)).send();
            match resp {
                Ok(mut r) => {
                    let st = r.status();
                    if !(st.is_success() || st.as_u16() == 206) { retries += 1; if retries > 4 { return Err(format!("下载分段失败: 服务器返回 HTTP {}", st.as_u16())); } std::thread::sleep(Duration::from_millis(500)); continue 'segment; }
                    loop {
                        if shared.pause.load(Ordering::SeqCst) || shared.cancel.load(Ordering::SeqCst) || shared.failed.load(Ordering::SeqCst) { break 'worker; }
                        let allowed_end = { let g = shared.segs.lock().map_err(|_| "分段状态锁失败".to_string())?; g.iter().find(|s| s.id == seg.id).map(|s| s.end).unwrap_or(pos) };
                        if pos >= allowed_end { break; }
                        let want = ((allowed_end - pos) as usize).min(buf.len());
                        match r.read(&mut buf[..want]) {
                            Ok(0) => { break; }
                            Ok(n) => {
                                shared.file.write_all_at(&buf[..n], pos).map_err(|e| format!("写入文件失败: {e}"))?;
                                pos += n as u64;
                                {
                                    let mut g = shared.segs.lock().map_err(|_| "分段状态锁失败".to_string())?;
                                    if let Some(s) = g.iter_mut().find(|s| s.id == seg.id) { s.pos = pos.min(s.end); }
                                    let total: u64 = g.iter().map(|s| s.pos.saturating_sub(s.start)).sum();
                                    shared.downloaded.store(total, Ordering::Relaxed);
                                }
                                throttle(&shared.task_id, &shared.queue_id, shared.task_limit, shared.queue_limit, shared.global_limit, n as u64);
                                retries = 0;
                            }
                            Err(e) => {
                                retries += 1;
                                if retries > 5 { return Err(format!("读取响应失败: {e}")); }
                                std::thread::sleep(Duration::from_millis(400));
                                break;
                            }
                        }
                    }
                }
                Err(e) => { retries += 1; if retries > 5 { return Err(format!("分段请求失败: {e}")); } std::thread::sleep(Duration::from_millis(500)); }
            }
        }
        // 释放当前分段（完成或被拆分截断）；若未完成则放回未分配队列交给其他 worker
        if let Ok(mut g) = shared.segs.lock() {
            if let Some(s) = g.iter_mut().find(|s| s.id == seg.id) {
                if s.pos >= s.end { s.owner = None; } else { s.owner = None; }
            }
        }
    }
    Ok(())
}

fn snapshot_segments(g: &[RtSeg]) -> Vec<Segment> { g.iter().map(|s| Segment { start: s.start, end: s.end, pos: s.pos, speed_bps: s.speed_bps }).collect() }

fn segments_done(g: &[RtSeg]) -> bool { g.iter().all(|s| s.pos >= s.end) }

pub(crate) fn verify_checksum(path: &str, checksum: &str) -> Result<(), String> {
    let spec = checksum.trim();
    if spec.is_empty() { return Ok(()); }
    let (algo, expected) = match spec.split_once(':') { Some((a, h)) => (a.trim().to_lowercase(), h.trim().to_lowercase()), None => {
        let h = spec.to_lowercase();
        let a = if h.len() == 32 { "md5".to_string() } else if h.len() == 40 { "sha1".to_string() } else { "sha256".to_string() };
        (a, h)
    } };
    let mut f = File::open(path).map_err(|e| format!("打开文件校验失败: {e}"))?;
    let mut buf = vec![0u8; 128 * 1024];
    let actual = match algo.as_str() {
        "md5" => { let mut h = md5::Md5::new(); loop { let n = f.read(&mut buf).map_err(|e| e.to_string())?; if n == 0 { break; } h.update(&buf[..n]); } format!("{:x}", h.finalize()) }
        "sha1" | "sha-1" => { let mut h = sha1::Sha1::new(); loop { let n = f.read(&mut buf).map_err(|e| e.to_string())?; if n == 0 { break; } h.update(&buf[..n]); } format!("{:x}", h.finalize()) }
        "sha256" | "sha-256" | "" => { let mut h = sha2::Sha256::new(); loop { let n = f.read(&mut buf).map_err(|e| e.to_string())?; if n == 0 { break; } h.update(&buf[..n]); } format!("{:x}", h.finalize()) }
        other => return Err(format!("不支持的校验算法: {other}（支持 sha256 / sha1 / md5）")),
    };
    if actual != expected { return Err(format!("校验失败：期望 {algo}:{expected}，实际 {actual}")); }
    Ok(())
}

fn run_ranged(task: &DownloadTask, settings: &Settings, queue: Option<&QueueConfig>, client: &Client, probe: &ProbeInfo, pause: Arc<AtomicBool>, cancel: Arc<AtomicBool>, tx: &glib::Sender<BgEvent>) -> Result<(), String> {
    let total = probe.size.unwrap_or(task.size_bytes);
    if total == 0 { return Err("服务器未提供有效文件大小，无法分段".into()); }
    let (_, file_path) = resolve_paths(task, &probe.name)?;
    let file = OpenOptions::new().create(true).read(true).write(true).open(&file_path).map_err(|e| format!("无法打开目标文件: {e}"))?;
    let existing_len = file.metadata().map(|m| m.len()).unwrap_or(0);
    if existing_len != total { file.set_len(total).map_err(|e| format!("预分配文件空间失败: {e}"))?; }

    let mut rt_segs: Vec<RtSeg> = Vec::new();
    if task.segments.is_empty() {
        let conns = task.connections.clamp(1, 32) as u64;
        let max_by_size = (total / MIN_SEG).max(1);
        let count = conns.min(max_by_size).max(1);
        let chunk = total / count; let mut start = 0u64;
        for i in 0..count {
            let end = if i + 1 == count { total } else { start + chunk };
            rt_segs.push(RtSeg { id: i + 1, start, end, pos: start, speed_bps: 0, owner: None });
            start = end;
        }
    } else {
        for (i, s) in task.segments.iter().enumerate() {
            let start = s.start.min(total); let end = s.end.min(total).max(start); let pos = s.pos.clamp(start, end);
            rt_segs.push(RtSeg { id: (i + 1) as u64, start, end, pos, speed_bps: 0, owner: None });
        }
        if rt_segs.is_empty() { rt_segs.push(RtSeg { id: 1, start: 0, end: total, pos: 0, speed_bps: 0, owner: None }); }
    }
    let init_dl: u64 = rt_segs.iter().map(|s| s.pos.saturating_sub(s.start)).sum();
    let worker_count = task.connections.clamp(1, 32) as usize;
    let qlimit = queue.map(|q| q.speed_limit_bps).unwrap_or(0);
    let shared = Arc::new(RangedShared {
        segs: Mutex::new(rt_segs), downloaded: AtomicU64::new(init_dl), failed: AtomicBool::new(false), error: Mutex::new(None),
        pause: pause.clone(), cancel: cancel.clone(), file, client: client.clone(), url: if task.final_url.is_empty() { task.url.clone() } else { task.final_url.clone() },
        task_id: task.id.clone(), queue_id: task.queue_id.clone(), task_limit: task.speed_limit_bps, queue_limit: qlimit, global_limit: settings.global_speed_limit_bps,
    });
    let initial_snapshot = { let g = shared.segs.lock().unwrap(); snapshot_segments(&g) };
    send_update(tx, task, TaskState::Downloading, init_dl, total, 0, initial_snapshot, 0, 0, &file_path, &task.name, true, true, &probe.final_url, &probe.content_type);

    let mut handles = Vec::new();
    for wid in 0..worker_count {
        let sh = shared.clone();
        handles.push(std::thread::spawn(move || -> Result<(), String> { ranged_worker(sh, wid) }));
    }
    let mut prev_dl = init_dl; let mut prev_t = Instant::now();
    let mut last_pos: HashMap<u64, u64> = { let g = shared.segs.lock().unwrap(); g.iter().map(|s| (s.id, s.pos)).collect() };
    while !handles.iter().all(|h| h.is_finished()) {
        std::thread::sleep(Duration::from_millis(280));
        let now = Instant::now(); let dt = now.duration_since(prev_t).as_secs_f64().max(0.001);
        let dl = shared.downloaded.load(Ordering::Relaxed);
        let speed = ((dl.saturating_sub(prev_dl)) as f64 / dt) as u64;
        prev_dl = dl; prev_t = now;
        let snapshot = if let Ok(mut g) = shared.segs.lock() {
            for s in g.iter_mut() {
                let prev = last_pos.insert(s.id, s.pos).unwrap_or(s.pos);
                s.speed_bps = ((s.pos.saturating_sub(prev)) as f64 / dt) as u64;
            }
            snapshot_segments(&g)
        } else { Vec::new() };
        let st = if pause.load(Ordering::SeqCst) { TaskState::Paused } else { TaskState::Downloading };
        send_update(tx, task, st, dl.min(total), total, if st == TaskState::Downloading { speed } else { 0 }, snapshot, 0, 0, &file_path, &task.name, true, true, &probe.final_url, &probe.content_type);
    }
    for h in handles {
        match h.join() { Ok(Ok(())) => {}, Ok(Err(e)) => { shared.failed.store(true, Ordering::SeqCst); if let Ok(mut er) = shared.error.lock() { if er.is_none() { *er = Some(e); } } }, Err(_) => { shared.failed.store(true, Ordering::SeqCst); } }
    }
    let final_segs = { let g = shared.segs.lock().map_err(|_| "分段状态锁失败".to_string())?; snapshot_segments(&g) };
    let dl = shared.downloaded.load(Ordering::Relaxed).min(total);
    if pause.load(Ordering::SeqCst) {
        send_update(tx, task, TaskState::Paused, dl, total, 0, final_segs, 0, 0, &file_path, &task.name, true, true, &probe.final_url, &probe.content_type);
        return Ok(());
    }
    if cancel.load(Ordering::SeqCst) { return Ok(()); }
    if let Some(e) = shared.error.lock().ok().and_then(|g| g.clone()) { return Err(e); }
    let done = { let g = shared.segs.lock().map_err(|_| "分段状态锁失败".to_string())?; segments_done(&g) };
    if !done { return Err("下载未完成（部分分段中断）".into()); }
    let file = &shared.file;
    let _ = file.set_len(total);
    let _ = file.sync_all();
    verify_checksum(&file_path, &task.checksum)?;
    let _ = tx.send(BgEvent::TaskFinished { id: task.id.clone(), state: TaskState::Completed, error: String::new(), size_bytes: total, downloaded: total, file_path: file_path.clone(), name: task.name.clone() });
    Ok(())
}

// ═══════════════════ 单流下载（不支持 Range 或大小未知）═══════════════════
fn run_single(task: &DownloadTask, settings: &Settings, queue: Option<&QueueConfig>, client: &Client, probe: &ProbeInfo, pause: Arc<AtomicBool>, cancel: Arc<AtomicBool>, tx: &glib::Sender<BgEvent>) -> Result<(), String> {
    let (_, file_path) = resolve_paths(task, &probe.name)?;
    let known_total = probe.size.unwrap_or(0);
    let supports_range = probe.supports_range;
    let mut offset = if supports_range { task.downloaded_bytes } else { 0 };
    if known_total > 0 && offset > known_total { offset = 0; }
    let mut file = OpenOptions::new().create(true).read(true).write(true).open(&file_path).map_err(|e| format!("无法打开目标文件: {e}"))?;
    if offset == 0 { file.set_len(0).map_err(|e| format!("截断目标文件失败: {e}"))?; }
    file.seek(SeekFrom::Start(offset)).map_err(|e| format!("定位文件失败: {e}"))?;
    let qlimit = queue.map(|q| q.speed_limit_bps).unwrap_or(0);
    let url = if probe.final_url.is_empty() { task.url.clone() } else { probe.final_url.clone() };
    let mut retries = 0u32;
    let mut speed = 0u64;
    loop {
        if pause.load(Ordering::SeqCst) { send_update(tx, task, TaskState::Paused, offset, known_total, 0, vec![], 0, 0, &file_path, &task.name, supports_range, supports_range, &probe.final_url, &probe.content_type); return Ok(()); }
        if cancel.load(Ordering::SeqCst) { return Ok(()); }
        let mut req = client.get(&url);
        if offset > 0 && supports_range { req = req.header(RANGE, format!("bytes={}-", offset)); }
        let resp: Response = match req.send() { Ok(r) => r, Err(e) => { retries += 1; if retries > 5 { return Err(format!("请求失败: {e}")); } std::thread::sleep(Duration::from_millis(500)); continue; } };
        let st = resp.status();
        if !(st.is_success() || st.as_u16() == 206) { return Err(format!("服务器返回 HTTP {}", st.as_u16())); }
        if offset > 0 && st.as_u16() == 200 {
            // 服务器不支持 Range 续传，从头开始
            offset = 0; file.set_len(0).map_err(|e| e.to_string())?; file.seek(SeekFrom::Start(0)).map_err(|e| e.to_string())?;
        }
        let total = if known_total > 0 { known_total } else { resp.headers().get(CONTENT_LENGTH).and_then(|v| v.to_str().ok()).and_then(|v| v.trim().parse::<u64>().ok()).unwrap_or(0) };
        let mut reader = resp;
        let mut buf = vec![0u8; 64 * 1024];
        let mut prev_dl = offset; let mut prev_t = Instant::now();
        let mut paused = false; let mut restarted = false;
        loop {
            if pause.load(Ordering::SeqCst) { paused = true; break; }
            if cancel.load(Ordering::SeqCst) { return Ok(()); }
            match reader.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => {
                    file.write_all(&buf[..n]).map_err(|e| format!("写入文件失败: {e}"))?;
                    offset += n as u64;
                    throttle(&task.id, &task.queue_id, task.speed_limit_bps, qlimit, settings.global_speed_limit_bps, n as u64);
                    let now = Instant::now(); let dt = now.duration_since(prev_t).as_secs_f64();
                    if dt >= 0.28 {
                        speed = ((offset.saturating_sub(prev_dl)) as f64 / dt) as u64;
                        prev_dl = offset; prev_t = now;
                        let size_for_ui = if total > 0 { total } else { 0 };
                        send_update(tx, task, TaskState::Downloading, offset, size_for_ui, speed, vec![], 0, 0, &file_path, &task.name, supports_range, supports_range, &probe.final_url, &probe.content_type);
                    }
                }
                Err(e) => {
                    if pause.load(Ordering::SeqCst) { paused = true; break; }
                    retries += 1; if retries > 5 { return Err(format!("读取响应失败: {e}")); }
                    std::thread::sleep(Duration::from_millis(400)); restarted = true; break;
                }
            }
        }
        if paused { let _ = file.sync_all(); send_update(tx, task, TaskState::Paused, offset, if total > 0 { total } else { 0 }, 0, vec![], 0, 0, &file_path, &task.name, supports_range, supports_range, &probe.final_url, &probe.content_type); return Ok(()); }
        if restarted { continue; }
        if total > 0 && offset < total {
            if !supports_range { return Err(format!("连接中断（已下载 {} / {} 字节，服务器不支持断点续传）", offset, total)); }
            retries += 1; if retries > 5 { return Err("下载流提前结束".into()); } continue;
        }
        break;
    }
    let _ = file.flush(); let _ = file.sync_all();
    let final_size = if known_total > 0 { known_total } else { offset };
    if known_total > 0 && offset != known_total { return Err(format!("文件大小不符：期望 {} 字节，实际 {} 字节", known_total, offset)); }
    verify_checksum(&file_path, &task.checksum)?;
    let _ = tx.send(BgEvent::TaskFinished { id: task.id.clone(), state: TaskState::Completed, error: String::new(), size_bytes: final_size, downloaded: offset, file_path: file_path.clone(), name: task.name.clone() });
    Ok(())
}

// ═══════════════════ HLS（m3u8 + AES-128 解密）═══════════════════
#[derive(Clone, Debug)]
struct HlsSeg { uri: String, seq: u64, key_uri: Option<String>, iv: Option<[u8; 16]> }
#[derive(Clone, Debug)]
struct HlsKey { uri: String, iv: Option<[u8; 16]> }

fn attr_quoted(line: &str, name: &str) -> Option<String> {
    let pat = format!("{name}=\"");
    if let Some(p) = line.find(&pat) { let rest = &line[p + pat.len()..]; return rest.find('"').map(|e| rest[..e].to_string()); }
    let pat2 = format!("{name}=");
    if let Some(p) = line.find(&pat2) { let rest = &line[p + pat2.len()..]; return Some(rest.split(',').next().unwrap_or("").trim().to_string()); }
    None
}
fn attr_num(line: &str, name: &str) -> Option<u64> {
    let pat = format!("{name}=");
    let p = line.find(&pat)?; let rest = &line[p + pat.len()..];
    rest.split(',').next()?.chars().take_while(|c| c.is_ascii_digit()).collect::<String>().parse().ok()
}
fn parse_iv_hex(s: &str) -> Option<[u8; 16]> {
    let t = s.trim().trim_start_matches("0x").trim_start_matches("0X");
    if t.is_empty() || t.len() > 32 { return None; }
    let padded = format!("{:0>32}", t);
    let mut out = [0u8; 16];
    for i in 0..16 { out[i] = u8::from_str_radix(&padded[i * 2..i * 2 + 2], 16).ok()?; }
    Some(out)
}
fn join_url(base: &str, rel: &str) -> String {
    if rel.starts_with("http://") || rel.starts_with("https://") { return rel.to_string(); }
    match reqwest::Url::parse(base).and_then(|b| b.join(rel)) { Ok(u) => u.to_string(), Err(_) => rel.to_string() }
}
fn http_text(client: &Client, url: &str) -> Result<String, String> {
    let resp = client.get(url).timeout(Duration::from_secs(30)).send().map_err(|e| format!("请求播放列表失败: {e}"))?;
    if !resp.status().is_success() { return Err(format!("播放列表返回 HTTP {}", resp.status().as_u16())); }
    resp.text().map_err(|e| format!("读取播放列表失败: {e}"))
}
fn http_bytes(client: &Client, url: &str) -> Result<Vec<u8>, String> {
    let mut last = String::new();
    for attempt in 0..4 {
        match client.get(url).timeout(Duration::from_secs(120)).send() {
            Ok(mut resp) => {
                let st = resp.status();
                if !st.is_success() { last = format!("HTTP {}", st.as_u16()); std::thread::sleep(Duration::from_millis(400 * (attempt + 1) as u64)); continue; }
                let mut data = Vec::new();
                match resp.read_to_end(&mut data) { Ok(_) => return Ok(data), Err(e) => { last = e.to_string(); } }
            }
            Err(e) => { last = e.to_string(); }
        }
        std::thread::sleep(Duration::from_millis(400 * (attempt + 1) as u64));
    }
    Err(format!("请求失败: {last}"))
}

fn parse_media_playlist(text: &str, base_url: &str, media_seq: u64) -> (Vec<HlsSeg>, Option<String>) {
    let mut segs = Vec::new(); let mut seq = media_seq; let mut current_key: Option<HlsKey> = None; let mut init: Option<String> = None;
    let mut expect_seg = false;
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() { continue; }
        if let Some(rest) = line.strip_prefix("#EXT-X-MEDIA-SEQUENCE:") { if let Ok(v) = rest.trim().parse::<u64>() { seq = v; } continue; }
        if line.starts_with("#EXT-X-KEY:") {
            let method = attr_quoted(line, "METHOD").unwrap_or_default();
            if method.eq_ignore_ascii_case("NONE") { current_key = None; }
            else if method.eq_ignore_ascii_case("AES-128") {
                if let Some(uri) = attr_quoted(line, "URI") { let iv = attr_quoted(line, "IV").and_then(|v| parse_iv_hex(&v)); current_key = Some(HlsKey { uri: join_url(base_url, &uri), iv }); }
            }
            continue;
        }
        if line.starts_with("#EXT-X-MAP:") {
            if let Some(uri) = attr_quoted(line, "URI") { init = Some(join_url(base_url, &uri)); }
            continue;
        }
        if line.starts_with("#EXTINF:") { expect_seg = true; continue; }
        if line.starts_with('#') { continue; }
        if expect_seg || !line.starts_with('#') {
            if line.starts_with("http") || line.contains('/') || line.contains('.') || expect_seg {
                let seg = HlsSeg { uri: join_url(base_url, line), seq, key_uri: current_key.as_ref().map(|k| k.uri.clone()), iv: current_key.as_ref().and_then(|k| k.iv) };
                segs.push(seg); seq += 1; expect_seg = false;
            }
        }
    }
    (segs, init)
}

fn resolve_master_playlist(text: &str, base_url: &str) -> Option<String> {
    if !text.contains("#EXT-X-STREAM-INF") { return None; }
    let mut best: Option<(u64, String)> = None; let mut pending_bw: Option<u64> = None;
    for raw in text.lines() {
        let line = raw.trim();
        if line.starts_with("#EXT-X-STREAM-INF") {
            let bw = attr_num(line, "BANDWIDTH").or_else(|| attr_num(line, "AVERAGE-BANDWIDTH")).unwrap_or(0);
            pending_bw = Some(bw);
        } else if !line.starts_with('#') && !line.is_empty() {
            if let Some(bw) = pending_bw.take() {
                let uri = join_url(base_url, line);
                if best.as_ref().map(|(b, _)| bw > *b).unwrap_or(true) { best = Some((bw, uri)); }
            }
        }
    }
    best.map(|(_, u)| u)
}

fn aes128_decrypt(key: &[u8], iv: &[u8], data: &[u8]) -> Result<Vec<u8>, String> {
    if key.len() != 16 { return Err(format!("AES-128 密钥长度错误: {}", key.len())); }
    let mut buf = data.to_vec();
    let dec = cbc::Decryptor::<aes::Aes128>::new_from_slices(key, iv).map_err(|e| format!("AES 初始化失败: {e}"))?;
    let out = dec.decrypt_padded_mut::<Pkcs7>(&mut buf).map_err(|e| format!("AES 解密失败: {e}"))?;
    Ok(out.to_vec())
}

fn run_hls(task: &DownloadTask, settings: &Settings, queue: Option<&QueueConfig>, client: &Client, pause: Arc<AtomicBool>, cancel: Arc<AtomicBool>, tx: &glib::Sender<BgEvent>) -> Result<(), String> {
    let url = if task.final_url.is_empty() { task.url.clone() } else { task.final_url.clone() };
    let first = http_text(client, &url)?;
    let (media_url, media_text) = if let Some(variant) = resolve_master_playlist(&first, &url) {
        let t = http_text(client, &variant)?; (variant, t)
    } else { (url.clone(), first) };
    let media_seq = media_text.lines().find_map(|l| l.trim().strip_prefix("#EXT-X-MEDIA-SEQUENCE:")).and_then(|v| v.trim().parse::<u64>().ok()).unwrap_or(0);
    let (segs, init) = parse_media_playlist(&media_text, &media_url, media_seq);
    if segs.is_empty() { return Err("播放列表中没有可下载的分片".into()); }
    let is_fmp4 = init.is_some() || media_text.contains("#EXT-X-MAP");
    let dir = if task.save_dir.trim().is_empty() { settings.default_save_dir.clone() } else { task.save_dir.clone() };
    std::fs::create_dir_all(&dir).map_err(|e| format!("无法创建保存目录: {e}"))?;
    let mut name = if !task.name.trim().is_empty() { task.name.clone() } else { crate::export::link_name(&url) };
    if !name.to_lowercase().ends_with(".ts") && !name.to_lowercase().ends_with(".mp4") {
        let stem = name.trim_end_matches(".m3u8"); name = format!("{}.{}", if stem.is_empty() { "stream" } else { stem }, if is_fmp4 { "mp4" } else { "ts" });
    }
    let file_path = if !task.file_path.trim().is_empty() { task.file_path.clone() } else {
        let candidate = std::path::Path::new(&dir).join(sanitize_file_name(&name));
        if candidate.exists() && task.hls_done == 0 { unique_path(std::path::Path::new(&dir), &name).to_string_lossy().to_string() } else { candidate.to_string_lossy().to_string() }
    };
    let total_segs = segs.len() as u32;
    let mut done = task.hls_done.min(total_segs);
    let mut bytes_written = task.downloaded_bytes;
    let mut file = if done > 0 { OpenOptions::new().create(true).append(true).read(true).open(&file_path).map_err(|e| format!("打开文件失败: {e}"))? }
        else {
            let mut f = OpenOptions::new().create(true).write(true).truncate(true).open(&file_path).map_err(|e| format!("创建文件失败: {e}"))?;
            if let Some(init_uri) = &init { let data = http_bytes(client, init_uri)?; f.write_all(&data).map_err(|e| e.to_string())?; bytes_written = bytes_written.max(data.len() as u64); }
            f
        };
    let qlimit = queue.map(|q| q.speed_limit_bps).unwrap_or(0);
    send_update(tx, task, TaskState::Downloading, bytes_written, 0, 0, vec![], done, total_segs, &file_path, &name, false, true, &media_url, "application/vnd.apple.mpegurl");
    let mut keys: HashMap<String, Vec<u8>> = HashMap::new();
    let mut prev_t = Instant::now(); let mut prev_bytes = bytes_written;
    while (done as usize) < segs.len() {
        if pause.load(Ordering::SeqCst) { let _ = file.flush(); let _ = file.sync_all(); send_update(tx, task, TaskState::Paused, bytes_written, 0, 0, vec![], done, total_segs, &file_path, &name, false, true, &media_url, "application/vnd.apple.mpegurl"); return Ok(()); }
        if cancel.load(Ordering::SeqCst) { return Ok(()); }
        let seg = &segs[done as usize];
        let mut data = http_bytes(client, &seg.uri)?;
        if let Some(key_uri) = &seg.key_uri {
            let key = if let Some(k) = keys.get(key_uri) { k.clone() } else { let k = http_bytes(client, key_uri)?; if k.len() != 16 { return Err(format!("AES-128 密钥长度异常（{} 字节）", k.len())); } keys.insert(key_uri.clone(), k.clone()); k };
            let iv = if let Some(iv) = seg.iv { iv } else { let mut b = [0u8; 16]; b[8..16].copy_from_slice(&seg.seq.to_be_bytes()); b };
            data = aes128_decrypt(&key, &iv, &data)?;
        }
        throttle(&task.id, &task.queue_id, task.speed_limit_bps, qlimit, settings.global_speed_limit_bps, data.len() as u64);
        file.write_all(&data).map_err(|e| format!("写入分片失败: {e}"))?;
        bytes_written += data.len() as u64;
        done += 1;
        let now = Instant::now(); let dt = now.duration_since(prev_t).as_secs_f64().max(0.001);
        let speed = ((bytes_written.saturating_sub(prev_bytes)) as f64 / dt) as u64;
        prev_t = now; prev_bytes = bytes_written;
        send_update(tx, task, TaskState::Downloading, bytes_written, 0, speed, vec![], done, total_segs, &file_path, &name, false, true, &media_url, "application/vnd.apple.mpegurl");
        if let Some(q) = queue { let _ = q; }
    }
    let _ = file.flush(); let _ = file.sync_all();
    if !task.checksum.trim().is_empty() { verify_checksum(&file_path, &task.checksum)?; }
    let _ = tx.send(BgEvent::TaskFinished { id: task.id.clone(), state: TaskState::Completed, error: String::new(), size_bytes: bytes_written, downloaded: bytes_written, file_path, name });
    Ok(())
}

// ═══════════════════ FTP（PASV + REST 续传，单流）═══════════════════
fn ftp_read_reply(reader: &mut BufReader<TcpStream>) -> Result<(u16, String), String> {
    let mut full = String::new(); let mut code = 0u16;
    for i in 0..100 {
        let mut line = String::new(); let n = reader.read_line(&mut line).map_err(|e| format!("FTP 读取响应失败: {e}"))?;
        if n == 0 { return Err("FTP 连接已关闭".into()); }
        let t = line.trim_end_matches(['\r', '\n']);
        if i == 0 {
            if t.len() < 3 { return Err(format!("FTP 响应格式异常: {t}")); }
            code = t[..3].parse().map_err(|_| format!("FTP 响应码异常: {t}"))?;
        }
        full.push_str(t); full.push('\n');
        if t.len() >= 4 && t.as_bytes()[3] == b' ' { break; }
    }
    Ok((code, full))
}
fn ftp_cmd(reader: &mut BufReader<TcpStream>, writer: &mut TcpStream, cmd: &str, expect: &[u16]) -> Result<(u16, String), String> {
    writer.write_all(format!("{cmd}\r\n").as_bytes()).map_err(|e| format!("FTP 命令发送失败: {e}"))?;
    writer.flush().ok();
    let (code, text) = ftp_read_reply(reader)?;
    if !expect.is_empty() && !expect.contains(&code) { return Err(format!("FTP 命令 {cmd} 返回 {}: {}", code, text.trim())); }
    Ok((code, text))
}

fn parse_ftp_url(url: &str) -> Result<(String, u16, String, String, String), String> {
    let rest = url.strip_prefix("ftp://").ok_or("不是有效的 ftp:// 链接")?;
    let (auth, path_part) = match rest.find('/') { Some(i) => (&rest[..i], &rest[i..]), None => (rest, "/") };
    let (userinfo, hostport) = match auth.rsplit_once('@') { Some((u, h)) => (Some(u), h), None => (None, auth) };
    let (user, pass) = match userinfo { Some(ui) => match ui.split_once(':') { Some((u, p)) => (crate::export::percent_decode(u), crate::export::percent_decode(p)), None => (crate::export::percent_decode(ui), String::new()) }, None => ("anonymous".into(), "fluxdown@".into()) };
    let (host, port) = match hostport.rsplit_once(':') { Some((h, p)) if p.chars().all(|c| c.is_ascii_digit()) => (h.to_string(), p.parse::<u16>().map_err(|_| "FTP 端口无效")?), _ => (hostport.to_string(), 21) };
    if host.is_empty() { return Err("FTP 主机为空".into()); }
    Ok((host, port, user, pass, crate::export::percent_decode(path_part)))
}

fn run_ftp(task: &DownloadTask, settings: &Settings, queue: Option<&QueueConfig>, pause: Arc<AtomicBool>, cancel: Arc<AtomicBool>, tx: &glib::Sender<BgEvent>) -> Result<(), String> {
    let (host, port, user, pass, path) = parse_ftp_url(&task.url)?;
    let (_, file_path) = resolve_paths(task, &crate::export::link_name(&task.url))?;
    let addr = format!("{host}:{port}");
    let timeout = Duration::from_secs(settings.connect_timeout_secs.clamp(5, 120));
    let stream = TcpStream::connect_timeout(&std::net::ToSocketAddrs::to_socket_addrs(&addr).map_err(|e| format!("解析 FTP 主机失败: {e}"))?.next().ok_or("无法解析 FTP 主机")?, timeout).map_err(|e| format!("连接 FTP 失败: {e}"))?;
    stream.set_read_timeout(Some(Duration::from_secs(settings.receive_timeout_secs.clamp(5, 300)))).ok();
    let mut writer = stream.try_clone().map_err(|e| e.to_string())?;
    let mut reader = BufReader::new(stream);
    let (code, text) = ftp_read_reply(&mut reader)?;
    if code != 220 { return Err(format!("FTP 欢迎信息异常: {}", text.trim())); }
    let (user_code, _) = ftp_cmd(&mut reader, &mut writer, &format!("USER {}", user), &[230, 331, 332])?;
    if user_code != 230 { let _ = ftp_cmd(&mut reader, &mut writer, &format!("PASS {}", pass), &[230, 202])?; }
    let _ = ftp_cmd(&mut reader, &mut writer, "TYPE I", &[200])?;
    let mut total = 0u64;
    if let Ok((c, t)) = ftp_cmd(&mut reader, &mut writer, &format!("SIZE {}", path), &[213]) {
        if c == 213 { total = t.split_whitespace().nth(1).and_then(|v| v.parse().ok()).unwrap_or(0); }
    }
    let mut offset = if task.supports_range { task.downloaded_bytes } else { 0 };
    if total > 0 && offset > total { offset = 0; }
    if offset > 0 { if ftp_cmd(&mut reader, &mut writer, &format!("REST {}", offset), &[350]).is_err() { offset = 0; } }
    let (_, pasv_text) = ftp_cmd(&mut reader, &mut writer, "PASV", &[227])?;
    let data_addr = parse_pasv(&pasv_text)?;
    let mut data_stream = TcpStream::connect(data_addr).map_err(|e| format!("连接 FTP 数据端口失败: {e}"))?;
    data_stream.set_read_timeout(Some(Duration::from_secs(settings.receive_timeout_secs.clamp(5, 300)))).ok();
    writer.write_all(format!("RETR {}\r\n", path).as_bytes()).map_err(|e| e.to_string())?;
    let (c, t) = ftp_read_reply(&mut reader)?;
    if c != 150 && c != 125 { return Err(format!("FTP RETR 失败 ({}): {}", c, t.trim())); }
    let mut file = OpenOptions::new().create(true).read(true).write(true).open(&file_path).map_err(|e| format!("打开文件失败: {e}"))?;
    if offset == 0 { file.set_len(0).map_err(|e| e.to_string())?; }
    file.seek(SeekFrom::Start(offset)).map_err(|e| e.to_string())?;
    let qlimit = queue.map(|q| q.speed_limit_bps).unwrap_or(0);
    send_update(tx, task, TaskState::Downloading, offset, total, 0, vec![], 0, 0, &file_path, &task.name, task.supports_range, task.supports_range, &task.url, "");
    let mut buf = vec![0u8; 64 * 1024]; let mut prev_dl = offset; let mut prev_t = Instant::now(); let mut speed = 0u64;
    loop {
        if pause.load(Ordering::SeqCst) { let _ = file.sync_all(); drop(data_stream); drop(writer); send_update(tx, task, TaskState::Paused, offset, total, 0, vec![], 0, 0, &file_path, &task.name, task.supports_range, true, &task.url, ""); return Ok(()); }
        if cancel.load(Ordering::SeqCst) { return Ok(()); }
        match data_stream.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                file.write_all(&buf[..n]).map_err(|e| format!("写入文件失败: {e}"))?; offset += n as u64;
                throttle(&task.id, &task.queue_id, task.speed_limit_bps, qlimit, settings.global_speed_limit_bps, n as u64);
                let now = Instant::now(); let dt = now.duration_since(prev_t).as_secs_f64();
                if dt >= 0.28 { speed = ((offset.saturating_sub(prev_dl)) as f64 / dt) as u64; prev_dl = offset; prev_t = now; send_update(tx, task, TaskState::Downloading, offset, total, speed, vec![], 0, 0, &file_path, &task.name, true, true, &task.url, ""); }
            }
            Err(e) => { let msg = e.to_string(); if msg.contains("timed out") || msg.contains("WouldBlock") { continue; } return Err(format!("FTP 数据读取失败: {e}")); }
        }
    }
    drop(data_stream);
    let mut _finish = String::new(); if let Ok((c, t)) = ftp_read_reply(&mut reader) { if c >= 400 { return Err(format!("FTP 传输未成功完成: {}", t.trim())); } _finish = t; }
    let _ = writer.write_all(b"QUIT\r\n");
    let _ = file.flush(); let _ = file.sync_all();
    let final_size = if total > 0 { total } else { offset };
    verify_checksum(&file_path, &task.checksum)?;
    let _ = tx.send(BgEvent::TaskFinished { id: task.id.clone(), state: TaskState::Completed, error: String::new(), size_bytes: final_size, downloaded: offset, file_path, name: task.name.clone() });
    Ok(())
}
fn parse_pasv(text: &str) -> Result<std::net::SocketAddr, String> {
    let open = text.find('(').ok_or("FTP PASV 响应缺少括号")?; let close = text[open..].find(')').ok_or("FTP PASV 响应缺少右括号")? + open;
    let nums: Vec<u8> = text[open + 1..close].split(',').filter_map(|v| v.trim().parse::<u8>().ok()).collect();
    if nums.len() != 6 { return Err("FTP PASV 地址解析失败".into()); }
    let ip = format!("{}.{}.{}.{}", nums[0], nums[1], nums[2], nums[3]);
    let port = (nums[4] as u16) * 256 + nums[5] as u16;
    let addr: std::net::SocketAddr = format!("{ip}:{port}").parse().map_err(|e| format!("FTP 数据地址无效: {e}"))?;
    Ok(addr)
}


#[cfg(test)]
mod engine_tests {
    use super::*;

    #[test]
    fn media_playlist_aes_map_and_master() {
        let media = "#EXTM3U\n#EXT-X-VERSION:7\n#EXT-X-MEDIA-SEQUENCE:10\n#EXT-X-KEY:METHOD=AES-128,URI=\"keys/k1.key\",IV=0x0000000000000000000000000000000a\n#EXT-X-MAP:URI=\"init.mp4\"\n#EXTINF:4.0,\nseg0.m4s\n#EXTINF:4.0,\nseg1.m4s\n#EXT-X-KEY:METHOD=NONE\n#EXTINF:2.0,\nhttps://cdn.example.com/seg2.m4s\n";
        let (segs, init) = crate::engine::parse_media_playlist(media, "https://example.com/hls/index.m3u8", 0);
        assert_eq!(segs.len(), 3);
        assert_eq!(segs[0].seq, 10);
        assert_eq!(segs[0].uri, "https://example.com/hls/seg0.m4s");
        assert_eq!(segs[0].key_uri.as_deref(), Some("https://example.com/hls/keys/k1.key"));
        assert_eq!(segs[0].iv.unwrap()[15], 10);
        assert_eq!(init.as_deref(), Some("https://example.com/hls/init.mp4"));
        assert_eq!(segs[1].seq, 11);
        assert_eq!(segs[2].seq, 12);
        assert!(segs[2].key_uri.is_none());
        let master = "#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=800000,RESOLUTION=640x360\nlow/index.m3u8\n#EXT-X-STREAM-INF:BANDWIDTH=2500000,RESOLUTION=1280x720\nhttps://cdn.example.com/high.m3u8\n#EXT-X-STREAM-INF:BANDWIDTH=1200000\nmid.m3u8\n";
        assert_eq!(crate::engine::resolve_master_playlist(master, "https://example.com/v/master.m3u8").as_deref(), Some("https://cdn.example.com/high.m3u8"));
        assert!(crate::engine::resolve_master_playlist(media, "https://example.com/hls/index.m3u8").is_none());
    }
    #[test]
    fn aes128_decrypt_roundtrip_and_iv() {
        use aes::cipher::{block_padding::Pkcs7, BlockEncryptMut, KeyIvInit};
        let key = b"0123456789abcdef"; let iv = [0u8; 16];
        let enc = cbc::Encryptor::<aes::Aes128>::new_from_slices(key, &iv).unwrap();
        let mut buf = [0u8; 48]; let msg = b"hello fluxdown hls segment"; buf[..msg.len()].copy_from_slice(msg);
        let ct = enc.encrypt_padded_mut::<Pkcs7>(&mut buf, msg.len()).unwrap().to_vec();
        let pt = crate::engine::aes128_decrypt(key, &iv, &ct).unwrap();
        assert_eq!(pt, b"hello fluxdown hls segment");
        assert!(crate::engine::aes128_decrypt(b"short", &iv, &ct).is_err());
        assert_eq!(crate::engine::parse_iv_hex("0x1a").unwrap()[15], 0x1a);
    }
}
