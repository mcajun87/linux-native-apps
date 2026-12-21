//! 原生播放引擎：系统 ffmpeg 解码 rawvideo 帧 → Cairo 直接绘制（无 WebView/浏览器）；ffplay 负责声音输出。
use std::io::{BufReader, Read};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;
use crate::net::UA;

pub const VID_W: u32 = 960;
pub const VID_H: u32 = 540;

pub struct VideoShared {
    pub frame: Option<Arc<Vec<u8>>>,
    pub seq: u64,
    pub pos: f64,
    pub duration: f64,
    pub playing: bool,
    pub ended: bool,
    pub error: Option<String>,
}
impl VideoShared {
    fn new() -> Self { VideoShared { frame: None, seq: 0, pos: 0.0, duration: 0.0, playing: false, ended: false, error: None } }
}

pub struct VideoEngine {
    pub shared: Arc<Mutex<VideoShared>>,
    gen: Arc<AtomicU64>,
    audio: Arc<Mutex<Option<Child>>>,
    referer: Arc<Mutex<String>>,
    url: Arc<Mutex<String>>,
}

impl VideoEngine {
    pub fn new() -> Self {
        VideoEngine { shared: Arc::new(Mutex::new(VideoShared::new())), gen: Arc::new(AtomicU64::new(0)), audio: Arc::new(Mutex::new(None)), referer: Arc::new(Mutex::new(String::new())), url: Arc::new(Mutex::new(String::new())) }
    }

    fn next_gen(&self) -> u64 { self.gen.fetch_add(1, Ordering::SeqCst) + 1 }
    fn kill_audio(&self) {
        if let Some(mut c) = self.audio.lock().unwrap().take() {
            let _ = c.kill(); let _ = c.wait();
        }
    }

    /// 载入新视频（不自动播放时先停在首帧 0 秒）
    pub fn load(&self, url: &str, referer: &str, duration: f64, autoplay: bool) {
        self.stop_internal();
        *self.url.lock().unwrap() = url.to_string();
        *self.referer.lock().unwrap() = referer.to_string();
        { let mut s = self.shared.lock().unwrap(); *s = VideoShared::new(); s.duration = duration; s.playing = false; }
        // 先抽一帧作为首帧预览
        let (sh, g, url_s, ref_s, gen_arc) = (self.shared.clone(), self.next_gen(), url.to_string(), referer.to_string(), self.gen.clone());
        std::thread::spawn(move || decode_worker(url_s, ref_s, 0.0, 1, sh, g, gen_arc, true));
        if autoplay { self.resume(); }
    }

    pub fn play_url(&self, url: &str, referer: &str, duration: f64) { self.load(url, referer, duration, true); }

    pub fn pause(&self) {
        let pos = { let s = self.shared.lock().unwrap(); if !s.playing { return; } s.pos };
        self.next_gen();
        self.kill_audio();
        { let mut s = self.shared.lock().unwrap(); s.playing = false; s.pos = pos; }
    }

    pub fn resume(&self) {
        let (url, referer, pos, dur) = {
            let mut s = self.shared.lock().unwrap();
            if s.playing { return; }
            if s.ended || s.pos >= s.duration - 0.15 { s.pos = 0.0; s.ended = false; }
            s.playing = true; s.error = None;
            (self.url.lock().unwrap().clone(), self.referer.lock().unwrap().clone(), s.pos, s.duration)
        };
        if url.is_empty() { return; }
        let gen = self.next_gen();
        let sh = self.shared.clone(); let gen_arc = self.gen.clone();
        std::thread::spawn(move || decode_worker(url, referer, pos, 0, sh, gen, gen_arc, false));
        // 音频独立进程
        let (url2, ref2) = (self.url.lock().unwrap().clone(), self.referer.lock().unwrap().clone());
        self.kill_audio();
        let child = spawn_ffplay(&url2, &ref2, pos, 100);
        *self.audio.lock().unwrap() = child;
        let _ = dur;
    }

    pub fn toggle(&self) -> bool {
        let playing = self.shared.lock().unwrap().playing;
        if playing { self.pause(); false } else { self.resume(); true }
    }

    pub fn seek(&self, pos_sec: f64) {
        let (url, referer, dur, playing) = {
            let mut s = self.shared.lock().unwrap();
            let p = pos_sec.clamp(0.0, (s.duration - 0.2).max(0.0));
            s.pos = p; s.ended = false;
            (self.url.lock().unwrap().clone(), self.referer.lock().unwrap().clone(), s.duration, s.playing)
        };
        if url.is_empty() { return; }
        self.next_gen();
        self.kill_audio();
        { let mut s = self.shared.lock().unwrap(); s.playing = playing; s.frame = s.frame.clone(); }
        if playing {
            let gen = self.next_gen();
            let sh = self.shared.clone(); let gen_arc = self.gen.clone();
            let u = url.clone(); let r = referer.clone();
            std::thread::spawn(move || decode_worker(u, r, pos_sec, 0, sh, gen, gen_arc, false));
            *self.audio.lock().unwrap() = spawn_ffplay(&url, &referer, pos_sec, 100);
        } else {
            let gen = self.next_gen();
            let sh = self.shared.clone(); let gen_arc = self.gen.clone();
            std::thread::spawn(move || decode_worker(url, referer, pos_sec.clamp(0.0, (dur - 0.2).max(0.0)), 1, sh, gen, gen_arc, true));
        }
    }

    fn stop_internal(&self) {
        self.next_gen();
        self.kill_audio();
        let mut s = self.shared.lock().unwrap();
        s.playing = false; s.ended = false; s.error = None;
    }

    pub fn stop(&self) {
        self.stop_internal();
        let mut s = self.shared.lock().unwrap();
        *s = VideoShared::new();
        self.url.lock().unwrap().clear();
    }

    pub fn position(&self) -> f64 { self.shared.lock().unwrap().pos }
    pub fn duration(&self) -> f64 { self.shared.lock().unwrap().duration }
    pub fn is_playing(&self) -> bool { self.shared.lock().unwrap().playing }
}

fn http_headers(referer: &str) -> String {
    if referer.is_empty() { String::new() } else { format!("Referer: {referer}\r\nUser-Agent: {UA}\r\n") }
}

fn decode_worker(url: String, referer: String, start: f64, max_frames: u64, shared: Arc<Mutex<VideoShared>>, gen: u64, gen_arc: Arc<AtomicU64>, preview: bool) {
    if gen_arc.load(Ordering::SeqCst) != gen { return; }
    let vf = format!("fps=30,scale={VID_W}:{VID_H}:force_original_aspect_ratio=decrease,pad={VID_W}:{VID_H}:(ow-iw)/2:(oh-ih)/2:color=black");
    let mut cmd = Command::new("ffmpeg");
    cmd.arg("-hide_banner").arg("-loglevel").arg("error");
    if url.starts_with("http") {
        let h = http_headers(&referer);
        cmd.arg("-headers").arg(h);
        if url.contains("bilivideo.com") { cmd.arg("-reconnect").arg("1").arg("-reconnect_streamed").arg("1").arg("-reconnect_delay_max").arg("2"); }
    }
    if start > 0.01 { cmd.arg("-ss").arg(format!("{start:.3}")); }
    cmd.arg("-i").arg(&url).arg("-an").arg("-vf").arg(&vf).arg("-f").arg("rawvideo").arg("-pix_fmt").arg("bgra").arg("pipe:1")
        .stdout(Stdio::piped()).stderr(Stdio::null()).stdin(Stdio::null());
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => { if gen_arc.load(Ordering::SeqCst) == gen { let mut s = shared.lock().unwrap(); s.error = Some(format!("无法启动 ffmpeg：{e}")); s.playing = false; } return; }
    };
    let stdout = child.stdout.take();
    let mut reader = match stdout { Some(o) => BufReader::with_capacity(VID_W as usize * VID_H as usize * 4 * 2, o), None => return };
    let frame_size = (VID_W * VID_H * 4) as usize;
    let mut buf = vec![0u8; frame_size];
    let mut frames: u64 = 0;
    let fps = 30.0f64;
    loop {
        if gen_arc.load(Ordering::SeqCst) != gen { let _ = child.kill(); let _ = child.wait(); return; }
        match reader.read_exact(&mut buf) {
            Ok(()) => {
                frames += 1;
                if gen_arc.load(Ordering::SeqCst) != gen { let _ = child.kill(); let _ = child.wait(); return; }
                {
                    let mut s = shared.lock().unwrap();
                    s.frame = Some(Arc::new(buf.clone()));
                    s.seq += 1;
                    let pos = start + frames as f64 / fps;
                    if s.duration > 0.0 { s.pos = pos.min(s.duration); } else { s.pos = pos; }
                    if preview { s.playing = false; }
                }
                if preview && frames >= max_frames { let _ = child.kill(); let _ = child.wait(); return; }
            }
            Err(_) => {
                let _ = child.wait();
                if gen_arc.load(Ordering::SeqCst) == gen && !preview {
                    let mut s = shared.lock().unwrap();
                    s.playing = false; s.ended = true;
                }
                return;
            }
        }
    }
}

fn spawn_ffplay(url: &str, referer: &str, start: f64, volume: u32) -> Option<Child> {
    let mut cmd = Command::new("ffplay");
    cmd.arg("-hide_banner").arg("-loglevel").arg("quiet").arg("-nodisp").arg("-autoexit").arg("-volume").arg(volume.to_string());
    if url.starts_with("http") {
        let h = http_headers(referer);
        if !h.is_empty() { cmd.arg("-headers").arg(h); }
    }
    if start > 0.01 { cmd.arg("-ss").arg(format!("{start:.3}")); }
    cmd.arg("-i").arg(url).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    cmd.spawn().ok()
}

// ============================== 网易云音乐音频引擎（ffplay） ==============================

pub struct MusicEngine {
    child: Mutex<Option<Child>>,
    url: Mutex<String>,
    base_pos: Mutex<f64>,
    started: Mutex<Option<Instant>>,
    playing: Mutex<bool>,
    duration: Mutex<f64>,
    pub volume: Mutex<u32>,
}

impl MusicEngine {
    pub fn new() -> Self {
        MusicEngine { child: Mutex::new(None), url: Mutex::new(String::new()), base_pos: Mutex::new(0.0), started: Mutex::new(None), playing: Mutex::new(false), duration: Mutex::new(0.0), volume: Mutex::new(100) }
    }
    pub fn load(&self, url: &str, duration: f64, autoplay: bool) {
        self.stop_process();
        *self.url.lock().unwrap() = url.to_string();
        *self.base_pos.lock().unwrap() = 0.0;
        *self.duration.lock().unwrap() = duration;
        *self.playing.lock().unwrap() = false;
        *self.started.lock().unwrap() = None;
        if autoplay { self.resume(); }
    }
    pub fn position(&self) -> f64 {
        let base = *self.base_pos.lock().unwrap();
        let playing = *self.playing.lock().unwrap();
        let pos = if playing {
            if let Some(t) = *self.started.lock().unwrap() { base + t.elapsed().as_secs_f64() } else { base }
        } else { base };
        let dur = *self.duration.lock().unwrap();
        if dur > 0.0 && pos >= dur { dur } else { pos }
    }
    pub fn pause(&self) {
        if !*self.playing.lock().unwrap() { return; }
        let pos = self.position();
        *self.base_pos.lock().unwrap() = pos;
        *self.playing.lock().unwrap() = false;
        *self.started.lock().unwrap() = None;
        self.stop_process();
    }
    pub fn resume(&self) {
        if *self.playing.lock().unwrap() { self.stop_process(); }
        let url = self.url.lock().unwrap().clone();
        if url.is_empty() { return; }
        let dur = *self.duration.lock().unwrap();
        let mut pos = *self.base_pos.lock().unwrap();
        if dur > 0.0 && pos >= dur - 0.2 { pos = 0.0; *self.base_pos.lock().unwrap() = 0.0; }
        *self.playing.lock().unwrap() = true;
        *self.started.lock().unwrap() = Some(Instant::now());
        let vol = *self.volume.lock().unwrap();
        let child = spawn_ffplay(&url, "https://music.163.com/", pos, vol);
        *self.child.lock().unwrap() = child;
    }
    pub fn toggle(&self) -> bool {
        if *self.playing.lock().unwrap() { self.pause(); false } else { self.resume(); true }
    }
    pub fn is_playing(&self) -> bool { *self.playing.lock().unwrap() }
    pub fn seek(&self, pos: f64) {
        let dur = *self.duration.lock().unwrap();
        let p = pos.clamp(0.0, (dur - 0.3).max(0.0));
        *self.base_pos.lock().unwrap() = p;
        if *self.playing.lock().unwrap() {
            *self.started.lock().unwrap() = Some(Instant::now());
            self.stop_process();
            let url = self.url.lock().unwrap().clone();
            let vol = *self.volume.lock().unwrap();
            if !url.is_empty() { *self.child.lock().unwrap() = spawn_ffplay(&url, "https://music.163.com/", p, vol); }
        }
    }
    pub fn set_playing_flag_false(&self, pos: f64) {
        *self.base_pos.lock().unwrap() = pos;
        *self.playing.lock().unwrap() = false;
        *self.started.lock().unwrap() = None;
    }
    fn stop_process(&self) {
        if let Some(mut c) = self.child.lock().unwrap().take() { let _ = c.kill(); let _ = c.wait(); }
    }
    pub fn stop(&self) {
        self.stop_process();
        *self.playing.lock().unwrap() = false;
        *self.started.lock().unwrap() = None;
        *self.url.lock().unwrap() = String::new();
        *self.base_pos.lock().unwrap() = 0.0;
    }
    pub fn cycle_volume(&self) -> u32 {
        let mut v = self.volume.lock().unwrap();
        *v = match *v { 100 => 70, 70 => 40, 40 => 0, _ => 100 };
        let nv = *v; drop(v);
        if *self.playing.lock().unwrap() {
            let pos = self.position();
            *self.base_pos.lock().unwrap() = pos;
            *self.started.lock().unwrap() = Some(Instant::now());
            self.stop_process();
            let url = self.url.lock().unwrap().clone();
            if !url.is_empty() { *self.child.lock().unwrap() = spawn_ffplay(&url, "https://music.163.com/", pos, nv); }
        }
        nv
    }
}

pub fn ffplay_available() -> bool {
    static OK: AtomicBool = AtomicBool::new(true);
    OK.load(Ordering::Relaxed)
}

/// 用 ffprobe 探测媒体时长（秒）；失败返回 0
pub fn probe_duration(url: &str, referer: &str) -> f64 {
    let mut cmd = Command::new("ffprobe");
    cmd.arg("-v").arg("error");
    if url.starts_with("http") {
        let h = http_headers(referer);
        if !h.is_empty() { cmd.arg("-headers").arg(h); }
    }
    cmd.arg("-show_entries").arg("format=duration").arg("-of").arg("default=noprint_wrappers=1:nokey=1").arg(url);
    let out = cmd.output().ok();
    if let Some(o) = out {
        let s = String::from_utf8_lossy(&o.stdout);
        if let Ok(d) = s.trim().parse::<f64>() { if d > 0.0 { return d; } }
    }
    0.0
}

impl MusicEngine {
    pub fn has_url(&self) -> bool { !self.url.lock().unwrap().is_empty() }
    pub fn current_url(&self) -> String { self.url.lock().unwrap().clone() }
}
