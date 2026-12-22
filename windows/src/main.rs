#![windows_subsystem = "windows"]
use eframe::egui::{self, Color32, Frame, Margin, RichText, Rounding, Stroke, Vec2};
use serde::{Deserialize, Serialize};
use std::fs;
use windows_sys::Win32::Foundation::FILETIME;
use windows_sys::Win32::NetworkManagement::IpHelper::{FreeMibTable, GetIfTable2, MIB_IF_TABLE2};
use windows_sys::Win32::NetworkManagement::Ndis::IfOperStatusUp;
use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows_sys::Win32::System::Threading::GetSystemTimes;

const VERSION: &str = "2.0.0";
const FONT: &[u8] = include_bytes!("../assets/fonts/SourceHanSansCN-Regular.otf");

#[derive(Serialize, Deserialize, Default, Clone)]
struct History { total_up: u64, total_down: u64, day: String, day_up: u64, day_down: u64 }
#[derive(Serialize, Deserialize, Clone)] struct Cfg { dark: bool, unit_bit: bool, show_cpu: bool, show_mem: bool, show_disk: bool, interval_ms: u32 }
impl Default for Cfg { fn default() -> Self { Self { dark: true, unit_bit: false, show_cpu: true, show_mem: true, show_disk: true, interval_ms: 1000 } } }
fn cfg_path() -> std::path::PathBuf { std::env::var("APPDATA").map(std::path::PathBuf::from).unwrap_or_else(|_| std::path::PathBuf::from(".")).join("traffic-monitor-native").join("config.json") }
fn hist_path() -> std::path::PathBuf { cfg_path().with_file_name("history.json") }
fn load<T: for<'de> Deserialize<'de> + Default>(p: std::path::PathBuf) -> T { fs::read_to_string(p).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default() }
fn save<T: Serialize>(p: &std::path::Path, v: &T) { if let Some(d) = p.parent() { let _ = fs::create_dir_all(d); } if let Ok(s) = serde_json::to_string_pretty(v) { let _ = fs::write(p, s); } }

#[derive(Default, Clone, Copy)] struct IfStat { rx: u64, tx: u64, name_present: bool }
fn read_ifs() -> (Vec<(String, u64, u64, bool)>, u64, u64) {
    let mut out = Vec::new(); let mut sum_rx = 0u64; let mut sum_tx = 0u64;
    unsafe {
        let mut table: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
        if GetIfTable2(&mut table) == 0 && !table.is_null() {
            let n = (*table).NumEntries as usize;
            let rows = std::ptr::addr_of!((*table).Table) as *const windows_sys::Win32::NetworkManagement::IpHelper::MIB_IF_ROW2;
            for i in 0..n {
                let r = &*rows.add(i);
                let len = r.Alias.iter().position(|&c| c == 0).unwrap_or(r.Alias.len());
                let name = String::from_utf16_lossy(&r.Alias[..len]);
                let up = r.OperStatus == IfOperStatusUp;
                out.push((name, r.InOctets, r.OutOctets, up));
                if up { sum_rx = sum_rx.saturating_add(r.InOctets); sum_tx = sum_tx.saturating_add(r.OutOctets); }
            }
            FreeMibTable(table as *const core::ffi::c_void);
        }
    }
    (out, sum_rx, sum_tx)
}
fn ft_to_u64(f: FILETIME) -> u64 { ((f.dwHighDateTime as u64) << 32) | f.dwLowDateTime as u64 }
fn read_cpu_delta(prev_t: &mut u64, prev_i: &mut u64) -> f64 {
    unsafe {
        let (mut i, mut k, mut u): (FILETIME, FILETIME, FILETIME) = (std::mem::zeroed(), std::mem::zeroed(), std::mem::zeroed());
        if GetSystemTimes(&mut i, &mut k, &mut u) == 0 { return 0.0; }
        let idle = ft_to_u64(i); let total = ft_to_u64(k) + ft_to_u64(u);
        let pct = if *prev_t > 0 && total > *prev_t { let dt = total - *prev_t; let di = idle.saturating_sub(*prev_i); if dt > 0 { (dt.saturating_sub(di) as f64) * 100.0 / dt as f64 } else { 0.0 } } else { 0.0 };
        *prev_t = total; *prev_i = idle; pct.clamp(0.0, 100.0)
    }
}
fn read_mem() -> (u64, u64) { unsafe { let mut m: MEMORYSTATUSEX = std::mem::zeroed(); m.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32; if GlobalMemoryStatusEx(&mut m) != 0 { (m.ullTotalPhys, m.ullAvailPhys) } else { (0, 0) } } }
fn read_disk() -> (u64, u64) { unsafe { let p: Vec<u16> = "C:\\".encode_utf16().chain(std::iter::once(0)).collect(); let (mut a, mut t, mut f) = (0u64, 0u64, 0u64); if GetDiskFreeSpaceExW(p.as_ptr(), &mut a, &mut t, &mut f) != 0 { (t, f) } else { (0, 0) } } }
fn fmt(bps: f64, bit: bool) -> String { let b = if bit { bps * 8.0 } else { bps }; let u = if bit { ["bps", "Kbps", "Mbps", "Gbps"] } else { ["B/s", "KB/s", "MB/s", "GB/s"] }; let mut v = b; let mut i = 0; while v >= 1024.0 && i < 3 { v /= 1024.0; i += 1; } format!("{:.2} {}", v, u[i]) }
fn fmt_bytes(b: u64) -> String { let mut v = b as f64; let u = ["B", "KB", "MB", "GB", "TB"]; let mut i = 0; while v >= 1024.0 && i < 4 { v /= 1024.0; i += 1; } format!("{:.2} {}", v, u[i]) }
fn today() -> String { let d = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs(); let days = d / 86400; let z = days + 719468; let era = z / 146097; let doe = z - era * 146097; let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365; let y = yoe + era * 400; let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); let mp = (5 * doy + 2) / 153; let day = doy - (153 * mp + 2) / 5 + 1; let m = if mp < 10 { mp + 3 } else { mp - 9 }; format!("{:04}-{:02}-{:02}", if m <= 2 { y + 1 } else { y }, m, day) }

struct App { c: Cfg, h: History, tab: usize, up: f64, down: f64, rx_total: u64, tx_total: u64, last_t: std::time::Instant, last_rx: u64, last_tx: u64, cpu: f64, mem_total: u64, mem_avail: u64, disk_total: u64, disk_free: u64, ifs: Vec<(String, u64, u64, bool)>, prev_cpu_t: u64, prev_cpu_i: u64 }
impl App {
    fn card(&self) -> Frame { Frame::none().fill(if self.c.dark { Color32::from_rgb(26,31,41) } else { Color32::WHITE }).rounding(Rounding::same(24.0)).stroke(Stroke::new(1.0, if self.c.dark { Color32::from_rgb(43,50,64) } else { Color32::from_rgb(227,231,239) })).inner_margin(Margin::same(16.0)) }
    fn text(&self) -> Color32 { if self.c.dark { Color32::from_rgb(241,244,249) } else { Color32::from_rgb(24,26,32) } }
    fn muted(&self) -> Color32 { if self.c.dark { Color32::from_rgb(154,163,178) } else { Color32::from_rgb(107,114,128) } }
    fn accent(&self) -> Color32 { Color32::from_rgb(86,134,255) }
    fn surface(&self) -> Color32 { if self.c.dark { Color32::from_rgb(15,18,24) } else { Color32::from_rgb(245,247,251) } }
    fn sample(&mut self) {
        let now = std::time::Instant::now(); let dt = now.duration_since(self.last_t).as_secs_f64().max(0.2);
        let (ifs, rx, tx) = read_ifs(); self.ifs = ifs;
        if self.last_rx > 0 && rx >= self.last_rx { let dr = rx - self.last_rx; let dtb = tx.saturating_sub(self.last_tx); self.down = dr as f64 / dt; self.up = dtb as f64 / dt; self.rx_total = self.rx_total.saturating_add(dr); self.tx_total = self.tx_total.saturating_add(dtb); }
        self.last_rx = rx; self.last_tx = tx; self.last_t = now;
        self.cpu = read_cpu_delta(&mut self.prev_cpu_t, &mut self.prev_cpu_i);
        let (mt, ma) = read_mem(); self.mem_total = mt; self.mem_avail = ma; let (dt_, df) = read_disk(); self.disk_total = dt_; self.disk_free = df;
        let td = today(); if self.h.day != td { self.h.day = td; self.h.day_up = 0; self.h.day_down = 0; }
        self.h.total_up = self.tx_total; self.h.total_down = self.rx_total; self.h.day_up = self.tx_total; self.h.day_down = self.rx_total; save(&hist_path(), &self.h);
    }
    fn info_row(ui: &mut egui::Ui, k: &str, v: &str, text: Color32, muted: Color32) { ui.horizontal(|ui| { ui.label(RichText::new(k).size(14.0).color(muted)); ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { ui.label(RichText::new(v).size(14.0).strong().color(text)); }); }); }
}
impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        let now = std::time::Instant::now(); if now.duration_since(self.last_t).as_millis() >= self.c.interval_ms as u128 { self.sample(); }
        ctx.request_repaint_after(std::time::Duration::from_millis(250));
        egui::CentralPanel::default().frame(Frame::none().fill(self.surface())).show(ctx, |ui| {
            ui.add_space(10.0);
            ui.horizontal(|ui| { ui.label(RichText::new("● 流量监控").size(22.0).strong().color(self.accent())); ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { if ui.button(if self.c.dark { "浅色" } else { "深色" }).clicked() { self.c.dark = !self.c.dark; save(&cfg_path(), &self.c); } }); });
            ui.add_space(6.0);
            ui.horizontal(|ui| { for (i, name) in ["概览", "网络", "设置"].iter().enumerate() { let sel = self.tab == i; let b = egui::Button::new(RichText::new(*name).color(if sel { self.accent() } else { self.muted() })).fill(if sel { Color32::from_rgb(31,45,77) } else { Color32::TRANSPARENT }).rounding(Rounding::same(18.0)); if ui.add_sized([110.0, 36.0], b).clicked() { self.tab = i; } } });
            ui.add_space(8.0);
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                match self.tab {
                    0 => {
                        self.card().show(ui, |ui| {
                            ui.label(RichText::new("实时网速").size(14.0).strong().color(self.muted()));
                            ui.columns(2, |cols| {
                                cols[0].label(RichText::new("↑ 上传").size(13.0).strong().color(self.accent())); cols[0].label(RichText::new(fmt(self.up, self.c.unit_bit)).size(26.0).strong().color(self.text()));
                                cols[1].label(RichText::new("↓ 下载").size(13.0).strong().color(self.accent())); cols[1].label(RichText::new(fmt(self.down, self.c.unit_bit)).size(26.0).strong().color(self.text()));
                            });
                        });
                        ui.add_space(10.0);
                        self.card().show(ui, |ui| { ui.label(RichText::new("今日流量").size(18.0).strong().color(self.text())); Self::info_row(ui, "今日上传", &fmt_bytes(self.h.day_up), self.text(), self.muted()); Self::info_row(ui, "今日下载", &fmt_bytes(self.h.day_down), self.text(), self.muted()); Self::info_row(ui, "合计", &fmt_bytes(self.h.day_up + self.h.day_down), self.text(), self.muted()); });
                        ui.add_space(10.0);
                        self.card().show(ui, |ui| {
                            ui.label(RichText::new("系统状态").size(18.0).strong().color(self.text()));
                            if self.c.show_cpu { Self::info_row(ui, "CPU 占用", &format!("{:.1}%", self.cpu), self.text(), self.muted()); }
                            if self.c.show_mem { let used = self.mem_total.saturating_sub(self.mem_avail); let pct = if self.mem_total > 0 { used as f64 * 100.0 / self.mem_total as f64 } else { 0.0 }; Self::info_row(ui, "内存占用", &format!("{:.1}% · {} / {}", pct, fmt_bytes(used), fmt_bytes(self.mem_total)), self.text(), self.muted()); }
                            if self.c.show_disk { let used = self.disk_total.saturating_sub(self.disk_free); let pct = if self.disk_total > 0 { used as f64 * 100.0 / self.disk_total as f64 } else { 0.0 }; Self::info_row(ui, "C: 磁盘", &format!("{:.1}% · {} / {}", pct, fmt_bytes(used), fmt_bytes(self.disk_total)), self.text(), self.muted()); }
                        });
                        ui.add_space(10.0);
                        self.card().show(ui, |ui| { ui.label(RichText::new(format!("流量监控 {} · Windows 原生版", VERSION)).strong().color(self.text())); ui.label(RichText::new("纯 Rust eframe/egui 原生界面，数据来自 Windows IP Helper / GlobalMemoryStatusEx / GetSystemTimes；无 WebView、不联网。仅「退出软件」，无系统电源动作。").size(12.5).color(self.muted())); if ui.button("退出软件").clicked() { ctx.send_viewport_cmd(egui::ViewportCommand::Close); } });
                    }
                    1 => {
                        self.card().show(ui, |ui| {
                            ui.label(RichText::new("网络接口").size(19.0).strong().color(self.text()));
                            ui.label(RichText::new("活动接口实时累计字节数（InOctets / OutOctets）。").size(12.5).color(self.muted()));
                            for (name, rx, tx, up) in &self.ifs { if *up { ui.add_space(6.0); ui.label(RichText::new(format!("● {}", name)).size(14.0).strong().color(self.accent())); ui.label(RichText::new(format!("接收 {}  ·  发送 {}", fmt_bytes(*rx), fmt_bytes(*tx))).size(12.5).color(self.muted())); } }
                            if self.ifs.iter().all(|x| !x.3) { ui.label(RichText::new("未检测到活动接口").color(self.muted())); }
                        });
                        ui.add_space(10.0);
                        self.card().show(ui, |ui| { ui.label(RichText::new("累计流量").size(18.0).strong().color(self.text())); Self::info_row(ui, "本次运行上传", &fmt_bytes(self.tx_total), self.text(), self.muted()); Self::info_row(ui, "本次运行下载", &fmt_bytes(self.rx_total), self.text(), self.muted()); });
                    }
                    _ => {
                        self.card().show(ui, |ui| {
                            ui.label(RichText::new("显示与单位").size(19.0).strong().color(self.text()));
                            ui.checkbox(&mut self.c.show_cpu, "显示 CPU 占用"); ui.checkbox(&mut self.c.show_mem, "显示内存占用"); ui.checkbox(&mut self.c.show_disk, "显示 C: 磁盘");
                            ui.horizontal(|ui| { ui.label("网速单位："); if ui.selectable_label(!self.c.unit_bit, "B/s · KB/s").clicked() { self.c.unit_bit = false; } if ui.selectable_label(self.c.unit_bit, "bps · Kbps").clicked() { self.c.unit_bit = true; } });
                            ui.horizontal(|ui| { ui.label("刷新间隔："); for ms in [500u32, 1000, 2000, 3000] { if ui.selectable_label(self.c.interval_ms == ms, format!("{:.0} 秒", ms as f64 / 1000.0)).clicked() { self.c.interval_ms = ms; } } });
                            ui.add_space(6.0); if ui.button("保存配置").clicked() { save(&cfg_path(), &self.c); }
                        });
                    }
                }
                ui.add_space(20.0);
            });
        });
    }
}
fn main() -> eframe::Result<()> {
    let opt = eframe::NativeOptions { viewport: egui::ViewportBuilder::default().with_inner_size([560.0, 780.0]).with_title("流量监控"), ..Default::default() };
    eframe::run_native("流量监控", opt, Box::new(|cc| { let mut fonts = egui::FontDefinitions::default(); fonts.font_data.insert("source_han".into(), egui::FontData::from_static(FONT).into()); fonts.families.entry(egui::FontFamily::Proportional).or_default().insert(0, "source_han".into()); fonts.families.entry(egui::FontFamily::Monospace).or_default().push("source_han".into()); cc.egui_ctx.set_fonts(fonts);
        let h: History = load(hist_path()); let td = today(); let h = History { day: if h.day.is_empty() { td.clone() } else { h.day }, day_up: 0, day_down: 0, ..h };
        let mut app = App { c: load(cfg_path()), h, tab: 0, up: 0.0, down: 0.0, rx_total: 0, tx_total: 0, last_t: std::time::Instant::now(), last_rx: 0, last_tx: 0, cpu: 0.0, mem_total: 0, mem_avail: 0, disk_total: 0, disk_free: 0, ifs: vec![], prev_cpu_t: 0, prev_cpu_i: 0 };
        app.sample(); app.last_rx = 0; // first delta seeds on next tick
        let (_, rx, tx) = read_ifs(); app.last_rx = rx; app.last_tx = tx; app.last_t = std::time::Instant::now();
        Ok(Box::new(app)) }))
}
