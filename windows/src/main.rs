#![windows_subsystem = "windows"]
use eframe::egui::{self, Color32, ColorImage, FontData, FontDefinitions, FontFamily, RichText, Rounding, TextureHandle, TextureOptions};
use image::DynamicImage;
use std::fs;
use std::path::Path;

const VERSION: &str = "1.0.0";
const FONT: &[u8] = include_bytes!("../assets/fonts/SourceHanSansCN-Regular.otf");

struct App { path: String, log: String, img: Option<DynamicImage>, tex: Option<TextureHandle>, zoom: f32, fit: bool, orig_name: String }
impl App {
    fn new(cc: &eframe::CreationContext) -> Self {
        let mut f = FontDefinitions::default(); f.font_data.insert("cn".into(), FontData::from_static(FONT)); f.families.get_mut(&FontFamily::Proportional).unwrap().insert(0, "cn".into()); cc.egui_ctx.set_fonts(f);
        Self { path: "C:\\Pictures\\photo.jpg".into(), log: "输入图片路径并点击“打开图片”。支持 PNG/JPG/JPEG/WebP/BMP/GIF。".into(), img: None, tex: None, zoom: 1.0, fit: true, orig_name: "image".into() }
    }
    fn upload(&mut self, ctx: &egui::Context) {
        if let Some(im) = &self.img { let rgba = im.to_rgba8(); let (w, h) = rgba.dimensions(); let ci = ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba); self.tex = Some(ctx.load_texture("view", ci, TextureOptions::LINEAR)); }
    }
    fn open(&mut self, ctx: &egui::Context) {
        let p = self.path.trim().trim_matches('"');
        match image::open(p) {
            Ok(im) => { let (w, h) = (im.width(), im.height()); self.orig_name = Path::new(p).file_stem().and_then(|s| s.to_str()).unwrap_or("image").to_string(); self.log = format!("已打开：{} · {}×{} · {}", p, w, h, im.color().bits_per_pixel()); self.img = Some(im); self.zoom = 1.0; self.fit = true; self.upload(ctx); }
            Err(e) => self.log = format!("打开失败：{e}"),
        }
    }
    fn apply(&mut self, ctx: &egui::Context, op: &str) {
        let Some(img) = self.img.take() else { self.log = "请先打开图片".into(); return; };
        let out = match op { "l" => img.rotate270(), "r" => img.rotate90(), "h" => img.fliph(), "v" => img.flipv(), _ => img };
        self.log = format!("{} → {}×{}", match op { "l" => "左旋 90°", "r" => "右旋 90°", "h" => "水平翻转", "v" => "垂直翻转", _ => "处理" }, out.width(), out.height());
        self.img = Some(out); self.upload(ctx);
    }
    fn save(&mut self) {
        let Some(img) = &self.img else { self.log = "请先打开图片".into(); return; };
        let dir = std::env::var("USERPROFILE").map(|h| format!("{h}\\Pictures")).unwrap_or_else(|_| ".".into());
        let _ = fs::create_dir_all(&dir); let out = format!("{dir}\\{}_edited.png", self.orig_name);
        match img.save(&out) { Ok(_) => self.log = format!("✔ 已保存：{out}"), Err(e) => self.log = format!("保存失败：{e}") }
    }
}
impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _f: &mut eframe::Frame) {
        let mut v = egui::Visuals::dark(); v.panel_fill = Color32::from_rgb(23, 26, 32); v.widgets.inactive.rounding = Rounding::same(10.0); v.widgets.hovered.rounding = Rounding::same(10.0); ctx.set_visuals(v);
        let accent = Color32::from_rgb(47, 140, 255);
        egui::TopBottomPanel::top("top").frame(egui::Frame::none().fill(Color32::from_rgb(42, 48, 60))).show(ctx, |ui| {
            ui.add_space(6.0);
            ui.horizontal(|ui| { ui.label(RichText::new("看图王").size(22.0).strong().color(Color32::from_rgb(240, 245, 255))); ui.label(RichText::new(format!("Rust 原生 Windows 版 v{}", VERSION)).size(12.0).color(Color32::from_rgb(170, 182, 202))); });
            ui.horizontal_wrapped(|ui| {
                let r = ui.add(egui::TextEdit::singleline(&mut self.path).desired_width(300.0).hint_text("图片路径"));
                if ui.add(egui::Button::new("打开图片…").fill(accent).rounding(10.0)).clicked() || (r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))) { self.open(ctx); }
                ui.separator();
                if ui.button("＋ 放大").clicked() { self.zoom *= 1.25; self.fit = false; }
                if ui.button("－ 缩小").clicked() { self.zoom = (self.zoom / 1.25).max(0.1); self.fit = false; }
                if ui.button("适应窗口").clicked() { self.fit = true; }
                if ui.button("1:1").clicked() { self.zoom = 1.0; self.fit = false; }
                ui.separator();
                if ui.button("↺ 左旋").clicked() { self.apply(ctx, "l"); }
                if ui.button("↻ 右旋").clicked() { self.apply(ctx, "r"); }
                if ui.button("↔ 水平翻转").clicked() { self.apply(ctx, "h"); }
                if ui.button("↕ 垂直翻转").clicked() { self.apply(ctx, "v"); }
                ui.separator();
                if ui.add(egui::Button::new("💾 另存为 PNG").fill(Color32::from_rgb(58, 67, 84)).rounding(10.0)).clicked() { self.save(); }
            });
            ui.add_space(6.0);
        });
        egui::TopBottomPanel::bottom("status").frame(egui::Frame::none().fill(Color32::from_rgb(38, 43, 54))).show(ctx, |ui| { ui.add_space(3.0); ui.label(RichText::new(&self.log).size(12.0).color(Color32::from_rgb(190, 202, 222))); ui.add_space(3.0); });
        egui::CentralPanel::default().frame(egui::Frame::none().fill(Color32::from_rgb(23, 26, 32))).show(ctx, |ui| {
            if let Some(t) = &self.tex {
                let avail = ui.available_size(); let (iw, ih) = (t.size()[0] as f32, t.size()[1] as f32);
                let s = if self.fit { (avail.x / iw).min(avail.y / ih).min(1.0) } else { self.zoom };
                let size = egui::vec2(iw * s, ih * s); let rect = egui::Rect::from_center_size(ui.max_rect().center(), size);
                ui.put(rect, egui::Image::new((t.id(), size)));
            } else { ui.centered_and_justified(|ui| { ui.label(RichText::new("尚未打开图片 · 点击上方“打开图片”").size(15.0).color(Color32::from_rgb(140, 152, 172))); }); }
        });
    }
}
fn main() -> eframe::Result<()> {
    let opts = eframe::NativeOptions { viewport: egui::ViewportBuilder::default().with_inner_size([1150.0, 740.0]).with_title("看图王 Rust 原生版"), ..Default::default() };
    eframe::run_native("看图王", opts, Box::new(|cc| Ok(Box::new(App::new(cc)))))
}
