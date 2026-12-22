#![windows_subsystem = "windows"]
use eframe::egui::{self, Color32, Frame, Margin, RichText, Rounding, Stroke, Vec2};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::process::Command;

const VERSION: &str = "1.0.0";
const FONT: &[u8] = include_bytes!("../assets/fonts/SourceHanSansCN-Regular.otf");
#[derive(Serialize, Deserialize, Clone)] struct Cfg { dark: bool }
impl Default for Cfg { fn default() -> Self { Self { dark: true } } }
fn cfg_path() -> PathBuf { std::env::var("APPDATA").map(PathBuf::from).unwrap_or_else(|_| PathBuf::from(".")).join("odin-assistant").join("config.json") }
fn load() -> Cfg { fs::read_to_string(cfg_path()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default() }
fn save(c: &Cfg) { let p = cfg_path(); if let Some(d) = p.parent() { let _ = fs::create_dir_all(d); } let _ = fs::write(p, serde_json::to_string_pretty(c).unwrap_or_default()); }
fn detect(bin: &str) -> String {
    let mut c = Command::new("where"); c.arg(bin);
    #[cfg(windows)] { use std::os::windows::process::CommandExt; c.creation_flags(0x08000000); }
    match c.output() { Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).lines().next().unwrap_or("已找到").trim().to_string(), _ => "未找到".into() }
}
fn run_cmd(program: &str, args: &[String]) -> String {
    let mut c = Command::new(program); c.args(args);
    #[cfg(windows)] { use std::os::windows::process::CommandExt; c.creation_flags(0x08000000); }
    match c.output() {
        Ok(o) => { let mut s = String::from_utf8_lossy(&o.stdout).to_string(); let e = String::from_utf8_lossy(&o.stderr).to_string(); if !e.trim().is_empty() { s.push_str(&e); } format!("$ {} {}\n{}\n[退出码 {:?}]", program, args.join(" "), s.trim(), o.status.code()) }
        Err(e) => format!("启动 {} 失败：{}", program, e),
    }
}
fn field(ui: &mut egui::Ui, muted: Color32, label: &str, val: &mut String, hint: &str) { ui.label(RichText::new(label).size(12.5).color(muted)); ui.add(egui::TextEdit::singleline(val).hint_text(hint).desired_width(f32::INFINITY)); }
struct App { cfg: Cfg, tab: usize, f_bl: String, f_ap: String, f_cp: String, f_csc: String, f_ums: String, f_dev: String, f_serial: String, f_apk: String, check_only: bool, reboot: bool, redownload: bool, allow_unknown: bool, efs_clear: bool, bl_update: bool, confirm: bool, log: String, busy: bool, rx: Option<std::sync::mpsc::Receiver<String>>, status: String }
impl App {
    fn card(&self) -> Frame { Frame::none().fill(if self.cfg.dark { Color32::from_rgb(26,31,41) } else { Color32::WHITE }).rounding(Rounding::same(24.0)).stroke(Stroke::new(1.0, if self.cfg.dark { Color32::from_rgb(43,50,64) } else { Color32::from_rgb(227,231,239) })).inner_margin(Margin::same(16.0)) }
    fn text(&self) -> Color32 { if self.cfg.dark { Color32::from_rgb(241,244,249) } else { Color32::from_rgb(24,26,32) } }
    fn muted(&self) -> Color32 { if self.cfg.dark { Color32::from_rgb(154,163,178) } else { Color32::from_rgb(107,114,128) } }
    fn accent(&self) -> Color32 { Color32::from_rgb(86,134,255) }
    fn surface(&self) -> Color32 { if self.cfg.dark { Color32::from_rgb(15,18,24) } else { Color32::from_rgb(245,247,251) } }
    fn build_odin_args(&self) -> Result<Vec<String>, String> {
        let mut args: Vec<String> = Vec::new();
        if !self.f_dev.trim().is_empty() { args.push("-d".into()); args.push(self.f_dev.trim().into()); }
        let mut any = false;
        for (flag, v, name) in [("-b", &self.f_bl, "BL"), ("-a", &self.f_ap, "AP"), ("-c", &self.f_cp, "CP"), ("-s", &self.f_csc, "CSC"), ("-u", &self.f_ums, "UMS")] {
            let p = v.trim(); if p.is_empty() { continue; }
            if !std::path::Path::new(p).is_file() { return Err(format!("{} 固件文件不存在：{}", name, p)); }
            args.push(flag.into()); args.push(p.into()); any = true;
        }
        if !any { return Err("请至少填写一个固件文件（BL / AP / CP / CSC / UMS）".into()); }
        if self.check_only { args.insert(0, "--check-only".into()); }
        if self.reboot { args.push("--reboot".into()); } if self.redownload { args.push("--redownload".into()); } if self.allow_unknown { args.push("--allow-unknown".into()); } if self.efs_clear { args.push("--efs-clear".into()); } if self.bl_update { args.push("--bl-update".into()); }
        Ok(args)
    }
    fn exec(&mut self, program: String, args: Vec<String>) {
        if self.busy { self.log.push_str("已有任务在运行，请稍候\n"); return; }
        self.busy = true; self.log.push_str(&format!("$ {} {}\n", program, args.join(" ")));
        let (tx, rx) = std::sync::mpsc::channel(); self.rx = Some(rx);
        std::thread::spawn(move || { let out = run_cmd(&program, &args); let _ = tx.send(out); });
    }
    fn pump(&mut self) { if let Some(rx) = &self.rx { if let Ok(s) = rx.try_recv() { self.log.push_str(&s); self.log.push('\n'); self.busy = false; self.rx = None; } } }
    fn adb(&mut self, mut args: Vec<String>) { let mut full = Vec::new(); if !self.f_serial.trim().is_empty() { full.push("-s".into()); full.push(self.f_serial.trim().into()); } full.append(&mut args); self.exec("adb".into(), full); }
    fn flash(&mut self) {
        if !self.confirm { self.log.push_str("请先勾选「确认固件与机型匹配，刷写会清除数据」\n"); return; }
        match self.build_odin_args() { Ok(a) => { self.log.push_str("用户已确认，开始 odin4…\n"); self.exec("odin4".into(), a); }, Err(e) => { self.log.push_str(&format!("参数错误：{}\n", e)); } }
    }
    fn detect_all(&mut self) {
        if self.busy { return; }
        let script = "$ErrorActionPreference='SilentlyContinue'; Write-Output '== adb devices -l =='; adb devices -l; Write-Output '== fastboot devices =='; fastboot devices; Write-Output '== odin4 -l =='; odin4 -l; exit 0";
        self.exec("powershell".into(), vec!["-NoProfile".into(), "-Command".into(), script.into()]);
    }
}
impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        self.pump(); ctx.request_repaint_after(std::time::Duration::from_millis(150));
        egui::CentralPanel::default().frame(Frame::none().fill(self.surface())).show(ctx, |ui| {
            ui.add_space(10.0);
            ui.horizontal(|ui| { ui.label(RichText::new("◆ 搞机助手").size(22.0).strong().color(self.accent())); ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { if ui.button(if self.cfg.dark { "浅色" } else { "深色" }).clicked() { self.cfg.dark = !self.cfg.dark; save(&self.cfg); } }); });
            ui.add_space(6.0);
            ui.horizontal(|ui| { for (i, name) in ["线刷", "ADB", "关于"].iter().enumerate() { let sel = self.tab == i; let b = egui::Button::new(RichText::new(*name).color(if sel { self.accent() } else { self.muted() })).fill(if sel { Color32::from_rgb(31,45,77) } else { Color32::TRANSPARENT }).rounding(Rounding::same(18.0)); if ui.add_sized([110.0, 36.0], b).clicked() { self.tab = i; } } });
            ui.add_space(8.0);
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                match self.tab {
                    0 => {
                        self.card().show(ui, |ui| {
                            ui.label(RichText::new("Odin4 线刷").size(19.0).strong().color(self.text())); ui.label(RichText::new("填写固件路径（BL / AP / CP / CSC / UMS），校验不会写入设备；实际刷入前需勾选确认。需要本机 PATH 中有 odin4。").size(12.5).color(self.muted()));
                            field(ui, self.muted(), "BL 固件路径", &mut self.f_bl, r"C:\Users\me\Downloads\BL_xxx.tar.md5");
                            field(ui, self.muted(), "AP 固件路径", &mut self.f_ap, r"C:\Users\me\Downloads\AP_xxx.tar.md5");
                            field(ui, self.muted(), "CP 固件路径", &mut self.f_cp, ""); field(ui, self.muted(), "CSC 固件路径", &mut self.f_csc, ""); field(ui, self.muted(), "UMS 固件路径", &mut self.f_ums, ""); field(ui, self.muted(), "USB 设备路径（可选，-d）", &mut self.f_dev, "例如 /dev/bus/usb/001/002");
                            ui.horizontal_wrapped(|ui| { ui.checkbox(&mut self.check_only, "仅校验 PIT/固件（--check-only）"); ui.checkbox(&mut self.reboot, "刷完重启"); ui.checkbox(&mut self.redownload, "redownload"); ui.checkbox(&mut self.allow_unknown, "allow-unknown"); ui.checkbox(&mut self.efs_clear, "efs-clear"); ui.checkbox(&mut self.bl_update, "bl-update"); });
                            ui.add_space(4.0); ui.checkbox(&mut self.confirm, "确认固件与机型匹配，刷写会清除设备数据"); ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                if ui.add_enabled(!self.busy && self.confirm && self.check_only, egui::Button::new("校验固件（不写入）").fill(Color32::from_rgb(31,45,77)).rounding(Rounding::same(14.0))).clicked() { self.exec("odin4".into(), self.build_odin_args().unwrap_or_default()); }
                                if ui.add_enabled(!self.busy && self.confirm && !self.check_only, egui::Button::new(RichText::new("开始刷入").color(Color32::WHITE)).fill(Color32::from_rgb(229,72,77)).rounding(Rounding::same(14.0))).clicked() { self.flash(); }
                                if ui.add_enabled(!self.busy, egui::Button::new("检测设备")).clicked() { self.detect_all(); }
                            });
                            ui.label(RichText::new(format!("后端：odin4［{}］ · adb［{}］ · fastboot［{}］", detect("odin4"), detect("adb"), detect("fastboot"))).size(12.0).color(self.muted()));
                        });
                    }
                    1 => {
                        self.card().show(ui, |ui| {
                            ui.label(RichText::new("ADB 快捷工具").size(19.0).strong().color(self.text())); field(ui, self.muted(), "设备序列号（留空自动）", &mut self.f_serial, "serial");
                            ui.horizontal_wrapped(|ui| {
                                if ui.add_enabled(!self.busy, egui::Button::new("设备列表")).clicked() { self.adb(vec!["devices".into(), "-l".into()]); }
                                if ui.add_enabled(!self.busy, egui::Button::new("重启系统")).clicked() { self.adb(vec!["reboot".into()]); }
                                if ui.add_enabled(!self.busy, egui::Button::new("Recovery")).clicked() { self.adb(vec!["reboot".into(), "recovery".into()]); }
                                if ui.add_enabled(!self.busy, egui::Button::new("Bootloader")).clicked() { self.adb(vec!["reboot".into(), "bootloader".into()]); }
                                if ui.add_enabled(!self.busy, egui::Button::new("Download")).clicked() { self.adb(vec!["reboot".into(), "download".into()]); }
                            });
                            field(ui, self.muted(), "APK 路径", &mut self.f_apk, r"C:\Users\me\Downloads\app.apk");
                            if ui.add_enabled(!self.busy, egui::Button::new("安装 APK")).clicked() { if self.f_apk.trim().is_empty() { self.log.push_str("请填写 APK 路径\n"); } else { self.adb(vec!["install".into(), "-r".into(), self.f_apk.trim().into()]); } }
                        });
                         ui.add_space(10.0);
                        self.card().show(ui, |ui| { ui.label(RichText::new("运行日志").size(18.0).strong().color(self.text())); if ui.button("清空日志").clicked() { self.log.clear(); } egui::ScrollArea::vertical().max_height(220.0).show(ui, |ui| { ui.add(egui::TextEdit::multiline(&mut self.log).code_editor().desired_width(f32::INFINITY).desired_rows(12)); }); });
                    }
                    _ => {
                        self.card().show(ui, |ui| { ui.label(RichText::new(format!("搞机助手 {} · Windows 原生版", VERSION)).size(18.0).strong().color(self.text())); ui.label(RichText::new("纯 Rust eframe/egui 原生界面，无 WebView。底层调用 odin4 / adb / fastboot 命令行；不包含电脑关机、重启、睡眠、休眠或锁屏，仅可退出软件。刷机有风险，请确认固件与机型完全匹配。").size(13.0).color(self.muted())); ui.add_space(6.0); if ui.button("退出软件").clicked() { ctx.send_viewport_cmd(egui::ViewportCommand::Close); } });
                    }
                }
                ui.add_space(20.0);
            });
        });
    }
}
fn main() -> eframe::Result<()> {
    let opt = eframe::NativeOptions { viewport: egui::ViewportBuilder::default().with_inner_size([600.0, 860.0]).with_title("搞机助手"), ..Default::default() };
    eframe::run_native("搞机助手", opt, Box::new(|cc| { let mut fonts = egui::FontDefinitions::default(); fonts.font_data.insert("source_han".into(), egui::FontData::from_static(FONT).into()); fonts.families.entry(egui::FontFamily::Proportional).or_default().insert(0, "source_han".into()); fonts.families.entry(egui::FontFamily::Monospace).or_default().push("source_han".into()); cc.egui_ctx.set_fonts(fonts);
        Ok(Box::new(App { cfg: load(), tab: 0, f_bl: String::new(), f_ap: String::new(), f_cp: String::new(), f_csc: String::new(), f_ums: String::new(), f_dev: String::new(), f_serial: String::new(), f_apk: String::new(), check_only: true, reboot: false, redownload: false, allow_unknown: false, efs_clear: false, bl_update: false, confirm: false, log: String::new(), busy: false, rx: None, status: String::new() })) }))
}
