use gtk::prelude::*;

mod audio;
mod app;
mod db;
mod dialogs;
mod download;
mod footer;
mod library;
mod kuwo;
mod model;
mod net;
mod qmc2;
mod theme;
mod ui;
mod views;

fn main() {
    let application = gtk::Application::builder()
        .application_id("com.youzi.youjmusic.native")
        .build();
    application.connect_activate(|app| {
        ui::build_ui(app);
    });
    let args: Vec<String> = std::env::args().collect();
    application.run_with_args(&args.iter().map(|s| s.as_str()).collect::<Vec<_>>());
}
