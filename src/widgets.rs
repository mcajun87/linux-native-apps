//! 自绘原生控件：封面卡片、矢量图标按钮、进度条、圆角裁切与图片缓存。
use gtk::prelude::*;
use gtk::cairo::{self, Context, Format, ImageSurface, Operator};
use gtk::{DrawingArea, EventBox};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;
use crate::app::App;
use crate::icons;
use crate::net::{self, CardAction, CardItem, CardStyle};
use crate::theme::{pal, Mode};

pub fn rounded_path(cr: &Context, x: f64, y: f64, w: f64, h: f64, r: f64) {
    let r = r.min(w / 2.0).min(h / 2.0);
    cr.new_sub_path();
    cr.arc(x + w - r, y + r, r, -std::f64::consts::FRAC_PI_2, 0.0);
    cr.arc(x + w - r, y + h - r, r, 0.0, std::f64::consts::FRAC_PI_2);
    cr.arc(x + r, y + h - r, r, std::f64::consts::FRAC_PI_2, std::f64::consts::PI);
    cr.arc(x + r, y + r, r, std::f64::consts::PI, 1.5 * std::f64::consts::PI);
    cr.close_path();
}

pub fn hsv_rgb(h: f64, s: f64, v: f64) -> (f64, f64, f64) {
    let h = ((h % 360.0) + 360.0) % 360.0 / 60.0;
    let c = v * s; let x = c * (1.0 - ((h % 2.0) - 1.0).abs()); let m = v - c;
    let (r, g, b) = match h as i32 { 0 => (c, x, 0.0), 1 => (x, c, 0.0), 2 => (0.0, c, x), 3 => (0.0, x, c), 4 => (x, 0.0, c), _ => (c, 0.0, x) };
    (r + m, g + m, b + m)
}

pub fn tint_rgb(tint: u32, shift: f64) -> (f64, f64, f64) {
    let h = (((tint >> 16) & 255) as f64 / 255.0) * 360.0 + shift;
    hsv_rgb(h, 0.62, 0.78)
}

pub fn tint_for(title: &str, salt: u32) -> u32 {
    let mut h: u32 = 2166136261u32.wrapping_add(salt.wrapping_mul(2654435761));
    for b in title.bytes() { h ^= b as u32; h = h.wrapping_mul(16777619); }
    let hue = h % 360;
    // 用 HSV→RGB 再编码回 u32 供现有 tint 逻辑使用
    let (r, g, b) = hsv_rgb(hue as f64, 0.7, 0.8);
    (((r * 255.0) as u32) << 16) | (((g * 255.0) as u32) << 8) | ((b * 255.0) as u32)
}

pub fn ellipsize(s: &str, max_chars: usize) -> String {
    let n = s.chars().count();
    if n <= max_chars { s.to_string() } else { let mut out: String = s.chars().take(max_chars.saturating_sub(1)).collect(); out.push('…'); out }
}

pub fn fit_chars(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars { s.to_string() } else { ellipsize(s, max_chars) }
}

/// 用 cairo toy 字体绘制单行文本
pub fn text(cr: &Context, s: &str, x: f64, y: f64, size: f64, bold: bool, color: (f64, f64, f64, f64), center: bool) -> f64 {
    cr.save();
    cr.select_font_face("Noto Sans CJK SC", cairo::FontSlant::Normal, if bold { cairo::FontWeight::Bold } else { cairo::FontWeight::Normal });
    cr.set_font_size(size);
    let ext = cr.text_extents(s).map(|e| e.width()).unwrap_or(0.0);
    let px = if center { x - ext / 2.0 } else { x };
    cr.set_source_rgba(color.0, color.1, color.2, color.3);
    cr.move_to(px, y);
    let _ = cr.show_text(s);
    cr.restore();
    ext
}

pub fn text_wrapped(cr: &Context, s: &str, x: f64, y: f64, max_w: f64, size: f64, bold: bool, color: (f64, f64, f64, f64), line_h: f64, max_lines: usize, center: bool) -> f64 {
    cr.save();
    cr.select_font_face("Noto Sans CJK SC", cairo::FontSlant::Normal, if bold { cairo::FontWeight::Bold } else { cairo::FontWeight::Normal });
    cr.set_font_size(size);
    cr.set_source_rgba(color.0, color.1, color.2, color.3);
    let mut lines: Vec<String> = Vec::new();
    let mut cur = String::new();
    for ch in s.chars() {
        if ch == '\n' { lines.push(cur.clone()); cur.clear(); continue; }
        let mut test = cur.clone(); test.push(ch);
        let w = cr.text_extents(&test).map(|e| e.width()).unwrap_or(0.0);
        if w > max_w && !cur.is_empty() { lines.push(cur.clone()); cur = ch.to_string(); } else { cur = test; }
    }
    if !cur.is_empty() { lines.push(cur); }
    if lines.len() > max_lines {
        lines.truncate(max_lines);
        if let Some(last) = lines.last_mut() { *last = ellipsize(last, last.chars().count().saturating_sub(1).max(1)); if !last.ends_with('…') { last.push('…'); } }
    }
    let mut yy = y;
    for l in lines {
        let w = cr.text_extents(&l).map(|e| e.width()).unwrap_or(0.0);
        cr.move_to(if center { x + (max_w - w) / 2.0 } else { x }, yy);
        let _ = cr.show_text(&l);
        yy += line_h;
    }
    cr.restore();
    yy
}

/// 在指定区域绘制网络封面（截断填充 + 圆角）；每次调用都会从解码缓存取得数据。
pub fn draw_network_cover(cr: &Context, x: f64, y: f64, w: f64, h: f64, r: f64, url: &str, title: &str, tint: u32, dark: bool, fallback_text: &str) {
    cr.save();
    rounded_path(cr, x, y, w, h, r); cr.clip();
    let mut drawn = false;
    if !url.trim().is_empty() {
        if let Some(img) = net::get_image(url) {
            if let Ok(surf) = ImageSurface::create_for_data(img.bgrx.clone(), Format::Rgb24, img.w, img.h, img.w * 4) {
                let (iw, ih) = (img.w as f64, img.h as f64);
                let scale = (w / iw).max(h / ih);
                let dw = iw * scale; let dh = ih * scale;
                cr.translate(x + (w - dw) / 2.0, y + (h - dh) / 2.0);
                cr.scale(scale, scale);
                cr.set_source_surface(&surf, 0.0, 0.0).ok();
                let _ = cr.source().set_filter(cairo::Filter::Good);
                let _ = cr.paint();
                drawn = true;
            }
        }
    }
    if !drawn {
        draw_gradient_cover(cr, 0.0, 0.0, w, h, title, tint, dark, fallback_text);
    }
    cr.restore();
}

pub fn draw_gradient_cover(cr: &Context, x: f64, y: f64, w: f64, h: f64, title: &str, tint: u32, dark: bool, label: &str) {
    let (r1, g1, b1) = tint_rgb(tint, 0.0);
    let (r2, g2, b2) = tint_rgb(tint, 36.0);
    let (r3, g3, b3) = tint_rgb(tint, -48.0);
    let grad = cairo::LinearGradient::new(x, y, x + w, y + h);
    grad.add_color_stop_rgb(0.0, r1 * 0.72, g1 * 0.72, b1 * 0.72);
    grad.add_color_stop_rgb(0.55, r2 * 0.52, g2 * 0.52, b2 * 0.52);
    grad.add_color_stop_rgb(1.0, r3 * 0.30, g3 * 0.30, b3 * 0.30);
    cr.set_source(&grad); let _ = cr.paint();
    // 装饰圆与光晕
    cr.set_source_rgba(1.0, 1.0, 1.0, 0.07);
    cr.new_sub_path(); cr.arc(x + w * 0.82, y + h * 0.18, w * 0.34, 0.0, std::f64::consts::TAU); cr.fill();
    cr.set_source_rgba(1.0, 1.0, 1.0, 0.05);
    cr.new_sub_path(); cr.arc(x + w * 0.10, y + h * 0.88, w * 0.42, 0.0, std::f64::consts::TAU); cr.fill();
    let _ = dark;
    // 顶部小标签
    if !label.is_empty() { text(cr, label, x + 14.0, y + 22.0, (w * 0.052).clamp(9.0, 12.0), false, (1.0, 1.0, 1.0, 0.58), false); }
    // 居中标题
    let size = (w * 0.135).clamp(15.0, 34.0);
    let chars_per_line = ((w - 28.0) / size).floor().max(2.0) as usize;
    let title = if title.is_empty() { "Jvideo" } else { title };
    let line_count = ((title.chars().count() + chars_per_line - 1) / chars_per_line).max(1).min(3);
    let line_h = size * 1.36;
    let start_y = y + h * 0.52 - (line_count as f64 - 1.0) * line_h * 0.5;
    let chunks: Vec<String> = title.chars().collect::<Vec<_>>().chunks(chars_per_line).take(3).map(|c| c.iter().collect()).collect();
    for (i, line) in chunks.iter().enumerate() {
        text(cr, line, x + w / 2.0, start_y + i as f64 * line_h, size, true, (1.0, 1.0, 1.0, 0.96), true);
    }
    // 底部微线
    cr.set_source_rgba(1.0, 1.0, 1.0, 0.25);
    cr.rectangle(x + w / 2.0 - 12.0, y + h - 24.0, 24.0, 1.6); cr.fill();
    if !label.is_empty() {
        text(cr, "JVIDEO", x + w / 2.0, y + h - 10.0, (w * 0.044).clamp(8.0, 11.0), true, (1.0, 1.0, 1.0, 0.42), true);
    }
}

fn draw_pill(cr: &Context, x: f64, y: f64, label: &str, bg: (f64, f64, f64, f64), fg: (f64, f64, f64, f64), size: f64, pad_x: f64, bold: bool) -> f64 {
    cr.save();
    cr.select_font_face("Noto Sans CJK SC", cairo::FontSlant::Normal, if bold { cairo::FontWeight::Bold } else { cairo::FontWeight::Normal });
    cr.set_font_size(size);
    let w = cr.text_extents(label).map(|e| e.width()).unwrap_or(0.0) + pad_x * 2.0;
    let h = size + 8.0;
    rounded_path(cr, x, y, w, h, h / 2.0);
    cr.set_source_rgba(bg.0, bg.1, bg.2, bg.3); cr.fill();
    cr.set_source_rgba(fg.0, fg.1, fg.2, fg.3);
    cr.move_to(x + pad_x, y + size + 1.0);
    let _ = cr.show_text(label);
    cr.restore();
    w
}

#[derive(Clone)]
pub struct IconButton {
    pub area: DrawingArea,
    pub st: Rc<RefCell<IconState>>,
}
pub struct IconState {
    pub icon: String, pub size: i32, pub accent: bool, pub dark: bool, pub mode: Mode, pub hover: bool, pub bg: Option<u32>, pub filled: bool,
}
impl IconButton {
    pub fn set_icon(&self, icon: &str, accent: bool) { let mut s = self.st.borrow_mut(); s.icon = icon.to_string(); s.accent = accent; drop(s); self.area.queue_draw(); }
    pub fn set_filled(&self, filled: bool) { self.st.borrow_mut().filled = filled; self.area.queue_draw(); }
    pub fn set_bg(&self, bg: Option<u32>) { self.st.borrow_mut().bg = bg; self.area.queue_draw(); }
    pub fn area(&self) -> &DrawingArea { &self.area }
}

/// 创建一个自绘图标按钮；size 为可点击区域边长，icon_sz 为图标路径边长。
pub fn icon_button(icon: &str, size: i32, icon_sz: i32, accent: bool, dark: bool, mode: Mode, bg: Option<u32>, on_click: impl Fn() + 'static) -> IconButton {
    let area = DrawingArea::new();
    area.set_size_request(size, size);
    area.set_halign(gtk::Align::Center); area.set_valign(gtk::Align::Center);
    area.add_events(gtk::gdk::EventMask::BUTTON_PRESS_MASK | gtk::gdk::EventMask::POINTER_MOTION_MASK | gtk::gdk::EventMask::LEAVE_NOTIFY_MASK);
    let st = Rc::new(RefCell::new(IconState { icon: icon.to_string(), size: icon_sz, accent, dark, mode, hover: false, bg, filled: false }));
    let st_draw = st.clone();
    area.connect_draw(move |area, cr| {
        let s = st_draw.borrow();
        let w = area.allocated_width() as f64; let h = area.allocated_height() as f64;
        let p = pal(s.dark, s.mode);
        let cx = w / 2.0; let cy = h / 2.0;
        if let Some(bg_hex) = s.bg {
            icons::set_hex(cr, bg_hex, 1.0);
            cr.new_sub_path(); cr.arc(cx, cy, (size as f64) / 2.0 - 1.0, 0.0, std::f64::consts::TAU); cr.fill();
        } else if s.hover {
            cr.set_source_rgba(p.hover.0, p.hover.1, p.hover.2, p.hover.3);
            cr.new_sub_path(); cr.arc(cx, cy, (size as f64) / 2.0 - 1.0, 0.0, std::f64::consts::TAU); cr.fill();
        }
        let col = if s.accent { icons::rgba(p.accent, 1.0) } else { p.text };
        cr.set_source_rgba(col.0, col.1, col.2, col.3);
        icons::draw(cr, &s.icon, cx, cy, s.size as f64);
        gtk::glib::Propagation::Proceed
    });
    let st_m = st.clone();
    area.connect_motion_notify_event(move |a, _| { let h = !st_m.borrow().hover; if h { st_m.borrow_mut().hover = true; a.queue_draw(); } gtk::glib::Propagation::Proceed });
    let st_l = st.clone();
    area.connect_leave_notify_event(move |a, _| { let h = st_l.borrow().hover; if h { st_l.borrow_mut().hover = false; a.queue_draw(); } gtk::glib::Propagation::Proceed });
    let on = Rc::new(on_click);
    area.connect_button_press_event(move |_, ev| {
        if ev.button() == 1 { on(); }
        gtk::glib::Propagation::Stop
    });
    IconButton { area, st }
}

/// 带输入的进度条：点击/拖动后回调 (0..1)
pub fn progress_bar(accent: Mode, initial_frac: f64, on_seek: impl Fn(f64) + 'static) -> (DrawingArea, Rc<Cell<f64>>) {
    let area = DrawingArea::new();
    area.set_size_request(-1, 22);
    area.set_hexpand(true); area.set_valign(gtk::Align::Center);
    area.add_events(gtk::gdk::EventMask::BUTTON_PRESS_MASK | gtk::gdk::EventMask::BUTTON1_MOTION_MASK | gtk::gdk::EventMask::BUTTON_RELEASE_MASK);
    let frac = Rc::new(Cell::new(initial_frac));
    let drag = Rc::new(Cell::new(false));
    let frac_d = frac.clone();
    area.connect_draw(move |area, cr| {
        let w = area.allocated_width() as f64; let h = area.allocated_height() as f64;
        let cy = h / 2.0;
        let f = frac_d.get().clamp(0.0, 1.0);
        cr.set_source_rgba(1.0, 1.0, 1.0, 0.18);
        rounded_path(cr, 0.0, cy - 2.0, w, 4.0, 2.0); cr.fill();
        let acc = accent.accent();
        icons::set_hex(cr, acc, 1.0);
        rounded_path(cr, 0.0, cy - 2.0, (w * f).max(2.0), 4.0, 2.0); cr.fill();
        cr.new_sub_path(); cr.arc((w * f).clamp(6.0, w - 6.0), cy, 5.5, 0.0, std::f64::consts::TAU); cr.fill();
        gtk::glib::Propagation::Proceed
    });
    let on = Rc::new(on_seek);
    let frac_p = frac.clone(); let drag_p = drag.clone();
    area.connect_button_press_event(move |area, ev| {
        if ev.button() == 1 {
            let w = area.allocated_width().max(1) as f64;
            { let (x, _) = ev.position(); let f = (x / w).clamp(0.0, 1.0); frac_p.set(f); area.queue_draw(); drag_p.set(true); }
        }
        gtk::glib::Propagation::Stop
    });
    let frac_m = frac.clone(); let drag_m = drag.clone();
    area.connect_motion_notify_event(move |area, ev| {
        if drag_m.get() {
            let w = area.allocated_width().max(1) as f64;
            { let (x, _) = ev.position(); let f = (x / w).clamp(0.0, 1.0); frac_m.set(f); area.queue_draw(); }
        }
        gtk::glib::Propagation::Proceed
    });
    let frac_r = frac.clone(); let drag_r = drag.clone(); let on_r = on.clone();
    area.connect_button_release_event(move |_, ev| {
        if drag_r.get() && ev.button() == 1 { drag_r.set(false); on_r(frac_r.get()); }
        gtk::glib::Propagation::Stop
    });
    (area, frac)
}

/// 用于图片绘制的局部 surface 缓存
#[derive(Clone, Default)]
pub struct SurfaceCache { pub url: String, pub seq: u64, pub surf: Option<Rc<RefCell<Option<ImageSurface>>>> }

pub fn make_surface_from_raw(img: &Arc<net::RawImage>) -> Option<ImageSurface> {
    ImageSurface::create_for_data(img.bgrx.clone(), Format::Rgb24, img.w, img.h, img.w * 4).ok()
}

pub fn draw_surface(cr: &Context, surf: &ImageSurface, x: f64, y: f64, w: f64, h: f64, r: f64, crop: bool) {
    cr.save();
    if r > 0.0 { rounded_path(cr, x, y, w, h, r); cr.clip(); }
    let (iw, ih) = (surf.width() as f64, surf.height() as f64);
    let scale = if crop { (w / iw).max(h / ih) } else { (w / iw).min(h / ih) };
    let dw = iw * scale; let dh = ih * scale;
    cr.translate(x + (w - dw) / 2.0, y + (h - dh) / 2.0);
    cr.scale(scale, scale);
    let _ = cr.set_source_surface(surf, 0.0, 0.0);
    cr.source().set_filter(cairo::Filter::Good);
    let _ = cr.paint();
    cr.restore();
}

// ============================== 封面卡片 ==============================

#[derive(Clone)]
pub struct CardOpts {
    pub w: i32, pub h: i32,
    pub show_title: bool,
    pub feature: bool,     // 抖音大卡：标题叠在封面上
    pub wechat: bool,      // 微信读书书架
    pub category: bool,    // 红果/抖音标签
}
impl CardOpts {
    pub fn new(w: i32, h: i32, show_title: bool) -> Self { CardOpts { w, h, show_title, feature: false, wechat: false, category: false } }
    pub fn feature(mut self) -> Self { self.feature = true; self.show_title = false; self }
}

/// 图片异步就绪后自动触发该绘制区重绘（不依赖全局重绘）
fn auto_redraw_when_loaded(area: &DrawingArea, url: String) {
    if url.trim().is_empty() { return; }
    let a = area.clone();
    let tries = Rc::new(std::cell::Cell::new(0u32));
    gtk::glib::timeout_add_local(std::time::Duration::from_millis(120), move || {
        if net::get_image(&url).is_some() { a.queue_draw(); return gtk::glib::ControlFlow::Break; }
        let t = tries.get() + 1; tries.set(t);
        if t > 300 || (t > 12 && net::images_pending() == 0) { return gtk::glib::ControlFlow::Break; }
        gtk::glib::ControlFlow::Continue
    });
}

pub fn cover_card(app: &Rc<App>, item: CardItem, opts: CardOpts) -> DrawingArea {
    let area = DrawingArea::new();
    area.set_size_request(opts.w, opts.h);
    area.set_halign(gtk::Align::Center);
    area.set_valign(gtk::Align::Start);
    area.add_events(gtk::gdk::EventMask::BUTTON_PRESS_MASK | gtk::gdk::EventMask::POINTER_MOTION_MASK | gtk::gdk::EventMask::LEAVE_NOTIFY_MASK);
    let hover = Rc::new(Cell::new(false));
    let cache: Rc<RefCell<Option<(String, Rc<RefCell<Option<ImageSurface>>>)>>> = Rc::new(RefCell::new(None));
    let app_d = app.clone();
    let item_d = item.clone();
    let hover_d = hover.clone();
    let cache_d = cache.clone();
    area.connect_draw(move |area, cr| {
        let w = area.allocated_width() as f64; let h = area.allocated_height() as f64;
        let (dark, mode) = { let s = app_d.state.borrow(); (s.dark, s.mode) };
        let p = pal(dark, mode);
        let is_pgc = matches!(item_d.action, CardAction::Pgc { .. });
        let is_local = matches!(item_d.action, CardAction::LocalVideo { .. });
        let is_dy = matches!(item_d.action, CardAction::DyVideo { .. });
        let is_hg = matches!(item_d.action, CardAction::HgSeries { .. });
        let is_video = is_local || is_dy || is_hg;
        let is_book = matches!(item_d.action, CardAction::Book { .. });
        let is_song = matches!(item_d.action, CardAction::Song { .. });
        let landscape = item_d.style == CardStyle::Landscape;
        let title_h = if opts.show_title { 44.0 } else { 0.0 };
        let cover_h = if landscape { h - title_h } else if is_pgc && !opts.show_title { h } else if is_video && matches!(item_d.style, CardStyle::Landscape) { h - title_h } else if is_book || opts.show_title || is_video { h - title_h } else { h };
        let cover_h = cover_h.max(60.0);
        let r = 10.0;
        // ---- 封面 ----
        cr.save();
        rounded_path(cr, 0.0, 0.0, w, cover_h, r); cr.clip();
        let mut drew_img = false;
        if !item_d.cover.is_empty() && !is_book {
            net::request_image(&item_d.cover, net::image_referer(&item_d.cover));
            let surf_cell = {
                let mut c = cache_d.borrow_mut();
                if c.as_ref().map(|(u, _)| u != &item_d.cover).unwrap_or(true) {
                    *c = Some((item_d.cover.clone(), Rc::new(RefCell::new(None))));
                }
                c.as_ref().unwrap().1.clone()
            };
            if surf_cell.borrow().is_none() {
                if let Some(img) = net::get_image(&item_d.cover) { *surf_cell.borrow_mut() = make_surface_from_raw(&img); }
            }
            let surf_opt = surf_cell.borrow().clone();
            if let Some(surf) = surf_opt {
                draw_surface(cr, &surf, 0.0, 0.0, w, cover_h, 0.0, true);
                drew_img = true;
            }
        }
        if !drew_img {
            let tint = if item_d.tint != 0 { item_d.tint } else { if mode == Mode::Weread { 0x2f7fd6 } else { tint_for(&item_d.title, mode.index() as u32 + if opts.wechat { 3 } else { 0 }) } };
            let label = if is_book { if opts.wechat { "微信读书 · 本地书架" } else { "Jvideo 本地书库" } } else if is_local { "Jvideo 本地短片" } else if is_dy { "抖音 · 原生播放" } else if is_hg { "红果短剧 · 原生播放" } else { "" };
            draw_gradient_cover(cr, 0.0, 0.0, w, cover_h, &item_d.title, tint, dark, label);
            if is_book {
                // 书名下方作者小字
                text(cr, &ellipsize(&item_d.subtitle, 10), w / 2.0, cover_h - 36.0, 12.5, false, (1.0, 1.0, 1.0, 0.62), true);
            }
        }
        // 底部/顶部渐变增强可读性
        if landscape || is_pgc || (is_video && !landscape) || opts.feature {
            let g = cairo::LinearGradient::new(0.0, cover_h * 0.55, 0.0, cover_h);
            g.add_color_stop_rgba(0.0, 0.0, 0.0, 0.0, 0.0);
            g.add_color_stop_rgba(1.0, 0.0, 0.0, 0.0, 0.78);
            cr.set_source(&g); cr.rectangle(0.0, cover_h * 0.55, w, cover_h * 0.45); cr.fill();
        }
        // ---- 封面角标 ----
        if is_pgc && !item_d.badge.is_empty() {
            cr.select_font_face("Noto Sans CJK SC", cairo::FontSlant::Normal, cairo::FontWeight::Bold);
            cr.set_font_size(10.5);
            let tw = cr.text_extents(&item_d.badge).map(|e| e.width()).unwrap_or(0.0) + 14.0;
            let bx = w - tw - 8.0; let by = 8.0;
            rounded_path(cr, bx, by, tw, 20.0, 6.0);
            cr.set_source_rgba(0.984, 0.447, 0.6, 0.92); cr.fill();
            text(cr, &item_d.badge, bx + tw / 2.0, by + 14.5, 10.5, true, (1.0, 1.0, 1.0, 1.0), true);
        }
        if is_book {
            // 右下角 ★ 评分
            if !item_d.score.is_empty() {
                let label = format!("★ {}", item_d.score);
                cr.select_font_face("Noto Sans CJK SC", cairo::FontSlant::Normal, cairo::FontWeight::Bold);
                cr.set_font_size(12.5);
                let tw = cr.text_extents(&label).map(|e| e.width()).unwrap_or(0.0);
                cr.set_source_rgba(0.0, 0.0, 0.0, 0.35);
                rounded_path(cr, w - tw - 22.0, cover_h - 27.0, tw + 14.0, 20.0, 9.0); cr.fill();
                text(cr, &label, w - 15.0 - tw, cover_h - 12.5, 12.5, true, (1.0, 0.88, 0.6, 0.98), false);
            }
        } else if landscape {
            // 左下角播放量 / 本地标识，右下角时长；抖音大卡（feature）改为作者 + 文案叠层
            let dy_feature = opts.feature && is_dy;
            if !dy_feature {
                let left_txt = if is_local { "▶ 本地 · 离线".to_string() } else { format!("▶ {}", item_d.extra.split(" · ").next().unwrap_or("").trim_start_matches('▶').trim()) };
                text(cr, &left_txt, 12.0, cover_h - 11.0, 12.0, true, (1.0, 1.0, 1.0, 0.94), false);
            }
            if dy_feature {
                let author = if item_d.subtitle.starts_with('@') { item_d.subtitle.clone() } else { format!("@{}", item_d.subtitle) };
                text(cr, &ellipsize(&author, (w / 14.0) as usize), 16.0, cover_h - 44.0, 14.0, true, (1.0, 1.0, 1.0, 0.92), false);
                text_wrapped(cr, &item_d.desc, 16.0, cover_h - 24.0, (w - 96.0).max(120.0), 14.0, false, (1.0, 1.0, 1.0, 0.96), 18.0, 1, false);
            }
            if !item_d.score.is_empty() && item_d.extra.contains('·') {
                // noop
            }
            let dur = net::fmt_duration(item_d.duration);
            if item_d.duration > 0 {
                cr.select_font_face("Noto Sans CJK SC", cairo::FontSlant::Normal, cairo::FontWeight::Bold);
                cr.set_font_size(11.5);
                let tw = cr.text_extents(&dur).map(|e| e.width()).unwrap_or(0.0) + 12.0;
                cr.set_source_rgba(0.0, 0.0, 0.0, 0.55);
                rounded_path(cr, w - tw - 8.0, cover_h - 25.0, tw, 18.0, 5.0); cr.fill();
                text(cr, &dur, w - 14.0 - (tw - 12.0), cover_h - 12.0, 11.5, true, (1.0, 1.0, 1.0, 0.96), false);
            }
        } else if is_pgc {
            if !item_d.extra.is_empty() { text(cr, &item_d.extra, 11.0, cover_h - 12.0, 13.0, true, (1.0, 1.0, 1.0, 1.0), false); }
            if !item_d.score.is_empty() {
                cr.select_font_face("Noto Sans CJK SC", cairo::FontSlant::Normal, cairo::FontWeight::Bold);
                cr.set_font_size(15.0);
                let tw = cr.text_extents(&item_d.score).map(|e| e.width()).unwrap_or(0.0);
                text(cr, &item_d.score, w - tw - 11.0, cover_h - 11.0, 15.0, true, if dark { (1.0, 0.64, 0.28, 1.0) } else { (0.88, 0.54, 0.20, 1.0) }, false);
            }
        } else if is_video {
            let ep = if item_d.extra.is_empty() { if is_local { "全1集".to_string() } else { String::new() } } else { item_d.extra.clone() };
            if !ep.is_empty() { text(cr, &ep, 11.0, cover_h - 12.0, 13.5, true, (1.0, 1.0, 1.0, 0.98), false); }
            if opts.feature {
                // 大卡底部叠层：作者 + 文案
                let author = if item_d.subtitle.starts_with('@') { item_d.subtitle.clone() } else { format!("@{}", item_d.subtitle) };
                text(cr, &ellipsize(&author, (w / 14.0) as usize), 16.0, cover_h - 42.0, 13.0, true, (1.0, 1.0, 1.0, 0.86), false);
                text_wrapped(cr, &item_d.desc, 16.0, cover_h - 22.0, w - 32.0, 14.0, false, (1.0, 1.0, 1.0, 0.95), 18.0, 1, false);
            }
        }
        cr.restore();
        // ---- 封面下方文字 ----
        if opts.show_title && title_h > 0.0 {
            let ty = cover_h + 19.0;
            if is_book {
                text_wrapped(cr, &item_d.title, 2.0, ty, w - 4.0, 14.0, true, p.text, 18.0, 1, false);
                text(cr, &ellipsize(&item_d.subtitle, 14), 2.0, ty + 20.0, 11.5, false, p.muted, false);
            } else if is_song {
                text(cr, &ellipsize(&item_d.title, 16), 2.0, ty, 13.5, true, p.text, false);
                text(cr, &ellipsize(&item_d.subtitle, 18), 2.0, ty + 19.0, 11.5, false, p.muted, false);
            } else {
                text_wrapped(cr, &item_d.title, 2.0, ty, w - 4.0, 14.5, true, p.text, 18.5, 1, false);
                let sub = if !item_d.subtitle.is_empty() { item_d.subtitle.clone() } else { item_d.desc.clone() };
                text_wrapped(cr, &sub, 2.0, ty + 20.0, w - 4.0, 12.0, false, p.muted, 16.0, 1, false);
            }
        }
        // 悬停描边
        if hover_d.get() {
            rounded_path(cr, 0.5, 0.5, w - 1.0, h - 1.0, r + 2.0);
            let c = icons::rgba(p.accent, 0.75);
            cr.set_source_rgba(c.0, c.1, c.2, c.3); cr.set_line_width(1.6); cr.stroke();
            // 播放小徽标
            if !is_book {
                cr.set_source_rgba(0.0, 0.0, 0.0, 0.45);
                cr.new_sub_path(); cr.arc(w / 2.0, cover_h / 2.0, 24.0, 0.0, std::f64::consts::TAU); cr.fill();
                cr.set_source_rgba(1.0, 1.0, 1.0, 0.95);
                icons::draw(cr, "play", w / 2.0, cover_h / 2.0, 22.0);
            }
        }
        gtk::glib::Propagation::Proceed
    });
    let hover_m = hover.clone();
    area.connect_motion_notify_event(move |a, _| { if !hover_m.get() { hover_m.set(true); a.queue_draw(); } gtk::glib::Propagation::Proceed });
    let hover_l = hover.clone();
    area.connect_leave_notify_event(move |a, _| { if hover_l.get() { hover_l.set(false); a.queue_draw(); } gtk::glib::Propagation::Proceed });
    let app_c = app.clone(); let item_c = item.clone();
    area.connect_button_press_event(move |_, ev| {
        if ev.button() == 1 { app_c.on_card_action(item_c.action.clone()); }
        gtk::glib::Propagation::Stop
    });
    if !item.cover.is_empty() { auto_redraw_when_loaded(&area, item.cover.clone()); }
    area
}

/// 图片控件：用于详情页封面、播放器封面等静态圆角图
pub fn cover_image(url: &str, w: i32, h: i32, radius: f64, title: &str, tint: u32, dark: bool, referer: &str) -> DrawingArea {
    let area = DrawingArea::new();
    area.set_size_request(w, h);
    let cache: Rc<RefCell<Option<(String, Rc<RefCell<Option<ImageSurface>>>)>>> = Rc::new(RefCell::new(None));
    let url_s = url.to_string(); let title_s = title.to_string(); let ref_s = referer.to_string(); let tint_s = Rc::new(Cell::new(tint));
    let title_c = Rc::new(title_s.clone());
    let url_auto = url_s.clone();
    area.connect_draw(move |area, cr| {
        let ww = area.allocated_width() as f64; let hh = area.allocated_height() as f64;
        if !url_s.is_empty() { net::request_image(&url_s, &ref_s); }
        let mut drew = false;
        if !url_s.is_empty() {
            let surf_cell = {
                let mut c = cache.borrow_mut();
                if c.as_ref().map(|(u, _)| u != &url_s).unwrap_or(true) {
                    *c = Some((url_s.clone(), Rc::new(RefCell::new(None))));
                }
                c.as_ref().unwrap().1.clone()
            };
            if surf_cell.borrow().is_none() {
                if let Some(img) = net::get_image(&url_s) { *surf_cell.borrow_mut() = make_surface_from_raw(&img); }
            }
            let surf_opt = surf_cell.borrow().clone();
            if let Some(surf) = surf_opt {
                cr.save(); rounded_path(cr, 0.0, 0.0, ww, hh, radius); cr.clip();
                let (iw, ih) = (surf.width() as f64, surf.height() as f64);
                let scale = if iw > 0.0 && ih > 0.0 { (ww / iw).max(hh / ih) } else { 1.0 };
                let pat = cairo::SurfacePattern::create(&surf);
                pat.set_filter(cairo::Filter::Good);
                pat.set_extend(cairo::Extend::Pad);
                let inv = 1.0 / scale.max(1e-6);
                let ox = (ww - iw * scale) / 2.0;
                let oy = (hh - ih * scale) / 2.0;
                let mat = cairo::Matrix::new(inv, 0.0, 0.0, inv, -ox * inv, -oy * inv);
                pat.set_matrix(mat);
                let _ = cr.set_source(&pat);
                let _ = cr.paint();
                cr.restore();
                drew = true;
            }
        }
        if !drew {
            cr.save(); rounded_path(cr, 0.0, 0.0, ww, hh, radius); cr.clip();
            draw_gradient_cover(cr, 0.0, 0.0, ww, hh, &title_c, tint_s.get(), dark, "");
            cr.restore();
        }
        gtk::glib::Propagation::Proceed
    });
    auto_redraw_when_loaded(&area, url_auto);
    area
}
