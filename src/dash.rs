//! 原生 DASH (MPD) 下载引擎（并入自 lensing-native，按 FluxDown 任务模型适配）
//! 支持 SegmentTemplate(duration / SegmentTimeline)、SegmentList、SegmentBase、多级 BaseURL；
//! 自动选择最高带宽视频轨 + 音频轨并行下载，ffmpeg -c copy 合并 MP4；分片目录 `<输出>.dashparts` 支持断点续传。
use crate::events::BgEvent;
use crate::model::*;
use roxmltree::{Document, Node};
use std::collections::VecDeque;
use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Clone, Debug)]
struct SegRef { url: String, range: Option<(u64, u64)> }
#[derive(Clone, Debug)]
struct TrackSpec { kind: &'static str, init_url: Option<String>, init_range: Option<(u64, u64)>, segs: Vec<SegRef> }

fn child<'a, 'input>(node: Node<'a, 'input>, name: &str) -> Option<Node<'a, 'input>> {
    node.children().find(|n| n.is_element() && n.tag_name().name().eq_ignore_ascii_case(name))
}
fn attr_ci<'a>(node: Node<'a, '_>, name: &str) -> Option<&'a str> {
    node.attributes().find(|a| a.name().eq_ignore_ascii_case(name)).map(|a| a.value())
}
fn direct_children<'a, 'input>(node: Node<'a, 'input>, name: &str) -> Vec<Node<'a, 'input>> {
    node.children().filter(|n| n.is_element() && n.tag_name().name().eq_ignore_ascii_case(name)).collect()
}
fn join_base(base: &str, rel: &str) -> Result<String, String> {
    if rel.trim().is_empty() { return Ok(base.to_string()); }
    if let Ok(u) = url::Url::parse(rel) { return Ok(u.to_string()); }
    url::Url::parse(base).and_then(|b| b.join(rel)).map(|u| u.to_string()).map_err(|e| format!("无效 BaseURL/分片地址 {}: {}", rel, e))
}
fn node_base(node: Node, mpd_url: &str) -> String {
    let mut chain = Vec::new(); let mut cur = Some(node);
    while let Some(n) = cur { if n.is_element() { chain.push(n); } cur = n.parent(); }
    chain.reverse();
    let mut base = mpd_url.to_string();
    for n in chain {
        if let Some(b) = child(n, "BaseURL") {
            if let Some(t) = b.text() { let t = t.trim(); if !t.is_empty() { if let Ok(j) = join_base(&base, t) { base = j; } } }
        }
    }
    base
}
fn parse_iso_duration(s: &str) -> Option<f64> {
    let s = s.trim();
    if !s.starts_with('P') { return s.parse::<f64>().ok(); }
    let mut total = 0.0; let mut num = String::new(); let mut in_time = false;
    for ch in s.chars().skip(1) {
        if ch == 'T' { in_time = true; continue; }
        if ch.is_ascii_digit() || ch == '.' { num.push(ch); continue; }
        let v: f64 = num.parse().ok()?; num.clear();
        match ch { 'D' => total += v * 86400.0, 'H' if in_time => total += v * 3600.0, 'M' if in_time => total += v * 60.0, 'S' if in_time => total += v, _ => {} }
    }
    Some(total)
}
fn expand_template(tpl: &str, rep_id: &str, bandwidth: u64, number: Option<u64>, time: Option<u64>) -> String {
    let mut out = String::new(); let chars: Vec<char> = tpl.chars().collect(); let mut i = 0;
    while i < chars.len() {
        if chars[i] == '$' {
            if i + 1 < chars.len() && chars[i + 1] == '$' { out.push('$'); i += 2; continue; }
            if let Some(end_rel) = chars[i + 1..].iter().position(|&c| c == '$') {
                let token: String = chars[i + 1..i + 1 + end_rel].iter().collect();
                let (name, fmt) = match token.split_once('%') { Some((a, b)) => (a.to_string(), Some(b.to_string())), None => (token.clone(), None) };
                let width = fmt.as_deref().and_then(|f| { let f = f.trim_end_matches('d'); f.strip_prefix('0').or(Some(f)).and_then(|x| x.parse::<usize>().ok()) }).unwrap_or(0);
                let val = match name.as_str() {
                    "RepresentationID" => Some(rep_id.to_string()), "Bandwidth" => Some(bandwidth.to_string()),
                    "Number" => number.map(|v| if width > 0 { format!("{:0width$}", v, width = width) } else { v.to_string() }),
                    "Time" => time.map(|v| if width > 0 { format!("{:0width$}", v, width = width) } else { v.to_string() }), _ => None,
                };
                if let Some(v) = val { out.push_str(&v); } else { out.push('$'); out.push_str(&token); out.push('$'); }
                i = i + 1 + end_rel + 1; continue;
            }
        }
        out.push(chars[i]); i += 1;
    }
    out
}
fn parse_media_range(s: Option<&str>) -> Option<(u64, u64)> {
    let s = s?.trim(); let (a, b) = s.split_once('-')?;
    let start = a.trim().parse::<u64>().ok()?; let end = b.trim().parse::<u64>().ok()?;
    if end < start { None } else { Some((start, end)) }
}
fn parse_track(rep: Node, kind: &'static str, mpd_url: &str, period_dur_sec: f64) -> Result<TrackSpec, String> {
    let base = node_base(rep, mpd_url);
    let rep_id = attr_ci(rep, "id").unwrap_or("").to_string();
    let bandwidth = attr_ci(rep, "bandwidth").and_then(|s| s.parse::<u64>().ok()).unwrap_or(0);
    let adapt = rep.parent_element();
    let template = direct_children(rep, "SegmentTemplate").into_iter().next().or_else(|| adapt.and_then(|a| direct_children(a, "SegmentTemplate").into_iter().next()));
    let seglist = direct_children(rep, "SegmentList").into_iter().next().or_else(|| adapt.and_then(|a| direct_children(a, "SegmentList").into_iter().next()));
    let segbase = direct_children(rep, "SegmentBase").into_iter().next().or_else(|| adapt.and_then(|a| direct_children(a, "SegmentBase").into_iter().next()));
    if let Some(tp) = template {
        let media_tpl = attr_ci(tp, "media").ok_or_else(|| "SegmentTemplate 缺少 media 属性".to_string())?.to_string();
        let timescale = attr_ci(tp, "timescale").and_then(|s| s.parse::<u64>().ok()).unwrap_or(1).max(1);
        let start_number = attr_ci(tp, "startNumber").and_then(|s| s.parse::<u64>().ok()).unwrap_or(1);
        let pto = attr_ci(tp, "presentationTimeOffset").and_then(|s| s.parse::<u64>().ok()).unwrap_or(0);
        let mut init_url = None;
        if let Some(init_tpl) = attr_ci(tp, "initialization") {
            let expanded = expand_template(init_tpl, &rep_id, bandwidth, Some(start_number), Some(0));
            init_url = Some(join_base(&base, &expanded)?);
        }
        let mut segs: Vec<SegRef> = Vec::new(); let mut guard = 0usize;
        if let Some(tl) = child(tp, "SegmentTimeline") {
            let mut cur_t: i64 = -1; let mut number = start_number;
            for s in direct_children(tl, "S") {
                let d = attr_ci(s, "d").and_then(|x| x.parse::<u64>().ok()).unwrap_or(0);
                if d == 0 { continue; }
                if let Some(t) = attr_ci(s, "t").and_then(|x| x.parse::<u64>().ok()) { cur_t = t as i64; }
                if cur_t < 0 { cur_t = 0; }
                let r_attr = attr_ci(s, "r").and_then(|x| x.parse::<i64>().ok()).unwrap_or(0);
                let repeats: u64 = if r_attr >= 0 { r_attr as u64 + 1 } else {
                    let end_units = (period_dur_sec * timescale as f64).round() as i64;
                    if end_units > cur_t { (((end_units - cur_t + d as i64 - 1) / d as i64).max(1)) as u64 } else { 1 }
                };
                for _ in 0..repeats.min(500_000) {
                    guard += 1; if guard > 500_000 { break; }
                    let time = cur_t as u64;
                    let expanded = expand_template(&media_tpl, &rep_id, bandwidth, Some(number), Some(time));
                    segs.push(SegRef { url: join_base(&base, &expanded)?, range: None });
                    number += 1; cur_t += d as i64;
                }
            }
        } else if let Some(dur) = attr_ci(tp, "duration").and_then(|x| x.parse::<u64>().ok()).filter(|d| *d > 0) {
            let end_number = attr_ci(tp, "endNumber").and_then(|x| x.parse::<u64>().ok());
            let count = if let Some(en) = end_number { en.saturating_sub(start_number) + 1 }
                else if period_dur_sec > 0.0 { ((period_dur_sec * timescale as f64) / dur as f64).ceil().max(1.0) as u64 } else { 0 };
            if count == 0 { return Err("DASH SegmentTemplate 缺少 duration 与 period duration".into()); }
            let use_time = media_tpl.contains("$Time");
            for i in 0..count.min(500_000) {
                let number = start_number + i;
                let time = if use_time { pto.saturating_add(i * dur) } else { pto };
                let expanded = expand_template(&media_tpl, &rep_id, bandwidth, Some(number), Some(time));
                segs.push(SegRef { url: join_base(&base, &expanded)?, range: None });
            }
        } else { return Err("DASH SegmentTemplate 缺少 duration / SegmentTimeline".into()); }
        return Ok(TrackSpec { kind, init_url, init_range: None, segs });
    }
    if let Some(sl) = seglist {
        let mut init_url = None; let mut init_range = None;
        if let Some(init) = child(sl, "Initialization") {
            if let Some(su) = attr_ci(init, "sourceURL") { init_url = Some(join_base(&base, su)?); }
            init_range = parse_media_range(attr_ci(init, "range"));
        }
        let mut segs = Vec::new();
        for su in direct_children(sl, "SegmentURL") {
            let media = attr_ci(su, "media").map(|s| s.to_string()).unwrap_or_default();
            let url = if media.is_empty() { base.clone() } else { join_base(&base, &media)? };
            let range = parse_media_range(attr_ci(su, "mediaRange"));
            segs.push(SegRef { url, range });
        }
        if segs.is_empty() { segs.push(SegRef { url: base.clone(), range: None }); }
        return Ok(TrackSpec { kind, init_url, init_range, segs });
    }
    if let Some(sb) = segbase {
        let init = child(sb, "Initialization").and_then(|i| parse_media_range(attr_ci(i, "range")));
        return Ok(TrackSpec { kind, init_url: Some(base.clone()), init_range: init, segs: vec![SegRef { url: base, range: None }] });
    }
    Ok(TrackSpec { kind, init_url: None, init_range: None, segs: vec![SegRef { url: base, range: None }] })
}

#[derive(Clone)]
struct Job { url: String, range: Option<(u64, u64)>, dest: PathBuf }
struct Shared {
    client: reqwest::blocking::Client,
    task_id: String, queue_id: String,
    task_limit: u64, queue_limit: u64, global_limit: u64,
    done_bytes: AtomicU64, completed: AtomicU64, total_jobs: u64,
    failure: Mutex<Option<String>>, stop: AtomicBool,
    pause: Arc<AtomicBool>, cancel: Arc<AtomicBool>,
}

fn fetch_job(sh: &Shared, job: &Job) -> Result<u64, String> {
    if let Ok(md) = std::fs::metadata(&job.dest) { if md.len() > 0 { return Ok(0); } }
    let tmp = job.dest.with_extension("part");
    let mut last = String::new();
    for attempt in 0..=4 {
        if sh.cancel.load(Ordering::SeqCst) || sh.pause.load(Ordering::SeqCst) || sh.stop.load(Ordering::Relaxed) { return Err("已暂停".into()); }
        let mut req = sh.client.get(&job.url);
        if let Some((a, b)) = job.range { req = req.header(reqwest::header::RANGE, format!("bytes={}-{}", a, b)); }
        match req.send() {
            Ok(mut resp) => {
                let st = resp.status();
                if st.is_success() {
                    let mut f = match File::create(&tmp) { Ok(f) => f, Err(e) => return Err(format!("无法写入分片: {e}")) };
                    let mut buf = [0u8; 64 * 1024];
                    loop {
                        if sh.cancel.load(Ordering::SeqCst) || sh.pause.load(Ordering::SeqCst) || sh.stop.load(Ordering::Relaxed) { let _ = std::fs::remove_file(&tmp); return Err("已暂停".into()); }
                        match resp.read(&mut buf) {
                            Ok(0) => break,
                            Ok(n) => {
                                f.write_all(&buf[..n]).map_err(|e| format!("写入分片失败: {e}"))?;
                                let n64 = n as u64;
                                sh.done_bytes.fetch_add(n64, Ordering::Relaxed);
                                crate::engine::apply_limit(&format!("task:{}", sh.task_id), sh.task_limit, n64);
                                crate::engine::apply_limit(&format!("queue:{}", sh.queue_id), sh.queue_limit, n64);
                                crate::engine::apply_limit("global", sh.global_limit, n64);
                            }
                            Err(e) => { last = format!("读取失败: {e}"); break; }
                        }
                    }
                    drop(f);
                    if last.is_empty() {
                        if let Some((a, b)) = job.range {
                            let want = b - a + 1;
                            let got = std::fs::metadata(&tmp).map(|m| m.len()).unwrap_or(0);
                            if got != want { last = format!("byte-range 响应长度不符（{got} / {want}）"); let _ = std::fs::remove_file(&tmp); }
                        }
                        if last.is_empty() {
                            if let Err(e) = std::fs::rename(&tmp, &job.dest) { return Err(format!("保存分片失败: {e}")); }
                            let got = std::fs::metadata(&job.dest).map(|m| m.len()).unwrap_or(0);
                            return Ok(got);
                        }
                    } else { let _ = std::fs::remove_file(&tmp); }
                } else if st.is_client_error() && st.as_u16() != 408 && st.as_u16() != 429 { last = format!("HTTP {}", st.as_u16()); break; }
                else { last = format!("HTTP {}", st.as_u16()); }
            }
            Err(e) => last = format!("请求失败: {e}"),
        }
        if attempt < 4 { std::thread::sleep(Duration::from_millis(300 * (1u64 << attempt))); }
    }
    Err(format!("DASH 分片下载失败: {last}"))
}

fn concat_track(state_dir: &Path, spec: &TrackSpec, dest: &Path) -> Result<(), String> {
    let mut out = File::create(dest).map_err(|e| format!("无法创建轨道文件: {e}"))?;
    let mut buf = vec![0u8; 512 * 1024];
    let init_path = state_dir.join(format!("{}-init.bin", spec.kind));
    if spec.init_url.is_some() && init_path.is_file() {
        let mut f = File::open(&init_path).map_err(|e| e.to_string())?;
        loop { let n = f.read(&mut buf).map_err(|e| e.to_string())?; if n == 0 { break; } out.write_all(&buf[..n]).map_err(|e| e.to_string())?; }
    }
    for i in 0..spec.segs.len() {
        let fp = state_dir.join(format!("{}-{:05}.bin", spec.kind, i));
        let mut f = File::open(&fp).map_err(|e| format!("缺少分片 {}: {e}", fp.display()))?;
        loop { let n = f.read(&mut buf).map_err(|e| e.to_string())?; if n == 0 { break; } out.write_all(&buf[..n]).map_err(|e| e.to_string())?; }
    }
    out.flush().ok(); Ok(())
}

fn ffmpeg_merge(video: &Path, audio: &Path, out: &Path) -> bool {
    let _ = std::fs::remove_file(out);
    let ok = Command::new("ffmpeg").args(["-hide_banner", "-loglevel", "error", "-y"]).arg("-i").arg(video).arg("-i").arg(audio)
        .args(["-map", "0:v:0?", "-map", "1:a:0?", "-c", "copy", "-movflags", "+faststart"]).arg(out).status().map(|s| s.success()).unwrap_or(false);
    ok && out.metadata().map(|m| m.len() > 0).unwrap_or(false)
}

fn sanitize_name(name: &str) -> String {
    let base = name.rsplit(['/', '\\']).next().unwrap_or(name).trim();
    let cleaned: String = base.chars().map(|c| if c.is_control() || matches!(c, ':' | '*' | '?' | '"' | '<' | '>' | '|') { '_' } else { c }).collect();
    if cleaned.is_empty() { "video.mp4".into() } else { cleaned }
}

pub fn run_dash(task: &DownloadTask, settings: &Settings, queue: Option<&QueueConfig>, client: &reqwest::blocking::Client, pause: Arc<AtomicBool>, cancel: Arc<AtomicBool>, tx: &glib::Sender<BgEvent>) -> Result<(), String> {
    let url = task.url.trim();
    let resp = client.get(url).timeout(Duration::from_secs(settings.receive_timeout_secs.clamp(10, 120))).send().map_err(|e| format!("获取 MPD 失败: {e}"))?;
    if !resp.status().is_success() { return Err(format!("MPD 返回 HTTP {}", resp.status().as_u16())); }
    let mpd_url = resp.url().to_string();
    let text = resp.text().map_err(|e| format!("读取 MPD 失败: {e}"))?;
    let doc = Document::parse(&text).map_err(|e| format!("MPD 解析失败: {e}"))?;
    let root = doc.root_element();
    if !root.tag_name().name().eq_ignore_ascii_case("MPD") { return Err("不是有效的 MPD 文档".into()); }
    let mpd_dur = attr_ci(root, "mediaPresentationDuration").and_then(parse_iso_duration);
    let period = direct_children(root, "Period").into_iter().next().ok_or("MPD 中没有 Period")?;
    let period_dur = attr_ci(period, "duration").and_then(parse_iso_duration).or(mpd_dur).unwrap_or(0.0);
    let mut best_video: Option<(u64, Node)> = None; let mut best_audio: Option<(u64, Node)> = None; let mut fallback_rep: Option<Node> = None;
    for adapt in direct_children(period, "AdaptationSet") {
        let act = attr_ci(adapt, "contentType").unwrap_or("").to_ascii_lowercase();
        for rep in direct_children(adapt, "Representation") {
            let mime = attr_ci(rep, "mimeType").or_else(|| attr_ci(adapt, "mimeType")).unwrap_or("").to_ascii_lowercase();
            let bw = attr_ci(rep, "bandwidth").and_then(|s| s.parse::<u64>().ok()).unwrap_or(0);
            if fallback_rep.is_none() { fallback_rep = Some(rep); }
            let is_audio = mime.starts_with("audio/") || act == "audio" || (mime.is_empty() && act.is_empty() && attr_ci(rep, "audioSamplingRate").is_some());
            let is_video = mime.starts_with("video/") || act == "video" || (mime.is_empty() && attr_ci(rep, "width").is_some());
            if is_audio { if best_audio.as_ref().map(|(b, _)| bw > *b).unwrap_or(true) { best_audio = Some((bw, rep)); } }
            else if is_video { if best_video.as_ref().map(|(b, _)| bw > *b).unwrap_or(true) { best_video = Some((bw, rep)); } }
            else if best_video.is_none() && best_audio.is_none() { if best_video.as_ref().map(|(b, _)| bw > *b).unwrap_or(true) { best_video = Some((bw, rep)); } }
        }
    }
    let mut specs: Vec<TrackSpec> = Vec::new();
    if let Some((_, rep)) = best_video { specs.push(parse_track(rep, "video", &mpd_url, period_dur)?); }
    if let Some((_, rep)) = best_audio { specs.push(parse_track(rep, "audio", &mpd_url, period_dur)?); }
    if specs.is_empty() { if let Some(rep) = fallback_rep { specs.push(parse_track(rep, "video", &mpd_url, period_dur)?); } }
    if specs.is_empty() || specs.iter().all(|s| s.segs.is_empty()) { return Err("MPD 中没有可下载的分段".into()); }

    let dir = if task.save_dir.trim().is_empty() { settings.default_save_dir.clone() } else { task.save_dir.clone() };
    std::fs::create_dir_all(&dir).map_err(|e| format!("无法创建保存目录: {e}"))?;
    let dir_p = Path::new(&dir);
    let fallback_name = crate::export::link_name(&mpd_url);
    let mut name = sanitize_name(if task.name.trim().is_empty() { &fallback_name } else { &task.name });
    if name.to_lowercase().ends_with(".mpd") { name.truncate(name.len() - 4); }
    if !name.to_lowercase().ends_with(".mp4") { name.push_str(".mp4"); }
    let output = if !task.file_path.trim().is_empty() { PathBuf::from(&task.file_path) } else {
        let cand = dir_p.join(&name);
        if cand.exists() && task.hls_done == 0 { crate::engine::unique_path(dir_p, &name) } else { cand }
    };
    let state_dir = PathBuf::from(format!("{}.dashparts", output.to_string_lossy()));
    std::fs::create_dir_all(&state_dir).map_err(|e| format!("无法创建 DASH 分片目录: {e}"))?;

    let mut jobs: Vec<Job> = Vec::new();
    for spec in &specs {
        if let Some(init) = &spec.init_url {
            if !(spec.init_range.is_none() && spec.segs.len() == 1 && spec.segs[0].range.is_none()) {
                jobs.push(Job { url: init.clone(), range: spec.init_range, dest: state_dir.join(format!("{}-init.bin", spec.kind)) });
            }
        }
        for (i, seg) in spec.segs.iter().enumerate() { jobs.push(Job { url: seg.url.clone(), range: seg.range, dest: state_dir.join(format!("{}-{:05}.bin", spec.kind, i)) }); }
    }
    let total_jobs = jobs.len() as u64;
    let mut remaining: VecDeque<usize> = VecDeque::new(); let mut already = 0u64; let mut done0 = 0u64;
    for (i, j) in jobs.iter().enumerate() {
        if let Ok(md) = std::fs::metadata(&j.dest) { if md.len() > 0 { already += 1; done0 += md.len(); } else { remaining.push_back(i); } } else { remaining.push_back(i); }
    }
    let sh = Arc::new(Shared {
        client: client.clone(), task_id: task.id.clone(), queue_id: task.queue_id.clone(),
        task_limit: task.speed_limit_bps, queue_limit: queue.map(|q| q.speed_limit_bps).unwrap_or(0), global_limit: settings.global_speed_limit_bps,
        done_bytes: AtomicU64::new(done0), completed: AtomicU64::new(already), total_jobs,
        failure: Mutex::new(None), stop: AtomicBool::new(false), pause: pause.clone(), cancel: cancel.clone(),
    });
    let out_str = output.to_string_lossy().to_string();

    let send_prog = |state: TaskState, done: u64, comp: u64, speed: u64, tx: &glib::Sender<BgEvent>| {
        let _ = tx.send(BgEvent::TaskUpdate { id: task.id.clone(), state, downloaded: done, size_bytes: 0, speed_bps: speed, segments: vec![], hls_done: comp as u32, hls_total: total_jobs as u32, file_path: out_str.clone(), name: output.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or(name.clone()), supports_range: false, resumable: true, final_url: mpd_url.clone(), content_type: "application/dash+xml".into() });
    };
    send_prog(TaskState::Downloading, done0, already, 0, tx);
    let mon = { let sh = sh.clone(); let tx = tx.clone(); let task_id = task.id.clone(); let out_s = out_str.clone(); let fname = output.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default(); let murl = mpd_url.clone();
        std::thread::spawn(move || {
            let mut last_bytes = sh.done_bytes.load(Ordering::Relaxed); let mut last_t = Instant::now();
            while !sh.stop.load(Ordering::Relaxed) {
                std::thread::sleep(Duration::from_millis(400));
                if sh.stop.load(Ordering::Relaxed) { break; }
                let now = Instant::now(); let db = sh.done_bytes.load(Ordering::Relaxed);
                let dt = now.duration_since(last_t).as_secs_f64().max(0.05);
                let speed = ((db.saturating_sub(last_bytes)) as f64 / dt) as u64;
                last_bytes = db; last_t = now;
                let _ = tx.send(BgEvent::TaskUpdate { id: task_id.clone(), state: TaskState::Downloading, downloaded: db, size_bytes: 0, speed_bps: speed, segments: vec![], hls_done: sh.completed.load(Ordering::Relaxed) as u32, hls_total: sh.total_jobs as u32, file_path: out_s.clone(), name: fname.clone(), supports_range: false, resumable: true, final_url: murl.clone(), content_type: "application/dash+xml".into() });
            }
        })
    };
    let queue_arc = Arc::new(Mutex::new(remaining));
    let workers = (task.connections.clamp(1, 32) as usize).min(jobs.len().max(1)).max(1);
    std::thread::scope(|scope| {
        for _ in 0..workers {
            let sh = sh.clone(); let q = queue_arc.clone(); let jobs_ref = &jobs;
            scope.spawn(move || loop {
                if sh.stop.load(Ordering::Relaxed) || sh.pause.load(Ordering::SeqCst) || sh.cancel.load(Ordering::SeqCst) { break; }
                let idx = { q.lock().ok().and_then(|mut g| g.pop_front()) };
                let Some(idx) = idx else { break; };
                match fetch_job(&sh, &jobs_ref[idx]) {
                    Ok(_) => { sh.completed.fetch_add(1, Ordering::Relaxed); }
                    Err(e) => {
                        if sh.pause.load(Ordering::SeqCst) || sh.cancel.load(Ordering::SeqCst) { break; }
                        if let Ok(mut g) = sh.failure.lock() { if g.is_none() { *g = Some(e); } }
                        sh.stop.store(true, Ordering::Relaxed); break;
                    }
                }
            });
        }
    });
    sh.stop.store(true, Ordering::Relaxed);
    let _ = mon.join();
    if cancel.load(Ordering::SeqCst) { return Ok(()); }
    if pause.load(Ordering::SeqCst) { send_prog(TaskState::Paused, sh.done_bytes.load(Ordering::Relaxed), sh.completed.load(Ordering::Relaxed), 0, tx); return Ok(()); }
    if let Ok(mut g) = sh.failure.lock() { if let Some(e) = g.take() { return Err(e); } }

    let mut tracks: Vec<(&str, PathBuf)> = Vec::new();
    for spec in &specs {
        let track_path = state_dir.join(format!("{}.track", spec.kind));
        concat_track(&state_dir, spec, &track_path)?;
        tracks.push((spec.kind, track_path));
    }
    let final_path: String;
    if tracks.len() == 1 {
        let _ = std::fs::remove_file(&output);
        std::fs::rename(&tracks[0].1, &output).map_err(|e| format!("保存 DASH 输出失败: {e}"))?;
        final_path = output.to_string_lossy().to_string();
    } else {
        let video = tracks.iter().find(|(k, _)| *k == "video").map(|(_, p)| p.clone()).unwrap_or_else(|| tracks[0].1.clone());
        let audio = tracks.iter().find(|(k, _)| *k == "audio").map(|(_, p)| p.clone()).unwrap_or_else(|| tracks[1].1.clone());
        if ffmpeg_merge(&video, &audio, &output) {
            final_path = output.to_string_lossy().to_string();
        } else {
            let stem = output.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "video".into());
            let audio_out = output.with_file_name(format!("{stem}.audio.m4a"));
            let _ = std::fs::remove_file(&output);
            std::fs::rename(&video, &output).map_err(|e| format!("保存 DASH 视频失败: {e}"))?;
            let _ = std::fs::remove_file(&audio_out);
            std::fs::rename(&audio, &audio_out).map_err(|e| format!("保存 DASH 音频失败: {e}"))?;
            final_path = output.to_string_lossy().to_string();
        }
    }
    let size = std::fs::metadata(&final_path).map(|m| m.len()).unwrap_or(0);
    if !task.checksum.trim().is_empty() { crate::engine::verify_checksum(&final_path, &task.checksum)?; }
    let _ = std::fs::remove_dir_all(&state_dir);
    send_prog(TaskState::Downloading, size, total_jobs, 0, tx);
    let _ = tx.send(BgEvent::TaskFinished { id: task.id.clone(), state: TaskState::Completed, error: String::new(), size_bytes: size, downloaded: size, file_path: final_path, name: output.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or(name) });
    Ok(())
}
