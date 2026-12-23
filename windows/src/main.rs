#![windows_subsystem = "windows"]
use eframe::egui::{self, Color32, RichText};
use std::{fs, path::{Path, PathBuf}};
const FONT: &[u8] = include_bytes!("../assets/fonts/SourceHanSansCN-Regular.otf");
#[derive(Clone)] struct Media { name: String, path: String, kind: String }
struct App { mode: usize, files: Vec<Media>, status: String }
fn scan(root: &Path, depth: usize, out: &mut Vec<Media>) {
    if depth > 2 || out.len() > 300 { return; }
    let Ok(rd)=fs::read_dir(root) else { return };
    for e in rd.flatten() { let p=e.path(); let n=e.file_name().to_string_lossy().to_string(); if n.starts_with('.') {continue;} if p.is_dir(){ scan(&p,depth+1,out); } else { let l=n.to_lowercase(); let ext=l.rsplit('.').next().unwrap_or(""); let kind=match ext {"mp4"|"mkv"|"mov"|"avi"|"webm"|"flv"|"ts"=>"视频","mp3"|"flac"|"wav"|"m4a"|"aac"|"ogg"=>"音乐","txt"|"epub"=>"阅读",_=>continue}; out.push(Media{name:n,path:p.to_string_lossy().into(),kind:kind.into()}); } }
}
fn open_path(p:&str){ let _=std::process::Command::new("cmd").args(["/C","start","",p]).spawn(); }
impl App { fn text(&self)->Color32{Color32::from_rgb(230,237,243)} fn muted(&self)->Color32{Color32::from_rgb(139,148,158)} fn scan_all(&mut self){ let home=std::env::var("USERPROFILE").unwrap_or_default(); let mut v=Vec::new(); for d in ["Videos","Music","Downloads","Documents"] { scan(&PathBuf::from(&home).join(d),0,&mut v); } self.status=format!("本地媒体库：找到 {} 个文件（视频 {} / 音乐 {} / 阅读 {}）",v.len(),v.iter().filter(|m|m.kind=="视频").count(),v.iter().filter(|m|m.kind=="音乐").count(),v.iter().filter(|m|m.kind=="阅读").count()); self.files=v; } }
impl eframe::App for App {
 fn update(&mut self, ctx:&egui::Context,_f:&mut eframe::Frame){
  let modes=[("B 站","https://www.bilibili.com","番剧 / 国创 / 纪录片 / 电影 / 电视剧 / 综艺 / 热门 / 排行 / 搜索（在线内容跳转系统浏览器）"),("网易云音乐","https://music.163.com","官方榜单 / 歌单 / 搜索 / 歌词（在线内容跳转系统浏览器；本地音乐见媒体库）"),("抖音","https://www.douyin.com","推荐流 / 搜索 / 本地片库；本地视频可直接用系统播放器打开"),("红果短剧","https://hongguo.com","热播榜 / 真人剧 / 漫剧 / AI 剧 / 搜索 / 选集；在线内容跳转浏览器"),("番茄小说","https://fanqienovel.com","本地 TXT 书库扫描与阅读（系统默认程序打开）"),("微信读书","https://weread.qq.com","本地书架与阅读（系统默认程序打开）")];
  egui::SidePanel::left("nav").frame(egui::Frame::none().fill(Color32::from_rgb(11,15,20)).inner_margin(12.0)).show(ctx,|ui|{ ui.label(RichText::new("Jvideo").size(24.0).strong().color(Color32::from_rgb(251,114,153))); ui.label(RichText::new("影音中心 0.13.0").size(12.0).color(self.muted())); ui.add_space(14.0); for (i,(n,_,_)) in modes.iter().enumerate(){ if ui.add_sized([150.0,34.0],egui::Button::new(RichText::new(*n).color(if i==self.mode{Color32::WHITE}else{self.text()})).fill(if i==self.mode{Color32::from_rgb(251,114,153)}else{Color32::from_rgb(22,28,36)})).clicked(){self.mode=i;} ui.add_space(5.0);} ui.add_space(10.0); if ui.button("扫描本地媒体库").clicked(){self.scan_all();} });
  egui::CentralPanel::default().frame(egui::Frame::none().fill(Color32::from_rgb(13,17,23)).inner_margin(18.0)).show(ctx,|ui|{ let (name,url,desc)=modes[self.mode]; ui.horizontal(|ui|{ ui.label(RichText::new(name).size(26.0).strong().color(self.text())); ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{ if ui.button("打开官方网站").clicked(){ open_path(url); } }); }); ui.label(RichText::new(desc).size(13.0).color(self.muted())); ui.add_space(12.0); ui.separator(); ui.label(RichText::new(&self.status).color(Color32::from_rgb(88,166,255))); if self.status.is_empty(){ui.label(RichText::new("点击左侧「扫描本地媒体库」读取 视频/音乐/下载/文档 目录。").color(self.muted()));}
   let filter=match self.mode {0=>"B 站",1|2=>"音乐",3|4|5=>"阅读",_=>""}; let _=filter;
   egui::ScrollArea::vertical().show(ui,|ui|{ for m in self.files.iter().filter(|m| self.mode<3 || m.kind!="视频" ) .take(200) { ui.horizontal(|ui|{ ui.label(RichText::new(format!("[{}]",m.kind)).color(Color32::from_rgb(63,185,80))); ui.label(RichText::new(&m.name).color(self.text())); ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{ if ui.button("打开").clicked(){open_path(&m.path);} }); }); } });
   ui.add_space(6.0); ui.label(RichText::new("Windows 精简版：纯 Rust eframe 原生界面（无 WebView/网页壳），提供六模式导航、本地媒体库扫描与系统关联打开；不内置在线解析/下载/CDP 播放管线，完整在线播放见 Ubuntu 端。").size(11.5).color(self.muted()));
  });
 }
}
fn main()->eframe::Result<()>{ let opt=eframe::NativeOptions{viewport:egui::ViewportBuilder::default().with_inner_size([900.0,640.0]).with_title("Jvideo 影音中心"),..Default::default()}; eframe::run_native("Jvideo 影音中心",opt,Box::new(|cc|{let mut f=egui::FontDefinitions::default();f.font_data.insert("source_han".into(),egui::FontData::from_static(FONT).into());f.families.entry(egui::FontFamily::Proportional).or_default().insert(0,"source_han".into());cc.egui_ctx.set_fonts(f);Ok(Box::new(App{mode:0,files:vec![],status:String::new()}))})) }
