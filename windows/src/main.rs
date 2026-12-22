#![windows_subsystem = "windows"]
use eframe::egui::{self, Color32, FontData, FontDefinitions, FontFamily, RichText, Rounding};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const VERSION: &str = "1.0.0";
const FONT: &[u8] = include_bytes!("../assets/fonts/SourceHanSansCN-Regular.otf");
const EXT: &[&str] = &["7z","zip","tar","gz","tgz","xz","bz2","rar","iso","deb","rpm","wim","cab","apk","jar"];
#[derive(Serialize, Deserialize, Default)]
struct Cfg { dark: bool, path: String, #[serde(default)] selected: String }
fn cfg_path() -> PathBuf { std::env::var("APPDATA").map(PathBuf::from).unwrap_or_else(|_| PathBuf::from(".")).join("sevenzip-native").join("config.json") }
fn load() -> Cfg { fs::read_to_string(cfg_path()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_else(|| Cfg { path: std::env::var("USERPROFILE").unwrap_or_else(|_| "C:\\".into()), ..Default::default() }) }
fn save(c: &Cfg) { let p = cfg_path(); if let Some(d) = p.parent() { let _ = fs::create_dir_all(d); } let _ = fs::write(p, serde_json::to_string_pretty(c).unwrap_or_default()); }
fn is_archive(p: &Path) -> bool { p.extension().and_then(|e| e.to_str()).map(|e| EXT.contains(&e.to_ascii_lowercase().as_str())).unwrap_or(false) }
fn human(n: u64) -> String { if n < 1024 { return format!("{} B", n); } let u = ["KB","MB","GB","TB"]; let mut v = n as f64 / 1024.0; let mut i = 0; while v >= 1024.0 && i < u.len()-1 { v /= 1024.0; i += 1; } format!("{:.1} {}", v, u[i]) }
fn list_archive(p: &str) -> String {
    match Command::new("tar").args(["-tf", p]).output() {
        Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).lines().take(800).collect::<Vec<_>>().join("\n"),
        Ok(o) => format!("无法列出：{}（Windows 内置 bsdtar 支持 zip/tar/7z 等）", String::from_utf8_lossy(&o.stderr).trim()),
        Err(e) => format!("无法启动 tar：{}", e),
    }
}
fn extract_archive(p: &str, dest: &str) -> String {
    let _ = fs::create_dir_all(dest);
    match Command::new("tar").args(["-xf", p, "-C", dest]).output() {
        Ok(o) if o.status.success() => format!("✔ 已解压到 {}\n{}", dest, list_archive(dest)),
        Ok(o) => format!("解压失败：{}", String::from_utf8_lossy(&o.stderr)),
        Err(e) => format!("无法启动 tar：{}", e),
    }
}
fn make_archive(out: &str, src: &str) -> String {
    let flag = if out.to_ascii_lowercase().ends_with(".zip") { "-a" } else { "-a" };
    match Command::new("tar").args([flag, "-cf", out, "-C", src, "."]).output() {
        Ok(o) if o.status.success() => format!("✔ 已创建 {}", out),
        Ok(o) => format!("创建失败：{}", String::from_utf8_lossy(&o.stderr)),
        Err(e) => format!("无法启动 tar：{}", e),
    }
}
struct App { cfg: Cfg, path_input: String, out_input: String, log: String, entries: Vec<(String, u64, bool)>, archive: Option<String>, archive_list: String }
impl App {
    fn new(cc: &eframe::CreationContext) -> Self {
        let mut fonts = FontDefinitions::default();
        fonts.font_data.insert("cn".into(), FontData::from_static(FONT));
        fonts.families.get_mut(&FontFamily::Proportional).unwrap().insert(0, "cn".into());
        fonts.families.get_mut(&FontFamily::Monospace).unwrap().push("cn".into());
        cc.egui_ctx.set_fonts(fonts);
        let cfg = load();
        let mut a = Self { path_input: cfg.path.clone(), out_input: String::new(), log: String::from("就绪：选择一个目录或压缩包"), cfg, entries: vec![], archive: None, archive_list: String::new() };
        a.browse(&a.path_input.clone()); a
    }
    fn browse(&mut self, p: &str) {
        let path = PathBuf::from(p.trim().trim_matches('"'));
        if path.is_dir() {
            self.archive = None; self.archive_list.clear(); self.cfg.path = path.to_string_lossy().to_string(); self.path_input = self.cfg.path.clone(); save(&self.cfg);
            self.entries.clear();
            if let Ok(rd) = fs::read_dir(&path) {
                for e in rd.flatten() { let ep = e.path(); let md = e.metadata().ok(); let folder = ep.is_dir(); let name = e.file_name().to_string_lossy().to_string(); if name.starts_with('.') { continue; } self.entries.push((name, md.map(|m| m.len()).unwrap_or(0), folder)); }
            }
            self.entries.sort_by(|a,b| b.2.cmp(&a.2).then_with(|| a.0.to_lowercase().cmp(&b.0.to_lowercase())));
            self.log = format!("目录：{} · {} 项", self.cfg.path, self.entries.len());
        } else if is_archive(&path) && path.is_file() {
            self.archive = Some(path.to_string_lossy().to_string()); self.archive_list = list_archive(&self.archive.clone().unwrap());
            self.log = format!("压缩包：{}", path.display());
        } else { self.log = "路径不存在，或不是目录/受支持的压缩包".into(); }
    }
    fn open_selected(&mut self, name: &str, folder: bool) {
        let p = Path::new(&self.cfg.path).join(name);
        if folder { self.browse(&p.to_string_lossy()); }
        else if is_archive(&p) { self.cfg.selected = p.to_string_lossy().to_string(); self.browse(&p.to_string_lossy()); }
        else { self.cfg.selected = p.to_string_lossy().to_string(); self.log = format!("已选择：{}（{}）", p.display(), human(fs::metadata(&p).map(|m| m.len()).unwrap_or(0))); }
    }
}
impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _f: &mut eframe::Frame) {
        let dark = self.cfg.dark;
        let mut vis = if dark { egui::Visuals::dark() } else { egui::Visuals::light() };
        vis.window_rounding = Rounding::same(16.0); vis.widgets.noninteractive.rounding = Rounding::same(12.0); vis.widgets.inactive.rounding = Rounding::same(12.0); vis.widgets.hovered.rounding = Rounding::same(12.0);
        ctx.set_visuals(vis);
        let accent = Color32::from_rgb(10, 102, 255);
        egui::TopBottomPanel::top("top").show(ctx, |ui| {
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("7-Zip 文件管理器").size(24.0).strong());
                ui.label(RichText::new(format!("Rust 原生版 v{} · Windows 内置 bsdtar 引擎", VERSION)).size(12.0));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add(egui::Button::new(if dark { "☀ 浅色" } else { "🌙 深色" }).rounding(16.0)).clicked() { self.cfg.dark = !dark; save(&self.cfg); }
                    ui.label(RichText::new("ZIP/TAR/7Z 浏览 · 解压 · 新建").color(accent).strong());
                });
            });
            ui.add_space(8.0);
        });
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.horizontal(|ui| {
                if ui.button("↑ 上级").clicked() { let p = Path::new(&self.cfg.path).parent().map(|x| x.to_string_lossy().to_string()).unwrap_or_else(|| self.cfg.path.clone()); self.browse(&p); }
                if ui.button("主目录").clicked() { let h = std::env::var("USERPROFILE").unwrap_or_else(|_| "C:\\".into()); self.browse(&h); }
                if ui.button("刷新").clicked() { let p = self.path_input.clone(); self.browse(&p); }
                let r = ui.add(egui::TextEdit::singleline(&mut self.path_input).desired_width(500.0).hint_text("输入目录或压缩包路径"));
                if ui.add(egui::Button::new("前往").fill(accent)).clicked() || (r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))) { let p = self.path_input.clone(); self.browse(&p); }
            });
            ui.add_space(8.0);
            let mut action: Option<(String, bool)> = None;
            ui.columns(2, |cols| {
                cols[0].group(|ui| { ui.set_min_height(460.0); ui.label(RichText::new(if self.archive.is_some() { "压缩包内容（tar 列表）" } else { "文件列表（双击/单击进入）" }).strong()); ui.separator();
                    egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
                        if let Some(a) = &self.archive { ui.label(RichText::new(format!("压缩包：{}", a)).size(12.0)); ui.monospace(&self.archive_list); }
                        else { for (n, sz, folder) in self.entries.clone() { let txt = format!("{} {}    {}", if folder { "📁" } else { "📄" }, n, if folder { "目录".into() } else { human(sz) }); if ui.add(egui::Button::new(txt).frame(false)).clicked() { action = Some((n, folder)); } } }
                    });
                });
                cols[1].group(|ui| { ui.set_min_height(460.0); ui.label(RichText::new("输出与操作日志").strong()); ui.separator();
                    ui.label("解压/新建目标目录（Windows 路径）："); ui.add(egui::TextEdit::singleline(&mut self.out_input).desired_width(f32::INFINITY).hint_text("例如 D:\\7z-output"));
                    ui.horizontal(|ui| {
                        if ui.add(egui::Button::new("📦 解压当前压缩包").fill(accent)).clicked() { if let Some(a) = self.archive.clone() { let d = if self.out_input.trim().is_empty() { Path::new(&a).with_extension("").to_string_lossy().to_string() } else { self.out_input.clone() }; self.log = extract_archive(&a, &d); } else { self.log = "请先打开一个压缩包".into(); } }
                        if ui.add(egui::Button::new("➕ 将当前目录打包为 ZIP").rounding(14.0)).clicked() { let out = if self.out_input.trim().is_empty() { "archive_out.zip".into() } else { self.out_input.clone() }; self.log = make_archive(&out, &self.cfg.path); }
                        if ui.add(egui::Button::new("✓ 测试/刷新列表")).clicked() { if let Some(a) = self.archive.clone() { self.archive_list = list_archive(&a); self.log = "已重新读取压缩包目录".into(); } }
                    });
                    ui.add_space(8.0); ui.separator();
                    egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| { ui.add(egui::Label::new(RichText::new(&self.log).monospace()).wrap()); });
                });
            });
            if let Some((n, f)) = action { self.open_selected(&n, f); }
            ui.add_space(4.0); ui.label(RichText::new(&self.log).size(12.0).color(accent));
        });
    }
}
fn main() -> eframe::Result<()> {
    let opts = eframe::NativeOptions { viewport: egui::ViewportBuilder::default().with_inner_size([1120.0, 700.0]).with_title("7-Zip 文件管理器 Rust 原生版"), ..Default::default() };
    eframe::run_native("7-Zip 文件管理器", opts, Box::new(|cc| Ok(Box::new(App::new(cc)))))
}
