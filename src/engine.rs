//! 同步引擎：B站源枚举 -> 原生下载（渐进 MP4 / DASH 音频）-> NFO/封面/弹幕 ASS -> 移动云盘 139 分片上传
//! 队列处理（删除 / 弹幕刷新）与通知。语义对齐上游 scripts/sync.py，但不依赖 yt-dlp / Python / Cloudflare。
use crate::bili::{BiliClient, BiliItem, ViewInfo};
use crate::cloud139::Cloud139;
use crate::danmaku;
use crate::model::*;
use crate::nfo::{self, VideoInfo};
use serde_json::{json, Value};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub enum UiMsg { Toast(String, bool), Reload }

pub struct AppCtx {
    pub state: Arc<Mutex<AppState>>,
    pub tx: Sender<UiMsg>,
    pub dirty: Arc<AtomicBool>,
    pub running: Arc<AtomicBool>,
    pub cancel: Arc<AtomicBool>,
}
impl AppCtx {
    pub fn new(st: AppState, tx: Sender<UiMsg>) -> Arc<Self> {
        Arc::new(Self { state: Arc::new(Mutex::new(st)), tx, dirty: Arc::new(AtomicBool::new(false)),
            running: Arc::new(AtomicBool::new(false)), cancel: Arc::new(AtomicBool::new(false)) })
    }
    pub fn mark_dirty(&self) { self.dirty.store(true, Ordering::SeqCst); }
    pub fn toast(&self, msg: impl Into<String>, bad: bool) { let _ = self.tx.send(UiMsg::Toast(msg.into(), bad)); }
    pub fn save(&self) { if let Ok(st) = self.state.lock() { if let Err(e) = save_state(&st) { let _ = self.tx.send(UiMsg::Toast(format!("保存配置失败: {}", e), true)); } } self.mark_dirty(); }
    pub fn is_running(&self) -> bool { self.running.load(Ordering::SeqCst) }
}

fn bili_base() -> String { std::env::var("BILI_SYNC_BILI_BASE").ok().filter(|s| !s.trim().is_empty()).unwrap_or_else(|| "https://api.bilibili.com".into()) }

struct Logger<'a> { ctx: &'a Arc<AppCtx>, job_id: u64 }
impl<'a> Logger<'a> {
    fn log(&self, level: &str, msg: impl Into<String>) {
        let msg = msg.into();
        let now = now_str();
        if let Ok(mut st) = self.ctx.state.lock() {
            st.add_log(level, Some(self.job_id), msg.clone());
            let _ = save_state(&st);
        }
        let dir = logs_dir(); let _ = fs::create_dir_all(&dir);
        if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(dir.join(format!("job-{}.log", self.job_id))) {
            let _ = writeln!(f, "{} [{}] {}", now, level.to_uppercase(), msg);
        }
        self.ctx.mark_dirty();
    }
    fn progress(&self, text: &str, cur: i64, total: i64) {
        if let Ok(mut st) = self.ctx.state.lock() {
            if let Some(j) = st.jobs.iter_mut().find(|j| j.id == self.job_id) { j.progress_text = text.to_string(); j.progress_current = cur; j.progress_total = total; }
        }
        self.ctx.mark_dirty();
    }
}
fn job_running(st: &AppState, id: u64) -> bool { st.jobs.iter().any(|j| j.id == id && j.status == "running") }

pub fn trigger_sync(ctx: &Arc<AppCtx>, trigger: &str) -> Result<u64, String> {
    if ctx.running.swap(true, Ordering::SeqCst) { return Err("同步任务正在运行中".into()); }
    ctx.cancel.store(false, Ordering::SeqCst);
    let job_id = {
        let mut st = ctx.state.lock().map_err(|_| "状态锁失败".to_string())?;
        let id = st.new_id(); let total = st.sources.iter().filter(|s| s.enabled).count() as i64;
        st.jobs.push(Job { id, status: "running".into(), trigger: trigger.into(), started_at: now_str(), finished_at: String::new(),
            summary: json!({}), error: String::new(), progress_text: "准备同步".into(), progress_current: 0, progress_total: total });
        st.last_sync_at = chrono::Utc::now().timestamp();
        if let Err(e) = save_state(&st) { drop(st); ctx.running.store(false, Ordering::SeqCst); return Err(e); }
        id
    };
    ctx.mark_dirty();
    let c = ctx.clone();
    std::thread::spawn(move || { run_sync(c, job_id); });
    Ok(job_id)
}

fn run_sync(ctx: Arc<AppCtx>, job_id: u64) {
    let logger = Logger { ctx: &ctx, job_id };
    let started = Instant::now();
    let mut uploaded = 0i64; let mut local_ok = 0i64; let mut deleted = 0i64; let mut failed = 0i64; let mut videos_done: Vec<String> = vec![];
    let mut cancelled = false;
    let result: Result<(), String> = (|| {
        logger.log("info", "同步任务开始");
        // 读取本次配置快照
        let (settings, cloud_auth, cloud_enabled, remote_root) = {
            let st = ctx.state.lock().map_err(|_| "状态锁失败".to_string())?;
            (st.settings.clone(), st.s("mobile139_auth"), st.b("mobile139_enabled"), st.s("mobile139_remote_root"))
        };
        let remote_root = if remote_root.trim().is_empty() { "BiliSync".to_string() } else { remote_root.trim().trim_matches('/').to_string() };
        let cloud: Option<Cloud139> = if cloud_enabled && !cloud_auth.trim().is_empty() {
            match Cloud139::new(&cloud_auth) { Ok(c) => { logger.log("info", format!("移动云盘已连接（账号 {}）", c.phone)); Some(c) }, Err(e) => { logger.log("warn", format!("移动云盘凭据无效: {}", e)); None } }
        } else { logger.log("warn", "云盘未启用或未配置凭据：本轮只下载到本地媒体库"); None };
        let keep_local = settings.get("keep_local_files").map(bval).unwrap_or(true);

        // 1. 处理删除队列
        process_deletions(&logger, cloud.as_ref(), &mut deleted, &mut failed);
        process_source_deletions(&logger, cloud.as_ref(), &mut deleted, &mut failed);
        process_source_moves(&logger);
        process_danmaku_queue(&logger, cloud.as_ref(), &mut uploaded, &mut failed);

        // 2. 枚举 & 同步源
        let sources: Vec<Source> = { let st = ctx.state.lock().map_err(|_| "状态锁失败".to_string())?; st.sources.iter().filter(|s| s.enabled).cloned().collect() };
        let total = sources.len() as i64;
        logger.progress("准备同步", 0, total);
        let cookie = { let st = ctx.state.lock().map_err(|_| "状态锁失败".to_string())?; BiliClient::cookie_from_settings(&st) };
        let bili = BiliClient::new(Some(bili_base()), cookie);
        let paused: Vec<String> = settings.get("paused_scan_platforms").map(sval).unwrap_or_default().split(|c| c == ',' || c == '，').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
        for (si, src) in sources.iter().enumerate() {
            if ctx.cancel.load(Ordering::SeqCst) { cancelled = true; break; }
            let total_clone = total;
            logger.progress(&format!("处理源: {}", src.name), si as i64, total_clone);
            if paused.iter().any(|p| p == src.platform()) { logger.log("info", format!("源「{}」所属平台 {} 已在暂停扫描列表中，跳过", src.name, src.platform())); continue; }
            if !matches!(src.kind.as_str(), "submission" | "favorite" | "watch_later" | "collection" | "bangumi") {
                logger.log("warn", format!("源「{}」类型 {}（{}）：本原生版未移植该平台提取器，跳过（B站源可直接同步）", src.name, src.kind, src.platform()));
                continue;
            }
            logger.log("info", format!("处理源: {} ({})", src.name, src.kind));
            let items = match enumerate_source(&bili, src, &settings) {
                Ok(v) => v,
                Err(e) => { logger.log("error", format!("枚举源「{}」失败: {}", src.name, e)); failed += 1; continue; }
            };
            logger.log("info", format!("源「{}」枚举到 {} 个视频条目", src.name, items.len()));
            // 过滤
            let selected: Vec<String> = parse_selected(&src.selected_videos);
            let mut candidates: Vec<BiliItem> = vec![];
            for it in items.iter() {
                if !selected.is_empty() && !selected.iter().any(|b| b == &it.bvid || Some(b.as_str()) == it.ep_id.map(|e| format!("ep{}", e)).as_deref()) { continue; }
                if !keyword_match(src, &it.title) { continue; }
                if src.min_duration > 0 && it.duration > 0 && it.duration < src.min_duration { continue; }
                if src.max_duration > 0 && it.duration > 0 && it.duration > src.max_duration { continue; }
                if !src.published_after.is_empty() && !it.pubdate_ok_after(&src.published_after) { continue; }
                if !src.published_before.is_empty() && !it.pubdate_ok_before(&src.published_before) { continue; }
                if it.bvid.is_empty() && it.ep_id.is_none() { continue; }
                candidates.push(it.clone());
            }
            // 扫描源侧已删除
            if src.scan_deleted_videos || src.scan_deleted_once {
                let live: std::collections::HashSet<String> = candidates.iter().map(|i| i.bvid.clone()).chain(items.iter().map(|i| i.bvid.clone())).filter(|s| !s.is_empty()).collect();
                let mut to_del = vec![];
                if let Ok(mut st) = ctx.state.lock() {
                    let mut marks: Vec<(String, String)> = vec![];
                    for v in st.videos.iter_mut().filter(|v| v.source_id == src.id && v.status == "synced" && !v.bvid().is_empty()) {
                        if !live.contains(&v.bvid()) { v.status = "deleted".into(); v.updated_at = now_str(); marks.push((v.item_key.clone(), v.title.clone())); }
                    }
                    for (k, t) in marks { let id = st.new_id(); st.queues.deletions.push(DeleteItem { id, video_key: k, title: t.clone(), created_at: now_str() }); to_del.push(t); }
                    if src.scan_deleted_once { if let Some(s) = st.sources.iter_mut().find(|s| s.id == src.id) { s.scan_deleted_once = false; } }
                    let _ = save_state(&st);
                }
                for t in to_del { logger.log("info", format!("扫描到下架视频，已加入删除队列: {}", t)); }
            }
            let seq_total = candidates.len();
            for (ci, item) in candidates.iter().enumerate() {
                if ctx.cancel.load(Ordering::SeqCst) { cancelled = true; break; }
                logger.progress(&format!("同步 {}/{}：{}", ci + 1, seq_total, truncate(&item.title, 28)), si as i64, total_clone);
                let seq = ci as u32 + 1;
                match process_item(&ctx, &logger, &bili, cloud.as_ref(), src, item, seq, &settings, &remote_root, &mut uploaded, &mut local_ok, &mut failed, &mut videos_done, keep_local) {
                    Ok(()) => {}
                    Err(e) => { logger.log("error", format!("处理视频失败「{}」: {}", item.title, e)); }
                }
                let delay = settings.get("base_request_delay").map(ival).unwrap_or(200).clamp(0, 1500);
                if delay > 0 { std::thread::sleep(Duration::from_millis(delay as u64)); }
            }
        }
        Ok(())
    })();
    // 收尾
    let finished = now_str(); let mut status = if cancelled { "cancelled" } else { "success" };
    let mut err = String::new();
    if let Err(e) = result { status = "failed"; err = e.clone(); logger.log("error", format!("同步异常: {}", e)); }
    if let Ok(mut st) = ctx.state.lock() {
        if let Some(j) = st.jobs.iter_mut().find(|j| j.id == job_id) {
            j.status = status.into(); j.finished_at = finished.clone(); j.error = err;
            j.progress_text = match status { "success" => "同步完成", "cancelled" => "已取消", _ => "同步失败" }.into();
            j.progress_current = j.progress_total;
            j.summary = json!({"uploaded": uploaded, "local": local_ok, "deleted": deleted, "failed": failed, "videos": videos_done.iter().take(50).cloned().collect::<Vec<_>>()});
        }
        let _ = save_state(&st);
        if status == "success" && st.b("notify_channel_enabled") {
            let minv = st.i("notify_min_videos").max(1);
            if uploaded + local_ok >= minv { let _ = send_notification(&st, "Bili Sync 同步完成", &format!("上传 {} 个，本地完成 {} 个，删除 {} 个，失败 {} 个，耗时 {} 秒", uploaded, local_ok, deleted, failed, started.elapsed().as_secs())); }
        }
    }
    logger.log("info", format!("同步任务结束：状态={}，上传 {}，本地完成 {}，删除 {}，失败 {}，耗时 {:.1}s", status, uploaded, local_ok, deleted, failed, started.elapsed().as_secs_f64()));
    ctx.running.store(false, Ordering::SeqCst);
    ctx.mark_dirty();
    ctx.toast(format!("同步{}：上传 {} · 本地 {} · 删除 {} · 失败 {}", match status { "success" => "完成", "cancelled" => "已取消", _ => "失败" }, uploaded, local_ok, deleted, failed), status == "failed");
}

fn truncate(s: &str, n: usize) -> String { if s.chars().count() <= n { s.to_string() } else { format!("{}…", s.chars().take(n).collect::<String>()) } }

fn parse_selected(raw: &str) -> Vec<String> {
    let s = raw.trim(); if s.is_empty() { return vec![]; }
    if let Ok(Value::Array(a)) = serde_json::from_str::<Value>(s) { return a.iter().map(sval).filter(|x| !x.is_empty()).collect(); }
    s.split(|c| c == ',' || c == '\n' || c == ' ').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect()
}

fn enumerate_source(bili: &BiliClient, src: &Source, settings: &serde_json::Map<String, Value>) -> Result<Vec<BiliItem>, String> {
    let sid = src.source_id.trim();
    match src.kind.as_str() {
        "submission" => {
            let mid = regex::Regex::new(r"space\.bilibili\.com/(\d+)").unwrap().captures(sid).or_else(|| regex::Regex::new(r"^(\d+)$").unwrap().captures(sid)).map(|c| c[1].to_string()).ok_or("请输入UP主 mid 或空间链接")?;
            let mut out = vec![]; let mut seen = std::collections::HashSet::new();
            let max_pages = settings.get("large_source_max_pages_per_round").map(ival).unwrap_or(2000).clamp(1, 2000) as u32;
            for page in 1..=max_pages {
                let (list, total) = bili.get_space_videos_page(&mid, page, 30, "")?;
                if list.is_empty() { break; }
                for v in list { if seen.insert(v.bvid.clone()) { out.push(BiliItem { bvid: v.bvid, ep_id: None, title: v.title, cover: v.cover, duration: parse_len(&v.length), pubdate: v.created, upper: src.name.clone(), fav_time: 0, cid: None, desc: String::new() }); } }
                if total > 0 && (page as i64) * 30 >= total { break; }
            }
            Ok(out)
        }
        "favorite" => {
            let fid = regex::Regex::new(r"media_id=(\d+)").unwrap().captures(sid).or_else(|| regex::Regex::new(r"[?&]fid=(\d+)").unwrap().captures(sid)).or_else(|| regex::Regex::new(r"/ml(\d+)").unwrap().captures(sid)).or_else(|| regex::Regex::new(r"(\d+)").unwrap().captures(sid)).map(|c| c[1].to_string()).ok_or("请输入收藏夹 media_id 或链接")?;
            bili.fav_bvids(&fid)
        }
        "watch_later" => bili.watch_later(),
        "collection" => {
            let (mid, sid2) = parse_collection_id(sid)?;
            let ctype = if src.collection_type.is_empty() { "season" } else { src.collection_type.as_str() };
            bili.collection_items(&mid, &sid2, ctype)
        }
        "bangumi" => {
            let skip_preview = settings.get("skip_bangumi_preview").map(bval).unwrap_or(true);
            let mut ssids: Vec<String> = vec![];
            if src.download_all_seasons {
                let list = bili.get_bangumi_seasons(sid)?; ssids = list.into_iter().map(|s| s.ssid).collect();
            } else {
                let sel = parse_selected(&src.selected_seasons);
                if sel.is_empty() { ssids.push(sid.to_string()); } else { ssids = sel; }
            }
            let mut out = vec![]; let mut seen = std::collections::HashSet::new();
            for (si, ss) in ssids.iter().enumerate() {
                let (eps, show_title, _) = bili.bangumi_episodes(ss, skip_preview)?;
                for (ei, mut e) in eps.into_iter().enumerate() {
                    let key = e.ep_id.map(|x| format!("ep{}", x)).unwrap_or_else(|| e.bvid.clone());
                    if !seen.insert(key) { continue; }
                    if e.title.trim().is_empty() { e.title = format!("{} 第{}话", show_title, ei + 1 + si * 1000); }
                    if e.upper.is_empty() { e.upper = src.name.clone(); }
                    e.desc = if e.desc.is_empty() { show_title.clone() } else { e.desc.clone() };
                    out.push(e);
                }
            }
            Ok(out)
        }
        _ => Err("该源类型不支持原生枚举".into()),
    }
}
fn parse_collection_id(s: &str) -> Result<(String, String), String> {
    let mid = regex::Regex::new(r"space\.bilibili\.com/(\d+)").unwrap().captures(s).or_else(|| regex::Regex::new(r"^(\d+)[:,]").unwrap().captures(s)).map(|c| c[1].to_string());
    let sid = regex::Regex::new(r"[?&]sid=(\d+)").unwrap().captures(s).or_else(|| regex::Regex::new(r"/lists/(\d+)").unwrap().captures(s)).or_else(|| regex::Regex::new(r"season_id=(\d+)").unwrap().captures(s)).map(|c| c[1].to_string());
    match (mid, sid) { (Some(m), Some(x)) => Ok((m, x)), _ => Err("合集请填写 mid:sid 或含 mid 和 sid 的合集链接".into()) }
}
fn parse_len(s: &str) -> i64 {
    let parts: Vec<&str> = s.split(':').collect();
    match parts.len() { 2 => parts[0].parse::<i64>().unwrap_or(0) * 60 + parts[1].parse::<i64>().unwrap_or(0), 3 => parts[0].parse::<i64>().unwrap_or(0) * 3600 + parts[1].parse::<i64>().unwrap_or(0) * 60 + parts[2].parse::<i64>().unwrap_or(0), _ => 0 }
}
impl BiliItem {
    fn ymd(&self) -> String { if self.pubdate <= 0 { return String::new(); } (chrono::DateTime::from_timestamp(self.pubdate, 0).unwrap_or_default() + chrono::Duration::hours(8)).format("%Y%m%d").to_string() }
    fn pubdate_ok_after(&self, after: &str) -> bool { let a = after.trim().replace('-', ""); if a.len() < 8 || self.pubdate <= 0 { return true; } self.ymd() >= a[..8].to_string() }
    fn pubdate_ok_before(&self, before: &str) -> bool { let b = before.trim().replace('-', ""); if b.len() < 8 || self.pubdate <= 0 { return true; } self.ymd() <= b[..8].to_string() }
}

fn sanitize_filename(s: &str) -> String {
    let mut out: String = s.chars().map(|c| if matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' | '\0' | '\n' | '\r' | '\t') { ' ' } else { c }).collect();
    let re = regex::Regex::new(r"\s+").unwrap(); out = re.replace_all(&out, " ").trim().trim_matches('.').trim().to_string(); out.chars().take(120).collect()
}
fn apply_tpl(tpl: &str, map: &[(&str, String)]) -> String {
    let mut s = tpl.to_string(); for (k, v) in map { s = s.replace(k, v); } s
}
fn stem_for(src: &Source, item: &BiliItem, view: Option<&ViewInfo>, seq: u32, page: u32, pages: usize, settings: &serde_json::Map<String, Value>, ep_mode: bool) -> String {
    let date = item.ymd(); let pubtime = if date.len() >= 8 { &date[..8] } else { "00000000" };
    let clean_title = sanitize_filename(&item.title);
    let use_multi = pages > 1 && !ep_mode;
    let tpl = if ep_mode { settings.get("bangumi_name").map(sval).unwrap_or_else(|| "{{title}} S{{season_pad}}E{{pid_pad}} - {{ptitle}}".into()) }
        else if use_multi { settings.get("multi_page_name").map(sval).unwrap_or_else(|| "P{{pid_pad}}.{{ptitle}}".into()) }
        else { settings.get("page_name").map(sval).unwrap_or_else(|| "{{pubtime}}-{{bvid}}".into()) };
    let title_show = view.map(|v| sanitize_filename(&v.title)).unwrap_or_else(|| clean_title.clone());
    let upper = view.map(|v| sanitize_filename(&v.owner_name)).unwrap_or_else(|| sanitize_filename(&item.upper));
    let part_title = if item.title.trim().is_empty() { title_show.clone() } else { clean_title.clone() };
    let s = apply_tpl(&tpl, &[
        ("{{pubtime}}", pubtime.to_string()), ("{{bvid}}", item.bvid.clone()), ("{{title}}", title_show.clone()), ("{{ptitle}}", part_title.clone()),
        ("{{upper_name}}", upper), ("{{pid_pad}}", format!("{:02}", page)), ("{{season_pad}}", "01".into()), ("{{episode_pad}}", format!("{:02}", seq)),
        ("{{page}}", page.to_string()), ("{{season}}", "S01".into()),
    ]);
    let cleaned = sanitize_filename(&s); if cleaned.is_empty() { format!("{}-{}", pubtime, item.bvid) } else { cleaned }
}

#[allow(clippy::too_many_arguments)]
fn process_item(ctx: &Arc<AppCtx>, logger: &Logger, bili: &BiliClient, cloud: Option<&Cloud139>, src: &Source, item: &BiliItem, seq: u32,
    settings: &serde_json::Map<String, Value>, remote_root: &str, uploaded: &mut i64, local_ok: &mut i64, failed: &mut i64, videos_done: &mut Vec<String>, keep_local: bool) -> Result<(), String> {
    // 检查是否已有记录
    let base_key = item.ep_id.map(|e| format!("ep{}", e)).unwrap_or_else(|| item.bvid.clone());
    let existing: Option<Video> = { let st = ctx.state.lock().map_err(|_| "状态锁失败".to_string())?; st.videos.iter().find(|v| v.source_id == src.id && (v.item_key == base_key || v.item_key == item.bvid)).cloned() };
    if let Some(v) = &existing { if matches!(v.status.as_str(), "synced" | "deleted" | "uploading") { logger.log("debug", format!("跳过已存在视频: {}", v.title)); return Ok(()); } }
    let task_id = { let mut st = ctx.state.lock().map_err(|_| "状态锁失败".to_string())?; let id = st.add_download_task(logger.job_id, src, &base_key, &item.title, "running", ""); let _ = save_state(&st); id };
    let _ = task_id;
    let r = process_item_inner(ctx, logger, bili, cloud, src, item, seq, settings, remote_root, uploaded, local_ok, failed, videos_done, keep_local);
    if let Ok(mut st) = ctx.state.lock() {
        let tasks_len = st.queues.download_tasks.len();
        if let Some(t) = st.queues.download_tasks.iter_mut().rev().find(|t| t.source_id == src.id && t.bvid == base_key && t.status == "running") {
            if r.is_ok() { t.status = "success".into(); t.error.clear(); } else { t.status = "failed".into(); t.error = r.clone().err().unwrap_or_default(); }
            t.updated_at = now_str();
        }
        let _ = tasks_len; let _ = save_state(&st);
    }
    ctx.mark_dirty();
    r
}

#[allow(clippy::too_many_arguments)]
fn process_item_inner(ctx: &Arc<AppCtx>, logger: &Logger, bili: &BiliClient, cloud: Option<&Cloud139>, src: &Source, item: &BiliItem, seq: u32,
    settings: &serde_json::Map<String, Value>, remote_root: &str, uploaded: &mut i64, local_ok: &mut i64, failed: &mut i64, videos_done: &mut Vec<String>, keep_local: bool) -> Result<(), String> {
    let st_ref = ctx.state.lock().map_err(|_| "状态锁失败".to_string())?;
    let base_dir = settings.get("local_download_dir").map(sval).filter(|s| !s.trim().is_empty()).map(PathBuf::from).unwrap_or_else(default_download_dir);
    let rel_dir = src.rel_dir(&st_ref.settings); let _ = &st_ref;
    drop(st_ref);
    let ep_mode = src.kind == "bangumi" || src.kind == "collection";
    // 拉取视频详情（普通/B站源）
    let view: Option<ViewInfo> = if !item.bvid.is_empty() { match bili.get_view(&item.bvid) { Ok(v) => Some(v), Err(e) => { if item.ep_id.is_none() { return Err(e); } None } } } else { None };
    if let Some(v) = &view {
        if v.is_upower_exclusive && !src.download_charge_videos { logger.log("info", format!("跳过充电专享视频（未开启下载充电专享）: {}", v.title)); return Ok(()); }
    }
    let pages: Vec<(u32, u64, String, i64)> = if let Some(v) = &view {
        v.pages.iter().map(|p| (p.page, p.cid, p.part.clone(), p.duration)).collect()
    } else { vec![(1, item.cid.unwrap_or(0), item.title.clone(), item.duration)] };
    let multi = pages.len() > 1;
    let mut any_done = false; let mut last_err: Option<String> = None;
    for (pi, (pno, cid, part_title, pdur)) in pages.iter().enumerate() {
        // 多P：每P 独立 item_key
        let item_key = if multi && src.kind != "bangumi" { format!("{}_p{}", item.bvid, pno) } else { base_key_of(item) };
        let exists_done = { let st = ctx.state.lock().map_err(|_| "状态锁失败".to_string())?; st.videos.iter().any(|v| v.source_id == src.id && v.item_key == item_key && matches!(v.status.as_str(), "synced" | "deleted" | "uploading")) };
        if exists_done { continue; }
        // 构造标题/信息
        let page_item = BiliItem { title: if multi && !part_title.is_empty() { format!("{} P{} {}", item.title, pno, part_title) } else { item.title.clone() }, ..item.clone() };
        let stem = stem_for(src, &page_item, view.as_ref(), seq, *pno, pages.len(), settings, ep_mode);
        let ext = if src.audio_only || src.audio_only_m4a_only { "m4a" } else { "mp4" };
        let dest_dir = base_dir.join(rel_dir.trim_start_matches('/'));
        fs::create_dir_all(&dest_dir).map_err(|e| format!("创建本地目录失败: {}", e))?;
        let final_path = dest_dir.join(format!("{}.{}", stem, ext));
        let tmp_path = dest_dir.join(format!("{}.{}.part", stem, ext));
        logger.log("info", format!("开始下载: {} -> {}", page_item.title, final_path.display()));
        let dl_res: Result<u64, String> = if ext == "m4a" {
            match bili.playurl_audio(&item.bvid, *cid, item.ep_id) {
                Ok((url, _)) => bili.download_to(&url, &tmp_path, &mut |_, _| {}),
                Err(e) => Err(e),
            }
        } else {
            match bili.playurl_durl(&item.bvid, *cid, item.ep_id) {
                Ok(urls) => download_urls(bili, &urls, &tmp_path),
                Err(e) => Err(e),
            }
        };
        let size = match dl_res { Ok(n) if n > 0 => n, Ok(_) => { let _ = fs::remove_file(&tmp_path); return Err("下载得到 0 字节文件".into()); }, Err(e) => { let _ = fs::remove_file(&tmp_path); last_err = Some(e.clone()); failed_count_once(failed); logger.log("error", format!("下载失败「{}」: {}", page_item.title, e)); save_video_status(ctx, src, &item_key, &page_item, "failed", &e, "", vec![], &item.bvid); continue; } };
        fs::rename(&tmp_path, &final_path).map_err(|e| format!("重命名下载文件失败: {}", e))?;
        logger.log("info", format!("下载完成: {}（{:.1} KB）", final_path.file_name().and_then(|s| s.to_str()).unwrap_or(""), size as f64 / 1024.0));
        // 元数据 & 附属文件
        let mut files: Vec<PathBuf> = vec![final_path.clone()];
        let info = build_info(item, view.as_ref(), part_title, *pdur, *pno, pages.len(), ep_mode);
        if settings.get("nfo_enabled").map(bval).unwrap_or(true) {
            let nfo_path = dest_dir.join(format!("{}.nfo", stem));
            let xml = if ep_mode { nfo::episode_nfo(&info, 1, seq as i64, &{ let st = ctx.state.lock().unwrap(); st.clone() }) } else { nfo::movie_nfo(&info, &{ let st = ctx.state.lock().unwrap(); st.clone() }) };
            if fs::write(&nfo_path, xml).is_ok() { files.push(nfo_path); }
        }
        if !info.thumbnail.is_empty() {
            let cover_path = dest_dir.join(format!("{}.jpg", stem));
            if let Ok(bytes) = bili.fetch_cover(&info.thumbnail) { if fs::write(&cover_path, bytes).is_ok() { files.push(cover_path); } }
        }
        if src.download_danmaku && !item.bvid.is_empty() {
            let cookie = { let st = ctx.state.lock().unwrap(); BiliClient::cookie_from_settings(&st) };
            let aid = view.as_ref().map(|v| v.aid).unwrap_or(0);
            let elems = danmaku::fetch_all(&bili_base(), &cookie, *cid, aid, 6);
            if !elems.is_empty() {
                let ass = { let st = ctx.state.lock().unwrap(); danmaku::elems_to_ass(&elems, &page_item.title, 1920, 1080, &st) };
                let ass_path = dest_dir.join(format!("{}.ass", stem));
                if fs::write(&ass_path, ass).is_ok() { files.push(ass_path); }
                logger.log("info", format!("弹幕已生成: {} 条", elems.len()));
            } else { logger.log("debug", "该视频未获取到弹幕（可能无弹幕或风控）"); }
        }
        // 上传云盘 / 记录
        let mut remote_dir_final = rel_dir.clone(); let mut cloud_ids: Vec<(String, String, i64)> = vec![];
        let mut upload_err: Option<String> = None;
        if let Some(cl) = cloud {
            let target_rel = format!("{}{}", remote_root, rel_dir); // remote_root + /Downloads/...
            match cl.ensure_dir(&target_rel) {
                Ok(dir_id) => {
                    for fp in &files {
                        let fname = fp.file_name().and_then(|s| s.to_str()).unwrap_or("file").to_string();
                        logger.log("info", format!("上传云盘: {}/{}", target_rel, fname));
                        match cl.upload_file(&dir_id, fp) {
                            Ok(fid) => { let fsize = fs::metadata(fp).map(|m| m.len() as i64).unwrap_or(0); cloud_ids.push((fname.clone(), fid.clone(), fsize));
                                let rp = format!("{}/{}", target_rel.trim_end_matches('/'), fname);
                                let mut st = ctx.state.lock().map_err(|_| "状态锁失败".to_string())?; let id = st.new_id();
                                st.cloud_files.retain(|c| !(c.video_key == item_key && c.file_name == fname));
                                st.cloud_files.push(CloudFile { id, local_path: fp.to_string_lossy().to_string(), remote_path: rp, remote_file_id: fid, file_name: fname, size: fsize, video_key: item_key.clone(), source_id: src.id, created_at: now_str() });
                                let _ = save_state(&st);
                            }
                            Err(e) => { upload_err = Some(format!("上传 {} 失败: {}", fname, e)); break; }
                        }
                    }
                }
                Err(e) => upload_err = Some(format!("创建云盘目录失败: {}", e)),
            }
            remote_dir_final = target_rel;
        }
        if let Some(e) = upload_err {
            failed_count_once(failed); logger.log("error", format!("云盘上传失败「{}」: {}", page_item.title, e));
            save_video_status(ctx, src, &item_key, &page_item, "failed", &e, &remote_dir_final, files.iter().map(|p| p.to_string_lossy().to_string()).collect(), &item.bvid);
            last_err = Some(e); continue;
        }
        let status = "synced";
        save_video_status(ctx, src, &item_key, &page_item, status, "", &remote_dir_final, files.iter().map(|p| p.to_string_lossy().to_string()).collect(), &item.bvid);
        if cloud.is_some() { *uploaded += 1; } else { *local_ok += 1; }
        videos_done.push(page_item.title.clone()); any_done = true;
        logger.log("info", format!("同步成功: {}", page_item.title));
        if cloud.is_some() && !keep_local {
            if let Some(v) = ctx.state.lock().unwrap().videos.iter().find(|v| v.source_id == src.id && v.item_key == item_key) { for p in &v.local_paths { let _ = fs::remove_file(p); } }
        }
        let _ = pi;
    }
    if let Some(e) = last_err { if !any_done { return Err(e); } }
    Ok(())
}
fn base_key_of(item: &BiliItem) -> String { item.ep_id.map(|e| format!("ep{}", e)).unwrap_or_else(|| item.bvid.clone()) }
fn failed_count_once(failed: &mut i64) { *failed += 1; }

fn build_info(item: &BiliItem, view: Option<&ViewInfo>, part_title: &str, pdur: i64, pno: u32, pages: usize, ep_mode: bool) -> VideoInfo {
    let mut i = VideoInfo::default();
    let upload_date = item.ymd();
    let title = if pages > 1 && !part_title.is_empty() { format!("{} P{} {}", item.title, pno, part_title) } else { item.title.clone() };
    i.id = item.bvid.clone(); i.title = title; i.original_title = item.title.clone(); i.upload_date = upload_date.clone();
    i.fav_time = if item.fav_time > 0 { (chrono::DateTime::from_timestamp(item.fav_time, 0).unwrap_or_default() + chrono::Duration::hours(8)).format("%Y%m%d").to_string() } else { String::new() };
    i.duration = if pdur > 0 { pdur } else { item.duration }; i.description = item.desc.clone(); i.thumbnail = item.cover.clone();
    i.series = if ep_mode { item.desc.clone() } else { String::new() };
    if let Some(v) = view {
        i.id = if item.bvid.is_empty() { item.ep_id.map(|e| format!("ep{}", e)).unwrap_or_default() } else { item.bvid.clone() };
        if i.title.trim().is_empty() { i.title = v.title.clone(); }
        if i.description.is_empty() { i.description = v.desc.clone(); }
        if i.thumbnail.is_empty() { i.thumbnail = v.pic.clone(); }
        i.uploader = v.owner_name.clone(); i.uploader_id = v.owner_mid.clone(); i.uploader_face = v.owner_face.clone();
        i.view_count = v.view; i.like_count = v.like_count; i.coin_count = v.coin; i.favorite_count = v.favorite; i.danmaku_count = v.danmaku; i.comment_count = v.reply; i.repost_count = v.share;
        i.duration = v.duration;
        if let Some(p) = v.pages.iter().find(|p| p.page == pno) { let _ = p; }
    } else {
        i.uploader = item.upper.clone();
    }
    i
}

fn save_video_status(ctx: &Arc<AppCtx>, src: &Source, item_key: &str, item: &BiliItem, status: &str, error: &str, remote_dir: &str, local_paths: Vec<String>, bvid: &str) {
    if let Ok(mut st) = ctx.state.lock() {
        let now = now_str(); let ymd = item.ymd();
        if let Some(v) = st.videos.iter_mut().find(|v| v.source_id == src.id && v.item_key == item_key) {
            v.status = status.into(); v.error = error.into(); v.updated_at = now; if !remote_dir.is_empty() { v.remote_dir = remote_dir.into(); }
            if !local_paths.is_empty() { v.local_paths = local_paths; }
        } else {
            let id = st.new_id();
            st.videos.push(Video { id, source_id: src.id, item_key: item_key.to_string(), title: item.title.clone(), status: status.into(), remote_dir: remote_dir.into(),
                cover: item.cover.clone(), upload_date: ymd, duration: item.duration, created_at: now.clone(), updated_at: now,
                source_name: src.name.clone(), source_type: src.kind.clone(), upper_name: item.upper.clone(), error: error.into(),
                local_paths, platform: src.platform().into() });
        }
        let _ = bvid; let _ = save_state(&st);
    }
    ctx.mark_dirty();
}

fn download_urls(bili: &BiliClient, urls: &[String], dest: &Path) -> Result<u64, String> {
    let mut total = 0u64;
    for (i, url) in urls.iter().enumerate() {
        let r = bili.client.get(url).header("User-Agent", "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/120.0.0.0 Safari/537.36")
            .header("Referer", "https://www.bilibili.com/").send().map_err(|e| format!("下载请求失败: {}", e))?;
        if !r.status().is_success() { return Err(format!("下载失败 HTTP {}", r.status())); }
        let mut r = r; let mut f = if i == 0 { fs::File::create(dest).map_err(|e| e.to_string())? } else { fs::OpenOptions::new().append(true).open(dest).map_err(|e| e.to_string())? };
        let mut buf = [0u8; 64 * 1024]; loop { let n = std::io::Read::read(&mut r, &mut buf).map_err(|e| e.to_string())?; if n == 0 { break; } f.write_all(&buf[..n]).map_err(|e| e.to_string())?; total += n as u64; }
    }
    Ok(total)
}

fn process_deletions(logger: &Logger, cloud: Option<&Cloud139>, deleted: &mut i64, failed: &mut i64) {
    let items: Vec<DeleteItem> = { let Ok(mut st) = logger.ctx.state.lock() else { return; }; let q = std::mem::take(&mut st.queues.deletions); let _ = save_state(&st); q };
    if items.is_empty() { return; }
    let mut remain = vec![];
    for it in items {
        let files: Vec<CloudFile> = { let Ok(st) = logger.ctx.state.lock() else { remain.push(it); continue; }; st.cloud_files.iter().filter(|c| c.video_key == it.video_key).cloned().collect() };
        if !files.is_empty() && cloud.is_none() {
            logger.log("warn", format!("删除队列：云盘未配置，无法删除云盘文件「{}」，已跳过", it.title)); failed_count_once(failed); remain.push(it); continue;
        }
        if let Some(c) = cloud {
            let ids: Vec<String> = files.iter().map(|f| f.remote_file_id.clone()).collect();
            if let Err(e) = c.remove(&ids) { logger.log("error", format!("删除云盘文件失败「{}」: {}", it.title, e)); failed_count_once(failed); remain.push(it); continue; }
        }
        if let Ok(mut st) = logger.ctx.state.lock() {
            st.cloud_files.retain(|c| c.video_key != it.video_key);
            if let Some(v) = st.videos.iter_mut().find(|v| v.item_key == it.video_key || v.bvid() == it.video_key) { v.status = "deleted".into(); v.updated_at = now_str(); v.error = "已从云盘删除（墓碑，防止重下）".into(); }
            let _ = save_state(&st);
        }
        *deleted += 1; logger.log("info", format!("已删除云盘文件: {}", it.title));
    }
    if let Ok(mut st) = logger.ctx.state.lock() { let mut q = std::mem::take(&mut st.queues.deletions); remain.append(&mut q); st.queues.deletions = remain; let _ = save_state(&st); }
}
fn process_source_deletions(logger: &Logger, cloud: Option<&Cloud139>, deleted: &mut i64, failed: &mut i64) {
    let items: Vec<SourceDeletion> = { let Ok(mut st) = logger.ctx.state.lock() else { return; }; std::mem::take(&mut st.queues.source_deletions) };
    if items.is_empty() { return; }
    let mut remain = vec![];
    for it in items {
        let files: Vec<CloudFile> = { let Ok(st) = logger.ctx.state.lock() else { remain.push(it); continue; }; st.cloud_files.iter().filter(|c| c.source_id == it.source_id).cloned().collect() };
        if !files.is_empty() && cloud.is_none() { logger.log("warn", format!("源删除队列：云盘未配置，跳过「{}」", it.name)); failed_count_once(failed); remain.push(it); continue; }
        if let Some(c) = cloud { let ids: Vec<String> = files.iter().map(|f| f.remote_file_id.clone()).collect(); if let Err(e) = c.remove(&ids) { logger.log("error", format!("删除源云盘文件失败「{}」: {}", it.name, e)); failed_count_once(failed); remain.push(it); continue; } }
        if let Ok(mut st) = logger.ctx.state.lock() {
            st.cloud_files.retain(|c| c.source_id != it.source_id);
            for v in st.videos.iter_mut().filter(|v| v.source_id == it.source_id) { v.status = "deleted".into(); v.updated_at = now_str(); }
            let _ = save_state(&st);
        }
        *deleted += 1; logger.log("info", format!("已清理源「{}」的云盘文件", it.name));
    }
    if let Ok(mut st) = logger.ctx.state.lock() { let mut q = std::mem::take(&mut st.queues.source_deletions); remain.append(&mut q); st.queues.source_deletions = remain; let _ = save_state(&st); }
}
fn process_source_moves(logger: &Logger) {
    let moves: Vec<SourceMove> = { let Ok(mut st) = logger.ctx.state.lock() else { return; }; std::mem::take(&mut st.queues.source_moves) };
    for m in moves { logger.log("warn", format!("源目录迁移队列「{}」: {} -> {}：原生版未移植云盘 /file/move，请重新同步或手动整理", m.name, m.old_rel_dir, m.new_rel_dir)); }
}
fn process_danmaku_queue(logger: &Logger, cloud: Option<&Cloud139>, uploaded: &mut i64, failed: &mut i64) {
    let items: Vec<DanmakuItem> = { let Ok(mut st) = logger.ctx.state.lock() else { return; }; std::mem::take(&mut st.queues.danmaku) };
    if items.is_empty() { return; }
    let cookie = { let Ok(st) = logger.ctx.state.lock() else { return; }; BiliClient::cookie_from_settings(&st) };
    let bili = BiliClient::new(Some(bili_base()), cookie.clone());
    let mut remain = vec![];
    for it in items {
        let video: Option<Video> = { let Ok(st) = logger.ctx.state.lock() else { remain.push(it); continue; }; st.videos.iter().find(|v| v.bvid() == it.bvid).cloned() };
        let Some(v) = video else { logger.log("warn", format!("弹幕刷新：找不到视频 {}", it.bvid)); continue; };
        let r: Result<(), String> = (|| {
            let view = bili.get_view(&it.bvid)?;
            let mut first_cid = None;
            for p in &view.pages { if p.page == v.page() { first_cid = Some(p); break; } }
            let page = first_cid.or(view.pages.first()).ok_or("无分P信息")?;
            let elems = danmaku::fetch_all(&bili_base(), &cookie, page.cid, view.aid, 6);
            if elems.is_empty() { return Err("未获取到弹幕".into()); }
            let ass = { let st = logger.ctx.state.lock().map_err(|_| "锁失败".to_string())?; danmaku::elems_to_ass(&elems, &it.title, 1920, 1080, &st) };
            let base_dir = { let st = logger.ctx.state.lock().map_err(|_| "锁失败".to_string())?; st.s("local_download_dir") };
            let dir = if base_dir.trim().is_empty() { default_download_dir() } else { PathBuf::from(base_dir) }.join(v.remote_dir.trim_matches('/').trim_start_matches("BiliSync/"));
            let _ = fs::create_dir_all(&dir);
            let stem = v.local_paths.iter().find_map(|p| Path::new(p).file_stem().and_then(|s| s.to_str()).map(|s| s.to_string())).unwrap_or_else(|| it.bvid.clone());
            let ass_path = dir.join(format!("{}.ass", stem)); fs::write(&ass_path, ass).map_err(|e| e.to_string())?;
            if let Some(cl) = cloud {
                let dir_id = cl.ensure_dir(&v.remote_dir)?; let fid = cl.upload_file(&dir_id, &ass_path)?;
                let fsize = fs::metadata(&ass_path).map(|m| m.len() as i64).unwrap_or(0);
                let mut st = logger.ctx.state.lock().map_err(|_| "锁失败".to_string())?; let id = st.new_id(); let fname = format!("{}.ass", stem);
                let rp = format!("{}/{}", v.remote_dir.trim_end_matches('/'), fname);
                st.cloud_files.retain(|c| !(c.video_key == v.item_key && c.file_name == fname));
                st.cloud_files.push(CloudFile { id, local_path: ass_path.to_string_lossy().to_string(), remote_path: rp, remote_file_id: fid, file_name: fname, size: fsize, video_key: v.item_key.clone(), source_id: v.source_id, created_at: now_str() });
                *uploaded += 1;
            }
            logger.log("info", format!("弹幕已刷新: {}（{} 条）", it.title, elems.len())); Ok(())
        })();
        if let Err(e) = r { logger.log("error", format!("弹幕刷新失败 {}: {}", it.title, e)); failed_count_once(failed); remain.push(it); }
    }
    if let Ok(mut st) = logger.ctx.state.lock() { let mut q = std::mem::take(&mut st.queues.danmaku); remain.append(&mut q); st.queues.danmaku = remain; let _ = save_state(&st); }
}

fn send_notification(st: &AppState, title: &str, body: &str) -> Result<(), String> {
    let ch = st.s("notify_channel"); if ch == "none" || ch.is_empty() { return Ok(()); }
    let client = reqwest::blocking::Client::builder().timeout(Duration::from_secs(st.i("notification_timeout").max(3) as u64)).build().map_err(|e| e.to_string())?;
    let _ = title;
    match ch.as_str() {
        "wecom" => { let url = st.s("wecom_webhook"); if url.is_empty() { return Ok(()); }
            let content = if st.s("wecom_msgtype") == "text" { json!({"msgtype":"text","text":{"content": body}}) } else { json!({"msgtype":"markdown","markdown":{"content": body}}) };
            let _ = client.post(&url).json(&content).send(); }
        "webhook" => { let url = st.s("webhook_url"); if url.is_empty() { return Ok(()); }
            let payload = json!({"title": title, "content": body, "text": body, "msg": body, "timestamp": chrono::Utc::now().timestamp()});
            let mut req = client.post(&url).json(&payload); let bearer = st.s("webhook_bearer"); if !bearer.is_empty() { req = req.header("Authorization", format!("Bearer {}", bearer)); } let _ = req.send(); }
        _ => { /* Server酱等未移植，详见 README 差异说明 */ }
    }
    Ok(())
}
