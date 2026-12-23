#![windows_subsystem = "windows"]
use eframe::egui::{self, Color32, RichText};
use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf};
const FONT: &[u8] = include_bytes!("../assets/fonts/SourceHanSansCN-Regular.otf");
#[derive(Serialize, Deserialize, Clone)] struct Auto { name: String, desc: String, schedule: String, repo: String, active: bool }
#[derive(Serialize, Deserialize, Clone)] struct Conv { title: String, agent: String, ts: String }
#[derive(Serialize, Deserialize, Clone, Default)] struct Store { autos: Vec<Auto>, convs: Vec<Conv>, api_base: String, model: String }
struct App { tab: usize, store: Store, msg: String, q: String, new_name: String, new_desc: String, new_sched: String, new_repo: String }
fn path()->PathBuf { std::env::var("APPDATA").map(PathBuf::from).unwrap_or_else(|_| PathBuf::from(".")).join("OpenHandsNative").join("store.json") }
impl App {
    fn persist(&self) { let p=path(); if let Some(d)=p.parent(){let _=fs::create_dir_all(d);} if let Ok(s)=serde_json::to_string_pretty(&self.store){let _=fs::write(p,s);} }
    fn text()->Color32 { Color32::from_rgb(230,237,243) }
    fn muted()->Color32 { Color32::from_rgb(139,148,158) }
}
impl eframe::App for App {
    fn update(&mut self, ctx:&egui::Context, _f:&mut eframe::Frame) {
        egui::SidePanel::left("side").frame(egui::Frame::none().fill(Color32::from_rgb(21,24,29)).inner_margin(14.0)).show(ctx, |ui| {
            ui.label(RichText::new("OpenHands").size(23.0).strong().color(Self::text()));
            ui.label(RichText::new("Agent Canvas").size(12.0).color(Self::muted()));
            ui.add_space(12.0);
            for (i,t) in ["+ New Chat","Customize","Automate","Conversations"].iter().enumerate() {
                let fill = if self.tab==i { Color32::from_rgb(40,46,56) } else { Color32::from_rgb(28,32,39) };
                let col = if self.tab==i { Color32::WHITE } else { Self::text() };
                if ui.add_sized([190.0,34.0], egui::Button::new(RichText::new(*t).color(col)).fill(fill)).clicked() { self.tab=i; }
                ui.add_space(4.0);
            }
            ui.add_space(10.0);
            ui.label(RichText::new(format!("Conversations {}", self.store.convs.len())).color(Self::muted()));
            for c in self.store.convs.iter().rev().take(8) { ui.label(RichText::new(format!("● {}", c.title)).color(Self::text())); }
            ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                ui.label(RichText::new("● Local").color(Color32::from_rgb(46,160,67)));
                ui.label(RichText::new("OpenHands Native 1.0.0 · Windows").size(11.0).color(Self::muted()));
            });
        });
        egui::CentralPanel::default().frame(egui::Frame::none().fill(Color32::from_rgb(13,17,23)).inner_margin(20.0)).show(ctx, |ui| {
            if self.tab == 2 {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Automations").size(28.0).strong().color(Self::text()));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("保存").clicked() { self.persist(); self.msg="已保存".into(); }
                    });
                });
                ui.label(RichText::new("Put your agents to work on a schedule or in response to events.").color(Self::muted()));
                ui.add_space(8.0);
                ui.group(|ui| {
                    ui.label(RichText::new("Add Automation").strong().color(Self::text()));
                    ui.horizontal(|ui| { ui.label("Name"); ui.text_edit_singleline(&mut self.new_name); ui.label("Schedule"); ui.text_edit_singleline(&mut self.new_sched); });
                    ui.horizontal(|ui| { ui.label("Repo"); ui.text_edit_singleline(&mut self.new_repo); ui.label("Desc"); ui.text_edit_singleline(&mut self.new_desc); });
                    if ui.button("Add").clicked() && !self.new_name.trim().is_empty() {
                        self.store.autos.push(Auto { name:self.new_name.clone(), desc:self.new_desc.clone(), schedule:if self.new_sched.is_empty(){"Every day at 9:00 AM".into()}else{self.new_sched.clone()}, repo:if self.new_repo.is_empty(){"repo:local/workspace".into()}else{self.new_repo.clone()}, active:true });
                        self.new_name.clear(); self.new_desc.clear(); self.new_sched.clear(); self.new_repo.clear(); self.persist();
                    }
                });
                ui.add_space(8.0);
                let mut remove: Option<usize> = None;
                let mut run: Option<usize> = None;
                let mut toggles: Vec<(usize,bool)> = vec![];
                for i in 0..self.store.autos.len() {
                    let name = self.store.autos[i].name.clone();
                    let desc = self.store.autos[i].desc.clone();
                    let sched = self.store.autos[i].schedule.clone();
                    let repo = self.store.autos[i].repo.clone();
                    let mut active = self.store.autos[i].active;
                    ui.group(|ui| {
                        ui.set_min_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(&name).size(17.0).strong().color(Self::text()));
                            let alabel = if active {"Active"} else {"Inactive"}; let changed = ui.checkbox(&mut active, alabel).changed(); if changed { toggles.push((i,active)); }
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.button("Delete").clicked() { remove=Some(i); }
                                if ui.button("▶ Run").clicked() { run=Some(i); }
                            });
                        });
                        ui.label(RichText::new(&desc).color(Self::muted()));
                        ui.label(RichText::new(format!("{}   {}", sched, repo)).size(12.0).color(Self::muted()));
                    });
                }
                for (i,v) in toggles { self.store.autos[i].active=v; self.persist(); }
                if let Some(i)=run {
                    let a=self.store.autos[i].clone();
                    self.store.convs.push(Conv { title:a.name.clone(), agent:"OpenHands".into(), ts:format!("run: {}", a.desc) });
                    self.persist(); self.msg=format!("已为 {} 创建会话（离线本地记录）", a.name); self.tab=3;
                }
                if let Some(i)=remove { self.store.autos.remove(i); self.persist(); }
                if !self.msg.is_empty() { ui.label(RichText::new(&self.msg).color(Color32::from_rgb(88,166,255))); }
            } else if self.tab == 0 || self.tab == 3 {
                ui.label(RichText::new(if self.tab==0 {"New Chat"} else {"Conversations"}).size(28.0).strong().color(Self::text()));
                ui.label(RichText::new("What should we work on?").size(18.0).color(Self::muted()));
                ui.add_space(10.0);
                ui.group(|ui| {
                    ui.label("Local conversation composer");
                    ui.add(egui::TextEdit::multiline(&mut self.q).desired_rows(3).hint_text("Ask OpenHands... (offline demo mode)"));
                    if ui.button("Send").clicked() && !self.q.trim().is_empty() {
                        self.store.convs.push(Conv { title:self.q.chars().take(24).collect(), agent:"OpenHands".into(), ts:"Local demo reply: 已在本地记录请求；连接 OpenAI 兼容 API 的完整对话请使用 Ubuntu 端。".into() });
                        self.persist(); self.q.clear(); self.tab=3;
                    }
                });
                ui.separator();
                for c in self.store.convs.iter().rev().take(20) {
                    ui.group(|ui| { ui.label(RichText::new(format!("{} · {}", c.title, c.agent)).strong().color(Self::text())); ui.label(RichText::new(&c.ts).color(Self::muted())); });
                }
            } else {
                ui.label(RichText::new("Customize").size(28.0).strong().color(Self::text()));
                ui.group(|ui| { ui.label(RichText::new("Agents").strong()); for a in ["OpenHands","Claude Code","Codex","Gemini","Pi","OpenCode"] { ui.label(format!("• {} （展示 CLI 名称，不内置远程执行沙箱）", a)); } });
                ui.group(|ui| {
                    ui.label(RichText::new("Model & API").strong());
                    ui.horizontal(|ui| { ui.label("API Base URL"); ui.text_edit_singleline(&mut self.store.api_base); });
                    ui.horizontal(|ui| { ui.label("Model"); ui.text_edit_singleline(&mut self.store.model); });
                    if ui.button("Save Settings").clicked() { self.persist(); self.msg="设置已保存（Windows 精简端不含网络请求，仅保存配置）".into(); }
                });
                ui.label(RichText::new(&self.msg).color(Color32::from_rgb(88,166,255)));
            }
        });
    }
}
fn main()->eframe::Result<()> {
    let p=path();
    let store:Store=fs::read_to_string(&p).ok().and_then(|s|serde_json::from_str(&s).ok()).unwrap_or_else(|| Store {
        autos: vec![
            Auto{name:"PR Triage Digest".into(),desc:"Summarize new pull requests, label them by risk, and post a daily digest to Slack.".into(),schedule:"Every weekday at 9:00 AM".into(),repo:"repo:acme/backend".into(),active:true},
            Auto{name:"Nightly Security Pass".into(),desc:"Scan dependencies and recent changes for security issues every night.".into(),schedule:"Every day at 2:00 AM".into(),repo:"repo:acme/backend".into(),active:true},
            Auto{name:"Dependency Upgrade Bot".into(),desc:"Keep dependencies current with grouped upgrade pull requests.".into(),schedule:"Every Monday at 8:00 AM".into(),repo:"repo:acme/frontend".into(),active:false},
            Auto{name:"Release Notes Writer".into(),desc:"Draft release notes from merged pull requests before each release.".into(),schedule:"On release branch push".into(),repo:"repo:acme/backend".into(),active:false}],
        convs: vec![], api_base:"https://api.openai.com/v1".into(), model:"gpt-4o-mini".into()
    });
    let opt=eframe::NativeOptions{viewport:egui::ViewportBuilder::default().with_inner_size([1000.0,700.0]).with_title("OpenHands Agent Canvas"),..Default::default()};
    eframe::run_native("OpenHands Agent Canvas",opt,Box::new(move |cc|{
        let mut f=egui::FontDefinitions::default(); f.font_data.insert("source_han".into(),egui::FontData::from_static(FONT).into()); f.families.entry(egui::FontFamily::Proportional).or_default().insert(0,"source_han".into()); cc.egui_ctx.set_fonts(f);
        Ok(Box::new(App{tab:2,store,msg:String::new(),q:String::new(),new_name:String::new(),new_desc:String::new(),new_sched:String::new(),new_repo:String::new()}))
    }))
}
