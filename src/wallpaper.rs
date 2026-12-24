//! 豆包桌面壁纸 —— 按 baizixuan-cmd/doubao-wallpaper 源码在 Linux 原生版中复刻：
//! 本地图片 / GIF / 视频 / theme.json、Steam 创意工坊 431960、壁纸面板、磨砂侧栏、
//! 画面适配、模糊/暗化/侧栏阴影/玻璃、轮播与暂停恢复。
//! 纯 Rust + GTK3 原生绘制，不内嵌网页、不依赖 Node.js 或调试端口。

use crate::app::SharedState;
use crate::ui::Ui;
use gdk_pixbuf::Pixbuf;
use gtk::glib;
use gtk::prelude::*;
use gtk::{
    Adjustment, Align, Box as GBox, Button, CheckButton, ComboBoxText, CssProvider, EventBox,
    FileChooserAction, FileChooserDialog, FileFilter, Grid, Image, Label, Orientation, Overlay,
    PolicyType, ResponseType, Scale, ScrolledWindow, Window,
};
use image::imageops::FilterType;
use image::{Rgba, RgbaImage};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

// ----------------------------------------------------------------------------
// 数据模型与持久化（对应原版 %LOCALAPPDATA%\DoubaoWallpaper\settings.json）
// ----------------------------------------------------------------------------

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct WpState {
    pub id: String,
    pub fit: String,
    pub blur: i32,
    pub dim: i32,
    pub line: i32,
    pub glass: i32,
    pub minutes: i32,
    pub shuffle: bool,
    pub queue: Vec<String>,
    pub enabled: bool,
    pub paused: bool,
}

impl Default for WpState {
    fn default() -> Self {
        Self {
            id: "rose".into(),
            fit: "contain".into(),
            blur: 3,
            dim: 8,
            line: 22,
            glass: 55,
            minutes: 0,
            shuffle: false,
            queue: Vec::new(),
            enabled: true,
            paused: false,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct ThemeMeta {
    #[serde(default = "half")]
    pub x: f64,
    #[serde(default = "half")]
    pub y: f64,
    #[serde(default)]
    pub accent: String,
}

fn half() -> f64 { 0.5 }

#[derive(Clone, Debug)]
pub struct WpItem {
    pub id: String,
    pub title: String,
    /// default / image / video / web / scene
    pub kind: String,
    pub file: PathBuf,
    pub preview: Option<PathBuf>,
    pub theme: Option<ThemeMeta>,
}

impl WpItem {
    fn rose() -> Self {
        Self {
            id: "rose".into(),
            title: "红围巾 · 暖霞".into(),
            kind: "default".into(),
            file: PathBuf::new(),
            preview: None,
            theme: None,
        }
    }
    fn is_preview_only(&self) -> bool {
        self.kind == "scene" || self.kind == "web"
    }
}

#[derive(Serialize, Deserialize, Default, Clone)]
struct WpConfig {
    #[serde(default)]
    local: Vec<String>,
    #[serde(default)]
    state: WpState,
}

pub fn config_file() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_else(|_| "/home/user".into());
    PathBuf::from(home).join(".config").join("doubao-wallpaper").join("settings.json")
}

fn load_config() -> WpConfig {
    match fs::read_to_string(config_file()) {
        Ok(s) => {
            let v: Result<serde_json::Value, _> = serde_json::from_str(&s);
            match v {
                Ok(val) => {
                    let local_ok = val.get("local").map(|x| x.is_array()).unwrap_or(true);
                    let state_ok = val.get("state").map(|x| x.is_object()).unwrap_or(false);
                    if !local_ok || !state_ok {
                        eprintln!("壁纸设置文件损坏，将使用默认值");
                        return WpConfig::default();
                    }
                    serde_json::from_value::<WpConfig>(val).unwrap_or_default()
                }
                Err(_) => {
                    eprintln!("壁纸设置文件损坏，将使用默认值");
                    WpConfig::default()
                }
            }
        }
        Err(_) => WpConfig::default(),
    }
}

fn save_config(cfg: &WpConfig) {
    let p = config_file();
    if let Some(parent) = p.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(s) = serde_json::to_string_pretty(cfg) {
        let tmp = p.with_extension("json.tmp");
        if fs::write(&tmp, s).is_ok() {
            let _ = fs::rename(tmp, p);
        }
    }
}

fn id_for(file: &Path) -> String {
    let mut h = Sha256::new();
    h.update(file.to_string_lossy().as_bytes());
    let out = h.finalize();
    out.iter().take(10).map(|b| format!("{:02x}", b)).collect()
}

fn ext_of(p: &Path) -> String {
    p.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default()
}

fn mime_kind(p: &Path) -> Option<&'static str> {
    match ext_of(p).as_str() {
        "jpg" | "jpeg" | "png" | "gif" | "webp" | "avif" => Some("image"),
        "mp4" | "webm" | "m4v" => Some("video"),
        _ => None,
    }
}

fn within(dir: &Path, name: &str) -> Option<PathBuf> {
    if name.trim().is_empty() || name.contains('\0') { return None; }
    let base = fs::canonicalize(dir).ok()?;
    let cand = fs::canonicalize(base.join(name)).ok()?;
    if !cand.starts_with(&base) || !cand.is_file() { return None; }
    Some(cand)
}

fn read_json(p: &Path) -> Option<serde_json::Value> {
    let s = fs::read_to_string(p).ok()?;
    serde_json::from_str(s.trim_start_matches('\u{feff}')).ok()
}

// ----------------------------------------------------------------------------
// 壁纸库：Steam 创意工坊 431960 + 本地文件 / theme.json
// ----------------------------------------------------------------------------

fn vdf_paths(vdf: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = vdf;
    while let Some(pos) = rest.find("\"path\"") {
        rest = &rest[pos + 6..];
        let mut it = rest.split('"');
        let _ = it.next();
        if let Some(p) = it.next() {
            let p = p.replace("\\\\", "\\");
            if !p.trim().is_empty() { out.push(p); }
        }
    }
    out
}

pub fn steam_library_roots() -> Vec<PathBuf> {
    let home = PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| "/home/user".into()));
    let mut bases: Vec<PathBuf> = Vec::new();
    if let Ok(sp) = std::env::var("STEAM_PATH") {
        if !sp.trim().is_empty() { bases.push(PathBuf::from(sp)); }
    }
    bases.push(home.join(".steam/steam"));
    bases.push(home.join(".local/share/Steam"));
    bases.push(home.join(".var/app/com.valvesoftware.Steam/.local/share/Steam"));
    let mut roots: Vec<PathBuf> = Vec::new();
    let mut seen: HashSet<PathBuf> = HashSet::new();
    for base in bases {
        let mut libs = vec![base.clone()];
        if let Ok(vdf) = fs::read_to_string(base.join("steamapps/libraryfolders.vdf")) {
            for p in vdf_paths(&vdf) { libs.push(PathBuf::from(p)); }
        }
        for lib in libs {
            let root = lib.join("steamapps/workshop/content/431960");
            if seen.insert(root.clone()) && root.is_dir() {
                roots.push(root);
            }
        }
    }
    roots
}

pub fn scan_items(local: &[String]) -> Vec<WpItem> {
    let mut items: Vec<WpItem> = vec![WpItem::rose()];
    let mut seen: HashSet<String> = HashSet::new();
    seen.insert("rose".to_string());

    for root in steam_library_roots() {
        let Ok(rd) = fs::read_dir(&root) else { continue };
        let mut dirs: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| {
            p.is_dir() && p.file_name().map(|n| n.to_string_lossy().chars().all(|c| c.is_ascii_digit())).unwrap_or(false)
        }).collect();
        dirs.sort();
        for dir in dirs {
            let Some(p) = read_json(&dir.join("project.json")) else { continue };
            let preview = p.get("preview").and_then(|v| v.as_str()).and_then(|s| within(&dir, s));
            let title = p.get("title").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let kind_raw = p.get("type").and_then(|v| v.as_str()).unwrap_or("").to_ascii_lowercase();
            if kind_raw == "scene" {
                let id = id_for(&dir);
                if seen.insert(id.clone()) {
                    items.push(WpItem {
                        id,
                        title: if title.is_empty() { "场景壁纸".into() } else { title },
                        kind: "scene".into(),
                        file: dir,
                        preview,
                        theme: None,
                    });
                }
                continue;
            }
            let Some(fname) = p.get("file").and_then(|v| v.as_str()) else { continue };
            let Some(file) = within(&dir, fname) else { continue };
            let ext = ext_of(&file);
            let kind = if ext == "html" && kind_raw == "web" {
                "web".to_string()
            } else if let Some(k) = mime_kind(&file) {
                k.to_string()
            } else {
                continue;
            };
            let id = id_for(&file);
            if seen.insert(id.clone()) {
                items.push(WpItem {
                    id,
                    title: if title.is_empty() { file.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default() } else { title },
                    kind,
                    file,
                    preview,
                    theme: None,
                });
            }
        }
    }

    for input in local {
        if let Some(item) = local_item(input) {
            if seen.insert(item.id.clone()) {
                items.push(item);
            }
        }
    }
    items
}


fn local_item(input: &str) -> Option<WpItem> {
    let file0 = fs::canonicalize(input).ok()?;
    let mut file = file0.clone();
    let mut title = String::new();
    let mut theme = None;
    if file.file_name().map(|n| n.to_string_lossy().eq_ignore_ascii_case("theme.json")).unwrap_or(false) {
        let p = read_json(&file)?;
        let dir = file.parent().unwrap_or(Path::new("/")).to_path_buf();
        let img = p.get("background").and_then(|b| b.get("image")).and_then(|v| v.as_str())?;
        let resolved = within(&dir, img)?;
        file = resolved;
        title = p.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let bx = p.get("background");
        theme = Some(ThemeMeta {
            x: bx.and_then(|b| b.get("focusX")).and_then(|v| v.as_f64()).unwrap_or(0.5),
            y: bx.and_then(|b| b.get("focusY")).and_then(|v| v.as_f64()).unwrap_or(0.5),
            accent: p.get("colors").and_then(|c| c.get("accent")).and_then(|v| v.as_str()).unwrap_or("").to_string(),
        });
    }
    let kind = mime_kind(&file)?;
    let id = id_for(&file);
    let fname = file.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    Some(WpItem {
        id,
        title: if title.is_empty() { fname } else { title },
        kind: kind.into(),
        preview: if kind == "image" { Some(file.clone()) } else { None },
        file,
        theme,
    })
}

// ----------------------------------------------------------------------------
// 图像处理
// ----------------------------------------------------------------------------

fn pixbuf_from_rgba(img: &RgbaImage) -> Option<Pixbuf> {
    let (w, h) = (img.width() as i32, img.height() as i32);
    if w <= 0 || h <= 0 { return None; }
    let data = img.clone().into_raw();
    Some(Pixbuf::from_mut_slice(data, gdk_pixbuf::Colorspace::Rgb, true, 8, w, h, w * 4))
}

fn rgba_from_dynamic(img: image::DynamicImage) -> RgbaImage {
    img.to_rgba8()
}

fn ffprobe_dims(path: &Path) -> Option<(u32, u32)> {
    let out = Command::new("ffprobe")
        .args(["-v", "error", "-select_streams", "v:0", "-show_entries", "stream=width,height", "-of", "csv=s=x:p=0"])
        .arg(path)
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !out.status.success() { return None; }
    let s = String::from_utf8_lossy(&out.stdout);
    let line = s.lines().find(|l| l.contains('x'))?;
    let mut it = line.trim().split('x');
    let w: u32 = it.next()?.trim().parse().ok()?;
    let h: u32 = it.next()?.trim().parse().ok()?;
    if w == 0 || h == 0 { None } else { Some((w, h)) }
}

fn load_image_ffmpeg(path: &Path) -> Option<RgbaImage> {
    let (w, h) = ffprobe_dims(path)?;
    let out = Command::new("ffmpeg")
        .args(["-v", "error", "-nostdin", "-i"])
        .arg(path)
        .args(["-frames:v", "1", "-f", "rawvideo", "-pix_fmt", "rgba", "-"])
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !out.status.success() { return None; }
    let need = (w as usize) * (h as usize) * 4;
    if out.stdout.len() < need { return None; }
    RgbaImage::from_raw(w, h, out.stdout[..need].to_vec())
}

fn load_image_any(path: &Path) -> Option<RgbaImage> {
    match image::open(path) {
        Ok(img) => Some(rgba_from_dynamic(img)),
        Err(_) => load_image_ffmpeg(path),
    }
}

fn mul_bright(mut img: RgbaImage, factor: f32) -> RgbaImage {
    if (factor - 1.0).abs() < 0.001 { return img; }
    for p in img.pixels_mut() {
        for c in 0..3 {
            p[c] = ((p[c] as f32) * factor).round().clamp(0.0, 255.0) as u8;
        }
    }
    img
}

fn soften(img: RgbaImage, radius: i32) -> RgbaImage {
    if radius <= 0 || img.width() < 2 || img.height() < 2 { return img; }
    let f = 1.0 + radius as f32 * 0.45;
    let sw = ((img.width() as f32) / f).round().max(2.0) as u32;
    let sh = ((img.height() as f32) / f).round().max(2.0) as u32;
    let small = image::imageops::resize(&img, sw, sh, FilterType::Triangle);
    image::imageops::resize(&small, img.width(), img.height(), FilterType::Triangle)
}

fn resize_cover(src: &RgbaImage, tw: u32, th: u32, fx: f64, fy: f64) -> RgbaImage {
    let tw = tw.max(1); let th = th.max(1);
    let sw = src.width().max(1) as f64; let sh = src.height().max(1) as f64;
    let scale = (tw as f64 / sw).max(th as f64 / sh);
    let rw = ((sw * scale).ceil() as u32).max(tw);
    let rh = ((sh * scale).ceil() as u32).max(th);
    let resized = fast_resize(src, rw, rh);
    let ox = ((rw - tw) as f64 * fx.clamp(0.0, 1.0)) as u32;
    let oy = ((rh - th) as f64 * fy.clamp(0.0, 1.0)) as u32;
    if ox == 0 && oy == 0 && rw == tw && rh == th { return resized; }
    image::imageops::crop_imm(&resized, ox, oy, tw, th).to_image()
}

fn blend_over(dst: &mut RgbaImage, src: &RgbaImage, ox: i32, oy: i32) {
    let (dw, dh) = (dst.width(), dst.height());
    let mut raw = dst.as_raw().clone();
    blend_over_raw(&mut raw, dw, dh, src, ox, oy, 1.0);
    if let Some(img) = RgbaImage::from_raw(dw, dh, raw) { *dst = img; }
}

fn fast_resize(src: &RgbaImage, tw: u32, th: u32) -> RgbaImage {
    let sw = src.width().max(1); let sh = src.height().max(1);
    let tw = tw.max(1); let th = th.max(1);
    if sw == tw && sh == th { return src.clone(); }
    let s = src.as_raw();
    let mut out = vec![0u8; (tw as usize) * (th as usize) * 4];
    let swf = sw as f32; let shf = sh as f32;
    for y in 0..th {
        let fy = (((y as f32 + 0.5) * shf / th as f32) - 0.5).clamp(0.0, (sh - 1) as f32);
        let y0 = fy.floor() as u32; let y1 = (y0 + 1).min(sh - 1); let wy = fy - y0 as f32;
        let row0 = (y0 * sw * 4) as usize; let row1 = (y1 * sw * 4) as usize;
        let orow = (y * tw * 4) as usize;
        for x in 0..tw {
            let fx = (((x as f32 + 0.5) * swf / tw as f32) - 0.5).clamp(0.0, (sw - 1) as f32);
            let x0 = fx.floor() as u32; let x1 = (x0 + 1).min(sw - 1); let wx = fx - x0 as f32;
            let i00 = row0 + (x0 * 4) as usize; let i10 = row0 + (x1 * 4) as usize;
            let i01 = row1 + (x0 * 4) as usize; let i11 = row1 + (x1 * 4) as usize;
            let o = orow + (x * 4) as usize;
            let w0 = 1.0 - wx; let w1 = wx;
            for c in 0..4 {
                let top = s[i00 + c] as f32 * w0 + s[i10 + c] as f32 * w1;
                let bot = s[i01 + c] as f32 * w0 + s[i11 + c] as f32 * w1;
                out[o + c] = (top * (1.0 - wy) + bot * wy).round().clamp(0.0, 255.0) as u8;
            }
        }
    }
    RgbaImage::from_raw(tw, th, out).unwrap_or_else(|| RgbaImage::new(tw, th))
}

fn blend_over_raw(dst: &mut [u8], dw: u32, dh: u32, src: &RgbaImage, ox: i32, oy: i32, bright: f32) {
    let dw = dw as i32; let dh = dh as i32;
    let sw = src.width() as i32; let sh = src.height() as i32;
    let s = src.as_raw();
    let mut lut = [0u8; 256];
    for i in 0..256 { lut[i] = ((i as f32) * bright).round().clamp(0.0, 255.0) as u8; }
    for y in 0..sh {
        let dy = oy + y;
        if dy < 0 || dy >= dh { continue; }
        let srow = (y as usize) * (sw as usize) * 4;
        let drow = (dy as usize) * (dw as usize) * 4;
        for x in 0..sw {
            let dx = ox + x;
            if dx < 0 || dx >= dw { continue; }
            let si = srow + (x as usize) * 4;
            let di = drow + (dx as usize) * 4;
            let a = s[si + 3];
            if a == 255 {
                dst[di] = lut[s[si] as usize];
                dst[di + 1] = lut[s[si + 1] as usize];
                dst[di + 2] = lut[s[si + 2] as usize];
                dst[di + 3] = 255;
            } else if a > 0 {
                let af = a as f32 / 255.0; let inv = 1.0 - af;
                dst[di] = ((s[si] as f32 * bright) * af + dst[di] as f32 * inv).round().clamp(0.0, 255.0) as u8;
                dst[di + 1] = ((s[si + 1] as f32 * bright) * af + dst[di + 1] as f32 * inv).round().clamp(0.0, 255.0) as u8;
                dst[di + 2] = ((s[si + 2] as f32 * bright) * af + dst[di + 2] as f32 * inv).round().clamp(0.0, 255.0) as u8;
                dst[di + 3] = 255;
            }
        }
    }
}

fn mul_bright_raw(raw: &mut [u8], bright: f32) {
    if (bright - 1.0).abs() < 0.001 { return; }
    let mut lut = [0u8; 256];
    for i in 0..256 { lut[i] = ((i as f32) * bright).round().clamp(0.0, 255.0) as u8; }
    for px in raw.chunks_exact_mut(4) {
        px[0] = lut[px[0] as usize]; px[1] = lut[px[1] as usize]; px[2] = lut[px[2] as usize];
    }
}

fn make_fill(src: &RgbaImage, w: u32, h: u32, dim: i32) -> RgbaImage {
    let cover = resize_cover(src, w, h, 0.5, 0.5);
    let sw = (w / 18).max(4); let sh = (h / 18).max(4);
    let small = image::imageops::resize(&cover, sw, sh, FilterType::Triangle);
    let big = image::imageops::resize(&small, w, h, FilterType::Triangle);
    mul_bright(big, (86.0 - dim as f32 * 0.8) / 100.0)
}

fn compose_with_fill(src: &RgbaImage, fill: &RgbaImage, st: &WpState, fx: f64, fy: f64, w: u32, h: u32, sidebar_w: i32) -> RgbaImage {
    let bright = (100.0 - st.dim as f32) / 100.0;
    let sw = src.width().max(1) as f64; let sh = src.height().max(1) as f64;
    if st.fit == "cover" {
        let scale = (w as f64 / sw).max(h as f64 / sh);
        let sb = if st.blur > 0 {
            let r = (st.blur as f64 / scale.max(0.05)).round() as i32;
            if r > 0 { soften(src.clone(), r) } else { src.clone() }
        } else { src.clone() };
        let fg = resize_cover(&sb, w, h, fx, fy);
        return mul_bright(fg, bright);
    }
    let mut out_raw = fill.as_raw().clone();
    let (ax, aw) = if st.fit == "main" && sidebar_w > 0 {
        (sidebar_w.max(0), (w as i32 - sidebar_w).max(1) as u32)
    } else { (0, w) };
    let scale = (aw as f64 / sw).min(h as f64 / sh);
    let fw = ((sw * scale).round() as u32).clamp(1, aw);
    let fh = ((sh * scale).round() as u32).clamp(1, h);
    let sb = if st.blur > 0 {
        let r = (st.blur as f64 / scale.max(0.05)).round() as i32;
        if r > 0 { soften(src.clone(), r) } else { src.clone() }
    } else { src.clone() };
    let fg = fast_resize(&sb, fw, fh);
    let ox = ax + (((aw - fw) as f64 * fx.clamp(0.0, 1.0)).round() as i32);
    let oy = ((h - fh) as f64 * fy.clamp(0.0, 1.0)).round() as i32;
    blend_over_raw(&mut out_raw, w, h, &fg, ox, oy, bright);
    RgbaImage::from_raw(w, h, out_raw).unwrap_or_else(|| fill.clone())
}

fn rose_gradient(w: u32, h: u32, dim: i32) -> RgbaImage {
    let w = w.max(1); let h = h.max(1);
    let mut img = RgbaImage::new(w, h);
    let c0 = [0xd9 as f32, 0xc5 as f32, 0xbf as f32];
    let c1 = [0xf7 as f32, 0xe8 as f32, 0xe0 as f32];
    let c2 = [0xcf as f32, 0x89 as f32, 0x93 as f32];
    let bright = (100.0 - dim as f32) / 100.0;
    for y in 0..h {
        let yn = y as f32 / h as f32;
        for x in 0..w {
            let xn = x as f32 / w as f32;
            let t = ((xn * 0.788 + yn * 0.616) / 1.404).clamp(0.0, 1.0);
            let base = if t < 0.56 {
                let k = t / 0.56;
                [c0[0] + (c1[0] - c0[0]) * k, c0[1] + (c1[1] - c0[1]) * k, c0[2] + (c1[2] - c0[2]) * k]
            } else {
                let k = (t - 0.56) / 0.44;
                [c1[0] + (c2[0] - c1[0]) * k, c1[1] + (c2[1] - c1[1]) * k, c1[2] + (c2[2] - c1[2]) * k]
            };
            let mut c = base;
            // radial-gradient(ellipse at 15% 12%, #fff6de, transparent 58%)
            let d1 = (((xn - 0.15) / 0.70).powi(2) + ((yn - 0.12) / 0.70).powi(2)).sqrt();
            let a1 = (1.0 - d1).clamp(0.0, 1.0);
            c = [c[0] + (0xff as f32 - c[0]) * a1, c[1] + (0xf6 as f32 - c[1]) * a1, c[2] + (0xde as f32 - c[2]) * a1];
            // radial-gradient(ellipse at 95% 90%, #99243f, transparent 57%)
            let d2 = (((xn - 0.95) / 0.72).powi(2) + ((yn - 0.90) / 0.72).powi(2)).sqrt();
            let a2 = (1.0 - d2).clamp(0.0, 1.0) * 0.92;
            c = [c[0] + (0x99 as f32 - c[0]) * a2, c[1] + (0x24 as f32 - c[1]) * a2, c[2] + (0x3f as f32 - c[2]) * a2];
            img.put_pixel(x, y, Rgba([
                (c[0] * bright).round().clamp(0.0, 255.0) as u8,
                (c[1] * bright).round().clamp(0.0, 255.0) as u8,
                (c[2] * bright).round().clamp(0.0, 255.0) as u8,
                255,
            ]));
        }
    }
    img
}

// ----------------------------------------------------------------------------
// GIF 解码
// ----------------------------------------------------------------------------

struct GifAnim {
    canvas_w: u32,
    canvas_h: u32,
    frames: Vec<(i32, RgbaImage)>,
}

fn load_gif(path: &Path) -> Option<GifAnim> {
    let f = fs::File::open(path).ok()?;
    let mut opts = gif::DecodeOptions::new();
    opts.set_color_output(gif::ColorOutput::RGBA);
    let mut dec = opts.read_info(f).ok()?;
    let (cw, ch) = (dec.width() as u32, dec.height() as u32);
    if cw == 0 || ch == 0 { return None; }
    let mut canvas = RgbaImage::from_pixel(cw, ch, Rgba([0, 0, 0, 0]));
    let mut frames: Vec<(i32, RgbaImage)> = Vec::new();
    let mut guard = 0;
    while let Ok(Some(frame)) = dec.read_next_frame() {
        guard += 1;
        if guard > 240 { break; }
        let fw = frame.width as u32; let fh = frame.height as u32;
        let fx = frame.left as u32; let fy = frame.top as u32;
        let buf = &frame.buffer;
        let delay = (frame.delay as i32).max(2) * 10;
        let saved = if frame.dispose == gif::DisposalMethod::Previous { Some(canvas.clone()) } else { None };
        let before = if frame.dispose == gif::DisposalMethod::Background { Some(canvas.clone()) } else { None };
        let mut src = RgbaImage::from_raw(fw, fh, buf.to_vec())?;
        if (fw, fh) == (cw, ch) && fx == 0 && fy == 0 {
            canvas = src.clone();
        } else {
            // RGBA frame over canvas
            blend_over(&mut canvas, &src, fx as i32, fy as i32);
        }
        let _ = &mut src;
        frames.push((delay, canvas.clone()));
        match frame.dispose {
            gif::DisposalMethod::Background => {
                if let Some(prev) = before {
                    let mut next = prev;
                    for y in fy..(fy + fh).min(ch) {
                        for x in fx..(fx + fw).min(cw) {
                            next.put_pixel(x, y, Rgba([0, 0, 0, 0]));
                        }
                    }
                    canvas = next;
                }
            }
            gif::DisposalMethod::Previous => {
                if let Some(prev) = saved { canvas = prev; }
            }
            _ => {}
        }
    }
    if frames.is_empty() { return None; }
    Some(GifAnim { canvas_w: cw, canvas_h: ch, frames })
}

// ----------------------------------------------------------------------------
// 视频解码（系统 ffmpeg 管道，纯原生帧显示，不内嵌网页/播放器控件）
// ----------------------------------------------------------------------------

enum VideoMsg {
    Frame(u64, RgbaImage),
    Error(u64, String),
}

// ----------------------------------------------------------------------------
// 界面控制器
// ----------------------------------------------------------------------------

pub struct WallpaperUi {
    pub ui: Rc<Ui>,
    pub state: SharedState,
    items: RefCell<Vec<WpItem>>,
    local: RefCell<Vec<String>>,
    wp: RefCell<WpState>,
    filter: RefCell<String>,
    syncing: Cell<bool>,
    dark: Cell<bool>,
    last_w: Cell<i32>,
    last_h: Cell<i32>,
    note: Label,
    gallery: RefCell<Grid>,
    gallery_scroll: ScrolledWindow,
    tabs: RefCell<Vec<(Button, String)>>,
    tile_buttons: RefCell<HashMap<String, Button>>,
    thumbs: RefCell<HashMap<String, Option<Pixbuf>>>,
    panel: GBox,
    toggle: Button,
    fit_combo: ComboBoxText,
    interval_combo: ComboBoxText,
    sliders: RefCell<Vec<(String, Scale, Label)>>,
    btn_order: Button,
    btn_pause: Button,
    btn_off: Button,
    css_provider: CssProvider,
    rotation_seq: Cell<u64>,
    video_gen: Arc<AtomicU64>,
    video_pid: Cell<i32>,
    video_msg: Arc<Mutex<Option<VideoMsg>>>,
    current_src: RefCell<Option<RgbaImage>>,
    current_is_video: Cell<bool>,
    fill_cache: RefCell<Option<RgbaImage>>,
    gif_frames: RefCell<Vec<(i32, RgbaImage)>>,
    gif_index: Cell<usize>,
    gif_next_ms: Cell<i64>,
    last_frame_tick_ms: Cell<i64>,
}

impl WallpaperUi {
    pub fn init(ui: &Rc<Ui>, state: &SharedState) -> Rc<Self> {
        let cfg = load_config();
        let local = RefCell::new(cfg.local);
        let items = RefCell::new(scan_items(&local.borrow()));
        let wp = RefCell::new(cfg.state);
        let css_provider = CssProvider::new();
        if let Some(screen) = gtk::gdk::Screen::default() {
            gtk::StyleContext::add_provider_for_screen(&screen, &css_provider, gtk::STYLE_PROVIDER_PRIORITY_USER);
        }

        let panel = GBox::new(Orientation::Vertical, 0);
        panel.style_context().add_class("wp-panel");
        panel.set_halign(Align::End);
        panel.set_valign(Align::End);
        panel.set_margin_end(14);
        panel.set_margin_bottom(62);
        panel.set_size_request(390, -1);
        panel.hide();

        let toggle = Button::new();
        toggle.set_relief(gtk::ReliefStyle::None);
        toggle.set_focus_on_click(false);
        toggle.style_context().add_class("wp-toggle");
        toggle.add(&crate::ui::label("壁纸", ""));
        toggle.set_halign(Align::End);
        toggle.set_valign(Align::End);
        toggle.set_margin_end(14);
        toggle.set_margin_bottom(16);
        toggle.set_tooltip_text(Some("打开壁纸面板"));
        ui.root_overlay.add_overlay(&panel);
        ui.root_overlay.add_overlay(&toggle);
        ui.root_overlay.reorder_overlay(&panel, 1);
        ui.root_overlay.reorder_overlay(&toggle, 2);

        let this = Rc::new(Self {
            ui: ui.clone(),
            state: state.clone(),
            items,
            local,
            wp,
            filter: RefCell::new("全部".into()),
            syncing: Cell::new(false),
            dark: Cell::new(false),
            last_w: Cell::new(1280),
            last_h: Cell::new(800),
            note: Label::new(Some("当前 · 红围巾 · 暖霞")),
            gallery: RefCell::new({ let g = Grid::new(); g.set_column_spacing(9); g.set_row_spacing(9); g.set_margin_top(8); g.set_margin_bottom(8); g.set_hexpand(true); g }),
            gallery_scroll: { let sc = ScrolledWindow::new(Adjustment::NONE, Adjustment::NONE); sc.set_policy(PolicyType::Never, PolicyType::Automatic); sc.set_min_content_height(120); sc.set_max_content_height(250); sc.set_propagate_natural_height(true); sc.style_context().add_class("wp-gallery-scroll"); sc },
            tabs: RefCell::new(Vec::new()),
            tile_buttons: RefCell::new(HashMap::new()),
            thumbs: RefCell::new(HashMap::new()),
            panel,
            toggle,
            fit_combo: ComboBoxText::new(),
            interval_combo: ComboBoxText::new(),
            sliders: RefCell::new(Vec::new()),
            btn_order: Button::new(),
            btn_pause: Button::new(),
            btn_off: Button::new(),
            css_provider,
            rotation_seq: Cell::new(0),
            video_gen: Arc::new(AtomicU64::new(0)),
            video_pid: Cell::new(0),
            video_msg: Arc::new(Mutex::new(None)),
            current_src: RefCell::new(None),
            current_is_video: Cell::new(false),
            fill_cache: RefCell::new(None),
            gif_frames: RefCell::new(Vec::new()),
            gif_index: Cell::new(0),
            gif_next_ms: Cell::new(0),
            last_frame_tick_ms: Cell::new(0),
        });

        this.toggle.show_all();
        this.build_panel();
        this.bind();
        this.sync_controls();
        this.apply();
        this.panel.hide();

        // 每 30 秒复查 Steam 创意工坊目录（与原版一致）
        {
            let w = this.clone();
            glib::timeout_add_seconds_local(30, move || {
                w.refresh_library(false);
                glib::ControlFlow::Continue
            });
        }
        // 视频帧 / GIF 动画驱动（约 80ms 一次，确保不阻塞 GTK 主循环）
        {
            let w = this.clone();
            glib::timeout_add_local(Duration::from_millis(80), move || {
                w.tick_media();
                glib::ControlFlow::Continue
            });
        }
        // 窗口尺寸变化：重新合成当前壁纸
        {
            let w = this.clone();
            this.ui.window.connect_size_allocate(move |_, alloc| {
                if alloc.width() > 10 && alloc.height() > 10 {
                    w.last_w.set(alloc.width());
                    w.last_h.set(alloc.height());
                    w.on_resize();
                }
            });
        }
        // 窗口失焦暂停视频，恢复焦点后重新开始（GIF 不暂停）
        {
            let w = this.clone();
            this.ui.window.connect_notify_local(Some("is-active"), move |_, _| {
                w.on_focus_change();
            });
        }
        this
    }

    fn build_panel(self: &Rc<Self>) {
        let inner = self.panel.clone();

        // header
        let header = GBox::new(Orientation::Horizontal, 8);
        header.set_margin_bottom(6);
        let title = crate::ui::label("Wallpaper · 豆包主题", "wp-title");
        title.set_hexpand(true);
        title.set_halign(Align::Start);
        header.add(&title);
        let btn_pick = Button::new();
        btn_pick.set_relief(gtk::ReliefStyle::None);
        btn_pick.set_focus_on_click(false);
        btn_pick.style_context().add_class("wp-btn");
        btn_pick.add(&crate::ui::label("＋ 本地文件", ""));
        {
            let w = self.clone();
            btn_pick.connect_clicked(move |_| w.choose_local());
        }
        header.add(&btn_pick);
        inner.add(&header);

        // tabs
        let tabs_row = GBox::new(Orientation::Horizontal, 6);
        tabs_row.set_margin_top(4);
        tabs_row.set_margin_bottom(2);
        for name in ["全部", "视频", "图片", "网页", "场景"] {
            let b = Button::new();
            b.set_relief(gtk::ReliefStyle::None);
            b.set_focus_on_click(false);
            b.style_context().add_class("wp-tab");
            b.add(&crate::ui::label(name, ""));
            {
                let w = self.clone();
                let n = name.to_string();
                b.connect_clicked(move |_| {
                    *w.filter.borrow_mut() = n.clone();
                    w.grid();
                });
            }
            tabs_row.add(&b);
            self.tabs.borrow_mut().push((b, name.to_string()));
        }
        inner.add(&tabs_row);

        // gallery
        self.gallery_scroll.add(&self.gallery.borrow().clone());
        inner.add(&self.gallery_scroll);
        self.note.style_context().add_class("wp-note");
        self.note.set_halign(Align::Fill);
        self.note.set_hexpand(true);
        self.note.set_xalign(0.0);
        self.note.set_line_wrap(true);
        self.note.set_max_width_chars(46);
        self.note.set_margin_top(2);
        self.note.set_margin_bottom(4);
        inner.add(&self.note);

        // 图片 / 视频 适配
        let fit_row = GBox::new(Orientation::Horizontal, 8);
        fit_row.set_margin_top(4);
        fit_row.set_margin_bottom(2);
        let fit_lbl = crate::ui::label("图片 / 视频", "wp-small");
        fit_row.add(&fit_lbl);
        self.fit_combo.style_context().add_class("wp-combo");
        self.fit_combo.append(Some("contain"), "完整显示 · 虚化填边");
        self.fit_combo.append(Some("main"), "完整显示 · 避开侧栏");
        self.fit_combo.append(Some("cover"), "铺满窗口 · 允许裁切");
        self.fit_combo.set_hexpand(true);
        {
            let w = self.clone();
            self.fit_combo.connect_changed(move |c| {
                if w.syncing.get() { return; }
                if let Some(id) = c.active_id() {
                    w.wp.borrow_mut().fit = id.to_string();
                    w.save();
                    w.render_current();
                }
            });
        }
        fit_row.add(&self.fit_combo);
        inner.add(&fit_row);

        // sliders
        for (key, label, max) in [("blur", "模糊", 32), ("dim", "暗化", 85), ("line", "侧栏阴影", 100), ("glass", "玻璃", 100)] {
            let row = GBox::new(Orientation::Horizontal, 8);
            row.set_margin_top(3);
            row.set_margin_bottom(3);
            let lbl = crate::ui::label(label, "wp-slider-label");
            lbl.set_size_request(64, -1);
            lbl.set_halign(Align::Start);
            row.add(&lbl);
            let scale = Scale::with_range(Orientation::Horizontal, 0.0, max as f64, 1.0);
            scale.style_context().add_class("wp-scale");
            scale.set_draw_value(false);
            scale.set_hexpand(true);
            scale.set_value(0.0);
            let out = crate::ui::label("", "wp-output");
            out.set_size_request(44, -1);
            out.set_halign(Align::End);
            row.add(&scale);
            row.add(&out);
            {
                let w = self.clone();
                let key2 = key.to_string();
                scale.connect_value_changed(move |s| {
                    if w.syncing.get() { return; }
                    let v = s.value().round() as i32;
                    {
                        let mut st = w.wp.borrow_mut();
                        match key2.as_str() {
                            "blur" => st.blur = v,
                            "dim" => st.dim = v,
                            "line" => st.line = v,
                            _ => st.glass = v,
                        }
                    }
                    w.update_slider_output();
                    w.save();
                    w.apply_style();
                    if key2 != "line" && key2 != "glass" {
                        w.render_current();
                    }
                });
            }
            inner.add(&row);
            self.sliders.borrow_mut().push((key.to_string(), scale, out));
        }

        // footer
        let foot = GBox::new(Orientation::Horizontal, 6);
        foot.set_margin_top(8);
        self.interval_combo.style_context().add_class("wp-combo");
        for (val, lbl) in [("0", "轮播关闭"), ("1", "1 分钟"), ("5", "5 分钟"), ("10", "10 分钟"), ("30", "30 分钟"), ("60", "60 分钟"), ("120", "120 分钟")] {
            self.interval_combo.append(Some(val), lbl);
        }
        {
            let w = self.clone();
            self.interval_combo.connect_changed(move |c| {
                if w.syncing.get() { return; }
                if let Some(id) = c.active_id() {
                    w.wp.borrow_mut().minutes = id.parse().unwrap_or(0);
                    w.save();
                    w.schedule();
                }
            });
        }
        foot.add(&self.interval_combo);
        for (btn, text) in [(&self.btn_order, "顺序"), (&self.btn_pause, "暂停"), (&self.btn_off, "恢复官方")] {
            btn.set_relief(gtk::ReliefStyle::None);
            btn.set_focus_on_click(false);
            btn.style_context().add_class("wp-btn");
            btn.add(&crate::ui::label(text, ""));
            foot.add(btn);
        }
        {
            let w = self.clone();
            self.btn_order.connect_clicked(move |_| {
                w.wp.borrow_mut().shuffle = !w.wp.borrow().shuffle;
                w.save();
                w.sync_controls();
            });
        }
        {
            let w = self.clone();
            self.btn_pause.connect_clicked(move |_| {
                let newp = { let mut st = w.wp.borrow_mut(); st.paused = !st.paused; st.paused };
                w.save();
                let item = w.current_item();
                if newp {
                    w.stop_video();
                    w.note.set_text(&format!("已暂停 · {}", item.title));
                } else if item.kind == "video" {
                    w.start_video_for_current();
                } else {
                    w.note.set_text(&format!("当前 · {}", item.title));
                }
                w.sync_controls();
                w.schedule();
            });
        }
        {
            let w = self.clone();
            self.btn_off.connect_clicked(move |_| {
                let en = { let mut st = w.wp.borrow_mut(); st.enabled = !st.enabled; if st.enabled { st.paused = false; } st.enabled };
                w.save();
                if !en { w.stop_video(); }
                w.sync_controls();
                w.apply();
                w.schedule();
            });
        }
        inner.add(&foot);

        let help = crate::ui::label("勾选缩略图加入轮播，按勾选顺序播放。失焦时自动暂停。", "wp-help");
        help.set_line_wrap(true);
        help.set_max_width_chars(48);
        help.set_halign(Align::Start);
        help.set_margin_top(8);
        inner.add(&help);

    }

    fn bind(self: &Rc<Self>) {
        let w = self.clone();
        self.toggle.connect_clicked(move |_| {
            let vis = w.panel.get_visible();
            if vis { w.panel.hide(); } else {
                w.grid(); w.panel.show_all(); w.panel.set_visible(true);
                w.panel.queue_resize();
                w.ui.root_overlay.queue_resize();
                w.ui.window.queue_resize();
            }
        });
        let wd = self.clone();
        self.ui.window.connect_destroy(move |_| { wd.stop_video(); });
    }

    fn save(&self) {
        let cfg = WpConfig { local: self.local.borrow().clone(), state: self.wp.borrow().clone() };
        save_config(&cfg);
    }

    fn current_item(&self) -> WpItem {
        let id = self.wp.borrow().id.clone();
        if let Some(it) = self.items.borrow().iter().find(|i| i.id == id) {
            return it.clone();
        }
        WpItem::rose()
    }

    fn all_items(&self) -> Vec<WpItem> {
        self.items.borrow().clone()
    }

    fn is_preview_only(&self, it: &WpItem) -> bool { it.is_preview_only() }

    fn update_slider_output(&self) {
        let st = self.wp.borrow().clone();
        for (key, _, out) in self.sliders.borrow().iter() {
            let (v, unit) = match key.as_str() {
                "blur" => (st.blur, " px"),
                "dim" => (st.dim, " %"),
                "line" => (st.line, " %"),
                _ => (st.glass, " %"),
            };
            out.set_text(&format!("{}{}", v, unit));
        }
    }

    fn sync_controls(&self) {
        self.syncing.set(true);
        let st = self.wp.borrow().clone();
        self.fit_combo.set_active_id(Some(st.fit.as_str()));
        self.interval_combo.set_active_id(Some(st.minutes.to_string().as_str()));
        for (key, scale, out) in self.sliders.borrow().iter() {
            let (v, unit) = match key.as_str() {
                "blur" => (st.blur, " px"),
                "dim" => (st.dim, " %"),
                "line" => (st.line, " %"),
                _ => (st.glass, " %"),
            };
            scale.set_value(v as f64);
            out.set_text(&format!("{}{}", v, unit));
        }
        self.set_btn_text(&self.btn_order, if st.shuffle { "随机" } else { "顺序" });
        self.set_btn_text(&self.btn_pause, if st.paused { "继续" } else { "暂停" });
        self.set_btn_text(&self.btn_off, if st.enabled { "恢复官方" } else { "启用主题" });
        self.syncing.set(false);
    }

    fn set_btn_text(&self, b: &Button, text: &str) {
        if let Some(child) = b.child() {
            if let Some(l) = child.downcast_ref::<Label>() {
                l.set_text(text);
            }
        }
    }

    fn choose_local(self: &Rc<Self>) {
        let dlg = FileChooserDialog::with_buttons(
            Some("请选择图片、视频或 theme.json"),
            Some(&self.ui.window),
            FileChooserAction::Open,
            &[("取消", ResponseType::Cancel), ("打开", ResponseType::Accept)],
        );
        let mut filter = FileFilter::new();
        filter.set_name(Some("Wallpaper"));
        for pat in ["*.jpg", "*.jpeg", "*.png", "*.avif", "*.webp", "*.gif", "*.mp4", "*.m4v", "*.webm", "theme.json"] {
            filter.add_pattern(pat);
        }
        dlg.add_filter(filter);
        dlg.set_modal(true);
        let resp = dlg.run();
        let file = if resp == ResponseType::Accept {
            dlg.filename().map(|p| p.to_string_lossy().to_string())
        } else { None };
        unsafe { dlg.destroy(); }
        let Some(file) = file else { return };
        let id = {
            if let Some(item) = local_item(&file) {
                let id = item.id.clone();
                {
                    let mut local = self.local.borrow_mut();
                    if !local.contains(&file) { local.push(file.clone()); }
                }
                self.items.borrow_mut().push(item);
                // 去重
                let mut seen = HashSet::new();
                self.items.borrow_mut().retain(|i| seen.insert(i.id.clone()));
                id
            } else {
                self.note.set_text("不支持此文件或主题包");
                return;
            }
        };
        {
            let mut st = self.wp.borrow_mut();
            st.id = id;
            st.enabled = true;
            st.paused = false;
        }
        self.save();
        self.sync_controls();
        self.apply();
        self.schedule();
        if self.panel.get_visible() { self.grid(); }
    }

    fn refresh_library(self: &Rc<Self>, _force: bool) {
        let fresh = scan_items(&self.local.borrow());
        let old_ids: Vec<String> = self.items.borrow().iter().map(|i| i.id.clone()).collect();
        let new_ids: Vec<String> = fresh.iter().map(|i| i.id.clone()).collect();
        if old_ids != new_ids {
            self.thumbs.borrow_mut().clear();
            *self.items.borrow_mut() = fresh;
            if self.panel.get_visible() { self.grid(); }
            // 若当前壁纸被移除，则回退到内置背景
            let id = self.wp.borrow().id.clone();
            if !self.items.borrow().iter().any(|i| i.id == id) {
                self.wp.borrow_mut().id = "rose".into();
                self.save();
                self.apply();
            }
        }
    }

    fn item_type_name(&self, it: &WpItem) -> &'static str {
        match it.kind.as_str() {
            "video" => "视频", "image" => "图片", "web" => "网页", "scene" => "场景", _ => "内置",
        }
    }

    fn thumb_for(&self, it: &WpItem) -> Option<Pixbuf> {
        if let Some(p) = self.thumbs.borrow().get(&it.id) {
            return p.clone();
        }
        let pb = if it.kind == "default" {
            let img = rose_gradient(164, 92, 0);
            pixbuf_from_rgba(&img)
        } else if let Some(prev) = &it.preview {
            load_image_any(prev).and_then(|img| {
                let cover = resize_cover(&img, 164, 92, 0.5, 0.5);
                pixbuf_from_rgba(&cover)
            })
        } else {
            None
        };
        self.thumbs.borrow_mut().insert(it.id.clone(), pb.clone());
        pb
    }

    fn grid(self: &Rc<Self>) {
        let panel_was_visible = self.panel.get_visible();
        if panel_was_visible { self.panel.hide(); }
        // 重建整个 Grid（清理旧列宽缓存），避免过滤切换后新子项保持 1x1 未分配
        let old = self.gallery.borrow().clone();
        if let Some(p) = old.parent() {
            if let Ok(sw) = p.downcast::<ScrolledWindow>() {
                sw.remove(&old);
            } else {
                self.gallery_scroll.remove(&old);
            }
        }
        let grid = Grid::new();
        grid.set_column_spacing(9);
        grid.set_row_spacing(9);
        grid.set_margin_top(8);
        grid.set_margin_bottom(8);
        grid.set_hexpand(true);
        self.tile_buttons.borrow_mut().clear();
        let filter = self.filter.borrow().clone();
        for (b, name) in self.tabs.borrow().iter() {
            if *name == filter { b.style_context().add_class("on"); } else { b.style_context().remove_class("on"); }
        }
        let mut entries: Vec<WpItem> = self.all_items().into_iter().filter(|it| {
            filter == "全部" || self.item_type_name(it) == filter
        }).collect();
        entries.sort_by_key(|it| if it.is_preview_only() { 1 } else { 0 });
        let st = self.wp.borrow().clone();
        for (idx, item) in entries.into_iter().enumerate() {
            let overlay = Overlay::new();
            let btn = Button::new();
            btn.set_relief(gtk::ReliefStyle::None);
            btn.set_focus_on_click(false);
            btn.style_context().add_class("wp-tile");
            if st.id == item.id { btn.style_context().add_class("on"); }
            let col = GBox::new(Orientation::Vertical, 3);
            let thumb_wrap = EventBox::new();
            thumb_wrap.style_context().add_class("wp-thumb");
            thumb_wrap.set_size_request(164, 92);
            if let Some(pb) = self.thumb_for(&item) {
                let img = Image::from_pixbuf(Some(&pb));
                img.set_halign(Align::Center);
                img.set_valign(Align::Center);
                thumb_wrap.add(&img);
            } else {
                let ph = match item.kind.as_str() {
                    "video" => "▶ 视频",
                    "web" => "网页预览",
                    "scene" => "场景预览",
                    _ => "无预览",
                };
                let l = crate::ui::label(ph, "wp-thumb-ph");
                l.set_halign(Align::Center);
                l.set_valign(Align::Center);
                thumb_wrap.add(&l);
            }
            let preview_only = item.is_preview_only();
            let label_text = format!("{} · {}", if preview_only { "仅预览" } else { self.item_type_name(&item) }, item.title);
            let lbl = crate::ui::label(&label_text, "wp-tile-label");
            lbl.set_ellipsize(gtk::pango::EllipsizeMode::End);
            lbl.set_max_width_chars(20);
            lbl.set_halign(Align::Start);
            col.add(&thumb_wrap);
            col.add(&lbl);
            btn.add(&col);
            let tip = if preview_only {
                "此类型在 Linux 原生版仅展示预览（不内嵌网页，纯 Rust 原生界面）".to_string()
            } else { item.title.clone() };
            btn.set_tooltip_text(Some(&tip));
            if preview_only {
                btn.set_sensitive(false);
            } else {
                let w = self.clone();
                let id = item.id.clone();
                btn.connect_clicked(move |_| {
                    {
                        let mut s = w.wp.borrow_mut();
                        s.id = id.clone();
                        s.enabled = true;
                        s.paused = false;
                    }
                    w.save();
                    w.sync_controls();
                    w.apply();
                    w.schedule();
                    w.update_tile_selection();
                });
            }
            self.tile_buttons.borrow_mut().insert(item.id.clone(), btn.clone());
            overlay.add(&btn);
            let check = CheckButton::new();
            check.style_context().add_class("wp-check");
            check.set_halign(Align::End);
            check.set_valign(Align::Start);
            check.set_margin_top(6);
            check.set_margin_end(6);
            check.set_tooltip_text(Some("加入轮播"));
            check.set_active(st.queue.contains(&item.id));
            if !preview_only {
                let w = self.clone();
                let id = item.id.clone();
                check.connect_toggled(move |c| {
                    if w.syncing.get() { return; }
                    let active = c.is_active();
                    {
                        let mut s = w.wp.borrow_mut();
                        s.queue.retain(|x| x != &id);
                        if active { s.queue.push(id.clone()); }
                    }
                    w.save();
                    w.schedule();
                });
            } else {
                check.set_sensitive(false);
            }
            overlay.add_overlay(&check);
            grid.attach(&overlay, (idx % 2) as i32, (idx / 2) as i32, 1, 1);
        }
        grid.show_all();
        self.gallery_scroll.add(&grid);
        *self.gallery.borrow_mut() = grid.clone();
        self.gallery_scroll.show_all();
        if panel_was_visible {
            self.panel.show_all();
            self.panel.set_visible(true);
            self.panel.queue_resize();
            self.ui.root_overlay.queue_resize();
            self.ui.window.queue_resize();
        }
    }

    fn update_tile_selection(&self) {
        let cur = self.wp.borrow().id.clone();
        for (id, b) in self.tile_buttons.borrow().iter() {
            if *id == cur { b.style_context().add_class("on"); } else { b.style_context().remove_class("on"); }
        }
    }

    fn is_video_item(&self, it: &WpItem) -> bool { it.kind == "video" }

    fn selected_sidebar_w(&self) -> i32 {
        if self.ui.sidebar.get_visible() {
            let w = self.ui.sidebar.allocation().width();
            if w > 20 { w } else { 248 }
        } else { 0 }
    }

    pub fn apply_theme(&self) {
        self.apply_style();
        if self.wp.borrow().enabled { self.render_current(); }
    }

    // ---------------- 样式与背景合成 ----------------

    fn apply_style(&self) {
        let st = self.wp.borrow().clone();
        let dark = self.ui.window.style_context().has_class("dark");
        self.dark.set(dark);
        let ctx = self.ui.window.style_context();
        if st.enabled { ctx.add_class("wp-on"); } else { ctx.remove_class("wp-on"); }
        self.ui.wp_bg.set_visible(st.enabled);
        self.ui.wp_tint.set_visible(st.enabled);
        if !st.enabled {
            let _ = self.css_provider.load_from_data(b"");
            return;
        }
        let alpha = (st.glass as f32 / 150.0).clamp(0.0, 1.0);
        let (tr, tg, tb) = if dark { (24, 24, 28) } else { (255, 253, 250) };
        let (sr, sg, sb) = if dark { (18, 21, 29) } else { (226, 230, 238) };
        let sa = (0.36 + st.glass as f32 * 0.0058).clamp(0.0, 1.0);
        let sh = (st.line as f32 / 400.0).clamp(0.0, 1.0);
        let composer_bg = if dark { "rgba(23,28,38,0.80)" } else { "rgba(255,253,250,0.82)" };
        let card_bg = if dark { "rgba(21,26,35,0.62)" } else { "rgba(255,255,255,0.70)" };
        let bench_bg = if dark { "rgba(17,21,29,0.65)" } else { "rgba(250,251,252,0.65)" };
        let title_bg = if dark { "rgba(21,26,35,0.94)" } else { "rgba(247,248,251,0.62)" };
        let item = self.current_item();
        let acc_raw = item.theme.as_ref().map(|t| t.accent.trim().to_string()).unwrap_or_default();
        let accent_ok = acc_raw.len() == 7 && acc_raw.starts_with('#') && acc_raw[1..].chars().all(|c| c.is_ascii_hexdigit());
        let accent = if accent_ok { acc_raw } else { "#a13949".to_string() };
        let css = format!(
            "window.wp-on .root {{ background-color: transparent; }}\n\
             window.wp-on .titlebar {{ background-color: {title_bg}; background-image: none; border-bottom-color: transparent; }}\n\
             window.wp-on .main {{ background-color: transparent; }}\n\
             window.wp-on .welcome-box, window.wp-on .thread-box, window.wp-on .content-stack, window.wp-on scrolledwindow, window.wp-on viewport {{ background-color: transparent; }}\n\
             window.wp-on .sidebar {{ background-color: rgba({sr},{sg},{sb},{sa:.3}); border-right: none; border-radius: 20px; box-shadow: 4px 0 24px rgba(8,11,19,{sh:.3}); }}\n\
             window.wp-on .sb-bottom {{ border-top-color: rgba(128,128,138,0.18); }}\n\
             window.wp-on .sb-search entry {{ background-color: rgba(255,255,255,0.72); }}\n\
             window.wp-on.dark .sb-search entry {{ background-color: rgba(27,33,48,0.72); }}\n\
             window.wp-on .composer {{ background-color: {composer_bg}; border-color: rgba(255,255,255,0.38); }}\n\
             window.wp-on .task-card, window.wp-on .artifact-card, window.wp-on .bench-progress, window.wp-on .chat-guide, window.wp-on .sug-card, window.wp-on .set-card {{ background-color: {card_bg}; }}\n\
             window.wp-on .bench {{ background-color: {bench_bg}; }}\n\
             window.wp-on .menu-btn {{ background-color: transparent; }}\n\
             window.wp-on .menu-btn.active, window.wp-on .menu-btn:hover {{ background-color: rgba(180,160,165,0.22); }}\n\
             window.wp-on .wp-tint {{ background-color: rgba({tr},{tg},{tb},{alpha:.3}); }}\n\
             .wp-toggle {{ background-color: {accent}; }}\n\
             .wp-toggle:hover {{ background-color: {accent}; }}\n\
             .wp-tab.on, .wp-tile.on, .wp-btn:hover {{ color: {accent}; }}\n\
             .wp-tab.on label, .wp-tile.on label, .wp-btn:hover label {{ color: {accent}; }}\n\
             .wp-scale highlight, .wp-scale slider {{ background-color: {accent}; }}\n\
             .wp-check check:checked {{ background-color: {accent}; border-color: {accent}; }}\n\
             .wp-note, .wp-note label {{ color: {accent}; }}\n\
             .wp-tab.on, .wp-tile.on, .wp-btn:hover {{ background-color: #f5dce0; }}\n"
        );
        if let Err(e) = self.css_provider.load_from_data(css.as_bytes()) {
            eprintln!("壁纸样式警告：{}", e.message());
        }
    }

    fn apply(&self) {
        self.apply_style();
        self.stop_video();
        *self.gif_frames.borrow_mut() = Vec::new();
        self.gif_index.set(0);
        self.gif_next_ms.set(0);
        *self.current_src.borrow_mut() = None;
        self.fill_cache.borrow_mut().take();
        self.current_is_video.set(false);

        let st = self.wp.borrow().clone();
        let item = self.current_item();
        if !st.enabled {
            self.note.set_text("已恢复官方背景");
            self.ui.wp_bg.set_from_pixbuf(None);
            self.sync_controls();
            return;
        }
        if item.kind == "scene" || item.kind == "web" {
            self.wp.borrow_mut().id = "rose".into();
            self.save();
            self.apply();
            return;
        }
        self.note.set_text(&format!("正在载入 · {}", item.title));
        let w = self.last_w.get().max(1) as u32;
        let h = self.last_h.get().max(1) as u32;
        match item.kind.as_str() {
            "default" => {
                let img = rose_gradient(w, h, st.dim);
                self.show_image(&img);
                self.note.set_text(&format!("当前 · {}", item.title));
            }
            "image" => {
                if ext_of(&item.file) == "gif" {
                    if let Some(anim) = load_gif(&item.file) {
                        let frames = anim.frames;
                        let first = frames[0].1.clone();
                        *self.gif_frames.borrow_mut() = frames;
                        self.gif_index.set(0);
                        self.gif_next_ms.set(crate::model::now_ms() + self.gif_frames.borrow()[0].0 as i64);
                        self.render_frame(&first, false);
                        self.note.set_text(&format!("当前 · {}", item.title));
                    } else {
                        self.media_failed();
                    }
                } else if let Some(img) = load_image_any(&item.file) {
                    self.render_frame(&img, false);
                    self.note.set_text(&format!("当前 · {}", item.title));
                } else {
                    self.media_failed();
                }
            }
            "video" => {
                if self.wp.borrow().paused { self.note.set_text(&format!("已暂停 · {}", item.title)); }
                else if self.ui.window.is_active() {
                    self.start_video_for_current();
                } else {
                    self.note.set_text(&format!("已暂停（窗口失焦）· {}", item.title));
                }
            }
            _ => { self.media_failed(); }
        }
        self.update_tile_selection();
    }

    fn media_failed(&self) {
        {
            let mut st = self.wp.borrow_mut();
            st.id = "rose".into();
        }
        self.save();
        self.note.set_text("媒体加载失败，已回退到内置背景");
        let st = self.wp.borrow().clone();
        let w = self.last_w.get().max(1) as u32;
        let h = self.last_h.get().max(1) as u32;
        let img = rose_gradient(w, h, st.dim);
        self.show_image(&img);
        self.stop_video();
        self.current_is_video.set(false);
        self.update_tile_selection();
    }

    fn show_image(&self, img: &RgbaImage) {
        if let Some(pb) = pixbuf_from_rgba(img) {
            self.ui.wp_bg.set_from_pixbuf(Some(&pb));
        }
    }

    /// 合成一帧并显示。is_video=true 时复用已缓存的虚化填边（首帧生成）。
    fn render_frame(&self, src: &RgbaImage, is_video: bool) {
        let st = self.wp.borrow().clone();
        if !st.enabled { return; }
        let w = self.last_w.get().max(1) as u32;
        let h = self.last_h.get().max(1) as u32;
        let sidebar_w = self.selected_sidebar_w();
        let item = self.current_item();
        let (fx, fy) = item.theme.as_ref().map(|t| (t.x, t.y)).unwrap_or((0.5, 0.5));
        let out = if st.fit == "cover" {
            compose_with_fill(src, src, &st, fx, fy, w, h, sidebar_w)
        } else {
            let mut fill_opt = self.fill_cache.borrow().clone();
            let is_gif = item.kind == "image" && ext_of(&item.file) == "gif";
            let reuse_fill = is_video || is_gif;
            let need_new = fill_opt.is_none() || (!reuse_fill);
            let fill = if need_new {
                let f = make_fill(src, w, h, st.dim);
                *self.fill_cache.borrow_mut() = Some(f.clone());
                f
            } else { fill_opt.take().unwrap() };
            compose_with_fill(src, &fill, &st, fx, fy, w, h, sidebar_w)
        };
        *self.current_src.borrow_mut() = Some(src.clone());
        self.current_is_video.set(is_video);
        self.show_image(&out);
    }

    fn current_src_clone(&self) -> Option<RgbaImage> {
        self.current_src.borrow().clone()
    }

    fn render_current(&self) {
        if !self.wp.borrow().enabled { return; }
        let item = self.current_item();
        if item.kind == "default" {
            let st = self.wp.borrow().clone();
            let img = rose_gradient(self.last_w.get().max(1) as u32, self.last_h.get().max(1) as u32, st.dim);
            self.show_image(&img);
            return;
        }
        if item.kind == "video" {
            self.fill_cache.borrow_mut().take();
            if let Some(src) = self.current_src_clone() {
                self.render_frame(&src, true);
            }
            return;
        }
        if let Some(src) = self.current_src_clone() {
            self.render_frame(&src, false);
        }
    }

    fn on_resize(&self) {
        if !self.wp.borrow().enabled { return; }
        let item = self.current_item();
        if item.kind == "video" {
            self.fill_cache.borrow_mut().take();
            if let Some(src) = self.current_src_clone() { self.render_frame(&src, true); }
            return;
        }
        self.render_current();
    }

    fn on_focus_change(&self) {
        let st = self.wp.borrow().clone();
        let item = self.current_item();
        if item.kind != "video" || !st.enabled { return; }
        if self.ui.window.is_active() {
            if !st.paused && self.video_pid.get() == 0 {
                self.start_video_for_current();
            } else if st.paused {
                self.note.set_text(&format!("已暂停 · {}", item.title));
            }
        } else {
            self.stop_video();
            self.note.set_text(&format!("已暂停（窗口失焦）· {}", item.title));
        }
    }

    // ---------------- 视频 ----------------

    fn stop_video(&self) {
        self.video_gen.store(self.video_gen.load(Ordering::SeqCst) + 1, Ordering::SeqCst);
        let pid = self.video_pid.get();
        if pid > 0 {
            unsafe { libc::kill(pid, libc::SIGKILL); }
            self.video_pid.set(0);
        }
        if let Ok(mut m) = self.video_msg.lock() { *m = None; }
    }

    fn start_video_for_current(&self) {
        let item = self.current_item();
        if item.kind != "video" { return; }
        self.stop_video();
        let gen = self.video_gen.load(Ordering::SeqCst) + 1;
        self.video_gen.store(gen, Ordering::SeqCst);
        let Some((sw, sh)) = ffprobe_dims(&item.file) else {
            self.media_failed();
            return;
        };
        let scale = (640.0 / sw.max(sh) as f64).min(1.0);
        let mut fw = ((sw as f64 * scale).round() as u32).max(2);
        let mut fh = ((sh as f64 * scale).round() as u32).max(2);
        fw -= fw % 2; fh -= fh % 2;
        let vf = format!("fps=12,scale={}:{}", fw, fh);
        let path = item.file.clone();
        let mut child = match Command::new("ffmpeg")
            .args(["-v", "error", "-nostdin", "-re", "-stream_loop", "-1", "-i"])
            .arg(&path)
            .args(["-an", "-vf", &vf, "-f", "rawvideo", "-pix_fmt", "rgba", "-"])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
        {
            Ok(c) => c,
            Err(e) => {
                if let Ok(mut m) = self.video_msg.lock() { *m = Some(VideoMsg::Error(gen, format!("无法启动 ffmpeg：{}", e))); }
                return;
            }
        };
        let pid = child.id() as i32;
        self.video_pid.set(pid);
        self.note.set_text(&format!("正在载入 · {}", item.title));
        let out = child.stdout.take();
        let msg = self.video_msg.clone();
        let gen_cell = self.video_gen.clone();
        std::thread::spawn(move || {
            let mut stdout = match out { Some(s) => s, None => return };
            let frame_bytes = (fw as usize) * (fh as usize) * 4;
            let mut buf = vec![0u8; frame_bytes];
            loop {
                if gen_cell.load(Ordering::SeqCst) != gen { break; }
                if stdout.read_exact(&mut buf).is_err() { break; }
                if gen_cell.load(Ordering::SeqCst) != gen { break; }
                if let Some(img) = RgbaImage::from_raw(fw, fh, buf.clone()) {
                    if let Ok(mut m) = msg.lock() { *m = Some(VideoMsg::Frame(gen, img)); }
                }
            }
            let _ = child.kill();
            let _ = child.wait();
            if gen_cell.load(Ordering::SeqCst) == gen {
                if let Ok(mut m) = msg.lock() {
                    if m.is_none() { *m = Some(VideoMsg::Error(gen, "视频解码结束或无画面".into())); }
                }
            }
        });
    }

    // ---------------- 定时 tick ----------------
    fn tick_media(&self) {
        if !self.wp.borrow().enabled { return; }
        let item = self.current_item();
        // 视频帧
        if item.kind == "video" {
            let st = self.wp.borrow().clone();
            if !st.paused && self.ui.window.is_active() {
                let msg = self.video_msg.lock().ok().and_then(|mut m| m.take());
                match msg {
                    Some(VideoMsg::Frame(g, img)) if g == self.video_gen.load(Ordering::SeqCst) => {
                        self.render_frame(&img, true);
                        self.note.set_text(&format!("当前 · {}", item.title));
                    }
                    Some(VideoMsg::Error(g, e)) if g == self.video_gen.load(Ordering::SeqCst) => {
                        eprintln!("壁纸视频错误：{}", e);
                        self.stop_video();
                        self.media_failed();
                    }
                    Some(other) => { if let Ok(mut m) = self.video_msg.lock() { *m = Some(other); } }
                    None => {}
                }
            }
        }
        // GIF 动画（暂停时也继续播放，与原版一致）
        if item.kind == "image" && ext_of(&item.file) == "gif" {
            let frames = self.gif_frames.borrow();
            if frames.len() > 1 {
                let now = crate::model::now_ms();
                if now >= self.gif_next_ms.get() {
                    let next = (self.gif_index.get() + 1) % frames.len();
                    self.gif_index.set(next);
                    let delay = frames[next].0 as i64;
                    self.gif_next_ms.set(now + delay.max(20));
                    let img = frames[next].1.clone();
                    drop(frames);
                    self.render_frame(&img, false);
                }
            }
        }
        let _ = self.last_frame_tick_ms.get();
    }

    // ---------------- 轮播 ----------------
    fn schedule(self: &Rc<Self>) {
        let seq = self.rotation_seq.get() + 1;
        self.rotation_seq.set(seq);
        let st = self.wp.borrow().clone();
        if st.minutes <= 0 || !st.enabled || st.paused { return; }
        let secs = (st.minutes as u32) * 60;
        let w = self.clone();
        glib::timeout_add_seconds_local(secs, move || {
            if w.rotation_seq.get() != seq { return glib::ControlFlow::Break; }
            w.rotate_tick();
            glib::ControlFlow::Break
        });
    }

    fn rotate_tick(self: &Rc<Self>) {
        let st = self.wp.borrow().clone();
        if !st.enabled || st.paused || st.minutes <= 0 { return; }
        if !self.ui.window.is_active() { self.schedule(); return; }
        let items = self.all_items();
        let valid: Vec<String> = st.queue.iter().filter(|id| {
            items.iter().any(|i| &i.id == *id && !i.is_preview_only())
        }).cloned().collect();
        if valid.is_empty() { self.schedule(); return; }
        let rest: Vec<String> = valid.iter().filter(|id| **id != st.id).cloned().collect();
        let next = if st.shuffle && !rest.is_empty() {
            let idx = (crate::model::now_ms().unsigned_abs() as usize) % rest.len();
            rest[idx].clone()
        } else {
            let pos = valid.iter().position(|id| *id == st.id).unwrap_or(usize::MAX.saturating_sub(0));
            if pos == usize::MAX { valid[0].clone() } else { valid[(pos + 1) % valid.len()].clone() }
        };
        {
            let mut s = self.wp.borrow_mut();
            s.id = next;
            s.enabled = true;
        }
        self.save();
        self.apply();
        self.schedule();
    }
}

// ----------------------------------------------------------------------------
// CLI 自检：doubao-desktop --list-wallpapers
// ----------------------------------------------------------------------------

pub fn cli_list() {
    let cfg = load_config();
    let items = scan_items(&cfg.local);
    println!("豆包桌面壁纸：共发现 {} 个项目（Steam 库 {} 个）", items.len(), steam_library_roots().len());
    for it in items {
        println!("{}\t{}\t{}\t{}", it.kind, it.id, it.title, it.file.display());
    }
    let p = config_file();
    println!("配置：{}（{}）", p.display(), if p.exists() { "已存在" } else { "默认" });
}
