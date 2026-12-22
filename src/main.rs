//! Jvideo Linux 原生版 —— 按 deepfry666/jvideo 源码重制（纯 Rust + GTK3/Cairo，不含 WebView）。
mod app;
mod books;
mod douyin;
mod douyin_ui;
mod hg_model;
mod hg_net;
mod hg_parser;
mod hg_ui;
mod sign;
mod icons;
mod media;
mod music;
mod net;
mod reader;
mod theme;
mod video;
mod widgets;

use gtk::prelude::*;
use gtk::{Application, ApplicationWindow};

const VERSION: &str = "0.13.0";

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--version" || a == "-V") {
        println!("Jvideo Linux 原生版 {VERSION}（纯 Rust + GTK3/Cairo，按 deepfry666/jvideo 源码重制）");
        return;
    }
    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!("Jvideo Linux 原生版 {VERSION}\n\n用法: jvideo [选项]\n  --version, -V    显示版本\n  --help, -h       显示帮助\n  --check          检测 ffmpeg / ffplay 可用性\n\n六模式：B站（真实匿名接口）/ 网易云音乐（真实匿名接口）/ 番茄本地书库 / 微信读书本地书架 / 抖音（匿名推荐流 · 真实搜索 · 原生播放）/ 红果（热播/真人/漫剧/AI剧/西饭目录 · 详情选集 · 原生播放与下载）\n界面：纯 Rust + GTK3 + Cairo 原生绘制；视频帧由系统 ffmpeg 解码后直接绘制，声音由 ffplay 输出。");
        return;
    }
    if args.iter().any(|a| a == "--check") {
        for bin in ["ffmpeg", "ffplay", "ffprobe"] {
            let ok = std::process::Command::new(bin).arg("-version").stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status().map(|s| s.success()).unwrap_or(false);
            println!("{bin}: {}", if ok { "OK" } else { "MISSING" });
        }
        println!("assets: {}", app::assets_dir().display());
        return;
    }
    let gtk_app = Application::builder().application_id("com.jvideo.native").build();
    gtk_app.connect_activate(|application| {
        if let Some(existing) = application.windows().first() { existing.present(); return; }
        let _app = app::App::build(application);
        // 保持 Rc 存活（窗口/控件闭包持有引用，这里仅防止提前释放）
        std::mem::forget(_app);
        if let Some(win) = application.windows().first() { win.present(); }
    });
    gtk_app.run_with_args(&args);
}

#[allow(dead_code)]
fn _unused(_: ApplicationWindow) {}
