//! 豆包驿站 · dsh-doubao-dock 语义的纯 Rust GTK3 原生界面（不内嵌网页）。
//! 账号池 / 模型偏好 / 工作对话（流式思考）/ 签到 / 活动记录 / 签名桥诊断。

use super::store::{self, DockAccount, DockHandle};
use super::{client, login, store as st};
use gtk::gdk;
use gtk::prelude::*;
use gtk::{
    Align, Box as GBox, Button, CheckButton, ComboBoxText, CssProvider, Dialog, DialogFlags, Entry,
    Label, Orientation, PolicyType, ScrolledWindow, Stack, TextView, Window, WindowPosition, WindowType,
    STYLE_PROVIDER_PRIORITY_APPLICATION,
};
use std::cell::{Cell, RefCell};
use std::ops::Deref;
use std::rc::Rc;
use std::sync::mpsc;
use std::time::Duration;

const CSS: &str = r#"
* { font-family: "Source Han Sans CN","Source Han Sans SC","Noto Sans CJK SC","DejaVu Sans",sans-serif; }
.dc-win { background-color: #0d1017; }
.dc-win label { color: #e6ebf5; }
.dc-head { background-color: #111623; border-bottom: 1px solid #232b3d; padding: 10px 14px; }
.dc-brand { font-size: 16px; font-weight: 700; color: #ffffff; }
.dc-ver { font-size: 11px; color: #8b95a8; }
.dc-badge { background-color: #1a2130; border: 1px solid #2a3348; border-radius: 13px; padding: 3px 10px; color: #9fb0cc; font-size: 12px; }
.dc-tabs { background-color: #111623; border-bottom: 1px solid #232b3d; padding: 6px 12px; }
.dc-tab { background-color: transparent; border: none; border-radius: 8px; padding: 7px 14px; color: #9aa5b8; font-size: 13px; min-height: 18px; }
.dc-tab:hover { background-color: #1b2334; color: #ffffff; }
.dc-tab.active { background-color: #22304d; color: #ffffff; font-weight: 600; }
.dc-btn { background-color: #1a2130; border: 1px solid #2a3348; border-radius: 9px; padding: 6px 12px; min-height: 18px; color: #e6ebf5; font-size: 12.5px; }
.dc-btn:hover { background-color: #232d40; border-color: #3a4763; }
.dc-btn.primary { background-image: linear-gradient(135deg, #5b8cff, #7b5cff); border-color: #6c7cff; color: #ffffff; font-weight: 600; }
.dc-btn.danger { border-color: #59303a; color: #ff8b8b; }
.dc-btn.small { padding: 4px 9px; min-height: 16px; font-size: 11.5px; border-radius: 7px; }
.dc-card { background-color: #151a24; border: 1px solid #242c3d; border-radius: 12px; padding: 11px 12px; }
.dc-card-sel { border-color: #5b8cff; background-color: #161d2c; }
.dc-title { font-size: 13.5px; font-weight: 700; color: #ffffff; }
.dc-meta { font-size: 11.5px; color: #8b95a8; }
.dc-ok { color: #3ecf8e; } .dc-warn { color: #f5a524; } .dc-err { color: #ff7b7b; }
.dc-section { font-size: 12px; color: #8b95a8; }
.dc-entry, .dc-win entry { background-color: #0f141e; color: #e6ebf5; border: 1px solid #2a3348; border-radius: 8px; padding: 6px 9px; min-height: 20px; }
.dc-win textview, .dc-win textview text { background-color: #0f141e; color: #e6ebf5; font-size: 12.5px; }
.dc-win combobox button { background-color: #0f141e; color: #e6ebf5; border: 1px solid #2a3348; border-radius: 8px; padding: 4px 8px; min-height: 22px; }
.dc-win combobox button cellview { color: #e6ebf5; }
.dc-win checkbutton { color: #cfd6e4; }
.dc-win checkbutton label { color: #cfd6e4; }
.dc-scroll { background-color: transparent; }
.dc-footer { background-color: #0f131d; border-top: 1px solid #232b3d; padding: 6px 14px; color: #8b95a8; font-size: 11.5px; }
.dc-dlg { background-color: #141a26; }
.dc-dlg label { color: #e6ebf5; }
"#;

fn ensure_css() {
    use std::sync::Once;
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        if let Some(screen) = gdk::Screen::default() {
            let p = CssProvider::new();
            p.load_from_data(CSS.as_bytes()).unwrap_or_else(|e| eprintln!("驿站样式警告：{}", e.message()));
            gtk::StyleContext::add_provider_for_screen(&screen, &p, STYLE_PROVIDER_PRIORITY_APPLICATION + 2);
        }
    });
}

fn lab(text: &str, class: &str) -> Label {
    let l = Label::new(Some(text));
    l.set_halign(Align::Start);
    if !class.is_empty() { l.style_context().add_class(class); }
    l
}
fn btn(text: &str, class: &str) -> Button {
    let b = Button::with_label(text);
    b.set_relief(gtk::ReliefStyle::None);
    b.set_focus_on_click(false);
    b.style_context().add_class("dc-btn");
    for c in class.split_whitespace() { if !c.is_empty() { b.style_context().add_class(c); } }
    b
}
fn hbox(sp: i32) -> GBox { GBox::new(Orientation::Horizontal, sp) }
fn vbox(sp: i32) -> GBox { GBox::new(Orientation::Vertical, sp) }
fn scroll(child: &impl IsA<gtk::Widget>) -> ScrolledWindow {
    let sw = ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>);
    sw.set_policy(PolicyType::Never, PolicyType::Automatic);
    sw.set_vexpand(true);
    sw.style_context().add_class("dc-scroll");
    sw.add(child);
    sw
}

struct Ui {
    me: RefCell<std::rc::Weak<Ui>>,
    handle: DockHandle,
    window: Window,
    stack: Stack,
    tab_btns: Vec<(Button, String)>,
    acc_combo: ComboBoxText,
    route_combo: ComboBoxText,
    port_entry: Entry,
    bridge_lbl: Label,
    accounts_box: GBox,
    models_box: GBox,
    models_lbl: Label,
    checkin_box: GBox,
    auto_check: CheckButton,
    activity_box: GBox,
    chat_model: ComboBoxText,
    chat_effort: ComboBoxText,
    chat_think: CheckButton,
    chat_acc: ComboBoxText,
    chat_prompt: TextView,
    chat_think_view: TextView,
    chat_reply: TextView,
    chat_status: Label,
    footer: Label,
}

fn run(parent: Option<&Window>, handle: DockHandle) -> Window {
    ensure_css();
    let window = Window::new(gtk::WindowType::Toplevel);
    window.set_title("豆包驿站 · 豆包电脑版 v3.4.0");
    window.set_default_size(1180, 780);
    window.set_position(WindowPosition::Center);
    if let Some(p) = parent { window.set_transient_for(Some(p)); }
    window.style_context().add_class("dc-win");

    let root = vbox(0);
    root.style_context().add_class("dc-win");

    // Header
    let head = hbox(10);
    head.style_context().add_class("dc-head");
    let brand = lab("❖ 豆包驿站", "dc-brand");
    head.pack_start(&brand, false, false, 0);
    head.pack_start(&lab("dsh-doubao-dock 语义 · 纯 Rust 原生", "dc-ver"), false, false, 0);
    let spacer = GBox::new(Orientation::Horizontal, 0);
    spacer.set_hexpand(true);
    head.pack_start(&spacer, true, true, 0);
    let bridge_lbl = lab("签名桥：检测中…", "dc-badge");
    head.pack_start(&bridge_lbl, false, false, 0);
    let btn_diag = btn("诊断签名桥", "small");
    head.pack_start(&btn_diag, false, false, 0);
    root.pack_start(&head, false, false, 0);

    // Tabs
    let tabs = hbox(6);
    tabs.style_context().add_class("dc-tabs");
    let stack = Stack::new();
    stack.set_vexpand(true);
    stack.set_hexpand(true);
    let mut tab_btns: Vec<(Button, String)> = Vec::new();
    for (id, name) in [("accounts", "账号"), ("models", "模型"), ("chat", "对话"), ("checkin", "签到"), ("records", "记录"), ("settings", "传输")] {
        let b = Button::with_label(name);
        b.set_relief(gtk::ReliefStyle::None);
        b.set_focus_on_click(false);
        b.style_context().add_class("dc-tab");
        let st2 = stack.clone();
        let id2 = id.to_string();
        let btns_ref: Rc<RefCell<Vec<(Button, String)>>> = Rc::new(RefCell::new(Vec::new()));
        let _ = btns_ref;
        b.connect_clicked(move |_| { st2.set_visible_child_name(&id2); });
        tabs.pack_start(&b, false, false, 0);
        tab_btns.push((b, id.to_string()));
    }
    root.pack_start(&tabs, false, false, 0);

    // ---------------- Accounts page ----------------
    let acc_page = vbox(8);
    acc_page.set_margin_top(12); acc_page.set_margin_bottom(10); acc_page.set_margin_start(14); acc_page.set_margin_end(14);
    let acc_bar = hbox(7);
    let btn_add = btn("＋ 添加账号", "primary");
    let btn_login = btn("浏览器登录", "");
    let btn_export = btn("导出备份", "");
    let btn_import = btn("导入备份", "");
    let btn_check_all = btn("刷新全部", "");
    acc_bar.pack_start(&btn_add, false, false, 0);
    acc_bar.pack_start(&btn_login, false, false, 0);
    acc_bar.pack_start(&btn_check_all, false, false, 0);
    let sp = GBox::new(Orientation::Horizontal, 0); sp.set_hexpand(true); acc_bar.pack_start(&sp, true, true, 0);
    acc_bar.pack_start(&btn_export, false, false, 0);
    acc_bar.pack_start(&btn_import, false, false, 0);
    acc_page.pack_start(&acc_bar, false, false, 0);
    acc_page.pack_start(&lab("账号池：独立浏览器登录采集会话（Cookie、请求身份 query），可多账号切换；所有会话仅保存在本机 0600 权限的 dock.json 中。", "dc-meta"), false, false, 0);
    let accounts_box = vbox(8);
    accounts_box.set_margin_top(4);
    acc_page.pack_start(&scroll(&accounts_box), true, true, 0);
    stack.add_named(&acc_page, "accounts");

    // ---------------- Models page ----------------
    let model_page = vbox(8);
    model_page.set_margin_top(12); model_page.set_margin_bottom(10); model_page.set_margin_start(14); model_page.set_margin_end(14);
    let mbar = hbox(7);
    let btn_sync = btn("同步在线模型目录", "primary");
    let models_lbl = lab("尚未同步", "dc-meta");
    mbar.pack_start(&btn_sync, false, false, 0);
    mbar.pack_start(&models_lbl, false, false, 0);
    model_page.pack_start(&mbar, false, false, 0);
    model_page.pack_start(&lab("仅列出工作模式模型（default_mode=3 / 名称以「工作任务」开头）；偏好按当前账号保存。", "dc-meta"), false, false, 0);
    let models_box = vbox(7);
    models_box.set_margin_top(4);
    model_page.pack_start(&scroll(&models_box), true, true, 0);
    stack.add_named(&model_page, "models");

    // ---------------- Chat page ----------------
    let chat_page = vbox(7);
    chat_page.set_margin_top(10); chat_page.set_margin_bottom(10); chat_page.set_margin_start(14); chat_page.set_margin_end(14);
    let crow = hbox(7);
    let chat_acc = ComboBoxText::new();
    chat_acc.set_size_request(140, -1);
    let chat_model = ComboBoxText::new();
    chat_model.set_size_request(210, -1);
    let chat_effort = ComboBoxText::new();
    chat_effort.append(Some("3"), "低");
    chat_effort.append(Some("4"), "中");
    chat_effort.append(Some("5"), "高");
    chat_effort.set_active_id(Some("5"));
    let chat_think = CheckButton::with_label("深度思考");
    chat_think.set_active(true);
    let btn_new_chat = btn("新对话", "small");
    let btn_clear_chat = btn("清空显示", "small");
    crow.pack_start(&lab("账号", "dc-meta"), false, false, 0);
    crow.pack_start(&chat_acc, false, false, 0);
    crow.pack_start(&lab("模型", "dc-meta"), false, false, 0);
    crow.pack_start(&chat_model, false, false, 0);
    crow.pack_start(&lab("思考档位", "dc-meta"), false, false, 0);
    crow.pack_start(&chat_effort, false, false, 0);
    crow.pack_start(&chat_think, false, false, 0);
    let csp = GBox::new(Orientation::Horizontal, 0); csp.set_hexpand(true); crow.pack_start(&csp, true, true, 0);
    crow.pack_start(&btn_new_chat, false, false, 0);
    crow.pack_start(&btn_clear_chat, false, false, 0);
    chat_page.pack_start(&crow, false, false, 0);
    let chat_status = lab("就绪。发送后通过签名桥/直连请求工作模式 SSE，思考过程与正文分栏实时显示。", "dc-meta");
    chat_page.pack_start(&chat_status, false, false, 0);
    let think_title = lab("思考过程", "dc-section");
    chat_page.pack_start(&think_title, false, false, 0);
    let chat_think_view = TextView::new();
    chat_think_view.set_editable(false);
    chat_think_view.set_wrap_mode(gtk::WrapMode::WordChar);
    chat_think_view.set_size_request(-1, 150);
    let think_sw = scroll(&chat_think_view);
    chat_page.pack_start(&think_sw, false, true, 0);
    let reply_title = lab("回答正文", "dc-section");
    chat_page.pack_start(&reply_title, false, false, 0);
    let chat_reply = TextView::new();
    chat_reply.set_editable(false);
    chat_reply.set_wrap_mode(gtk::WrapMode::WordChar);
    let reply_sw = scroll(&chat_reply);
    chat_page.pack_start(&reply_sw, true, true, 0);
    let prow = hbox(7);
    let prompt_scroll = ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>);
    prompt_scroll.set_policy(PolicyType::Never, PolicyType::Automatic);
    prompt_scroll.set_size_request(-1, 78);
    prompt_scroll.set_hexpand(true);
    let chat_prompt = TextView::new();
    chat_prompt.set_wrap_mode(gtk::WrapMode::WordChar);
    prompt_scroll.add(&chat_prompt);
    let btn_send = btn("发送 ▶", "primary");
    prow.pack_start(&prompt_scroll, true, true, 0);
    prow.pack_start(&btn_send, false, false, 0);
    chat_page.pack_start(&prow, false, false, 0);
    stack.add_named(&chat_page, "chat");

    // ---------------- Checkin page ----------------
    let ck_page = vbox(8);
    ck_page.set_margin_top(12); ck_page.set_margin_bottom(10); ck_page.set_margin_start(14); ck_page.set_margin_end(14);
    let ck_bar = hbox(8);
    let btn_ck_all = btn("一键签到全部账号", "primary");
    let btn_ck_query = btn("只读查询今日状态", "");
    let auto_check = CheckButton::with_label("每日 09:00 后自动签到（后台线程）");
    ck_bar.pack_start(&btn_ck_all, false, false, 0);
    ck_bar.pack_start(&btn_ck_query, false, false, 0);
    ck_bar.pack_start(&auto_check, false, false, 0);
    ck_page.pack_start(&ck_bar, false, false, 0);
    ck_page.pack_start(&lab("签到对应上游活动 pc_incentive_task_mvp_v3（daily_signin）。奖励发放失败会明确标记 failed，不计为成功。", "dc-meta"), false, false, 0);
    let checkin_box = vbox(7);
    checkin_box.set_margin_top(4);
    ck_page.pack_start(&scroll(&checkin_box), true, true, 0);
    stack.add_named(&ck_page, "checkin");

    // ---------------- Records page ----------------
    let rec_page = vbox(8);
    rec_page.set_margin_top(12); rec_page.set_margin_bottom(10); rec_page.set_margin_start(14); rec_page.set_margin_end(14);
    let rbar = hbox(7);
    let btn_rec_refresh = btn("刷新记录", "small");
    rbar.pack_start(&lab("活动记录（最多保留 200 条：账号检查、模型测试、工作对话、签到等）", "dc-meta"), true, true, 0);
    rbar.pack_start(&btn_rec_refresh, false, false, 0);
    rec_page.pack_start(&rbar, false, false, 0);
    let activity_box = vbox(6);
    rec_page.pack_start(&scroll(&activity_box), true, true, 0);
    stack.add_named(&rec_page, "records");

    // ---------------- Transport / settings page ----------------
    let set_page = vbox(10);
    set_page.set_margin_top(14); set_page.set_margin_bottom(12); set_page.set_margin_start(16); set_page.set_margin_end(16);
    set_page.pack_start(&lab("传输与接口", "dc-title"), false, false, 0);
    let srow1 = hbox(8);
    srow1.pack_start(&lab("传输模式", "dc-meta"), false, false, 0);
    let route_combo = ComboBoxText::new();
    route_combo.append(Some("auto"), "auto · 有官方客户端签名桥则走桥，否则直连兼容");
    route_combo.append(Some("bridge"), "bridge · 严格签名桥（CDP 连接官方客户端，不做直连回退）");
    route_combo.append(Some("direct"), "direct · 仅直连（Linux 无官方客户端时使用）");
    route_combo.set_active_id(Some("auto"));
    srow1.pack_start(&route_combo, true, true, 0);
    set_page.pack_start(&srow1, false, false, 0);
    let srow2 = hbox(8);
    srow2.pack_start(&lab("签名桥调试端口", "dc-meta"), false, false, 0);
    let port_entry = Entry::new();
    port_entry.set_text("9222");
    port_entry.set_width_chars(8);
    srow2.pack_start(&port_entry, false, false, 0);
    let srow2b = hbox(8);
    let bp = btn("保存传输设置", "primary");
    let btn_diag2 = btn("诊断签名桥", "");
    srow2b.pack_start(&bp, false, false, 0);
    srow2b.pack_start(&btn_diag2, false, false, 0);
    set_page.pack_start(&srow2, false, false, 0);
    set_page.pack_start(&srow2b, false, false, 0);
    set_page.pack_start(&lab("说明：上游 dsh-doubao-dock 所有业务请求默认必须走签名桥（由本机官方 Windows 客户端的页面 fetch 自动加签名）。\nLinux 原生版为了在无官方客户端的环境可用，提供 auto（默认：探测到 9222 签名桥即走桥，否则直连兼容）与 direct。\n若账号被风控（710022004 / verify / 限流 / 受限），请切到本机真实豆包客户端签名桥，或到官方页面完成验证后再试。\n上游账号备份格式（dsh-doubao-dock.accounts version 1）可直接导入导出；Cookie 明文保存，请妥善保管本机文件。", "dc-meta"), false, false, 0);
    stack.add_named(&set_page, "settings");

    root.pack_start(&stack, true, true, 0);
    let footer = lab("", "dc-footer");
    footer.set_hexpand(true);
    root.pack_start(&footer, false, false, 0);
    window.add(&root);

    let ui = Rc::new(Ui {
        me: RefCell::new(std::rc::Weak::new()),
        handle, window: window.clone(), stack, tab_btns,
        acc_combo: chat_acc.clone(), route_combo: route_combo.clone(), port_entry: port_entry.clone(), bridge_lbl,
        accounts_box, models_box, models_lbl, checkin_box, auto_check: auto_check.clone(),
        activity_box, chat_model, chat_effort, chat_think: chat_think.clone(),
        chat_acc, chat_prompt, chat_think_view, chat_reply, chat_status, footer,
    });
    ui.me.replace(Rc::downgrade(&ui));
    // 除顶部账号切换外的顶部控件不需要额外字段；保持 header 按钮事件在下面绑定
    let _ = &btn_add; let _ = &btn_login; let _ = &btn_export; let _ = &btn_import; let _ = &btn_check_all;
    let _ = &btn_sync; let _ = &btn_new_chat; let _ = &btn_clear_chat; let _ = &btn_send;
    let _ = &btn_ck_all; let _ = &btn_ck_query; let _ = &btn_rec_refresh; let _ = &bp; let _ = &btn_diag; let _ = &btn_diag2;

    // --- tab switching classes ---
    for (b, id) in ui.tab_btns.iter() {
        let s = ui.stack.clone();
        let all: Vec<Button> = ui.tab_btns.iter().map(|(x, _)| x.clone()).collect();
        let idc = id.clone();
        let b2 = b.clone();
        b.connect_clicked(move |_| {
            s.set_visible_child_name(&idc);
            for x in &all { x.style_context().remove_class("active"); }
            b2.style_context().add_class("active");
        });
    }
    if let Some((b, _)) = ui.tab_btns.first() { b.style_context().add_class("active"); }

    bind_account_page(&ui, btn_add, btn_login, btn_export, btn_import, btn_check_all);
    bind_models_page(&ui, btn_sync);
    bind_chat_page(&ui, btn_new_chat, btn_clear_chat, btn_send);
    bind_checkin_page(&ui, btn_ck_all, btn_ck_query);
    bind_records(&ui, btn_rec_refresh);
    bind_settings(&ui, bp, btn_diag.clone(), btn_diag2, btn_diag);
    refresh_all(&ui);
    set_footer(&ui, "就绪 · 豆包驿站原生模块 v3.4.0（账号、模型、对话、签到数据存于本机 dock.json）");

    window.show_all();
    ui.window.clone()
}

pub fn open_window(parent: Option<&Window>, handle: DockHandle) {
    // Gtk 窗口在 Rust 包装释放后会被销毁；保留引用直至窗口关闭
    let w = run(parent, handle);
    w.show_all();
    std::mem::forget(w);
}

pub fn run_standalone(handle: DockHandle) {
    let w = run(None, handle);
    w.show_all();
    gtk::main();
    drop(w);
}

fn rc(ui: &Ui) -> Rc<Ui> { ui.me.borrow().upgrade().unwrap_or_else(|| panic!("dock ui gone")) }
fn set_footer(ui: &Ui, msg: &str) { ui.footer.set_text(msg); }
fn set_bridge_text(ui: &Ui, txt: &str) { ui.bridge_lbl.set_text(txt); }

fn refresh_all(ui: &Ui) {
    refresh_accounts(&ui);
    refresh_models(&ui);
    refresh_chat_selectors(&ui);
    refresh_checkin(&ui);
    refresh_records(&ui);
    refresh_settings(&ui);
    refresh_bridge(ui, false);
}

fn refresh_bridge(ui: &Ui, toast: bool) {
    let diag = login::bridge_diag(&ui.handle);
    let (short, long) = match diag.state.as_str() {
        "ready" => ("签名桥：已就绪", format!("签名桥可用：{}", diag.message)),
        "client-not-running" => ("签名桥：客户端未运行", format!("未发现调试端口：{}", diag.message)),
        "debug-port-off" => ("签名桥：未开启调试端口", format!("官方客户端未开启调试端口：{}", diag.message)),
        "port-foreign" => ("签名桥：端口被占用", format!("端口上不是豆包官方客户端：{}", diag.message)),
        _ => ("签名桥：探测失败", format!("签名桥探测失败：{}", diag.message)),
    };
    set_bridge_text(ui, short);
    if toast { set_footer(&ui, &long); }
}

fn refresh_settings(ui: &Ui) {
    let d = ui.handle.data.lock().unwrap();
    ui.route_combo.set_active_id(Some(if d.settings.bridge_mode.is_empty() { "auto" } else { &d.settings.bridge_mode }));
    ui.port_entry.set_text(&d.settings.bridge_port.to_string());
    ui.auto_check.set_active(d.settings.auto_checkin);
}

fn refresh_accounts(ui: &Ui) {
    for c in ui.accounts_box.children() { ui.accounts_box.remove(&c); }
    let (accounts, selected_id, mode) = {
        let d = ui.handle.data.lock().unwrap();
        (d.accounts.clone(), d.selected_account.clone(), d.settings.bridge_mode.clone())
    };
    if accounts.is_empty() {
        let empty = lab("还没有账号。点击「添加账号」打开独立浏览器登录并采集会话，或导入账号备份。", "dc-meta");
        empty.set_margin_top(30);
        ui.accounts_box.pack_start(&empty, false, false, 0);
    }
    let first_acc_id = accounts.first().map(|a| a.id.clone()).unwrap_or_default();
    for acc in accounts {
        let is_sel = acc.id == selected_id || (selected_id.is_empty() && first_acc_id == acc.id);
        let card = vbox(4);
        card.style_context().add_class("dc-card");
        if is_sel { card.style_context().add_class("dc-card-sel"); }
        let top = hbox(7);
        top.pack_start(&lab(&format!("{}{}", if is_sel { "● " } else { "" }, acc.name), "dc-title"), false, false, 0);
        if !acc.nickname.is_empty() { top.pack_start(&lab(&format!("（{}）", acc.nickname), "dc-meta"), false, false, 0); }
        let badge = if acc.logged_in && acc.last_error.is_empty() { "已登录" } else if !acc.last_error.is_empty() { "异常" } else { "未核验" };
        top.pack_start(&lab(badge, if badge == "异常" { "dc-err" } else { "dc-ok" }), false, false, 0);
        let meta = lab(&format!("userId {} · 平台 {} · 更新 {} · 登录 {}", if acc.user_id.is_empty() { "—" } else { &acc.user_id }, acc.platform,
            if acc.quota_updated_at > 0 { fmt_ts(acc.quota_updated_at) } else { "—".into() },
            if acc.login_at > 0 { fmt_ts(acc.login_at) } else { "—".into() }), "dc-meta");
        top.pack_start(&meta, true, true, 0);
        if !is_sel {
            let b = btn("设为当前", "small");
            let ui = rc(ui);
            let h = ui.handle.clone(); let id = acc.id.clone();
            b.connect_clicked(move |_| { let _ = h.select_account(&id); refresh_accounts(&ui); refresh_models(&ui); refresh_checkin(&ui); set_footer(&ui, "已切换当前账号"); });
            top.pack_start(&b, false, false, 0);
        }
        let bck = btn("检查", "small");
        { let ui = rc(ui); let h = ui.handle.clone(); let id = acc.id.clone(); bck.connect_clicked(move |_| {
            set_footer(&ui, "正在核验身份、额度与签到状态…");
            match client::check_account(&h, &id, true) { Ok(a) => set_footer(&ui, &format!("检查成功：{} · 积分 {} · 套餐 {}", a.name, fmt_credit(a.credits), if a.plan_name.is_empty() { "—" } else { &a.plan_name })), Err(e) => set_footer(&ui, &format!("检查失败 [{}] {} · {}", e.code, e.message, e.suggestion())) }
            refresh_accounts(&ui); refresh_checkin(&ui); refresh_records(&ui); refresh_chat_selectors(&ui);
        }); }
        top.pack_start(&bck, false, false, 0);
        let bq = btn("刷新额度", "small");
        { let ui = rc(ui); let h = ui.handle.clone(); let a2 = acc.clone(); bq.connect_clicked(move |_| {
            match client::refresh_quota(&h, &a2) { Ok(_) => set_footer(&ui, "额度已刷新"), Err(e) => set_footer(&ui, &format!("额度刷新失败 [{}] {} · {}", e.code, e.message, e.suggestion())) }
            refresh_accounts(&ui);
        }); }
        top.pack_start(&bq, false, false, 0);
        let bdel = btn("删除", "small danger");
        { let ui = rc(ui); let h = ui.handle.clone(); let id = acc.id.clone(); let name = acc.name.clone(); bdel.connect_clicked(move |_| {
            let _ = h.remove_account(&id); set_footer(&ui, &format!("已删除账号 {}", name));
            refresh_accounts(&ui); refresh_models(&ui); refresh_checkin(&ui); refresh_chat_selectors(&ui); refresh_records(&ui);
        }); }
        top.pack_start(&bdel, false, false, 0);
        card.pack_start(&top, false, false, 0);
        let quota = lab(&format!("套餐 {} · 可用积分 {} · 7 天内到期 {} · 签到 {} · 传输 {}", if acc.plan_name.is_empty() { "—" } else { &acc.plan_name }, fmt_credit(acc.credits), fmt_credit(acc.expiring),
            match acc.checkin_status.as_str() { "already" => "今日已签", "done" => "今日签到成功", "pending" => "今日未签", "failed" => "签到异常", "unavailable" => "无签到活动", _ => "未查询" },
            mode), "dc-meta");
        card.pack_start(&quota, false, false, 0);
        if !acc.windows.is_empty() {
            let mut parts = Vec::new();
            for w in &acc.windows {
                let mut s = w.name.clone();
                if let Some(t) = w.total { s.push_str(&format!(" {}/{}", fmt_credit(w.remaining), fmt_credit(Some(t)))); }
                if !w.reset_at.is_empty() { s.push_str(&format!("（{} 重置）", w.reset_at)); }
                parts.push(s);
            }
            card.pack_start(&lab(&format!("额度窗口：{}", parts.join("；")), "dc-meta"), false, false, 0);
        }
        if !acc.last_error.is_empty() { card.pack_start(&lab(&format!("最近错误：{}", acc.last_error), "dc-err"), false, false, 0); }
        ui.accounts_box.pack_start(&card, false, false, 0);
    }
    ui.accounts_box.show_all();
}

fn fmt_credit(v: Option<f64>) -> String { v.map(|x| if (x.fract()).abs() < 0.005 { format!("{:.0}", x) } else { format!("{:.1}", x) }).unwrap_or_else(|| "—".into()) }
fn fmt_ts(secs: i64) -> String {
    use chrono::TimeZone;
    chrono::Local.timestamp_opt(secs, 0).single().map(|t| t.format("%m-%d %H:%M").to_string()).unwrap_or_else(|| "—".into())
}

fn sync_models_action(ui: &Ui) {
    let Some(acc) = ui.handle.selected() else { set_footer(&ui, "请先添加并选择账号"); return; };
    set_footer(&ui, "正在同步工作模型目录…");
    match client::sync_models(&ui.handle, &acc) {
        Ok(ms) => set_footer(&ui, &format!("模型目录已同步：{} 个", ms.len())),
        Err(e) => set_footer(&ui, &format!("同步模型失败 [{}] {} · {}", e.code, e.message, e.suggestion())),
    }
    refresh_models(&ui); refresh_chat_selectors(&ui); refresh_records(&ui);
}

fn refresh_models(ui: &Ui) {
    for c in ui.models_box.children() { ui.models_box.remove(&c); }
    let sel = ui.handle.selected();
    let (models, synced) = { let d = ui.handle.data.lock().unwrap(); (d.models.clone(), d.models_synced_at) };
    ui.models_lbl.set_text(&format!("上次同步：{} · 共 {} 个模型{}", if synced > 0 { fmt_ts(synced) } else { "从未同步".into() }, models.len(),
        sel.as_ref().map(|a| format!(" · 当前账号 {}", a.name)).unwrap_or_default()));
    if models.is_empty() {
        let l = lab("模型目录为空。请先添加账号，然后点击「同步在线模型目录」。", "dc-meta");
        l.set_margin_top(24);
        ui.models_box.pack_start(&l, false, false, 0);
        ui.models_box.show_all();
        return;
    }
    let acc = sel.unwrap_or_default();
    for m in &models {
        let pref = acc.prefs(m);
        let card = vbox(3);
        card.style_context().add_class("dc-card");
        let row = hbox(7);
        row.pack_start(&lab(&m.name, "dc-title"), false, false, 0);
        if !m.badge.is_empty() { row.pack_start(&lab(&m.badge, "dc-badge"), false, false, 0); }
        if m.subscription_required { row.pack_start(&lab("订阅专享", "dc-warn"), false, false, 0); }
        row.pack_start(&lab(&format!("{} · {} · 上下文 {}k", m.id, m.model_item_key, m.context_window / 1000), "dc-meta"), true, true, 0);
        card.pack_start(&row, false, false, 0);
        let row2 = hbox(9);
        let chk_en = CheckButton::with_label("启用"); chk_en.set_active(pref.enabled);
        let chk_img = CheckButton::with_label("图片"); chk_img.set_active(pref.images);
        let chk_rs = CheckButton::with_label("思考能力"); chk_rs.set_active(pref.reasoning);
        row2.pack_start(&chk_en, false, false, 0);
        row2.pack_start(&chk_img, false, false, 0);
        row2.pack_start(&chk_rs, false, false, 0);
        let eff = ComboBoxText::new();
        if m.reasoning_levels.is_empty() {
            eff.append(Some("none"), "无档位");
            eff.set_active_id(Some("none"));
        } else {
            for lv in &m.reasoning_levels { eff.append(Some(&lv.id), &format!("{} ({})", lv.name, lv.id)); }
            let cur_eff = if pref.reasoning_effort.is_empty() { m.default_effort.clone() } else { pref.reasoning_effort.clone() };
            eff.set_active_id(Some(&cur_eff));
        }
        row2.pack_start(&lab("默认档位", "dc-meta"), false, false, 0);
        row2.pack_start(&eff, false, false, 0);
        let bsave = btn("保存偏好", "small primary");
        {
            let ui = rc(ui);
            let h = ui.handle.clone(); let mid = m.id.clone(); let mi = m.clone(); let ac = acc.clone();
            let en = chk_en.clone(); let im = chk_img.clone(); let rs = chk_rs.clone(); let ef = eff.clone();
            bsave.connect_clicked(move |_| {
                let effort = ef.active_id().map(|s| s.to_string()).unwrap_or_default();
                let p = st::ModelPref { enabled: en.is_active(), images: im.is_active(), reasoning: rs.is_active(), reasoning_effort: effort.clone(), context_window: mi.context_window };
                if !ac.id.is_empty() {
                    let _ = h.update_account(&ac.id, |a| { a.model_prefs.insert(mid.clone(), p.clone()); });
                }
                { let mut d = h.data.lock().unwrap();
                  if let Some(x) = d.models.iter_mut().find(|x| x.id == mid) { x.enabled = p.enabled; x.images = p.images; x.reasoning = p.reasoning; x.default_effort = effort; }
                }
                h.save_now();
                set_footer(&ui, &format!("已保存 {} 的偏好", mi.name));
                refresh_chat_selectors(&ui);
            });
        }
        row2.pack_start(&bsave, false, false, 0);
        let bt = btn("测试模型", "small");
        {
            let ui = rc(ui);
            let h = ui.handle.clone(); let mid = m.id.clone(); let name = m.name.clone();
            bt.connect_clicked(move |_| {
                set_footer(&ui, &format!("正在测试模型 {}…", name));
                let Some(acc) = h.selected() else { set_footer(&ui, "请先选择账号"); return; };
                match client::test_model(&h, &acc.id, &mid, "text") {
                    Ok(t) => set_footer(&ui, &format!("模型 {} 测试通过：{}", name, t.chars().take(120).collect::<String>())),
                    Err(e) => set_footer(&ui, &format!("模型测试失败 [{}] {} · {}", e.code, e.message, e.suggestion())),
                }
                refresh_records(&ui);
            });
        }
        row2.pack_start(&bt, false, false, 0);
        card.pack_start(&row2, false, false, 0);
        ui.models_box.pack_start(&card, false, false, 0);
    }
    ui.models_box.show_all();
}

fn refresh_chat_selectors(ui: &Ui) {
    // 账号
    let sel_id = ui.handle.selected().map(|a| a.id).unwrap_or_default();
    let (accounts, models) = { let d = ui.handle.data.lock().unwrap(); (d.accounts.clone(), d.models.clone()) };
    ui.chat_acc.remove_all();
    for a in &accounts { ui.chat_acc.append(Some(&a.id), &a.name); }
    if !sel_id.is_empty() { ui.chat_acc.set_active_id(Some(&sel_id)); }
    // 模型
    let old = ui.chat_model.active_id().map(|s| s.to_string());
    ui.chat_model.remove_all();
    let mut first_id: Option<String> = None;
    let enabled_rows: Vec<&st::ModelInfo> = models.iter().filter(|m| if let Some(a) = accounts.iter().find(|a| a.id == sel_id) { a.prefs(m).enabled } else { m.enabled }).collect();
    let rows_show: Vec<&st::ModelInfo> = if enabled_rows.is_empty() { models.iter().collect() } else { enabled_rows };
    for m in rows_show {
        if first_id.is_none() { first_id = Some(m.id.clone()); }
        ui.chat_model.append(Some(&m.id), &m.name);
    }
    if let Some(o) = old { ui.chat_model.set_active_id(Some(&o)); }
    if ui.chat_model.active_id().is_none() {
        if let Some(f) = first_id.or_else(|| models.first().map(|m| m.id.clone())) { ui.chat_model.set_active_id(Some(&f)); }
    }
}

fn bind_account_page(ui: &Rc<Ui>, btn_add: Button, btn_login: Button, btn_export: Button, btn_import: Button, btn_check_all: Button) {
    {
        let ui2 = ui.clone();
        btn_add.connect_clicked(move |_| open_add_dialog(&ui2));
    }
    {
        let ui2 = ui.clone();
        btn_login.connect_clicked(move |_| open_login_dialog(&ui2));
    }
    {
        let ui2 = ui.clone();
        btn_check_all.connect_clicked(move |_| {
            let ids: Vec<String> = ui2.handle.data.lock().unwrap().accounts.iter().map(|a| a.id.clone()).collect();
            if ids.is_empty() { set_footer(&ui2, "还没有账号"); return; }
            let mut ok = 0; let mut errs = Vec::new();
            for id in ids {
                match client::check_account(&ui2.handle, &id, true) { Ok(_) => ok += 1, Err(e) => errs.push(format!("{}: {}", id, e.message)) }
            }
            set_footer(&ui2, &if errs.is_empty() { format!("已刷新 {} 个账号", ok) } else { format!("刷新完成：成功 {}，失败 {}（{}）", ok, errs.len(), errs.join("；")) });
            refresh_accounts(&ui2); refresh_checkin(&ui2); refresh_records(&ui2);
        });
    }
    {
        let ui2 = ui.clone();
        btn_export.connect_clicked(move |_| {
            let backup = ui2.handle.export_backup();
            let text = serde_json::to_string_pretty(&backup).unwrap_or_default();
            let dlg = Dialog::new();
            dlg.set_transient_for(Some(&ui2.window)); dlg.set_modal(true); dlg.set_title("导出账号备份");
            dlg.set_default_size(620, 420); dlg.style_context().add_class("dc-dlg");
            let area = dlg.content_area(); area.set_spacing(8); area.set_border_width(12);
            area.pack_start(&lab("备份格式 dsh-doubao-dock.accounts v1（含明文 Cookie，请妥善保管；最多 50 账号 / 2 MiB）：", "dc-meta"), false, false, 0);
            let tv = TextView::new(); tv.set_wrap_mode(gtk::WrapMode::WordChar);
            tv.buffer().unwrap().set_text(&text);
            let sw = scroll(&tv); area.pack_start(&sw, true, true, 0);
            let row = hbox(7);
            let br = btn("关闭", ""); let d2 = dlg.clone(); br.connect_clicked(move |_| d2.close()); row.pack_end(&br, false, false, 0);
            let bc = btn("复制到剪贴板", "primary");
            { let txt = text.clone(); bc.connect_clicked(move |_| { gtk::Clipboard::get(&gdk::SELECTION_CLIPBOARD).set_text(&txt); }); }
            row.pack_end(&bc, false, false, 0);
            area.pack_start(&row, false, false, 0);
            dlg.show_all();
        });
    }
    {
        let ui2 = ui.clone();
        btn_import.connect_clicked(move |_| {
            let dlg = Dialog::new();
            dlg.set_transient_for(Some(&ui2.window)); dlg.set_modal(true); dlg.set_title("导入账号备份");
            dlg.set_default_size(620, 420); dlg.style_context().add_class("dc-dlg");
            let area = dlg.content_area(); area.set_spacing(8); area.set_border_width(12);
            area.pack_start(&lab("粘贴 dsh-doubao-dock.accounts v1 JSON（逐项调用身份接口核验，失败项跳过）：", "dc-meta"), false, false, 0);
            let tv = TextView::new(); tv.set_wrap_mode(gtk::WrapMode::WordChar);
            let sw = scroll(&tv); area.pack_start(&sw, true, true, 0);
            let row = hbox(7);
            let bcancel = btn("取消", ""); let d2 = dlg.clone(); bcancel.connect_clicked(move |_| d2.close()); row.pack_end(&bcancel, false, false, 0);
            let bok = btn("导入并核验", "primary");
            { let ui3 = ui2.clone(); let tv2 = tv.clone(); let d3 = dlg.clone(); bok.connect_clicked(move |_| {
                let text = tv2.buffer().unwrap().text(&tv2.buffer().unwrap().start_iter(), &tv2.buffer().unwrap().end_iter(), false).unwrap_or_default().to_string();
                match serde_json::from_str::<serde_json::Value>(&text) {
                    Ok(v) => {
                        match login::import_backup(&ui3.handle, &v) {
                            Ok(res) => {
                                let okc = res.iter().filter(|x| x.1.is_empty()).count();
                                let errs: Vec<String> = res.iter().filter(|x| !x.1.is_empty()).map(|x| format!("{}: {}", x.0, x.1)).collect();
                                set_footer(&ui3, &if errs.is_empty() { format!("已导入 {} 个账号", okc) } else { format!("导入完成：成功 {}，失败 {}（{}）", okc, errs.len(), errs.join("；")) });
                                d3.close();
                                refresh_all(&ui3);
                            }
                            Err(e) => set_footer(&ui3, &format!("导入失败：{}", e)),
                        }
                    }
                    Err(e) => set_footer(&ui3, &format!("备份 JSON 解析失败：{}", e)),
                }
            }); }
            row.pack_end(&bok, false, false, 0);
            area.pack_start(&row, false, false, 0);
            dlg.show_all();
        });
    }
}

fn open_add_dialog(ui: &Rc<Ui>) {
    let dlg = Dialog::new();
    dlg.set_transient_for(Some(&ui.window)); dlg.set_modal(true); dlg.set_title("添加账号 · 导入已有会话");
    dlg.set_default_size(620, 470); dlg.style_context().add_class("dc-dlg");
    let area = dlg.content_area(); area.set_spacing(7); area.set_border_width(12);
    area.pack_start(&lab("账号名称", "dc-meta"), false, false, 0);
    let e_name = Entry::new(); e_name.set_placeholder_text(Some("例如：豆包工作号")); area.pack_start(&e_name, false, false, 0);
    area.pack_start(&lab("Cookie（必须包含 sessionid）", "dc-meta"), false, false, 0);
    let e_cookie = Entry::new(); e_cookie.set_placeholder_text(Some("sessionid=...; ttwid=...; ...")); area.pack_start(&e_cookie, false, false, 0);
    area.pack_start(&lab("工作请求身份 query（来自工作模式请求 URL，含 aid 与 device_id）", "dc-meta"), false, false, 0);
    let e_query = Entry::new(); e_query.set_placeholder_text(Some("aid=497858&device_id=...&...&aid=497858")); area.pack_start(&e_query, false, false, 0);
    area.pack_start(&lab("User-Agent（可选）", "dc-meta"), false, false, 0);
    let e_ua = Entry::new(); e_ua.set_placeholder_text(Some("Mozilla/5.0 ...")); area.pack_start(&e_ua, false, false, 0);
    area.pack_start(&lab("sec-ch-ua（可选）", "dc-meta"), false, false, 0);
    let e_chua = Entry::new(); area.pack_start(&e_chua, false, false, 0);
    area.pack_start(&lab("说明：导入时会调用身份接口核验 userId 与昵称；Cookie 仅保存在本机 dock.json（0600）。推荐使用「浏览器登录」自动采集。", "dc-meta"), false, false, 0);
    let row = hbox(7);
    let b_cancel = btn("取消", ""); { let d = dlg.clone(); b_cancel.connect_clicked(move |_| d.close()); }
    let b_ok = btn("导入并核验", "primary");
    {
        let ui2 = ui.clone(); let d = dlg.clone();
        let name = e_name.clone(); let cookie = e_cookie.clone(); let query = e_query.clone(); let ua = e_ua.clone(); let chua = e_chua.clone();
        b_ok.connect_clicked(move |_| {
            let n = name.text().to_string(); let c = cookie.text().trim().to_string(); let q = query.text().trim().to_string();
            if c.is_empty() || q.is_empty() { set_footer(&ui2, "Cookie 与 query 均不能为空"); return; }
            let u = ua.text().trim().to_string(); let s = chua.text().trim().to_string();
            set_footer(&ui2, "正在导入并核验账号身份…");
            match login::import_session(&ui2.handle, &n, &c, &q, &u, &s, "doubao") {
                Ok(a) => { set_footer(&ui2, &format!("已添加账号：{}（userId {}）", a.name, a.user_id)); d.close(); refresh_all(&ui2); }
                Err(e) => set_footer(&ui2, &format!("导入失败 [{}] {} · {}", e.code, e.message, e.suggestion())),
            }
            refresh_records(&ui2);
        });
    }
    row.pack_end(&b_ok, false, false, 0); row.pack_end(&b_cancel, false, false, 0);
    area.pack_start(&row, false, false, 0);
    dlg.show_all();
}

fn open_login_dialog(ui: &Rc<Ui>) {
    let dlg = Dialog::new();
    dlg.set_transient_for(Some(&ui.window)); dlg.set_modal(true); dlg.set_title("浏览器登录 · 自动采集豆包工作会话");
    dlg.set_default_size(600, 310); dlg.style_context().add_class("dc-dlg");
    let area = dlg.content_area(); area.set_spacing(8); area.set_border_width(12);
    area.pack_start(&lab("账号名称", "dc-meta"), false, false, 0);
    let e_name = Entry::new(); e_name.set_placeholder_text(Some("例如：豆包工作号")); area.pack_start(&e_name, false, false, 0);
    let info = lab("步骤：1) 点击「打开浏览器并登录」；2) 在弹出的独立 Chromium 窗口完成登录；3) 切到豆包「工作」模式并手动发送一条消息（用于采集请求 URL 中的 aid / device_id）；4) 本窗口自动采集 Cookie 与身份并保存。", "dc-meta");
    info.set_line_wrap(true);
    area.pack_start(&info, false, false, 0);
    let status = lab("等待开始…", "dc-ok");
    area.pack_start(&status, false, false, 0);
    let row = hbox(7);
    let b_cancel = btn("取消", ""); { let d = dlg.clone(); b_cancel.connect_clicked(move |_| d.close()); }
    let b_start = btn("打开浏览器并登录", "primary");
    {
        let ui2 = ui.clone(); let ui_h = ui.clone(); let ui3 = ui.clone(); let d = dlg.clone(); let name = e_name.clone(); let status2 = status.clone();
        let (tx, rx) = mpsc::channel::<Result<st::DockAccount, String>>();
        let rx_cell = Rc::new(RefCell::new(rx));
        b_start.connect_clicked(move |_| {
            let n = name.text().trim().to_string();
            let nm = if n.is_empty() { "豆包工作账号".to_string() } else { n };
            match login::start_login(&ui2.handle, &nm) {
                Ok(s) => {
                    status2.set_text("已打开登录浏览器。请完成登录，并切到「工作」模式手动发一条消息；正在等待采集…");
                    let tx2 = tx.clone();
                    let h = ui_h.handle.clone();
                    std::thread::spawn(move || {
                        let mut last_err = String::new();
                        for _ in 0..150 {
                            std::thread::sleep(Duration::from_secs(2));
                            match login::finish_login(&h, &s) {
                                Ok(a) => { let _ = tx2.send(Ok(a)); return; }
                                Err(e) => { last_err = e; }
                            }
                        }
                        let _ = tx2.send(Err(format!("登录采集超时：{}", last_err)));
                    });
                }
                Err(e) => { status2.set_text(&format!("无法启动登录浏览器：{}", e)); }
            }
        });
        let status3 = status.clone(); let d2 = dlg.clone(); let ui3 = ui3;
        gtk::glib::timeout_add_local(Duration::from_millis(350), move || {
            match rx_cell.borrow().try_recv() {
                Ok(Ok(a)) => {
                    status3.set_text(&format!("登录成功：{}（userId {}），已保存会话", a.name, a.user_id));
                    set_footer(&ui3, &format!("已添加账号：{}", a.name));
                    d2.close();
                    refresh_all(&ui3);
                    gtk::glib::ControlFlow::Break
                }
                Ok(Err(e)) => {
                    status3.set_text(&format!("登录失败/超时：{}", e));
                    set_footer(&ui3, &e);
                    gtk::glib::ControlFlow::Break
                }
                Err(mpsc::TryRecvError::Empty) => gtk::glib::ControlFlow::Continue,
                Err(mpsc::TryRecvError::Disconnected) => gtk::glib::ControlFlow::Break,
            }
        });
    }
    row.pack_end(&b_start, false, false, 0); row.pack_end(&b_cancel, false, false, 0);
    area.pack_start(&row, false, false, 0);
    dlg.show_all();
}

fn bind_models_page(ui: &Rc<Ui>, btn_sync: Button) {
    let u = ui.clone();
    btn_sync.connect_clicked(move |_| sync_models_action(&u));
}

fn bind_chat_page(ui: &Rc<Ui>, btn_new: Button, btn_clear: Button, btn_send: Button) {
    {
        let u = ui.clone();
        btn_new.connect_clicked(move |_| {
            if let Some(a) = u.handle.selected() { u.handle.clear_cursor(&a.id); }
            set_footer(&u, "已开始新对话（清除该账号会话游标）");
        });
    }
    {
        let u = ui.clone();
        btn_clear.connect_clicked(move |_| {
            u.chat_think_view.buffer().unwrap().set_text("");
            u.chat_reply.buffer().unwrap().set_text("");
            u.chat_status.set_text("已清空显示");
        });
    }
    {
        let u = ui.clone();
        btn_send.connect_clicked(move |_| {
            let acc_id = u.chat_acc.active_id().map(|s| s.to_string()).unwrap_or_default();
            let model_id = u.chat_model.active_id().map(|s| s.to_string()).unwrap_or_default();
            let effort = u.chat_effort.active_id().map(|s| s.to_string()).unwrap_or_else(|| "5".into());
            let thinking = u.chat_think.is_active();
            let buf = u.chat_prompt.buffer().unwrap();
            let prompt = buf.text(&buf.start_iter(), &buf.end_iter(), false).unwrap_or_default().to_string();
            if acc_id.is_empty() { set_footer(&u, "请先添加并选择账号"); return; }
            if model_id.is_empty() { set_footer(&u, "请先同步在线模型目录并选择模型"); return; }
            if prompt.trim().is_empty() { set_footer(&u, "请输入要发送的内容"); return; }
            if let Some(a) = u.handle.selected() { if thinking && a.user_id.is_empty() { /* allow */ } }
            u.chat_think_view.buffer().unwrap().set_text("");
            u.chat_reply.buffer().unwrap().set_text("");
            u.chat_status.set_text(&format!("正在生成…（模型 {} · 档位 {} · 深度思考 {}）", model_id, effort, if thinking { "开" } else { "关" }));
            set_footer(&u, "正在流式请求工作模式对话…");
            let think_tv = u.chat_think_view.clone(); let reply_tv = u.chat_reply.clone(); let status = u.chat_status.clone();
            let mut on_event = |ev: client::ChatEvent| {
                if !ev.reasoning.is_empty() {
                    let tb = think_tv.buffer().unwrap();
                    let mut end = tb.end_iter(); tb.insert(&mut end, &ev.reasoning);
                }
                if !ev.text.is_empty() {
                    let rb = reply_tv.buffer().unwrap();
                    let mut end = rb.end_iter(); rb.insert(&mut end, &ev.text);
                }
                while gtk::events_pending() { gtk::main_iteration_do(false); }
            };
            match client::chat_stream(&u.handle, &acc_id, &model_id, prompt.trim(), &effort, thinking, &mut on_event) {
                Ok(ok) => {
                    status.set_text(&format!("完成：正文 {} 字 / 思考 {} 字 · 会话 {} · {} 帧", ok.text.chars().count(), ok.reasoning.chars().count(), if ok.conversation_id.is_empty() { "—" } else { &ok.conversation_id }, ok.frames));
                    set_footer(&u, "对话完成，已保存会话游标（下一轮自动续聊）");
                }
                Err(e) => {
                    status.set_text(&format!("生成失败 [{}] {} · {}", e.code, e.message, e.suggestion()));
                    let rb = reply_tv.buffer().unwrap();
                    let mut end = rb.end_iter(); rb.insert(&mut end, &format!("\n\n⚠ [{}] {} \n建议：{}", e.code, e.message, e.suggestion()));
                    set_footer(&u, &format!("对话失败 [{}] {}", e.code, e.message));
                }
            }
            buf.set_text("");
            refresh_accounts(&u); refresh_records(&u); refresh_checkin(&u);
        });
    }
}

fn refresh_checkin(ui: &Ui) {
    for c in ui.checkin_box.children() { ui.checkin_box.remove(&c); }
    let accounts = ui.handle.data.lock().unwrap().accounts.clone();
    if accounts.is_empty() {
        let l = lab("还没有账号，无法签到。", "dc-meta"); l.set_margin_top(24);
        ui.checkin_box.pack_start(&l, false, false, 0);
        ui.checkin_box.show_all(); return;
    }
    for a in accounts {
        let card = hbox(8);
        card.style_context().add_class("dc-card");
        let st_txt = match a.checkin_status.as_str() {
            "done" => format!("今日已签到 · 奖励 {} · {}", fmt_credit(a.checkin_reward), a.checkin_date),
            "already" => format!("今日已签到（之前已领）· 奖励 {} · {}", fmt_credit(a.checkin_reward), a.checkin_date),
            "pending" => format!("今日未签到 · 查询于 {}", a.checkin_date),
            "failed" => format!("签到异常/奖励失败 · {}", a.checkin_date),
            "unavailable" => format!("今日无签到活动 · {}", a.checkin_date),
            _ => "尚未查询今日签到状态".into(),
        };
        let left = vbox(2);
        left.pack_start(&lab(&a.name, "dc-title"), false, false, 0);
        left.pack_start(&lab(&st_txt, if a.checkin_status == "failed" { "dc-err" } else { "dc-meta" }), false, false, 0);
        if a.checkin_checked_at > 0 { left.pack_start(&lab(&format!("最近核验 {}", fmt_ts(a.checkin_checked_at)), "dc-meta"), false, false, 0); }
        let sp = GBox::new(Orientation::Horizontal, 0); sp.set_hexpand(true); sp.pack_start(&left, true, true, 0);
        card.pack_start(&sp, true, true, 0);
        let bq = btn("查询状态", "small");
        { let ui = rc(ui); let h = ui.handle.clone(); let id = a.id.clone(); bq.connect_clicked(move |_| {
            match client::check_account(&h, &id, true) { Ok(_) => set_footer(&ui, "已查询今日签到状态"), Err(e) => set_footer(&ui, &format!("查询失败 [{}] {} · {}", e.code, e.message, e.suggestion())) }
            refresh_checkin(&ui); refresh_accounts(&ui); refresh_records(&ui);
        }); }
        card.pack_start(&bq, false, false, 0);
        let bc = btn("立即签到", "small primary");
        { let ui = rc(ui); let h = ui.handle.clone(); let id = a.id.clone(); let nm = a.name.clone(); bc.connect_clicked(move |_| {
            set_footer(&ui, &format!("正在为 {} 签到…", nm));
            match client::checkin_account(&h, &id) {
                Ok((status, reward, msg)) => set_footer(&ui, &format!("{}：{}（奖励 {}）{}", nm, status, fmt_credit(reward), if msg.is_empty() { "".into() } else { format!(" · {}", msg) })),
                Err(e) => set_footer(&ui, &format!("{} 签到失败 [{}] {} · {}", nm, e.code, e.message, e.suggestion())),
            }
            refresh_checkin(&ui); refresh_accounts(&ui); refresh_records(&ui);
        }); }
        card.pack_start(&bc, false, false, 0);
        ui.checkin_box.pack_start(&card, false, false, 0);
    }
    ui.checkin_box.show_all();
}

fn bind_checkin_page(ui: &Rc<Ui>, btn_all: Button, btn_query: Button) {
    {
        let u = ui.clone();
        btn_all.connect_clicked(move |_| {
            set_footer(&u, "正在逐个账号签到（失败不中止）…");
            let res = client::checkin_all(&u.handle);
            let ok = res.iter().filter(|r| r.1.is_ok()).count();
            let errs: Vec<String> = res.iter().filter_map(|(n, r)| r.as_ref().err().map(|e| format!("{}: [{}] {}", n, e.code, e.message))).collect();
            set_footer(&u, &if errs.is_empty() { format!("签到完成：成功 {} 个账号", ok) } else { format!("签到完成：成功 {}，失败 {}（{}）", ok, errs.len(), errs.join("；")) });
            refresh_checkin(&u); refresh_accounts(&u); refresh_records(&u);
        });
    }
    {
        let u = ui.clone();
        btn_query.connect_clicked(move |_| {
            let ids: Vec<String> = u.handle.data.lock().unwrap().accounts.iter().map(|a| a.id.clone()).collect();
            for id in ids { let _ = client::check_account(&u.handle, &id, true); }
            set_footer(&u, "已只读查询全部账号的签到状态");
            refresh_checkin(&u); refresh_accounts(&u); refresh_records(&u);
        });
    }
    {
        let u = ui.clone();
        ui.auto_check.connect_toggled(move |c| {
            let v = c.is_active();
            { let mut d = u.handle.data.lock().unwrap(); d.settings.auto_checkin = v; }
            u.handle.save_now();
            set_footer(&u, &if v { "已开启自动签到（每日北京时间 09:00 后，后台线程每分钟检查）" } else { "已关闭自动签到" });
        });
    }
}

fn refresh_records(ui: &Ui) {
    for c in ui.activity_box.children() { ui.activity_box.remove(&c); }
    let acts = ui.handle.data.lock().unwrap().activities.clone();
    if acts.is_empty() {
        let l = lab("暂无活动记录。", "dc-meta"); l.set_margin_top(24);
        ui.activity_box.pack_start(&l, false, false, 0);
        ui.activity_box.show_all(); return;
    }
    for a in acts {
        let card = vbox(2);
        card.style_context().add_class("dc-card");
        let top = hbox(8);
        top.pack_start(&lab(&a.time, "dc-meta"), false, false, 0);
        top.pack_start(&lab(&a.category, "dc-badge"), false, false, 0);
        top.pack_start(&lab(&a.action, "dc-title"), false, false, 0);
        top.pack_start(&lab(if a.outcome == "success" { "成功" } else { "失败" }, if a.outcome == "success" { "dc-ok" } else { "dc-err" }), false, false, 0);
        if !a.account.is_empty() { top.pack_start(&lab(&format!("· {}", a.account), "dc-meta"), false, false, 0); }
        if !a.error_code.is_empty() { top.pack_start(&lab(&format!("[{}]", a.error_code), "dc-err"), false, false, 0); }
        if let Some(r) = a.reward { top.pack_start(&lab(&format!("奖励 {}", fmt_credit(Some(r))), "dc-ok"), false, false, 0); }
        card.pack_start(&top, false, false, 0);
        let det = lab(&a.detail, "dc-meta"); det.set_line_wrap(true); det.set_max_width_chars(110);
        card.pack_start(&det, false, false, 0);
        if !a.suggestion.is_empty() { card.pack_start(&lab(&format!("建议：{}", a.suggestion), "dc-warn"), false, false, 0); }
        ui.activity_box.pack_start(&card, false, false, 0);
    }
    ui.activity_box.show_all();
}

fn bind_records(ui: &Rc<Ui>, btn: Button) {
    let u = ui.clone();
    btn.connect_clicked(move |_| { refresh_records(&u); set_footer(&u, "活动记录已刷新"); });
}

fn bind_settings(ui: &Rc<Ui>, btn_save: Button, btn_diag: Button, btn_diag2: Button, _d: Button) {
    {
        let u = ui.clone();
        let save = move || {
            let mode = u.route_combo.active_id().map(|s| s.to_string()).unwrap_or_else(|| "auto".into());
            let port: u16 = u.port_entry.text().trim().parse().unwrap_or(9222);
            { let mut d = u.handle.data.lock().unwrap(); d.settings.bridge_mode = mode.clone(); d.settings.bridge_port = port; }
            u.handle.save_now();
            set_footer(&u, &format!("传输设置已保存：模式 {} · 端口 {}{}", mode, port, if mode == "bridge" { "（严格签名桥）" } else if mode == "direct" { "（仅直连）" } else { "（有桥走桥，否则直连兼容）" }));
            refresh_bridge(&u, false); refresh_accounts(&u); refresh_settings(&u);
        };
        btn_save.connect_clicked(move |_| save());
    }
    {
        let u = ui.clone();
        btn_diag.connect_clicked(move |_| refresh_bridge(&u, true));
    }
    {
        let u = ui.clone();
        btn_diag2.connect_clicked(move |_| refresh_bridge(&u, true));
    }
    let _ = Cell::new(0);
}
