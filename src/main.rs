mod app;
mod canvas;
mod dock;
mod checkin;
mod invite;
mod connect;
mod cron;
mod css;
mod model;
mod official_login;
mod ui;
mod wallpaper;

use app::{AppState, Drafts, SharedState, View, WorkerEvent};
use gtk::gdk;
use gtk::glib;
use gtk::prelude::*;
use gtk::{CssProvider, STYLE_PROVIDER_PRIORITY_APPLICATION};
use model::*;
use std::rc::Rc;
use std::sync::mpsc;
use std::time::Duration;
use ui::Ui;

const APP_VERSION: &str = "3.10.1";

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--version" || a == "-V") {
        println!("doubao-desktop {}（纯 Rust + GTK3 原生，豆包电脑版 Linux 客户端）", APP_VERSION);
        return;
    }
    if args.iter().any(|a| a == "--list-models") {
        for m in MODELS {
            println!("{}\t{}\t{}", m.name, if m.api_model.is_empty() { "（未收录，需手动填写 Endpoint ID）" } else { m.api_model }, m.desc);
        }
        return;
    }
    if args.iter().any(|a| a == "--list-wallpapers") {
        wallpaper::cli_list();
        return;
    }
    if args.len() > 1 && args[1].starts_with("--checkin") {
        if let Some(code) = checkin::cli(&args) { std::process::exit(code); }
    }
    if args.len() > 1 && args[1].starts_with("--invite") {
        if let Some(code) = invite::cli(&args) { std::process::exit(code); }
    }
    if args.len() > 1 && args[1].starts_with("--connect") {
        if let Some(code) = connect::cli(&args) { std::process::exit(code); }
    }
    if args.len() > 1 && args[1].starts_with("--dock") {
        if let Some(code) = dock::cli(&args) { std::process::exit(code); }
    }
    if args.len() > 1 && args[1].starts_with("--canvas") {
        if let Some(code) = canvas::cli(&args) { std::process::exit(code); }
    }
    if args.iter().any(|a| a == "--check-api") {
        let mut data = load_data();
        migrate_model_binding(&mut data.settings);
        save_data(&data);
        let s = &data.settings;
        let model = resolve_api_model(s);
        println!("界面所选模型：{}", s.model_name);
        println!("实际请求模型：{}", if model.is_empty() { "（未绑定）" } else { model.as_str() });
        println!("请求地址：{}", normalize_api_url(&s.api_url));
        match app::check_api_now(s) {
            Ok(out) => {
                println!("结果：连接成功");
                println!("服务端返回模型：{}", if out.model.is_empty() { "（未返回）" } else { out.model.as_str() });
                println!("耗时：{} ms", out.latency_ms);
                println!("用量：{}", if out.usage.is_empty() { "未知" } else { out.usage.as_str() });
                println!("回复：{}", out.content);
                std::process::exit(0);
            }
            Err(e) => {
                eprintln!("结果：连接失败：{}", e);
                std::process::exit(2);
            }
        }
    }
    if gtk::init().is_err() {
        eprintln!("无法初始化 GTK3 显示环境（请确认 DISPLAY / Wayland 已设置）");
        std::process::exit(1);
    }
    let provider = CssProvider::new();
    provider.load_from_data(css::CSS.as_bytes()).unwrap_or_else(|e| eprintln!("CSS 警告：{}", e.message()));
    if let Some(screen) = gdk::Screen::default() {
        gtk::StyleContext::add_provider_for_screen(&screen, &provider, STYLE_PROVIDER_PRIORITY_APPLICATION);
    }
    if args.iter().any(|a| a == "--checkin-gui") {
        checkin::ui::run_standalone();
        return;
    }
    if args.iter().any(|a| a == "--invite-gui") {
        invite::ui::run_standalone();
        return;
    }
    if args.iter().any(|a| a == "--connect-gui") {
        connect::ui::run_standalone();
        return;
    }
    if args.iter().any(|a| a == "--dock-gui") {
        dock::ui::run_standalone(dock::global());
        return;
    }
    if args.iter().any(|a| a == "--canvas-gui") {
        canvas::ui::run_standalone(canvas::global());
        return;
    }
    let mut data = load_data();
    migrate_model_binding(&mut data.settings);
    save_data(&data);
    // 上次启动时正在运行的任务：标记为已中断，避免虚假显示“执行中”
    for r in data.history.iter_mut() {
        if r.status == "运行中" || r.status == "等待确认" {
            r.status = "已中断".into();
            if r.summary.trim().is_empty() {
                r.summary = "上次运行未完成（应用已退出或重启），可点击「重新运行」再次执行。".into();
            }
            if let Some(c) = r.confirm.as_mut() {
                c.pending = false;
            }
        }
    }
    let mode = data.settings.default_open_mode.clone();
    let initial_view = if mode == "记忆上次" {
        data.history.first().map(|r| View::Work(r.id.clone())).unwrap_or(View::Welcome)
    } else {
        View::Welcome
    };
    let app_dir = std::env::var("DOUBAO_APP_DIR").unwrap_or_else(|_| {
        let exe = std::env::current_exe().ok();
        if let Some(exe) = exe {
            let p = exe.to_string_lossy().to_string();
            if p.contains("/target/") {
                // 开发模式：源码目录在二进制上两级/三级处
                let mut d = exe.parent().map(|x| x.to_path_buf()).unwrap_or_default();
                while d.components().count() > 2 {
                    if d.join("src/bin/doubao-worker.rs").exists() {
                        return d.to_string_lossy().to_string();
                    }
                    d = d.parent().map(|x| x.to_path_buf()).unwrap_or_default();
                }
            }
        }
        "/usr/lib/doubao-desktop".to_string()
    });
    let (tx, rx) = mpsc::channel::<WorkerEvent>();
    let state: SharedState = Rc::new(std::cell::RefCell::new(AppState {
        data,
        view: initial_view,
        running: None,
        drafts: Drafts::default(),
        settings_tab: "通用".into(),
        chat_busy: false,
        app_dir,
        worker_tx: Some(tx),
    }));

    let ui = Ui::new(&state.borrow().data);
    let wp = wallpaper::WallpaperUi::init(&ui, &state);
    *ui.wp.borrow_mut() = Some(wp);
    ui::bind_events(&ui, &state);
    ui.refresh_all(&state);
    canvas::boot_background();
    dock::boot_background();
    connect::boot_background();
    if args.iter().any(|a| a == "--checkin-open") {
        checkin::ui::open_window(Some(&ui.window));
    }
    if args.iter().any(|a| a == "--invite-open") {
        invite::ui::open_window(Some(&ui.window));
    }
    if args.iter().any(|a| a == "--connect-open") {
        connect::ui::open_window(Some(&ui.window));
    }
    if args.iter().any(|a| a == "--dock-open") {
        let _ = dock::ui::open_window(Some(&ui.window), dock::global());
    }
    if args.iter().any(|a| a == "--canvas-open") {
        canvas::ui::open_window(Some(&ui.window), canvas::global());
    }
    if matches!(state.borrow().view, View::Chat) {
        ui.render_chat(&state, false);
    }

    {
        let ui2 = ui.clone();
        let st2 = state.clone();
        glib::timeout_add_seconds_local(15, move || {
            cron::tick(&ui2, &st2);
            glib::ControlFlow::Continue
        });
    }
    {
        let ui2 = ui.clone();
        let st2 = state.clone();
        glib::timeout_add_local(Duration::from_millis(50), move || {
            while let Ok(ev) = rx.try_recv() {
                app::handle_worker_event(&ui2, &st2, ev);
            }
            glib::ControlFlow::Continue
        });
    }

    if !matches!(state.borrow().view, View::Welcome) {
        ui.refresh_view(&state);
    }
    gtk::main();
}
