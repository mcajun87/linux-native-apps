//! BangumiToday 原生版入口：纯 Rust + GTK3。
use gtk::prelude::*;
mod model;
mod net;
mod app;
mod pages_home;
mod pages_rss;
mod pages_other;
mod extra;
mod pages_extra;

fn main() {
    if std::env::args().any(|a| a == "--version" || a == "-V") {
        println!("bangumitoday-native {} (upstream BangumiToday {})", model::VERSION, model::UPSTREAM_VERSION);
        return;
    }
    if let Some(url) = std::env::args().nth(2) {
        if std::env::args().nth(1).as_deref() == Some("--download-test") {
            let r = net::download_to(&url, std::path::Path::new("/tmp/bt_dltest.bin"), |d, t| { println!("progress {d}/{t}"); true });
            println!("RESULT: {r:?}");
            return;
        }
    }
    if let Err(e) = gtk::init() {
        eprintln!("无法初始化 GTK3：{e}");
        std::process::exit(1);
    }
    let app = app::App::new();
    app.window.connect_destroy(|_| gtk::main_quit());
    gtk::main();
}
