#![windows_subsystem = "windows"]
use eframe::egui::{self, Color32, Frame, Margin, RichText, Rounding, Stroke, Vec2};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

const VERSION: &str = "3.6.1";
const FONT: &[u8] = include_bytes!("../assets/fonts/SourceHanSansCN-Regular.otf");
const MODELS: &[(&str, &str)] = &[
    ("DeepSeek V4.1 Flash", "deepseek-v4-1-flash-261214"),
    ("DeepSeek V4 Pro", "deepseek-v4-pro-ga-260813"),
    ("豆包 2.2 Turbo", "doubao-seed-2-2-turbo-261215"),
    ("豆包 2.1 Pro", "doubao-seed-2-1-pro-260915"),
    ("豆包 2.1 Lite", "doubao-seed-2-1-lite-260915"),
    ("GLM 5.4", "glm-5-4-261123"),
    ("Kimi K3.1 Pro", "kimi-k3-1-pro-261024"),
];

#[derive(Serialize, Deserialize, Clone)]
struct Msg { role: String, content: String }
#[derive(Serialize, Deserialize)]
struct Prefs { key: String, base: String, model: usize, dark: bool, messages: Vec<Msg>, #[serde(default)] memories: Vec<String> }
impl Default for Prefs { fn default() -> Self { Self { key: String::new(), base: "https://ark.cn-beijing.volces.com/api/v3".into(), model: 0, dark: true, messages: vec![], memories: vec![] } } }

fn cfg_path() -> PathBuf { std::env::var("APPDATA").map(PathBuf::from).unwrap_or_else(|_| PathBuf::from(".")).join("doubao-native").join("config.json") }
fn load() -> Prefs { fs::read_to_string(cfg_path()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default() }
fn save(p: &Prefs) { let path = cfg_path(); if let Some(d) = path.parent() { let _ = fs::create_dir_all(d); } let _ = fs::write(path, serde_json::to_string_pretty(p).unwrap_or_default()); }

fn call_api(base: &str, key: &str, model: &str, history: &[Msg], memories: &[String]) -> String {
    let url = format!("{}/chat/completions", base.trim_end_matches('/'));
    let mut msgs: Vec<serde_json::Value> = Vec::new();
    if !memories.is_empty() { msgs.push(serde_json::json!({"role": "system", "content": format!("【长期记忆】\n{}", memories.iter().map(|m| format!("- {}", m)).collect::<Vec<_>>().join("\n"))})); }
    msgs.extend(history.iter().take(history.len().saturating_sub(1)).rev().take(20).rev().map(|m| serde_json::json!({"role": m.role, "content": m.content})));
    let body = serde_json::json!({"model": model, "messages": msgs, "stream": false});
    let agent = ureq::Agent::config_builder().timeout_global(Some(std::time::Duration::from_secs(75))).build().new_agent();
    match agent.post(&url).header("Content-Type", "application/json").header("Authorization", &format!("Bearer {}", key)).send_json(&body) {
        Ok(mut r) => { let v: serde_json::Value = r.body_mut().read_json().unwrap_or_default(); v["choices"][0]["message"]["content"].as_str().map(|s| s.to_string()).unwrap_or_else(|| format!("解析失败：{}", v)) }
        Err(ureq::Error::StatusCode(c)) => format!("请求失败 HTTP {}", c),
        Err(e) => format!("网络错误：{}", e),
    }
}

struct App { p: Prefs, tab: usize, input: String, mem_input: String, sending: bool, rx: Option<std::sync::mpsc::Receiver<String>>, status: String }

impl App {
    fn card(&self) -> Frame { Frame::none().fill(if self.p.dark { Color32::from_rgb(26,26,32) } else { Color32::WHITE }).rounding(Rounding::same(24.0)).stroke(Stroke::new(1.0, if self.p.dark { Color32::from_rgb(43,43,52) } else { Color32::from_rgb(229,229,236) })).inner_margin(Margin::same(16.0)) }
    fn text(&self) -> Color32 { if self.p.dark { Color32::from_rgb(242,242,247) } else { Color32::from_rgb(27,27,31) } }
    fn muted(&self) -> Color32 { if self.p.dark { Color32::from_rgb(160,160,173) } else { Color32::from_rgb(111,111,122) } }
    fn accent(&self) -> Color32 { Color32::from_rgb(123,108,232) }
    fn surface(&self) -> Color32 { if self.p.dark { Color32::from_rgb(15,15,19) } else { Color32::from_rgb(245,245,249) } }
    fn send(&mut self) {
        let prompt = self.input.trim().to_string(); if prompt.is_empty() || self.sending { return; }
        if self.p.key.trim().is_empty() { self.tab = 2; self.status = "请先在「设置」页填写 API Key".into(); return; }
        self.input.clear(); self.p.messages.push(Msg { role: "user".into(), content: prompt.clone() }); self.p.messages.push(Msg { role: "assistant".into(), content: "正在思考…".into() }); save(&self.p);
        let (tx, rx) = std::sync::mpsc::channel(); self.rx = Some(rx); self.sending = true; self.status.clear();
        let (base, key, model, hist, mems) = (self.p.base.clone(), self.p.key.clone(), MODELS[self.p.model.min(MODELS.len()-1)].1.to_string(), self.p.messages.clone(), self.p.memories.clone());
        std::thread::spawn(move || { let out = call_api(&base, &key, &model, &hist, &mems); let _ = tx.send(out); });
    }
    fn pump(&mut self) {
        if let Some(rx) = &self.rx { if let Ok(ans) = rx.try_recv() { if let Some(last) = self.p.messages.last_mut() { last.content = ans; } self.sending = false; self.rx = None; save(&self.p); } }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        self.pump(); ctx.request_repaint_after(std::time::Duration::from_millis(200));
        egui::CentralPanel::default().frame(Frame::none().fill(self.surface())).show(ctx, |ui| {
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("● 豆包电脑版").size(22.0).strong().color(self.accent()));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button(if self.p.dark { "浅色" } else { "深色" }).clicked() { self.p.dark = !self.p.dark; save(&self.p); }
                });
            });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                for (i, name) in ["对话", "模型", "设置"].iter().enumerate() {
                    let sel = self.tab == i;
                    let b = egui::Button::new(RichText::new(*name).color(if sel { self.accent() } else { self.muted() })).fill(if sel { Color32::from_rgb(53,43,82) } else { Color32::TRANSPARENT }).rounding(Rounding::same(18.0));
                    if ui.add_sized([110.0, 36.0], b).clicked() { self.tab = i; }
                }
            });
            ui.add_space(8.0);
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                match self.tab {
                    0 => {
                        self.card().show(ui, |ui| {
                            ui.label(RichText::new("工作对话").size(19.0).strong().color(self.text()));
                            ui.label(RichText::new(format!("模型：{} · 火山方舟兼容接口 · 纯 Rust 原生", MODELS[self.p.model.min(MODELS.len()-1)].0)).size(12.5).color(self.muted()));
                            ui.add_space(8.0);
                            ui.add(egui::TextEdit::multiline(&mut self.input).desired_rows(3).hint_text("输入消息…").desired_width(f32::INFINITY));
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                let label = if self.sending { "发送中…" } else { "发送" };
                                if ui.add_enabled(!self.sending, egui::Button::new(RichText::new(label).color(Color32::WHITE)).fill(self.accent()).rounding(Rounding::same(16.0))).clicked() { self.send(); }
                                if ui.button("清空").clicked() { self.p.messages.clear(); save(&self.p); }
                            });
                            if !self.status.is_empty() { ui.label(RichText::new(&self.status).color(Color32::from_rgb(240,140,140))); }
                        });
                        if self.p.messages.is_empty() {
                            ui.add_space(10.0); self.card().show(ui, |ui| { ui.label(RichText::new("有什么可以帮忙的？").size(18.0).strong().color(self.text())); ui.label(RichText::new("原生 Windows 客户端，在「设置」中填入火山方舟 API Key，即可与多模型对话。记录仅保存在本机用户配置目录。").color(self.muted())); });
                        }
                        for m in &self.p.messages {
                            ui.add_space(10.0); self.card().show(ui, |ui| {
                                ui.label(RichText::new(if m.role == "user" { "你" } else { "豆包助手" }).size(12.5).strong().color(self.accent()));
                                ui.add_space(4.0); ui.label(RichText::new(&m.content).size(14.0).color(self.text()));
                            });
                        }
                    }
                    1 => {
                        self.card().show(ui, |ui| {
                            ui.label(RichText::new("模型选择").size(19.0).strong().color(self.text()));
                            ui.label(RichText::new("点击切换模型，绑定火山方舟 Model ID。").size(12.5).color(self.muted()));
                            for (i, (name, id)) in MODELS.iter().enumerate() {
                                let sel = self.p.model == i;
                                if ui.add(egui::Button::new(RichText::new(format!("{}  {}\n{}", if sel { "✓" } else { " " }, name, id)).color(self.text())).fill(if sel { Color32::from_rgb(53,43,82) } else { self.surface() }).rounding(Rounding::same(14.0)).min_size(Vec2::new(ui.available_width(), 52.0))).clicked() { self.p.model = i; save(&self.p); }
                            }
                        });
                    }
                    _ => {
                        self.card().show(ui, |ui| {
                            ui.label(RichText::new("接口与账号").size(19.0).strong().color(self.text()));
                            ui.label(RichText::new("API 地址").size(12.5).color(self.muted())); ui.add(egui::TextEdit::singleline(&mut self.p.base).desired_width(f32::INFINITY));
                            ui.label(RichText::new("API Key").size(12.5).color(self.muted())); ui.add(egui::TextEdit::singleline(&mut self.p.key).password(true).desired_width(f32::INFINITY));
                            ui.add_space(6.0); if ui.button("保存配置").clicked() { save(&self.p); self.status = "已保存到本机配置目录".into(); }
                        });
                        ui.add_space(10.0); self.card().show(ui, |ui| {
                            ui.label(RichText::new("长期记忆（不限条数）").size(19.0).strong().color(self.text()));
                            ui.label(RichText::new("跨会话保存在本机；每次对话自动注入全部记忆作为系统上下文。").size(12.5).color(self.muted()));
                            ui.add_space(4.0); ui.horizontal(|ui| {
                                ui.add(egui::TextEdit::singleline(&mut self.mem_input).hint_text("例如：我习惯用简洁的中文回答").desired_width(ui.available_width() - 74.0));
                                if ui.button("添加").clicked() { let v = self.mem_input.trim().to_string(); if !v.is_empty() { self.p.memories.push(v); self.mem_input.clear(); save(&self.p); } }
                            });
                            if self.p.memories.is_empty() { ui.label(RichText::new("暂无长期记忆").size(12.5).color(self.muted())); }
                            let mut del: Option<usize> = None;
                            for (i, m) in self.p.memories.iter().enumerate() {
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new(format!("• {}", m)).color(self.text()));
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { if ui.button("删除").clicked() { del = Some(i); } });
                                });
                            }
                            if let Some(i) = del { self.p.memories.remove(i); save(&self.p); }
                        });
                        ui.add_space(10.0); self.card().show(ui, |ui| {
                            ui.label(RichText::new(format!("豆包电脑版 {} · Windows 原生版", VERSION)).strong().color(self.text()));
                            ui.label(RichText::new("纯 Rust eframe/egui 原生界面，无 WebView；思源黑体内置。不包含关机、重启、睡眠、休眠或锁屏，仅可退出软件。").color(self.muted()));
                            ui.add_space(6.0); if ui.button("退出软件").clicked() { ctx.send_viewport_cmd(egui::ViewportCommand::Close); }
                        });
                    }
                }
                ui.add_space(20.0);
            });
        });
    }
}

fn main() -> eframe::Result<()> {
    let opt = eframe::NativeOptions { viewport: egui::ViewportBuilder::default().with_inner_size([560.0, 780.0]).with_title("豆包电脑版"), ..Default::default() };
    eframe::run_native("豆包电脑版", opt, Box::new(|cc| {
        let mut fonts = egui::FontDefinitions::default();
        fonts.font_data.insert("source_han".into(), egui::FontData::from_static(FONT).into());
        fonts.families.entry(egui::FontFamily::Proportional).or_default().insert(0, "source_han".into());
        fonts.families.entry(egui::FontFamily::Monospace).or_default().push("source_han".into());
        cc.egui_ctx.set_fonts(fonts);
        Ok(Box::new(App { p: load(), tab: 0, input: String::new(), mem_input: String::new(), sending: false, rx: None, status: String::new() }))
    }))
}
