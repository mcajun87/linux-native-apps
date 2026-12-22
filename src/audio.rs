//! 纯 Rust 音频播放引擎：rodio + symphonia 解码（FLAC / OGG / MP3 / WAV / M4A-AAC）
//! 无可用声卡（无声环境 / 远程桌面）时自动切换为等时长模拟走带，保证播放页与队列可验证。
use rodio::{Decoder, OutputStream, OutputStreamHandle, Sink, Source};
use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io::BufReader;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Default, Clone)]
pub struct AudioState {
    pub playing: bool,
    pub position: f64,
    pub duration: f64,
    pub volume: f32,
    pub simulated: bool,
    pub ended: bool,
    pub error: String,
}
pub struct AudioShared(pub Mutex<AudioState>);

/// 10 段图形均衡器配置（并入自 ttplayer-native / 千千静听）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EqConfig {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default = "eq_default_bands")]
    pub bands: Vec<f64>,
    #[serde(default)]
    pub preset: usize,
}
pub fn eq_default_bands() -> Vec<f64> { vec![0.0; 10] }
impl Default for EqConfig { fn default() -> Self { Self { enabled: false, bands: eq_default_bands(), preset: 0 } } }
pub const EQ_FREQS: [f64; 10] = [31.0, 62.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0];
pub const EQ_PRESETS: [(&str, f64, [f64; 10]); 7] = [
    ("默认", 0.0, [0.0; 10]),
    ("流行", 0.0, [-1.0, 1.0, 2.0, 3.0, 2.0, 0.0, -1.0, -1.0, 1.0, 2.0]),
    ("摇滚", 1.0, [4.0, 3.0, 1.0, -1.0, -2.0, 0.0, 2.0, 3.0, 4.0, 4.0]),
    ("古典", 0.0, [3.0, 2.0, 1.0, 0.0, -1.0, -1.0, 0.0, 1.0, 2.0, 3.0]),
    ("爵士", 0.0, [3.0, 2.0, 1.0, 2.0, -1.0, -1.0, 0.0, 1.0, 2.0, 3.0]),
    ("低音增强", 0.0, [7.0, 6.0, 4.0, 2.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]),
    ("高音增强", 0.0, [0.0, 0.0, 0.0, 0.0, 0.0, 2.0, 4.0, 6.0, 7.0, 7.0]),
];
impl EqConfig {
    pub fn normalized(mut self) -> Self { if self.bands.len() != 10 { self.bands = eq_default_bands(); } self }
    pub fn load() -> Self { std::fs::read_to_string(crate::net::cfg_dir().join("eq.json")).ok().and_then(|s| serde_json::from_str(&s).ok()).map(|c: EqConfig| c.normalized()).unwrap_or_default() }
    pub fn save(&self) { if let Ok(dir) = std::fs::create_dir_all(crate::net::cfg_dir()) { let _ = dir; if let Ok(s) = serde_json::to_string_pretty(self) { let _ = std::fs::write(crate::net::cfg_dir().join("eq.json"), s); } } }
    pub fn active(&self) -> bool { self.enabled && self.bands.iter().any(|b| b.abs() > 0.01) }
}

#[derive(Clone)]
struct Biquad { b0: f64, b1: f64, b2: f64, a1: f64, a2: f64, z1: f64, z2: f64 }
impl Biquad {
    fn identity() -> Self { Self { b0: 1.0, b1: 0.0, b2: 0.0, a1: 0.0, a2: 0.0, z1: 0.0, z2: 0.0 } }
    fn peaking(fs: f64, f: f64, gain_db: f64) -> Self {
        if gain_db.abs() < 0.01 || f <= 0.0 || f >= fs * 0.49 { return Self::identity(); }
        let a = 10f64.powf(gain_db / 40.0);
        let w0 = 2.0 * std::f64::consts::PI * f / fs;
        let alpha = w0.sin() / (2.0 * 1.41);
        let c = w0.cos();
        let a0 = 1.0 + alpha / a;
        let a1 = -2.0 * c;
        let a2 = 1.0 - alpha / a;
        Self { b0: (1.0 + alpha * a) / a0, b1: (-2.0 * c) / a0, b2: (1.0 - alpha * a) / a0, a1: a1 / a0, a2: a2 / a0, z1: 0.0, z2: 0.0 }
    }
    #[inline] fn process(&mut self, x: f64) -> f64 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }
}
/// 给解码器加 10 段均衡（每声道独立滤波状态），保持源长度/声道/采样率与 seek 能力
struct EqSource<S> { inner: S, filters: Vec<Vec<Biquad>>, channels: u16, ch: usize, gain: f64 }
impl<S: Source<Item = i16>> EqSource<S> {
    fn new(inner: S, bands: &[f64], gain: f64) -> Self {
        let fs = inner.sample_rate() as f64; let chs = inner.channels().max(1) as usize;
        let filters: Vec<Vec<Biquad>> = EQ_FREQS.iter().enumerate().map(|(i, &f)| {
            let g = bands.get(i).copied().unwrap_or(0.0) + gain;
            (0..chs).map(|_| Biquad::peaking(fs, f, g)).collect()
        }).collect();
        Self { inner, filters, channels: chs as u16, ch: 0, gain }
    }
}
impl<S: Source<Item = i16>> Iterator for EqSource<S> {
    type Item = i16;
    fn next(&mut self) -> Option<i16> {
        let x = self.inner.next()?;
        let ch = self.ch; self.ch = (self.ch + 1) % self.channels.max(1) as usize;
        let mut v = x as f64 / 32768.0;
        for band in &mut self.filters { v = band[ch].process(v); }
        Some((v.clamp(-1.0, 1.0) * 32767.0) as i16)
    }
}
impl<S: Source<Item = i16>> Source for EqSource<S> {
    fn current_frame_len(&self) -> Option<usize> { self.inner.current_frame_len() }
    fn channels(&self) -> u16 { self.inner.channels() }
    fn sample_rate(&self) -> u32 { self.inner.sample_rate() }
    fn total_duration(&self) -> Option<std::time::Duration> { self.inner.total_duration() }
    fn try_seek(&mut self, pos: std::time::Duration) -> Result<(), rodio::source::SeekError> {
        self.inner.try_seek(pos)?;
        for band in &mut self.filters { for f in band { f.z1 = 0.0; f.z2 = 0.0; } }
        self.ch = 0; Ok(())
    }
}

enum Cmd { Play(PathBuf, f64), Pause, Resume, Toggle, Stop, Seek(f64), SetVolume(f32), SetEq(bool, Vec<f64>) }

pub struct AudioHandle { pub shared: Arc<AudioShared>, tx: Sender<Cmd> }
impl AudioHandle {
    pub fn spawn() -> Self {
        let shared = Arc::new(AudioShared(Mutex::new(AudioState { volume: 0.8, ..Default::default() })));
        let (tx, rx) = channel();
        let sh = shared.clone();
        std::thread::Builder::new().name("youzi-audio".into()).spawn(move || audio_thread(rx, sh)).ok();
        Self { shared, tx }
    }
    pub fn play(&self, path: &str, start: f64) { let _ = self.tx.send(Cmd::Play(PathBuf::from(path), start)); }
    pub fn pause(&self) { let _ = self.tx.send(Cmd::Pause); }
    pub fn resume(&self) { let _ = self.tx.send(Cmd::Resume); }
    pub fn toggle(&self) { let _ = self.tx.send(Cmd::Toggle); }
    pub fn stop(&self) { let _ = self.tx.send(Cmd::Stop); }
    pub fn seek(&self, sec: f64) { let _ = self.tx.send(Cmd::Seek(sec)); }
    pub fn set_volume(&self, v: f32) { let _ = self.tx.send(Cmd::SetVolume(v)); }
    pub fn set_eq(&self, enabled: bool, bands: Vec<f64>) { let _ = self.tx.send(Cmd::SetEq(enabled, bands)); }
    pub fn snapshot(&self) -> AudioState { self.shared.0.lock().map(|s| s.clone()).unwrap_or_default() }
}

fn open_decoder(path: &PathBuf) -> Result<Decoder<BufReader<File>>, String> {
    let f = File::open(path).map_err(|e| format!("打开音频失败: {e}"))?;
    Decoder::new(BufReader::new(f)).map_err(|e| format!("解码音频失败: {e}"))
}

fn output_device() -> Option<(OutputStream, OutputStreamHandle)> {
    // 允许通过环境变量 YOUZI_FORCE_SIMULATED=1 强制模拟走带（无声卡 CI/远程环境）
    if std::env::var("YOUZI_FORCE_SIMULATED").map(|v| v == "1" || v == "true").unwrap_or(false) { return None; }
    OutputStream::try_default().ok()
}

fn audio_thread(rx: Receiver<Cmd>, shared: Arc<AudioShared>) {
    let mut device: Option<(OutputStream, OutputStreamHandle)> = output_device();
    let mut sink: Option<Sink> = None;
    let mut sim_playing = false;
    let mut sim_dur = 0f64;
    let mut sim_pos = 0f64;
    let mut sim_last = Instant::now();
    let mut volume = 0.8f32;
    let mut eq_enabled = false;
    let mut eq_bands: Vec<f64> = vec![0.0; 10];
    let mut cur_path: Option<PathBuf> = None;
    let mut was_playing = false;

    loop {
        let cmd = match rx.recv_timeout(Duration::from_millis(45)) { Ok(c) => Some(c), Err(RecvTimeoutError::Timeout) => None, Err(_) => break };
        match cmd {
            Some(Cmd::Play(path, start)) => {
                if sink.is_some() { sink = None; }
                sim_playing = false;
                let duration = match open_decoder(&path) {
                    Ok(d) => d.total_duration().map(|x| x.as_secs_f64()).filter(|x| *x > 0.0).unwrap_or(0.0),
                    Err(e) => {
                        if let Ok(mut s) = shared.0.lock() { s.error = format!("{}: {e}", path.display()); s.playing = false; s.position = 0.0; s.duration = 0.0; s.ended = false; }
                        continue;
                    }
                };
                let mut pos = start.max(0.0);
                if duration > 0.0 && pos >= duration - 0.5 { pos = 0.0; }
                if pos < 0.05 { pos = 0.0; }
                let mut simulated = device.is_none();
                if let Some((_, handle)) = &device {
                    let dec = match open_decoder(&path) { Ok(d) => d, Err(e) => { if let Ok(mut s) = shared.0.lock() { s.error = e; } continue; } };
                    match Sink::try_new(handle) {
                        Ok(s) => {
                            s.set_volume(volume);
                            if eq_enabled && eq_bands.iter().any(|b| b.abs() > 0.01) {
                                let wrapped = EqSource::new(dec, &eq_bands, 0.0);
                                s.append(wrapped);
                            } else { s.append(dec); }
                            if pos > 0.0 { let _ = s.try_seek(Duration::from_secs_f64(pos)); }
                            s.play();
                            sink = Some(s);
                        }
                        Err(_) => { simulated = true; }
                    }
                }
                cur_path = Some(path.clone());
                if simulated { sim_dur = if duration > 0.0 { duration } else { 180.0 }; sim_pos = pos.min(sim_dur); sim_playing = true; sim_last = Instant::now(); pos = sim_pos; }
                was_playing = true;
                if let Ok(mut s) = shared.0.lock() {
                    s.error.clear(); s.duration = if simulated { sim_dur } else { duration }; s.position = pos; s.playing = true; s.simulated = simulated; s.ended = false; s.volume = volume;
                }
            }
            Some(Cmd::Pause) => {
                if let Some(s) = &sink { s.pause(); } else if sim_playing { sim_pos += sim_last.elapsed().as_secs_f64(); sim_last = Instant::now(); sim_playing = false; }
                was_playing = false;
                if let Ok(mut s) = shared.0.lock() { s.playing = false; }
            }
            Some(Cmd::Resume) => {
                if let Some(s) = &sink { s.play(); was_playing = true; } else if sim_dur > 0.0 && sim_pos < sim_dur { sim_playing = true; sim_last = Instant::now(); was_playing = true; } else { continue; }
                if let Ok(mut s) = shared.0.lock() { s.playing = true; s.ended = false; }
            }
            Some(Cmd::Toggle) => {
                let playing = shared.0.lock().map(|s| s.playing).unwrap_or(false);
                let c = if playing { Cmd::Pause } else { Cmd::Resume };
                match c {
                    Cmd::Pause => { if let Some(s) = &sink { s.pause(); } else if sim_playing { sim_pos += sim_last.elapsed().as_secs_f64(); sim_last = Instant::now(); sim_playing = false; } was_playing = false; if let Ok(mut s) = shared.0.lock() { s.playing = false; } }
                    _ => { if let Some(s) = &sink { s.play(); was_playing = true; } else if sim_pos < sim_dur { sim_playing = true; sim_last = Instant::now(); was_playing = true; } if let Ok(mut s) = shared.0.lock() { s.playing = true; s.ended = false; } }
                }
            }
            Some(Cmd::Stop) => {
                sink = None; sim_playing = false; was_playing = false; sim_pos = 0.0;
                if let Ok(mut s) = shared.0.lock() { s.playing = false; s.position = 0.0; s.ended = false; }
            }
            Some(Cmd::Seek(sec)) => {
                let dur = shared.0.lock().map(|s| s.duration).unwrap_or(0.0);
                let target = sec.max(0.0).min(if dur > 0.0 { dur } else { sec.max(0.0) });
                if let Some(s) = &sink { let _ = s.try_seek(Duration::from_secs_f64(target)); } else if sim_dur > 0.0 { sim_pos = target.min(sim_dur); sim_last = Instant::now(); }
                if let Ok(mut s) = shared.0.lock() { s.position = target; s.ended = false; }
            }
            Some(Cmd::SetVolume(v)) => { volume = v.clamp(0.0, 1.0); if let Some(s) = &sink { s.set_volume(volume); } if let Ok(mut st) = shared.0.lock() { st.volume = volume; } }
            Some(Cmd::SetEq(en, bands)) => {
                eq_enabled = en; if bands.len() == 10 { eq_bands = bands; } else { eq_bands = vec![0.0; 10]; }
                // 正在用真实声卡播放时，以当前位置重建 Sink 让 EQ 立即生效
                if let (Some((_, handle)), Some(p)) = (&device, cur_path.clone()) {
                    if sink.is_some() {
                        let pos = sink.as_ref().map(|s| s.get_pos().as_secs_f64()).unwrap_or(0.0);
                        sink = None;
                        if let Ok(dec) = open_decoder(&p) {
                            if let Ok(s) = Sink::try_new(handle) {
                                s.set_volume(volume);
                                if eq_enabled && eq_bands.iter().any(|b| b.abs() > 0.01) { s.append(EqSource::new(dec, &eq_bands, 0.0)); } else { s.append(dec); }
                                if pos > 0.0 { let _ = s.try_seek(Duration::from_secs_f64(pos)); }
                                s.play();
                                sink = Some(s);
                            }
                        }
                    }
                }
            }
            None => {}
        }
        // 周期刷新状态
        if let Some(s) = &sink {
            let empty = s.empty();
            let paused = s.is_paused();
            let pos = s.get_pos().as_secs_f64();
            if let Ok(mut st) = shared.0.lock() {
                st.position = pos; st.playing = was_playing && !paused && !empty;
                if empty && was_playing { st.ended = true; st.playing = false; was_playing = false; }
            }
            if empty && s.len() == 0 { /* 播放结束，等待下一条命令 */ }
        } else if sim_dur > 0.0 {
            if sim_playing {
                let dt = sim_last.elapsed().as_secs_f64(); sim_last = Instant::now(); sim_pos = (sim_pos + dt).min(sim_dur);
                if let Ok(mut st) = shared.0.lock() { st.position = sim_pos; st.playing = true; if sim_pos >= sim_dur { st.playing = false; st.ended = true; sim_playing = false; } }
                if sim_pos >= sim_dur { sim_playing = false; }
            } else if let Ok(mut st) = shared.0.lock() { if !st.ended { st.position = sim_pos; } }
        }
    }
}