//! 线性矢量图标：以 24×24 网格对齐 MyDouyin（lucide 风格 stroke icon）并按中心缩放绘制。
use gtk::cairo::{self, Context};
use std::f64::consts::PI;

pub fn rgba(hex: u32, a: f64) -> (f64, f64, f64, f64) {
    let r = ((hex >> 16) & 255) as f64 / 255.0;
    let g = ((hex >> 8) & 255) as f64 / 255.0;
    let b = (hex & 255) as f64 / 255.0;
    (r, g, b, a)
}

fn poly(cr: &Context, pts: &[(f64, f64)], close: bool) {
    if pts.is_empty() { return; }
    cr.move_to(pts[0].0, pts[0].1);
    for p in &pts[1..] { cr.line_to(p.0, p.1); }
    if close { cr.close_path(); }
}

fn circle(cr: &Context, x: f64, y: f64, r: f64) { cr.new_sub_path(); cr.arc(x, y, r, 0.0, 2.0 * PI); }

fn arc(cr: &Context, x: f64, y: f64, r: f64, a0: f64, a1: f64) { cr.new_sub_path(); cr.arc(x, y, r, a0, a1); }

/// 按 24 网格图标名绘制；cx/cy 屏幕坐标中心，size 图标边长，col 颜色，a 透明度
pub fn draw(cr: &Context, name: &str, cx: f64, cy: f64, size: f64, col: (f64, f64, f64), a: f64) {
    let s = size / 24.0;
    cr.save();
    cr.translate(cx - 12.0 * s, cy - 12.0 * s);
    cr.scale(s, s);
    cr.set_line_width(1.8);
    cr.set_line_cap(cairo::LineCap::Round);
    cr.set_line_join(cairo::LineJoin::Round);
    cr.set_source_rgba(col.0, col.1, col.2, a);
    match name {
        "orbit" => {
            circle(cr, 12.0, 12.0, 3.0); cr.fill();
            cr.set_dash(&[2.6, 2.2], 0.0); circle(cr, 12.0, 12.0, 8.6); cr.stroke(); cr.set_dash(&[], 0.0);
        }
        "compass" => {
            circle(cr, 12.0, 12.0, 9.0); cr.stroke();
            poly(cr, &[(15.6, 8.4), (13.4, 13.4), (8.4, 15.6), (10.6, 10.6)], true); cr.stroke();
        }
        "sparkles" => {
            let star = |x: f64, y: f64, r: f64| { poly(cr, &[(x, y - r), (x + r * 0.28, y - r * 0.28), (x + r, y), (x + r * 0.28, y + r * 0.28), (x, y + r), (x - r * 0.28, y + r * 0.28), (x - r, y), (x - r * 0.28, y - r * 0.28)], true); cr.stroke(); };
            star(12.0, 12.0, 5.6); star(18.2, 5.8, 2.4); star(5.6, 18.4, 2.2);
        }
        "heart-user" => {
            cr.move_to(12.0, 20.0); cr.curve_to(4.5, 15.2, 3.2, 9.2, 6.4, 6.8); cr.curve_to(8.6, 5.1, 11.0, 6.0, 12.0, 8.0); cr.curve_to(13.0, 6.0, 15.4, 5.1, 17.6, 6.8); cr.curve_to(20.8, 9.2, 19.5, 15.2, 12.0, 20.0); cr.stroke();
        }
        "users" => {
            circle(cr, 9.0, 8.2, 3.3); cr.stroke(); arc(cr, 9.0, 19.0, 5.8, PI, 2.0 * PI); cr.stroke();
            arc(cr, 16.4, 15.2, 4.0, 1.45 * PI, 2.0 * PI); cr.stroke(); arc(cr, 15.6, 7.6, 2.6, 1.2 * PI, 1.85 * PI); cr.stroke();
        }
        "broadcast" => {
            circle(cr, 12.0, 12.0, 1.8); cr.fill();
            arc(cr, 12.0, 12.0, 5.2, -0.75, 0.75); cr.stroke(); arc(cr, 12.0, 12.0, 5.2, PI - 0.75, PI + 0.75); cr.stroke();
            arc(cr, 12.0, 12.0, 8.6, -0.72, 0.72); cr.stroke(); arc(cr, 12.0, 12.0, 8.6, PI - 0.72, PI + 0.72); cr.stroke();
        }
        "play-square" => {
            rounded_rect(cr, 3.5, 4.0, 17.0, 16.5, 3.2); cr.stroke();
            poly(cr, &[(10.0, 8.4), (15.8, 12.2), (10.0, 16.0)], true); cr.stroke();
        }
        "search" => { circle(cr, 10.6, 10.6, 6.6); cr.stroke(); poly(cr, &[(15.6, 15.6), (20.4, 20.4)], false); cr.stroke(); }
        "sun" => {
            circle(cr, 12.0, 12.0, 4.0); cr.stroke();
            for i in 0..8 { let a = i as f64 * PI / 4.0; poly(cr, &[(12.0 + a.cos() * 7.2, 12.0 + a.sin() * 7.2), (12.0 + a.cos() * 9.4, 12.0 + a.sin() * 9.4)], false); cr.stroke(); }
        }
        "moon" => {
            cr.move_to(19.8, 13.6); cr.curve_to(13.0, 15.6, 8.2, 10.8, 10.3, 4.2); cr.curve_to(5.2, 5.6, 2.8, 10.6, 4.6, 15.4); cr.curve_to(6.3, 20.0, 11.6, 22.2, 16.4, 20.0); cr.curve_to(18.0, 19.2, 19.2, 18.0, 19.8, 16.8); cr.curve_to(19.4, 15.8, 19.5, 14.6, 19.8, 13.6); cr.close_path(); cr.stroke();
        }
        "send" => {
            poly(cr, &[(21.0, 3.0), (2.6, 10.2), (9.8, 12.8), (12.4, 20.4), (21.0, 3.0)], false); cr.stroke();
            poly(cr, &[(9.8, 12.8), (21.0, 3.0)], false); cr.stroke();
        }
        "bell" => {
            cr.move_to(5.4, 17.2); cr.curve_to(6.6, 15.8, 6.6, 13.2, 6.6, 10.6); cr.curve_to(6.6, 7.0, 8.8, 4.6, 12.0, 4.6); cr.curve_to(15.2, 4.6, 17.4, 7.0, 17.4, 10.6); cr.curve_to(17.4, 13.2, 17.4, 15.8, 18.6, 17.2); cr.close_path(); cr.stroke();
            arc(cr, 12.0, 19.0, 2.0, 0.15 * PI, 0.85 * PI); cr.stroke(); poly(cr, &[(12.0, 2.6), (12.0, 4.6)], false); cr.stroke();
        }
        "settings" => {
            circle(cr, 12.0, 12.0, 3.0); cr.stroke();
            for i in 0..8 { let a = i as f64 * PI / 4.0; poly(cr, &[(12.0 + a.cos() * 6.4, 12.0 + a.sin() * 6.4), (12.0 + a.cos() * 9.0, 12.0 + a.sin() * 9.0)], false); cr.stroke(); }
            circle(cr, 12.0, 12.0, 6.4); cr.stroke();
        }
        "gear" => { circle(cr, 12.0, 12.0, 2.6); cr.stroke(); for i in 0..6 { let a = i as f64 * PI / 3.0; poly(cr, &[(12.0 + a.cos() * 5.8, 12.0 + a.sin() * 5.8), (12.0 + a.cos() * 8.6, 12.0 + a.sin() * 8.6)], false); cr.stroke(); } circle(cr, 12.0, 12.0, 5.8); cr.stroke(); }
        "refresh" => { arc(cr, 12.0, 12.0, 7.6, -0.35 * PI, 1.25 * PI); cr.stroke(); poly(cr, &[(18.4, 3.2), (18.8, 7.0), (15.0, 7.4)], false); cr.stroke(); }
        "eye-off" => {
            cr.move_to(2.8, 12.0); cr.curve_to(6.0, 6.8, 9.2, 5.6, 12.0, 5.6); cr.curve_to(14.8, 5.6, 18.0, 6.8, 21.2, 12.0); cr.curve_to(18.0, 17.2, 14.8, 18.4, 12.0, 18.4); cr.curve_to(9.2, 18.4, 6.0, 17.2, 2.8, 12.0); cr.stroke();
            poly(cr, &[(4.0, 4.0), (20.0, 20.0)], false); cr.stroke();
        }
        "trend" => { poly(cr, &[(3.0, 16.6), (9.6, 10.0), (13.6, 14.0), (21.0, 6.6)], false); cr.stroke(); poly(cr, &[(15.6, 6.6), (21.0, 6.6), (21.0, 12.0)], false); cr.stroke(); }
        "heart" => {
            cr.move_to(12.0, 20.0); cr.curve_to(4.5, 15.2, 3.2, 9.2, 6.4, 6.8); cr.curve_to(8.6, 5.1, 11.0, 6.0, 12.0, 8.0); cr.curve_to(13.0, 6.0, 15.4, 5.1, 17.6, 6.8); cr.curve_to(20.8, 9.2, 19.5, 15.2, 12.0, 20.0); cr.stroke();
        }
        "heart-fill" => {
            cr.move_to(12.0, 20.0); cr.curve_to(4.5, 15.2, 3.2, 9.2, 6.4, 6.8); cr.curve_to(8.6, 5.1, 11.0, 6.0, 12.0, 8.0); cr.curve_to(13.0, 6.0, 15.4, 5.1, 17.6, 6.8); cr.curve_to(20.8, 9.2, 19.5, 15.2, 12.0, 20.0); cr.fill();
        }
        "comment" => {
            cr.move_to(4.0, 5.0); cr.line_to(20.0, 5.0); cr.curve_to(21.0, 5.0, 21.4, 5.8, 21.4, 6.8); cr.line_to(21.4, 15.4); cr.curve_to(21.4, 16.6, 20.8, 17.2, 19.6, 17.2); cr.line_to(9.2, 17.2); cr.line_to(4.4, 20.6); cr.line_to(4.4, 17.2); cr.curve_to(3.2, 17.2, 2.6, 16.4, 2.6, 15.4); cr.line_to(2.6, 6.8); cr.curve_to(2.6, 5.8, 3.0, 5.0, 4.0, 5.0); cr.close_path(); cr.stroke();
        }
        "star" => { star_path(cr, 12.0, 12.0, 9.0, 3.9, 5); cr.stroke(); }
        "star-fill" => { star_path(cr, 12.0, 12.0, 9.0, 3.9, 5); cr.fill(); }
        "share" => {
            cr.move_to(13.0, 6.0); cr.line_to(20.0, 12.0); cr.line_to(13.0, 18.0); cr.line_to(13.0, 14.4); cr.curve_to(8.4, 14.4, 5.2, 16.0, 3.2, 19.0); cr.curve_to(3.6, 12.6, 7.2, 8.4, 13.0, 7.8); cr.close_path(); cr.stroke();
        }
        "headphones" => {
            arc(cr, 12.0, 12.6, 8.2, PI, 2.0 * PI); cr.stroke();
            rounded_rect(cr, 3.4, 12.6, 3.4, 6.2, 1.6); cr.stroke(); rounded_rect(cr, 17.2, 12.6, 3.4, 6.2, 1.6); cr.stroke();
        }
        "video" => {
            rounded_rect(cr, 3.2, 5.4, 12.4, 13.2, 2.6); cr.stroke();
            poly(cr, &[(15.6, 10.2), (20.8, 7.2), (20.8, 16.8), (15.6, 13.8)], true); cr.stroke();
        }
        "help" => {
            circle(cr, 12.0, 12.0, 9.0); cr.stroke();
            cr.move_to(9.4, 9.4); cr.curve_to(9.4, 6.4, 14.8, 6.2, 14.8, 9.8); cr.curve_to(14.8, 12.0, 12.0, 12.4, 12.0, 14.8); cr.stroke();
            circle(cr, 12.0, 17.8, 0.9); cr.fill();
        }
        "keyboard" => {
            rounded_rect(cr, 2.6, 5.6, 18.8, 12.8, 2.6); cr.stroke();
            for y in [9.4, 12.4] { for x in [6.4, 9.8, 13.4, 16.8] { circle(cr, x, y, 0.8); cr.stroke(); } }
            poly(cr, &[(8.2, 15.6), (15.8, 15.6)], false); cr.stroke();
        }
        "copy" => {
            rounded_rect(cr, 8.4, 8.6, 11.6, 12.2, 2.2); cr.stroke();
            cr.move_to(15.6, 8.4); cr.line_to(15.6, 5.4); cr.curve_to(15.6, 4.2, 14.6, 3.4, 13.4, 3.4); cr.line_to(6.2, 3.4); cr.curve_to(5.0, 3.4, 4.0, 4.2, 4.0, 5.4); cr.line_to(4.0, 14.2); cr.curve_to(4.0, 15.4, 5.0, 16.2, 6.2, 16.2); cr.line_to(8.4, 16.2); cr.stroke();
        }
        "trash" => {
            poly(cr, &[(4.0, 6.8), (20.0, 6.8)], false); cr.stroke();
            poly(cr, &[(9.0, 6.8), (9.4, 4.2), (14.6, 4.2), (15.0, 6.8)], false); cr.stroke();
            poly(cr, &[(6.2, 6.8), (7.2, 19.8), (16.8, 19.8), (17.8, 6.8)], false); cr.stroke();
            poly(cr, &[(10.0, 10.4), (10.0, 16.4)], false); cr.stroke(); poly(cr, &[(14.0, 10.4), (14.0, 16.4)], false); cr.stroke();
        }
        "edit" => {
            poly(cr, &[(4.0, 20.0), (4.8, 15.2), (15.6, 4.4), (19.6, 8.4), (8.8, 19.2), (4.0, 20.0)], false); cr.stroke();
            poly(cr, &[(13.2, 6.8), (17.2, 10.8)], false); cr.stroke();
        }
        "eye" => {
            cr.move_to(2.8, 12.0); cr.curve_to(5.6, 7.0, 8.6, 5.4, 12.0, 5.4); cr.curve_to(15.4, 5.4, 18.4, 7.0, 21.2, 12.0); cr.curve_to(18.4, 17.0, 15.4, 18.6, 12.0, 18.6); cr.curve_to(8.6, 18.6, 5.6, 17.0, 2.8, 12.0); cr.close_path(); cr.stroke();
            circle(cr, 12.0, 12.0, 2.7); cr.stroke();
        }
        "upload" => {
            poly(cr, &[(12.0, 16.2), (12.0, 4.2)], false); cr.stroke();
            poly(cr, &[(7.4, 8.6), (12.0, 4.0), (16.6, 8.6)], false); cr.stroke();
            cr.move_to(4.0, 15.4); cr.line_to(4.0, 19.0); cr.curve_to(4.0, 19.8, 4.6, 20.4, 5.4, 20.4); cr.line_to(18.6, 20.4); cr.curve_to(19.4, 20.4, 20.0, 19.8, 20.0, 19.0); cr.line_to(20.0, 15.4); cr.stroke();
        }
        "image" => {
            rounded_rect(cr, 3.2, 4.4, 17.6, 15.2, 2.6); cr.stroke();
            circle(cr, 8.4, 9.2, 1.6); cr.stroke();
            poly(cr, &[(3.8, 17.2), (9.4, 12.4), (13.2, 15.6), (16.2, 12.8), (20.2, 16.6)], false); cr.stroke();
        }
        "folder" => {
            poly(cr, &[(3.0, 7.0), (3.0, 18.8), (21.0, 18.8), (21.0, 8.6), (11.4, 8.6), (9.4, 6.0), (3.8, 6.0)], true); cr.stroke();
        }
        "save" => {
            poly(cr, &[(4.0, 4.0), (16.4, 4.0), (20.0, 7.6), (20.0, 20.0), (4.0, 20.0)], true); cr.stroke();
            rounded_rect(cr, 7.6, 4.0, 8.4, 5.6, 1.0); cr.stroke();
            rounded_rect(cr, 7.0, 13.0, 10.0, 7.0, 1.0); cr.stroke();
        }
        "import" => {
            poly(cr, &[(12.0, 3.6), (12.0, 15.2)], false); cr.stroke();
            poly(cr, &[(7.6, 11.0), (12.0, 15.4), (16.4, 11.0)], false); cr.stroke();
            poly(cr, &[(4.0, 16.8), (4.0, 20.0), (20.0, 20.0), (20.0, 16.8)], false); cr.stroke();
        }
        "export" => {
            poly(cr, &[(12.0, 15.4), (12.0, 3.8)], false); cr.stroke();
            poly(cr, &[(7.6, 8.2), (12.0, 3.8), (16.4, 8.2)], false); cr.stroke();
            poly(cr, &[(4.0, 16.8), (4.0, 20.0), (20.0, 20.0), (20.0, 16.8)], false); cr.stroke();
        }
        "more" => { for dx in [-6.0, 0.0, 6.0] { circle(cr, 12.0 + dx, 12.0, 1.5); cr.fill(); } }
        "play" => { poly(cr, &[(7.5, 4.6), (19.5, 12.0), (7.5, 19.4)], true); cr.fill(); }
        "pause" => { cr.rectangle(6.2, 4.8, 4.0, 14.4); cr.fill(); cr.rectangle(13.8, 4.8, 4.0, 14.4); cr.fill(); }
        "volume" => {
            poly(cr, &[(3.2, 9.2), (7.0, 9.2), (11.8, 5.2), (11.8, 18.8), (7.0, 14.8), (3.2, 14.8)], true); cr.stroke();
            arc(cr, 12.0, 12.0, 4.4, -0.85, 0.85); cr.stroke(); arc(cr, 12.0, 12.0, 7.4, -0.8, 0.8); cr.stroke();
        }
        "volume-mute" => {
            poly(cr, &[(3.2, 9.2), (7.0, 9.2), (11.8, 5.2), (11.8, 18.8), (7.0, 14.8), (3.2, 14.8)], true); cr.stroke();
            poly(cr, &[(15.2, 9.2), (20.4, 14.8)], false); cr.stroke(); poly(cr, &[(20.4, 9.2), (15.2, 14.8)], false); cr.stroke();
        }
        "chevron-left" => { poly(cr, &[(15.0, 5.0), (8.0, 12.0), (15.0, 19.0)], false); cr.stroke(); }
        "chevron-right" => { poly(cr, &[(9.0, 5.0), (16.0, 12.0), (9.0, 19.0)], false); cr.stroke(); }
        "chevron-down" => { poly(cr, &[(5.0, 9.0), (12.0, 16.0), (19.0, 9.0)], false); cr.stroke(); }
        "fullscreen" => { poly(cr, &[(4.0, 9.0), (4.0, 4.0), (9.0, 4.0)], false); cr.stroke(); poly(cr, &[(15.0, 4.0), (20.0, 4.0), (20.0, 9.0)], false); cr.stroke(); poly(cr, &[(20.0, 15.0), (20.0, 20.0), (15.0, 20.0)], false); cr.stroke(); poly(cr, &[(9.0, 20.0), (4.0, 20.0), (4.0, 15.0)], false); cr.stroke(); }
        "pip" => { rounded_rect(cr, 3.0, 4.6, 18.0, 14.8, 2.4); cr.stroke(); cr.rectangle(12.2, 11.6, 6.6, 5.2); cr.fill(); }
        "list" => { for y in [6.5, 12.0, 17.5] { poly(cr, &[(8.5, y), (20.0, y)], false); cr.stroke(); circle(cr, 4.4, y, 1.1); cr.fill(); } }
        "check" => { poly(cr, &[(4.4, 12.4), (9.6, 17.6), (19.6, 6.4)], false); cr.stroke(); }
        "plus" => { poly(cr, &[(12.0, 5.0), (12.0, 19.0)], false); cr.stroke(); poly(cr, &[(5.0, 12.0), (19.0, 12.0)], false); cr.stroke(); }
        "lock" => { rounded_rect(cr, 5.0, 10.4, 14.0, 10.0, 2.2); cr.stroke(); arc(cr, 12.0, 10.2, 4.4, PI, 2.0 * PI); cr.stroke(); }
        "tv" => { rounded_rect(cr, 2.8, 4.4, 18.4, 12.6, 2.2); cr.stroke(); poly(cr, &[(8.4, 20.0), (15.6, 20.0)], false); cr.stroke(); poly(cr, &[(12.0, 17.2), (12.0, 20.0)], false); cr.stroke(); }
        "monitor" => { rounded_rect(cr, 3.0, 4.6, 18.0, 12.4, 2.2); cr.stroke(); poly(cr, &[(8.0, 20.0), (16.0, 20.0)], false); cr.stroke(); poly(cr, &[(12.0, 17.0), (12.0, 20.0)], false); cr.stroke(); }
        "download" => { poly(cr, &[(12.0, 3.8), (12.0, 15.4)], false); cr.stroke(); poly(cr, &[(7.2, 10.8), (12.0, 15.6), (16.8, 10.8)], false); cr.stroke(); cr.move_to(4.0, 16.8); cr.line_to(4.0, 20.0); cr.line_to(20.0, 20.0); cr.line_to(20.0, 16.8); cr.stroke(); }
        "clock" => { circle(cr, 12.0, 12.0, 8.8); cr.stroke(); poly(cr, &[(12.0, 7.2), (12.0, 12.0), (15.4, 14.2)], false); cr.stroke(); }
        "history" => { arc(cr, 12.0, 12.0, 8.4, -0.55 * PI, 1.35 * PI); cr.stroke(); poly(cr, &[(3.2, 5.2), (4.6, 10.6), (9.8, 8.8)], false); cr.stroke(); poly(cr, &[(12.0, 7.6), (12.0, 12.2), (15.2, 14.2)], false); cr.stroke(); }
        "tray" => { rounded_rect(cr, 3.2, 4.4, 17.6, 15.2, 2.2); cr.stroke(); poly(cr, &[(3.8, 13.2), (8.6, 13.2), (9.8, 15.6), (14.2, 15.6), (15.4, 13.2), (20.2, 13.2)], false); cr.stroke(); }
        "link" => { cr.move_to(9.8, 14.2); cr.line_to(14.4, 9.6); cr.stroke(); cr.move_to(7.2, 12.2); cr.curve_to(5.4, 12.6, 4.6, 14.6, 5.8, 16.2); cr.curve_to(6.8, 17.4, 8.8, 17.4, 10.0, 16.2); cr.line_to(12.0, 14.4); cr.stroke(); cr.move_to(16.8, 11.8); cr.curve_to(18.6, 11.4, 19.4, 9.4, 18.2, 7.8); cr.curve_to(17.2, 6.6, 15.2, 6.6, 14.0, 7.8); cr.line_to(12.0, 9.6); cr.stroke(); }
        "x" => { poly(cr, &[(6.0, 6.0), (18.0, 18.0)], false); cr.stroke(); poly(cr, &[(18.0, 6.0), (6.0, 18.0)], false); cr.stroke(); }
        "key" => { circle(cr, 8.0, 9.0, 4.2); cr.stroke(); poly(cr, &[(11.0, 12.0), (19.0, 20.0)], false); cr.stroke(); poly(cr, &[(15.2, 16.2), (17.6, 13.8)], false); cr.stroke(); poly(cr, &[(17.6, 18.6), (19.8, 16.4)], false); cr.stroke(); }
        _ => { circle(cr, 12.0, 12.0, 8.6); cr.stroke(); }
    }
    cr.restore();
}

pub fn rounded_rect(cr: &Context, x: f64, y: f64, w: f64, h: f64, r: f64) {
    let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
    cr.new_sub_path();
    cr.arc(x + w - r, y + r, r, -PI / 2.0, 0.0);
    cr.arc(x + w - r, y + h - r, r, 0.0, PI / 2.0);
    cr.arc(x + r, y + h - r, r, PI / 2.0, PI);
    cr.arc(x + r, y + r, r, PI, 1.5 * PI);
    cr.close_path();
}

fn star_path(cr: &Context, cx: f64, cy: f64, outer: f64, inner: f64, n: usize) {
    let mut first = true;
    for i in 0..(n * 2) {
        let r = if i % 2 == 0 { outer } else { inner };
        let a = -PI / 2.0 + i as f64 * PI / n as f64;
        let (x, y) = (cx + r * a.cos(), cy + r * a.sin());
        if first { cr.move_to(x, y); first = false; } else { cr.line_to(x, y); }
    }
    cr.close_path();
}

/// 文字绘制：基于 Cairo 原生字体渲染，支持中英文按字换行、最多行数截断与省略号。
pub fn draw_text(cr: &Context, text: &str, x: f64, y: f64, w: f64, h: f64, size: f64, bold: bool, color: (f64, f64, f64, f64), align: TextAlign, max_lines: i32, ellipsize: bool) {
    cr.save();
    cr.select_font_face("Noto Sans CJK SC", cairo::FontSlant::Normal, if bold { cairo::FontWeight::Bold } else { cairo::FontWeight::Normal });
    cr.set_font_size(size);
    cr.set_source_rgba(color.0, color.1, color.2, color.3);
    let tw_of = |s: &str| cr.text_extents(s).map(|e| e.width()).unwrap_or(0.0);
    let mut lines: Vec<String> = Vec::new();
    for para in text.split('\n') {
        if w <= 0.0 || tw_of(para) <= w { lines.push(para.to_string()); continue; }
        let mut cur = String::new();
        for ch in para.chars() {
            let mut test = cur.clone(); test.push(ch);
            if !cur.is_empty() && tw_of(&test) > w {
                lines.push(cur); cur = String::new();
            }
            cur.push(ch);
        }
        if !cur.is_empty() || para.is_empty() { lines.push(cur); }
    }
    let maxl = if max_lines > 0 { max_lines as usize } else { usize::MAX };
    let truncated = lines.len() > maxl;
    if truncated { lines.truncate(maxl); }
    let line_h = size * 1.34;
    if truncated || (ellipsize && max_lines == 1) {
        if let Some(last) = lines.last_mut() {
            if tw_of(last) > w && w > 0.0 {
                let ell = "…";
                while last.chars().count() > 1 && tw_of(&format!("{}{}", last, ell)) > w { last.pop(); }
                last.push_str(ell);
            }
        }
    }
    let total = lines.len() as f64 * line_h;
    let top = if h > 0.0 { y + (h - total) / 2.0 } else { y };
    for (i, line) in lines.iter().enumerate() {
        let lw = tw_of(line);
        let ox = match align { TextAlign::Left => x, TextAlign::Center => x + (w - lw) / 2.0, TextAlign::Right => x + w - lw };
        let oy = top + i as f64 * line_h + size * 1.02;
        cr.move_to(ox, oy);
        let _ = cr.show_text(line);
    }
    cr.restore();
}

#[derive(Clone, Copy, PartialEq)]
pub enum TextAlign { Left, Center, Right }


/// 等宽字体绘制（JSON 预览 / 任务 ID）
pub fn draw_mono(cr: &Context, text: &str, x: f64, y: f64, size: f64, color: (f64, f64, f64, f64)) {
    cr.save();
    cr.select_font_face("DejaVu Sans Mono", cairo::FontSlant::Normal, cairo::FontWeight::Normal);
    cr.set_font_size(size);
    cr.set_source_rgba(color.0, color.1, color.2, color.3);
    cr.move_to(x, y);
    let _ = cr.show_text(text);
    cr.restore();
}
