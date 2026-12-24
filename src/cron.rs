//! 原生本地定时任务：应用运行期间由 GLib 定时器触发本地任务引擎（doubao-worker）。
//! 不依赖 cron / systemd，不使用网页或外部进程管理器。
use crate::app::{save_state, start_worker, SharedState};
use crate::model::ScheduledTask;
use crate::ui::{label, small_button, Ui};
use chrono::{Datelike, Local, TimeZone};
use gtk::gdk;
use gtk::glib;
use gtk::pango;
use gtk::prelude::*;
use gtk::{
    Adjustment, Align, Box as GBox, CssProvider, Dialog, DialogFlags, Entry, Orientation, PolicyType,
    ResponseType, ScrolledWindow, Switch, TextView, Window, WindowPosition, WindowType,
    STYLE_PROVIDER_PRIORITY_APPLICATION,
};
use std::rc::Rc;
use std::sync::Once;

const CSS: &str = r#"
.cron-win { background-color: #ffffff; }
.cron-head { background-image: linear-gradient(135deg, #e8f1ff, #f4edff 58%, #ffeef4); padding: 18px 22px 14px 22px; }
.cron-title { font-size: 21px; font-weight: 700; color: #1a2740; }
.cron-sub { font-size: 11.5px; color: #5b6b84; }
.cron-card { background-color: #fafbfc; border: 1px solid #e9edf3; border-radius: 14px; padding: 12px 14px; }
.cron-name { font-size: 14px; font-weight: 700; color: #1f2329; }
.cron-meta { font-size: 11.5px; color: #647184; }
.cron-prompt { font-size: 12px; color: #3b4658; }
.cron-btn { border-radius: 9px; padding: 5px 12px; min-height: 20px; font-size: 12px; background-color: #eef2f8; color: #2b3546; }
.cron-btn:hover { background-color: #e3e9f3; }
.cron-btn.primary { background-color: #1668ff; color: #ffffff; font-weight: 600; }
.cron-btn.primary:hover { background-color: #0f57dd; }
.cron-btn.danger { background-color: #fdecec; color: #b42318; }
.cron-btn.danger:hover { background-color: #fbdcdc; }
.cron-empty { font-size: 13px; color: #8b93a1; padding: 40px 0; }
"#;

fn ensure_css() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        if let Some(screen) = gdk::Screen::default() {
            let p = CssProvider::new();
            p.load_from_data(CSS.as_bytes()).ok();
            gtk::StyleContext::add_provider_for_screen(&screen, &p, STYLE_PROVIDER_PRIORITY_APPLICATION + 6);
        }
    });
}

fn hbox(sp: i32) -> GBox { GBox::new(Orientation::Horizontal, sp) }
fn vbox(sp: i32) -> GBox { GBox::new(Orientation::Vertical, sp) }
fn clear(container: &GBox) { for w in container.children() { container.remove(&w); } }

fn parse_hm(s: &str) -> Option<(u32, u32)> {
    let mut it = s.trim().split(':');
    let h: u32 = it.next()?.trim().parse().ok()?;
    let m: u32 = it.next()?.trim().parse().ok()?;
    if it.next().is_some() || h > 23 || m > 59 { return None; }
    Some((h, m))
}

pub fn next_run_after(schedule: &str, now_secs: i64) -> Option<i64> {
    let s = schedule.trim().to_ascii_lowercase();
    if let Some(rest) = s.strip_prefix("daily ") {
        let (h, m) = parse_hm(rest)?;
        let now_dt = Local.timestamp_opt(now_secs, 0).single()?;
        let mut date = now_dt.date_naive();
        for _ in 0..3 {
            let target = date.and_hms_opt(h, m, 0)?;
            if let Some(dt) = Local.from_local_datetime(&target).earliest() {
                if dt.timestamp() > now_secs { return Some(dt.timestamp()); }
            }
            date = date.succ_opt()?;
        }
        None
    } else if let Some(rest) = s.strip_prefix("every ") {
        let n: u64 = rest.trim().parse().ok()?;
        if n == 0 || n > 10080 { return None; }
        Some(now_secs + (n as i64) * 60)
    } else {
        None
    }
}

pub fn valid_schedule(schedule: &str) -> bool { next_run_after(schedule, Local::now().timestamp()).is_some() }

fn schedule_desc(schedule: &str) -> String {
    let s = schedule.trim().to_ascii_lowercase();
    if let Some(rest) = s.strip_prefix("daily ") {
        if let Some((h, m)) = parse_hm(rest) { return format!("每天 {:02}:{:02}", h, m); }
    }
    if let Some(rest) = s.strip_prefix("every ") {
        if let Ok(n) = rest.trim().parse::<u64>() { return format!("每 {} 分钟", n); }
    }
    schedule.to_string()
}

fn fmt_ts(ts: i64) -> String {
    if ts <= 0 { return "—".into(); }
    Local.timestamp_opt(ts, 0).single().map(|d| d.format("%m-%d %H:%M").to_string()).unwrap_or_else(|| "—".into())
}

/// 由主循环每 15 秒调用：若有到期且启用、且当前没有任务运行，则提交给本地任务引擎。
pub fn tick(ui: &Rc<Ui>, state: &SharedState) {
    let now = Local::now().timestamp();
    let due = {
        let s = state.borrow();
        if s.running.is_some() { return; }
        s.data.schedules.iter().position(|t| t.enabled && !t.prompt.trim().is_empty() && t.next_run > 0 && t.next_run <= now)
    };
    let Some(idx) = due else { return; };
    let (id, prompt) = {
        let mut s = state.borrow_mut();
        let t = &mut s.data.schedules[idx];
        t.last_status = "已触发，正在提交".into();
        let id = t.id.clone();
        let prompt = t.prompt.clone();
        (id, prompt)
    };
    save_state(state);
    start_worker(ui, state, prompt);
    // start_worker 会创建任务记录；成功则在记录中记录状态
    {
        let mut s = state.borrow_mut();
        let running_id = s.running.as_ref().map(|r| r.record_id.clone());
        if let Some(t) = s.data.schedules.iter_mut().find(|t| t.id == id) {
            t.last_run = now;
            t.next_run = next_run_after(&t.schedule, now).unwrap_or(now + 86400);
            t.last_status = if running_id.is_some() { "已提交执行".into() } else { "提交失败（请检查任务内容）".into() };
        }
    }
    save_state(state);
    ui.toast("定时任务已触发，正在执行本地任务");
}

fn add_dialog(parent: &Window, state: &SharedState, list: &GBox, ui: &Rc<Ui>) {
    let dlg = Dialog::with_buttons(
        Some("新建定时任务"), Some(parent), DialogFlags::MODAL,
        &[("取消", ResponseType::Cancel), ("保存", ResponseType::Accept)],
    );
    dlg.set_default_size(480, -1);
    dlg.set_position(WindowPosition::CenterOnParent);
    let area = dlg.content_area();
    area.set_spacing(8);
    area.set_border_width(16);

    let tip = label("任务由本机 Rust 本地任务引擎真实执行（应用运行期间生效，过期任务在下次启动时补跑）。", "cron-sub");
    tip.set_line_wrap(true);
    tip.set_max_width_chars(52);
    area.pack_start(&tip, false, false, 0);

    let name_entry = Entry::new();
    name_entry.set_placeholder_text(Some("任务名称，如：每日工作日报"));
    area.pack_start(&name_entry, false, false, 0);

    let prompt_view = TextView::new();
    prompt_view.set_wrap_mode(gtk::WrapMode::WordChar);
    prompt_view.set_left_margin(6);
    prompt_view.set_top_margin(6);
    prompt_view.set_size_request(-1, 96);
    let sw = ScrolledWindow::new(Adjustment::NONE, Adjustment::NONE);
    sw.set_policy(PolicyType::Automatic, PolicyType::Automatic);
    sw.add(&prompt_view);
    area.pack_start(&sw, false, false, 0);

    let sched_entry = Entry::new();
    sched_entry.set_text("daily 09:00");
    sched_entry.set_placeholder_text(Some("daily 09:00 或 every 60"));
    area.pack_start(&sched_entry, false, false, 0);

    let hint = label("时间格式：daily HH:MM（每天固定时间，24 小时制）或 every N（每 N 分钟，1–10080）。", "cron-sub");
    hint.set_line_wrap(true);
    hint.set_max_width_chars(52);
    area.pack_start(&hint, false, false, 0);

    let err = label("", "cron-sub");
    err.set_halign(Align::Start);
    area.pack_start(&err, false, false, 0);
    dlg.show_all();

    loop {
        let resp = dlg.run();
        if resp != ResponseType::Accept { break; }
        let buf = prompt_view.buffer().unwrap();
        let prompt = buf.text(&buf.start_iter(), &buf.end_iter(), false).map(|x| x.trim().to_string()).unwrap_or_default();
        let schedule = sched_entry.text().trim().to_lowercase();
        let mut name = name_entry.text().trim().to_string();
        if prompt.is_empty() {
            err.set_text("请填写任务内容（例如：生成本周工作周报）。");
            continue;
        }
        if !valid_schedule(&schedule) {
            err.set_text("时间格式无效：请填 daily 09:00 或 every 60。");
            continue;
        }
        if name.is_empty() { name = prompt.chars().take(16).collect::<String>(); }
        let now = Local::now().timestamp();
        let task = ScheduledTask {
            id: format!("sc_{}_{}", now, glib::monotonic_time() % 100000),
            name,
            prompt,
            schedule: schedule.clone(),
            enabled: true,
            last_run: 0,
            next_run: next_run_after(&schedule, now).unwrap_or(now + 3600),
            last_status: "尚未运行".into(),
        };
        {
            let mut s = state.borrow_mut();
            s.data.schedules.push(task);
        }
        save_state(state);
        break;
    }
    dlg.close();
    build_list(parent, list, state, ui);
}

fn build_list(win: &Window, list: &GBox, state: &SharedState, ui: &Rc<Ui>) {
    clear(list);
    let schedules = state.borrow().data.schedules.clone();
    if schedules.is_empty() {
        let l = label("暂无定时任务。点击右上角「＋ 新建任务」创建第一条。", "cron-empty");
        l.set_halign(Align::Center);
        list.pack_start(&l, false, false, 0);
    }
    for t in schedules {
        let card = vbox(6);
        card.style_context().add_class("cron-card");
        let top = hbox(10);
        let name = label(&t.name, "cron-name");
        name.set_halign(Align::Start);
        name.set_hexpand(true);
        top.pack_start(&name, true, true, 0);
        let sw = Switch::new();
        sw.set_active(t.enabled);
        sw.set_valign(Align::Center);
        {
            let st = state.clone();
            let id = t.id.clone();
            let win2 = win.clone();
            let list2 = list.clone();
            let ui2 = ui.clone();
            sw.connect_active_notify(move |s| {
                let v = s.is_active();
                {
                    let mut d = st.borrow_mut();
                    if let Some(x) = d.data.schedules.iter_mut().find(|x| x.id == id) { x.enabled = v; }
                }
                save_state(&st);
                let _ = (&win2, &list2, &ui2);
            });
        }
        top.pack_end(&sw, false, false, 0);
        card.pack_start(&top, false, false, 0);

        let meta_text = format!(
            "{} · 下次触发 {} · 上次运行 {} · {}",
            schedule_desc(&t.schedule),
            if t.enabled { fmt_ts(t.next_run) } else { "已停用".into() },
            fmt_ts(t.last_run),
            if t.last_status.is_empty() { "尚未运行" } else { t.last_status.as_str() }
        );
        let meta = label(&meta_text, "cron-meta");
        meta.set_halign(Align::Start);
        card.pack_start(&meta, false, false, 0);
        let mut pv = t.prompt.replace('\n', " ");
        if pv.chars().count() > 110 { pv = format!("{}…", pv.chars().take(110).collect::<String>()); }
        let pl = label(&pv, "cron-prompt");
        pl.set_halign(Align::Start);
        pl.set_line_wrap(true);
        pl.set_max_width_chars(78);
        pl.set_ellipsize(pango::EllipsizeMode::End);
        card.pack_start(&pl, false, false, 0);

        let row = hbox(8);
        let b_run = small_button("立即运行", true);
        b_run.style_context().add_class("cron-btn");
        b_run.style_context().add_class("primary");
        {
            let st = state.clone();
            let ui2 = ui.clone();
            let id = t.id.clone();
            let win2 = win.clone();
            let list2 = list.clone();
            b_run.connect_clicked(move |_| {
                if st.borrow().running.is_some() { ui2.toast("已有任务正在运行，请先等待或停止当前任务"); return; }
                let prompt = st.borrow().data.schedules.iter().find(|x| x.id == id).map(|x| x.prompt.clone()).unwrap_or_default();
                if prompt.trim().is_empty() { ui2.toast("任务内容为空"); return; }
                let now = Local::now().timestamp();
                start_worker(&ui2, &st, prompt);
                {
                    let mut d = st.borrow_mut();
                    let started = d.running.is_some();
                    if let Some(x) = d.data.schedules.iter_mut().find(|x| x.id == id) {
                        x.last_run = now;
                        x.next_run = next_run_after(&x.schedule, now).unwrap_or(now + 86400);
                        x.last_status = if started { "已手动触发".into() } else { "提交失败".into() };
                    }
                }
                save_state(&st);
                build_list(&win2, &list2, &st, &ui2);
                ui2.toast("已提交本地任务");
            });
        }
        let b_del = small_button("删除", false);
        b_del.style_context().add_class("cron-btn");
        b_del.style_context().add_class("danger");
        {
            let st = state.clone();
            let id = t.id.clone();
            let win2 = win.clone();
            let list2 = list.clone();
            let ui2 = ui.clone();
            b_del.connect_clicked(move |_| {
                {
                    let mut d = st.borrow_mut();
                    d.data.schedules.retain(|x| x.id != id);
                }
                save_state(&st);
                build_list(&win2, &list2, &st, &ui2);
                ui2.toast("已删除定时任务");
            });
        }
        row.pack_end(&b_del, false, false, 0);
        row.pack_end(&b_run, false, false, 0);
        card.pack_start(&row, false, false, 0);
        list.pack_start(&card, false, false, 0);
    }
    list.show_all();
}

pub fn open_window(parent: &Window, state: &SharedState, ui: &Rc<Ui>) {
    ensure_css();
    let win = Window::new(WindowType::Toplevel);
    win.set_title("定时任务");
    win.set_default_size(760, 620);
    win.set_position(WindowPosition::CenterOnParent);
    win.set_transient_for(Some(parent));
    win.style_context().add_class("cron-win");
    if parent.style_context().has_class("dark") { win.style_context().add_class("dark"); }

    let root = vbox(0);
    let head = hbox(10);
    head.style_context().add_class("cron-head");
    let ht = vbox(2);
    ht.set_hexpand(true);
    let title = label("定时任务", "cron-title");
    title.set_halign(Align::Start);
    let sub = label("应用运行期间由本地调度器触发 · Rust 本地任务引擎真实执行 · 不加载网页", "cron-sub");
    sub.set_halign(Align::Start);
    ht.pack_start(&title, false, false, 0);
    ht.pack_start(&sub, false, false, 0);
    head.pack_start(&ht, true, true, 0);

    let list = vbox(10);
    list.set_margin_top(14);
    list.set_margin_bottom(18);
    list.set_margin_start(18);
    list.set_margin_end(18);
    let scroll = ScrolledWindow::new(Adjustment::NONE, Adjustment::NONE);
    scroll.set_policy(PolicyType::Never, PolicyType::Automatic);
    scroll.set_vexpand(true);
    scroll.add(&list);

    let b_add = small_button("＋ 新建任务", true);
    b_add.style_context().add_class("cron-btn");
    b_add.style_context().add_class("primary");
    b_add.set_margin_top(12);
    b_add.set_margin_end(20);
    b_add.set_valign(Align::Center);
    {
        let w2 = win.clone();
        let st2 = state.clone();
        let l2 = list.clone();
        let ui2 = ui.clone();
        b_add.connect_clicked(move |_| add_dialog(&w2, &st2, &l2, &ui2));
    }
    let b_close = small_button("关闭", false);
    b_close.style_context().add_class("cron-btn");
    b_close.set_margin_top(12);
    b_close.set_margin_end(10);
    b_close.set_valign(Align::Center);
    {
        let w2 = win.clone();
        b_close.connect_clicked(move |_| w2.hide());
    }
    head.pack_end(&b_close, false, false, 0);
    head.pack_end(&b_add, false, false, 0);
    root.pack_start(&head, false, false, 0);
    root.pack_start(&scroll, true, true, 0);
    win.add(&root);

    let w3 = win.clone();
    win.connect_delete_event(move |w, _| { w.hide(); glib::Propagation::Stop });
    let _ = w3;
    build_list(&win, &list, state, ui);
    win.show_all();
}
