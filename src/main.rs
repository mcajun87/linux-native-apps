//! DeepSeek Harness Desktop · Linux 原生版 6.1.0（纯 Rust + GTK3）
//! 外观与信息架构依据官方仓库 deepseek-ai/deepseek-harness 的 apps/desktop 与 packages/client
//! （ui-sidebar / ui-brand-official / ui-chat / ui-conversation / ui-schedule / ui-skill / ui-plugin-market）。
//! 参考 dsh-tauri/deepseek-harness-desktop 与 dataelement/dsh-desktop 的插件 / 档案 / 模型配置思路。
//! v6.0.0 并入 AustinPerfect/Fusion (Mars 0.8.3) 多模型协作工作台能力。
//! v6.1.0 补齐 Fusion 的真实额度查询（Codex app-server / agy usage --json）与按需内置浏览器（纯 Rust 原生文字视图）。
//! 纯 Rust + GTK3 原生实现：无 Electron、无 Tauri、无 WebView/WebKit、无 Python、不加载网页。
mod browser;
mod fusion;
mod usage;
mod agent;

use gtk::prelude::*;
use gtk::{Align, Box as GBox, Button, CheckButton, ComboBoxText, Entry, FileChooserAction,
          FileChooserDialog, Image, Label, Orientation, Overlay, Popover, ProgressBar,
          ScrolledWindow, Stack, TextView, Window, WrapMode};
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::fs;
use std::path::PathBuf;
use std::os::unix::fs::PermissionsExt;
use std::process::Command;
use std::rc::Rc;
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

const VERSION: &str = "7.0.1";

fn home_dir() -> PathBuf { PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| "/home/user".into())) }
fn cfg_dir() -> PathBuf { home_dir().join(".config/deepseek-harness-native") }
fn cfg_path() -> PathBuf { cfg_dir().join("config.json") }
fn data_dir() -> PathBuf { home_dir().join(".local/share/deepseek-harness-native") }
fn tasks_path() -> PathBuf { cfg_dir().join("tasks.json") }
fn memory_path() -> PathBuf { cfg_dir().join("memory.json") }
fn skills_path() -> PathBuf { cfg_dir().join("skills.json") }
fn run_cmd(prog: &str, args: &[&str]) -> String {
    match Command::new(prog).args(args).env("LC_ALL", "C").output() {
        Ok(o) => { let mut s = String::from_utf8_lossy(&o.stdout).to_string(); if s.trim().is_empty() { s = String::from_utf8_lossy(&o.stderr).to_string(); } s }
        Err(e) => format!("未找到 {}：{}", prog, e),
    }
}
fn load_json<T: for<'a> Deserialize<'a> + Default>(path: &PathBuf) -> T {
    fs::read_to_string(path).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}
fn ensure_private_dir(d: &std::path::Path) {
    let _ = fs::create_dir_all(d);
    let _ = fs::set_permissions(d, fs::Permissions::from_mode(0o700));
}
fn write_private(path: &std::path::Path, data: &str) {
    if let Some(d) = path.parent() { ensure_private_dir(d); }
    if fs::write(path, data).is_ok() {
        let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o600));
    }
}
fn save_json<T: Serialize>(path: &PathBuf, v: &T) {
    write_private(path, &serde_json::to_string_pretty(v).unwrap_or_default());
}

fn d_base() -> String { "https://api.deepseek.com".into() }
fn d_model() -> String { "deepseek-chat".into() }
fn d_ws() -> String { std::env::var("HOME").unwrap_or_else(|_| "/home/user".into()) }
fn d_true() -> bool { true }
fn d_perm() -> String { "审批执行".into() }
fn d_mode() -> String { "标准模式".into() }

#[derive(Clone, Serialize, Deserialize)]
struct Config {
    #[serde(default)] api_key: String,
    #[serde(default = "d_base")] base_url: String,
    #[serde(default = "d_model")] model: String,
    #[serde(default = "d_ws")] workspace: String,
    #[serde(default)] workspaces: Vec<String>,
    #[serde(default = "d_perm")] permission: String,
    #[serde(default = "d_mode")] mode: String,
    #[serde(default = "d_true")] memory_enabled: bool,
    #[serde(default)] use_account: bool,
    #[serde(default)] account_token: String,
    #[serde(default)] account_name: String,
    #[serde(default)] account_contact: String,
    #[serde(default)] account_models: Vec<(String, String)>,
}
impl Default for Config {
    fn default() -> Self {
        Config { api_key: std::env::var("DEEPSEEK_API_KEY").unwrap_or_default(), base_url: d_base(), model: d_model(),
                 workspace: d_ws(), workspaces: vec![d_ws()], permission: "审批执行".into(), mode: d_mode(), memory_enabled: true,
                 use_account: false, account_token: String::new(), account_name: String::new(), account_contact: String::new(), account_models: Vec::new() }
    }
}
fn load_cfg() -> Config {
    let mut c: Config = fs::read_to_string(cfg_path()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    if c.workspaces.is_empty() { c.workspaces.push(c.workspace.clone()); }
    if !c.workspaces.contains(&c.workspace) { c.workspaces.insert(0, c.workspace.clone()); }
    c
}
fn save_cfg(c: &Config) { save_json(&cfg_path(), c); }

#[derive(Clone, Serialize, Deserialize)]
struct Msg {
    role: String,
    content: String,
    #[serde(default)] thought: String,
    #[serde(default)] error: String,
    #[serde(default)] code: String,
    #[serde(default)] trace: String,
}
#[derive(Clone, Serialize, Deserialize)]
struct Session {
    id: String, title: String, workspace: String, created: String,
    #[serde(default)] messages: Vec<Msg>,
}
fn new_session(ws: &str) -> Session {
    Session { id: chrono::Local::now().format("%Y%m%d-%H%M%S%.3f").to_string(), title: "新对话".into(),
              workspace: ws.to_string(), created: chrono::Local::now().format("%Y-%m-%d %H:%M").to_string(), messages: vec![] }
}
fn load_sessions(cfg: &Config) -> Vec<Session> {
    fs::read_to_string(data_dir().join("sessions.json")).ok().and_then(|s| serde_json::from_str::<Vec<Session>>(&s).ok())
        .filter(|v| !v.is_empty()).unwrap_or_else(|| vec![new_session(&cfg.workspace)])
}
fn save_sessions(s: &[Session]) { save_json(&data_dir().join("sessions.json"), &s.to_vec()); }

#[derive(Clone, Serialize, Deserialize, Default)]
struct Task { #[serde(default)] id: String, #[serde(default)] name: String, #[serde(default)] prompt: String,
               #[serde(default)] schedule: String, #[serde(default)] enabled: bool, #[serde(default)] last_run: String }
#[derive(Clone, Serialize, Deserialize)]
struct MemItem { #[serde(default)] text: String, #[serde(default)] created: String }
#[derive(Clone, Serialize, Deserialize, Default)]
struct SkillItem { #[serde(default)] name: String, #[serde(default)] path: String, #[serde(default)] desc: String }

/// 显示名：对齐官方桌面端界面中的模型名称；实际请求仍发送标准 API 模型 ID。
fn model_display(m: &str) -> String {
    match m {
        "deepseek-chat" | "DeepSeek-V4.1-Flash High" => "DeepSeek-V4.1-Flash High".into(),
        "deepseek-reasoner" | "DeepSeek-V4.1-Thinking High" => "DeepSeek-V4.1-Thinking High".into(),
        "deepseek-flash" => "DeepSeek-V4.1-Flash-1214".into(),
        "dsh-agent" => "dsh-agent".into(),
        other => other.into(),
    }
}
fn model_api_id(m: &str) -> String {
    match m {
        "DeepSeek-V4.1-Flash High" => "deepseek-chat".into(),
        "DeepSeek-V4.1-Thinking High" => "deepseek-reasoner".into(),
        other => other.into(),
    }
}
fn ws_display(w: &str) -> String {
    let h = home_dir().display().to_string();
    let short = w.replace(&h, "~");
    if short == "~" { home_dir().file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or(short) } else { short }
}
fn chars_of(s: &str) -> usize { s.chars().count() }
fn est_tokens(s: &str) -> usize {
    let mut cjk = 0usize; let mut other = 0usize;
    for c in s.chars() { if c as u32 >= 0x2E80 { cjk += 1; } else { other += 1; } }
    cjk + other / 4
}
fn today() -> String { chrono::Local::now().format("%Y-%m-%d").to_string() }
fn time_ago(created: &str) -> String {
    let today = today();
    if created.starts_with(&today) { return "刚刚".into(); }
    if let Ok(dt) = chrono::NaiveDateTime::parse_from_str(created, "%Y-%m-%d %H:%M") {
        let days = (chrono::Local::now().naive_local() - dt).num_days();
        if days <= 0 { "刚刚".into() } else if days < 30 { format!("{}天", days) } else { created.get(0..10).unwrap_or("").to_string() }
    } else { "较早".into() }
}

fn apply_css() {
    let css = b"
    window { background-color: #ffffff; color: #0f1115; font-family: 'Noto Sans CJK SC','Microsoft YaHei','DejaVu Sans',sans-serif; font-size: 14px; }
    .titlebar { background-color: #f9fafb; border-bottom: 1px solid #eceef2; min-height: 34px; }
    .tbmenu { background: transparent; background-image: none; border: none; box-shadow: none; color: #3c4043; padding: 3px 8px; font-size: 12px; border-radius: 5px; }
    .tbmenu:hover { background-color: #eceef2; }
    .winbtn { background: transparent; background-image: none; border: none; box-shadow: none; color: #3c4043; padding: 2px 10px; font-size: 13px; border-radius: 0; min-height: 30px; }
    .winbtn:hover { background-color: #eceef2; }
    .side { background-color: #f9fafb; border-right: 1px solid #e9ebef; }
    .brandrow { padding: 10px 14px 4px 14px; }
    .newbtn { background-color: #ffffff; background-image: none; border: 1px solid #e3e6ea; border-radius: 10px; color: #0f1115; padding: 9px 12px; font-size: 14px; box-shadow: 0 1px 2px rgba(15,17,21,0.04); }
    .newbtn:hover { background-color: #f1f3f5; }
    .panelrow { background: transparent; background-image: none; border: none; box-shadow: none; color: #1c2026; padding: 7px 10px; border-radius: 8px; }
    .panelrow:hover { background-color: #eef1f5; }
    .panelrow.active { background-color: #e9edf3; }
    .pico { font-family: 'DejaVu Sans'; font-size: 15px; color: #4b5563; min-width: 22px; }
    .plabel { font-size: 14px; color: #1c2026; }
    .wshead { color: #7b8494; font-size: 12px; }
    .iconmini { background: transparent; background-image: none; border: none; box-shadow: none; color: #8a919e; padding: 2px 5px; border-radius: 5px; min-height: 22px; }
    .iconmini:hover { background-color: #eef1f5; color: #3c4043; }
    .wsbtn { background: transparent; background-image: none; border: none; box-shadow: none; color: #2a2f37; padding: 5px 8px; border-radius: 7px; }
    .wsbtn:hover { background-color: #eef1f5; }
    .sess { background: transparent; background-image: none; border: none; box-shadow: none; color: #2a2f37; padding: 7px 10px; border-radius: 8px; }
    .sess:hover { background-color: #eef1f5; }
    .sess.active { background-color: #e9edf3; color: #0f1115; }
    .sesslabel { font-size: 13px; } .time { color: #9aa1ad; font-size: 11px; }
    .account { background: transparent; background-image: none; border: none; border-top: 1px solid #eceef2; box-shadow: none; color: #3c4043; padding: 10px 14px; border-radius: 0; }
    .account:hover { background-color: #f1f3f5; }
    .avatar { background-color: #e6ebf2; color: #536173; border-radius: 14px; min-width: 26px; min-height: 26px; font-size: 12px; font-weight: 700; }
    .main { background-color: #ffffff; }
    .chathead { padding: 14px 28px 0 28px; }
    .title { color: #0f1115; font-size: 17px; font-weight: 700; }
    .meta { color: #8a919e; font-size: 12px; }
    .modelink { background: transparent; background-image: none; border: none; box-shadow: none; color: #6b7280; padding: 2px 6px; font-size: 12px; border-radius: 6px; }
    .modelink:hover { background-color: #f1f3f5; }
    .tabrow { padding: 6px 28px 0 28px; border-bottom: 1px solid #f1f2f4; }
    .tab { background: transparent; background-image: none; border: none; box-shadow: none; border-bottom: 2px solid transparent; color: #6b7280; padding: 7px 3px 8px 3px; border-radius: 0; font-size: 14px; }
    .tab:hover { color: #1c2026; }
    .tab.active { color: #4176e6; border-bottom-color: #4176e6; font-weight: 700; }
    .chatscroll, .chatscroll viewport { background-color: #ffffff; }
    scrolledwindow { background-color: #ffffff; }
    viewport { background-color: #ffffff; }
    .sidescroll, .sidescroll viewport { background-color: #f9fafb; }
    .panelscroll, .panelscroll viewport { background-color: #ffffff; }
    .panelscrollbox { background-color: #ffffff; padding: 24px 34px 26px 34px; }
    .subscrollbox { background-color: #ffffff; padding: 16px 34px 16px 34px; }
    .logscroll, .logscroll viewport { background-color: #ffffff; }
    button:focus { outline-style: none; }
    .chatbox { background-color: #ffffff; padding: 16px 56px 14px 66px; }
    .userbubble { background-color: #e4edff; color: #0f1115; border-radius: 14px; padding: 11px 15px; font-size: 14px; }
    .assistant { color: #1a1d22; font-size: 14px; }
    .think { color: #7b8494; font-size: 13px; }
    .aidone { color: #8a919e; font-size: 12px; }
    .failrow { color: #e5484d; font-size: 13px; }
    .failcode { color: #9aa1ad; font-size: 11px; }
    .dividerline { background-color: #eef0f3; min-height: 1px; }
    .chip { background: transparent; background-image: none; border: none; box-shadow: none; color: #6b7280; font-size: 12px; padding: 4px 7px; border-radius: 8px; }
    .chip:hover { background-color: #f1f3f5; color: #1c2026; }
    .composerwrap { padding: 6px 28px 4px 28px; }
    .inputbox { background-color: #ffffff; border: 1px solid #e1e4e8; border-radius: 18px; box-shadow: 0 2px 8px rgba(15,17,21,0.05); }
    .inputbox:focus-within { border-color: #b9c9ea; }
    textview.msginput, textview.msginput text { background-color: #ffffff; background-image: none; color: #0f1115; font-size: 14px; }
    .hint { color: #9aa1ad; font-size: 14px; }
    .roundbtn { background: transparent; background-image: none; border: 1px solid #e3e6ea; box-shadow: none; border-radius: 16px; min-width: 28px; min-height: 28px; padding: 0; color: #4b5563; font-size: 16px; }
    .roundbtn:hover { background-color: #f1f3f5; }
    .composerchip { background: transparent; background-image: none; border: none; box-shadow: none; color: #4b5563; font-size: 13px; padding: 5px 8px; border-radius: 8px; }
    .composerchip:hover { background-color: #f1f3f5; }
    .pillblue { background-color: #e8f1ff; color: #4176e6; font-size: 11px; font-weight: 700; padding: 3px 8px; border-radius: 9px; }
    .sendbtn { background-color: #8fb6f8; background-image: none; border: none; box-shadow: none; border-radius: 17px; color: #ffffff; font-size: 18px; font-weight: 700; min-width: 34px; min-height: 34px; padding: 0; }
    .sendbtn:hover { background-color: #4176e6; }
    .footer { color: #9aa1ad; font-size: 11px; }
    .membtn { background-color: #0f1115; background-image: none; border: none; box-shadow: 0 4px 14px rgba(15,17,21,0.28); border-radius: 20px; color: #ffffff; padding: 8px 15px; font-size: 13px; }
    .membtn:hover { background-color: #262b33; }
    .pinkdot { color: #ff8fb3; font-size: 13px; }
    .h2 { font-size: 23px; font-weight: 700; color: #0f1115; }
    .h3 { font-size: 15px; font-weight: 700; color: #0f1115; }
    .sub { font-size: 13px; color: #6b7280; }
    .section { color: #7b8494; font-size: 12px; font-weight: 600; }
    .card { background-color: #ffffff; border: 1px solid #e6e8ec; border-radius: 12px; }
    .rowcard { background-color: #ffffff; border: 1px solid #e6e8ec; border-radius: 10px; padding: 12px 14px; }
    .rowcard:hover { background-color: #fafbfc; }
    .tagok { background-color: #e8f7ee; color: #1a8f4a; font-size: 11px; font-weight: 700; padding: 3px 8px; border-radius: 8px; }
    .taggray { background-color: #f1f3f5; color: #6b7280; font-size: 11px; padding: 3px 8px; border-radius: 8px; }
    .tagred { background-color: #fdecec; color: #d93a3f; font-size: 11px; font-weight: 700; padding: 3px 8px; border-radius: 8px; }
    .accent { background-color: #4176e6; background-image: none; border: none; box-shadow: none; border-radius: 9px; color: #ffffff; padding: 8px 16px; font-weight: 600; }
    .accent:hover { background-color: #3366d6; }
    .pill { background-color: #ffffff; background-image: none; border: 1px solid #dfe2e7; border-radius: 9px; color: #2a2f37; padding: 8px 14px; }
    .pill:hover { background-color: #f6f7f9; }
    .danger { background-color: #ffffff; background-image: none; border: 1px solid #f3c9ca; border-radius: 8px; color: #d93a3f; padding: 5px 10px; font-size: 12px; }
    .danger:hover { background-color: #fdf2f2; }
    entry { background-color: #ffffff; color: #0f1115; border: 1px solid #dfe2e7; border-radius: 9px; padding: 8px 10px; box-shadow: none; }
    entry:focus { border-color: #7ea6f2; box-shadow: 0 0 0 2px rgba(65,118,230,0.14); }
    .combo { background-color: #ffffff; background-image: none; border: 1px solid #dfe2e7; border-radius: 9px; color: #0f1115; padding: 6px 8px; }
    checkbutton { color: #2a2f37; }
    textview.logview, textview.logview text { background-color: #f9fafb; color: #2a2f37; font-family: 'DejaVu Sans Mono',monospace; font-size: 12px; }
    .logframe { border: 1px solid #e6e8ec; border-radius: 10px; background-color: #f9fafb; }
    progressbar trough { background-color: #eef0f3; border-radius: 5px; min-height: 9px; border: none; }
    progressbar progress { background-color: #4176e6; border-radius: 5px; min-height: 9px; border: none; }
    .pop { background-color: #ffffff; border: 1px solid #e1e4e8; border-radius: 10px; padding: 5px; box-shadow: 0 8px 24px rgba(15,17,21,0.14); }
    .pop button { background: transparent; background-image: none; border: none; box-shadow: none; color: #1c2026; padding: 7px 10px; border-radius: 6px; font-size: 13px; }
    .pop button:hover { background-color: #f1f3f5; }
    .pop button.active { background-color: #e8f1ff; color: #4176e6; font-weight: 700; }
    .suggest { background-color: #ffffff; background-image: none; border: 1px solid #e3e6ea; border-radius: 12px; color: #2a2f37; padding: 9px 14px; font-size: 13px; }
    .suggest:hover { background-color: #f6f8fb; border-color: #c9d8f5; }
    .teamcard { background-color: #f9fafb; border: 1px solid #e6e8ec; border-radius: 10px; padding: 14px 16px; }
    .fusionnode { background-color: #f9fafb; border: 1px solid #e6e8ec; border-radius: 10px; padding: 12px; }
    .fusionnode:hover { border-color: #c9d8f5; }
    .fusioninputwrap { border: 1px solid #e1e4e8; border-radius: 10px; background-color: #ffffff; }
    textview.fusioninput, textview.fusioninput text { background-color: #ffffff; color: #0f1115; font-size: 14px; }
    .tagblue { background-color: #e8f1ff; color: #2160d8; font-size: 11px; font-weight: 700; padding: 3px 8px; border-radius: 8px; }
    .tagamber { background-color: #fff2dd; color: #b45309; font-size: 11px; font-weight: 700; padding: 3px 8px; border-radius: 8px; }
    .linkbtn { background-color: transparent; background-image: none; border: none; box-shadow: none; color: #4176e6; font-size: 12px; padding: 4px 7px; border-radius: 7px; }
    .linkbtn:hover { background-color: #eef4ff; }
    .quota-row { background-color: #f9fafb; border: 1px solid #e6e8ec; border-radius: 10px; padding: 10px 12px; }
    .quota-num { font-size: 20px; font-weight: 700; color: #0f1115; }
    .quota-danger { color: #d93a3f; font-weight: 700; }
    .quota-warn { color: #b45309; font-weight: 700; }
    .quota-ok { color: #1a8f4a; font-weight: 700; }
    .quota-meta { color: #8a919e; font-size: 11px; }
    .browserbar { background-color: #f9fafb; border-bottom: 1px solid #eceef2; }
    .browserhead { background-color: #ffffff; border-bottom: 1px solid #f1f2f4; }
    .browser-title { font-size: 18px; font-weight: 700; color: #0f1115; }
    .browser-url { color: #7b8494; font-size: 12px; }
    .browser-status { color: #6b7280; font-size: 12px; }
    .browserscroll, .browserscroll viewport { background-color: #ffffff; }
    textview.browserpage, textview.browserpage text { background-color: #ffffff; color: #1a1d22; font-family: 'Noto Sans CJK SC','Source Han Sans SC','Microsoft YaHei','DejaVu Sans',sans-serif; font-size: 15px; }
    ";
    if let Some(s) = gtk::gdk::Screen::default() {
        let p = gtk::CssProvider::new();
        let _ = p.load_from_data(css);
        gtk::StyleContext::add_provider_for_screen(&s, &p, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
    }
}
fn asset_path(name: &str) -> String {
    let mut cands: Vec<PathBuf> = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            cands.push(dir.join("assets").join(name));
            cands.push(dir.join("../share/deepseek-harness-native").join(name));
        }
    }
    cands.push(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets").join(name));
    for c in cands { if c.exists() { return c.display().to_string(); } }
    format!("{}/assets/{}", env!("CARGO_MANIFEST_DIR"), name)
}
fn img(path: &str, w: i32, h: i32) -> Image {
    match gtk::gdk_pixbuf::Pixbuf::from_file_at_scale(path, w, h, true) {
        Ok(pb) => Image::from_pixbuf(Some(&pb)),
        Err(_) => Image::from_icon_name(Some("image-missing"), gtk::IconSize::LargeToolbar),
    }
}
fn lbl(t: &str, c: &str) -> Label { let l = Label::new(Some(t)); l.style_context().add_class(c); l }
fn row_button(icon: &str, text: &str, class: &str) -> Button {
    let b = Button::new(); b.style_context().add_class(class);
    let h = GBox::new(Orientation::Horizontal, 8); h.set_halign(Align::Start);
    h.pack_start(&lbl(icon, "pico"), false, false, 0);
    h.pack_start(&lbl(text, "plabel"), false, false, 0);
    b.add(&h); b
}
fn hbox_space() -> GBox { let s = GBox::new(Orientation::Horizontal, 0); s.set_hexpand(true); s }

fn dsh_plugins_path() -> PathBuf { cfg_dir().join("plugins.json") }
fn load_installed_plugins() -> Vec<String> { load_json::<Vec<String>>(&dsh_plugins_path()) }
fn save_installed_plugins(v: &Vec<String>) { save_json(&dsh_plugins_path(), v); }

#[derive(Clone)]
struct MarketItem { slug: String, name: String, desc: String, stars: i64, category: String, package: String, install_hint: String, homepage: String, version: String, platforms: String, raw_detail: String }
fn market_desc(v: &serde_json::Value) -> String {
    if let Some(s) = v.as_str() { return s.to_string(); }
    if let Some(s) = v.get("zh").and_then(|x| x.as_str()) { if !s.is_empty() { return s.to_string(); } }
    v.get("en").and_then(|x| x.as_str()).unwrap_or("").to_string()
}
fn parse_market_item(v: &serde_json::Value) -> MarketItem {
    let slug = v.get("slug").and_then(|x| x.as_str()).unwrap_or("").to_string();
    let name = v.get("name").and_then(|x| x.as_str()).unwrap_or(&slug).to_string();
    let desc = v.get("description").map(market_desc).unwrap_or_default();
    let stars = v.get("stars").and_then(|x| x.as_i64()).unwrap_or(0);
    let category = v.get("category").and_then(|x| x.as_str()).unwrap_or("").to_string();
    let package = v.pointer("/source/packageName").and_then(|x| x.as_str()).unwrap_or(&slug).to_string();
    let install_hint = v.get("installHint").and_then(|x| x.as_str()).unwrap_or("").to_string();
    let homepage = v.get("homepage").and_then(|x| x.as_str()).unwrap_or("").to_string();
    let version = v.pointer("/source/version").and_then(|x| x.as_str()).unwrap_or("").to_string();
    let platforms = v.get("platforms").and_then(|x| x.as_array()).map(|a| a.iter().filter_map(|x| x.as_str()).collect::<Vec<_>>().join(", ")).unwrap_or_default();
    let raw_detail = serde_json::to_string_pretty(v).unwrap_or_default();
    MarketItem { slug, name, desc, stars, category, package, install_hint, homepage, version, platforms, raw_detail }
}
fn cordis_search_api(q: &str) -> Result<(Vec<MarketItem>, String), String> {
    let url = format!("https://cordis.run/api/v1/plugins?q={}&platform=web&limit=50", urlencode(q));
    let out = Command::new("curl").args(["-sS", "--max-time", "15", "-f", "-A", "deepseek-harness-native/6.0 (Linux; Rust GTK3)", &url]).output()
        .map_err(|e| format!("无法启动 curl：{}", e))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(format!("cordis.run API 请求失败：{}", err.trim().chars().take(180).collect::<String>()));
    }
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    let v: serde_json::Value = serde_json::from_str(&text).map_err(|e| format!("解析失败：{}", e))?;
    let items = v.get("items").and_then(|x| x.as_array()).cloned().unwrap_or_default();
    let count = v.get("count").and_then(|x| x.as_i64()).unwrap_or(items.len() as i64);
    let rev = v.get("catalogRevision").and_then(|x| x.as_str()).unwrap_or("").to_string();
    Ok((items.iter().map(parse_market_item).collect(), format!("cordis.run 收录匹配 {} 个（本页 {} 个） · 目录 {}", count, items.len(), rev)))
}
fn shell_single_quote(s: &str) -> String {
    let sq = char::from(39u8); let bs = char::from(92u8);
    let rep = format!("{sq}{bs}{sq}{sq}");
    format!("{sq}{}{sq}", s.replace(sq, &rep))
}
fn urlencode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b { b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char), b' ' => out.push('+'), _ => out.push_str(&format!("%{:02X}", b)) }
    }
    out
}

struct App {
    win: Window, panel_stack: Stack, view_stack: Stack,
    cfg: RefCell<Config>, sessions: RefCell<Vec<Session>>, current: RefCell<usize>,
    tasks: RefCell<Vec<Task>>, memories: RefCell<Vec<MemItem>>, skills: RefCell<Vec<SkillItem>>,
    sess_box: GBox, search_entry: Entry, panel_btns: RefCell<Vec<(String, Button)>>,
    chat_box: GBox, chat_scroll: ScrolledWindow, title_lbl: Label, meta_btn: Button,
    tab_btns: Vec<(String, Button)>, input: TextView, input_hint: Label, model_btn: Button, perm_btn: Button, footer_lbl: Label,
    trace_view: TextView, context_box: GBox, team_box: GBox,
    plugins_box: GBox, schedule_box: GBox, skills_box: GBox, memory_box: GBox, settings_box: GBox, panel_context_box: GBox,
    fusion_box: GBox, fusion: RefCell<fusion::FusionSettings>, fusion_busy: RefCell<bool>,
    fusion_pending: Arc<Mutex<Option<fusion::FusionRun>>>, fusion_draft: RefCell<String>,
    usage: RefCell<Option<usage::UsageSnapshot>>, usage_busy: RefCell<bool>,
    usage_pending: Arc<Mutex<Option<usage::UsageSnapshot>>>,
    state_text: RefCell<String>, busy: RefCell<bool>,
    pending: Arc<Mutex<Option<Result<(String, String), (String, String)>>>>,
    agent_events: Arc<Mutex<Option<mpsc::Receiver<agent::AgentEvent>>>>,
    account_lbl: Label,
}

impl App {
    fn cur(&self) -> usize { (*self.current.borrow()).min(self.sessions.borrow().len().saturating_sub(1)) }
    fn cur_session(&self) -> Session { self.sessions.borrow()[self.cur()].clone() }
    fn persist_sessions(&self) { save_sessions(&self.sessions.borrow()); }
    fn persist_cfg(&self) { save_cfg(&self.cfg.borrow()); }

    fn show_panel(&self, name: &str) {
        self.panel_stack.set_visible_child_name(name);
        for (n, b) in self.panel_btns.borrow().iter() {
            if n == name { b.style_context().add_class("active"); } else { b.style_context().remove_class("active"); }
        }
        match name {
            "plugins" => self.rebuild_plugins(),
            "fusion" => { self.rebuild_fusion(); if self.usage.borrow().is_none() && !*self.usage_busy.borrow() { self.refresh_usage(false); } }
            "schedule" => self.rebuild_schedule(),
            "context" => { self.rebuild_panel_context(); self.rebuild_context_views(); }
            "skills" => self.rebuild_skills(),
            "memory" => self.rebuild_memory(),
            "settings" => self.rebuild_settings(),
            "chat" => { self.refresh_chat(); self.update_footer(); }
            _ => {}
        }
    }

    fn rebuild_sidebar(&self) {
        for ch in self.sess_box.children() { self.sess_box.remove(&ch); }
        let cur = self.cur();
        let query = self.search_entry.text().to_string().trim().to_lowercase();
        let sessions = self.sessions.borrow().clone();
        let cfg = self.cfg.borrow().clone();
        let ap = self as *const App as usize;
        let build_group = |ws: &str, group_title: &str, title_ws: bool, sess_box: &GBox| {
            let list: Vec<(usize, Session)> = sessions.iter().enumerate()
                .filter(|(_, s)| s.workspace == ws && (query.is_empty() || s.title.to_lowercase().contains(&query))).map(|(i, s)| (i, s.clone())).collect();
            if list.is_empty() && !title_ws { return; }
            let hb = Button::new(); hb.style_context().add_class("wsbtn");
            let hh = GBox::new(Orientation::Horizontal, 6); hh.set_halign(Align::Start);
            hh.pack_start(&lbl("▾", "meta"), false, false, 0);
            hh.pack_start(&lbl("▱", "pico"), false, false, 0);
            let wl = lbl(group_title, ""); wl.set_ellipsize(gtk::pango::EllipsizeMode::End); wl.set_max_width_chars(22);
            hh.pack_start(&wl, false, false, 0);
            hb.add(&hh);
            let ws_owned = ws.to_string();
            let ap2 = ap;
            hb.connect_clicked(move |_| {
                let app = unsafe { &*(ap2 as *const App) };
                { let mut c = app.cfg.borrow_mut(); c.workspace = ws_owned.clone(); save_cfg(&c); }
                app.show_panel("chat"); app.rebuild_sidebar(); app.update_footer();
            });
            sess_box.pack_start(&hb, false, false, 0);
            if title_ws && list.is_empty() { let empty = lbl("  暂无会话", "meta"); empty.set_halign(Align::Start); empty.set_margin_start(26); empty.set_margin_top(2); empty.set_margin_bottom(4); sess_box.pack_start(&empty, false, false, 0); }
            for (idx, s) in list {
                let sb = Button::new(); sb.style_context().add_class("sess");
                if idx == cur { sb.style_context().add_class("active"); }
                let hh = GBox::new(Orientation::Horizontal, 6);
                let t = lbl(&s.title, "sesslabel"); t.set_ellipsize(gtk::pango::EllipsizeMode::End); t.set_max_width_chars(21); t.set_xalign(0.0); t.set_hexpand(true);
                let tm = lbl(&time_ago(&s.created), "time");
                hh.pack_start(&t, true, true, 0); hh.pack_end(&tm, false, false, 0);
                sb.add(&hh);
                let ap3 = ap;
                sb.connect_clicked(move |_| {
                    let app = unsafe { &*(ap3 as *const App) };
                    *app.current.borrow_mut() = idx;
                    app.show_panel("chat"); app.rebuild_sidebar();
                });
                sess_box.pack_start(&sb, false, false, 0);
            }
        };
        let mut ordered = vec![cfg.workspace.clone()];
        for w in &cfg.workspaces { if !ordered.contains(w) { ordered.push(w.clone()); } }
        for w in &ordered {
            build_group(w, &ws_display(w), true, &self.sess_box);
        }
        let leftover: Vec<(usize, Session)> = sessions.iter().enumerate().filter(|(_, s)| !ordered.contains(&s.workspace)).map(|(i, s)| (i, s.clone())).collect();
        if !leftover.is_empty() {
            let hb = Button::new(); hb.style_context().add_class("wsbtn");
            let hh = GBox::new(Orientation::Horizontal, 6); hh.set_halign(Align::Start);
            hh.pack_start(&lbl("▾", "meta"), false, false, 0);
            hh.pack_start(&lbl("▱", "pico"), false, false, 0);
            hh.pack_start(&lbl("未分组", ""), false, false, 0);
            hb.add(&hh); self.sess_box.pack_start(&hb, false, false, 0);
            for (idx, s) in leftover {
                if !query.is_empty() && !s.title.to_lowercase().contains(&query) { continue; }
                let sb = Button::new(); sb.style_context().add_class("sess"); if idx == cur { sb.style_context().add_class("active"); }
                let hh = GBox::new(Orientation::Horizontal, 6);
                let t = lbl(&s.title, "sesslabel"); t.set_ellipsize(gtk::pango::EllipsizeMode::End); t.set_max_width_chars(21); t.set_xalign(0.0); t.set_hexpand(true);
                hh.pack_start(&t, true, true, 0); hh.pack_end(&lbl(&time_ago(&s.created), "time"), false, false, 0);
                sb.add(&hh);
                let ap3 = ap;
                sb.connect_clicked(move |_| { let app = unsafe { &*(ap3 as *const App) }; *app.current.borrow_mut() = idx; app.show_panel("chat"); app.rebuild_sidebar(); });
                self.sess_box.pack_start(&sb, false, false, 0);
            }
        }
        self.sess_box.show_all();
    }

    fn update_model_btn(&self) {
        let cfg = self.cfg.borrow();
        self.model_btn.set_label(&format!("{}  ⌄", model_display(&cfg.model)));
        self.perm_btn.set_label(&format!("◎ {}  ⌄", cfg.permission));
        self.meta_btn.set_label(&format!("{}  ⌄", cfg.mode));
    }

    fn refresh_chat(&self) {
        let s = self.cur_session();
        self.title_lbl.set_text(if s.title == "新对话" && s.messages.is_empty() { "新对话" } else { &s.title });
        for ch in self.chat_box.children() { self.chat_box.remove(&ch); }
        let ap = self as *const App as usize;
        if s.messages.is_empty() {
            let v = GBox::new(Orientation::Vertical, 12); v.set_valign(Align::Center); v.set_halign(Align::Center); v.set_vexpand(true);
            let icon = img(&asset_path("icon.png"), 54, 54); icon.set_halign(Align::Center); v.pack_start(&icon, false, false, 0);
            let t = lbl("有什么可以帮忙的？", "h2"); t.set_halign(Align::Center); v.pack_start(&t, false, false, 0);
            let sub = lbl("DeepSeek Harness Desktop · 纯 Rust + GTK3 原生客户端\n输入问题即可对话；左侧可管理插件、多模型协作（Fusion）、自动化任务、上下文、技能与记忆。", "sub");
            sub.set_justify(gtk::Justification::Center); sub.set_halign(Align::Center); v.pack_start(&sub, false, false, 0);
            let suggests = GBox::new(Orientation::Horizontal, 10); suggests.set_halign(Align::Center); suggests.set_margin_top(8);
            for text in ["分析当前工作区里的报错", "帮我设计一个自动化脚本", "总结这个项目的结构"] {
                let b = Button::with_label(text); b.style_context().add_class("suggest");
                let ap2 = ap; let text_owned = text.to_string();
                b.connect_clicked(move |_| {
                    let app = unsafe { &*(ap2 as *const App) };
                    app.input.buffer().unwrap().set_text(&format!("{}：", text_owned));
                    app.input.grab_focus();
                });
                suggests.pack_start(&b, false, false, 0);
            }
            v.pack_start(&suggests, false, false, 0);
            self.chat_box.pack_start(&v, false, false, 0);
        } else {
            for m in s.messages.iter() {
                if m.role == "user" {
                    let outer = GBox::new(Orientation::Vertical, 2); outer.set_margin_top(10);
                    let wrap = GBox::new(Orientation::Horizontal, 0);
                    let b = lbl(&m.content, "userbubble"); b.set_line_wrap(true); b.set_line_wrap_mode(gtk::pango::WrapMode::WordChar);
                    b.set_max_width_chars(52); b.set_xalign(0.0); b.set_halign(Align::End); b.set_selectable(true);
                    wrap.pack_end(&b, false, false, 0); outer.pack_start(&wrap, false, false, 0);
                    let meta_row = GBox::new(Orientation::Horizontal, 4); meta_row.set_halign(Align::End);
                    meta_row.pack_start(&lbl("刚刚", "meta"), false, false, 0);
                    let cp = Button::with_label("⧉"); cp.style_context().add_class("chip"); let content = m.content.clone();
                    cp.connect_clicked(move |_| { let cb = gtk::Clipboard::get(&gtk::gdk::SELECTION_CLIPBOARD); cb.set_text(&content); });
                    meta_row.pack_start(&cp, false, false, 0); outer.pack_start(&meta_row, false, false, 0);
                    self.chat_box.pack_start(&outer, false, false, 0);
                } else {
                    let v = GBox::new(Orientation::Vertical, 6); v.set_margin_top(12);
                    let ok = !m.content.is_empty() && m.error.is_empty();
                    if !m.thought.is_empty() || !m.error.is_empty() || ok {
                        let done = GBox::new(Orientation::Horizontal, 6);
                        done.pack_start(&lbl("✦", "meta"), false, false, 0);
                        done.pack_start(&lbl(if m.error.is_empty() { "已完成分析" } else { "处理失败" }, "meta"), false, false, 0);
                        v.pack_start(&done, false, false, 0);
                    }
                    if !m.thought.is_empty() {
                        let th = lbl(&m.thought, "think"); th.set_line_wrap(true); th.set_line_wrap_mode(gtk::pango::WrapMode::WordChar);
                        th.set_max_width_chars(88); th.set_xalign(0.0); th.set_halign(Align::Start); v.pack_start(&th, false, false, 0);
                    }
                    if !m.trace.is_empty() {
                        let tr = lbl(&format!("工具调用\n{}", m.trace), "think"); tr.set_line_wrap(true); tr.set_line_wrap_mode(gtk::pango::WrapMode::WordChar);
                        tr.set_max_width_chars(88); tr.set_xalign(0.0); tr.set_halign(Align::Start); v.pack_start(&tr, false, false, 0);
                    }
                    if !m.content.is_empty() {
                        let a = lbl(&m.content, "assistant"); a.set_line_wrap(true); a.set_line_wrap_mode(gtk::pango::WrapMode::WordChar);
                        a.set_max_width_chars(88); a.set_xalign(0.0); a.set_halign(Align::Start); a.set_selectable(true); v.pack_start(&a, false, false, 0);
                        let acts = GBox::new(Orientation::Horizontal, 4);
                        let cp = Button::with_label("复制"); cp.style_context().add_class("chip"); let content = m.content.clone();
                        cp.connect_clicked(move |_| { let cb = gtk::Clipboard::get(&gtk::gdk::SELECTION_CLIPBOARD); cb.set_text(&content); });
                        acts.pack_start(&cp, false, false, 0); v.pack_start(&acts, false, false, 0);
                    }
                    if !m.error.is_empty() {
                        let line = GBox::new(Orientation::Horizontal, 8); line.set_margin_top(2);
                        let msg = if m.code == "NOT_CONFIGURED" { m.error.clone() } else { format!("本轮运行失败  {}", m.error) };
                        let err = lbl(&format!("●  {}", msg), "failrow"); err.set_line_wrap(true); err.set_max_width_chars(76); err.set_xalign(0.0); err.set_hexpand(true);
                        line.pack_start(&err, true, true, 0);
                        if !m.code.is_empty() && m.code != "NOT_CONFIGURED" { line.pack_end(&lbl(&m.code, "failcode"), false, false, 0); }
                        v.pack_start(&line, false, false, 0);
                    }
                    self.chat_box.pack_start(&v, false, false, 0);
                }
            }
        }
        self.chat_box.show_all();
        { let adj = self.chat_scroll.vadjustment(); adj.set_value(adj.upper()); }
        if !s.messages.is_empty() {
            let text = s.messages.iter().map(|m| {
                let role = if m.role == "user" { "USER" } else { "ASSISTANT" };
                let mut body = m.content.clone();
                if !m.thought.is_empty() { body = format!("[THINK]\n{}\n\n{}", m.thought, body); }
                if !m.error.is_empty() { body = format!("{}\n[ERROR {}] 本轮运行失败 {}", body, m.code, m.error); }
                format!("─── {} ───\n{}", role, body.trim())
            }).collect::<Vec<_>>().join("\n\n");
            self.trace_view.buffer().unwrap().set_text(&text);
        } else {
            self.trace_view.buffer().unwrap().set_text("暂无轨迹。发送消息后这里显示完整对话、思考过程与错误码。");
        }
    }

    fn rebuild_context_views(&self) {
        for b in [&self.context_box, &self.panel_context_box] {
            for ch in b.children() { b.remove(&ch); }
            let s = self.cur_session();
            let total_chars: usize = s.messages.iter().map(|m| chars_of(&m.content) + chars_of(&m.thought) + chars_of(&m.error)).sum();
            let tokens = est_tokens(&s.messages.iter().map(|m| m.content.clone()).collect::<Vec<_>>().join(""));
            let turns = s.messages.iter().filter(|m| m.role == "user").count();
            let pct = ((tokens as f64 / 128000.0) * 100.0).min(100.0);
            let head = GBox::new(Orientation::Vertical, 4);
            let t = lbl("上下文洞察", "h3"); t.set_halign(Align::Start); head.pack_start(&t, false, false, 0);
            let sub = lbl(&format!("会话「{}」 · 工作区 {} · 估算上下文占用（按 128K 窗口）", s.title, ws_display(&s.workspace)), "sub"); sub.set_halign(Align::Start); sub.set_line_wrap(true); head.pack_start(&sub, false, false, 0);
            b.pack_start(&head, false, false, 0);
            let stats = GBox::new(Orientation::Horizontal, 10); stats.set_margin_top(4);
            for (num, label) in [(format!("{}", turns), "轮次"), (format!("{}", s.messages.len()), "消息"), (format!("~{}", tokens), "估算 tokens"), (format!("{:.1}%", pct), "上下文占用")] {
                let c = GBox::new(Orientation::Vertical, 2); c.style_context().add_class("rowcard"); c.set_size_request(140, -1);
                let n = lbl(&num, "h2"); n.set_halign(Align::Start); let l = lbl(label, "meta"); l.set_halign(Align::Start);
                c.pack_start(&n, false, false, 0); c.pack_start(&l, false, false, 0); stats.pack_start(&c, false, false, 0);
            }
            b.pack_start(&stats, false, false, 0);
            let pb = ProgressBar::new(); pb.set_fraction(pct / 100.0); pb.set_margin_top(4); b.pack_start(&pb, false, false, 0);
            let mem = lbl(&format!("总字符 {} · 长期记忆 {} 条（注入：{}）· 权限：{} · 模型：{}", total_chars, self.memories.borrow().len(), if self.cfg.borrow().memory_enabled { "开" } else { "关" }, self.cfg.borrow().permission, model_display(&self.cfg.borrow().model)), "meta");
            mem.set_halign(Align::Start); b.pack_start(&mem, false, false, 0);
            if s.messages.is_empty() {
                let empty = lbl("当前会话还没有消息。发送一条消息后，这里会显示上下文占用与逐条消息的 token 估算。", "sub"); empty.set_halign(Align::Start); empty.set_line_wrap(true); b.pack_start(&empty, false, false, 0);
            } else {
                for (i, m) in s.messages.iter().enumerate() {
                    let card = GBox::new(Orientation::Horizontal, 10); card.style_context().add_class("rowcard"); card.set_margin_top(4);
                    let tag = lbl(if m.role == "user" { "用户" } else { "助手" }, if m.role == "user" { "taggray" } else { "tagok" });
                    card.pack_start(&tag, false, false, 0);
                    let body = if !m.error.is_empty() { format!("[{}] {}", m.code, m.error) } else if m.content.is_empty() { m.thought.clone() } else { m.content.clone() };
                    let preview: String = body.chars().take(80).collect();
                    let txt = lbl(&format!("#{}  {}  ·  ~{} tokens", i + 1, preview.replace('\n', " "), est_tokens(&body)), ""); txt.set_xalign(0.0); txt.set_hexpand(true); txt.set_ellipsize(gtk::pango::EllipsizeMode::End);
                    card.pack_start(&txt, true, true, 0);
                    let n = lbl(&format!("{} 字", chars_of(&body)), "meta"); card.pack_end(&n, false, false, 0);
                    b.pack_start(&card, false, false, 0);
                }
            }
            b.show_all();
        }
    }

    fn update_footer(&self) {
        let s = self.cur_session();
        let chars: usize = s.messages.iter().map(|m| chars_of(&m.content)).sum();
        let turns = s.messages.iter().filter(|m| m.role == "user").count();
        let tokens = est_tokens(&s.messages.iter().map(|m| m.content.clone()).collect::<Vec<_>>().join(""));
        let pct = ((tokens as f64 / 128000.0) * 100.0).min(100.0);
        self.footer_lbl.set_text(&format!("{} 轮 · {} 条消息 · {}  |  输入 {} 字 · 会话 {}  |  上下文 {:.1}%",
            turns, s.messages.len(), self.state_text.borrow(), chars, self.sessions.borrow().len(), pct));
    }

    fn open_model_menu(&self, btn: &Button) {
        let pop = Popover::new(None::<&gtk::Widget>); pop.set_relative_to(Some(btn)); pop.style_context().add_class("pop");
        let vb = GBox::new(Orientation::Vertical, 2);
        let cfg = self.cfg.borrow().clone();
        let ap = self as *const App as usize;
        let mut entries: Vec<(String, String)> = vec![
            ("deepseek-chat".into(), "DeepSeek-V4.1-Flash High · API".into()),
            ("deepseek-reasoner".into(), "DeepSeek-V4.1-Thinking High · API".into()),
            ("dsh-agent".into(), "dsh-agent · 本机官方 dsh CLI".into()),
        ];
        if !cfg.account_models.is_empty() {
            for (id, name) in &cfg.account_models { entries.push((id.clone(), format!("{} · 官方账号", name))); }
        } else if cfg.use_account && !cfg.account_token.is_empty() {
            entries.push(("deepseek-flash".into(), "DeepSeek-V4.1-Flash-1214 · 官方账号".into()));
        }
        for (id, label) in entries {
            let b = Button::with_label(&label);
            if cfg.model == id { b.style_context().add_class("active"); }
            let pop2 = pop.clone(); let ap2 = ap;
            b.connect_clicked(move |_| {
                let app = unsafe { &*(ap2 as *const App) };
                app.cfg.borrow_mut().model = id.clone(); app.persist_cfg(); app.update_model_btn(); app.update_footer();
                pop2.popdown();
            });
            vb.pack_start(&b, false, false, 0);
        }
        pop.add(&vb); pop.show_all(); pop.popup();
    }
    fn open_perm_menu(&self, btn: &Button) {
        let pop = Popover::new(None::<&gtk::Widget>); pop.set_relative_to(Some(btn)); pop.style_context().add_class("pop");
        let vb = GBox::new(Orientation::Vertical, 2);
        let cur = self.cfg.borrow().permission.clone();
        let ap = self as *const App as usize;
        for p in ["审批执行", "只读", "完全权限"] {
            let b = Button::with_label(p); if cur == p { b.style_context().add_class("active"); }
            let pop2 = pop.clone(); let ap2 = ap;
            b.connect_clicked(move |_| { let app = unsafe { &*(ap2 as *const App) }; app.cfg.borrow_mut().permission = p.to_string(); app.persist_cfg(); app.update_model_btn(); pop2.popdown(); });
            vb.pack_start(&b, false, false, 0);
        }
        pop.add(&vb); pop.show_all(); pop.popup();
    }
    fn open_mode_menu(&self, btn: &Button) {
        let pop = Popover::new(None::<&gtk::Widget>); pop.set_relative_to(Some(btn)); pop.style_context().add_class("pop");
        let vb = GBox::new(Orientation::Vertical, 2);
        let cur = self.cfg.borrow().mode.clone();
        let ap = self as *const App as usize;
        for m in ["标准模式", "规划模式", "专家模式"] {
            let b = Button::with_label(m); if cur == m { b.style_context().add_class("active"); }
            let pop2 = pop.clone(); let ap2 = ap;
            b.connect_clicked(move |_| { let app = unsafe { &*(ap2 as *const App) }; app.cfg.borrow_mut().mode = m.to_string(); app.persist_cfg(); app.update_model_btn(); pop2.popdown(); });
            vb.pack_start(&b, false, false, 0);
        }
        pop.add(&vb); pop.show_all(); pop.popup();
    }

    fn switch_tab(&self, name: &str) {
        self.view_stack.set_visible_child_name(name);
        for (n, b) in self.tab_btns.iter() {
            if n == name { b.style_context().add_class("active"); } else { b.style_context().remove_class("active"); }
        }
        if name == "context" { self.rebuild_context_views(); }
        if name == "trace" { self.refresh_chat(); }
    }

    fn submit(&self, raw: String) {
        if *self.busy.borrow() { return; }
        let text = raw.trim().to_string(); if text.is_empty() { return; }
        let buf = self.input.buffer().unwrap(); buf.set_text(""); self.input_hint.set_visible(true);
        let idx = self.cur();
        {
            let mut ss = self.sessions.borrow_mut();
            let s = &mut ss[idx];
            if s.title == "新对话" { s.title = text.chars().take(18).collect(); }
            s.messages.push(Msg { role: "user".into(), content: text.clone(), thought: String::new(), error: String::new(), code: String::new(), trace: String::new() });
        }
        let low = text.to_lowercase();
        if (text.starts_with("记住") || low.starts_with("remember")) && !text.contains("不要记住") {
            let mut ms = self.memories.borrow_mut();
            ms.push(MemItem { text: text.clone(), created: chrono::Local::now().format("%Y-%m-%d %H:%M").to_string() });
            save_json(&memory_path(), &*ms);
        }
        let cfg = self.cfg.borrow().clone();
        let history: Vec<agent::ChatMsg> = self.cur_session().messages.iter().map(|m| agent::ChatMsg { role: m.role.clone(), content: m.content.clone(), thought: m.thought.clone(), error: m.error.clone() }).collect();
        let memories: Vec<String> = self.memories.borrow().iter().map(|m| m.text.clone()).collect();
        // 为流式输出先插入占位助手消息
        {
            let mut ss = self.sessions.borrow_mut();
            ss[idx].messages.push(Msg { role: "assistant".into(), content: String::new(), thought: String::new(), error: String::new(), code: String::new(), trace: String::new() });
        }
        self.persist_sessions(); self.rebuild_sidebar(); self.refresh_chat(); self.update_footer();
        self.switch_tab("chat");
        *self.state_text.borrow_mut() = "生成中…".into();
        self.update_footer();
        *self.busy.borrow_mut() = true;
        let acfg = agent::AgentConfig {
            api_key: cfg.api_key.clone(), base_url: cfg.base_url.clone(), model: cfg.model.clone(), workspace: cfg.workspace.clone(),
            permission: cfg.permission.clone(), mode: cfg.mode.clone(), memory_enabled: cfg.memory_enabled,
            use_account: cfg.use_account, account_token: cfg.account_token.clone(), account_name: cfg.account_name.clone(), account_models: cfg.account_models.clone(),
        };
        let model = cfg.model.clone();
        let (tx, rx) = mpsc::channel::<agent::AgentEvent>();
        *self.agent_events.lock().unwrap() = Some(rx);
        std::thread::spawn(move || {
            let emit_tx = tx.clone();
            let emit = move |ev: agent::AgentEvent| { let _ = emit_tx.send(ev); };
            let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| agent::run_agent(acfg, &history, memories, &emit)));
            let ev = match res {
                Ok(Ok((content, thought, new_mem))) => {
                    if !new_mem.is_empty() {
                        let mut ms = load_json::<Vec<MemItem>>(&memory_path());
                        for t in new_mem { if !ms.iter().any(|m| m.text == t) { ms.push(MemItem { text: t, created: chrono::Local::now().format("%Y-%m-%d %H:%M").to_string() }); } }
                        save_json(&memory_path(), &ms);
                    }
                    agent::AgentEvent::Finished { content, thought, error: String::new(), code: String::new() }
                }
                Ok(Err((msg, code))) => {
                    let friendly = if code == "ACCOUNT_QUOTA" { "当前请求的额度已用尽".to_string() } else { msg };
                    agent::AgentEvent::Finished { content: String::new(), thought: String::new(), error: friendly, code }
                }
                Err(_) => agent::AgentEvent::Finished { content: String::new(), thought: String::new(), error: "本机代理线程异常退出".into(), code: "AGENT_PANIC".into() },
            };
            let _ = tx.send(ev);
        });
        let ap = self as *const App as usize;
        let last_ui = Arc::new(Mutex::new(std::time::Instant::now() - Duration::from_secs(1)));
        gtk::glib::timeout_add_local(Duration::from_millis(80), move || {
            let app = unsafe { &*(ap as *const App) };
            let mut finished = false; let mut need_refresh = false;
            {
                let mut guard = app.agent_events.lock().unwrap();
                if let Some(rx) = guard.as_ref() {
                    loop {
                        match rx.try_recv() {
                            Ok(agent::AgentEvent::Delta { thought, content }) => {
                                let sidx = *app.current.borrow(); let mut ss = app.sessions.borrow_mut();
                                if let Some(m) = ss.get_mut(sidx).and_then(|s| s.messages.last_mut()) { m.thought.push_str(&thought); m.content.push_str(&content); }
                                need_refresh = true;
                            }
                            Ok(agent::AgentEvent::ToolStart { name, args }) => {
                                let sidx = *app.current.borrow(); let mut ss = app.sessions.borrow_mut();
                                if let Some(m) = ss.get_mut(sidx).and_then(|s| s.messages.last_mut()) {
                                    if !m.trace.is_empty() { m.trace.push('\n'); }
                                    m.trace.push_str(&format!("• {}（{}）", name, args));
                                }
                                need_refresh = true;
                            }
                            Ok(agent::AgentEvent::ToolResult { name, summary }) => {
                                let sidx = *app.current.borrow(); let mut ss = app.sessions.borrow_mut();
                                if let Some(m) = ss.get_mut(sidx).and_then(|s| s.messages.last_mut()) { m.trace.push_str(&format!("\n  → [{}] {}", name, summary)); }
                                need_refresh = true;
                            }
                            Ok(agent::AgentEvent::Confirm { name, args, decision }) => {
                                let answer = {
                                    let dlg = gtk::MessageDialog::new(Some(&app.win), gtk::DialogFlags::MODAL, gtk::MessageType::Question, gtk::ButtonsType::YesNo, "需要确认工具操作");
                                    dlg.set_secondary_text(Some(&format!("工具：{}\n\n{}", name, args)));
                                    dlg.set_title("DeepSeek Harness · 工具审批");
                                    let resp = dlg.run();
                                    dlg.close();
                                    resp == gtk::ResponseType::Yes
                                };
                                let (lock, cv) = &*decision; *lock.lock().unwrap() = Some(answer); cv.notify_all();
                            }
                            Ok(agent::AgentEvent::Finished { content, thought, error, code }) => {
                                {
                                    let sidx = *app.current.borrow(); let mut ss = app.sessions.borrow_mut();
                                    if let Some(m) = ss.get_mut(sidx).and_then(|s| s.messages.last_mut()) {
                                        if !content.trim().is_empty() { m.content = content; }
                                        if !thought.trim().is_empty() { m.thought = thought; }
                                        if !error.is_empty() { m.error = error; m.code = code; }
                                    }
                                }
                                completed_state(app);
                                finished = true;
                            }
                            Err(mpsc::TryRecvError::Empty) => break,
                            Err(mpsc::TryRecvError::Disconnected) => { finished = true; break; }
                        }
                    }
                }
                if finished { *guard = None; }
            }
            if need_refresh {
                let mut lu = last_ui.lock().unwrap();
                if lu.elapsed() >= Duration::from_millis(160) { *lu = std::time::Instant::now(); drop(lu); app.refresh_chat(); app.update_footer(); }
            }
            if finished {
                app.persist_sessions(); app.refresh_chat(); app.update_footer();
                if app.panel_stack.visible_child_name().map(|s| s == "context").unwrap_or(false) { app.rebuild_panel_context(); app.rebuild_context_views(); }
                return gtk::glib::ControlFlow::Break;
            }
            if *app.busy.borrow() { gtk::glib::ControlFlow::Continue } else { gtk::glib::ControlFlow::Break }
        });
        let _ = model;
    }

    fn new_session(&self) {
        let ws = self.cfg.borrow().workspace.clone();
        if let Some(i) = self.sessions.borrow().iter().position(|s| s.messages.is_empty() && s.title == "新对话") {
            *self.current.borrow_mut() = i;
        } else {
            self.sessions.borrow_mut().push(new_session(&ws));
            *self.current.borrow_mut() = self.sessions.borrow().len() - 1;
        }
        self.persist_sessions(); self.rebuild_sidebar(); self.show_panel("chat"); self.switch_tab("chat"); self.refresh_chat(); self.update_footer();
        self.input.grab_focus();
    }

    fn run_task_prompt(&self, name: &str, prompt: &str, task_idx: usize) {
        if *self.busy.borrow() { return; }
        let ws = self.cfg.borrow().workspace.clone();
        let mut s = new_session(&ws); s.title = name.to_string();
        self.sessions.borrow_mut().push(s); *self.current.borrow_mut() = self.sessions.borrow().len() - 1;
        {
            let mut ts = self.tasks.borrow_mut();
            if let Some(t) = ts.get_mut(task_idx) { t.last_run = chrono::Local::now().format("%Y-%m-%d %H:%M").to_string(); save_json(&tasks_path(), &*ts); }
        }
        self.persist_sessions(); self.rebuild_sidebar(); self.show_panel("chat"); self.switch_tab("chat");
        self.submit(prompt.to_string());
    }

    fn clear_current(&self) {
        let idx = self.cur();
        { let mut ss = self.sessions.borrow_mut(); ss[idx].messages.clear(); ss[idx].title = "新对话".into(); }
        self.persist_sessions(); self.rebuild_sidebar(); self.refresh_chat(); self.update_footer();
    }

    fn append_assistant_to_session(&self, title_hint: &str, content: String, thought: String) {
        let idx = self.cur();
        {
            let mut ss = self.sessions.borrow_mut();
            if ss.is_empty() { return; }
            let s = &mut ss[idx];
            if s.title == "新对话" {
                let hint: String = title_hint.chars().take(16).collect();
                s.title = format!("Fusion · {}", hint);
            }
            s.messages.push(Msg { role: "assistant".into(), content, thought, error: String::new(), code: String::new(), trace: String::new() });
        }
        self.persist_sessions(); self.rebuild_sidebar(); self.refresh_chat(); self.update_footer();
    }

    fn run_fusion_dispatch(&self, prompt: String, node_ids: Vec<String>) {
        if *self.fusion_busy.borrow() { return; }
        if prompt.trim().is_empty() { return; }
        *self.fusion_busy.borrow_mut() = true;
        let settings = self.fusion.borrow().clone();
        let workspace = self.cfg.borrow().workspace.clone();
        let pending = self.fusion_pending.clone();
        pending.lock().unwrap().take();
        self.rebuild_fusion();
        std::thread::spawn(move || {
            let run = fusion::execute_dispatch(&settings, &prompt, &node_ids, &workspace);
            *pending.lock().unwrap() = Some(run);
        });
        let ap = self as *const App as usize;
        gtk::glib::timeout_add_local(Duration::from_millis(200), move || {
            let app = unsafe { &*(ap as *const App) };
            let done = app.fusion_pending.lock().unwrap().take();
            if let Some(run) = done {
                *app.fusion_busy.borrow_mut() = false;
                {
                    let mut fs = app.fusion.borrow_mut();
                    fusion::apply_run(&mut fs, &run);
                }
                let inject = app.fusion.borrow().inject_to_chat;
                if inject {
                    let summary = fusion::format_run_summary(&run);
                    let thought = format!("Fusion {} · {} 个节点并行协作 · 共享上下文 {} 条",
                        fusion::FUSION_VERSION, run.outputs.len(), app.fusion.borrow().shared_context.len());
                    app.append_assistant_to_session(&run.prompt, summary, thought);
                }
                *app.state_text.borrow_mut() = format!("Fusion 协作{}", match run.status.as_str() { "completed" => "完成", "partial" => "部分完成", _ => "失败" });
                app.update_footer();
                app.rebuild_fusion();
                return gtk::glib::ControlFlow::Break;
            }
            if *app.fusion_busy.borrow() { gtk::glib::ControlFlow::Continue } else { gtk::glib::ControlFlow::Break }
        });
    }

    fn refresh_usage(&self, force: bool) {
        if *self.usage_busy.borrow() { return; }
        *self.usage_busy.borrow_mut() = true;
        self.usage_pending.lock().unwrap().take();
        self.rebuild_fusion();
        let pending = self.usage_pending.clone();
        std::thread::spawn(move || {
            let snap = usage::snapshot_cached(force);
            *pending.lock().unwrap() = Some(snap);
        });
        let ap = self as *const App as usize;
        gtk::glib::timeout_add_local(Duration::from_millis(180), move || {
            let app = unsafe { &*(ap as *const App) };
            let done = app.usage_pending.lock().unwrap().take();
            if let Some(snap) = done {
                *app.usage_busy.borrow_mut() = false;
                *app.usage.borrow_mut() = Some(snap);
                *app.state_text.borrow_mut() = "已刷新真实额度".into();
                app.update_footer();
                app.rebuild_fusion();
                return gtk::glib::ControlFlow::Break;
            }
            if *app.usage_busy.borrow() { gtk::glib::ControlFlow::Continue } else { gtk::glib::ControlFlow::Break }
        });
    }

    fn rebuild_fusion(&self) {
        for ch in self.fusion_box.children() { self.fusion_box.remove(&ch); }
        let ap = self as *const App as usize;
        let fs = self.fusion.borrow().clone();
        let workspace = self.cfg.borrow().workspace.clone();
        let busy = *self.fusion_busy.borrow();
        let usage_busy = *self.usage_busy.borrow();
        let usage_snap = self.usage.borrow().clone();

        let head = GBox::new(Orientation::Vertical, 4);
        let t = lbl("多模型协作", "h2"); t.set_halign(Align::Start); head.pack_start(&t, false, false, 0);
        let sub = lbl(&format!("Fusion {}（AustinPerfect/Fusion）原生并入：项目「{}」 · 工作区 {} · 纯 Rust + GTK3 调度本机 CLI 节点，无 Node.js/WebView", fusion::FUSION_VERSION, fs.project_name, ws_display(&workspace)), "sub");
        sub.set_halign(Align::Start); sub.set_line_wrap(true); sub.set_max_width_chars(100); head.pack_start(&sub, false, false, 0);
        self.fusion_box.pack_start(&head, false, false, 0);

        // ===== 节点状态 =====
        let sec_nodes = GBox::new(Orientation::Horizontal, 8);
        let ns = lbl("协作节点", "section"); ns.set_halign(Align::Start); ns.set_hexpand(true); sec_nodes.pack_start(&ns, false, false, 0);
        let refresh = Button::with_label("刷新检测"); refresh.style_context().add_class("linkbtn"); sec_nodes.pack_end(&refresh, false, false, 0);
        self.fusion_box.pack_start(&sec_nodes, false, false, 0);
        let nodes_row = GBox::new(Orientation::Horizontal, 10); nodes_row.set_homogeneous(true);
        for n in &fs.nodes {
            let (ok, path) = fusion::node_cli_status(n);
            let card = GBox::new(Orientation::Vertical, 4); card.style_context().add_class("fusionnode"); card.set_size_request(210, -1);
            let top = GBox::new(Orientation::Horizontal, 6);
            let nt = lbl(&n.title, "h3"); nt.set_halign(Align::Start); nt.set_hexpand(true); nt.set_ellipsize(gtk::pango::EllipsizeMode::End); nt.set_max_width_chars(20);
            top.pack_start(&nt, true, true, 0);
            let (tag_text, tag_class) = if !n.enabled { ("已停用", "taggray") } else if ok { ("在线", "tagok") } else { ("未安装", "tagred") };
            top.pack_end(&lbl(tag_text, tag_class), false, false, 0);
            card.pack_start(&top, false, false, 0);
            let role = if n.role == "orchestrator" { "主控" } else { "执行节点" };
            let mm = lbl(&format!("{} · {} / {}", role, n.model, n.effort), "meta"); mm.set_halign(Align::Start); mm.set_ellipsize(gtk::pango::EllipsizeMode::End); mm.set_max_width_chars(32); card.pack_start(&mm, false, false, 0);
            let pm = lbl(&format!("{} · {}", if ok { "CLI" } else { "缺失" }, path.trim()), "meta"); pm.set_halign(Align::Start); pm.set_ellipsize(gtk::pango::EllipsizeMode::Middle); pm.set_max_width_chars(30); card.pack_start(&pm, false, false, 0);
            let d = lbl(&n.description, "sub"); d.set_halign(Align::Start); d.set_line_wrap(true); d.set_max_width_chars(25); d.set_xalign(0.0); card.pack_start(&d, false, false, 0);
            nodes_row.pack_start(&card, true, true, 0);
        }
        self.fusion_box.pack_start(&nodes_row, false, false, 0);
        { let ap2 = ap; refresh.connect_clicked(move |_| { let app = unsafe { &*(ap2 as *const App) }; app.rebuild_fusion(); }); }

        // ===== 新建协作任务 =====
        let sec_d = lbl("新建协作任务（共享上下文自动注入各节点）", "section"); sec_d.set_halign(Align::Start); sec_d.set_margin_top(6); self.fusion_box.pack_start(&sec_d, false, false, 0);
        let dcard = GBox::new(Orientation::Vertical, 8); dcard.style_context().add_class("rowcard");
        let prompt_scroll = ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>); prompt_scroll.style_context().add_class("fusioninputwrap"); prompt_scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic); prompt_scroll.set_size_request(-1, 82);
        let prompt_view = TextView::new(); prompt_view.style_context().add_class("fusioninput"); prompt_view.set_wrap_mode(gtk::WrapMode::WordChar); prompt_view.set_left_margin(10); prompt_view.set_right_margin(10); prompt_view.set_top_margin(8); prompt_view.set_bottom_margin(8);
        prompt_view.buffer().unwrap().set_text(&self.fusion_draft.borrow());
        prompt_scroll.add(&prompt_view); dcard.pack_start(&prompt_scroll, false, false, 0);
        { let ap2 = ap; prompt_view.buffer().unwrap().connect_changed(move |b| {
            let txt = b.text(&b.start_iter(), &b.end_iter(), false).map(|g| g.to_string()).unwrap_or_default();
            let app = unsafe { &*(ap2 as *const App) }; *app.fusion_draft.borrow_mut() = txt;
        }); }
        let sel_row = GBox::new(Orientation::Horizontal, 10);
        for n in fs.nodes.iter().filter(|n| n.enabled) {
            let cb = CheckButton::with_label(&n.title);
            cb.set_active(fs.selected_nodes.iter().any(|x| x == &n.id));
            let id = n.id.clone(); let ap2 = ap;
            cb.connect_toggled(move |c| {
                let app = unsafe { &*(ap2 as *const App) };
                { let mut f = app.fusion.borrow_mut();
                  if c.is_active() { if !f.selected_nodes.contains(&id) { f.selected_nodes.push(id.clone()); } }
                  else { f.selected_nodes.retain(|x| x != &id); }
                  fusion::save_fusion(&f);
                }
            });
            sel_row.pack_start(&cb, false, false, 0);
        }
        dcard.pack_start(&sel_row, false, false, 0);
        let act_row = GBox::new(Orientation::Horizontal, 8);
        let run_btn = Button::with_label(if busy { "正在并行协作…" } else { "并行派发" }); run_btn.style_context().add_class("accent"); run_btn.set_sensitive(!busy);
        let suggest_btn = Button::with_label("智能检测建议"); suggest_btn.style_context().add_class("pill");
        let inject_chk = CheckButton::with_label("结果写入当前对话"); inject_chk.set_active(fs.inject_to_chat);
        act_row.pack_start(&run_btn, false, false, 0); act_row.pack_start(&suggest_btn, false, false, 0); act_row.pack_start(&inject_chk, false, false, 0);
        let to_chat = Button::with_label("打开当前对话"); to_chat.style_context().add_class("linkbtn"); act_row.pack_end(&to_chat, false, false, 0);
        dcard.pack_start(&act_row, false, false, 0);
        let note_txt = if busy { "正在并行执行所选节点，完成后自动写入当前对话并刷新任务计划…".to_string() } else {
            let st = self.state_text.borrow().clone();
            if st == "就绪" { "提示：可同时勾选多个节点并行执行；相同问题会带上全部共享上下文，各节点输出分别署名展示。".to_string() } else { st }
        };
        let dstatus = lbl(&note_txt, "meta");
        dstatus.set_halign(Align::Start); dstatus.set_line_wrap(true); dstatus.set_max_width_chars(96); dcard.pack_start(&dstatus, false, false, 0);
        self.fusion_box.pack_start(&dcard, false, false, 0);
        { let ap2 = ap; let pv = prompt_view.clone();
          run_btn.connect_clicked(move |_| {
              let app = unsafe { &*(ap2 as *const App) };
              let b = pv.buffer().unwrap();
              let text = b.text(&b.start_iter(), &b.end_iter(), false).map(|g| g.to_string()).unwrap_or_default();
              let ids = app.fusion.borrow().selected_nodes.clone();
              if text.trim().is_empty() { *app.state_text.borrow_mut() = "请输入协作任务内容".into(); app.update_footer(); return; }
              *app.fusion_draft.borrow_mut() = String::new();
              app.run_fusion_dispatch(text, ids);
          });
        }
        { let ap2 = ap;
          suggest_btn.connect_clicked(move |_| {
              let app = unsafe { &*(ap2 as *const App) };
              let draft = app.fusion_draft.borrow().clone();
              let routing = app.usage.borrow().as_ref().map(|s| s.routing.clone());
              let (suggested, advice) = fusion::suggest_nodes_with_routing(&app.fusion.borrow(), &draft, routing.as_ref());
              { let mut f = app.fusion.borrow_mut(); f.selected_nodes = suggested.clone(); fusion::save_fusion(&f); }
              *app.state_text.borrow_mut() = if advice.is_empty() { format!("智能建议节点：{}", suggested.join("、")) } else { format!("智能建议节点：{} · {}", suggested.join("、"), advice) };
              app.update_footer();
              app.rebuild_fusion();
          });
        }
        { let ap2 = ap; inject_chk.connect_toggled(move |c| { let app = unsafe { &*(ap2 as *const App) }; app.fusion.borrow_mut().inject_to_chat = c.is_active(); fusion::save_fusion(&app.fusion.borrow()); }); }
        { let ap2 = ap; to_chat.connect_clicked(move |_| { let app = unsafe { &*(ap2 as *const App) }; app.show_panel("chat"); app.switch_tab("chat"); }); }

        // ===== 模型调度 =====
        let sec_route = lbl("额度与模型调度", "section"); sec_route.set_halign(Align::Start); sec_route.set_margin_top(6); self.fusion_box.pack_start(&sec_route, false, false, 0);
        let route_card = GBox::new(Orientation::Horizontal, 12); route_card.style_context().add_class("rowcard");
        let smart = CheckButton::with_label("智能检测（轻量翻译/改写/解释优先交给 DeepSeek）"); smart.set_active(fs.smart_detection);
        let strategy = ComboBoxText::new(); strategy.style_context().add_class("combo");
        for st in ["极致节省", "额度优先", "智能均衡", "性能优先", "原生优先"] { strategy.append(Some(st), st); }
        strategy.set_active_id(Some(fs.routing_strategy.as_str()));
        route_card.pack_start(&smart, false, false, 0); route_card.pack_start(&lbl("调度策略", "meta"), false, false, 0); route_card.pack_start(&strategy, false, false, 0);
        route_card.pack_start(&lbl(&format!("主控：{}", fs.primary_model), "meta"), false, false, 0);
        self.fusion_box.pack_start(&route_card, false, false, 0);
        { let ap2 = ap; smart.connect_toggled(move |c| { let app = unsafe { &*(ap2 as *const App) }; app.fusion.borrow_mut().smart_detection = c.is_active(); fusion::save_fusion(&app.fusion.borrow()); }); }
        { let ap2 = ap; strategy.connect_changed(move |c| { if let Some(id) = c.active_id() { let app = unsafe { &*(ap2 as *const App) }; app.fusion.borrow_mut().routing_strategy = id.to_string(); fusion::save_fusion(&app.fusion.borrow()); } }); }

        // ===== 真实额度（v6.1.0）=====
        let sec_quota = GBox::new(Orientation::Horizontal, 8);
        let qs = lbl("真实额度（Codex rateLimits · Antigravity agy usage --json）", "section"); qs.set_halign(Align::Start); qs.set_hexpand(true); sec_quota.pack_start(&qs, false, false, 0);
        let qref = Button::with_label(if usage_busy { "读取中…" } else { "刷新真实额度" }); qref.style_context().add_class("pill"); qref.set_sensitive(!usage_busy); sec_quota.pack_end(&qref, false, false, 0);
        self.fusion_box.pack_start(&sec_quota, false, false, 0);
        let qcard = GBox::new(Orientation::Vertical, 8); qcard.style_context().add_class("rowcard");
        match &usage_snap {
            None => {
                let hint = lbl(if usage_busy { "正在并行读取 Codex（app-server JSON-RPC account/rateLimits/read）与 Antigravity（agy usage --json），约需数秒…" } else { "尚未读取真实额度。点击右上角「刷新真实额度」，读取结果将用于下方「智能检测建议」的额度路由。" }, "meta");
                hint.set_halign(Align::Start); hint.set_line_wrap(true); hint.set_max_width_chars(96); qcard.pack_start(&hint, false, false, 0);
            }
            Some(snap) => {
                let top = GBox::new(Orientation::Horizontal, 8);
                let when = snap.fetched_at.replace('T', " "); let when = when.trim_end_matches('Z');
                top.pack_start(&lbl(&format!("读取时间 {}（UTC）", when), "meta"), false, false, 0);
                if usage_busy { top.pack_end(&lbl("正在后台刷新…", "meta"), false, false, 0); }
                let route_tag = match snap.routing.prefer.as_deref() { Some("antigravity") => "额度路由：优先 Gemini/Antigravity", Some("codex-worker") => "额度路由：优先 GPT/Codex", _ => "额度路由：不切换模型" };
                top.pack_end(&lbl(route_tag, "tagblue"), false, false, 0);
                qcard.pack_start(&top, false, false, 0);
                let acc_row = GBox::new(Orientation::Horizontal, 10); acc_row.set_homogeneous(true);
                for a in &snap.accounts {
                    let card = GBox::new(Orientation::Vertical, 4); card.style_context().add_class("quota-row");
                    let head = GBox::new(Orientation::Horizontal, 6);
                    head.pack_start(&lbl(&a.provider_label, "h3"), false, false, 0);
                    head.pack_start(&lbl(&format!("· {}", a.harness), "meta"), false, false, 0);
                    head.pack_start(&hbox_space(), true, true, 0);
                    let (tag, cls) = if a.status == "available" { ("可用", "tagok") } else { ("不可用", "taggray") };
                    head.pack_end(&lbl(tag, cls), false, false, 0);
                    card.pack_start(&head, false, false, 0);
                    if let Some(plan) = a.plan_label.as_deref().filter(|x| !x.is_empty()) { let pl = lbl(&format!("套餐：{}", plan), "meta"); pl.set_halign(Align::Start); card.pack_start(&pl, false, false, 0); }
                    for w in &a.windows {
                        let row = GBox::new(Orientation::Horizontal, 6);
                        let dot = match w.tone.as_str() { "danger" => "●", "warning" => "▲", "ok" => "●", _ => "○" };
                        let dot_cls = match w.tone.as_str() { "danger" => "quota-danger", "warning" => "quota-warn", "ok" => "quota-ok", _ => "meta" };
                        row.pack_start(&lbl(dot, dot_cls), false, false, 0);
                        let name = lbl(&w.label, ""); name.set_hexpand(true); name.set_xalign(0.0); name.set_ellipsize(gtk::pango::EllipsizeMode::End); name.set_max_width_chars(24); row.pack_start(&name, true, true, 0);
                        let pct_txt = match w.remaining_pct { Some(p) => format!("剩余 {:.1}%", p), None => "剩余 —".into() };
                        let pct_cls = match w.tone.as_str() { "danger" => "quota-danger", "warning" => "quota-warn", "ok" => "quota-ok", _ => "" };
                        row.pack_end(&lbl(&pct_txt, pct_cls), false, false, 0);
                        card.pack_start(&row, false, false, 0);
                        let used_txt = match (w.used_pct, w.resets_at.as_deref()) {
                            (u, Some(r)) => format!("已用 {} · 重置 {}", u.map(|v| format!("{:.1}%", v)).unwrap_or_else(|| "—".into()), r.replace('T', " ").trim_end_matches('Z').to_string()),
                            (u, None) => format!("已用 {}", u.map(|v| format!("{:.1}%", v)).unwrap_or_else(|| "—".into())),
                        };
                        let ul = lbl(&used_txt, "quota-meta"); ul.set_halign(Align::Start); ul.set_ellipsize(gtk::pango::EllipsizeMode::End); card.pack_start(&ul, false, false, 0);
                    }
                    for b in &a.balances {
                        let amount = if b.unlimited { "不限量".to_string() } else { b.remaining.map(|v| format!("{:.2}", v)).unwrap_or_else(|| "未知".into()) };
                        let mut line = format!("◆ {}：{}", b.label, amount);
                        if let Some(exp) = b.expires_at.as_deref() { line.push_str(&format!(" · 到期 {}", exp.get(0..10).unwrap_or(exp))); }
                        let bl = lbl(&line, "quota-meta"); bl.set_halign(Align::Start); card.pack_start(&bl, false, false, 0);
                    }
                    if a.allowance_blocked { let b = lbl("▲ 套餐额度用尽/消费受限（积分可能仍可用）", "quota-warn"); b.set_halign(Align::Start); b.set_line_wrap(true); card.pack_start(&b, false, false, 0); }
                    if let Some(e) = a.error.as_deref().filter(|x| !x.is_empty()) { let el = lbl(e, "meta"); el.set_halign(Align::Start); el.set_line_wrap(true); el.set_max_width_chars(26); card.pack_start(&el, false, false, 0); }
                    acc_row.pack_start(&card, true, true, 0);
                }
                qcard.pack_start(&acc_row, false, false, 0);
                let r = &snap.routing;
                let route_txt = format!("路由信号：GPT={}（套餐 {}） · Gemini={} · 建议模型={} · 可能消耗付费积分={}",
                    r.gpt, r.gpt_allowance, r.gemini, r.prefer.as_deref().unwrap_or("不切换"), if r.may_spend_credits { "是" } else { "否" });
                let rl = lbl(&route_txt, ""); rl.set_halign(Align::Start); rl.set_line_wrap(true); rl.set_max_width_chars(96); qcard.pack_start(&rl, false, false, 0);
                if !r.advice.is_empty() { let adv = lbl(&format!("建议：{}", r.advice), "meta"); adv.set_halign(Align::Start); adv.set_line_wrap(true); adv.set_max_width_chars(96); qcard.pack_start(&adv, false, false, 0); }
                let foot = lbl("数据来源：Codex app-server account/rateLimits/read；agy usage --json。DeepSeek 豆包 CLI 暂未提供可核验额度接口；只展示脱敏窗口与积分，不保存账号信息。", "quota-meta"); foot.set_halign(Align::Start); foot.set_line_wrap(true); foot.set_max_width_chars(96); qcard.pack_start(&foot, false, false, 0);
            }
        }
        self.fusion_box.pack_start(&qcard, false, false, 0);
        { let ap2 = ap; qref.connect_clicked(move |_| { let app = unsafe { &*(ap2 as *const App) }; app.refresh_usage(true); }); }

        // ===== 共享上下文 =====
        let sec_ctx = lbl(&format!("共享上下文（{} 条）", fs.shared_context.len()), "section"); sec_ctx.set_halign(Align::Start); sec_ctx.set_margin_top(6); self.fusion_box.pack_start(&sec_ctx, false, false, 0);
        let ctx_add = GBox::new(Orientation::Horizontal, 6); ctx_add.style_context().add_class("rowcard");
        let k_e = Entry::new(); k_e.set_placeholder_text(Some("key")); k_e.set_width_chars(16);
        let ti_e = Entry::new(); ti_e.set_placeholder_text(Some("标题")); ti_e.set_width_chars(16);
        let v_e = Entry::new(); v_e.set_placeholder_text(Some("共享给所有协作节点的上下文内容…")); v_e.set_hexpand(true);
        let add_note = Button::with_label("保存上下文"); add_note.style_context().add_class("accent");
        ctx_add.pack_start(&k_e, false, false, 0); ctx_add.pack_start(&ti_e, false, false, 0); ctx_add.pack_start(&v_e, true, true, 0); ctx_add.pack_start(&add_note, false, false, 0);
        self.fusion_box.pack_start(&ctx_add, false, false, 0);
        { let ap2 = ap; let k = k_e.clone(); let ti = ti_e.clone(); let v = v_e.clone();
          add_note.connect_clicked(move |_| {
              let app = unsafe { &*(ap2 as *const App) };
              { let mut f = app.fusion.borrow_mut(); fusion::upsert_note(&mut f, &k.text(), &ti.text(), &v.text()); }
              app.rebuild_fusion();
          });
        }
        for (i, n) in fs.shared_context.iter().enumerate() {
            let row = GBox::new(Orientation::Horizontal, 10); row.style_context().add_class("rowcard");
            let txt = GBox::new(Orientation::Vertical, 2); txt.set_hexpand(true);
            let top = GBox::new(Orientation::Horizontal, 6);
            top.pack_start(&lbl(&format!("{}  ·  {}", if n.title.is_empty() { &n.key } else { &n.title }, n.key), "h3"), false, false, 0);
            top.pack_start(&lbl(&format!("{} · {}", if n.author.is_empty() { "system" } else { &n.author }, n.updated_at), "meta"), false, false, 0);
            txt.pack_start(&top, false, false, 0);
            let val = lbl(&n.value, ""); val.set_halign(Align::Start); val.set_line_wrap(true); val.set_max_width_chars(88); val.set_xalign(0.0); txt.pack_start(&val, false, false, 0);
            row.pack_start(&txt, true, true, 0);
            let key = n.key.clone();
            let del = Button::with_label("删除"); del.style_context().add_class("danger"); del.set_valign(Align::Center); let ap2 = ap;
            del.connect_clicked(move |_| { let app = unsafe { &*(ap2 as *const App) }; { let mut f = app.fusion.borrow_mut(); fusion::delete_note(&mut f, &key); } app.rebuild_fusion(); let _ = i; });
            row.pack_end(&del, false, false, 0);
            self.fusion_box.pack_start(&row, false, false, 0);
        }

        // ===== 节点设置 =====
        let sec_cfg = lbl("节点设置（CLI 命令 / 模型 / 推理档位）", "section"); sec_cfg.set_halign(Align::Start); sec_cfg.set_margin_top(6); self.fusion_box.pack_start(&sec_cfg, false, false, 0);
        for n in &fs.nodes {
            let row = GBox::new(Orientation::Horizontal, 6); row.style_context().add_class("rowcard");
            let name = lbl(&n.title, "h3"); name.set_width_chars(18); name.set_ellipsize(gtk::pango::EllipsizeMode::End);
            let cmd_e = Entry::new(); cmd_e.set_text(&n.cmd); cmd_e.set_placeholder_text(Some("命令或路径")); cmd_e.set_width_chars(13);
            let model_e = Entry::new(); model_e.set_text(&n.model); model_e.set_placeholder_text(Some("模型 ID")); model_e.set_width_chars(24); model_e.set_hexpand(true);
            let effort_e = Entry::new(); effort_e.set_text(&n.effort); effort_e.set_placeholder_text(Some("档位")); effort_e.set_width_chars(7);
            let en = CheckButton::with_label("启用"); en.set_active(n.enabled);
            let save = Button::with_label("保存"); save.style_context().add_class("pill");
            row.pack_start(&name, false, false, 0); row.pack_start(&cmd_e, false, false, 0); row.pack_start(&model_e, true, true, 0); row.pack_start(&effort_e, false, false, 0); row.pack_start(&en, false, false, 0); row.pack_start(&save, false, false, 0);
            self.fusion_box.pack_start(&row, false, false, 0);
            let nid = n.id.clone(); let ap2 = ap; let ce = cmd_e.clone(); let me = model_e.clone(); let ee = effort_e.clone(); let enc = en.clone();
            save.connect_clicked(move |_| {
                let app = unsafe { &*(ap2 as *const App) };
                { let mut f = app.fusion.borrow_mut();
                  if let Some(x) = f.nodes.iter_mut().find(|x| x.id == nid) {
                      x.cmd = ce.text().trim().to_string(); x.model = me.text().trim().to_string(); x.effort = ee.text().trim().to_string(); x.enabled = enc.is_active();
                  }
                  if !enc.is_active() { f.selected_nodes.retain(|x| x != &nid); }
                  fusion::save_fusion(&f);
                }
                app.rebuild_fusion();
            });
        }

        // ===== 任务计划 =====
        let sec_plan = lbl(&format!("任务计划（{} 条）", fs.plans.len()), "section"); sec_plan.set_halign(Align::Start); sec_plan.set_margin_top(6); self.fusion_box.pack_start(&sec_plan, false, false, 0);
        if fs.plans.is_empty() {
            let e = lbl("还没有协作计划。派发一次任务后，这里会按节点列出执行状态与结果摘要。", "sub"); e.set_halign(Align::Start); self.fusion_box.pack_start(&e, false, false, 0);
        }
        for p in fs.plans.iter().take(12) {
            let row = GBox::new(Orientation::Horizontal, 8); row.style_context().add_class("rowcard");
            let (tag, cls) = match p.status.as_str() { "completed" => ("已完成", "tagok"), "error" => ("失败", "tagred"), "timeout" => ("超时", "tagred"), "running" => ("执行中", "tagblue"), _ => (p.status.as_str(), "taggray") };
            row.pack_start(&lbl(tag, cls), false, false, 0);
            let body = GBox::new(Orientation::Vertical, 2); body.set_hexpand(true);
            let tt = lbl(&format!("{} → {}", p.assignee, p.title), "h3"); tt.set_halign(Align::Start); tt.set_ellipsize(gtk::pango::EllipsizeMode::End); body.pack_start(&tt, false, false, 0);
            let dd = lbl(&p.detail, "sub"); dd.set_halign(Align::Start); dd.set_ellipsize(gtk::pango::EllipsizeMode::End); dd.set_max_width_chars(100); body.pack_start(&dd, false, false, 0);
            row.pack_start(&body, true, true, 0);
            row.pack_end(&lbl(&p.updated_at, "meta"), false, false, 0);
            self.fusion_box.pack_start(&row, false, false, 0);
        }

        // ===== 最近协作 =====
        let sec_runs = lbl(&format!("最近协作（{} 次）", fs.runs.len()), "section"); sec_runs.set_halign(Align::Start); sec_runs.set_margin_top(6); self.fusion_box.pack_start(&sec_runs, false, false, 0);
        if fs.runs.is_empty() {
            let e = lbl("还没有协作记录。填写上方任务并点击「并行派发」即可开始。", "sub"); e.set_halign(Align::Start); self.fusion_box.pack_start(&e, false, false, 0);
        }
        for run in fs.runs.iter().take(8) {
            let card = GBox::new(Orientation::Vertical, 6); card.style_context().add_class("rowcard");
            let top = GBox::new(Orientation::Horizontal, 8);
            let rt = lbl(&format!("{} · {}", run.created_at, fusion::clean_text(&run.prompt.replace('\n', " "), 70)), "h3"); rt.set_halign(Align::Start); rt.set_hexpand(true); rt.set_ellipsize(gtk::pango::EllipsizeMode::End);
            top.pack_start(&rt, true, true, 0);
            let (tag, cls) = match run.status.as_str() { "completed" => ("完成", "tagok"), "partial" => ("部分完成", "tagamber"), _ => ("失败", "tagred") };
            top.pack_start(&lbl(tag, cls), false, false, 0);
            let copy_btn = Button::with_label("复制结果"); copy_btn.style_context().add_class("linkbtn");
            let sum = fusion::format_run_summary(run);
            { let s = sum.clone(); copy_btn.connect_clicked(move |_| { let cb = gtk::Clipboard::get(&gtk::gdk::SELECTION_CLIPBOARD); cb.set_text(&s); }); }
            top.pack_start(&copy_btn, false, false, 0);
            let write_btn = Button::with_label("写入当前对话"); write_btn.style_context().add_class("linkbtn");
            { let ap2 = ap; let s = sum.clone(); let title = run.prompt.clone(); let thought = format!("Fusion {} · {} 个节点协作", fusion::FUSION_VERSION, run.outputs.len());
              write_btn.connect_clicked(move |_| { let app = unsafe { &*(ap2 as *const App) }; app.append_assistant_to_session(&title, s.clone(), thought.clone()); app.show_panel("chat"); app.switch_tab("chat"); });
            }
            top.pack_start(&write_btn, false, false, 0);
            card.pack_start(&top, false, false, 0);
            for o in &run.outputs {
                let oh = GBox::new(Orientation::Horizontal, 6);
                let (tag2, cls2) = match o.status.as_str() { "completed" => ("完成", "tagok"), "running" => ("执行中", "tagblue"), _ => ("失败", "tagred") };
                oh.pack_start(&lbl(&format!("{}（{} / {}）", o.title, o.model, o.effort), "h3"), false, false, 0);
                oh.pack_end(&lbl(&format!("{}ms", o.duration_ms), "meta"), false, false, 0);
                oh.pack_end(&lbl(tag2, cls2), false, false, 0);
                card.pack_start(&oh, false, false, 0);
                let body = if !o.error.is_empty() { format!("[错误] {}", o.error) } else { o.output.clone() };
                let preview = fusion::clean_text(&body, 900);
                let ot = lbl(&preview, "sub"); ot.set_halign(Align::Start); ot.set_line_wrap(true); ot.set_max_width_chars(92); ot.set_xalign(0.0); ot.set_selectable(true); card.pack_start(&ot, false, false, 0);
                if !o.commands.is_empty() {
                    let ct = lbl(&format!("命令：{}", o.commands.iter().take(3).cloned().collect::<Vec<_>>().join(" ; ")), "meta"); ct.set_halign(Align::Start); ct.set_line_wrap(true); ct.set_max_width_chars(92); card.pack_start(&ct, false, false, 0);
                }
            }
            self.fusion_box.pack_start(&card, false, false, 0);
        }

        // ===== 活动日志 =====
        let sec_ev = lbl(&format!("活动日志（{} 条）", fs.events.len()), "section"); sec_ev.set_halign(Align::Start); sec_ev.set_margin_top(6); self.fusion_box.pack_start(&sec_ev, false, false, 0);
        for ev in fs.events.iter().take(15) {
            let row = GBox::new(Orientation::Horizontal, 8); row.style_context().add_class("rowcard");
            let (tag, cls) = match ev.severity.as_str() { "success" => ("成功", "tagok"), "warning" => ("警告", "tagamber"), "danger" => ("失败", "tagred"), _ => ("记录", "taggray") };
            row.pack_start(&lbl(tag, cls), false, false, 0);
            let v = GBox::new(Orientation::Vertical, 2); v.set_hexpand(true);
            let et = lbl(&ev.title, "h3"); et.set_halign(Align::Start); v.pack_start(&et, false, false, 0);
            let ed = lbl(&ev.detail, "sub"); ed.set_halign(Align::Start); ed.set_line_wrap(true); ed.set_max_width_chars(90); v.pack_start(&ed, false, false, 0);
            row.pack_start(&v, true, true, 0); row.pack_end(&lbl(&ev.time, "meta"), false, false, 0);
            self.fusion_box.pack_start(&row, false, false, 0);
        }
        self.fusion_box.show_all();
    }

    fn rebuild_plugins(&self) {
        for ch in self.plugins_box.children() { self.plugins_box.remove(&ch); }
        let head = GBox::new(Orientation::Vertical, 4);
        let t = lbl("插件", "h2"); t.set_halign(Align::Start); head.pack_start(&t, false, false, 0);
        let sub = lbl("依据官方 DSH 插件体系与 web-casa/DeepSeek-Harness-Desktop：接入 cordis.run 插件市场（API v1，搜索/详情/安装），使用 dsh plugin --profile web add 安装，并支持离线 .tgz 侧载、诊断导出与运行时管理。", "sub"); sub.set_halign(Align::Start); sub.set_line_wrap(true); sub.set_max_width_chars(96); head.pack_start(&sub, false, false, 0);
        self.plugins_box.pack_start(&head, false, false, 0);
        let s1 = lbl("内置插件（已启用）", "section"); s1.set_halign(Align::Start); s1.set_margin_top(6); self.plugins_box.pack_start(&s1, false, false, 0);
        let builtins = [
            ("插件市场", "cordis.run 原生客户端：浏览、搜索、安装社区插件，管理本地 dsh 插件运行时", "◈"),
            ("自动化任务", "本地任务编排：每日/每小时/手动，一键在会话中执行", "◷"),
            ("上下文洞察", "统计轮次、消息、估算 tokens 与上下文窗口占用", "▤"),
            ("技能中枢", "内置技能与本机 SKILL.md 文件夹导入管理", "✦"),
            ("记忆系统", "本地长期记忆，可在 API 对话中自动注入", "◎"),
            ("工具与命令", "通过官方 dsh-agent 调用本机终端/文件/搜索能力", "⊞"),
        ];
        for (n, d, ic) in builtins {
            let c = GBox::new(Orientation::Horizontal, 12); c.style_context().add_class("rowcard"); c.set_margin_top(2);
            let i = lbl(ic, "pico"); i.set_valign(Align::Center); c.pack_start(&i, false, false, 0);
            let v = GBox::new(Orientation::Vertical, 2); v.set_hexpand(true);
            let nt = lbl(n, "h3"); nt.set_halign(Align::Start); let dt = lbl(d, "sub"); dt.set_halign(Align::Start); dt.set_line_wrap(true);
            v.pack_start(&nt, false, false, 0); v.pack_start(&dt, false, false, 0); c.pack_start(&v, true, true, 0);
            let tag = lbl("已启用", "tagok"); tag.set_valign(Align::Center); c.pack_end(&tag, false, false, 0);
            self.plugins_box.pack_start(&c, false, false, 0);
        }
        let s2 = lbl("Cordis 插件市场（cordis.run）", "section"); s2.set_halign(Align::Start); s2.set_margin_top(8); self.plugins_box.pack_start(&s2, false, false, 0);
        let search_row = GBox::new(Orientation::Horizontal, 8);
        let search = Entry::new(); search.set_placeholder_text(Some("搜索 cordis.run 插件…（留空浏览全部已审核插件）")); search.set_hexpand(true);
        let b_search = Button::with_label("搜索"); b_search.style_context().add_class("accent");
        let b_refresh = Button::with_label("刷新"); b_refresh.style_context().add_class("pill");
        let b_side = Button::with_label("离线 .tgz 侧载…"); b_side.style_context().add_class("pill");
        search_row.pack_start(&search, true, true, 0); search_row.pack_start(&b_search, false, false, 0); search_row.pack_start(&b_refresh, false, false, 0); search_row.pack_start(&b_side, false, false, 0);
        self.plugins_box.pack_start(&search_row, false, false, 0);
        let status = lbl("", "meta"); status.set_halign(Align::Start); status.set_line_wrap(true); status.set_max_width_chars(96);
        self.plugins_box.pack_start(&status, false, false, 0);
        let results = GBox::new(Orientation::Vertical, 4);
        self.plugins_box.pack_start(&results, false, false, 0);

        let ap = self as *const App as usize;
        let status_r = status.clone();
        let render_results = {
            let ap = ap;
            move |items: Vec<MarketItem>, results: &GBox| {
                for ch in results.children() { results.remove(&ch); }
                let app = unsafe { &*(ap as *const App) };
                let installed = load_installed_plugins();
                if items.is_empty() {
                    let e = lbl("没有匹配的插件。可尝试刷新或更换关键词。", "sub"); e.set_halign(Align::Start); results.pack_start(&e, false, false, 4);
                }
                for it in items {
                    let c = GBox::new(Orientation::Horizontal, 12); c.style_context().add_class("rowcard"); c.set_margin_top(2);
                    let v = GBox::new(Orientation::Vertical, 2); v.set_hexpand(true);
                    let title_row = GBox::new(Orientation::Horizontal, 8);
                    let nt = lbl(&it.name, "h3"); nt.set_halign(Align::Start); title_row.pack_start(&nt, false, false, 0);
                    if !it.category.is_empty() { let ct = lbl(&it.category, "tag"); title_row.pack_start(&ct, false, false, 0); }
                    let dt = Label::new(Some(&it.desc)); dt.set_xalign(0.0); dt.set_line_wrap(true); dt.set_max_width_chars(80); dt.style_context().add_class("sub");
                    let meta = lbl(&format!("★ {} · {} · v{} · 包：{}{}", it.stars, if it.platforms.is_empty() { "web" } else { &it.platforms }, if it.version.is_empty() { "—" } else { &it.version }, it.package, if installed.contains(&it.slug) { " · 已记录安装" } else { "" }), "meta"); meta.set_halign(Align::Start);
                    v.pack_start(&title_row, false, false, 0); v.pack_start(&dt, false, false, 0); v.pack_start(&meta, false, false, 0); c.pack_start(&v, true, true, 0);
                    let btns = GBox::new(Orientation::Vertical, 4); btns.set_valign(Align::Center);
                    let b_detail = Button::with_label("详情"); b_detail.style_context().add_class("pill");
                    let b_install = Button::with_label(if installed.contains(&it.slug) { "重装/更新" } else { "安装" }); b_install.style_context().add_class("accent");
                    btns.pack_start(&b_detail, false, false, 0); btns.pack_start(&b_install, false, false, 0);
                    c.pack_end(&btns, false, false, 0);
                    {
                        let st = status_r.clone(); let item = it.clone();
                        b_detail.connect_clicked(move |btn| {
                            let dlg = Window::new(gtk::WindowType::Toplevel);
                            dlg.set_title(&format!("插件详情 · {}", item.name)); dlg.set_transient_for(Some(&app.win)); dlg.set_modal(true); dlg.set_default_size(640, 520);
                            let root = GBox::new(Orientation::Vertical, 8); root.set_margin_start(16); root.set_margin_end(16); root.set_margin_top(14); root.set_margin_bottom(14); dlg.add(&root);
                            let title = lbl(&item.name, "h2"); title.set_halign(Align::Start); root.pack_start(&title, false, false, 0);
                            let slug = lbl(&format!("slug：{}   包名：{}   category：{}", item.slug, item.package, item.category), "meta"); slug.set_halign(Align::Start); root.pack_start(&slug, false, false, 0);
                            let desc = Label::new(Some(&item.desc)); desc.set_xalign(0.0); desc.set_line_wrap(true); desc.set_max_width_chars(76); desc.style_context().add_class("sub"); root.pack_start(&desc, false, false, 0);
                            let info = lbl(&format!("版本：{}   ★ {}   平台：{}\n安装提示：{}\n主页：{}", if item.version.is_empty() { "—" } else { &item.version }, item.stars, item.platforms, if item.install_hint.is_empty() { "—" } else { &item.install_hint }, if item.homepage.is_empty() { "—" } else { &item.homepage }), "meta"); info.set_halign(Align::Start); info.set_line_wrap(true); root.pack_start(&info, false, false, 0);
                            let sw = ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>); sw.set_vexpand(true);
                            let tv = TextView::new(); tv.set_editable(false); tv.set_cursor_visible(false); tv.set_wrap_mode(WrapMode::WordChar); let buf = tv.buffer().unwrap(); buf.set_text(&item.raw_detail); sw.add(&tv); root.pack_start(&sw, true, true, 0);
                            let br = GBox::new(Orientation::Horizontal, 8); br.set_halign(Align::End);
                            let copy = Button::with_label("复制安装命令"); copy.style_context().add_class("pill");
                            let close = Button::with_label("关闭"); close.style_context().add_class("accent");
                            br.pack_start(&copy, false, false, 0); br.pack_start(&close, false, false, 0); root.pack_start(&br, false, false, 0);
                            { let d2 = dlg.clone(); close.connect_clicked(move |_| d2.close()); }
                            { let cmd = format!("dsh plugin --profile web add {}", item.package); let st2 = st.clone(); copy.connect_clicked(move |_| { let cb = gtk::Clipboard::get(&gtk::gdk::SELECTION_CLIPBOARD); cb.set_text(&cmd); st2.set_text(&format!("已复制：{}", cmd)); }); }
                            dlg.show_all(); let _ = btn;
                        });
                    }
                    {
                        let st = status_r.clone(); let item = it.clone(); let results2 = results.clone(); let ap3 = ap;
                        b_install.connect_clicked(move |_| {
                            let app = unsafe { &*(ap3 as *const App) };
                            let cmd = format!("dsh plugin --profile web add {} 2>&1", item.package);
                            st.set_text(&format!("正在执行：{}", cmd));
                            let out = run_cmd("sh", &["-c", &format!("command -v dsh >/dev/null 2>&1 || {{ echo '未找到 dsh（请先安装 @deepseek-ai/dsh / @deepseek/dsh）'; exit 127; }}; {}", cmd)]);
                            let ok = !out.contains("未找到 dsh") && !out.contains("exit 127");
                            if ok { let mut inst = load_installed_plugins(); if !inst.contains(&item.slug) { inst.push(item.slug.clone()); save_installed_plugins(&inst); } }
                            st.set_text(&format!("{}：dsh plugin --profile web add {} → {}", if ok { "安装完成" } else { "安装未完成" }, item.package, out.trim().chars().take(300).collect::<String>()));
                            let _ = &results2;
                        });
                    }
                    results.pack_start(&c, false, false, 0);
                }
                results.show_all();
            }
        };
        let render_results_rc = Rc::new(render_results);
        let do_search: Box<dyn Fn(&str)> = {
            let status = status.clone(); let results = results.clone(); let rr = render_results_rc.clone();
            Box::new(move |q: &str| {
                status.set_text("正在请求 cordis.run/api/v1/plugins …");
                let q2 = q.to_string();
                // 使用线程 + 主循环轮询，避免网络请求阻塞界面
                let (tx, rx) = std::sync::mpsc::channel::<Result<(Vec<MarketItem>, String), String>>();
                std::thread::spawn(move || { let _ = tx.send(cordis_search_api(&q2)); });
                let st = status.clone(); let res = results.clone(); let rr = rr.clone();
                gtk::glib::timeout_add_local(Duration::from_millis(100), move || {
                    match rx.try_recv() {
                        Ok(Ok((items, meta))) => { st.set_text(&meta); rr(items, &res); gtk::glib::ControlFlow::Break }
                        Ok(Err(e)) => { st.set_text(&format!("{}（可重试刷新）", e)); gtk::glib::ControlFlow::Break }
                        Err(std::sync::mpsc::TryRecvError::Empty) => gtk::glib::ControlFlow::Continue,
                        Err(_) => { st.set_text("请求被中断"); gtk::glib::ControlFlow::Break }
                    }
                });
            })
        };
        let ds_rc = Rc::new(do_search);
        {
            let ds = ds_rc.clone(); let s = search.clone();
            b_search.connect_clicked(move |_| ds(&s.text()));
        }
        {
            let ds = ds_rc.clone();
            b_refresh.connect_clicked(move |_| ds(""));
        }
        {
            let st = status.clone(); let win = self.win.clone();
            b_side.connect_clicked(move |_| {
                let d = FileChooserDialog::new(Some("选择离线插件包 / 预设 (.tgz / .dshpreset)"), Some(&win), FileChooserAction::Open);
                d.add_buttons(&[("取消", gtk::ResponseType::Cancel), ("安装", gtk::ResponseType::Accept)]);
                let f = gtk::FileFilter::new(); f.set_name(Some("DSH 插件包 / 预设 (*.tgz, *.tar.gz, *.dshpreset)")); f.add_pattern("*.tgz"); f.add_pattern("*.tar.gz"); f.add_pattern("*.dshpreset"); d.add_filter(f);
                let fa = gtk::FileFilter::new(); fa.set_name(Some("所有文件")); fa.add_pattern("*"); d.add_filter(fa);
                if d.run() == gtk::ResponseType::Accept {
                    if let Some(p) = d.filename() {
                        let path = p.display().to_string();
                        st.set_text(&format!("正在侧载：{}", path));
                        let out = run_cmd("sh", &["-c", &format!("command -v dsh >/dev/null 2>&1 || {{ echo '未找到 dsh'; exit 127; }}; dsh plugin --profile web add '{}' 2>&1", shell_single_quote(&path))]);
                        st.set_text(&format!("侧载结果：{}", out.trim().chars().take(320).collect::<String>()));
                    }
                }
                d.close();
            });
        }
        // 首次加载
        let s0 = "";
        ds_rc(s0);

        let rt = GBox::new(Orientation::Vertical, 4); rt.style_context().add_class("card"); rt.set_margin_top(6);
        let rtin = GBox::new(Orientation::Vertical, 4); rtin.set_margin_top(12); rtin.set_margin_bottom(12); rtin.set_margin_start(16); rtin.set_margin_end(16);
        let rth = lbl("本地 dsh 运行时与诊断", "h3"); rth.set_halign(Align::Start); rtin.pack_start(&rth, false, false, 0);
        let dshv = run_cmd("sh", &["-c", "dsh --version 2>&1 || echo 未安装"]); let nodev = run_cmd("sh", &["-c", "node --version 2>&1 || echo 未安装"]);
        let info = lbl(&format!("dsh：{}   ·   node：{}\n插件安装命令：dsh plugin --profile web add <包名/路径>（与 web-casa/DeepSeek-Harness-Desktop 使用同一 profiles/web 档案）。", dshv.trim(), nodev.trim()), "sub");
        info.set_halign(Align::Start); info.set_line_wrap(true); rtin.pack_start(&info, false, false, 0);
        let diag_row = GBox::new(Orientation::Horizontal, 8);
        let b_diag = Button::with_label("导出诊断信息"); b_diag.style_context().add_class("pill");
        let b_preset = Button::with_label("导出配置预设 (.dshpreset)"); b_preset.style_context().add_class("pill");
        diag_row.pack_start(&b_diag, false, false, 0); diag_row.pack_start(&b_preset, false, false, 0);
        rtin.pack_start(&diag_row, false, false, 4);
        let dstatus = lbl("", "meta"); dstatus.set_halign(Align::Start); dstatus.set_line_wrap(true); rtin.pack_start(&dstatus, false, false, 0);
        {
            let st = dstatus.clone(); let ap2 = ap; let cfg = self.cfg.borrow().clone();
            b_diag.connect_clicked(move |_| {
                let app = unsafe { &*(ap2 as *const App) };
                let diag = serde_json::json!({
                    "app": "deepseek-harness-native", "version": VERSION, "generatedAt": chrono::Local::now().to_rfc3339(),
                    "dsh": run_cmd("sh", &["-c", "dsh --version 2>&1 || echo 未安装"]).trim(),
                    "node": run_cmd("sh", &["-c", "node --version 2>&1 || echo 未安装"]).trim(),
                    "platform": "linux", "arch": std::env::consts::ARCH,
                    "model": app.cfg.borrow().model.clone(), "baseUrl": app.cfg.borrow().base_url.clone(),
                    "workspace": app.cfg.borrow().workspace.clone(), "apiKeyConfigured": !app.cfg.borrow().api_key.trim().is_empty(),
                    "installedPlugins": load_installed_plugins(),
                    "sessions": app.sessions.borrow().len(), "tasks": app.tasks.borrow().len(), "memories": app.memories.borrow().len(), "skills": app.skills.borrow().len(),
                    "configFile": cfg_path().display().to_string(), "dshProfileWebDir": format!("{}/.dsh/profiles/web", home_dir().display()),
                });
                let p = cfg_dir().join(format!("diagnostics-{}.json", chrono::Local::now().format("%Y%m%d-%H%M%S")));
                ensure_private_dir(&cfg_dir());
                write_private(&p, &serde_json::to_string_pretty(&diag).unwrap_or_default());
                st.set_text(&format!("诊断信息已导出：{}", p.display()));
                let _ = &st;
            });
        }
        {
            let st = dstatus.clone(); let cfg = self.cfg.borrow().clone();
            b_preset.connect_clicked(move |_| {
                let preset = serde_json::json!({
                    "format": "dshpreset", "version": 1, "name": "DeepSeek Harness Native Preset",
                    "createdAt": chrono::Local::now().to_rfc3339(),
                    "settings": { "model": cfg.model, "baseUrl": cfg.base_url, "workspace": cfg.workspace, "permission": cfg.permission, "mode": cfg.mode },
                    "plugins": load_installed_plugins().into_iter().map(|s| serde_json::json!({"slug": s})).collect::<Vec<_>>(),
                    "note": "不包含 API Key；可在 web-casa/DeepSeek-Harness-Desktop 中作为预设参考导入"
                });
                let p = cfg_dir().join(format!("export-{}.dshpreset", chrono::Local::now().format("%Y%m%d-%H%M%S")));
                ensure_private_dir(&cfg_dir());
                write_private(&p, &serde_json::to_string_pretty(&preset).unwrap_or_default());
                st.set_text(&format!("预设已导出：{}", p.display()));
            });
        }
        rt.pack_start(&rtin, true, true, 0); self.plugins_box.pack_start(&rt, false, false, 0);
        let _ = &ap;
        self.plugins_box.show_all();
    }

    fn rebuild_schedule(&self) {
        for ch in self.schedule_box.children() { self.schedule_box.remove(&ch); }
        let head = GBox::new(Orientation::Vertical, 4);
        let t = lbl("自动化任务", "h2"); t.set_halign(Align::Start); head.pack_start(&t, false, false, 0);
        let sub = lbl("创建可重复执行的任务（每天 / 每小时 / 手动），点击「立即运行」会在新会话中把任务交给当前模型执行，适合日报、巡检、编译检查等。", "sub"); sub.set_halign(Align::Start); sub.set_line_wrap(true); sub.set_max_width_chars(96); head.pack_start(&sub, false, false, 0);
        self.schedule_box.pack_start(&head, false, false, 0);
        let card = GBox::new(Orientation::Vertical, 10); card.style_context().add_class("card"); card.set_margin_top(6);
        let cardin = GBox::new(Orientation::Vertical, 10); cardin.set_margin_top(12); cardin.set_margin_bottom(12); cardin.set_margin_start(14); cardin.set_margin_end(14);
        let name_e = Entry::new(); name_e.set_placeholder_text(Some("任务名称，例如：每日 ROM 构建巡检"));
        let prompt_e = Entry::new(); prompt_e.set_placeholder_text(Some("任务内容 / 提示词，例如：检查当前工作区是否有编译报错并总结"));
        let combo = ComboBoxText::new(); combo.style_context().add_class("combo"); combo.append(Some("每天 09:00"), "每天 09:00"); combo.append(Some("每小时"), "每小时"); combo.append(Some("手动"), "手动"); combo.set_active(Some(2));
        let row1 = GBox::new(Orientation::Horizontal, 8); name_e.set_hexpand(true); combo.set_size_request(120, -1); row1.pack_start(&name_e, true, true, 0); row1.pack_start(&combo, false, false, 0);
        let row2 = GBox::new(Orientation::Horizontal, 8); prompt_e.set_hexpand(true); let add = Button::with_label("新建任务"); add.style_context().add_class("accent"); row2.pack_start(&prompt_e, true, true, 0); row2.pack_start(&add, false, false, 0);
        cardin.pack_start(&row1, false, false, 0); cardin.pack_start(&row2, false, false, 0);
        let hint = lbl("说明：定时任务由应用内后台调度器每 20 秒检查一次，到点后自动在新会话中运行（需要保持应用打开，且上一轮对话已结束）；也可以随时点击「立即运行」。", "meta"); hint.set_halign(Align::Start); hint.set_line_wrap(true);
        cardin.pack_start(&hint, false, false, 0); card.pack_start(&cardin, true, true, 0);
        self.schedule_box.pack_start(&card, false, false, 0);
        let ap = self as *const App as usize;
        { let ap2 = ap; let ne = name_e.clone(); let pe = prompt_e.clone(); let co = combo.clone();
          add.connect_clicked(move |_| {
              let app = unsafe { &*(ap2 as *const App) };
              let name = ne.text().trim().to_string(); let prompt = pe.text().trim().to_string();
              if name.is_empty() || prompt.is_empty() { return; }
              let sched = co.active_id().map(|s| s.to_string()).unwrap_or_else(|| "手动".into());
              let task = Task { id: chrono::Local::now().format("%Y%m%d%H%M%S%3f").to_string(), name, prompt, schedule: sched, enabled: true, last_run: "尚未运行".into() };
              app.tasks.borrow_mut().insert(0, task); save_json(&tasks_path(), &*app.tasks.borrow()); app.rebuild_schedule();
          });
        }
        let sec = lbl("任务列表", "section"); sec.set_halign(Align::Start); sec.set_margin_top(6); self.schedule_box.pack_start(&sec, false, false, 0);
        let tasks = self.tasks.borrow().clone();
        if tasks.is_empty() {
            let empty = lbl("还没有自动化任务。填写上方名称与内容即可创建第一条任务。", "sub"); empty.set_halign(Align::Start); empty.set_margin_top(6); self.schedule_box.pack_start(&empty, false, false, 0);
        }
        for (i, task) in tasks.iter().enumerate() {
            let c = GBox::new(Orientation::Horizontal, 10); c.style_context().add_class("rowcard"); c.set_margin_top(2);
            let v = GBox::new(Orientation::Vertical, 3); v.set_hexpand(true);
            let top = GBox::new(Orientation::Horizontal, 8);
            let nt = lbl(&task.name, "h3"); nt.set_halign(Align::Start); top.pack_start(&nt, false, false, 0);
            top.pack_start(&lbl(&format!("◷ {}", task.schedule), "taggray"), false, false, 0);
            top.pack_start(&lbl(if task.enabled { "运行中" } else { "已暂停" }, if task.enabled { "tagok" } else { "taggray" }), false, false, 0);
            v.pack_start(&top, false, false, 0);
            let pt = lbl(&task.prompt, "sub"); pt.set_halign(Align::Start); pt.set_line_wrap(true); pt.set_max_width_chars(80); v.pack_start(&pt, false, false, 0);
            let lt = lbl(&format!("上次运行：{}", task.last_run), "meta"); lt.set_halign(Align::Start); v.pack_start(&lt, false, false, 0);
            c.pack_start(&v, true, true, 0);
            let run = Button::with_label("立即运行"); run.style_context().add_class("accent"); run.set_valign(Align::Center);
            let nm = task.name.clone(); let pr = task.prompt.clone(); let ap2 = ap;
            run.connect_clicked(move |_| { let app = unsafe { &*(ap2 as *const App) }; app.run_task_prompt(&nm, &pr, i); });
            c.pack_end(&run, false, false, 0);
            let del = Button::with_label("删除"); del.style_context().add_class("danger"); del.set_valign(Align::Center);
            let ap3 = ap;
            del.connect_clicked(move |_| { let app = unsafe { &*(ap3 as *const App) }; app.tasks.borrow_mut().remove(i); save_json(&tasks_path(), &*app.tasks.borrow()); app.rebuild_schedule(); });
            c.pack_end(&del, false, false, 0);
            let tog = Button::with_label(if task.enabled { "暂停" } else { "启用" }); tog.style_context().add_class("pill"); tog.set_valign(Align::Center);
            let ap4 = ap;
            tog.connect_clicked(move |_| { let app = unsafe { &*(ap4 as *const App) }; { let mut ts = app.tasks.borrow_mut(); if let Some(t) = ts.get_mut(i) { t.enabled = !t.enabled; } save_json(&tasks_path(), &*ts); } app.rebuild_schedule(); });
            c.pack_end(&tog, false, false, 0);
            self.schedule_box.pack_start(&c, false, false, 0);
        }
        self.schedule_box.show_all();
    }

    fn rebuild_skills(&self) {
        for ch in self.skills_box.children() { self.skills_box.remove(&ch); }
        let ap = self as *const App as usize;
        let head = GBox::new(Orientation::Vertical, 4);
        let t = lbl("技能中枢", "h2"); t.set_halign(Align::Start); head.pack_start(&t, false, false, 0);
        let sub = lbl("内置常用技能 + 导入本机 SKILL.md 技能目录（与官方 DSH Skills 约定一致：目录内的 SKILL.md 首行标题作为技能名）。", "sub"); sub.set_halign(Align::Start); sub.set_line_wrap(true); sub.set_max_width_chars(96); head.pack_start(&sub, false, false, 0);
        self.skills_box.pack_start(&head, false, false, 0);
        let s1 = lbl("内置技能", "section"); s1.set_halign(Align::Start); s1.set_margin_top(6); self.skills_box.pack_start(&s1, false, false, 0);
        let builtins = [
            ("编译诊断", "分析构建日志与报错，定位根因与最小修改", "✦"),
            ("代码审查", "审查 diff、风险点与兼容性问题", "✦"),
            ("文档写作", "生成 Markdown 说明、README 与交付文档", "✦"),
            ("终端操作", "模型切到 dsh-agent 后执行本机命令与脚本", "▸"),
            ("联网检索", "通过 dsh 插件或 API 汇总公开资料", "◈"),
            ("深度思考", "选择 DeepSeek-V4.1-Thinking High 展示思考过程", "◎"),
        ];
        for (n, d, ic) in builtins {
            let c = GBox::new(Orientation::Horizontal, 12); c.style_context().add_class("rowcard"); c.set_margin_top(2);
            let i = lbl(ic, "pico"); i.set_valign(Align::Center); c.pack_start(&i, false, false, 0);
            let v = GBox::new(Orientation::Vertical, 2); v.set_hexpand(true);
            let nt = lbl(n, "h3"); nt.set_halign(Align::Start); let dt = lbl(d, "sub"); dt.set_halign(Align::Start); dt.set_line_wrap(true);
            v.pack_start(&nt, false, false, 0); v.pack_start(&dt, false, false, 0); c.pack_start(&v, true, true, 0);
            let tag = lbl("已内置", "tagok"); tag.set_valign(Align::Center); c.pack_end(&tag, false, false, 0);
            self.skills_box.pack_start(&c, false, false, 0);
        }
        let s2 = lbl("本机导入技能", "section"); s2.set_halign(Align::Start); s2.set_margin_top(8); self.skills_box.pack_start(&s2, false, false, 0);
        let custom = self.skills.borrow().clone();
        if custom.is_empty() {
            let empty = lbl("尚未导入本地技能。点击下方「导入技能目录…」选择包含 SKILL.md 的文件夹。", "sub"); empty.set_halign(Align::Start); self.skills_box.pack_start(&empty, false, false, 0);
        }
        for (i, sk) in custom.iter().enumerate() {
            let c = GBox::new(Orientation::Horizontal, 12); c.style_context().add_class("rowcard"); c.set_margin_top(2);
            let v = GBox::new(Orientation::Vertical, 2); v.set_hexpand(true);
            let nt = lbl(&sk.name, "h3"); nt.set_halign(Align::Start); let dt = lbl(&sk.desc, "sub"); dt.set_halign(Align::Start); dt.set_line_wrap(true);
            let pt = lbl(&format!("路径：{}", sk.path), "meta"); pt.set_halign(Align::Start);
            v.pack_start(&nt, false, false, 0); v.pack_start(&dt, false, false, 0); v.pack_start(&pt, false, false, 0); c.pack_start(&v, true, true, 0);
            let del = Button::with_label("移除"); del.style_context().add_class("danger"); del.set_valign(Align::Center); let ap2 = ap;
            del.connect_clicked(move |_| { let app = unsafe { &*(ap2 as *const App) }; app.skills.borrow_mut().remove(i); save_json(&skills_path(), &*app.skills.borrow()); app.rebuild_skills(); });
            c.pack_end(&del, false, false, 0);
            self.skills_box.pack_start(&c, false, false, 0);
        }
        let btns = GBox::new(Orientation::Horizontal, 8); btns.set_margin_top(4);
        let imp = Button::with_label("导入技能目录…"); imp.style_context().add_class("accent");
        let win = self.win.clone(); let ap2 = ap;
        imp.connect_clicked(move |_| {
            let d = FileChooserDialog::new(Some("选择包含 SKILL.md 的技能目录"), Some(&win), FileChooserAction::SelectFolder);
            d.add_buttons(&[("取消", gtk::ResponseType::Cancel), ("导入", gtk::ResponseType::Accept)]);
            if d.run() == gtk::ResponseType::Accept {
                if let Some(f) = d.file() { if let Some(p) = f.path() {
                    let md = p.join("SKILL.md");
                    if let Ok(txt) = fs::read_to_string(&md) {
                        let mut name = p.file_name().map(|x| x.to_string_lossy().to_string()).unwrap_or_else(|| "自定义技能".into());
                        let mut desc = String::new();
                        for line in txt.lines() { let l = line.trim(); if let Some(h) = l.strip_prefix("# ") { name = h.trim().to_string(); } else if !l.is_empty() && desc.is_empty() && !l.starts_with('#') { desc = l.chars().take(120).collect(); } }
                        if desc.is_empty() { desc = "本机 SKILL.md 技能".into(); }
                        let app = unsafe { &*(ap2 as *const App) };
                        let path_s = p.display().to_string();
                        if !app.skills.borrow().iter().any(|x| x.path == path_s) { app.skills.borrow_mut().push(SkillItem { name, path: path_s, desc }); save_json(&skills_path(), &*app.skills.borrow()); }
                        app.rebuild_skills();
                    }
                }}
            }
            d.close();
        });
        btns.pack_start(&imp, false, false, 0);
        let scan = lbl("同时兼容官方 dsh：dsh plugin add 安装的技能可在 dsh-agent 模式直接使用。", "meta"); btns.pack_start(&scan, false, false, 0);
        self.skills_box.pack_start(&btns, false, false, 0);
        self.skills_box.show_all();
    }

    fn rebuild_memory(&self) {
        for ch in self.memory_box.children() { self.memory_box.remove(&ch); }
        let ap = self as *const App as usize;
        let head = GBox::new(Orientation::Vertical, 4);
        let t = lbl("记忆系统", "h2"); t.set_halign(Align::Start); head.pack_start(&t, false, false, 0);
        let sub = lbl("本地长期记忆保存在 ~/.config/deepseek-harness-native/memory.json；在对话中发送以「记住」开头的消息也会自动写入。", "sub"); sub.set_halign(Align::Start); sub.set_line_wrap(true); sub.set_max_width_chars(96); head.pack_start(&sub, false, false, 0);
        self.memory_box.pack_start(&head, false, false, 0);
        let chk = CheckButton::with_label("在 API 对话中自动注入长期记忆（作为 system 提示）");
        chk.set_active(self.cfg.borrow().memory_enabled);
        { let ap2 = ap; chk.connect_toggled(move |c| { let app = unsafe { &*(ap2 as *const App) }; app.cfg.borrow_mut().memory_enabled = c.is_active(); app.persist_cfg(); }); }
        self.memory_box.pack_start(&chk, false, false, 0);
        let card = GBox::new(Orientation::Horizontal, 8); card.style_context().add_class("card"); card.set_margin_top(4);
        let cardin = GBox::new(Orientation::Horizontal, 8); cardin.set_margin_top(10); cardin.set_margin_bottom(10); cardin.set_margin_start(12); cardin.set_margin_end(12);
        let e = Entry::new(); e.set_placeholder_text(Some("输入要长期记住的内容，例如：我的项目位于 ~/project，使用 Rust + GTK3")); e.set_hexpand(true);
        let add = Button::with_label("添加记忆"); add.style_context().add_class("accent");
        cardin.pack_start(&e, true, true, 0); cardin.pack_end(&add, false, false, 0); card.pack_start(&cardin, true, true, 0);
        self.memory_box.pack_start(&card, false, false, 0);
        { let ap2 = ap; let en = e.clone();
          add.connect_clicked(move |_| {
              let txt = en.text().trim().to_string(); if txt.is_empty() { return; }
              let app = unsafe { &*(ap2 as *const App) };
              app.memories.borrow_mut().insert(0, MemItem { text: txt, created: chrono::Local::now().format("%Y-%m-%d %H:%M").to_string() });
              save_json(&memory_path(), &*app.memories.borrow()); app.rebuild_memory();
          });
        }
        let sec = lbl(&format!("已保存记忆（{} 条）", self.memories.borrow().len()), "section"); sec.set_halign(Align::Start); sec.set_margin_top(6); self.memory_box.pack_start(&sec, false, false, 0);
        let mems = self.memories.borrow().clone();
        if mems.is_empty() {
            let empty = lbl("还没有记忆。添加后，开启自动注入时会在每次 API 对话前发送给模型。", "sub"); empty.set_halign(Align::Start); self.memory_box.pack_start(&empty, false, false, 0);
        }
        for (i, m) in mems.iter().enumerate() {
            let c = GBox::new(Orientation::Horizontal, 10); c.style_context().add_class("rowcard"); c.set_margin_top(2);
            let ic = lbl("●", "pico"); ic.set_valign(Align::Center); c.pack_start(&ic, false, false, 0);
            let v = GBox::new(Orientation::Vertical, 2); v.set_hexpand(true);
            let tx = lbl(&m.text, ""); tx.set_halign(Align::Start); tx.set_line_wrap(true); tx.set_max_width_chars(86); tx.set_xalign(0.0);
            let meta = lbl(&format!("记录于 {}", m.created), "meta"); meta.set_halign(Align::Start);
            v.pack_start(&tx, false, false, 0); v.pack_start(&meta, false, false, 0); c.pack_start(&v, true, true, 0);
            let del = Button::with_label("删除"); del.style_context().add_class("danger"); del.set_valign(Align::Center); let ap2 = ap;
            del.connect_clicked(move |_| { let app = unsafe { &*(ap2 as *const App) }; app.memories.borrow_mut().remove(i); save_json(&memory_path(), &*app.memories.borrow()); app.rebuild_memory(); });
            c.pack_end(&del, false, false, 0);
            self.memory_box.pack_start(&c, false, false, 0);
        }
        self.memory_box.show_all();
    }

    fn rebuild_settings(&self) {
        for ch in self.settings_box.children() { self.settings_box.remove(&ch); }
        let cfg = self.cfg.borrow().clone();
        let head = GBox::new(Orientation::Vertical, 4);
        let t = lbl("设置", "h2"); t.set_halign(Align::Start); head.pack_start(&t, false, false, 0);
        let sub = lbl("DeepSeek Harness Desktop · Linux 原生版 v7.0.1 · 纯 Rust + GTK3 · 官方 DeepSeek 账号 OAuth / 流式工具代理 / 工作区读写与终端审批", "sub");
        sub.set_halign(Align::Start); sub.set_line_wrap(true); sub.set_max_width_chars(96); head.pack_start(&sub, false, false, 0);
        self.settings_box.pack_start(&head, false, false, 0);

        // ===== 官方 DeepSeek 账号（OAuth + PKCE，对应官方 dsh-desktop 账号登录） =====
        let signed = cfg.use_account && !cfg.account_token.is_empty();
        let acc_card = GBox::new(Orientation::Vertical, 10); acc_card.style_context().add_class("card"); acc_card.set_margin_top(6);
        let acc_in = GBox::new(Orientation::Vertical, 8); acc_in.set_margin_top(14); acc_in.set_margin_bottom(14); acc_in.set_margin_start(16); acc_in.set_margin_end(16);
        let acc_title = lbl("DeepSeek 官方账号", "h3"); acc_title.set_halign(Align::Start); acc_in.pack_start(&acc_title, false, false, 0);
        let acc_st_text = if signed { format!("已登录：{}（{}）", if cfg.account_name.is_empty() { "DeepSeek 用户" } else { &cfg.account_name }, if cfg.account_contact.is_empty() { &cfg.account_name } else { &cfg.account_contact }) } else { "未登录。登录后可直接使用官方账号对话（无需 API Key），登录在系统浏览器完成官方授权，令牌只保存在本机 0600 配置文件中。".to_string() };
        let acc_st = lbl(&acc_st_text, "sub");
        acc_st.set_halign(Align::Start); acc_st.set_line_wrap(true); acc_st.set_max_width_chars(96); acc_in.pack_start(&acc_st, false, false, 0);
        let acc_note = lbl(if signed { "当前对话优先使用官方账号（Anthropic Messages 流式接口）；API Key 仅作为可选备用。模型列表来自账号 /models 目录。" } else { "登录后会自动拉取账号可用模型并写入模型菜单；退出登录不会删除会话、记忆与 API Key。" }, "meta");
        acc_note.set_halign(Align::Start); acc_note.set_line_wrap(true); acc_note.set_max_width_chars(96); acc_in.pack_start(&acc_note, false, false, 0);
        let acc_btns = GBox::new(Orientation::Horizontal, 8);
        let login_btn = Button::with_label(if signed { "重新登录官方账号" } else { "登录 DeepSeek 官方账号" }); login_btn.style_context().add_class("accent");
        let logout_btn = Button::with_label("退出官方账号"); logout_btn.style_context().add_class("pill"); logout_btn.set_sensitive(signed);
        let refresh_btn = Button::with_label("刷新账号模型"); refresh_btn.style_context().add_class("pill"); refresh_btn.set_sensitive(signed);
        acc_btns.pack_start(&login_btn, false, false, 0); acc_btns.pack_start(&logout_btn, false, false, 0); acc_btns.pack_start(&refresh_btn, false, false, 0);
        acc_in.pack_start(&acc_btns, false, false, 0); acc_card.pack_start(&acc_in, true, true, 0); self.settings_box.pack_start(&acc_card, false, false, 0);
        let ap_acc = self as *const App as usize;
        { let ap2 = ap_acc; let st = acc_st.clone(); let ap_for_timer = ap_acc;
          login_btn.connect_clicked(move |_| {
              let app = unsafe { &*(ap2 as *const App) };
              let _ = app;
              let st = st.clone();
              st.set_text("正在向 DeepSeek 平台申请授权，并打开系统浏览器…");
              let slot: Arc<Mutex<Option<Result<(String, String, String, Vec<(String, String)>), String>>>> = Arc::new(Mutex::new(None));
              let slot2 = slot.clone(); let prog = Arc::new(Mutex::new(String::from("正在申请官方授权…"))); let prog2 = prog.clone();
              std::thread::spawn(move || {
                  let r = agent::login_blocking(|m| { if let Ok(mut p) = prog2.lock() { *p = m.to_string(); } }).map(|(tok, name, contact)| {
                      if let Ok(mut p) = prog2.lock() { *p = "正在拉取账号可用模型…".into(); }
                      let models = agent::fetch_models(&tok);
                      (tok, name, contact, models)
                  });
                  *slot2.lock().unwrap() = Some(r);
              });
              gtk::glib::timeout_add_local(Duration::from_millis(200), move || {
                  let app = unsafe { &*(ap_for_timer as *const App) };
                  if let Ok(p) = prog.lock() { let t = p.clone(); drop(p); st.set_text(&t); }
                  let done = slot.lock().unwrap().take();
                  if let Some(res) = done {
                      match res {
                          Ok((tok, name, contact, models)) => {
                              { let mut c = app.cfg.borrow_mut(); c.use_account = true; c.account_token = tok; c.account_name = name.clone(); c.account_contact = contact; c.account_models = models; if c.model == "deepseek-chat" { c.model = "deepseek-flash".into(); } save_cfg(&c); }
                              app.account_lbl.set_text(&name); app.update_model_btn(); app.rebuild_settings();
                          }
                          Err(e) => { st.set_text(&format!("登录失败：{}", e)); }
                      }
                      return gtk::glib::ControlFlow::Break;
                  }
                  gtk::glib::ControlFlow::Continue
              });
          });
        }
        { let ap2 = ap_acc;
          logout_btn.connect_clicked(move |_| {
              let app = unsafe { &*(ap2 as *const App) };
              let tok = app.cfg.borrow().account_token.clone();
              { let mut c = app.cfg.borrow_mut(); c.use_account = false; c.account_token.clear(); c.account_name.clear(); c.account_contact.clear(); c.account_models.clear(); if c.model == "deepseek-flash" { c.model = "deepseek-chat".into(); } save_cfg(&c); }
              std::thread::spawn(move || agent::logout(&tok));
              app.rebuild_settings(); app.update_model_btn();
          });
        }
        { let ap2 = ap_acc; let st = acc_st.clone();
          refresh_btn.connect_clicked(move |_| {
              let app = unsafe { &*(ap2 as *const App) };
              let tok = app.cfg.borrow().account_token.clone();
              st.set_text("正在刷新账号模型目录…");
              let slot: Arc<Mutex<Option<Vec<(String, String)>>>> = Arc::new(Mutex::new(None)); let slot2 = slot.clone();
              std::thread::spawn(move || { let models = agent::fetch_models(&tok); *slot2.lock().unwrap() = Some(models); });
              let ap3 = ap2;
              gtk::glib::timeout_add_local(Duration::from_millis(150), move || {
                  let app = unsafe { &*(ap3 as *const App) };
                  let done = slot.lock().unwrap().take();
                  if let Some(models) = done {
                      let n = models.len();
                      { let mut c = app.cfg.borrow_mut(); c.account_models = models; save_cfg(&c); }
                      app.rebuild_settings(); app.update_model_btn();
                      let _ = n; return gtk::glib::ControlFlow::Break;
                  }
                  gtk::glib::ControlFlow::Continue
              });
          });
        }

        let card = GBox::new(Orientation::Vertical, 12); card.style_context().add_class("card"); card.set_margin_top(6);
        let inner = GBox::new(Orientation::Vertical, 12); inner.set_margin_top(14); inner.set_margin_bottom(14); inner.set_margin_start(16); inner.set_margin_end(16);
        let fields: Vec<(&str, &str, bool)> = vec![
            ("API Key（可选备用：DeepSeek 开放平台，也可用环境变量 DEEPSEEK_API_KEY）", &cfg.api_key, true),
            ("Base URL（OpenAI 兼容接口，默认 https://api.deepseek.com）", &cfg.base_url, false),
            ("模型 ID（官方账号模型如 deepseek-flash；API 用 deepseek-chat / deepseek-reasoner；dsh-agent）", &cfg.model, false),
            ("默认工作区", &cfg.workspace, false),
        ];
        let mut entries = Vec::new();
        for (label, val, secret) in fields {
            let row = GBox::new(Orientation::Vertical, 4); let l = lbl(label, "sub"); l.set_halign(Align::Start);
            let e = Entry::new(); e.set_text(val); e.set_placeholder_text(Some(label)); if secret { e.set_visibility(false); e.set_input_purpose(gtk::InputPurpose::Password); }
            row.pack_start(&l, false, false, 0); row.pack_start(&e, false, false, 0); inner.pack_start(&row, false, false, 0); entries.push(e);
        }
        let hint = lbl("官方账号模式：登录后直接用官方账号令牌调用 /anthropic/v1/messages 流式接口，不需要 API Key。API 模式：请求 OpenAI 兼容的 /chat/completions（支持工具调用）。dsh-agent：调用本机官方 dsh CLI（外部运行时）。", "meta");
        hint.set_line_wrap(true); hint.set_halign(Align::Start); inner.pack_start(&hint, false, false, 0);
        let btns = GBox::new(Orientation::Horizontal, 8);
        let save = Button::with_label("保存设置"); save.style_context().add_class("accent");
        let addws = Button::with_label("添加工作区…"); addws.style_context().add_class("pill");
        let env = Button::with_label("运行环境自检"); env.style_context().add_class("pill");
        let open = Button::with_label("安装官方 dsh 0.3.0-rc.5（外部运行时）"); open.style_context().add_class("pill");
        btns.pack_start(&save, false, false, 0); btns.pack_start(&addws, false, false, 0); btns.pack_start(&env, false, false, 0); btns.pack_start(&open, false, false, 0);
        inner.pack_start(&btns, false, false, 0);
        let status = lbl("配置保存于 ~/.config/deepseek-harness-native/config.json", "meta"); status.set_halign(Align::Start); status.set_line_wrap(true); inner.pack_start(&status, false, false, 0);
        card.pack_start(&inner, true, true, 0); self.settings_box.pack_start(&card, false, false, 0);
        let ap = self as *const App as usize;
        { let ap2 = ap; let es = entries.clone(); let st = status.clone();
          save.connect_clicked(move |_| {
              let app = unsafe { &*(ap2 as *const App) };
              { let mut c = app.cfg.borrow_mut(); c.api_key = es[0].text().to_string(); c.base_url = es[1].text().to_string(); c.model = es[2].text().to_string(); let nw = es[3].text().to_string(); c.workspace = nw.clone(); if !nw.is_empty() && !c.workspaces.contains(&nw) { c.workspaces.push(nw); } save_cfg(&c); }
              st.set_text("已保存。新消息将使用最新配置。"); app.update_model_btn(); app.rebuild_sidebar(); app.update_footer();
          });
        }
        { let ap2 = ap; let win = self.win.clone(); let ws_e = entries[3].clone();
          addws.connect_clicked(move |_| {
              let d = FileChooserDialog::new(Some("选择工作区目录"), Some(&win), FileChooserAction::SelectFolder);
              d.add_buttons(&[("取消", gtk::ResponseType::Cancel), ("选择", gtk::ResponseType::Accept)]);
              if d.run() == gtk::ResponseType::Accept { if let Some(f) = d.file() { if let Some(p) = f.path() {
                  let app = unsafe { &*(ap2 as *const App) }; let path = p.display().to_string();
                  ws_e.set_text(&path); { let mut c = app.cfg.borrow_mut(); c.workspace = path.clone(); if !c.workspaces.contains(&path) { c.workspaces.push(path); } save_cfg(&c); }
                  app.rebuild_sidebar(); app.update_footer();
              }}}
              d.close();
          });
        }
        { let st = status.clone(); env.connect_clicked(move |_| { let out = run_cmd("sh", &["-c", "echo dsh:; dsh --version 2>&1 || echo 未安装; echo; echo node:; node --version 2>&1 || echo 未安装; echo; echo npx:; npx --version 2>&1 || echo 未安装"]); st.set_text(out.trim()); }); }
        { let st = status.clone(); open.connect_clicked(move |_| { st.set_text("正在安装 @deepseek-ai/dsh@0.3.0-rc.5（需要网络与 Node/npm）…"); let out = run_cmd("sh", &["-c", "npm install -g @deepseek-ai/dsh@0.3.0-rc.5 2>&1 | tail -5"]); st.set_text(&format!("安装结果：{}", out.trim())); }); }
        let about = GBox::new(Orientation::Vertical, 5); about.style_context().add_class("card"); about.set_margin_top(6);
        let ab_in = GBox::new(Orientation::Vertical, 5); ab_in.set_margin_top(12); ab_in.set_margin_bottom(12); ab_in.set_margin_start(16); ab_in.set_margin_end(16);
        let at = lbl("关于与调研来源", "h3"); at.set_halign(Align::Start); ab_in.pack_start(&at, false, false, 0);
        let ads = lbl("• AustinPerfect/Fusion（Mars 0.8.3）：并入多模型协作工作台——Codex 主控/执行节点、Antigravity(agy)、DeepSeek V4.1 Flash(豆包 CLI) 的本机节点检测、共享上下文、并行派发、任务计划、活动日志、模型调度与结果回写当前会话；纯 Rust 原生化，不引入 Node.js 服务或 WebView\n• deepseek-ai/deepseek-harness（官方 apps/desktop、packages/client）：品牌字标、侧栏面板、标签页、输入框、模型显示名、错误码与浅色主题色取自其源码\n• web-casa/DeepSeek-Harness-Desktop：接入 cordis.run 插件市场（搜索/详情/安装）、离线 .tgz 侧载、diagnostics 诊断与 .dshpreset 预设导出；未采用其 Tauri 壳
• cordis.run：DeepSeek Harness 官方社区插件市场（API v1 目录、slug 与安装命令 dsh plugin --profile web add）；本软件以原生 GTK 界面直连其 API
• dsh-tauri/deepseek-harness-desktop：插件管理、配置/档案、模型配置、远程等桌面能力参考（未采用其 Tauri/Electron 运行时）\n• dataelement/dsh-desktop：模型提供方、工作台/Office/手机连接等产品功能参考（未采用其 Electron 壳）\n• xtekky/deepseek4free：第三方 DeepSeek 私有 API 逆向参考（Python，仅作协议研究，不内置、不依赖）\n• 1sh1ro/ai-api-zhongzhuan：公益/低价 API 中转导航（仅资料），可在设置里自行填写兼容 Base URL 与 Key\n• 其余 deepseek4j / deepcode-cli / DeepSeekBot / train-deepseek-r1 等为 SDK、CLI、Bot 与训练项目，未并入桌面端", "sub");
        ads.set_halign(Align::Start); ads.set_line_wrap(true); ads.set_max_width_chars(92); ads.set_xalign(0.0); ab_in.pack_start(&ads, false, false, 0);
        about.pack_start(&ab_in, true, true, 0); self.settings_box.pack_start(&about, false, false, 0);
        self.settings_box.show_all();
    }

    fn rebuild_panel_context(&self) {
        for ch in self.panel_context_box.children() { self.panel_context_box.remove(&ch); }
        let head = GBox::new(Orientation::Vertical, 4);
        let t = lbl("上下文洞察", "h2"); t.set_halign(Align::Start); head.pack_start(&t, false, false, 0);
        let s = self.cur_session();
        let sub = lbl(&format!("会话「{}」· 工作区 {} · 按 128K 上下文窗口估算", s.title, ws_display(&s.workspace)), "sub"); sub.set_halign(Align::Start); sub.set_line_wrap(true); head.pack_start(&sub, false, false, 0);
        self.panel_context_box.pack_start(&head, false, false, 0);
        let total_chars: usize = s.messages.iter().map(|m| chars_of(&m.content) + chars_of(&m.thought) + chars_of(&m.error)).sum();
        let tokens = est_tokens(&s.messages.iter().map(|m| m.content.clone()).collect::<Vec<_>>().join(""));
        let turns = s.messages.iter().filter(|m| m.role == "user").count();
        let pct = ((tokens as f64 / 128000.0) * 100.0).min(100.0);
        let stats = GBox::new(Orientation::Horizontal, 10); stats.set_margin_top(6);
        for (num, label) in [(format!("{}", turns), "轮次"), (format!("{}", s.messages.len()), "消息"), (format!("~{}", tokens), "估算 tokens"), (format!("{:.1}%", pct), "上下文占用")] {
            let c = GBox::new(Orientation::Vertical, 2); c.style_context().add_class("rowcard"); c.set_size_request(150, -1);
            let n = lbl(&num, "h2"); n.set_halign(Align::Start); let l = lbl(label, "meta"); l.set_halign(Align::Start);
            c.pack_start(&n, false, false, 0); c.pack_start(&l, false, false, 0); stats.pack_start(&c, false, false, 0);
        }
        self.panel_context_box.pack_start(&stats, false, false, 0);
        let pb = ProgressBar::new(); pb.set_fraction(pct / 100.0); pb.set_margin_top(4); self.panel_context_box.pack_start(&pb, false, false, 0);
        let mem = lbl(&format!("总字符 {} · 长期记忆 {} 条（注入：{}）· 权限：{} · 模式：{} · 模型：{}", total_chars, self.memories.borrow().len(), if self.cfg.borrow().memory_enabled { "开" } else { "关" }, self.cfg.borrow().permission, self.cfg.borrow().mode, model_display(&self.cfg.borrow().model)), "meta");
        mem.set_halign(Align::Start); self.panel_context_box.pack_start(&mem, false, false, 0);
        if s.messages.is_empty() {
            let empty = lbl("当前会话还没有消息。发送一条消息后，这里会列出每条消息的字符数与 token 估算。", "sub"); empty.set_halign(Align::Start); self.panel_context_box.pack_start(&empty, false, false, 0);
        }
        for (i, m) in s.messages.iter().enumerate() {
            let card = GBox::new(Orientation::Horizontal, 10); card.style_context().add_class("rowcard"); card.set_margin_top(4);
            card.pack_start(&lbl(if m.role == "user" { "用户" } else { "助手" }, if m.role == "user" { "taggray" } else { "tagok" }), false, false, 0);
            let body = if !m.error.is_empty() { format!("[{}] {}", m.code, m.error) } else if m.content.is_empty() { m.thought.clone() } else { m.content.clone() };
            let preview: String = body.chars().take(90).collect();
            let txt = lbl(&format!("#{}  {}  ·  ~{} tokens", i + 1, preview.replace('\n', " "), est_tokens(&body)), ""); txt.set_xalign(0.0); txt.set_hexpand(true); txt.set_ellipsize(gtk::pango::EllipsizeMode::End);
            card.pack_start(&txt, true, true, 0); card.pack_end(&lbl(&format!("{} 字", chars_of(&body)), "meta"), false, false, 0);
            self.panel_context_box.pack_start(&card, false, false, 0);
        }
        self.panel_context_box.show_all();
    }
}

fn completed_state(app: &App) {
    *app.busy.borrow_mut() = false;
    *app.state_text.borrow_mut() = "就绪".into();
}

fn build_team_view(team_box: &GBox) {
    for ch in team_box.children() { team_box.remove(&ch); }
    let t = lbl("编队", "h3"); t.set_halign(Align::Start); team_box.pack_start(&t, false, false, 0);
    let sub = lbl("官方 DSH 的「编队」用于多智能体协作；v6.0.0 起并入 Fusion Mars 0.8.3 多模型协作；v6.1.0 补齐真实额度查询（Codex / Antigravity，用于额度路由）与按需内置浏览器（「更多 → 内置浏览器」，纯 Rust 原生文字视图，默认不启用）。", "sub"); sub.set_halign(Align::Start); sub.set_line_wrap(true); sub.set_max_width_chars(88); team_box.pack_start(&sub, false, false, 0);
    for (name, desc, tag) in [
        ("主智能体 · 标准模式", "当前会话由所选模型直接回答；上下文、技能与记忆在本机管理。", "运行中"),
        ("dsh-agent 代理", "在设置/模型菜单选择 dsh-agent 后，由本机官方 dsh --profile headless 执行任务，可加载官方插件、技能与 MCP。", "可选"),
        ("Fusion 多模型协作", "左侧「多模型协作」中配置 Codex 主控/执行节点、Antigravity(agy) 与豆包 CLI DeepSeek 节点；共享上下文、并行派发、任务计划、活动日志与结果回写当前对话。", "已接入"),
    ] {
        let c = GBox::new(Orientation::Vertical, 3); c.style_context().add_class("teamcard"); c.set_margin_top(4);
        let top = GBox::new(Orientation::Horizontal, 8); top.pack_start(&lbl(name, "h3"), false, false, 0); top.pack_end(&lbl(tag, "taggray"), false, false, 0);
        c.pack_start(&top, false, false, 0); let d = lbl(desc, "sub"); d.set_halign(Align::Start); d.set_line_wrap(true); d.set_max_width_chars(86); c.pack_start(&d, false, false, 0);
        team_box.pack_start(&c, false, false, 0);
    }
    team_box.show_all();
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--version") { println!("deepseek-harness-native {}（DeepSeek Harness Desktop Linux 原生版 + Fusion {}，纯 Rust + GTK3）", VERSION, fusion::FUSION_VERSION); return; }
    if args.iter().any(|a| a == "--help" || a == "-h") { println!("用法: deepseek-harness-native [--version|--doctor|--fusion-status|--fusion-quota [--json]|--fusion-dispatch <任务> [--nodes id1,id2] [--workspace 目录] [--json]|--browser [网址]|--help]\n纯 Rust + GTK3 DeepSeek Harness 对话客户端：官方风格浅色界面，支持 DeepSeek API、官方 dsh headless、插件/自动化任务/上下文洞察/技能中枢/记忆系统，Fusion 多模型协作、真实额度查询与按需内置浏览器。"); return; }
    if args.iter().any(|a| a == "--fusion-status") {
        let cfg = load_cfg(); let fs = fusion::load_fusion();
        println!("{}", fusion::status_report(&fs, &cfg.workspace));
        return;
    }
    if args.iter().any(|a| a == "--fusion-quota") {
        let snap = usage::snapshot_cached(true);
        if args.iter().any(|a| a == "--json") { println!("{}", serde_json::to_string_pretty(&snap).unwrap_or_default()); }
        else { println!("{}", usage::format_snapshot_plain(&snap)); }
        return;
    }
    let browser_arg: Option<String> = if let Some(pos) = args.iter().position(|a| a == "--browser") {
        Some(args.get(pos + 1).filter(|v| !v.starts_with("--")).cloned().unwrap_or_default())
    } else { None };
    if let Some(pos) = args.iter().position(|a| a == "--fusion-dispatch") {
        let prompt = args.get(pos + 1).cloned().unwrap_or_default();
        if prompt.trim().is_empty() { eprintln!("--fusion-dispatch 需要任务文本"); std::process::exit(2); }
        let mut nodes: Vec<String> = Vec::new();
        let mut ws_override: Option<String> = None;
        let mut j = pos + 2;
        while j < args.len() {
            match args[j].as_str() {
                "--nodes" => { if let Some(v) = args.get(j + 1) { nodes = v.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect(); } j += 2; }
                "--workspace" => { if let Some(v) = args.get(j + 1) { ws_override = Some(v.clone()); } j += 2; }
                _ => { j += 1; }
            }
        }
        let cfg = load_cfg(); let mut settings = fusion::load_fusion();
        let ws = ws_override.unwrap_or(cfg.workspace);
        let _ = usage::warm_cache(1100);
        if nodes.is_empty() { nodes = if settings.selected_nodes.is_empty() { fusion::suggest_nodes(&settings, &prompt) } else { settings.selected_nodes.clone() }; }
        let run = fusion::execute_dispatch(&settings, &prompt, &nodes, &ws);
        fusion::apply_run(&mut settings, &run);
        if args.iter().any(|a| a == "--json") { println!("{}", serde_json::to_string_pretty(&run).unwrap_or_default()); }
        else { println!("{}", fusion::format_run_plain(&run)); }
        return;
    }
    if args.iter().any(|a| a == "--doctor") {
        let cfg = load_cfg();
        println!("deepseek-harness-native {}", VERSION);
        println!("dsh: {}", run_cmd("sh", &["-c", "dsh --version 2>&1 || echo 未安装"]).trim());
        println!("node: {}", run_cmd("sh", &["-c", "node --version 2>&1 || echo 未安装"]).trim());
        println!("配置: {}", cfg_path().display());
        println!("API Key: {}", if cfg.api_key.is_empty() { "未配置" } else { "已配置" });
        println!("工作区: {} · 模型: {} · 模型显示: {}", cfg.workspace, cfg.model, model_display(&cfg.model));
        println!("Fusion: {}", fusion::FUSION_VERSION);
        let fs = fusion::load_fusion();
        for n in &fs.nodes { let (ok, p) = fusion::node_cli_status(n); println!("  - {}: {} ({})", n.title, if ok { "可用" } else { "未安装" }, p); }
        println!("真实额度: codex app-server account/rateLimits/read + agy usage --json（可用 --fusion-quota 查看）");
        println!("内置浏览器: 纯 Rust 原生轻量文字视图（无 WebView/WebKit），入口「更多 → 内置浏览器」，默认不启用");
        return;
    }
    gtk::init().expect("无法初始化 GTK3");
    apply_css();
    let cfg = load_cfg();
    let sessions = load_sessions(&cfg);
    let tasks: Vec<Task> = load_json(&tasks_path());
    let memories: Vec<MemItem> = load_json(&memory_path());
    let skills: Vec<SkillItem> = load_json(&skills_path());
    let fusion_settings = fusion::load_fusion();

    let win = Window::new(gtk::WindowType::Toplevel);
    win.set_title("DeepSeek Harness");
    win.set_default_size(1400, 900);
    win.set_decorated(false);
    win.set_position(gtk::WindowPosition::Center);

    let root = GBox::new(Orientation::Vertical, 0);
    let titlebar = GBox::new(Orientation::Horizontal, 2); titlebar.style_context().add_class("titlebar");
    let icon_small = img(&asset_path("icon.png"), 18, 18); icon_small.set_margin_start(8); titlebar.pack_start(&icon_small, false, false, 0);
    let menu_app = Button::with_label("应用"); menu_app.style_context().add_class("tbmenu");
    let menu_edit = Button::with_label("编辑"); menu_edit.style_context().add_class("tbmenu");
    titlebar.pack_start(&menu_app, false, false, 0); titlebar.pack_start(&menu_edit, false, false, 0);
    titlebar.pack_start(&hbox_space(), true, true, 0);
    let bmin = Button::with_label("—"); bmin.style_context().add_class("winbtn");
    let bmax = Button::with_label("□"); bmax.style_context().add_class("winbtn");
    let bclose = Button::with_label("×"); bclose.style_context().add_class("winbtn");
    titlebar.pack_end(&bclose, false, false, 0); titlebar.pack_end(&bmax, false, false, 0); titlebar.pack_end(&bmin, false, false, 0);
    { let w = win.clone(); bmin.connect_clicked(move |_| w.iconify()); let w = win.clone(); bmax.connect_clicked(move |_| { if w.is_maximized() { w.unmaximize(); } else { w.maximize(); } }); let w = win.clone(); bclose.connect_clicked(move |_| w.close()); let w = win.clone();
      titlebar.connect_button_press_event(move |_, ev| { if ev.button() == 1 { w.begin_move_drag(ev.button() as i32, ev.position().0 as i32, ev.position().1 as i32, ev.time()); } gtk::glib::Propagation::Proceed }); }
    root.pack_start(&titlebar, false, false, 0);

    let body = gtk::Paned::new(Orientation::Horizontal); body.set_wide_handle(false); root.pack_start(&body, true, true, 0);

    // ===================== 侧栏 =====================
    let side = GBox::new(Orientation::Vertical, 0); side.style_context().add_class("side"); side.set_size_request(264, -1);
    let brandrow = GBox::new(Orientation::Horizontal, 0); brandrow.style_context().add_class("brandrow");
    let brand_img = img(&asset_path("brand.png"), 182, 24); brand_img.set_halign(Align::Start);
    brandrow.pack_start(&brand_img, false, false, 0); side.pack_start(&brandrow, false, false, 0);
    let new_wrap = GBox::new(Orientation::Horizontal, 0); new_wrap.set_margin_start(12); new_wrap.set_margin_end(12); new_wrap.set_margin_top(6); new_wrap.set_margin_bottom(8);
    let new_btn = Button::with_label("⊕  新会话"); new_btn.style_context().add_class("newbtn"); new_btn.set_hexpand(true); new_wrap.pack_start(&new_btn, true, true, 0); side.pack_start(&new_wrap, false, false, 0);

    let panel_list = GBox::new(Orientation::Vertical, 2); panel_list.set_margin_start(8); panel_list.set_margin_end(8);
    let mut panel_btns_vec: Vec<(String, Button)> = Vec::new();
    for (id, name, ic) in [("plugins", "插件", "◈"), ("fusion", "多模型协作", "⚡"), ("schedule", "自动化任务", "◷"), ("context", "上下文洞察", "▤"), ("skills", "技能中枢", "✦"), ("memory", "记忆系统", "◎")] {
        let b = row_button(ic, name, "panelrow"); b.set_halign(Align::Fill);
        b.set_size_request(-1, 36);
        panel_list.pack_start(&b, false, false, 0); panel_btns_vec.push((id.to_string(), b));
    }
    let more_btn = row_button("⊞", "更多", "panelrow"); more_btn.set_halign(Align::Fill); more_btn.set_size_request(-1, 36); panel_list.pack_start(&more_btn, false, false, 0);
    side.pack_start(&panel_list, false, false, 0);

    let wsheader = GBox::new(Orientation::Horizontal, 2); wsheader.set_margin_start(14); wsheader.set_margin_end(10); wsheader.set_margin_top(14); wsheader.set_margin_bottom(2);
    wsheader.pack_start(&lbl("工作区", "wshead"), false, false, 0); wsheader.pack_start(&hbox_space(), true, true, 0);
    let b_search = Button::with_label("⌕"); b_search.style_context().add_class("iconmini");
    let b_filter = Button::with_label("☰"); b_filter.style_context().add_class("iconmini");
    let b_addws = Button::with_label("⊕"); b_addws.style_context().add_class("iconmini");
    wsheader.pack_start(&b_search, false, false, 0); wsheader.pack_start(&b_filter, false, false, 0); wsheader.pack_start(&b_addws, false, false, 0);
    side.pack_start(&wsheader, false, false, 0);
    let search_entry = Entry::new(); search_entry.set_placeholder_text(Some("搜索会话…")); search_entry.set_margin_start(12); search_entry.set_margin_end(12); search_entry.set_margin_top(2); search_entry.set_margin_bottom(4); search_entry.set_no_show_all(true); search_entry.set_visible(false);
    side.pack_start(&search_entry, false, false, 0);

    let side_scroll = ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>); side_scroll.style_context().add_class("sidescroll"); side_scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic); side_scroll.set_vexpand(true);
    let sess_box = GBox::new(Orientation::Vertical, 1); sess_box.set_margin_start(8); sess_box.set_margin_end(8); sess_box.set_margin_top(2); sess_box.set_margin_bottom(8);
    side_scroll.add(&sess_box); side.pack_start(&side_scroll, true, true, 0);

    let account = Button::new(); account.style_context().add_class("account"); account.set_halign(Align::Fill);
    let ah = GBox::new(Orientation::Horizontal, 9);
    let user_name = if cfg.use_account && !cfg.account_name.is_empty() { cfg.account_name.clone() } else { std::env::var("USER").unwrap_or_else(|_| "user".into()) };
    let avatar_text = if cfg.use_account && !cfg.account_name.is_empty() { "D".to_string() } else { user_name.chars().next().unwrap_or('U').to_uppercase().to_string() };
    let av = lbl(&avatar_text, "avatar"); av.set_halign(Align::Center); av.set_valign(Align::Center);
    ah.pack_start(&av, false, false, 0); let ul = lbl(&user_name, ""); ul.set_hexpand(true); ul.set_xalign(0.0); ah.pack_start(&ul, true, true, 0); ah.pack_end(&lbl("⚙", "meta"), false, false, 0);
    account.add(&ah); side.pack_start(&account, false, false, 0);
    body.pack1(&side, false, false);

    // ===================== 主区域 =====================
    let panel_stack = Stack::new(); panel_stack.set_hhomogeneous(false); panel_stack.set_vhomogeneous(false); panel_stack.style_context().add_class("main"); panel_stack.set_hexpand(true); panel_stack.set_vexpand(true); body.pack2(&panel_stack, true, false);
    let _ = &body;

    let chat_page = GBox::new(Orientation::Vertical, 0);
    let chathead = GBox::new(Orientation::Vertical, 2); chathead.style_context().add_class("chathead");
    let headrow = GBox::new(Orientation::Horizontal, 6);
    let title_lbl = lbl("新对话", "title"); title_lbl.set_halign(Align::Start);
    let meta_btn = Button::with_label("标准模式  ⌄"); meta_btn.style_context().add_class("modelink");
    headrow.pack_start(&title_lbl, false, false, 0); headrow.pack_start(&meta_btn, false, false, 0); headrow.pack_start(&hbox_space(), true, true, 0);
    chathead.pack_start(&headrow, false, false, 0); chat_page.pack_start(&chathead, false, false, 0);
    let tabrow = GBox::new(Orientation::Horizontal, 20); tabrow.style_context().add_class("tabrow");
    let mut tab_btns_vec: Vec<(String, Button)> = Vec::new();
    for (id, name) in [("chat", "对话"), ("trace", "轨迹"), ("context", "上下文"), ("team", "编队")] {
        let b = Button::with_label(name); b.style_context().add_class("tab"); if id == "chat" { b.style_context().add_class("active"); }
        tabrow.pack_start(&b, false, false, 0); tab_btns_vec.push((id.to_string(), b));
    }
    let tab_more = Button::with_label("⋯"); tab_more.style_context().add_class("tab"); tabrow.pack_start(&tab_more, false, false, 0);
    chat_page.pack_start(&tabrow, false, false, 0);

    let view_stack = Stack::new(); view_stack.set_hhomogeneous(false); view_stack.set_vhomogeneous(false); view_stack.set_vexpand(true);
    let chat_scroll = ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>); chat_scroll.style_context().add_class("chatscroll"); chat_scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic); chat_scroll.set_vexpand(true);
    let chat_box = GBox::new(Orientation::Vertical, 4); chat_box.style_context().add_class("chatbox"); chat_box.set_hexpand(true); chat_box.set_vexpand(true);
    chat_scroll.add(&chat_box); view_stack.add_named(&chat_scroll, "chat");
    let trace_scroll = ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>); trace_scroll.style_context().add_class("logscroll"); trace_scroll.set_policy(gtk::PolicyType::Automatic, gtk::PolicyType::Automatic); trace_scroll.set_margin_start(34); trace_scroll.set_margin_end(34); trace_scroll.set_margin_top(14); trace_scroll.set_margin_bottom(14);
    let trace_frame = GBox::new(Orientation::Vertical, 0); trace_frame.style_context().add_class("logframe"); trace_frame.set_margin_start(4); trace_frame.set_margin_end(4); trace_frame.set_margin_top(4); trace_frame.set_margin_bottom(4);
    let trace_view = TextView::new(); trace_view.style_context().add_class("logview"); trace_view.set_editable(false); trace_view.set_cursor_visible(false); trace_view.set_wrap_mode(gtk::WrapMode::WordChar); trace_view.set_left_margin(12); trace_view.set_right_margin(12); trace_view.set_top_margin(10); trace_view.set_bottom_margin(10);
    trace_frame.pack_start(&trace_view, true, true, 0); trace_scroll.add(&trace_frame); view_stack.add_named(&trace_scroll, "trace");
    let ctx_scroll = ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>); ctx_scroll.style_context().add_class("panelscroll"); ctx_scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    let context_box = GBox::new(Orientation::Vertical, 8); context_box.style_context().add_class("subscrollbox"); context_box.set_hexpand(true); context_box.set_vexpand(true);
    ctx_scroll.add(&context_box); view_stack.add_named(&ctx_scroll, "context");
    let team_scroll = ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>); team_scroll.style_context().add_class("panelscroll"); team_scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    let team_box = GBox::new(Orientation::Vertical, 8); team_box.style_context().add_class("subscrollbox"); team_box.set_hexpand(true); team_box.set_vexpand(true);
    team_scroll.add(&team_box); view_stack.add_named(&team_scroll, "team");

    let chat_overlay = Overlay::new();
    let under = GBox::new(Orientation::Vertical, 0); under.pack_start(&view_stack, true, true, 0);
    let composer_wrap = GBox::new(Orientation::Horizontal, 0); composer_wrap.style_context().add_class("composerwrap"); composer_wrap.set_halign(Align::Fill);
    let inputbox = GBox::new(Orientation::Vertical, 2); inputbox.style_context().add_class("inputbox"); inputbox.set_hexpand(true);
    let input_overlay = Overlay::new();
    let input = TextView::new(); input.style_context().add_class("msginput"); input.set_wrap_mode(gtk::WrapMode::WordChar); input.set_size_request(-1, 50); input.set_margin_top(9); input.set_margin_start(14); input.set_margin_end(14);
    let input_hint = lbl("发消息或创建任务, / 调用指令, @ 文件或对话", "hint"); input_hint.set_halign(Align::Start); input_hint.set_valign(Align::Start); input_hint.set_margin_top(11); input_hint.set_margin_start(17);
    input_overlay.add(&input); input_overlay.add_overlay(&input_hint); input_overlay.set_overlay_pass_through(&input_hint, true);
    inputbox.pack_start(&input_overlay, false, false, 0);
    let inrow = GBox::new(Orientation::Horizontal, 4); inrow.set_margin_start(8); inrow.set_margin_end(8); inrow.set_margin_bottom(7);
    let b_plus = Button::with_label("＋"); b_plus.style_context().add_class("roundbtn");
    let perm_btn = Button::with_label("◎ 完全权限  ⌄"); perm_btn.style_context().add_class("composerchip");
    inrow.pack_start(&b_plus, false, false, 0); inrow.pack_start(&perm_btn, false, false, 0); inrow.pack_start(&hbox_space(), true, true, 0);
    let local_pill = lbl("本地", "pillblue"); local_pill.set_valign(Align::Center); local_pill.set_margin_end(4); inrow.pack_start(&local_pill, false, false, 0);
    let model_btn = Button::with_label("DeepSeek-V4.1-Flash High  ⌄"); model_btn.style_context().add_class("composerchip");
    let send = Button::with_label("↑"); send.style_context().add_class("sendbtn"); send.set_valign(Align::Center);
    inrow.pack_start(&model_btn, false, false, 0); inrow.pack_end(&send, false, false, 0);
    inputbox.pack_start(&inrow, false, false, 0); composer_wrap.pack_start(&inputbox, true, true, 0);
    under.pack_start(&composer_wrap, false, false, 0);
    let footer_lbl = lbl("就绪", "footer"); footer_lbl.set_halign(Align::Center); footer_lbl.set_margin_bottom(7); under.pack_start(&footer_lbl, false, false, 0);
    chat_overlay.add(&under);
    let mem_btn = Button::new(); mem_btn.style_context().add_class("membtn"); mem_btn.set_halign(Align::End); mem_btn.set_valign(Align::End); mem_btn.set_margin_end(22); mem_btn.set_margin_bottom(134);
    { let mh = GBox::new(Orientation::Horizontal, 6); mh.pack_start(&lbl("●", "pinkdot"), false, false, 0); mh.pack_start(&lbl("Memory", ""), false, false, 0); mem_btn.add(&mh); }
    chat_overlay.add_overlay(&mem_btn);
    chat_page.pack_start(&chat_overlay, true, true, 0);
    panel_stack.add_named(&chat_page, "chat");

    let make_panel_scroll = || -> (ScrolledWindow, GBox) {
        let sc = ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>); sc.style_context().add_class("panelscroll"); sc.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
        let b = GBox::new(Orientation::Vertical, 10); b.style_context().add_class("panelscrollbox"); b.set_hexpand(true); b.set_vexpand(true);
        sc.add(&b); (sc, b)
    };
    let (pl_scroll, plugins_box) = make_panel_scroll(); panel_stack.add_named(&pl_scroll, "plugins");
    let (fu_scroll, fusion_box) = make_panel_scroll(); panel_stack.add_named(&fu_scroll, "fusion");
    let (sc_scroll, schedule_box) = make_panel_scroll(); panel_stack.add_named(&sc_scroll, "schedule");
    let (co_scroll, panel_context_box) = make_panel_scroll(); panel_stack.add_named(&co_scroll, "context");
    let (sk_scroll, skills_box) = make_panel_scroll(); panel_stack.add_named(&sk_scroll, "skills");
    let (me_scroll, memory_box) = make_panel_scroll(); panel_stack.add_named(&me_scroll, "memory");
    let (se_scroll, settings_box) = make_panel_scroll(); panel_stack.add_named(&se_scroll, "settings");

    let state_text = RefCell::new("就绪".to_string());
    let pending: Arc<Mutex<Option<Result<(String, String), (String, String)>>>> = Arc::new(Mutex::new(None));
    let app = Rc::new(App {
        win: win.clone(), panel_stack: panel_stack.clone(), view_stack: view_stack.clone(),
        cfg: RefCell::new(cfg.clone()), sessions: RefCell::new(sessions), current: RefCell::new(0),
        tasks: RefCell::new(tasks), memories: RefCell::new(memories), skills: RefCell::new(skills),
        sess_box: sess_box.clone(), search_entry: search_entry.clone(), panel_btns: RefCell::new(panel_btns_vec), panel_context_box: panel_context_box.clone(),
        chat_box: chat_box.clone(), chat_scroll: chat_scroll.clone(), title_lbl: title_lbl.clone(), meta_btn: meta_btn.clone(),
        tab_btns: tab_btns_vec, input: input.clone(), input_hint: input_hint.clone(), model_btn: model_btn.clone(), perm_btn: perm_btn.clone(), footer_lbl: footer_lbl.clone(),
        trace_view: trace_view.clone(), context_box: context_box.clone(), team_box: team_box.clone(),
        plugins_box, schedule_box, skills_box, memory_box, settings_box,
        fusion_box, fusion: RefCell::new(fusion_settings), fusion_busy: RefCell::new(false),
        fusion_pending: Arc::new(Mutex::new(None)), fusion_draft: RefCell::new(String::new()),
        usage: RefCell::new(None), usage_busy: RefCell::new(false), usage_pending: Arc::new(Mutex::new(None)),
        state_text, busy: RefCell::new(false), pending,
        agent_events: Arc::new(Mutex::new(None)), account_lbl: ul.clone(),
    });
    let ap = Rc::as_ptr(&app) as usize;

    { let ap2 = ap; new_btn.connect_clicked(move |_| { let app = unsafe { &*(ap2 as *const App) }; app.new_session(); }); }
    for (id, b) in app.panel_btns.borrow().iter() {
        let id = id.clone(); let ap2 = ap;
        b.connect_clicked(move |_| { let app = unsafe { &*(ap2 as *const App) }; app.show_panel(&id); });
    }
    { let ap2 = ap; account.connect_clicked(move |_| { let app = unsafe { &*(ap2 as *const App) }; app.show_panel("settings"); }); }
    { let ap2 = ap; let se = search_entry.clone(); b_search.connect_clicked(move |_| { let vis = !gtk::prelude::WidgetExt::is_visible(&se); se.set_visible(vis); if vis { se.grab_focus(); } else { se.set_text(""); let app = unsafe { &*(ap2 as *const App) }; app.rebuild_sidebar(); } }); }
    { let ap2 = ap; b_filter.connect_clicked(move |_| { let app = unsafe { &*(ap2 as *const App) }; app.show_panel("context"); }); }
    { let ap2 = ap; let win = win.clone(); b_addws.connect_clicked(move |_| {
        let d = FileChooserDialog::new(Some("添加工作区目录"), Some(&win), FileChooserAction::SelectFolder); d.add_buttons(&[("取消", gtk::ResponseType::Cancel), ("添加", gtk::ResponseType::Accept)]);
        if d.run() == gtk::ResponseType::Accept { if let Some(f) = d.file() { if let Some(p) = f.path() {
            let app = unsafe { &*(ap2 as *const App) }; let path = p.display().to_string(); { let mut c = app.cfg.borrow_mut(); c.workspace = path.clone(); if !c.workspaces.contains(&path) { c.workspaces.push(path); } save_cfg(&c); } app.rebuild_sidebar(); app.update_footer();
        }}} d.close();
    }); }
    { let ap2 = ap; let se = search_entry.clone(); se.connect_changed(move |_| { let app = unsafe { &*(ap2 as *const App) }; app.rebuild_sidebar(); }); }

    { let ap2 = ap; let btn = more_btn.clone(); let btn2 = btn.clone();
      btn.connect_clicked(move |_| {
          let app = unsafe { &*(ap2 as *const App) };
          let pop = Popover::new(None::<&gtk::Widget>); pop.set_relative_to(Some(&btn2)); pop.style_context().add_class("pop");
          let vb = GBox::new(Orientation::Vertical, 2);
          for (label, action) in [("设置", "settings"), ("多模型协作", "fusion"), ("内置浏览器", "browser"), ("插件市场", "plugins"), ("记忆系统", "memory"), ("上下文洞察", "context"), ("清空当前对话", "clear"), ("关于", "about")] {
              let b = Button::with_label(label); let pop2 = pop.clone(); let ap3 = ap2;
              b.connect_clicked(move |_| { let app = unsafe { &*(ap3 as *const App) }; pop2.popdown(); match action { "clear" => app.clear_current(), "about" => app.show_panel("settings"), "browser" => browser::open(Some(&app.win), None), n => app.show_panel(n) } });
              vb.pack_start(&b, false, false, 0);
          }
          pop.add(&vb); pop.show_all(); pop.popup();
      });
    }
    { let ap2 = ap; let btn = menu_app.clone(); let btn2 = btn.clone();
      btn.connect_clicked(move |_| {
          let app = unsafe { &*(ap2 as *const App) };
          let pop = Popover::new(None::<&gtk::Widget>); pop.set_relative_to(Some(&btn2)); pop.style_context().add_class("pop");
          let vb = GBox::new(Orientation::Vertical, 2);
          for (label, action) in [("新建会话", "new"), ("内置浏览器", "browser"), ("设置…", "settings"), ("退出", "quit")] {
              let b = Button::with_label(label); let pop2 = pop.clone(); let ap3 = ap2;
              b.connect_clicked(move |_| { let app = unsafe { &*(ap3 as *const App) }; pop2.popdown(); match action { "new" => app.new_session(), "browser" => browser::open(Some(&app.win), None), "settings" => app.show_panel("settings"), _ => app.win.close() } });
              vb.pack_start(&b, false, false, 0);
          }
          pop.add(&vb); pop.show_all(); pop.popup();
      });
    }
    { let ap2 = ap; let btn = menu_edit.clone(); let btn2 = btn.clone();
      btn.connect_clicked(move |_| {
          let app = unsafe { &*(ap2 as *const App) };
          let pop = Popover::new(None::<&gtk::Widget>); pop.set_relative_to(Some(&btn2)); pop.style_context().add_class("pop");
          let vb = GBox::new(Orientation::Vertical, 2);
          for (label, action) in [("复制最后一条回复", "copy"), ("清空输入框", "cleari"), ("清空当前对话", "clear")] {
              let b = Button::with_label(label); let pop2 = pop.clone(); let ap3 = ap2;
              b.connect_clicked(move |_| {
                  let app = unsafe { &*(ap3 as *const App) }; pop2.popdown();
                  match action {
                      "copy" => { let s = app.cur_session(); if let Some(m) = s.messages.iter().rev().find(|m| m.error.is_empty() && !m.content.is_empty()) { let cb = gtk::Clipboard::get(&gtk::gdk::SELECTION_CLIPBOARD); cb.set_text(&m.content); } }
                      "cleari" => { app.input.buffer().unwrap().set_text(""); }
                      _ => app.clear_current(),
                  }
              });
              vb.pack_start(&b, false, false, 0);
          }
          pop.add(&vb); pop.show_all(); pop.popup();
      });
    }
    for (id, b) in app.tab_btns.iter() {
        let id = id.clone(); let ap2 = ap;
        b.connect_clicked(move |_| { let app = unsafe { &*(ap2 as *const App) }; app.switch_tab(&id); });
    }
    { let ap2 = ap; let tm2 = tab_more.clone(); tab_more.connect_clicked(move |_| {
        let app = unsafe { &*(ap2 as *const App) };
        let pop = Popover::new(None::<&gtk::Widget>); pop.set_relative_to(Some(&tm2)); pop.style_context().add_class("pop");
        let vb = GBox::new(Orientation::Vertical, 2);
        for (label, act) in [("复制最后一条回复", "copy"), ("导出会话为 Markdown", "export"), ("清空当前对话", "clear")] {
            let b = Button::with_label(label); let pop2 = pop.clone(); let ap3 = ap2;
            b.connect_clicked(move |_| {
                let app = unsafe { &*(ap3 as *const App) }; pop2.popdown();
                match act {
                    "copy" => { let s = app.cur_session(); if let Some(m) = s.messages.iter().rev().find(|m| m.error.is_empty() && !m.content.is_empty()) { let cb = gtk::Clipboard::get(&gtk::gdk::SELECTION_CLIPBOARD); cb.set_text(&m.content); } }
                    "export" => { let s = app.cur_session(); let md: String = s.messages.iter().map(|m| format!("## {}\n\n{}\n", if m.role == "user" { "用户" } else { "助手" }, if !m.error.is_empty() { format!("> 错误 [{}]：{}", m.code, m.error) } else { m.content.clone() })).collect(); let path = PathBuf::from(&s.workspace).join(format!("dsh-session-{}.md", s.id)); let _ = fs::write(&path, md); app.state_text.replace(format!("已导出 {}", path.display())); app.update_footer(); }
                    _ => app.clear_current(),
                }
            });
            vb.pack_start(&b, false, false, 0);
        }
        pop.add(&vb); pop.show_all(); pop.popup();
    }); }
    { let ap2 = ap; let ih = input_hint.clone(); input.buffer().unwrap().connect_changed(move |b| { let empty = b.text(&b.start_iter(), &b.end_iter(), false).map(|g| g.trim().is_empty()).unwrap_or(true); let _ = ih.set_visible(empty); let _ = ap2; }); }
    { let ap2 = ap; send.connect_clicked(move |_| { let app = unsafe { &*(ap2 as *const App) }; let buf = app.input.buffer().unwrap(); let text = buf.text(&buf.start_iter(), &buf.end_iter(), false).unwrap_or_default().to_string(); app.submit(text); }); }
    { let ap2 = ap; input.connect_key_press_event(move |_, ev| { if *ev.keyval() == 0xff0d && !ev.state().contains(gtk::gdk::ModifierType::SHIFT_MASK) { let app = unsafe { &*(ap2 as *const App) }; let buf = app.input.buffer().unwrap(); let text = buf.text(&buf.start_iter(), &buf.end_iter(), false).unwrap_or_default().to_string(); app.submit(text); return gtk::glib::Propagation::Stop; } gtk::glib::Propagation::Proceed }); }
    { let ap2 = ap; let win = win.clone(); b_plus.connect_clicked(move |_| {
        let app = unsafe { &*(ap2 as *const App) };
        let d = FileChooserDialog::new(Some("选择要引用的文件"), Some(&win), FileChooserAction::Open); d.add_buttons(&[("取消", gtk::ResponseType::Cancel), ("引用", gtk::ResponseType::Accept)]);
        if d.run() == gtk::ResponseType::Accept { if let Some(f) = d.file() { if let Some(p) = f.path() { app.input.buffer().unwrap().insert_at_cursor(&format!("@{} ", p.display())); app.input.grab_focus(); } } } d.close();
    }); }
    { let ap2 = ap; let b = perm_btn.clone(); let b2 = b.clone(); b.connect_clicked(move |_| { let app = unsafe { &*(ap2 as *const App) }; app.open_perm_menu(&b2); }); }
    { let ap2 = ap; let b = model_btn.clone(); let b2 = b.clone(); b.connect_clicked(move |_| { let app = unsafe { &*(ap2 as *const App) }; app.open_model_menu(&b2); }); }
    { let ap2 = ap; let b = meta_btn.clone(); let b2 = b.clone(); b.connect_clicked(move |_| { let app = unsafe { &*(ap2 as *const App) }; app.open_mode_menu(&b2); }); }
    { let ap2 = ap; mem_btn.connect_clicked(move |_| { let app = unsafe { &*(ap2 as *const App) }; app.show_panel("memory"); }); }

    build_team_view(&team_box);
    body.set_position(264);
    app.update_model_btn();
    app.rebuild_sidebar();
    app.refresh_chat();
    app.update_footer();
    win.add(&root);
    win.connect_destroy(|_| gtk::main_quit());
    win.show_all();
    search_entry.set_visible(false);
    app.show_panel("chat");
    input.grab_focus();
    if let Some(bu) = browser_arg { browser::open(Some(&win), if bu.trim().is_empty() { None } else { Some(bu.trim()) }); }
    // 后台调度器：每 20 秒检查一次启用的定时任务（应用运行期间生效）
    { let ap2 = ap;
      gtk::glib::timeout_add_seconds_local(20, move || {
          let app = unsafe { &*(ap2 as *const App) };
          if *app.busy.borrow() { return gtk::glib::ControlFlow::Continue; }
          let now = chrono::Local::now();
          let hour_key = now.format("%Y-%m-%d %H").to_string();
          let day_key = now.format("%Y-%m-%d").to_string();
          let hm = now.format("%H:%M").to_string();
          let picked: Option<(usize, String, String)> = {
              let ts = app.tasks.borrow();
              ts.iter().enumerate().find_map(|(i, t)| {
                  if !t.enabled { return None; }
                  let due = if t.schedule == "每小时" { !t.last_run.starts_with(&hour_key) }
                      else if let Some(time) = t.schedule.strip_prefix("每天 ") { hm.as_str() >= time.trim() && !t.last_run.starts_with(&day_key) }
                      else { false };
                  if due { Some((i, t.name.clone(), t.prompt.clone())) } else { None }
              })
          };
          if let Some((i, name, prompt)) = picked { app.run_task_prompt(&name, &prompt, i); }
          gtk::glib::ControlFlow::Continue
      });
    }
    gtk::main();
}