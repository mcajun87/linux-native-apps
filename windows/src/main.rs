#![windows_subsystem = "windows"]
use eframe::egui::{self, Color32, Rounding, Frame, Margin, RichText, Stroke, Vec2};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::process::Command;

const URL: &str = "https://www.doubao.com/download/";
const VERSION: &str = "1.0.0";

#[derive(Serialize, Deserialize, Default)]
struct Prefs {
    dark: Option<bool>,
    history: Vec<String>,
}

fn cfg_path() -> PathBuf {
    let base = std::env::var("APPDATA").map(PathBuf::from).unwrap_or_else(|_| PathBuf::from("."));
    base.join("doubao-official-windows").join("config.json")
}
fn load_prefs() -> Prefs {
    fs::read_to_string(cfg_path()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}
fn save_prefs(p: &Prefs) {
    let path = cfg_path();
    if let Some(d) = path.parent() { let _ = fs::create_dir_all(d); }
    let _ = fs::write(path, serde_json::to_string_pretty(p).unwrap_or_default());
}
fn open_url() -> Result<(), String> {
    Command::new("rundll32")
        .args(["url.dll,FileProtocolHandler", URL])
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("无法调用系统浏览器：{}", e))
}

struct App {
    dark: bool,
    tab: usize,
    history: Vec<String>,
    status: String,
    font_ready: bool,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>, dark: bool, history: Vec<String>) -> Self {
        let mut fonts = egui::FontDefinitions::default();
        {
            let bytes: &'static [u8] = include_bytes!("../assets/fonts/SourceHanSansCN-Regular.otf");
            fonts.font_data.insert("source_han".into(), egui::FontData::from_static(bytes).into());
            for fam in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
                fonts.families.entry(fam).or_default().insert(0, "source_han".into());
            }
            cc.egui_ctx.set_fonts(fonts);
        }
        Self { dark, tab: 0, history, status: String::new(), font_ready: true }
    }
    fn palette(&self) -> (Color32, Color32, Color32, Color32, Color32, Color32) {
        if self.dark {
            (Color32::from_rgb(15, 15, 19), Color32::from_rgb(26, 26, 32), Color32::from_rgb(243, 242, 247), Color32::from_rgb(163, 162, 174), Color32::from_rgb(179, 156, 255), Color32::from_rgb(53, 43, 82))
        } else {
            (Color32::from_rgb(245, 245, 249), Color32::WHITE, Color32::from_rgb(27, 27, 31), Color32::from_rgb(111, 111, 122), Color32::from_rgb(104, 72, 216), Color32::from_rgb(236, 229, 255))
        }
    }
    fn card_frame(&self, bg: Color32, stroke_c: Color32) -> Frame {
        Frame::none().fill(bg).rounding(Rounding::same(24.0)).inner_margin(Margin::same(16.0)).stroke(Stroke::new(1.0, stroke_c))
    }
    fn pill(&self, ui: &mut egui::Ui, text: &str, selected: bool, accent: Color32, soft: Color32, muted: Color32) -> egui::Response {
        let btn = egui::Button::new(RichText::new(text).size(13.0).color(if selected { accent } else { muted }))
            .fill(if selected { soft } else { Color32::from_rgba_unmultiplied(0, 0, 0, 0) })
            .rounding(Rounding::same(100.0))
            .stroke(Stroke::new(1.0, if selected { soft } else { Color32::from_rgb(200, 200, 210) }));
        ui.add_sized([ui.available_width() / 3.0 - 6.0, 34.0], btn)
    }
    fn find_doubao() -> Option<PathBuf> {
        let mut roots = Vec::new();
        if let Ok(v) = std::env::var("LOCALAPPDATA") { roots.push(PathBuf::from(&v).join("Programs")); }
        if let Ok(v) = std::env::var("ProgramFiles") { roots.push(PathBuf::from(&v)); }
        if let Ok(v) = std::env::var("ProgramFiles(x86)") { roots.push(PathBuf::from(&v)); }
        let mut stack = roots;
        let mut steps = 0;
        while let Some(dir) = stack.pop() {
            steps += 1; if steps > 4000 { break; }
            let rd = match fs::read_dir(&dir) { Ok(r) => r, Err(_) => continue };
            for e in rd.flatten() {
                let p = e.path();
                if p.is_dir() { stack.push(p); continue; }
                let n = e.file_name().to_string_lossy().to_ascii_lowercase();
                if n == "doubaowork.exe" || n == "doubao.exe" { return Some(p); }
            }
        }
        None
    }
    fn do_open(&mut self) {
        let stamp = chrono::Local::now().format("%Y-%m-%d %H:%M").to_string();
        if let Some(exe) = Self::find_doubao() {
            match Command::new(&exe).spawn() {
                Ok(_) => {
                    self.history.insert(0, format!("{}  已启动官方客户端：{}", stamp, exe.display()));
                    self.status = format!("已启动官方客户端：{}", exe.display());
                }
                Err(e) => self.status = format!("启动官方客户端失败：{}", e),
            }
        } else {
            match open_url() {
                Ok(_) => {
                    self.history.insert(0, format!("{}  未检测到客户端，已打开官方下载页", stamp));
                    self.status = "未检测到本机客户端，已打开官方下载页".into();
                }
                Err(e) => self.status = e,
            }
        }
        self.history.truncate(30);
        save_prefs(&Prefs { dark: Some(self.dark), history: self.history.clone() });
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let (bg, card, text, muted, accent, soft) = self.palette();
        let mut v = egui::Visuals::light();
        v.panel_fill = bg;
        v.override_text_color = Some(text);
        v.window_fill = card;
        if self.dark { v = egui::Visuals::dark(); v.panel_fill = bg; v.override_text_color = Some(text); v.window_fill = card; }
        ctx.set_visuals(v);
        let stroke_c = if self.dark { Color32::from_rgb(43, 43, 52) } else { Color32::from_rgb(229, 229, 236) };

        egui::TopBottomPanel::top("top").frame(Frame::none().fill(bg).inner_margin(Margin::symmetric(18.0, 12.0))).show(ctx, |ui| {
            ui.horizontal(|ui| {
                let logo = egui::Button::new(RichText::new("豆").color(Color32::WHITE).size(18.0).strong()).fill(accent).rounding(Rounding::same(12.0));
                ui.add_sized([36.0, 36.0], logo);
                ui.add_space(8.0);
                ui.label(RichText::new("豆包官方客户端").size(20.0).strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add(egui::Button::new(if self.dark { "浅色" } else { "深色" }).rounding(Rounding::same(100.0))).clicked() {
                        self.dark = !self.dark;
                        save_prefs(&Prefs { dark: Some(self.dark), history: self.history.clone() });
                    }
                });
            });
        });

        egui::TopBottomPanel::bottom("nav").frame(Frame::none().fill(card).inner_margin(Margin::symmetric(14.0, 10.0)).stroke(Stroke::new(1.0, stroke_c))).show(ctx, |ui| {
            ui.horizontal(|ui| {
                for (i, label) in ["启动", "记录", "关于"].iter().enumerate() {
                    let selected = self.tab == i;
                    let btn = egui::Button::new(RichText::new(*label).size(14.0).color(if selected { accent } else { muted }))
                        .fill(if selected { soft } else { Color32::TRANSPARENT })
                        .rounding(Rounding::same(100.0));
                    if ui.add_sized([(ui.available_width() - 12.0) / 3.0, 40.0], btn).clicked() { self.tab = i; }
                }
            });
        });

        egui::CentralPanel::default().frame(Frame::none().fill(bg).inner_margin(Margin::same(16.0))).show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                match self.tab {
                    0 => {
                        self.card_frame(card, stroke_c).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(RichText::new("独立网页入口").size(12.0).color(accent));
                            ui.add_space(8.0);
                            ui.label(RichText::new("豆包官方客户端").size(26.0).strong());
                            ui.add_space(4.0);
                            ui.label(RichText::new("Windows 原生客户端入口：检测并启动本机官方豆包客户端；未安装时跳转官方下载页。不依赖 Wine。").size(14.0).color(muted));
                            ui.add_space(12.0);
                            Frame::none().fill(soft).rounding(Rounding::same(14.0)).inner_margin(Margin::symmetric(12.0, 10.0)).show(ui, |ui| {
                                ui.label(RichText::new(URL).size(13.5).color(accent));
                            });
                            ui.add_space(12.0);
                            let open = egui::Button::new(RichText::new("启动官方客户端 / 打开下载页").size(15.0).color(Color32::WHITE).strong()).fill(accent).rounding(Rounding::same(16.0));
                            if ui.add_sized([ui.available_width(), 48.0], open).clicked() { self.do_open(); }
                            ui.add_space(8.0);
                            let copy = egui::Button::new(RichText::new("复制官方下载页").size(15.0)).fill(card).rounding(Rounding::same(16.0)).stroke(Stroke::new(1.0, stroke_c));
                            if ui.add_sized([ui.available_width(), 46.0], copy).clicked() {
                                ctx.copy_text(URL.to_string());
                                self.status = "网址已复制".into();
                            }
                            if !self.status.is_empty() { ui.add_space(8.0); ui.label(RichText::new(&self.status).size(13.0).color(muted)); }
                        });
                        ui.add_space(14.0);
                        ui.label(RichText::new("说明").size(12.5).strong().color(muted));
                        self.card_frame(card, stroke_c).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            for line in [
                                "• 本软件为 Windows 原生入口，不依赖 Wine、不内嵌网页。",
                                "• 不保存账号与浏览器数据，不含任何系统电源动作。",
                            ] { ui.label(RichText::new(line).size(13.5).color(muted)); }
                        });
                    }
                    1 => {
                        self.card_frame(card, stroke_c).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(RichText::new("最近打开记录").size(18.0).strong());
                            if self.history.is_empty() {
                                ui.label(RichText::new("还没有打开记录。").size(13.5).color(muted));
                            } else {
                                for line in &self.history { ui.add_space(4.0); ui.label(RichText::new(line).size(13.5)); }
                            }
                        });
                        ui.add_space(12.0);
                        let clear = egui::Button::new("清空记录").rounding(Rounding::same(16.0));
                        if ui.add_sized([ui.available_width(), 44.0], clear).clicked() {
                            self.history.clear();
                            save_prefs(&Prefs { dark: Some(self.dark), history: vec![] });
                        }
                    }
                    _ => {
                        self.card_frame(card, stroke_c).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(RichText::new(format!("豆包官方客户端 Windows 原生入口 {}", VERSION)).size(17.0).strong());
                            ui.add_space(6.0);
                            ui.label(RichText::new("Windows 原生入口 · 澎湃 4 / ColorOS 17 / One UI 9.5 风格\n思源黑体 Source Han Sans 已随包内置并应用。Android/iOS 端为独立原生客户端入口。").size(13.5).color(muted));
                        });
                        ui.add_space(12.0);
                        let exit = egui::Button::new("退出软件").rounding(Rounding::same(16.0));
                        if ui.add_sized([ui.available_width(), 44.0], exit).clicked() { ctx.send_viewport_cmd(egui::ViewportCommand::Close); }
                    }
                }
                ui.allocate_space(Vec2::new(0.0, 8.0));
            });
        });
    }
}

fn main() -> eframe::Result<()> {
    let prefs = load_prefs();
    let dark = prefs.dark.unwrap_or(false);
    let hist = prefs.history.clone();
    let options = eframe::NativeOptions { viewport: egui::ViewportBuilder::default().with_inner_size([560.0, 760.0]).with_title("豆包官方客户端"), ..Default::default() };
    eframe::run_native("豆包官方客户端", options, Box::new(move |cc| Ok(Box::new(App::new(cc, dark, hist)))))
}
