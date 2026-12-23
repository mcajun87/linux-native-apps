use eframe::egui;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Serialize, Deserialize)]
struct Rule { process: String, path: String, access: String, action: String, enabled: bool }
#[derive(Clone, Copy, PartialEq)]
enum Lang { Zh, Tw, En }
fn t(l: Lang, k: &str) -> &'static str {
    match (l,k) {
        (Lang::Zh,"title")=>"MiniHIPS 原生版",(Lang::Tw,"title")=>"MiniHIPS 原生版",(Lang::En,"title")=>"MiniHIPS Native",
        (Lang::Zh,"sub")=>"Windows 规则管理控制台 · 本地离线策略（不含内核拦截）",(Lang::Tw,"sub")=>"Windows 規則管理控制台 · 本地離線策略（不含核心攔截）",(Lang::En,"sub")=>"Windows rule console · offline policies (no kernel interception)",
        (Lang::Zh,"rules")=>"权限规则",(Lang::Tw,"rules")=>"權限規則",(Lang::En,"rules")=>"Rules",
        (Lang::Zh,"add")=>"添加规则",(Lang::Tw,"add")=>"新增規則",(Lang::En,"add")=>"Add rule",
        (Lang::Zh,"save")=>"保存",(Lang::Tw,"save")=>"儲存",(Lang::En,"save")=>"Save",
        (Lang::Zh,"reset")=>"恢复默认",(Lang::Tw,"reset")=>"恢復預設",(Lang::En,"reset")=>"Defaults",
        (Lang::Zh,"log")=>"审计日志",(Lang::Tw,"log")=>"稽核日誌",(Lang::En,"log")=>"Audit log",
        (Lang::Zh,"about")=>"本端提供真实规则编辑、启停与 JSON 持久化；Windows 内核文件拦截需驱动，本版不包含。",(Lang::Tw,"about")=>"本端提供真實規則編輯、啟停與 JSON 持久化；Windows 核心檔案攔截需驅動，本版不包含。",(Lang::En,"about")=>"Real rule editing, toggles and JSON persistence. Kernel file interception requires a driver and is not included.",
        (Lang::Zh,"empty")=>"暂无规则，点击「添加规则」。",(Lang::Tw,"empty")=>"暫無規則，點擊「新增規則」。",(Lang::En,"empty")=>"No rules. Click Add rule.",
        _=>""
    }
}
struct App { lang: Lang, rules: Vec<Rule>, tab: usize, p: String, path: String, access: usize, action: usize, msg: String }
fn file() -> PathBuf {
    std::env::var("APPDATA").ok().map(PathBuf::from).unwrap_or_else(|| PathBuf::from(".")).join("MiniHIPS").join("rules.json")
}
impl App {
    fn new(cc:&eframe::CreationContext<'_>)->Self{
        let mut f=egui::FontDefinitions::default();
        f.font_data.insert("zh".into(), egui::FontData::from_static(include_bytes!("../../assets/fonts/SourceHanSansCN-Regular.otf")));
        f.font_data.insert("zhb".into(), egui::FontData::from_static(include_bytes!("../../assets/fonts/SourceHanSansCN-Bold.otf")));
        f.families.entry(egui::FontFamily::Proportional).or_default().insert(0,"zh".into());
        f.families.entry(egui::FontFamily::Monospace).or_default().push("zh".into());
        cc.egui_ctx.set_fonts(f);
        let mut rules=vec![
            Rule{process:"*".into(),path:"**/.ssh/id_*".into(),access:"read".into(),action:"deny".into(),enabled:true},
            Rule{process:"*".into(),path:"/etc/shadow".into(),access:"read".into(),action:"deny".into(),enabled:true},
            Rule{process:"*".into(),path:"**/*.key".into(),access:"any".into(),action:"audit".into(),enabled:true},
        ];
        if let Ok(s)=std::fs::read_to_string(file()){ if let Ok(v)=serde_json::from_str(&s){rules=v;} }
        Self{lang:Lang::Zh,rules,tab:0,p:"*".into(),path:String::new(),access:0,action:0,msg:String::new()}
    }
    fn save_disk(&self){ if let Some(d)=file().parent(){let _=std::fs::create_dir_all(d);} let _=std::fs::write(file(),serde_json::to_string_pretty(&self.rules).unwrap_or_default()); }
}
impl eframe::App for App {
    fn update(&mut self,ctx:&egui::Context,_:&mut eframe::Frame){
        egui::CentralPanel::default().show(ctx,|ui|{
            ui.horizontal(|ui|{
                ui.heading(t(self.lang,"title"));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{
                    for (l,n) in [(Lang::Zh,"中文"),(Lang::Tw,"繁體"),(Lang::En,"English")] { if ui.selectable_label(self.lang==l,n).clicked(){self.lang=l;} }
                });
            });
            ui.label(t(self.lang,"sub")); ui.separator();
            ui.horizontal(|ui|{ for (i,n) in [(0,"rules"),(1,"log"),(2,"about")] { if ui.selectable_label(self.tab==i,t(self.lang,n)).clicked(){self.tab=i;} } });
            ui.add_space(8.0);
            match self.tab {
                0=>{
                    ui.horizontal(|ui|{
                        ui.add(egui::TextEdit::singleline(&mut self.p).desired_width(90.0).hint_text("process"));
                        ui.add(egui::TextEdit::singleline(&mut self.path).desired_width(300.0).hint_text("path pattern"));
                        egui::ComboBox::from_id_source("acc").selected_text(["read","write","any"][self.access]).show_ui(ui,|ui|{for i in 0..3{ui.selectable_value(&mut self.access,i,["read","write","any"][i]);}});
                        egui::ComboBox::from_id_source("act").selected_text(["allow","deny","audit"][self.action]).show_ui(ui,|ui|{for i in 0..3{ui.selectable_value(&mut self.action,i,["allow","deny","audit"][i]);}});
                        if ui.button(t(self.lang,"add")).clicked() && !self.path.trim().is_empty(){ let pr=if self.p.trim().is_empty(){"*"}else{self.p.trim()}; self.rules.push(Rule{process:pr.into(),path:self.path.trim().into(),access:["read","write","any"][self.access].into(),action:["allow","deny","audit"][self.action].into(),enabled:true}); self.path.clear(); }
                        if ui.button(t(self.lang,"save")).clicked(){self.save_disk();self.msg="Saved".into();}
                        if ui.button(t(self.lang,"reset")).clicked(){self.rules.clear();}
                    });
                    ui.separator();
                    if self.rules.is_empty(){ui.label(t(self.lang,"empty"));}
                    let mut del: Option<usize> = None;
                    for i in 0..self.rules.len(){
                        ui.horizontal(|ui|{
                            ui.checkbox(&mut self.rules[i].enabled,"");
                            ui.monospace(format!("{:<12}",self.rules[i].process));
                            ui.monospace(format!("{:<32}",self.rules[i].path));
                            ui.label(&self.rules[i].access);
                            let col=if self.rules[i].action=="deny"{egui::Color32::from_rgb(220,60,60)}else if self.rules[i].action=="audit"{egui::Color32::from_rgb(200,140,20)}else{egui::Color32::from_rgb(30,150,90)};
                            ui.colored_label(col,&self.rules[i].action);
                            if ui.button("×").clicked(){del=Some(i);}
                        });
                    }
                    if let Some(i)=del { if i<self.rules.len(){self.rules.remove(i);} }
                    ui.separator(); ui.label(&self.msg);
                },
                1=>{ui.label("events.jsonl — 本端演示日志为空 / empty in this demo");},
                _=>{ui.label(t(self.lang,"about"));}
            }
        });
    }
}
fn main()->eframe::Result<()>{ eframe::run_native("MiniHIPS Native",eframe::NativeOptions::default(),Box::new(|cc|Ok(Box::new(App::new(cc))))) }
