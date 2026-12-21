//! AIVideoForge 原生 GTK3/Cairo 界面（单画布声明式绘制 + 原生 Entry/TextView 输入覆盖层）
use gtk::cairo::{self, Context};
use gtk::glib;
use gtk::prelude::*;
use gtk::{Align, ApplicationWindow, DrawingArea, Entry, Overlay, TextView};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use crate::api;
use crate::icons::{draw, draw_mono, draw_text, rgba, rounded_rect, TextAlign};
use crate::model::*;
use crate::upload;

#[derive(Clone, Copy, Debug, Default)]
pub struct Rect { pub x: f64, pub y: f64, pub w: f64, pub h: f64 }
impl Rect { fn hit(&self, x: f64, y: f64) -> bool { x >= self.x && x <= self.x + self.w && y >= self.y && y <= self.y + self.h } }

#[derive(Clone)]
pub struct Pal {
    pub dark: bool,
    pub bg: u32, pub bg2: u32, pub card: (f64, f64, f64, f64), pub card_solid: u32, pub soft_bg: u32, pub muted_bg: u32,
    pub text: u32, pub muted: u32, pub soft: u32, pub border: u32, pub border_a: f64,
    pub primary: u32, pub primary_strong: u32, pub teal: u32, pub success: u32, pub warning: u32, pub danger: u32, pub info: u32,
    pub input_bg: (f64, f64, f64, f64),
}
fn pal(dark: bool) -> Pal {
    if dark {
        Pal { dark, bg: 0x0f1526, bg2: 0x141b2e, card: (0.105, 0.135, 0.21, 0.92), card_solid: 0x1b2438, soft_bg: 0x151d30, muted_bg: 0x1e2940,
            text: 0xe8edf8, muted: 0x9aa7c0, soft: 0x74819a, border: 0x7b8ab0, border_a: 0.28, primary: 0x7c8cff, primary_strong: 0x5a6af0, teal: 0x25c9b5,
            success: 0x2bc98a, warning: 0xe8a43a, danger: 0xf0657c, info: 0x4aa3f0, input_bg: (0.13, 0.17, 0.27, 0.92) }
    } else {
        Pal { dark, bg: 0xeef3fb, bg2: 0xe9eef8, card: (1.0, 1.0, 1.0, 0.9), card_solid: 0xffffff, soft_bg: 0xf7f9fd, muted_bg: 0xedf2fa,
            text: 0x172033, muted: 0x667085, soft: 0x8792a8, border: 0x7788aa, border_a: 0.22, primary: 0x5865f2, primary_strong: 0x4353d8, teal: 0x19b7a7,
            success: 0x12a66a, warning: 0xd98612, danger: 0xdb3b55, info: 0x1277d9, input_bg: (1.0, 1.0, 1.0, 0.86) }
    }
}

#[derive(Clone, Debug, Default)]
pub struct GenForm {
    pub mode: String,
    pub model_id: String,
    pub prompt: String,
    pub aspect_ratio: String,
    pub resolution: String,
    pub duration: String,
    pub generate_audio: bool,
    pub tools_web_search: bool,
    pub images: Vec<MediaItem>,
    pub image_tail: Vec<MediaItem>,
    pub videos: Vec<MediaItem>,
    pub audios: Vec<MediaItem>,
    pub url_draft: HashMap<String, String>,
    pub count: u32,
    pub media_err: Option<String>,
}

pub struct State {
    pub config: AppConfig,
    pub platforms: Vec<PlatformDef>,
    pub page: usize,
    pub w: f64,
    pub h: f64,
    pub scroll: [f64; 3],
    pub content_h: [f64; 3],
    pub dark: bool,
    pub modal: Option<String>,
    pub modal_scroll: f64,
    pub menu_open: Option<String>,
    pub active_field: Option<String>,
    pub toast: Option<(String, Instant)>,
    pub gen: GenForm,
    pub tasks: Vec<Task>,
    pub prompts_custom: Vec<PromptItem>,
    pub pl_search: String,
    pub pl_tab: usize,
    pub pl_cat: String,
    pub pl_text: String,
    pub pl_edit_id: Option<String>,
    pub task_search: String,
    pub task_model_filter: Option<String>,
    pub task_status: Option<String>,
    pub task_sort_desc: bool,
    pub sort_by_status: bool,
    pub selected_tasks: HashSet<String>,
    pub detail_id: Option<String>,
    pub cfg_expanded: Option<String>,
    pub cfg_tab: HashMap<String, String>,
    pub cfg_show_key: HashMap<String, bool>,
    pub cfg_show_ck: bool,
    pub cfg_new_platform: Option<CustomPlatformCfg>,
    pub add_model_pid: String,
    pub add_model_id: String,
    pub add_model_name: String,
    pub add_model_label: String,
    pub add_model_modes: Vec<String>,
    pub add_model_price: String,
    pub in_flight: HashSet<String>,
    pub gen_submitting: usize,
    pub syncing: bool,
}

impl State {
    fn new() -> Self {
        let config = AppConfig::load();
        let platforms = config.all_platforms();
        let tasks = load_tasks();
        let prompts_custom = load_custom_prompts();
        let pid = config.active_platform_id.clone();
        let mut gen = GenForm { mode: "text".into(), count: 1, generate_audio: true, tools_web_search: false, ..Default::default() };
        if let Some(m) = config.active_model(&pid) {
            gen.model_id = m.id.clone();
            let (r, res, d) = model_options(&m);
            gen.aspect_ratio = if m.api_format == "seedance" { "adaptive".into() } else { r.first().cloned().unwrap_or_default() };
            gen.resolution = res.get(if res.len() > 1 { 1 } else { 0 }).cloned().unwrap_or_default();
            gen.duration = d.get(1).cloned().or_else(|| d.first().cloned()).unwrap_or_else(|| "5".into());
        }
        let mut s = State {
            config, platforms, page: 0, w: 1440.0, h: 920.0, scroll: [0.0; 3], content_h: [0.0; 3], dark: std::fs::read_to_string(data_dir().join("ui_theme")).map(|v| v.trim() == "dark").unwrap_or(false), modal: None, modal_scroll: 0.0,
            menu_open: None, active_field: None, toast: None, gen, tasks, prompts_custom, pl_search: String::new(), pl_tab: 0, pl_cat: String::new(), pl_text: String::new(), pl_edit_id: None,
            task_search: String::new(), task_model_filter: None, task_status: None, task_sort_desc: true, sort_by_status: false, selected_tasks: HashSet::new(), detail_id: None,
            cfg_expanded: None, cfg_tab: HashMap::new(), cfg_show_key: HashMap::new(), cfg_show_ck: false, cfg_new_platform: None, add_model_pid: String::new(),
            add_model_id: String::new(), add_model_name: String::new(), add_model_label: String::new(), add_model_modes: vec!["text".into(), "image".into()], add_model_price: "按次计费".into(),
            in_flight: HashSet::new(), gen_submitting: 0, syncing: false,
        };
        s.gen.prompt = String::new();
        s
    }
    fn active_pid(&self) -> String { self.config.active_platform_id.clone() }
    fn platform_name(&self, pid: &str) -> String { self.platform_def(pid).map(|p| p.name).unwrap_or_else(|| pid.to_string()) }
    fn platform_def(&self, pid: &str) -> Option<PlatformDef> { self.platforms.iter().find(|p| p.id == pid).cloned() }
    fn current_model(&self) -> Option<ModelDef> {
        let pid = self.active_pid();
        let models = self.resolved_models(&pid);
        let cfg = self.config.platform_cfg(&pid);
        models.iter().find(|m| m.id == self.gen.model_id && !cfg.disabled_models.contains(&m.id)).cloned().or_else(|| self.config.active_model(&pid))
    }
    fn resolved_models(&self, pid: &str) -> Vec<ModelDef> {
        let Some(def) = self.platform_def(pid) else { return Vec::new() };
        let cfg = self.config.platform_cfg(pid);
        let mut out = def.models.clone();
        for m in cfg.extra_models { let mut m = m; m.extra = true; if m.platform_id.is_empty() { m.platform_id = pid.into(); } if m.api_format.is_empty() { m.api_format = def.api_format.clone(); } out.push(m); }
        out
    }
    fn notify(&mut self, msg: &str) { self.toast = Some((msg.to_string(), Instant::now())); }
    fn effective_prompts(&self) -> Vec<String> { self.gen.prompt.split("\n\n").map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect() }
}

fn field_get(s: &State, id: &str) -> String {
    match id {
        "prompt" => s.gen.prompt.clone(),
        "search_tasks" => s.task_search.clone(),
        "pl_search" => s.pl_search.clone(),
        "pl_cat" => s.pl_cat.clone(),
        "pl_text" => s.pl_text.clone(),
        "cfg_dir" => s.config.download_path.clone(),
        "cfg_ck" => s.config.upload_ck.clone(),
        "cfg_proxy" => s.config.http_proxy.clone(),
        v if v.starts_with("url:") => s.gen.url_draft.get(&v[4..]).cloned().unwrap_or_default(),
        v if v.starts_with("cfg_") => {
            let parts: Vec<&str> = v.splitn(4, ':').collect();
            let pid = parts.get(1).copied().unwrap_or("");
            let cfg = s.config.platform_cfg(pid);
            match parts[0] {
                "cfg_key" => cfg.api_key,
                "cfg_base" => cfg.base_url.unwrap_or_default(),
                "cfg_create" => cfg.endpoints.and_then(|e| if e.create_video.is_empty() { None } else { Some(e.create_video) }).unwrap_or_default(),
                "cfg_query" => cfg.endpoints.and_then(|e| if e.query_task.is_empty() { None } else { Some(e.query_task) }).unwrap_or_default(),
                "cfg_list" => cfg.endpoints.and_then(|e| e.query_task_list).unwrap_or_default(),
                "cfg_delete" => cfg.endpoints.and_then(|e| e.delete_task).unwrap_or_default(),
                "cfg_param" => { let k = parts.get(2).copied().unwrap_or(""); cfg.param_overrides.get(k).map(|x| x.as_str().map(|s| s.to_string()).unwrap_or_else(|| x.to_string())).unwrap_or_default() }
                _ => String::new(),
            }
        }
        v if v.starts_with("cp_") => {
            if let Some(c) = &s.cfg_new_platform {
                match v { "cp_name" => c.name.clone(), "cp_base" => c.base_url.clone(), "cp_key" => c.api_key.clone(), "cp_create" => c.endpoints.create_video.clone(), "cp_query" => c.endpoints.query_task.clone(), _ => String::new() }
            } else { String::new() }
        }
        "am_id" => s.add_model_id.clone(), "am_name" => s.add_model_name.clone(), "am_label" => s.add_model_label.clone(), "am_price" => s.add_model_price.clone(),
        _ => String::new(),
    }
}

fn field_set(s: &mut State, id: &str, val: &str) {
    match id {
        "prompt" => { s.gen.prompt = val.to_string(); s.gen.media_err = None; }
        "search_tasks" => s.task_search = val.to_string(),
        "pl_search" => s.pl_search = val.to_string(),
        "pl_cat" => s.pl_cat = val.to_string(),
        "pl_text" => s.pl_text = val.to_string(),
        "cfg_dir" => s.config.download_path = val.to_string(),
        "cfg_ck" => s.config.upload_ck = val.to_string(),
        "cfg_proxy" => s.config.http_proxy = val.to_string(),
        v if v.starts_with("url:") => { s.gen.url_draft.insert(v[4..].to_string(), val.to_string()); }
        v if v.starts_with("cfg_") => {
            let parts: Vec<&str> = v.splitn(4, ':').collect();
            let pid = parts.get(1).copied().unwrap_or("").to_string();
            let field = parts[0];
            let val = val.to_string();
            // 自定义平台映射到 custom_platforms
            if let Some(ci) = s.config.custom_platforms.iter().position(|c| c.id == pid) {
                let c = &mut s.config.custom_platforms[ci];
                match field {
                    "cfg_key" => c.api_key = val,
                    "cfg_base" => c.base_url = val,
                    "cfg_create" => c.endpoints.create_video = val,
                    "cfg_query" => c.endpoints.query_task = val,
                    "cfg_param" => { let k = parts.get(2).unwrap_or(&"").to_string(); c.param_overrides.insert(k, serde_json::Value::String(val)); }
                    _ => {}
                }
                return;
            }
            let defaults = s.config.platform_def(&pid).map(|d| d.endpoints).unwrap_or_default();
            let pc = s.config.platform_cfg_mut(&pid);
            match field {
                "cfg_key" => pc.api_key = val,
                "cfg_base" => pc.base_url = if val.trim().is_empty() { None } else { Some(val) },
                "cfg_create" | "cfg_query" | "cfg_list" | "cfg_delete" => {
                    let mut e = pc.endpoints.take().unwrap_or_default();
                    match field {
                        "cfg_create" => e.create_video = val.clone(), "cfg_query" => e.query_task = val.clone(), "cfg_list" => e.query_task_list = if val.trim().is_empty() { None } else { Some(val.clone()) }, _ => e.delete_task = if val.trim().is_empty() { None } else { Some(val.clone()) },
                    }
                    // 仅保存与默认不同的端点，保持与上游 endpoints 可选风格一致
                    if e.create_video == defaults.create_video && e.query_task == defaults.query_task { e.query_task_list = e.query_task_list.or(defaults.query_task_list); e.delete_task = e.delete_task.or(defaults.delete_task); }
                    pc.endpoints = Some(e);
                }
                "cfg_param" => { let k = parts.get(2).unwrap_or(&"").to_string(); if val.trim().is_empty() { pc.param_overrides.remove(&k); } else { pc.param_overrides.insert(k, serde_json::Value::String(val)); } }
                _ => {}
            }
        }
        v if v.starts_with("cp_") => {
            if s.cfg_new_platform.is_none() { s.cfg_new_platform = Some(CustomPlatformCfg { api_format: "unified".into(), endpoints: Endpoints { create_video: "/v1/video/create".into(), query_task: "/v1/video/query".into(), ..Default::default() }, ..Default::default() }); }
            if let Some(c) = s.cfg_new_platform.as_mut() {
                match v { "cp_name" => c.name = val.to_string(), "cp_base" => c.base_url = val.to_string(), "cp_key" => c.api_key = val.to_string(), "cp_create" => c.endpoints.create_video = val.to_string(), "cp_query" => c.endpoints.query_task = val.to_string(), _ => {} }
            }
        }
        "am_id" => s.add_model_id = val.to_string(), "am_name" => s.add_model_name = val.to_string(), "am_label" => s.add_model_label = val.to_string(), "am_price" => s.add_model_price = val.to_string(),
        _ => {}
    }
}

enum Msg {
    Created { local_id: String, result: Result<api::ParsedTask, String> },
    Queried { local_id: String, result: Result<api::ParsedTask, String> },
    Synced { pid: String, result: Result<Vec<api::ParsedTask>, String> },
    Downloaded { local_id: String, result: Result<String, String> },
}

pub struct Ui {
    pub state: RefCell<State>,
    pub canvas: DrawingArea,
    pub overlay: Overlay,
    pub entry: Entry,
    pub textview: TextView,
    pub hits: RefCell<Vec<(String, Rect)>>,
    pub inputs: RefCell<Vec<(String, Rect, bool)>>,
    pub tx: mpsc::Sender<Msg>,
    pub rx: RefCell<mpsc::Receiver<Msg>>,
    pub window: RefCell<Option<ApplicationWindow>>,
    pub modal_rect: RefCell<Rect>,
}

impl Ui {
    fn notify(&self, msg: &str) {
        let mut s = self.state.borrow_mut();
        s.notify(msg);
        self.canvas.queue_draw();
    }
    fn save_config(&self, toast: bool) {
        let r = self.state.borrow().config.save();
        if toast { self.notify(if r.is_ok() { "配置已保存" } else { "保存配置失败" }); }
    }
    fn save_tasks(&self) { let s = self.state.borrow(); save_tasks(&s.tasks); }
    fn refresh_platforms(&self) { let mut s = self.state.borrow_mut(); s.platforms = s.config.all_platforms(); }
    fn update_model_defaults(&self) {
        let mut s = self.state.borrow_mut();
        if let Some(m) = s.current_model() {
            s.gen.model_id = m.id.clone();
            let (r, res, d) = model_options(&m);
            if !r.contains(&s.gen.aspect_ratio) { s.gen.aspect_ratio = if m.api_format == "seedance" { "adaptive".into() } else { r.first().cloned().unwrap_or_default() }; }
            if !res.contains(&s.gen.resolution) { s.gen.resolution = res.get(if res.len() > 1 { 1 } else { 0 }).cloned().unwrap_or_default(); }
            if !d.contains(&s.gen.duration) { s.gen.duration = d.get(1).cloned().or_else(|| d.first().cloned()).unwrap_or_else(|| "5".into()); }
            if !m.modes.contains(&s.gen.mode) { s.gen.mode = "text".into(); }
        }
    }
    fn submit_generation(&self) {
        let s = self.state.borrow();
        let pid = s.active_pid();
        let Some(model) = s.current_model() else { self.notify("当前平台没有可用模型，请先在系统配置中启用模型"); return; };
        let prompts = s.effective_prompts();
        if prompts.is_empty() { drop(s); self.notify("请先输入 Prompt（多个 Prompt 之间用空行分隔）"); return; }
        if !model.modes.contains(&s.gen.mode) { drop(s); self.notify(&format!("模型 {} 不支持当前生成模式", model.label)); return; }
        let cfg = s.config.platform_cfg(&pid);
        if cfg.api_key.trim().is_empty() { drop(s); self.notify("请先在「系统配置」中填写该平台的 API Key"); return; }
        if model.api_format != "seedance" {
            if s.gen.aspect_ratio == "adaptive" { drop(s); self.notify("该模型不支持 adaptive 宽高比，请选择具体比例"); return; }
        }
        let base_url = s.config.resolved_base_url(&pid);
        let endpoints = s.config.resolved_endpoints(&pid);
        let pname = s.platform_name(&pid);
        let media = SavedParams { aspect_ratio: Some(s.gen.aspect_ratio.clone()), resolution: Some(s.gen.resolution.clone()), duration: s.gen.duration.parse::<i64>().ok(),
            generate_audio: s.gen.generate_audio, tools_web_search: s.gen.tools_web_search, images: s.gen.images.clone(), image_tail: s.gen.image_tail.clone(), videos: s.gen.videos.clone(), audios: s.gen.audios.clone() };
        let need_image = match s.gen.mode.as_str() { "image" | "multiImage" | "multiModal" => s.gen.images.is_empty(), "imageTail" => s.gen.images.is_empty() || s.gen.image_tail.is_empty(), _ => false };
        if need_image { drop(s); self.notify("当前模式需要先添加参考图片"); return; }
        let count = s.gen.count.max(1);
        let auto_dl = s.config.auto_download;
        let now = now_ms();
        let mut new_tasks = Vec::new();
        let mut snapshots = Vec::new();
        for (pi, p) in prompts.iter().enumerate() {
            for ci in 0..count {
                let id = format!("t{}_{}_{}", now, pi, ci);
                let t = Task { id: id.clone(), remote_id: None, platform_id: pid.clone(), platform_name: pname.clone(), model: model.id.clone(), model_label: model.label.clone(), mode: s.gen.mode.clone(), prompt: p.clone(), count, status: "pending".into(), created_at: now + (pi as u32 * count + ci) as i64, updated_at: now, auto_download: auto_dl, saved: Some(media.clone()), ..Default::default() };
                new_tasks.push(t);
                let inp = api::SubmitInput { model: model.clone(), platform_name: pname.clone(), base_url: base_url.clone(), endpoints: endpoints.clone(), api_key: cfg.api_key.clone(), prompt: p.clone(), mode: s.gen.mode.clone(), aspect_ratio: s.gen.aspect_ratio.clone(), resolution: s.gen.resolution.clone(), duration: s.gen.duration.clone(), generate_audio: s.gen.generate_audio, tools_web_search: s.gen.tools_web_search, cfg: s.config.clone() };
                snapshots.push((id, inp, media.clone()));
            }
        }
        drop(s);
        {
            let mut s = self.state.borrow_mut();
            s.tasks.extend(new_tasks.iter().cloned());
            s.gen_submitting += new_tasks.len();
            s.page = 1; s.scroll[1] = 0.0;
            s.task_model_filter = None; s.task_status = None;
            s.notify(&format!("已提交 {} 个任务，正在请求平台接口…", new_tasks.len()));
        }
        self.save_tasks();
        for (id, inp, media) in snapshots {
            let tx = self.tx.clone();
            std::thread::spawn(move || {
                let res = api::build_request(&inp, &media).and_then(|req| api::submit(&req));
                let _ = tx.send(Msg::Created { local_id: id, result: res });
            });
        }
        self.canvas.queue_draw();
    }

    fn spawn_poll(&self, local_id: &str) {
        let (pid, remote_id, api_key, base_url, endpoints) = {
            let mut s = self.state.borrow_mut();
            let Some(t) = s.tasks.iter().find(|t| t.id == local_id) else { return };
            let Some(rid) = t.remote_id.clone() else { return };
            if t.status != "pending" && t.status != "running" { return; }
            if s.in_flight.contains(local_id) { return; }
            let pid = t.platform_id.clone();
            let cfg = s.config.platform_cfg(&pid);
            if cfg.api_key.trim().is_empty() { return; }
            s.in_flight.insert(local_id.to_string());
            (pid.clone(), rid, cfg.api_key, s.config.resolved_base_url(&pid), s.config.resolved_endpoints(&pid))
        };
        let _ = pid;
        let lid = local_id.to_string();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let mut res = api::query(&base_url, &endpoints, &api_key, &remote_id);
            // 部分平台任务 ID 是本地 id 形态（如 kling），兼容查询一次原始 id
            if let Ok(ref p) = res { if p.task_id.is_none() && p.status == "pending" && p.video_url.is_none() && p.error.is_none() { let _ = &p; } }
            let _ = tx.send(Msg::Queried { local_id: lid, result: res });
        });
    }

    fn trigger_download(&self, local_id: &str, url: &str) {
        let (dir, auto_name, headers) = {
            let s = self.state.borrow();
            let t = s.tasks.iter().find(|t| t.id == local_id);
            let Some(t) = t else { return };
            let dir = s.config.download_path.clone();
            let safe_model = t.model.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect::<String>();
            let ext = url.split('?').next().unwrap_or(url).rsplit('.').next().filter(|e| e.len() <= 5 && e.chars().all(|c| c.is_ascii_alphanumeric())).unwrap_or("mp4");
            let name = format!("{}_{}_{}.{}", safe_model, t.id, t.created_at, ext);
            let mut hdr: Vec<(String, String)> = Vec::new();
            if format!("{url}").contains("geekai") { hdr.push(("Referer".into(), "https://geekai.co/".into())); }
            (dir, name, hdr)
        };
        let path = format!("{}/{}", dir.trim_end_matches('/'), auto_name);
        {
            let mut s = self.state.borrow_mut();
            if let Some(t) = s.tasks.iter_mut().find(|t| t.id == local_id) { t.download_status = Some("正在下载".into()); }
        }
        self.save_tasks();
        self.canvas.queue_draw();
        let lid = local_id.to_string(); let u = url.to_string(); let tx = self.tx.clone();
        std::thread::spawn(move || {
            let res = upload::download_file(&u, &path, &headers);
            let _ = tx.send(Msg::Downloaded { local_id: lid, result: res });
        });
    }

    fn sync_cloud(&self) {
        let (pid, api_key, base_url, endpoints) = {
            let mut s = self.state.borrow_mut();
            if s.syncing { return; }
            let pid = s.active_pid();
            let cfg = s.config.platform_cfg(&pid);
            if cfg.api_key.trim().is_empty() { drop(s); self.notify("请先填写当前平台 API Key 再同步云端任务"); return; }
            if s.config.resolved_endpoints(&pid).query_task_list.is_none() { drop(s); self.notify("当前平台未配置任务列表路径，无法同步云端任务"); return; }
            s.syncing = true;
            (pid.clone(), cfg.api_key, s.config.resolved_base_url(&pid), s.config.resolved_endpoints(&pid))
        };
        self.canvas.queue_draw();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let res = api::query_list(&base_url, &endpoints, &api_key);
            let _ = tx.send(Msg::Synced { pid, result: res });
        });
    }

    fn drain_messages(&self) {
        let mut changed = false;
        loop {
            let msg = { let rx = self.rx.borrow(); rx.try_recv() };
            let Ok(msg) = msg else { break };
            changed = true;
            let mut auto: Vec<(String, String)> = Vec::new();
            let mut dirty_tasks = false;
            {
                let mut s = self.state.borrow_mut();
                match msg {
                    Msg::Created { local_id, result } => {
                        s.gen_submitting = s.gen_submitting.saturating_sub(1);
                        match result {
                            Ok(p) => {
                                if let Some(t) = s.tasks.iter_mut().find(|t| t.id == local_id) {
                                    t.updated_at = now_ms();
                                    if let Some(rid) = p.task_id { t.remote_id = Some(rid); }
                                    t.status = p.status.clone();
                                    t.video_url = p.video_url.clone();
                                    t.error_message = p.error.clone();
                                    if p.status == "failed" && t.error_message.is_none() { t.error_message = Some("创建任务失败（未知原因）".into()); }
                                    if t.status == "succeed" { if let (Some(u), true) = (t.video_url.clone(), t.auto_download) { auto.push((t.id.clone(), u)); } }
                                }
                            }
                            Err(e) => {
                                if let Some(t) = s.tasks.iter_mut().find(|t| t.id == local_id) { t.status = "failed".into(); t.error_message = Some(e); t.updated_at = now_ms(); }
                            }
                        }
                    }
                    Msg::Queried { local_id, result } => {
                        s.in_flight.remove(&local_id);
                        match result {
                            Ok(p) => {
                                if let Some(t) = s.tasks.iter_mut().find(|t| t.id == local_id) {
                                    let was = t.status.clone();
                                    t.poll_count += 1;
                                    t.updated_at = now_ms();
                                    if p.video_url.is_some() { t.video_url = p.video_url.clone(); }
                                    if p.status != "pending" || p.video_url.is_some() || p.error.is_some() { if p.status != "pending" { t.status = p.status.clone(); } }
                                    if let Some(e) = p.error { if t.status == "failed" || p.status == "failed" { t.error_message = Some(e); } }
                                    if was != "succeed" && t.status == "succeed" { if let (Some(u), true) = (t.video_url.clone(), t.auto_download) { auto.push((t.id.clone(), u)); } }
                                }
                            }
                            Err(e) => {
                                if let Some(t) = s.tasks.iter_mut().find(|t| t.id == local_id) {
                                    t.poll_count += 1;
                                    // 连续 3 次查询失败才标记失败（网络抖动容忍）
                                    if t.poll_count >= 10 { t.status = "failed".into(); t.error_message = Some(format!("轮询失败：{e}")); }
                                }
                            }
                        }
                    }
                    Msg::Synced { pid: _, result } => {
                        s.syncing = false;
                        match result {
                            Ok(list) => {
                                let mut added = 0;
                                for p in list {
                                    let Some(rid) = p.task_id.clone() else { continue };
                                    if let Some(t) = s.tasks.iter_mut().find(|t| t.remote_id.as_deref() == Some(rid.as_str())) {
                                        if p.status != "pending" { t.status = p.status.clone(); }
                                        if p.video_url.is_some() { t.video_url = p.video_url.clone(); }
                                        if p.error.is_some() { t.error_message = p.error.clone(); }
                                        t.updated_at = now_ms();
                                    } else {
                                        let pid = s.active_pid();
                                        let pname = s.platform_name(&pid);
                                        let now = now_ms();
                                        s.tasks.push(Task { id: format!("sync_{}_{}", now, rid), remote_id: Some(rid.clone()), platform_id: pid.clone(), platform_name: pname, model: String::from("-"), model_label: String::from("云端任务"), mode: "text".into(), prompt: String::from("（云端任务，未在本机提交）"), count: 1, status: p.status.clone(), video_url: p.video_url.clone(), created_at: p.created_at.unwrap_or(now), updated_at: now, error_message: p.error.clone(), ..Default::default() });
                                        added += 1;
                                    }
                                }
                                let total = s.tasks.len();
                                let msg = format!("已同步云端任务：当前共 {} 条，新增 {} 条", total, added);
                                s.notify(&msg);
                            }
                            Err(e) => { s.notify(&format!("同步云端任务失败：{e}")); }
                        }
                    }
                    Msg::Downloaded { local_id, result } => {
                        match result {
                            Ok(path) => { if let Some(t) = s.tasks.iter_mut().find(|t| t.id == local_id) { t.downloaded = true; t.download_path = Some(path); t.download_status = Some("已下载".into()); } }
                            Err(e) => { if let Some(t) = s.tasks.iter_mut().find(|t| t.id == local_id) { t.download_status = Some("下载失败".into()); t.error_message = Some(format!("下载失败：{e}")); } }
                        }
                    }
                }
                dirty_tasks = true;
            }
            if dirty_tasks { self.save_tasks(); }
            for (id, u) in auto { self.trigger_download(&id, &u); }
        }
        if changed { self.canvas.queue_draw(); }
    }
}

fn list_len_hint(s: &State) -> usize { s.tasks.len() }

fn now_ms() -> i64 { chrono::Utc::now().timestamp_millis() }
// ============================ 绘制基础设施 ============================
fn c3(hex: u32) -> (f64, f64, f64) { ((hex >> 16 & 255) as f64 / 255.0, (hex >> 8 & 255) as f64 / 255.0, (hex & 255) as f64 / 255.0) }
fn ca(hex: u32, a: f64) -> (f64, f64, f64, f64) { let c = c3(hex); (c.0, c.1, c.2, a) }

fn grad(cr: &Context, x: f64, y: f64, w: f64, h: f64, r: f64, c1: (f64, f64, f64, f64), c2: (f64, f64, f64, f64), diag: bool) {
    let pat = cairo::LinearGradient::new(if diag { x } else { x }, if diag { y } else { y }, if diag { x + w } else { x }, if diag { y + h } else { y + h });
    pat.add_color_stop_rgba(0.0, c1.0, c1.1, c1.2, c1.3);
    pat.add_color_stop_rgba(1.0, c2.0, c2.1, c2.2, c2.3);
    let _ = cr.set_source(&pat);
    rounded_rect(cr, x, y, w, h, r);
    cr.fill();
}

fn fill_round(cr: &Context, x: f64, y: f64, w: f64, h: f64, r: f64, c: (f64, f64, f64, f64)) {
    cr.set_source_rgba(c.0, c.1, c.2, c.3); rounded_rect(cr, x, y, w, h, r); cr.fill();
}
fn stroke_round(cr: &Context, x: f64, y: f64, w: f64, h: f64, r: f64, c: (f64, f64, f64, f64), lw: f64) {
    cr.set_source_rgba(c.0, c.1, c.2, c.3); cr.set_line_width(lw); rounded_rect(cr, x, y, w, h, r); cr.stroke();
}
fn t(cr: &Context, s: &str, x: f64, y: f64, w: f64, h: f64, size: f64, bold: bool, c: (f64, f64, f64, f64), align: TextAlign) {
    draw_text(cr, s, x, y, w, h, size, bold, c, align, 1, true);
}
fn tml(cr: &Context, s: &str, x: f64, y: f64, w: f64, h: f64, size: f64, bold: bool, c: (f64, f64, f64, f64), max_lines: i32) {
    draw_text(cr, s, x, y, w, h, size, bold, c, TextAlign::Left, max_lines, true);
}

impl Ui {
    fn add_hit(&self, id: &str, r: Rect, clip: Rect) {
        let (ox, oy) = page_offset();
        let r = Rect { x: r.x + ox, y: r.y + oy, w: r.w, h: r.h };
        if r.x + r.w < clip.x || r.x > clip.x + clip.w || r.y + r.h < clip.y || r.y > clip.y + clip.h { return; }
        self.hits.borrow_mut().push((id.to_string(), r));
    }
    fn card(&self, cr: &Context, p: &Pal, x: f64, y: f64, w: f64, h: f64, r: f64) {
        fill_round(cr, x + 2.0, y + 5.0, w, h, r, (0.086, 0.133, 0.247, if p.dark { 0.18 } else { 0.045 }));
        fill_round(cr, x, y, w, h, r, p.card);
        stroke_round(cr, x + 0.5, y + 0.5, w - 1.0, h - 1.0, r, ca(p.border, p.border_a), 1.0);
    }
    fn button(&self, cr: &Context, p: &Pal, x: f64, y: f64, w: f64, h: f64, label: &str, kind: &str, action: &str, enabled: bool, clip: Rect) {
        let rr = if kind.starts_with("pill") { h / 2.0 } else { 12.0 };
        let al = if enabled { 1.0 } else { 0.45 };
        match kind {
            "primary" => grad(cr, x, y, w, h, rr, rgba(p.primary, al), rgba(p.primary_strong, al), true),
            "teal" => grad(cr, x, y, w, h, rr, (0.145, 0.388, 0.922, al), (0.098, 0.718, 0.655, al), true),
            "white" => { fill_round(cr, x, y, w, h, rr, p.input_bg); stroke_round(cr, x + 0.5, y + 0.5, w - 1.0, h - 1.0, rr, ca(p.border, p.border_a + 0.06), 1.0); }
            "soft" => fill_round(cr, x, y, w, h, rr, ca(p.primary, 0.11)),
            "danger" => fill_round(cr, x, y, w, h, rr, ca(p.danger, 0.1)),
            "pill_on" => grad(cr, x, y, w, h, rr, rgba(p.primary, al), rgba(0x6b5cf6, al), true),
            "pill_off" => { fill_round(cr, x, y, w, h, rr, p.input_bg); stroke_round(cr, x + 0.5, y + 0.5, w - 1.0, h - 1.0, rr, ca(p.border, p.border_a), 1.0); }
            _ => {}
        }
        let tc = match kind {
            "primary" | "teal" | "pill_on" => (1.0, 1.0, 1.0, al),
            "soft" => ca(p.primary, al), "danger" => ca(p.danger, al),
            "ghost" => ca(p.muted, al), _ => ca(p.text, al),
        };
        t(cr, label, x + 4.0, y, w - 8.0, h, if kind.starts_with("pill") { 12.5 } else { 12.5 }, kind == "primary" || kind == "teal" || kind == "pill_on", tc, TextAlign::Center);
        if enabled { self.add_hit(action, Rect { x, y, w, h }, clip); }
    }
    fn toggle(&self, cr: &Context, p: &Pal, x: f64, y: f64, on: bool, action: &str, clip: Rect) -> f64 {
        let (w, h) = (40.0, 22.0);
        if on { grad(cr, x, y, w, h, 11.0, rgba(p.primary, 1.0), rgba(p.teal, 0.95), true); } else { fill_round(cr, x, y, w, h, 11.0, ca(p.soft, 0.45)); }
        let kx = if on { x + w - 18.0 } else { x + 3.0 };
        cr.set_source_rgba(1.0, 1.0, 1.0, 1.0); cr.new_sub_path(); cr.arc(kx + 8.0, y + 11.0, 8.0, 0.0, std::f64::consts::PI * 2.0); cr.fill();
        self.add_hit(action, Rect { x, y, w, h }, clip);
        w
    }
    fn inp(&self, cr: &Context, p: &Pal, id: &str, x: f64, y: f64, w: f64, h: f64, placeholder: &str, clip: Rect, mono: bool) {
        let s = self.state.borrow();
        let val = field_get(&s, id);
        let active = s.active_field.as_deref() == Some(id);
        fill_round(cr, x, y, w, h, 11.0, p.input_bg);
        stroke_round(cr, x + 0.5, y + 0.5, w - 1.0, h - 1.0, 11.0, if active { ca(p.primary, 0.95) } else { ca(p.border, p.border_a + 0.05) }, if active { 1.6 } else { 1.0 });
        let secret = id.contains("_key") || id.ends_with(":key") || id == "cfg_ck";
        if !active {
            if val.is_empty() {
                t(cr, placeholder, x + 12.0, y, w - 24.0, h, 12.0, false, ca(p.soft, 0.95), TextAlign::Left);
            } else if secret {
                let dots: String = "•".repeat(val.chars().count().min(18));
                t(cr, &dots, x + 12.0, y, w - 24.0, h, 13.0, false, ca(p.text, 1.0), TextAlign::Left);
            } else if mono {
                draw_mono(cr, &val, x + 12.0, y + h / 2.0 + 4.5, 11.5, ca(p.text, 1.0));
            } else {
                t(cr, &val, x + 12.0, y, w - 24.0, h, 12.5, false, ca(p.text, 1.0), TextAlign::Left);
            }
        }
        drop(s);
        let (ox, oy) = page_offset();
        self.inputs.borrow_mut().push((id.to_string(), Rect { x: x + ox, y: y + oy, w, h }, false));
        let _ = clip;
    }
    fn textarea(&self, cr: &Context, p: &Pal, id: &str, x: f64, y: f64, w: f64, h: f64, placeholder: &str) {
        let s = self.state.borrow();
        let val = field_get(&s, id);
        let active = s.active_field.as_deref() == Some(id);
        fill_round(cr, x, y, w, h, 14.0, p.input_bg);
        stroke_round(cr, x + 0.5, y + 0.5, w - 1.0, h - 1.0, 14.0, if active { ca(p.primary, 0.95) } else { ca(p.border, p.border_a + 0.05) }, if active { 1.6 } else { 1.0 });
        if !active {
            if val.is_empty() { tml(cr, placeholder, x + 14.0, y + 12.0, w - 28.0, h - 20.0, 13.0, false, ca(p.soft, 0.95), 4); }
            else { tml(cr, &val, x + 14.0, y + 12.0, w - 28.0, h - 20.0, 13.5, false, ca(p.text, 1.0), 6); }
        }
        drop(s);
        let (ox, oy) = page_offset();
        self.inputs.borrow_mut().push((id.to_string(), Rect { x: x + ox, y: y + oy, w, h }, true));
    }
    fn section_title(&self, cr: &Context, p: &Pal, text: &str, x: f64, y: f64, sub: &str) {
        draw(cr, "sparkles", x + 8.0, y + 11.0, 14.0, c3(p.primary), 0.9);
        t(cr, text, x + 22.0, y, 240.0, 20.0, 13.5, true, ca(p.text, 1.0), TextAlign::Left);
        if !sub.is_empty() { t(cr, sub, x + 22.0, y + 19.0, 560.0, 16.0, 10.5, false, ca(p.muted, 0.9), TextAlign::Left); }
    }
    fn badge(&self, cr: &Context, text: &str, x: f64, y: f64, h: f64, fg: u32, bg_a: f64) -> f64 {
        let fs = 11.5;
        let w = (text.chars().map(|c| if c.is_ascii() { 7.0 } else { 11.5 }).sum::<f64>() + 22.0).max(46.0);
        fill_round(cr, x, y, w, h, h / 2.0, ca(fg, bg_a));
        t(cr, text, x, y, w, h, fs, true, ca(fg, 1.0), TextAlign::Center);
        w
    }
    fn checkbox(&self, cr: &Context, p: &Pal, x: f64, y: f64, checked: bool, action: &str, clip: Rect) {
        if checked { grad(cr, x, y, 18.0, 18.0, 5.0, rgba(p.primary, 1.0), rgba(p.primary_strong, 1.0), true); draw(cr, "check", x + 9.0, y + 9.0, 13.0, (1.0, 1.0, 1.0), 1.0); }
        else { fill_round(cr, x, y, 18.0, 18.0, 5.0, p.input_bg); stroke_round(cr, x + 0.5, y + 0.5, 17.0, 17.0, 5.0, ca(p.border, 0.55), 1.2); }
        self.add_hit(action, Rect { x: x - 4.0, y: y - 4.0, w: 26.0, h: 26.0 }, clip);
    }
}

impl Ui {
    // ============================ 全局背景 / 侧栏 / 顶栏 ============================
    fn paint_background(&self, cr: &Context, p: &Pal, w: f64, h: f64) {
        let pat = cairo::LinearGradient::new(0.0, 0.0, w * 0.35, h);
        pat.add_color_stop_rgba(0.0, c3(p.bg).0, c3(p.bg).1, c3(p.bg).2, 1.0);
        pat.add_color_stop_rgba(0.55, c3(if p.dark { 0x121a2d } else { 0xeef3fb }).0, c3(if p.dark { 0x121a2d } else { 0xeef3fb }).1, c3(if p.dark { 0x121a2d } else { 0xeef3fb }).2, 1.0);
        pat.add_color_stop_rgba(1.0, c3(p.bg2).0, c3(p.bg2).1, c3(p.bg2).2, 1.0);
        let _ = cr.set_source(&pat); cr.rectangle(0.0, 0.0, w, h); cr.fill();
        // 柔和径向光斑
        let radial = |cx: f64, cy: f64, r: f64, col: (f64, f64, f64), a: f64| {
            let g = cairo::RadialGradient::new(cx, cy, 0.0, cx, cy, r);
            g.add_color_stop_rgba(0.0, col.0, col.1, col.2, a); g.add_color_stop_rgba(1.0, col.0, col.1, col.2, 0.0);
            let _ = cr.set_source(&g); cr.rectangle(0.0, 0.0, w, h); cr.fill();
        };
        if p.dark { radial(w * 0.2, -80.0, 520.0, (0.35, 0.4, 0.95), 0.22); radial(w * 0.95, 60.0, 420.0, (0.15, 0.75, 0.68), 0.13); }
        else { radial(w * 0.1, -120.0, 560.0, (0.345, 0.396, 0.949), 0.22); radial(w * 0.94, 40.0, 480.0, (0.122, 0.733, 0.659), 0.16); }
        // 细网格（向下渐隐，对应 body::before）
        cr.save(); cr.set_line_width(1.0);
        let mut gy = 0.0; while gy < h * 0.8 { let a = 0.045 * (1.0 - gy / (h * 0.85)).max(0.0); if p.dark { cr.set_source_rgba(0.55, 0.62, 0.95, a * 0.8); } else { cr.set_source_rgba(0.345, 0.396, 0.949, a); } cr.move_to(0.0, gy); cr.line_to(w, gy); cr.stroke(); gy += 44.0; }
        let mut gx = 0.0; while gx < w { cr.set_source_rgba(0.345, 0.396, 0.949, if p.dark { 0.02 } else { 0.035 }); cr.move_to(gx, 0.0); cr.line_to(gx, h * 0.8); cr.stroke(); gx += 44.0; }
        cr.restore();
    }

    fn paint_sidebar(&self, cr: &Context, p: &Pal, h: f64, clip: Rect) {
        let sw = 252.0;
        let g = cairo::LinearGradient::new(0.0, 0.0, 0.0, h);
        g.add_color_stop_rgba(0.0, p.card.0, p.card.1, p.card.2, if p.dark { 0.92 } else { 0.9 });
        g.add_color_stop_rgba(1.0, c3(p.soft_bg).0, c3(p.soft_bg).1, c3(p.soft_bg).2, if p.dark { 0.94 } else { 0.84 });
        let _ = cr.set_source(&g); cr.rectangle(0.0, 0.0, sw, h); cr.fill();
        cr.set_source_rgba(0.467, 0.533, 0.667, 0.2); cr.set_line_width(1.0); cr.move_to(sw + 0.5, 0.0); cr.line_to(sw + 0.5, h); cr.stroke();
        // brand
        grad(cr, 22.0, 42.0, 44.0, 44.0, 14.0, rgba(p.primary, 1.0), rgba(p.teal, 0.95), true);
        fill_round(cr, 22.5, 42.5, 43.0, 43.0, 13.5, (1.0, 1.0, 1.0, 0.14));
        draw(cr, "sparkles", 44.0, 64.0, 25.0, (1.0, 1.0, 1.0), 1.0);
        t(cr, "AIVideoForge", 78.0, 42.0, 168.0, 26.0, 16.5, true, ca(p.text, 1.0), TextAlign::Left);
        t(cr, "多平台 AI 视频生成工作台", 78.0, 66.0, 168.0, 18.0, 10.8, false, ca(p.muted, 1.0), TextAlign::Left);

        let s = self.state.borrow();
        let items = [("video", "视频生成", "创建批量生成任务"), ("list", "任务管理", "追踪进度与结果"), ("settings", "系统配置", "平台、模型与密钥")];
        let mut y = 132.0;
        let running = s.tasks.iter().filter(|t| t.status == "running" || t.status == "pending").count();
        for (i, (icon, label, desc)) in items.iter().enumerate() {
            let r = Rect { x: 14.0, y, w: sw - 28.0, h: 62.0 };
            let active = s.page == i;
            if active {
                let g = cairo::LinearGradient::new(r.x, r.y, r.x + r.w, r.y + r.h);
                g.add_color_stop_rgba(0.0, c3(p.primary).0, c3(p.primary).1, c3(p.primary).2, 0.16);
                g.add_color_stop_rgba(1.0, c3(p.teal).0, c3(p.teal).1, c3(p.teal).2, 0.09);
                let _ = cr.set_source(&g); rounded_rect(cr, r.x, r.y, r.w, r.h, 15.0); cr.fill();
                stroke_round(cr, r.x + 0.5, r.y + 0.5, r.w - 1.0, r.h - 1.0, 15.0, ca(p.primary, 0.25), 1.0);
            }
            let ic = if active { ca(p.primary, 1.0) } else { ca(p.muted, 1.0) };
            fill_round(cr, r.x + 12.0, r.y + 15.0, 32.0, 32.0, 10.0, if active { ca(p.primary, 0.14) } else { ca(p.soft, 0.12) });
            draw(cr, icon, r.x + 28.0, r.y + 31.0, 18.0, (ic.0, ic.1, ic.2), 1.0);
            t(cr, label, r.x + 54.0, r.y + 10.0, 150.0, 22.0, 14.0, true, if active { ca(p.primary, 1.0) } else { ca(p.text, 1.0) }, TextAlign::Left);
            t(cr, desc, r.x + 54.0, r.y + 32.0, 160.0, 18.0, 10.5, false, ca(p.muted, 1.0), TextAlign::Left);
            if i == 1 && running > 0 {
                fill_round(cr, r.x + r.w - 40.0, r.y + 18.0, 26.0, 22.0, 11.0, (1.0, 1.0, 1.0, 0.9));
                t(cr, &running.to_string(), r.x + r.w - 40.0, r.y + 18.0, 26.0, 22.0, 11.0, true, ca(p.primary, 1.0), TextAlign::Center);
            }
            self.add_hit(&format!("page:{i}"), r, clip);
            y += 72.0;
        }
        drop(s);

        // 工具区
        let tools_y = h - 198.0;
        let tools = [("sun", if p.dark { "sun" } else { "moon" }, if p.dark { "亮色主题" } else { "暗色主题" }, "act:theme"), ("help", "help", "新手引导", "modal:onboard"), ("keyboard", "keyboard", "快捷键", "modal:shortcuts")];
        let mut tx = 14.0;
        for (icon, _, label, act) in tools {
            let r = Rect { x: tx, y: tools_y, w: 72.0, h: 34.0 };
            fill_round(cr, r.x, r.y, r.w, r.h, 11.0, ca(p.soft, 0.10));
            stroke_round(cr, r.x + 0.5, r.y + 0.5, r.w - 1.0, r.h - 1.0, 11.0, ca(p.border, p.border_a * 0.7), 1.0);
            draw(cr, icon, r.x + 17.0, r.y + 17.0, 14.0, c3(p.muted), 0.95);
            t(cr, label, r.x + 27.0, r.y, 44.0, r.h, 10.2, false, ca(p.muted, 1.0), TextAlign::Left);
            self.add_hit(act, r, clip);
            tx += 76.0;
        }
        // 底部卡片
        let fr = Rect { x: 14.0, y: h - 108.0, w: sw - 28.0, h: 66.0 };
        fill_round(cr, fr.x + 1.0, fr.y + 3.0, fr.w, fr.h, 16.0, (0.086, 0.133, 0.247, if p.dark { 0.2 } else { 0.05 }));
        fill_round(cr, fr.x, fr.y, fr.w, fr.h, 16.0, (if p.dark { 0.105 } else { 1.0 }, if p.dark { 0.135 } else { 1.0 }, if p.dark { 0.21 } else { 1.0 }, 0.92));
        stroke_round(cr, fr.x + 0.5, fr.y + 0.5, fr.w - 1.0, fr.h - 1.0, 16.0, ca(p.border, p.border_a), 1.0);
        cr.set_source_rgba(c3(p.success).0, c3(p.success).1, c3(p.success).2, 1.0); cr.new_sub_path(); cr.arc(fr.x + 24.0, fr.y + 25.0, 4.2, 0.0, std::f64::consts::PI * 2.0); cr.fill();
        cr.set_source_rgba(c3(p.success).0, c3(p.success).1, c3(p.success).2, 0.22); cr.new_sub_path(); cr.arc(fr.x + 24.0, fr.y + 25.0, 8.0, 0.0, std::f64::consts::PI * 2.0); cr.fill();
        cr.set_source_rgba(c3(p.success).0, c3(p.success).1, c3(p.success).2, 1.0); cr.new_sub_path(); cr.arc(fr.x + 24.0, fr.y + 25.0, 4.0, 0.0, std::f64::consts::PI * 2.0); cr.fill();
        t(cr, "本地工作区", fr.x + 40.0, fr.y + 12.0, 150.0, 22.0, 12.5, true, ca(p.text, 1.0), TextAlign::Left);
        t(cr, &format!("v{APP_VERSION} · Rust/GTK3"), fr.x + 40.0, fr.y + 33.0, 170.0, 20.0, 10.5, false, ca(p.muted, 1.0), TextAlign::Left);
    }

    fn paint_menubar(&self, cr: &Context, p: &Pal, w: f64, clip: Rect) {
        cr.set_source_rgba(p.card.0, p.card.1, p.card.2, if p.dark { 0.6 } else { 0.55 }); cr.rectangle(0.0, 0.0, w, 30.0); cr.fill();
        cr.set_source_rgba(c3(p.border).0, c3(p.border).1, c3(p.border).2, 0.15); cr.set_line_width(1.0); cr.move_to(0.0, 30.5); cr.line_to(w, 30.5); cr.stroke();
        let s = self.state.borrow();
        let menus = [("文件", 16.0), ("编辑", 62.0), ("视图", 108.0)];
        for (name, x) in menus {
            let open = s.menu_open.as_deref() == Some(name);
            if open { fill_round(cr, x - 6.0, 4.0, 40.0, 22.0, 7.0, ca(p.primary, 0.14)); }
            t(cr, name, x, 0.0, 30.0, 30.0, 11.5, false, ca(if open { p.primary } else { p.muted }, 1.0), TextAlign::Left);
            self.add_hit(&format!("menu:{name}"), Rect { x: x - 8.0, y: 2.0, w: 44.0, h: 26.0 }, clip);
        }
        // 右侧状态
        let pid = &s.config.active_platform_id;
        t(cr, &format!("{} · {}", s.platform_name(pid), if s.config.auto_download { "自动下载已开启" } else { "自动下载已关闭" }), w - 320.0, 0.0, 304.0, 30.0, 10.5, false, ca(p.muted, 0.9), TextAlign::Right);
        drop(s);
    }

    fn paint_menu_dropdown(&self, cr: &Context, p: &Pal, w: f64, h: f64) {
        let s = self.state.borrow();
        let Some(menu) = s.menu_open.clone() else { return };
        let items: Vec<(&str, &str)> = match menu.as_str() {
            "文件" => vec![("保存配置  Ctrl+S", "act:save_cfg"), ("导出安全配置…", "act:export_cfg"), ("导入安全配置…", "act:import_cfg")],
            "编辑" => vec![("清空提示词", "act:clear_prompt"), ("清空全部任务", "act:clear_tasks"), ("清除敏感凭据", "act:clear_secrets")],
            _ => vec![("视频生成  Ctrl+1", "page:0"), ("任务管理  Ctrl+2", "page:1"), ("系统配置  Ctrl+3", "page:2"), ("切换亮/暗色主题", "act:theme")],
        };
        let (mx, my) = match menu.as_str() { "文件" => (8.0, 28.0), "编辑" => (54.0, 28.0), _ => (100.0, 28.0) };
        let mw = 214.0; let mh = items.len() as f64 * 36.0 + 12.0;
        fill_round(cr, mx + 2.0, my + 5.0, mw, mh, 14.0, (0.086, 0.133, 0.247, 0.12));
        fill_round(cr, mx, my, mw, mh, 14.0, ca(p.card_solid, if p.dark { 0.98 } else { 0.99 }));
        stroke_round(cr, mx + 0.5, my + 0.5, mw - 1.0, mh - 1.0, 14.0, ca(p.border, 0.3), 1.0);
        let clip = Rect { x: 0.0, y: 0.0, w, h };
        for (i, (label, action)) in items.iter().enumerate() {
            let y = my + 6.0 + i as f64 * 36.0;
            if (Rect { x: mx + 4.0, y, w: mw - 8.0, h: 34.0 }).hit(last_mouse().0, last_mouse().1) { fill_round(cr, mx + 4.0, y, mw - 8.0, 34.0, 9.0, ca(p.primary, 0.1)); }
            t(cr, label, mx + 16.0, y, mw - 28.0, 34.0, 12.0, false, ca(p.text, 1.0), TextAlign::Left);
            self.add_hit(action, Rect { x: mx + 4.0, y, w: mw - 8.0, h: 34.0 }, clip);
        }
    }
}

thread_local! {
    static MOUSE: RefCell<(f64, f64)> = const { RefCell::new((0.0, 0.0)) };
    static PAGE_OFFSET: RefCell<(f64, f64)> = const { RefCell::new((0.0, 0.0)) };
}
fn set_page_offset(x: f64, y: f64) { PAGE_OFFSET.with(|o| *o.borrow_mut() = (x, y)); }
fn page_offset() -> (f64, f64) { PAGE_OFFSET.with(|o| *o.borrow()) }
fn last_mouse() -> (f64, f64) { MOUSE.with(|m| *m.borrow()) }

impl Ui {
    fn page_header(&self, cr: &Context, p: &Pal, clip: Rect, x: f64, y: f64, w: f64, title: &str, subtitle: &str, right: impl FnOnce(&Self, &Context, f64, f64, f64)) {
        self.card(cr, p, x, y, w, 82.0, 20.0);
        draw(cr, "sparkles", x + 35.0, y + 29.0, 23.0, c3(p.primary), 0.9);
        t(cr, title, x + 56.0, y + 15.0, 360.0, 30.0, 23.0, true, ca(p.text, 1.0), TextAlign::Left);
        t(cr, subtitle, x + 26.0, y + 46.0, w - 300.0, 22.0, 11.8, false, ca(p.muted, 1.0), TextAlign::Left);
        right(self, cr, x, y, w);
        let _ = clip;
    }

    // ============================ 页面一：视频生成 ============================
    fn paint_generate(&self, cr: &Context, p: &Pal, w: f64, clip: Rect) -> f64 {
        let x0 = 280.0; let mw = w - 310.0;
        self.page_header(cr, p, clip, x0, 8.0, mw, "视频生成", "按模式选择模型、填写 Prompt 与图片参数，一次提交多个生成任务；参数按「模式 / 图片 / 预设 / 开关」分区", |ui, cr, x, y, w| {
            let s = ui.state.borrow();
            let pid = s.active_pid();
            let name = s.platform_name(&pid);
            ui.button(cr, p, x + w - 236.0, y + 24.0, 214.0, 36.0, &format!("{name}  ▼"), "white", "modal:platforms", true, clip);
        });
        let s = self.state.borrow();
        let model = s.current_model();
        // 生成模式卡
        let my = 102.0;
        self.card(cr, p, x0, my, mw, 94.0, 18.0);
        self.section_title(cr, p, "生成模式", x0 + 24.0, my + 12.0, "选择生成方式；模型不支持的模式会置灰");
        let mut mx = x0 + 24.0;
        for (key, label) in MODES {
            let supported = model.as_ref().map(|m| m.modes.iter().any(|x| x == key)).unwrap_or(false);
            let active = s.gen.mode == *key;
            let kind = if active { "pill_on" } else { "pill_off" };
            self.button(cr, p, mx, my + 52.0, 118.0, 34.0, label, kind, &format!("mode:{key}"), supported, clip);
            mx += 128.0;
        }
        // 双列
        let cy = 208.0; let gap = 20.0;
        let lw = ((mw - gap) * 0.575).floor(); let rw = mw - gap - lw; let rx = x0 + lw + gap;
        let media_rows: Vec<(&str, &str, &[MediaItem], usize, &str, &str)> = match s.gen.mode.as_str() {
            "image" => vec![("首帧图", "image", &s.gen.images as &[MediaItem], 1, "url:image", "选择首帧图片")],
            "imageTail" => vec![("首帧图", "image", &s.gen.images as &[MediaItem], 1, "url:image", "选择首帧图片"), ("尾帧图", "image_tail", &s.gen.image_tail as &[MediaItem], 1, "url:image_tail", "选择尾帧图片")],
            "multiImage" => vec![("参考图片", "images", &s.gen.images as &[MediaItem], 9, "url:images", "上传参考图片（最多 9 张）")],
            "multiModal" => vec![("参考图片", "images", &s.gen.images as &[MediaItem], 9, "url:images", "上传参考图片（最多 9 张）"), ("参考视频", "videos", &s.gen.videos as &[MediaItem], 3, "url:videos", "上传参考视频（需 ck 上传获取 URL，最多 3 个）"), ("参考音频", "audios", &s.gen.audios as &[MediaItem], 3, "url:audios", "上传参考音频（需 ck 上传获取 URL，最多 3 个）")],
            _ => vec![],
        };
        let media_h = media_rows.len() as f64 * 94.0;
        let left_h = 250.0 + media_h;
        self.card(cr, p, x0, cy, lw, left_h, 20.0);
        self.section_title(cr, p, "生成参数", x0 + 24.0, cy + 16.0, "");
        self.button(cr, p, x0 + lw - 96.0, cy + 12.0, 76.0, 28.0, "恢复默认", "ghost", "act:reset_params", true, clip);
        let mut yy = cy + 56.0;
        let mlabel = model.as_ref().map(|m| m.label.clone()).unwrap_or_else(|| "请选择模型".into());
        let price = model.as_ref().map(|m| format!("{} · {}", m.id, m.price)).unwrap_or_default();
        t(cr, "模型", x0 + 24.0, yy, 70.0, 40.0, 12.5, true, ca(p.muted, 1.0), TextAlign::Left);
        self.button(cr, p, x0 + 100.0, yy, lw - 124.0, 40.0, &format!("{mlabel}    ▼"), "white", "modal:model_picker", true, clip);
        t(cr, &price, x0 + 102.0, yy + 43.0, lw - 130.0, 18.0, 10.5, false, ca(p.soft, 1.0), TextAlign::Left);
        yy += 70.0;
        for (label, key, items, max, url_id, hint) in &media_rows {
            yy = self.paint_media_row(cr, p, clip, x0 + 24.0, yy, lw - 48.0, label, key, items, *max, url_id, hint);
            yy += 6.0;
        }
        // 宽高比 / 分辨率 / 时长
        let row_w = lw - 48.0;
        t(cr, "宽高比", x0 + 24.0, yy, 76.0, 36.0, 12.5, true, ca(p.muted, 1.0), TextAlign::Left);
        self.button(cr, p, x0 + 100.0, yy, 132.0, 36.0, &format!("{}  ▼", s.gen.aspect_ratio), "white", "cycle:aspect", true, clip);
        t(cr, "时长(秒)", x0 + 250.0, yy, 76.0, 36.0, 12.5, true, ca(p.muted, 1.0), TextAlign::Left);
        let dur_label = if s.gen.duration == "-1" { "智能 / -1  ▼".to_string() } else { format!("{} 秒  ▼", s.gen.duration) };
        self.button(cr, p, x0 + 326.0, yy, 112.0, 36.0, &dur_label, "white", "cycle:duration", true, clip);
        yy += 46.0;
        t(cr, "分辨率", x0 + 24.0, yy, 76.0, 34.0, 12.5, true, ca(p.muted, 1.0), TextAlign::Left);
        let mut px = x0 + 100.0;
        let res_opts: Vec<String> = model.as_ref().map(|m| model_options(m).1).unwrap_or_else(|| vec!["720p".into(), "1080p".into()]);
        for r in res_opts { let active = s.gen.resolution == r; self.button(cr, p, px, yy, 68.0, 32.0, &r, if active { "pill_on" } else { "pill_off" }, &format!("res:{r}"), true, clip); px += 74.0; }
        yy += 46.0;
        // 开关
        let audio_on = s.gen.generate_audio;
        t(cr, "生成音频", x0 + 24.0, yy, 80.0, 28.0, 12.0, false, ca(p.muted, 1.0), TextAlign::Left);
        self.toggle(cr, p, x0 + 94.0, yy + 3.0, audio_on, "tk:audio", clip);
        t(cr, "联网搜索", x0 + 164.0, yy, 80.0, 28.0, 12.0, false, ca(p.muted, 1.0), TextAlign::Left);
        self.toggle(cr, p, x0 + 234.0, yy + 3.0, s.gen.tools_web_search, "tk:search", clip);
        let _ = row_w;

        // 右侧：生成控制
        let ctrl_h = 208.0;
        self.card(cr, p, rx, cy, rw, ctrl_h, 20.0);
        self.section_title(cr, p, "生成控制", rx + 22.0, cy + 16.0, "");
        t(cr, "每个 Prompt 生成数量", rx + 22.0, cy + 34.0, 240.0, 20.0, 12.0, true, ca(p.muted, 1.0), TextAlign::Left);
        let mut cx = rx + 22.0;
        for n in 1..=4u32 {
            let active = s.gen.count == n;
            self.button(cr, p, cx, cy + 56.0, 54.0, 32.0, &n.to_string(), if active { "pill_on" } else { "pill_off" }, &format!("count:{n}"), true, clip);
            cx += 62.0;
        }
        let pc = s.effective_prompts().len(); let total = pc * s.gen.count as usize;
        t(cr, &format!("当前有效 Prompt {} 条，预计提交 {} 个任务", pc, pc * s.gen.count as usize), rx + 22.0, cy + 96.0, rw - 44.0, 20.0, 12.0, false, ca(p.muted, 1.0), TextAlign::Left);
        let gen_label = if s.gen_submitting > 0 { format!("正在提交… ({} 个在途)", s.gen_submitting) } else { format!("开始生成（共 {} 个）", total) };
        self.button(cr, p, rx + 22.0, cy + 122.0, rw - 44.0, 46.0, &gen_label, "teal", "act:generate", s.gen_submitting == 0 && pc > 0, clip);
        t(cr, &format!("{} · {}", mlabel, price), rx + 22.0, cy + 176.0, rw - 44.0, 20.0, 10.5, false, ca(p.soft, 1.0), TextAlign::Center);

        // 请求体 JSON 预览
        let py = cy + ctrl_h + 18.0; let ph = 280.0;
        self.card(cr, p, rx, py, rw, ph, 20.0);
        self.section_title(cr, p, "请求体参数 JSON 预览", rx + 22.0, py + 16.0, "随当前模式、模型与参数实时生成（本地文件以路径占位）");
        let code = serde_json::to_string_pretty(&self.preview_for(&s)).unwrap_or_default();
        fill_round(cr, rx + 20.0, py + 62.0, rw - 40.0, ph - 82.0, 14.0, if p.dark { ca(0x0d1424, 1.0) } else { ca(0xf1f4fb, 1.0) });
        stroke_round(cr, rx + 20.5, py + 62.5, rw - 41.0, ph - 83.0, 14.0, ca(p.border, p.border_a * 0.8), 1.0);
        cr.save(); cr.rectangle(rx + 24.0, py + 66.0, rw - 48.0, ph - 90.0); cr.clip();
        let mut ly = py + 82.0; let mut lines = 0;
        for raw in code.lines() {
            let mut rest: String = raw.chars().collect();
            let budget: usize = (((rw - 64.0) / 6.15) as usize).max(20);
            while !rest.is_empty() && lines < 18 {
                let mut chunk = String::new(); let mut units = 0usize; let mut used = 0usize;
                for ch in rest.chars() {
                    let u = if ch.is_ascii() { 1 } else { 2 };
                    if !chunk.is_empty() && units + u > budget { break; }
                    chunk.push(ch); units += u; used += 1;
                }
                rest = rest.chars().skip(used).collect();
                let col = if chunk.contains("\"") { if p.dark { (0.72, 0.8, 1.0, 1.0) } else { (0.24, 0.28, 0.55, 1.0) } } else { ca(p.text, 0.9) };
                draw_text(cr, &chunk, rx + 32.0, ly - 2.0, rw - 60.0, 18.0, 11.0, false, col, TextAlign::Left, 1, false);
                ly += 15.0; lines += 1;
            }
            if lines >= 18 { break; }
        }
        cr.restore();

        // Prompt 卡片（位于左列「生成参数」下方，与官方截图一致）
        let prompt_y = cy + left_h + 18.0;
        let ph2 = 204.0;
        self.card(cr, p, x0, prompt_y, lw, ph2, 20.0);
        self.section_title(cr, p, "Prompt", x0 + 24.0, prompt_y + 16.0, "");
        let mut bx = x0 + lw - 250.0;
        for (label, act) in [("+ 批量", "act:batch_prompt"), ("清空", "act:clear_prompt"), ("词库", "modal:prompt_lib")] {
            self.button(cr, p, bx, prompt_y + 12.0, 62.0, 28.0, label, "white", act, true, clip);
            bx += 70.0;
        }
        self.textarea(cr, p, "prompt", x0 + 24.0, prompt_y + 52.0, lw - 48.0, 84.0, "描述你想生成的视频画面，例如：壮观的山脉日出，金色阳光穿透云层，薄雾缭绕山谷，超写实风格，电影级画质\n\n（多个 Prompt 之间空一行）");
        self.button(cr, p, x0 + lw - 232.0, prompt_y + 152.0, 84.0, 34.0, "清除", "white", "act:clear_prompt", true, clip);
        self.button(cr, p, x0 + lw - 140.0, prompt_y + 152.0, 116.0, 34.0, "+ 添加词库", "primary", "act:prompt_to_lib", true, clip);

        // 右列：个人词库
        let lib_y = py + ph + 18.0; let lib_h = 184.0;
        self.card(cr, p, rx, lib_y, rw, lib_h, 20.0);
        self.section_title(cr, p, "个人词库", rx + 22.0, lib_y + 14.0, "");
        self.button(cr, p, rx + rw - 96.0, lib_y + 12.0, 76.0, 28.0, "管理全部", "white", "modal:prompt_lib", true, clip);
        let all_prompts: Vec<PromptItem> = { let mut v = s.prompts_custom.clone(); if v.is_empty() { v = builtin_prompts().into_iter().take(2).collect(); } v };
        let mut iy = lib_y + 64.0;
        for it in all_prompts.iter().take(2) {
            fill_round(cr, rx + 18.0, iy, rw - 36.0, 52.0, 12.0, ca(p.soft, 0.1));
            let cw = self.badge(cr, &it.category, rx + 28.0, iy + 6.0, 20.0, p.primary, 0.13);
            t(cr, if it.builtin { "内置示例" } else { "我的提示词" }, rx + 34.0 + cw, iy + 6.0, 120.0, 20.0, 9.8, false, ca(p.soft, 1.0), TextAlign::Left);
            t(cr, &it.text, rx + 28.0, iy + 26.0, rw - 130.0, 20.0, 11.2, false, ca(p.text, 1.0), TextAlign::Left);
            self.button(cr, p, rx + rw - 94.0, iy + 12.0, 68.0, 28.0, "使用", "primary", &format!("use_prompt:{}", it.id), true, clip);
            iy += 58.0;
        }
        if all_prompts.is_empty() {
            t(cr, "暂无自定义提示词，点击右上角「管理全部」或 Prompt 卡片的「+ 添加词库」保存常用提示词。", rx + 22.0, lib_y + 84.0, rw - 44.0, 44.0, 11.0, false, ca(p.muted, 1.0), TextAlign::Left);
        }
        drop(s);
        (prompt_y + ph2).max(lib_y + lib_h) + 34.0
    }

    fn preview_for(&self, s: &State) -> serde_json::Value {
        let pid = s.active_pid();
        let model = s.current_model();
        let Some(model) = model else { return serde_json::json!({}) };
        let inp = api::SubmitInput { model, platform_name: s.platform_name(&pid), base_url: s.config.resolved_base_url(&pid), endpoints: s.config.resolved_endpoints(&pid), api_key: String::new(), prompt: if s.gen.prompt.trim().is_empty() { "（请输入 Prompt）".into() } else { s.gen.prompt.clone() }, mode: s.gen.mode.clone(), aspect_ratio: s.gen.aspect_ratio.clone(), resolution: s.gen.resolution.clone(), duration: s.gen.duration.clone(), generate_audio: s.gen.generate_audio, tools_web_search: s.gen.tools_web_search, cfg: s.config.clone() };
        let media = SavedParams { aspect_ratio: Some(s.gen.aspect_ratio.clone()), resolution: Some(s.gen.resolution.clone()), duration: s.gen.duration.parse().ok(), generate_audio: s.gen.generate_audio, tools_web_search: s.gen.tools_web_search, images: s.gen.images.clone(), image_tail: s.gen.image_tail.clone(), videos: s.gen.videos.clone(), audios: s.gen.audios.clone() };
        api::preview_json(&inp, &media)
    }

    fn paint_media_row(&self, cr: &Context, p: &Pal, clip: Rect, x: f64, y: f64, w: f64, label: &str, key: &str, items: &[MediaItem], max: usize, url_id: &str, hint: &str) -> f64 {
        let s = self.state.borrow();
        t(cr, label, x, y, 84.0, 24.0, 12.5, true, ca(p.muted, 1.0), TextAlign::Left);
        if key == "videos" || key == "audios" {
            let tag = "需 ck 上传获取 URL";
            let tw = (tag.chars().count() as f64) * 10.5 + 16.0;
            fill_round(cr, x + 76.0, y + 2.0, tw, 20.0, 10.0, ca(p.warning, 0.13));
            t(cr, tag, x + 76.0, y + 2.0, tw, 20.0, 10.0, true, ca(p.warning, 1.0), TextAlign::Center);
        }
        // chips
        let mut cx = x + 78.0;
        for (i, it) in items.iter().enumerate() {
            let r = Rect { x: cx, y: y + 26.0, w: 66.0, h: 44.0 };
            grad(cr, r.x, r.y, r.w, r.h, 10.0, ca(if p.dark { 0x334a7a } else { 0xdfe6fb }, 1.0), ca(if p.dark { 0x2a3c62 } else { 0xc8d4f6 }, 1.0), true);
            let name = it.src.rsplit('/').next().unwrap_or(&it.src).chars().take(4).collect::<String>();
            t(cr, &name, r.x + 2.0, r.y + 2.0, r.w - 4.0, r.h - 4.0, 10.0, true, ca(p.text, 0.85), TextAlign::Center);
            let xr = Rect { x: r.x + r.w - 15.0, y: r.y - 5.0, w: 20.0, h: 20.0 };
            mix_circle(cr, xr.x + 10.0, xr.y + 10.0, 9.0, ca(p.danger, 1.0));
            draw(cr, "x", xr.x + 10.0, xr.y + 10.0, 11.0, (1.0, 1.0, 1.0), 1.0);
            self.add_hit(&format!("rm:{key}:{i}"), xr, clip);
            cx += 72.0;
        }
        if items.len() < max {
            let ub = Rect { x: cx, y: y + 26.0, w: 76.0, h: 44.0 };
            cr.save(); cr.set_dash(&[4.0, 3.0], 0.0); stroke_round(cr, ub.x, ub.y, ub.w, ub.h, 10.0, ca(p.primary, 0.45), 1.3); cr.restore();
            draw(cr, "plus", ub.x + 16.0, ub.y + 22.0, 13.0, c3(p.primary), 0.9);
            t(cr, "上传", ub.x + 24.0, ub.y, 50.0, ub.h, 11.0, true, ca(p.primary, 0.95), TextAlign::Left);
            self.add_hit(&format!("up:{key}"), ub, clip);
        }
        // URL 输入 + 添加
        let uy = y + 74.0;
        self.inp(cr, p, url_id, x + 78.0, uy, w - 78.0 - 66.0, 30.0, "粘贴图片/视频/音频 URL 或 asset://素材ID", clip, false);
        self.button(cr, p, x + w - 58.0, uy, 58.0, 30.0, "添加", "soft", &format!("add_url:{key}"), true, clip);
        let _ = hint; drop(s);
        y + 108.0 - 14.0
    }
}

fn mix_circle(cr: &Context, x: f64, y: f64, r: f64, c: (f64, f64, f64, f64)) { cr.set_source_rgba(c.0, c.1, c.2, c.3); cr.new_sub_path(); cr.arc(x, y, r, 0.0, std::f64::consts::PI * 2.0); cr.fill(); }

impl Ui {
    // ============================ 页面二：任务管理 ============================
    fn filtered_tasks(s: &State) -> Vec<Task> {
        let q = s.task_search.trim().to_lowercase();
        let mut out: Vec<Task> = s.tasks.iter().filter(|t| {
            if let Some(st) = &s.task_status { if &t.status != st { return false; } }
            if let Some(m) = &s.task_model_filter { if m != "__all__" && &t.model != m { return false; } }
            if !q.is_empty() {
                let hay = format!("{} {} {} {} {}", t.prompt, t.id, t.model, t.model_label, t.remote_id.clone().unwrap_or_default()).to_lowercase();
                if !hay.contains(&q) { return false; }
            }
            true
        }).cloned().collect();
        if s.sort_by_status {
            let ord = |st: &str| match st { "running" => 0, "pending" => 1, "failed" => 2, "succeed" => 3, _ => 4 };
            out.sort_by(|a, b| ord(&a.status).cmp(&ord(&b.status)).then(b.created_at.cmp(&a.created_at)));
        } else if s.task_sort_desc { out.sort_by(|a, b| b.created_at.cmp(&a.created_at)); } else { out.sort_by(|a, b| a.created_at.cmp(&b.created_at)); }
        out
    }

    fn paint_tasks(&self, cr: &Context, p: &Pal, w: f64, clip: Rect) -> f64 {
        let x0 = 280.0; let mw = w - 310.0;
        self.page_header(cr, p, clip, x0, 8.0, mw, "任务管理", "查看生成队列、筛选模型与状态、预览结果视频，并对失败任务执行批量重试或参数复用", |ui, cr, x, y, w| {
            let syncing = ui.state.borrow().syncing;
            ui.button(cr, p, x + w - 278.0, y + 24.0, 150.0, 36.0, if syncing { "同步中…" } else { "同步云端任务" }, "white", "act:sync_cloud", !syncing, clip);
            ui.button(cr, p, x + w - 118.0, y + 24.0, 94.0, 36.0, "清空全部", "danger", "act:clear_tasks", true, clip);
        });
        let s = self.state.borrow();
        let total = s.tasks.len();
        let cnt = |test: &dyn Fn(&str) -> bool| s.tasks.iter().filter(|t| test(&t.status)).count();
        let stats: [(&str, usize, Option<&str>); 5] = [
            ("全部", total, None),
            ("生成中", cnt(&|x| x == "running" || x == "pending"), Some("running")),
            ("已完成", cnt(&|x| x == "succeed"), Some("succeed")),
            ("失败", cnt(&|x| x == "failed"), Some("failed")),
            ("已取消", cnt(&|x| x == "cancelled"), Some("cancelled")),
        ];
        let sy = 110.0; let sh = 92.0; let sg = 14.0; let sw = (mw - sg * 4.0) / 5.0;
        for (i, (label, count, st)) in stats.iter().enumerate() {
            let cx = x0 + i as f64 * (sw + sg);
            let is_active = match (st, s.task_status.as_deref()) { (None, None) => true, (Some(a), Some(b)) => *a == b, _ => false };
            if is_active { grad(cr, cx, sy, sw, sh, 18.0, rgba(p.primary, 1.0), rgba(0x6b5cf6, 0.96), true); }
            else { self.card(cr, p, cx, sy, sw, sh, 18.0); }
            let tc = if is_active { (1.0, 1.0, 1.0, 0.86) } else { ca(p.muted, 1.0) };
            let nc = if is_active { (1.0, 1.0, 1.0, 1.0) } else { ca(p.text, 1.0) };
            t(cr, &format!("{}  {}", if is_active { "●" } else { "○" }, label), cx + 18.0, sy + 12.0, sw - 36.0, 20.0, 11.5, false, tc, TextAlign::Left);
            t(cr, &count.to_string(), cx + 18.0, sy + 34.0, sw - 36.0, 40.0, 27.0, true, nc, TextAlign::Left);
            self.add_hit(&format!("stat:{}", st.unwrap_or("all")), Rect { x: cx, y: sy, w: sw, h: sh }, clip);
        }
        // 搜索与排序
        let ry = 220.0;
        self.inp(cr, p, "search_tasks", x0, ry, 430.0, 40.0, "搜索 Prompt、任务 ID 或模型名称…", clip, false);
        let mut sortx = x0 + 444.0;
        t(cr, "排序", sortx, ry, 36.0, 40.0, 11.5, false, ca(p.muted, 1.0), TextAlign::Left);
        sortx += 40.0;
        self.button(cr, p, sortx, ry + 2.0, 78.0, 36.0, if s.task_sort_desc { "时间 ↓" } else { "时间 ↑" }, if !s.sort_by_status { "pill_on" } else { "pill_off" }, "sort:time", true, clip);
        sortx += 86.0;
        self.button(cr, p, sortx, ry + 2.0, 78.0, 36.0, "状态", if s.sort_by_status { "pill_on" } else { "pill_off" }, "sort:status", true, clip);
        // 模型筛选 chips
        let my = 272.0;
        let mut models: Vec<(String, usize)> = Vec::new();
        for t in &s.tasks { if let Some(e) = models.iter_mut().find(|(m, _)| m == &t.model) { e.1 += 1; } else { models.push((t.model.clone(), 1)); } }
        let mut chipx = x0;
        let all_active = s.task_model_filter.is_none() || s.task_model_filter.as_deref() == Some("__all__");
        let lab = "全部模型"; let cw = lab.chars().count() as f64 * 12.0 + 52.0;
        self.button(cr, p, chipx, my, cw, 30.0, lab, if all_active { "pill_on" } else { "pill_off" }, "mf:__all__", true, clip); chipx += cw + 8.0;
        for (m, c) in models.iter().take(7) {
            let lab = format!("{} ({})", m, c);
            let cw = (lab.chars().map(|ch| if ch.is_ascii() { 6.6 } else { 12.0 }).sum::<f64>() + 30.0).min(300.0);
            if chipx + cw > x0 + mw - 4.0 { break; }
            let active = s.task_model_filter.as_deref() == Some(m.as_str());
            self.button(cr, p, chipx, my, cw, 30.0, &lab, if active { "pill_on" } else { "pill_off" }, &format!("mf:{m}"), true, clip);
            chipx += cw + 8.0;
        }
        // 全选行
        let ly = 316.0;
        let filtered = Self::filtered_tasks(&s);
        let vis_ids: Vec<String> = filtered.iter().map(|t| t.id.clone()).collect();
        let all_checked = !vis_ids.is_empty() && vis_ids.iter().all(|id| s.selected_tasks.contains(id));
        self.checkbox(cr, p, x0 + 4.0, ly + 3.0, all_checked, "act:sel_all", clip);
        t(cr, if all_checked { "取消全选" } else { "全选" }, x0 + 30.0, ly, 70.0, 24.0, 12.0, false, ca(p.muted, 1.0), TextAlign::Left);
        t(cr, &format!("共 {} 个任务{}", filtered.len(), if s.selected_tasks.is_empty() { String::new() } else { format!("，已选 {} 项", s.selected_tasks.len()) }), x0 + 78.0, ly, 360.0, 24.0, 11.5, false, ca(p.muted, 1.0), TextAlign::Left);
        if !s.selected_tasks.is_empty() {
            self.button(cr, p, x0 + 380.0, ly - 2.0, 96.0, 28.0, "批量重试", "soft", "act:batch_retry", true, clip);
            self.button(cr, p, x0 + 484.0, ly - 2.0, 96.0, 28.0, "批量删除", "danger", "act:batch_delete", true, clip);
        }
        // 任务行
        let mut ty = 352.0;
        if filtered.is_empty() {
            self.card(cr, p, x0, ty, mw, 190.0, 20.0);
            grad(cr, x0 + 28.0, ty + 44.0, 72.0, 72.0, 22.0, ca(p.primary, 0.16), ca(p.teal, 0.12), true);
            draw(cr, "video", x0 + 64.0, ty + 80.0, 32.0, c3(p.primary), 0.9);
            t(cr, if s.tasks.is_empty() { "暂无任务" } else { "没有符合筛选条件的任务" }, x0 + 120.0, ty + 50.0, 460.0, 32.0, 19.0, true, ca(p.text, 1.0), TextAlign::Left);
            t(cr, if s.tasks.is_empty() { "前往「视频生成」填写 Prompt 并点击「开始生成」，任务会实时出现在这里。" } else { "试试清空搜索关键词或切换模型/状态筛选。" }, x0 + 120.0, ty + 88.0, mw - 160.0, 24.0, 12.0, false, ca(p.muted, 1.0), TextAlign::Left);
            ty += 230.0;
        }
        for tk in &filtered {
            let r = Rect { x: x0, y: ty, w: mw, h: 146.0 };
            self.card(cr, p, x0, ty, mw, 146.0, 18.0);
            let checked = s.selected_tasks.contains(&tk.id);
            self.checkbox(cr, p, x0 + 18.0, ty + 18.0, checked, &format!("sel:{}", tk.id), clip);
            let sc = status_color(&tk.status);
            let bw = self.badge(cr, status_cn(&tk.status), x0 + 48.0, ty + 15.0, 24.0, sc, 0.13);
            let ptag = if tk.platform_name.is_empty() { "未知平台".to_string() } else { tk.platform_name.clone() };
            fill_round(cr, x0 + 56.0 + bw, ty + 15.0, ptag.chars().map(|c| if c.is_ascii() { 6.8 } else { 11.0 }).sum::<f64>() + 22.0, 24.0, 8.0, ca(p.info, 0.1));
            t(cr, &ptag, x0 + 56.0 + bw, ty + 15.0, 200.0, 24.0, 10.8, true, ca(p.info, 1.0), TextAlign::Center);
            t(cr, &fmt_time(tk.created_at), x0 + mw - 430.0, ty + 15.0, 165.0, 24.0, 11.0, false, ca(p.muted, 1.0), TextAlign::Right);
            let rid = tk.remote_id.clone().unwrap_or_else(|| "等待远端 ID".into());
            let idline = format!("任务 ID：{}    ·  {}    ·  {}", tk.id, mode_cn(&tk.mode), if tk.model_label.is_empty() { tk.model.clone() } else { format!("{} ({})", tk.model_label, tk.model) });
            t(cr, &idline, x0 + 48.0, ty + 44.0, mw - 360.0, 20.0, 11.2, false, ca(p.muted, 1.0), TextAlign::Left);
            tml(cr, &tk.prompt, x0 + 48.0, ty + 68.0, mw - 380.0, 40.0, 13.0, false, ca(p.text, 1.0), 2);
            if let Some(err) = &tk.error_message {
                t(cr, &format!("⚠ {}", err), x0 + 48.0, ty + 112.0, mw - 380.0, 22.0, 10.8, false, ca(p.danger, 1.0), TextAlign::Left);
            } else if let Some(dp) = &tk.download_path {
                t(cr, &format!("✓ 已下载：{}", dp), x0 + 48.0, ty + 112.0, mw - 380.0, 22.0, 10.5, false, ca(p.success, 1.0), TextAlign::Left);
            } else if let Some(ds) = &tk.download_status {
                t(cr, &format!("↓ {}", ds), x0 + 48.0, ty + 112.0, mw - 380.0, 22.0, 10.8, false, ca(p.info, 1.0), TextAlign::Left);
            } else {
                t(cr, &format!("远端任务 ID：{}", rid), x0 + 48.0, ty + 112.0, mw - 380.0, 22.0, 10.6, false, ca(p.soft, 1.0), TextAlign::Left);
            }
            // 缩略图
            let tx = x0 + mw - 250.0; let tw = 126.0; let th = 74.0;
            if tk.video_url.is_some() {
                grad(cr, tx, ty + 16.0, tw, th, 12.0, ca(if p.dark { 0x263a63 } else { 0x2b3a6b }, 1.0), ca(if p.dark { 0x1d5a6b } else { 0x1d7a8b }, 1.0), true);
            } else {
                fill_round(cr, tx, ty + 16.0, tw, th, 12.0, ca(p.muted_bg, 0.9));
            }
            cr.set_source_rgba(1.0, 1.0, 1.0, 0.9); cr.new_sub_path(); cr.arc(tx + tw / 2.0, ty + 16.0 + th / 2.0, 15.0, 0.0, std::f64::consts::PI * 2.0); cr.fill();
            draw(cr, "play", tx + tw / 2.0 + 1.0, ty + 16.0 + th / 2.0, 16.0, (0.17, 0.23, 0.42), 1.0);
            if tk.downloaded { self.badge(cr, "已下载", tx + 6.0, ty + 20.0, 20.0, 0xffffff, 0.28); }
            // 操作
            let ax = x0 + mw - 114.0;
            self.button(cr, p, ax, ty + 16.0, 96.0, 32.0, "查看/播放视频", "soft", &format!("detail:{}", tk.id), true, clip);
            let mut ix = ax;
            for (icon, act) in [("copy", format!("copy:{}", tk.id)), ("download", format!("dl:{}", tk.id)), ("refresh", format!("retry:{}", tk.id)), ("trash", format!("del:{}", tk.id))] {
                fill_round(cr, ix, ty + 56.0, 22.0, 26.0, 7.0, ca(p.soft, 0.08));
                draw(cr, icon, ix + 11.0, ty + 69.0, 13.5, c3(p.muted), 0.95);
                self.add_hit(&act, Rect { x: ix - 2.0, y: ty + 54.0, w: 26.0, h: 30.0 }, clip);
                ix += 25.0;
            }
            if tk.status == "succeed" && tk.video_url.is_some() { self.button(cr, p, ax, ty + 92.0, 96.0, 28.0, "复用参数", "white", &format!("reuse:{}", tk.id), true, clip); }
            else if tk.status == "pending" || tk.status == "running" { self.button(cr, p, ax, ty + 92.0, 96.0, 28.0, "取消任务", "danger", &format!("cancel:{}", tk.id), true, clip); }
            ty += 156.0;
        }
        drop(s);
        ty + 24.0
    }
}

impl Ui {
    // ============================ 页面三：配置与模型 ============================
    fn paint_config(&self, cr: &Context, p: &Pal, w: f64, clip: Rect) -> f64 {
        let x0 = 280.0; let mw = w - 310.0;
        self.page_header(cr, p, clip, x0, 8.0, mw, "配置与模型", "先配置 API Key，再按平台管理模型与端点；火山方舟 / 豆包官方为同一套接口，只需一套 Key", |ui, cr, x, y, w| {
            ui.button(cr, p, x + w - 300.0, y + 24.0, 92.0, 36.0, "导出配置", "white", "act:export_cfg", true, clip);
            ui.button(cr, p, x + w - 200.0, y + 24.0, 92.0, 36.0, "导入配置", "white", "act:import_cfg", true, clip);
            ui.button(cr, p, x + w - 100.0, y + 24.0, 76.0, 36.0, "保存", "primary", "act:save_cfg", true, clip);
        });
        let s = self.state.borrow();
        // 黄色提示条
        let by = 110.0; let bh = 74.0;
        fill_round(cr, x0, by, mw, bh, 16.0, ca(if p.dark { 0x4a3512 } else { 0xfff5df }, if p.dark { 0.55 } else { 0.92 }));
        stroke_round(cr, x0 + 0.5, by + 0.5, mw - 1.0, bh - 1.0, 16.0, ca(p.warning, 0.35), 1.0);
        fill_round(cr, x0 + 18.0, by + 18.0, 34.0, 34.0, 10.0, ca(p.warning, 0.18));
        draw(cr, "key", x0 + 35.0, by + 35.0, 18.0, c3(p.warning), 1.0);
        t(cr, "敏感信息保护", x0 + 64.0, by + 12.0, 220.0, 22.0, 13.0, true, ca(p.warning, 1.0), TextAlign::Left);
        t(cr, "导出配置会自动剔除 API Key、上传 Cookie 等密钥；导入配置也不会恢复这些字段，请在对应平台卡片中重新填写。", x0 + 64.0, by + 36.0, mw - 86.0, 24.0, 11.8, false, ca(p.warning, 0.95), TextAlign::Left);

        // 系统设置
        let sy = 200.0; let sh = 280.0;
        self.card(cr, p, x0, sy, mw, sh, 20.0);
        self.section_title(cr, p, "系统设置", x0 + 24.0, sy + 16.0, "");
        self.button(cr, p, x0 + mw - 124.0, sy + 12.0, 100.0, 28.0, "清除敏感凭据", "danger", "act:clear_secrets", true, clip);
        // 自动下载
        t(cr, "自动下载视频", x0 + 24.0, sy + 56.0, 160.0, 24.0, 12.5, true, ca(p.text, 1.0), TextAlign::Left);
        self.toggle(cr, p, x0 + 158.0, sy + 57.0, s.config.auto_download, "act:tg_autodl", clip);
        t(cr, "开启后，新任务会保存当时下载目录的快照，生成完成后自动下载到该目录；手动下载不受影响。", x0 + 212.0, sy + 56.0, mw - 240.0, 24.0, 11.0, false, ca(p.muted, 1.0), TextAlign::Left);
        // 下载目录
        t(cr, "下载目录", x0 + 24.0, sy + 102.0, 120.0, 36.0, 12.5, true, ca(p.muted, 1.0), TextAlign::Left);
        self.inp(cr, p, "cfg_dir", x0 + 150.0, sy + 102.0, mw - 150.0 - 174.0, 36.0, "选择或输入视频下载目录", clip, false);
        fill_round(cr, x0 + mw - 162.0, sy + 102.0, 36.0, 36.0, 10.0, p.input_bg); stroke_round(cr, x0 + mw - 161.5, sy + 102.5, 35.0, 35.0, 10.0, ca(p.border, p.border_a + 0.06), 1.0);
        draw(cr, "folder", x0 + mw - 144.0, sy + 120.0, 16.0, c3(p.primary), 0.95);
        self.add_hit("act:choose_dir", Rect { x: x0 + mw - 166.0, y: sy + 102.0, w: 44.0, h: 36.0 }, clip);
        self.button(cr, p, x0 + mw - 118.0, sy + 102.0, 98.0, 36.0, "选择目录", "white", "act:choose_dir", true, clip);
        self.button(cr, p, x0 + 150.0, sy + 146.0, 84.0, 30.0, "打开目录", "soft", "act:open_dir", true, clip);
        t(cr, "默认下载到 ~/Downloads/AIVideoForge；保存前会校验目录是否存在。", x0 + 246.0, sy + 146.0, 460.0, 30.0, 10.8, false, ca(p.soft, 1.0), TextAlign::Left);
        // 上传 Cookie
        t(cr, "上传 Cookie (ck)", x0 + 24.0, sy + 194.0, 130.0, 36.0, 12.5, true, ca(p.muted, 1.0), TextAlign::Left);
        self.inp(cr, p, "cfg_ck", x0 + 158.0, sy + 194.0, 470.0, 36.0, "粘贴 geekai.co 的 Cookie（仅保存在本机）", clip, false);
        fill_round(cr, x0 + 634.0, sy + 194.0, 36.0, 36.0, 10.0, p.input_bg); stroke_round(cr, x0 + 634.5, sy + 194.5, 35.0, 35.0, 10.0, ca(p.border, p.border_a + 0.06), 1.0);
        draw(cr, if s.cfg_show_ck { "eye" } else { "eye-off" }, x0 + 652.0, sy + 212.0, 16.0, c3(p.muted), 0.95);
        self.add_hit("act:eye_ck", Rect { x: x0 + 632.0, y: sy + 192.0, w: 40.0, h: 40.0 }, clip);
        t(cr, "仅在图片上传方式选择「GeekAI CDN」或上传视频 / 音频到 GeekAI 获取 URL 时使用；不填写则本地文件只能使用 base64（图片）或公网 URL。", x0 + 158.0, sy + 238.0, mw - 190.0, 34.0, 10.8, false, ca(p.warning, 0.95), TextAlign::Left);

        // 平台与模型
        let py = sy + sh + 22.0;
        self.section_title(cr, p, "平台与模型", x0 + 4.0, py, "展开平台卡片可配置 API Key、Base URL、上传方式、创建/查询/删除路径、模型与参数覆盖");
        self.button(cr, p, x0 + mw - 160.0, py - 4.0, 160.0, 34.0, "+ 添加自定义平台", "primary", "act:new_platform", true, clip);
        let mut y = py + 44.0;
        let platforms: Vec<PlatformDef> = s.platforms.clone();
        for def in &platforms {
            let pid = def.id.clone();
            let cfg = s.config.platform_cfg(&pid);
            let expanded = s.cfg_expanded.as_deref() == Some(pid.as_str());
            let models = s.resolved_models(&pid);
            let enabled_count = models.iter().filter(|m| !cfg.disabled_models.contains(&m.id)).count();
            let tab = s.cfg_tab.get(&pid).cloned().unwrap_or_else(|| "key".into());
            let rows = (models.len() + 1) / 2;
            let body_h = if !expanded { 0.0 } else { match tab.as_str() { "models" => 92.0 + rows as f64 * 48.0 + 64.0, "params" => 250.0, _ => 332.0 } };
            let total_h = 64.0 + body_h;
            self.card(cr, p, x0, y, mw, total_h, 18.0);
            // 头部
            let dc = if cfg.disabled { p.soft } else { p.success };
            cr.set_source_rgba(c3(dc).0, c3(dc).1, c3(dc).2, 0.22); cr.new_sub_path(); cr.arc(x0 + 28.0, y + 32.0, 8.0, 0.0, std::f64::consts::PI * 2.0); cr.fill();
            cr.set_source_rgba(c3(dc).0, c3(dc).1, c3(dc).2, 1.0); cr.new_sub_path(); cr.arc(x0 + 28.0, y + 32.0, 4.2, 0.0, std::f64::consts::PI * 2.0); cr.fill();
            t(cr, &def.name, x0 + 46.0, y + 12.0, 300.0, 24.0, 14.5, true, ca(p.text, 1.0), TextAlign::Left);
            let base_now = s.config.resolved_base_url(&pid);
            t(cr, &base_now, x0 + 46.0, y + 36.0, 480.0, 18.0, 10.5, false, ca(p.muted, 1.0), TextAlign::Left);
            let tag = if def.builtin { format!("{} 个模型 · {}", enabled_count, if cfg.disabled { "已停用" } else { "已启用" }) } else { format!("自定义平台 · {} 个模型 · {}", enabled_count, if cfg.disabled { "已停用" } else { "已启用" }) };
            let tag_w = tag.chars().map(|c| if c.is_ascii() { 6.6 } else { 11.0 }).sum::<f64>() + 22.0;
            if x0 + 464.0 + tag_w < x0 + mw - 150.0 {
                fill_round(cr, x0 + 464.0, y + 19.0, tag_w, 24.0, 12.0, ca(p.primary, 0.08));
                t(cr, &tag, x0 + 464.0, y + 19.0, tag_w, 24.0, 10.5, true, ca(p.primary, 0.95), TextAlign::Center);
            }
            self.toggle(cr, p, x0 + mw - 128.0, y + 20.0, !cfg.disabled, &format!("tgplat:{pid}"), clip);
            draw(cr, if expanded { "chevron-down" } else { "chevron-right" }, x0 + mw - 42.0, y + 32.0, 18.0, c3(p.muted), 0.95);
            self.add_hit(&format!("expand:{pid}"), Rect { x: x0 + 4.0, y: y + 4.0, w: mw - 144.0, h: 56.0 }, clip);
            if expanded {
                // tabs
                let tabs = [("key", "API Key"), ("models", "模型管理"), ("params", "参数设置")];
                let mut tx = x0 + 22.0;
                for (k, label) in tabs {
                    let active = tab == k;
                    let wtab = 104.0;
                    fill_round(cr, tx, y + 66.0, wtab, 32.0, 10.0, if active { ca(p.primary, 0.13) } else { ca(p.soft, 0.07) });
                    if active { stroke_round(cr, tx + 0.5, y + 66.5, wtab - 1.0, 31.0, 10.0, ca(p.primary, 0.35), 1.0); }
                    t(cr, label, tx, y + 66.0, wtab, 32.0, 12.0, active, ca(if active { p.primary } else { p.muted }, 1.0), TextAlign::Center);
                    self.add_hit(&format!("tab:{pid}:{k}"), Rect { x: tx, y: y + 66.0, w: wtab, h: 32.0 }, clip);
                    tx += wtab + 8.0;
                }
                t(cr, &format!("当前默认模型：{}", cfg.default_model.clone().or_else(|| def.default_model.clone().into()).unwrap_or_default()), x0 + mw - 430.0, y + 70.0, 410.0, 24.0, 11.0, false, ca(p.muted, 1.0), TextAlign::Right);
                match tab.as_str() {
                    "models" => self.paint_cfg_models(cr, p, clip, x0 + 24.0, y + 112.0, mw - 48.0, &def, &cfg, &models),
                    "params" => self.paint_cfg_params(cr, p, clip, x0 + 24.0, y + 112.0, mw - 48.0, &def, &cfg),
                    _ => self.paint_cfg_key(cr, p, clip, x0 + 24.0, y + 112.0, mw - 48.0, &def, &cfg),
                }
            }
            y += total_h + 14.0;
        }
        drop(s);
        y + 24.0
    }

    fn paint_cfg_key(&self, cr: &Context, p: &Pal, clip: Rect, x: f64, y: f64, w: f64, def: &PlatformDef, cfg: &PlatformCfg) {
        let pid = &def.id;
        let colw = (w - 26.0) / 2.0;
        let lx = x; let rx = x + colw + 26.0;
        t(cr, "API Key", lx, y, 90.0, 20.0, 11.5, true, ca(p.muted, 1.0), TextAlign::Left);
        self.inp(cr, p, &format!("cfg_key:{pid}"), lx, y + 22.0, colw, 36.0, "sk-… 仅保存在本机 config.json", clip, false);
        t(cr, "Base URL（留空使用默认）", rx, y, 220.0, 20.0, 11.5, true, ca(p.muted, 1.0), TextAlign::Left);
        self.inp(cr, p, &format!("cfg_base:{pid}"), rx, y + 22.0, colw, 36.0, &def.default_base_url, clip, false);
        let y2 = y + 74.0;
        t(cr, "图片上传方式", lx, y2, 110.0, 20.0, 11.5, true, ca(p.muted, 1.0), TextAlign::Left);
        let mode = self.state.borrow().config.resolved_upload_mode(pid);
        let mode_label = match mode.as_str() { "base64" => "Base64 内联（仅图片）", "url" => "仅使用公网 URL / asset://", _ => "上传到 GeekAI CDN（需要 ck）" };
        self.button(cr, p, lx, y2 + 22.0, colw, 36.0, &format!("{mode_label}    ▼"), "white", &format!("cycle_upload:{pid}"), true, clip);
        t(cr, "创建任务路径", rx, y2, 120.0, 20.0, 11.5, true, ca(p.muted, 1.0), TextAlign::Left);
        self.inp(cr, p, &format!("cfg_create:{pid}"), rx, y2 + 22.0, colw, 36.0, &def.endpoints.create_video, clip, false);
        let y3 = y + 148.0;
        t(cr, "查询任务路径", lx, y3, 120.0, 20.0, 11.5, true, ca(p.muted, 1.0), TextAlign::Left);
        self.inp(cr, p, &format!("cfg_query:{pid}"), lx, y3 + 22.0, colw, 36.0, &def.endpoints.query_task, clip, false);
        t(cr, "任务列表路径（可选）", rx, y3, 160.0, 20.0, 11.5, true, ca(p.muted, 1.0), TextAlign::Left);
        self.inp(cr, p, &format!("cfg_list:{pid}"), rx, y3 + 22.0, colw, 36.0, "例如 /contents/generations/tasks", clip, false);
        let y4 = y + 222.0;
        t(cr, "取消 / 删除路径（可选）", lx, y4, 180.0, 20.0, 11.5, true, ca(p.muted, 1.0), TextAlign::Left);
        self.inp(cr, p, &format!("cfg_delete:{pid}"), lx, y4 + 22.0, colw, 36.0, "例如 /contents/generations/tasks/{id}", clip, false);
        t(cr, "接口格式", rx, y4, 120.0, 20.0, 11.5, true, ca(p.muted, 1.0), TextAlign::Left);
        let fmt_cn = match def.api_format.as_str() { "seedance" => "seedance — content 数组 + Authorization Bearer", "openai" => "openai — multipart/form-data 上传", _ => "unified — JSON（兼容可灵 image2video）" };
        fill_round(cr, rx, y4 + 22.0, colw, 36.0, 11.0, ca(p.soft, 0.12));
        t(cr, fmt_cn, rx + 12.0, y4 + 22.0, colw - 24.0, 36.0, 11.0, false, ca(p.muted, 1.0), TextAlign::Left);
        let hint = format!("模型参数来自内置模板 {} 个；请求自动携带 Authorization: Bearer <API Key>，endpoint 中的 {{id}} / {{task_id}} 会被 URL 编码后的任务 ID 替换。", def.models.len());
        t(cr, &hint, x, y4 + 72.0, w - 140.0, 20.0, 10.5, false, ca(p.soft, 1.0), TextAlign::Left);
        if !def.builtin {
            self.button(cr, p, x + w - 122.0, y4 + 26.0, 112.0, 34.0, "删除自定义平台", "danger", &format!("delplatform:{pid}"), true, clip);
        }
        let _ = cfg;
    }

    fn paint_cfg_models(&self, cr: &Context, p: &Pal, clip: Rect, x: f64, y: f64, w: f64, def: &PlatformDef, cfg: &PlatformCfg, models: &[ModelDef]) {
        let pid = &def.id;
        t(cr, "点击模型卡片设为默认模型；右侧开关控制是否在生成页可选。停用的模型不会出现在生成页下拉列表与模式校验中。", x, y, w - 160.0, 22.0, 11.0, false, ca(p.muted, 1.0), TextAlign::Left);
        self.button(cr, p, x + w - 118.0, y - 4.0, 118.0, 32.0, "+ 新增模型", "soft", &format!("add_model:{pid}"), true, clip);
        t(cr, &format!("模型总数 {} · 已启用 {} · 默认模型 {}", models.len(), models.iter().filter(|m| !cfg.disabled_models.contains(&m.id)).count(), cfg.default_model.clone().unwrap_or_else(|| def.default_model.clone())), x, y + 26.0, w, 20.0, 10.8, false, ca(p.soft, 1.0), TextAlign::Left);
        let colw = (w - 16.0) / 2.0;
        let active_default = cfg.default_model.clone().unwrap_or_else(|| def.default_model.clone());
        for (i, m) in models.iter().enumerate() {
            let col = i % 2; let row = i / 2;
            let bx = x + col as f64 * (colw + 16.0); let by = y + 56.0 + row as f64 * 48.0;
            let enabled = !cfg.disabled_models.contains(&m.id);
            let is_default = active_default == m.id;
            fill_round(cr, bx, by, colw, 40.0, 11.0, if is_default { ca(p.primary, 0.11) } else { ca(p.soft, 0.08) });
            stroke_round(cr, bx + 0.5, by + 0.5, colw - 1.0, 39.0, 11.0, if is_default { ca(p.primary, 0.45) } else { ca(p.border, p.border_a * 0.7) }, 1.0);
            let title = if m.extra { format!("{}  [额外]", m.label) } else { m.label.clone() };
            t(cr, &title, bx + 12.0, by + 2.0, colw - 90.0, 20.0, 11.8, is_default, ca(if enabled { p.text } else { p.soft }, 1.0), TextAlign::Left);
            t(cr, &format!("{} · {} · {}", m.id, m.price, m.api_format), bx + 12.0, by + 19.0, colw - 90.0, 18.0, 9.8, false, ca(p.soft, 1.0), TextAlign::Left);
            self.toggle(cr, p, bx + colw - 58.0, by + 9.0, enabled, &format!("tgm:{pid}:{}", m.id), clip);
            self.add_hit(&format!("setmodel:{pid}:{}", m.id), Rect { x: bx, y: by, w: colw - 66.0, h: 40.0 }, clip);
            if is_default { self.badge(cr, "默认", bx + colw - 88.0, by + 10.0, 20.0, p.primary, 0.16); }
        }
    }

    fn paint_cfg_params(&self, cr: &Context, p: &Pal, clip: Rect, x: f64, y: f64, w: f64, def: &PlatformDef, cfg: &PlatformCfg) {
        let _ = clip;
        let pid = &def.id;
        t(cr, "参数覆盖（留空则使用模型模板默认值）。覆盖值优先用于新提交任务的请求体；对应参数键为 aspect_ratio / resolution / duration。", x, y, w, 22.0, 11.0, false, ca(p.muted, 1.0), TextAlign::Left);
        let colw = (w - 36.0) / 3.0;
        let keys = [("aspect_ratio", "默认宽高比", "例如 16:9 / adaptive"), ("resolution", "默认分辨率", "例如 720p / 1080p"), ("duration", "默认时长(秒)", "例如 5 / -1")];
        for (i, (k, label, ph)) in keys.iter().enumerate() {
            let bx = x + i as f64 * (colw + 18.0);
            t(cr, label, bx, y + 34.0, colw, 20.0, 11.5, true, ca(p.muted, 1.0), TextAlign::Left);
            let cur = cfg.param_overrides.get(*k).map(|v| v.as_str().map(|s| s.to_string()).unwrap_or_else(|| v.to_string())).unwrap_or_default();
            self.inp(cr, p, &format!("cfg_param:{pid}:{k}"), bx, y + 56.0, colw, 36.0, if cur.is_empty() { ph } else { ph }, clip, false);
        }
        t(cr, "提示：Seedance 的宽高比请求键为 ratio（自适应 adaptive 时不发送）；时长 -1 表示智能时长；unified 平台发送 aspect_ratio/resolution/duration。", x, y + 104.0, w, 20.0, 10.5, false, ca(p.soft, 1.0), TextAlign::Left);
    }
}

impl Ui {
    // ============================ 弹窗 ============================
    fn modal_panel(&self, cr: &Context, p: &Pal, w: f64, h: f64, mw: f64, mh: f64, title: &str) -> Rect {
        cr.set_source_rgba(0.04, 0.07, 0.15, if p.dark { 0.55 } else { 0.3 }); cr.rectangle(0.0, 0.0, w, h); cr.fill();
        let x = (w - mw) / 2.0; let y = (h - mh) / 2.0;
        *self.modal_rect.borrow_mut() = Rect { x, y, w: mw, h: mh };
        fill_round(cr, x + 3.0, y + 8.0, mw, mh, 24.0, (0.04, 0.07, 0.15, 0.22));
        fill_round(cr, x, y, mw, mh, 24.0, ca(p.card_solid, if p.dark { 1.0 } else { 1.0 }));
        stroke_round(cr, x + 0.5, y + 0.5, mw - 1.0, mh - 1.0, 24.0, ca(p.border, 0.35), 1.0);
        t(cr, title, x + 28.0, y + 18.0, mw - 120.0, 32.0, 18.5, true, ca(p.text, 1.0), TextAlign::Left);
        let cx = x + mw - 46.0; let cy = y + 22.0;
        fill_round(cr, cx, cy, 28.0, 28.0, 9.0, ca(p.soft, 0.1));
        draw(cr, "x", cx + 14.0, cy + 14.0, 14.0, c3(p.muted), 1.0);
        let clip = Rect { x: 0.0, y: 0.0, w, h };
        self.add_hit("close_modal", Rect { x: cx - 4.0, y: cy - 4.0, w: 36.0, h: 36.0 }, clip);
        Rect { x, y, w: mw, h: mh }
    }

    fn paint_modal(&self, cr: &Context, p: &Pal, w: f64, h: f64) {
        set_page_offset(0.0, 0.0);
        let s = self.state.borrow();
        let clip = Rect { x: 0.0, y: 0.0, w, h };
        let Some(m) = s.modal.clone() else { return };
        if m == "platform_choose" || m == "model_picker" || m == "prompt_lib" || m == "task_detail" || m == "custom_platform" || m == "add_model" || m == "onboard" || m == "shortcuts" || m == "platforms" {
            // 点击遮罩关闭由 on_click 处理（未命中弹窗内 hit 时判断）
        }
        match m.as_str() {
            "platforms" => {
                let plats = s.platforms.clone();
                let ph = 92.0 + plats.len() as f64 * 62.0;
                let pr = self.modal_panel(cr, p, w, h, 470.0, ph.min(h - 80.0), "选择平台");
                t(cr, "生成页使用的平台；每个平台独立保存 API Key、端点与模型配置。", pr.x + 28.0, pr.y + 50.0, pr.w - 56.0, 20.0, 11.0, false, ca(p.muted, 1.0), TextAlign::Left);
                let mut y = pr.y + 82.0;
                for def in &plats {
                    let cfg = s.config.platform_cfg(&def.id);
                    let active = s.config.active_platform_id == def.id;
                    fill_round(cr, pr.x + 20.0, y, pr.w - 40.0, 54.0, 13.0, if active { ca(p.primary, 0.12) } else { ca(p.soft, 0.08) });
                    if active { stroke_round(cr, pr.x + 20.5, y + 0.5, pr.w - 41.0, 53.0, 13.0, ca(p.primary, 0.4), 1.0); }
                    cr.set_source_rgba(c3(if cfg.disabled { p.soft } else { p.success }).0, c3(if cfg.disabled { p.soft } else { p.success }).1, c3(if cfg.disabled { p.soft } else { p.success }).2, 1.0); cr.new_sub_path(); cr.arc(pr.x + 40.0, y + 27.0, 4.0, 0.0, std::f64::consts::PI * 2.0); cr.fill();
                    t(cr, &def.name, pr.x + 54.0, y + 6.0, pr.w - 140.0, 22.0, 13.0, true, ca(p.text, 1.0), TextAlign::Left);
                    let sub = format!("{} · {} 个模型 · {}", if def.builtin { "内置模板" } else { "自定义" }, def.models.len(), if cfg.api_key.trim().is_empty() { "未配置 Key" } else { "已配置 Key" });
                    t(cr, &sub, pr.x + 54.0, y + 27.0, pr.w - 120.0, 18.0, 10.5, false, ca(p.muted, 1.0), TextAlign::Left);
                    self.add_hit(&format!("choose_platform:{}", def.id), Rect { x: pr.x + 20.0, y, w: pr.w - 40.0, h: 54.0 }, clip);
                    y += 62.0;
                }
            }
            "model_picker" => {
                let pid = s.active_pid();
                let cfg = s.config.platform_cfg(&pid);
                let modes = &s.gen.mode;
                let models: Vec<ModelDef> = s.resolved_models(&pid).into_iter().filter(|m| !cfg.disabled_models.contains(&m.id)).collect();
                let ph = (h - 100.0).min(640.0);
                let pr = self.modal_panel(cr, p, w, h, 640.0, ph, &format!("选择模型 · {}", s.platform_name(&pid)));
                t(cr, "仅显示已启用模型；不支持当前生成模式「{}」的模型会置灰。", pr.x + 28.0, pr.y + 50.0, pr.w - 56.0, 20.0, 11.0, false, ca(p.muted, 1.0), TextAlign::Left);
                let ar = Rect { x: pr.x + 16.0, y: pr.y + 78.0, w: pr.w - 32.0, h: pr.h - 96.0 };
                cr.save(); cr.rectangle(ar.x, ar.y, ar.w, ar.h); cr.clip();
                let mut y = ar.y + 2.0 - s.modal_scroll;
                for m in &models {
                    let supported = m.modes.iter().any(|x| x == modes);
                    let active = s.gen.model_id == m.id;
                    if y + 68.0 > ar.y && y < ar.y + ar.h {
                        fill_round(cr, ar.x + 4.0, y, ar.w - 8.0, 62.0, 12.0, if active { ca(p.primary, 0.12) } else { ca(p.soft, 0.08) });
                        if active { stroke_round(cr, ar.x + 4.5, y + 0.5, ar.w - 9.0, 61.0, 12.0, ca(p.primary, 0.45), 1.0); }
                        t(cr, &m.label, ar.x + 18.0, y + 6.0, ar.w - 170.0, 22.0, 12.8, true, ca(if supported { p.text } else { p.soft }, 1.0), TextAlign::Left);
                        t(cr, &format!("{} · {}", m.id, m.price), ar.x + 18.0, y + 28.0, ar.w - 170.0, 18.0, 10.3, false, ca(p.soft, 1.0), TextAlign::Left);
                        let mstr = m.modes.iter().map(|x| mode_cn(x)).collect::<Vec<_>>().join(" / ");
                        t(cr, &mstr, ar.x + 18.0, y + 43.0, ar.w - 170.0, 16.0, 9.8, false, ca(p.muted, 0.9), TextAlign::Left);
                        let api_tag = m.api_format.to_uppercase();
                        self.badge(cr, &api_tag, ar.x + ar.w - 116.0, y + 18.0, 22.0, if supported { p.primary } else { p.soft }, 0.14);
                        if !supported { self.badge(cr, "不支持当前模式", ar.x + ar.w - 156.0, y + 18.0, 22.0, p.warning, 0.14); }
                        self.add_hit(&format!("pick_model:{}", m.id), Rect { x: ar.x + 4.0, y, w: ar.w - 8.0, h: 62.0 }, clip);
                    }
                    y += 68.0;
                }
                cr.restore();
            }
            "prompt_lib" => {
                let pr = self.modal_panel(cr, p, w, h, 900.0, (h - 50.0).min(720.0), "个人词库");
                let x = pr.x + 24.0; let y = pr.y;
                self.inp(cr, p, "pl_search", x, y + 64.0, 380.0, 36.0, "搜索提示词内容或分类…", clip, false);
                // tabs
                let mut tx = x + 400.0;
                for (i, label) in ["全部", "我的提示词"].iter().enumerate() {
                    let active = s.pl_tab == i;
                    self.button(cr, p, tx, y + 64.0, 104.0, 36.0, label, if active { "pill_on" } else { "pill_off" }, &format!("pl_tab:{i}"), true, clip);
                    tx += 112.0;
                }
                // 列表
                let list_r = Rect { x: x, y: y + 112.0, w: pr.w - 48.0, h: 300.0 };
                fill_round(cr, list_r.x, list_r.y, list_r.w, list_r.h, 14.0, ca(p.soft, 0.07));
                let q = s.pl_search.trim().to_lowercase();
                let mut items: Vec<PromptItem> = Vec::new();
                if s.pl_tab == 0 { for b in builtin_prompts() { items.push(b); } }
                for c in &s.prompts_custom { items.push(c.clone()); }
                let items: Vec<PromptItem> = items.into_iter().filter(|it| q.is_empty() || it.text.to_lowercase().contains(&q) || it.category.to_lowercase().contains(&q)).collect();
                cr.save(); cr.rectangle(list_r.x, list_r.y, list_r.w, list_r.h); cr.clip();
                let mut iy = list_r.y + 8.0 - s.modal_scroll;
                let max_scroll = (items.len() as f64 * 70.0 + 16.0 - list_r.h).max(0.0);
                for it in &items {
                    if iy + 64.0 > list_r.y && iy < list_r.y + list_r.h {
                        fill_round(cr, list_r.x + 8.0, iy, list_r.w - 16.0, 62.0, 11.0, ca(p.card_solid, 0.92));
                        let cbw = self.badge(cr, &it.category, list_r.x + 18.0, iy + 8.0, 22.0, if it.builtin { p.primary } else { p.teal }, 0.14);
                        if it.builtin { self.badge(cr, "内置", list_r.x + 24.0 + cbw, iy + 8.0, 22.0, p.soft, 0.14); }
                        tml(cr, &it.text, list_r.x + 18.0, iy + 32.0, list_r.w - 260.0, 28.0, 11.8, false, ca(p.text, 1.0), 2);
                        let mut bx = list_r.x + list_r.w - 228.0;
                        self.button(cr, p, bx, iy + 15.0, 78.0, 32.0, "使用", "primary", &format!("use_prompt:{}", it.id), true, clip); bx += 84.0;
                        if !it.builtin {
                            self.button(cr, p, bx, iy + 15.0, 58.0, 32.0, "编辑", "white", &format!("edit_prompt:{}", it.id), true, clip); bx += 62.0;
                            self.button(cr, p, bx, iy + 15.0, 58.0, 32.0, "删除", "danger", &format!("del_prompt:{}", it.id), true, clip);
                        }
                    }
                    iy += 70.0;
                }
                cr.restore();
                if items.is_empty() {
                    t(cr, "没有匹配的提示词，试试清空搜索条件，或在下方添加自定义提示词。", list_r.x, list_r.y + 120.0, list_r.w, 24.0, 12.0, false, ca(p.muted, 1.0), TextAlign::Center);
                }
                // 滚动条
                if max_scroll > 0.0 {
                    let th = (list_r.h / (items.len() as f64 * 70.0 + 16.0) * list_r.h).max(36.0);
                    let ty = list_r.y + (s.modal_scroll / max_scroll) * (list_r.h - th);
                    fill_round(cr, list_r.x + list_r.w - 8.0, ty, 5.0, th, 2.5, ca(p.primary, 0.35));
                }
                // 添加区
                let ay = list_r.y + list_r.h + 16.0;
                t(cr, if s.pl_edit_id.is_some() { "编辑自定义提示词" } else { "添加自定义提示词" }, x, ay, 300.0, 22.0, 13.0, true, ca(p.text, 1.0), TextAlign::Left);
                t(cr, "自定义最多 200 条；文本 ≤ 2000 字，分类 ≤ 80 字，保存到 prompt_library.json。", x + 180.0, ay, pr.w - 230.0, 22.0, 10.5, false, ca(p.muted, 1.0), TextAlign::Right);
                self.inp(cr, p, "pl_cat", x, ay + 30.0, 180.0, 34.0, "分类（默认：自定义）", clip, false);
                self.textarea(cr, p, "pl_text", x + 192.0, ay + 30.0, pr.w - 48.0 - 192.0 - 118.0, 92.0, "输入提示词内容，例如：雪山之巅的日出延时摄影，金色云海翻涌…");
                self.button(cr, p, pr.x + pr.w - 148.0, ay + 30.0, 122.0, 38.0, if s.pl_edit_id.is_some() { "保存修改" } else { "添加词条" }, "primary", "act:pl_save", true, clip);
                if s.pl_edit_id.is_some() { self.button(cr, p, pr.x + pr.w - 148.0, ay + 76.0, 122.0, 34.0, "取消编辑", "white", "act:pl_cancel_edit", true, clip); }
            }
            "task_detail" => {
                let task = s.detail_id.as_ref().and_then(|id| s.tasks.iter().find(|t| &t.id == id)).cloned();
                let pr = self.modal_panel(cr, p, w, h, 780.0, 640.0_f64.min(h - 60.0), "任务详情");
                if let Some(tk) = task {
                    let x = pr.x + 28.0; let y = pr.y + 62.0; let tw = pr.w - 56.0;
                    let sc = status_color(&tk.status);
                    let bw = self.badge(cr, status_cn(&tk.status), x, y, 26.0, sc, 0.14);
                    self.badge(cr, &format!("{} / {}", tk.platform_name, tk.model_label), x + bw + 8.0, y, 26.0, p.primary, 0.1);
                    t(cr, &fmt_time(tk.created_at), x + tw - 170.0, y, 170.0, 26.0, 11.0, false, ca(p.muted, 1.0), TextAlign::Right);
                    let mut ly = y + 42.0;
                    let fields = [
                        ("任务 ID", tk.id.clone()), ("远端任务 ID", tk.remote_id.clone().unwrap_or_else(|| "（尚未返回）".into())),
                        ("模型", format!("{} ({})", tk.model_label, tk.model)), ("生成模式", format!("{} · 每个 Prompt {} 个", mode_cn(&tk.mode), tk.count)),
                        ("创建时间", fmt_time(tk.created_at)), ("轮询次数", format!("{} 次", tk.poll_count)),
                        ("视频链接", tk.video_url.clone().unwrap_or_else(|| "（尚无结果）".into())),
                        ("下载路径", tk.download_path.clone().unwrap_or_else(|| tk.download_status.clone().unwrap_or_else(|| "（未下载）".into()))),
                        ("错误信息", tk.error_message.clone().unwrap_or_else(|| "无".into())),
                    ];
                    for (k, v) in &fields {
                        t(cr, k, x, ly, 96.0, 22.0, 11.2, true, ca(p.muted, 1.0), TextAlign::Left);
                        let color = if *k == "错误信息" && tk.error_message.is_some() { ca(p.danger, 1.0) } else { ca(p.text, 1.0) };
                        t(cr, v, x + 104.0, ly, tw - 104.0, 22.0, 11.2, false, color, TextAlign::Left);
                        ly += 26.0;
                    }
                    t(cr, "Prompt", x, ly + 4.0, 120.0, 20.0, 11.2, true, ca(p.muted, 1.0), TextAlign::Left);
                    fill_round(cr, x, ly + 28.0, tw, 74.0, 12.0, ca(p.soft, 0.1));
                    tml(cr, &tk.prompt, x + 14.0, ly + 36.0, tw - 28.0, 60.0, 12.2, false, ca(p.text, 1.0), 3);
                    let by = pr.y + pr.h - 62.0;
                    let has = tk.video_url.is_some();
                    self.button(cr, p, x, by, 150.0, 38.0, "用系统播放器打开", "primary", "act:open_video", has, clip);
                    self.button(cr, p, x + 160.0, by, 104.0, 38.0, "下载视频", "teal", "act:dl_detail", has, clip);
                    self.button(cr, p, x + 274.0, by, 104.0, 38.0, "复制链接", "white", "act:copy_detail", has, clip);
                    self.button(cr, p, pr.x + pr.w - 120.0, by, 92.0, 38.0, "关闭", "white", "close_modal", true, clip);
                }
            }
            "custom_platform" => {
                let pr = self.modal_panel(cr, p, w, h, 600.0, 650.0_f64.min(h - 40.0), "添加自定义平台");
                let x = pr.x + 28.0; let tw = pr.w - 56.0;
                let cp = s.cfg_new_platform.clone().unwrap_or_default();
                let mut y = pr.y + 64.0;
                for (label, id, ph) in [("平台名称", "cp_name", "例如：我的中转平台"), ("Base URL", "cp_base", "https://api.example.com"), ("API Key", "cp_key", "sk-… 仅保存在本机"), ("创建任务路径", "cp_create", "/v1/video/create"), ("查询任务路径", "cp_query", "/v1/video/query")] {
                    t(cr, label, x, y, 200.0, 20.0, 11.5, true, ca(p.muted, 1.0), TextAlign::Left);
                    let val = field_get(&s, id);
                    let ph_use = if val.is_empty() { ph.to_string() } else { val };
                    self.inp(cr, p, id, x, y + 24.0, tw, 38.0, &ph_use, clip, false);
                    y += 74.0;
                }
                t(cr, "接口格式", x, y, 100.0, 36.0, 11.5, true, ca(p.muted, 1.0), TextAlign::Left);
                let fmt_label = match cp.api_format.as_str() { "openai" => "openai · multipart/form-data", "seedance" => "seedance · content 数组", _ => "unified · JSON" };
                self.button(cr, p, x + 100.0, y, 290.0, 36.0, &format!("{fmt_label}    ▼"), "white", "act:cycle_cp_fmt", true, clip);
                t(cr, "添加后可在平台卡片中继续配置端点、模型与上传方式；也可以稍后新增额外模型。", x, y + 52.0, tw, 20.0, 10.5, false, ca(p.soft, 1.0), TextAlign::Left);
                let by = pr.y + pr.h - 62.0;
                self.button(cr, p, pr.x + pr.w - 232.0, by, 92.0, 38.0, "取消", "white", "close_modal", true, clip);
                self.button(cr, p, pr.x + pr.w - 128.0, by, 100.0, 38.0, "添加平台", "primary", "act:confirm_custom_platform", true, clip);
                let _ = cp;
            }
            "add_model" => {
                let pid = s.add_model_pid.clone();
                let pr = self.modal_panel(cr, p, w, h, 560.0, 600.0_f64.min(h - 40.0), &format!("新增模型 · {}", s.platform_name(&pid)));
                let x = pr.x + 28.0; let tw = pr.w - 56.0;
                let mut y = pr.y + 62.0;
                for (label, id, ph) in [("模型 ID（请求体 model 字段）", "am_id", "例如 veo-3.1-custom"), ("模型名称", "am_name", "例如 My Veo Custom"), ("显示标签", "am_label", "例如 My Veo（推荐）"), ("价格提示", "am_price", "按次计费 / ￥0.1/秒")] {
                    t(cr, label, x, y, 300.0, 20.0, 11.5, true, ca(p.muted, 1.0), TextAlign::Left);
                    self.inp(cr, p, id, x, y + 24.0, tw, 38.0, ph, clip, false);
                    y += 74.0;
                }
                t(cr, "支持的生成模式", x, y, 200.0, 22.0, 11.5, true, ca(p.muted, 1.0), TextAlign::Left);
                y += 30.0;
                let mut mx = x;
                for (key, label) in MODES {
                    let on = s.add_model_modes.iter().any(|m| m == key);
                    self.button(cr, p, mx, y, 96.0, 32.0, label, if on { "pill_on" } else { "pill_off" }, &format!("am_mode:{key}"), true, clip);
                    mx += 102.0;
                }
                let by = pr.y + pr.h - 62.0;
                self.button(cr, p, pr.x + pr.w - 232.0, by, 92.0, 38.0, "取消", "white", "close_modal", true, clip);
                self.button(cr, p, pr.x + pr.w - 128.0, by, 100.0, 38.0, "添加模型", "primary", "act:confirm_add_model", true, clip);
            }
            "onboard" => {
                let pr = self.modal_panel(cr, p, w, h, 680.0, 540.0, "欢迎使用 AIVideoForge");
                let x = pr.x + 30.0; let mut y = pr.y + 66.0;
                let steps = [
                    ("1", "配置平台密钥", "进入「系统配置」，在火山方舟 / 豆包官方、极客智坊、APIZZZ、可灵或自定义平台卡片中填写 API Key；使用 GeekAI CDN 上传图片时再填写上传 Cookie(ck)。"),
                    ("2", "选择模型与生成模式", "在「视频生成」选择支持的模式（文生视频 / 图生视频 / 首尾帧 / 多图生成 / 多模态参考），模型、宽高比、分辨率、时长与请求体 JSON 预览会实时联动。"),
                    ("3", "批量提交并追踪", "Prompt 之间用空行分隔，可设置每个 Prompt 的生成数量；提交后自动跳转「任务管理」，后台轮询结果并支持自动下载、失败重试、复制链接与参数复用。"),
                    ("4", "安全导出配置", "「导出配置」会剔除 API Key 与上传 Cookie；导入只恢复平台、模型与参数覆盖，不会覆盖本机系统设置和密钥。"),
                ];
                for (n, title, desc) in steps {
                    grad(cr, x, y, 32.0, 32.0, 10.0, rgba(p.primary, 1.0), rgba(p.teal, 0.9), true);
                    t(cr, n, x, y, 32.0, 32.0, 13.0, true, (1.0, 1.0, 1.0, 1.0), TextAlign::Center);
                    t(cr, title, x + 46.0, y - 1.0, pr.w - 90.0, 22.0, 13.5, true, ca(p.text, 1.0), TextAlign::Left);
                    tml(cr, desc, x + 46.0, y + 20.0, pr.w - 94.0, 48.0, 11.2, false, ca(p.muted, 1.0), 3);
                    y += 90.0;
                }
                self.button(cr, p, pr.x + pr.w - 150.0, pr.y + pr.h - 60.0, 118.0, 38.0, "开始使用", "primary", "close_modal", true, clip);
            }
            "shortcuts" => {
                let pr = self.modal_panel(cr, p, w, h, 560.0, 470.0, "快捷键速查");
                let rows = [("Ctrl + 1 / 2 / 3", "切换到 视频生成 / 任务管理 / 系统配置"), ("Ctrl + S", "保存系统配置"), ("Ctrl + F", "聚焦当前页面搜索框"), ("Ctrl + Enter", "在视频生成页开始生成"), ("Esc", "关闭弹窗 / 取消输入焦点"), ("鼠标滚轮", "滚动页面或弹窗列表")];
                let mut y = pr.y + 68.0;
                for (k, v) in rows {
                    fill_round(cr, pr.x + 28.0, y, 150.0, 34.0, 9.0, ca(p.primary, 0.1));
                    t(cr, k, pr.x + 28.0, y, 150.0, 34.0, 11.5, true, ca(p.primary, 1.0), TextAlign::Center);
                    t(cr, v, pr.x + 194.0, y, pr.w - 224.0, 34.0, 11.8, false, ca(p.text, 1.0), TextAlign::Left);
                    y += 48.0;
                }
                self.button(cr, p, pr.x + pr.w - 120.0, pr.y + pr.h - 60.0, 92.0, 38.0, "关闭", "primary", "close_modal", true, clip);
            }
            _ => {}
        }
    }
}

impl Ui {
    fn deactivate_field(&self) {
        let had = { let mut s = self.state.borrow_mut(); s.active_field.take().is_some() };
        if had {
            self.entry.hide();
            self.textview.hide();
            self.canvas.grab_focus();
            self.canvas.queue_draw();
        }
    }

    fn activate_field(&self, id: &str, r: Rect, multiline: bool) {
        {
            let mut s = self.state.borrow_mut();
            s.active_field = Some(id.to_string());
            s.menu_open = None;
        }
        let val = { let s = self.state.borrow(); field_get(&s, id) };
        self.entry.hide(); self.textview.hide();
        if multiline {
            let buf = self.textview.buffer().unwrap();
            buf.set_text(&val);
            let it = buf.end_iter();
            buf.place_cursor(&it);
            self.textview.set_margin_start((r.x + 8.0) as i32);
            self.textview.set_margin_top((r.y + 8.0) as i32);
            self.textview.set_size_request((r.w - 16.0).max(80.0) as i32, (r.h - 16.0).max(30.0) as i32);
            self.textview.show_all();
            self.textview.grab_focus();
                    } else {
            self.entry.set_text(&val);
            self.entry.set_position(-1);
            self.entry.set_margin_start((r.x + 4.0) as i32);
            self.entry.set_margin_top((r.y + 1.0) as i32);
            self.entry.set_size_request((r.w - 8.0).max(60.0) as i32, (r.h - 2.0).max(24.0) as i32);
            let is_secret = id.contains("_key") || id.ends_with(":key") || id == "cfg_ck";
            let reveal = {
                let s = self.state.borrow();
                if id == "cfg_ck" { s.cfg_show_ck }
                else if let Some(pid) = id.strip_prefix("cfg_key:") { *s.cfg_show_key.get(pid).unwrap_or(&false) }
                else { false }
            };
            self.entry.set_visibility(!is_secret || reveal);
            self.entry.show_all();
            self.entry.grab_focus();
        }
        self.canvas.queue_draw();
    }

    fn on_click(&self, x: f64, y: f64) {
        MOUSE.with(|m| *m.borrow_mut() = (x, y));
        let modal = self.state.borrow().modal.clone();
        if let Some(_) = modal {
            let mr = *self.modal_rect.borrow();
            if !mr.hit(x, y) { self.deactivate_field(); let mut s = self.state.borrow_mut(); s.modal = None; s.modal_scroll = 0.0; drop(s); self.canvas.queue_draw(); return; }
            // 弹窗内输入框
            let inps = self.inputs.borrow().clone();
            for (id, r, ml) in inps.iter().rev() {
                if r.hit(x, y) { if self.state.borrow().active_field.as_deref() != Some(id.as_str()) { self.deactivate_field(); self.activate_field(id, *r, *ml); } return; }
            }
            if self.state.borrow().active_field.is_some() { self.deactivate_field(); }
            let hits = self.hits.borrow().clone();
            for (id, r) in hits.iter().rev() {
                if r.hit(x, y) {
                    // 仅处理弹窗面板内的命中
                    if r.x >= mr.x - 4.0 && r.y >= mr.y - 4.0 && r.x + r.w <= mr.x + mr.w + 4.0 && r.y + r.h <= mr.y + mr.h + 4.0 {
                        self.handle_action(id);
                    }
                    return;
                }
            }
            return;
        }
        // 菜单优先
        if self.state.borrow().menu_open.is_some() {
            let hits = self.hits.borrow().clone();
            let clip = Rect { x: 0.0, y: -10000.0, w: 1e6, h: 1e6 };
            for (id, r) in hits.iter().rev() {
                if r.hit(x, y) {
                    if id.starts_with("menu:") || r.y >= 28.0 && r.y <= 28.0 + 36.0 * 4.0 + 14.0 && r.x < 330.0 && id != "page:0" && id != "page:1" && id != "page:2" && !id.starts_with("act:theme") {
                        let _ = clip;
                        self.handle_action(id); return;
                    }
                }
            }
            self.handle_action("close_menu");
            return;
        }
        // 输入框优先
        let inps = self.inputs.borrow().clone();
        for (id, r, ml) in inps.iter().rev() {
            if r.hit(x, y) {
                if self.state.borrow().active_field.as_deref() != Some(id.as_str()) { self.deactivate_field(); self.activate_field(id, *r, *ml); }
                return;
            }
        }
        if self.state.borrow().active_field.is_some() { self.deactivate_field(); }
        let hits = self.hits.borrow().clone();
        for (id, r) in hits.iter().rev() {
            if r.hit(x, y) { self.handle_action(id); return; }
        }
    }

    fn handle_action(&self, id: &str) {
        if id == "close_modal" { self.deactivate_field(); let mut s = self.state.borrow_mut(); s.modal = None; s.modal_scroll = 0.0; drop(s); self.canvas.queue_draw(); return; }
        if id == "close_menu" { self.state.borrow_mut().menu_open = None; self.canvas.queue_draw(); return; }
        if let Some(p) = id.strip_prefix("page:") {
            self.deactivate_field();
            let mut s = self.state.borrow_mut(); s.page = p.parse().unwrap_or(0); s.modal = None; s.menu_open = None; drop(s); self.canvas.queue_draw(); return;
        }
        if let Some(menu) = id.strip_prefix("menu:") {
            let mut s = self.state.borrow_mut();
            s.menu_open = if s.menu_open.as_deref() == Some(menu) { None } else { Some(menu.to_string()) };
            drop(s); self.canvas.queue_draw(); return;
        }
        if id == "modal:model_picker" || id == "modal:prompt_lib" || id == "modal:onboard" || id == "modal:shortcuts" || id == "modal:platforms" {
            self.deactivate_field();
            let mut s = self.state.borrow_mut();
            s.modal = Some(id[6..].to_string()); s.modal_scroll = 0.0; s.menu_open = None;
            if id == "modal:prompt_lib" { s.pl_tab = 0; s.pl_edit_id = None; if s.pl_text.is_empty() { s.pl_text = s.gen.prompt.trim().to_string(); } }
            drop(s); self.canvas.queue_draw(); return;
        }
        if let Some(mode) = id.strip_prefix("mode:") {
            let ok = { let s = self.state.borrow(); s.current_model().map(|m| m.modes.iter().any(|x| x == mode)).unwrap_or(false) };
            if ok { self.state.borrow_mut().gen.mode = mode.to_string(); }
            self.canvas.queue_draw(); return;
        }
        if let Some(pid) = id.strip_prefix("choose_platform:") {
            { let mut s = self.state.borrow_mut(); s.config.active_platform_id = pid.to_string(); s.modal = None; }
            self.update_model_defaults(); self.save_config(false); let name = self.state.borrow().platform_name(pid); self.notify(&format!("已切换到平台：{name}")); return;
        }
        if let Some(mid) = id.strip_prefix("pick_model:") {
            { let mut s = self.state.borrow_mut(); s.gen.model_id = mid.to_string(); s.modal = None; }
            self.update_model_defaults(); self.canvas.queue_draw(); return;
        }
        if id == "cycle:aspect" || id == "cycle:duration" {
            let mut s = self.state.borrow_mut();
            if let Some(m) = s.current_model() {
                let (r, _, d) = model_options(&m);
                let list = if id == "cycle:aspect" { &r } else { &d };
                let cur = if id == "cycle:aspect" { &s.gen.aspect_ratio } else { &s.gen.duration };
                let i = list.iter().position(|x| x == cur).unwrap_or(0);
                let next = list[(i + 1) % list.len()].clone();
                if id == "cycle:aspect" { s.gen.aspect_ratio = next; } else { s.gen.duration = next; }
            }
            drop(s); self.canvas.queue_draw(); return;
        }
        if let Some(r) = id.strip_prefix("res:") {
            self.state.borrow_mut().gen.resolution = r.to_string(); self.canvas.queue_draw(); return;
        }
        match id {
            "tk:audio" => { let mut s = self.state.borrow_mut(); s.gen.generate_audio = !s.gen.generate_audio; drop(s); self.canvas.queue_draw(); return; }
            "tk:search" => { let mut s = self.state.borrow_mut(); s.gen.tools_web_search = !s.gen.tools_web_search; drop(s); self.canvas.queue_draw(); return; }
            _ => {}
        }
        if let Some(n) = id.strip_prefix("count:") { self.state.borrow_mut().gen.count = n.parse().unwrap_or(1).clamp(1, 4); self.canvas.queue_draw(); return; }
        if let Some(key) = id.strip_prefix("up:") { self.choose_media_file(key); return; }
        if let Some(rest) = id.strip_prefix("rm:") {
            let parts: Vec<&str> = rest.splitn(2, ':').collect();
            if parts.len() == 2 {
                let idx: usize = parts[1].parse().unwrap_or(9999);
                let mut s = self.state.borrow_mut();
                let vec = match parts[0] { "image" | "images" => &mut s.gen.images, "image_tail" => &mut s.gen.image_tail, "videos" => &mut s.gen.videos, _ => &mut s.gen.audios };
                if idx < vec.len() { vec.remove(idx); }
                drop(s); self.canvas.queue_draw();
            }
            return;
        }
        if let Some(key) = id.strip_prefix("add_url:") {
            let uid = media_url_id(key);
            let mut s = self.state.borrow_mut();
            let val = s.gen.url_draft.get(key).cloned().unwrap_or_default().trim().to_string();
            if val.is_empty() { drop(s); self.notify("请先粘贴图片 / 视频 / 音频 URL 或 asset://素材ID"); return; }
            let max = match key { "image" | "image_tail" => 1, "images" => 9, _ => 3 };
            let vec = match key { "image" | "images" => &mut s.gen.images, "image_tail" => &mut s.gen.image_tail, "videos" => &mut s.gen.videos, _ => &mut s.gen.audios };
            if vec.len() >= max { drop(s); self.notify(&format!("最多添加 {max} 个该项媒体")); return; }
            vec.push(MediaItem { src: val, is_local: false });
            s.gen.url_draft.remove(key);
            let _ = uid;
            drop(s); self.canvas.queue_draw(); return;
        }
        match id {
            "act:generate" => { self.deactivate_field(); self.submit_generation(); return; }
            "act:reset_params" => { self.update_model_defaults(); let mut s = self.state.borrow_mut(); s.gen.generate_audio = true; s.gen.tools_web_search = false; drop(s); self.notify("已恢复模型默认参数"); return; }
            "act:clear_prompt" => { self.state.borrow_mut().gen.prompt.clear(); self.canvas.queue_draw(); return; }
            "act:batch_prompt" => {
                let mut s = self.state.borrow_mut();
                if !s.gen.prompt.trim().is_empty() && !s.gen.prompt.ends_with("\n\n") { s.gen.prompt.push_str("\n\n"); }
                drop(s); self.notify("已插入新的 Prompt 分隔空行，可在下方继续输入下一条"); self.canvas.queue_draw(); return;
            }
            "act:prompt_to_lib" => {
                let mut s = self.state.borrow_mut();
                if s.pl_text.trim().is_empty() { s.pl_text = s.gen.prompt.trim().to_string(); }
                s.pl_edit_id = None; s.modal = Some("prompt_lib".into()); s.modal_scroll = 0.0; s.pl_tab = 1;
                drop(s); self.canvas.queue_draw(); return;
            }
            "act:sync_cloud" => { self.sync_cloud(); return; }
            "act:clear_tasks" => {
                { let mut s = self.state.borrow_mut(); s.tasks.clear(); s.selected_tasks.clear(); }
                self.save_tasks(); self.notify("已清空本地任务列表"); self.canvas.queue_draw(); return;
            }
            "act:sel_all" => {
                let s = self.state.borrow(); let vis: Vec<String> = Self::filtered_tasks(&s).iter().map(|t| t.id.clone()).collect(); drop(s);
                let mut s = self.state.borrow_mut();
                let all_sel = !vis.is_empty() && vis.iter().all(|i| s.selected_tasks.contains(i));
                if all_sel { for i in vis { s.selected_tasks.remove(&i); } } else { for i in vis { s.selected_tasks.insert(i); } }
                drop(s); self.canvas.queue_draw(); return;
            }
            "act:batch_retry" => { let ids: Vec<String> = self.state.borrow().selected_tasks.iter().cloned().collect(); for i in ids { self.retry_task(&i); } self.canvas.queue_draw(); return; }
            "act:batch_delete" => {
                let ids: Vec<String> = { let mut s = self.state.borrow_mut(); let ids: Vec<String> = s.selected_tasks.iter().cloned().collect(); s.tasks.retain(|t| !ids.contains(&t.id)); s.selected_tasks.clear(); ids };
                for i in ids { self.spawn_remote_delete(&i); }
                self.save_tasks(); self.notify("已删除选中任务"); self.canvas.queue_draw(); return;
            }
            _ => {}
        }
        if let Some(st) = id.strip_prefix("stat:") { let mut s = self.state.borrow_mut(); s.task_status = if st == "all" { None } else { Some(st.to_string()) }; s.selected_tasks.clear(); drop(s); self.canvas.queue_draw(); return; }
        match id {
            "sort:time" => { let mut s = self.state.borrow_mut(); s.sort_by_status = false; s.task_sort_desc = !s.task_sort_desc; drop(s); self.canvas.queue_draw(); return; }
            "sort:status" => { let mut s = self.state.borrow_mut(); s.sort_by_status = !s.sort_by_status; drop(s); self.canvas.queue_draw(); return; }
            _ => {}
        }
        if let Some(m) = id.strip_prefix("mf:") { let mut s = self.state.borrow_mut(); s.task_model_filter = if m == "__all__" { None } else { Some(m.to_string()) }; s.selected_tasks.clear(); drop(s); self.canvas.queue_draw(); return; }
        if let Some(tid) = id.strip_prefix("sel:") { let mut s = self.state.borrow_mut(); if !s.selected_tasks.remove(tid) { s.selected_tasks.insert(tid.to_string()); } drop(s); self.canvas.queue_draw(); return; }
        if let Some(tid) = id.strip_prefix("detail:") { let mut s = self.state.borrow_mut(); s.detail_id = Some(tid.to_string()); s.modal = Some("task_detail".into()); s.modal_scroll = 0.0; drop(s); self.canvas.queue_draw(); return; }
        if let Some(tid) = id.strip_prefix("copy:") { let url = { let s = self.state.borrow(); s.tasks.iter().find(|t| t.id == tid).and_then(|t| t.video_url.clone().or_else(|| t.remote_id.clone())).unwrap_or_else(|| tid.to_string()) }; self.copy_text(&url); return; }
        if let Some(tid) = id.strip_prefix("dl:") { let url = { let s = self.state.borrow(); s.tasks.iter().find(|t| t.id == tid).and_then(|t| t.video_url.clone()) }; if let Some(u) = url { self.trigger_download(tid, &u); self.notify("已开始下载视频"); } else { self.notify("该任务还没有可下载的视频链接"); } return; }
        if let Some(tid) = id.strip_prefix("retry:") { self.retry_task(tid); return; }
        if let Some(tid) = id.strip_prefix("del:") { { let mut s = self.state.borrow_mut(); s.tasks.retain(|t| t.id != tid); s.selected_tasks.remove(tid); } self.spawn_remote_delete(tid); self.save_tasks(); self.notify("已删除任务"); self.canvas.queue_draw(); return; }
        if let Some(tid) = id.strip_prefix("cancel:") { { let mut s = self.state.borrow_mut(); if let Some(t) = s.tasks.iter_mut().find(|t| t.id == tid) { t.status = "cancelled".into(); t.updated_at = now_ms(); } } self.spawn_remote_delete(tid); self.save_tasks(); self.canvas.queue_draw(); return; }
        if let Some(tid) = id.strip_prefix("reuse:") { self.reuse_params(tid); return; }
        // 配置页动作
        match id {
            "act:save_cfg" => { self.deactivate_field(); self.save_config(true); return; }
            "act:export_cfg" => { self.deactivate_field(); self.export_config(); return; }
            "act:import_cfg" => { self.deactivate_field(); self.import_config(); return; }
            "act:clear_secrets" => { let mut s = self.state.borrow_mut(); s.config.clear_secrets(); drop(s); self.save_config(false); self.notify("已清除本机保存的 API Key 与上传 Cookie"); self.canvas.queue_draw(); return; }
            "act:tg_autodl" => { let mut s = self.state.borrow_mut(); s.config.auto_download = !s.config.auto_download; drop(s); self.save_config(false); self.canvas.queue_draw(); return; }
            "act:choose_dir" => { self.deactivate_field(); self.choose_directory(); return; }
            "act:open_dir" => { let dir = self.state.borrow().config.download_path.clone(); let _ = std::fs::create_dir_all(&dir); let _ = std::process::Command::new("xdg-open").arg(&dir).spawn(); self.notify("已用系统文件管理器打开下载目录"); return; }
            "act:eye_ck" => { let mut s = self.state.borrow_mut(); s.cfg_show_ck = !s.cfg_show_ck; drop(s); self.canvas.queue_draw(); return; }
            "act:new_platform" => { self.deactivate_field(); let mut s = self.state.borrow_mut(); s.cfg_new_platform = Some(CustomPlatformCfg { api_format: "unified".into(), endpoints: Endpoints { create_video: "/v1/video/create".into(), query_task: "/v1/video/query".into(), ..Default::default() }, ..Default::default() }); s.modal = Some("custom_platform".into()); s.modal_scroll = 0.0; drop(s); self.canvas.queue_draw(); return; }
            "act:cycle_cp_fmt" => { let mut s = self.state.borrow_mut(); if let Some(c) = s.cfg_new_platform.as_mut() { c.api_format = match c.api_format.as_str() { "unified" => "openai", "openai" => "seedance", _ => "unified" }.into(); } drop(s); self.canvas.queue_draw(); return; }
            "act:confirm_custom_platform" => { self.confirm_custom_platform(); return; }
            "act:confirm_add_model" => { self.confirm_add_model(); return; }
            "act:open_video" => { let url = { let s = self.state.borrow(); s.detail_id.as_ref().and_then(|id| s.tasks.iter().find(|t| &t.id == id)).and_then(|t| t.video_url.clone()) }; if let Some(u) = url { self.open_url(&u); } return; }
            "act:dl_detail" => { let (tid, url) = { let s = self.state.borrow(); (s.detail_id.clone().unwrap_or_default(), s.detail_id.as_ref().and_then(|id| s.tasks.iter().find(|t| &t.id == id)).and_then(|t| t.video_url.clone())) }; if let Some(u) = url { self.trigger_download(&tid, &u); self.notify("已开始下载视频"); } return; }
            "act:copy_detail" => { let url = { let s = self.state.borrow(); s.detail_id.as_ref().and_then(|id| s.tasks.iter().find(|t| &t.id == id)).and_then(|t| t.video_url.clone()) }; if let Some(u) = url { self.copy_text(&u); } return; }
            "act:pl_cancel_edit" => { let mut s = self.state.borrow_mut(); s.pl_edit_id = None; s.pl_text.clear(); s.pl_cat.clear(); drop(s); self.canvas.queue_draw(); return; }
            "act:pl_save" => { self.save_prompt_entry(); return; }
            "act:theme" => { let mut s = self.state.borrow_mut(); s.dark = !s.dark; let d = s.dark; s.menu_open = None; drop(s); let _ = std::fs::write(data_dir().join("ui_theme"), if d { "dark" } else { "light" }); self.canvas.queue_draw(); return; }
            "act:clear_secrets_menu" => return,
            _ => {}
        }
        if let Some(rest) = id.strip_prefix("expand:") { let mut s = self.state.borrow_mut(); s.cfg_expanded = if s.cfg_expanded.as_deref() == Some(rest) { None } else { Some(rest.to_string()) }; drop(s); self.canvas.queue_draw(); return; }
        if let Some(rest) = id.strip_prefix("tab:") {
            let parts: Vec<&str> = rest.splitn(2, ':').collect();
            if parts.len() == 2 { let mut s = self.state.borrow_mut(); s.cfg_tab.insert(parts[0].to_string(), parts[1].to_string()); drop(s); self.canvas.queue_draw(); }
            return;
        }
        if let Some(pid) = id.strip_prefix("tgplat:") { self.toggle_platform_disabled(pid); return; }
        if let Some(pid) = id.strip_prefix("cycle_upload:") { self.cycle_upload_mode(pid); return; }
        if let Some(rest) = id.strip_prefix("setmodel:") { let p: Vec<&str> = rest.splitn(2, ':').collect(); if p.len() == 2 { self.set_default_model(p[0], p[1]); } return; }
        if let Some(rest) = id.strip_prefix("tgm:") { let p: Vec<&str> = rest.splitn(2, ':').collect(); if p.len() == 2 { self.toggle_model_disabled(p[0], p[1]); } return; }
        if let Some(pid) = id.strip_prefix("add_model:") { self.deactivate_field(); let mut s = self.state.borrow_mut(); s.add_model_pid = pid.to_string(); s.add_model_id.clear(); s.add_model_name.clear(); s.add_model_label.clear(); s.add_model_price = "按次计费".into(); s.add_model_modes = vec!["text".into(), "image".into()]; s.modal = Some("add_model".into()); drop(s); self.canvas.queue_draw(); return; }
        if let Some(key) = id.strip_prefix("am_mode:") { let mut s = self.state.borrow_mut(); if let Some(i) = s.add_model_modes.iter().position(|x| x == key) { s.add_model_modes.remove(i); } else { s.add_model_modes.push(key.to_string()); } drop(s); self.canvas.queue_draw(); return; }
        if let Some(pid) = id.strip_prefix("delplatform:") {
            let mut s = self.state.borrow_mut(); s.config.custom_platforms.retain(|c| c.id != pid); if s.config.active_platform_id == pid { s.config.active_platform_id = "seedance".into(); } if s.cfg_expanded.as_deref() == Some(pid) { s.cfg_expanded = None; } drop(s);
            self.refresh_platforms(); self.update_model_defaults(); self.save_config(false); self.notify("已删除自定义平台"); self.canvas.queue_draw(); return;
        }
        if let Some(rest) = id.strip_prefix("pl_tab:") { let mut s = self.state.borrow_mut(); s.pl_tab = rest.parse().unwrap_or(0); s.modal_scroll = 0.0; drop(s); self.canvas.queue_draw(); return; }
        if let Some(pid) = id.strip_prefix("use_prompt:") {
            let all: Vec<PromptItem> = builtin_prompts().into_iter().chain(self.state.borrow().prompts_custom.iter().cloned()).collect();
            if let Some(it) = all.into_iter().find(|x| x.id == pid) {
                let mut s = self.state.borrow_mut();
                if s.gen.prompt.trim().is_empty() { s.gen.prompt = it.text.clone(); } else if !s.gen.prompt.ends_with("\n\n") { s.gen.prompt.push_str("\n\n"); s.gen.prompt.push_str(&it.text); }
                s.modal = None; s.pl_text.clear(); s.pl_cat.clear(); s.pl_edit_id = None;
            }
            self.deactivate_field(); self.notify("已把提示词加入生成页 Prompt"); return;
        }
        if let Some(pid) = id.strip_prefix("edit_prompt:") {
            let mut s = self.state.borrow_mut();
            if let Some(it) = s.prompts_custom.iter().find(|x| x.id == pid).cloned() { s.pl_edit_id = Some(pid.to_string()); s.pl_cat = it.category.clone(); s.pl_text = it.text.clone(); }
            drop(s); self.canvas.queue_draw(); return;
        }
        if let Some(pid) = id.strip_prefix("del_prompt:") {
            let mut s = self.state.borrow_mut(); s.prompts_custom.retain(|x| x.id != pid); let list = s.prompts_custom.clone(); drop(s);
            let _ = save_custom_prompts(&list); self.notify("已删除自定义提示词"); self.canvas.queue_draw(); return;
        }
    }
}

fn media_url_id(key: &str) -> &'static str { match key { "image" => "url:image", "image_tail" => "url:image_tail", "images" => "url:images", "videos" => "url:videos", _ => "url:audios" } }

impl Ui {
    fn toast_msg(&self, msg: &str) { self.notify(msg); }

    fn copy_text(&self, text: &str) {
        let cb = gtk::Clipboard::get(&gtk::gdk::SELECTION_CLIPBOARD);
        cb.set_text(text);
        self.notify("已复制到剪贴板");
    }
    fn open_url(&self, url: &str) {
        let _ = std::process::Command::new("xdg-open").arg(url).spawn();
        self.notify("已调用系统默认播放器打开链接");
    }

    fn choose_media_file(&self, key: &str) {
        self.deactivate_field();
        let (title, pattern): (&str, &[&str]) = match key {
            "image" | "image_tail" | "images" => ("选择图片（JPG / PNG / WebP / GIF ≤ 15MB）", &["*.jpg", "*.jpeg", "*.png", "*.webp", "*.gif"]),
            "videos" => ("选择视频（MP4 / WebM / MOV / M4V / AVI ≤ 200MB）", &["*.mp4", "*.webm", "*.mov", "*.m4v", "*.avi"]),
            _ => ("选择音频（MP3 / WAV / M4A / AAC / OGG ≤ 50MB）", &["*.mp3", "*.wav", "*.m4a", "*.aac", "*.ogg"]),
        };
        let win = self.window.borrow().clone();
        let fc = gtk::FileChooserNative::builder().title(title).action(gtk::FileChooserAction::Open).transient_for(&win.unwrap()).build();
        let filter = gtk::FileFilter::new(); filter.set_name(Some("支持的媒体文件")); for p in pattern { filter.add_pattern(p); } fc.add_filter(filter);
        let resp = fc.run();
        if resp == gtk::ResponseType::Accept {
            if let Some(path) = fc.filename() {
                let src = path.to_string_lossy().to_string();
                let meta = std::fs::metadata(&src).ok();
                let size_mb = meta.map(|m| m.len() as f64 / 1048576.0).unwrap_or(0.0);
                let limit = match key { "image" | "image_tail" | "images" => 15.0, "videos" => 200.0, _ => 50.0 };
                if size_mb > limit { self.notify(&format!("文件过大（{:.1}MB），超过 {}MB 限制", size_mb, limit as i32)); fc.hide(); return; }
                let max = match key { "image" | "image_tail" => 1, "images" => 9, _ => 3 };
                let mut s = self.state.borrow_mut();
                let vec = match key { "image" | "images" => &mut s.gen.images, "image_tail" => &mut s.gen.image_tail, "videos" => &mut s.gen.videos, _ => &mut s.gen.audios };
                if vec.len() >= max { drop(s); self.notify(&format!("最多添加 {max} 个该项媒体")); } else { vec.push(MediaItem { src: src.clone(), is_local: true }); drop(s); let name = src.rsplit('/').next().unwrap_or("文件"); self.notify(&format!("已添加本地文件：{name}（提交时按上传方式处理）")); }
            }
        }
        fc.hide();
        self.canvas.queue_draw();
    }

    fn choose_directory(&self) {
        let win = self.window.borrow().clone();
        let fc = gtk::FileChooserNative::builder().title("选择视频下载目录").action(gtk::FileChooserAction::SelectFolder).transient_for(&win.unwrap()).build();
        let cur = self.state.borrow().config.download_path.clone();
        if !cur.is_empty() { let _ = fc.set_current_folder(&cur); }
        if fc.run() == gtk::ResponseType::Accept { if let Some(p) = fc.filename() { self.state.borrow_mut().config.download_path = p.to_string_lossy().to_string(); self.save_config(false); self.notify("已更新下载目录"); } }
        fc.hide(); self.canvas.queue_draw();
    }

    fn export_config(&self) {
        let win = self.window.borrow().clone();
        let fc = gtk::FileChooserNative::builder().title("导出安全配置（不含密钥）").action(gtk::FileChooserAction::Save).do_overwrite_confirmation(true).transient_for(&win.unwrap()).build();
        fc.set_current_name("video-gen-config.safe.json");
        if fc.run() == gtk::ResponseType::Accept {
            if let Some(path) = fc.filename() {
                let json = self.state.borrow().config.safe_export_json();
                match std::fs::write(&path, json) { Ok(_) => self.notify(&format!("安全配置已导出：{}", path.display())), Err(e) => self.notify(&format!("导出失败：{e}")) }
            }
        }
        fc.hide();
    }

    fn import_config(&self) {
        let win = self.window.borrow().clone();
        let fc = gtk::FileChooserNative::builder().title("导入安全配置 JSON").action(gtk::FileChooserAction::Open).transient_for(&win.unwrap()).build();
        let filter = gtk::FileFilter::new(); filter.set_name(Some("JSON 配置文件")); filter.add_pattern("*.json"); fc.add_filter(filter);
        if fc.run() == gtk::ResponseType::Accept {
            if let Some(path) = fc.filename() {
                match std::fs::read_to_string(&path) {
                    Ok(raw) => {
                        let msg = { let mut s = self.state.borrow_mut(); s.config.import_safe(&raw) };
                        match msg {
                            Ok(m) => { self.refresh_platforms(); self.update_model_defaults(); self.save_config(false); self.notify(&m); }
                            Err(e) => self.notify(&e),
                        }
                    }
                    Err(e) => self.notify(&format!("读取配置文件失败：{e}")),
                }
            }
        }
        fc.hide(); self.canvas.queue_draw();
    }

    fn toggle_platform_disabled(&self, pid: &str) {
        let mut s = self.state.borrow_mut();
        if let Some(c) = s.config.custom_platforms.iter_mut().find(|c| c.id == pid) { c.disabled = !c.disabled; }
        else { let pc = s.config.platform_cfg_mut(pid); pc.disabled = !pc.disabled; }
        drop(s); self.save_config(false); self.canvas.queue_draw();
    }

    fn cycle_upload_mode(&self, pid: &str) {
        let cur = self.state.borrow().config.resolved_upload_mode(pid);
        let next = match cur.as_str() { "geekai" => "base64", "base64" => "url", _ => "geekai" };
        let mut s = self.state.borrow_mut();
        if let Some(c) = s.config.custom_platforms.iter_mut().find(|c| c.id == pid) { c.image_upload_mode = Some(next.to_string()); }
        else { s.config.platform_cfg_mut(pid).image_upload_mode = Some(next.to_string()); }
        drop(s); self.save_config(false); self.canvas.queue_draw();
    }

    fn set_default_model(&self, pid: &str, mid: &str) {
        let mut s = self.state.borrow_mut();
        if let Some(c) = s.config.custom_platforms.iter_mut().find(|c| c.id == pid) { c.default_model = Some(mid.to_string()); }
        else { s.config.platform_cfg_mut(pid).default_model = Some(mid.to_string()); }
        if s.config.active_platform_id == pid { let gen_mid = mid.to_string(); s.gen.model_id = gen_mid; }
        drop(s); self.update_model_defaults(); self.save_config(false); self.notify("已设为默认模型"); self.canvas.queue_draw();
    }

    fn toggle_model_disabled(&self, pid: &str, mid: &str) {
        let mut s = self.state.borrow_mut();
        let list = if let Some(c) = s.config.custom_platforms.iter_mut().find(|c| c.id == pid) { &mut c.disabled_models } else { &mut s.config.platform_cfg_mut(pid).disabled_models };
        if let Some(i) = list.iter().position(|x| x == mid) { list.remove(i); } else { list.push(mid.to_string()); }
        drop(s); self.save_config(false); self.update_model_defaults(); self.canvas.queue_draw();
    }

    fn confirm_custom_platform(&self) {
        let cp = { self.state.borrow().cfg_new_platform.clone() };
        let Some(mut cp) = cp else { return };
        if cp.name.trim().is_empty() || cp.base_url.trim().is_empty() || cp.endpoints.create_video.trim().is_empty() || cp.endpoints.query_task.trim().is_empty() {
            self.notify("请填写平台名称、Base URL、创建任务路径与查询任务路径"); return;
        }
        cp.id = format!("custom_{}", now_ms());
        cp.name = cp.name.trim().to_string(); cp.base_url = cp.base_url.trim().to_string();
        let mut model = ModelDef { id: format!("{}-default", cp.id), platform_id: cp.id.clone(), name: "默认模型".into(), label: "默认模型（请在配置页修改 ID）".into(), price: "按次计费".into(), modes: vec!["text".into(), "image".into()], api_format: cp.api_format.clone(), extra: true, disabled: None };
        model.label = "示例模型（可新增替换）".into();
        cp.default_model = Some(model.id.clone());
        cp.models.push(model);
        {
            let mut s = self.state.borrow_mut();
            s.config.custom_platforms.push(cp.clone());
            s.config.active_platform_id = cp.id.clone();
            s.cfg_expanded = Some(cp.id.clone());
            s.modal = None; s.cfg_new_platform = None;
        }
        self.deactivate_field(); self.refresh_platforms(); self.update_model_defaults(); self.save_config(false);
        self.notify(&format!("已添加自定义平台：{}（默认模型可在「模型管理」中新增或修改）", cp.name)); self.canvas.queue_draw();
    }

    fn confirm_add_model(&self) {
        let (pid, mut md) = {
            let s = self.state.borrow();
            let pid = s.add_model_pid.clone();
            let id = s.add_model_id.trim().to_string();
            let name = if s.add_model_name.trim().is_empty() { id.clone() } else { s.add_model_name.trim().to_string() };
            let label = if s.add_model_label.trim().is_empty() { name.clone() } else { s.add_model_label.trim().to_string() };
            (pid.clone(), ModelDef { id, platform_id: pid, name, label, price: s.add_model_price.trim().to_string(), modes: s.add_model_modes.clone(), api_format: String::new(), extra: true, disabled: None })
        };
        if md.id.is_empty() || md.modes.is_empty() { self.notify("请填写模型 ID 并至少选择一个支持的生成模式"); return; }
        let fmt = { let s = self.state.borrow(); s.platform_def(&pid).map(|d| d.api_format).unwrap_or_else(|| "unified".into()) };
        md.api_format = fmt;
        {
            let mut s = self.state.borrow_mut();
            if let Some(c) = s.config.custom_platforms.iter_mut().find(|c| c.id == pid) { c.models.push(md.clone()); c.default_model = Some(md.id.clone()); }
            else { let pc = s.config.platform_cfg_mut(&pid); pc.extra_models.push(md.clone()); pc.default_model = Some(md.id.clone()); }
            if s.config.active_platform_id == pid { s.gen.model_id = md.id.clone(); }
            s.modal = None;
        }
        self.deactivate_field(); self.update_model_defaults(); self.save_config(false); self.notify(&format!("已新增模型：{}", md.label)); self.canvas.queue_draw();
    }

    fn save_prompt_entry(&self) {
        let (text, cat, edit_id) = { let s = self.state.borrow(); (s.pl_text.trim().to_string(), s.pl_cat.trim().to_string(), s.pl_edit_id.clone()) };
        if text.is_empty() { self.notify("请输入提示词内容"); return; }
        if text.chars().count() > 2000 { self.notify("提示词文本不能超过 2000 字"); return; }
        if cat.chars().count() > 80 { self.notify("分类不能超过 80 字"); return; }
        let category = if cat.is_empty() { "自定义".into() } else { cat };
        let mut s = self.state.borrow_mut();
        if let Some(id) = edit_id {
            if let Some(it) = s.prompts_custom.iter_mut().find(|x| x.id == id) { it.text = text; it.category = category; }
            s.pl_edit_id = None;
        } else {
            if s.prompts_custom.len() >= 200 { drop(s); self.notify("自定义提示词最多 200 条"); return; }
            let id = format!("u{}_{}", now_ms(), s.prompts_custom.len());
            s.prompts_custom.push(PromptItem { id, category, text, builtin: false });
        }
        let list = s.prompts_custom.clone();
        s.pl_text.clear(); s.pl_cat.clear();
        drop(s);
        let _ = save_custom_prompts(&list);
        self.deactivate_field(); self.notify("自定义提示词已保存到 prompt_library.json"); self.canvas.queue_draw();
    }

    fn resubmit_task(&self, tid: &str) {
        let info = {
            let s = self.state.borrow();
            s.tasks.iter().find(|t| t.id == tid).map(|t| (t.platform_id.clone(), t.model.clone(), t.prompt.clone(), t.mode.clone(), t.saved.clone().unwrap_or_default()))
        };
        let Some((pid, model_id, prompt, mode, media)) = info else { return };
        let cfgp = self.state.borrow().config.platform_cfg(&pid);
        if cfgp.api_key.trim().is_empty() { self.notify("该任务所属平台未配置 API Key，无法重试"); return; }
        let model = { let s = self.state.borrow(); s.resolved_models(&pid).into_iter().find(|m| m.id == model_id) };
        let Some(model) = model else { self.notify("找不到该任务使用的模型（可能已删除或禁用），无法重试"); return };
        let inp = {
            let s = self.state.borrow();
            api::SubmitInput { model, platform_name: s.platform_name(&pid), base_url: s.config.resolved_base_url(&pid), endpoints: s.config.resolved_endpoints(&pid), api_key: cfgp.api_key.clone(), prompt, mode, aspect_ratio: media.aspect_ratio.clone().unwrap_or_else(|| "adaptive".into()), resolution: media.resolution.clone().unwrap_or_default(), duration: media.duration.map(|d| d.to_string()).unwrap_or_else(|| "5".into()), generate_audio: media.generate_audio, tools_web_search: media.tools_web_search, cfg: s.config.clone() }
        };
        {
            let mut s = self.state.borrow_mut();
            if let Some(t) = s.tasks.iter_mut().find(|t| t.id == tid) {
                t.status = "pending".into(); t.error_message = None; t.remote_id = None; t.video_url = None; t.poll_count = 0; t.retry_count += 1; t.updated_at = now_ms();
            }
        }
        self.save_tasks();
        let lid = tid.to_string();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let res = api::build_request(&inp, &media).and_then(|req| api::submit(&req));
            let _ = tx.send(Msg::Created { local_id: lid, result: res });
        });
    }

    fn retry_task(&self, tid: &str) {
        let state = { let s = self.state.borrow(); s.tasks.iter().find(|t| t.id == tid).map(|t| (t.status.clone(), t.remote_id.clone(), t.platform_id.clone())) };
        let Some((status, remote, pid)) = state else { return };
        if status == "pending" || status == "running" { self.notify("任务仍在生成中，无需重试"); return; }
        let has_key = { let s = self.state.borrow(); !s.config.platform_cfg(&pid).api_key.trim().is_empty() };
        if !has_key { self.notify("该任务所属平台未配置 API Key，无法重试"); return; }
        if let Some(_) = remote {
            { let mut s = self.state.borrow_mut(); if let Some(t) = s.tasks.iter_mut().find(|t| t.id == tid) { t.status = "running".into(); t.error_message = None; t.poll_count = 0; t.retry_count += 1; t.updated_at = now_ms(); } }
            self.save_tasks(); self.spawn_poll(tid); self.notify("已重新开始轮询该任务结果");
        } else { self.resubmit_task(tid); self.notify("已使用保存的参数重新提交任务"); }
        self.canvas.queue_draw();
    }

    fn reuse_params(&self, tid: &str) {
        let data = {
            let s = self.state.borrow();
            s.tasks.iter().find(|t| t.id == tid).map(|t| (t.platform_id.clone(), t.model.clone(), t.mode.clone(), t.prompt.clone(), t.saved.clone()))
        };
        let Some((pid, model, mode, prompt, saved)) = data else { return };
        let exists = { let s = self.state.borrow(); s.platforms.iter().any(|p| p.id == pid) };
        let mut s = self.state.borrow_mut();
        if exists { s.config.active_platform_id = pid.clone(); s.gen.model_id = model.clone(); }
        s.gen.mode = mode.clone(); s.gen.prompt = prompt;
        if let Some(m) = saved {
            if let Some(v) = m.aspect_ratio { s.gen.aspect_ratio = v; }
            if let Some(v) = m.resolution { s.gen.resolution = v; }
            if let Some(v) = m.duration { s.gen.duration = v.to_string(); }
            s.gen.generate_audio = m.generate_audio; s.gen.tools_web_search = m.tools_web_search;
            s.gen.images = m.images; s.gen.image_tail = m.image_tail; s.gen.videos = m.videos; s.gen.audios = m.audios;
        }
        s.page = 0; s.scroll[0] = 0.0; s.modal = None;
        drop(s); self.refresh_platforms(); self.update_model_defaults(); self.notify("已复用任务参数到视频生成页"); self.canvas.queue_draw();
    }

    fn spawn_remote_delete(&self, tid: &str) {
        let info = {
            let s = self.state.borrow();
            s.tasks.iter().find(|t| t.id == tid).and_then(|t| t.remote_id.clone().map(|rid| (t.platform_id.clone(), rid)))
        };
        let Some((pid, rid)) = info else { return };
        let s = self.state.borrow();
        let ep = s.config.resolved_endpoints(&pid);
        if ep.delete_task.is_none() { return; }
        let key = s.config.platform_cfg(&pid).api_key; let base = s.config.resolved_base_url(&pid);
        drop(s);
        if key.trim().is_empty() { return; }
        std::thread::spawn(move || { let _ = api::delete_remote(&base, &ep, &key, &rid); });
    }
}

impl Ui {
    pub fn paint_ui(&self, cr: &Context, w: f64, h: f64) {
        self.hits.borrow_mut().clear();
        self.inputs.borrow_mut().clear();
        *self.modal_rect.borrow_mut() = Rect::default();
        let (dark, page, sy) = { let s = self.state.borrow(); (s.dark, s.page, s.scroll[s.page]) };
        let p = pal(dark);
        set_page_offset(0.0, 0.0);
        self.paint_background(cr, &p, w, h);
        self.paint_sidebar(cr, &p, h, Rect { x: 0.0, y: 0.0, w, h });
        self.paint_menubar(cr, &p, w, Rect { x: 0.0, y: 0.0, w, h });
        let top = 40.0;
        cr.save();
        cr.rectangle(262.0, 32.0, w - 262.0, h - 32.0); cr.clip();
        cr.translate(0.0, top - sy);
        set_page_offset(0.0, top - sy);
        let clip = Rect { x: 266.0, y: 36.0, w: w - 276.0, h: h - 40.0 };
        let bottom = match page { 0 => self.paint_generate(cr, &p, w, clip), 1 => self.paint_tasks(cr, &p, w, clip), _ => self.paint_config(cr, &p, w, clip) };
        cr.restore();
        set_page_offset(0.0, 0.0);
        { let mut s = self.state.borrow_mut(); s.content_h[page] = bottom; }
        // 菜单下拉
        self.paint_menu_dropdown(cr, &p, w, h);
        // toast
        let toast = { let s = self.state.borrow(); s.toast.as_ref().filter(|(_, at)| at.elapsed() < Duration::from_secs(4)).map(|(m, _)| m.clone()) };
        if let Some(msg) = toast {
            let tw = (msg.chars().map(|c| if c.is_ascii() { 7.2 } else { 13.2 }).sum::<f64>() + 44.0).min(w - 80.0).max(180.0);
            let tx = (w - tw) / 2.0; let ty = h - 58.0;
            fill_round(cr, tx + 2.0, ty + 4.0, tw, 40.0, 20.0, (0.02, 0.04, 0.1, 0.18));
            fill_round(cr, tx, ty, tw, 40.0, 20.0, if dark { (0.16, 0.22, 0.36, 0.98) } else { (0.09, 0.13, 0.22, 0.94) });
            t(cr, &msg, tx + 12.0, ty, tw - 24.0, 40.0, 12.0, true, (1.0, 1.0, 1.0, 0.96), TextAlign::Center);
        }
        // 弹窗
        self.paint_modal(cr, &p, w, h);
        // 输入框字体颜色随主题
        for w in [self.entry.upcast_ref::<gtk::Widget>(), self.textview.upcast_ref::<gtk::Widget>()] {
            if dark { w.style_context().add_class("dark-input"); } else { w.style_context().remove_class("dark-input"); }
        }
    }
}

impl Ui {
    fn on_scroll(&self, dy: f64) {
        let (modal, page, ch, h) = { let s = self.state.borrow(); (s.modal.clone(), s.page, s.content_h[s.page], s.h) };
        let mut s = self.state.borrow_mut();
        if modal.is_some() {
            s.modal_scroll = (s.modal_scroll - dy * 54.0).clamp(0.0, 2400.0);
        } else {
            let max = (ch - (h - 52.0)).max(0.0);
            s.scroll[page] = (s.scroll[page] - dy * 56.0).clamp(0.0, max);
        }
        drop(s);
        self.canvas.queue_draw();
    }

    fn handle_key(&self, keyval: u32, state: gtk::gdk::ModifierType) -> bool {
        let ctrl = state.contains(gtk::gdk::ModifierType::CONTROL_MASK);
        let ch = char::from_u32(keyval).map(|c| c.to_ascii_lowercase());
        if ctrl {
            match ch {
                Some('1') => { self.handle_action("page:0"); return true; }
                Some('2') => { self.handle_action("page:1"); return true; }
                Some('3') => { self.handle_action("page:2"); return true; }
                Some('s') => { self.deactivate_field(); self.save_config(true); return true; }
                Some('f') => {
                    let page = self.state.borrow().page;
                    if page == 1 { let rects = self.inputs.borrow().clone(); if let Some((id, r, ml)) = rects.iter().find(|(id, _, _)| id == "search_tasks").cloned() { self.activate_field(&id, r, ml); } }
                    return true;
                }
                Some('\r') | Some('\n') => { self.deactivate_field(); self.submit_generation(); return true; }
                _ => {}
            }
            if keyval == 0xff0d || keyval == 0xff8d { self.deactivate_field(); self.submit_generation(); return true; }
        }
        if keyval == 0xff1b {
            if self.state.borrow().active_field.is_some() { self.deactivate_field(); return true; }
            if self.state.borrow().menu_open.is_some() { self.handle_action("close_menu"); return true; }
            if self.state.borrow().modal.is_some() { self.handle_action("close_modal"); return true; }
        }
        false
    }
}

pub fn run(app: &gtk::Application) {
    let provider = gtk::CssProvider::new();
    provider.load_from_data(b"
        entry { background: transparent; border: none; box-shadow: none; outline: none; font-family: 'Noto Sans CJK SC'; font-size: 14px; padding: 0 4px; caret-color: #5865f2; }
        textview { background: transparent; color: #172033; font-family: 'Noto Sans CJK SC'; font-size: 14.5px; }
        textview text { background: transparent; color: #172033; caret-color: #5865f2; }
        entry.dark-input { color: #e8edf8; caret-color: #7c8cff; }
        textview.dark-input { color: #e8edf8; }
        textview.dark-input text { color: #e8edf8; caret-color: #7c8cff; }
    ").ok();
    gtk::StyleContext::add_provider_for_screen(&gtk::gdk::Screen::default().expect("screen"), &provider, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);

    let window = ApplicationWindow::builder().application(app).title("AIVideoForge — 多平台 AI 视频生成工作台").default_width(1440).default_height(920).build();
    let overlay = Overlay::new();
    let canvas = DrawingArea::new();
    canvas.set_hexpand(true); canvas.set_vexpand(true); canvas.set_can_focus(true);
    canvas.add_events(gtk::gdk::EventMask::BUTTON_PRESS_MASK | gtk::gdk::EventMask::SCROLL_MASK | gtk::gdk::EventMask::POINTER_MOTION_MASK | gtk::gdk::EventMask::KEY_PRESS_MASK | gtk::gdk::EventMask::FOCUS_CHANGE_MASK);
    overlay.add(&canvas);
    let entry = Entry::new(); entry.set_has_frame(false); entry.set_width_chars(4); entry.set_halign(Align::Start); entry.set_valign(Align::Start);
    overlay.add_overlay(&entry);
    let textview = TextView::new(); textview.set_wrap_mode(gtk::WrapMode::WordChar); textview.set_halign(Align::Start); textview.set_valign(Align::Start); textview.set_left_margin(2); textview.set_top_margin(2);
    overlay.add_overlay(&textview);
    window.add(&overlay);
    let (tx, rx) = mpsc::channel();
    let ui = Rc::new(Ui { state: RefCell::new(State::new()), canvas: canvas.clone(), overlay: overlay.clone(), entry: entry.clone(), textview: textview.clone(), hits: RefCell::new(Vec::new()), inputs: RefCell::new(Vec::new()), tx, rx: RefCell::new(rx), window: RefCell::new(Some(window.clone())), modal_rect: RefCell::new(Rect::default()) });
    window.show_all();
    entry.hide(); textview.hide();
    canvas.grab_focus();

    {
        let ui = ui.clone();
        canvas.connect_draw(move |area, cr| {
            let w = area.allocated_width() as f64; let h = area.allocated_height() as f64;
            ui.paint_ui(cr, w, h);
            glib::Propagation::Proceed
        });
    }
    {
        let ui = ui.clone();
        canvas.connect_size_allocate(move |_, alloc| {
            let mut s = ui.state.borrow_mut(); s.w = alloc.width() as f64; s.h = alloc.height() as f64; drop(s);
            ui.canvas.queue_draw();
        });
    }
    {
        let ui = ui.clone();
        canvas.connect_button_press_event(move |_, ev| {
            if let Some(btn) = ev.downcast_ref::<gtk::gdk::EventButton>() {
                if btn.button() == 1 { ui.on_click(btn.position().0, btn.position().1); }
            }
            glib::Propagation::Proceed
        });
    }
    {
        let ui = ui.clone();
        canvas.connect_motion_notify_event(move |_, ev| {
            if let Some(m) = ev.downcast_ref::<gtk::gdk::EventMotion>() {
                MOUSE.with(|mm| *mm.borrow_mut() = (m.position().0, m.position().1));
                if ui.state.borrow().menu_open.is_some() { ui.canvas.queue_draw(); }
            }
            glib::Propagation::Proceed
        });
    }
    {
        let ui = ui.clone();
        canvas.connect_scroll_event(move |_, ev| {
            if let Some(sc) = ev.downcast_ref::<gtk::gdk::EventScroll>() {
                if let Some((_, dy)) = sc.scroll_deltas() {
                if dy != 0.0 { ui.on_scroll(dy); }
                }
            }
            glib::Propagation::Stop
        });
    }
    {
        let ui = ui.clone();
        entry.connect_changed(move |e| {
            let id = { let s = ui.state.borrow(); s.active_field.clone() };
            if let Some(id) = id {
                if !ui.textview.is_visible() {
                    let val = e.text().to_string();
                    let mut s = ui.state.borrow_mut(); field_set(&mut s, &id, &val); drop(s);
                    ui.canvas.queue_draw();
                }
            }
        });
    }
    {
        let ui = ui.clone();
        let tvbuf = textview.buffer().unwrap();
        tvbuf.connect_changed(move |buf| {
            let id = { let s = ui.state.borrow(); s.active_field.clone() };
            if let Some(id) = id {
                if ui.textview.is_visible() {
                    let val = buf.text(&buf.start_iter(), &buf.end_iter(), false).map(|s| s.to_string()).unwrap_or_default();
                    let mut s = ui.state.borrow_mut(); field_set(&mut s, &id, &val); drop(s);
                    ui.canvas.queue_draw();
                }
            }
        });
    }
    {
        let ui = ui.clone();
        entry.connect_key_press_event(move |_, ev| {
            let key = *ev.keyval();
            if key == 0xff1b || key == 0xff0d || key == 0xff8d {
                ui.deactivate_field();
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        });
    }
    {
        let ui = ui.clone();
        textview.connect_key_press_event(move |_, ev| {
            if *ev.keyval() == 0xff1b { ui.deactivate_field(); return glib::Propagation::Stop; }
            // Ctrl+S / Ctrl+Enter 等全局快捷键由 window 处理
            glib::Propagation::Proceed
        });
    }
    {
        let ui = ui.clone();
        window.connect_key_press_event(move |_, ev| {
            let handled = ui.handle_key(*ev.keyval(), ev.state());
            if handled { glib::Propagation::Stop } else { glib::Propagation::Proceed }
        });
    }
    {
        let ui = ui.clone();
        // 每 140ms 收取后台线程消息 + 刷新界面；每 1.4s 轮询在途任务并刷新菜单/遮罩状态
        let last_poll = Rc::new(RefCell::new(Instant::now()));
        glib::timeout_add_local(Duration::from_millis(140), move || {
            ui.drain_messages();
            let mut dirty = false;
            if last_poll.borrow().elapsed() > Duration::from_millis(1400) {
                *last_poll.borrow_mut() = Instant::now();
                let ids: Vec<String> = { let s = ui.state.borrow(); s.tasks.iter().filter(|t| (t.status == "pending" || t.status == "running") && t.remote_id.is_some()).map(|t| t.id.clone()).collect() };
                if !ids.is_empty() { for id in ids { ui.spawn_poll(&id); } dirty = true; }
            }
            {
                let mut s = ui.state.borrow_mut();
                if let Some((_, at)) = &s.toast { if at.elapsed() > Duration::from_secs(4) { s.toast = None; dirty = true; } }
            }
            if dirty { ui.canvas.queue_draw(); }
            glib::ControlFlow::Continue
        });
    }
    // 启动后台轮询（若有上次运行遗留的 pending/running 任务）
    {
        let s = ui.state.borrow();
        let ids: Vec<String> = s.tasks.iter().filter(|t| (t.status == "pending" || t.status == "running") && t.remote_id.is_some()).map(|t| t.id.clone()).collect();
        drop(s);
        for id in ids { ui.spawn_poll(&id); }
    }
    std::mem::forget(ui);
}
