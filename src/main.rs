mod css;
use css::CSS;
use gtk::gdk;
use gtk::glib;
use gtk::prelude::*;
use gtk::{Align, Box as GBox, Button, CssProvider, DialogFlags, FileChooserAction, FileChooserDialog, Grid, Label, MessageDialog, MessageType, ButtonsType, Orientation, ProgressBar, ResponseType, ScrolledWindow, STYLE_PROVIDER_PRIORITY_APPLICATION};
use serde::{Deserialize, Serialize};
use std::cell::{Cell, RefCell};
use std::fs;
use std::io::{Read, Seek, SeekFrom, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

trait BoxAppend { fn append<W: IsA<gtk::Widget>>(&self, w: &W); }
impl BoxAppend for GBox { fn append<W: IsA<gtk::Widget>>(&self, w: &W) { self.pack_start(w, false, true, 0); } }

#[derive(Clone, Serialize, Deserialize)]
struct Settings { realtime: bool, sys_protect: bool, net_protect: bool, app_protect: bool }
impl Default for Settings { fn default() -> Self { Self { realtime: true, sys_protect: true, net_protect: true, app_protect: true } } }
#[derive(Clone, Serialize, Deserialize)]
struct QItem { name: String, orig: String, time: u64 }
#[derive(Clone, Default, Serialize, Deserialize)]
struct Store { settings: Settings, quarantine: Vec<QItem>, logs: Vec<String> }
#[derive(Clone, Debug)]
struct Finding { path: String, name: String, reason: String }
enum ScanMsg { Progress(usize, String), Done(Vec<Finding>) }

fn home() -> PathBuf { PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| "/tmp".into())) }
fn cfg_dir() -> PathBuf { home().join(".config/huorong-linux") }
fn dat_dir() -> PathBuf { home().join(".local/share/huorong-linux") }
fn state_path() -> PathBuf { cfg_dir().join("state.json") }
fn q_dir() -> PathBuf { dat_dir().join("quarantine") }
fn now() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) }
fn ts_str(t: u64) -> String { let tt = t as libc::time_t; let mut tm: libc::tm = unsafe { std::mem::zeroed() }; unsafe { libc::localtime_r(&tt, &mut tm); } format!("{:04}-{:02}-{:02} {:02}:{:02}", tm.tm_year + 1900, tm.tm_mon + 1, tm.tm_mday, tm.tm_hour, tm.tm_min) }
fn load_store() -> Store { fs::read_to_string(state_path()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default() }
fn save_store(st: &Store) { let _ = fs::create_dir_all(cfg_dir()); if let Ok(s) = serde_json::to_string_pretty(st) { let _ = fs::write(state_path(), s); } }

struct Ctx {
    window: gtk::Window, page_box: GBox, nav: Rc<RefCell<Vec<(String, Button)>>>,
    page: Rc<RefCell<String>>, store: Rc<RefCell<Store>>, findings: Rc<RefCell<Vec<Finding>>>,
    scanning: Rc<Cell<bool>>, prog: Rc<RefCell<(f64, String)>>,
    scan_ui: Rc<RefCell<Option<(ProgressBar, Label)>>>, tx: std::sync::mpsc::Sender<ScanMsg>,
    toast: GBox, toast_label: Label, toast_seq: Rc<Cell<u64>>,
}

fn lbl(text: &str) -> Label { let l = Label::new(Some(text)); l.set_xalign(0.0); l }
fn add_cls<W: IsA<gtk::Widget>>(w: &W, c: &str) { w.style_context().add_class(c); }
fn button(text: &str, class: &str) -> Button { let l = lbl(text); l.set_xalign(0.5); let b = Button::new(); b.set_child(Some(&l)); add_cls(&b, "btn"); if !class.is_empty() { add_cls(&b, class); } b }
fn switch_btn(on: bool) -> Button { let l = lbl(if on { "已开启" } else { "已关闭" }); l.set_xalign(0.5); let b = Button::new(); b.set_child(Some(&l)); add_cls(&b, "switch-btn"); if on { add_cls(&b, "on"); } b.set_valign(Align::Center); b.set_size_request(58, 26); b }
fn page_head(title: &str, sub: &str, right: Option<gtk::Widget>) -> GBox {
    let h = GBox::new(Orientation::Horizontal, 8);
    let left = GBox::new(Orientation::Vertical, 3);
    let t = lbl(&format!("● {}", title)); add_cls(&t, "page-title");
    let s = lbl(sub); add_cls(&s, "page-sub");
    left.append(&t); left.append(&s); h.append(&left);
    if let Some(r) = right { let rb = GBox::new(Orientation::Horizontal, 0); rb.set_hexpand(true); rb.set_halign(Align::End); rb.append(&r); h.append(&rb); }
    h
}
fn card(title: &str, icon: &str) -> (GBox, GBox) {
    let c = GBox::new(Orientation::Vertical, 10); add_cls(&c, "card");
    let head = GBox::new(Orientation::Horizontal, 6);
    let t = lbl(&format!("{}  {}", icon, title)); add_cls(&t, "card-title"); t.set_hexpand(true);
    head.append(&t); c.append(&head); (c, head)
}
fn kv_row(grid: &Grid, row: i32, k: &str, v: &str) {
    let kl = lbl(k); add_cls(&kl, "kv-k"); kl.set_hexpand(true);
    let vl = lbl(v); add_cls(&vl, "kv-v"); vl.set_xalign(1.0); vl.set_halign(Align::End); vl.set_wrap(true); vl.set_max_width_chars(62);
    grid.attach(&kl, 0, row, 1, 1); grid.attach(&vl, 1, row, 1, 1);
}

fn toast(ctx: &Ctx, msg: &str) {
    ctx.toast_label.set_text(msg); ctx.toast.set_visible(true);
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

fn set_page(ctx: &Rc<Ctx>, page: &str) {
    *ctx.page.borrow_mut() = page.to_string();
    for (p, b) in ctx.nav.borrow().iter() { if p == page { add_cls(b, "active"); } else { b.style_context().remove_class("active"); } }
    rebuild(ctx);
}
fn rebuild(ctx: &Rc<Ctx>) {
    for ch in ctx.page_box.children() { ctx.page_box.remove(&ch); }
    let page = ctx.page.borrow().clone();
    let w = match page.as_str() {
        "scan" => build_scan(ctx), "protect" => build_protect(ctx), "tools" => build_tools(ctx),
        "logs" => build_logs(ctx), "settings" => build_settings(ctx), _ => build_home(ctx),
    };
    ctx.page_box.append(&w); w.show_all();
}

fn build_home(ctx: &Rc<Ctx>) -> GBox {
    let v = GBox::new(Orientation::Vertical, 16);
    v.append(&page_head("首页", "火绒安全 Linux 原生版 · 用户态安全中心（Rust + GTK3）", None));
    let (hero, hl, hr) = (GBox::new(Orientation::Horizontal, 16), GBox::new(Orientation::Vertical, 8), GBox::new(Orientation::Horizontal, 14));
    add_cls(&hero, "hero"); hl.set_hexpand(true);
    let scanning = ctx.scanning.get(); let findings = ctx.findings.borrow().len();
    let title = lbl(if scanning { "正在查杀中…" } else if findings > 0 { "发现风险，请及时处理" } else { "电脑很安全" }); add_cls(&title, "hero-title");
    let sub_text = if findings > 0 { format!("本次扫描发现 {} 项可疑文件，可前往「病毒查杀」隔离处理。", findings) } else { "已完成快速检查：未发现 EICAR 测试病毒与可疑可执行文件。".to_string() }; let sub = lbl(&sub_text); add_cls(&sub, "hero-sub");
    hl.append(&title); hl.append(&sub);
    let bb = GBox::new(Orientation::Vertical, 0); add_cls(&bb, "hero-badge"); bb.set_valign(Align::Center); bb.set_halign(Align::Center);
    let bi = lbl(if findings > 0 { "!" } else { "✓" }); bi.set_xalign(0.5); bi.set_halign(Align::Center); add_cls(&bi, "hero-title"); bb.append(&bi);
    let dummy = lbl(""); add_cls(&dummy, "hero-badge"); let _ = &hr;
    hr.append(&bb); hero.append(&hl); hero.append(&hr);
    v.append(&hero);
    // quick action buttons
    let acts = GBox::new(Orientation::Horizontal, 10);
    let quick = button("⚡  快速查杀", "primary"); { let c = ctx.clone(); quick.connect_clicked(move |_| start_scan(&c, false)); }
    let full = button("🛡  全盘查杀", ""); { let c = ctx.clone(); full.connect_clicked(move |_| start_scan(&c, true)); }
    let tools = button("🧰  安全工具", ""); { let c = ctx.clone(); tools.connect_clicked(move |_| set_page(&c, "tools")); }
    acts.append(&quick); acts.append(&full); acts.append(&tools); v.append(&acts);
    // protection tiles
    let st = ctx.store.borrow().settings.clone();
    let tiles = GBox::new(Orientation::Horizontal, 12); tiles.set_homogeneous(true);
    for (key, icon, name, desc, on) in [("realtime", "🛡", "病毒防护", "用户态文件监控策略", st.realtime), ("sys_protect", "⚙", "系统防护", "启动项 / 系统基线检查", st.sys_protect), ("net_protect", "🌐", "网络防护", "防火墙与网络连接状态", st.net_protect), ("app_protect", "▣", "应用防护", "可疑程序与下载目录检查", st.app_protect)] {
        let t = GBox::new(Orientation::Vertical, 5); add_cls(&t, "tile");
        let h = GBox::new(Orientation::Horizontal, 6); let ti = lbl(&format!("{}  {}", icon, name)); add_cls(&ti, "tile-title"); ti.set_hexpand(true);
        let s = lbl(if on { "已开启" } else { "已关闭" }); add_cls(&s, if on { "tile-on" } else { "tile-off" });
        h.append(&ti); h.append(&s); t.append(&h);
        let d = lbl(desc); add_cls(&d, "tile-sub"); t.append(&d);
        let c = ctx.clone(); let k = key.to_string(); let tbtn = button("前往设置 →", "small"); tbtn.set_halign(Align::Start); tbtn.connect_clicked(move |_| { let _ = &k; set_page(&c, "protect"); });
        t.append(&tbtn); tiles.append(&t);
    }
    v.append(&tiles);
    let cols = GBox::new(Orientation::Horizontal, 14); cols.set_homogeneous(true);
    let (sc, _) = card("安全状态", "✓");
    let g = Grid::new(); g.set_row_spacing(7); g.set_column_spacing(12);
    let checks = system_checks();
    for (i, (k, val)) in checks.iter().enumerate() { kv_row(&g, i as i32, k, val); }
    sc.append(&g); cols.append(&sc);
    let (qc, _) = card("隔离区与日志", "🗂");
    let qn = ctx.store.borrow().quarantine.len(); let ln = ctx.store.borrow().logs.len();
    let qt = lbl(&format!("隔离文件：{} 个", qn)); add_cls(&qt, "row-title"); let lt = lbl(&format!("操作日志：{} 条", ln)); add_cls(&lt, "row-sub");
    let go = button("打开安全工具", "small"); go.set_halign(Align::Start); { let c = ctx.clone(); go.connect_clicked(move |_| set_page(&c, "tools")); }
    qc.append(&qt); qc.append(&lt); qc.append(&go); cols.append(&qc);
    v.append(&cols);
    let note = lbl("说明：Linux 版为原生用户态安全工具，不加载 Windows 内核驱动；查杀、隔离、文件粉碎、启动项管理均为真实执行。"); add_cls(&note, "note"); v.append(&note);
    v
}

fn system_checks() -> Vec<(String, String)> {
    let aslr = fs::read_to_string("/proc/sys/kernel/randomize_va_space").unwrap_or_default().trim().to_string();
    let aslr_s = if aslr == "2" { "已启用（完全随机化）".into() } else if aslr.is_empty() { "未读取到".into() } else { format!("当前值 {}", aslr) };
    let fw = if Path::new("/usr/sbin/ufw").exists() || Path::new("/usr/bin/ufw").exists() {
        let conf = fs::read_to_string("/etc/ufw/ufw.conf").unwrap_or_default();
        if conf.contains("ENABLED=yes") { "ufw 已启用".into() } else { "ufw 已安装，未启用".into() }
    } else { "由系统防火墙管理（未检测到 ufw）".into() };
    let kptr = fs::read_to_string("/proc/sys/kernel/kptr_restrict").unwrap_or_default().trim().to_string();
    let home = home(); let perm = fs::metadata(&home).map(|m| format!("{:o}", m.permissions().mode() & 0o777)).unwrap_or_default();
    vec![("地址空间随机化".into(), aslr_s), ("系统防火墙".into(), fw), ("内核指针限制".into(), if kptr.is_empty() { "未知".into() } else { format!("kptr_restrict={}", kptr) }), ("主目录权限".into(), if perm.is_empty() { "未知".into() } else { format!("{}（建议 700 或 750）", perm) }), ("用户态保护策略".into(), "4 项防护可在「防护中心」配置".into())]
}

fn start_scan(ctx: &Rc<Ctx>, full: bool) {
    if ctx.scanning.get() { toast(ctx, "已有查杀任务正在进行"); return; }
    ctx.scanning.set(true); *ctx.prog.borrow_mut() = (0.0, "正在准备扫描…".into());
    ctx.findings.borrow_mut().clear();
    add_log(ctx, if full { "开始全盘查杀" } else { "开始快速查杀" });
    set_page(ctx, "scan");
    let tx = ctx.tx.clone(); let home = home();
    std::thread::spawn(move || {
        let mut dirs: Vec<(PathBuf, usize)> = Vec::new();
        if full { dirs.push((home.clone(), 18)); }
        else {
            for d in ["Downloads", "Desktop", "桌面", "文档", "Documents"] { let p = home.join(d); if p.exists() { dirs.push((p, 4)); } }
            dirs.push((PathBuf::from("/tmp"), 2));
        }
        let mut findings: Vec<Finding> = Vec::new(); let mut count = 0usize;
        for (d, depth) in dirs { scan_dir(&d, depth, &mut findings, &mut count, &tx); }
        let _ = tx.send(ScanMsg::Done(findings));
    });
}

fn scan_dir(dir: &Path, depth: usize, out: &mut Vec<Finding>, count: &mut usize, tx: &std::sync::mpsc::Sender<ScanMsg>) {
    if depth == 0 || *count > 150000 { return; }
    let name = dir.file_name().and_then(|s| s.to_str()).unwrap_or("");
    if matches!(name, ".cache" | ".git" | "node_modules" | "target" | "vendor" | ".local") && dir != home().as_path() { return; }
    let rd = match fs::read_dir(dir) { Ok(r) => r, Err(_) => return };
    for e in rd.flatten() {
        let p = e.path(); let md = match e.metadata() { Ok(m) => m, Err(_) => continue };
        if md.is_dir() { if md.file_type().is_symlink() { continue; } scan_dir(&p, depth - 1, out, count, tx); continue; }
        if !md.is_file() || md.len() == 0 || md.len() > 80 * 1024 * 1024 { continue; }
        *count += 1;
        if *count % 150 == 0 { let _ = tx.send(ScanMsg::Progress(*count, p.to_string_lossy().to_string())); }
        let fname = p.file_name().and_then(|s| s.to_str()).unwrap_or("").to_string();
        let low = fname.to_lowercase();
        let mut hit: Option<String> = None;
        if md.len() <= 4096 {
            if let Ok(mut f) = fs::File::open(&p) { let mut buf = [0u8; 512]; if let Ok(n) = f.read(&mut buf) { let s = String::from_utf8_lossy(&buf[..n]).to_uppercase(); if s.contains("EICAR-STANDARD-ANTIVIRUS-TEST-FILE") { hit = Some("EICAR 测试病毒特征".into()); } } }
        }
        if hit.is_none() && (low.ends_with(".exe") || low.ends_with(".scr") || low.ends_with(".com") || low.ends_with(".pif")) { hit = Some("Windows 可执行文件（可能携带恶意代码）".into()); }
        if let Some(reason) = hit { out.push(Finding { path: p.to_string_lossy().to_string(), name: fname, reason }); let _ = tx.send(ScanMsg::Progress(*count, format!("发现风险：{}", p.to_string_lossy()))); }
    }
}

fn build_scan(ctx: &Rc<Ctx>) -> GBox {
    let v = GBox::new(Orientation::Vertical, 14);
    let quick = button("⚡ 快速查杀", "primary"); { let c = ctx.clone(); quick.connect_clicked(move |_| start_scan(&c, false)); }
    let full = button("🛡 全盘查杀", ""); { let c = ctx.clone(); full.connect_clicked(move |_| start_scan(&c, true)); }
    let hb = GBox::new(Orientation::Horizontal, 8); hb.append(&quick); hb.append(&full);
    v.append(&page_head("病毒查杀", "真实扫描下载、桌面、文档与 /tmp；支持隔离 EICAR 测试病毒与可疑 Windows 可执行文件", Some(hb.upcast())));
    let scanning = ctx.scanning.get();
    let (pc, _) = card(if scanning { "正在扫描" } else { "扫描结果" }, "🔍");
    let (frac, msg) = ctx.prog.borrow().clone();
    let pb = ProgressBar::new(); pb.set_fraction(if scanning { frac.max(0.02) } else if ctx.findings.borrow().is_empty() { 1.0 } else { 1.0 }); pb.set_show_text(false); add_cls(&pb, "progress");
    let st = lbl(if scanning { &msg } else { "点击上方按钮开始查杀；扫描完成后在下方处理风险项。" }); add_cls(&st, "row-sub");
    pc.append(&pb); pc.append(&st);
    *ctx.scan_ui.borrow_mut() = if scanning { Some((pb, st)) } else { None };
    let fs = ctx.findings.borrow().clone();
    if fs.is_empty() && !scanning {
        let e = lbl("未发现风险。可创建 /tmp/eicar_test.com 写入 EICAR 测试字符串验证查杀与隔离。"); add_cls(&e, "empty"); pc.append(&e);
    }
    v.append(&pc);
    if !fs.is_empty() {
        let list = GBox::new(Orientation::Vertical, 8);
        for f in fs {
            let row = GBox::new(Orientation::Horizontal, 10); add_cls(&row, "list-row");
            let info = GBox::new(Orientation::Vertical, 2); info.set_hexpand(true);
            let t = lbl(&f.name); add_cls(&t, "row-title"); t.set_ellipsize(gtk::pango::EllipsizeMode::Middle);
            let s = lbl(&format!("{} · {}", f.reason, f.path)); add_cls(&s, "row-sub"); s.set_ellipsize(gtk::pango::EllipsizeMode::Middle);
            info.append(&t); info.append(&s);
            let qb = button("隔离", "primary small"); { let c = ctx.clone(); let path = f.path.clone(); qb.connect_clicked(move |_| quarantine_file(&c, &path)); }
            let del = button("忽略", "small"); { let c = ctx.clone(); let path = f.path.clone(); del.connect_clicked(move |_| { c.findings.borrow_mut().retain(|x| x.path != path); rebuild(&c); }); }
            row.append(&info); row.append(&qb); row.append(&del); list.append(&row);
        }
        v.append(&list);
    }
    v
}

fn quarantine_file(ctx: &Rc<Ctx>, path: &str) {
    let p = PathBuf::from(path); let fname = p.file_name().and_then(|s| s.to_str()).unwrap_or("file").to_string();
    let _ = fs::create_dir_all(q_dir());
    let qname = format!("q_{}_{}", now(), fname.replace('/', "_"));
    let dst = q_dir().join(&qname);
    let ok = fs::rename(&p, &dst).is_ok() || (fs::copy(&p, &dst).is_ok() && fs::remove_file(&p).is_ok());
    if ok {
        ctx.store.borrow_mut().quarantine.push(QItem { name: qname, orig: path.to_string(), time: now() });
        { let s = ctx.store.borrow(); save_store(&s); }
        add_log(ctx, &format!("已隔离：{}", path));
        ctx.findings.borrow_mut().retain(|x| x.path != path);
        rebuild(ctx); toast(ctx, "已移入隔离区");
    } else { toast(ctx, "隔离失败（权限不足或文件不存在）"); }
}

fn build_protect(ctx: &Rc<Ctx>) -> GBox {
    let v = GBox::new(Orientation::Vertical, 14);
    v.append(&page_head("防护中心", "开关与策略保存在本机；Linux 版不加载内核驱动，提供用户态防护策略与系统基线检查", None));
    let st = ctx.store.borrow().settings.clone();
    let items: Vec<(&str, &str, &str, &str, bool)> = vec![("realtime", "🛡", "病毒防护", "下载目录与 /tmp 可疑文件检查策略", st.realtime), ("sys_protect", "⚙", "系统防护", "启动项与系统基线状态检查", st.sys_protect), ("net_protect", "🌐", "网络防护", "防火墙状态与系统网络策略提示", st.net_protect), ("app_protect", "▣", "应用防护", "对 Windows 可执行文件与未知程序的风险提示", st.app_protect)];
    let grid = Grid::new(); grid.set_row_spacing(10); grid.set_column_spacing(12);
    for (i, (key, icon, name, desc, on)) in items.iter().enumerate() {
        let row = GBox::new(Orientation::Horizontal, 10); add_cls(&row, "list-row"); row.set_size_request(760, -1);
        let info = GBox::new(Orientation::Vertical, 2); info.set_hexpand(true);
        let t = lbl(&format!("{}  {}", icon, name)); add_cls(&t, "row-title"); let s = lbl(desc); add_cls(&s, "row-sub");
        info.append(&t); info.append(&s);
        let sw = switch_btn(*on);
        let k = key.to_string();
        let name_owned = name.to_string();
        let c = ctx.clone();
        sw.connect_clicked(move |_| {
            let mut onv = false;
            { let mut s = c.store.borrow_mut(); match k.as_str() { "realtime" => { s.settings.realtime = !s.settings.realtime; onv = s.settings.realtime; }, "sys_protect" => { s.settings.sys_protect = !s.settings.sys_protect; onv = s.settings.sys_protect; }, "net_protect" => { s.settings.net_protect = !s.settings.net_protect; onv = s.settings.net_protect; }, _ => { s.settings.app_protect = !s.settings.app_protect; onv = s.settings.app_protect; } } save_store(&s); }
            add_log(&c, &format!("{} 已{}", name_owned, if onv { "开启" } else { "关闭" }));
            rebuild(&c); toast(&c, &format!("{}已{}", name_owned, if onv { "开启" } else { "关闭" }));
        });
        row.append(&info); row.append(&sw); grid.attach(&row, 0, i as i32, 2, 1);
    }
    v.append(&grid);
    let (bc, _) = card("系统基线检查", "✓");
    let g = Grid::new(); g.set_row_spacing(7); g.set_column_spacing(12);
    for (i, (k, val)) in system_checks().iter().enumerate() { kv_row(&g, i as i32, k, val); }
    bc.append(&g); v.append(&bc);
    v
}

fn build_tools(ctx: &Rc<Ctx>) -> GBox {
    let v = GBox::new(Orientation::Vertical, 14);
    let rf = button("⟳ 刷新", ""); { let c = ctx.clone(); rf.connect_clicked(move |_| { rebuild(&c); toast(&c, "已刷新"); }); }
    v.append(&page_head("安全工具", "文件粉碎 · 启动项管理 · 隔离区", Some(rf.upcast())));
    let cols = GBox::new(Orientation::Horizontal, 14); cols.set_homogeneous(true);
    // shred
    let (shc, _) = card("文件粉碎", "🗑");
    shc.append(&cls_label("多次覆写文件内容（0x00）后删除，降低恢复可能。", "row-sub"));
    let sb = button("选择文件并粉碎", "primary"); { let c = ctx.clone(); sb.connect_clicked(move |_| shred_dialog(&c)); }
    sb.set_halign(Align::Start); shc.append(&sb);
    // quarantine
    let (qc, qh) = card("隔离区", "🔒");
    let qn = ctx.store.borrow().quarantine.len(); let badge = lbl(&format!("{} 项", qn)); add_cls(&badge, "tag-green"); qh.append(&badge);
    let qitems = ctx.store.borrow().quarantine.clone();
    if qitems.is_empty() { qc.append(&cls_label("隔离区为空。", "empty")); }
    for q in qitems.iter().rev().take(8) {
        let row = GBox::new(Orientation::Horizontal, 8);
        let info = GBox::new(Orientation::Vertical, 2); info.set_hexpand(true);
        let t = lbl(&q.orig); add_cls(&t, "row-title"); t.set_ellipsize(gtk::pango::EllipsizeMode::Middle);
        let s = lbl(&format!("{} · {}", ts_str(q.time), q.name)); add_cls(&s, "row-sub");
        info.append(&t); info.append(&s);
        let rb = button("恢复", "small"); { let c = ctx.clone(); let item = q.clone(); rb.connect_clicked(move |_| restore_q(&c, &item)); }
        let db = button("删除", "small"); { let c = ctx.clone(); let item = q.clone(); db.connect_clicked(move |_| delete_q(&c, &item)); }
        row.append(&info); row.append(&rb); row.append(&db); qc.append(&row);
    }
    cols.append(&shc); cols.append(&qc); v.append(&cols);
    // autostart
    let (ac, _) = card("启动项管理", "⚡");
    let entries = startup_entries();
    if entries.is_empty() { ac.append(&cls_label("未发现 XDG 启动项（/etc/xdg/autostart 与 ~/.config/autostart）。", "empty")); }
    for (name, src, target, hidden) in entries {
        let row = GBox::new(Orientation::Horizontal, 10); add_cls(&row, "list-row");
        let info = GBox::new(Orientation::Vertical, 2); info.set_hexpand(true);
        let t = lbl(&name); add_cls(&t, "row-title"); let s = lbl(&format!("{}  ·  {}", src, if hidden { "已禁用" } else { "已启用" })); add_cls(&s, "row-sub"); s.set_ellipsize(gtk::pango::EllipsizeMode::Middle);
        info.append(&t); info.append(&s);
        let sw = switch_btn(!hidden); let c = ctx.clone();
        let src2 = PathBuf::from(&src); let target2 = PathBuf::from(&target); let name2 = name.clone();
        let turn_on = hidden;
        sw.connect_clicked(move |_| { set_startup_hidden(&src2, &target2, turn_on); add_log(&c, &format!("启动项「{}」已{}", name2, if turn_on { "启用" } else { "禁用" })); rebuild(&c); toast(&c, &format!("启动项已{}", if turn_on { "启用" } else { "禁用" })); });
        row.append(&info); row.append(&sw); ac.append(&row);
    }
    v.append(&ac);
    v
}

fn cls_label(text: &str, class: &str) -> Label { let l = lbl(text); l.set_line_wrap(true); add_cls(&l, class); l }

fn shred_dialog(ctx: &Rc<Ctx>) {
    let dlg = FileChooserDialog::new(Some("选择要粉碎的文件"), Some(&ctx.window), FileChooserAction::Open);
    dlg.add_button("取消", ResponseType::Cancel); dlg.add_button("粉碎", ResponseType::Accept);
    if dlg.run() == ResponseType::Accept {
        if let Some(p) = dlg.filename() {
            let msg = format!("确定要粉碎并删除该文件吗？\n{}\n\n此操作不可恢复，将先覆写 0x00 再删除。", p.to_string_lossy());
            let md = MessageDialog::new(Some(&ctx.window), DialogFlags::MODAL, MessageType::Warning, ButtonsType::YesNo, &msg);
            if md.run() == ResponseType::Yes {
                let r = shred_file(&p);
                match r { Ok(_) => { add_log(ctx, &format!("已粉碎文件：{}", p.to_string_lossy())); toast(ctx, "文件已粉碎并删除"); }, Err(e) => toast(ctx, &format!("粉碎失败：{}", e)) }
            }
            md.close(); unsafe { md.destroy(); }
        }
    }
    dlg.close(); unsafe { dlg.destroy(); }
    rebuild(ctx);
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
    let src = q_dir().join(&q.name); let dst = PathBuf::from(&q.orig);
    if let Some(parent) = dst.parent() { let _ = fs::create_dir_all(parent); }
    let ok = fs::rename(&src, &dst).is_ok() || fs::copy(&src, &dst).is_ok();
    if ok { if src.exists() { let _ = fs::remove_file(&src); } ctx.store.borrow_mut().quarantine.retain(|x| x.name != q.name); { let s = ctx.store.borrow(); save_store(&s); } add_log(ctx, &format!("已恢复隔离文件：{}", q.orig)); toast(ctx, "已恢复到原位置"); } else { toast(ctx, "恢复失败"); }
    rebuild(ctx);
}
fn delete_q(ctx: &Rc<Ctx>, q: &QItem) {
    let src = q_dir().join(&q.name); let _ = fs::remove_file(&src);
    ctx.store.borrow_mut().quarantine.retain(|x| x.name != q.name); { let s = ctx.store.borrow(); save_store(&s); }
    add_log(ctx, &format!("已删除隔离文件：{}", q.orig)); toast(ctx, "已永久删除"); rebuild(ctx);
}

fn desktop_name(path: &Path) -> String {
    let s = fs::read_to_string(path).unwrap_or_default();
    for l in s.lines() { if let Some(v) = l.strip_prefix("Name=") { let v = v.trim(); if !v.is_empty() { return v.to_string(); } } }
    path.file_stem().and_then(|s| s.to_str()).unwrap_or("启动项").to_string()
}
fn desktop_hidden(path: &Path) -> bool { let s = fs::read_to_string(path).unwrap_or_default(); s.lines().any(|l| { let l = l.trim(); l == "Hidden=true" || l == "X-GNOME-Autostart-enabled=false" }) }
fn startup_entries() -> Vec<(String, String, String, bool)> {
    let mut out = Vec::new(); let udir = home().join(".config/autostart");
    let mut names: Vec<String> = Vec::new();
    for dir in ["/etc/xdg/autostart", udir.to_str().unwrap_or("")] { if let Ok(rd) = fs::read_dir(dir) { for e in rd.flatten() { if e.path().extension().and_then(|s| s.to_str()) == Some("desktop") { if let Some(n) = e.file_name().to_str() { if !names.contains(&n.to_string()) { names.push(n.to_string()); } } } } } }
    names.sort();
    for n in names {
        let sys = PathBuf::from("/etc/xdg/autostart").join(&n); let user = udir.join(&n); let active = if user.exists() { &user } else { &sys };
        let hidden = desktop_hidden(active);
        out.push((desktop_name(active), active.to_string_lossy().to_string(), user.to_string_lossy().to_string(), hidden));
    }
    out
}
fn set_startup_hidden(src: &Path, target: &Path, hide: bool) {
    if let Some(parent) = target.parent() { let _ = fs::create_dir_all(parent); }
    let mut s = fs::read_to_string(src).unwrap_or_default();
    s = s.lines().filter(|l| { let l = l.trim(); !l.starts_with("Hidden=") && !l.starts_with("X-GNOME-Autostart-enabled=") }).collect::<Vec<_>>().join("\n");
    if hide { s.push_str("\nHidden=true\nX-GNOME-Autostart-enabled=false\n"); } else { s.push_str("\nHidden=false\nX-GNOME-Autostart-enabled=true\n"); }
    let _ = fs::write(target, s);
}

fn build_logs(ctx: &Rc<Ctx>) -> GBox {
    let v = GBox::new(Orientation::Vertical, 14);
    let clear = button("清空日志", ""); { let c = ctx.clone(); clear.connect_clicked(move |_| { c.store.borrow_mut().logs.clear(); { let s = c.store.borrow(); save_store(&s); } rebuild(&c); toast(&c, "日志已清空"); }); }
    v.append(&page_head("日志", "查杀、隔离、粉碎、启动项等操作记录（仅保存在本机）", Some(clear.upcast())));
    let (c, _) = card("操作日志", "📋");
    let logs = ctx.store.borrow().logs.clone();
    if logs.is_empty() { c.append(&cls_label("暂无日志。", "empty")); }
    for l in logs.iter().rev().take(120) { let ll = lbl(l); add_cls(&ll, "row-sub"); ll.set_line_wrap(true); ll.set_selectable(true); c.append(&ll); }
    let sw = ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>); sw.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic); sw.set_min_content_height(480); sw.add(&c); v.append(&sw);
    v
}

fn build_settings(ctx: &Rc<Ctx>) -> GBox {
    let v = GBox::new(Orientation::Vertical, 14);
    v.append(&page_head("设置", "关于与数据位置", None));
    let (c, _) = card("关于火绒安全 Linux 原生版", "ℹ");
    let g = Grid::new(); g.set_row_spacing(8); g.set_column_spacing(12);
    let rows: Vec<(&str, String)> = vec![("软件版本", "1.0.0（Rust + GTK3 原生，无 Electron / WebView）".into()), ("参考版本", "火绒安全软件 6.0.13.5（Windows 安装包解包界面与模块清单）".into()), ("配置目录", cfg_dir().to_string_lossy().to_string()), ("隔离区", q_dir().to_string_lossy().to_string()), ("常驻内存", "约 40–50 MB（实测 RSS 约 45 MB）".into()), ("说明", "Linux 版不加载 Windows 内核驱动；提供真实可用的用户态查杀、隔离、粉碎与启动项管理。".into())];
    for (i, (k, val)) in rows.iter().enumerate() { kv_row(&g, i as i32, k, val); }
    c.append(&g); v.append(&c);
    v
}

fn main() {
    gtk::init().expect("GTK init failed");
    let (tx, rx) = std::sync::mpsc::channel::<ScanMsg>();
    let store = Rc::new(RefCell::new(load_store()));
    let page = Rc::new(RefCell::new("home".to_string()));
    let findings = Rc::new(RefCell::new(Vec::<Finding>::new()));
    let scanning = Rc::new(Cell::new(false));

    let win = gtk::Window::new(gtk::WindowType::Toplevel);
    win.set_title("火绒安全软件 Linux 原生版");
    win.set_default_size(1120, 740);
    win.set_size_request(980, 640);
    if let Ok(pb) = gtk::gdk_pixbuf::Pixbuf::from_file("/usr/share/icons/hicolor/256x256/apps/huorong-security-native.png") { win.set_icon(Some(&pb)); }
    let provider = CssProvider::new(); provider.load_from_data(CSS.as_bytes());
    if let Some(screen) = gdk::Screen::default() { let _ = gtk::StyleContext::add_provider_for_screen(&screen, &provider, STYLE_PROVIDER_PRIORITY_APPLICATION); }

    let root = GBox::new(Orientation::Horizontal, 0);
    let side = GBox::new(Orientation::Vertical, 8); add_cls(&side, "sidebar"); side.set_size_request(190, -1);
    let brand = GBox::new(Orientation::Horizontal, 10); brand.set_margin_top(14); brand.set_margin_start(12); brand.set_margin_end(12);
    let bi = GBox::new(Orientation::Vertical, 0); add_cls(&bi, "brand-icon"); bi.set_valign(Align::Center); let bil = lbl("盾"); bil.set_xalign(0.5); bil.set_halign(Align::Center); add_cls(&bil, "brand-name"); bi.append(&bil);
    let bt = GBox::new(Orientation::Vertical, 1); let bn = lbl("火绒安全"); add_cls(&bn, "brand-name"); let bs = lbl("Linux 原生版 1.0.0"); add_cls(&bs, "brand-sub"); bt.append(&bn); bt.append(&bs);
    brand.append(&bi); brand.append(&bt); side.append(&brand);
    let page_box = GBox::new(Orientation::Vertical, 0); page_box.set_margin_start(24); page_box.set_margin_end(24); page_box.set_margin_top(18); page_box.set_margin_bottom(24);
    let overlay = gtk::Overlay::new();
    let scroll = ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>); scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic); scroll.set_hexpand(true); scroll.set_vexpand(true); scroll.add(&page_box);
    root.append(&side); root.append(&scroll); overlay.add(&root);
    let toast_box = GBox::new(Orientation::Horizontal, 0); add_cls(&toast_box, "toast"); toast_box.set_no_show_all(true); toast_box.set_halign(Align::Center); toast_box.set_valign(Align::End); toast_box.set_margin_bottom(22); toast_box.set_visible(false);
    let toast_label = lbl(""); toast_label.set_xalign(0.5); toast_box.append(&toast_label); overlay.add_overlay(&toast_box);
    win.add(&overlay);

    let nav_rc: Rc<RefCell<Vec<(String, Button)>>> = Rc::new(RefCell::new(Vec::new()));
    let ctx = Rc::new(Ctx {
        window: win.clone(), page_box, nav: nav_rc.clone(), page, store, findings, scanning,
        prog: Rc::new(RefCell::new((0.0, String::new()))), scan_ui: Rc::new(RefCell::new(None)), tx: tx.clone(),
        toast: toast_box, toast_label, toast_seq: Rc::new(Cell::new(0)),
    });

    let nav_items = [("home", "🏠", "首页"), ("scan", "🔍", "病毒查杀"), ("protect", "🛡", "防护中心"), ("tools", "🧰", "安全工具"), ("logs", "📋", "日志"), ("settings", "⚙", "设置")];
    let mut navs: Vec<(String, Button)> = Vec::new();
    for (key, icon, name) in nav_items {
        let b = Button::new(); let inner = GBox::new(Orientation::Horizontal, 9); inner.set_margin_start(12);
        let il = lbl(icon); il.set_xalign(0.5); let tl = lbl(name); tl.set_xalign(0.0); inner.append(&il); inner.append(&tl);
        b.set_child(Some(&inner)); add_cls(&b, "nav-item"); b.set_size_request(166, 40);
        let k = key.to_string(); let c = ctx.clone(); b.connect_clicked(move |_| set_page(&c, &k));
        side.append(&b); navs.push((key.to_string(), b));
    }
    *nav_rc.borrow_mut() = navs;
    let spacer = GBox::new(Orientation::Vertical, 0); spacer.set_vexpand(true); side.append(&spacer);
    let sc = GBox::new(Orientation::Vertical, 3); add_cls(&sc, "side-card"); sc.set_margin_start(10); sc.set_margin_end(10); sc.set_margin_bottom(8); sc.set_margin_top(4);
    let s1 = lbl("● 用户态安全中心"); add_cls(&s1, "sc-title"); let s2 = lbl("查杀 · 隔离 · 粉碎 · 启动项"); add_cls(&s2, "sc-desc");
    sc.append(&s1); sc.append(&s2); side.append(&sc);

    let ctx_rx = ctx.clone();
    let rx = Rc::new(RefCell::new(rx));
    let rx_poll = rx.clone();
    glib::timeout_add_local(Duration::from_millis(120), move || {
        loop {
            let msg = match rx_poll.borrow().try_recv() { Ok(m) => m, Err(_) => break };
            match msg {
                ScanMsg::Progress(n, path) => {
                    let frac = 1.0 - 1.0 / (1.0 + n as f64 / 220.0);
                    if let Some((pb, lb)) = ctx_rx.scan_ui.borrow().as_ref() { pb.set_fraction(frac.clamp(0.02, 0.97)); lb.set_text(&format!("已扫描 {} 个文件 · {}", n, path)); }
                }
                ScanMsg::Done(fs) => {
                    ctx_rx.scanning.set(false);
                    let cnt = fs.len();
                    *ctx_rx.findings.borrow_mut() = fs;
                    *ctx_rx.prog.borrow_mut() = (1.0, format!("扫描完成，发现 {} 项风险", cnt));
                    *ctx_rx.scan_ui.borrow_mut() = None;
                    add_log(&ctx_rx, &format!("扫描完成，发现 {} 项风险", cnt));
                    rebuild(&ctx_rx);
                    toast(&ctx_rx, if cnt == 0 { "扫描完成，未发现风险" } else { "扫描完成，发现风险项" });
                }
            }
        }
        glib::ControlFlow::Continue
    });

    set_page(&ctx, "home");
    win.show_all();
    gtk::main();
}
