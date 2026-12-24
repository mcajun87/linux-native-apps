//! 内置浏览器（纯 Rust 原生轻量视图，无 WebView/WebKit）
//! 行为对照 AustinPerfect/Fusion macos/FusionBrowser.swift：
//! - 工具栏：后退 / 前进 / 刷新 / 地址栏 / 用系统浏览器打开
//! - 地址补全：`//` → https:，无协议时 localhost/127.0.0.1/::1/[::1] 用 http，其余 https
//! - 仅允许 http/https，禁止带账号密码的 URL；不持久化任何 Cookie/缓存
//! 与 macOS WKWebView 的差异：本端遵守「纯 Rust 原生、不内嵌 WebView/WebKit」，改为 ureq 抓取 +
//! 原生 HTML→文字排版渲染（标题、正文、链接列表）；复杂页面可一键交给系统浏览器。
use gtk::prelude::*;
use gtk::{Align, Box as GBox, Button, Entry, Label, Orientation, ScrolledWindow, TextView, Window, WrapMode};
use std::cell::{Cell, RefCell};
use std::io::Read;
use std::process::{Command, Stdio};
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

const MAX_BYTES: u64 = 2 * 1024 * 1024;
const MAX_TEXT_CHARS: usize = 200_000;

#[derive(Clone, Debug, PartialEq)]
pub struct RenderedPage {
    pub title: String,
    pub text: String,
    pub links: Vec<(String, String)>,
}

fn is_local_host(host: &str) -> bool {
    let h = host.trim_matches(|c| c == '[' || c == ']').to_ascii_lowercase();
    matches!(h.as_str(), "localhost" | "127.0.0.1" | "::1")
}

/// 把地址栏输入补全为完整 URL（与上游 FusionBrowser.openAddress 一致）。
pub fn normalize_input(entered: &str) -> Result<String, String> {
    let entered = entered.trim();
    if entered.is_empty() { return Err("请输入网址。".into()); }
    let value = if entered.starts_with("//") {
        format!("https:{}", entered)
    } else if entered.contains("://") {
        entered.to_string()
    } else {
        // 无 "://" 但形如 scheme:...（且冒号后不是纯端口数字）一律拒绝，例如 javascript:alert(1)、mailto:、file:。
        if let Some(colon) = entered.find(':') {
            let prefix = &entered[..colon];
            let rest = &entered[colon + 1..];
            let before_path = rest.split(['/', '?', '#']).next().unwrap_or("");
            if !prefix.is_empty() && prefix.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
                && !(!before_path.is_empty() && before_path.chars().all(|c| c.is_ascii_digit())) {
                return Err("请输入有效的 HTTP 或 HTTPS 网址。".into());
            }
        }
        let authority = entered.split(['/', '?', '#']).next().unwrap_or("");
        let host = if authority.starts_with('[') {
            authority.split(']').next().map(|s| format!("{}]", s)).unwrap_or_default()
        } else {
            authority.split(':').next().unwrap_or("").to_string()
        };
        format!("{}{}", if is_local_host(&host) { "http://" } else { "https://" }, entered)
    };
    if permitted(&value) { Ok(value) } else { Err("请输入有效的 HTTP 或 HTTPS 网址。".into()) }
}

fn split_url(url: &str) -> Option<(String, String, Option<u16>)> {
    let (scheme, rest) = url.split_once("://")?;
    let scheme = scheme.to_ascii_lowercase();
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if authority.is_empty() { return None; }
    let (host, port) = if let Some(after) = authority.strip_prefix('[') {
        let end = after.find(']')?;
        let host = after[..end].to_string();
        let tail = &after[end + 1..];
        let port = if let Some(p) = tail.strip_prefix(':') { Some(p.parse::<u16>().ok()?) } else if tail.is_empty() { None } else { return None; };
        (host, port)
    } else if let Some((h, p)) = authority.rsplit_once(':') {
        // 仅当冒号后全是数字时视作端口，避免把 IPv6 误拆。
        if !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()) {
            (h.to_string(), Some(p.parse::<u16>().ok()?))
        } else { return None; }
    } else {
        (authority.to_string(), None)
    };
    if host.is_empty() { return None; }
    Some((scheme, host, port))
}

/// 与上游 permitted 对齐：仅 http/https、有主机名、无 user:pass。
pub fn permitted(url: &str) -> bool {
    if url.chars().any(|c| c.is_whitespace() || c.is_control()) { return false; }
    let Some((scheme, host, _)) = split_url(url) else { return false };
    if scheme != "http" && scheme != "https" { return false; }
    if host.is_empty() { return false; }
    let rest = url.split_once("://").map(|(_, r)| r).unwrap_or("");
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if authority.contains('@') { return false; }
    true
}

fn decode_entities(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    let bytes = s.as_bytes();
    while i < s.len() {
        if bytes[i] == b'&' {
            if let Some(semi) = s[i..].find(';').filter(|d| *d <= 12) {
                let ent = &s[i + 1..i + semi];
                let decoded: Option<String> = match ent {
                    "amp" => Some("&".into()), "lt" => Some("<".into()), "gt" => Some(">".into()),
                    "quot" => Some("\"".into()), "apos" => Some("'".into()), "nbsp" => Some(" ".into()),
                    "mdash" => Some("—".into()), "ndash" => Some("–".into()), "hellip" => Some("…".into()),
                    "copy" => Some("©".into()), "middot" => Some("·".into()), "laquo" => Some("«".into()), "raquo" => Some("»".into()),
                    _ if ent.starts_with("#x") || ent.starts_with("#X") => u32::from_str_radix(&ent[2..], 16).ok().and_then(char::from_u32).map(|c| c.to_string()),
                    _ if ent.starts_with('#') => ent[1..].parse::<u32>().ok().and_then(char::from_u32).map(|c| c.to_string()),
                    _ => None,
                };
                if let Some(d) = decoded { out.push_str(&d); i += semi + 1; continue; }
            }
            out.push('&'); i += 1;
        } else {
            let ch = s[i..].chars().next().unwrap();
            out.push(ch); i += ch.len_utf8();
        }
    }
    out
}

fn find_ci(hay: &str, lower: &str, needle: &str, from: usize) -> Option<usize> {
    if from >= lower.len() { return None; }
    lower[from..].find(needle).map(|p| p + from).filter(|p| hay.is_char_boundary(*p))
}

/// 轻量 HTML→可读文字：去 script/style/head，块级标签换行，保留标题与链接列表。
pub fn render_html(html: &str, base_url: &str) -> RenderedPage {
    let lower = html.to_ascii_lowercase();
    // 标题
    let mut title = String::new();
    if let Some(t0) = find_ci(html, &lower, "<title", 0) {
        if let Some(gt) = find_ci(html, &lower, ">", t0) {
            if let Some(t1) = find_ci(html, &lower, "</title", gt) {
                title = decode_entities(&html[gt + 1..t1]).split_whitespace().collect::<Vec<_>>().join(" ");
            }
        }
    }
    // 去掉 head / script / style / noscript / svg / template 内容
    let mut body = html.to_string();
    for tag in ["head", "script", "style", "noscript", "svg", "template"] {
        let open = format!("<{}", tag);
        loop {
            let low = body.to_ascii_lowercase();
            let Some(a) = low.find(&open) else { break };
            // 避免匹配到 <header> 之类（对 head 检查紧随字符不是字母）
            let after = low.as_bytes().get(a + open.len()).copied().unwrap_or(b'>');
            if after.is_ascii_alphanumeric() || after == b'-' { break; }
            let close = format!("</{}", tag);
            if let Some(rel) = low[a..].find(&close) {
                let end = low[a + rel..].find('>').map(|p| a + rel + p + 1).unwrap_or(body.len());
                body.replace_range(a..end, " ");
            } else {
                body.truncate(a);
                break;
            }
        }
    }
    let low = body.to_ascii_lowercase();
    let mut out = String::new();
    let mut links: Vec<(String, String)> = Vec::new();
    let mut i = 0usize;
    let mut pending_link: Option<(String, String)> = None; // (href, text)
    let block_tags = ["p", "div", "section", "article", "header", "footer", "nav", "main", "aside", "ul", "ol", "tr", "table", "pre", "blockquote", "form", "hr", "figure", "figcaption", "h1", "h2", "h3", "h4", "h5", "h6"];
    while i < body.len() {
        if low.as_bytes()[i] == b'<' {
            if let Some(rel_end) = low[i..].find('>') {
                let end = i + rel_end;
                let raw_tag = body[i + 1..end].trim();
                let closing = raw_tag.starts_with('/');
                let tag_str = raw_tag.trim_start_matches('/').trim();
                let name: String = tag_str.chars().take_while(|c| c.is_ascii_alphanumeric()).collect::<String>().to_ascii_lowercase();
                let attrs = &tag_str[name.len()..];
                if name == "br" { out.push('\n'); }
                else if name == "li" { if !out.ends_with('\n') { out.push('\n'); } if !closing { out.push_str("• "); } }
                else if name == "td" || name == "th" { out.push_str("  "); }
                else if block_tags.contains(&name.as_str()) { if !out.ends_with('\n') { out.push('\n'); } if !closing && (name.starts_with('h') && name.len() == 2 || name == "tr") { out.push('\n'); } }
                else if name == "a" {
                    if !closing {
                        if let Some(href) = extract_attr(attrs, "href") {
                            if !href.is_empty() { pending_link = Some((href, String::new())); }
                        }
                    } else if let Some((href, text)) = pending_link.take() {
                        let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
                        let abs = resolve_url(base_url, &href);
                        if permitted(&abs) && !text.is_empty() && !links.iter().any(|(u, _)| u == &abs) {
                            links.push((abs, text));
                        }
                    }
                } else if name == "img" && !closing {
                    if let Some(alt) = extract_attr(attrs, "alt") {
                        if !alt.trim().is_empty() { out.push_str(&format!("[图片：{}]", alt.trim())); }
                    }
                }
                i = end + 1;
                continue;
            }
        }
        let next_lt = low[i..].find('<').map(|p| p + i).unwrap_or(body.len());
        if next_lt > i {
            let decoded = decode_entities(&body[i..next_lt]);
            if let Some((_, text)) = pending_link.as_mut() { text.push_str(&decoded); }
            out.push_str(&decoded);
            i = next_lt;
        } else {
            let ch = body[i..].chars().next().unwrap();
            out.push(ch); i += ch.len_utf8();
        }
    }
    // 规整空白
    let mut lines: Vec<String> = Vec::new();
    let mut blank = 0usize;
    for line in out.replace(['\r', '\u{00a0}'], " ").split('\n') {
        let cleaned = line.split_whitespace().collect::<Vec<_>>().join(" ");
        if cleaned.is_empty() {
            blank += 1;
            if blank <= 2 && !lines.is_empty() { lines.push(String::new()); }
        } else {
            blank = 0;
            lines.push(cleaned);
        }
    }
    let mut text = lines.join("\n").trim().to_string();
    if text.chars().count() > MAX_TEXT_CHARS { text = text.chars().take(MAX_TEXT_CHARS).collect::<String>() + "\n…（内容过长，已截断；可交给系统浏览器查看完整页面）"; }
    if links.len() > 60 { links.truncate(60); }
    if title.is_empty() { title = base_url.to_string(); }
    RenderedPage { title, text, links }
}

fn extract_attr(attrs: &str, key: &str) -> Option<String> {
    let lower = attrs.to_ascii_lowercase();
    let mut from = 0usize;
    while let Some(pos) = lower[from..].find(key) {
        let p = from + pos;
        let before_ok = p == 0 || matches!(attrs.as_bytes()[p - 1], b' ' | b'\t' | b'\n' | b'\r');
        let after = p + key.len();
        let rest = &attrs[after..];
        let trimmed = rest.trim_start();
        if before_ok {
            if let Some(eq_rest) = trimmed.strip_prefix('=') {
                let val = eq_rest.trim_start();
                if let Some(q) = val.chars().next().filter(|c| *c == '"' || *c == '\'') {
                    if let Some(endq) = val[1..].find(q) { return Some(decode_entities(&val[1..1 + endq]).trim().to_string()); }
                } else {
                    let end = val.find(|c: char| c.is_whitespace() || c == '>').unwrap_or(val.len());
                    return Some(decode_entities(&val[..end]).trim().to_string());
                }
                return None;
            }
        }
        from = after;
    }
    None
}

fn resolve_url(base: &str, href: &str) -> String {
    let href = href.trim();
    if href.is_empty() || href.starts_with('#') { return String::new(); }
    if href.to_ascii_lowercase().starts_with("http://") || href.to_ascii_lowercase().starts_with("https://") { return href.to_string(); }
    let head = href.split(['/', '?', '#']).next().unwrap_or("");
    if head.contains(':') { return String::new(); } // javascript: / mailto: / data: 等非 HTTP 协议不解析
    if let Some(rest) = href.strip_prefix("//") { return format!("{}://{}", base.split_once("://").map(|(s, _)| s).unwrap_or("https"), rest); }
    let (scheme, rest) = base.split_once("://").unwrap_or(("https", base));
    let (authority, path) = rest.split_once('/').unwrap_or((rest, ""));
    let origin = format!("{}://{}", scheme, authority);
    if href.starts_with('/') { return format!("{}{}", origin, href); }
    if href.starts_with('?') {
        let basepath = format!("/{}", path).split('?').next().unwrap_or("/").to_string();
        return format!("{}{}{}", origin, basepath, href);
    }
    let dir = match path.rfind('/') { Some(p) => &path[..=p], None => "" };
    format!("{}/{}{}", origin, dir, href)
}

pub fn fetch_page(url: &str) -> Result<RenderedPage, String> {
    if !permitted(url) { return Err("这个地址无法在浏览器视图中打开。".into()); }
    let tls = ureq::tls::TlsConfig::builder().root_certs(ureq::tls::RootCerts::PlatformVerifier).build();
    let ag: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(15)))
        .http_status_as_error(false)
        .tls_config(tls)
        .user_agent("deepseek-harness-native/6.1 (Linux; Rust GTK3; native text browser)")
        .build().into();
    let mut res = ag.get(url)
        .header("Accept", "text/html,application/xhtml+xml,text/plain;q=0.9,*/*;q=0.5")
        .call().map_err(|e| format!("无法打开网页：{}", e))?;
    let status = res.status().as_u16();
    let ct = res.headers().get("content-type").and_then(|v| v.to_str().ok()).unwrap_or("").to_ascii_lowercase();
    let mut buf = Vec::new();
    let mut reader = res.body_mut().as_reader();
    reader.take(MAX_BYTES + 1).read_to_end(&mut buf).map_err(|e| format!("读取网页失败：{}", e))?;
    let truncated = buf.len() as u64 > MAX_BYTES;
    if truncated { buf.truncate(MAX_BYTES as usize); }
    if status >= 400 { return Err(format!("HTTP {} · 网页返回错误", status)); }
    let raw = String::from_utf8_lossy(&buf).to_string();
    let looks_html = ct.contains("html") || ct.contains("xml") || raw.trim_start().to_ascii_lowercase().starts_with("<!doctype html") || raw.trim_start().to_ascii_lowercase().starts_with("<html");
    let mut page = if looks_html {
        render_html(&raw, url)
    } else {
        let text: String = raw.chars().take(MAX_TEXT_CHARS).collect();
        RenderedPage { title: url.to_string(), text: text.trim().to_string(), links: vec![] }
    };
    if truncated { page.text.push_str("\n…（响应超过 2 MB，已截断）"); }
    Ok(page)
}

#[derive(Clone)]
struct BrowserUi {
    address: Entry,
    title: Label,
    meta: Label,
    page: TextView,
    status: Label,
    back: Button,
    forward: Button,
    reload: Button,
    external: Button,
}

struct NavState { history: Vec<String>, idx: usize }
type Pending = Arc<Mutex<Option<(u64, Result<RenderedPage, String>)>>>;

fn sync_buttons(ui: &BrowserUi, state: &Rc<RefCell<NavState>>) {
    let st = state.borrow();
    ui.back.set_sensitive(st.idx > 0);
    ui.forward.set_sensitive(st.idx + 1 < st.history.len());
    ui.reload.set_sensitive(!st.history.is_empty());
    ui.external.set_sensitive(!st.history.is_empty());
}

fn set_page(ui: &BrowserUi, title: &str, body: &str) {
    ui.title.set_text(title);
    ui.page.buffer().unwrap().set_text(body);
}

fn navigate(ui: &BrowserUi, state: &Rc<RefCell<NavState>>, pending: &Pending, generation: &Rc<Cell<u64>>, url: &str, push: bool) {
    if !permitted(url) {
        ui.status.set_text("请输入有效的 HTTP 或 HTTPS 网址。");
        return;
    }
    {
        let mut st = state.borrow_mut();
        if push {
            let idx = st.idx;
            st.history.truncate(idx + 1);
            if st.history.last().map(|s| s.as_str()) != Some(url) { st.history.push(url.to_string()); }
            st.idx = st.history.len().saturating_sub(1);
        }
    }
    let gen = generation.get().wrapping_add(1);
    generation.set(gen);
    *pending.lock().unwrap() = None;
    ui.address.set_text(url);
    ui.title.set_text("正在加载…");
    ui.meta.set_text(url);
    ui.page.buffer().unwrap().set_text("");
    ui.status.set_text("正在加载网页…");
    let url_owned = url.to_string();
    let pending2 = pending.clone();
    std::thread::spawn(move || {
        let result = fetch_page(&url_owned);
        if let Ok(mut guard) = pending2.lock() { *guard = Some((gen, result)); }
    });
    sync_buttons(ui, state);
}

/// 打开独立的内置浏览器窗口（按需使用，不影响主流程；不持久化 Cookie/缓存）。
pub fn open(parent: Option<&Window>, initial_url: Option<&str>) {
    let win = Window::new(gtk::WindowType::Toplevel);
    win.set_title("内置浏览器 · DeepSeek Harness（纯 Rust 原生轻量视图）");
    win.set_default_size(1060, 760);
    if let Some(p) = parent { win.set_transient_for(Some(p)); win.set_position(gtk::WindowPosition::CenterOnParent); }
    win.style_context().add_class("dshbrowser");

    let root = GBox::new(Orientation::Vertical, 0);
    let bar = GBox::new(Orientation::Horizontal, 6); bar.style_context().add_class("browserbar"); bar.set_margin_start(10); bar.set_margin_end(10); bar.set_margin_top(8); bar.set_margin_bottom(8);
    let back = Button::with_label("‹ 后退"); let forward = Button::with_label("前进 ›"); let reload = Button::with_label("⟳ 刷新");
    for b in [&back, &forward, &reload] { b.style_context().add_class("pill"); b.set_sensitive(false); }
    let address = Entry::new(); address.set_placeholder_text(Some("输入网址（例如 example.com 或 http://127.0.0.1:8080）")); address.set_hexpand(true); address.set_width_chars(48);
    let go = Button::with_label("打开"); go.style_context().add_class("accent");
    let external = Button::with_label("用系统浏览器打开 ↗"); external.style_context().add_class("pill"); external.set_sensitive(false);
    bar.pack_start(&back, false, false, 0); bar.pack_start(&forward, false, false, 0); bar.pack_start(&reload, false, false, 0);
    bar.pack_start(&address, true, true, 0); bar.pack_start(&go, false, false, 0); bar.pack_start(&external, false, false, 0);
    root.pack_start(&bar, false, false, 0);

    let note = Label::new(Some("纯 Rust 原生轻量视图（无 WebView/WebKit），只渲染网页文字与链接，不保存 Cookie/缓存；复杂页面请点「用系统浏览器打开」。"));
    note.style_context().add_class("meta"); note.set_halign(Align::Start); note.set_margin_start(14); note.set_margin_end(14); note.set_margin_bottom(4); note.set_line_wrap(true); note.set_xalign(0.0);
    root.pack_start(&note, false, false, 0);

    let head = GBox::new(Orientation::Vertical, 2); head.style_context().add_class("browserhead"); head.set_margin_start(16); head.set_margin_end(16); head.set_margin_top(6); head.set_margin_bottom(6);
    let title = Label::new(Some("内置浏览器")); title.style_context().add_class("browser-title"); title.set_halign(Align::Start); title.set_xalign(0.0); title.set_line_wrap(true);
    let meta = Label::new(Some("")); meta.style_context().add_class("browser-url"); meta.set_halign(Align::Start); meta.set_xalign(0.0); meta.set_ellipsize(gtk::pango::EllipsizeMode::Middle);
    head.pack_start(&title, false, false, 0); head.pack_start(&meta, false, false, 0);
    root.pack_start(&head, false, false, 0);

    let scroll = ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>); scroll.set_policy(gtk::PolicyType::Automatic, gtk::PolicyType::Automatic); scroll.set_vexpand(true); scroll.style_context().add_class("browserscroll");
    let page = TextView::new(); page.style_context().add_class("browserpage"); page.set_editable(false); page.set_cursor_visible(false); page.set_wrap_mode(WrapMode::WordChar);
    page.set_left_margin(20); page.set_right_margin(20); page.set_top_margin(12); page.set_bottom_margin(18); page.set_pixels_inside_wrap(2);
    scroll.add(&page); root.pack_start(&scroll, true, true, 0);

    let status = Label::new(Some("就绪 · 输入网址后回车")); status.style_context().add_class("browser-status"); status.set_halign(Align::Start); status.set_xalign(0.0); status.set_margin_start(14); status.set_margin_end(14); status.set_margin_top(6); status.set_margin_bottom(8);
    root.pack_start(&status, false, false, 0);
    win.add(&root);

    let ui = BrowserUi { address: address.clone(), title, meta, page, status: status.clone(), back: back.clone(), forward: forward.clone(), reload: reload.clone(), external: external.clone() };
    let state = Rc::new(RefCell::new(NavState { history: vec![], idx: 0 }));
    let pending: Pending = Arc::new(Mutex::new(None));
    let generation = Rc::new(Cell::new(0u64));
    let closed = Rc::new(Cell::new(false));

    set_page(&ui, "内置浏览器", "在地址栏输入网址并回车即可在当前窗口查看。\n\n• 支持 http / https 与后退、前进、刷新\n• 地址栏输入 example.com 自动补全 https://，输入 localhost:8080 自动补全 http://\n• 纯 Rust 原生文字视图，不加载脚本、不保存浏览数据\n• 需要完整网页交互时点击右上角「用系统浏览器打开 ↗」\n\n该功能默认不启用，不影响主界面的对话与多模型协作流程。");

    {
        let ui = ui.clone(); let state = state.clone(); let pending = pending.clone(); let generation = generation.clone(); let address2 = address.clone();
        let submit = move || {
            match normalize_input(&address2.text()) {
                Ok(url) => navigate(&ui, &state, &pending, &generation, &url, true),
                Err(msg) => ui.status.set_text(&msg),
            }
        };
        let s1 = submit.clone();
        address.connect_activate(move |_| s1());
        let s2 = submit.clone();
        go.connect_clicked(move |_| s2());
    }
    {
        let ui = ui.clone(); let state = state.clone(); let pending = pending.clone(); let generation = generation.clone();
        back.connect_clicked(move |_| {
            let target = { let mut st = state.borrow_mut(); if st.idx == 0 { None } else { st.idx -= 1; st.history.get(st.idx).cloned() } };
            if let Some(url) = target { navigate(&ui, &state, &pending, &generation, &url, false); }
        });
    }
    {
        let ui = ui.clone(); let state = state.clone(); let pending = pending.clone(); let generation = generation.clone();
        forward.connect_clicked(move |_| {
            let target = { let mut st = state.borrow_mut(); if st.idx + 1 >= st.history.len() { None } else { st.idx += 1; st.history.get(st.idx).cloned() } };
            if let Some(url) = target { navigate(&ui, &state, &pending, &generation, &url, false); }
        });
    }
    {
        let ui = ui.clone(); let state = state.clone(); let pending = pending.clone(); let generation = generation.clone();
        reload.connect_clicked(move |_| {
            let current = { let st = state.borrow(); st.history.get(st.idx).cloned() };
            if let Some(url) = current { navigate(&ui, &state, &pending, &generation, &url, false); }
        });
    }
    {
        let ui = ui.clone(); let state = state.clone();
        external.connect_clicked(move |_| {
            let current = { let st = state.borrow(); st.history.get(st.idx).cloned() };
            if let Some(url) = current {
                if permitted(&url) {
                    let res = Command::new("xdg-open").arg(&url).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
                    if let Err(e) = res { ui.status.set_text(&format!("无法调用系统浏览器：{}", e)); }
                    else { ui.status.set_text("已在系统浏览器中打开。"); }
                }
            }
        });
    }

    if let Some(init) = initial_url.map(|s| s.trim()).filter(|s| !s.is_empty()) {
        match normalize_input(init) {
            Ok(url) => {
                let ui2 = ui.clone(); let state2 = state.clone(); let pending2 = pending.clone(); let gen2 = generation.clone();
                gtk::glib::timeout_add_local_once(Duration::from_millis(60), move || { navigate(&ui2, &state2, &pending2, &gen2, &url, true); });
            }
            Err(msg) => status.set_text(&msg),
        }
    }

    {
        let ui_poll = ui.clone(); let pending_poll = pending.clone(); let generation_poll = generation.clone(); let closed_poll = closed.clone(); let state_poll = state.clone();
        gtk::glib::timeout_add_local(Duration::from_millis(100), move || {
            if closed_poll.get() { return gtk::glib::ControlFlow::Break; }
            let got = pending_poll.lock().ok().and_then(|mut g| g.take());
            if let Some((gen, result)) = got {
                if gen == generation_poll.get() {
                    match result {
                        Ok(page_data) => {
                            let mut body = page_data.text.clone();
                            if !page_data.links.is_empty() {
                                body.push_str("\n\n—— 页面链接 ——\n");
                                for (i, (u, t)) in page_data.links.iter().enumerate() {
                                    body.push_str(&format!("{}. {} — {}\n", i + 1, t, u));
                                }
                            }
                            if body.trim().is_empty() { body = "（页面没有可显示的文字内容。）".into(); }
                            set_page(&ui_poll, &page_data.title, &body);
                            ui_poll.status.set_text(&format!("加载完成 · {} 字 · {} 条链接", page_data.text.chars().count(), page_data.links.len()));
                            ui_poll.page.scroll_to_iter(&mut ui_poll.page.buffer().unwrap().start_iter(), 0.0, false, 0.0, 0.0);
                        }
                        Err(e) => {
                            set_page(&ui_poll, "无法打开网页", &format!("{}\n\n地址：{}\n\n可检查网址是否正确、网络是否可达，或点击「用系统浏览器打开 ↗」。", e, ui_poll.address.text()));
                            ui_poll.status.set_text(&format!("加载失败：{}", e));
                        }
                    }
                    sync_buttons(&ui_poll, &state_poll);
                }
            }
            gtk::glib::ControlFlow::Continue
        });
    }
    {
        let closed2 = closed.clone();
        win.connect_delete_event(move |_, _| { closed2.set(true); gtk::glib::Propagation::Proceed });
    }
    win.show_all();
    address.grab_focus();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_matches_upstream_rules() {
        assert_eq!(normalize_input("//example.com/a").unwrap(), "https://example.com/a");
        assert_eq!(normalize_input("example.com").unwrap(), "https://example.com");
        assert_eq!(normalize_input("localhost:8080/x").unwrap(), "http://localhost:8080/x");
        assert_eq!(normalize_input("127.0.0.1:3000").unwrap(), "http://127.0.0.1:3000");
        assert_eq!(normalize_input("http://example.com").unwrap(), "http://example.com");
        assert!(normalize_input("javascript:alert(1)").is_err());
        assert!(normalize_input("file:///etc/passwd").is_err());
        assert!(normalize_input("http://user:pass@example.com").is_err());
        assert!(normalize_input("ftp://example.com").is_err());
        assert!(normalize_input("   ").is_err());
    }

    #[test]
    fn permitted_and_private_urls() {
        assert!(permitted("https://example.com/path?q=1#x"));
        assert!(permitted("http://[::1]:8080/"));
        assert!(!permitted("file:///etc/passwd"));
        assert!(!permitted("https://example.com/with space"));
        assert!(!permitted("https://@example.com"));
        assert!(!permitted("data:text/html,hi"));
    }

    #[test]
    fn render_html_extracts_title_text_and_links() {
        let html = r#"<!doctype html><html><head><title>测试 &amp; 页面</title><style>.x{color:red}</style><script>var a=1;</script></head><body><h1>欢迎</h1><p>第一段&nbsp;文字 &lt;ok&gt;。</p><script>alert(1)</script><div>块二<a href="/next?q=1">下一页</a><a href="javascript:void(0)">坏链接</a></div><ul><li>条目一</li><li>条目二</li></ul></body></html>"#;
        let p = render_html(html, "https://example.com/dir/page.html");
        assert_eq!(p.title, "测试 & 页面");
        assert!(p.text.contains("欢迎"));
        assert!(p.text.contains("第一段 文字 <ok>。"));
        assert!(p.text.contains("• 条目一"));
        assert!(!p.text.contains("alert"));
        assert!(!p.text.contains("color:red"));
        assert!(p.links.iter().any(|(u, t)| u == "https://example.com/next?q=1" && t == "下一页"));
        assert_eq!(p.links.len(), 1);
    }

    #[test]
    fn resolve_url_handles_relative() {
        assert_eq!(resolve_url("https://a.com/x/y.html", "z.html"), "https://a.com/x/z.html");
        assert_eq!(resolve_url("https://a.com/x/y.html", "/root"), "https://a.com/root");
        assert_eq!(resolve_url("https://a.com/x/y.html", "//b.com/q"), "https://b.com/q");
        assert_eq!(resolve_url("https://a.com/x/y.html", "https://c.com"), "https://c.com");
        assert_eq!(resolve_url("https://a.com/x/y.html", "#frag"), "");
    }
}