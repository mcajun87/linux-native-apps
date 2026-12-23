#![windows_subsystem = "windows"]
use eframe::egui::{self, Color32, Frame, Margin, RichText, Rounding, Stroke, Vec2};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

const VERSION: &str = "1.0.0";
const FONT: &[u8] = include_bytes!("../assets/fonts/SourceHanSansCN-Regular.otf");

#[derive(Serialize, Deserialize, Clone)]
struct Cfg {
    dark: bool, page_size: usize, cloud: bool, prediction: bool, emoji: bool,
    fuzzy: bool, english: bool, phrases: Vec<String>, #[serde(default)] composed: String,
}
impl Default for Cfg {
    fn default() -> Self { Self { dark: true, page_size: 7, cloud: true, prediction: true, emoji: true, fuzzy: true, english: false, phrases: vec!["收到，马上处理".into(), "好的，谢谢".into()], composed: String::new() } }
}
fn cfg_path() -> PathBuf { std::env::var("APPDATA").map(PathBuf::from).unwrap_or_else(|_| PathBuf::from(".")).join("sogou-ime").join("config.json") }
fn load() -> Cfg { fs::read_to_string(cfg_path()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default() }
fn save(c: &Cfg) { let p = cfg_path(); if let Some(d) = p.parent() { let _ = fs::create_dir_all(d); } let _ = fs::write(p, serde_json::to_string_pretty(c).unwrap_or_default()); }

fn lookup(py: &str) -> Vec<&'static str> {
    match py {
        "ni" => vec!["你", "呢", "泥", "拟", "逆"], "hao" => vec!["好", "号", "毫", "豪", "浩"],
        "wo" => vec!["我", "握", "窝", "沃"], "shi" => vec!["是", "时", "事", "十", "使", "市"],
        "de" => vec!["的", "得", "地", "德"], "zhong" => vec!["中", "种", "重", "终", "钟"],
        "guo" => vec!["国", "过", "果", "锅"], "ren" => vec!["人", "认", "忍", "任"],
        "le" => vec!["了", "乐", "勒"], "zai" => vec!["在", "再", "载", "灾"],
        "ma" => vec!["吗", "妈", "马", "嘛"], "bu" => vec!["不", "部", "步", "布"],
        "mei" => vec!["没", "美", "每", "妹"], "you" => vec!["有", "又", "友", "由", "游"],
        "he" => vec!["和", "喝", "合", "河", "何"], "ta" => vec!["他", "她", "它", "塔"],
        "men" => vec!["们", "门", "闷"], "hen" => vec!["很", "恨", "狠"], "da" => vec!["大", "打", "达", "答"],
        "xiao" => vec!["小", "笑", "校", "晓"], "shuo" => vec!["说", "硕"], "kan" => vec!["看", "刊", "砍"],
        "lai" => vec!["来", "赖"], "qu" => vec!["去", "取", "区", "曲"], "dao" => vec!["到", "道", "倒", "刀"],
        "shang" => vec!["上", "商", "尚", "伤"], "xia" => vec!["下", "夏", "吓"], "yi" => vec!["一", "以", "已", "意", "易"],
        "er" => vec!["二", "而", "儿", "耳"], "san" => vec!["三", "散", "伞"], "si" => vec!["四", "思", "死", "司"],
        "wu" => vec!["五", "无", "物", "务"], "liu" => vec!["六", "流", "留"], "qi" => vec!["七", "起", "其", "期"],
        "ba" => vec!["八", "把", "吧", "爸"], "jiu" => vec!["九", "就", "久", "酒"],
        "nihao" => vec!["你好", "妮好"], "woshi" => vec!["我是"], "zhongguo" => vec!["中国"], "shijie" => vec!["世界"],
        "pengyou" => vec!["朋友"], "xiexie" => vec!["谢谢"], "zaijian" => vec!["再见"], "shouji" => vec!["手机"],
        "diannao" => vec!["电脑"], "shurufa" => vec!["输入法"], "doubao" => vec!["搜狗"], "zaoshanghao" => vec!["早上好"],
        _ => vec![],
    }
}
fn candidates(c: &Cfg) -> Vec<String> {
    if c.composed.is_empty() { return Vec::new(); }
    let mut out: Vec<String> = Vec::new();
    for p in &c.phrases { if out.len() < 2 { out.push(p.clone()); } }
    for w in lookup(&c.composed) { if !out.iter().any(|x| x == w) { out.push(w.to_string()); } }
    if out.is_empty() { out.push(c.composed.clone()); }
    out.truncate(c.page_size.max(1));
    out
}

struct App { c: Cfg, new_phrase: String, committed: String, status: String }
impl App {
    fn card(&self) -> Frame { Frame::none().fill(if self.c.dark { Color32::from_rgb(27, 30, 38) } else { Color32::WHITE }).rounding(Rounding::same(24.0)).stroke(Stroke::new(1.0, if self.c.dark { Color32::from_rgb(44, 49, 62) } else { Color32::from_rgb(225, 232, 247) })).inner_margin(Margin::same(16.0)) }
    fn bg(&self) -> Color32 { if self.c.dark { Color32::from_rgb(16, 18, 23) } else { Color32::from_rgb(244, 247, 255) } }
    fn text(&self) -> Color32 { if self.c.dark { Color32::from_rgb(241, 243, 248) } else { Color32::from_rgb(23, 35, 61) } }
    fn muted(&self) -> Color32 { if self.c.dark { Color32::from_rgb(154, 161, 176) } else { Color32::from_rgb(93, 107, 133) } }
    fn accent(&self) -> Color32 { if self.c.dark { Color32::from_rgb(157, 180, 255) } else { Color32::from_rgb(22, 104, 255) } }
    fn field(&self) -> Color32 { if self.c.dark { Color32::from_rgb(34, 37, 46) } else { Color32::from_rgb(245, 247, 252) } }
    fn toggle(&mut self, ui: &mut egui::Ui, label: &str, v: &mut bool) {
        let mut b = egui::Button::new(RichText::new(format!("{}：{}", label, if *v { "已开启" } else { "已关闭" })).color(self.text())).fill(if *v { Color32::from_rgb(37, 45, 77) } else { self.field() }).rounding(Rounding::same(14.0));
        if self.c.dark && *v { b = b.fill(Color32::from_rgb(44, 52, 86)); }
        if ui.add_sized([ui.available_width(), 38.0], b).clicked() { *v = !*v; save(&self.c); }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default().frame(Frame::none().fill(self.bg())).show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    let _ = ui.allocate_ui(Vec2::new(40.0, 38.0), |ui| { ui.add(egui::Button::new(RichText::new("豆").size(17.0).strong().color(Color32::WHITE)).fill(self.accent()).rounding(Rounding::same(13.0))); });
                    ui.label(RichText::new("搜狗风格输入法").size(21.0).strong().color(self.text()));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { if ui.button(if self.c.dark { "浅色" } else { "深色" }).clicked() { self.c.dark = !self.c.dark; save(&self.c); } });
                });
                ui.add_space(12.0);
                self.card().show(ui, |ui| {
                    ui.label(RichText::new("拼音候选体验").size(19.0).strong().color(self.text()));
                    ui.label(RichText::new("Windows 原生输入法设置与候选体验工具：输入拼音（如 nihao、zhongguo），点击候选上屏。").size(12.5).color(self.muted()));
                    ui.horizontal(|ui| {
                        let edit = ui.add(egui::TextEdit::singleline(&mut self.c.composed).hint_text("输入拼音，如 nihao").desired_width(ui.available_width() - 86.0));
                        if edit.changed() { save(&self.c); }
                        if ui.add(egui::Button::new("清空").fill(self.field())).clicked() { self.c.composed.clear(); save(&self.c); }
                    });
                    ui.add_space(6.0);
                    let cands = candidates(&self.c);
                    if cands.is_empty() { ui.label(RichText::new("候选栏：输入拼音后显示候选与常用短语").size(12.5).color(self.muted())); }
                    ui.horizontal_wrapped(|ui| {
                        for (i, c) in cands.iter().enumerate() {
                            let b = egui::Button::new(RichText::new(c).size(if i == 0 { 16.0 } else { 14.0 }).strong().color(if i == 0 { self.accent() } else { self.text() })).fill(self.field()).rounding(Rounding::same(12.0));
                            if ui.add(b).clicked() { self.committed.push_str(c); self.c.composed.clear(); save(&self.c); }
                        }
                    });
                    ui.add_space(6.0);
                    Frame::none().fill(self.field()).rounding(Rounding::same(16.0)).inner_margin(Margin::same(12.0)).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(RichText::new(if self.committed.is_empty() { "已上屏内容会显示在这里…" } else { &self.committed }).size(14.5).color(if self.committed.is_empty() { self.muted() } else { self.text() }));
                    });
                });
                ui.add_space(10.0);
                self.card().show(ui, |ui| {
                    ui.label(RichText::new("输入法设置").size(19.0).strong().color(self.text()));
                    ui.label(RichText::new("对应 Linux 版 Fcitx5 面板的配置项（保存在本机用户目录）。").size(12.5).color(self.muted()));
                    let mut cloud = self.c.cloud; let mut prediction = self.c.prediction; let mut emoji = self.c.emoji; let mut fuzzy = self.c.fuzzy;
                    self.toggle(ui, "云拼音", &mut cloud);
                    self.toggle(ui, "智能预测", &mut prediction);
                    self.toggle(ui, "表情推荐", &mut emoji);
                    self.toggle(ui, "模糊音（zh/z、ch/c、sh/s 等）", &mut fuzzy);
                    if cloud != self.c.cloud { self.c.cloud = cloud; save(&self.c); }
                    if prediction != self.c.prediction { self.c.prediction = prediction; save(&self.c); }
                    if emoji != self.c.emoji { self.c.emoji = emoji; save(&self.c); }
                    if fuzzy != self.c.fuzzy { self.c.fuzzy = fuzzy; save(&self.c); }
                    ui.add_space(6.0);
                    ui.label(RichText::new(format!("每页候选数：{}", self.c.page_size)).size(13.0).color(self.muted()));
                    if ui.add(egui::Slider::new(&mut self.c.page_size, 3..=9)).changed() { save(&self.c); }
                });
                ui.add_space(10.0);
                self.card().show(ui, |ui| {
                    ui.label(RichText::new("常用短语").size(19.0).strong().color(self.text()));
                    ui.label(RichText::new("候选栏优先展示，跨会话保存在本机。").size(12.5).color(self.muted()));
                    ui.horizontal(|ui| {
                        ui.add(egui::TextEdit::singleline(&mut self.new_phrase).hint_text("例如：收到，马上处理").desired_width(ui.available_width() - 70.0));
                        if ui.button("添加").clicked() { let v = self.new_phrase.trim().to_string(); if !v.is_empty() { self.c.phrases.push(v); self.new_phrase.clear(); save(&self.c); } }
                    });
                    let mut del: Option<usize> = None;
                    for (i, p) in self.c.phrases.iter().enumerate() {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(format!("• {}", p)).color(self.text()));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { if ui.button("删除").clicked() { del = Some(i); } });
                        });
                    }
                    if let Some(i) = del { self.c.phrases.remove(i); save(&self.c); }
                });
                ui.add_space(10.0);
                self.card().show(ui, |ui| {
                    ui.label(RichText::new(format!("搜狗风格输入法 {} · Windows 原生版", VERSION)).strong().color(self.text()));
                    ui.label(RichText::new("纯 Rust eframe/egui 原生界面，无 WebView；思源黑体随包内置。本页是输入法设置与拼音候选体验工具，不替换系统输入法。").size(12.5).color(self.muted()));
                    ui.add_space(6.0);
                    if ui.button("退出软件").clicked() { ctx.send_viewport_cmd(egui::ViewportCommand::Close); }
                });
                ui.add_space(24.0);
            });
        });
    }
}

fn main() -> eframe::Result<()> {
    let opt = eframe::NativeOptions { viewport: egui::ViewportBuilder::default().with_inner_size([560.0, 780.0]).with_title("搜狗风格输入法"), ..Default::default() };
    eframe::run_native("搜狗风格输入法", opt, Box::new(|cc| {
        let mut fonts = egui::FontDefinitions::default();
        fonts.font_data.insert("source_han".into(), egui::FontData::from_static(FONT).into());
        fonts.families.entry(egui::FontFamily::Proportional).or_default().insert(0, "source_han".into());
        cc.egui_ctx.set_fonts(fonts);
        Ok(Box::new(App { c: load(), new_phrase: String::new(), committed: String::new(), status: String::new() }))
    }))
}
