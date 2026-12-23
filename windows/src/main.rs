#![windows_subsystem = "windows"]
use eframe::egui::{self, Color32, RichText};
use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf};
const FONT: &[u8] = include_bytes!("../assets/fonts/SourceHanSansCN-Regular.otf");
#[derive(Serialize, Deserialize, Clone, Default)] struct State { date: String, done: Vec<String>, log: Vec<String> }
struct App { date: String, apps: Vec<(&'static str,&'static str)>, state: State, msg: String }
fn today() -> String { let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()+8*3600).unwrap_or(0); let days = secs/86400; let (y,m,d)=civil_from_days(days as i64); format!("{:04}-{:02}-{:02}",y,m,d) }
fn civil_from_days(z: i64) -> (i64,i64,i64) { let z=z+719468; let era=if z>=0 {z} else {z-146096}/146097; let doe=(z-era*146097) as u64; let yoe=(doe-doe/1460+doe/36524-doe/146096)/365; let y=yoe as i64+era*400; let doy=doe-(365*yoe+yoe/4-yoe/100); let mp=(5*doy+2)/153; let d=doy-(153*mp+2)/5+1; let m=if mp<10 {mp+3} else {mp-9}; (if m<=2 {y+1} else {y}, m as i64, d as i64) }
impl App {
    fn cfg(&self)->PathBuf { std::env::var("APPDATA").map(PathBuf::from).unwrap_or_else(|_| PathBuf::from(".")).join("DailyCheckin").join("state.json") }
    fn persist(&self){ let p=self.cfg(); if let Some(d)=p.parent(){let _=fs::create_dir_all(d);} if let Ok(s)=serde_json::to_string_pretty(&self.state){let _=fs::write(p,s);} }
    fn toggle(&mut self, name:&str){ if let Some(i)=self.state.done.iter().position(|x| x==name){ self.state.done.remove(i); self.state.log.insert(0,format!("{} 取消 {}",self.date,name)); } else { self.state.done.push(name.into()); self.state.log.insert(0,format!("{} 已签到 {}",self.date,name)); } self.persist(); }
    fn text(&self)->Color32{Color32::from_rgb(230,237,243)} fn muted(&self)->Color32{Color32::from_rgb(139,148,158)}
}
impl eframe::App for App {
    fn update(&mut self, ctx:&egui::Context,_f:&mut eframe::Frame){
        egui::CentralPanel::default().frame(egui::Frame::none().fill(Color32::from_rgb(15,19,24))).show(ctx,|ui|{
            ui.add_space(6.0);
            ui.horizontal(|ui|{ ui.label(RichText::new("每日签到控制台").size(24.0).strong().color(self.text())); ui.label(RichText::new(format!("  daily_checkin · {}",self.date)).size(13.0).color(self.muted())); ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{ if ui.button("保存").clicked(){self.persist();self.msg="已保存到本地".into();} if ui.button("全部标记签到").clicked(){ for (n,_) in &self.apps { if !self.state.done.iter().any(|x| x==n){self.state.done.push(n.to_string());} } self.state.log.insert(0,format!("{} 全部标记签到（{} 项）",self.date,self.apps.len())); self.persist(); } }); });
            ui.label(RichText::new("离线签到管理：记录每日各平台签到状态（本端不含浏览器自动化/CDP，不自动登录平台）").size(12.0).color(self.muted())); ui.add_space(10.0);
            let mut toggles=vec![]; egui::Grid::new("apps").num_columns(2).spacing([16.0,12.0]).show(ui,|ui|{ for (i,(name,note)) in self.apps.iter().enumerate(){ let done=self.state.done.iter().any(|x| x==name); let mut on=done; ui.group(|ui|{ ui.set_min_width(330.0); ui.horizontal(|ui|{ if ui.checkbox(&mut on,*name).changed() { toggles.push(*name); } ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{ ui.label(RichText::new(if done {"已签到"} else {"未签到"}).color(if done{Color32::from_rgb(63,185,80)}else{Color32::from_rgb(139,148,158)})); }); }); ui.label(RichText::new(*note).size(12.0).color(self.muted())); }); if i%2==1{ui.end_row();} } });
            for n in toggles { self.toggle(n); }
            ui.add_space(10.0); ui.label(RichText::new(format!("今日进度：{}/{}",self.state.done.len(),self.apps.len())).strong().color(Color32::from_rgb(88,166,255))); ui.add_space(8.0); ui.separator();
            ui.label(RichText::new("运行日志").strong().color(self.text())); if !self.msg.is_empty(){ui.label(RichText::new(&self.msg).color(Color32::from_rgb(63,185,80)));}
            egui::ScrollArea::vertical().max_height(240.0).show(ui,|ui|{ for l in &self.state.log { ui.label(RichText::new(l).monospace().color(self.muted())); } if self.state.log.is_empty(){ui.label(RichText::new("暂无记录").color(self.muted()));} });
            ui.add_space(8.0); ui.label(RichText::new("支持平台：Trae CN / Tuanjie Cowork / WorkBuddy / 豆包 / Qoder CN（仅记录，不代替官方客户端操作）").size(11.0).color(self.muted()));
        });
    }
}
fn main()->eframe::Result<()>{
    let date=today(); let cfg=std::env::var("APPDATA").map(PathBuf::from).unwrap_or_else(|_|PathBuf::from(".")).join("DailyCheckin").join("state.json");
    let mut state:State=fs::read_to_string(&cfg).ok().and_then(|s|serde_json::from_str(&s).ok()).unwrap_or_default(); if state.date!=date { state.date=date.clone(); state.done.clear(); state.log.insert(0,format!("{} 新的一天，已重置今日签到状态",date)); }
    let opt=eframe::NativeOptions{viewport:egui::ViewportBuilder::default().with_inner_size([800.0,640.0]).with_title("每日签到控制台"),..Default::default()};
    eframe::run_native("每日签到控制台",opt,Box::new(move |cc|{let mut f=egui::FontDefinitions::default(); f.font_data.insert("source_han".into(),egui::FontData::from_static(FONT).into()); f.families.entry(egui::FontFamily::Proportional).or_default().insert(0,"source_han".into()); cc.egui_ctx.set_fonts(f); Ok(Box::new(App{date,apps:vec![("Trae CN","每日签到领积分 · 参考原版 10:05 调度时间"),("Tuanjie Cowork","每日签到 · 原版支持 CDP 调试端口 9415"),("WorkBuddy","气泡签到 · 原版支持 closed-shadow 气泡轮播"),("豆包","每日签到 · 原版调试端口 9414"),("Qoder CN","每日签到 · 原版 10:05 后才可签到")],state,msg:String::new()}))}))
}
