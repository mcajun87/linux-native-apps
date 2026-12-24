use crate::events::{BgEvent, ProbeInfo};
use crate::export::{self, LinkEntry};
use crate::model::*;
use crate::theme::{self, ResolvedTheme};
use crate::{engine, rss, store, webhook};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page { Downloads, Queues, Rss, Webhooks, Tools, Pt, Settings }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsTab { General, Appearance, Download, Network, Automation, About }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SortKey { Recent, Name, Progress, Size, Speed }

impl SortKey {
    pub const ALL: [Self; 5] = [Self::Recent, Self::Name, Self::Progress, Self::Size, Self::Speed];
    pub fn label(self) -> &'static str { match self { Self::Recent => "最近添加", Self::Name => "名称", Self::Progress => "进度", Self::Size => "大小", Self::Speed => "速度" } }
}

#[derive(Clone, Debug)]
pub struct NewTaskOptions {
    pub save_dir: String,
    pub queue_id: String,
    pub category: String,
    pub connections: u32,
    pub speed_limit_bps: u64,
    pub user_agent: String,
    pub checksum: String,
    pub start_paused: bool,
    pub use_subfolder: bool,
    pub single_name: String,
    pub engine: EngineId,
    pub force_ytdlp: bool,
}

impl Default for NewTaskOptions {
    fn default() -> Self { Self { save_dir: String::new(), queue_id: MAIN_QUEUE_ID.into(), category: "未分类".into(), connections: 8, speed_limit_bps: 0, user_agent: String::new(), checksum: String::new(), start_paused: false, use_subfolder: false, single_name: String::new(), engine: EngineId::Fluxdown, force_ytdlp: false } }
}

pub struct App {
    pub state: AppState,
    pub theme: ResolvedTheme,
    pub page: Page,
    pub settings_tab: SettingsTab,
    pub filter: DownloadStatusFilter,
    pub category_filter: String,
    pub search: String,
    pub sort: SortKey,
    pub group_series: bool,
    pub selected: HashSet<String>,
    pub detail_id: Option<String>,
    pub toast: Option<(String, u8, Instant)>,
    pub dirty: bool,
    pub last_persist: Instant,
    pub started_at: Instant,
    pub rss_running: HashSet<String>,
    pub probe_result: Option<Result<ProbeInfo, String>>,
    pub last_rss_scan: Instant,
    pub grab_running: bool,
    pub grab_log: String,
    pub clipboard_last: String,
}

impl App {
    pub fn new() -> Self {
        let state = store::load_state();
        let theme = theme::resolve(state.settings.theme_mode, &state.settings.theme_preset, state.settings.accent);
        let mut app = Self {
            state, theme, page: Page::Downloads, settings_tab: SettingsTab::General,
            filter: DownloadStatusFilter::All, category_filter: String::new(), search: String::new(), sort: SortKey::Recent,
            group_series: false, selected: HashSet::new(), detail_id: None, toast: None, dirty: false,
            last_persist: Instant::now(), started_at: Instant::now(), rss_running: HashSet::new(), probe_result: None, last_rss_scan: Instant::now(),
            grab_running: false, grab_log: String::new(), clipboard_last: String::new(),
        };
        // 任务上次异常退出时处于下载中：回到排队状态等待调度（可续传）
        for t in app.state.tasks.iter_mut() {
            if t.state == TaskState::Downloading { t.state = TaskState::Queued; t.speed_bps = 0; }
        }
        app
    }

    pub fn mark_dirty(&mut self) { self.dirty = true; }
    pub fn persist_now(&mut self) { if let Err(e) = store::save_state(&self.state) { eprintln!("{e}"); } self.dirty = false; self.last_persist = Instant::now(); }
    pub fn toast(&mut self, msg: &str, kind: u8) { self.toast = Some((msg.to_string(), kind, Instant::now())); }
    pub fn apply_theme_now(&mut self) { self.theme = theme::resolve(self.state.settings.theme_mode, &self.state.settings.theme_preset, self.state.settings.accent); theme::apply_theme(&self.theme); }
    pub fn set_theme_mode(&mut self, m: ThemeModePref) { self.state.settings.theme_mode = m; if self.state.settings.theme_preset != "auto" { if let Some(id) = BuiltinThemeId::parse(&self.state.settings.theme_preset) { if id.dark() != self.theme.dark { self.state.settings.theme_preset = "auto".into(); } } } self.apply_theme_now(); self.persist_now(); }
    pub fn set_theme_preset(&mut self, id: BuiltinThemeId) { self.state.settings.theme_preset = id.id().to_string(); if id.dark() != self.theme.dark { self.state.settings.theme_mode = if id.dark() { ThemeModePref::Dark } else { ThemeModePref::Light }; } self.apply_theme_now(); self.persist_now(); }
    pub fn set_accent(&mut self, a: AccentScheme) { self.state.settings.accent = a; self.apply_theme_now(); self.persist_now(); }
    pub fn toggle_quick_theme(&mut self) { let dark = !self.theme.dark; self.state.settings.theme_mode = if dark { ThemeModePref::Dark } else { ThemeModePref::Light }; self.state.settings.theme_preset = "auto".into(); self.apply_theme_now(); self.persist_now(); }

    pub fn active_page_name(&self) -> &'static str { match self.page { Page::Downloads => "downloads", Page::Queues => "queues", Page::Rss => "rss", Page::Webhooks => "webhooks", Page::Tools => "tools", Page::Pt => "pt", Page::Settings => "settings" } }

    // ─── 任务筛选/排序 ───
    pub fn visible_tasks(&self) -> Vec<DownloadTask> {
        let mut list: Vec<DownloadTask> = self.state.tasks.iter().filter(|t| self.filter.matches(t)).filter(|t| {
            if !self.category_filter.is_empty() && t.category != self.category_filter { return false; }
            if !self.search.trim().is_empty() {
                let q = self.search.trim().to_lowercase();
                let hay = format!("{} {} {} {} {}", t.name, t.url, t.category, self.state.queue_name(&t.queue_id), t.kind.label()).to_lowercase();
                if !hay.contains(&q) { return false; }
            }
            true
        }).cloned().collect();
        match self.sort {
            SortKey::Recent => list.sort_by(|a, b| b.created_at.cmp(&a.created_at)),
            SortKey::Name => list.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase())),
            SortKey::Progress => list.sort_by(|a, b| b.progress().partial_cmp(&a.progress()).unwrap_or(std::cmp::Ordering::Equal)),
            SortKey::Size => list.sort_by(|a, b| b.size_bytes.cmp(&a.size_bytes)),
            SortKey::Speed => list.sort_by(|a, b| b.speed_bps.cmp(&a.speed_bps)),
        }
        list
    }
    pub fn count_filter(&self, f: DownloadStatusFilter) -> usize { self.state.tasks.iter().filter(|t| f.matches(t)).count() }
    pub fn categories(&self) -> Vec<String> {
        let mut v: Vec<String> = self.state.tasks.iter().map(|t| if t.category.trim().is_empty() { "未分类".to_string() } else { t.category.clone() }).collect();
        v.sort(); v.dedup(); v
    }
    pub fn total_speed(&self) -> u64 { self.state.tasks.iter().filter(|t| t.state == TaskState::Downloading).map(|t| t.speed_bps).sum() }
    pub fn active_count(&self) -> usize { self.state.tasks.iter().filter(|t| t.state.is_active()).count() }

    // ─── 新建任务 ───
    pub fn add_link_tasks(&mut self, entries: Vec<LinkEntry>, opts: &NewTaskOptions) -> (usize, Vec<String>) {
        let mut added = 0usize; let mut errors = Vec::new();
        let settings = self.state.settings.clone();
        let single = entries.len() == 1;
        let tx = crate::ui::bg_sender();
        for e in entries {
            let mut url = e.url.trim().to_string();
            let lower0 = url.to_lowercase();
            if lower0.starts_with("m3u8dl:") {
                if let Some(p) = crate::ytdlp::parse_m3u8dl(&url) {
                    url = p.url.clone();
                    // 协议名称/目录/请求头通过局部值覆盖
                    let proto = p;
                    let lower = url.to_lowercase();
                    if !(lower.starts_with("http://") || lower.starts_with("https://")) { errors.push(format!("m3u8dl:// 内未找到 http(s) 链接: {url}")); continue; }
                    let kind = TaskKind::Ytdlp;
                    let engine = EngineId::Ghost;
                    let mut name = if single && !opts.single_name.trim().is_empty() { opts.single_name.trim().to_string() } else if !proto.save_name.trim().is_empty() { proto.save_name.clone() } else { export::link_name(&url) };
                    if name.trim().is_empty() { name = "video.mp4".into(); }
                    let mut save_dir = if opts.save_dir.trim().is_empty() { if proto.save_dir.trim().is_empty() { settings.default_save_dir.clone() } else { proto.save_dir.clone() } } else { opts.save_dir.trim().to_string() };
                    if opts.use_subfolder { save_dir = Path::new(&save_dir).join(name.trim_end_matches(".mp4")).to_string_lossy().to_string(); }
                    let _ = std::fs::create_dir_all(&save_dir);
                    let id = new_id("task");
                    let paused = opts.start_paused || !settings.auto_start;
                    let t = DownloadTask { id, name: name.clone(), url: url.clone(), kind, state: if paused { TaskState::Paused } else { TaskState::Queued }, save_dir, connections: opts.connections.clamp(1, 32), queue_id: if opts.queue_id.trim().is_empty() { MAIN_QUEUE_ID.into() } else { opts.queue_id.clone() }, category: if opts.category.trim().is_empty() { "未分类".into() } else { opts.category.trim().to_string() }, created_at: now_str(), user_agent: if opts.user_agent.trim().is_empty() { settings.default_user_agent.clone() } else { opts.user_agent.trim().to_string() }, speed_limit_bps: opts.speed_limit_bps, paused_by_user: paused, resumable: true, engine, headers: crate::ytdlp::headers_to_text(&proto.headers), ..Default::default() };
                    self.state.tasks.insert(0, t);
                    added += 1;
                    continue;
                }
            }
            let lower = url.to_lowercase();
            if !(lower.starts_with("http://") || lower.starts_with("https://") || lower.starts_with("ftp://") || lower.starts_with("magnet:") || lower.starts_with("ed2k://")) {
                errors.push(format!("不支持的链接: {}", url)); continue;
            }
            let mut kind = TaskKind::from_url(&url);
            let mut engine = opts.engine;
            if opts.force_ytdlp { kind = TaskKind::Ytdlp; engine = EngineId::Ghost; }
            let mut name = if single && !opts.single_name.trim().is_empty() { opts.single_name.trim().to_string() }
                else if !e.name.trim().is_empty() { e.name.trim().to_string() }
                else { export::link_name(&url) };
            if name.trim().is_empty() { name = match kind { TaskKind::Magnet => format!("magnet-{}", &url.chars().skip(20).take(10).collect::<String>()), TaskKind::Ed2k => "ed2k-任务".into(), _ => "download.bin".into() }; }
            let mut save_dir = if opts.save_dir.trim().is_empty() { settings.default_save_dir.clone() } else { opts.save_dir.trim().to_string() };
            if opts.use_subfolder {
                let folder = crate::series::series_title(&name).map(|s| s.to_string()).unwrap_or_else(|| {
                    let base = name.rsplit(['/', '\\']).next().unwrap_or(&name);
                    base.rsplit_once('.').map(|(s, _)| s.to_string()).filter(|s| !s.is_empty()).unwrap_or_else(|| base.to_string())
                });
                let safe: String = folder.chars().map(|c| if c.is_control() || matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') { '_' } else { c }).collect();
                save_dir = Path::new(&save_dir).join(safe.trim()).to_string_lossy().to_string();
            }
            let _ = std::fs::create_dir_all(&save_dir);
            let checksum = if !e.checksum.trim().is_empty() { e.checksum.trim().to_string() } else if single { opts.checksum.trim().to_string() } else { String::new() };
            let id = new_id("task");
            let paused = opts.start_paused || !settings.auto_start || kind.is_p2p();
            let mut t = DownloadTask {
                id: id.clone(), name: name.clone(), url: url.clone(), kind, state: if paused { TaskState::Paused } else { TaskState::Queued },
                save_dir: save_dir.clone(), file_path: String::new(), size_bytes: 0, downloaded_bytes: 0, speed_bps: 0,
                connections: if opts.connections == 0 { settings.default_connections.clamp(1, 32) } else { opts.connections.clamp(1, 32) },
                queue_id: if opts.queue_id.trim().is_empty() { MAIN_QUEUE_ID.into() } else { opts.queue_id.clone() },
                category: if opts.category.trim().is_empty() { "未分类".into() } else { opts.category.trim().to_string() },
                created_at: now_str(), completed_at: String::new(), error: String::new(), supports_range: kind == TaskKind::Ftp,
                resumable: kind != TaskKind::Http, segments: Vec::new(), checksum,
                user_agent: if opts.user_agent.trim().is_empty() { settings.default_user_agent.clone() } else { opts.user_agent.trim().to_string() },
                speed_limit_bps: opts.speed_limit_bps, paused_by_user: paused, hls_done: 0, hls_total: 0, final_url: String::new(), content_type: String::new(), verify_failed: false,
                engine, headers: String::new(),
            };
            if kind.is_p2p() {
                t.state = TaskState::Failed;
                t.error = format!("当前 Linux 原生精简版未内置 {} P2P 引擎（BitTorrent DHT/eD2K Kad），支持 HTTP/HTTPS、FTP 与 HLS 流媒体", kind.label());
            }
            self.state.tasks.insert(0, t);
            added += 1;
            if !kind.is_p2p() { let _ = tx; }
        }
        // 清理孤立选择项
        let ids: HashSet<String> = self.state.tasks.iter().map(|t| t.id.clone()).collect();
        self.selected.retain(|id| ids.contains(id));
        self.persist_now();
        self.mark_dirty();
        (added, errors)
    }

    pub fn pause_task(&mut self, id: &str) {
        let mut changed = false;
        if let Some(t) = self.state.tasks.iter_mut().find(|t| t.id == id) {
            if matches!(t.state, TaskState::Queued | TaskState::Downloading) {
                engine::request_pause(id);
                t.state = TaskState::Paused; t.paused_by_user = true; t.speed_bps = 0; changed = true;
            }
        }
        if changed { self.mark_dirty(); self.persist_now(); }
    }
    pub fn resume_task(&mut self, id: &str) {
        let mut changed = false;
        if let Some(t) = self.state.tasks.iter_mut().find(|t| t.id == id) {
            if matches!(t.state, TaskState::Paused | TaskState::Failed) {
                t.state = TaskState::Queued; t.paused_by_user = false; t.error.clear(); t.speed_bps = 0; changed = true;
            }
        }
        if changed { self.mark_dirty(); self.persist_now(); }
    }
    pub fn pause_all(&mut self) {
        let ids: Vec<String> = self.state.tasks.iter().filter(|t| matches!(t.state, TaskState::Queued | TaskState::Downloading)).map(|t| t.id.clone()).collect();
        if ids.is_empty() { self.toast("没有可暂停的任务", 0); return; }
        for id in &ids { self.pause_task(id); }
        self.toast(&format!("已暂停 {} 个任务", ids.len()), 1);
    }
    pub fn resume_all(&mut self) {
        let ids: Vec<String> = self.state.tasks.iter().filter(|t| t.state == TaskState::Paused).map(|t| t.id.clone()).collect();
        if ids.is_empty() { self.toast("没有已暂停的任务", 0); return; }
        for id in &ids { self.resume_task(id); }
        self.toast(&format!("已恢复 {} 个任务", ids.len()), 1);
    }
    pub fn delete_task(&mut self, id: &str, delete_file: bool) {
        engine::request_cancel(id);
        let removed = self.state.tasks.iter().find(|t| t.id == id).cloned();
        self.state.tasks.retain(|t| t.id != id);
        if let Some(t) = &removed {
            if delete_file {
                let p = if !t.file_path.is_empty() { t.file_path.clone() } else { Path::new(&t.save_dir).join(&t.name).to_string_lossy().to_string() };
                if !p.trim().is_empty() {
                    if let Ok(meta) = std::fs::metadata(&p) { if meta.is_file() { let _ = std::fs::remove_file(&p); } }
                }
            }
        }
        self.selected.remove(id);
        if self.detail_id.as_deref() == Some(id) { self.detail_id = None; }
        self.persist_now(); self.mark_dirty();
    }
    pub fn redownload_task(&mut self, id: &str) {
        engine::request_cancel(id);
        let mut changed = false;
        if let Some(t) = self.state.tasks.iter_mut().find(|t| t.id == id) {
            if matches!(t.state, TaskState::Downloading | TaskState::Queued) { return; }
            if t.kind.is_p2p() { t.error = format!("当前 Linux 原生精简版未内置 {} P2P 引擎", t.kind.label()); t.state = TaskState::Failed; changed = true; }
            else {
                if !t.file_path.is_empty() { let _ = std::fs::remove_file(&t.file_path); }
                t.downloaded_bytes = 0; t.speed_bps = 0; t.segments.clear(); t.hls_done = 0; t.error.clear(); t.completed_at.clear();
                t.state = TaskState::Queued; t.paused_by_user = false; changed = true;
            }
        }
        if changed { self.persist_now(); self.mark_dirty(); }
    }
    pub fn clear_finished(&mut self) {
        let before = self.state.tasks.len();
        let ids: Vec<String> = self.state.tasks.iter().filter(|t| t.state == TaskState::Completed).map(|t| t.id.clone()).collect();
        self.state.tasks.retain(|t| t.state != TaskState::Completed);
        for id in &ids { self.selected.remove(id); if self.detail_id.as_deref() == Some(id) { self.detail_id = None; } }
        let removed = before - self.state.tasks.len();
        self.persist_now(); self.mark_dirty();
        let msg = if removed > 0 { format!("已清除 {} 个已完成任务（不删除文件）", removed) } else { "没有已完成任务".to_string() };
        self.toast(&msg, if removed > 0 { 1 } else { 0 });
    }
    pub fn rename_task(&mut self, id: &str, new_name: &str) -> Result<(), String> {
        let cleaned = new_name.trim();
        if cleaned.is_empty() { return Err("任务名称不能为空".into()); }
        let mut new_path = String::new();
        let mut old_path = String::new();
        if let Some(t) = self.state.tasks.iter().find(|t| t.id == id) {
            if t.state == TaskState::Downloading { return Err("任务下载中，无法重命名".into()); }
            old_path = t.file_path.clone();
            if !old_path.is_empty() { let parent = Path::new(&old_path).parent().unwrap_or(Path::new(".")); new_path = parent.join(cleaned).to_string_lossy().to_string(); }
        }
        if let Some(t) = self.state.tasks.iter_mut().find(|t| t.id == id) { t.name = cleaned.to_string(); if !new_path.is_empty() { t.file_path = new_path.clone(); } }
        if !old_path.is_empty() && !new_path.is_empty() && old_path != new_path && Path::new(&old_path).exists() { std::fs::rename(&old_path, &new_path).map_err(|e| format!("重命名文件失败: {e}"))?; }
        self.persist_now(); self.mark_dirty(); Ok(())
    }
    pub fn export_text(&self, clipboard: bool) -> String {
        let visible = self.visible_tasks();
        let selected: Vec<&DownloadTask> = visible.iter().filter(|t| self.selected.contains(&t.id)).collect();
        if !selected.is_empty() { export::task_info_text(&selected, clipboard) } else { let all: Vec<&DownloadTask> = visible.iter().collect(); export::task_info_text(&all, clipboard) }
    }
    pub fn copy_text_to_clipboard(text: &str) { if let Some(display) = gdk::Display::default() { let cb = gtk::Clipboard::for_display(&display, &gdk::SELECTION_CLIPBOARD); cb.set_text(text); } }

    // ─── RSS ───
    pub fn fetch_feed_async(&mut self, id: &str) {
        if self.rss_running.contains(id) { return; }
        let Some(feed) = self.state.rss_feeds.iter().find(|f| f.id == id).cloned() else { return; };
        if !(feed.url.to_lowercase().starts_with("http://") || feed.url.to_lowercase().starts_with("https://")) { self.toast("RSS 链接必须是 http(s) 地址", 2); return; }
        self.rss_running.insert(id.to_string());
        let tx = crate::ui::bg_sender();
        let settings = self.state.settings.clone();
        let timeout = settings.receive_timeout_secs.clamp(10, 120);
        let fid = id.to_string();
        std::thread::spawn(move || {
            let result = rss::fetch_feed(&feed.url, &settings, timeout);
            let _ = tx.send(match result { Ok((items, _)) => BgEvent::RssFetched { id: fid, items, error: None }, Err(e) => BgEvent::RssFetched { id: fid, items: vec![], error: Some(e) } });
        });
        self.mark_dirty();
    }
    pub fn handle_rss_fetched(&mut self, id: &str, items: Vec<RssItem>, error: Option<String>) {
        self.rss_running.remove(id);
        if let Some(e) = error {
            let name = if let Some(f) = self.state.rss_feeds.iter_mut().find(|f| f.id == id) { f.last_error = e.clone(); f.name.clone() } else { "RSS".into() };
            self.toast(&format!("RSS「{}」抓取失败：{}", name, e), 2);
            self.persist_now(); self.mark_dirty(); return;
        }
        let Some(idx) = self.state.rss_feeds.iter().position(|f| f.id == id) else { return; };
        let feed = self.state.rss_feeds[idx].clone();
        let first_fetch = feed.last_fetch_at.trim().is_empty();
        let mut history_set: HashSet<String> = feed.history.iter().cloned().collect();
        let prev_downloaded: HashMap<String, bool> = feed.items.iter().map(|i| (i.link.clone(), i.downloaded)).collect();
        let mut new_items: Vec<RssItem> = Vec::new();
        for item in &items {
            if !history_set.contains(&item.link) {
                history_set.insert(item.link.clone());
                if !first_fetch { new_items.push(item.clone()); }
            }
        }
        let mut auto_entries: Vec<LinkEntry> = Vec::new();
        for item in &new_items {
            if feed.auto_download && rss::matches_keywords(item, &feed.include_keywords, &feed.exclude_keywords) {
                auto_entries.push(LinkEntry { url: item.link.clone(), name: String::new(), size: None, checksum: String::new(), file_name_prefilled: false });
            }
        }
        let auto_links: HashSet<String> = auto_entries.iter().map(|e| e.url.clone()).collect();
        let mut processed_items: Vec<RssItem> = items.iter().map(|item| {
            let mut it = item.clone();
            it.downloaded = auto_links.contains(&it.link) || prev_downloaded.get(&it.link).copied().unwrap_or(false);
            it
        }).collect();
        if first_fetch { for it in processed_items.iter_mut() { it.downloaded = prev_downloaded.get(&it.link).copied().unwrap_or(false); } }
        let mut new_history: Vec<String> = feed.history.clone(); new_history.extend(new_items.iter().map(|i| i.link.clone())); if new_history.len() > 500 { let drain = new_history.len() - 500; new_history.drain(0..drain); }
        // 触发自动下载任务（RSS 分类）
        let mut auto_added = 0usize; let mut auto_count = 0usize;
        if !auto_entries.is_empty() {
            let opts = NewTaskOptions { save_dir: self.state.settings.default_save_dir.clone(), queue_id: MAIN_QUEUE_ID.into(), category: "RSS".into(), connections: self.state.settings.default_connections, speed_limit_bps: self.state.settings.default_speed_limit_bps, user_agent: self.state.settings.default_user_agent.clone(), checksum: String::new(), start_paused: false, use_subfolder: self.state.settings.use_named_subfolder, single_name: String::new(), engine: self.state.settings.default_engine, force_ytdlp: false };
            let res = self.add_link_tasks(auto_entries, &opts);
            auto_added = res.0; auto_count = new_items.len();
        }
        if let Some(f) = self.state.rss_feeds.iter_mut().find(|f| f.id == id) {
            f.last_fetch_at = now_str(); f.last_error.clear(); f.items = processed_items; f.history = new_history;
        }
        self.state.rss_feeds[idx].items.truncate(60);
        self.persist_now(); self.mark_dirty();
        let msg = if first_fetch { format!("RSS「{}」首次抓取：已收录 {} 条历史（不自动下载）", feed.name, items.len()) }
            else if auto_added > 0 { format!("RSS「{}」更新：新增 {} 条，自动加入下载 {} 个", feed.name, auto_count, auto_added) }
            else { format!("RSS「{}」更新：新增 {} 条", feed.name, auto_count) };
        self.toast(&msg, 1);
    }

    // ─── Webhook ───
    pub fn dispatch_hook(&self, event: &str, task: &DownloadTask) { webhook::dispatch(&self.state.settings, &self.state.webhooks, event, task); }

    // ─── 后台事件处理 ───
    pub fn handle_bg(&mut self, ev: BgEvent) {
        match ev {
            BgEvent::TaskUpdate { id, state, downloaded, size_bytes, speed_bps, segments, hls_done, hls_total, file_path, name, supports_range, resumable, final_url, content_type } => {
                let mut started = false;
                if let Some(t) = self.state.tasks.iter_mut().find(|t| t.id == id) {
                    let was = t.state;
                    t.state = state; t.downloaded_bytes = downloaded;
                    if size_bytes > 0 { t.size_bytes = size_bytes; }
                    t.speed_bps = if state == TaskState::Downloading { speed_bps } else { 0 };
                    if !segments.is_empty() { t.segments = segments; }
                    if hls_total > 0 { t.hls_done = hls_done; t.hls_total = hls_total; }
                    if !file_path.is_empty() { t.file_path = file_path; }
                    if !name.is_empty() { if t.name.is_empty() { t.name = name; } else if name != t.name && (t.kind == TaskKind::Hls || t.name == export::link_name(&t.url)) { t.name = name; } }
                    t.supports_range = supports_range; t.resumable = resumable;
                    if !final_url.is_empty() { t.final_url = final_url; }
                    if !content_type.is_empty() { if content_type.to_lowercase().contains("mpegurl") { t.kind = TaskKind::Hls; } t.content_type = content_type; }
                    if was != TaskState::Downloading && state == TaskState::Downloading { started = true; t.error.clear(); }
                    if state == TaskState::Completed { t.speed_bps = 0; }
                }
                if started { if let Some(t) = self.state.tasks.iter().find(|t| t.id == id).cloned() { self.dispatch_hook("task.started", &t); } }
                self.mark_dirty();
            }
            BgEvent::TaskFinished { id, state, error, size_bytes, downloaded, file_path, name } => {
                let mut task_snapshot: Option<DownloadTask> = None;
                let mut was_completed = false; let mut was_failed = false;
                if let Some(t) = self.state.tasks.iter_mut().find(|t| t.id == id) {
                    t.state = state; t.speed_bps = 0;
                    if !error.is_empty() { t.error = error.clone(); }
                    if size_bytes > 0 { t.size_bytes = size_bytes; }
                    if downloaded > 0 { t.downloaded_bytes = downloaded; }
                    if !file_path.is_empty() { t.file_path = file_path.clone(); }
                    if !name.is_empty() { if t.name.is_empty() { t.name = name; } else if name != t.name && (t.kind == TaskKind::Hls || t.name == export::link_name(&t.url)) { t.name = name; } }
                    if state == TaskState::Completed {
                        t.completed_at = now_str(); t.error.clear(); t.paused_by_user = false;
                        if t.size_bytes > 0 { t.downloaded_bytes = t.size_bytes; }
                        for s in t.segments.iter_mut() { s.pos = s.end; s.speed_bps = 0; }
                        was_completed = true;
                    } else if state == TaskState::Failed { was_failed = true; }
                    task_snapshot = Some(t.clone());
                }
                if was_completed { if let Some(t) = &task_snapshot { self.dispatch_hook("task.completed", t); self.toast(&format!("下载完成：{}", t.name), 1); store::log(&format!("任务完成: {} -> {}", t.id, t.file_path)); } }
                if was_failed { if let Some(t) = &task_snapshot { self.dispatch_hook("task.failed", t); self.toast(&format!("下载失败：{} — {}", t.name, error), 2); store::log(&format!("任务失败: {}: {}", t.id, error)); } }
                self.persist_now(); self.mark_dirty();
            }
            BgEvent::Toast { message, kind } => self.toast(&message, kind),
            BgEvent::ProbeDone { result } => { self.probe_result = Some(result); }
            BgEvent::RssFetched { id, items, error } => self.handle_rss_fetched(&id, items, error),
            BgEvent::WebhookTest { name, result } => match result { Ok(code) if (200..300).contains(&code) => self.toast(&format!("Webhook「{}」测试成功：HTTP {}", name, code), 1), Ok(code) => self.toast(&format!("Webhook「{}」返回 HTTP {}", name, code), 2), Err(e) => self.toast(&format!("Webhook「{}」失败：{}", name, e), 2) },
            BgEvent::GrabLog { line } => {
                if !self.grab_log.is_empty() { self.grab_log.push('\n'); }
                self.grab_log.push_str(&line);
                let lines: Vec<&str> = self.grab_log.lines().collect();
                if lines.len() > 300 { self.grab_log = lines[lines.len() - 300..].join("\n"); }
            }
            BgEvent::GrabDone { summary, error } => {
                self.grab_running = false;
                match error { Some(e) => { if !self.grab_log.is_empty() { self.grab_log.push('\n'); } self.grab_log.push_str(&format!("抓取失败：{e}")); self.toast(&format!("站点抓取失败：{e}"), 2); }, None => self.toast(&summary, 1) }
            }
            BgEvent::Wake => self.mark_dirty(),
        }
    }

    /// 剪贴板链接监听（并入自 qwdownload-native）；由 UI 定时器传入当前剪贴板文本。
    pub fn handle_clipboard_text(&mut self, text: &str) {
        if !self.state.settings.clipboard_watch { return; }
        let t = text.trim().to_string();
        if t.is_empty() || t == self.clipboard_last { return; }
        self.clipboard_last = t.clone();
        let low = t.to_lowercase();
        if !(low.starts_with("http://") || low.starts_with("https://") || low.starts_with("ftp://") || low.starts_with("m3u8dl:")) { return; }
        if self.state.tasks.iter().any(|x| x.url == t || x.url == t.trim_matches(|c| c == '"' || c == '\'')) { return; }
        let opts = NewTaskOptions { save_dir: self.state.settings.default_save_dir.clone(), queue_id: MAIN_QUEUE_ID.into(), category: "剪贴板".into(), connections: self.state.settings.default_connections, speed_limit_bps: self.state.settings.default_speed_limit_bps, user_agent: self.state.settings.default_user_agent.clone(), checksum: String::new(), start_paused: false, use_subfolder: false, single_name: String::new(), engine: self.state.settings.default_engine, force_ytdlp: false };
        let entry = LinkEntry { url: t.clone(), name: String::new(), size: None, checksum: String::new(), file_name_prefilled: false };
        let (added, _errs) = self.add_link_tasks(vec![entry], &opts);
        if added > 0 { self.toast(&format!("剪贴板捕获：已添加下载任务 {}", t.chars().take(48).collect::<String>()), 1); }
    }

    // ─── 调度 tick ───
    pub fn tick(&mut self) {
        if self.dirty && self.last_persist.elapsed() >= Duration::from_millis(1500) { self.persist_now(); }
        let tx = crate::ui::bg_sender();
        let queues = self.state.queues.clone();
        let settings = self.state.settings.clone();
        let now_time = chrono::Local::now().time();
        for q in &queues {
            let active_now = q.enabled && q.in_schedule(now_time);
            if !active_now { continue; }
            let mut running: u32 = self.state.tasks.iter().filter(|t| t.queue_id == q.id && (t.state == TaskState::Downloading || (engine::is_running(&t.id) && t.state != TaskState::Paused))).count() as u32;
            let mut candidates: Vec<String> = self.state.tasks.iter().filter(|t| t.queue_id == q.id && t.state == TaskState::Queued && !engine::is_running(&t.id) && !t.kind.is_p2p()).map(|t| t.id.clone()).collect();
            // 新任务优先按添加顺序（created_at 升序）
            candidates.sort_by_key(|id| self.state.task(id).map(|t| t.created_at.clone()).unwrap_or_default());
            for id in candidates {
                if running >= q.max_concurrent.max(1) { break; }
                if let Some(t) = self.state.tasks.iter_mut().find(|t| t.id == id) {
                    t.state = TaskState::Downloading; t.speed_bps = 0; t.error.clear();
                }
                if let Some(t) = self.state.tasks.iter().find(|t| t.id == id).cloned() {
                    engine::start_task(t.clone(), settings.clone(), Some(q.clone()), tx.clone());
                    running += 1;
                    self.dispatch_hook("task.started", &t);
                    store::log(&format!("开始任务: {} ({})", t.name, t.id));
                }
            }
        }
        // 定时 RSS 扫描（每 20 秒检查一次是否到期）
        if self.state.settings.rss_enabled && self.last_rss_scan.elapsed() >= Duration::from_secs(20) {
            self.last_rss_scan = Instant::now();
            let interval = Duration::from_secs(self.state.settings.rss_refresh_minutes.max(1) * 60);
            let ids: Vec<String> = self.state.rss_feeds.iter().filter(|f| {
                if self.rss_running.contains(&f.id) { return false; }
                if f.last_fetch_at.trim().is_empty() { return self.started_at.elapsed() > Duration::from_secs(4); }
                match chrono::NaiveDateTime::parse_from_str(&f.last_fetch_at, "%Y-%m-%d %H:%M:%S") {
                    Ok(dt) => chrono::Local::now().naive_local().signed_duration_since(dt).to_std().map(|d| d >= interval).unwrap_or(false),
                    Err(_) => true,
                }
            }).map(|f| f.id.clone()).collect();
            for id in ids { self.fetch_feed_async(&id); }
        }
    }

    pub fn find_probe_result(&mut self) -> Option<Result<ProbeInfo, String>> { self.probe_result.take() }

    pub fn summary_json(&self) -> serde_json::Value {
        serde_json::json!({ "tasks": self.state.tasks.len(), "active": self.active_count(), "completed": self.count_filter(DownloadStatusFilter::Completed), "failed": self.count_filter(DownloadStatusFilter::Failed), "paused": self.count_filter(DownloadStatusFilter::Paused), "speedBps": self.total_speed() })
    }
}
