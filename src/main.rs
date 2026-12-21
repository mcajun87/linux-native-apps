mod app;
mod collect;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!("HRSword 火绒安全分析工具 · Linux 原生版 1.0.0\n\n用法：\n  hrsword-native                打开 GTK3 原生图形界面（默认）\n  hrsword-native --selftest     无界面采集自检：打印各采集器条目数\n  hrsword-native --version      显示版本\n  hrsword-native --help         显示帮助\n\n数据来源：/proc、/sys、systemd、dpkg、/etc；所有分析实时读取本机，不修改系统配置。");
        return;
    }
    if args.iter().any(|a| a == "--version" || a == "-V") {
        println!("hrsword-native 1.0.0");
        return;
    }
    if args.iter().any(|a| a == "--selftest") {
        println!("{}", collect::collect_selftest());
        return;
    }
    app::run_gui();
}