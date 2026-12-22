#![windows_subsystem = "windows"]
use eframe::egui::{self, Color32, Frame, Margin, RichText, Rounding, Stroke, Vec2};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::process::Command;

const VERSION: &str = "6.1.1";
const FONT: &[u8] = include_bytes!("../assets/fonts/SourceHanSansCN-Regular.otf");
const MODELS: &[(&str, &str)] = &[("DeepSeek V4.1 通用对话", "deepseek-chat"), ("DeepSeek V4.1 深度思考", "deepseek-reasoner"), ("DeepSeek V4.1 Flash", "deepseek-v4-1-flash-261017")];
const NODES: &[(&str, &str, &str)] = &[("codex-orchestrator", "Codex 桌面主控 · gpt-6.2-sol high", "codex"), ("antigravity", "Antigravity · agy / gemini-4-neon-high", "agy"), ("deepseek-v4-1-flash", "DeepSeek V4.1 Flash · 豆包 CLI", "doubao"), ("codex-worker", "Codex 执行节点", "codex")];
const POLICIES: &[&str] = &["极致节省", "额度优先", "智能均衡", "性能优先", "原生优先"];

#[derive(Serialize, Deserialize, Clone)] struct Msg { role: String, content: String }
#[derive(Serialize, Deserialize, Clone)] struct Note { k: String, v: String }
#[derive(Serialize, Deserialize)] struct Prefs { key: String, base: String, model: usize, custom: String, dark: bool, policy: usize, messages: Vec<Msg>, notes: Vec<Note>, node_paths: Vec<String>, #[serde(default)] memories: Vec<String> }
impl Default for Prefs { fn default() -> Self { Self { key: String::new(), base: "https://api.deepseek.com/v1".into(), model: 0, custom: String::new(), dark: true, policy: 2, messages: vec![], notes: vec![], node_paths: vec!["未检测".into(); 4], memories: vec![] } } }
fn cfg_path() -> PathBuf { std::env::var("APPDATA").map(PathBuf::from).unwrap_or_else(|_| PathBuf::from(".")).join("deepseek-harness").join("config.json") }
fn load() -> Prefs { let mut p: Prefs = fs::read_to_string(cfg_path()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default(); if p.node_paths.len() != NODES.len() { p.node_paths = vec!["未检测".into(); NODES.len()]; } p }
fn save(p: &Prefs) { let path = cfg_path(); if let Some(d) = path.parent() { let _ = fs::create_dir_all(d); } let _ = fs::write(path, serde_json::to_string_pretty(p).unwrap_or_default()); }
fn detect(bin: &str) -> String {
    let mut cmd = Command::new("where"); cmd.arg(bin);
    #[cfg(windows)] { use std::os::windows::process::CommandExt; cmd.creation_flags(0x08000000); }
    match cmd.output() { Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).lines().next().unwrap_or("已检测到").trim().to_string(), _ => "未检测到".into() }
}
fn call_api(base: &str, key: &str, model: &str, history: &[Msg]) -> String {
    let url = format!("{}/chat/completions", base.trim_end_matches('/'));
    let msgs: Vec<serde_json::Value> = history.iter().take(history.len().saturating_sub(1)).rev().take(20).rev().map(|m| serde_json::json!({"role": m.role, "content": m.content})).collect();
    let body = serde_json::json!({"model": model, "messages": msgs, "stream": false});
    let agent = ureq::Agent::config_builder().timeout_global(Some(std::time::Duration::from_secs(95))).build().new_agent();
    match agent.post(&url).header("Content-Type", "application/json").header("Authorization", &format!("Bearer {}", key)).send_json(&body) {
        Ok(mut r) => { let v: serde_json::Value = r.body_mut().read_json().unwrap_or_default(); v["choices"][0]["message"]["content"].as_str().map(|s| s.to_string()).unwrap_or_else(|| format!("解析失败：{}", v)) }
        Err(ureq::Error::StatusCode(c)) => format!("请求失败 HTTP {}", c), Err(e) => format!("网络错误：{}", e),
    }
}
struct App { p: Prefs, tab: usize, input: String, mem_input: String, sending: bool, rx: Option<std::sync::mpsc::Receiver<String>>, status: String, note_k: String, note_v: String }
impl App {
    fn card(&self) -> Frame { Frame::none().fill(if self.p.dark { Color32::from_rgb(27,30,38) } else { Color32::WHITE }).rounding(Rounding::same(24.0)).stroke(Stroke::new(1.0, if self.p.dark { Color32::from_rgb(44,49,62) } else { Color32::from_rgb(228,231,239) })).inner_margin(Margin::same(16.0)) }
    fn text(&self) -> Color32 { if self.p.dark { Color32::from_rgb(241,243,248) } else { Color32::from_rgb(24,26,32) } }
    fn muted(&self) -> Color32 { if self.p.dark { Color32::from_rgb(154,161,176) } else { Color32::from_rgb(108,114,128) } }
    fn accent(&self) -> Color32 { Color32::from_rgb(96,124,255) }
    fn surface(&self) -> Color32 { if self.p.dark { Color32::from_rgb(16,18,23) } else { Color32::from_rgb(246,247,251) } }
    fn send(&mut self) {
        let prompt = self.input.trim().to_string(); if prompt.is_empty() || self.sending { return; }
        if self.p.key.trim().is_empty() { self.tab = 2; self.status = "请先在「设置」页填写 API Key".into(); return; }
        self.input.clear(); self.p.messages.push(Msg { role: "user".into(), content: prompt }); self.p.messages.push(Msg { role: "assistant".into(), content: "正在思考…".into() }); save(&self.p);
        let (tx, rx) = std::sync::mpsc::channel(); self.rx = Some(rx); self.sending = true; self.status.clear();
        let base = self.p.base.clone(); let key = self.p.key.clone(); let model = if self.p.custom.trim().is_empty() { MODELS[self.p.model.min(MODELS.len()-1)].1.to_string() } else { self.p.custom.trim().to_string() }; let hist = self.p.messages.clone(); let ctx: Vec<String> = self.p.notes.iter().map(|n| format!("{}: {}", n.k, n.v)).collect(); let mems = self.p.memories.clone();
        std::thread::spawn(move || { let mut sysless = hist.clone(); let idx = sysless.len().saturating_sub(2); if !ctx.is_empty() { sysless.insert(idx, Msg { role: "system".into(), content: format!("【Fusion 共享上下文】\n{}\n【调度策略】{}", ctx.join("\n"), POLICIES[2]) }); } if !mems.is_empty() { sysless.insert(0, Msg { role: "system".into(), content: format!("【长期记忆】\n{}", mems.iter().map(|m| format!("- {}", m)).collect::<Vec<_>>().join("\n")) }); } let out = call_api(&base, &key, &model, &sysless); let _ = tx.send(out); });
    }
    fn pump(&mut self) { if let Some(rx) = &self.rx { if let Ok(ans) = rx.try_recv() { if let Some(last) = self.p.messages.last_mut() { last.content = ans; } self.sending = false; self.rx = None; save(&self.p); } } }
}
impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        self.pump(); ctx.request_repaint_after(std::time::Duration::from_millis(200));
        egui::CentralPanel::default().frame(Frame::none().fill(self.surface())).show(ctx, |ui| {
            ui.add_space(10.0);
            ui.horizontal(|ui| { ui.label(RichText::new("◆ DeepSeek Harness").size(22.0).strong().color(self.accent())); ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { if ui.button(if self.p.dark { "浅色" } else { "深色" }).clicked() { self.p.dark = !self.p.dark; save(&self.p); } }); });
            ui.add_space(6.0);
            ui.horizontal(|ui| { for (i, name) in ["对话", "协作", "设置"].iter().enumerate() { let sel = self.tab == i; let b = egui::Button::new(RichText::new(*name).color(if sel { self.accent() } else { self.muted() })).fill(if sel { Color32::from_rgb(37,45,77) } else { Color32::TRANSPARENT }).rounding(Rounding::same(18.0)); if ui.add_sized([110.0, 36.0], b).clicked() { self.tab = i; } } });
            ui.add_space(8.0);
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                match self.tab {
                    0 => {
                        self.card().show(ui, |ui| {
                            ui.label(RichText::new("Harness 对话").size(19.0).strong().color(self.text())); ui.label(RichText::new(format!("模型：{} · DeepSeek 官方 API · 纯 Rust 原生", if self.p.custom.trim().is_empty() { MODELS[self.p.model.min(MODELS.len()-1)].1 } else { &self.p.custom })).size(12.5).color(self.muted())); ui.add_space(8.0);
                            ui.add(egui::TextEdit::multiline(&mut self.input).desired_rows(3).hint_text("输入任务…").desired_width(f32::INFINITY)); ui.add_space(6.0);
                            ui.horizontal(|ui| { if ui.add_enabled(!self.sending, egui::Button::new(RichText::new(if self.sending { "发送中…" } else { "发送" }).color(Color32::WHITE)).fill(self.accent()).rounding(Rounding::same(16.0))).clicked() { self.send(); } if ui.button("清空").clicked() { self.p.messages.clear(); save(&self.p); } });
                            if !self.status.is_empty() { ui.label(RichText::new(&self.status).color(Color32::from_rgb(240,140,140))); }
                        });
                        if self.p.messages.is_empty() { ui.add_space(10.0); self.card().show(ui, |ui| { ui.label(RichText::new("DeepSeek Harness 原生版").size(18.0).strong().color(self.text())); ui.label(RichText::new("原生 Windows 客户端，直连 DeepSeek 官方 / OpenAI 兼容 API；共享上下文自动注入。记录仅保存在本机用户配置目录。").color(self.muted())); }); }
                        for m in &self.p.messages { ui.add_space(10.0); self.card().show(ui, |ui| { ui.label(RichText::new(if m.role == "user" { "你" } else { "DeepSeek Harness" }).size(12.5).strong().color(self.accent())); ui.add_space(4.0); ui.label(RichText::new(&m.content).size(14.0).color(self.text())); }); }
                    }
                    1 => {
                        self.card().show(ui, |ui| {
                            ui.label(RichText::new("Fusion 多模型协作").size(19.0).strong().color(self.text())); ui.label(RichText::new("四个协作节点（Mars 0.8.3 语义）；本端检测本机 codex / agy / doubao CLI，共享上下文在派发时注入。").size(12.5).color(self.muted()));
                            if ui.button("检测本机 CLI").clicked() { for i in 0..NODES.len() { self.p.node_paths[i] = detect(NODES[i].2); } save(&self.p); }
                            for (i, (id, desc, bin)) in NODES.iter().enumerate() { ui.add_space(8.0); ui.label(RichText::new(format!("● {}  ({})", id, bin)).size(14.0).strong().color(self.accent())); ui.label(RichText::new(format!("{} · {}", desc, self.p.node_paths.get(i).cloned().unwrap_or_else(|| "未检测".into()))).size(12.5).color(self.muted())); }
                            ui.add_space(8.0); ui.label(RichText::new("调度策略").strong().color(self.text())); ui.horizontal_wrapped(|ui| { for (i, n) in POLICIES.iter().enumerate() { let sel = self.p.policy == i; if ui.add(egui::Button::new(RichText::new(*n).color(if sel { self.accent() } else { self.muted() })).fill(if sel { Color32::from_rgb(37,45,77) } else { self.surface() }).rounding(Rounding::same(16.0))).clicked() { self.p.policy = i; save(&self.p); } } });
                        });
                        ui.add_space(10.0);
                        self.card().show(ui, |ui| {
                            ui.label(RichText::new("共享上下文").size(18.0).strong().color(self.text())); ui.label(RichText::new("每次派发自动注入所有节点的提示词（关键结论 / 约束）。").size(12.5).color(self.muted()));
                            ui.add(egui::TextEdit::singleline(&mut self.note_k).hint_text("标题，如：接口规范").desired_width(f32::INFINITY)); ui.add(egui::TextEdit::multiline(&mut self.note_v).hint_text("内容").desired_rows(2).desired_width(f32::INFINITY));
                            if ui.button("添加上下文").clicked() { let k = self.note_k.trim().to_string(); let v = self.note_v.trim().to_string(); if !k.is_empty() && !v.is_empty() { self.p.notes.push(Note { k: k.clone(), v }); self.note_k.clear(); self.note_v.clear(); save(&self.p); } }
                            let mut del: Option<usize> = None;
                            for (i, n) in self.p.notes.iter().enumerate() { ui.add_space(6.0); ui.horizontal(|ui| { ui.vertical(|ui| { ui.label(RichText::new(&n.k).strong().color(self.text())); ui.label(RichText::new(&n.v).size(12.5).color(self.muted())); }); ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { if ui.button("删除").clicked() { del = Some(i); } }); }); }
                            if let Some(i) = del { self.p.notes.remove(i); save(&self.p); }
                        });
                    }
                    _ => {
                        self.card().show(ui, |ui| {
                            ui.label(RichText::new("官方 API").size(19.0).strong().color(self.text())); ui.label(RichText::new("Base URL").size(12.5).color(self.muted())); ui.add(egui::TextEdit::singleline(&mut self.p.base).desired_width(f32::INFINITY)); ui.label(RichText::new("API Key").size(12.5).color(self.muted())); ui.add(egui::TextEdit::singleline(&mut self.p.key).password(true).desired_width(f32::INFINITY)); ui.label(RichText::new("自定义模型 ID（留空使用下方所选模型）").size(12.5).color(self.muted())); ui.add(egui::TextEdit::singleline(&mut self.p.custom).desired_width(f32::INFINITY)); ui.add_space(6.0); if ui.button("保存配置").clicked() { save(&self.p); self.status = "已保存到本机配置目录".into(); }
                            ui.add_space(8.0); ui.label(RichText::new("模型选择").strong().color(self.text())); for (i, (name, id)) in MODELS.iter().enumerate() { let sel = self.p.model == i; if ui.add(egui::Button::new(RichText::new(format!("{} {}  {}", if sel { "✓" } else { " " }, name, id)).color(self.text())).fill(if sel { Color32::from_rgb(37,45,77) } else { self.surface() }).rounding(Rounding::same(14.0)).min_size(Vec2::new(ui.available_width(), 42.0))).clicked() { self.p.model = i; save(&self.p); } }
                        });
                        ui.add_space(10.0); self.card().show(ui, |ui| {
                            ui.label(RichText::new("长期记忆（不限条数）").size(19.0).strong().color(self.text()));
                            ui.label(RichText::new("跨会话保存在本机；每次对话自动注入全部记忆作为系统上下文，独立于 Fusion 共享上下文。").size(12.5).color(self.muted()));
                            ui.add_space(4.0); ui.horizontal(|ui| {
                                ui.add(egui::TextEdit::singleline(&mut self.mem_input).hint_text("例如：我的项目叫 d1x，使用 crDroid 17").desired_width(ui.available_width() - 74.0));
                                if ui.button("添加").clicked() { let v = self.mem_input.trim().to_string(); if !v.is_empty() { self.p.memories.push(v); self.mem_input.clear(); save(&self.p); } }
                            });
                            if self.p.memories.is_empty() { ui.label(RichText::new("暂无长期记忆").size(12.5).color(self.muted())); }
                            let mut del: Option<usize> = None;
                            for (i, m) in self.p.memories.iter().enumerate() { ui.horizontal(|ui| { ui.label(RichText::new(format!("• {}", m)).color(self.text())); ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { if ui.button("删除").clicked() { del = Some(i); } }); }); }
                            if let Some(i) = del { self.p.memories.remove(i); save(&self.p); }
                        });
                        ui.add_space(10.0); self.card().show(ui, |ui| { ui.label(RichText::new(format!("DeepSeek Harness {} · Windows 原生版", VERSION)).strong().color(self.text())); ui.label(RichText::new("纯 Rust eframe/egui 原生界面，无 WebView、无 Node.js 服务；思源黑体内置。不包含关机、重启、睡眠、休眠或锁屏，仅可退出软件。").color(self.muted())); ui.add_space(6.0); if ui.button("退出软件").clicked() { ctx.send_viewport_cmd(egui::ViewportCommand::Close); } });
                    }
                }
                ui.add_space(20.0);
            });
        });
    }
}
fn main() -> eframe::Result<()> {
    let opt = eframe::NativeOptions { viewport: egui::ViewportBuilder::default().with_inner_size([560.0, 800.0]).with_title("DeepSeek Harness"), ..Default::default() };
    eframe::run_native("DeepSeek Harness", opt, Box::new(|cc| { let mut fonts = egui::FontDefinitions::default(); fonts.font_data.insert("source_han".into(), egui::FontData::from_static(FONT).into()); fonts.families.entry(egui::FontFamily::Proportional).or_default().insert(0, "source_han".into()); fonts.families.entry(egui::FontFamily::Monospace).or_default().push("source_han".into()); cc.egui_ctx.set_fonts(fonts); Ok(Box::new(App { p: load(), tab: 0, input: String::new(), mem_input: String::new(), sending: false, rx: None, status: String::new(), note_k: String::new(), note_v: String::new() })) }))
}
