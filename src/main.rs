//! DeepSeek Harness Desktop · Linux 原生版 3.0.0（纯 Rust + GTK3）
//! 参考仓库：deepseek-ai/deepseek-harness（官方后端 dsh）、anywhere-labs/dsh-desktop（对话式桌面 UI：
//! 侧栏工作区/会话、对话/轨迹标签、输入框、Full access、Session log）、dsh-market / awesome-dsh-plugin（插件市场入口）。
//! 无 Electron / WebView / Python / 网页壳。
use gtk::prelude::*;
use gtk::{Align, Box as GBox, Button, Entry, FileChooserAction, FileChooserDialog, Image, Label, Orientation, Overlay, ScrolledWindow, Stack, TextView, Window};
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

const VERSION: &str = "3.0.0";
fn home_dir() -> PathBuf { PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| "/home/user".into())) }
fn cfg_path() -> PathBuf { home_dir().join(".config/deepseek-harness-native/config.json") }
fn data_dir() -> PathBuf { home_dir().join(".local/share/deepseek-harness-native") }
fn run_cmd(prog: &str, args: &[&str]) -> String { match Command::new(prog).args(args).env("LC_ALL", "C").output() { Ok(o) => { let mut s = String::from_utf8_lossy(&o.stdout).to_string(); if s.trim().is_empty() { s = String::from_utf8_lossy(&o.stderr).to_string(); } s }, Err(e) => format!("未找到 {}：{}", prog, e) } }
#[derive(Clone, Serialize, Deserialize)]
struct Config { #[serde(default)] api_key: String, #[serde(default = "d_base")] base_url: String, #[serde(default = "d_model")] model: String, #[serde(default = "d_ws")] workspace: String, #[serde(default)] workspaces: Vec<String> }
fn d_base() -> String { "https://api.deepseek.com".into() }
fn d_model() -> String { "deepseek-chat".into() }
fn d_ws() -> String { std::env::var("HOME").unwrap_or_else(|_| "/home/user".into()) }
impl Default for Config { fn default() -> Self { Config { api_key: std::env::var("DEEPSEEK_API_KEY").unwrap_or_default(), base_url: d_base(), model: d_model(), workspace: d_ws(), workspaces: vec![d_ws()] } } }
fn load_cfg() -> Config { fs::read_to_string(cfg_path()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default() }
fn save_cfg(c: &Config) { if let Some(d) = cfg_path().parent() { let _ = fs::create_dir_all(d); } let _ = fs::write(cfg_path(), serde_json::to_string_pretty(c).unwrap_or_default()); }
#[derive(Clone, Serialize, Deserialize)]
struct Msg { role: String, content: String, #[serde(default)] thought: String }
#[derive(Clone, Serialize, Deserialize)]
struct Session { id: String, title: String, workspace: String, created: String, messages: Vec<Msg> }
fn new_session(ws: &str) -> Session { Session { id: chrono::Local::now().format("%Y%m%d-%H%M%S%.3f").to_string(), title: "新对话".into(), workspace: ws.to_string(), created: chrono::Local::now().format("%Y-%m-%d %H:%M").to_string(), messages: vec![] } }
fn load_sessions(cfg: &Config) -> Vec<Session> { let p = data_dir().join("sessions.json"); fs::read_to_string(p).ok().and_then(|s| serde_json::from_str::<Vec<Session>>(&s).ok()).filter(|v| !v.is_empty()).unwrap_or_else(|| vec![new_session(&cfg.workspace)]) }
fn save_sessions(s: &[Session]) { let _ = fs::create_dir_all(data_dir()); let _ = fs::write(data_dir().join("sessions.json"), serde_json::to_string_pretty(s).unwrap_or_default()); }
fn apply_css() {
    let css = b"
    window { background-color: #171717; color: #f2f2f2; font-family: 'Noto Sans CJK SC','Microsoft YaHei',sans-serif; }
    .top { background-color: #171717; border-bottom: 1px solid #262626; }
    .side { background-color: #121212; border-right: 1px solid #242424; }
    .logo { color: #ffffff; font-size: 21px; font-weight: 800; } .badge { background-color: #f2f2f2; color: #111111; font-size: 10px; font-weight: 800; padding: 2px 6px; border-radius: 3px; }
    .newbtn { background-color: #2a2a2a; background-image: none; border: 1px solid #3a3a3a; border-radius: 10px; color: #ffffff; padding: 10px 12px; font-size: 14px; } .newbtn:hover { background-color: #333333; }
    .sect { color: #8c8c8c; font-size: 12px; } .wsbtn { background: transparent; background-image: none; border: none; box-shadow: none; color: #d0d0d0; padding: 6px 10px; border-radius: 6px; } .wsbtn:hover { background-color: #222222; } .wsbtn label { font-size: 14px; }
    .sess { background: transparent; background-image: none; border: none; box-shadow: none; color: #d8d8d8; padding: 8px 12px; border-radius: 8px; } .sess:hover { background-color: #202020; } .sess.active { background-color: #2b2b2b; color: #ffffff; }
    .sidelink { background: transparent; background-image: none; border: none; box-shadow: none; color: #e0e0e0; padding: 8px 10px; border-radius: 7px; } .sidelink:hover { background-color: #232323; }
    .main { background-color: #171717; } .title { color: #ffffff; font-size: 15px; font-weight: 700; } .meta { color: #8c8c8c; font-size: 12px; }
    .tab { background: transparent; background-image: none; border: none; box-shadow: none; border-bottom: 2px solid transparent; color: #9a9a9a; padding: 8px 4px; border-radius: 0; } .tab.active { color: #4d9fff; border-bottom-color: #4d9fff; font-weight: 700; }
    .logbtn { background-color: #1e1e1e; background-image: none; border: 1px solid #333333; border-radius: 16px; color: #dddddd; padding: 6px 14px; font-size: 12px; }
    .userbubble { background-color: #2e2e2e; color: #ffffff; border-radius: 16px; padding: 10px 16px; font-size: 14px; }
    .assistant { color: #ececec; font-size: 14px; }
    .think { color: #9a9a9a; font-size: 12px; } .divider { color: #333333; }
    .inputbox { background-color: #222222; border: 1px solid #343434; border-radius: 16px; } textview.msginput, textview.msginput text { background-color: #222222; background-image: none; color: #f5f5f5; font-size: 15px; }
    .sendbtn { background-color: #2f6fd6; background-image: none; border: none; border-radius: 18px; color: white; font-size: 18px; min-width: 36px; min-height: 36px; padding: 0; } .sendbtn:hover { background-color: #3b82f6; }
    .chip { background: transparent; background-image: none; border: none; box-shadow: none; color: #bdbdbd; font-size: 12px; padding: 4px 6px; } .chip:hover { background-color: #303030; border-radius: 12px; }
    .footer { color: #7d7d7d; font-size: 11px; } .h2 { font-size: 24px; font-weight: 700; color: #ffffff; } .sub { font-size: 13px; color: #9a9a9a; }
    entry { background-color: #222222; color: #ffffff; border: 1px solid #3a3a3a; border-radius: 8px; padding: 8px 10px; } entry:focus { border-color: #4d9fff; }
    .pill { background-color: #2b2b2b; background-image: none; border: 1px solid #414141; border-radius: 8px; color: #f0f0f0; padding: 8px 14px; } .accent { background-color: #2f6fd6; background-image: none; border: none; border-radius: 8px; color: white; font-weight: 700; padding: 9px 16px; }
    .card { background-color: #1f1f1f; border: 1px solid #303030; border-radius: 10px; } .pluginrow { background-color: #1e1e1e; border: 1px solid #2c2c2c; border-radius: 10px; padding: 14px 16px; }
    textview.logview { background-color: #121212; color: #d8d8d8; }
    ";
    if let Some(s) = gtk::gdk::Screen::default() { let p = gtk::CssProvider::new(); let _ = p.load_from_data(css); gtk::StyleContext::add_provider_for_screen(&s, &p, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION); }
}
fn lbl(t: &str, c: &str) -> Label { let l = Label::new(Some(t)); l.style_context().add_class(c); l }
struct App {
    win: Window, stack: Stack, cfg: RefCell<Config>, sessions: RefCell<Vec<Session>>, current: RefCell<usize>,
    sess_box: GBox, ws_label: RefCell<Option<Label>>, chat_box: GBox, chat_scroll: ScrolledWindow, title_lbl: Label, meta_lbl: Label,
    tab_btn_chat: Button, tab_btn_trace: Button, input: TextView, input_hint: Label, model_btn: Button, status_lbl: Label, footer_lbl: Label,
    trace_mode: RefCell<bool>, busy: RefCell<bool>, pending: Arc<Mutex<Option<Result<(String, String), String>>>>,
    sidebar: GBox, plugins_box: GBox, settings_box: GBox, log_view: TextView,
}
impl App {
    fn cur(&self) -> usize { (*self.current.borrow()).min(self.sessions.borrow().len().saturating_sub(1)) }
    fn cur_session(&self) -> Session { self.sessions.borrow()[self.cur()].clone() }
    fn persist(&self) { save_sessions(&self.sessions.borrow()); }
    fn rebuild_sidebar(&self) {
        for ch in self.sess_box.children() { self.sess_box.remove(&ch); }
        let cur = self.cur(); let ws = self.cfg.borrow().workspace.clone();
        for w in self.cfg.borrow().workspaces.clone() {
            let b = Button::new(); let h = GBox::new(Orientation::Horizontal, 8); h.pack_start(&lbl("▸", "meta"), false, false, 0); let nl = lbl(&w.replace(&home_dir().display().to_string(), "~"), ""); nl.set_ellipsize(gtk::pango::EllipsizeMode::Start); nl.set_max_width_chars(24); h.pack_start(&nl, false, false, 0); b.add(&h); b.style_context().add_class("wsbtn"); let ap = self as *const App as usize; let w2 = w.clone(); b.connect_clicked(move |_| { let app = unsafe { &*(ap as *const App) }; app.cfg.borrow_mut().workspace = w2.clone(); save_cfg(&app.cfg.borrow()); app.rebuild_sidebar(); app.update_ws_label(); }); self.sess_box.pack_start(&b, false, false, 0);
            let mut i = 0; let sessions = self.sessions.borrow().clone();
            for (idx, s) in sessions.iter().enumerate() { if s.workspace != w { continue; } i += 1; let sb = Button::new(); let hb = GBox::new(Orientation::Horizontal, 6); let t = lbl(&s.title, ""); t.set_ellipsize(gtk::pango::EllipsizeMode::End); t.set_max_width_chars(18); t.set_hexpand(true); t.set_halign(Align::Start); hb.pack_start(&t, true, true, 0); hb.pack_start(&lbl("刚刚", "meta"), false, false, 0); sb.add(&hb); sb.style_context().add_class("sess"); if idx == cur { sb.style_context().add_class("active"); } sb.set_margin_start(14); let ap2 = self as *const App as usize; sb.connect_clicked(move |_| { let app = unsafe { &*(ap2 as *const App) }; *app.current.borrow_mut() = idx; app.refresh_chat(); app.rebuild_sidebar(); }); self.sess_box.pack_start(&sb, false, false, 0); }
            let _ = i;
        }
        self.sess_box.show_all();
    }
    fn update_ws_label(&self) { if let Some(l) = self.ws_label.borrow().as_ref() { let w = self.cfg.borrow().workspace.replace(&home_dir().display().to_string(), "~"); l.set_text(&format!("工作区 · {}", w)); } }
    fn refresh_chat(&self) {
        let s = self.cur_session(); self.title_lbl.set_text(&s.title); self.meta_lbl.set_text(&format!("标准模式 · {}", s.workspace.replace(&home_dir().display().to_string(), "~")));
        for ch in self.chat_box.children() { self.chat_box.remove(&ch); }
        if *self.trace_mode.borrow() { let text = s.messages.iter().map(|m| format!("[{}]\n{}", if m.role == "user" { "用户" } else { "助手" }, if m.content.is_empty() { "(空)" } else { &m.content })).collect::<Vec<_>>().join("\n\n────────\n\n"); let tv = TextView::new(); tv.style_context().add_class("logview"); tv.set_editable(false); tv.set_wrap_mode(gtk::WrapMode::WordChar); tv.set_monospace(true); tv.buffer().unwrap().set_text(if text.is_empty() { "暂无轨迹。发送消息后这里显示完整对话与工具调用记录。" } else { &text }); let sc = ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>); sc.add(&tv); sc.set_vexpand(true); self.chat_box.pack_start(&sc, true, true, 0); self.chat_box.show_all(); return; }
        if s.messages.is_empty() {
            let v = GBox::new(Orientation::Vertical, 10); v.set_valign(Align::Center); v.set_halign(Align::Center); v.set_vexpand(true); let t = lbl("有什么可以帮忙的？", "h2"); t.set_halign(Align::Center); let sub = lbl("DeepSeek Harness 本地原生客户端 · 在设置中配置 API Key，或使用 dsh Agent 模式调用官方 headless 后端", "sub"); sub.set_halign(Align::Center); sub.set_line_wrap(true); sub.set_max_width_chars(44); v.pack_start(&t, false, false, 0); v.pack_start(&sub, false, false, 0); self.chat_box.pack_start(&v, true, true, 0); self.chat_box.show_all(); return;
        }
        for m in s.messages.iter() {
            if m.role == "user" {
                let wrap = GBox::new(Orientation::Horizontal, 0); let b = lbl(&m.content, "userbubble"); b.set_line_wrap(true); b.set_max_width_chars(56); b.set_xalign(0.0); b.set_halign(Align::End); b.set_margin_top(10); wrap.pack_end(&b, false, false, 0); self.chat_box.pack_start(&wrap, false, false, 0);
            } else {
                let v = GBox::new(Orientation::Vertical, 6); v.set_margin_top(12);
                if !m.thought.is_empty() { let th = lbl(&format!("✳  Think · {}", m.thought.replace('\n', " ")), "think"); th.set_line_wrap(true); th.set_max_width_chars(90); th.set_halign(Align::Start); v.pack_start(&th, false, false, 0); }
                let a = lbl(&m.content, "assistant"); a.set_line_wrap(true); a.set_line_wrap_mode(gtk::pango::WrapMode::WordChar); a.set_max_width_chars(92); a.set_xalign(0.0); a.set_halign(Align::Start); a.set_selectable(true); v.pack_start(&a, false, false, 0);
                let acts = GBox::new(Orientation::Horizontal, 4); let cp = Button::with_label("⧉ 复制"); cp.style_context().add_class("chip"); let content = m.content.clone(); cp.connect_clicked(move |_| { let cb = gtk::Clipboard::get(&gtk::gdk::SELECTION_CLIPBOARD); cb.set_text(&content); }); acts.pack_start(&cp, false, false, 0); acts.pack_start(&lbl("♧", "chip"), false, false, 0); acts.pack_start(&lbl("◌", "chip"), false, false, 0); v.pack_start(&acts, false, false, 0);
                self.chat_box.pack_start(&v, false, false, 0);
            }
        }
        self.chat_box.show_all();
        { let adj = self.chat_scroll.vadjustment(); adj.set_value(adj.upper()); }
    }
    fn update_footer(&self) { let s = self.cur_session(); let chars: usize = s.messages.iter().map(|m| m.content.chars().count()).sum(); let cfg = self.cfg.borrow(); self.footer_lbl.set_text(&format!("{} 轮 · {} 个会话  |  {}  |  模型 {}  |  输入 {} 字符  |  API: {}", s.messages.len() / 2, self.sessions.borrow().len(), if *self.busy.borrow() { "生成中…" } else { "就绪" }, cfg.model, chars, if cfg.api_key.is_empty() { "未配置 Key" } else { "已配置" })); if let Some(mb) = self.model_btn.child().and_downcast::<Label>() { let _ = mb; } self.model_btn.set_label(&format!("{}  ⌄", cfg.model)); }
    fn send(&self) {
        if *self.busy.borrow() { return; }
        let buf = self.input.buffer().unwrap(); let text = buf.text(&buf.start_iter(), &buf.end_iter(), false).unwrap_or_default().trim().to_string(); if text.is_empty() { return; }
        buf.set_text(""); self.input_hint.set_visible(true);
        let idx = self.cur(); { let mut ss = self.sessions.borrow_mut(); let s = &mut ss[idx]; if s.title == "新对话" { s.title = text.chars().take(18).collect(); } s.messages.push(Msg { role: "user".into(), content: text.clone(), thought: String::new() }); }
        self.persist(); self.rebuild_sidebar(); self.refresh_chat(); self.update_footer();
        let cfg = self.cfg.borrow().clone(); let history = self.cur_session().messages.clone();
        self.status_lbl.set_text("正在生成…"); *self.busy.borrow_mut() = true; let pending = self.pending.clone(); pending.lock().unwrap().take();
        std::thread::spawn(move || {
            let res: Result<(String, String), String> = if cfg.model == "dsh-agent" {
                let out = Command::new("dsh").args(["--profile", "headless", "--", &text]).current_dir(&cfg.workspace).env("LC_ALL", "C").output();
                match out { Ok(o) => { let s = format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)); if o.status.success() { Ok((s, String::new())) } else { Err(format!("dsh 退出码 {:?}\n{}", o.status.code(), s)) } }, Err(e) => Err(format!("无法启动 dsh（请安装 @deepseek-ai/dsh 或切换为 API 模式）：{}", e)) }
            } else if cfg.api_key.trim().is_empty() {
                Err("尚未配置 DeepSeek API Key。\n请在左下角「设置」中填入 API Key，或将模型设为 dsh-agent 使用本地官方 dsh 后端。".into())
            } else {
                let url = format!("{}/chat/completions", cfg.base_url.trim_end_matches('/'));
                let msgs: Vec<serde_json::Value> = history.iter().map(|m| serde_json::json!({"role": m.role, "content": m.content})).collect();
                let body = serde_json::json!({"model": cfg.model, "messages": msgs, "stream": false});
                let ag: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(180))).user_agent("deepseek-harness-native/3.0 (Linux; Rust GTK3)").build().into();
                match ag.post(&url).header("Authorization", &format!("Bearer {}", cfg.api_key.trim())).header("Content-Type", "application/json").send(serde_json::to_string(&body).unwrap_or_default()) {
                    Ok(mut res) => match res.body_mut().read_to_string() { Ok(t) => match serde_json::from_str::<serde_json::Value>(&t) { Ok(v) => { let msg = &v["choices"][0]["message"]; let content = msg["content"].as_str().unwrap_or("").to_string(); let thought = msg["reasoning_content"].as_str().unwrap_or("").to_string(); if let Some(err) = v["error"]["message"].as_str() { Err(format!("API 返回错误：{}", err)) } else if content.is_empty() && thought.is_empty() { Err(format!("API 返回内容为空：{}", t.chars().take(400).collect::<String>())) } else { Ok((content, thought)) } }, Err(e) => Err(format!("解析响应失败：{}\n{}", e, t.chars().take(300).collect::<String>())) }, Err(e) => Err(format!("读取响应失败：{}", e)) },
                    Err(e) => Err(format!("请求失败：{}\n（可检查网络/Base URL/API Key；也可设置模型为 dsh-agent 使用本地 dsh）", e)),
                }
            };
            *pending.lock().unwrap() = Some(res);
        });
        let ap = self as *const App as usize;
        gtk::glib::timeout_add_local(Duration::from_millis(200), move || {
            let app = unsafe { &*(ap as *const App) };
            let done = app.pending.lock().unwrap().take();
            if let Some(res) = done { *app.busy.borrow_mut() = false; let idx = app.cur(); let mut ss = app.sessions.borrow_mut(); match res { Ok((content, thought)) => { ss[idx].messages.push(Msg { role: "assistant".into(), content, thought }); app.status_lbl.set_text("就绪"); }, Err(e) => { ss[idx].messages.push(Msg { role: "assistant".into(), content: format!("⚠️ {}", e), thought: String::new() }); app.status_lbl.set_text("请求未完成"); } } drop(ss); app.persist(); app.refresh_chat(); app.update_footer(); gtk::glib::ControlFlow::Break } else { gtk::glib::ControlFlow::Continue }
        });
    }
    fn new_session(&self) { let ws = self.cfg.borrow().workspace.clone(); let s = new_session(&ws); self.sessions.borrow_mut().push(s); *self.current.borrow_mut() = self.sessions.borrow().len() - 1; self.persist(); self.refresh_chat(); self.rebuild_sidebar(); self.update_footer(); self.stack.set_visible_child_name("chat"); }
    fn rebuild_plugins(&self) { for ch in self.plugins_box.children() { self.plugins_box.remove(&ch); } let list = [("dshmarket","DSH 可视化插件市场：浏览 12,000+ 社区插件、一键安装更新","dsh-market/dsh-market"),("awesome-dsh-plugin","DeepSeek Harness 插件精选列表","awesome-dsh-plugin/awesome-dsh-plugin"),("@deepseek-ai/dsh-plugin-desktop","DSH Desktop 桌面壳插件（窗口/托盘/终端/工作区）","anywhere-labs/dsh-desktop"),("@deepseek-ai/dsh-agent","官方 Agent 工具集与模型提供方插件","deepseek-ai/deepseek-harness"),("dsh-plugin-themes","社区主题/皮肤插件（在线切换）","dsh-market/dsh-market"),("dsh-plugin-mcp","MCP 工具桥接插件","awesome-dsh-plugin/awesome-dsh-plugin")];
        for (name, desc, repo) in list { let card = GBox::new(Orientation::Horizontal, 12); card.style_context().add_class("pluginrow"); let v = GBox::new(Orientation::Vertical, 4); v.set_hexpand(true); let t = lbl(name, "title"); t.set_halign(Align::Start); let d = lbl(desc, "sub"); d.set_halign(Align::Start); d.set_line_wrap(true); let r = lbl(&format!("来源：github.com/{}", repo), "meta"); r.set_halign(Align::Start); v.pack_start(&t, false, false, 0); v.pack_start(&d, false, false, 0); v.pack_start(&r, false, false, 0); card.pack_start(&v, true, true, 0); let b = Button::with_label("安装"); b.style_context().add_class("accent"); let n2 = name.to_string(); let st = self.status_lbl.clone(); b.connect_clicked(move |_| { let out = Command::new("dsh").args(["plugin", "add", &n2]).env("LC_ALL", "C").output(); match out { Ok(o) => st.set_text(&format!("{}：{}", n2, if o.status.success() { "安装成功" } else { "安装失败（需先安装官方 @deepseek-ai/dsh）" })), Err(_) => st.set_text("未找到 dsh 命令，请先安装 @deepseek-ai/dsh") } }); card.pack_end(&b, false, false, 0); self.plugins_box.pack_start(&card, false, false, 0); }
        let out = run_cmd("sh", &["-c", "echo 'dsh:'; dsh --version 2>&1 || echo '未安装'; echo; echo 'node:'; node --version 2>&1 || echo '未安装'; echo; echo '已安装插件:'; dsh plugin list 2>&1 | head -20 || true"]); let tv = TextView::new(); tv.style_context().add_class("logview"); tv.set_editable(false); tv.set_monospace(true); tv.buffer().unwrap().set_text(&out); let sc = ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>); sc.set_min_content_height(150); sc.add(&tv); let c = GBox::new(Orientation::Vertical, 0); c.style_context().add_class("card"); let inner = GBox::new(Orientation::Vertical, 8); inner.set_margin_top(12); inner.set_margin_bottom(12); inner.set_margin_start(14); inner.set_margin_end(14); let t = lbl("本地 dsh 运行时", "title"); t.set_halign(Align::Start); inner.pack_start(&t, false, false, 0); inner.pack_start(&sc, true, true, 0); c.pack_start(&inner, true, true, 0); self.plugins_box.pack_start(&c, false, false, 0); self.plugins_box.show_all(); }
    fn rebuild_settings(&self) { for ch in self.settings_box.children() { self.settings_box.remove(&ch); } let cfg = self.cfg.borrow().clone(); let card = GBox::new(Orientation::Vertical, 12); card.style_context().add_class("card"); let inner = GBox::new(Orientation::Vertical, 10); inner.set_margin_top(18); inner.set_margin_bottom(18); inner.set_margin_start(18); inner.set_margin_end(18);
        let fields: Vec<(&str, &str, bool)> = vec![("API Key（DeepSeek 开放平台）", &cfg.api_key, true), ("Base URL", &cfg.base_url, false), ("模型（deepseek-chat / deepseek-reasoner / dsh-agent）", &cfg.model, false), ("默认工作区", &cfg.workspace, false)];
        let mut entries = Vec::new(); for (label, val, secret) in fields { let row = GBox::new(Orientation::Vertical, 4); let l = lbl(label, "sub"); l.set_halign(Align::Start); let e = Entry::new(); e.set_text(val); e.set_placeholder_text(Some(label)); if secret { e.set_visibility(false); e.set_input_purpose(gtk::InputPurpose::Password); } e.set_width_chars(60); row.pack_start(&l, false, false, 0); row.pack_start(&e, false, false, 0); inner.pack_start(&row, false, false, 0); entries.push(e); }
        let hint = lbl("API 模式直接请求 OpenAI 兼容的 DeepSeek /chat/completions 接口；模型填 dsh-agent 时调用本机官方 dsh CLI（--profile headless）在所选工作区执行完整 Agent 任务。", "meta"); hint.set_line_wrap(true); hint.set_max_width_chars(80); hint.set_halign(Align::Start); inner.pack_start(&hint, false, false, 0);
        let btns = GBox::new(Orientation::Horizontal, 10); let save = Button::with_label("保存设置"); save.style_context().add_class("accent"); let addws = Button::with_label("添加工作区…"); addws.style_context().add_class("pill"); let env = Button::with_label("运行环境自检"); env.style_context().add_class("pill"); let open = Button::with_label("安装官方 dsh 0.3.0-rc.4"); open.style_context().add_class("pill"); btns.pack_start(&save, false, false, 0); btns.pack_start(&addws, false, false, 0); btns.pack_start(&env, false, false, 0); btns.pack_start(&open, false, false, 0); inner.pack_start(&btns, false, false, 0);
        let status = lbl("配置保存于 ~/.config/deepseek-harness-native/config.json", "meta"); status.set_halign(Align::Start); inner.pack_start(&status, false, false, 0); card.pack_start(&inner, true, true, 0); self.settings_box.pack_start(&card, false, false, 0);
        let ap = self as *const App as usize; let es: Vec<Entry> = entries.clone(); let es2 = entries.clone();
        { let ap2 = ap; let st = status.clone(); save.connect_clicked(move |_| { let app = unsafe { &*(ap2 as *const App) }; let mut c = app.cfg.borrow_mut(); c.api_key = es[0].text().to_string(); c.base_url = es[1].text().to_string(); c.model = es[2].text().to_string(); let newws = es[3].text().to_string(); c.workspace = newws.clone(); if !c.workspaces.contains(&newws) { c.workspaces.push(newws); } save_cfg(&c); drop(c); st.set_text("已保存。新消息将使用最新配置。"); app.update_ws_label(); app.update_footer(); app.rebuild_sidebar(); }); }
        { let ap2 = ap; let win = self.win.clone(); let ws_e = es2[3].clone(); addws.connect_clicked(move |_| { let d = FileChooserDialog::new(Some("选择工作区目录"), Some(&win), FileChooserAction::SelectFolder); d.add_buttons(&[("取消", gtk::ResponseType::Cancel), ("选择", gtk::ResponseType::Accept)]); d.set_modal(true); let ap3 = ap2; let we = ws_e.clone(); d.connect_response(move |dlg, resp| { if resp == gtk::ResponseType::Accept { if let Some(p) = dlg.file().and_then(|f| f.path()) { we.set_text(&p.display().to_string()); let app = unsafe { &*(ap3 as *const App) }; let pstr = p.display().to_string(); if !app.cfg.borrow().workspaces.contains(&pstr) { app.cfg.borrow_mut().workspaces.push(pstr); } } } dlg.close(); }); d.show_all(); }); }
        { let st = status.clone(); env.connect_clicked(move |_| { let out = run_cmd("sh", &["-c", "echo 'dsh:'; dsh --version 2>&1 || echo 未安装; echo; echo 'node:'; node --version 2>&1 || echo 未安装; echo; echo 'npx:'; npx --version 2>&1 || echo 未安装"]); st.set_text(&out.replace('\n', "  |  ")); }); }
        { let st = status.clone(); open.connect_clicked(move |_| { let out = run_cmd("sh", &["-c", "npm install -g @deepseek-ai/dsh@0.3.0-rc.4 2>&1 | tail -5"]); st.set_text(&format!("安装结果：{}", out.replace('\n', " "))); }); }
        self.settings_box.show_all(); }
}
fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--version") { println!("deepseek-harness-native {}（DeepSeek Harness Desktop Linux 原生版，纯 Rust + GTK3）", VERSION); return; }
    if args.iter().any(|a| a == "--doctor") { println!("deepseek-harness-native {}", VERSION); println!("dsh: {}", run_cmd("sh", &["-c", "dsh --version 2>&1 || echo 未安装"]).trim()); println!("node: {}", run_cmd("node", &["--version"]).trim()); println!("配置: {}", cfg_path().display()); println!("API Key: {}", if load_cfg().api_key.is_empty() { "未配置" } else { "已配置" }); return; }
    if args.iter().any(|a| a == "--help" || a == "-h") { println!("用法: deepseek-harness-native [--version|--doctor|--help]\n纯 Rust + GTK3 DeepSeek Harness 对话客户端，支持 DeepSeek API 与本地官方 dsh headless 后端。"); return; }
    if gtk::init().is_err() { eprintln!("无法初始化 GTK3"); std::process::exit(1); }
    apply_css();
    let cfg = load_cfg(); let sessions = load_sessions(&cfg);
    let win = Window::new(gtk::WindowType::Toplevel); win.set_decorated(false); win.set_title("DeepSeek Harness"); win.set_default_size(1340, 850); win.set_position(gtk::WindowPosition::Center);
    let root = GBox::new(Orientation::Horizontal, 0); win.add(&root);
    // ── 左侧栏 ──
    let sidebar = GBox::new(Orientation::Vertical, 8); sidebar.style_context().add_class("side"); sidebar.set_size_request(250, -1); sidebar.set_margin_top(0);
    // 顶部 logo 行（带拖动）
    let logorow = GBox::new(Orientation::Horizontal, 8); logorow.set_margin_top(12); logorow.set_margin_start(14); logorow.set_margin_end(10); let dot = lbl("●", "logo"); dot.set_markup("<span foreground='#4d9fff'>●</span>"); logorow.pack_start(&dot, false, false, 0); let brand = lbl("deepseek", "logo"); logorow.pack_start(&brand, false, false, 0); let badge = lbl("HARNESS", "badge"); badge.set_valign(Align::Center); logorow.pack_start(&badge, false, false, 0); let sp = lbl("", "meta"); sp.set_hexpand(true); logorow.pack_start(&sp, true, true, 0); let collapse = lbl("◧", "meta"); collapse.set_margin_end(4); logorow.pack_end(&collapse, false, false, 0); sidebar.pack_start(&logorow, false, false, 0);
    let newbtn = Button::with_label("⊕  新会话"); newbtn.style_context().add_class("newbtn"); newbtn.set_margin_start(12); newbtn.set_margin_end(12); sidebar.pack_start(&newbtn, false, false, 0);
    let wshead = GBox::new(Orientation::Horizontal, 4); wshead.set_margin_start(16); wshead.set_margin_end(12); let wsh = lbl("工作区", "sect"); wsh.set_hexpand(true); wsh.set_halign(Align::Start); wshead.pack_start(&wsh, true, true, 0); wshead.pack_end(&lbl("🔍", "meta"), false, false, 0); wshead.pack_end(&lbl("☰", "meta"), false, false, 0); wshead.pack_end(&lbl("＋", "meta"), false, false, 0); sidebar.pack_start(&wshead, false, false, 0);
    let sess_scroll = ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>); sess_scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic); sess_scroll.set_vexpand(true); let sess_box = GBox::new(Orientation::Vertical, 1); sess_box.set_margin_start(6); sess_box.set_margin_end(6); sess_scroll.add(&sess_box); sidebar.pack_start(&sess_scroll, true, true, 0);
    let bottom_nav = GBox::new(Orientation::Vertical, 2); bottom_nav.set_margin_bottom(8); bottom_nav.set_margin_start(8); bottom_nav.set_margin_end(8);
    let b_market = Button::new(); { let h = GBox::new(Orientation::Horizontal, 8); h.set_halign(Align::Start); h.pack_start(&lbl("▤", "meta"), false, false, 0); h.pack_start(&lbl("插件市场", ""), false, false, 0); b_market.add(&h); b_market.set_halign(Align::Fill); } b_market.style_context().add_class("sidelink"); let b_settings = Button::new(); { let h = GBox::new(Orientation::Horizontal, 8); h.set_halign(Align::Start); h.pack_start(&lbl("⚙", "meta"), false, false, 0); h.pack_start(&lbl("设置", ""), false, false, 0); b_settings.add(&h); b_settings.set_halign(Align::Fill); } b_settings.style_context().add_class("sidelink"); bottom_nav.pack_start(&b_market, false, false, 0); bottom_nav.pack_start(&b_settings, false, false, 0); sidebar.pack_end(&bottom_nav, false, false, 0);
    root.pack_start(&sidebar, false, false, 0);
    // ── 主区域 ──
    let mainbox = GBox::new(Orientation::Vertical, 0); mainbox.set_hexpand(true); mainbox.set_vexpand(true); mainbox.style_context().add_class("main"); root.pack_start(&mainbox, true, true, 0);
    let top = GBox::new(Orientation::Horizontal, 10); top.style_context().add_class("top"); top.set_size_request(-1, 58); top.set_margin_start(26); top.set_margin_end(20); mainbox.pack_start(&top, false, false, 0);
    // 侧栏顶部 Logo 行需要窗口拖动：在整条 side 顶部挂事件
    { let w = win.clone(); logorow.connect_button_press_event(move |_, ev| { if let Some(e) = ev.downcast_ref::<gtk::gdk::EventButton>() { if e.button() == 1 { let (x, y) = e.root(); w.begin_move_drag(1, x as i32, y as i32, e.time()); } } gtk::glib::Propagation::Proceed }); }
    let winbtns = GBox::new(Orientation::Horizontal, 2); let bm = Button::with_label("—"); bm.style_context().add_class("chip"); let bx = Button::with_label("✕"); bx.style_context().add_class("chip"); winbtns.pack_start(&bm, false, false, 0); winbtns.pack_start(&bx, false, false, 0); { let w = win.clone(); bx.connect_clicked(move |_| w.close()); let w = win.clone(); bm.connect_clicked(move |_| w.iconify()); }
    let stack = Stack::new(); stack.set_hexpand(true); stack.set_vexpand(true); mainbox.pack_start(&stack, true, true, 0);
    // Chat 页面
    let chat_page = GBox::new(Orientation::Vertical, 0);
    let chat_top = GBox::new(Orientation::Vertical, 2); chat_top.set_margin_start(30); chat_top.set_margin_end(22); chat_top.set_margin_top(12);
    let tr = GBox::new(Orientation::Horizontal, 10); let tv = GBox::new(Orientation::Vertical, 2); let title_lbl = lbl("新对话", "title"); title_lbl.set_halign(Align::Start); let meta_lbl = lbl("标准模式", "meta"); meta_lbl.set_halign(Align::Start); tv.pack_start(&title_lbl, false, false, 0); tv.pack_start(&meta_lbl, false, false, 0); tr.pack_start(&tv, true, true, 0);
    let logbtn = Button::with_label("Session log ↓"); logbtn.style_context().add_class("logbtn"); tr.pack_end(&logbtn, false, false, 0); tr.pack_end(&winbtns, false, false, 0); chat_top.pack_start(&tr, false, false, 0);
    let tabrow = GBox::new(Orientation::Horizontal, 16); let tab_chat = Button::with_label("对话"); tab_chat.style_context().add_class("tab"); tab_chat.style_context().add_class("active"); let tab_trace = Button::with_label("轨迹"); tab_trace.style_context().add_class("tab"); tabrow.pack_start(&tab_chat, false, false, 0); tabrow.pack_start(&tab_trace, false, false, 0); chat_top.pack_start(&tabrow, false, false, 0); chat_page.pack_start(&chat_top, false, false, 0);
    let chat_scroll = ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>); chat_scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic); chat_scroll.set_vexpand(true); let chat_box = GBox::new(Orientation::Vertical, 4); chat_box.set_margin_start(68); chat_box.set_margin_end(56); chat_box.set_margin_top(14); chat_box.set_margin_bottom(14); chat_scroll.add(&chat_box); chat_page.pack_start(&chat_scroll, true, true, 0);
    // 输入区
    let input_wrap = GBox::new(Orientation::Vertical, 6); input_wrap.set_margin_start(58); input_wrap.set_margin_end(48); input_wrap.set_margin_bottom(6);
    let inputbox = GBox::new(Orientation::Vertical, 4); inputbox.style_context().add_class("inputbox"); let input = TextView::new(); input.set_wrap_mode(gtk::WrapMode::WordChar); input.set_size_request(-1, 46); input.set_margin_top(8); input.set_margin_start(12); input.set_margin_end(12); input.style_context().add_class("msginput"); let input_hint = lbl("给智能体发消息", "sub"); input_hint.set_halign(Align::Start); input_hint.set_margin_start(14); input_hint.set_margin_top(8); let ov = Overlay::new(); ov.add(&input); ov.add_overlay(&input_hint); input_hint.set_can_focus(false); inputbox.pack_start(&ov, false, false, 0);
    let inrow = GBox::new(Orientation::Horizontal, 4); inrow.set_margin_start(8); inrow.set_margin_end(8); inrow.set_margin_bottom(8); let b_plus = Button::with_label("＋"); b_plus.style_context().add_class("chip"); let access = Button::with_label("◎ Full access  ⌄"); access.style_context().add_class("chip"); let model_btn = Button::with_label("deepseek-chat  ⌄"); model_btn.style_context().add_class("chip"); let status_lbl = lbl("就绪", "meta"); status_lbl.set_hexpand(true); status_lbl.set_halign(Align::End); let send = Button::with_label("↑"); send.style_context().add_class("sendbtn"); inrow.pack_start(&b_plus, false, false, 0); inrow.pack_start(&access, false, false, 0); inrow.pack_start(&status_lbl, true, true, 0); inrow.pack_start(&model_btn, false, false, 0); inrow.pack_start(&send, false, false, 0); inputbox.pack_start(&inrow, false, false, 0); input_wrap.pack_start(&inputbox, false, false, 0); chat_page.pack_start(&input_wrap, false, false, 0);
    let footer_lbl = lbl("就绪", "footer"); footer_lbl.set_halign(Align::Center); footer_lbl.set_margin_bottom(8); chat_page.pack_start(&footer_lbl, false, false, 0); stack.add_named(&chat_page, "chat");
    // 插件市场页
    let pl_scroll = ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>); pl_scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic); let pl_wrap = GBox::new(Orientation::Vertical, 12); pl_wrap.set_margin_top(22); pl_wrap.set_margin_bottom(24); pl_wrap.set_margin_start(28); pl_wrap.set_margin_end(26); let pt = lbl("插件市场", "h2"); pt.set_halign(Align::Start); let ps = lbl("参考 DSH Community Market / dsh-market / awesome-dsh-plugin 生态；点击安装会调用官方 dsh plugin add 命令。", "sub"); ps.set_halign(Align::Start); pl_wrap.pack_start(&pt, false, false, 0); pl_wrap.pack_start(&ps, false, false, 0); let plugins_box = GBox::new(Orientation::Vertical, 10); pl_wrap.pack_start(&plugins_box, false, false, 0); pl_scroll.add(&pl_wrap); stack.add_named(&pl_scroll, "plugins");
    // 设置页
    let st_scroll = ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>); st_scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic); let st_wrap = GBox::new(Orientation::Vertical, 12); st_wrap.set_margin_top(22); st_wrap.set_margin_bottom(24); st_wrap.set_margin_start(28); st_wrap.set_margin_end(26); let stt = lbl("设置", "h2"); stt.set_halign(Align::Start); let sts = lbl("DeepSeek Harness Desktop Linux 原生版 · 纯 Rust + GTK3 · 参考 anywhere-labs/dsh-desktop 与官方 deepseek-ai/deepseek-harness", "sub"); sts.set_halign(Align::Start); sts.set_line_wrap(true); st_wrap.pack_start(&stt, false, false, 0); st_wrap.pack_start(&sts, false, false, 0); let settings_box = GBox::new(Orientation::Vertical, 10); st_wrap.pack_start(&settings_box, false, false, 0); st_scroll.add(&st_wrap); stack.add_named(&st_scroll, "settings");
    let ws_label = RefCell::new(None::<Label>);
    let app = Rc::new(App { win: win.clone(), stack: stack.clone(), cfg: RefCell::new(cfg.clone()), sessions: RefCell::new(sessions), current: RefCell::new(0), sess_box: sess_box.clone(), ws_label, chat_box: chat_box.clone(), chat_scroll: chat_scroll.clone(), title_lbl: title_lbl.clone(), meta_lbl: meta_lbl.clone(), tab_btn_chat: tab_chat.clone(), tab_btn_trace: tab_trace.clone(), input: input.clone(), input_hint: input_hint.clone(), model_btn: model_btn.clone(), status_lbl: status_lbl.clone(), footer_lbl: footer_lbl.clone(), trace_mode: RefCell::new(false), busy: RefCell::new(false), pending: Arc::new(Mutex::new(None)), sidebar: sidebar.clone(), plugins_box, settings_box, log_view: TextView::new() });
    // 事件绑定
    { let ap = app.clone(); let ih = input_hint.clone(); input.buffer().unwrap().connect_changed(move |b| { let _ = ih.set_visible(b.text(&b.start_iter(), &b.end_iter(), false).map(|g| g.trim().is_empty()).unwrap_or(true)); let _ = &ap; }); }
    { let ap = app.clone(); send.connect_clicked(move |_| ap.send()); }
    { let ap = app.clone(); input.connect_key_press_event(move |_, ev| { if *ev.keyval() == 0xff0d && !ev.state().contains(gtk::gdk::ModifierType::SHIFT_MASK) { ap.send(); return gtk::glib::Propagation::Stop; } gtk::glib::Propagation::Proceed }); }
    { let ap = app.clone(); newbtn.connect_clicked(move |_| { ap.new_session(); }); }
    { let ap = app.clone(); tab_chat.connect_clicked(move |_| { *ap.trace_mode.borrow_mut() = false; ap.tab_btn_chat.style_context().add_class("active"); ap.tab_btn_trace.style_context().remove_class("active"); ap.refresh_chat(); }); }
    { let ap = app.clone(); tab_trace.connect_clicked(move |_| { *ap.trace_mode.borrow_mut() = true; ap.tab_btn_trace.style_context().add_class("active"); ap.tab_btn_chat.style_context().remove_class("active"); ap.refresh_chat(); }); }
    { let ap = app.clone(); logbtn.connect_clicked(move |_| { *ap.trace_mode.borrow_mut() = true; ap.tab_btn_trace.style_context().add_class("active"); ap.tab_btn_chat.style_context().remove_class("active"); ap.refresh_chat(); }); }
    { let ap = app.clone(); b_market.connect_clicked(move |_| { ap.stack.set_visible_child_name("plugins"); ap.rebuild_plugins(); }); }
    { let ap = app.clone(); b_settings.connect_clicked(move |_| { ap.stack.set_visible_child_name("settings"); ap.rebuild_settings(); }); }
    { let ap = app.clone(); model_btn.connect_clicked(move |_| { let cur = ap.cfg.borrow().model.clone(); let next = if cur == "dsh-agent" { "deepseek-chat".to_string() } else if cur == "deepseek-chat" { "deepseek-reasoner".to_string() } else { "dsh-agent".to_string() }; ap.cfg.borrow_mut().model = next; save_cfg(&ap.cfg.borrow()); ap.update_footer(); }); }
    { let ap = app.clone(); b_plus.connect_clicked(move |_| { let st = ap.status_lbl.clone(); st.set_text("提示：在设置中配置 API Key 或选择 dsh-agent 模式"); }); }
    let _ = (&app.sidebar, &app.log_view);
    app.rebuild_sidebar(); app.refresh_chat(); app.update_footer(); win.connect_destroy(|_| gtk::main_quit()); win.show_all(); gtk::main();
}
