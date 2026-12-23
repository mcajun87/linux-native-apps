#![windows_subsystem = "windows"]
use eframe::egui::{self, Color32, RichText};
use std::fs;
const FONT: &[u8] = include_bytes!("../assets/fonts/SourceHanSansCN-Regular.otf");
const PLATFORMS:[&str;4]=["火山方舟 / 豆包官方","极客智坊","APIZZZ","快手可灵"];
const MODELS:[&str;4]=["doubao-seedance-2-0-260128","seedance-1.0-pro","kling-v2-master","sora-2"];
const MODES:[&str;5]=["文生视频","图生视频","首尾帧","多图生成","多模态参考"];
#[derive(Clone)] struct Task { prompt:String, model:String, status:String }
struct App{tab:usize, platform:usize, model:usize, mode:usize, prompt:String, tasks:Vec<Task>, api_key:String, msg:String}
impl App{ fn text()->Color32{Color32::from_rgb(31,41,55)} fn muted()->Color32{Color32::from_rgb(107,114,128)} fn purple()->Color32{Color32::from_rgb(91,76,245)} }
impl eframe::App for App{
 fn update(&mut self,ctx:&egui::Context,_f:&mut eframe::Frame){
  egui::SidePanel::left("nav").frame(egui::Frame::none().fill(Color32::from_rgb(245,247,255)).inner_margin(14.0)).show(ctx,|ui|{
   ui.label(RichText::new("AIVideoForge").size(21.0).strong().color(Self::purple())); ui.label(RichText::new("多平台 AI 视频生成工作台").size(11.0).color(Self::muted())); ui.add_space(14.0);
   for (i,t) in ["视频生成","任务管理","系统配置"].iter().enumerate(){ if ui.add_sized([180.0,36.0],egui::Button::new(RichText::new(*t).color(if self.tab==i{Color32::WHITE}else{Self::text()})).fill(if self.tab==i{Self::purple()}else{Color32::from_rgb(232,235,248)})).clicked(){self.tab=i;} ui.add_space(5.0); }
   ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT),|ui|{ui.label(RichText::new("本地工作区").color(Color32::from_rgb(22,163,74)));ui.label(RichText::new("v1.3.1 · Rust/eframe").size(11.0).color(Self::muted()));});
  });
  egui::CentralPanel::default().frame(egui::Frame::none().fill(Color32::from_rgb(238,242,255)).inner_margin(18.0)).show(ctx,|ui|{
   ui.label(RichText::new(["视频生成","任务管理","系统配置"][self.tab]).size(26.0).strong().color(Self::text())); ui.label(RichText::new(["按模式选择模型、填写 Prompt 与参数，一次提交多个生成任务","追踪生成进度与结果","平台、模型与密钥配置（本机保存）"][self.tab]).color(Self::muted())); ui.add_space(10.0);
   if self.tab==0 {
    ui.group(|ui|{ ui.label(RichText::new("平台与生成模式").strong().color(Self::text())); egui::ComboBox::from_id_source("platform").selected_text(PLATFORMS[self.platform]).show_ui(ui,|ui|{for i in 0..4{if ui.selectable_value(&mut self.platform,i,PLATFORMS[i]).clicked(){self.model=i;}}}); ui.horizontal(|ui|{for (i,m) in MODES.iter().enumerate(){if ui.selectable_label(self.mode==i,*m).clicked(){self.mode=i;}}}); });
    ui.group(|ui|{ ui.label(RichText::new("生成参数").strong().color(Self::text())); ui.horizontal(|ui|{ui.label("模型");egui::ComboBox::from_id_source("model").selected_text(MODELS[self.model]).show_ui(ui,|ui|{for i in 0..4{ui.selectable_value(&mut self.model,i,MODELS[i]);}});ui.label("宽高比");ui.label("adaptive");ui.label("时长");ui.label("6 秒");}); });
    ui.group(|ui|{ ui.label(RichText::new("Prompt（多个 Prompt 之间空一行）").strong().color(Self::text())); ui.add(egui::TextEdit::multiline(&mut self.prompt).desired_rows(4).hint_text("描述你想生成的视频画面，例如：壮观的山脉日出，金色阳光穿透云层…")); if ui.button(RichText::new("开始生成").color(Color32::WHITE)).clicked(){ if self.prompt.trim().is_empty(){self.msg="请输入 Prompt".into();}else{for p in self.prompt.split("\n\n").filter(|x|!x.trim().is_empty()){self.tasks.insert(0,Task{prompt:p.trim().into(),model:MODELS[self.model].into(),status:"排队中（本地演示）".into()});}self.msg="已创建本地任务（Windows 精简端不发起真实 API 请求）".into();self.tab=1;}} ui.label(RichText::new(&self.msg).color(Self::purple())); });
    ui.group(|ui|{ui.label(RichText::new("请求体参数 JSON 预览").strong().color(Self::text()));let js=format!("{{\n  \"model\": \"{}\",\n  \"content\": [{{\"type\":\"text\",\"text\":\"{}\"}}],\n  \"duration\": 6,\n  \"resolution\": \"720p\"\n}}",MODELS[self.model],self.prompt.lines().next().unwrap_or(""));ui.label(RichText::new(js).monospace().color(Self::muted()));});
   } else if self.tab==1 { if self.tasks.is_empty(){ui.label("暂无任务。在视频生成页创建任务后显示于此。");} for (i,t) in self.tasks.iter().enumerate(){ ui.group(|ui|{ui.label(RichText::new(format!("任务 #{} · {}",i+1,t.status)).strong().color(Self::purple()));ui.label(RichText::new(&t.model).color(Self::muted()));ui.label(RichText::new(&t.prompt).color(Self::text()));}); } }
   else { ui.group(|ui|{ui.label(RichText::new("平台与 API Key").strong().color(Self::text()));ui.horizontal(|ui|{ui.label("平台");egui::ComboBox::from_id_source("cfgplat").selected_text(PLATFORMS[self.platform]).show_ui(ui,|ui|{for i in 0..4{ui.selectable_value(&mut self.platform,i,PLATFORMS[i]);}});});ui.horizontal(|ui|{ui.label("API Key");ui.add(egui::TextEdit::singleline(&mut self.api_key).password(true).hint_text("sk-..."));});ui.label(RichText::new("支持 4 个平台模板（Seedance / 极客智坊 / APIZZZ / 可灵），Windows 精简端仅保存配置，不发起网络请求。").color(Self::muted()));if ui.button("保存配置").clicked(){self.msg="配置已保存在内存（Windows 精简端为演示实现）".into();}}); ui.label(RichText::new(&self.msg).color(Self::purple())); }
  });
 }
}
fn main()->eframe::Result<()>{ let opt=eframe::NativeOptions{viewport:egui::ViewportBuilder::default().with_inner_size([1180.0,800.0]).with_title("AIVideoForge — 多平台 AI 视频生成工作台"),..Default::default()}; eframe::run_native("AIVideoForge",opt,Box::new(|cc|{let mut f=egui::FontDefinitions::default();f.font_data.insert("source_han".into(),egui::FontData::from_static(FONT).into());f.families.entry(egui::FontFamily::Proportional).or_default().insert(0,"source_han".into());cc.egui_ctx.set_fonts(f);Ok(Box::new(App{tab:0,platform:0,model:0,mode:0,prompt:String::new(),tasks:vec![],api_key:String::new(),msg:String::new()}))})) }
