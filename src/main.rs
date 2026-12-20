mod css;
mod data;

use data::*;
use gtk::gdk;
use gtk::glib;
use gtk::prelude::*;
use gtk::{Align, Box as GBox, Button, CellRendererText, ComboBoxText, CssProvider, EventBox, Grid, Label, Orientation, Overlay, ProgressBar, Scale, ScrolledWindow, STYLE_PROVIDER_PRIORITY_APPLICATION};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

trait BoxAppend { fn append<W: IsA<gtk::Widget>>(&self, w: &W); }
impl BoxAppend for GBox { fn append<W: IsA<gtk::Widget>>(&self, w: &W) { self.pack_start(w, false, true, 0); } }

struct App {
    window: gtk::Window,
    page_box: GBox,
    nav: Vec<(String, Button)>,
    side_device: Label,
    toast_box: GBox,
    toast_label: Label,
    toast_seq: Rc<Cell<u64>>,
    data: Overview,
    page: String,
    settings: Settings,
    slider_val: Option<f64>,
    last_refresh: Instant,
}

fn lbl(text: &str) -> Label { let l = Label::new(Some(text)); l.set_xalign(0.0); l }
fn cls_wrap<W: IsA<gtk::Widget>>(w: &W, class: &str) -> W { w.style_context().add_class(class); w.clone() }
fn progress(frac: f64, color: &str) -> ProgressBar {
    let p = ProgressBar::new();
    p.set_fraction(frac.clamp(0.0, 1.0));
    p.set_show_text(false);
    p.set_valign(Align::Start);
    p.set_size_request(-1, 6);
    if !color.is_empty() { p.style_context().add_class(color); }
    p
}
fn btn(text: &str, class: &str) -> Button {
    let l = lbl(text); l.set_xalign(0.5);
    let b = Button::new();
    b.set_child(Some(&l));
    b.style_context().add_class("btn");
    if !class.is_empty() { b.style_context().add_class(class); }
    b
}
fn switch_btn(on: bool) -> Button {
    let l = lbl("●"); l.set_xalign(0.5);
    let b = Button::new();
    b.set_child(Some(&l));
    b.style_context().add_class("switch-btn");
    if on { b.style_context().add_class("on"); }
    b.set_valign(Align::Center);
    b.set_size_request(44, 24);
    b
}
fn page_head(title: &str, sub: &str, right: Option<gtk::Widget>) -> GBox {
    let h = GBox::new(Orientation::Horizontal, 8);
    let left = GBox::new(Orientation::Vertical, 3);
    let t = lbl(&format!("● {}", title)); t.style_context().add_class("page-title");
    let s = lbl(sub); s.style_context().add_class("page-sub");
    left.append(&t); left.append(&s);
    h.append(&left);
    if let Some(r) = right { let rb = GBox::new(Orientation::Horizontal, 0); rb.set_hexpand(true); rb.set_halign(Align::End); rb.append(&r); h.append(&rb); }
    h
}
fn card(title: &str, icon: &str) -> (GBox, GBox) {
    let c = GBox::new(Orientation::Vertical, 10); c.style_context().add_class("card");
    let head = GBox::new(Orientation::Horizontal, 6);
    let t = lbl(&format!("{}  {}", icon, title)); t.style_context().add_class("card-title"); t.set_hexpand(true);
    head.append(&t);
    c.append(&head);
    (c, head)
}
fn kv_row(grid: &Grid, row: i32, k: &str, v: &str) {
    let kl = lbl(k); kl.style_context().add_class("kv-k"); kl.set_hexpand(true);
    let vl = lbl(v); vl.style_context().add_class("kv-v"); vl.set_xalign(1.0); vl.set_halign(Align::End); vl.set_wrap(true); vl.set_max_width_chars(60);
    grid.attach(&kl, 0, row, 1, 1); grid.attach(&vl, 1, row, 1, 1);
    let sep = gtk::Separator::new(Orientation::Horizontal); sep.set_opacity(0.55);
    grid.attach(&sep, 0, row, 2, 1);
}
fn fmt_bytes(n: u64) -> String {
    let u = ["B", "KB", "MB", "GB", "TB"];
    let mut v = n as f64; let mut i = 0;
    while v >= 1024.0 && i < u.len() - 1 { v /= 1024.0; i += 1; }
    if i == 0 { format!("{} {}", n, u[i]) } else { format!("{:.1} {}", v, u[i]) }
}
fn fmt_kb(kb: u64) -> String { fmt_bytes(kb * 1024) }
fn fmt_uptime(sec: f64) -> String { let s = sec as u64; let d = s / 86400; let h = (s % 86400) / 3600; let m = (s % 3600) / 60; if d > 0 { format!("{} 天 {} 小时 {} 分", d, h, m) } else { format!("{} 小时 {} 分", h, m) } }
fn pct(v: f64) -> i32 { v.round() as i32 }
fn status_zh(s: &str) -> String { match s { "Charging" => "充电中", "Discharging" => "放电中", "Full" => "已充满", "Not charging" | "Not Charging" => "未充电", "Unknown" | "" => "未知", x => x }.to_string() }
fn profile_meta(c: &str) -> (&str, &str, &str) {
    match c { "low-power" => ("安静 / 省电", "限制功耗与风扇转速，适合移动办公与长续航", "☘"), "balanced" => ("智能 / 平衡", "自动平衡性能与风扇噪音，日常推荐", "⚖"), "performance" => ("性能模式", "释放更高 CPU 功耗，风扇转速更积极", "🚀"), "quiet" => ("安静", "优先降低风扇噪音", "☘"), "cool" => ("清凉", "优先控制机身温度", "❄"), _ => (c, "内核暴露的平台配置", "⚡") }
}

fn show_toast(app: &Rc<RefCell<App>>, msg: &str) {
    let (tb, tl, seq) = { let a = app.borrow(); (a.toast_box.clone(), a.toast_label.clone(), a.toast_seq.clone()) };
    tl.set_text(msg);
    tb.set_visible(true);
    let n = seq.get().wrapping_add(1); seq.set(n);
    let seq2 = seq.clone(); let tb2 = tb.clone();
    glib::timeout_add_local_once(Duration::from_millis(2600), move || { if seq2.get() == n { tb2.set_visible(false); } });
}

fn refresh(app: &Rc<RefCell<App>>, show: bool) {
    let d = collect();
    let (page, product) = {
        let mut a = app.borrow_mut();
        a.data = d; a.last_refresh = Instant::now();
        let p = a.page.clone();
        let prod = a.data.device.product.clone();
        a.side_device.set_text(if prod.is_empty() { "Linux 原生管理" } else { &prod });
        (p, prod)
    };
    let _ = product;
    rebuild(app);
    if show { show_toast(app, "已刷新"); }
}

fn set_page(app: &Rc<RefCell<App>>, page: &str) {
    { let mut a = app.borrow_mut(); a.page = page.to_string(); a.slider_val = None; }
    let navs = { let a = app.borrow(); a.nav.clone() };
    for (p, b) in navs { if p == page { b.style_context().add_class("active"); } else { b.style_context().remove_class("active"); } }
    rebuild(app);
}

fn rebuild(app: &Rc<RefCell<App>>) {
    let (page_box, data, page, settings, slider_val) = {
        let a = app.borrow();
        (a.page_box.clone(), a.data.clone(), a.page.clone(), a.settings.clone(), a.slider_val)
    };
    for ch in page_box.children() { page_box.remove(&ch); }
    let page_w = match page.as_str() {
        "battery" => build_battery(app, &data, slider_val),
        "thermal" => build_thermal(app, &data),
        "hardware" => build_hardware(app, &data),
        "autostart" => build_autostart(app, &data),
        "settings" => build_settings(app, &settings),
        _ => build_home(app, &data),
    };
    page_box.append(&page_w);
    page_w.show_all();
}

fn build_home(app: &Rc<RefCell<App>>, d: &Overview) -> GBox {
    let v = GBox::new(Orientation::Vertical, 16);
    let refresh_btn = btn("⟳  刷新", "");
    { let a = app.clone(); refresh_btn.connect_clicked(move |_| refresh(&a, true)); }
    v.append(&page_head("首页", "ThinkPad 设备状态与快捷管理", Some(refresh_btn.upcast())));
    // hero
    let hero = GBox::new(Orientation::Horizontal, 16); hero.style_context().add_class("hero");
    let hl = GBox::new(Orientation::Vertical, 7); hl.set_hexpand(true);
    let eye = lbl("Lenovo ThinkPad · Linux 原生管理"); eye.style_context().add_class("hero-eyebrow");
    let title = lbl(if d.device.product.is_empty() { "ThinkPad 电脑" } else { &d.device.product }); title.style_context().add_class("hero-title");
    let hero_sub = [d.device.vendor.as_str(), d.device.product.as_str()].iter().filter(|s| !s.is_empty()).map(|s| s.to_string()).collect::<Vec<_>>().join(" · ");
    let hsub = lbl(&if d.device.bios_version.is_empty() { hero_sub } else { format!("{} · BIOS {}", hero_sub, d.device.bios_version) }); hsub.style_context().add_class("hero-sub");
    let chips = GBox::new(Orientation::Horizontal, 8);
    let batt = &d.battery;
    let prof_txt = if d.platform.available { format!("性能模式：{}", profile_meta(&d.platform.current).0) } else { "性能模式未暴露".to_string() };
    for t in [format!("CPU {}%", pct(d.cpu_pct)), format!("内存 {}%", pct(d.mem_pct)), if batt.present { format!("电池 {}%", pct(batt.capacity)) } else { "未检测到电池".into() }, prof_txt] {
        let c = lbl(&t); c.style_context().add_class("hero-chip"); chips.append(&c);
    }
    hl.append(&eye); hl.append(&title); hl.append(&hsub); hl.append(&chips);
    let hr = GBox::new(Orientation::Horizontal, 12);
    let badge = GBox::new(Orientation::Vertical, 0); badge.style_context().add_class("hero-badge"); badge.set_valign(Align::Center); badge.set_halign(Align::Center);
    let bi = lbl("🔋"); bi.set_xalign(0.5); bi.set_yalign(0.5); bi.set_halign(Align::Center); bi.set_valign(Align::Center); badge.append(&bi);
    let pbox = GBox::new(Orientation::Vertical, 0); pbox.set_valign(Align::Center);
    let hp_txt = if batt.present { format!("{}%", pct(batt.capacity)) } else { "--".to_string() }; let hp = lbl(&hp_txt); hp.style_context().add_class("hero-pct");
    let hpl = lbl("当前电量"); hpl.style_context().add_class("hero-pct-label"); pbox.append(&hp); pbox.append(&hpl);
    hr.append(&badge); hr.append(&pbox);
    hero.append(&hl); hero.append(&hr); v.append(&hero);

    // stat cards
    let stats = GBox::new(Orientation::Horizontal, 12); stats.set_homogeneous(true);
    // CPU
    let cpu_card = stat_card("CPU 使用率", "⚙", "ic-blue", &format!("{}%", pct(d.cpu_pct)), &format!("{} 逻辑核心 · {}", d.device.cpu_cores, d.device.cpu_model.chars().take(26).collect::<String>()), d.cpu_pct / 100.0, "");
    stats.append(&cpu_card);
    let mem_card = stat_card("内存占用", "▦", "ic-green", &format!("{}%", pct(d.mem_pct)), &format!("已用 {} / {}", fmt_kb(d.mem_used_kb), fmt_kb(d.mem_total_kb)), d.mem_pct / 100.0, "p-green");
    stats.append(&mem_card);
    let bval = if batt.present { format!("{}%", pct(batt.capacity)) } else { "--%".into() };
    let bsub = if batt.present { format!("{}{}", status_zh(&batt.status), batt.health.map(|h| format!(" · 健康 {}%", pct(h))).unwrap_or_default()) } else { "台式机 / 虚拟机环境".into() };
    let bcard = stat_card("电池", "🔋", "ic-orange", &bval, &bsub, if batt.present { batt.capacity / 100.0 } else { 0.0 }, if batt.present && batt.capacity <= 25.0 { "p-red" } else { "p-orange" });
    stats.append(&bcard);
    let max_temp = d.sensors.temps.first().cloned();
    let tval = max_temp.as_ref().map(|t| format!("{}°C", t.value as i32)).unwrap_or_else(|| "--°C".into());
    let tsub = max_temp.as_ref().map(|t| t.label.chars().take(30).collect::<String>()).unwrap_or_else(|| "未读取到 hwmon 温度传感器".into());
    let tcls = match max_temp.as_ref().map(|t| t.value) { Some(v) if v >= 80.0 => "p-red", Some(v) if v >= 65.0 => "p-orange", _ => "p-green" };
    let tcard = stat_card("最高温度", "🌡", "ic-red", &tval, &tsub, max_temp.as_ref().map(|t| (t.value / 100.0).min(1.0)).unwrap_or(0.0), tcls);
    stats.append(&tcard);
    v.append(&stats);

    // cols
    let cols = GBox::new(Orientation::Horizontal, 14); cols.set_homogeneous(true);
    let (dev_card, dev_head) = card("设备信息", "ℹ");
    let all = lbl("查看全部 →"); all.style_context().add_class("card-link");
    let all_btn = Button::new(); all_btn.set_child(Some(&all)); all_btn.set_halign(Align::End);
    { let a = app.clone(); all_btn.connect_clicked(move |_| set_page(&a, "hardware")); }
    dev_head.append(&all_btn);
    let grid = Grid::new(); grid.set_row_spacing(1); grid.set_column_spacing(10);
    let rows = [
        ("设备型号", if d.device.product.is_empty() { "未读取到（虚拟机）".to_string() } else { d.device.product.clone() }),
        ("处理器", format!("{}（{} 线程）", if d.device.cpu_model.is_empty() { "--".into() } else { d.device.cpu_model.clone() }, d.device.cpu_cores)),
        ("BIOS 版本", if d.device.bios_date.is_empty() { d.device.bios_version.clone() } else { format!("{} · {}", d.device.bios_version, d.device.bios_date) }),
        ("操作系统", if d.device.os_name.is_empty() { "Linux".into() } else { d.device.os_name.clone() }),
        ("内核版本", d.device.kernel.clone()),
        ("运行时间", fmt_uptime(d.uptime)),
    ];
    for (i, (k, val)) in rows.iter().enumerate() { kv_row(&grid, i as i32, k, val); }
    dev_card.append(&grid); cols.append(&dev_card);

    let (qcard, _qh) = card("快捷操作", "⚡");
    let qlist = GBox::new(Orientation::Vertical, 8);
    if let Some(cp) = &batt.conservation_path {
        let on = batt.conservation.unwrap_or(false);
        let item = GBox::new(Orientation::Horizontal, 8); item.style_context().add_class("quick-item");
        let info = GBox::new(Orientation::Vertical, 2); info.set_hexpand(true);
        info.append(&cls_wrap(&lbl("电池养护模式"), "quick-name"));
        info.append(&cls_wrap(&lbl(if on { "已开启，充电上限受保护" } else { "关闭中，将充满至 100%" }), "quick-desc"));
        let sw = switch_btn(on);
        { let a = app.clone(); let path = cp.clone(); let cur = on; sw.connect_clicked(move |_| { let t = if cur { "0" } else { "1" }; match write_sys(&path, t) { Ok(_) => { show_toast(&a, if t == "1" { "电池养护模式已开启" } else { "电池养护模式已关闭" }); refresh(&a, false); }, Err(e) => show_toast(&a, &format!("操作失败：{}", e)) } }); }
        item.append(&info); item.append(&sw); qlist.append(&item);
    } else if let Some(ep) = &batt.end_path {
        let lim = batt.end_threshold.map(|v| v <= 85.0).unwrap_or(false);
        let item = GBox::new(Orientation::Horizontal, 8); item.style_context().add_class("quick-item");
        let info = GBox::new(Orientation::Vertical, 2); info.set_hexpand(true);
        info.append(&cls_wrap(&lbl("充电上限"), "quick-name"));
        info.append(&cls_wrap(&lbl(&format!("当前上限 {}%（点按切换 80% / 100%）", batt.end_threshold.map(|v| format!("{}", v as i32)).unwrap_or_else(|| "--".into()))), "quick-desc"));
        let b = btn(if lim { "恢复 100%" } else { "限制 80%" }, "small");
        { let a = app.clone(); let path = ep.clone(); b.connect_clicked(move |_| { let target = if lim { "100" } else { "80" }; match write_sys(&path, target) { Ok(_) => { show_toast(&a, &format!("充电上限已设为 {}%", target)); refresh(&a, false); }, Err(e) => show_toast(&a, &format!("写入失败：{}", e)) } }); }
        item.append(&info); item.append(&b); qlist.append(&item);
    } else {
        let item = GBox::new(Orientation::Horizontal, 8); item.style_context().add_class("quick-item");
        let info = GBox::new(Orientation::Vertical, 2); info.set_hexpand(true);
        info.append(&cls_wrap(&lbl("电池养护"), "quick-name"));
        info.append(&cls_wrap(&lbl("当前环境未检测到电池或充电控制接口"), "quick-desc"));
        let b = btn("查看", "small"); { let a = app.clone(); b.connect_clicked(move |_| set_page(&a, "battery")); }
        item.append(&info); item.append(&b); qlist.append(&item);
    }
    // thermal quick
    {
        let item = GBox::new(Orientation::Horizontal, 8); item.style_context().add_class("quick-item");
        let info = GBox::new(Orientation::Vertical, 2); info.set_hexpand(true);
        info.append(&cls_wrap(&lbl("散热模式"), "quick-name"));
        info.append(&cls_wrap(&lbl(&if d.platform.available { format!("当前：{}", profile_meta(&d.platform.current).0) } else { "内核未暴露 platform_profile 接口".into() }), "quick-desc"));
        let b = btn("调整", "small"); { let a = app.clone(); b.connect_clicked(move |_| set_page(&a, "thermal")); }
        item.append(&info); item.append(&b); qlist.append(&item);
    }
    {
        let item = GBox::new(Orientation::Horizontal, 8); item.style_context().add_class("quick-item");
        let info = GBox::new(Orientation::Vertical, 2); info.set_hexpand(true);
        info.append(&cls_wrap(&lbl("开机启动项"), "quick-name"));
        info.append(&cls_wrap(&lbl(&format!("已发现 {} 个用户启动项", d.autostart.len())), "quick-desc"));
        let b = btn("管理", "small"); { let a = app.clone(); b.connect_clicked(move |_| set_page(&a, "autostart")); }
        item.append(&info); item.append(&b); qlist.append(&item);
    }
    qcard.append(&qlist); cols.append(&qcard);
    v.append(&cols);
    v
}

fn stat_card(name: &str, icon: &str, ic_cls: &str, val: &str, sub: &str, frac: f64, pcls: &str) -> GBox {
    let c = GBox::new(Orientation::Vertical, 7); c.style_context().add_class("stat-card");
    let top = GBox::new(Orientation::Horizontal, 6);
    let n = lbl(name); n.style_context().add_class("stat-name"); n.set_hexpand(true);
    let ib = GBox::new(Orientation::Vertical, 0); ib.style_context().add_class("stat-ic"); ib.style_context().add_class(ic_cls); ib.set_halign(Align::Center); ib.set_valign(Align::Center);
    let il = lbl(icon); il.set_xalign(0.5); il.set_halign(Align::Center); ib.append(&il);
    top.append(&n); top.append(&ib);
    c.append(&top);
    c.append(&cls_wrap(&lbl(val), "stat-val"));
    let s = lbl(sub); s.style_context().add_class("stat-sub"); s.set_ellipsize(gtk::pango::EllipsizeMode::End); c.append(&s);
    c.append(&progress(frac, pcls));
    c
}

fn build_battery(app: &Rc<RefCell<App>>, d: &Overview, slider_val: Option<f64>) -> GBox {
    let b = &d.battery;
    let v = GBox::new(Orientation::Vertical, 16);
    let refresh_btn = btn("⟳  刷新", "");
    { let a = app.clone(); refresh_btn.connect_clicked(move |_| refresh(&a, true)); }
    v.append(&page_head("电池养护", "延长电池寿命，管理充电上限", Some(refresh_btn.upcast())));
    if !b.present {
        let (c, _) = card("电池状态", "🔋");
        let e = lbl("未检测到电池。\n当前设备为台式机 / 虚拟机，或 /sys/class/power_supply 下没有 BAT* 设备。\n在 ThinkPad 笔记本真机上会显示电量、健康度与电池养护开关。"); e.set_xalign(0.5); e.set_justify(gtk::Justification::Center); e.style_context().add_class("empty-state"); e.set_margin_top(8); e.set_margin_bottom(8);
        c.append(&e);
        let note = lbl("数据来源：/sys/class/power_supply/BAT*/（capacity、status、energy_full、cycle_count）与 /sys/bus/platform/drivers/ideapad_acpi/*/conservation_mode、charge_control_end_threshold。写入需要 root 权限，应用会在需要时调用 pkexec 弹出管理员认证。"); note.set_wrap(true); note.style_context().add_class("note");
        v.append(&c); v.append(&note);
        return v;
    }
    let (c, _) = card(&format!("电池状态 · {}", b.name), "🔋");
    let top = GBox::new(Orientation::Horizontal, 18);
    let bv = GBox::new(Orientation::Vertical, 6); bv.set_size_request(280, -1);
    bv.append(&cls_wrap(&lbl(&format!("{}%", pct(b.capacity))), "stat-val"));
    let bar_color = if b.capacity <= 25.0 { "p-red" } else { "p-green" };
    let bar = progress(b.capacity / 100.0, bar_color); bar.set_size_request(-1, 14); bv.append(&bar);
    let st = lbl(&status_zh(&b.status)); st.style_context().add_class("stat-sub"); bv.append(&st);
    top.append(&bv);
    let mg = Grid::new(); mg.set_column_homogeneous(true); mg.set_row_spacing(8); mg.set_column_spacing(8); mg.set_hexpand(true);
    let h = b.health.map(|x| format!("{}%", pct(x))).unwrap_or_else(|| "--".into());
    let cyc = b.cycles.map(|x| format!("{} 次", x as i64)).unwrap_or_else(|| "--".into());
    let volt = b.voltage.map(|x| format!("{:.2} V", x)).unwrap_or_else(|| "--".into());
    let lim = b.end_threshold.map(|x| format!("{}%", x as i32)).unwrap_or_else(|| if b.conservation.unwrap_or(false) { "约 60%".into() } else { "100%".into() });
    let stats = [("电池健康度", h), ("循环次数", cyc), ("当前电压", volt), ("充电上限", lim)];
    for (i, (k, val)) in stats.iter().enumerate() {
        let ms = GBox::new(Orientation::Vertical, 3); ms.style_context().add_class("mini-stat");
        ms.append(&cls_wrap(&lbl(k), "ms-k"));
        ms.append(&cls_wrap(&lbl(val), "ms-v"));
        mg.attach(&ms, (i % 2) as i32, (i / 2) as i32, 1, 1);
    }
    top.append(&mg); c.append(&top); v.append(&c);

    let (sc, _) = card("养护设置", "🛡");
    let mut any_ctrl = false;
    // custom toggle when no conservation path but end path
    if b.conservation_path.is_none() {
        if let Some(ep) = &b.end_path {
            any_ctrl = true;
            let on = b.end_threshold.map(|x| x <= 85.0).unwrap_or(false);
            let row = GBox::new(Orientation::Horizontal, 10); row.style_context().add_class("row-flex");
            let info = GBox::new(Orientation::Vertical, 2); info.set_hexpand(true);
            info.append(&cls_wrap(&lbl("一键电池养护（限制至 80%）"), "rf-name"));
            info.append(&cls_wrap(&lbl(&if on { format!("已开启：上限 {}%", b.end_threshold.unwrap_or(80.0) as i32) } else { format!("未开启：当前上限 {}%", b.end_threshold.map(|x| format!("{}", x as i32)).unwrap_or_else(|| "--".into())) }), "rf-desc"));
            let sw = switch_btn(on);
            { let a = app.clone(); let ep = ep.clone(); sw.connect_clicked(move |_| { let t = if on { "100" } else { "80" }; match write_sys(&ep, t) { Ok(_) => { show_toast(&a, &format!("充电上限已设为 {}%", t)); refresh(&a, false); }, Err(e) => show_toast(&a, &format!("写入失败：{}", e)) } }); }
            row.append(&info); row.append(&sw); sc.append(&row);
        }
    }
    if let Some(cp) = &b.conservation_path {
        any_ctrl = true;
        let on = b.conservation.unwrap_or(false);
        let row = GBox::new(Orientation::Horizontal, 10); row.style_context().add_class("row-flex");
        let info = GBox::new(Orientation::Vertical, 2); info.set_hexpand(true);
        info.append(&cls_wrap(&lbl("电池养护模式（ideapad_acpi · conservation_mode）"), "rf-name"));
        info.append(&cls_wrap(&lbl(if on { "已开启：固件将电量保持在约 55%–60%。适用于长期插电办公。" } else { "未开启：按常规策略充电。适用于长期插电办公。" }), "rf-desc"));
        let sw = switch_btn(on);
        { let a = app.clone(); let cp = cp.clone(); sw.connect_clicked(move |_| { let t = if on { "0" } else { "1" }; match write_sys(&cp, t) { Ok(_) => { show_toast(&a, if t == "1" { "电池养护模式已开启" } else { "电池养护模式已关闭" }); refresh(&a, false); }, Err(e) => show_toast(&a, &format!("操作失败：{}", e)) } }); }
        row.append(&info); row.append(&sw); sc.append(&row);
    }
    if let Some(ep) = &b.end_path {
        any_ctrl = true;
        let row = GBox::new(Orientation::Vertical, 6); row.style_context().add_class("row-flex");
        row.append(&cls_wrap(&lbl("充电上限（charge_control_end_threshold）"), "rf-name"));
        row.append(&cls_wrap(&lbl(&format!("当前上限：{}%。建议设为 80% 以减少满电存放对电池的损耗。", b.end_threshold.map(|x| format!("{}", x as i32)).unwrap_or_else(|| "--".into()))), "rf-desc"));
        let sr = GBox::new(Orientation::Horizontal, 8);
        let cur = slider_val.unwrap_or(b.end_threshold.unwrap_or(80.0));
        let scale = Scale::with_range(Orientation::Horizontal, 50.0, 100.0, 5.0); scale.set_size_request(260, -1); scale.set_value(cur);
        let val_lbl = lbl(&format!("{}%", cur as i32));
        { let a = app.clone(); let vl = val_lbl.clone(); scale.connect_value_changed(move |s| { let val = s.value(); vl.set_text(&format!("{}%", val as i32)); a.borrow_mut().slider_val = Some(val); }); }
        let apply = btn("应用", "primary small");
        { let a = app.clone(); let ep = ep.clone(); let s2 = scale.clone(); apply.connect_clicked(move |_| { let val = (s2.value() / 5.0).round() * 5.0; let t = format!("{}", val as i32); match write_sys(&ep, &t) { Ok(_) => { a.borrow_mut().slider_val = None; show_toast(&a, &format!("充电上限已设为 {}%", t)); refresh(&a, false); }, Err(e) => show_toast(&a, &format!("写入失败：{}", e)) } }); }
        sr.append(&scale); sr.append(&val_lbl); sr.append(&apply);
        row.append(&sr); sc.append(&row);
    }
    if !any_ctrl {
        let e = lbl("此内核/机型未暴露电池充电控制接口（ideapad_acpi conservation_mode 或 charge_control_end_threshold），无法在 Linux 下设置充电阈值。"); e.set_xalign(0.5); e.style_context().add_class("empty-state"); sc.append(&e);
    }
    let note = lbl("提示：写入 sysfs 需要管理员权限，开启/修改时可能弹出 polkit 认证窗口；部分 ThinkPad 机型还需要加载 ideapad_laptop 内核模块。虚拟机与台式机不会出现电池项。"); note.set_wrap(true); note.style_context().add_class("note");
    sc.append(&note); v.append(&sc);
    v
}

fn build_thermal(app: &Rc<RefCell<App>>, d: &Overview) -> GBox {
    let v = GBox::new(Orientation::Vertical, 16);
    let refresh_btn = btn("⟳  刷新", "");
    { let a = app.clone(); refresh_btn.connect_clicked(move |_| refresh(&a, true)); }
    v.append(&page_head("散热与性能", "平台性能模式、温度与风扇实时监测", Some(refresh_btn.upcast())));
    let p = &d.platform;
    let (pc, ph) = card("性能模式", "⚡");
    let cur = lbl(&if p.available { format!("当前：{}", profile_meta(&p.current).0) } else { "不可用".into() }); cur.style_context().add_class("stat-sub"); ph.append(&cur);
    if p.available {
        let profiles = GBox::new(Orientation::Horizontal, 10); profiles.set_homogeneous(true);
        let choices = if p.choices.is_empty() { vec!["low-power".to_string(), "balanced".to_string(), "performance".to_string()] } else { p.choices.clone() };
        for c in choices {
            let (name, desc, icon) = profile_meta(&c);
            let b = Button::new();
            let inner = GBox::new(Orientation::Vertical, 6); inner.set_margin_top(10); inner.set_margin_bottom(10); inner.set_margin_start(10); inner.set_margin_end(10); inner.set_halign(Align::Start);
            let ic_box = GBox::new(Orientation::Vertical, 0); ic_box.style_context().add_class("p-ic"); ic_box.set_halign(Align::Start); ic_box.set_size_request(34, 34);
            let il = lbl(icon); il.set_halign(Align::Center); il.set_valign(Align::Center); ic_box.append(&il);
            inner.append(&ic_box);
            inner.append(&cls_wrap(&lbl(name), "p-name"));
            let dl = lbl(&format!("{}\n{}", desc, c)); dl.style_context().add_class("p-desc"); dl.set_wrap(true); inner.append(&dl);
            b.set_child(Some(&inner));
            b.style_context().add_class("profile");
            if p.current == c { b.style_context().add_class("active"); }
            { let a = app.clone(); let c2 = c.clone(); let path = p.path.clone(); let is_cur = p.current == c; b.connect_clicked(move |_| { if is_cur { return; } match write_sys(&path, &c2) { Ok(_) => { show_toast(&a, &format!("已切换到「{}」", profile_meta(&c2).0)); refresh(&a, false); }, Err(e) => show_toast(&a, &format!("切换失败：{}", e)) } }); }
            profiles.append(&b);
        }
        pc.append(&profiles);
    } else {
        let e = lbl("内核未暴露 /sys/firmware/acpi/platform_profile 性能模式接口。\n在较新的 ThinkPad（需要 BIOS 与内核支持 ACPI Platform Profile）上可切换安静 / 平衡 / 性能模式。"); e.set_xalign(0.5); e.set_justify(gtk::Justification::Center); e.style_context().add_class("empty-state"); pc.append(&e);
    }
    let note = lbl("说明：切换会写入 /sys/firmware/acpi/platform_profile（可能触发 polkit 管理员认证）。不同厂商/内核支持的档位名称可能不同，页面按内核实际暴露的选项生成。"); note.set_wrap(true); note.style_context().add_class("note"); pc.append(&note);
    v.append(&pc);

    let (tc, th) = card("温度传感器", "🌡");
    let src = lbl("来自 /sys/class/hwmon"); src.style_context().add_class("stat-sub"); th.append(&src);
    if d.sensors.temps.is_empty() {
        let e = lbl("未读取到 hwmon 温度传感器（虚拟机通常没有；真机加载 coretemp / thinkpad_acpi 后可见）。"); e.set_xalign(0.5); e.style_context().add_class("empty-state"); tc.append(&e);
    } else {
        let g = Grid::new(); g.set_column_homogeneous(true); g.set_row_spacing(8); g.set_column_spacing(8);
        for (i, t) in d.sensors.temps.iter().enumerate() {
            let sb = GBox::new(Orientation::Vertical, 3); sb.style_context().add_class("sensor");
            let top = GBox::new(Orientation::Horizontal, 4);
            let nl = lbl(&t.label); nl.style_context().add_class("s-top"); nl.set_hexpand(true); nl.set_ellipsize(gtk::pango::EllipsizeMode::End);
            let (st, stc) = if t.value >= 80.0 { ("偏高", "color:#e5484d;") } else if t.value >= 65.0 { ("温热", "color:#e08a00;") } else { ("正常", "color:#35a565;") };
            let sl = lbl(st); sl.style_context().add_class("s-top"); sl.set_markup(&format!("<span {}>{}</span>", stc, st));
            top.append(&nl); top.append(&sl);
            sb.append(&top); sb.append(&cls_wrap(&lbl(&format!("{}°C", t.value as i32)), "s-val")); sb.append(&cls_wrap(&lbl(&t.chip), "s-chip"));
            g.attach(&sb, (i % 3) as i32, (i / 3) as i32, 1, 1);
        }
        tc.append(&g);
    }
    v.append(&tc);

    let (fc, fh) = card("风扇转速", "🌀");
    let iv_ms = app.borrow().settings.interval_ms; let iv = lbl(&format!("每 {} 秒自动刷新", (iv_ms / 1000).max(1))); iv.style_context().add_class("stat-sub"); fh.append(&iv);
    if d.sensors.fans.is_empty() {
        let e = lbl("未读取到风扇转速接口（/sys/class/hwmon/hwmon*/fan*_input）。"); e.set_xalign(0.5); e.style_context().add_class("empty-state"); fc.append(&e);
    } else {
        let g = Grid::new(); g.set_column_homogeneous(true); g.set_row_spacing(8); g.set_column_spacing(8);
        for (i, f) in d.sensors.fans.iter().enumerate() {
            let sb = GBox::new(Orientation::Vertical, 3); sb.style_context().add_class("sensor");
            sb.append(&cls_wrap(&lbl(&f.label), "s-top"));
            sb.append(&cls_wrap(&lbl(&format!("{} RPM", f.value as i32)), "s-val"));
            sb.append(&cls_wrap(&lbl(&f.chip), "s-chip"));
            g.attach(&sb, (i % 3) as i32, (i / 3) as i32, 1, 1);
        }
        fc.append(&g);
    }
    v.append(&fc);
    v
}

fn build_hardware(app: &Rc<RefCell<App>>, d: &Overview) -> GBox {
    let dev = &d.device; let b = &d.battery;
    let v = GBox::new(Orientation::Vertical, 16);
    let refresh_btn = btn("⟳  刷新", "");
    { let a = app.clone(); refresh_btn.connect_clicked(move |_| refresh(&a, true)); }
    v.append(&page_head("硬件信息", "设备、存储与传感器详情", Some(refresh_btn.upcast())));
    let (c, _) = card("设备概览", "▣");
    let grid = Grid::new(); grid.set_row_spacing(1); grid.set_column_spacing(12);
    let rows = [
        ("设备厂商", if dev.vendor.is_empty() { "--".into() } else { dev.vendor.clone() }),
        ("产品型号", if dev.product.is_empty() { "--".into() } else { dev.product.clone() }),
        ("产品版本", if dev.version.is_empty() { "--".into() } else { dev.version.clone() }),
        ("主板", if dev.board.is_empty() { "--".into() } else { dev.board.clone() }),
        ("BIOS 版本", if dev.bios_version.is_empty() { "--".into() } else { dev.bios_version.clone() }),
        ("BIOS 日期", if dev.bios_date.is_empty() { "--".into() } else { dev.bios_date.clone() }),
        ("处理器", if dev.cpu_model.is_empty() { "--".into() } else { dev.cpu_model.clone() }),
        ("逻辑核心", format!("{}", dev.cpu_cores)),
        ("内存总量", fmt_kb(d.mem_total_kb)),
        ("操作系统", if dev.os_name.is_empty() { "Linux".into() } else { dev.os_name.clone() }),
        ("内核版本", dev.kernel.clone()),
        ("系统架构", dev.arch.clone()),
        ("主机名", if dev.hostname.is_empty() { "--".into() } else { dev.hostname.clone() }),
        ("运行时间", fmt_uptime(d.uptime)),
        ("电池", if b.present { format!("{} · {}%{}", b.name, pct(b.capacity), b.health.map(|h| format!(" · 健康 {}%", pct(h))).unwrap_or_default()) } else { "未检测到".into() }),
    ];
    for (i, (k, val)) in rows.iter().enumerate() { kv_row(&grid, i as i32, k, val); }
    c.append(&grid); v.append(&c);

    let cols = GBox::new(Orientation::Horizontal, 14); cols.set_homogeneous(true);
    let (dc, _) = card("磁盘（/）", "💽");
    let used = lbl(&format!("{} / {}", fmt_bytes(d.disk_used), fmt_bytes(d.disk_total))); used.style_context().add_class("stat-val"); dc.append(&used);
    let bar = progress(d.disk_pct / 100.0, if d.disk_pct > 90.0 { "p-red" } else { "" }); dc.append(&bar);
    let dsub = lbl(&format!("已使用 {}% · 可用 {}", pct(d.disk_pct), fmt_bytes(d.disk_free))); dsub.style_context().add_class("stat-sub"); dc.append(&dsub);
    cols.append(&dc);
    let (sc, _) = card("传感器摘要", "🌡");
    let sgrid = Grid::new(); sgrid.set_row_spacing(1); sgrid.set_column_spacing(10);
    let temps_s = if d.sensors.temps.is_empty() { "0 个（未检测到）".to_string() } else { format!("{} 个（最高 {}°C：{}）", d.sensors.temps.len(), d.sensors.temps[0].value as i32, d.sensors.temps[0].label) };
    let fans_s = if d.sensors.fans.is_empty() { "0 个（未检测到）".to_string() } else { d.sensors.fans.iter().map(|f| format!("{} {} RPM", f.label, f.value as i32)).collect::<Vec<_>>().join("；") };
    let prof_s = if d.platform.available { d.platform.current.clone() } else { "未暴露".into() };
    let batt_s = if b.present { format!("{} {}%", b.name, pct(b.capacity)) } else { "未检测到".into() };
    let srows = [("温度传感器", temps_s), ("风扇", fans_s), ("性能模式", prof_s), ("电池", batt_s)];
    for (i, (k, val)) in srows.iter().enumerate() { kv_row(&sgrid, i as i32, k, val); }
    sc.append(&sgrid); cols.append(&sc);
    v.append(&cols);
    v
}

fn build_autostart(app: &Rc<RefCell<App>>, d: &Overview) -> GBox {
    let v = GBox::new(Orientation::Vertical, 16);
    let open_btn = btn("📁  打开启动项文件夹", "");
    { let a = app.clone(); open_btn.connect_clicked(move |_| { let dir = format!("{}/.config/autostart", home_dir()); let _ = std::fs::create_dir_all(&dir); match std::process::Command::new("xdg-open").arg(&dir).spawn() { Ok(_) => show_toast(&a, "已打开启动项文件夹"), Err(e) => show_toast(&a, &format!("打开失败：{}", e)) } }); }
    v.append(&page_head("启动项", "管理登录桌面时自动启动的用户程序", Some(open_btn.upcast())));
    let (c, h) = card(&format!("用户启动项（{}）", d.autostart.len()), "☰");
    let pth = lbl("~/.config/autostart"); pth.style_context().add_class("stat-sub"); h.append(&pth);
    if d.autostart.is_empty() {
        let e = lbl("~/.config/autostart 下没有用户启动项。\n系统级启动项位于 /etc/xdg/autostart，此处只管理当前用户的自启动程序。"); e.set_xalign(0.5); e.set_justify(gtk::Justification::Center); e.style_context().add_class("empty-state"); c.append(&e);
    } else {
        for a in &d.autostart {
            let row = GBox::new(Orientation::Horizontal, 10); row.style_context().add_class("auto-item");
            let info = GBox::new(Orientation::Vertical, 2); info.set_hexpand(true);
            let n = lbl(&a.name); n.style_context().add_class("ai-name"); n.set_ellipsize(gtk::pango::EllipsizeMode::End);
            let ex = lbl(if a.exec.is_empty() { "（未填写 Exec）" } else { &a.exec }); ex.style_context().add_class("ai-exec"); ex.set_ellipsize(gtk::pango::EllipsizeMode::End);
            let fl = lbl(&if a.comment.is_empty() { a.file.clone() } else { format!("{} · {}", a.file, a.comment) }); fl.style_context().add_class("ai-file"); fl.set_ellipsize(gtk::pango::EllipsizeMode::End);
            info.append(&n); info.append(&ex); info.append(&fl);
            let sw = switch_btn(a.enabled);
            { let app2 = app.clone(); let file = a.file.clone(); let en = a.enabled; sw.connect_clicked(move |_| { match toggle_autostart(&file, !en) { Ok(_) => { show_toast(&app2, if en { "已禁用启动项" } else { "已启用启动项" }); refresh(&app2, false); }, Err(e) => show_toast(&app2, &format!("操作失败：{}", e)) } }); }
            row.append(&info); row.append(&sw); c.append(&row);
        }
    }
    let note = lbl("说明：关闭启动项会向对应 .desktop 文件写入 Hidden=true，开启时移除该行；不会删除原文件。系统级 /etc/xdg/autostart 需要管理员权限，不在此处修改。"); note.set_wrap(true); note.style_context().add_class("note"); c.append(&note);
    v.append(&c);
    v
}

fn build_settings(app: &Rc<RefCell<App>>, s: &Settings) -> GBox {
    let v = GBox::new(Orientation::Vertical, 16);
    v.append(&page_head("设置", "刷新策略与关于", None));
    let (c, _) = card("常规", "⚙");
    let row = GBox::new(Orientation::Horizontal, 10); row.style_context().add_class("row-flex");
    let info = GBox::new(Orientation::Vertical, 2); info.set_hexpand(true);
    info.append(&cls_wrap(&lbl("状态刷新间隔"), "rf-name"));
    info.append(&cls_wrap(&lbl("首页、温度、风扇与电量数据的轮询频率"), "rf-desc"));
    let combo = ComboBoxText::new();
    combo.append(Some("1000"), "1 秒"); combo.append(Some("2000"), "2 秒"); combo.append(Some("5000"), "5 秒");
    combo.set_active_id(Some(&s.interval_ms.to_string()));
    { let a = app.clone(); combo.connect_changed(move |cb| { if let Some(id) = cb.active_id() { if let Ok(ms) = id.parse::<u64>() { { let mut st = a.borrow_mut(); st.settings.interval_ms = ms; save_settings(&st.settings); } show_toast(&a, &format!("刷新间隔已设为 {} 秒", ms / 1000)); } } }); }
    row.append(&info); row.append(&combo); c.append(&row);
    let r2 = GBox::new(Orientation::Horizontal, 10); r2.style_context().add_class("row-flex");
    let i2 = GBox::new(Orientation::Vertical, 2); i2.set_hexpand(true);
    i2.append(&cls_wrap(&lbl("温度单位"), "rf-name")); i2.append(&cls_wrap(&lbl("统一使用摄氏度（°C）"), "rf-desc"));
    r2.append(&i2); r2.append(&lbl("°C")); c.append(&r2);
    v.append(&c);

    let (ac, _) = card("关于 ThinkPad 电脑管家 Linux 版", "🛡");
    let grid = Grid::new(); grid.set_row_spacing(1); grid.set_column_spacing(10);
    let rows = [
        ("版本", "2.0.0（Rust + GTK3 原生桌面端）".to_string()),
        ("定位", "Lenovo PC Manager / ThinkPad 预装管家的 Linux 原生功能替代".to_string()),
        ("数据来源", "/sys/class/dmi/id、/sys/class/power_supply、/sys/firmware/acpi/platform_profile、/sys/class/hwmon、/proc/stat、/proc/meminfo".to_string()),
        ("权限", "读取无需权限；写入电池阈值/性能模式时通过 pkexec 请求管理员授权".to_string()),
        ("资源占用", "原生 GTK3 界面，无 Chromium / Electron 运行时，常驻内存仅数 MB 级".to_string()),
    ];
    for (i, (k, val)) in rows.iter().enumerate() { kv_row(&grid, i as i32, k, val); }
    ac.append(&grid);
    let note = lbl("说明：Windows 版联想电脑管家无法在 Linux 运行。本应用为自研 Linux 原生替代，在 ThinkPad 真机上提供电池养护、充电阈值、性能模式、温度风扇与硬件信息；在虚拟机/台式机上传感器项会显示不可用。"); note.set_wrap(true); note.style_context().add_class("note"); ac.append(&note);
    v.append(&ac);
    v
}

fn main() {
    if gtk::init().is_err() { eprintln!("无法初始化 GTK3 显示环境（请确认 DISPLAY / Wayland 已设置）"); std::process::exit(1); }
    let provider = CssProvider::new();
    provider.load_from_data(css::CSS.as_bytes()).unwrap_or_else(|e| eprintln!("CSS 警告：{}", e.message()));
    if let Some(screen) = gdk::Screen::default() { gtk::StyleContext::add_provider_for_screen(&screen, &provider, STYLE_PROVIDER_PRIORITY_APPLICATION); }
    let settings = load_settings();
    let data = collect();
    let win = gtk::Window::new(gtk::WindowType::Toplevel);
    win.set_decorated(false);
    win.set_title("ThinkPad 电脑管家");
    win.set_default_size(1080, 720);
    win.set_size_request(900, 600);

    // Overlay root
    let overlay = Overlay::new();
    let root = GBox::new(Orientation::Vertical, 0);

    // title bar
    let tb = EventBox::new(); tb.style_context().add_class("titlebar"); tb.set_size_request(-1, 38);
    let tbh = GBox::new(Orientation::Horizontal, 8); tbh.set_margin_start(12); tbh.set_margin_end(0);
    let logo = GBox::new(Orientation::Vertical, 0); logo.style_context().add_class("tb-logo"); logo.set_valign(Align::Center); logo.set_size_request(22, 22);
    let ll = lbl("TP"); ll.set_halign(Align::Center); ll.set_valign(Align::Center); logo.append(&ll);
    let tt = lbl("ThinkPad 电脑管家"); tt.style_context().add_class("tb-title");
    let tag = lbl("Linux 原生"); tag.style_context().add_class("tb-tag");
    let spacer = GBox::new(Orientation::Horizontal, 0); spacer.set_hexpand(true);
    let mkwin = |s: &str, cls: &str| { let l = lbl(s); l.set_halign(Align::Center); l.set_valign(Align::Center); l.set_hexpand(true); let b = Button::new(); b.set_child(Some(&l)); b.style_context().add_class("win-btn"); if !cls.is_empty() { b.style_context().add_class(cls); } b.set_size_request(44, 38); b };
    let bmin = mkwin("—", ""); let bmax = mkwin("▢", ""); let bclose = mkwin("✕", "close");
    let tb_right = GBox::new(Orientation::Horizontal, 0); tb_right.append(&bmin); tb_right.append(&bmax); tb_right.append(&bclose);
    tbh.append(&logo); tbh.append(&tt); tbh.append(&tag); tbh.append(&spacer); tbh.append(&tb_right);
    tb.set_child(Some(&tbh));
    { let w = win.clone(); tb.connect_button_press_event(move |_, ev| { if let Some(eb) = ev.downcast_ref::<gdk::EventButton>() { if eb.button() == 1 { if ev.event_type() == gdk::EventType::DoubleButtonPress { if w.is_maximized() { w.unmaximize(); } else { w.maximize(); } } else if ev.event_type() == gdk::EventType::ButtonPress { let (rx, ry) = eb.root(); w.begin_move_drag(1, rx as i32, ry as i32, eb.time()); } return glib::Propagation::Stop; } } glib::Propagation::Proceed }); }
    { let w = win.clone(); bmin.connect_clicked(move |_| w.iconify()); }
    { let w = win.clone(); bmax.connect_clicked(move |_| { if w.is_maximized() { w.unmaximize(); } else { w.maximize(); } }); }
    { let w = win.clone(); bclose.connect_clicked(move |_| w.close()); }
    root.append(&tb);

    // body
    let body = GBox::new(Orientation::Horizontal, 0); body.set_vexpand(true);
    let sidebar = GBox::new(Orientation::Vertical, 3); sidebar.style_context().add_class("sidebar"); sidebar.set_size_request(200, -1); sidebar.set_margin_top(14); sidebar.set_margin_bottom(12); sidebar.set_margin_start(10); sidebar.set_margin_end(10);
    let brand = GBox::new(Orientation::Horizontal, 9); brand.set_margin_start(4); brand.set_margin_bottom(10);
    let bi = GBox::new(Orientation::Vertical, 0); bi.style_context().add_class("brand-icon"); bi.set_valign(Align::Center); let bil = lbl("TP"); bil.set_halign(Align::Center); bil.set_valign(Align::Center); bi.append(&bil);
    let bt = GBox::new(Orientation::Vertical, 1); bt.append(&cls_wrap(&lbl("ThinkPad 管家"), "brand-name")); bt.append(&cls_wrap(&lbl("Linux 原生管理"), "brand-sub"));
    brand.append(&bi); brand.append(&bt); sidebar.append(&brand);
    let side_device = lbl(&if data.device.product.is_empty() { "Linux 原生管理".into() } else { data.device.product.clone() }); side_device.style_context().add_class("brand-sub"); side_device.set_margin_start(6); side_device.set_margin_bottom(8); side_device.set_ellipsize(gtk::pango::EllipsizeMode::End); sidebar.append(&side_device);

    let nav_items = [("home", "⌂", "首页"), ("battery", "🔋", "电池养护"), ("thermal", "🌀", "散热与性能"), ("hardware", "▣", "硬件信息"), ("autostart", "☰", "启动项"), ("settings", "⚙", "设置")];
    let mut nav: Vec<(String, Button)> = Vec::new();
    for (id, icon, name) in nav_items {
        let b = Button::new(); b.style_context().add_class("nav-item");
        let bh = GBox::new(Orientation::Horizontal, 10); bh.set_margin_start(4);
        let il = lbl(icon); il.set_size_request(20, -1); il.set_halign(Align::Center);
        let nl = lbl(name);
        bh.append(&il); bh.append(&nl); b.set_child(Some(&bh));
        nav.push((id.to_string(), b.clone()));
        sidebar.append(&b);
    }
    let sp2 = GBox::new(Orientation::Horizontal, 0); sp2.set_vexpand(true); sidebar.append(&sp2);
    let sc = GBox::new(Orientation::Vertical, 4); sc.style_context().add_class("side-card"); sc.set_margin_top(6);
    let sch = GBox::new(Orientation::Horizontal, 8); sch.set_margin_top(8); sch.set_margin_bottom(8); sch.set_margin_start(8); sch.set_margin_end(8);
    let sci = lbl("🛡"); sci.style_context().add_class("sc-ic");
    let sct = GBox::new(Orientation::Vertical, 1); sct.append(&cls_wrap(&lbl("本地原生管理"), "sc-title")); sct.append(&cls_wrap(&lbl("Rust · GTK3 · 不联网"), "sc-desc"));
    sch.append(&sci); sch.append(&sct); sc.append(&sch); sidebar.append(&sc);
    let ver = lbl("ThinkPad 管家 · v2.0.1"); ver.style_context().add_class("ver"); ver.set_halign(Align::Center); ver.set_margin_top(6); sidebar.append(&ver);
    body.append(&sidebar);

    let sw = ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>); sw.set_hexpand(true); sw.set_vexpand(true); sw.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    let page_box = GBox::new(Orientation::Vertical, 0); page_box.style_context().add_class("main"); page_box.set_hexpand(true);
    sw.set_child(Some(&page_box)); body.append(&sw);
    root.append(&body);
    overlay.set_child(Some(&root));

    let toast_box = GBox::new(Orientation::Horizontal, 0); toast_box.style_context().add_class("toast"); toast_box.set_halign(Align::Center); toast_box.set_valign(Align::End); toast_box.set_margin_bottom(26); toast_box.set_size_request(-1, 36);
    let toast_label = lbl(""); toast_box.set_child(Some(&toast_label)); toast_box.set_visible(false);
    // Overlay child needs layering; wrap toast box in fixed-aligned container
    let toast_layer = GBox::new(Orientation::Vertical, 0); toast_layer.set_halign(Align::Center); toast_layer.set_valign(Align::End); toast_layer.append(&toast_box);
    overlay.add_overlay(&toast_layer);
    win.set_child(Some(&overlay));

    let initial_page = "home";
    let app = Rc::new(RefCell::new(App { window: win.clone(), page_box: page_box.clone(), nav: nav.clone(), side_device, toast_box, toast_label, toast_seq: Rc::new(Cell::new(0)), data, page: initial_page.into(), settings, slider_val: None, last_refresh: Instant::now() }));
    for (id, b) in &nav {
        let a = app.clone(); let id2 = id.clone();
        b.connect_clicked(move |_| set_page(&a, &id2));
    }
    set_page(&app, "home");
    let w = win.clone(); win.connect_destroy(move |_| { let _ = &w; gtk::main_quit(); });
    win.show_all();
    app.borrow().toast_box.hide();

    // poll loop
    { let a = app.clone(); glib::timeout_add_local(Duration::from_millis(400), move || { let (ms, elapsed, page) = { let s = a.borrow(); (s.settings.interval_ms, s.last_refresh.elapsed(), s.page.clone()) }; if elapsed.as_millis() as u64 >= ms && page != "autostart" && page != "settings" { refresh(&a, false); } glib::ControlFlow::Continue }); }
    gtk::main();
}
