#![windows_subsystem = "windows"]
use eframe::egui::{self, Color32, FontData, FontDefinitions, FontFamily, RichText, Rounding};
use std::fs;
use std::io::Write;
use std::process::Command;
use std::time::Instant;

const VERSION: &str = "3.0.0";
const FONT: &[u8] = include_bytes!("../assets/fonts/SourceHanSansCN-Regular.otf");
const TOOLS: &[(&str, &str)] = &[
    ("硬件信息", "CPU/内存/系统版本/显卡概览（PowerShell CIM 查询）"),
    ("哈希跑分", "纯 Rust 循环 SHA 风格混合运算，单线程 CPU 基准"),
    ("磁盘写入测速", "写入 64 MB 临时文件 fsync 并计算 MB/s"),
    ("存储概览", "列出 C:\\ 磁盘容量与可用空间"),
    ("环境变量", "PATH/OS/USERPROFILE 等关键环境信息"),
    ("工具目录", "参考图吧工具箱 CE 分类：处理器/内存/显卡/硬盘/屏幕/网络/系统/其他"),
];

fn powershell(script: &str) -> String {
    let out = Command::new("powershell").args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", script]).output();
    match out { Ok(o) => { let mut s = String::from_utf8_lossy(&o.stdout).trim().to_string(); if s.is_empty() { s = String::from_utf8_lossy(&o.stderr).trim().to_string(); } s }, Err(e) => format!("无法调用 PowerShell：{e}") }
}
fn hw_info() -> String {
    let mut s = String::new();
    s += &format!("操作系统：{}\n", powershell("(Get-CimInstance Win32_OperatingSystem).Caption"));
    s += &format!("版本：{}\n", powershell("(Get-CimInstance Win32_OperatingSystem).Version"));
    s += &format!("CPU：{}\n", powershell("(Get-CimInstance Win32_Processor | Select-Object -First 1).Name"));
    s += &format!("核心/线程：{}\n", powershell("$c=Get-CimInstance Win32_Processor | Select-Object -First 1; \"$($c.NumberOfCores) 核 / $($c.NumberOfLogicalProcessors) 线程\""));
    s += &format!("内存总量：{}\n", powershell("$m=(Get-CimInstance Win32_ComputerSystem).TotalPhysicalMemory; \"{0:N2} GB\" -f ($m/1GB)"));
    s += &format!("可用内存：{}\n", powershell("$m=(Get-CimInstance Win32_OperatingSystem).FreePhysicalMemory; \"{0:N2} GB\" -f ($m/1MB)"));
    s += &format!("显卡：{}\n", powershell("(Get-CimInstance Win32_VideoController | Select-Object -First 1).Name"));
    s += &format!("主板：{}\n", powershell("(Get-CimInstance Win32_BaseBoard).Product"));
    s += &format!("BIOS：{}\n", powershell("(Get-CimInstance Win32_BIOS).SMBIOSBIOSVersion"));
    s.trim().to_string()
}
fn bench_cpu() -> String {
    let t = Instant::now(); let mut x: u64 = 0x9e3779b97f4a7c15;
    for i in 0..80_000_000u64 { x ^= i.wrapping_mul(0xbf58476d1ce4e5b9); x = x.rotate_left(13).wrapping_mul(0x94d049bb133111eb); x ^= x >> 31; }
    let ms = t.elapsed().as_secs_f64() * 1000.0;
    format!("单线程整数混合基准：80,000,000 轮\n耗时：{:.1} ms\n得分：{:.0}（越高越好）\n校验值：{:016x}", ms, 80_000_000.0 / ms * 1000.0, x)
}
fn bench_disk() -> String {
    let p = std::env::temp_dir().join("toolbox_native_disk_test.bin"); let data = vec![0xA5u8; 64 * 1024 * 1024];
    let t = Instant::now();
    let r = fs::File::create(&p).and_then(|mut f| { f.write_all(&data)?; f.sync_all() });
    let ms = t.elapsed().as_secs_f64() * 1000.0; let _ = fs::remove_file(&p);
    match r { Ok(_) => format!("写入 64 MB 并 fsync\n耗时：{:.1} ms\n速度：{:.1} MB/s", ms, 64.0 / (ms / 1000.0)), Err(e) => format!("写入失败：{e}") }
}
fn storage_info() -> String {
    powershell("Get-PSDrive -PSProvider FileSystem | ForEach-Object { $u=[math]::Round($_.Used/1GB,2); $f=[math]::Round($_.Free/1GB,2); \"{0}: 已用 {1} GB / 可用 {2} GB\" -f $_.Name,$u,$f }")
}
struct App { tab: usize, log: String, env_text: String }
impl App {
    fn new(cc: &eframe::CreationContext) -> Self {
        let mut f = FontDefinitions::default(); f.font_data.insert("cn".into(), FontData::from_static(FONT)); f.families.get_mut(&FontFamily::Proportional).unwrap().insert(0, "cn".into()); cc.egui_ctx.set_fonts(f);
        let env_text = ["OS", "PROCESSOR_IDENTIFIER", "NUMBER_OF_PROCESSORS", "USERPROFILE", "APPDATA", "COMPUTERNAME", "PATH"].iter().map(|k| format!("{k} = {}", std::env::var(k).unwrap_or_default())).collect::<Vec<_>>().join("\n");
        Self { tab: 0, log: "选择左侧工具并点击运行。图吧工具箱 CE Windows 原生版（Rust + eframe），不使用 Electron/WebView。".into(), env_text }
    }
}
impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _f: &mut eframe::Frame) {
        let mut v = egui::Visuals::dark(); v.panel_fill = Color32::from_rgb(24, 25, 29); v.widgets.inactive.rounding = Rounding::same(10.0); v.widgets.hovered.rounding = Rounding::same(10.0); v.window_rounding = Rounding::same(18.0); ctx.set_visuals(v);
        let accent = Color32::from_rgb(56, 189, 248);
        egui::TopBottomPanel::top("top").show(ctx, |ui| { ui.add_space(8.0); ui.horizontal(|ui| { ui.label(RichText::new("图吧工具箱 CE").size(23.0).strong()); ui.label(RichText::new(format!("Windows 原生版 v{} · Rust 原生界面", VERSION)).size(12.0).color(Color32::from_rgb(150, 160, 175))); }); ui.add_space(8.0); });
        egui::SidePanel::left("nav").exact_width(190.0).show(ctx, |ui| {
            ui.add_space(8.0); for (i, (name, desc)) in TOOLS.iter().enumerate() {
                let selected = self.tab == i;
                if ui.add_sized([168.0, 36.0], egui::Button::new(RichText::new(format!("  {name}")).color(if selected { Color32::from_rgb(230, 245, 255) } else { Color32::from_rgb(200, 208, 220) })).fill(if selected { Color32::from_rgb(38, 70, 96) } else { Color32::TRANSPARENT }).rounding(10.0)).on_hover_text(*desc).clicked() { self.tab = i; }
                ui.add_space(2.0);
            }
            ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| { ui.add_space(8.0); ui.label(RichText::new("依据 luolangaga/tubatools CE\n135 款目录 · 本端内置 6 项原生工具").size(10.0).color(Color32::from_rgb(120, 130, 145))); });
        });
        egui::CentralPanel::default().show(ctx, |ui| {
            let (name, desc) = TOOLS[self.tab];
            ui.add_space(12.0); ui.label(RichText::new(name).size(22.0).strong()); ui.label(RichText::new(desc).size(12.0).color(Color32::from_rgb(150, 160, 175))); ui.add_space(10.0);
            let action_label = match self.tab { 0 => "🔍 读取硬件信息", 1 => "▶ 运行 CPU 跑分", 2 => "💾 运行磁盘写入测速", 3 => "📂 刷新存储概览", 4 => "🌐 读取环境变量", _ => "📋 生成目录摘要" };
            if ui.add(egui::Button::new(RichText::new(action_label).strong()).fill(accent).rounding(16.0)).clicked() {
                self.log = match self.tab { 0 => hw_info(), 1 => bench_cpu(), 2 => bench_disk(), 3 => storage_info(), 4 => self.env_text.clone(), _ => TOOLS.iter().map(|(n, d)| format!("• {n} — {d}")).collect::<Vec<_>>().join("\n") };
            }
            ui.add_space(10.0);
            egui::Frame::none().fill(Color32::from_rgb(34, 36, 42)).rounding(Rounding::same(16.0)).inner_margin(16.0).show(ui, |ui| {
                ui.set_min_size(egui::vec2(ui.available_width(), 460.0));
                egui::ScrollArea::vertical().show(ui, |ui| { ui.add(egui::Label::new(RichText::new(&self.log).monospace()).wrap()); });
            });
        });
    }
}
fn main() -> eframe::Result<()> {
    let opts = eframe::NativeOptions { viewport: egui::ViewportBuilder::default().with_inner_size([1120.0, 720.0]).with_title("图吧工具箱 CE"), ..Default::default() };
    eframe::run_native("图吧工具箱 CE", opts, Box::new(|cc| Ok(Box::new(App::new(cc)))))
}
