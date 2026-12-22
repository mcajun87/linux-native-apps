//! 签到中心 · Material You 3 / Material 3 Expressive 原生 GTK3 界面（纯 Rust，无 WebView）。
use super::{self as checkin, Account, CheckinData, EpicGame, RunResult};
use gtk::gdk;
use gtk::prelude::*;
use gtk::{
    Align, Box as GBox, Button, ComboBoxText, CssProvider, Dialog, Entry, Label, Orientation,
    PolicyType, ScrolledWindow, Window, WindowPosition, STYLE_PROVIDER_PRIORITY_APPLICATION,
};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::mpsc;
use std::time::Duration;

// 澎湃骨架（大标题 + 分区卡片）+ Material You 3 动态紫调色板 + M3 Expressive（大圆角、胶囊按钮、FAB、状态胶囊）
const CSS: &str = r#"
* { font-family: "Source Han Sans CN","Source Han Sans SC","Noto Sans CJK SC","DejaVu Sans",sans-serif; }
.ck-win { background-color: #F7F2FA; }
.ck-win label { color: #1D1B20; }
.ck-top { background-color: #F1EBF7; padding: 18px 24px 14px 24px; }
.ck-h1 { font-size: 28px; font-weight: 700; color: #4A1F6B; }
.ck-sub { font-size: 12.5px; color: #625B71; }
.ck-chip { border-radius: 999px; padding: 5px 14px; font-size: 12px; font-weight: 600; background-color: #EADDFF; color: #4F378B; }
.ck-chip.ok { background-color: #C8E6D0; color: #0F5223; }
.ck-chip.warn { background-color: #FFE0B2; color: #7A4100; }
.ck-chip.err { background-color: #FFDAD6; color: #93000A; }
.ck-chip.muted { background-color: #E7E0EC; color: #49454F; }
.ck-body { padding: 14px 20px 18px 20px; }
.ck-card { background-color: #FFFBFE; border-radius: 24px; padding: 16px 18px; border: 1px solid #EADDFF; }
.ck-card.tint { background-color: #F3EDF7; }
.ck-sec { font-size: 15px; font-weight: 700; color: #1D192B; }
.ck-meta { font-size: 12px; color: #625B71; }
.ck-name { font-size: 14.5px; font-weight: 700; color: #1D1B20; }
.ck-msg { font-size: 12px; color: #49454F; }
.ck-dot { font-size: 16px; }
.ck-btn { background-color: #E8DEF8; color: #1D192B; border: none; border-radius: 999px; padding: 8px 18px; min-height: 20px; font-size: 12.5px; font-weight: 600; box-shadow: none; }
.ck-btn:hover { background-color: #D8C9EE; }
.ck-btn.primary { background-image: linear-gradient(135deg, #6750A4, #9A7BD0); background-color: #6750A4; color: #FFFFFF; padding: 10px 24px; font-weight: 700; }
.ck-btn.primary:hover { background-image: linear-gradient(135deg, #5A4592, #8B6BC4); }
.ck-btn.tonal { background-color: #EADDFF; color: #4F378B; }
.ck-btn.danger { background-color: #FFDAD6; color: #93000A; }
.ck-btn.small { padding: 5px 13px; min-height: 16px; font-size: 11.5px; }
.ck-fab { background-image: linear-gradient(135deg, #6750A4, #B58BE8); background-color: #6750A4; color: #FFFFFF; border: none; border-radius: 18px; padding: 11px 22px; font-weight: 700; font-size: 13px; box-shadow: none; }
.ck-fab:hover { background-image: linear-gradient(135deg, #5A4592, #A57AD9); }
.ck-entry, .ck-win entry { background-color: #F3EDF7; color: #1D1B20; border: 1px solid #CAC4D0; border-radius: 14px; padding: 8px 12px; min-height: 22px; }
.ck-entry:focus { border-color: #6750A4; }
.ck-win combobox button { background-color: #F3EDF7; color: #1D1B20; border: 1px solid #CAC4D0; border-radius: 14px; padding: 6px 10px; min-height: 24px; }
.ck-win combobox button cellview { color: #1D1B20; }
.ck-scroll, .ck-scroll viewport { background-color: transparent; border: none; }
.ck-sep { background-color: #E7E0EC; min-height: 1px; }
.ck-row { background-color: #FFFBFE; border: 1px solid #EADDFF; border-radius: 20px; padding: 12px 14px; }
.ck-row.done { background-color: #F1F7F2; border-color: #CDE7D5; }
.ck-foot { background-color: #F1EBF7; padding: 8px 24px; font-size: 11.5px; color: #625B71; }
.ck-dialog { background-color: #F7F2FA; }
.ck-dialog entry { background-color: #FFFFFF; color: #1D1B20; border: 1px solid #CAC4D0; border-radius: 14px; padding: 8px 12px; min-height: 22px; }
.ck-dialog combobox button { background-color: #FFFFFF; color: #1D1B20; border: 1px solid #CAC4D0; border-radius: 14px; padding: 6px 10px; }
.ck-dialog combobox button cellview { color: #1D1B20; }
.ck-dialog label { color: #1D1B20; }
"#;

fn ensure_css() {
    use std::sync::Once;
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        if let Some(screen) = gdk::Screen::default() {
            let p = CssProvider::new();
            p.load_from_data(CSS.as_bytes()).unwrap_or_else(|e| eprintln!("签到中心样式警告：{}", e.message()));
            gtk::StyleContext::add_provider_for_screen(&screen, &p, STYLE_PROVIDER_PRIORITY_APPLICATION + 4);
        }
    });
}
fn lab(text: &str, class: &str) -> Label {
    let l = Label::new(Some(text));
    l.set_halign(Align::Start); l.set_xalign(0.0);
    if !class.is_empty() { for c in class.split_whitespace() { l.style_context().add_class(c); } }
    l
}
fn btn(text: &str, class: &str) -> Button {
    let b = Button::with_label(text);
    b.set_relief(gtk::ReliefStyle::None); b.set_focus_on_click(false); b.set_valign(Align::Center);
    for c in class.split_whitespace() { if !c.is_empty() { b.style_context().add_class(c); } }
    b
}
fn hbox(sp: i32) -> GBox { GBox::new(Orientation::Horizontal, sp) }
fn vbox(sp: i32) -> GBox { GBox::new(Orientation::Vertical, sp) }
fn spacer() -> GBox { let s = GBox::new(Orientation::Horizontal, 0); s.set_hexpand(true); s }
fn card(tint: bool) -> GBox { let c = vbox(8); c.style_context().add_class("ck-card"); if tint { c.style_context().add_class("tint"); } c }
fn clear(container: &GBox) { for w in container.children() { container.remove(&w); } }

fn outcome_chip(outcome: &str) -> (&'static str, &'static str) {
    match outcome {
        "claimed" => ("✓ 已签到", "ok"), "already_claimed" => ("● 今日已签", "ok"),
        "no_task" => ("— 无活动", "muted"), "not_yet" => ("◷ 未到时间", "warn"),
        "needs_login" => ("! 需登录", "err"), "failed" => ("✕ 失败", "err"),
        "dry-run" => ("◌ 干跑", "muted"), "" => ("○ 未运行", "muted"), _ => ("? 未知", "muted"),
    }
}

fn rebuild(body: &GBox, list: &GBox, status: &Label, epic_box: &GBox) {
    clear(list);
    let data = checkin::load();
    let total = data.accounts.len();
    let done = data.accounts.iter().filter(|a| a.last_day == checkin::beijing_day() && matches!(a.last_outcome.as_str(), "claimed" | "already_claimed")).count();
    status.set_text(&format!("今日已完成 {}/{} · 自动签到 {} · 每日 {}", done, total, if data.enabled { "已启用" } else { "已暂停" }, data.time));
    if data.accounts.is_empty() {
        let empty = card(true);
        let t = lab("还没有签到账号", "ck-sec");
        let m = lab("点左下角「＋ 添加账号」，选择服务并粘贴凭据。豆包可直接使用「豆包驿站」当前账号，留空凭据即可。支持多账号独立记账。", "ck-meta");
        m.set_line_wrap(true);
        empty.pack_start(&t, false, false, 0); empty.pack_start(&m, false, false, 0);
        list.pack_start(&empty, false, false, 0);
    }
    let mut providers_seen = Vec::new();
    for a in &data.accounts { if !providers_seen.contains(&a.provider) { providers_seen.push(a.provider.clone()); } }
    for pid in providers_seen {
        let sec = hbox(8);
        let meta = checkin::provider_meta(&pid);
        sec.pack_start(&lab(meta.name, "ck-sec"), false, false, 0);
        let cnt = data.accounts.iter().filter(|x| x.provider == pid).count();
        sec.pack_start(&lab(&format!("{} 个账号", cnt), "ck-meta"), false, false, 0);
        list.pack_start(&sec, false, false, 0);
        for a in data.accounts.iter().filter(|x| x.provider == pid) {
            let row = hbox(10);
            row.style_context().add_class("ck-row");
            if a.last_day == checkin::beijing_day() && matches!(a.last_outcome.as_str(), "claimed" | "already_claimed") { row.style_context().add_class("done"); }
            let dot = lab("", "ck-dot");
            dot.set_markup(&format!("<span foreground=\"{}\">●</span>", meta.color));
            row.pack_start(&dot, false, false, 0);
            let col = vbox(2); col.set_hexpand(true);
            let top = hbox(8);
            top.pack_start(&lab(&a.name, "ck-name"), false, false, 0);
            let state = if a.enabled { "" } else { "（已暂停）" };
            if !state.is_empty() { top.pack_start(&lab(state, "ck-meta"), false, false, 0); }
            let (txt, cls) = outcome_chip(if a.last_day == checkin::beijing_day() { a.last_outcome.as_str() } else { "" });
            let chip = lab(txt, &format!("ck-chip {}", cls));
            top.pack_start(&chip, false, false, 0);
            if a.streak > 0 { top.pack_start(&lab(&format!("连续 {} 天", a.streak), "ck-meta"), false, false, 0); }
            col.pack_start(&top, false, false, 0);
            let msg = if a.last_message.is_empty() { format!("凭据：{} · 等待首次运行", mask_cred(&a.credential)) } else { format!("{} · {}", a.last_day, a.last_message) };
            let ml = lab(&msg, "ck-msg"); ml.set_line_wrap(true); ml.set_max_width_chars(70);
            col.pack_start(&ml, false, false, 0);
            row.pack_start(&col, true, true, 0);
            let run_b = btn("立即签到", "ck-btn small tonal");
            let a2 = a.clone();
            let status2 = status.clone(); let list2 = list.clone(); let body2 = body.clone(); let epic2 = epic_box.clone();
            run_b.connect_clicked(move |_| {
                status2.set_text(&format!("正在为「{}」签到…", a2.name));
                let (tx, rx) = mpsc::channel::<Result<Vec<RunResult>, String>>();
                let id = a2.id.clone();
                std::thread::spawn(move || { let r = checkin::run_one_stored(&id, false).map(|x| vec![x]).ok_or_else(|| "账号不存在".to_string()); let _ = tx.send(r); });
                super::ui::poll_once(rx, status2.clone(), list2.clone(), body2.clone(), epic2.clone());
            });
            let del_b = btn("删除", "ck-btn small danger");
            let id = a.id.clone(); let name = a.name.clone();
            let status3 = status.clone(); let list3 = list.clone(); let body3 = body.clone(); let epic3 = epic_box.clone();
            del_b.connect_clicked(move |_| {
                let mut d = checkin::load(); d.accounts.retain(|x| x.id != id); let _ = checkin::save(&d);
                status3.set_text(&format!("已删除「{}」", name));
                rebuild(&body3, &list3, &status3, &epic3);
            });
            row.pack_start(&run_b, false, false, 0); row.pack_start(&del_b, false, false, 0);
            list.pack_start(&row, false, false, 0);
        }
    }
    // 最近记录
    if !data.history.is_empty() {
        let sec = lab(&format!("最近记录（{} 条）", data.history.len()), "ck-sec");
        list.pack_start(&sec, false, false, 2);
        for r in data.history.iter().rev().take(12) {
            let row = hbox(8);
            let (txt, cls) = outcome_chip(&r.outcome);
            let chip = lab(txt, &format!("ck-chip {}", cls));
            row.pack_start(&chip, false, false, 0);
            let l = lab(&format!("{} · {}（{}）{}", r.at, r.name, checkin::provider_meta(&r.provider).short, if r.points > 0 { format!(" +{}", r.points) } else { String::new() }), "ck-msg");
            l.set_line_wrap(true); l.set_max_width_chars(90);
            row.pack_start(&l, true, true, 0);
            list.pack_start(&row, false, false, 2);
        }
    }
    // Epic 区域初始提示
    clear(epic_box);
    epic_box.pack_start(&lab("点下方「刷新 Epic 免费游戏」查看 Epic 本周正在赠送的游戏（公共接口，无需登录）。", "ck-meta"), false, false, 0);
    list.show_all(); epic_box.show_all();
}

fn parse_hex_color(hex: &str) -> gdk::RGBA {
    let s = hex.trim_start_matches('#');
    if s.len() == 6 { if let (Ok(r), Ok(g), Ok(b)) = (u8::from_str_radix(&s[0..2], 16), u8::from_str_radix(&s[2..4], 16), u8::from_str_radix(&s[4..6], 16)) { return gdk::RGBA::new(r as f64 / 255.0, g as f64 / 255.0, b as f64 / 255.0, 1.0); } }
    gdk::RGBA::new(0.4, 0.31, 0.64, 1.0)
}
fn mask_cred(c: &str) -> String {
    let t = c.trim();
    if t.is_empty() { return "使用豆包驿站当前账号".into(); }
    if t.starts_with('{') { return "DIY JSON 已配置".into(); }
    let n = t.chars().count();
    if n <= 8 { "已配置（已隐藏）".into() } else { format!("已配置 · 尾号 {}", t.chars().skip(n - 4).collect::<String>()) }
}

/// 轮询后台线程直到拿到结果，然后刷新界面。
pub fn poll_once(rx: mpsc::Receiver<Result<Vec<RunResult>, String>>, status: Label, list: GBox, body: GBox, epic: GBox) {
    let now = std::time::Instant::now();
    gtk::glib::timeout_add_local(Duration::from_millis(120), move || {
        match rx.try_recv() {
            Ok(Ok(results)) => {
                let mut claimed = 0; let mut already = 0; let mut bad = 0;
                for r in &results { match r.outcome.as_str() { "claimed" => claimed += 1, "already_claimed" => already += 1, "failed" | "needs_login" => bad += 1, _ => {} } }
                let last = results.last().map(|r| format!("{}：{}", r.name, r.message)).unwrap_or_else(|| "没有可执行账号".into());
                rebuild(&body, &list, &status, &epic);
                status.set_text(&format!("本次：签到 {} · 已签 {} · 失败/需登录 {} · {}", claimed, already, bad, last));
                gtk::glib::ControlFlow::Break
            }
            Ok(Err(e)) => { status.set_text(&format!("操作失败：{}", e)); gtk::glib::ControlFlow::Break }
            Err(mpsc::TryRecvError::Empty) => { if now.elapsed().as_secs() > 75 { status.set_text("等待结果超时，请检查网络后重试"); gtk::glib::ControlFlow::Break } else { gtk::glib::ControlFlow::Continue } }
            Err(mpsc::TryRecvError::Disconnected) => { status.set_text("后台任务意外结束"); gtk::glib::ControlFlow::Break }
        }
    });
}
fn poll_epic(rx: mpsc::Receiver<Result<Vec<EpicGame>, String>>, epic: GBox, status: Label) {
    let now = std::time::Instant::now();
    gtk::glib::timeout_add_local(Duration::from_millis(150), move || {
        match rx.try_recv() {
            Ok(Ok(list)) => {
                clear(&epic);
                if list.is_empty() { epic.pack_start(&lab("当前没有 Epic 正在免费赠送的游戏（可能处于换周空档）。", "ck-meta"), false, false, 0); status.set_text("Epic 当前无免费游戏"); }
                else {
                    for g in &list {
                        let row = card(true);
                        let t = hbox(8);
                        t.pack_start(&lab(&g.title, "ck-name"), false, false, 0);
                        t.pack_start(&lab(&format!("价值 {} · 截止 {}", g.original_price, g.end), "ck-meta"), false, false, 0);
                        row.pack_start(&t, false, false, 0);
                        let d = lab(&g.description, "ck-msg"); d.set_line_wrap(true); d.set_max_width_chars(95); row.pack_start(&d, false, false, 0);
                        let u = lab(&g.url, "ck-meta"); u.set_selectable(true); row.pack_start(&u, false, false, 0);
                        epic.pack_start(&row, false, false, 0);
                    }
                    status.set_text(&format!("Epic 本周免费游戏 {} 款", list.len()));
                }
                epic.show_all();
                gtk::glib::ControlFlow::Break
            }
            Ok(Err(e)) => { clear(&epic); epic.pack_start(&lab(&format!("Epic 查询失败：{}", e), "ck-msg"), false, false, 0); epic.show_all(); status.set_text("Epic 查询失败（可能是网络限制）"); gtk::glib::ControlFlow::Break }
            Err(mpsc::TryRecvError::Empty) => { if now.elapsed().as_secs() > 30 { gtk::glib::ControlFlow::Break } else { gtk::glib::ControlFlow::Continue } }
            Err(mpsc::TryRecvError::Disconnected) => gtk::glib::ControlFlow::Break,
        }
    });
}

fn add_dialog(parent: &Window, body: GBox, list: GBox, status: Label, epic: GBox) {
    let dlg = Dialog::with_buttons(Some("添加签到账号"), Some(parent), gtk::DialogFlags::MODAL | gtk::DialogFlags::DESTROY_WITH_PARENT, &[("取消", gtk::ResponseType::Cancel), ("添加账号", gtk::ResponseType::Accept)]);
    dlg.set_default_size(520, -1);
    dlg.style_context().add_class("ck-dialog");
    dlg.content_area().style_context().add_class("ck-dialog");
    let area = dlg.content_area();
    area.set_spacing(8); area.set_margin_top(16); area.set_margin_bottom(10); area.set_margin_start(20); area.set_margin_end(20);
    let provs = checkin::providers();
    area.pack_start(&lab("选择服务", "ck-sec"), false, false, 0);
    let combo = ComboBoxText::new();
    for p in &provs { combo.append(Some(p.id), &format!("{}  ·  {}", p.name, p.short)); }
    combo.set_active(Some(0));
    area.pack_start(&combo, false, false, 0);
    let hint = lab(&checkin::provider_meta("doubao").hint, "ck-meta"); hint.set_line_wrap(true);
    area.pack_start(&hint, false, false, 2);
    area.pack_start(&lab("备注名", "ck-sec"), false, false, 0);
    let name_entry = Entry::new(); name_entry.set_placeholder_text(Some("例如：主号 / 小号")); name_entry.set_text("豆包主号");
    area.pack_start(&name_entry, false, false, 0);
    area.pack_start(&lab("凭据（仅保存在本机 0600 文件，不上传）", "ck-sec"), false, false, 0);
    let cred_entry = Entry::new(); cred_entry.set_placeholder_text(Some("Cookie / Token / PAT / AK,SK…")); cred_entry.set_visibility(true);
    area.pack_start(&cred_entry, false, false, 0);
    let hint2 = hint.clone();
    let name_auto = name_entry.clone();
    combo.connect_changed(move |c| {
        if let Some(id) = c.active_id() {
            let p = checkin::provider_meta(id.as_str());
            hint2.set_text(p.hint);
            let cur = name_auto.text().trim().to_string();
            if cur.is_empty() || cur.ends_with("主号") || cur.ends_with("账号") {
                name_auto.set_text(&format!("{}主号", p.name));
            }
        }
    });
    let resp = dlg.run();
    if resp == gtk::ResponseType::Accept {
        let pid = combo.active_id().map(|s| s.to_string()).unwrap_or_else(|| "doubao".into());
        let name = { let n = name_entry.text().trim().to_string(); if n.is_empty() { format!("{}账号", checkin::provider_meta(&pid).short) } else { n } };
        let cred = cred_entry.text().trim().to_string();
        if pid != "doubao" && cred.is_empty() { status.set_text("凭据不能为空（仅豆包可留空使用豆包驿站账号）"); dlg.close(); return; }
        if pid == "custom" && serde_json::from_str::<serde_json::Value>(&cred).is_err() { status.set_text("DIY 定义不是合法 JSON，请检查后再添加"); dlg.close(); return; }
        let mut d = checkin::load();
        d.accounts.push(Account { id: checkin::new_id(), provider: pid.clone(), name: name.clone(), credential: cred, enabled: true, last_outcome: String::new(), last_message: String::new(), last_points: 0, last_day: String::new(), streak: 0 });
        match checkin::save(&d) { Ok(_) => status.set_text(&format!("已添加「{}」（{}）", name, checkin::provider_meta(&pid).name)), Err(e) => status.set_text(&format!("保存失败：{}", e)) }
        rebuild(&body, &list, &status, &epic);
    }
    dlg.close();
}

fn build(parent: Option<&Window>) -> Window {
    ensure_css();
    let window = Window::new(gtk::WindowType::Toplevel);
    window.set_title("签到中心 · 豆包电脑版 v3.6.1");
    window.set_default_size(1160, 840);
    window.set_position(WindowPosition::Center);
    if let Some(p) = parent { window.set_transient_for(Some(p)); }
    window.style_context().add_class("ck-win");

    let root = vbox(0); root.style_context().add_class("ck-win");
    // 大标题头部（澎湃式大标题）
    let head = hbox(12); head.style_context().add_class("ck-top");
    let hcol = vbox(2);
    let title_row = hbox(10);
    title_row.pack_start(&lab("✓ 签到中心", "ck-h1"), false, false, 0);
    let ver = lab("dsh-checkin-all 1.5.12 语义 · Material You · 纯 Rust 原生", "ck-sub"); ver.set_valign(Align::Center); title_row.pack_start(&ver, false, false, 0);
    hcol.pack_start(&title_row, false, false, 0);
    let status = lab("准备中…", "ck-sub"); status.set_line_wrap(true); status.set_max_width_chars(100);
    hcol.pack_start(&status, false, false, 0);
    head.pack_start(&hcol, true, true, 0);
    let btn_all = btn("一键全部签到", "ck-fab"); btn_all.set_valign(Align::Center);
    head.pack_end(&btn_all, false, false, 0);
    root.pack_start(&head, false, false, 0);

    let sw = ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>);
    sw.set_policy(PolicyType::Never, PolicyType::Automatic); sw.set_vexpand(true); sw.style_context().add_class("ck-scroll");
    let body = vbox(12); body.set_margin_top(14); body.set_margin_bottom(16); body.set_margin_start(22); body.set_margin_end(22);
    body.set_valign(Align::Start);
    sw.add(&body); root.pack_start(&sw, true, true, 0);

    // 工具胶囊行
    let tools = hbox(8);
    let btn_add = btn("＋ 添加账号", "ck-fab");
    let btn_refresh = btn("刷新列表", "ck-btn tonal");
    let btn_epic = btn("刷新 Epic 免费游戏", "ck-btn");
    tools.pack_start(&btn_add, false, false, 0); tools.pack_start(&btn_refresh, false, false, 0); tools.pack_start(&btn_epic, false, false, 0);
    tools.pack_start(&spacer(), true, true, 0);
    let note = lab("凭据保存在本机 ~/.config/doubao-desktop/checkin.json（0600）", "ck-meta"); note.set_valign(Align::Center);
    tools.pack_end(&note, false, false, 0);
    body.pack_start(&tools, false, false, 0);

    // 账号列表卡
    let list_card = card(false);
    let list_head = hbox(8);
    list_head.pack_start(&lab("账号池", "ck-sec"), false, false, 0);
    list_head.pack_start(&lab("多账号逐个签到，单个失败不影响其他账号", "ck-meta"), false, false, 0);
    list_card.pack_start(&list_head, false, false, 0);
    let list = vbox(8); list_card.pack_start(&list, false, false, 0);
    body.pack_start(&list_card, false, false, 0);

    // Epic 卡
    let epic_card = card(true);
    let eh = hbox(8);
    eh.pack_start(&lab("Epic 每周免费游戏", "ck-sec"), false, false, 0);
    eh.pack_start(&lab("store-site 公共接口 · 按当前时间过滤正在赠送", "ck-meta"), false, false, 0);
    epic_card.pack_start(&eh, false, false, 0);
    let epic_box = vbox(8); epic_card.pack_start(&epic_box, false, false, 0);
    body.pack_start(&epic_card, false, false, 0);

    // 说明卡
    let about = card(false);
    about.pack_start(&lab("已内置 13 类服务", "ck-sec"), false, false, 0);
    let txt = lab("豆包 · WPS 灵犀 · 百度 DuMate · 讯飞 AStudio · Qoder 国内/国际 · Trae · 腾讯 WorkBuddy 国内/国际 · 商汤小浣熊 · 天翼 AI · 有道 LobsterAI · 华为云 CodeArts · DIY 自定义服务。\nMiniMax Code 与 OfficeAce 需要 OAuth 设备码 + DPoP 签名，暂未内置；签到逻辑与上游逐项对齐：北京时间判定、幂等已领识别、登录失效与无活动分别归类。", "ck-msg");
    txt.set_line_wrap(true); about.pack_start(&txt, false, false, 0);
    body.pack_start(&about, false, false, 0);

    let foot = lab(&format!("签到中心 v{} · 数据 ~/.config/doubao-desktop/checkin.json · 所有网络请求由本机 Rust 原生发出", checkin::CHECKIN_VERSION), "ck-foot");
    foot.style_context().add_class("ck-foot"); root.pack_start(&foot, false, false, 0);

    rebuild(&body, &list, &status, &epic_box);

    // 事件绑定
    {
        let status = status.clone(); let list = list.clone(); let body = body.clone(); let epic = epic_box.clone();
        btn_refresh.connect_clicked(move |_| { rebuild(&body, &list, &status, &epic); status.set_text("列表已刷新"); });
    }
    {
        let status = status.clone(); let list = list.clone(); let body = body.clone(); let epic = epic_box.clone();
        btn_all.connect_clicked(move |_| {
            status.set_text("正在依次为全部已启用账号签到（每账号最多约 25 秒超时），请稍候…");
            let (tx, rx) = mpsc::channel::<Result<Vec<RunResult>, String>>();
            std::thread::spawn(move || { let results = checkin::run_all(false); let _ = tx.send(Ok(results)); });
            poll_once(rx, status.clone(), list.clone(), body.clone(), epic.clone());
        });
    }
    {
        let win = window.clone(); let status = status.clone(); let list = list.clone(); let body = body.clone(); let epic = epic_box.clone();
        btn_add.connect_clicked(move |_| add_dialog(&win, body.clone(), list.clone(), status.clone(), epic.clone()));
    }
    {
        let status = status.clone(); let epic = epic_box.clone();
        btn_epic.connect_clicked(move |_| {
            status.set_text("正在查询 Epic 本周免费游戏…");
            clear(&epic); epic.pack_start(&lab("加载中…", "ck-meta"), false, false, 0);
            let (tx, rx) = mpsc::channel::<Result<Vec<EpicGame>, String>>();
            std::thread::spawn(move || { let _ = tx.send(checkin::epic_free_games()); });
            poll_epic(rx, epic.clone(), status.clone());
        });
    }
    window.add(&root);
    window.show_all();
    window
}

pub fn open_window(parent: Option<&Window>) {
    let w = build(parent);
    w.show_all();
    std::mem::forget(w);
}
pub fn run_standalone() {
    let w = build(None);
    w.show_all();
    gtk::main();
    drop(w);
}
