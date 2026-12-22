// 原生桌面客户端入口：Rust + egui/eframe（OpenGL 自绘），不是网页、不使用任何 WebView。
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui;

mod app;
mod data;
mod detail;
mod download;
mod icons;
mod net;
mod pages;
mod store;
mod theme;

fn load_icon() -> Option<std::sync::Arc<egui::IconData>> {
    let bytes = include_bytes!("../assets/icon.png");
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let (w, h) = img.dimensions();
    Some(std::sync::Arc::new(egui::IconData { rgba: img.into_raw(), width: w, height: h }))
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1220.0, 830.0])
            .with_min_inner_size([900.0, 620.0])
            .with_title("Jithub")
            .with_app_id("jithub-desktop")
            .with_icon(load_icon().unwrap_or_else(|| std::sync::Arc::new(egui::IconData { rgba: vec![0; 4], width: 1, height: 1 }))),
        ..Default::default()
    };
    eframe::run_native("Jithub", options, Box::new(|cc| Ok(Box::new(app::JithubApp::new(cc)))))
}