//! 原生矢量图标：全部用 Cairo 路径绘制，不依赖外部图标字体或网页资源。
use gtk::cairo::{self, Context};

fn line(cr: &Context, x1: f64, y1: f64, x2: f64, y2: f64) { cr.move_to(x1, y1); cr.line_to(x2, y2); cr.stroke(); }
fn round_rect(cr: &Context, x: f64, y: f64, w: f64, h: f64, r: f64) {
    let r = r.min(w / 2.0).min(h / 2.0);
    cr.new_sub_path();
    cr.arc(x + w - r, y + r, r, -std::f64::consts::FRAC_PI_2, 0.0);
    cr.arc(x + w - r, y + h - r, r, 0.0, std::f64::consts::FRAC_PI_2);
    cr.arc(x + r, y + h - r, r, std::f64::consts::FRAC_PI_2, std::f64::consts::PI);
    cr.arc(x + r, y + r, r, std::f64::consts::PI, 1.5 * std::f64::consts::PI);
    cr.close_path();
}
fn circle(cr: &Context, cx: f64, cy: f64, r: f64) { cr.new_sub_path(); cr.arc(cx, cy, r, 0.0, std::f64::consts::TAU); }

/// 在 (cx, cy) 处以 s 为外接方形边绘制图标，调用方已设置 source_rgba。
pub fn draw(cr: &Context, name: &str, cx: f64, cy: f64, s: f64) {
    let u = s / 24.0;
    cr.save();
    cr.translate(cx - s / 2.0, cy - s / 2.0);
    cr.scale(u, u);
    cr.set_line_width(1.8);
    cr.set_line_cap(cairo::LineCap::Round);
    cr.set_line_join(cairo::LineJoin::Round);
    match name {
        "search" => { circle(cr, 10.5, 10.5, 6.2); cr.stroke(); line(cr, 15.2, 15.2, 20.0, 20.0); }
        "sun" => {
            circle(cr, 12.0, 12.0, 4.0); cr.stroke();
            for i in 0..8 { let a = i as f64 * std::f64::consts::PI / 4.0; line(cr, 12.0 + a.cos() * 7.0, 12.0 + a.sin() * 7.0, 12.0 + a.cos() * 9.8, 12.0 + a.sin() * 9.8); }
        }
        "moon" => { cr.move_to(15.5, 4.0); cr.arc(12.0, 12.0, 8.0, -0.9, 1.4); cr.curve_to(18.5, 17.0, 19.5, 10.5, 15.5, 4.0); cr.close_path(); cr.stroke(); }
        "pin" => {
            cr.move_to(12.0, 21.0); cr.curve_to(6.5, 14.5, 5.0, 11.0, 5.0, 8.8); cr.arc(12.0, 8.8, 7.0, std::f64::consts::PI, 0.0); cr.curve_to(19.0, 11.0, 17.5, 14.5, 12.0, 21.0); cr.close_path(); cr.stroke();
            circle(cr, 12.0, 8.8, 2.2); cr.stroke();
        }
        "user" => { circle(cr, 12.0, 8.0, 3.6); cr.stroke(); cr.move_to(4.8, 20.0); cr.curve_to(5.2, 15.4, 8.2, 13.6, 12.0, 13.6); cr.curve_to(15.8, 13.6, 18.8, 15.4, 19.2, 20.0); cr.stroke(); }
        "gear" => {
            circle(cr, 12.0, 12.0, 3.2); cr.stroke();
            for i in 0..8 { let a = i as f64 * std::f64::consts::PI / 4.0; let (c, sn) = (a.cos(), a.sin()); line(cr, 12.0 + c * 6.2, 12.0 + sn * 6.2, 12.0 + c * 8.8, 12.0 + sn * 8.8); }
            circle(cr, 12.0, 12.0, 6.2); cr.stroke();
        }
        "chevron" => { cr.move_to(7.0, 9.5); cr.line_to(12.0, 14.5); cr.line_to(17.0, 9.5); cr.stroke(); }
        "chevron-up" => { cr.move_to(7.0, 14.5); cr.line_to(12.0, 9.5); cr.line_to(17.0, 14.5); cr.stroke(); }
        "chevron-left" => { cr.move_to(14.5, 6.5); cr.line_to(9.0, 12.0); cr.line_to(14.5, 17.5); cr.stroke(); }
        "chevron-right" => { cr.move_to(9.5, 6.5); cr.line_to(15.0, 12.0); cr.line_to(9.5, 17.5); cr.stroke(); }
        "history" => { cr.arc(12.0, 12.0, 8.0, -0.9, 4.7); cr.stroke(); cr.move_to(3.8, 5.0); cr.line_to(4.0, 9.0); cr.line_to(8.0, 8.2); cr.stroke(); line(cr, 12.0, 7.5, 12.0, 12.2); line(cr, 12.0, 12.2, 15.2, 14.0); }
        "compass" => {
            circle(cr, 12.0, 12.0, 8.6); cr.stroke();
            cr.move_to(15.8, 8.2); cr.line_to(13.5, 13.5); cr.line_to(8.2, 15.8); cr.line_to(10.5, 10.5); cr.close_path(); cr.stroke();
            circle(cr, 12.0, 12.0, 1.0); cr.fill();
        }
        "sparkle" => {
            let star = |cr: &Context, x: f64, y: f64, r: f64, small: f64| {
                cr.move_to(x, y - r); cr.curve_to(x + r * 0.16, y - r * 0.18, x + r * 0.18, y - r * 0.16, x + r, y);
                cr.curve_to(x + r * 0.18, y + r * 0.16, x + r * 0.16, y + r * 0.18, x, y + r);
                cr.curve_to(x - r * 0.16, y + r * 0.18, x - r * 0.18, y + r * 0.16, x - r, y);
                cr.curve_to(x - r * 0.18, y - r * 0.16, x - r * 0.16, y - r * 0.18, x, y - r); cr.stroke();
                let _ = small;
            };
            star(cr, 10.5, 11.0, 7.5, 0.0); star(cr, 18.5, 5.5, 2.5, 0.0); star(cr, 18.0, 18.0, 2.2, 0.0);
        }
        "trend" => { line(cr, 4.0, 16.5, 9.5, 11.0); line(cr, 9.5, 11.0, 13.0, 14.2); line(cr, 13.0, 14.2, 20.0, 7.0); cr.move_to(15.0, 7.0); cr.line_to(20.0, 7.0); cr.line_to(20.0, 12.0); cr.stroke(); }
        "play" => { cr.move_to(7.5, 5.0); cr.line_to(19.0, 12.0); cr.line_to(7.5, 19.0); cr.close_path(); cr.fill(); }
        "play-circle" => { circle(cr, 12.0, 12.0, 8.6); cr.stroke(); cr.move_to(10.0, 8.2); cr.line_to(16.0, 12.0); cr.line_to(10.0, 15.8); cr.close_path(); cr.fill(); }
        "live" => { circle(cr, 12.0, 13.0, 2.2); cr.fill(); cr.move_to(5.0, 9.0); cr.curve_to(7.5, 6.0, 16.5, 6.0, 19.0, 9.0); cr.stroke(); cr.move_to(7.5, 12.0); cr.curve_to(9.0, 10.0, 15.0, 10.0, 16.5, 12.0); cr.stroke(); cr.move_to(8.5, 17.0); cr.curve_to(10.5, 19.0, 13.5, 19.0, 15.5, 17.0); cr.stroke(); }
        "grid" => { for (x, y) in [(4.5, 4.5), (13.5, 4.5), (4.5, 13.5), (13.5, 13.5)] { round_rect(cr, x, y, 6.0, 6.0, 1.5); cr.stroke(); } }
        "book" => { cr.move_to(12.0, 6.5); cr.curve_to(9.5, 4.8, 6.0, 4.8, 4.0, 6.0); cr.line_to(4.0, 18.5); cr.curve_to(6.0, 17.3, 9.5, 17.3, 12.0, 19.0); cr.curve_to(14.5, 17.3, 18.0, 17.3, 20.0, 18.5); cr.line_to(20.0, 6.0); cr.curve_to(18.0, 4.8, 14.5, 4.8, 12.0, 6.5); cr.close_path(); cr.stroke(); line(cr, 12.0, 6.5, 12.0, 19.0); }
        "heart" => { cr.move_to(12.0, 20.0); cr.curve_to(4.0, 14.5, 3.2, 9.5, 5.8, 6.8); cr.curve_to(8.0, 4.6, 10.8, 5.6, 12.0, 8.0); cr.curve_to(13.2, 5.6, 16.0, 4.6, 18.2, 6.8); cr.curve_to(20.8, 9.5, 20.0, 14.5, 12.0, 20.0); cr.close_path(); cr.stroke(); }
        "heart-fill" => { cr.move_to(12.0, 20.0); cr.curve_to(4.0, 14.5, 3.2, 9.5, 5.8, 6.8); cr.curve_to(8.0, 4.6, 10.8, 5.6, 12.0, 8.0); cr.curve_to(13.2, 5.6, 16.0, 4.6, 18.2, 6.8); cr.curve_to(20.8, 9.5, 20.0, 14.5, 12.0, 20.0); cr.close_path(); cr.fill(); }
        "repeat" => { cr.move_to(5.0, 9.0); cr.line_to(5.0, 7.0); cr.curve_to(5.0, 5.9, 5.9, 5.0, 7.0, 5.0); cr.line_to(17.0, 5.0); cr.line_to(14.5, 2.8); cr.move_to(19.0, 15.0); cr.line_to(19.0, 17.0); cr.curve_to(19.0, 18.1, 18.1, 19.0, 17.0, 19.0); cr.line_to(7.0, 19.0); cr.line_to(9.5, 21.2); cr.stroke(); cr.move_to(19.0, 5.0); cr.line_to(19.0, 10.0); cr.line_to(14.0, 10.0); cr.stroke(); cr.move_to(5.0, 19.0); cr.line_to(5.0, 14.0); cr.line_to(10.0, 14.0); cr.stroke(); }
        "repeat-one" => { cr.move_to(5.0, 9.0); cr.line_to(5.0, 7.0); cr.curve_to(5.0, 5.9, 5.9, 5.0, 7.0, 5.0); cr.line_to(17.0, 5.0); cr.line_to(14.5, 2.8); cr.move_to(19.0, 15.0); cr.line_to(19.0, 17.0); cr.curve_to(19.0, 18.1, 18.1, 19.0, 17.0, 19.0); cr.line_to(7.0, 19.0); cr.line_to(9.5, 21.2); cr.stroke(); cr.move_to(19.0, 5.0); cr.line_to(19.0, 10.0); cr.line_to(14.0, 10.0); cr.stroke(); cr.move_to(5.0, 19.0); cr.line_to(5.0, 14.0); cr.line_to(10.0, 14.0); cr.stroke(); line(cr, 11.2, 10.6, 12.4, 9.8); line(cr, 12.4, 9.8, 12.4, 14.2); }
        "shuffle" => { line(cr, 4.0, 6.5, 8.0, 6.5); cr.curve_to(12.0, 6.5, 12.0, 17.5, 16.0, 17.5); line(cr, 16.0, 17.5, 20.0, 17.5); line(cr, 17.5, 15.0, 20.0, 17.5); line(cr, 17.5, 20.0, 20.0, 17.5); cr.move_to(4.0, 17.5); cr.line_to(8.0, 17.5); cr.curve_to(12.0, 17.5, 12.0, 6.5, 16.0, 6.5); cr.line_to(20.0, 6.5); cr.stroke(); line(cr, 17.5, 4.0, 20.0, 6.5); line(cr, 17.5, 9.0, 20.0, 6.5); }
        "prev" => { line(cr, 6.0, 6.0, 6.0, 18.0); cr.move_to(18.0, 6.0); cr.line_to(8.5, 12.0); cr.line_to(18.0, 18.0); cr.close_path(); cr.fill(); }
        "next" => { line(cr, 18.0, 6.0, 18.0, 18.0); cr.move_to(6.0, 6.0); cr.line_to(15.5, 12.0); cr.line_to(6.0, 18.0); cr.close_path(); cr.fill(); }
        "pause" => { round_rect(cr, 7.0, 5.5, 3.6, 13.0, 1.0); cr.fill(); round_rect(cr, 13.4, 5.5, 3.6, 13.0, 1.0); cr.fill(); }
        "stop" => { round_rect(cr, 6.5, 6.5, 11.0, 11.0, 2.0); cr.fill(); }
        "music" => { cr.move_to(9.0, 17.0); cr.curve_to(9.0, 18.4, 7.2, 19.0, 6.0, 18.3); cr.curve_to(5.0, 17.7, 5.2, 16.0, 7.2, 15.5); cr.curve_to(8.0, 15.3, 8.7, 15.4, 9.0, 16.0); cr.line_to(9.0, 7.0); cr.line_to(18.5, 5.0); cr.line_to(18.5, 15.0); cr.stroke(); circle(cr, 16.5, 15.0, 2.2); cr.fill(); circle(cr, 6.9, 17.2, 2.2); cr.fill(); line(cr, 9.0, 9.3, 18.5, 7.3); }
        "list" => { for y in [6.5, 12.0, 17.5] { circle(cr, 5.0, y, 1.1); cr.fill(); line(cr, 9.0, y, 20.0, y); } }
        "volume" => { cr.move_to(4.0, 9.5); cr.line_to(8.0, 9.5); cr.line_to(12.5, 5.5); cr.line_to(12.5, 18.5); cr.line_to(8.0, 14.5); cr.line_to(4.0, 14.5); cr.close_path(); cr.stroke(); cr.arc(12.5, 12.0, 4.2, -0.9, 0.9); cr.stroke(); cr.arc(12.5, 12.0, 7.2, -0.9, 0.9); cr.stroke(); }
        "volume-mute" => { cr.move_to(4.0, 9.5); cr.line_to(8.0, 9.5); cr.line_to(12.5, 5.5); cr.line_to(12.5, 18.5); cr.line_to(8.0, 14.5); cr.line_to(4.0, 14.5); cr.close_path(); cr.stroke(); line(cr, 15.5, 9.0, 20.5, 15.0); line(cr, 20.5, 9.0, 15.5, 15.0); }
        "close" => { line(cr, 6.0, 6.0, 18.0, 18.0); line(cr, 18.0, 6.0, 6.0, 18.0); }
        "back" => { line(cr, 20.0, 12.0, 5.0, 12.0); cr.move_to(11.0, 6.0); cr.line_to(5.0, 12.0); cr.line_to(11.0, 18.0); cr.stroke(); }
        "clock" => { circle(cr, 12.0, 12.0, 8.4); cr.stroke(); line(cr, 12.0, 7.5, 12.0, 12.2); line(cr, 12.0, 12.2, 15.2, 14.0); }
        "bookmark" => { cr.move_to(6.0, 4.0); cr.line_to(18.0, 4.0); cr.line_to(18.0, 20.5); cr.line_to(12.0, 16.5); cr.line_to(6.0, 20.5); cr.close_path(); cr.stroke(); }
        "headphone" => { cr.move_to(4.5, 14.0); cr.line_to(4.5, 12.0); cr.curve_to(4.5, 3.5, 19.5, 3.5, 19.5, 12.0); cr.line_to(19.5, 14.0); cr.stroke(); round_rect(cr, 3.0, 13.0, 4.0, 7.0, 1.6); cr.stroke(); round_rect(cr, 17.0, 13.0, 4.0, 7.0, 1.6); cr.stroke(); }
        "auto" => { cr.move_to(5.0, 5.0); cr.line_to(9.5, 5.0); cr.line_to(9.5, 19.0); cr.line_to(5.0, 19.0); cr.stroke(); cr.move_to(14.5, 5.0); cr.line_to(19.0, 5.0); cr.line_to(19.0, 19.0); cr.line_to(14.5, 19.0); cr.stroke(); line(cr, 11.0, 12.0, 13.0, 12.0); }
        "catalog" => { line(cr, 4.0, 6.5, 20.0, 6.5); line(cr, 4.0, 12.0, 20.0, 12.0); line(cr, 4.0, 17.5, 14.0, 17.5); line(cr, 17.0, 17.5, 20.0, 17.5); }
        "comment" => { cr.move_to(5.0, 5.5); cr.line_to(19.0, 5.5); cr.curve_to(20.0, 5.5, 20.5, 6.2, 20.5, 7.2); cr.line_to(20.5, 15.0); cr.curve_to(20.5, 16.0, 20.0, 16.5, 19.0, 16.5); cr.line_to(11.0, 16.5); cr.line_to(6.5, 20.0); cr.line_to(6.5, 16.5); cr.line_to(5.0, 16.5); cr.curve_to(4.0, 16.5, 3.5, 16.0, 3.5, 15.0); cr.line_to(3.5, 7.2); cr.curve_to(3.5, 6.2, 4.0, 5.5, 5.0, 5.5); cr.close_path(); cr.stroke(); }
        "layout" => { round_rect(cr, 4.0, 4.5, 16.0, 15.0, 2.2); cr.stroke(); line(cr, 9.5, 9.0, 9.5, 18.0); line(cr, 9.5, 12.5, 17.0, 12.5); }
        "plus" => { line(cr, 12.0, 5.0, 12.0, 19.0); line(cr, 5.0, 12.0, 19.0, 12.0); }
        "folder" => { cr.move_to(3.5, 7.0); cr.line_to(9.5, 7.0); cr.line_to(11.5, 9.2); cr.line_to(20.5, 9.2); cr.line_to(20.5, 18.5); cr.line_to(3.5, 18.5); cr.close_path(); cr.stroke(); }
        "check" => { cr.move_to(5.0, 12.5); cr.line_to(10.0, 17.0); cr.line_to(19.0, 7.0); cr.stroke(); }
        "refresh" => { cr.arc(12.0, 12.0, 7.5, -1.2, 4.3); cr.stroke(); cr.move_to(18.0, 3.5); cr.line_to(18.6, 8.0); cr.line_to(14.0, 8.0); cr.stroke(); }
        "info" => { circle(cr, 12.0, 12.0, 8.6); cr.stroke(); line(cr, 12.0, 10.8, 12.0, 16.8); circle(cr, 12.0, 7.8, 1.0); cr.fill(); }
        "download" => { line(cr, 12.0, 4.0, 12.0, 15.0); cr.move_to(7.5, 10.5); cr.line_to(12.0, 15.0); cr.line_to(16.5, 10.5); cr.stroke(); cr.move_to(4.5, 16.5); cr.line_to(4.5, 19.5); cr.line_to(19.5, 19.5); cr.line_to(19.5, 16.5); cr.stroke(); }
        "text" => { line(cr, 5.0, 6.0, 19.0, 6.0); line(cr, 12.0, 6.0, 12.0, 19.0); line(cr, 9.0, 19.0, 15.0, 19.0); }
        "star" => { for i in 0..10 { let a = -std::f64::consts::FRAC_PI_2 + i as f64 * std::f64::consts::PI / 5.0; let r = if i % 2 == 0 { 8.0 } else { 3.8 }; let (x, y) = (12.0 + a.cos() * r, 12.0 + a.sin() * r); if i == 0 { cr.move_to(x, y); } else { cr.line_to(x, y); } } cr.close_path(); cr.stroke(); }
        "external" => { cr.move_to(13.0, 5.0); cr.line_to(19.0, 5.0); cr.line_to(19.0, 11.0); cr.stroke(); line(cr, 19.0, 5.0, 10.0, 14.0); cr.move_to(17.0, 13.0); cr.line_to(17.0, 18.5); cr.line_to(5.5, 18.5); cr.line_to(5.5, 7.0); cr.line_to(11.0, 7.0); cr.stroke(); }
        _ => { circle(cr, 12.0, 12.0, 4.0); cr.fill(); }
    }
    cr.restore();
}

pub fn rgba(hex: u32, alpha: f64) -> (f64, f64, f64, f64) {
    (((hex >> 16) & 255) as f64 / 255.0, ((hex >> 8) & 255) as f64 / 255.0, (hex & 255) as f64 / 255.0, alpha)
}
pub fn set_hex(cr: &Context, hex: u32, alpha: f64) { let (r, g, b, a) = rgba(hex, alpha); cr.set_source_rgba(r, g, b, a); }
pub fn set_rgba(cr: &Context, c: (f64, f64, f64, f64)) { cr.set_source_rgba(c.0, c.1, c.2, c.3); }
