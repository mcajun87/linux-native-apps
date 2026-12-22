//! 豆包网页版独立入口：纯 Rust 小程序，只负责用系统默认浏览器打开 https://www.doubao.com/chat/
//! 不内嵌网页、不含 WebView；网页就是网页，与豆包电脑版（原生软件）完全分开。
use std::process::{Command, Stdio};

const URL: &str = "https://www.doubao.com/chat/";
const VERSION: &str = "3.0.1";

fn open_browser() -> Result<(), String> {
    let mut last = String::new();
    for opener in ["xdg-open", "gio", "sensible-browser", "x-www-browser"] {
        let mut c = Command::new(opener);
        if opener == "gio" { c.arg("open"); }
        c.arg(URL).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        match c.spawn() {
            Ok(_) => return Ok(()),
            Err(e) => last = format!("{}: {}", opener, e),
        }
    }
    Err(format!("无法打开系统浏览器（{}）", last))
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--version" || a == "-V") { println!("doubao-web {} ({})", VERSION, URL); return; }
    if args.iter().any(|a| a == "--url") { println!("{}", URL); return; }
    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!("豆包网页版 {}（独立网页入口，纯 Rust）\n用法：\n  doubao-web          用系统默认浏览器打开 {}\n  doubao-web --url    仅打印网址\n  doubao-web --version", VERSION, URL);
        return;
    }
    if args.iter().any(|a| a == "--no-open") { return; }
    match open_browser() {
        Ok(_) => println!("已用系统默认浏览器打开豆包网页版：{}（独立网页，不内嵌在任何软件中）", URL),
        Err(e) => { eprintln!("{}", e); std::process::exit(1); }
    }
}
