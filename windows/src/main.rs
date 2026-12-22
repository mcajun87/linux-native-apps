#![windows_subsystem = "windows"]
use eframe::egui::{self, Color32, FontData, FontDefinitions, FontFamily, RichText, Rounding};
use std::fs;
use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

const VERSION: &str = "1.0.0";
const FONT: &[u8] = include_bytes!("../assets/fonts/SourceHanSansCN-Regular.otf");
const EXTS: &[&str] = &["mp3","flac","wav","ogg","opus","m4a","aac","ape","wma","wv","aiff","alac"];
#[link(name = "winmm")]
extern "system" { fn PlaySoundW(pszSound: *const u16, hmod: *mut std::ffi::c_void, fdwSound: u32) -> i32; }

fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain(std::iter::once(0)).collect() }
fn play_wav(path: &str) -> bool { let w = wide(path); unsafe { PlaySoundW(w.as_ptr(), std::ptr::null_mut(), 0x00020000 | 0x0001 | 0x0002) != 0 } }
fn stop_sound() { unsafe { PlaySoundW(std::ptr::null(), std::ptr::null_mut(), 0); } }
fn exts_ok(p: &Path) -> bool { p.extension().and_then(|e| e.to_str()).map(|e| EXTS.contains(&e.to_ascii_lowercase().as_str())).unwrap_or(false) }
fn human_time(s: f64) -> String { let t = s.max(0.0) as u64; format!("{}:{:02}", t / 60, t % 60) }
#[derive(Clone)] struct Track { path: String, name: String, fmt: String, title: String, artist: String, album: String, dur: f64, size: u64 }
fn id3_text(b: &[u8], id: &[u8;4]) -> Option<String> {
    let mut p = 10usize; let flags = b[5]; let _ = flags;
    while p + 10 <= b.len() { let fid = &b[p..p+4]; let sz = ((b[p+4] as usize) << 21) | ((b[p+5] as usize) << 14) | ((b[p+6] as usize) << 7) | b[p+7] as usize;
        if fid.iter().all(|x| *x == 0) || sz == 0 || p + 10 + sz > b.len() { break; }
        if fid == id { let d = &b[p+10..p+10+sz]; let txt = if d.first() == Some(&1) { // UTF-16 with BOM
                let start = if d.len() >= 3 { 3 } else { 0 }; let mut u = Vec::new(); let mut i = start; while i + 1 < d.len() { u.push(u16::from_be_bytes([d[i], d[i+1]])); i += 2; } String::from_utf16_lossy(&u).trim_matches('\0').to_string()
            } else if d.first() == Some(&3) { String::from_utf8_lossy(&d[1..]).trim_matches('\0').to_string() } else { String::from_utf8_lossy(&d[1..]).trim_matches('\0').to_string() };
            if !txt.trim().is_empty() { return Some(txt.trim().to_string()); } }
        p += 10 + sz;
    } None
}
fn probe(p: &Path) -> Track {
    let name = p.file_name().map(|x| x.to_string_lossy().to_string()).unwrap_or_default();
    let fmt = p.extension().and_then(|e| e.to_str()).unwrap_or("?").to_ascii_uppercase();
    let size = fs::metadata(p).map(|m| m.len()).unwrap_or(0);
    let mut title = name.clone(); let mut artist = String::new(); let mut album = String::new(); let mut dur = 0.0;
    if let Ok(b) = fs::read(p) {
        if b.len() > 10 && &b[0..3] == b"ID3" { if let Some(t) = id3_text(&b, b"TIT2") { title = t; } if let Some(t) = id3_text(&b, b"TPE1") { artist = t; } if let Some(t) = id3_text(&b, b"TALB") { album = t; } }
        if b.len() > 44 && &b[0..4] == b"RIFF" && &b[8..12] == b"WAVE" {
            let mut pos = 12; while pos + 8 <= b.len() { let id = &b[pos..pos+4]; let sz = u32::from_le_bytes([b[pos+4],b[pos+5],b[pos+6],b[pos+7]]) as usize; let body = pos + 8;
                if id == b"fmt " && body + 16 <= b.len() { let rate = u32::from_le_bytes([b[body+4],b[body+5],b[body+6],b[body+7]]) as f64; let ch = u16::from_le_bytes([b[body+2],b[body+3]]) as f64; let br = u32::from_le_bytes([b[body+8],b[body+9],b[body+10],b[body+11]]) as f64; if br > 0.0 { dur = (b.len() - pos) as f64 / br; } let _ = (rate, ch); }
                else if id == b"data" { let _ = sz; }
                pos = body + sz + (sz & 1); }
        }
    }
    Track { path: p.to_string_lossy().to_string(), name, fmt, title, artist, album, dur, size }
}
fn ff_available(prog: &str) -> bool { Command::new(prog).arg("-version").output().map(|o| o.status.success()).unwrap_or(false) }
fn run_ff(args: &[String]) -> String {
    if !ff_available("ffmpeg") && !ff_available("ffprobe") { return "未检测到 ffmpeg/ffprobe（可安装到 PATH 后重试）".into(); }
    match Command::new(&args[0]).args(&args[1..]).output() { Ok(o) => { let mut s = String::from_utf8_lossy(&o.stderr).to_string(); if s.trim().is_empty() { s = String::from_utf8_lossy(&o.stdout).to_string(); } if o.status.success() { format!("✔ 完成\n{}", s.lines().rev().take(12).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join("\n")) } else { format!("失败：{}", s.lines().rev().take(8).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join("\n")) } }, Err(e) => format!("无法启动 {}：{e}", args[0]) }
}
struct App { input: String, tracks: Vec<Track>, idx: i64, playing: bool, start: Option<Instant>, log: String, tab: usize, out_dir: String }
impl App {
    fn new(cc: &eframe::CreationContext) -> Self {
        let mut f = FontDefinitions::default(); f.font_data.insert("cn".into(), FontData::from_static(FONT)); f.families.get_mut(&FontFamily::Proportional).unwrap().insert(0, "cn".into()); cc.egui_ctx.set_fonts(f);
        Self { input: "C:\\Music\\song.mp3".into(), tracks: vec![], idx: -1, playing: false, start: None, log: "添加音频文件路径（可 ; 分隔多个），或把文件夹路径作为输入。WAV 使用 winmm 原生播放；其他格式尝试调用系统 ffplay/ffmpeg。".into(), tab: 0, out_dir: "C:\\Music\\converted".into() }
    }
    fn add(&mut self) {
        for raw in self.input.split(';') { let p = Path::new(raw.trim().trim_matches('"')); if p.is_dir() { if let Ok(rd) = fs::read_dir(p) { for e in rd.flatten() { let ep = e.path(); if exts_ok(&ep) { self.tracks.push(probe(&ep)); } } } } else if p.is_file() { self.tracks.push(probe(p)); } }
        self.log = format!("播放列表共 {} 首", self.tracks.len());
    }
    fn play(&mut self, i: i64) {
        if self.tracks.is_empty() { self.log = "播放列表为空".into(); return; } let n = self.tracks.len() as i64; let i = ((i % n) + n) % n; self.idx = i; let t = self.tracks[i as usize].clone(); stop_sound();
        let ext = Path::new(&t.path).extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
        if ext == "wav" { if play_wav(&t.path) { self.playing = true; self.start = Some(Instant::now()); self.log = format!("▶ 正在播放（winmm 原生）：{}", t.title); } else { self.playing = false; self.log = "winmm 播放失败".into(); } }
        else if ff_available("ffplay") { let _ = Command::new("ffplay").args(["-nodisp", "-autoexit", "-loglevel", "quiet", &t.path]).spawn(); self.playing = true; self.start = Some(Instant::now()); self.log = format!("▶ 已启动 ffplay：{}", t.title); }
        else { self.playing = false; self.log = format!("{} 格式需要系统 ffplay；Windows 精简版仅内置 WAV 原生播放（winmm）。", t.fmt); }
    }
}
impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _f: &mut eframe::Frame) {
        let mut v = egui::Visuals::dark(); v.panel_fill = Color32::from_rgb(18, 23, 39); v.widgets.inactive.rounding = Rounding::same(10.0); v.widgets.hovered.rounding = Rounding::same(10.0); ctx.set_visuals(v);
        let accent = Color32::from_rgb(47, 140, 255);
        egui::TopBottomPanel::top("top").frame(egui::Frame::none().fill(Color32::from_rgb(27, 35, 58))).show(ctx, |ui| {
            ui.add_space(8.0); ui.horizontal(|ui| { ui.label(RichText::new("foobar2000 Plus").size(22.0).strong()); ui.label(RichText::new(format!("Windows 原生版 v{VERSION} · Rust + eframe")).size(12.0).color(Color32::from_rgb(160, 174, 200))); });
            ui.horizontal_wrapped(|ui| {
                let r = ui.add(egui::TextEdit::singleline(&mut self.input).desired_width(330.0).hint_text("音频文件/文件夹路径，多个用 ; 分隔"));
                if ui.add(egui::Button::new("＋ 添加").fill(accent).rounding(10.0)).clicked() || (r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))) { self.add(); }
                if ui.add(egui::Button::new("▶ 播放").fill(Color32::from_rgb(52, 168, 108)).rounding(10.0)).clicked() { self.play(if self.idx < 0 { 0 } else { self.idx }); }
                if ui.button("⏹ 停止").clicked() { stop_sound(); self.playing = false; self.log = "已停止".into(); }
                if ui.button("⏮ 上一首").clicked() { self.play(self.idx - 1); }
                if ui.button("⏭ 下一首").clicked() { self.play(self.idx + 1); }
                if ui.button("清空").clicked() { stop_sound(); self.tracks.clear(); self.idx = -1; self.playing = false; self.log = "播放列表已清空".into(); }
                ui.label(RichText::new(if self.playing { "● 播放中" } else { "○ 停止" }).color(if self.playing { accent } else { Color32::from_rgb(140, 150, 170) }));
            });
            ui.add_space(8.0);
        });
        egui::SidePanel::right("info").exact_width(340.0).show(ctx, |ui| {
            ui.add_space(10.0); ui.horizontal(|ui| { for (i, t) in ["标签/信息", "转换", "响度分析"].iter().enumerate() { if ui.add(egui::Button::new(*t).fill(if self.tab == i { Color32::from_rgb(38, 74, 130) } else { Color32::TRANSPARENT }).rounding(10.0)).clicked() { self.tab = i; } } });
            ui.add_space(8.0);
            if let Some(t) = self.tracks.get(self.idx.max(0) as usize) {
                match self.tab {
                    0 => { ui.label(RichText::new(&t.title).size(18.0).strong()); ui.label(format!("艺术家：{}", if t.artist.is_empty() { "未知" } else { &t.artist })); ui.label(format!("专辑：{}", if t.album.is_empty() { "未知" } else { &t.album })); ui.label(format!("格式：{} · 大小 {} KB", t.fmt, t.size / 1024)); ui.label(format!("时长：{}", if t.dur > 0.0 { human_time(t.dur) } else { "ID3/请用 ffprobe".into() })); ui.separator(); ui.label(RichText::new(&t.path).size(11.0).color(Color32::from_rgb(150, 165, 190))); }
                    1 => { ui.label("格式转换（调用系统 ffmpeg，支持 mp3/flac/ogg/opus/wav 等）"); ui.text_edit_singleline(&mut self.out_dir); ui.horizontal(|ui| {
                            for fmt in ["mp3", "flac", "wav"] { if ui.add(egui::Button::new(format!("转为 {}", fmt.to_uppercase())).fill(accent).rounding(12.0)).clicked() {
                                let out = format!("{}\\{}.{}", self.out_dir.trim_end_matches('\\'), Path::new(&t.path).file_stem().and_then(|x| x.to_str()).unwrap_or("out"), fmt);
                                self.log = run_ff(&["ffmpeg".into(), "-y".into(), "-v".into(), "error".into(), "-i".into(), t.path.clone(), out]);
                            } } }); }
                    _ => { if ui.add(egui::Button::new("分析 EBU R128 响度（ffmpeg loudnorm）").fill(accent).rounding(12.0)).clicked() {
                            self.log = run_ff(&["ffmpeg".into(), "-hide_banner".into(), "-nostats".into(), "-i".into(), t.path.clone(), "-af".into(), "loudnorm=I=-16:TP=-1.5:LRA=11:print_format=json".into(), "-f".into(), "null".into(), "-".into()]);
                        } }
                }
            } else { ui.label("未选择曲目"); }
            ui.separator(); ui.label(RichText::new("操作日志").strong()); egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| { ui.add(egui::Label::new(RichText::new(&self.log).monospace().size(11.0)).wrap()); });
        });
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.add_space(8.0); ui.label(RichText::new(format!("播放列表 · {} 首", self.tracks.len())).strong()); ui.separator();
            egui::ScrollArea::vertical().show(ui, |ui| {
                let rows: Vec<(i64, String, String, String, String)> = self.tracks.iter().enumerate().map(|(i, t)| (i as i64, t.title.clone(), if t.artist.is_empty() { "未知艺术家".into() } else { t.artist.clone() }, t.fmt.clone(), t.path.clone())).collect();
                for (i, title, artist, fmt, path) in rows {
                    let sel = i == self.idx; let label = format!("{}  {}    {}    {}", if sel { "▶" } else { "♪" }, title, artist, fmt);
                    if ui.add(egui::Button::new(RichText::new(label).color(if sel { Color32::from_rgb(230, 242, 255) } else { Color32::from_rgb(210, 218, 232) })).fill(if sel { Color32::from_rgb(34, 62, 108) } else { Color32::TRANSPARENT }).rounding(8.0)).on_hover_text(&path).clicked() { self.play(i); }
                }
            });
        });
        ctx.request_repaint_after(Duration::from_millis(500));
    }
}
fn main() -> eframe::Result<()> {
    let opts = eframe::NativeOptions { viewport: egui::ViewportBuilder::default().with_inner_size([1160.0, 720.0]).with_title("foobar2000 Plus"), ..Default::default() };
    eframe::run_native("foobar2000 Plus", opts, Box::new(|cc| Ok(Box::new(App::new(cc)))))
}
