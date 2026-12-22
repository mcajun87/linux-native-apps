//! MacangApp：应用状态、后台事件循环、顶栏/底栏、弹窗与页面路由。
use crate::api::{self, Client};
use crate::store::{Store, APP_VER};
use crate::theme::{self, Palette};
use crate::ui;
use crate::views;
use eframe::egui::{self, Align2, Color32, Frame, Margin, Rounding, Sense, Stroke};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::{Duration, Instant};

pub const VER_MANIFEST: &str = "https://raw.githubusercontent.com/A-9420/zh-github/main/version.json";
pub const ONLINE_PAGE: &str = "https://ncnw182or9ml.doubao.link/app/app_17m3b7tx2p8";

#[derive(Clone, PartialEq, Eq, Debug, Hash)]
pub enum View {
    Home,
    Cloud,
    Hot,
    Store,
    StoreApp { full: String },
    Me,
    RepoList(String),
    Repo { full: String, tab: String },
    Blob { full: String, path: String, git_ref: String, new_file: bool },
    Commit { full: String, sha: String },
    Issue { full: String, num: u64 },
    Pull { full: String, num: u64 },
    Search,
    User { login: String },
    Gists,
    Notifications,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Modal {
    None,
    Login,
    Endpoint,
    NewRepo,
    NewIssue(String),
    NewPull(String),
    Revoke,
    TokenCheck,
    About,
    Storage,
    Diag,
    Update,
    Command,
}

#[derive(Default)]
pub struct Form {
    pub token: String,
    pub repo_name: String,
    pub repo_desc: String,
    pub repo_private: bool,
    pub title: String,
    pub body: String,
    pub head: String,
    pub base: String,
    pub api: String,
    pub upload: String,
    pub timeout: String,
    pub comment: String,
}

#[derive(Clone)]
pub struct EditState {
    pub path: String,
    pub sha: String,
    pub content: String,
    pub message: String,
    pub new: bool,
    pub original: String,
}

pub enum Ev {
    Api { tag: String, res: Result<Value, String> },
    Act { tag: String, ok: String, inv: Vec<String>, res: Result<Value, String>, next: Option<View>, clear_edit: bool, close_modal: bool },
    Login { res: Result<(String, String), String>, token: String },
    Update { res: Result<Value, String> },
    Toast { msg: String, ok: bool },
}

pub fn detect_system_dark() -> bool {
    if let Some(v) = std::env::var_os("MACANG_THEME") {
        let v = v.to_string_lossy().to_lowercase();
        if v == "dark" {
            return true;
        }
        if v == "light" {
            return false;
        }
    }
    if cfg!(target_os = "linux") {
        if let Ok(o) = std::process::Command::new("gsettings").args(["get", "org.gnome.desktop.interface", "color-scheme"]).output() {
            if String::from_utf8_lossy(&o.stdout).contains("prefer-dark") {
                return true;
            }
        }
        if let Ok(v) = std::env::var("GTK_THEME") {
            if v.to_lowercase().contains("dark") {
                return true;
            }
        }
    }
    false
}

pub fn open_url(url: &str) {
    #[cfg(target_os = "windows")]
    {
        let _ = std::process::Command::new("cmd").args(["/C", "start", "", url]).spawn();
    }
    #[cfg(target_os = "linux")]
    {
        let _ = std::process::Command::new("xdg-open").arg(url).spawn();
    }
    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    {
        let _ = url;
    }
}

pub struct App {
    pub store: Store,
    pub pal: Palette,
    pub applied_key: Option<String>,
    pub sys_dark: bool,
    pub view: View,
    pub hist: Vec<View>,
    pub resp: HashMap<String, Result<Value, String>>,
    pub pending: HashSet<String>,
    pub tx: Sender<Ev>,
    pub rx: Receiver<Ev>,
    pub toast: Option<(String, Instant, bool)>,
    pub modal: Modal,
    pub form: Form,
    pub search_open: bool,
    pub search_q: String,
    pub focus_search: bool,
    pub home_filter: String,
    pub home_sort: String,
    pub hot_kind: usize,
    pub code_sub: HashMap<String, String>,
    pub branch_sel: HashMap<String, String>,
    pub issue_state: String,
    pub pull_state: String,
    pub editing: Option<EditState>,
    pub search_kind: String,
    pub search_q2: String,
    pub submitted: Option<(String, String)>,
    pub gist_open: HashMap<String, bool>,
    pub img_tex: HashMap<String, egui::TextureHandle>,
    pub md_raw: HashSet<String>,
    pub cmd_q: String,
    pub update_info: Option<Result<Value, String>>,
    pub star_pending: HashSet<String>,
    pub home_updated: Option<Instant>,
    pub store_kind: usize,
    pub store_q: String,
    pub store_submitted: String,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::setup_fonts(&cc.egui_ctx);
        let store = Store::load();
        let (tx, rx) = channel();
        let sys_dark = detect_system_dark();
        let s = &store.s;
        let dark = match s.theme.as_str() {
            "dark" => true,
            "light" => false,
            _ => sys_dark,
        };
        let pal = theme::palette(dark, &s.accent);
        Self {
            store,
            pal,
            applied_key: None,
            sys_dark,
            view: View::Home,
            hist: Vec::new(),
            resp: HashMap::new(),
            pending: HashSet::new(),
            tx,
            rx,
            toast: None,
            modal: Modal::None,
            form: Form::default(),
            search_open: false,
            search_q: String::new(),
            focus_search: false,
            home_filter: "all".into(),
            home_sort: "updated".into(),
            hot_kind: 0,
            code_sub: HashMap::new(),
            branch_sel: HashMap::new(),
            issue_state: "open".into(),
            pull_state: "open".into(),
            editing: None,
            search_kind: "repositories".into(),
            search_q2: String::new(),
            submitted: None,
            gist_open: HashMap::new(),
            img_tex: HashMap::new(),
            md_raw: HashSet::new(),
            cmd_q: String::new(),
            update_info: None,
            star_pending: HashSet::new(),
            home_updated: None,
            store_kind: 0,
            store_q: String::new(),
            store_submitted: String::new(),
        }
    }

    // ---------------- 基础工具 ----------------
    pub fn client(&self) -> Client {
        let s = &self.store.s;
        Client { api: s.api_base(), upload: s.upload_base(), token: s.token().to_string(), timeout: s.timeout }
    }
    pub fn token(&self) -> String {
        self.store.s.token().to_string()
    }
    pub fn logged(&self) -> bool {
        !self.store.s.token().is_empty()
    }
    pub fn toast_ok(&mut self, m: impl Into<String>) {
        self.toast = Some((m.into(), Instant::now(), false));
    }
    pub fn store_spec(&self) -> (String, String, String) {
        let q = self.store_q.trim();
        if !q.is_empty() {
            return (format!("{q} in:name,description,readme"), "stars".into(), format!("搜索：{q}"));
        }
        match self.store_kind {
            1 => ("topic:desktop-app pushed:>2025-06-01 archived:false".into(), "updated".into(), "最近更新".into()),
            2 => ("topic:android-app stars:>100 archived:false".into(), "stars".into(), "安卓应用".into()),
            3 => ("topic:windows-app stars:>100 archived:false".into(), "stars".into(), "Windows 软件".into()),
            4 => ("topic:linux-app stars:>100 archived:false".into(), "stars".into(), "Linux 软件".into()),
            5 => ("topic:ios-app stars:>100 archived:false".into(), "stars".into(), "iOS 软件".into()),
            _ => ("topic:desktop-app stars:>300 archived:false".into(), "stars".into(), "热门推荐".into()),
        }
    }

    pub fn download_asset(&mut self, url: String, name: String) {
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let res: Result<String, String> = (|| {
                if url.trim().is_empty() { return Err("没有下载地址".into()); }
                let resp = ureq::AgentBuilder::new().timeout(std::time::Duration::from_secs(600))
                    .build().get(&url).call().map_err(|e| format!("下载失败：{e}"))?;
                let mut reader = resp.into_reader();
                let mut buf = Vec::new();
                std::io::Read::read_to_end(&mut reader, &mut buf).map_err(|e| format!("读取失败：{e}"))?;
                let base = std::env::var("MACANG_DOWNLOAD_DIR").ok().map(std::path::PathBuf::from).unwrap_or_else(|| {
                    let home = std::env::var("HOME").or_else(|_| std::env::var("USERPROFILE")).unwrap_or_else(|_| ".".into());
                    std::path::PathBuf::from(home).join("Downloads")
                });
                std::fs::create_dir_all(&base).map_err(|e| format!("创建下载目录失败：{e}"))?;
                let safe: String = name.chars().map(|c| if "\\/:*?\"<>|".contains(c) { '_' } else { c }).collect();
                let path = base.join(if safe.trim().is_empty() { "download.bin".into() } else { safe });
                std::fs::write(&path, &buf).map_err(|e| format!("写入失败：{e}"))?;
                Ok(path.to_string_lossy().to_string())
            })();
            let (msg, ok) = match res {
                Ok(p) => (format!("已下载到 {p}"), true),
                Err(e) => (e, false),
            };
            let _ = tx.send(Ev::Toast { msg, ok });
        });
    }

    pub fn toast_err(&mut self, m: impl Into<String>) {
        self.toast = Some((m.into(), Instant::now(), true));
    }
    pub fn save_store(&self) {
        self.store.save();
    }
    pub fn go(&mut self, v: View) {
        if self.view != v {
            let old = std::mem::replace(&mut self.view, v);
            self.hist.push(old);
            if self.hist.len() > 60 {
                self.hist.remove(0);
            }
        }
    }
    pub fn replace_view(&mut self, v: View) {
        self.view = v;
    }
    pub fn back(&mut self) {
        if let Some(v) = self.hist.pop() {
            self.view = v;
        }
    }
    pub fn invalidate(&mut self, prefixes: &[String]) {
        for p in prefixes {
            self.resp.retain(|k, _| !k.starts_with(p.as_str()));
            self.pending.retain(|k| !k.starts_with(p.as_str()));
        }
    }
    pub fn invalidate_all(&mut self) {
        self.resp.clear();
        self.pending.clear();
        self.editing = None;
    }

    // ---------------- 网络加载 ----------------
    pub fn load(&mut self, tag: &str, path: &str) {
        if self.resp.contains_key(tag) || self.pending.contains(tag) {
            return;
        }
        self.pending.insert(tag.to_string());
        let c = self.client();
        let tag2 = tag.to_string();
        let p = path.to_string();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let res = c.get(&p);
            let _ = tx.send(Ev::Api { tag: tag2, res });
        });
    }
    pub fn reload(&mut self, prefix: &str) {
        self.resp.retain(|k, _| !k.starts_with(prefix));
        self.pending.retain(|k| !k.starts_with(prefix));
    }
    fn load_repos(&mut self) {
        let tag = "repos";
        if self.resp.contains_key(tag) || self.pending.contains(tag) {
            return;
        }
        self.pending.insert(tag.to_string());
        let c = self.client();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let res = c.all_repos();
            let _ = tx.send(Ev::Api { tag: tag.to_string(), res });
        });
    }
    fn load_star(&mut self, full: &str) {
        let tag = format!("starred:{full}");
        self.pending.insert(tag.clone());
        let c = self.client();
        let url = c.abs_url(&format!("/user/starred/{full}"));
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let res = c.raw("GET", &url, None, "application/vnd.github+json").map(|(code, _, _)| Value::Bool(code == 204));
            let _ = tx.send(Ev::Api { tag, res });
        });
    }
    fn spawn_update_check(&mut self) {
        self.update_info = None;
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let c = Client { api: String::new(), upload: String::new(), token: String::new(), timeout: 15 };
            let res = c.raw("GET", VER_MANIFEST, None, "application/json").and_then(|(code, _, text)| {
                if (200..300).contains(&code) {
                    Ok(serde_json::from_str::<Value>(&text).unwrap_or(Value::Null))
                } else {
                    Err(format!("检查更新失败（HTTP {}）", code))
                }
            });
            let _ = tx.send(Ev::Update { res });
        });
    }
    pub fn act(&mut self, method: &str, path: &str, body: Option<Value>, ok: &str, inv: &[&str]) {
        self.act_full("", method, path, body, ok, inv, None, false, false);
    }
    pub fn act_full(&mut self, tag: &str, method: &str, path: &str, body: Option<Value>, ok: &str, inv: &[&str], next: Option<View>, clear_edit: bool, close_modal: bool) {
        let c = self.client();
        let m = method.to_string();
        let p = path.to_string();
        let okm = ok.to_string();
        let invv: Vec<String> = inv.iter().map(|s| s.to_string()).collect();
        let tx = self.tx.clone();
        let tag2 = tag.to_string();
        std::thread::spawn(move || {
            let res = c.json(&m, &p, body.as_ref());
            let _ = tx.send(Ev::Act { tag: tag2, ok: okm, inv: invv, res, next, clear_edit, close_modal });
        });
    }

    pub fn branch_of(&self, full: &str, def: &str) -> String {
        self.branch_sel.get(full).cloned().unwrap_or_else(|| if def.is_empty() { "main".into() } else { def.to_string() })
    }

    // ---------------- 事件处理 ----------------
    fn poll_events(&mut self) {
        while let Ok(ev) = self.rx.try_recv() {
            match ev {
                Ev::Api { tag, res } => {
                    self.pending.remove(&tag);
                    if tag == "repos" && res.is_ok() {
                        self.home_updated = Some(Instant::now());
                    }
                    self.resp.insert(tag, res);
                }
                Ev::Act { tag, ok, inv, res, next, clear_edit, close_modal } => {
                    match res {
                        Ok(_) => {
                            self.toast_ok(ok);
                            let prefixes: Vec<String> = inv.clone();
                            self.invalidate(&prefixes);
                            if !tag.is_empty() {
                                self.star_pending.remove(&tag);
                            }
                            if clear_edit {
                                self.editing = None;
                            }
                            if tag == "comment" {
                                self.form.comment.clear();
                            }
                            if close_modal {
                                self.modal = Modal::None;
                                self.form.title.clear();
                                self.form.body.clear();
                                self.form.repo_name.clear();
                                self.form.repo_desc.clear();
                                self.form.repo_private = false;
                            }
                            if let Some(v) = next {
                                self.go(v);
                            }
                        }
                        Err(e) => {
                            if !tag.is_empty() {
                                self.star_pending.remove(&tag);
                            }
                            self.toast_err(e);
                        }
                    }
                }
                Ev::Login { res, token } => match res {
                    Ok((login, scopes)) => {
                        self.store.s.add_account(&login, &token);
                        self.store.s.scopes = scopes;
                        self.store.save();
                        self.form.token.clear();
                        self.modal = Modal::None;
                        self.invalidate_all();
                        self.toast_ok(format!("已连接 @{}", login));
                        self.go(View::Cloud);
                    }
                    Err(e) => self.toast_err(e),
                },
                Ev::Update { res } => {
                    self.update_info = Some(res);
                }
                Ev::Toast { msg, ok } => {
                    if ok { self.toast_ok(msg); } else { self.toast_err(msg); }
                }
            }
        }
        if let Some((_, t, _)) = &self.toast {
            if t.elapsed() > Duration::from_millis(3600) {
                self.toast = None;
            }
        }
    }

    fn ensure_loaded(&mut self) {
        let token = self.logged();
        match self.view.clone() {
            View::Home if token => {
                self.load_repos();
            }
            View::Cloud if token => {
                self.load("user", "/user");
                self.load("rate", "/rate_limit");
                let login = self.store.s.user().to_string();
                if !login.is_empty() {
                    self.load(&format!("events:{login}"), &format!("/users/{login}/events/public?per_page=100"));
                }
                self.load("notifs_unread", "/notifications?per_page=50&all=false");
            }
            View::Hot if token => {
                let (tag, path) = match self.hot_kind {
                    1 => ("hot:starred", "/user/starred?per_page=100&sort=created"),
                    2 => ("hot:mine", "/user/repos?per_page=100&sort=pushed&affiliation=owner"),
                    _ => ("hot:all", "/search/repositories?q=stars%3A%3E3000&sort=stars&order=desc&per_page=100"),
                };
                self.load(tag, path);
            }
            View::Store => {
                let (q, sort, _) = self.store_spec();
                let tag = format!("store:{}:{}", self.store_kind, self.store_submitted);
                let path = format!("/search/repositories?q={}&sort={}&order=desc&per_page=30", api::enc_query(&q), api::enc_query(&sort));
                self.load(&tag, &path);
            }
            View::StoreApp { full } => {
                self.load(&format!("repo:{full}"), &format!("/repos/{full}"));
                self.load(&format!("releases:{full}"), &format!("/repos/{full}/releases?per_page=10"));
            }
            View::RepoList(kind) if token => {
                if kind == "mine" {
                    self.load_repos();
                } else {
                    self.load("starred_repos", "/user/starred?per_page=100&sort=created");
                }
            }
            View::Repo { full, tab } => {
                let rtag = format!("repo:{full}");
                self.load(&rtag, &format!("/repos/{full}"));
                if let Some(Ok(repo)) = self.resp.get(&rtag).cloned() {
                    let def = api::s(&repo, "default_branch");
                    let r = self.branch_of(&full, &def);
                    self.load(&format!("branches:{full}"), &format!("/repos/{full}/branches?per_page=100"));
                    match tab.as_str() {
                        "code" => {
                            let dir = self.code_sub.get(&full).cloned().unwrap_or_default();
                            let dir_q = if dir.is_empty() { String::new() } else { format!("/{}", api::enc_path(&dir)) };
                            self.load(&format!("contents:{full}:{r}:{dir}"), &format!("/repos/{full}/contents{}?ref={}", dir_q, api::enc_query(&r)));
                            self.load(&format!("commits:{full}:{r}"), &format!("/repos/{full}/commits?sha={}&per_page=30", api::enc_query(&r)));
                            if dir.is_empty() {
                                self.load(&format!("readme:{full}:{r}"), &format!("/repos/{full}/readme?ref={}", api::enc_query(&r)));
                            }
                            let tk = format!("starred:{full}");
                            if token && !self.resp.contains_key(&tk) && !self.pending.contains(&tk) {
                                self.load_star(&full);
                            }
                        }
                        "commits" => {
                            self.load(&format!("commits:{full}:{r}"), &format!("/repos/{full}/commits?sha={}&per_page=30", api::enc_query(&r)));
                        }
                        "issues" => {
                            let st = self.issue_state.clone();
                            self.load(&format!("issues:{full}:{st}"), &format!("/repos/{full}/issues?state={}&per_page=30", st));
                        }
                        "pulls" => {
                            let st = self.pull_state.clone();
                            self.load(&format!("pulls:{full}:{st}"), &format!("/repos/{full}/pulls?state={}&per_page=30", st));
                        }
                        "releases" => {
                            self.load(&format!("releases:{full}"), &format!("/repos/{full}/releases?per_page=20"));
                        }
                        "actions" => {
                            self.load(&format!("runs:{full}"), &format!("/repos/{full}/actions/runs?per_page=20"));
                        }
                        _ => {}
                    }
                }
            }
            View::Blob { full, path, git_ref, new_file } => {
                if !new_file {
                    self.load(&format!("blob:{full}:{git_ref}:{path}"), &format!("/repos/{}/contents/{}?ref={}", full, api::enc_path(&path), api::enc_query(&git_ref)));
                }
            }
            View::Commit { full, sha } => {
                self.load(&format!("commit:{full}:{sha}"), &format!("/repos/{full}/commits/{sha}"));
            }
            View::Issue { full, num } => {
                self.load(&format!("issue:{full}:{num}"), &format!("/repos/{full}/issues/{num}"));
                self.load(&format!("issue_comments:{full}:{num}"), &format!("/repos/{full}/issues/{num}/comments?per_page=100"));
            }
            View::Pull { full, num } => {
                self.load(&format!("pull:{full}:{num}"), &format!("/repos/{full}/pulls/{num}"));
                self.load(&format!("pull_files:{full}:{num}"), &format!("/repos/{full}/pulls/{num}/files?per_page=100"));
            }
            View::Search => {
                if let Some((kind, q)) = self.submitted.clone() {
                    let tag = format!("search:{kind}:{q}");
                    let path = match kind.as_str() {
                        "users" => format!("/search/users?q={}&per_page=30", api::enc_query(&q)),
                        "issues" => format!("/search/issues?q={}&per_page=30", api::enc_query(&q)),
                        "code" => format!("/search/code?q={}&per_page=30", api::enc_query(&q)),
                        _ => format!("/search/repositories?q={}&per_page=30", api::enc_query(&q)),
                    };
                    self.load(&tag, &path);
                }
            }
            View::User { login } => {
                self.load(&format!("user:{login}"), &format!("/users/{login}"));
                self.load(&format!("userrepos:{login}"), &format!("/users/{login}/repos?per_page=30&sort=updated"));
            }
            View::Gists => {
                self.load("gists", "/gists?per_page=30");
            }
            View::Notifications => {
                self.load("notifs", "/notifications?all=true&per_page=50");
            }
            _ => {}
        }
        let open_ids: Vec<String> = self.gist_open.iter().filter(|(_, v)| **v).map(|(k, _)| k.clone()).collect();
        for id in open_ids {
            self.load(&format!("gist:{id}"), &format!("/gists/{id}"));
        }
    }

    fn refresh_view(&mut self) {
        let prefixes: Vec<String> = match &self.view {
            View::Home => vec!["repos".into()],
            View::Cloud => vec!["user".into(), "rate".into(), "events:".into(), "notifs_unread".into()],
            View::Hot => vec!["hot:".into()],
            View::Store => vec!["store:".into()],
            View::StoreApp { full } => vec![format!("repo:{full}"), format!("releases:{full}")],
            View::RepoList(k) => vec![if k == "mine" { "repos".into() } else { "starred_repos".into() }],
            View::Repo { full, .. } => vec![format!("repo:{full}"), format!("contents:{full}:"), format!("commits:{full}:"), format!("readme:{full}:"), format!("branches:{full}"), format!("issues:{full}:"), format!("pulls:{full}:"), format!("releases:{full}"), format!("runs:{full}"), format!("starred:{full}")],
            View::Blob { full, .. } => vec![format!("blob:{full}:")],
            View::Issue { full, num } => vec![format!("issue:{full}:{num}"), format!("issue_comments:{full}:{num}")],
            View::Pull { full, num } => vec![format!("pull:{full}:{num}"), format!("pull_files:{full}:{num}")],
            View::User { login } => vec![format!("user:{login}"), format!("userrepos:{login}")],
            View::Gists => vec!["gists".into(), "gist:".into()],
            View::Notifications => vec!["notifs".into(), "notifs_unread".into()],
            _ => vec![],
        };
        self.invalidate(&prefixes);
        if matches!(self.view, View::Home) {
            self.home_updated = None;
        }
        self.toast_ok("已刷新");
    }

    // ---------------- 顶栏 / 搜索栏 / 底栏 ----------------
    fn root_of(&self) -> u8 {
        match self.view {
            View::Home => 0,
            View::Cloud => 1,
            View::Hot => 2,
            View::Store => 3,
            View::Me => 4,
            _ => 9,
        }
    }
    fn context_title(&self) -> String {
        match &self.view {
            View::Repo { full, .. } => full.clone(),
            View::Blob { path, .. } => path.rsplit('/').next().unwrap_or(path).to_string(),
            View::Commit { sha, .. } => format!("提交 {}", sha.chars().take(7).collect::<String>()),
            View::Issue { num, .. } => format!("问题 #{}", num),
            View::Pull { num, .. } => format!("合并请求 #{}", num),
            View::RepoList(k) if k == "mine" => "我的仓库".into(),
            View::RepoList(_) => "我 Star 的仓库".into(),
            View::User { login } => login.clone(),
            View::Store => "软件商店".into(),
            View::StoreApp { full } => full.clone(),
            View::Search => "搜索".into(),
            View::Gists => "代码片段".into(),
            View::Notifications => "通知".into(),
            _ => String::new(),
        }
    }

    fn render_logo(&self, ui: &mut egui::Ui) {
        let pal = self.pal;
        let (r, _) = ui.allocate_exact_size(egui::vec2(30.0, 30.0), Sense::hover());
        ui.painter().rect_filled(r, Rounding::same(8.0), pal.purple);
        let mid = r.left() + r.width() * 0.5;
        let left = egui::Rect::from_min_max(r.min, egui::pos2(mid + 1.0, r.max.y));
        let right = egui::Rect::from_min_max(egui::pos2(mid, r.min.y), r.max);
        ui.painter().rect_filled(left, Rounding::same(8.0), pal.accent);
        ui.painter().rect_filled(right, Rounding::same(8.0), pal.purple);
        ui.painter().text(r.center(), Align2::CENTER_CENTER, "码", egui::FontId::new(15.0, theme::bold_family()), Color32::WHITE);
    }

    fn nav_click(&self, ui: &mut egui::Ui, label: &str, active: bool) -> bool {
        let pal = self.pal;
        let fill = if active { pal.accent } else { Color32::TRANSPARENT };
        let resp = Frame::none().fill(fill).rounding(Rounding::same(20.0)).inner_margin(Margin::symmetric(16.0, 8.0)).show(ui, |ui| {
            ui.label(theme::txt(label, 14.0, if active { Color32::WHITE } else { pal.fg_muted }, active));
        }).response;
        let inter = ui.interact(resp.rect, ui.make_persistent_id(("nav", label)), Sense::click());
        if inter.hovered() && !active {
            ui.painter().rect_stroke(resp.rect, Rounding::same(20.0), Stroke::new(1.0, pal.border_soft));
        }
        inter.clicked()
    }

    fn render_top(&mut self, ctx: &egui::Context) {
        let pal = self.pal;
        let frame = Frame::none().fill(pal.canvas).inner_margin(Margin { left: 16.0, right: 16.0, top: 12.0, bottom: 10.0 });
        egui::TopBottomPanel::top("topbar").frame(frame).show(ctx, |ui| {
            let full = ui.available_width();
            let w = full.min(1180.0);
            let pad = ((full - w) * 0.5).max(0.0);
            ui.horizontal(|ui| {
                ui.add_space(pad);
                ui.set_height(34.0);
                // 返回
                if !self.hist.is_empty() {
                    let back = ui.add(egui::Label::new(theme::txt("‹", 25.0, pal.fg, true)).sense(Sense::click()));
                    if back.clicked() {
                        self.back();
                    }
                    back.on_hover_text("返回上一页（Esc）");
                }
                self.render_logo(ui);
                let root = self.root_of();
                if root != 9 {
                    let l = ui.add(egui::Label::new(theme::txt("码仓", 17.5, pal.fg, true)).sense(Sense::click()));
                    if l.clicked() {
                        self.go(View::Home);
                    }
                } else {
                    ui.label(theme::txt(self.context_title(), 15.5, pal.fg, true));
                }
                ui.add_space(18.0);
                if full >= 820.0 {
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        if self.nav_click(ui, "仓库", root == 0) {
                            self.go(View::Home);
                        }
                        if self.nav_click(ui, "云端", root == 1) {
                            self.go(View::Cloud);
                        }
                        if self.nav_click(ui, "热门", root == 2) {
                            self.go(View::Hot);
                        }
                        if self.nav_click(ui, "商店", root == 3) {
                            self.go(View::Store);
                        }
                        if self.nav_click(ui, "我的", root == 4) {
                            self.go(View::Me);
                        }
                    });
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    // 新建
                    let plus = egui::Button::new(theme::txt("＋", 16.0, Color32::WHITE, true)).fill(pal.accent).stroke(Stroke::new(1.0, pal.accent)).rounding(Rounding::same(18.0)).min_size(egui::vec2(38.0, 34.0));
                    if ui.add(plus).on_hover_text("新建云端仓库").clicked() {
                        if self.logged() {
                            self.form.repo_name.clear();
                            self.form.repo_desc.clear();
                            self.form.repo_private = false;
                            self.modal = Modal::NewRepo;
                        } else {
                            self.modal = Modal::Login;
                        }
                    }
                    ui.add_space(2.0);
                    // 主题
                    let dark_now = pal.dark;
                    let tb = ui.add(egui::Button::new(theme::txt(if dark_now { "浅色" } else { "深色" }, 12.8, pal.fg, false)).fill(pal.bg).stroke(Stroke::new(1.0, pal.border)).rounding(Rounding::same(8.0)).min_size(egui::vec2(48.0, 30.0)));
                    if tb.on_hover_text("切换深浅色").clicked() {
                        self.store.s.theme = if dark_now { "light".into() } else { "dark".into() };
                        self.store.save();
                    }
                    // 搜索
                    let sb = ui.add(egui::Button::new(theme::txt("搜索", 12.8, pal.fg, true)).fill(if self.search_open { pal.accent_soft } else { pal.bg }).stroke(Stroke::new(1.0, pal.border)).rounding(Rounding::same(8.0)).min_size(egui::vec2(48.0, 30.0)));
                    if sb.on_hover_text("搜索仓库名称或简介（Ctrl+F）").clicked() {
                        self.search_open = !self.search_open;
                        if self.search_open {
                            self.focus_search = true;
                        }
                    }
                });
            });
            hline_pad(ui, &pal);
        });
    }

    fn render_search_bar(&mut self, ctx: &egui::Context) {
        let pal = self.pal;
        let frame = Frame::none().fill(pal.canvas).inner_margin(Margin::symmetric(16.0, 8.0));
        egui::TopBottomPanel::top("searchbar").frame(frame).show(ctx, |ui| {
            let full = ui.available_width();
            let w = full.min(1180.0);
            let pad = ((full - w) * 0.5).max(0.0);
            ui.horizontal(|ui| {
                ui.add_space(pad);
                let resp = ui::text_input(ui, &pal, "topsearch", &mut self.search_q, "搜索仓库名称或简介…", w - 80.0);
                if self.focus_search {
                    resp.request_focus();
                    self.focus_search = false;
                }
                if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    self.search_open = false;
                    self.go(View::Home);
                }
                if ui::btn_sm(ui, &pal, "关闭", false).clicked() {
                    self.search_open = false;
                    self.search_q.clear();
                }
            });
        });
    }

    fn render_bottom(&mut self, ctx: &egui::Context) {
        let pal = self.pal;
        let root = self.root_of();
        let frame = Frame::none().fill(pal.canvas).inner_margin(Margin::symmetric(10.0, 8.0));
        egui::TopBottomPanel::bottom("bottomnav").frame(frame).show(ctx, |ui| {
            ui.horizontal(|ui| {
                let items = [("仓库", 0u8, View::Home), ("云端", 1, View::Cloud), ("热门", 2, View::Hot), ("商店", 3, View::Store), ("我的", 4, View::Me)];
                let w = ui.available_width() / 5.0;
                for (label, idx, v) in items {
                    let active = root == idx;
                    let b = egui::Button::new(theme::txt(label, 13.0, if active { pal.accent } else { pal.fg_muted }, active)).fill(if active { pal.accent_soft } else { Color32::TRANSPARENT }).stroke(Stroke::NONE).rounding(Rounding::same(22.0)).min_size(egui::vec2(w - 8.0, 42.0));
                    if ui.add(b).clicked() {
                        self.go(v);
                    }
                }
            });
        });
    }

    // ---------------- 弹窗 ----------------
    fn win<'a>(&self, title: &'a str) -> egui::Window<'a> {
        let pal = self.pal;
        egui::Window::new(title)
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .title_bar(false)
            .frame(Frame::none().fill(pal.bg).stroke(Stroke::new(1.0, pal.border)).rounding(Rounding::same(26.0)).inner_margin(Margin::symmetric(22.0, 18.0)))
    }

    fn render_modals(&mut self, ctx: &egui::Context) {
        let m = self.modal.clone();
        if m == Modal::None {
            return;
        }
        let pal = self.pal;
        match m {
            Modal::Login => {
                let mut close = false;
                self.win("连接 GitHub").default_width(460.0).show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(theme::txt("连接 GitHub 账号", 17.0, pal.fg, true));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.add(egui::Label::new(theme::txt("×", 18.0, pal.fg_muted, false)).sense(Sense::click())).clicked() {
                                close = true;
                            }
                        });
                    });
                    ui.add_space(4.0);
                    let logged = self.store.s.user().to_string();
                    if !logged.is_empty() {
                        ui.label(theme::txt(format!("当前已连接 @{}", logged), 13.5, pal.green, true));
                        ui.add_space(4.0);
                    }
                    ui.label(theme::txt("需要一个 GitHub 个人访问令牌（classic），全部数据只保存在本机：", 13.0, pal.fg_muted, false));
                    for (i, step) in ["打开 GitHub 网页 → Settings → Developer settings", "Personal access tokens → Tokens (classic) → Generate new token", "勾选 repo、read:user 权限后生成并复制令牌", "粘贴到下方（ghp_ 或 github_pat_ 开头）"].iter().enumerate() {
                        ui.label(theme::txt(format!("{}. {}", i + 1, step), 12.5, pal.fg_muted, false));
                    }
                    ui.add_space(6.0);
                    let resp = egui::TextEdit::singleline(&mut self.form.token).password(true).hint_text(theme::txt("粘贴访问令牌", 13.0, pal.fg_muted, false)).desired_width(f32::INFINITY).font(egui::FontId::proportional(13.5)).text_color(pal.fg).margin(Margin::symmetric(10.0, 8.0));
                    Frame::none().fill(pal.bg).stroke(Stroke::new(1.0, pal.border)).rounding(Rounding::same(8.0)).show(ui, |ui| ui.add(resp));
                    ui.add_space(8.0);
                    if !self.store.s.accounts.is_empty() {
                        ui.label(theme::txt("已保存的账号", 12.5, pal.fg_muted, true));
                        let accs = self.store.s.accounts.clone();
                        for a in accs {
                            ui.horizontal(|ui| {
                                ui.label(theme::txt(format!("@{}", a.login), 13.5, pal.fg, a.login == self.store.s.current));
                                if a.login != self.store.s.current {
                                    if ui::btn_sm(ui, &pal, "切换", false).clicked() {
                                        self.store.s.current = a.login.clone();
                                        self.store.s.scopes.clear();
                                        self.store.save();
                                        self.invalidate_all();
                                        self.toast_ok(format!("已切换到 @{}", a.login));
                                        close = true;
                                    }
                                    if ui::btn_sm(ui, &pal, "移除", false).clicked() {
                                        self.store.s.accounts.retain(|x| x.login != a.login);
                                        if self.store.s.current == a.login {
                                            self.store.s.current = self.store.s.accounts.first().map(|x| x.login.clone()).unwrap_or_default();
                                        }
                                        self.store.save();
                                        self.invalidate_all();
                                        self.toast_ok("已移除本机令牌");
                                        close = true;
                                    }
                                } else {
                                    ui::pill(ui, "当前", pal.accent, pal.accent_soft);
                                }
                            });
                        }
                        ui.add_space(4.0);
                    }
                    ui.horizontal(|ui| {
                        if ui::btn(ui, &pal, "保存并连接", true).clicked() {
                            let tk = self.form.token.trim().to_string();
                            if tk.is_empty() {
                                self.toast_err("请先粘贴访问令牌");
                            } else {
                                let mut c = self.client();
                                c.token = tk.clone();
                                let tx = self.tx.clone();
                                let tk2 = tk.clone();
                                std::thread::spawn(move || {
                                    let url = c.abs_url("/user");
                                    let res = match c.raw("GET", &url, None, "application/vnd.github+json") {
                                        Ok((code, headers, text)) => {
                                            if (200..300).contains(&code) {
                                                let v: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
                                                let login = api::s(&v, "login");
                                                let scopes = headers.iter().find(|(k, _)| k == "x-oauth-scopes").map(|(_, v)| v.clone()).unwrap_or_default();
                                                if login.is_empty() {
                                                    Err("返回内容异常：没有拿到用户名".to_string())
                                                } else {
                                                    Ok((login, scopes))
                                                }
                                            } else {
                                                Err(api::friendly(code, &text))
                                            }
                                        }
                                        Err(e) => Err(e),
                                    };
                                    let _ = tx.send(Ev::Login { res, token: tk2 });
                                });
                            }
                        }
                        if ui::btn(ui, &pal, "打开令牌页面", false).clicked() {
                            open_url("https://github.com/settings/tokens");
                        }
                        if ui::btn(ui, &pal, "取消", false).clicked() {
                            close = true;
                        }
                    });
                });
                if close {
                    self.modal = Modal::None;
                }
            }
            Modal::Endpoint => {
                let mut close = false;
                self.win("接口与网络").default_width(480.0).show(ctx, |ui| {
                    ui.label(theme::txt("接口与网络", 17.0, pal.fg, true));
                    ui.label(theme::txt("官方地址连不上时可换成反向代理或镜像（替代 api.github.com）。", 12.5, pal.fg_muted, false));
                    ui.add_space(4.0);
                    ui.label(theme::txt("API 地址", 12.5, pal.fg_muted, true));
                    ui::text_input(ui, &pal, "ep_api", &mut self.form.api, "https://api.github.com", 420.0);
                    ui.label(theme::txt("上传地址", 12.5, pal.fg_muted, true));
                    ui::text_input(ui, &pal, "ep_upload", &mut self.form.upload, "https://uploads.github.com", 420.0);
                    ui.label(theme::txt("请求超时（秒，5–120，留空恢复默认 20）", 12.5, pal.fg_muted, true));
                    ui::text_input(ui, &pal, "ep_timeout", &mut self.form.timeout, "20", 120.0);
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if ui::btn(ui, &pal, "保存", true).clicked() {
                            let api = self.form.api.trim().trim_end_matches('/').to_string();
                            let upload = self.form.upload.trim().trim_end_matches('/').to_string();
                            let t_raw = self.form.timeout.trim().to_string();
                            let timeout = if t_raw.is_empty() { 20 } else { t_raw.parse::<u64>().unwrap_or(0) };
                            if !api.is_empty() && !api.starts_with("http://") && !api.starts_with("https://") {
                                self.toast_err("API 地址需以 http:// 或 https:// 开头");
                            } else if timeout < 5 || timeout > 120 {
                                self.toast_err("超时需在 5–120 秒之间");
                            } else {
                                self.store.s.api = if api.is_empty() { "https://api.github.com".into() } else { api };
                                self.store.s.upload = if upload.is_empty() { "https://uploads.github.com".into() } else { upload };
                                self.store.s.timeout = timeout;
                                self.store.save();
                                self.invalidate_all();
                                self.toast_ok("接口设置已保存");
                                close = true;
                            }
                        }
                        if ui::btn(ui, &pal, "恢复默认", false).clicked() {
                            self.form.api = "https://api.github.com".into();
                            self.form.upload = "https://uploads.github.com".into();
                            self.form.timeout = "20".into();
                        }
                        if ui::btn(ui, &pal, "取消", false).clicked() {
                            close = true;
                        }
                    });
                });
                if close {
                    self.modal = Modal::None;
                }
            }
            Modal::NewRepo => {
                let mut close = false;
                self.win("新建云端仓库").default_width(460.0).show(ctx, |ui| {
                    ui.label(theme::txt("新建云端仓库", 17.0, pal.fg, true));
                    ui.label(theme::txt("仓库会创建在 GitHub 云端账号下。", 12.5, pal.fg_muted, false));
                    ui.add_space(4.0);
                    ui.label(theme::txt("仓库名称（必填）", 12.5, pal.fg_muted, true));
                    ui::text_input(ui, &pal, "nr_name", &mut self.form.repo_name, "例如 my-project", 420.0);
                    ui.label(theme::txt("简介（可选）", 12.5, pal.fg_muted, true));
                    ui::text_input(ui, &pal, "nr_desc", &mut self.form.repo_desc, "一句话说明这个仓库是做什么的", 420.0);
                    ui.add_space(2.0);
                    ui.checkbox(&mut self.form.repo_private, theme::txt("私有仓库（仅自己可见）", 13.0, pal.fg, false));
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if ui::btn(ui, &pal, "创建仓库", true).clicked() {
                            let name = self.form.repo_name.trim().to_string();
                            if name.is_empty() || name.contains(' ') || name.contains('/') {
                                self.toast_err("仓库名称不能为空，且不能包含空格或斜杠");
                            } else {
                                let body = json!({"name": name, "description": self.form.repo_desc.trim(), "private": self.form.repo_private});
                                self.act_full("newrepo", "POST", "/user/repos", Some(body), "仓库已创建", &["repos", "hot:mine", "userrepos:"], None, false, true);
                                close = true;
                            }
                        }
                        if ui::btn(ui, &pal, "取消", false).clicked() {
                            close = true;
                        }
                    });
                });
                if close {
                    self.modal = Modal::None;
                }
            }
            Modal::NewIssue(full) => {
                let mut close = false;
                self.win("新建 Issue").default_width(520.0).show(ctx, |ui| {
                    ui.label(theme::txt(format!("新建 Issue · {}", full), 16.5, pal.fg, true));
                    ui.label(theme::txt("标题（必填）", 12.5, pal.fg_muted, true));
                    ui::text_input(ui, &pal, "ni_title", &mut self.form.title, "一句话概括问题", 480.0);
                    ui.label(theme::txt("描述（支持 Markdown）", 12.5, pal.fg_muted, true));
                    ui::multi_input(ui, &pal, "ni_body", &mut self.form.body, "补充复现步骤、期望结果等…", 6);
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if ui::btn(ui, &pal, "提交 Issue", true).clicked() {
                            let title = self.form.title.trim().to_string();
                            if title.is_empty() {
                                self.toast_err("请填写标题");
                            } else {
                                let body = json!({"title": title, "body": self.form.body});
                                let inv = vec![format!("issues:{full}:"), format!("repo:{full}")];
                                let invs: Vec<&str> = inv.iter().map(|s| s.as_str()).collect();
                                self.act_full("newissue", "POST", &format!("/repos/{full}/issues"), Some(body), "Issue 已创建", &invs, None, false, true);
                                close = true;
                            }
                        }
                        if ui::btn(ui, &pal, "取消", false).clicked() {
                            close = true;
                        }
                    });
                });
                if close {
                    self.modal = Modal::None;
                }
            }
            Modal::NewPull(full) => {
                let mut close = false;
                self.win("新建 Pull Request").default_width(520.0).show(ctx, |ui| {
                    ui.label(theme::txt(format!("新建 Pull Request · {}", full), 16.5, pal.fg, true));
                    ui.label(theme::txt("标题（必填）", 12.5, pal.fg_muted, true));
                    ui::text_input(ui, &pal, "np_title", &mut self.form.title, "一句话说明改了什么", 480.0);
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.label(theme::txt("源分支 head（如 feature-x）", 12.5, pal.fg_muted, true));
                            ui::text_input(ui, &pal, "np_head", &mut self.form.head, "feature-x", 220.0);
                        });
                        ui.vertical(|ui| {
                            ui.label(theme::txt("目标分支 base", 12.5, pal.fg_muted, true));
                            ui::text_input(ui, &pal, "np_base", &mut self.form.base, "main", 220.0);
                        });
                    });
                    ui.label(theme::txt("描述（支持 Markdown）", 12.5, pal.fg_muted, true));
                    ui::multi_input(ui, &pal, "np_body", &mut self.form.body, "说明改动内容…", 5);
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if ui::btn(ui, &pal, "创建 Pull Request", true).clicked() {
                            let title = self.form.title.trim().to_string();
                            let head = self.form.head.trim().to_string();
                            let base = self.form.base.trim().to_string();
                            if title.is_empty() || head.is_empty() || base.is_empty() {
                                self.toast_err("标题、源分支、目标分支都要填写");
                            } else {
                                let body = json!({"title": title, "head": head, "base": base, "body": self.form.body});
                                let inv = vec![format!("pulls:{full}:")];
                                let invs: Vec<&str> = inv.iter().map(|s| s.as_str()).collect();
                                self.act_full("newpull", "POST", &format!("/repos/{full}/pulls"), Some(body), "Pull Request 已创建", &invs, None, false, true);
                                close = true;
                            }
                        }
                        if ui::btn(ui, &pal, "取消", false).clicked() {
                            close = true;
                        }
                    });
                });
                if close {
                    self.modal = Modal::None;
                }
            }
            Modal::Revoke => {
                let mut close = false;
                self.win("令牌管理 / 吊销").default_width(460.0).show(ctx, |ui| {
                    ui.label(theme::txt("令牌管理 / 吊销", 17.0, pal.fg, true));
                    let login = self.store.s.user().to_string();
                    if login.is_empty() {
                        ui.label(theme::txt("本机没有令牌，可去 GitHub 网页删除历史令牌。", 13.0, pal.fg_muted, false));
                    } else {
                        ui.label(theme::txt(format!("当前账号 @{}。吊销会尝试在 GitHub 侧作废当前令牌，之后本机也会移除它。", login), 13.0, pal.fg, false));
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            if ui::btn(ui, &pal, "在 GitHub 侧吊销并移除", true).clicked() {
                                let tk = self.token();
                                let body = json!({"credentials": [tk]});
                                let login2 = login.clone();
                                self.act_full("revoke", "POST", "/credentials/revoke", Some(body), "已在 GitHub 侧作废并移除本机令牌", &[], None, false, false);
                                self.store.s.accounts.retain(|a| a.login != login2);
                                self.store.s.current = self.store.s.accounts.first().map(|x| x.login.clone()).unwrap_or_default();
                                self.store.s.scopes.clear();
                                self.store.save();
                                self.invalidate_all();
                                close = true;
                            }
                            if ui::btn(ui, &pal, "仅从本机移除", false).clicked() {
                                let login2 = login.clone();
                                self.store.s.accounts.retain(|a| a.login != login2);
                                self.store.s.current = self.store.s.accounts.first().map(|x| x.login.clone()).unwrap_or_default();
                                self.store.s.scopes.clear();
                                self.store.save();
                                self.invalidate_all();
                                self.toast_ok("已从本机移除令牌");
                                close = true;
                            }
                            if ui::btn(ui, &pal, "打开令牌页面", false).clicked() {
                                open_url("https://github.com/settings/tokens");
                            }
                        });
                    }
                    ui.add_space(4.0);
                    if ui::btn(ui, &pal, "关闭", false).clicked() {
                        close = true;
                    }
                });
                if close {
                    self.modal = Modal::None;
                }
            }
            Modal::TokenCheck => {
                let mut close = false;
                self.win("令牌存储自检").default_width(440.0).show(ctx, |ui| {
                    ui.label(theme::txt("令牌存储自检", 17.0, pal.fg, true));
                    let has = !self.store.s.token().is_empty();
                    let path = self.store.path.display().to_string();
                    ui.label(theme::txt(format!("{} 本机配置存储", if has { "✅" } else { "▫️" }), 13.5, pal.fg, true));
                    ui.label(theme::txt(format!("令牌与设置保存在：{}（仅当前系统用户可读）", path), 12.5, pal.fg_muted, false));
                    ui.label(theme::txt(format!("{} 令牌状态", if has { "✅" } else { "▫️" }), 13.5, pal.fg, true));
                    ui.label(theme::txt(if has { "已保存令牌，可正常调用接口" } else { "还没保存令牌，私有仓库会读不到" }, 12.5, pal.fg_muted, false));
                    ui.label(theme::txt(format!("ℹ️ 权限范围：{}", if self.store.s.scopes.is_empty() { "未知（保存令牌后自动检测）".into() } else { self.store.s.scopes.clone() }), 12.5, pal.fg_muted, false));
                    ui.add_space(4.0);
                    if ui::btn(ui, &pal, "关闭", true).clicked() {
                        close = true;
                    }
                });
                if close {
                    self.modal = Modal::None;
                }
            }
            Modal::About => {
                let mut close = false;
                self.win("关于码仓").default_width(460.0).show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        self.render_logo(ui);
                        ui.label(theme::txt(format!("码仓 v{}", APP_VER), 18.0, pal.fg, true));
                    });
                    ui.add_space(4.0);
                    ui.label(theme::txt("全中文 GitHub 客户端 · 原生桌面版", 14.0, pal.fg, true));
                    ui.label(theme::txt("使用 Rust + egui 纯原生绘制界面，不内嵌浏览器、不使用 WebView，启动快、占用低。", 13.0, pal.fg_muted, false));
                    ui.add_space(4.0);
                    for line in [
                        "· 浏览器仓库、提交、问题、合并请求、发布、流水线",
                        "· 云端首页：账号概览、近 30 天活跃、我的仓库、发现与账号入口",
                        "· 全站热门 / 我的星标 / 我的仓库排行榜",
                        "· 搜索仓库、用户、问题与代码；查看用户主页与代码片段（Gist）",
                        "· 新建仓库、Issue、Pull Request；在线编辑并提交文件",
                        "· 澎湃 4 骨架 + Material You 3 / M3 Expressive 色调与圆角、思源黑体、深浅色、字号、密度、代码高亮",
                    ] {
                        ui.label(theme::txt(line, 12.8, pal.fg_muted, false));
                    }
                    ui.add_space(4.0);
                    ui.label(theme::txt("上游项目：github.com/A-9420/zh-github（MIT License）", 12.0, pal.fg_muted, false));
                    if ui::btn(ui, &pal, "知道了", true).clicked() {
                        close = true;
                    }
                });
                if close {
                    self.modal = Modal::None;
                }
            }
            Modal::Storage => {
                let mut close = false;
                self.win("存储与缓存").default_width(440.0).show(ctx, |ui| {
                    ui.label(theme::txt("存储与缓存", 17.0, pal.fg, true));
                    ui.label(theme::txt(format!("本次运行的内存缓存：{} 条接口响应", self.resp.len()), 13.0, pal.fg, false));
                    ui.label(theme::txt(format!("令牌、设置保存在：{}", self.store.path.display()), 12.0, pal.fg_muted, false));
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        if ui::btn(ui, &pal, "清理浏览缓存", true).clicked() {
                            self.invalidate_all();
                            self.toast_ok("缓存已清理");
                            close = true;
                        }
                        if ui::btn(ui, &pal, "关闭", false).clicked() {
                            close = true;
                        }
                    });
                });
                if close {
                    self.modal = Modal::None;
                }
            }
            Modal::Diag => {
                let mut close = false;
                self.win("诊断与基准").default_width(520.0).show(ctx, |ui| {
                    ui.label(theme::txt("诊断与基准", 17.0, pal.fg, true));
                    let s = &self.store.s;
                    let lines = [
                        format!("版本：码仓 v{}（原生桌面版，Rust + egui）", APP_VER),
                        format!("API 地址：{}", s.api_base()),
                        format!("上传地址：{}", s.upload_base()),
                        format!("超时：{} 秒", s.timeout),
                        format!("当前账号：{}", if s.user().is_empty() { "未连接".to_string() } else { format!("@{}", s.user()) }),
                        format!("令牌状态：{}", if s.token().is_empty() { "无".to_string() } else { "已保存".to_string() }),
                        format!("令牌权限：{}", if s.scopes.is_empty() { "未知".to_string() } else { s.scopes.clone() }),
                        format!("已保存账号数：{}", s.accounts.len()),
                        format!("内存缓存：{} 条，待完成请求 {} 个", self.resp.len(), self.pending.len()),
                        format!("最近访问：{}", if s.recent.is_empty() { "无".into() } else { s.recent.join("、") }),
                        format!("最近操作：{}", if self.history_last().is_empty() { "无".into() } else { self.history_last() }),
                    ];
                    for l in &lines {
                        ui.label(theme::txt(l, 12.8, pal.fg, false));
                    }
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if ui::btn(ui, &pal, "复制诊断信息", true).clicked() {
                            ui.ctx().copy_text(lines.join("\n"));
                            self.toast_ok("诊断信息已复制到剪贴板");
                        }
                        if ui::btn(ui, &pal, "关闭", false).clicked() {
                            close = true;
                        }
                    });
                });
                if close {
                    self.modal = Modal::None;
                }
            }
            Modal::Update => {
                let mut close = false;
                if self.update_info.is_none() {
                    self.spawn_update_check();
                }
                self.win("检查更新").default_width(440.0).show(ctx, |ui| {
                    ui.label(theme::txt("检查更新", 17.0, pal.fg, true));
                    ui.label(theme::txt(format!("当前版本：码仓 v{}（原生桌面版）", APP_VER), 13.0, pal.fg, false));
                    match &self.update_info {
                        None => {
                            ui.horizontal(|ui| {
                                ui.spinner();
                                ui.label(theme::txt("正在检查官方最新版本…", 13.0, pal.fg_muted, false));
                            });
                        }
                        Some(Err(e)) => {
                            ui.label(theme::txt(e, 13.0, pal.red, false));
                        }
                        Some(Ok(v)) => {
                            let latest = api::s(v, "version");
                            let note = api::s(v, "note");
                            if latest.is_empty() {
                                ui.label(theme::txt("官方版本信息读取成功，但没有版本号字段。", 13.0, pal.fg_muted, false));
                            } else {
                                ui.label(theme::txt(format!("官方最新版：v{}", latest), 14.0, pal.fg, true));
                                if latest == APP_VER {
                                    ui.label(theme::txt("√ 已是最新版本", 13.0, pal.green, true));
                                } else {
                                    ui.label(theme::txt("有新版本可用，可打开官方在线版或下载页。", 13.0, pal.fg_muted, false));
                                }
                                if !note.is_empty() {
                                    ui.label(theme::txt(format!("更新说明：{}", note), 12.5, pal.fg_muted, false));
                                }
                            }
                        }
                    }
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        if ui::btn(ui, &pal, "打开在线最新版", true).clicked() {
                            open_url(ONLINE_PAGE);
                        }
                        if ui::btn(ui, &pal, "关闭", false).clicked() {
                            close = true;
                        }
                    });
                });
                if close {
                    self.modal = Modal::None;
                }
            }
            Modal::Command => {
                let mut close = false;
                let login = self.store.s.user().to_string();
                egui::Window::new("快捷跳转")
                    .title_bar(false)
                    .collapsible(false)
                    .resizable(false)
                    .anchor(Align2::CENTER_TOP, [0.0, 90.0])
                    .frame(Frame::none().fill(pal.bg).stroke(Stroke::new(1.0, pal.border)).rounding(Rounding::same(14.0)).inner_margin(Margin::symmetric(16.0, 14.0)))
                    .show(ctx, |ui| {
                        ui.set_width(520.0);
                        let resp = ui::text_input(ui, &pal, "cmdq", &mut self.cmd_q, "输入功能名称，例如：通知、新建、深色…", 500.0);
                        let _ = resp;
                        ui.add_space(4.0);
                        egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
                            let q = self.cmd_q.trim().to_lowercase();
                            let mut items: Vec<(&str, String)> = vec![
                                ("仓库首页", "home".into()),
                                ("云端首页", "cloud".into()),
                                ("热门排行", "hot".into()),
                                ("我的 / 设置", "me".into()),
                                ("我的仓库", "mine".into()),
                                ("我 Star 的仓库", "stars".into()),
                                ("通知", "notifs".into()),
                                ("代码片段（Gist）", "gists".into()),
                                ("搜索仓库 / 用户 / 问题 / 代码", "search".into()),
                                ("新建云端仓库", "newrepo".into()),
                                ("我的主页", "profile".into()),
                                ("切换深浅色", "theme".into()),
                                ("接口与网络", "endpoint".into()),
                                ("外观设置", "look".into()),
                                ("检查更新", "update".into()),
                                ("关于码仓", "about".into()),
                            ];
                            if login.is_empty() && login.is_empty() {
                                items.retain(|(_, k)| k != "profile");
                            }
                            for (label, key) in items {
                                if !q.is_empty() && !label.to_lowercase().contains(&q) {
                                    continue;
                                }
                                let r = ui::click_row(ui, &pal, ("cmd", &key), |ui| {
                                    ui.horizontal(|ui| {
                                        ui.label(theme::txt(label, 13.8, pal.fg, false));
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            ui.label(theme::txt("›", 15.0, pal.fg_muted, false));
                                        });
                                    });
                                });
                                if r.clicked() {
                                    self.cmd_q.clear();
                                    close = true;
                                    match key.as_str() {
                                        "home" => self.go(View::Home),
                                        "cloud" => self.go(View::Cloud),
                                        "hot" => self.go(View::Hot),
                                        "me" => self.go(View::Me),
                                        "mine" => self.go(View::RepoList("mine".into())),
                                        "stars" => self.go(View::RepoList("stars".into())),
                                        "notifs" => self.go(View::Notifications),
                                        "gists" => self.go(View::Gists),
                                        "search" => self.go(View::Search),
                                        "newrepo" => {
                                            if self.logged() {
                                                self.form.repo_name.clear();
                                                self.form.repo_desc.clear();
                                                self.form.repo_private = false;
                                                self.modal = Modal::NewRepo;
                                            } else {
                                                self.modal = Modal::Login;
                                            }
                                        }
                                        "profile" => self.go(View::User { login: login.clone() }),
                                        "theme" => {
                                            let d = self.pal.dark;
                                            self.store.s.theme = if d { "light".into() } else { "dark".into() };
                                            self.store.save();
                                        }
                                        "endpoint" => {
                                            self.form.api = self.store.s.api.clone();
                                            self.form.upload = self.store.s.upload.clone();
                                            self.form.timeout = self.store.s.timeout.to_string();
                                            self.modal = Modal::Endpoint;
                                        }
                                        "look" => self.go(View::Me),
                                        "update" => {
                                            self.update_info = None;
                                            self.modal = Modal::Update;
                                        }
                                        "about" => self.modal = Modal::About,
                                        _ => {}
                                    }
                                    if !close {
                                        break;
                                    }
                                    break;
                                }
                            }
                        });
                        ui.add_space(2.0);
                        ui.label(theme::txt("Esc 关闭 · Ctrl+K 打开命令面板", 11.5, pal.fg_muted, false));
                    });
                if close && self.modal == Modal::Command {
                    self.modal = Modal::None;
                }
            }
            Modal::None => {}
        }
    }

    fn history_last(&self) -> String {
        self.store.s.recent.first().cloned().unwrap_or_default()
    }

    fn render_toast(&mut self, ctx: &egui::Context) {
        if let Some((msg, t, err)) = &self.toast {
            if t.elapsed() < Duration::from_millis(3600) {
                let pal = self.pal;
                let fill = if *err { pal.red } else { pal.fg };
                let fg = if *err { Color32::WHITE } else { pal.bg };
                egui::Area::new("toast".into()).anchor(Align2::CENTER_BOTTOM, [0.0, -70.0]).order(egui::Order::Foreground).interactable(false).show(ctx, |ui| {
                    Frame::none().fill(fill).rounding(Rounding::same(10.0)).inner_margin(Margin::symmetric(18.0, 10.0)).show(ui, |ui| {
                        ui.label(theme::txt(msg.clone(), 13.5, fg, true));
                    });
                });
            }
        }
    }
}

fn hline_pad(ui: &mut egui::Ui, pal: &Palette) {
    ui.add_space(5.0);
    let w = ui.available_width();
    let (r, _) = ui.allocate_exact_size(egui::vec2(w, 1.0), Sense::hover());
    ui.painter().rect_filled(r, Rounding::ZERO, pal.border_soft);
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        ctx.request_repaint_after(Duration::from_millis(220));
        self.poll_events();
        self.sys_dark = detect_system_dark();
        let s = &self.store.s;
        let dark = match s.theme.as_str() {
            "dark" => true,
            "light" => false,
            _ => self.sys_dark,
        };
        let key = format!("{}:{}:{}:{}", dark, s.accent, s.fs, s.density);
        if self.applied_key.as_deref() != Some(&key) {
            self.pal = theme::palette(dark, &s.accent);
            theme::apply_visuals(ctx, &self.pal);
            ctx.set_zoom_factor(match s.fs.as_str() {
                "s" => 0.9,
                "l" => 1.12,
                _ => 1.0,
            });
            let y = match s.density.as_str() {
                "s" => 4.0,
                "l" => 11.0,
                _ => 8.0,
            };
            ctx.style_mut(|st| st.spacing.item_spacing.y = y);
            self.applied_key = Some(key);
        }

        // 快捷键
        let (ctrl_k, ctrl_r, ctrl_f, esc, slash) = ctx.input(|i| {
            let cmd = i.modifiers.command || i.modifiers.ctrl;
            (cmd && i.key_pressed(egui::Key::K), cmd && i.key_pressed(egui::Key::R), cmd && i.key_pressed(egui::Key::F), i.key_pressed(egui::Key::Escape), i.key_pressed(egui::Key::Slash) && !cmd)
        });
        if ctrl_k {
            if self.modal == Modal::Command {
                self.modal = Modal::None;
            } else {
                self.cmd_q.clear();
                self.modal = Modal::Command;
            }
        }
        if ctrl_r && self.modal == Modal::None {
            self.refresh_view();
        }
        if ctrl_f {
            self.search_open = true;
            self.focus_search = true;
        }
        if esc {
            if self.modal != Modal::None {
                self.modal = Modal::None;
                self.editing = None;
            } else if self.search_open {
                self.search_open = false;
            } else if !self.hist.is_empty() {
                self.back();
            }
        }
        let typing = ctx.memory(|m| m.focused().is_some());
        if slash && !typing && self.modal == Modal::None && self.logged() {
            self.search_open = true;
            self.focus_search = true;
        }

        self.ensure_loaded();

        self.render_top(ctx);
        if self.search_open {
            self.render_search_bar(ctx);
        }
        let wide = ctx.screen_rect().width() >= 820.0;
        if !wide {
            self.render_bottom(ctx);
        }
        let pal = self.pal;
        egui::CentralPanel::default().frame(Frame::none().fill(pal.bg).inner_margin(Margin { left: 14.0, right: 14.0, top: 10.0, bottom: 18.0 })).show(ctx, |ui| {
            egui::ScrollArea::vertical().id_salt(("main", &self.view)).auto_shrink([false, false]).show(ui, |ui| {
                let full = ui.available_width();
                let maxw = 1120.0;
                let w = full.min(maxw);
                let pad = ((full - w) * 0.5).max(0.0);
                ui.horizontal_top(|ui| {
                    ui.add_space(pad);
                    ui.vertical(|ui| {
                        ui.set_width(w);
                        views::render(self, ui);
                        ui.add_space(26.0);
                        hline_pad(ui, &pal);
                        ui.add_space(6.0);
                        ui.vertical_centered(|ui| {
                            ui.label(theme::txt(format!("码仓 v{} · 原生桌面版（Rust + egui）· 数据来自 GitHub", APP_VER), 11.5, pal.fg_muted, false));
                        });
                    });
                });
            });
        });

        self.render_modals(ctx);
        self.render_toast(ctx);
    }
}
