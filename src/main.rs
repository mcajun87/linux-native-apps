//! OpenHands Agent Canvas 原生版 —— 纯 Rust + GTK3。
//! 依据 OpenHands/OpenHands 源码与 README 的 Agent Canvas 界面与数据模型重写：
//! 深色侧栏（New Chat / Customize / Automate / Conversations / Local）、Automations（Active/Inactive/模板）、
//! 对话、Customize（Agents / Backends / 模型设置）、持久化会话与自动化任务。
//! 不使用 Electron、WebView、Python 或网页壳。
use gtk::prelude::*;
use gtk::{Align, Box as GBox, Button, CheckButton, ComboBoxText, Dialog, Entry, Frame, Grid, Label, ListBox,
           ListBoxRow, Notebook, Orientation, PolicyType, ResponseType, ScrolledWindow, Separator, Stack,
           StackSwitcher, TextView, Window, WrapMode};
use serde::{Deserialize, Serialize};
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::rc::{Rc, Weak};
use std::sync::mpsc::{self, Sender};
use std::time::Duration;

const APP: &str = "openhands-native";
const VERSION: &str = "1.0.0";

fn home() -> PathBuf { PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| "/tmp".into())) }
fn cfg_root() -> PathBuf { std::env::var("XDG_CONFIG_HOME").ok().filter(|s| !s.is_empty()).map(PathBuf::from).unwrap_or_else(|| home().join(".config")).join(APP) }
fn data_root() -> PathBuf { std::env::var("XDG_DATA_HOME").ok().filter(|s| !s.is_empty()).map(PathBuf::from).unwrap_or_else(|| home().join(".local/share")).join(APP) }
fn cfg_path() -> PathBuf { cfg_root().join("config.json") }
fn store_path() -> PathBuf { data_root().join("store.json") }

#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
struct Cfg {
    api_base: String, api_key: String, model: String, agent: String, backend: String,
    workspace: String, display_name: String,
}
impl Default for Cfg {
    fn default() -> Self { Self {
        api_base: "https://api.deepseek.com/v1".into(), api_key: String::new(), model: "deepseek-chat".into(),
        agent: "OpenHands".into(), backend: "Local".into(), workspace: home().join("workspace").display().to_string(),
        display_name: "Developer".into(),
    } }
}
fn load_cfg() -> Cfg { fs::read_to_string(cfg_path()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default() }
fn save_cfg(c: &Cfg) { let p = cfg_path(); if let Some(d) = p.parent() { let _ = fs::create_dir_all(d); } if let Ok(j) = serde_json::to_string_pretty(c) { let _ = fs::write(p, j); } }

#[derive(Serialize, Deserialize, Clone)]
struct Msg { role: String, content: String, ts: String }
#[derive(Serialize, Deserialize, Clone)]
struct Conversation {
    id: String, title: String, agent: String, backend: String,
    created: String, updated: String, status: String, messages: Vec<Msg>,
}
#[derive(Serialize, Deserialize, Clone)]
struct Automation {
    id: String, name: String, description: String, prompt: String, schedule: String,
    repo: String, active: bool, last_run: Option<String>, created: String,
}
#[derive(Serialize, Deserialize, Clone, Default)]
struct Store { conversations: Vec<Conversation>, automations: Vec<Automation> }
impl Store {
    fn load() -> Self {
        if let Ok(s) = fs::read_to_string(store_path()) {
            if let Ok(mut st) = serde_json::from_str::<Store>(&s) {
                if st.automations.is_empty() { st.automations = default_automations(); }
                return st;
            }
        }
        Store { conversations: vec![], automations: default_automations() }
    }
    fn save(&self) { let p = store_path(); if let Some(d) = p.parent() { let _ = fs::create_dir_all(d); } if let Ok(j) = serde_json::to_string_pretty(self) { let _ = fs::write(p, j); } }
}
fn default_automations() -> Vec<Automation> {
    let now = chrono::Local::now().to_rfc3339();
    vec![
        Automation { id: "pr-triage".into(), name: "PR Triage Digest".into(),
            description: "Summarize new pull requests, label them by risk, and post a daily digest to Slack.".into(),
            prompt: "Review the new pull requests in the configured repository. Summarize each PR, label risk (low/medium/high), and produce a digest suitable for Slack.".into(),
            schedule: "Every weekday at 9:00 AM".into(), repo: "acme/backend".into(), active: true, last_run: None, created: now.clone() },
        Automation { id: "nightly-security".into(), name: "Nightly Security Pass".into(),
            description: "Scan dependencies and recent changes for security issues every night.".into(),
            prompt: "Run a security pass over the repository: inspect dependency changes and recent commits for vulnerabilities, then write findings with remediation steps.".into(),
            schedule: "Every day at 2:00 AM".into(), repo: "acme/backend".into(), active: true, last_run: None, created: now.clone() },
        Automation { id: "dependency-upgrade".into(), name: "Dependency Upgrade Bot".into(),
            description: "Keep dependencies current with grouped upgrade pull requests.".into(),
            prompt: "Check for outdated dependencies, prepare grouped upgrade changes, and summarize breaking changes.".into(),
            schedule: "Every Monday at 8:00 AM".into(), repo: "acme/frontend".into(), active: false, last_run: None, created: now.clone() },
        Automation { id: "release-notes".into(), name: "Release Notes Writer".into(),
            description: "Draft release notes from merged pull requests before each release.".into(),
            prompt: "Collect merged PRs since the last tag and draft clear release notes grouped by feature, fix, and maintenance.".into(),
            schedule: "On release branch push".into(), repo: "acme/backend".into(), active: false, last_run: None, created: now },
    ]
}
fn default_templates() -> Vec<(&'static str, &'static str, &'static str, &'static str)> {
    vec![
        ("GitHub PR review copilot", "Review pull requests, flag risky changes, and leave actionable comments.", "Every weekday at 9:00 AM", "Review open pull requests in the repository, flag risky changes, and write actionable review comments."),
        ("GitHub repository monitor", "Watch an upstream repository for releases, issues, and breaking changes.", "Every hour", "Monitor the configured GitHub repository for new releases, issues, and breaking changes. Summarize what matters."),
        ("Slack standup digest", "Collect updates from your team and post a concise standup summary.", "Every weekday at 10:00 AM", "Collect recent work updates from the workspace and produce a concise Slack standup digest."),
        ("Slack channel monitor", "Summarize important threads and mention-worthy updates in a channel.", "Every 30 minutes", "Monitor the configured Slack channel and summarize important threads and updates."),
    ]
}

fn which(name: &str) -> Option<PathBuf> {
    for d in std::env::var("PATH").unwrap_or_default().split(':') {
        if d.is_empty() { continue; }
        let p = Path::new(d).join(name);
        if p.is_file() { return Some(p); }
    }
    None
}
fn now_iso() -> String { chrono::Local::now().to_rfc3339() }
fn short_time(iso: &str) -> String {
    if let Ok(dt) = chrono::DateTime::parse_from_rfc3339(iso) {
        let d = dt.with_timezone(&chrono::Local);
        let diff = chrono::Local::now().signed_duration_since(d);
        let m = diff.num_minutes().max(0);
        if m < 1 { "just now".into() } else if m < 60 { format!("{}m ago", m) } else if m < 1440 { format!("{}h ago", m / 60) } else if m < 2880 { "yesterday".into() } else { d.format("%b %d").to_string() }
    } else { iso.to_string() }
}
fn new_id(prefix: &str) -> String { format!("{}-{}", prefix, chrono::Local::now().timestamp_millis()) }

fn apply_css() {
    let css = br#"
    window { background: #17181a; color: #e6e7e9; font-family: "Inter", "Noto Sans CJK SC", "Microsoft YaHei", sans-serif; font-size: 13px; }
    .sidebar { background: #1d1e21; border-right: 1px solid #2b2d31; }
    .brand { color: #ffffff; font-size: 20px; font-weight: 800; letter-spacing: -0.4px; }
    .brandsub { color: #8b8e96; font-size: 11px; }
    .newchat { background: #2a2c30; color: #f3f4f6; border: 1px solid #3a3d43; border-radius: 8px; padding: 9px 12px; font-weight: 600; }
    .newchat:hover { background: #33363c; }
    .nav { background: transparent; color: #c9ccd2; border: none; box-shadow: none; padding: 8px 10px; border-radius: 7px; }
    .nav:hover { background: #282a2e; }
    .navactive { background: #2d3138; color: #ffffff; font-weight: 700; }
    .sidehead { color: #8b8e96; font-size: 11px; font-weight: 700; letter-spacing: 0.4px; }
    .conv { background: transparent; color: #d6d8dc; border: none; box-shadow: none; padding: 7px 9px; border-radius: 7px; }
    .conv:hover { background: #282a2e; }
    .convactive { background: #2d3138; }
    .convtitle { color: #e9eaec; font-weight: 600; }
    .convsub { color: #8b8e96; font-size: 11px; }
    .local { color: #b9bdc4; font-size: 12px; }
    .main { background: #17181a; }
    .pagetitle { color: #f4f5f6; font-size: 24px; font-weight: 800; }
    .pagesub { color: #9a9da5; font-size: 13px; }
    .addbtn { background: #f4f5f6; color: #17181a; border: none; border-radius: 8px; padding: 8px 14px; font-weight: 700; }
    .addbtn:hover { background: #ffffff; }
    .card { background: #202226; border: 1px solid #2e3137; border-radius: 10px; padding: 14px; }
    .cardtitle { color: #f3f4f6; font-size: 15px; font-weight: 700; }
    .carddesc { color: #9a9da5; font-size: 12px; }
    .chip { background: #2a2d33; color: #b6bac2; border-radius: 6px; padding: 2px 8px; font-size: 11px; }
    .chipgreen { background: #173323; color: #67d98c; border-radius: 6px; padding: 2px 8px; font-size: 11px; }
    .chipgray { background: #2a2d33; color: #8b8e96; border-radius: 6px; padding: 2px 8px; font-size: 11px; }
    .ghost { background: transparent; color: #c9ccd2; border: 1px solid #373a41; border-radius: 7px; padding: 5px 10px; box-shadow: none; }
    .ghost:hover { background: #282b30; }
    .primary { background: #3b82f6; color: white; border: none; border-radius: 7px; padding: 6px 12px; font-weight: 700; }
    .primary:hover { background: #2f74e0; }
    .danger { background: transparent; color: #ef8b8b; border: 1px solid #593535; border-radius: 7px; padding: 5px 10px; }
    .search { background: #1e2024; color: #e6e7e9; border: 1px solid #2e3137; border-radius: 8px; padding: 7px 10px; }
    .getstarted { background: #1d1f23; border: 1px solid #2e3137; border-radius: 10px; padding: 22px; }
    .section { color: #dfe1e5; font-size: 14px; font-weight: 700; }
    .usermsg { background: #24344f; color: #eef3ff; border-radius: 10px; padding: 9px 12px; }
    .botmsg { background: #202226; color: #e6e7e9; border: 1px solid #2e3137; border-radius: 10px; padding: 9px 12px; }
    .composer { background: #1f2125; color: #f0f1f3; border: 1px solid #33363d; border-radius: 12px; padding: 10px; }
    .composer { background-color: #1f2125; color: #f0f1f3; }
    textview.composer, textview.composer text { background-color: #1f2125; color: #f0f1f3; }
    .sendbtn { background: #3b82f6; color: white; border: none; border-radius: 9px; padding: 8px 14px; font-weight: 800; }
    .sendbtn:disabled { background: #2c313a; color: #777b84; }
    .tinytag { background: #24272c; color: #9ea2aa; border-radius: 6px; padding: 3px 8px; font-size: 11px; }
    .statusdot { color: #4ade80; }
    .setting { background: #202226; border: 1px solid #2e3137; border-radius: 8px; padding: 10px; }
    entry { background: #1b1d21; color: #e6e7e9; border: 1px solid #34373e; border-radius: 6px; padding: 6px 8px; }
    textview { background: transparent; color: #e6e7e9; }
    scrolledwindow { background: transparent; }
    viewport { background: transparent; }
    dialog, window.dlg { background: #1d1f23; color: #e6e7e9; }
    dialog label, window.dlg label { color: #e6e7e9; }
    combobox button { background: #202226; color: #e6e7e9; border: 1px solid #34373e; border-radius: 6px; }
    checkbutton { color: #e6e7e9; }
    "#;
    if let Some(screen) = gtk::gdk::Screen::default() {
        let p = gtk::CssProvider::new(); let _ = p.load_from_data(css);
        gtk::StyleContext::add_provider_for_screen(&screen, &p, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
    }
}
fn lbl(text: &str, cls: &str) -> Label { let l = Label::new(Some(text)); l.set_xalign(0.0); l.style_context().add_class(cls); l }
fn btn(text: &str, cls: &str) -> Button { let b = Button::with_label(text); b.style_context().add_class(cls); b }

struct App {
    win: Window,
    cfg: RefCell<Cfg>,
    store: RefCell<Store>,
    sidebar_host: GBox,
    stack: Stack,
    chat_title: Label,
    chat_meta: Label,
    chat_box: GBox,
    input: TextView,
    send_btn: Button,
    current: RefCell<Option<String>>,
    page: RefCell<String>,
    tx: Sender<ChatResult>,
    busy: Cell<bool>,
    auto_host: GBox,
    me: RefCell<Option<Weak<App>>>,
}
enum ChatResult { Reply { conv_id: String, content: String, ok: bool } }

impl App {
    fn nav(&self, page: &str) {
        *self.page.borrow_mut() = page.to_string();
        self.refresh_sidebar();
        match page {
            "automations" => self.refresh_automations(),
            "customize" => self.show_customize(),
            "chat" => { self.stack.set_visible_child_name("chat"); }
            _ => {}
        }
    }
    fn refresh_sidebar(&self) {
        for ch in self.sidebar_host.children() { self.sidebar_host.remove(&ch); }
        let page = self.page.borrow().clone();
        let brand = GBox::new(Orientation::Vertical, 0);
        brand.pack_start(&lbl("OpenHands", "brand"), false, false, 0);
        brand.pack_start(&lbl("Agent Canvas", "brandsub"), false, false, 0);
        self.sidebar_host.pack_start(&brand, false, false, 0);

        let newbtn = btn("＋  New Chat", "newchat");
        { let a = self as *const App as usize; let _ = a; }
        let weak_win = self.win.clone();
        let _ = weak_win;
        // 通过指针不安全捕获不采用；由调用方在 build_ui 后统一绑定（见 bind_sidebar）
        newbtn.set_widget_name("new-chat");
        self.sidebar_host.pack_start(&newbtn, false, false, 0);

        for (key, title, icon) in [("customize", "Customize", "✦  Customize"), ("automations", "Automate", "▶  Automate")] {
            let b = btn(icon, "nav");
            if page == key { b.style_context().add_class("navactive"); }
            b.set_widget_name(&format!("nav-{}", key));
            self.sidebar_host.pack_start(&b, false, false, 0);
            let _ = title;
        }

        let head = GBox::new(Orientation::Horizontal, 6);
        head.pack_start(&lbl("Conversations", "sidehead"), false, false, 0);
        let sp = GBox::new(Orientation::Horizontal, 0); head.pack_end(&sp, true, true, 0);
        let cnt = self.store.borrow().conversations.len();
        head.pack_end(&lbl(&cnt.to_string(), "convsub"), false, false, 0);
        self.sidebar_host.pack_start(&head, false, false, 2);

        let scroll = ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>);
        scroll.set_policy(PolicyType::Never, PolicyType::Automatic);
        scroll.set_vexpand(true);
        let list = GBox::new(Orientation::Vertical, 3);
        let mut convs = self.store.borrow().conversations.clone();
        convs.sort_by(|a, b| b.updated.cmp(&a.updated));
        let cur = self.current.borrow().clone();
        for c in convs {
            let row = GBox::new(Orientation::Vertical, 1);
            row.style_context().add_class("conv");
            row.set_widget_name(&c.id);
            let t = Label::new(Some(if c.title.is_empty() { "New conversation" } else { &c.title }));
            t.set_xalign(0.0); t.set_ellipsize(gtk::pango::EllipsizeMode::End); t.set_max_width_chars(26); t.style_context().add_class("convtitle");
            let sub = GBox::new(Orientation::Horizontal, 4);
            sub.pack_start(&lbl("●", "statusdot"), false, false, 0);
            sub.pack_start(&lbl(&format!("{} · {} · {}", short_time(&c.updated), c.agent, c.backend), "convsub"), false, false, 0);
            row.pack_start(&t, false, false, 0); row.pack_start(&sub, false, false, 0);
            if cur.as_deref() == Some(c.id.as_str()) { row.style_context().add_class("convactive"); }
            row.set_tooltip_text(Some(&c.title));
            let row2 = row.clone();
            row.connect_realize(move |w| { w.style_context().add_class("conv"); let _ = &row2; });
            list.pack_start(&row, false, false, 0);
        }
        scroll.add(&list);
        self.sidebar_host.pack_start(&scroll, true, true, 0);

        let foot = GBox::new(Orientation::Horizontal, 6);
        foot.pack_start(&lbl("●", "statusdot"), false, false, 0);
        foot.pack_start(&lbl(&format!("{}", self.cfg.borrow().backend), "local"), false, false, 0);
        foot.pack_end(&lbl("⚙", "local"), false, false, 0);
        foot.set_widget_name("settings-foot");
        self.sidebar_host.pack_end(&foot, false, false, 4);
        if let Some(rc) = self.me.borrow().as_ref().and_then(|w| w.upgrade()) { self.bind_sidebar(&rc); }
        self.sidebar_host.show_all();
    }
    fn bind_sidebar(&self, rc: &Rc<App>) {
        let rc2 = rc.clone();
        let mut stack = vec![self.sidebar_host.clone().upcast::<gtk::Widget>()];
        while let Some(w) = stack.pop() {
            if let Ok(b) = w.clone().downcast::<Button>() {
                match b.widget_name().as_str() {
                    "new-chat" => { let a = rc2.clone(); b.connect_clicked(move |_| a.new_chat()); }
                    "nav-customize" => { let a = rc2.clone(); b.connect_clicked(move |_| a.nav("customize")); }
                    "nav-automations" => { let a = rc2.clone(); b.connect_clicked(move |_| a.nav("automations")); }
                    _ => {}
                }
            }
            if let Some(b) = w.downcast_ref::<gtk::Box>() {
                let id = b.widget_name().to_string();
                if b.style_context().has_class("conv") && !id.is_empty() {
                    let a = rc2.clone(); let id2 = id.clone();
                    b.add_events(gtk::gdk::EventMask::BUTTON_PRESS_MASK);
                    b.connect_button_press_event(move |_, ev| {
                        if ev.button() == 1 { a.open_conversation(&id2); }
                        gtk::glib::Propagation::Proceed
                    });
                } else if id == "settings-foot" {
                    let a = rc2.clone();
                    b.add_events(gtk::gdk::EventMask::BUTTON_PRESS_MASK);
                    b.connect_button_press_event(move |_, ev| {
                        if ev.button() == 1 { a.open_settings(); }
                        gtk::glib::Propagation::Proceed
                    });
                }
            }
            if let Some(c) = w.dynamic_cast_ref::<gtk::Container>() { for ch in c.children() { stack.push(ch); } }
        }
    }
    fn refresh_automations(&self) {
        let Some(rc) = self.me.borrow().as_ref().and_then(|w| w.upgrade()) else { return };
        while let Some(ch) = self.auto_host.children().last().cloned() { self.auto_host.remove(&ch); }
        let page = build_automations_page(&rc);
        self.auto_host.pack_start(&page, true, true, 0);
        self.auto_host.show_all();
        self.stack.set_visible_child_name("automations");
    }
    fn show_customize(&self) {
        self.stack.set_visible_child_name("customize");
    }
    fn new_chat(&self) {
        let id = new_id("conv");
        let now = now_iso();
        let cfg = self.cfg.borrow().clone();
        let conv = Conversation { id: id.clone(), title: "New conversation".into(), agent: cfg.agent.clone(), backend: cfg.backend.clone(), created: now.clone(), updated: now, status: "idle".into(), messages: vec![] };
        self.store.borrow_mut().conversations.push(conv);
        self.store.borrow().save();
        self.current.replace(Some(id.clone()));
        *self.page.borrow_mut() = "chat".into();
        self.refresh_sidebar();
        self.render_chat();
        self.stack.set_visible_child_name("chat");
        self.input.grab_focus();
    }
    fn open_conversation(&self, id: &str) {
        self.current.replace(Some(id.to_string()));
        *self.page.borrow_mut() = "chat".into();
        self.refresh_sidebar();
        self.render_chat();
        self.stack.set_visible_child_name("chat");
    }
    fn render_chat(&self) {
        for ch in self.chat_box.children() { self.chat_box.remove(&ch); }
        let cur = self.current.borrow().clone();
        let Some(id) = cur else { return };
        let conv = self.store.borrow().conversations.iter().find(|c| c.id == id).cloned();
        let Some(conv) = conv else { return };
        self.chat_title.set_text(if conv.title.is_empty() { "New conversation" } else { &conv.title });
        self.chat_meta.set_text(&format!("{}  ·  {}  ·  {}", conv.agent, conv.backend, short_time(&conv.updated)));
        if conv.messages.is_empty() {
            let wrap = GBox::new(Orientation::Vertical, 6); wrap.set_valign(Align::Center); wrap.set_halign(Align::Center);
            let t = lbl("What should we work on?", "pagetitle"); t.set_halign(Align::Center); wrap.pack_start(&t, false, false, 0);
            let s = lbl(&format!("{} is ready in your {} backend. Describe the task, repository, or bug to start.", conv.agent, conv.backend), "pagesub"); s.set_halign(Align::Center); s.set_line_wrap(true); s.set_max_width_chars(60); wrap.pack_start(&s, false, false, 0);
            self.chat_box.pack_start(&wrap, false, false, 40);
        }
        for m in &conv.messages {
            let row = GBox::new(Orientation::Horizontal, 0);
            let bubble = GBox::new(Orientation::Vertical, 3);
            let body = Label::new(Some(&m.content)); body.set_xalign(0.0); body.set_line_wrap(true); body.set_line_wrap_mode(gtk::pango::WrapMode::WordChar); body.set_max_width_chars(88); body.set_selectable(true);
            bubble.pack_start(&body, false, false, 0);
            let ts = lbl(&format!("{}  ·  {}", if m.role == "user" { "You" } else { "OpenHands" }, short_time(&m.ts)), "convsub"); bubble.pack_start(&ts, false, false, 0);
            bubble.style_context().add_class(if m.role == "user" { "usermsg" } else { "botmsg" });
            if m.role == "user" { row.pack_end(&bubble, false, false, 0); } else { row.pack_start(&bubble, false, false, 0); }
            self.chat_box.pack_start(&row, false, false, 4);
        }
        self.chat_box.show_all();
    }
    fn send_current(&self, rc: &Rc<App>) {
        let Some(id) = self.current.borrow().clone() else { self.new_chat(); return };
        let buf = self.input.buffer().unwrap();
        let text = buf.text(&buf.start_iter(), &buf.end_iter(), false).unwrap_or_default().trim().to_string();
        if text.is_empty() || self.busy.get() { return; }
        buf.set_text("");
        let ts = now_iso();
        {
            let mut st = self.store.borrow_mut();
            if let Some(c) = st.conversations.iter_mut().find(|c| c.id == id) {
                c.messages.push(Msg { role: "user".into(), content: text.clone(), ts: ts.clone() });
                if c.title == "New conversation" || c.title.is_empty() {
                    let t: String = text.chars().take(34).collect();
                    c.title = if text.chars().count() > 34 { format!("{}…", t) } else { t };
                }
                c.updated = ts.clone(); c.status = "running".into();
            }
            st.save();
        }
        self.refresh_sidebar();
        self.render_chat();
        self.busy.set(true);
        self.send_btn.set_sensitive(false);
        let cfg = self.cfg.borrow().clone();
        let history = self.store.borrow().conversations.iter().find(|c| c.id == id).map(|c| c.messages.clone()).unwrap_or_default();
        let tx = self.tx.clone();
        let conv_id = id.clone();
        std::thread::spawn(move || {
            let result = call_model(&cfg, &history);
            let _ = tx.send(ChatResult::Reply { conv_id, content: result.0, ok: result.1 });
        });
        let _ = rc;
    }
    fn on_reply(&self, res: ChatResult) {
        let ChatResult::Reply { conv_id, content, ok } = res;
        let ts = now_iso();
        {
            let mut st = self.store.borrow_mut();
            if let Some(c) = st.conversations.iter_mut().find(|c| c.id == conv_id) {
                c.messages.push(Msg { role: "assistant".into(), content, ts: ts.clone() });
                c.updated = ts; c.status = if ok { "idle".into() } else { "error".into() };
            }
            st.save();
        }
        self.busy.set(false);
        self.send_btn.set_sensitive(true);
        self.refresh_sidebar();
        if self.current.borrow().as_deref() == Some(conv_id.as_str()) { self.render_chat(); }
    }
    fn run_automation(&self, id: &str) {
        let Some(a) = self.store.borrow().automations.iter().find(|a| a.id == id).cloned() else { return };
        let now = now_iso();
        let conv_id = new_id("conv");
        let cfg = self.cfg.borrow().clone();
        let conv = Conversation { id: conv_id.clone(), title: format!("{} — run", a.name), agent: cfg.agent.clone(), backend: cfg.backend.clone(), created: now.clone(), updated: now.clone(), status: "running".into(), messages: vec![] };
        self.store.borrow_mut().conversations.push(conv);
        {
            let mut st = self.store.borrow_mut();
            if let Some(x) = st.automations.iter_mut().find(|x| x.id == id) { x.last_run = Some(now); }
            st.save();
        }
        self.current.replace(Some(conv_id));
        *self.page.borrow_mut() = "chat".into();
        self.refresh_sidebar();
        self.render_chat();
        self.stack.set_visible_child_name("chat");
        self.input.buffer().unwrap().set_text(&a.prompt);
        // 通过直接构造发送：把 prompt 写入并触发发送逻辑
        self.send_prompt_direct(&a.prompt);
    }
    fn send_prompt_direct(&self, prompt: &str) {
        let Some(id) = self.current.borrow().clone() else { return };
        let ts = now_iso();
        {
            let mut st = self.store.borrow_mut();
            if let Some(c) = st.conversations.iter_mut().find(|c| c.id == id) {
                c.messages.push(Msg { role: "user".into(), content: prompt.to_string(), ts: ts.clone() });
                c.updated = ts; c.status = "running".into();
            }
            st.save();
        }
        self.refresh_sidebar(); self.render_chat();
        self.busy.set(true); self.send_btn.set_sensitive(false);
        let cfg = self.cfg.borrow().clone();
        let history = self.store.borrow().conversations.iter().find(|c| c.id == id).map(|c| c.messages.clone()).unwrap_or_default();
        let tx = self.tx.clone(); let conv_id = id.clone();
        std::thread::spawn(move || { let r = call_model(&cfg, &history); let _ = tx.send(ChatResult::Reply { conv_id, content: r.0, ok: r.1 }); });
    }
    fn open_settings(self: &Rc<Self>) {
        let c = self.cfg.borrow().clone();
        let dlg = Window::new(gtk::WindowType::Toplevel);
        dlg.set_title("Settings"); dlg.set_transient_for(Some(&self.win)); dlg.set_modal(true); dlg.set_default_size(560, 520);
        dlg.style_context().add_class("dlg");
        let root = GBox::new(Orientation::Vertical, 10); root.set_margin_start(18); root.set_margin_end(18); root.set_margin_top(16); root.set_margin_bottom(16); dlg.add(&root);
        root.pack_start(&lbl("Settings", "pagetitle"), false, false, 0);
        root.pack_start(&lbl("Model & Backend · Use with any LLM and any agent backend", "pagesub"), false, false, 0);
        let grid = Grid::new(); grid.set_row_spacing(8); grid.set_column_spacing(10);
        let mut add_entry = |r: i32, k: &str, val: &str, ph: &str| -> Entry {
            let l = lbl(k, "carddesc"); let e = Entry::new(); e.set_text(val); e.set_placeholder_text(Some(ph)); e.set_width_chars(40);
            grid.attach(&l, 0, r, 1, 1); grid.attach(&e, 1, r, 1, 1); e
        };
        let e_base = add_entry(0, "API Base URL", &c.api_base, "https://api.openai.com/v1");
        let e_key = add_entry(1, "API Key", &c.api_key, "sk-... (留空则使用本地演示回复)");
        e_key.set_visibility(false);
        let e_model = add_entry(2, "Model", &c.model, "deepseek-chat / gpt-4o / claude-sonnet-4");
        let e_name = add_entry(3, "Display name", &c.display_name, "Developer");
        let e_ws = add_entry(4, "Workspace", &c.workspace, "/path/to/workspace");
        let r_agent = GBox::new(Orientation::Horizontal, 8);
        r_agent.pack_start(&lbl("Default agent", "carddesc"), false, false, 0);
        let cmb_agent = ComboBoxText::new(); for a in ["OpenHands", "Claude Code", "Codex", "Gemini", "Pi", "OpenCode"] { cmb_agent.append(Some(a), a); }
        cmb_agent.set_active_id(Some(&c.agent)); r_agent.pack_start(&cmb_agent, false, false, 0);
        grid.attach(&r_agent, 0, 5, 2, 1);
        let r_back = GBox::new(Orientation::Horizontal, 8);
        r_back.pack_start(&lbl("Backend", "carddesc"), false, false, 0);
        let cmb_back = ComboBoxText::new(); for a in ["Local", "Docker", "Remote", "Cloud"] { cmb_back.append(Some(a), a); }
        cmb_back.set_active_id(Some(&c.backend)); r_back.pack_start(&cmb_back, false, false, 0);
        let detected: Vec<String> = [("OpenHands CLI", "openhands"), ("Claude Code", "claude"), ("Codex", "codex"), ("Gemini", "gemini"), ("OpenCode", "opencode")].iter()
            .map(|(n, b)| format!("{}: {}", n, if which(b).is_some() { "已检测到" } else { "未安装" })).collect();
        r_back.pack_start(&lbl(&detected.join("   "), "convsub"), false, false, 8);
        grid.attach(&r_back, 0, 6, 2, 1);
        root.pack_start(&grid, false, false, 4);
        let btns = GBox::new(Orientation::Horizontal, 8); btns.set_halign(Align::End);
        let cancel = btn("取消", "ghost"); let save = btn("保存", "primary");
        btns.pack_start(&cancel, false, false, 0); btns.pack_start(&save, false, false, 0);
        root.pack_end(&btns, false, false, 0);
        { let d = dlg.clone(); cancel.connect_clicked(move |_| { d.close(); }); }
        let a = self.clone(); let d2 = dlg.clone();
        save.connect_clicked(move |_| {
            let mut cf = a.cfg.borrow_mut();
            cf.api_base = e_base.text().trim().to_string(); cf.api_key = e_key.text().trim().to_string();
            cf.model = e_model.text().trim().to_string(); cf.display_name = e_name.text().trim().to_string();
            cf.workspace = e_ws.text().trim().to_string();
            cf.agent = cmb_agent.active_id().map(|s| s.to_string()).unwrap_or_else(|| "OpenHands".into());
            cf.backend = cmb_back.active_id().map(|s| s.to_string()).unwrap_or_else(|| "Local".into());
            save_cfg(&cf); drop(cf);
            a.refresh_sidebar();
            if a.page.borrow().as_str() == "customize" { a.show_customize(); }
            d2.close();
        });
        dlg.show_all();
    }
}

fn call_model(cfg: &Cfg, history: &[Msg]) -> (String, bool) {
    // 无 Key 时提供本地演示回复（便于离线验证界面/会话持久化）
    if cfg.api_key.trim().is_empty() {
        let last = history.iter().rev().find(|m| m.role == "user").map(|m| m.content.clone()).unwrap_or_default();
        let mut out = format!("【本地演示模式】已收到任务：{}\n\n", last.lines().next().unwrap_or(""));
        out.push_str(&format!("Agent: {} · Backend: {} · Workspace: {}\n", cfg.agent, cfg.backend, cfg.workspace));
        out.push_str("当前未配置 API Key 或本地 Agent Server；请在 Settings 中填写 OpenAI 兼容 API（Base URL / Key / Model），即可由真实模型执行以下步骤：\n1. 读取并分析相关代码与仓库上下文\n2. 规划修改并执行必要命令\n3. 运行测试并汇总结果\n");
        return (out, true);
    }
    let url = format!("{}/chat/completions", cfg.api_base.trim_end_matches('/'));
    let mut msgs = vec![serde_json::json!({
        "role": "system",
        "content": format!("You are {}, a coding agent running in OpenHands Agent Canvas. Workspace: {}. Be concise, actionable, and show steps/results.", cfg.agent, cfg.workspace)
    })];
    for m in history.iter().rev().take(24).collect::<Vec<_>>().into_iter().rev() {
        msgs.push(serde_json::json!({"role": m.role, "content": m.content}));
    }
    let body = serde_json::json!({ "model": cfg.model, "messages": msgs, "stream": false });
    let ag: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(120)))
        .http_status_as_error(false).user_agent("openhands-native/1.0 (Linux; Rust GTK3)").build().into();
    match ag.post(&url).header("Authorization", &format!("Bearer {}", cfg.api_key.trim()))
        .header("Content-Type", "application/json").send(serde_json::to_string(&body).unwrap_or_default()) {
        Ok(mut res) => {
            let status = res.status().as_u16();
            let text = res.body_mut().read_to_string().unwrap_or_default();
            let v: serde_json::Value = serde_json::from_str(&text).unwrap_or(serde_json::Value::Null);
            if status >= 200 && status < 300 {
                if let Some(c) = v.pointer("/choices/0/message/content").and_then(|x| x.as_str()) {
                    return (c.to_string(), true);
                }
                if let Some(c) = v.get("content").and_then(|x| x.as_str()) { return (c.to_string(), true); }
                return (format!("模型返回无法解析：{}", text.chars().take(500).collect::<String>()), false);
            }
            let err = v.pointer("/error/message").and_then(|x| x.as_str()).map(|s| s.to_string()).unwrap_or_else(|| text.chars().take(400).collect());
            (format!("请求失败（HTTP {}）：{}", status, err), false)
        }
        Err(e) => (format!("请求异常：{}", e), false),
    }
}

fn build_automations_page(rc: &Rc<App>) -> GBox {
    let page = GBox::new(Orientation::Vertical, 14);
    page.set_margin_start(34); page.set_margin_end(34); page.set_margin_top(26); page.set_margin_bottom(20);
    let hr = GBox::new(Orientation::Horizontal, 8);
    let titles = GBox::new(Orientation::Vertical, 2);
    titles.pack_start(&lbl("Automations", "pagetitle"), false, false, 0);
    titles.pack_start(&lbl("Put your agents to work on a schedule or in response to events.", "pagesub"), false, false, 0);
    hr.pack_start(&titles, true, true, 0);
    let add = btn("＋  Add Automation", "addbtn");
    hr.pack_end(&add, false, false, 0);
    page.pack_start(&hr, false, false, 0);
    { let a = rc.clone(); add.connect_clicked(move |_| { open_automation_editor(&a, None); }); }
    let search = Entry::new(); search.set_placeholder_text(Some("Search automations...")); search.style_context().add_class("search");
    let srow = GBox::new(Orientation::Horizontal, 0); srow.pack_start(&search, true, true, 0);
    page.pack_start(&srow, false, false, 0);

    let scroll = ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>);
    scroll.set_policy(PolicyType::Never, PolicyType::Automatic); scroll.set_vexpand(true);
    let content = GBox::new(Orientation::Vertical, 14);
    let st = rc.store.borrow().clone();
    let active: Vec<Automation> = st.automations.iter().filter(|a| a.active).cloned().collect();
    let inactive: Vec<Automation> = st.automations.iter().filter(|a| !a.active).cloned().collect();

    let make_section = |title: &str, items: Vec<Automation>, rc2: &Rc<App>, content: &GBox| {
        let sec = GBox::new(Orientation::Vertical, 8);
        sec.pack_start(&lbl(title, "section"), false, false, 0);
        if items.is_empty() { sec.pack_start(&lbl("No automations in this section yet.", "carddesc"), false, false, 6); }
        for a in items {
            if !title.is_empty() { let _ = &a; }
            let card = GBox::new(Orientation::Horizontal, 12); card.style_context().add_class("card");
            let left = GBox::new(Orientation::Vertical, 4); left.set_hexpand(true);
            let tr = GBox::new(Orientation::Horizontal, 8);
            tr.pack_start(&lbl(&a.name, "cardtitle"), false, false, 0);
            tr.pack_start(&lbl(if a.active { "Active" } else { "Inactive" }, if a.active { "chipgreen" } else { "chipgray" }), false, false, 0);
            left.pack_start(&tr, false, false, 0);
            let d = Label::new(Some(&a.description)); d.set_xalign(0.0); d.set_line_wrap(true); d.set_max_width_chars(86); d.style_context().add_class("carddesc"); left.pack_start(&d, false, false, 0);
            let meta = GBox::new(Orientation::Horizontal, 6);
            meta.pack_start(&lbl(&format!("◷ {}", a.schedule), "chip"), false, false, 0);
            if !a.repo.is_empty() { meta.pack_start(&lbl(&format!("repo: {}", a.repo), "chip"), false, false, 0); }
            if let Some(lr) = &a.last_run { meta.pack_start(&lbl(&format!("last run {}", short_time(lr)), "chip"), false, false, 0); }
            left.pack_start(&meta, false, false, 2);
            card.pack_start(&left, true, true, 0);
            let right = GBox::new(Orientation::Horizontal, 6); right.set_valign(Align::Center);
            let run = btn("▶ Run", "primary"); let edit = btn("Edit", "ghost"); let del = btn("Delete", "danger");
            right.pack_start(&run, false, false, 0); right.pack_start(&edit, false, false, 0); right.pack_start(&del, false, false, 0);
            card.pack_end(&right, false, false, 0);
            { let a2 = rc2.clone(); let id = a.id.clone(); run.connect_clicked(move |_| a2.run_automation(&id)); }
            { let a2 = rc2.clone(); let auto2 = a.clone(); edit.connect_clicked(move |_| open_automation_editor(&a2, Some(auto2.clone()))); }
            { let a2 = rc2.clone(); let id = a.id.clone(); del.connect_clicked(move |_| {
                let dlg = Dialog::with_buttons(Some("Delete automation"), Some(&a2.win), gtk::DialogFlags::MODAL, &[("取消", ResponseType::Cancel), ("删除", ResponseType::Yes)]);
                dlg.content_area().pack_start(&Label::new(Some(&format!("确定删除自动化任务「{}」？", id))), true, true, 12);
                if dlg.run() == ResponseType::Yes {
                    a2.store.borrow_mut().automations.retain(|x| x.id != id);
                    a2.store.borrow().save();
                    drop(dlg);
                    a2.refresh_automations();
                } else { dlg.close(); }
            }); }
            sec.pack_start(&card, false, false, 0);
        }
        content.pack_start(&sec, false, false, 0);
    };
    make_section("Active", active.clone(), rc, &content);
    make_section("Inactive", inactive.clone(), rc, &content);

    let tmpl = GBox::new(Orientation::Vertical, 8);
    tmpl.pack_start(&lbl("Start from a proven workflow", "section"), false, false, 0);
    let grid = Grid::new(); grid.set_column_spacing(12); grid.set_row_spacing(12); grid.set_column_homogeneous(true);
    for (i, (tname, tdesc, tschedule, tprompt)) in default_templates().into_iter().enumerate() {
        let card = GBox::new(Orientation::Vertical, 5); card.style_context().add_class("card"); card.set_size_request(280, 118);
        card.pack_start(&lbl(tname, "cardtitle"), false, false, 0);
        let d = Label::new(Some(tdesc)); d.set_xalign(0.0); d.set_line_wrap(true); d.set_max_width_chars(42); d.style_context().add_class("carddesc"); card.pack_start(&d, true, true, 0);
        let row = GBox::new(Orientation::Horizontal, 6);
        row.pack_start(&lbl(tschedule, "chip"), false, false, 0);
        let use_b = btn("Use template →", "ghost");
        { let a = rc.clone(); let n = tname.to_string(); let p = tprompt.to_string(); let s = tschedule.to_string(); let d = tdesc.to_string();
          use_b.connect_clicked(move |_| {
              let now = now_iso();
              let auto = Automation { id: new_id("auto"), name: n.clone(), description: d.clone(), prompt: p.clone(), schedule: s.clone(), repo: String::new(), active: true, last_run: None, created: now };
              open_automation_editor(&a, Some(auto));
          }); }
        row.pack_end(&use_b, false, false, 0);
        card.pack_end(&row, false, false, 0);
        grid.attach(&card, (i % 2) as i32, (i / 2) as i32, 1, 1);
    }
    tmpl.pack_start(&grid, false, false, 0);
    content.pack_start(&tmpl, false, false, 0);
    content.pack_start(&lbl("Automations run with the configured agent and backend. Click Run to execute immediately; schedule and webhook triggers are stored with each automation.", "carddesc"), false, false, 4);

    // 搜索过滤
    let content_rc = Rc::new(RefCell::new(content));
    scroll.add(&*content_rc.borrow());
    page.pack_start(&scroll, true, true, 0);
    // 搜索直接过滤：重建时把匹配文本隐藏（简化：对每个 card 设置可见性）
    let content_rc2 = content_rc.clone();
    search.connect_changed(move |e| {
        let q = e.text().to_string().to_lowercase();
        let c = content_rc2.borrow();
        for sec in c.children() {
            if let Ok(sb) = sec.downcast::<GBox>() {
                for card in sb.children() {
                    if let Ok(cb) = card.downcast::<GBox>() {
                        if cb.style_context().has_class("card") {
                            let txt = collect_box_text(cb.upcast_ref::<gtk::Widget>()).to_lowercase();
                            cb.set_visible(q.is_empty() || txt.contains(&q));
                        }
                    }
                }
            }
        }
    });
    page
}
fn collect_box_text(w: &gtk::Widget) -> String {
    let mut out = String::new();
    if let Ok(l) = w.clone().downcast::<Label>() { out.push_str(&l.text()); out.push(' '); }
    if let Ok(c) = w.clone().downcast::<gtk::Container>() { for ch in c.children() { out.push_str(&collect_box_text(&ch)); } }
    if let Ok(c) = w.clone().downcast::<GBox>() { let _ = c; }
    out
}

fn build_customize_page(rc: &Rc<App>) -> GBox {
    let page = GBox::new(Orientation::Vertical, 14);
    page.set_margin_start(34); page.set_margin_end(34); page.set_margin_top(26); page.set_margin_bottom(20);
    page.pack_start(&lbl("Customize", "pagetitle"), false, false, 0);
    page.pack_start(&lbl("Bring your own agents, backends, and model. Use with any LLM and any ACP-compatible agent.", "pagesub"), false, false, 0);
    let scroll = ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>);
    scroll.set_policy(PolicyType::Never, PolicyType::Automatic); scroll.set_vexpand(true);
    let content = GBox::new(Orientation::Vertical, 16);
    let cfg = rc.cfg.borrow().clone();

    let sec1 = GBox::new(Orientation::Vertical, 8);
    sec1.pack_start(&lbl("Agents", "section"), false, false, 0);
    let ag_grid = Grid::new(); ag_grid.set_column_spacing(12); ag_grid.set_row_spacing(12); ag_grid.set_column_homogeneous(true);
    for (i, (name, cli, desc)) in [("OpenHands", "openhands", "The open source OpenHands coding agent (default)."), ("Claude Code", "claude", "Anthropic Claude Code CLI via ACP."), ("Codex", "codex", "OpenAI Codex coding agent via ACP."), ("Gemini", "gemini", "Google Gemini CLI agent via ACP."), ("Pi", "pi", "Pi coding agent backend."), ("OpenCode", "opencode", "OpenCode open source coding agent.")].iter().enumerate() {
        let card = GBox::new(Orientation::Vertical, 5); card.style_context().add_class("card");
        let r = GBox::new(Orientation::Horizontal, 6);
        r.pack_start(&lbl(name, "cardtitle"), false, false, 0);
        r.pack_start(&lbl(if cfg.agent == *name { "Default" } else { "" }, "chipgreen"), false, false, 0);
        r.pack_end(&lbl(if which(cli).is_some() { "已检测" } else { "未安装" }, "chipgray"), false, false, 0);
        card.pack_start(&r, false, false, 0);
        let d = Label::new(Some(desc)); d.set_xalign(0.0); d.set_line_wrap(true); d.style_context().add_class("carddesc"); card.pack_start(&d, false, false, 0);
        ag_grid.attach(&card, (i % 3) as i32, (i / 3) as i32, 1, 1);
    }
    sec1.pack_start(&ag_grid, false, false, 0);
    content.pack_start(&sec1, false, false, 0);

    let sec2 = GBox::new(Orientation::Vertical, 8);
    sec2.pack_start(&lbl("Backends", "section"), false, false, 0);
    let back_grid = Grid::new(); back_grid.set_column_spacing(12); back_grid.set_column_homogeneous(true);
    for (i, (name, desc)) in [("Local", "Run agents directly on this machine."), ("Docker", "Run agents in isolated Docker containers."), ("Remote", "Connect to a team agent server."), ("Cloud", "Use OpenHands Cloud infrastructure.")].iter().enumerate() {
        let card = GBox::new(Orientation::Vertical, 5); card.style_context().add_class("card");
        let r = GBox::new(Orientation::Horizontal, 6);
        r.pack_start(&lbl(name, "cardtitle"), false, false, 0);
        if cfg.backend == *name { r.pack_start(&lbl("● Active", "chipgreen"), false, false, 0); }
        card.pack_start(&r, false, false, 0);
        let d = Label::new(Some(desc)); d.set_xalign(0.0); d.set_line_wrap(true); d.style_context().add_class("carddesc"); card.pack_start(&d, false, false, 0);
        back_grid.attach(&card, i as i32, 0, 1, 1);
    }
    sec2.pack_start(&back_grid, false, false, 0);
    content.pack_start(&sec2, false, false, 0);

    let sec3 = GBox::new(Orientation::Vertical, 8);
    sec3.pack_start(&lbl("Model & API", "section"), false, false, 0);
    let card = GBox::new(Orientation::Vertical, 5); card.style_context().add_class("card");
    card.pack_start(&lbl("Bring your own model", "cardtitle"), false, false, 0);
    card.pack_start(&lbl(&format!("API Base URL: {}\nModel: {}\nWorkspace: {}\nAPI Key: {}", cfg.api_base, cfg.model, cfg.workspace, if cfg.api_key.is_empty() { "未配置（本地演示模式）" } else { "已配置" }), "carddesc"), false, false, 0);
    let setb = btn("⚙  Open Settings", "primary");
    { let a = rc.clone(); setb.connect_clicked(move |_| a.open_settings()); }
    card.pack_start(&setb, false, false, 4);
    sec3.pack_start(&card, false, false, 0);
    content.pack_start(&sec3, false, false, 0);
    scroll.add(&content);
    page.pack_start(&scroll, true, true, 0);
    page
}

fn open_automation_editor(rc: &Rc<App>, existing: Option<Automation>) {
    let is_new = existing.is_none();
    let base = existing.clone().unwrap_or_else(|| Automation {
        id: new_id("auto"), name: String::new(), description: String::new(), prompt: String::new(),
        schedule: "Every day at 9:00 AM".into(), repo: String::new(), active: true, last_run: None, created: now_iso(),
    });
    let dlg = Window::new(gtk::WindowType::Toplevel);
    dlg.set_title(if is_new { "Add Automation" } else { "Edit Automation" });
    dlg.set_transient_for(Some(&rc.win)); dlg.set_modal(true); dlg.set_default_size(620, 620);
    dlg.style_context().add_class("dlg");
    let root = GBox::new(Orientation::Vertical, 10); root.set_margin_start(18); root.set_margin_end(18); root.set_margin_top(16); root.set_margin_bottom(16); dlg.add(&root);
    root.pack_start(&lbl(if is_new { "Add Automation" } else { "Edit Automation" }, "pagetitle"), false, false, 0);
    let grid = Grid::new(); grid.set_row_spacing(8); grid.set_column_spacing(10);
    let mut row = 0;
    let mut add = |key: &str, val: &str, ph: &str| -> Entry { let l = lbl(key, "carddesc"); let e = Entry::new(); e.set_text(val); e.set_placeholder_text(Some(ph)); e.set_width_chars(48); grid.attach(&l, 0, row, 1, 1); grid.attach(&e, 1, row, 1, 1); row += 1; e };
    let e_name = add("Name", &base.name, "e.g. PR Triage Digest");
    let e_desc = add("Description", &base.description, "What does this automation do?");
    let e_prompt = add("Prompt", &base.prompt, "Instructions sent to the agent when this automation runs");
    let e_sched = add("Schedule", &base.schedule, "Every weekday at 9:00 AM");
    let e_repo = add("Repository", &base.repo, "owner/repo (optional)");
    let e_admin = add("Source", "Agent Canvas", "proven workflow / custom");
    e_admin.set_editable(false);
    let cb_active = CheckButton::with_label("Active (enabled)"); cb_active.set_active(base.active);
    grid.attach(&cb_active, 0, row, 2, 1);
    root.pack_start(&grid, false, false, 4);
    let note = Label::new(Some("Run Now: 创建一个会话并立即发送 Prompt。Schedule 与 Webhook 触发条件保存在任务配置中。"));
    note.set_xalign(0.0); note.set_line_wrap(true); note.style_context().add_class("carddesc"); root.pack_start(&note, false, false, 0);
    let btns = GBox::new(Orientation::Horizontal, 8); btns.set_halign(Align::End);
    let cancel = btn("取消", "ghost"); let save = btn(if is_new { "Add Automation" } else { "Save" }, "primary");
    btns.pack_start(&cancel, false, false, 0); btns.pack_start(&save, false, false, 0); root.pack_end(&btns, false, false, 0);
    { let d = dlg.clone(); cancel.connect_clicked(move |_| { d.close(); }); }
    let a = rc.clone(); let d2 = dlg.clone(); let base2 = base.clone();
    save.connect_clicked(move |_| {
        let name = e_name.text().trim().to_string();
        if name.is_empty() { e_name.grab_focus(); return; }
        let mut auto = base2.clone();
        auto.name = name; auto.description = e_desc.text().trim().to_string(); auto.prompt = e_prompt.text().trim().to_string();
        auto.schedule = e_sched.text().trim().to_string(); auto.repo = e_repo.text().trim().to_string(); auto.active = cb_active.is_active();
        {
            let mut st = a.store.borrow_mut();
            if let Some(x) = st.automations.iter_mut().find(|x| x.id == auto.id) { *x = auto.clone(); }
            else { st.automations.push(auto.clone()); }
            st.save();
        }
        d2.close();
        a.nav("automations");
    });
    dlg.show_all();
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--version") { println!("openhands-native {}", VERSION); return; }
    if args.iter().any(|a| a == "--list") {
        let st = Store::load();
        println!("openhands-native {}\nconversations={} automations={}", VERSION, st.conversations.len(), st.automations.len());
        for a in st.automations { println!("- {} [{}] {} ({})", a.name, if a.active { "active" } else { "inactive" }, a.schedule, a.repo); }
        return;
    }
    if gtk::init().is_err() { eprintln!("无法初始化 GTK3（请检查 DISPLAY / WAYLAND_DISPLAY）"); std::process::exit(1); }
    apply_css();
    let win = Window::new(gtk::WindowType::Toplevel);
    win.set_title("OpenHands Agent Canvas"); win.set_default_size(1320, 840); win.style_context().add_class("main");
    let root = GBox::new(Orientation::Horizontal, 0); win.add(&root);

    let sidebar = GBox::new(Orientation::Vertical, 7);
    sidebar.style_context().add_class("sidebar"); sidebar.set_size_request(252, -1);
    sidebar.set_margin_start(10); sidebar.set_margin_end(10); sidebar.set_margin_top(14); sidebar.set_margin_bottom(10);
    root.pack_start(&sidebar, false, false, 0);

    let stack = Stack::new(); stack.set_hexpand(true); stack.set_vexpand(true);
    root.pack_start(&stack, true, true, 0);

    // Chat 页面
    let chat_page = GBox::new(Orientation::Vertical, 0);
    let chat_head = GBox::new(Orientation::Horizontal, 8); chat_head.set_margin_start(28); chat_head.set_margin_end(28); chat_head.set_margin_top(16); chat_head.set_margin_bottom(8);
    let chat_titles = GBox::new(Orientation::Vertical, 1);
    let chat_title = lbl("New conversation", "section"); let chat_meta = lbl("", "carddesc");
    chat_titles.pack_start(&chat_title, false, false, 0); chat_titles.pack_start(&chat_meta, false, false, 0);
    chat_head.pack_start(&chat_titles, true, true, 0);
    let auto_pill = lbl("▶ Automations", "tinytag"); chat_head.pack_end(&auto_pill, false, false, 0);
    chat_page.pack_start(&chat_head, false, false, 0);
    let chat_scroll = ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>);
    chat_scroll.set_policy(PolicyType::Never, PolicyType::Automatic); chat_scroll.set_vexpand(true);
    let chat_box = GBox::new(Orientation::Vertical, 8); chat_box.set_margin_start(28); chat_box.set_margin_end(28); chat_box.set_margin_top(8); chat_box.set_margin_bottom(12);
    chat_scroll.add(&chat_box); chat_page.pack_start(&chat_scroll, true, true, 0);
    // composer
    let compose_row = GBox::new(Orientation::Horizontal, 8); compose_row.set_margin_start(28); compose_row.set_margin_end(28); compose_row.set_margin_bottom(16);
    let compose_wrap = gtk::Frame::new(None); compose_wrap.set_shadow_type(gtk::ShadowType::None); compose_wrap.set_hexpand(true);
    let input = TextView::new(); input.set_wrap_mode(WrapMode::WordChar); input.set_size_request(-1, 58); input.set_left_margin(8); input.set_right_margin(8); input.set_top_margin(6); input.set_bottom_margin(6);
    input.style_context().add_class("composer");
    compose_wrap.add(&input);
    let send_btn = btn("↑", "sendbtn"); send_btn.set_valign(Align::End);
    compose_row.pack_start(&compose_wrap, true, true, 0); compose_row.pack_start(&send_btn, false, false, 0);
    chat_page.pack_end(&compose_row, false, false, 0);
    stack.add_named(&chat_page, "chat");

    // Automations / Customize 占位容器（后续填充）
    let auto_host = GBox::new(Orientation::Vertical, 0);
    let customize_host = GBox::new(Orientation::Vertical, 0);
    stack.add_named(&auto_host, "automations");
    stack.add_named(&customize_host, "customize");
    let _ = &customize_host;

    let (tx, rx) = mpsc::channel::<ChatResult>();
    let app = Rc::new(App {
        win: win.clone(), cfg: RefCell::new(load_cfg()), store: RefCell::new(Store::load()),
        sidebar_host: sidebar.clone(), stack: stack.clone(),
        chat_title, chat_meta, chat_box, input, send_btn,
        current: RefCell::new(None), page: RefCell::new("automations".into()), tx, busy: Cell::new(false), auto_host: auto_host.clone(),
        me: RefCell::new(None),
    });
    *app.me.borrow_mut() = Some(Rc::downgrade(&app));
    // 填充自动化和自定义页（依赖 Rc<App>）
    let custom_real = build_customize_page(&app);
    while let Some(ch) = customize_host.children().last().cloned() { customize_host.remove(&ch); }
    customize_host.pack_start(&custom_real, true, true, 0);
    // 绑定按钮与发送
    {
        let a = app.clone();
        app.send_btn.clone().connect_clicked(move |_| a.send_current(&a));
    }
    {
        let a = app.clone(); let send = app.send_btn.clone();
        a.input.clone().connect_key_press_event(move |_, ev| {
            if ev.keyval() == gtk::gdk::keys::constants::Return && !ev.state().contains(gtk::gdk::ModifierType::SHIFT_MASK) {
                a.send_current(&a);
                let _ = &send;
                return gtk::glib::Propagation::Stop;
            }
            gtk::glib::Propagation::Proceed
        });
    }
    {
        let a = app.clone(); let auto_pill2 = auto_pill.clone();
        auto_pill2.add_events(gtk::gdk::EventMask::BUTTON_PRESS_MASK);
        auto_pill2.connect_button_press_event(move |_, _| { a.nav("automations"); gtk::glib::Propagation::Stop });
    }
    // 消息回收
    {
        let a = app.clone();
        gtk::glib::timeout_add_local(Duration::from_millis(60), move || {
            while let Ok(res) = rx.try_recv() { a.on_reply(res); }
            gtk::glib::ControlFlow::Continue
        });
    }
    // 首次渲染
    app.refresh_sidebar();
    app.nav("automations");
    win.connect_destroy(|_| gtk::main_quit());
    win.show_all();
    gtk::main();
}
