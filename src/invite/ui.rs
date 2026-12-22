//! 小豆邀请码中心 · Material You 3 / Material 3 Expressive 原生 GTK3 界面。
use super::{self as invite, CodesData, SummaryData};
use gtk::gdk;
use gtk::prelude::*;
use gtk::{Align, Box as GBox, Button, CssProvider, Label, Orientation, PolicyType, ScrolledWindow, Window, WindowPosition, STYLE_PROVIDER_PRIORITY_APPLICATION};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::mpsc;
use std::time::Duration;

const CSS: &str = r#"
* { font-family: "Source Han Sans CN","Source Han Sans SC","Noto Sans CJK SC","DejaVu Sans",sans-serif; }
.iv-win { background-color: #FFF8F2; }
.iv-win label { color: #201A17; }
.iv-top { background-image: linear-gradient(135deg, #FFE8D6, #FFD8E4 55%, #EADDFF); padding: 20px 26px 16px 26px; }
.iv-h1 { font-size: 28px; font-weight: 700; color: #5B2A0E; }
.iv-sub { font-size: 12.5px; color: #64544A; }
.iv-card { background-color: #FFFBF8; border-radius: 26px; padding: 16px 18px; border: 1px solid #F3D9C8; }
.iv-card.tint { background-color: #FFF0E8; border-color: #FFDCC8; }
.iv-card.purple { background-color: #F6EEFF; border-color: #E6D6FF; }
.iv-sec { font-size: 15px; font-weight: 700; color: #201A17; }
.iv-name { font-size: 15px; font-weight: 700; color: #2E1A0F; }
.iv-meta { font-size: 12px; color: #6E5D53; }
.iv-body { font-size: 12.5px; color: #4E4038; }
.iv-kpi { font-size: 26px; font-weight: 700; color: #8A3D12; }
.iv-kpi-l { font-size: 11.5px; color: #6E5D53; }
.iv-chip { border-radius: 999px; padding: 4px 12px; font-size: 11.5px; font-weight: 600; background-color: #FFE0CC; color: #8A3D12; }
.iv-chip.green { background-color: #D5F0DC; color: #0F5223; }
.iv-chip.purple { background-color: #EADDFF; color: #4F378B; }
.iv-chip.strike { background-color: #ECE5E0; color: #6E5D53; }
.iv-code { font-size: 22px; font-weight: 700; color: #4F378B; letter-spacing: 3px; }
.iv-btn { background-color: #F5DED0; color: #4A2A18; border: none; border-radius: 999px; padding: 8px 18px; min-height: 20px; font-size: 12.5px; font-weight: 600; box-shadow: none; }
.iv-btn:hover { background-color: #EFCFBC; }
.iv-btn.primary { background-image: linear-gradient(135deg, #8A3D12, #C25E27); background-color: #8A3D12; color: #FFFFFF; padding: 9px 20px; font-weight: 700; }
.iv-btn.primary:hover { background-image: linear-gradient(135deg, #75310C, #B04F1D); }
.iv-btn.purple { background-image: linear-gradient(135deg, #6750A4, #9A7BD0); background-color: #6750A4; color: #FFFFFF; font-weight: 700; }
.iv-btn.purple:hover { background-image: linear-gradient(135deg, #5A4592, #8B6BC4); }
.iv-btn.small { padding: 5px 13px; min-height: 16px; font-size: 11.5px; }
.iv-btn.dim { background-color: #EEE6E1; color: #8A7B72; }
.iv-scroll, .iv-scroll viewport { background-color: transparent; border: none; }
.iv-row { background-color: #FFFFFF; border: 1px solid #F0DED2; border-radius: 20px; padding: 10px 14px; }
.iv-foot { background-color: #FFF0E8; padding: 8px 26px; font-size: 11.5px; color: #6E5D53; }
.iv-act { border-bottom: 1px solid #F3E5DC; padding: 5px 2px; }
"#;

fn ensure_css() {
    use std::sync::Once;
    static ONCE: Once = Once::new();
    ONCE.call_once(|| { if let Some(screen) = gdk::Screen::default() {
        let p = CssProvider::new(); p.load_from_data(CSS.as_bytes()).unwrap_or_else(|e| eprintln!("邀请码中心样式警告：{}", e.message()));
        gtk::StyleContext::add_provider_for_screen(&screen, &p, STYLE_PROVIDER_PRIORITY_APPLICATION + 4);
    }});
}
fn lab(text: &str, class: &str) -> Label {
    let l = Label::new(Some(text)); l.set_halign(Align::Start); l.set_xalign(0.0);
    if !class.is_empty() { for c in class.split_whitespace() { l.style_context().add_class(c); } } l
}
fn btn(text: &str, class: &str) -> Button {
    let b = Button::with_label(text); b.set_relief(gtk::ReliefStyle::None); b.set_focus_on_click(false); b.set_valign(Align::Center);
    for c in class.split_whitespace() { if !c.is_empty() { b.style_context().add_class(c); } } b
}
fn hbox(sp: i32) -> GBox { GBox::new(Orientation::Horizontal, sp) }
fn vbox(sp: i32) -> GBox { GBox::new(Orientation::Vertical, sp) }
fn spacer() -> GBox { let s = GBox::new(Orientation::Horizontal, 0); s.set_hexpand(true); s }
fn card(tint: bool) -> GBox { let c = vbox(8); c.style_context().add_class("iv-card"); if tint { c.style_context().add_class("tint"); } c }
fn clear(container: &GBox) { for w in container.children() { container.remove(&w); } }
fn copy(text: &str) { gtk::Clipboard::get(&gdk::SELECTION_CLIPBOARD).set_text(text); }
fn open_url(url: &str) {
    if url.starts_with("https://") || url.starts_with("http://") {
        let _ = std::process::Command::new("xdg-open").arg(url).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn();
    }
}

fn kpi(value: &str, label: &str) -> GBox {
    let c = vbox(0);
    c.pack_start(&lab(value, "iv-kpi"), false, false, 0);
    c.pack_start(&lab(label, "iv-kpi-l"), false, false, 0);
    c
}

fn render_summary(box_: &GBox, d: &SummaryData) {
    clear(box_);
    let hero = hbox(0); hero.style_context().add_class("iv-card"); hero.style_context().add_class("purple");
    let left = vbox(3); left.set_hexpand(true);
    left.pack_start(&lab(&format!("{} 实时看板", d.site_name), "iv-sec"), false, false, 0);
    left.pack_start(&lab(&d.tagline, "iv-body"), false, false, 0);
    let meta = if d.updated_at.is_empty() { format!("数据源：{}", d.source) } else { format!("更新 {} · 数据源 {}", invite::fmt_time(&d.updated_at), d.source) };
    let m = lab(&meta, "iv-meta"); m.set_line_wrap(true); m.set_max_width_chars(70); left.pack_start(&m, false, false, 0);
    hero.pack_start(&left, true, true, 0);
    let krow = hbox(26);
    krow.pack_start(&kpi(&d.live_valid.to_string(), "实时有效码"), false, false, 0);
    krow.pack_start(&kpi(&d.live_remaining.to_string(), "剩余名额"), false, false, 0);
    krow.pack_start(&kpi(&d.live_activated.to_string(), "累计激活"), false, false, 0);
    krow.pack_start(&kpi(&d.live_returned.to_string(), "已归还"), false, false, 0);
    krow.pack_start(&kpi(&format!("{:.1}%", d.return_rate), "归还率"), false, false, 0);
    hero.pack_end(&krow, false, false, 0);
    box_.pack_start(&hero, false, false, 0);

    // 项目卡
    let sec = hbox(8);
    sec.pack_start(&lab(&format!("码池项目（{} 个）", d.projects.len()), "iv-sec"), false, false, 0);
    sec.pack_start(&lab("实时有效码 / 剩余名额 / 奖励说明", "iv-meta"), false, false, 0);
    box_.pack_start(&sec, false, false, 0);
    if d.projects.is_empty() {
        box_.pack_start(&lab("接口暂未返回项目列表。", "iv-meta"), false, false, 0);
    }
    for p in &d.projects {
        let row = hbox(12); row.style_context().add_class("iv-row");
        let col = vbox(3); col.set_hexpand(true);
        let top = hbox(8);
        top.pack_start(&lab(&p.name, "iv-name"), false, false, 0);
        if !p.badge.is_empty() { top.pack_start(&lab(&p.badge, "iv-chip purple"), false, false, 0); }
        top.pack_start(&lab(&format!("有效码 {} · 剩余名额 {}", p.valid_codes, p.remaining), "iv-chip green"), false, false, 0);
        if !p.reward_label.is_empty() { top.pack_start(&lab(&p.reward_label, "iv-chip"), false, false, 0); }
        col.pack_start(&top, false, false, 0);
        if !p.tagline.is_empty() { let t = lab(&p.tagline, "iv-body"); t.set_line_wrap(true); t.set_max_width_chars(72); col.pack_start(&t, false, false, 0); }
        let stat = lab(&format!("累计激活 {} · 完成归还 {} · 归还率 {:.1}%", p.total_activated, p.total_completed_returns, p.return_rate), "iv-meta");
        col.pack_start(&stat, false, false, 0);
        row.pack_start(&col, true, true, 0);
        let b_open = btn("打开领码页", "iv-btn primary small");
        if p.url.is_empty() { b_open.set_sensitive(false); }
        let u = p.url.clone(); b_open.connect_clicked(move |_| open_url(&u));
        row.pack_start(&b_open, false, false, 0);
        box_.pack_start(&row, false, false, 0);
    }
    // 最近动态
    if !d.activities.is_empty() {
        let sec = lab("最近动态", "iv-sec"); box_.pack_start(&sec, false, false, 2);
        let ac = card(true);
        for a in d.activities.iter().take(8) {
            let row = hbox(8); row.style_context().add_class("iv-act");
            let (cls, color) = match a.kind.as_str() { "return" => ("iv-chip green", ""), "claim" => ("iv-chip", ""), "donate" | "seed" => ("iv-chip purple", ""), _ => ("iv-chip strike", "") };
            row.pack_start(&lab(invite::activity_label(&a.kind), cls), false, false, 0);
            let text = { let who = if a.nickname.is_empty() { "匿名用户".to_string() } else { a.nickname.clone() }; let num = if a.number.is_empty() { String::new() } else { format!(" · 第 {} 号", a.number) }; format!("{}{} · {}", who, num, invite::fmt_time(&a.at)) };
            let l = lab(&text, "iv-body"); l.set_hexpand(true); row.pack_start(&l, true, true, 0);
            if a.shares > 0 { row.pack_start(&lab(&format!("分享 +{}", a.shares), "iv-meta"), false, false, 0); }
            ac.pack_start(&row, false, false, 0);
        }
        box_.pack_start(&ac, false, false, 0);
    }
    box_.show_all();
}

fn render_codes(box_: &GBox, d: &CodesData, status: &Label) {
    clear(box_);
    let head = hbox(8);
    let valid = d.codes.iter().filter(|c| !c.likely_expired).count();
    head.pack_start(&lab(&format!("小豆指南公开码池（{} 个，其中未标记过期 {} 个）", d.codes.len(), valid), "iv-sec"), false, false, 0);
    head.pack_start(&lab(&format!("更新 {} · {}", if d.updated_at.is_empty() { "未知".into() } else { invite::fmt_time(&d.updated_at) }, d.source), "iv-meta"), false, false, 0);
    box_.pack_start(&head, false, false, 0);
    if d.codes.is_empty() { box_.pack_start(&lab("当前没有公开邀请码，稍后刷新或打开领码页查看。", "iv-meta"), false, false, 0); box_.show_all(); return; }
    for c in d.codes.iter().take(40) {
        let row = hbox(12); row.style_context().add_class("iv-row");
        let code = lab(&c.code, "iv-code"); row.pack_start(&code, false, false, 0);
        let col = vbox(1); col.set_hexpand(true);
        let st = if c.likely_expired { lab("可能已过期", "iv-chip strike") } else { lab("可用候选", "iv-chip green") };
        let l1 = hbox(6); l1.pack_start(&st, false, false, 0); l1.pack_start(&lab(&format!("发现 {} · 过期 {}", invite::fmt_time(&c.found_at), invite::fmt_time(&c.expires_at)), "iv-meta"), false, false, 0);
        col.pack_start(&l1, false, false, 0);
        col.pack_start(&lab(&format!("赞 {} · 踩 {} · 一次性/限时，领取失败请刷新或到页面获取最新码", c.up, c.down), "iv-meta"), false, false, 0);
        row.pack_start(&col, true, true, 0);
        let b_copy = btn("复制邀请码", "iv-btn purple small");
        let cc = c.code.clone();
        b_copy.connect_clicked(move |_| copy(&cc));
        let b_open = btn("去领码", "iv-btn small");
        b_open.connect_clicked(move |_| open_url("https://xiaodou.jielidou.xyz/"));
        row.pack_start(&b_copy, false, false, 0); row.pack_start(&b_open, false, false, 0);
        box_.pack_start(&row, false, false, 0);
    }
    box_.show_all();
    status.set_text(&format!("已加载 {} 个公开邀请码", d.codes.len()));
}

enum Msg { Summary(Result<SummaryData, String>), Codes(Result<CodesData, String>), Both(Result<(SummaryData, CodesData), String>) }
fn spawn_load(tx: mpsc::Sender<Msg>) {
    std::thread::spawn(move || {
        let s = invite::fetch_summary();
        let c = invite::fetch_codes();
        match (s, c) { (Ok(s), Ok(c)) => { let _ = tx.send(Msg::Both(Ok((s, c)))); }, (s, c) => { let _ = tx.send(Msg::Summary(s)); let _ = tx.send(Msg::Codes(c)); } }
    });
}

fn build(parent: Option<&Window>) -> Window {
    ensure_css();
    let window = Window::new(gtk::WindowType::Toplevel);
    window.set_title("小豆邀请码中心 · 豆包电脑版 v3.6.0");
    window.set_default_size(1160, 840);
    window.set_position(WindowPosition::Center);
    if let Some(p) = parent { window.set_transient_for(Some(p)); }
    window.style_context().add_class("iv-win");

    let root = vbox(0); root.style_context().add_class("iv-win");
    // 大标题
    let head = hbox(14); head.style_context().add_class("iv-top");
    let hcol = vbox(2);
    let tr = hbox(10);
    tr.pack_start(&lab("小豆邀请码", "iv-h1"), false, false, 0);
    let ver = lab("接力豆实时看板 + 小豆指南公开码池 · Material You · 纯 Rust 原生", "iv-sub"); ver.set_valign(Align::Center); tr.pack_start(&ver, false, false, 0);
    hcol.pack_start(&tr, false, false, 0);
    let status = lab("正在获取实时数据…", "iv-sub"); status.set_line_wrap(true); status.set_max_width_chars(100);
    hcol.pack_start(&status, false, false, 0);
    head.pack_start(&hcol, true, true, 0);
    let btn_refresh = btn("刷新实时数据", "iv-btn purple"); btn_refresh.set_valign(Align::Center);
    head.pack_end(&btn_refresh, false, false, 0);
    root.pack_start(&head, false, false, 0);

    let sw = ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>);
    sw.set_policy(PolicyType::Never, PolicyType::Automatic); sw.set_vexpand(true); sw.style_context().add_class("iv-scroll");
    let body = vbox(12); body.set_margin_top(14); body.set_margin_bottom(16); body.set_margin_start(24); body.set_margin_end(24); body.set_valign(Align::Start);
    sw.add(&body); root.pack_start(&sw, true, true, 0);

    // 快捷入口胶囊行
    let links = hbox(8);
    let b_xd = btn("小豆领码页", "iv-btn primary small");
    b_xd.connect_clicked(move |_| open_url("https://xiaodou.jielidou.xyz/"));
    let b_muse = btn("MUSE 领码页", "iv-btn small");
    b_muse.connect_clicked(move |_| open_url("https://jielidou.xyz/muse"));
    let b_up = btn("up喵 领码页", "iv-btn small");
    b_up.connect_clicked(move |_| open_url("https://jielidou.xyz/upmiao"));
    let b_fg = btn("Epic / 免费福利", "iv-btn small");
    b_fg.connect_clicked(move |_| open_url("https://jielidou.xyz/free"));
    let b_guide = btn("小豆指南", "iv-btn small");
    b_guide.connect_clicked(move |_| open_url("https://www.xiaodouzhinan.com/"));
    let b_official = btn("官方小豆入口", "iv-btn small");
    b_official.connect_clicked(move |_| open_url("https://www.doubao.com/xiaodou/"));
    for b in [&b_xd, &b_muse, &b_up, &b_fg, &b_guide, &b_official] { links.pack_start(b, false, false, 0); }
    let note = lab("邀请码为一次性/限时码，仅供领取参考；请以官方页面为准", "iv-meta"); note.set_valign(Align::Center);
    links.pack_end(&note, false, false, 0);
    body.pack_start(&links, false, false, 0);

    let summary_box = vbox(10); body.pack_start(&summary_box, false, false, 0);
    // 加载占位
    let loading = card(true);
    loading.pack_start(&lab("正在连接 jielidou.xyz 与 xiaodouzhinan.com（实时接口，超时 20 秒，失败自动回退 GitHub 快照）…", "iv-body"), false, false, 0);
    summary_box.pack_start(&loading, false, false, 0);

    let codes_card = card(false); body.pack_start(&codes_card, false, false, 0);
    let codes_box = vbox(8); codes_card.pack_start(&codes_box, false, false, 0);
    codes_box.pack_start(&lab("等待加载公开码池…", "iv-meta"), false, false, 0);

    let about = card(false);
    about.pack_start(&lab("数据来源与说明", "iv-sec"), false, false, 0);
    let t = lab("① Ss-miao/xiaodou-codes：接力豆实时看板 https://jielidou.xyz/api/summary.json（实时有效码、剩余名额、项目码池、归还率、最近动态），仓库快照作为离线回退。\n② KEithwy1030/xiaodou-invite-code：小豆指南公开码池 https://www.xiaodouzhinan.com/api/codes（6 位一次性/48h 限时码、赞踩、过期标记），失败回退仓库 data/codes.json。\n本页仅做只读聚合展示与复制/跳转，不自动提交或领取邀请码，避免触发站点风控。", "iv-msg iv-body");
    t.set_line_wrap(true); about.pack_start(&t, false, false, 0);
    body.pack_start(&about, false, false, 0);

    let foot = lab(&format!("小豆邀请码中心 v{} · 实时接口只读聚合 · 纯 Rust + GTK3 · 无 WebView", invite::INVITE_VERSION), "iv-foot");
    foot.style_context().add_class("iv-foot"); root.pack_start(&foot, false, false, 0);

    let (tx, rx) = mpsc::channel::<Msg>();
    spawn_load(tx);
    let status_p = status.clone(); let summary_p = summary_box.clone(); let codes_p = codes_box.clone();
    let start = std::time::Instant::now();
    let rx_holder = Rc::new(RefCell::new(Some(rx)));
    gtk::glib::timeout_add_local(Duration::from_millis(150), move || {
        let rx_ref = rx_holder.borrow();
        let Some(rx) = rx_ref.as_ref() else { return gtk::glib::ControlFlow::Break; };
        loop {
            match rx.try_recv() {
                Ok(Msg::Both(Ok((s, c)))) => { render_summary(&summary_p, &s); render_codes(&codes_p, &c, &status_p); }
                Ok(Msg::Both(Err(_))) => {}
                Ok(Msg::Summary(Ok(s))) => render_summary(&summary_p, &s),
                Ok(Msg::Codes(Ok(c))) => render_codes(&codes_p, &c, &status_p),
                Ok(Msg::Summary(Err(e))) => { clear(&summary_p); summary_p.pack_start(&lab(&format!("实时看板获取失败：{}", e), "iv-body"), false, false, 0); summary_p.show_all(); status_p.set_text("实时看板获取失败，请刷新重试"); },
                Ok(Msg::Codes(Err(e))) => { clear(&codes_p); codes_p.pack_start(&lab(&format!("公开码池获取失败：{}", e), "iv-body"), false, false, 0); codes_p.show_all(); },
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => return gtk::glib::ControlFlow::Break,
            }
        }
        if start.elapsed().as_secs() > 55 { status_p.set_text("加载超时，请点击右上角「刷新实时数据」重试"); return gtk::glib::ControlFlow::Break; }
        gtk::glib::ControlFlow::Continue
    });
    // 重新加载按钮：直接开新线程并替换轮询
    {
        let status = status.clone(); let summary = summary_box.clone(); let codes = codes_box.clone();
        btn_refresh.connect_clicked(move |_| {
            status.set_text("正在刷新实时数据…");
            clear(&summary); let ld = card(true); ld.pack_start(&lab("正在连接实时接口…", "iv-body"), false, false, 0); summary.pack_start(&ld, false, false, 0); summary.show_all();
            clear(&codes); codes.pack_start(&lab("等待加载公开码池…", "iv-meta"), false, false, 0); codes.show_all();
            let (tx, rx) = mpsc::channel::<Msg>(); spawn_load(tx);
            let st = status.clone(); let su = summary.clone(); let co = codes.clone(); let t0 = std::time::Instant::now();
            let holder = Rc::new(RefCell::new(Some(rx)));
            gtk::glib::timeout_add_local(Duration::from_millis(150), move || {
                let rr = holder.borrow(); let Some(rx) = rr.as_ref() else { return gtk::glib::ControlFlow::Break; };
                loop { match rx.try_recv() {
                    Ok(Msg::Both(Ok((s, c)))) => { render_summary(&su, &s); render_codes(&co, &c, &st); }
                    Ok(Msg::Both(Err(_))) => {},
                    Ok(Msg::Summary(Ok(s))) => render_summary(&su, &s),
                    Ok(Msg::Codes(Ok(c))) => render_codes(&co, &c, &st),
                    Ok(Msg::Summary(Err(e))) => { clear(&su); su.pack_start(&lab(&format!("实时看板获取失败：{}", e), "iv-body"), false, false, 0); su.show_all(); },
                    Ok(Msg::Codes(Err(e))) => { clear(&co); co.pack_start(&lab(&format!("公开码池获取失败：{}", e), "iv-body"), false, false, 0); co.show_all(); },
                    Err(mpsc::TryRecvError::Empty) => break, Err(mpsc::TryRecvError::Disconnected) => return gtk::glib::ControlFlow::Break,
                }}
                if t0.elapsed().as_secs() > 55 { st.set_text("加载超时，请再次刷新"); return gtk::glib::ControlFlow::Break; }
                gtk::glib::ControlFlow::Continue
            });
        });
    }
    window.add(&root);
    window.show_all();
    window
}

pub fn open_window(parent: Option<&Window>) { let w = build(parent); w.show_all(); std::mem::forget(w); }
pub fn run_standalone() { let w = build(None); w.show_all(); gtk::main(); drop(w); }
