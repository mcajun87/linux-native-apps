#![windows_subsystem = "windows"]
use eframe::egui::{self, Color32, FontData, FontDefinitions, FontFamily, RichText, Rounding};
use std::process::Command;

const VERSION: &str = "2.0.1";
const FONT: &[u8] = include_bytes!("../assets/fonts/SourceHanSansCN-Regular.otf");
fn ps(script: &str) -> String {
    match Command::new("powershell").args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", script]).output() {
        Ok(o) => { let mut s = String::from_utf8_lossy(&o.stdout).trim().to_string(); if s.is_empty() { s = String::from_utf8_lossy(&o.stderr).trim().to_string(); } s }
        Err(e) => format!("无法调用 PowerShell：{e}"),
    }
}
fn run(prog: &str, args: &[&str]) -> String {
    match Command::new(prog).args(args).output() { Ok(o) => { let mut s = String::from_utf8_lossy(&o.stdout).to_string(); if s.trim().is_empty() { s = String::from_utf8_lossy(&o.stderr).to_string(); } if o.status.success() { s.trim().to_string() } else { format!("失败（退出码 {:?}）：{}", o.status.code(), s.trim()) } }, Err(e) => format!("无法运行 {prog}：{e}") }
}
fn battery() -> String {
    ps("Get-CimInstance Win32_Battery | ForEach-Object { \"名称: $($_.Name)`n设备ID: $($_.DeviceID)`n电量: $($_.EstimatedChargeRemaining)%`n状态: $($_.BatteryStatus) (1=放电 2=接通电源)`n设计电压: $($_.DesignVoltage) mV\" }")
}
fn hardware() -> String {
    ps("$os=Get-CimInstance Win32_OperatingSystem; $cs=Get-CimInstance Win32_ComputerSystem; $cpu=Get-CimInstance Win32_Processor | Select-Object -First 1; \"机型: $($cs.Manufacturer) $($cs.Model)`n系统: $($os.Caption) $($os.Version)`n处理器: $($cpu.Name) ($($cpu.NumberOfCores) 核 / $($cpu.NumberOfLogicalProcessors) 线程)`n内存: {0:N1} GB`nBIOS: $((Get-CimInstance Win32_BIOS).SMBIOSBIOSVersion)\" -f ($cs.TotalPhysicalMemory/1GB)")
}
fn plans() -> String { run("powercfg", &["/list"]) }
fn startups() -> String {
    let a = run("reg", &["query", "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Run"]); let b = run("reg", &["query", "HKLM\\Software\\Microsoft\\Windows\\CurrentVersion\\Run"]);
    format!("=== 当前用户启动项 ===\n{}\n\n=== 系统级启动项 ===\n{}", a, b)
}
struct App { tab: usize, log: String, info: String, battery: String, refresh_tick: u64 }
impl App {
    fn new(cc: &eframe::CreationContext) -> Self {
        let mut f = FontDefinitions::default(); f.font_data.insert("cn".into(), FontData::from_static(FONT)); f.families.get_mut(&FontFamily::Proportional).unwrap().insert(0, "cn".into()); cc.egui_ctx.set_fonts(f);
        Self { tab: 0, log: "ThinkPad 电脑管家 Windows 原生版：Lenovo Vantage 风格原生界面（Rust + eframe）。".into(), info: String::new(), battery: String::new(), refresh_tick: 0 }
    }
    fn refresh_batt(&mut self) { self.battery = battery(); }
}
impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _f: &mut eframe::Frame) {
        let mut v = egui::Visuals::light(); v.panel_fill = Color32::from_rgb(245, 247, 251); v.window_fill = Color32::WHITE; v.widgets.inactive.rounding = Rounding::same(10.0); v.widgets.hovered.rounding = Rounding::same(10.0); v.widgets.inactive.bg_fill = Color32::from_rgb(236, 241, 250); v.widgets.inactive.weak_bg_fill = Color32::from_rgb(236, 241, 250); ctx.set_visuals(v);
        let accent = Color32::from_rgb(10, 102, 255); let ink = Color32::from_rgb(24, 34, 54); let sub = Color32::from_rgb(100, 114, 140);
        egui::TopBottomPanel::top("top").frame(egui::Frame::none().fill(Color32::WHITE)).show(ctx, |ui| { ui.add_space(10.0); ui.horizontal(|ui| { ui.label(RichText::new("ThinkPad 电脑管家").size(23.0).strong().color(ink)); ui.label(RichText::new(format!("Windows 原生版 v{VERSION}")).size(12.0).color(sub)); ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { if ui.add(egui::Button::new("刷新").fill(Color32::from_rgb(228, 238, 255)).rounding(14.0)).clicked() { self.refresh_batt(); self.log = "已刷新电池与系统信息".into(); } }); }); ui.add_space(10.0); });
        egui::SidePanel::left("nav").exact_width(190.0).frame(egui::Frame::none().fill(Color32::from_rgb(251, 252, 255))).show(ctx, |ui| {
            ui.add_space(12.0); let items = [("首页", 0usize), ("电池养护", 1), ("散热与性能", 2), ("硬件信息", 3), ("启动项", 4)]; let mut go: Option<usize> = None;
            for (name, i) in items { if ui.add_sized([164.0, 38.0], egui::Button::new(RichText::new(format!("  {name}")).color(if self.tab == i { accent } else { ink })).fill(if self.tab == i { Color32::from_rgb(226, 237, 255) } else { Color32::TRANSPARENT }).rounding(12.0)).clicked() { go = Some(i); } ui.add_space(3.0); }
            if let Some(i) = go { self.tab = i; if i == 1 { self.refresh_batt(); } if i == 3 { self.info = String::new(); } if i == 4 { self.info = startups(); } }
            ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| { ui.add_space(12.0); ui.label(RichText::new("本地原生管理 · 非联网\nRust · eframe · 无 Electron").size(11.0).color(sub)); });
        });
        egui::CentralPanel::default().show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.add_space(14.0);
                match self.tab {
                    0 => {
                        egui::Frame::none().fill(Color32::from_rgb(14, 108, 255)).rounding(Rounding::same(22.0)).inner_margin(22.0).show(ui, |ui| {
                            ui.set_min_width(ui.available_width()); ui.label(RichText::new("Lenovo ThinkPad · Windows 原生管理").size(13.0).color(Color32::from_rgb(220, 235, 255))); ui.add_space(4.0); ui.label(RichText::new("ThinkPad 电脑").size(30.0).strong().color(Color32::WHITE)); ui.add_space(6.0); ui.label(RichText::new("电池、性能模式、硬件与启动项集中管理").size(13.0).color(Color32::from_rgb(220, 235, 255)));
                        });
                        ui.add_space(12.0);
                        ui.columns(2, |cols| { cols[0].group(|ui| { ui.label(RichText::new("设备信息").strong().color(ink)); ui.separator(); if ui.add(egui::Button::new("读取完整硬件信息").fill(accent).rounding(12.0)).clicked() { self.info = hardware(); } ui.add_space(6.0); ui.add(egui::Label::new(RichText::new(if self.info.is_empty() { "点击按钮读取型号、系统、CPU、内存、BIOS。" } else { &self.info }).size(12.0)).wrap()); }); cols[1].group(|ui| { ui.label(RichText::new("电池状态").strong().color(ink)); ui.separator(); if ui.add(egui::Button::new("读取电池信息").fill(accent).rounding(12.0)).clicked() { self.refresh_batt(); } ui.add_space(6.0); ui.add(egui::Label::new(RichText::new(if self.battery.is_empty() { "点击读取 Win32_Battery 信息。" } else { &self.battery }).size(12.0)).wrap()); }); });
                    }
                    1 => { ui.label(RichText::new("电池养护").size(22.0).strong().color(ink)); ui.label(RichText::new("Windows 端通过 Win32_Battery 读取电量与状态；ThinkPad EC 充电阈值（如 80% 停充）需要 Lenovo 驱动/ACPI 接口，本端未内置驱动。").size(12.0).color(sub)); ui.add_space(10.0); egui::Frame::none().fill(Color32::WHITE).rounding(Rounding::same(18.0)).inner_margin(18.0).show(ui, |ui| { ui.set_min_width(ui.available_width()); ui.label(RichText::new("当前电池").strong().color(ink)); ui.add_space(6.0); ui.add(egui::Label::new(RichText::new(if self.battery.is_empty() { "点击下方读取" } else { &self.battery }).size(13.0)).wrap()); ui.add_space(8.0); if ui.add(egui::Button::new("刷新电池信息").fill(accent).rounding(12.0)).clicked() { self.refresh_batt(); } }); }
                    2 => { ui.label(RichText::new("散热与性能").size(22.0).strong().color(ink)); ui.label(RichText::new("通过 Windows 原生 powercfg 切换电源计划（真实生效），并列出现有计划。温度读取受硬件/驱动限制。").size(12.0).color(sub)); ui.add_space(10.0); ui.horizontal(|ui| {
                            if ui.add(egui::Button::new("节能模式").fill(Color32::from_rgb(226, 237, 255)).rounding(14.0)).clicked() { self.log = run("powercfg", &["/setactive", "a1841308-3541-4fab-bc81-f71556f20b4a"]); }
                            if ui.add(egui::Button::new("平衡模式").fill(accent).rounding(14.0)).clicked() { self.log = run("powercfg", &["/setactive", "381b4222-f694-41f0-9685-ff5bb260df2e"]); }
                            if ui.add(egui::Button::new("高性能模式").fill(Color32::from_rgb(226, 237, 255)).rounding(14.0)).clicked() { self.log = run("powercfg", &["/setactive", "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c"]); }
                            if ui.add(egui::Button::new("列出现有计划").rounding(14.0)).clicked() { self.info = plans(); }
                        }); ui.add_space(8.0); egui::Frame::none().fill(Color32::WHITE).rounding(Rounding::same(18.0)).inner_margin(16.0).show(ui, |ui| { ui.set_min_width(ui.available_width()); ui.add(egui::Label::new(RichText::new(if self.info.is_empty() { &self.log } else { &self.info }).size(12.0).monospace()).wrap()); }); }
                    3 => { ui.label(RichText::new("硬件信息").size(22.0).strong().color(ink)); ui.add_space(8.0); if ui.add(egui::Button::new("读取硬件信息").fill(accent).rounding(12.0)).clicked() { self.info = hardware(); } ui.add_space(8.0); egui::Frame::none().fill(Color32::WHITE).rounding(Rounding::same(18.0)).inner_margin(16.0).show(ui, |ui| { ui.set_min_width(ui.available_width()); ui.add(egui::Label::new(RichText::new(if self.info.is_empty() { "点击读取" } else { &self.info }).size(13.0)).wrap()); }); }
                    _ => { ui.label(RichText::new("启动项").size(22.0).strong().color(ink)); ui.label(RichText::new("只读查看当前用户与系统级 Run 注册表启动项，不做删除/禁用以免误操作。").size(12.0).color(sub)); ui.add_space(8.0); if ui.add(egui::Button::new("刷新启动项").fill(accent).rounding(12.0)).clicked() { self.info = startups(); } ui.add_space(8.0); egui::Frame::none().fill(Color32::WHITE).rounding(Rounding::same(18.0)).inner_margin(16.0).show(ui, |ui| { ui.set_min_width(ui.available_width()); ui.add(egui::Label::new(RichText::new(if self.info.is_empty() { "点击读取" } else { &self.info }).size(11.0).monospace()).wrap()); }); }
                }
                ui.add_space(12.0); ui.label(RichText::new(&self.log).size(12.0).color(sub));
            });
        });
        let _ = self.refresh_tick;
    }
}
fn main() -> eframe::Result<()> {
    let opts = eframe::NativeOptions { viewport: egui::ViewportBuilder::default().with_inner_size([1120.0, 760.0]).with_title("ThinkPad 电脑管家"), ..Default::default() };
    eframe::run_native("ThinkPad 电脑管家", opts, Box::new(|cc| Ok(Box::new(App::new(cc)))))
}
