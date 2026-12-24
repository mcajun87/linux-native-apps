mod model; mod html; mod sites; mod adapters; mod downloader; mod cookiecloud; mod backup; mod store; mod theme; mod app; mod ui; mod views;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod aes_test_support;

fn main() {
    if std::env::args().any(|a| a == "--version" || a == "-V") { println!("ptmate-native 3.0.0"); return; }
    if std::env::args().any(|a| a == "--help" || a == "-h") { println!("PT Mate（PT伴侣）Linux 原生版 3.0.0\n用法: ptmate-native [--version] [--help]"); return; }
    if std::env::args().any(|a| a == "--dump-default-state") { println!("{}", serde_json::to_string_pretty(&store::default_state()).unwrap()); return; }
    if std::env::args().any(|a| a == "--dump-css") { print!("{}", theme::build_css(theme::ThemeKey::Sunny)); return; }
    ui::run_app();
}
