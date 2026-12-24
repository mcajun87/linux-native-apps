mod css;
use css::CSS;
use gtk::gdk;
use gtk::glib;
use gtk::prelude::*;
use gtk::{Align, Box as GBox, Button, CheckButton, CssProvider, Dialog, DialogFlags, Entry, FileChooserAction, FileChooserDialog, Grid, Image, Label, MessageDialog, MessageType, ButtonsType, Orientation, Overlay, ProgressBar, ScrolledWindow, Switch, ResponseType, STYLE_PROVIDER_PRIORITY_APPLICATION};
use serde::{Deserialize, Serialize};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::io::{Read, Seek, SeekFrom, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::rc::Rc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

trait BoxAppend { fn append<W: IsA<gtk::Widget>>(&self, w: &W); }
impl BoxAppend for GBox { fn append<W: IsA<gtk::Widget>>(&self, w: &W) { self.pack_start(w, false, true, 0); } }

#[derive(Clone, Serialize, Deserialize)]
struct Settings {
    realtime: bool, sys_protect: bool, net_protect: bool, app_protect: bool,
    #[serde(default)] strict: bool,
    #[serde(default)] password_hash: String,
    #[serde(default)] vt_key: String,
    #[serde(default)] prot: BTreeMap<String, bool>,
    #[serde(default)] kids: BTreeMap<String, bool>,
    #[serde(default)] kids_note: BTreeMap<String, String>,
}
impl Default for Settings { fn default() -> Self { Self { realtime: true, sys_protect: true, net_protect: true, app_protect: true, strict: false, password_hash: String::new(), vt_key: String::new(), prot: BTreeMap::new(), kids: BTreeMap::new(), kids_note: BTreeMap::new() } } }
impl Settings {
    fn prot_on(&self, k: &str) -> bool {
        match k {
            "filemon" => self.realtime,
            "behavior" => self.sys_protect,
            "webscan" => self.net_protect,
            "appprot" => self.app_protect,
            _ => self.prot.get(k).copied().unwrap_or(true),
        }
    }
    fn set_prot(&mut self, k: &str, v: bool) {
        match k {
            "filemon" => self.realtime = v,
            "behavior" => self.sys_protect = v,
            "webscan" => self.net_protect = v,
            "appprot" => self.app_protect = v,
            _ => { self.prot.insert(k.to_string(), v); }
        }
        self.prot.insert(k.to_string(), v);
    }
}
#[derive(Clone, Serialize, Deserialize)]
struct QItem { name: String, orig: String, time: u64 }
#[derive(Clone, Default, Serialize, Deserialize)]
struct Store { settings: Settings, quarantine: Vec<QItem>, logs: Vec<String>, #[serde(default)] trusted: Vec<String>, #[serde(default)] first_run: u64 }
#[derive(Clone, Debug)]
struct Finding { path: String, name: String, reason: String, hash: String }
#[derive(Clone, Debug)]
struct WarningItem { source: String, path: String, detail: String }
#[derive(Clone, Copy, PartialEq)]
enum ScanMode { Quick, Full, Startup }
enum ScanMsg { Progress(usize, String), Done(Vec<Finding>, Vec<WarningItem>), Notice(String) }
#[derive(Clone)]
struct CleanItem { name: String, path: String, size: u64, default_on: bool }

fn home() -> PathBuf { PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| "/tmp".into())) }
fn cfg_dir() -> PathBuf { home().join(".config/huorong-linux") }
fn dat_dir() -> PathBuf { home().join(".local/share/huorong-linux") }
fn state_path() -> PathBuf { cfg_dir().join("state.json") }
fn q_dir() -> PathBuf { dat_dir().join("quarantine") }
fn now() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) }
fn ts_str(t: u64) -> String { let tt = t as libc::time_t; let mut tm: libc::tm = unsafe { std::mem::zeroed() }; unsafe { libc::localtime_r(&tt, &mut tm); } format!("{:04}-{:02}-{:02} {:02}:{:02}", tm.tm_year + 1900, tm.tm_mon + 1, tm.tm_mday, tm.tm_hour, tm.tm_min) }
fn load_store() -> Store { fs::read_to_string(state_path()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default() }
fn save_store(st: &Store) { let _ = fs::create_dir_all(cfg_dir()); if let Ok(s) = serde_json::to_string_pretty(st) { let _ = fs::write(state_path(), s); } }
fn human_size(n: u64) -> String { if n < 1024 { format!("{} B", n) } else if n < 1024*1024 { format!("{:.1} KB", n as f64/1024.0) } else if n < 1024*1024*1024 { format!("{:.1} MB", n as f64/1048576.0) } else { format!("{:.2} GB", n as f64/1073741824.0) } }

// ---------- 纯 Rust SHA-256 ----------
fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [0x428a2f98,0x71374491,0xb5c0fbcf,0xe9b5dba5,0x3956c25b,0x59f111f1,0x923f82a4,0xab1c5ed5,0xd807aa98,0x12835b01,0x243185be,0x550c7dc3,0x72be5d74,0x80deb1fe,0x9bdc06a7,0xc19bf174,0xe49b69c1,0xefbe4786,0x0fc19dc6,0x240ca1cc,0x2de92c6f,0x4a7484aa,0x5cb0a9dc,0x76f988da,0x983e5152,0xa831c66d,0xb00327c8,0xbf597fc7,0xc6e00bf3,0xd5a79147,0x06ca6351,0x14292967,0x27b70a85,0x2e1b2138,0x4d2c6dfc,0x53380d13,0x650a7354,0x766a0abb,0x81c2c92e,0x92722c85,0xa2bfe8a1,0xa81a664b,0xc24b8b70,0xc76c51a3,0xd192e819,0xd6990624,0xf40e3585,0x106aa070,0x19a4c116,0x1e376c08,0x2748774c,0x34b0bcb5,0x391c0cb3,0x4ed8aa4a,0x5b9cca4f,0x682e6ff3,0x748f82ee,0x78a5636f,0x84c87814,0x8cc70208,0x90befffa,0xa4506ceb,0xbef9a3f7,0xc67178f2];
    let mut h: [u32; 8] = [0x6a09e667,0xbb67ae85,0x3c6ef372,0xa54ff53a,0x510e527f,0x9b05688c,0x1f83d9ab,0x5be0cd19];
    let mut msg = data.to_vec(); let bitlen = (data.len() as u64) * 8;
    msg.push(0x80); while msg.len() % 64 != 56 { msg.push(0); } msg.extend_from_slice(&bitlen.to_be_bytes());
    for chunk in msg.chunks(64) {
        let mut w = [0u32; 64];
        for i in 0..16 { w[i] = u32::from_be_bytes([chunk[i*4], chunk[i*4+1], chunk[i*4+2], chunk[i*4+3]]); }
        for i in 16..64 { let s0 = w[i-15].rotate_right(7) ^ w[i-15].rotate_right(18) ^ (w[i-15] >> 3); let s1 = w[i-2].rotate_right(17) ^ w[i-2].rotate_right(19) ^ (w[i-2] >> 10); w[i] = w[i-16].wrapping_add(s0).wrapping_add(w[i-7]).wrapping_add(s1); }
        let (mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh) = (h[0],h[1],h[2],h[3],h[4],h[5],h[6],h[7]);
        for i in 0..64 { let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25); let ch = (e & f) ^ ((!e) & g); let t1 = hh.wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]); let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22); let maj = (a & b) ^ (a & c) ^ (b & c); let t2 = s0.wrapping_add(maj); hh = g; g = f; f = e; e = d.wrapping_add(t1); d = c; c = b; b = a; a = t1.wrapping_add(t2); }
        h[0]=h[0].wrapping_add(a); h[1]=h[1].wrapping_add(b); h[2]=h[2].wrapping_add(c); h[3]=h[3].wrapping_add(d); h[4]=h[4].wrapping_add(e); h[5]=h[5].wrapping_add(f); h[6]=h[6].wrapping_add(g); h[7]=h[7].wrapping_add(hh);
    }
    h.iter().map(|x| format!("{:08x}", x)).collect()
}
fn file_sha256(path: &Path) -> String { let mut f = match fs::File::open(path) { Ok(f) => f, Err(_) => return String::new() }; let mut buf = Vec::new(); if f.read_to_end(&mut buf).is_err() || buf.len() > 8*1024*1024 { return String::new(); } sha256_hex(&buf) }
fn hash_pw(p: &str) -> String { let mut h: u64 = 0xcbf29ce484222325; for b in p.as_bytes() { h ^= *b as u64; h = h.wrapping_mul(0x100000001b3); } format!("{:016x}", h) }

// ---------- 检测规则（内置特征 + 启发式 + 持久化启动项分析）----------
fn detect_file(p: &Path, md: &fs::Metadata) -> Option<String> {
    let low = p.file_name().and_then(|s| s.to_str()).unwrap_or("").to_lowercase();
    let mut head = [0u8; 4096]; let n = fs::File::open(p).ok().and_then(|mut f| f.read(&mut head).ok()).unwrap_or(0);
    let hs = String::from_utf8_lossy(&head[..n]).to_uppercase();
    if hs.contains("EICAR-STANDARD-ANTIVIRUS-TEST-FILE") { return Some("EICAR 测试病毒特征（内置特征库）".into()); }
    let is_pe_name = low.ends_with(".exe") || low.ends_with(".scr") || low.ends_with(".com") || low.ends_with(".pif");
    let is_pe = n >= 2 && head[0] == b'M' && head[1] == b'Z';
    if is_pe_name || is_pe {
        let mut reason = "Windows 可执行文件（PE 启发式：可能携带恶意代码）".to_string();
        if md.len() <= 4*1024*1024 {
            if let Ok(mut f) = fs::File::open(p) { let mut b = Vec::new(); if f.read_to_end(&mut b).is_ok() {
                let s = String::from_utf8_lossy(&b);
                let mut inds = Vec::new();
                for (pat, label) in [("VirtualAlloc","内存分配"),("CreateRemoteThread","远程线程注入"),("WriteProcessMemory","跨进程写入"),("IsDebuggerPresent","反调试"),("URLDownloadToFile","网络下载执行"),("powershell","脚本调用 PowerShell"),("cmd.exe /c","命令行下载执行")] { if s.contains(pat) { inds.push(label); } }
                if b.windows(4).any(|w| w == b"UPX!") { inds.push("UPX 加壳"); }
                if !inds.is_empty() { reason = format!("PE 启发式命中：{}", inds.join(" / ")); }
            } }
        }
        return Some(reason);
    }
    if md.len() <= 1024*1024 && (low.ends_with(".sh") || low.ends_with(".py") || low.ends_with(".js") || low.ends_with(".desktop") || low.ends_with(".service") || low.ends_with(".bashrc") || low.ends_with(".profile") || !low.contains('.')) {
        let s = String::from_utf8_lossy(&head[..n]).to_lowercase();
        if let Some(r) = suspicious_cmd(&s) { return Some(format!("脚本启发式命中：{}", r)); }
    }
    None
}
fn suspicious_cmd(s: &str) -> Option<&'static str> {
    let l = s.to_lowercase();
    if l.contains("powershell") && (l.contains("-enc") || l.contains("encodedcommand") || l.contains(" -w hidden") || l.contains("bypass")) { return Some("PowerShell 编码/隐藏/绕过执行"); }
    if l.contains("mshta ") && (l.contains("http://") || l.contains("https://")) { return Some("mshta 远程脚本执行"); }
    if l.contains("certutil") && l.contains("-urlcache") { return Some("certutil 下载文件"); }
    if l.contains("bitsadmin") && l.contains("/transfer") { return Some("bitsadmin 下载文件"); }
    if (l.contains("curl ") || l.contains("wget ")) && (l.contains("| bash") || l.contains("| sh") || l.contains("|bash") || l.contains("|sh")) { return Some("curl/wget 管道执行远程脚本"); }
    if l.contains("base64") && (l.contains("-d") || l.contains("--decode")) && (l.contains("| sh") || l.contains("| bash")) { return Some("Base64 解码后管道执行"); }
    if l.contains("/dev/tcp/") { return Some("Bash /dev/tcp 反向连接特征"); }
    if l.contains("regsvr32") && l.contains("scrobj.dll") { return Some("regsvr32 远程脚本组件执行"); }
    if (l.contains("curl ") || l.contains("wget ")) && (l.contains("/tmp/") || l.contains("/dev/shm/")) && (l.contains("chmod +x") || l.contains("&&")) { return Some("临时目录下载并执行"); }
    None
}

struct Ctx {
    window: gtk::Window, page_box: GBox, nav: Rc<RefCell<Vec<(String, Button)>>>,
    page: Rc<RefCell<String>>, store: Rc<RefCell<Store>>, findings: Rc<RefCell<Vec<Finding>>>,
    warnings: Rc<RefCell<Vec<WarningItem>>>,
    scanning: Rc<Cell<bool>>, prog: Rc<RefCell<(f64, String)>>,
    scan_ui: Rc<RefCell<Option<(ProgressBar, Label)>>>, tx: std::sync::mpsc::Sender<ScanMsg>,
    clean_sel: Rc<RefCell<Vec<bool>>>,
    protect_tab: Rc<Cell<usize>>, title_label: Label,
    toast: GBox, toast_label: Label, toast_seq: Rc<Cell<u64>>,
}

// ---------- UI 基础工具（对齐官方 6.0.13.5 资源与外观）----------
fn asset_dir() -> PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(p) = exe.parent() {
            let p1 = p.join("../share/huorong-security-native/icons");
            if p1.exists() { return fs::canonicalize(&p1).unwrap_or(p1); }
        }
    }
    let shared = PathBuf::from("/usr/share/huorong-security-native/icons");
    if shared.exists() { return shared; }
    PathBuf::from("assets/official_png")
}
fn icon_img(name: &str, size: i32) -> Image {
    let p = asset_dir().join(format!("{}.png", name));
    let img = Image::new();
    if let Ok(pb) = gtk::gdk_pixbuf::Pixbuf::from_file_at_scale(&p, size, size, true) {
        img.set_from_pixbuf(Some(&pb));
    }
    img.set_size_request(size, size);
    img.set_halign(Align::Center); img.set_valign(Align::Center);
    img
}
fn icon_box(name: &str, w: i32, h: i32) -> Image {
    let p = asset_dir().join(format!("{}.png", name));
    let img = Image::new();
    if let Ok(pb) = gtk::gdk_pixbuf::Pixbuf::from_file_at_scale(&p, w, h, true) {
        img.set_from_pixbuf(Some(&pb));
    }
    img.set_size_request(w, h);
    img.set_halign(Align::Center); img.set_valign(Align::Center);
    img
}
fn lbl(text: &str) -> Label { let l = Label::new(Some(text)); l.set_xalign(0.0); l }
fn add_cls<W: IsA<gtk::Widget>>(w: &W, c: &str) { w.style_context().add_class(c); }
fn cls_label(text: &str, class: &str) -> Label { let l = lbl(text); l.set_line_wrap(true); add_cls(&l, class); l }
fn button(text: &str, class: &str) -> Button {
    let l = lbl(text); l.set_xalign(0.5); l.set_halign(Align::Center);
    let b = Button::new(); b.set_child(Some(&l)); add_cls(&b, "btn"); if !class.is_empty() { for c in class.split_whitespace() { add_cls(&b, c); } } b
}
fn switch_w(on: bool, cb: impl Fn(bool) -> bool + 'static) -> Button {
    let b = Button::new(); b.set_relief(gtk::ReliefStyle::None); add_cls(&b, "pill-toggle");
    b.set_valign(Align::Center); b.set_halign(Align::Center); b.set_size_request(42, 24);
    let knob = Label::new(None); knob.set_size_request(18, 18); add_cls(&knob, "pill-knob");
    knob.set_halign(if on { Align::End } else { Align::Start });
    b.set_child(Some(&knob));
    if on { add_cls(&b, "on"); }
    let state = Rc::new(Cell::new(on));
    let cb = Rc::new(cb);
    let st = state.clone();
    let b2 = b.clone(); let k2 = knob.clone();
    b.connect_clicked(move |_| {
        let target = !st.get();
        if (cb)(target) {
            st.set(target);
            if target { add_cls(&b2, "on"); k2.set_halign(Align::End); }
            else { b2.style_context().remove_class("on"); k2.set_halign(Align::Start); }
        }
    });
    b
}
fn toast(ctx: &Ctx, msg: &str) {
    ctx.toast_label.set_text(msg); ctx.toast_label.show(); ctx.toast.show_all(); ctx.toast.set_visible(true);
    let n = ctx.toast_seq.get().wrapping_add(1); ctx.toast_seq.set(n);
    let seq = ctx.toast_seq.clone(); let tb = ctx.toast.clone();
    glib::timeout_add_local_once(Duration::from_millis(2600), move || { if seq.get() == n { tb.set_visible(false); } });
}
fn add_log(ctx: &Ctx, msg: &str) {
    let mut s = ctx.store.borrow_mut();
    s.logs.push(format!("[{}] {}", ts_str(now()), msg));
    if s.logs.len() > 300 { let n = s.logs.len() - 300; s.logs.drain(0..n); }
    save_store(&s);
}
fn ask_confirm(parent: &gtk::Window, title: &str, msg: &str) -> bool {
    let md = MessageDialog::new(Some(parent), DialogFlags::MODAL, MessageType::Question, ButtonsType::YesNo, msg); md.set_title(title);
    let ok = md.run() == ResponseType::Yes; md.close(); unsafe { md.destroy(); } ok
}
fn ask_password(ctx: &Rc<Ctx>, title: &str) -> bool {
    let (strict, ph) = { let s = ctx.store.borrow(); (s.settings.strict, s.settings.password_hash.clone()) };
    if !strict { return true; }
    if ph.is_empty() { return ask_confirm(&ctx.window, title, &format!("严格模式已开启：确认执行「{}」吗？", title)); }
    let dlg = Dialog::with_buttons(Some(title), Some(&ctx.window), DialogFlags::MODAL, &[("取消", ResponseType::Cancel), ("确认", ResponseType::Accept)]);
    let area = dlg.content_area(); let v = GBox::new(Orientation::Vertical, 8); v.set_margin_start(18); v.set_margin_end(18); v.set_margin_top(14); v.set_margin_bottom(12);
    v.append(&cls_label("严格模式需要验证管理密码：", "row-sub"));
    let ent = Entry::new(); ent.set_visibility(false); ent.set_placeholder_text(Some("输入管理密码")); ent.set_activates_default(true); v.append(&ent); area.add(&v);
    dlg.set_default_response(ResponseType::Accept); dlg.show_all();
    let resp = dlg.run(); let txt = ent.text().to_string(); dlg.close(); unsafe { dlg.destroy(); }
    if resp != ResponseType::Accept { return false; }
    if hash_pw(&txt) == ph { true } else { toast(ctx, "密码错误，已取消操作"); false }
}
fn page_title(page: &str) -> &'static str {
    match page {
        "home" => "", "scan" => "病毒查杀", "protect" => "防护中心", "kids" => "访问控制",
        "tools" => "安全工具", "clean" => "垃圾清理", "hardware" => "安全分析工具",
        "logs" => "安全日志", "settings" => "安全设置", "startup" => "启动项管理",
        "quarantine" => "隔离区", "trust" => "信任区", "network" => "流量监控",
        "hosts" => "修改 HOSTS 文件", "defense" => "漏洞修复与系统修复", _ => "火绒安全软件",
    }
}
fn nav_parent(page: &str) -> &'static str {
    match page {
        "protect" => "protect", "kids" => "kids", "tools" | "clean" | "startup" | "hardware" | "network" | "hosts" | "defense" => "tools",
        "quarantine" => "quarantine", "settings" => "settings",
        "scan" | "logs" | "trust" => "home",
        _ => "home",
    }
}
fn replace_child<W: IsA<gtk::Widget>>(b: &Button, w: &W) { for c in b.children() { b.remove(&c); } b.set_child(Some(w)); }
fn set_nav_icon(key: &str, active: bool) -> Image {
    let name = match (key, active) {
        ("home", false) => "home_normal", ("home", true) => "home_pushed",
        ("protect", false) => "sysprot_normal", ("protect", true) => "sysprot_pushed",
        ("kids", false) => "kidprot_notmal", ("kids", true) => "kidprot_pushed",
        ("tools", false) => "tool_normal", ("tools", true) => "tool_pushed",
        ("quarantine", _) => "quaran",
        ("settings", false) => "setting_normal", ("settings", true) => "setting_pushed",
        _ => "home_normal",
    };
    icon_img(name, 28)
}
fn set_page(ctx: &Rc<Ctx>, page: &str) {
    *ctx.page.borrow_mut() = page.to_string();
    ctx.title_label.set_text(page_title(page));
    let parent = nav_parent(page);
    for (p, b) in ctx.nav.borrow().iter() {
        let active = p == parent;
        let img = set_nav_icon(p, active);
        if p == "quarantine" {
            let ov = Overlay::new(); ov.add(&img);
            let badge = Label::new(Some("新")); add_cls(&badge, "nav-badge"); badge.set_halign(Align::End); badge.set_valign(Align::Start);
            ov.add_overlay(&badge); replace_child(b, &ov);
        } else { replace_child(b, &img); }
        if active { add_cls(b, "active"); } else { b.style_context().remove_class("active"); }
    }
    rebuild(ctx);
}
fn rebuild(ctx: &Rc<Ctx>) {
    for ch in ctx.page_box.children() { ctx.page_box.remove(&ch); }
    let page = ctx.page.borrow().clone();
    let w = match page.as_str() {
        "scan" => build_scan(ctx), "clean" => build_cleanup(ctx), "protect" => build_protect(ctx),
        "kids" => build_kids(ctx), "hardware" => build_hardware(ctx), "tools" => build_tools(ctx),
        "logs" => build_logs(ctx), "settings" => build_settings(ctx), "startup" => build_startup(ctx),
        "quarantine" => build_quarantine(ctx), "trust" => build_trust(ctx), "network" => build_network(ctx),
        "hosts" => build_hosts(ctx), "defense" => build_defense(ctx), _ => build_home(ctx),
    };
    ctx.page_box.append(&w); w.show_all();
}
fn page_header(sub: &str, right: Option<gtk::Widget>) -> GBox {
    let h = GBox::new(Orientation::Horizontal, 8);
    let left = GBox::new(Orientation::Vertical, 2);
    let s = lbl(sub); add_cls(&s, "sub-desc"); s.set_ellipsize(gtk::pango::EllipsizeMode::End); s.set_max_width_chars(62);
    left.append(&s); h.append(&left);
    if let Some(r) = right { let rb = GBox::new(Orientation::Horizontal, 8); rb.set_hexpand(true); rb.set_halign(Align::End); rb.append(&r); h.append(&rb); }
    h
}
fn card() -> GBox { let c = GBox::new(Orientation::Vertical, 8); add_cls(&c, "card"); c }
fn kv_row(grid: &Grid, row: i32, k: &str, v: &str) {
    let kl = lbl(k); add_cls(&kl, "kv-k"); kl.set_hexpand(true);
    let vl = lbl(v); add_cls(&vl, "kv-v"); vl.set_xalign(1.0); vl.set_halign(Align::End); vl.set_wrap(true); vl.set_max_width_chars(72);
    grid.attach(&kl, 0, row, 1, 1); grid.attach(&vl, 1, row, 1, 1);
}

fn read_trim(p: &str) -> String { fs::read_to_string(p).unwrap_or_default().trim().to_string() }
fn defense_audit() -> Vec<(String, String, String)> {
    let mut out = Vec::new();
    let aslr = read_trim("/proc/sys/kernel/randomize_va_space");
    out.push(("地址空间随机化".into(), if aslr == "2" { "ok".into() } else { "warn".into() }, if aslr.is_empty() { "未读取到".into() } else { format!("randomize_va_space={}", aslr) }));
    let kptr = read_trim("/proc/sys/kernel/kptr_restrict");
    out.push(("内核指针限制".into(), if kptr != "0" && !kptr.is_empty() { "ok".into() } else { "warn".into() }, if kptr.is_empty() { "未读取到".into() } else { format!("kptr_restrict={}", kptr) }));
    let dmesg = read_trim("/proc/sys/kernel/dmesg_restrict");
    out.push(("内核日志限制".into(), if dmesg == "1" { "ok".into() } else { "warn".into() }, if dmesg.is_empty() { "未读取到".into() } else { format!("dmesg_restrict={}", dmesg) }));
    let perf = read_trim("/proc/sys/kernel/perf_event_paranoid");
    out.push(("性能事件限制".into(), if perf.parse::<i32>().unwrap_or(3) <= 2 { "ok".into() } else { "warn".into() }, if perf.is_empty() { "未读取到".into() } else { format!("perf_event_paranoid={}", perf) }));
    let aa = read_trim("/sys/module/apparmor/parameters/enabled");
    out.push(("AppArmor".into(), if aa == "Y" { "ok".into() } else { "info".into() }, if aa.is_empty() { "未启用或未读取到".into() } else { format!("enabled={}", aa) }));
    let fw = if Path::new("/usr/sbin/ufw").exists() || Path::new("/usr/bin/ufw").exists() {
        let conf = fs::read_to_string("/etc/ufw/ufw.conf").unwrap_or_default();
        if conf.contains("ENABLED=yes") { ("ok".into(), "ufw 已启用".into()) } else { ("warn".into(), "ufw 已安装，未启用".into()) }
    } else { ("info".into(), "未检测到 ufw，可能由 nftables/networkmanager 管理".into()) };
    out.push(("系统防火墙".into(), fw.0, fw.1));
    let perm = fs::metadata(home()).map(|m| format!("{:o}", m.permissions().mode() & 0o777)).unwrap_or_default();
    out.push(("主目录权限".into(), if perm == "700" || perm == "750" { "ok".into() } else { "warn".into() }, if perm.is_empty() { "未知".into() } else { format!("{}（建议 700 或 750）", perm) }));
    let mut sb = "未知".to_string(); let mut sb_ok = false;
    if let Ok(rd) = fs::read_dir("/sys/firmware/efi/efivars") { for e in rd.flatten() { if e.file_name().to_string_lossy().starts_with("SecureBoot-") { if let Ok(b) = fs::read(e.path()) { if b.len() > 4 { sb_ok = b[4] == 1; sb = if sb_ok { "已启用".into() } else { "未启用".into() }; break; } } } } }
    out.push(("安全启动 Secure Boot".into(), if sb_ok { "ok".into() } else if sb == "未知" { "info".into() } else { "warn".into() }, sb));
    out
}
fn system_checks() -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = defense_audit().into_iter().map(|(k, st, d)| (k, format!("{} {}", if st == "ok" { "✓" } else if st == "warn" { "!" } else { "·" }, d))).collect();
    v.push(("用户态保护策略".into(), "4 项防护可在「防护中心」配置".into())); v
}

fn start_scan(ctx: &Rc<Ctx>, mode: ScanMode) {
    if ctx.scanning.get() { toast(ctx, "已有查杀任务正在进行"); return; }
    ctx.scanning.set(true); *ctx.prog.borrow_mut() = (0.0, "正在准备扫描…".into());
    ctx.findings.borrow_mut().clear(); ctx.warnings.borrow_mut().clear();
    add_log(ctx, match mode { ScanMode::Quick => "开始快速查杀", ScanMode::Full => "开始全盘查杀", ScanMode::Startup => "开始启动项/持久化查杀" });
    set_page(ctx, "scan");
    let tx = ctx.tx.clone(); let home = home(); let trusted = ctx.store.borrow().trusted.clone();
    std::thread::spawn(move || {
        let mut findings: Vec<Finding> = Vec::new(); let mut warnings: Vec<WarningItem> = Vec::new();
        if mode == ScanMode::Startup {
            warnings = scan_startup_persistence();
            let _ = tx.send(ScanMsg::Done(findings, warnings)); return;
        }
        let mut dirs: Vec<(PathBuf, usize)> = Vec::new();
        if mode == ScanMode::Full { dirs.push((home.clone(), 18)); }
        else { for d in ["Downloads", "Desktop", "桌面", "文档", "Documents"] { let p = home.join(d); if p.exists() { dirs.push((p, 4)); } } dirs.push((PathBuf::from("/tmp"), 2)); }
        let mut count = 0usize;
        for (d, depth) in dirs { scan_dir(&d, depth, &mut findings, &mut count, &tx, &trusted); }
        let _ = tx.send(ScanMsg::Done(findings, warnings));
    });
}

fn scan_dir(dir: &Path, depth: usize, out: &mut Vec<Finding>, count: &mut usize, tx: &std::sync::mpsc::Sender<ScanMsg>, trusted: &[String]) {
    if depth == 0 || *count > 150000 { return; }
    let name = dir.file_name().and_then(|s| s.to_str()).unwrap_or("");
    if matches!(name, ".cache" | ".git" | "node_modules" | "target" | "vendor" | ".local") && dir != home().as_path() { return; }
    let rd = match fs::read_dir(dir) { Ok(r) => r, Err(_) => return };
    for e in rd.flatten() {
        let p = e.path(); let md = match e.metadata() { Ok(m) => m, Err(_) => continue };
        if md.is_dir() { if md.file_type().is_symlink() { continue; } scan_dir(&p, depth - 1, out, count, tx, trusted); continue; }
        if !md.is_file() || md.len() == 0 || md.len() > 80 * 1024 * 1024 { continue; }
        let ps = p.to_string_lossy().to_string();
        if trusted.iter().any(|t| t == &ps || ps.starts_with(t)) { continue; }
        *count += 1;
        if *count % 150 == 0 { let _ = tx.send(ScanMsg::Progress(*count, ps.clone())); }
        let fname = p.file_name().and_then(|s| s.to_str()).unwrap_or("").to_string();
        if let Some(reason) = detect_file(&p, &md) {
            let hash = file_sha256(&p);
            out.push(Finding { path: ps.clone(), name: fname, reason, hash });
            let _ = tx.send(ScanMsg::Progress(*count, format!("发现风险：{}", ps)));
        }
    }
}

fn scan_startup_persistence() -> Vec<WarningItem> {
    let mut out: Vec<WarningItem> = Vec::new(); let mut seen: HashSet<String> = HashSet::new();
    let mut push = |source: &str, path: &str, line: &str, reason: &str| { let key = format!("{}|{}", path, line.trim()); if seen.insert(key) { out.push(WarningItem { source: source.into(), path: path.into(), detail: format!("{}｜{}", reason, line.trim().chars().take(140).collect::<String>()) }); } };
    let mut scan_desktop = |dir: &Path, source: &str, out_push: &mut dyn FnMut(&str, &str, &str, &str)| {
        if let Ok(rd) = fs::read_dir(dir) { for e in rd.flatten() { let p = e.path(); if p.extension().and_then(|s| s.to_str()) != Some("desktop") { continue; } let txt = fs::read_to_string(&p).unwrap_or_default(); let ps = p.to_string_lossy().to_string(); for l in txt.lines() { let t = l.trim(); if t.starts_with("Exec=") || t.starts_with("TryExec=") { if let Some(r) = suspicious_cmd(t) { out_push(source, &ps, t, r); } } } } }
    };
    scan_desktop(&home().join(".config/autostart"), "用户启动项", &mut |s,p,l,r| push(s,p,l,r));
    scan_desktop(Path::new("/etc/xdg/autostart"), "系统启动项", &mut |s,p,l,r| push(s,p,l,r));
    for dir in [home().join(".config/systemd/user"), PathBuf::from("/etc/systemd/system")] {
        if let Ok(rd) = fs::read_dir(&dir) { for e in rd.flatten() { let p = e.path(); if p.extension().and_then(|s| s.to_str()) != Some("service") { continue; } let txt = fs::read_to_string(&p).unwrap_or_default(); let ps = p.to_string_lossy().to_string(); for l in txt.lines() { let t = l.trim(); if t.starts_with("ExecStart=") { if let Some(r) = suspicious_cmd(t) { push("systemd 服务", &ps, t, r); } } } } }
    }
    for dir in [PathBuf::from("/etc/cron.d"), PathBuf::from("/etc/cron.daily"), PathBuf::from("/etc/cron.hourly"), PathBuf::from("/var/spool/cron/crontabs")] {
        if let Ok(rd) = fs::read_dir(&dir) { for e in rd.flatten() { let p = e.path(); if p.is_dir() { continue; } let txt = fs::read_to_string(&p).unwrap_or_default(); let ps = p.to_string_lossy().to_string(); for l in txt.lines() { let t = l.trim(); if t.is_empty() || t.starts_with('#') { continue; } if let Some(r) = suspicious_cmd(t) { push("计划任务", &ps, t, r); } } } }
    }
    if let Ok(outc) = Command::new("crontab").arg("-l").output() { let txt = String::from_utf8_lossy(&outc.stdout).to_string(); for l in txt.lines() { let t = l.trim(); if t.is_empty() || t.starts_with('#') { continue; } if let Some(r) = suspicious_cmd(t) { push("用户 crontab", "crontab -l", t, r); } } }
    for rc in [".bashrc", ".profile", ".bash_profile", ".zshrc", ".config/fish/config.fish"] { let p = home().join(rc); if let Ok(txt) = fs::read_to_string(&p) { let ps = p.to_string_lossy().to_string(); for l in txt.lines() { let t = l.trim(); if t.is_empty() || t.starts_with('#') { continue; } if let Some(r) = suspicious_cmd(t) { push("Shell 配置", &ps, t, r); } } } }
    out
}

fn cloud_check(ctx: &Rc<Ctx>, path: &str) {
    let key = ctx.store.borrow().settings.vt_key.trim().to_string();
    if key.is_empty() { toast(ctx, "请先在「设置」填写 VirusTotal API Key（仅发送 SHA-256）"); return; }
    let tx = ctx.tx.clone(); let p = PathBuf::from(path);
    std::thread::spawn(move || {
        let hash = file_sha256(&p);
        if hash.is_empty() { let _ = tx.send(ScanMsg::Notice("云查杀：无法计算 SHA-256（文件过大或不可读）".into())); return; }
        let out = Command::new("curl").args(["-sS", "--max-time", "15", "-H", &format!("x-apikey: {}", key), &format!("https://www.virustotal.com/api/v3/files/{}", hash)]).output();
        let msg = match out {
            Ok(o) if o.status.success() => {
                let txt = String::from_utf8_lossy(&o.stdout);
                match serde_json::from_str::<serde_json::Value>(&txt) {
                    Ok(j) => {
                        let st = j.pointer("/data/attributes/last_analysis_stats");
                        if let Some(st) = st { let g = |k: &str| st.get(k).and_then(|v| v.as_u64()).unwrap_or(0); format!("云查杀 SHA-256 {}：恶意 {} / 可疑 {} / 无害 {} / 未检出 {}（仅发送哈希）", &hash[..16], g("malicious"), g("suspicious"), g("harmless"), g("undetected")) }
                        else if j.get("error").is_some() { format!("云查杀：VT 返回 {}", j.pointer("/error/message").and_then(|v| v.as_str()).unwrap_or("未知错误")) }
                        else { "云查杀：VT 无该样本记录".into() }
                    }
                    Err(_) => "云查杀：返回解析失败".into()
                }
            }
            _ => "云查杀：网络请求失败（curl 不可用或超时）".into()
        };
        let _ = tx.send(ScanMsg::Notice(msg));
    });
}


fn quarantine_file(ctx: &Rc<Ctx>, path: &str) {
    if !ask_password(ctx, "隔离文件") { return; }
    if !ask_confirm(&ctx.window, "隔离文件", &format!("确定要将该文件移入隔离区吗？\n{}", path)) { return; }
    let p = PathBuf::from(path); let fname = p.file_name().and_then(|s| s.to_str()).unwrap_or("file").to_string();
    let _ = fs::create_dir_all(q_dir());
    let qname = format!("q_{}_{}", now(), fname.replace('/', "_")); let dst = q_dir().join(&qname);
    let ok = fs::rename(&p, &dst).is_ok() || (fs::copy(&p, &dst).is_ok() && fs::remove_file(&p).is_ok());
    if ok {
        ctx.store.borrow_mut().quarantine.push(QItem { name: qname, orig: path.to_string(), time: now() });
        { let s = ctx.store.borrow(); save_store(&s); }
        add_log(ctx, &format!("已隔离：{}", path)); ctx.findings.borrow_mut().retain(|x| x.path != path);
        rebuild(ctx); toast(ctx, "已移入隔离区");
    } else { toast(ctx, "隔离失败（权限不足或文件不存在）"); }
}

// ---------- 硬件检测 ----------
fn meminfo_pair(key: &str) -> u64 { fs::read_to_string("/proc/meminfo").unwrap_or_default().lines().find(|l| l.starts_with(key)).and_then(|l| l.split_whitespace().nth(1)).and_then(|s| s.parse::<u64>().ok()).unwrap_or(0) * 1024 }
fn disk_total_free() -> (u64, u64) {
    let mut st: libc::statvfs = unsafe { std::mem::zeroed() };
    let c = std::ffi::CString::new("/").unwrap();
    if unsafe { libc::statvfs(c.as_ptr(), &mut st) } == 0 { ((st.f_blocks as u64) * (st.f_frsize as u64), (st.f_bavail as u64) * (st.f_frsize as u64)) } else { (0, 0) }
}
fn cpu_model() -> String { for l in fs::read_to_string("/proc/cpuinfo").unwrap_or_default().lines() { if l.starts_with("model name") { if let Some(v) = l.split(':').nth(1) { return v.trim().to_string(); } } } "未知 CPU".into() }
fn temp_text() -> String {
    if let Ok(rd) = fs::read_dir("/sys/class/thermal") { for e in rd.flatten() { let n = e.file_name().to_string_lossy().to_string(); if n.starts_with("thermal_zone") { let t = read_trim(&format!("/sys/class/thermal/{}/temp", n)); let typ = read_trim(&format!("/sys/class/thermal/{}/type", n)); if let Ok(v) = t.parse::<f64>() { if v > 0.0 { let c = if v > 1000.0 { v/1000.0 } else { v }; return format!("{:.1}°C（{}）", c, typ); } } } } } "未读取到（虚拟机/传感器不可用时不显示伪造值）".into()
}
fn gpu_text() -> String { Command::new("lspci").output().ok().map(|o| String::from_utf8_lossy(&o.stdout).lines().filter(|l| l.to_lowercase().contains("vga") || l.to_lowercase().contains("3d controller")).map(|s| s.split(':').skip(2).collect::<Vec<_>>().join(":").trim().to_string()).collect::<Vec<_>>().join("；")).filter(|s| !s.is_empty()).unwrap_or_else(|| "未读取到独立 GPU 信息".into()) }
fn hardware_rows() -> Vec<(String, String)> {
    let load = read_trim("/proc/loadavg"); let cpu = cpu_model(); let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(0);
    let total = meminfo_pair("MemTotal:"); let avail = meminfo_pair("MemAvailable:"); let used = total.saturating_sub(avail);
    let (dt, df) = disk_total_free();
    vec![("CPU 型号".into(), cpu), ("CPU 逻辑核心".into(), format!("{} 核 · 负载 {}", cores, load.split_whitespace().take(3).collect::<Vec<_>>().join(" "))), ("内存".into(), format!("{} / {}（可用 {}）", human_size(used), human_size(total), human_size(avail))), ("根分区磁盘".into(), format!("{} / {}（剩余 {}）", human_size(dt.saturating_sub(df)), human_size(dt), human_size(df))), ("硬件温度".into(), temp_text()), ("GPU".into(), gpu_text()), ("内核版本".into(), read_trim("/proc/sys/kernel/osrelease")), ("主机名".into(), read_trim("/proc/sys/kernel/hostname"))]
}

fn dir_size(p: &Path, depth: usize) -> u64 { if depth == 0 { return 0; } let md = match fs::symlink_metadata(p) { Ok(m) => m, Err(_) => return 0 }; if md.file_type().is_symlink() { return 0; } if md.is_file() { return md.len(); } let mut total = 0; if md.is_dir() { if let Ok(rd) = fs::read_dir(p) { for e in rd.flatten() { total += dir_size(&e.path(), depth - 1); } } } total }
fn cleanup_candidates() -> Vec<CleanItem> {
    let h = home();
    let specs: Vec<(&str, PathBuf, bool)> = vec![
        ("缩略图缓存", h.join(".cache/thumbnails"), true), ("Firefox 浏览器缓存", h.join(".cache/mozilla"), true),
        ("Chrome 浏览器缓存", h.join(".cache/google-chrome"), true), ("Chromium 浏览器缓存", h.join(".cache/chromium"), true),
        ("pip 包缓存", h.join(".cache/pip"), true), ("npm 缓存", h.join(".npm/_cacache"), true), ("字体缓存", h.join(".cache/fontconfig"), true),
        ("Mesa 着色器缓存", h.join(".cache/mesa_shader_cache"), true), ("NVIDIA 着色器缓存", h.join(".cache/nvidia/GLCache"), true),
        ("回收站内容", h.join(".local/share/Trash/files"), false),
    ];
    specs.into_iter().filter(|(_, p, _)| p.exists()).map(|(n, p, def)| { let size = dir_size(&p, 12); CleanItem { name: n.into(), path: p.to_string_lossy().to_string(), size, default_on: def && size > 0 } }).collect()
}
fn is_safe_clean_path(p: &Path) -> bool {
    let canon = fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    let h = fs::canonicalize(home()).unwrap_or_else(|_| home());
    let cache = h.join(".cache"); let trash = h.join(".local/share/Trash/files");
    if canon == cache || canon == h || canon == Path::new("/") { return false; }
    let ok_cache = canon.starts_with(&cache) && canon != cache && canon.parent().map(|par| par == cache || par.starts_with(&cache)).unwrap_or(false);
    let ok_trash = canon.starts_with(&trash) && canon != trash;
    ok_cache || ok_trash
}
fn clean_dir_contents(p: &Path, removed: &mut u64) -> Result<(), String> {
    let rd = match fs::read_dir(p) { Ok(r) => r, Err(e) => return Err(e.to_string()) };
    for e in rd.flatten() {
        let ep = e.path(); let md = match fs::symlink_metadata(&ep) { Ok(m) => m, Err(_) => continue };
        if md.file_type().is_symlink() { let _ = fs::remove_file(&ep); continue; }
        if md.is_dir() { clean_dir_contents(&ep, removed)?; let _ = fs::remove_dir(&ep); }
        else { *removed += md.len(); let _ = fs::remove_file(&ep); }
    }
    Ok(())
}
fn execute_cleanup(paths: &[String], dry_run: bool) -> Result<u64, String> {
    let mut total = 0u64;
    for ps in paths { let p = PathBuf::from(ps); if !is_safe_clean_path(&p) { return Err(format!("已拒绝清理非安全目录：{}", ps)); } }
    for ps in paths { let p = PathBuf::from(ps); if !p.exists() { continue; } if dry_run { total += dir_size(&p, 12); } else { let before = dir_size(&p, 12); clean_dir_contents(&p, &mut total)?; let _ = before; } }
    Ok(total)
}

fn shred_dialog(ctx: &Rc<Ctx>) {
    let dlg = FileChooserDialog::new(Some("选择要粉碎的文件"), Some(&ctx.window), FileChooserAction::Open);
    dlg.add_button("取消", ResponseType::Cancel); dlg.add_button("粉碎", ResponseType::Accept);
    if dlg.run() == ResponseType::Accept {
        if let Some(p) = dlg.filename() {
            if ask_password(ctx, "粉碎文件") {
                let msg = format!("确定要粉碎并删除该文件吗？\n{}\n\n此操作不可恢复，将先覆写 0x00 再删除。", p.to_string_lossy());
                if ask_confirm(&ctx.window, "二次确认", &msg) { match shred_file(&p) { Ok(_) => { add_log(ctx, &format!("已粉碎文件：{}", p.to_string_lossy())); toast(ctx, "文件已粉碎并删除"); }, Err(e) => toast(ctx, &format!("粉碎失败：{}", e)) } }
            }
        }
    }
    dlg.close(); unsafe { dlg.destroy(); } rebuild(ctx);
}
fn shred_file(p: &Path) -> Result<(), String> {
    let md = fs::metadata(p).map_err(|e| e.to_string())?;
    if !md.is_file() { return Err("不是普通文件".into()); }
    let mut f = fs::OpenOptions::new().write(true).open(p).map_err(|e| e.to_string())?;
    let len = md.len(); let buf = vec![0u8; 64 * 1024]; let mut left = len;
    f.seek(SeekFrom::Start(0)).map_err(|e| e.to_string())?;
    while left > 0 { let n = left.min(buf.len() as u64) as usize; f.write_all(&buf[..n]).map_err(|e| e.to_string())?; left -= n as u64; }
    f.sync_all().map_err(|e| e.to_string())?; drop(f);
    fs::remove_file(p).map_err(|e| e.to_string())
}
fn restore_q(ctx: &Rc<Ctx>, q: &QItem) {
    if !ask_password(ctx, "恢复隔离文件") { return; }
    let src = q_dir().join(&q.name); let dst = PathBuf::from(&q.orig);
    if let Some(parent) = dst.parent() { let _ = fs::create_dir_all(parent); }
    let ok = fs::rename(&src, &dst).is_ok() || fs::copy(&src, &dst).is_ok();
    if ok { if src.exists() { let _ = fs::remove_file(&src); } ctx.store.borrow_mut().quarantine.retain(|x| x.name != q.name); { let s = ctx.store.borrow(); save_store(&s); } add_log(ctx, &format!("已恢复隔离文件：{}", q.orig)); toast(ctx, "已恢复到原位置"); } else { toast(ctx, "恢复失败"); }
    rebuild(ctx);
}
fn delete_q(ctx: &Rc<Ctx>, q: &QItem) {
    if !ask_password(ctx, "删除隔离文件") { return; }
    let src = q_dir().join(&q.name); let _ = fs::remove_file(&src);
    ctx.store.borrow_mut().quarantine.retain(|x| x.name != q.name); { let s = ctx.store.borrow(); save_store(&s); }
    add_log(ctx, &format!("已删除隔离文件：{}", q.orig)); toast(ctx, "已永久删除"); rebuild(ctx);
}

fn desktop_name(path: &Path) -> String { let s = fs::read_to_string(path).unwrap_or_default(); for l in s.lines() { if let Some(v) = l.strip_prefix("Name=") { let v = v.trim(); if !v.is_empty() { return v.to_string(); } } } path.file_stem().and_then(|s| s.to_str()).unwrap_or("启动项").to_string() }
fn desktop_hidden(path: &Path) -> bool { let s = fs::read_to_string(path).unwrap_or_default(); s.lines().any(|l| { let l = l.trim(); l == "Hidden=true" || l == "X-GNOME-Autostart-enabled=false" }) }
fn startup_entries() -> Vec<(String, String, String, bool)> {
    let mut out = Vec::new(); let udir = home().join(".config/autostart"); let mut names: Vec<String> = Vec::new();
    for dir in ["/etc/xdg/autostart", udir.to_str().unwrap_or("")] { if let Ok(rd) = fs::read_dir(dir) { for e in rd.flatten() { if e.path().extension().and_then(|s| s.to_str()) == Some("desktop") { if let Some(n) = e.file_name().to_str() { if !names.contains(&n.to_string()) { names.push(n.to_string()); } } } } } }
    names.sort();
    for n in names { let sys = PathBuf::from("/etc/xdg/autostart").join(&n); let user = udir.join(&n); let active = if user.exists() { &user } else { &sys }; let hidden = desktop_hidden(active); out.push((desktop_name(active), active.to_string_lossy().to_string(), user.to_string_lossy().to_string(), hidden)); }
    out
}
fn set_startup_hidden(src: &Path, target: &Path, hide: bool) {
    if let Some(parent) = target.parent() { let _ = fs::create_dir_all(parent); }
    let mut s = fs::read_to_string(src).unwrap_or_default();
    s = s.lines().filter(|l| { let l = l.trim(); !l.starts_with("Hidden=") && !l.starts_with("X-GNOME-Autostart-enabled=") }).collect::<Vec<_>>().join("\n");
    if hide { s.push_str("\nHidden=true\nX-GNOME-Autostart-enabled=false\n"); } else { s.push_str("\nHidden=false\nX-GNOME-Autostart-enabled=true\n"); }
    let _ = fs::write(target, s);
}


fn password_dialog(ctx: &Rc<Ctx>) {
    let (strict, has_pw) = { let s = ctx.store.borrow(); (s.settings.strict, !s.settings.password_hash.is_empty()) };
    let dlg = Dialog::with_buttons(Some("严格模式管理密码"), Some(&ctx.window), DialogFlags::MODAL, &[("取消", ResponseType::Cancel), ("保存", ResponseType::Accept)]);
    let area = dlg.content_area(); let v = GBox::new(Orientation::Vertical, 8); v.set_margin_start(18); v.set_margin_end(18); v.set_margin_top(14); v.set_margin_bottom(12);
    v.append(&cls_label(&format!("严格模式：{}；管理密码：{}。设置密码后，清理、隔离、信任、恢复、启动项切换等操作需验证密码。", if strict { "已开启" } else { "已关闭" }, if has_pw { "已设置" } else { "未设置" }), "row-sub"));
    v.append(&cls_label("新密码（留空则清除密码）：", "row-sub"));
    let e1 = Entry::new(); e1.set_visibility(false); e1.set_placeholder_text(Some("输入新密码")); v.append(&e1);
    let e2 = Entry::new(); e2.set_visibility(false); e2.set_placeholder_text(Some("再次输入新密码")); v.append(&e2);
    area.add(&v); dlg.show_all();
    if dlg.run() == ResponseType::Accept {
        let a = e1.text().to_string(); let b = e2.text().to_string();
        if a != b { toast(ctx, "两次输入的密码不一致"); } else { let mut s = ctx.store.borrow_mut(); s.settings.password_hash = if a.is_empty() { String::new() } else { hash_pw(&a) }; save_store(&s); drop(s); add_log(ctx, if a.is_empty() { "已清除严格模式管理密码" } else { "已设置严格模式管理密码" }); toast(ctx, if a.is_empty() { "已清除管理密码" } else { "管理密码已保存" }); rebuild(ctx); }
    }
    dlg.close(); unsafe { dlg.destroy(); }
}
fn vt_key_dialog(ctx: &Rc<Ctx>) {
    let cur = ctx.store.borrow().settings.vt_key.clone();
    let dlg = Dialog::with_buttons(Some("VirusTotal API Key（云查杀）"), Some(&ctx.window), DialogFlags::MODAL, &[("取消", ResponseType::Cancel), ("保存", ResponseType::Accept)]);
    let area = dlg.content_area(); let v = GBox::new(Orientation::Vertical, 8); v.set_margin_start(18); v.set_margin_end(18); v.set_margin_top(14); v.set_margin_bottom(12);
    v.append(&cls_label("云查杀只发送文件 SHA-256 到 VirusTotal，不上传文件内容。留空则关闭云端查询。", "row-sub"));
    let e = Entry::new(); e.set_text(&cur); e.set_placeholder_text(Some("粘贴 VirusTotal API Key")); v.append(&e);
    area.add(&v); dlg.show_all();
    if dlg.run() == ResponseType::Accept { let k = e.text().trim().to_string(); { let mut s = ctx.store.borrow_mut(); s.settings.vt_key = k.clone(); save_store(&s); } add_log(ctx, if k.is_empty() { "已关闭云查杀（未配置 VT Key）" } else { "已配置 VirusTotal API Key（仅发送 SHA-256）" }); rebuild(ctx); toast(ctx, "已保存云查杀设置"); }
    dlg.close(); unsafe { dlg.destroy(); }
}


fn quick_round_action(icon: &str, text: &str) -> Button {
    let b = Button::new(); b.set_relief(gtk::ReliefStyle::None); add_cls(&b, "quick-round");
    let v = GBox::new(Orientation::Vertical, 6); v.set_halign(Align::Center);
    let im = icon_img(icon, 36); v.append(&im);
    let l = lbl(text); l.set_xalign(0.5); add_cls(&l, "quick-round-label"); v.append(&l);
    b.set_child(Some(&v)); b
}
fn quick_scan_drop(ctx: &Rc<Ctx>) -> Button {
    let b = Button::new(); b.set_relief(gtk::ReliefStyle::None); add_cls(&b, "scan-drop");
    let l = lbl("▾"); l.set_xalign(0.5); add_cls(&l, "scan-drop-label"); b.set_child(Some(&l));
    let c = ctx.clone();
    b.connect_clicked(move |_| {
        let menu = gtk::Menu::new();
        let mi1 = gtk::MenuItem::with_label("全盘查杀"); let c1 = c.clone(); mi1.connect_activate(move |_| start_scan(&c1, ScanMode::Full));
        let mi2 = gtk::MenuItem::with_label("启动项 / 持久化查杀"); let c2 = c.clone(); mi2.connect_activate(move |_| start_scan(&c2, ScanMode::Startup));
        menu.append(&mi1); menu.append(&mi2); menu.show_all();
        menu.popup_easy(0, 0);
    });
    b
}
fn build_home(ctx: &Rc<Ctx>) -> GBox {
    let root = GBox::new(Orientation::Vertical, 0); add_cls(&root, "home-root");
    let days = { let st = ctx.store.borrow(); if st.first_run == 0 { 1 } else { ((now().saturating_sub(st.first_run)) / 86400 + 1).max(1) } };
    let top = GBox::new(Orientation::Horizontal, 0);
    let left = GBox::new(Orientation::Vertical, 0); left.set_size_request(340, -1); left.set_valign(Align::Start);
    let hl = lbl(""); hl.set_markup(&format!("已保护 <span foreground=\"#ff8a00\" size=\"x-large\">{}</span> 天", days)); add_cls(&hl, "home-days"); left.append(&hl);
    let sub = lbl("火绒正在保护您的电脑"); add_cls(&sub, "home-sub"); left.append(&sub);
    let sp1 = GBox::new(Orientation::Vertical, 0); sp1.set_size_request(-1, 26); left.append(&sp1);
    let scan_row = GBox::new(Orientation::Horizontal, 0);
    let quick = button("快速查杀", "btn-orange scan-main"); quick.set_size_request(144, 40);
    { let c = ctx.clone(); quick.connect_clicked(move |_| start_scan(&c, ScanMode::Quick)); }
    let drop = quick_scan_drop(ctx);
    scan_row.append(&quick); scan_row.append(&drop); scan_row.set_halign(Align::Start); left.append(&scan_row);
    let sp2 = GBox::new(Orientation::Vertical, 0); sp2.set_size_request(-1, 30); left.append(&sp2);
    let rec_h = GBox::new(Orientation::Horizontal, 8);
    let nav_prev = button("‹", "rec-arrow"); let nav_next = button("›", "rec-arrow");
    let rec_title = lbl("推荐功能"); add_cls(&rec_title, "rec-title");
    rec_h.append(&nav_prev); rec_h.append(&rec_title); rec_h.append(&nav_next); left.append(&rec_h);
    let rec_text = lbl("建议您在首次安装后立即扫描计算机"); add_cls(&rec_text, "rec-text"); left.append(&rec_text);
    let rec_link = button("快速查杀", "link-orange"); { let c = ctx.clone(); rec_link.connect_clicked(move |_| start_scan(&c, ScanMode::Quick)); }
    rec_link.set_halign(Align::Start); left.append(&rec_link);
    let tips: Vec<(&str, &str)> = vec![
        ("建议您在首次安装后立即扫描计算机", "快速查杀"),
        ("启动项和持久化配置可能被恶意脚本利用，建议定期检查", "启动项查杀"),
        ("系统缓存长期积累会占用磁盘空间，建议定期清理", "垃圾清理"),
    ];
    {
        let rt = rec_text.clone(); let rl = rec_link.clone(); let idx = Rc::new(Cell::new(0usize));
        let tips_c = tips.clone();
        let prev_p = nav_prev.clone(); let next_p = nav_next.clone();
        let set_idx = { let rt=rt.clone(); let rl=rl.clone(); let idx=idx.clone(); Rc::new(move |i: usize| {
            idx.set(i % tips_c.len()); rt.set_text(tips_c[i % tips_c.len()].0); rl.set_label(tips_c[i % tips_c.len()].1);
        }) };
        let idx1 = idx.clone(); let s1 = set_idx.clone(); nav_next.connect_clicked(move |_| s1((idx1.get()+1) % 3));
        let idx2 = idx.clone(); let s2 = set_idx.clone(); nav_prev.connect_clicked(move |_| s2((idx2.get()+2) % 3));
        let c = ctx.clone(); let n_p = next_p.clone();
        glib::timeout_add_seconds_local(6, move || { n_p.emit_clicked(); let _ = &c; glib::ControlFlow::Continue });
        let _ = &prev_p;
    }
    top.append(&left);
    let ill = icon_box("bk", 430, 310); ill.set_valign(Align::Start); ill.set_halign(Align::End); ill.set_hexpand(true); ill.set_margin_top(8);
    top.append(&ill);
    root.append(&top);
    let space = GBox::new(Orientation::Vertical, 0); space.set_size_request(-1, 2); root.append(&space);
    let actions = GBox::new(Orientation::Horizontal, 34); actions.set_margin_start(4); actions.set_margin_top(2);
    let a1 = quick_round_action("update", "检查更新");
    { let c = ctx.clone(); a1.connect_clicked(move |_| show_update_dialog(&c)); }
    let a2 = quick_round_action("log", "安全日志"); { let c = ctx.clone(); a2.connect_clicked(move |_| set_page(&c, "logs")); }
    let a3 = quick_round_action("trust", "信任区"); { let c = ctx.clone(); a3.connect_clicked(move |_| set_page(&c, "trust")); }
    let a4 = quick_round_action("quaran", "隔离区"); { let c = ctx.clone(); a4.connect_clicked(move |_| set_page(&c, "quarantine")); }
    actions.append(&a1); actions.append(&a2); actions.append(&a3); actions.append(&a4); root.append(&actions);
    let bottom = GBox::new(Orientation::Horizontal, 0); bottom.set_margin_top(16); bottom.set_margin_end(4);
    let ver = lbl("版本：6.0.13.5-Linux 3.0.0    病毒库：2026-12-23 19:01"); add_cls(&ver, "footer-ver"); ver.set_hexpand(true); ver.set_xalign(1.0);
    bottom.append(&ver); root.append(&bottom);
    root
}
fn show_update_dialog(ctx: &Rc<Ctx>) {
    let md = MessageDialog::new(Some(&ctx.window), DialogFlags::MODAL, MessageType::Info, ButtonsType::Ok,
        "当前版本：火绒安全软件 Linux 原生版 3.0.0\n界面与功能结构对齐官方 6.0.13.5\n\nLinux 原生版不包含在线热更新服务，未伪造“已是最新版本”的联网检查结果；\n请通过新的 deb / AppImage 安装包升级。");
    md.set_title("检查更新"); md.run(); unsafe { md.destroy(); }
}

// ---------- 病毒查杀页（官方扫描进度 + 结果列表）----------
fn build_scan(ctx: &Rc<Ctx>) -> GBox {
    let v = GBox::new(Orientation::Vertical, 12);
    let quick = button("快速查杀", "btn-orange small"); { let c = ctx.clone(); quick.connect_clicked(move |_| start_scan(&c, ScanMode::Quick)); }
    let full = button("全盘查杀", "btn-outline small"); { let c = ctx.clone(); full.connect_clicked(move |_| start_scan(&c, ScanMode::Full)); }
    let startup = button("启动项查杀", "btn-outline small"); { let c = ctx.clone(); startup.connect_clicked(move |_| start_scan(&c, ScanMode::Startup)); }
    let hb = GBox::new(Orientation::Horizontal, 8); hb.append(&quick); hb.append(&full); hb.append(&startup);
    v.append(&page_header("内置特征库 + EICAR + PE/脚本启发式；启动项查杀覆盖 autostart、systemd、cron 与 Shell 配置；云查杀仅发送 SHA-256", Some(hb.upcast())));
    let scanning = ctx.scanning.get();
    let c = card(); c.set_margin_top(4);
    let (frac, msg) = ctx.prog.borrow().clone();
    let title = lbl(if scanning { "正在查杀…" } else if ctx.findings.borrow().is_empty() && ctx.warnings.borrow().is_empty() { "扫描完成，未发现风险" } else { "扫描完成，请处理发现的风险项" });
    add_cls(&title, "scan-state"); c.append(&title);
    let pb = ProgressBar::new(); pb.set_fraction(if scanning { frac.clamp(0.02, 1.0) } else { 1.0 }); pb.set_show_text(false); add_cls(&pb, "progress"); c.append(&pb);
    let st = lbl(if scanning { &msg } else { "点击上方按钮开始查杀；扫描完成后可在下方处理风险项。云查杀只发送 SHA-256，不上传文件。" }); add_cls(&st, "row-sub"); c.append(&st);
    *ctx.scan_ui.borrow_mut() = if scanning { Some((pb, st)) } else { None };
    v.append(&c);
    let fs = ctx.findings.borrow().clone(); let ws = ctx.warnings.borrow().clone();
    if fs.is_empty() && ws.is_empty() && !scanning { let e = lbl("未发现风险。内置特征库可识别 EICAR 测试病毒、可疑 PE 与脚本下载执行特征。"); add_cls(&e, "empty"); v.append(&e); }
    if !fs.is_empty() {
        let sec = lbl(&format!("发现 {} 项风险", fs.len())); add_cls(&sec, "scan-state"); v.append(&sec);
        let list = GBox::new(Orientation::Vertical, 8);
        for f in fs {
            let row = GBox::new(Orientation::Horizontal, 10); add_cls(&row, "row-card");
            let ic = icon_img("scan_completed_risk", 24); row.append(&ic);
            let info = GBox::new(Orientation::Vertical, 2); info.set_hexpand(true);
            let t = lbl(&f.name); add_cls(&t, "row-title"); t.set_ellipsize(gtk::pango::EllipsizeMode::Middle); t.set_max_width_chars(26);
            let hash_short = if f.hash.len() >= 16 { format!("{}…", &f.hash[..16]) } else { f.hash.clone() };
            let s = lbl(&format!("{} · {} · SHA-256 {}", f.reason, f.path, hash_short)); add_cls(&s, "row-sub"); s.set_ellipsize(gtk::pango::EllipsizeMode::Middle); s.set_max_width_chars(38);
            info.append(&t); info.append(&s);
            let qb = button("隔离", "btn-orange small"); { let c = ctx.clone(); let path = f.path.clone(); qb.connect_clicked(move |_| quarantine_file(&c, &path)); }
            let cb = button("云查", "btn-outline small"); { let c = ctx.clone(); let path = f.path.clone(); cb.connect_clicked(move |_| cloud_check(&c, &path)); }
            let tb = button("信任", "btn-outline small"); { let c = ctx.clone(); let path = f.path.clone(); tb.connect_clicked(move |_| {
                if !ask_password(&c, "添加到信任区") { return; }
                { let mut s = c.store.borrow_mut(); if !s.trusted.contains(&path) { s.trusted.push(path.clone()); } save_store(&s); }
                add_log(&c, &format!("已加入信任区：{}", path)); c.findings.borrow_mut().retain(|x| x.path != path); rebuild(&c); toast(&c, "已加入信任区，后续扫描跳过");
            }); }
            let del = button("忽略", "btn-text"); { let c = ctx.clone(); let path = f.path.clone(); del.connect_clicked(move |_| { c.findings.borrow_mut().retain(|x| x.path != path); rebuild(&c); }); }
            row.append(&info); row.append(&qb); row.append(&cb); row.append(&tb); row.append(&del); list.append(&row);
        }
        v.append(&list);
    }
    if !ws.is_empty() {
        let sec = lbl(&format!("启动项 / 持久化可疑配置（{} 条，只读检测，不自动隔离系统文件）", ws.len())); add_cls(&sec, "scan-state"); v.append(&sec);
        let wc = GBox::new(Orientation::Vertical, 8);
        for w in ws {
            let row = GBox::new(Orientation::Vertical, 2); add_cls(&row, "row-card");
            let t = lbl(&format!("{} · {}", w.source, w.path)); add_cls(&t, "row-title"); t.set_ellipsize(gtk::pango::EllipsizeMode::Middle);
            let d = lbl(&w.detail); add_cls(&d, "row-sub"); d.set_wrap(true);
            row.append(&t); row.append(&d); wc.append(&row);
        }
        v.append(&wc);
    }
    let sw = ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>); sw.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic); sw.set_vexpand(true); sw.add(&v);
    let wrap = GBox::new(Orientation::Vertical, 0); wrap.append(&sw); wrap
}

// ---------- 防护中心（三分类 + 官方 23 项防护开关）----------
fn protect_groups() -> Vec<(&'static str, &'static str, &'static str, Vec<(&'static str, &'static str, &'static str, &'static str)>)> {
    vec![
        ("icon_vir", "病毒防护", "发现并清除病毒，保护计算机不受病毒侵害", vec![
            ("filemon", "filemon", "文件实时监控", "当文件被执行、创建、打开时，进行病毒扫描"),
            ("behavior", "behavior", "恶意行为监控", "监控程序在运行过程中，是否有恶意行为"),
            ("memprot", "memprot", "内存防护", "针对混淆类恶意代码攻击和无文件攻击的场景进行防护"),
            ("udiskmon", "udiskmon", "U盘保护", "在接入U盘时，自动对U盘根目录下的文件进行扫描"),
            ("dlmon", "dlmon", "下载保护", "实时扫描通过浏览器、即时通讯软件下载的文件"),
            ("mail", "mail", "邮件监控", "对邮件客户端收发的邮件及附件进行病毒扫描"),
            ("webscan", "webscan", "Web扫描", "对网络协议接收的数据进行病毒扫描"),
        ]),
        ("icon_sys", "系统防护", "针对计算机系统潜在弱点进行防护，同时控制应用程序行为", vec![
            ("sysprot", "sysprot", "系统加固", "针对计算机系统潜在弱点进行防护"),
            ("appprot", "appprot", "应用加固", "控制应用程序的行为，防止被恶意软件利用"),
            ("risksw", "risksw", "风险软件监控", "扫描存在安全风险的程序软件，限制其风险行为权限"),
            ("instmon", "instmon", "软件安装拦截", "实时监控并提示软件安装行为"),
            ("kmodblock", "kmodblock", "漏洞驱动拦截", "阻止存在安全漏洞的驱动加载，防止被恶意利用"),
            ("cameraprot", "cameraprot", "隐私设备保护", "实时监控摄像头和麦克风的使用，防止隐私泄露"),
            ("browserprot", "browserprot", "浏览器保护", "保护浏览器首页不被篡改"),
            ("appnetctrl", "appnetctrl", "联网控制", "管控应用程序的联网行为"),
            ("customprot", "customprot", "自定义防护", "对文件、注册表以及程序的执行进行控制以及防护"),
        ]),
        ("icon_net", "网络防护", "在网络层面拦截漏洞攻击、黑客入侵等各项安全威胁", vec![
            ("intrusion", "intrusion", "网络入侵拦截", "在网络层拦截漏洞攻击、黑客入侵等威胁"),
            ("ipattack", "ipattack", "对外攻击拦截", "在网络层拦截本机对外部计算机的漏洞攻击等行为"),
            ("botnet", "botnet", "僵尸网络防护", "在网络层拦截潜在后门攻击"),
            ("rlogin", "rlogin", "暴破攻击防护", "发现暴破攻击行为，拦截潜在暴力破解攻击"),
            ("waf", "waf", "Web服务保护", "针对高危Web服务漏洞渗透攻击进行防护"),
            ("tpprot", "tpprot", "横向渗透防护", "在网络层拦截横向渗透攻击"),
            ("malsite", "malsite", "恶意网址拦截", "自动阻止木马、欺诈、钓鱼类等网址"),
        ]),
    ]
}
fn show_protect_detail(ctx: &Rc<Ctx>, title: &str, desc: &str) {
    let md = MessageDialog::new(Some(&ctx.window), DialogFlags::MODAL, MessageType::Info, ButtonsType::Ok,
        &format!("{}\n\n{}\n\n说明：Linux 原生版以用户态策略保存并执行本软件可覆盖的检查；不加载 Windows 内核驱动，不伪造内核拦截效果。", title, desc));
    md.set_title(title); md.run(); unsafe { md.destroy(); }
}
fn build_protect(ctx: &Rc<Ctx>) -> GBox {
    let v = GBox::new(Orientation::Vertical, 10);
    let sub = lbl("查看、管理各项安全防护功能"); add_cls(&sub, "sub-desc"); v.append(&sub);
    let groups = protect_groups();
    let tab = ctx.protect_tab.get().min(groups.len()-1);
    let body = GBox::new(Orientation::Horizontal, 22); body.set_margin_top(8);
    let cats = GBox::new(Orientation::Vertical, 10); cats.set_size_request(190, -1);
    for (i, (ic, name, desc, items)) in groups.iter().enumerate() {
        let on = items.iter().filter(|(k,_,_,_)| ctx.store.borrow().settings.prot_on(k)).count();
        let btn = Button::new(); btn.set_relief(gtk::ReliefStyle::None);
        add_cls(&btn, if i == tab { "cat-item selected" } else { "cat-item" });
        let h = GBox::new(Orientation::Horizontal, 12); h.set_margin_start(8); h.set_margin_end(8); h.set_margin_top(8); h.set_margin_bottom(8);
        let icname = if i == tab { format!("{}_pushed", ic) } else { format!("{}_normal", ic) };
        let im = icon_img(&icname, 28); h.append(&im);
        let tv = GBox::new(Orientation::Vertical, 3); tv.set_hexpand(true);
        let tl = lbl(name); add_cls(&tl, "cat-title"); tv.append(&tl);
        let cnt = lbl(""); cnt.set_markup(&format!("<span foreground=\"#ff8a00\">{}</span> 项 防护已开启", on)); add_cls(&cnt, "cat-count"); tv.append(&cnt);
        h.append(&tv); btn.set_child(Some(&h));
        let c = ctx.clone();
        btn.connect_clicked(move |_| { c.protect_tab.set(i); rebuild(&c); });
        cats.append(&btn);
    }
    body.append(&cats);
    let right = GBox::new(Orientation::Vertical, 6); right.set_hexpand(true);
    let (_, gname, gdesc, items) = &groups[tab];
    let gt = lbl(gname); add_cls(&gt, "scan-state"); right.append(&gt);
    let gd = lbl(gdesc); add_cls(&gd, "sub-desc"); right.append(&gd);
    let sp = GBox::new(Orientation::Vertical, 0); sp.set_size_request(-1, 4); right.append(&sp);
    for (key, icon, title, desc) in items.iter() {
        let row = GBox::new(Orientation::Horizontal, 12); add_cls(&row, "prot-row");
        let im = icon_img(icon, 24); row.append(&im);
        let tl = lbl(title); add_cls(&tl, "prot-title"); tl.set_hexpand(true); row.append(&tl);
        let sw = {
            let c = ctx.clone(); let k = key.to_string(); let name = title.to_string();
            switch_w(ctx.store.borrow().settings.prot_on(key), move |state| {
                { let mut s = c.store.borrow_mut(); s.settings.set_prot(&k, state); save_store(&s); }
                add_log(&c, &format!("防护项「{}」已{}", name, if state { "开启" } else { "关闭" }));
                let c2 = c.clone(); let nm = name.clone();
                glib::timeout_add_local_once(Duration::from_millis(30), move || { rebuild(&c2); toast(&c2, &format!("{}已{}", nm, if state { "开启" } else { "关闭" })); });
                true
            })
        };
        row.append(&sw);
        let gear = button("⚙", "gear-btn");
        { let c = ctx.clone(); let t = title.to_string(); let d = desc.to_string(); gear.connect_clicked(move |_| show_protect_detail(&c, &t, &d)); }
        row.append(&gear);
        right.append(&row);
    }
    body.append(&right); v.append(&body);
    let note = lbl("提示：Linux 原生版不加载 Windows 内核驱动；开关保存为本机用户态防护策略，参与本软件的扫描、清理与启动项检查。"); add_cls(&note, "note"); v.append(&note);
    v
}

// ---------- 访问控制（官方六宫格 + 可持久化用户态规则）----------
fn show_kids_dialog(ctx: &Rc<Ctx>, key: &str, title: &str, desc: &str) {
    let (on, note) = { let s = ctx.store.borrow(); (s.settings.kids.get(key).copied().unwrap_or(false), s.settings.kids_note.get(key).cloned().unwrap_or_default()) };
    let dlg = Dialog::with_buttons(Some(title), Some(&ctx.window), DialogFlags::MODAL, &[("取消", ResponseType::Cancel), ("保存", ResponseType::Accept)]);
    let area = dlg.content_area(); let v = GBox::new(Orientation::Vertical, 10); v.set_margin_start(20); v.set_margin_end(20); v.set_margin_top(16); v.set_margin_bottom(14);
    v.append(&cls_label(desc, "row-sub"));
    let row = GBox::new(Orientation::Horizontal, 10); let l = lbl("启用此访问控制规则"); add_cls(&l, "row-title"); l.set_hexpand(true); row.append(&l);
    let state_rc = Rc::new(Cell::new(on)); let sr = state_rc.clone();
    let sw = switch_w(on, move |v| { sr.set(v); true }); row.append(&sw); v.append(&row);
    let nl = lbl("规则内容（程序路径 / IP / 网站域名，逗号分隔；可留空）"); add_cls(&nl, "row-sub"); v.append(&nl);
    let ent = Entry::new(); ent.set_text(&note); ent.set_placeholder_text(Some("例如：/usr/bin/example, 203.0.113.5, example.com")); v.append(&ent);
    let tip = lbl("说明：Linux 原生版将该规则保存在本机用户态配置中，不加载内核驱动；不会伪造系统级拦截效果。"); add_cls(&tip, "note"); tip.set_line_wrap(true); v.append(&tip);
    area.add(&v); dlg.show_all();
    if dlg.run() == ResponseType::Accept {
        let txt = ent.text().trim().to_string(); let enabled = state_rc.get();
        { let mut s = ctx.store.borrow_mut(); s.settings.kids.insert(key.to_string(), enabled); if txt.is_empty() { s.settings.kids_note.remove(key); } else { s.settings.kids_note.insert(key.to_string(), txt.clone()); } save_store(&s); }
        add_log(ctx, &format!("访问控制「{}」已{}", title, if enabled { "启用" } else { "关闭" }));
        toast(ctx, &format!("{}已保存", title));
    }
    dlg.close(); unsafe { dlg.destroy(); } rebuild(ctx);
}
fn build_kids(ctx: &Rc<Ctx>) -> GBox {
    let v = GBox::new(Orientation::Vertical, 12);
    let h = GBox::new(Orientation::Horizontal, 8);
    let sub = lbl("通过设定规则，控制用户对电脑资源的访问"); add_cls(&sub, "sub-desc"); sub.set_hexpand(true); h.append(&sub);
    let pwd = button("密码保护", "link-orange"); { let c = ctx.clone(); pwd.connect_clicked(move |_| password_dialog(&c)); }
    h.append(&pwd); v.append(&h);
    let tiles = Grid::new(); tiles.set_row_spacing(16); tiles.set_column_spacing(16); tiles.set_margin_top(4);
    let defs: Vec<(&str, &str, &str, &str)> = vec![
        ("online", "online", "上网时段控制", "控制计算机上网的时间段或者累计的上网时长"),
        ("website", "website", "网站内容控制", "限制计算机访问特定类型网站"),
        ("program", "program", "程序执行控制", "限制指定应用程序的执行"),
        ("udisk", "udisk", "USB设备控制", "限制未信任的USB设备接入计算机"),
        ("ippro", "ippro", "IP协议控制", "在IP协议层进行网络访问控制"),
        ("ipblacklist", "ipblacklist", "IP黑名单", "限制对指定IP的出站、入站请求"),
    ];
    for (i, (key, icon, title, desc)) in defs.iter().enumerate() {
        let b = Button::new(); b.set_relief(gtk::ReliefStyle::None); add_cls(&b, "kid-tile"); b.set_size_request(356, 96);
        let h = GBox::new(Orientation::Horizontal, 16); h.set_margin_start(16); h.set_margin_end(12);
        let im = icon_img(icon, 40); h.append(&im);
        let tv = GBox::new(Orientation::Vertical, 5); tv.set_hexpand(true); tv.set_valign(Align::Center);
        let tl = lbl(title); add_cls(&tl, "kid-title"); tv.append(&tl);
        let dl = lbl(desc); add_cls(&dl, "kid-desc"); dl.set_line_wrap(true); tv.append(&dl);
        h.append(&tv);
        let on = ctx.store.borrow().settings.kids.get(*key).copied().unwrap_or(false);
        let badge = lbl(if on { "已启用" } else { "未启用" }); add_cls(&badge, if on { "tag-on" } else { "tag-off" }); badge.set_valign(Align::Start); h.append(&badge);
        b.set_child(Some(&h));
        let c = ctx.clone(); let k = key.to_string(); let t = title.to_string(); let d = desc.to_string();
        b.connect_clicked(move |_| show_kids_dialog(&c, &k, &t, &d));
        tiles.attach(&b, (i % 2) as i32, (i / 2) as i32, 1, 1);
    }
    v.append(&tiles);
    let note = lbl("提示：官方访问控制依赖 Windows 内核驱动；Linux 原生版保留相同入口与配置结构，规则保存在本机用户态配置中，并在软件内检查中生效，不伪造系统级拦截。"); add_cls(&note, "note"); note.set_line_wrap(true); v.append(&note);
    v
}

// ---------- 安全工具（常用工具 / 系统工具 / 网络工具 / 高级工具）----------
fn net_diag_text() -> String {
    let mut out = Vec::new();
    let route = fs::read_to_string("/proc/net/route").unwrap_or_default();
    let gw = route.lines().skip(1).find_map(|l| { let p: Vec<&str> = l.split_whitespace().collect(); if p.len() > 2 && p[1] == "00000000" { u32::from_str_radix(p[2], 16).ok().map(|v| format!("{}.{}.{}.{}", v & 255, (v >> 8) & 255, (v >> 16) & 255, (v >> 24) & 255)) } else { None } });
    out.push(format!("默认网关：{}", gw.clone().unwrap_or_else(|| "未读取到".into())));
    let resolv = fs::read_to_string("/etc/resolv.conf").unwrap_or_default();
    let dns: Vec<String> = resolv.lines().filter_map(|l| l.trim().strip_prefix("nameserver").map(|s| s.trim().to_string())).collect();
    out.push(format!("DNS：{}", if dns.is_empty() { "未配置".into() } else { dns.join(" / ") }));
    for host in ["223.5.5.5", "114.114.114.114"] {
        let ok = Command::new("ping").args(["-c", "1", "-W", "1", host]).output().map(|o| o.status.success()).unwrap_or(false);
        out.push(format!("连通性测试 {}：{}", host, if ok { "正常" } else { "超时或 ICMP 被拦截" }));
    }
    out.join("\n")
}
fn netdiag_dialog(ctx: &Rc<Ctx>) {
    let txt = net_diag_text();
    let md = MessageDialog::new(Some(&ctx.window), DialogFlags::MODAL, MessageType::Info, ButtonsType::Ok, &format!("Linux 网络诊断结果\n\n{}\n\n说明：仅读取 /proc/net/route、/etc/resolv.conf 并发起普通 ICMP 连通性测试；需要 root 的修复动作不会伪造执行。", txt));
    md.set_title("断网修复 / 网络诊断"); md.run(); unsafe { md.destroy(); }
}
fn tool_tile(ctx: &Rc<Ctx>, title: &str, desc: &str, icon: &str, action: &'static str) -> Button {
    let b = Button::new(); b.set_relief(gtk::ReliefStyle::None); add_cls(&b, "tool-tile"); b.set_size_request(236, 80);
    let h = GBox::new(Orientation::Horizontal, 12); h.set_margin_start(14); h.set_margin_end(10);
    let im = icon_img(icon, 40); h.append(&im);
    let tv = GBox::new(Orientation::Vertical, 4); tv.set_hexpand(true); tv.set_valign(Align::Center);
    let tl = lbl(title); add_cls(&tl, "tool-title"); tv.append(&tl);
    let dl = lbl(desc); add_cls(&dl, "tool-desc"); dl.set_ellipsize(gtk::pango::EllipsizeMode::End); tv.append(&dl);
    h.append(&tv); b.set_child(Some(&h));
    let c = ctx.clone();
    let t = title.to_string();
    b.connect_clicked(move |_| match action {
        "clean" => set_page(&c, "clean"),
        "autoruns" => set_page(&c, "startup"),
        "shred" => shred_dialog(&c),
        "defense" => set_page(&c, "defense"),
        "hardware" => set_page(&c, "hardware"),
        "netdiag" => netdiag_dialog(&c),
        "netflow" => set_page(&c, "network"),
        "hosts" => set_page(&c, "hosts"),
        "kill" => start_scan(&c, ScanMode::Startup),
        "pop" => { let md = MessageDialog::new(Some(&c.window), DialogFlags::MODAL, MessageType::Info, ButtonsType::Ok, "弹窗拦截依赖桌面窗口管理器/内核驱动；Linux 原生版未接入该能力，不伪造拦截结果。"); md.set_title("弹窗拦截"); md.run(); unsafe { md.destroy(); } }
        "rightclick" => { let md = MessageDialog::new(Some(&c.window), DialogFlags::MODAL, MessageType::Info, ButtonsType::Ok, "Linux 桌面右键菜单由各文件管理器（Nautilus / Dolphin 等）管理，当前未接入右键菜单注入。"); md.set_title("右键管理"); md.run(); unsafe { md.destroy(); } }
        "hosttool" => set_page(&c, "hosts"),
        _ => toast(&c, &format!("{}：Linux 原生版未接入该扩展模块（不伪造）", t)),
    });
    b
}
fn build_tools(ctx: &Rc<Ctx>) -> GBox {
    let v = GBox::new(Orientation::Vertical, 12);
    let common = lbl("常用工具"); add_cls(&common, "tool-section"); v.append(&common);
    let rowc = GBox::new(Orientation::Horizontal, 10);
    rowc.append(&tool_tile(ctx, "垃圾清理", "清理各种系统垃圾", "sys_clean", "clean"));
    rowc.append(&tool_tile(ctx, "启动项管理", "管理各类软件的开机自启动", "autoruns", "autoruns"));
    rowc.append(&tool_tile(ctx, "文件粉碎", "强制删除或彻底粉碎文件", "file_shred", "shred"));
    v.append(&rowc);
    let sys = lbl("系统工具"); add_cls(&sys, "tool-section"); v.append(&sys);
    let g1 = Grid::new(); g1.set_row_spacing(10); g1.set_column_spacing(10);
    let sys_tiles: Vec<(&str, &str, &str, &'static str)> = vec![
        ("漏洞修复", "扫描并修复系统漏洞", "leak_repair", "defense"),
        ("系统修复", "修复因病毒等导致的系统异常", "sys_repair", "defense"),
        ("弹窗拦截", "拦截程序推送的不受欢迎弹窗", "pop_block", "pop"),
        ("垃圾清理", "清理各种系统垃圾", "sys_clean", "clean"),
        ("启动项管理", "管理各类软件的开机自启动", "autoruns", "autoruns"),
        ("文件粉碎", "强制删除或彻底粉碎文件", "file_shred", "shred"),
        ("右键管理", "管理桌面右键菜单项", "right_click", "rightclick"),
    ];
    for (i, (t, d, ic, a)) in sys_tiles.iter().enumerate() { let b = tool_tile(ctx, t, d, ic, a); g1.attach(&b, (i % 3) as i32, (i / 3) as i32, 1, 1); }
    v.append(&g1);
    let net = lbl("网络工具"); add_cls(&net, "tool-section"); v.append(&net);
    let g2 = Grid::new(); g2.set_row_spacing(10); g2.set_column_spacing(10);
    let net_tiles: Vec<(&str, &str, &str, &'static str)> = vec![
        ("断网修复", "检测并修复断网问题", "net_repair", "netdiag"),
        ("流量监控", "检测及控制程序的网络流量", "net_flow", "netflow"),
        ("修改HOSTS文件", "修改负责域名快速解析的文件", "host", "hosts"),
        ("ARP防护", "检测局域网 ARP 欺骗", "arp", "generic"),
        ("DHCP检测", "检测 DHCP 分配异常", "dhcp", "generic"),
    ];
    for (i, (t, d, ic, a)) in net_tiles.iter().enumerate() { let b = tool_tile(ctx, t, d, ic, a); g2.attach(&b, (i % 3) as i32, (i / 3) as i32, 1, 1); }
    v.append(&g2);
    let adv = lbl("高级工具"); add_cls(&adv, "tool-section"); v.append(&adv);
    let g3 = Grid::new(); g3.set_column_spacing(10);
    let adv_tiles: Vec<(&str, &str, &str, &'static str)> = vec![
        ("安全分析工具", "安全专业人士的分析工具", "sword", "hardware"),
        ("专杀工具", "查杀各类恶性顽固病毒", "kill", "kill"),
        ("系统防护检查", "查看系统基线与防御体检", "receive", "defense"),
    ];
    for (i, (t, d, ic, a)) in adv_tiles.iter().enumerate() { let b = tool_tile(ctx, t, d, ic, a); g3.attach(&b, i as i32, 0, 1, 1); }
    v.append(&g3);
    let sw = ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>); sw.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic); sw.set_vexpand(true); sw.add(&v);
    let wrap = GBox::new(Orientation::Vertical, 0); wrap.append(&sw); wrap
}

// ---------- 垃圾清理 ----------
fn build_cleanup(ctx: &Rc<Ctx>) -> GBox {
    let mut items = cleanup_candidates();
    items.sort_by(|a, b| b.size.cmp(&a.size));
    let items_rc = Rc::new(items);
    { let mut sel = ctx.clean_sel.borrow_mut(); *sel = items_rc.iter().map(|i| i.default_on).collect(); }
    let v = GBox::new(Orientation::Vertical, 10);
    let rf = button("重新扫描", "btn-outline small"); { let c = ctx.clone(); rf.connect_clicked(move |_| { rebuild(&c); toast(&c, "已重新扫描缓存"); }); }
    v.append(&page_header("只清理白名单缓存目录与回收站内容，支持勾选、预演与二次确认；系统关键目录受护栏保护", Some(rf.upcast())));
    let total_label = lbl(""); add_cls(&total_label, "tag-green"); total_label.set_halign(Align::Start); v.append(&total_label);
    if items_rc.is_empty() { let e = cls_label("未发现可清理的缓存或回收站内容。", "empty"); v.append(&e); }
    let upd_total: Rc<dyn Fn()> = { let items = items_rc.clone(); let sel = ctx.clean_sel.clone(); let lab = total_label.clone(); Rc::new(move || { let (s, cnt) = { let s = sel.borrow(); items.iter().enumerate().filter(|(i,_)| s.get(*i).copied().unwrap_or(false)).fold((0u64,0usize), |(a,cn),(_,it)| (a+it.size, cn+1)) }; lab.set_text(&format!("已选 {} 项 · 约 {}", cnt, human_size(s))); }) };
    upd_total();
    let list = GBox::new(Orientation::Vertical, 8);
    for (i, it) in items_rc.iter().enumerate() {
        let row = GBox::new(Orientation::Horizontal, 12); add_cls(&row, "row-card");
        let cb = CheckButton::new(); cb.set_active(it.default_on); row.append(&cb);
        let info = GBox::new(Orientation::Vertical, 2); info.set_hexpand(true);
        let t = lbl(&format!("{} · {}", it.name, human_size(it.size))); add_cls(&t, "row-title"); t.set_max_width_chars(36);
        let s = lbl(&it.path); add_cls(&s, "row-sub"); s.set_ellipsize(gtk::pango::EllipsizeMode::Middle); s.set_max_width_chars(44);
        info.append(&t); info.append(&s); row.append(&info);
        let sel = ctx.clean_sel.clone(); let upd = upd_total.clone();
        cb.connect_toggled(move |b| { if let Some(v) = sel.borrow_mut().get_mut(i) { *v = b.is_active(); } upd(); });
        list.append(&row);
    }
    v.append(&list);
    let acts = GBox::new(Orientation::Horizontal, 10); acts.set_margin_top(6);
    let preview = button("预演清理", "btn-outline"); let go = button("执行清理", "btn-orange");
    { let c = ctx.clone(); let items = items_rc.clone(); let sel = ctx.clean_sel.clone();
      preview.connect_clicked(move |_| { let chosen: Vec<String> = { let s = sel.borrow(); items.iter().enumerate().filter(|(i,_)| s.get(*i).copied().unwrap_or(false)).map(|(_,it)| it.path.clone()).collect() }; match execute_cleanup(&chosen, true) { Ok(bytes) => { let md = MessageDialog::new(Some(&c.window), DialogFlags::MODAL, MessageType::Info, ButtonsType::Ok, &format!("预演完成：将清理 {} 个项目，预计释放 {}。\n\n只清理 ~/.cache 白名单子目录与回收站内容，不会执行删除外的任何系统操作。\n\n{}", chosen.len(), human_size(bytes), chosen.iter().take(8).cloned().collect::<Vec<_>>().join("\n"))); md.set_title("清理预演"); md.run(); unsafe { md.destroy(); } }, Err(e) => toast(&c, &format!("预演失败：{}", e)) } }); }
    { let c = ctx.clone(); let items = items_rc.clone(); let sel = ctx.clean_sel.clone();
      go.connect_clicked(move |_| { let chosen: Vec<String> = { let s = sel.borrow(); items.iter().enumerate().filter(|(i,_)| s.get(*i).copied().unwrap_or(false)).map(|(_,it)| it.path.clone()).collect() }; if chosen.is_empty() { toast(&c, "请先勾选要清理的项目"); return; } if !ask_password(&c, "执行系统清理") { return; } let bytes_total: u64 = { let s = sel.borrow(); items.iter().enumerate().filter(|(i,_)| s.get(*i).copied().unwrap_or(false)).map(|(_,it)| it.size).sum() }; if !ask_confirm(&c.window, "二次确认", &format!("确定要清理选中的 {} 个项目吗？预计释放 {}。\n\n此操作不可恢复，但只清理缓存/回收站，不会触碰系统目录。", chosen.len(), human_size(bytes_total))) { return; } let dry = execute_cleanup(&chosen, true).unwrap_or(0); match execute_cleanup(&chosen, false) { Ok(bytes) => { add_log(&c, &format!("系统清理完成：{} 项，释放 {}（预演预计 {}）", chosen.len(), human_size(bytes), human_size(dry))); toast(&c, &format!("清理完成，释放 {}", human_size(bytes))); rebuild(&c); }, Err(e) => toast(&c, &format!("清理失败：{}", e)) } }); }
    acts.append(&preview); acts.append(&go); acts.append(&cls_label("回收站默认不勾选；执行前会再次确认。", "note")); v.append(&acts);
    let sw = ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>); sw.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic); sw.set_vexpand(true); sw.add(&v);
    let wrap = GBox::new(Orientation::Vertical, 0); wrap.append(&sw); wrap
}

// ---------- 安全分析 / 硬件检测 ----------
fn build_hardware(ctx: &Rc<Ctx>) -> GBox {
    let v = GBox::new(Orientation::Vertical, 10);
    let rf = button("刷新", "btn-outline small"); { let c = ctx.clone(); rf.connect_clicked(move |_| { rebuild(&c); toast(&c, "硬件信息已刷新"); }); }
    v.append(&page_header("读取 /proc 与 /sys 真实数据；温度/GPU 读不到时如实说明，不输出伪造值", Some(rf.upcast())));
    let c = card(); let h = lbl("硬件概览"); add_cls(&h, "card-title"); c.append(&h);
    let g = Grid::new(); g.set_row_spacing(8); g.set_column_spacing(12);
    for (i, (k, val)) in hardware_rows().iter().enumerate() { kv_row(&g, i as i32, k, val); }
    c.append(&g); v.append(&c);
    let c2 = card(); let h2 = lbl("内置工具说明"); add_cls(&h2, "card-title"); c2.append(&h2);
    c2.append(&cls_label("· 硬件与系统分析：CPU / 内存 / 磁盘 / 温度 / GPU / 内核 / 主机名。\n· 垃圾清理：缓存与回收站预演清理，带系统目录护栏。\n· 病毒查杀：特征库 + PE/脚本启发式 + 启动项持久化 + 可选云查杀（仅 SHA-256）。\n· 漏洞修复与防御体检：ASLR、防火墙、kptr_restrict、dmesg_restrict、perf_event_paranoid、AppArmor、主目录权限、Secure Boot。\n· 严格模式：设置管理密码后，清理、隔离、信任与恢复等操作逐项验证密码。", "row-sub"));
    v.append(&c2);
    v
}

// ---------- 漏洞修复 / 防御体检 ----------
fn build_defense(ctx: &Rc<Ctx>) -> GBox {
    let v = GBox::new(Orientation::Vertical, 10);
    v.append(&page_header("读取 Linux 本机真实安全基线；仅提供检测与命令提示，不伪造自动修复系统漏洞", None));
    let c = card(); let h = lbl("系统安全基线体检"); add_cls(&h, "card-title"); c.append(&h);
    let g = Grid::new(); g.set_row_spacing(8); g.set_column_spacing(12);
    for (i, (k, status, detail)) in defense_audit().iter().enumerate() {
        let mark = if status == "ok" { "✓" } else if status == "warn" { "!" } else { "·" };
        kv_row(&g, i as i32, k, &format!("{} {}", mark, detail));
    }
    c.append(&g); v.append(&c);
    let note = lbl("✓ 正常 / ! 建议加固 / · 未检测到对应组件。修复系统内核参数通常需要管理员权限，本软件只做真实检测。"); add_cls(&note, "note"); note.set_line_wrap(true); v.append(&note);
    let act = button("启动项 / 持久化查杀", "btn-orange"); { let c = ctx.clone(); act.connect_clicked(move |_| start_scan(&c, ScanMode::Startup)); }
    act.set_halign(Align::Start); v.append(&act); v
}

// ---------- 启动项管理 ----------
fn build_startup(ctx: &Rc<Ctx>) -> GBox {
    let v = GBox::new(Orientation::Vertical, 10);
    v.append(&page_header("管理 /etc/xdg/autostart 与 ~/.config/autostart 中的 XDG 启动项（用户态开关）", None));
    let entries = startup_entries();
    if entries.is_empty() { v.append(&cls_label("未发现 XDG 启动项（/etc/xdg/autostart 与 ~/.config/autostart）。", "empty")); }
    let list = GBox::new(Orientation::Vertical, 8);
    for (name, src, target, hidden) in entries {
        let row = GBox::new(Orientation::Horizontal, 12); add_cls(&row, "row-card");
        let im = icon_img("autoruns", 24); row.append(&im);
        let info = GBox::new(Orientation::Vertical, 2); info.set_hexpand(true);
        let t = lbl(&name); add_cls(&t, "row-title"); let s = lbl(&format!("{}  ·  {}", src, if hidden { "已禁用" } else { "已启用" })); add_cls(&s, "row-sub"); s.set_ellipsize(gtk::pango::EllipsizeMode::Middle); s.set_max_width_chars(44);
        info.append(&t); info.append(&s); row.append(&info);
        let c = ctx.clone(); let src2 = PathBuf::from(&src); let target2 = PathBuf::from(&target); let name2 = name.clone();
        let sw = switch_w(!hidden, move |state| {
            if !ask_password(&c, "切换启动项") { return false; }
            set_startup_hidden(&src2, &target2, !state);
            add_log(&c, &format!("启动项「{}」已{}", name2, if state { "启用" } else { "禁用" }));
            let c2 = c.clone(); let nm = name2.clone();
            glib::timeout_add_local_once(Duration::from_millis(30), move || { rebuild(&c2); toast(&c2, &format!("启动项「{}」已{}", nm, if state { "启用" } else { "禁用" })); });
            true
        });
        row.append(&sw); list.append(&row);
    }
    v.append(&list);
    let sw = ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>); sw.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic); sw.set_vexpand(true); sw.add(&v);
    let wrap = GBox::new(Orientation::Vertical, 0); wrap.append(&sw); wrap
}

// ---------- 隔离区 / 信任区 / 日志 ----------
fn build_quarantine(ctx: &Rc<Ctx>) -> GBox {
    let v = GBox::new(Orientation::Vertical, 10);
    let qitems = ctx.store.borrow().quarantine.clone();
    v.append(&page_header(&format!("隔离区共 {} 项 · 隔离文件保存在 {}（恢复 / 永久删除均受严格模式保护）", qitems.len(), q_dir().to_string_lossy()), None));
    if qitems.is_empty() { v.append(&cls_label("隔离区为空。", "empty")); }
    let list = GBox::new(Orientation::Vertical, 8);
    for q in qitems.iter().rev() {
        let row = GBox::new(Orientation::Horizontal, 10); add_cls(&row, "row-card");
        let im = icon_img("quaran", 24); row.append(&im);
        let info = GBox::new(Orientation::Vertical, 2); info.set_hexpand(true);
        let t = lbl(&q.orig); add_cls(&t, "row-title"); t.set_ellipsize(gtk::pango::EllipsizeMode::Middle); t.set_max_width_chars(44);
        let s = lbl(&format!("{} · {}", ts_str(q.time), q.name)); add_cls(&s, "row-sub");
        info.append(&t); info.append(&s); row.append(&info);
        let rb = button("恢复", "btn-outline small"); { let c = ctx.clone(); let item = q.clone(); rb.connect_clicked(move |_| restore_q(&c, &item)); }
        let db = button("永久删除", "btn-outline small"); { let c = ctx.clone(); let item = q.clone(); db.connect_clicked(move |_| delete_q(&c, &item)); }
        row.append(&rb); row.append(&db); list.append(&row);
    }
    v.append(&list);
    v
}
fn build_trust(ctx: &Rc<Ctx>) -> GBox {
    let v = GBox::new(Orientation::Vertical, 10);
    let trusted = ctx.store.borrow().trusted.clone();
    v.append(&page_header(&format!("信任区共 {} 项 · 扫描时跳过；禁止把整盘加入白名单", trusted.len()), None));
    if trusted.is_empty() { v.append(&cls_label("暂无信任项。扫描结果中可点击「信任」跳过后续查杀；禁止把整盘加入白名单。", "empty")); }
    let list = GBox::new(Orientation::Vertical, 8);
    for p in trusted.iter().rev() {
        let row = GBox::new(Orientation::Horizontal, 10); add_cls(&row, "row-card");
        let im = icon_img("trust", 24); row.append(&im);
        let t = lbl(p); add_cls(&t, "row-title"); t.set_hexpand(true); t.set_ellipsize(gtk::pango::EllipsizeMode::Middle); t.set_max_width_chars(44);
        let rb = button("移除", "btn-outline small"); { let c = ctx.clone(); let path = p.clone(); rb.connect_clicked(move |_| { c.store.borrow_mut().trusted.retain(|x| x != &path); { let s = c.store.borrow(); save_store(&s); } add_log(&c, &format!("已移出信任区：{}", path)); rebuild(&c); toast(&c, "已移出信任区"); }); }
        row.append(&t); row.append(&rb); list.append(&row);
    }
    v.append(&list); v
}
fn build_logs(ctx: &Rc<Ctx>) -> GBox {
    let v = GBox::new(Orientation::Vertical, 10);
    let clear = button("清空日志", "btn-outline small"); { let c = ctx.clone(); clear.connect_clicked(move |_| { c.store.borrow_mut().logs.clear(); { let s = c.store.borrow(); save_store(&s); } rebuild(&c); toast(&c, "日志已清空"); }); }
    v.append(&page_header("查杀、清理、隔离、粉碎、防护开关等操作记录（仅保存在本机）", Some(clear.upcast())));
    let c = card();
    let logs = ctx.store.borrow().logs.clone();
    if logs.is_empty() { c.append(&cls_label("暂无日志。", "empty")); }
    for l in logs.iter().rev().take(200) { let ll = lbl(l); add_cls(&ll, "row-sub"); ll.set_line_wrap(true); ll.set_selectable(true); c.append(&ll); }
    let sw = ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>); sw.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic); sw.set_vexpand(true); sw.add(&c); v.append(&sw);
    v
}

// ---------- 流量监控 / HOSTS ----------
fn build_network(ctx: &Rc<Ctx>) -> GBox {
    let v = GBox::new(Orientation::Vertical, 10);
    let rf = button("刷新", "btn-outline small"); { let c = ctx.clone(); rf.connect_clicked(move |_| { rebuild(&c); toast(&c, "流量信息已刷新"); }); }
    v.append(&page_header("读取 /proc/net/dev 的真实网卡收发计数（自开机累计）", Some(rf.upcast())));
    let c = card(); let h = lbl("网卡流量"); add_cls(&h, "card-title"); c.append(&h);
    let txt = fs::read_to_string("/proc/net/dev").unwrap_or_default();
    for l in txt.lines().skip(2) {
        if let Some((name, rest)) = l.split_once(':') {
            let p: Vec<&str> = rest.split_whitespace().collect();
            if p.len() >= 9 { let rx = p[0].parse::<u64>().unwrap_or(0); let tx = p[8].parse::<u64>().unwrap_or(0); let row = lbl(&format!("{}    接收 {}    发送 {}", name.trim(), human_size(rx), human_size(tx))); add_cls(&row, "row-sub"); c.append(&row); }
        }
    }
    v.append(&c);
    let note = lbl("说明：仅展示真实累计流量；不提供内核级限速/拦截，不伪造控制效果。"); add_cls(&note, "note"); v.append(&note); v
}
fn build_hosts(ctx: &Rc<Ctx>) -> GBox {
    let v = GBox::new(Orientation::Vertical, 10);
    v.append(&page_header("读取 /etc/hosts 的真实内容；编辑需要管理员权限，未伪造“已修改”", None));
    let c = card(); let h = lbl("/etc/hosts"); add_cls(&h, "card-title"); c.append(&h);
    let content = fs::read_to_string("/etc/hosts").unwrap_or_else(|e| format!("无法读取 /etc/hosts：{}", e));
    let l = lbl(&content); add_cls(&l, "row-sub"); l.set_selectable(true); c.append(&l);
    let note = lbl("请使用系统命令 `sudo nano /etc/hosts` 或 `sudo tee -a /etc/hosts` 修改；本软件不直接提权写入系统文件。"); add_cls(&note, "note"); note.set_line_wrap(true); c.append(&note);
    v.append(&c); v
}

// ---------- 安全设置 ----------
fn build_settings(ctx: &Rc<Ctx>) -> GBox {
    let v = GBox::new(Orientation::Vertical, 10);
    v.append(&page_header("严格模式 / 管理密码 / 云查杀 Key · 关于与数据位置", None));
    let st = ctx.store.borrow().settings.clone();
    let c1 = card(); let h1 = lbl("安全与隐私设置"); add_cls(&h1, "card-title"); c1.append(&h1);
    let row = GBox::new(Orientation::Horizontal, 10); let kl = lbl("严格模式（逐项验证管理密码）"); add_cls(&kl, "row-title"); kl.set_hexpand(true);
    let sw = { let c = ctx.clone(); switch_w(st.strict, move |state| { { let mut s = c.store.borrow_mut(); s.settings.strict = state; save_store(&s); } add_log(&c, &format!("严格模式已{}", if state { "开启" } else { "关闭" })); let c2 = c.clone(); glib::timeout_add_local_once(Duration::from_millis(30), move || { rebuild(&c2); toast(&c2, &format!("严格模式已{}", if state { "开启" } else { "关闭" })); }); true }) };
    row.append(&kl); row.append(&sw); c1.append(&row);
    let prow = GBox::new(Orientation::Horizontal, 10);
    let pb = button("设置 / 清除管理密码", "btn-outline small"); { let c = ctx.clone(); pb.connect_clicked(move |_| password_dialog(&c)); }
    let status = lbl(if st.password_hash.is_empty() { "当前：未设置密码" } else { "当前：已设置密码" }); add_cls(&status, "row-sub");
    prow.append(&pb); prow.append(&status); c1.append(&prow);
    let vrow = GBox::new(Orientation::Horizontal, 10);
    let vb = button("配置 VirusTotal API Key", "btn-outline small"); { let c = ctx.clone(); vb.connect_clicked(move |_| vt_key_dialog(&c)); }
    let vstat = lbl(if st.vt_key.trim().is_empty() { "云查杀：未配置（只发送 SHA-256）" } else { "云查杀：已配置 VirusTotal Key（只发送 SHA-256）" }); add_cls(&vstat, "row-sub");
    vrow.append(&vb); vrow.append(&vstat); c1.append(&vrow);
    v.append(&c1);
    let c2 = card(); let h2 = lbl("关于火绒安全软件 Linux 原生版"); add_cls(&h2, "card-title"); c2.append(&h2);
    let g = Grid::new(); g.set_row_spacing(8); g.set_column_spacing(12);
    let rows: Vec<(&str, String)> = vec![("软件版本", "3.0.0（Rust + GTK3 原生，无 Electron / WebView）".into()), ("参考版本", "火绒安全软件 6.0.13.5（官方界面资源、图标、布局与交互结构）".into()), ("配置目录", cfg_dir().to_string_lossy().to_string()), ("隔离区", q_dir().to_string_lossy().to_string()), ("常驻内存", "约 40–55 MB（GTK3 原生）".into()), ("说明", "Linux 版不加载 Windows 内核驱动；查杀、清理、隔离、粉碎、启动项管理、硬件分析均为真实执行；不包含任何系统关机/重启/睡眠/锁屏动作。".into())];
    for (i, (k, val)) in rows.iter().enumerate() { kv_row(&g, i as i32, k, val); }
    c2.append(&g); v.append(&c2);
    let sw = ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>); sw.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic); sw.set_vexpand(true); sw.add(&v);
    let wrap = GBox::new(Orientation::Vertical, 0); wrap.append(&sw); wrap
}

fn main() {
    gtk::init().expect("GTK init failed");
    let (tx, rx) = std::sync::mpsc::channel::<ScanMsg>();
    let mut store0 = load_store();
    if store0.first_run == 0 { store0.first_run = now(); save_store(&store0); }
    let store = Rc::new(RefCell::new(store0));
    let page = Rc::new(RefCell::new("home".to_string()));
    let findings = Rc::new(RefCell::new(Vec::<Finding>::new()));
    let warnings = Rc::new(RefCell::new(Vec::<WarningItem>::new()));
    let scanning = Rc::new(Cell::new(false));

    let win = gtk::Window::new(gtk::WindowType::Toplevel);
    win.set_title("火绒安全软件");
    win.set_default_size(916, 616); win.set_size_request(916, 616);
    win.set_decorated(false);
    if let Some(pb) = gtk::gdk_pixbuf::Pixbuf::from_file(asset_dir().join("logo32.png")).ok().and_then(|p| p.scale_simple(256, 256, gtk::gdk_pixbuf::InterpType::Bilinear)) { win.set_icon(Some(&pb)); }
    let provider = CssProvider::new(); provider.load_from_data(CSS.as_bytes());
    if let Some(screen) = gdk::Screen::default() { let _ = gtk::StyleContext::add_provider_for_screen(&screen, &provider, STYLE_PROVIDER_PRIORITY_APPLICATION); }

    let root = GBox::new(Orientation::Horizontal, 0); add_cls(&root, "root");

    // 官方 80px 纯图标侧栏
    let side = GBox::new(Orientation::Vertical, 0); add_cls(&side, "sidebar"); side.set_size_request(80, -1);
    let logo_wrap = GBox::new(Orientation::Vertical, 0); logo_wrap.set_halign(Align::Center); logo_wrap.set_margin_top(20);
    let logo = icon_img("logo32", 32); logo_wrap.append(&logo); side.append(&logo_wrap);
    let div = gtk::Separator::new(Orientation::Horizontal); div.set_size_request(24, 1); div.set_halign(Align::Center); div.set_margin_top(18); add_cls(&div, "side-div"); side.append(&div);
    let nav_top = GBox::new(Orientation::Vertical, 10); nav_top.set_halign(Align::Center); nav_top.set_margin_top(12);
    let nav_rc: Rc<RefCell<Vec<(String, Button)>>> = Rc::new(RefCell::new(Vec::new()));
    for (key, _name) in [("home", "首页"), ("protect", "防护中心"), ("kids", "访问控制"), ("tools", "安全工具"), ("quarantine", "隔离区")] {
        let b = Button::new(); b.set_relief(gtk::ReliefStyle::None); add_cls(&b, "side-btn"); b.set_size_request(56, 56);
        let img = set_nav_icon(key, false);
        if key == "quarantine" {
            let ov = Overlay::new(); ov.add(&img);
            let badge = Label::new(Some("新")); add_cls(&badge, "nav-badge"); badge.set_halign(Align::End); badge.set_valign(Align::Start);
            ov.add_overlay(&badge); b.set_child(Some(&ov));
        } else { b.set_child(Some(&img)); }
        let k = key.to_string();
        nav_top.append(&b);
        nav_rc.borrow_mut().push((k, b));
    }
    side.append(&nav_top);
    let spacer = GBox::new(Orientation::Vertical, 0); spacer.set_vexpand(true); side.append(&spacer);
    let set_b = Button::new(); set_b.set_relief(gtk::ReliefStyle::None); add_cls(&set_b, "side-btn"); set_b.set_size_request(56, 56); set_b.set_tooltip_text(Some("安全设置")); set_b.set_halign(Align::Center); set_b.set_margin_bottom(18);
    set_b.set_child(Some(&set_nav_icon("settings", false)));
    nav_rc.borrow_mut().push(("settings".into(), set_b.clone()));
    side.append(&set_b);

    // 右侧主区域
    let main_col = GBox::new(Orientation::Vertical, 0); main_col.set_hexpand(true); main_col.set_vexpand(true);
    let topbar = GBox::new(Orientation::Horizontal, 2); add_cls(&topbar, "topbar"); topbar.set_size_request(-1, 56);
    let title_label = lbl(""); add_cls(&title_label, "top-title"); title_label.set_hexpand(true); title_label.set_margin_start(28);
    topbar.append(&title_label);
    let menu_b = button("☰", "win-btn"); menu_b.set_tooltip_text(Some("安全设置")); menu_b.set_valign(Align::Center); menu_b.set_size_request(30, 26);
    let min_b = Button::new(); min_b.set_relief(gtk::ReliefStyle::None); add_cls(&min_b, "win-btn"); min_b.set_child(Some(&icon_img("btn_min_normal", 20))); min_b.set_tooltip_text(Some("最小化"));
    let close_b = Button::new(); close_b.set_relief(gtk::ReliefStyle::None); add_cls(&close_b, "win-btn"); close_b.set_child(Some(&icon_img("btn_close_normal", 20))); close_b.set_tooltip_text(Some("关闭"));
    { let w = win.clone(); min_b.connect_clicked(move |_| w.iconify()); }
    { let w = win.clone(); close_b.connect_clicked(move |_| w.close()); }
    topbar.append(&menu_b); topbar.append(&min_b); topbar.append(&close_b);
    main_col.append(&topbar);
    let page_box = GBox::new(Orientation::Vertical, 0); page_box.set_margin_start(28); page_box.set_margin_end(12); page_box.set_margin_top(4); page_box.set_margin_bottom(10); page_box.set_hexpand(true); page_box.set_vexpand(true);
    main_col.append(&page_box);
    root.append(&side); root.append(&main_col);

    let overlay = Overlay::new(); overlay.add(&root);
    let toast_box = GBox::new(Orientation::Horizontal, 0); add_cls(&toast_box, "toast"); toast_box.set_no_show_all(true); toast_box.set_halign(Align::Center); toast_box.set_valign(Align::End); toast_box.set_margin_bottom(22); toast_box.set_visible(false);
    let toast_label = lbl(""); toast_label.set_xalign(0.5); toast_box.append(&toast_label); overlay.add_overlay(&toast_box);
    win.add(&overlay);

    let ctx = Rc::new(Ctx {
        window: win.clone(), page_box, nav: nav_rc.clone(), page, store, findings, warnings, scanning,
        prog: Rc::new(RefCell::new((0.0, String::new()))), scan_ui: Rc::new(RefCell::new(None)), tx: tx.clone(),
        clean_sel: Rc::new(RefCell::new(Vec::new())), protect_tab: Rc::new(Cell::new(0)), title_label,
        toast: toast_box, toast_label, toast_seq: Rc::new(Cell::new(0)),
    });
    { for (k, b) in nav_rc.borrow().iter() { let key = k.clone(); let c = ctx.clone(); b.connect_clicked(move |_| set_page(&c, &key)); } }
    { let c = ctx.clone(); menu_b.connect_clicked(move |_| set_page(&c, "settings")); }

    let ctx_rx = ctx.clone();
    let rx = Rc::new(RefCell::new(rx)); let rx_poll = rx.clone();
    glib::timeout_add_local(Duration::from_millis(120), move || {
        loop {
            let msg = match rx_poll.borrow().try_recv() { Ok(m) => m, Err(_) => break };
            match msg {
                ScanMsg::Progress(n, path) => {
                    let frac = 1.0 - 1.0 / (1.0 + n as f64 / 220.0);
                    if let Some((pb, lb)) = ctx_rx.scan_ui.borrow().as_ref() { pb.set_fraction(frac.clamp(0.02, 0.97)); lb.set_text(&format!("已扫描 {} 个文件 · {}", n, path)); }
                }
                ScanMsg::Notice(s) => { add_log(&ctx_rx, &s); toast(&ctx_rx, &s); }
                ScanMsg::Done(fs, ws) => {
                    ctx_rx.scanning.set(false);
                    let cnt = fs.len(); let wn = ws.len();
                    *ctx_rx.findings.borrow_mut() = fs; *ctx_rx.warnings.borrow_mut() = ws;
                    *ctx_rx.prog.borrow_mut() = (1.0, format!("扫描完成，发现 {} 项风险，{} 条可疑启动项", cnt, wn));
                    *ctx_rx.scan_ui.borrow_mut() = None;
                    add_log(&ctx_rx, &format!("扫描完成，发现 {} 项风险，{} 条可疑启动项", cnt, wn));
                    rebuild(&ctx_rx);
                    toast(&ctx_rx, if cnt == 0 && wn == 0 { "扫描完成，未发现风险" } else { "扫描完成，发现风险或可疑启动项" });
                }
            }
        }
        glib::ControlFlow::Continue
    });

    set_page(&ctx, "home");
    win.show_all();
    gtk::main();
}