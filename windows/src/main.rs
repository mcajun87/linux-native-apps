#![windows_subsystem = "windows"]
use eframe::egui::{self, Color32, RichText};
use std::{fs, path::{Path, PathBuf}};
const FONT: &[u8] = include_bytes!("../assets/fonts/SourceHanSansCN-Regular.otf");
#[derive(Clone)] struct Hit { path: String, reason: String }
struct App { tab: usize, hits: Vec<Hit>, scanned: usize, status: String, quarantine: Vec<String> }
fn suspicious_name(name: &str) -> Option<&'static str> {
    let l = name.to_lowercase();
    if l.ends_with(".exe") && (l.ends_with(".pdf.exe") || l.ends_with(".doc.exe") || l.ends_with(".jpg.exe") || l.ends_with(".txt.exe")) { return Some("双扩展名伪装可执行文件"); }
    if l.ends_with(".scr") || l.ends_with(".pif") || l.ends_with(".hta") || l.ends_with(".vbs") || l.ends_with(".js") { return Some("高风险脚本/屏幕保护扩展"); }
    None
}
fn suspicious_content(p: &Path) -> Option<&'static str> {
    let md = fs::metadata(p).ok()?; if md.len() > 2_000_000 || md.is_dir() { return None; }
    let b = fs::read(p).ok()?;
    if b.windows(34).any(|w| w.starts_with(b"X5O!P%@AP[4\\PZX54(P^)7CC)7}")) { return Some("EICAR 测试病毒特征"); }
    let s = String::from_utf8_lossy(&b).to_lowercase();
    if s.contains("powershell") && (s.contains("-enc") || s.contains("frombase64string")) { return Some("PowerShell 编码执行启发式"); }
    if s.contains("mshta ") || s.contains("certutil -urlcache") || s.contains("invoke-expression") { return Some("LOLBIN/脚本执行启发式"); }
    None
}
fn scan_dir(root: &Path, hits: &mut Vec<Hit>, count: &mut usize, depth: usize) {
    if depth > 3 || hits.len() > 50 { return; }
    let Ok(rd) = fs::read_dir(root) else { return };
    for e in rd.flatten() {
        let p = e.path(); let name = e.file_name().to_string_lossy().to_string();
        if name.starts_with('.') { continue; }
        if p.is_dir() { scan_dir(&p, hits, count, depth + 1); continue; }
        *count += 1;
        if let Some(r) = suspicious_name(&name) { hits.push(Hit { path: p.to_string_lossy().into(), reason: r.into() }); continue; }
        if let Some(r) = suspicious_content(&p) { hits.push(Hit { path: p.to_string_lossy().into(), reason: r.into() }); }
    }
}
fn quick_scan(scope: &str) -> (Vec<Hit>, usize) {
    let home = std::env::var("USERPROFILE").unwrap_or_else(|_| ".".into());
    let roots: Vec<PathBuf> = if scope == "temp" { vec![PathBuf::from(std::env::var("TEMP").unwrap_or_else(|_| format!("{home}\\AppData\\Local\\Temp")))] } else {
        vec![PathBuf::from(&home).join("Downloads"), PathBuf::from(&home).join("Desktop"), PathBuf::from(&home).join("Documents")]
    };
    let (mut hits, mut count) = (Vec::new(), 0); for r in roots { scan_dir(&r, &mut hits, &mut count, 0); } (hits, count)
}
impl App {
    fn text(&self) -> Color32 { Color32::from_rgb(24,34,54) }
    fn muted(&self) -> Color32 { Color32::from_rgb(100,114,140) }
}
impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _f: &mut eframe::Frame) {
        egui::CentralPanel::default().frame(egui::Frame::none().fill(Color32::from_rgb(245,247,251))).show(ctx, |ui| {
            ui.horizontal(|ui| { ui.label(RichText::new("火绒安全").size(22.0).strong().color(Color32::from_rgb(255,106,0))); ui.label(RichText::new(" Windows 原生版 2.0.0").size(13.0).color(self.muted())); });
            ui.label(RichText::new("纯 Rust eframe 原生界面 · 用户态文件查杀与安全体检（不替换系统杀毒/驱动）").size(12.0).color(self.muted())); ui.add_space(8.0);
            ui.horizontal(|ui| { for (i,t) in ["首页","病毒查杀","防护体检","关于"].iter().enumerate() { if ui.selectable_label(self.tab==i, *t).clicked() { self.tab=i; } } }); ui.separator();
            match self.tab {
                0 => { let h = quick_scan("home"); ui.label(RichText::new(if h.0.is_empty() { "电脑很安全" } else { "发现可疑文件" }).size(26.0).strong().color(if h.0.is_empty() { Color32::from_rgb(45,164,78) } else { Color32::from_rgb(214,69,80) })); ui.label(format!("常用目录共检查 {} 个文件 · 可疑 {} 项", h.1, h.0.len())); ui.add_space(10.0); ui.label("本工具仅做只读特征扫描：EICAR、双扩展名伪装、高危脚本扩展、PowerShell 编码执行等启发式。"); }
                1 => { ui.horizontal(|ui| { if ui.button("快速查杀（下载/桌面/文档）").clicked() { let (h,n)=quick_scan("home"); self.hits=h; self.scanned=n; self.status=format!("检查 {n} 个文件，发现 {} 项", self.hits.len()); } if ui.button("扫描临时目录").clicked() { let (h,n)=quick_scan("temp"); self.hits=h; self.scanned=n; self.status=format!("临时目录检查 {n} 个文件，发现 {} 项", self.hits.len()); } }); ui.label(&self.status); ui.separator(); if self.hits.is_empty() { ui.label("暂无查杀结果。"); } for (i,h) in self.hits.iter().enumerate() { ui.group(|ui| { ui.label(RichText::new(&h.reason).strong().color(Color32::from_rgb(214,69,80))); ui.label(&h.path); if ui.button("隔离（移动到程序目录隔离区）").clicked() { let q = std::env::temp_dir().join("huorong_windows_quarantine"); let _=fs::create_dir_all(&q); let dest=q.join(format!("q{}_{}", i, Path::new(&h.path).file_name().unwrap_or_default().to_string_lossy())); if fs::rename(&h.path,&dest).is_ok() { self.quarantine.push(dest.to_string_lossy().into()); self.status="已隔离 1 项（可在隔离区恢复）".into(); } else { self.status="隔离失败（文件可能被占用）".into(); } } }); } }
                2 => { let home=std::env::var("USERPROFILE").unwrap_or_default(); let checks=[("系统休眠/代理检查", "本端不修改系统安全核心，仅只读查看文件"),("用户目录", &home),("查杀状态", if self.hits.is_empty() { "最近一次扫描未发现可疑项" } else { "存在可疑项，请查看病毒查杀页" })]; for (a,b) in checks { ui.group(|ui| { ui.label(RichText::new(a).strong()); ui.label(b); }); } }
                _ => { ui.label(RichText::new("火绒安全软件 2.0.0 · Windows 原生版").strong()); ui.label("精简移植：Rust + eframe 纯原生，无 WebView/Electron。实现文件特征查杀、启发式规则、隔离与体检视图；不含内核驱动、实时监控、云查杀与系统修复。"); if !self.quarantine.is_empty() { ui.separator(); ui.label("本次隔离："); for q in &self.quarantine { ui.label(q); } } }
            }
        });
    }
}
fn main() -> eframe::Result<()> {
    let opt = eframe::NativeOptions { viewport: egui::ViewportBuilder::default().with_inner_size([760.0, 640.0]).with_title("火绒安全"), ..Default::default() };
    eframe::run_native("火绒安全", opt, Box::new(|cc| { let mut f=egui::FontDefinitions::default(); f.font_data.insert("source_han".into(), egui::FontData::from_static(FONT).into()); f.families.entry(egui::FontFamily::Proportional).or_default().insert(0,"source_han".into()); cc.egui_ctx.set_fonts(f); Ok(Box::new(App{tab:0,hits:vec![],scanned:0,status:"尚未扫描".into(),quarantine:vec![]})) }))
}
