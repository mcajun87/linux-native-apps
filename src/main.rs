mod app;
mod css;
mod model;
mod ui;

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

fn main() {
    if gtk::init().is_err() {
        eprintln!("无法初始化 GTK3 显示环境（请确认 DISPLAY / Wayland 已设置）");
        std::process::exit(1);
    }
    let provider = CssProvider::new();
    provider.load_from_data(css::CSS.as_bytes()).unwrap_or_else(|e| eprintln!("CSS 警告：{}", e.message()));
    if let Some(screen) = gdk::Screen::default() {
        gtk::StyleContext::add_provider_for_screen(&screen, &provider, STYLE_PROVIDER_PRIORITY_APPLICATION);
    }
    let mut data = load_data();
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
    let open_new = data.settings.open_new_chat_on_start;
    let initial_view = if open_new || mode == "打开新对话" {
        View::Welcome
    } else if let Some(r) = data.history.first() {
        View::Work(r.id.clone())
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
    ui::bind_events(&ui, &state);
    ui.refresh_all(&state);
    if matches!(state.borrow().view, View::Chat) {
        ui.render_chat(&state, false);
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
