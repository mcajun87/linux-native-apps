//! 用 egui Painter 直接绘制的矢量图标，不依赖图标字体或 emoji。
use eframe::egui::{self, Color32, Painter, Pos2, Rect, Shape, Stroke, Vec2};

fn p(rect: Rect, x: f32, y: f32) -> Pos2 {
    rect.min + Vec2::new(x * rect.width(), y * rect.height())
}

fn w(rect: Rect, k: f32) -> f32 {
    (rect.width() * k).max(1.4)
}

fn poly(painter: &Painter, rect: Rect, pts: &[(f32, f32)], color: Color32) {
    let v: Vec<Pos2> = pts.iter().map(|(x, y)| p(rect, *x, *y)).collect();
    painter.add(Shape::convex_polygon(v, color, Stroke::NONE));
}

fn line(painter: &Painter, rect: Rect, pts: &[(f32, f32)], color: Color32, k: f32) {
    let v: Vec<Pos2> = pts.iter().map(|(x, y)| p(rect, *x, *y)).collect();
    painter.add(Shape::line(v, Stroke::new(w(rect, k), color)));
}

fn rrect(painter: &Painter, rect: Rect, x: f32, y: f32, ww: f32, hh: f32, color: Color32, r: f32) {
    let r0 = Rect::from_min_size(p(rect, x, y), Vec2::new(ww * rect.width(), hh * rect.height()));
    painter.rect_filled(r0, egui::Rounding::same(r * rect.width()), color);
}

fn star_points(cx: f32, cy: f32, outer: f32, inner: f32) -> Vec<(f32, f32)> {
    let mut pts = Vec::with_capacity(10);
    for i in 0..10 {
        let r = if i % 2 == 0 { outer } else { inner };
        let ang = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::PI / 5.0;
        pts.push((cx + r * ang.cos(), cy + r * ang.sin()));
    }
    pts
}

pub fn star(painter: &Painter, rect: Rect, color: Color32, filled: bool) {
    let cx = 0.5;
    let cy = 0.54;
    let outer = 0.44;
    let inner = 0.19;
    let pts = star_points(cx, cy, outer, inner);
    if filled {
        for i in 0..5 {
            let o = pts[i * 2];
            let a = pts[(i * 2 + 9) % 10];
            let b = pts[(i * 2 + 1) % 10];
            poly(painter, rect, &[(cx, cy), o, a], color);
            poly(painter, rect, &[(cx, cy), o, b], color);
        }
    } else {
        let mut loop_pts = pts.clone();
        loop_pts.push(pts[0]);
        line(painter, rect, &loop_pts, color, 0.085);
    }
}

pub fn draw(painter: &Painter, name: &str, rect: Rect, color: Color32) {
    match name {
        "search" => {
            let c = p(rect, 0.43, 0.43);
            painter.circle_stroke(c, 0.27 * rect.width(), Stroke::new(w(rect, 0.1), color));
            line(painter, rect, &[(0.63, 0.63), (0.86, 0.86)], color, 0.1);
        }
        "compass" => {
            let c = p(rect, 0.5, 0.5);
            painter.circle_stroke(c, 0.38 * rect.width(), Stroke::new(w(rect, 0.09), color));
            poly(painter, rect, &[(0.66, 0.34), (0.57, 0.57), (0.34, 0.66), (0.43, 0.43)], color);
        }
        "grid" => {
            let s = 0.33;
            let r = 0.075;
            for (x, y) in [(0.12, 0.12), (0.55, 0.12), (0.12, 0.55), (0.55, 0.55)] {
                rrect(painter, rect, x, y, s, s, color, r);
            }
        }
        "swap" => {
            line(painter, rect, &[(0.14, 0.36), (0.84, 0.36)], color, 0.085);
            line(painter, rect, &[(0.66, 0.2), (0.86, 0.36), (0.66, 0.52)], color, 0.085);
            line(painter, rect, &[(0.86, 0.68), (0.16, 0.68)], color, 0.085);
            line(painter, rect, &[(0.34, 0.52), (0.14, 0.68), (0.34, 0.84)], color, 0.085);
        }
        "sparkle" => {
            poly(painter, rect, &[(0.46, 0.06), (0.57, 0.37), (0.88, 0.48), (0.57, 0.59), (0.46, 0.9), (0.35, 0.59), (0.04, 0.48), (0.35, 0.37)], color);
            poly(painter, rect, &[(0.80, 0.06), (0.84, 0.16), (0.94, 0.2), (0.84, 0.24), (0.80, 0.34), (0.76, 0.24), (0.66, 0.2), (0.76, 0.16)], color);
        }
        "chart" => {
            rrect(painter, rect, 0.14, 0.54, 0.15, 0.34, color, 0.04);
            rrect(painter, rect, 0.42, 0.34, 0.15, 0.54, color, 0.04);
            rrect(painter, rect, 0.70, 0.12, 0.15, 0.76, color, 0.04);
        }
        "book" => {
            line(painter, rect, &[(0.5, 0.28), (0.14, 0.2), (0.14, 0.76), (0.5, 0.84), (0.86, 0.76), (0.86, 0.2), (0.5, 0.28)], color, 0.085);
            line(painter, rect, &[(0.5, 0.28), (0.5, 0.84)], color, 0.085);
        }
        "heart" => {
            let r = 0.2 * rect.width();
            painter.circle_filled(p(rect, 0.31, 0.36), r, color);
            painter.circle_filled(p(rect, 0.69, 0.36), r, color);
            poly(painter, rect, &[(0.115, 0.45), (0.885, 0.45), (0.5, 0.88)], color);
        }
        "heart_o" => {
            let sw = Stroke::new(w(rect, 0.085), color);
            painter.circle_stroke(p(rect, 0.31, 0.36), 0.2 * rect.width(), sw);
            painter.circle_stroke(p(rect, 0.69, 0.36), 0.2 * rect.width(), sw);
            line(painter, rect, &[(0.115, 0.45), (0.5, 0.88), (0.885, 0.45)], color, 0.085);
        }
        "download" => {
            line(painter, rect, &[(0.5, 0.1), (0.5, 0.64)], color, 0.095);
            line(painter, rect, &[(0.28, 0.44), (0.5, 0.66), (0.72, 0.44)], color, 0.095);
            line(painter, rect, &[(0.14, 0.72), (0.14, 0.88), (0.86, 0.88), (0.86, 0.72)], color, 0.095);
        }
        "library" => {
            rrect(painter, rect, 0.14, 0.22, 0.13, 0.66, color, 0.04);
            rrect(painter, rect, 0.41, 0.12, 0.13, 0.76, color, 0.04);
            rrect(painter, rect, 0.68, 0.28, 0.13, 0.6, color, 0.04);
        }
        "gear" => {
            let c = p(rect, 0.5, 0.5);
            painter.circle_stroke(c, 0.19 * rect.width(), Stroke::new(w(rect, 0.1), color));
            for i in 0..8 {
                let ang = i as f32 * std::f32::consts::PI / 4.0;
                let a = p(rect, 0.5 + 0.27 * ang.cos(), 0.5 + 0.27 * ang.sin());
                let b = p(rect, 0.5 + 0.41 * ang.cos(), 0.5 + 0.41 * ang.sin());
                painter.line_segment([a, b], Stroke::new(w(rect, 0.11), color));
            }
        }
        "refresh" => {
            let c = p(rect, 0.5, 0.52);
            let r = 0.32 * rect.width();
            let mut pts = Vec::new();
            for i in 0..=24 {
                let ang = (-0.75 + i as f32 / 24.0 * 4.9) + 0.0;
                pts.push(Pos2::new(c.x + r * ang.cos(), c.y + r * ang.sin()));
            }
            painter.add(Shape::line(pts, Stroke::new(w(rect, 0.09), color)));
            // 箭头
            line(painter, rect, &[(0.62, 0.10), (0.80, 0.28), (0.56, 0.36)], color, 0.09);
        }
        "back" => {
            line(painter, rect, &[(0.64, 0.14), (0.28, 0.5), (0.64, 0.86)], color, 0.1);
        }
        "next" => {
            line(painter, rect, &[(0.36, 0.14), (0.72, 0.5), (0.36, 0.86)], color, 0.1);
        }
        "close" => {
            line(painter, rect, &[(0.2, 0.2), (0.8, 0.8)], color, 0.1);
            line(painter, rect, &[(0.8, 0.2), (0.2, 0.8)], color, 0.1);
        }
        "check" => {
            line(painter, rect, &[(0.16, 0.54), (0.4, 0.78), (0.86, 0.24)], color, 0.11);
        }
        "star" => star(painter, rect, color, true),
        "star_o" => star(painter, rect, color, false),
        "external" => {
            line(painter, rect, &[(0.52, 0.14), (0.86, 0.14), (0.86, 0.48)], color, 0.085);
            line(painter, rect, &[(0.84, 0.16), (0.48, 0.52)], color, 0.085);
            line(painter, rect, &[(0.70, 0.60), (0.70, 0.86), (0.14, 0.86), (0.14, 0.30), (0.40, 0.30)], color, 0.085);
        }
        "pause" => {
            rrect(painter, rect, 0.24, 0.16, 0.18, 0.68, color, 0.05);
            rrect(painter, rect, 0.58, 0.16, 0.18, 0.68, color, 0.05);
        }
        "play" => {
            poly(painter, rect, &[(0.26, 0.14), (0.84, 0.5), (0.26, 0.86)], color);
        }
        "trash" => {
            line(painter, rect, &[(0.14, 0.26), (0.86, 0.26)], color, 0.085);
            line(painter, rect, &[(0.38, 0.26), (0.42, 0.12), (0.58, 0.12), (0.62, 0.26)], color, 0.085);
            line(painter, rect, &[(0.22, 0.26), (0.28, 0.88), (0.72, 0.88), (0.78, 0.26)], color, 0.085);
        }
        "folder" => {
            poly(painter, rect, &[(0.1, 0.24), (0.42, 0.24), (0.52, 0.34), (0.9, 0.34), (0.9, 0.82), (0.1, 0.82)], color);
        }
        "shield" => {
            line(painter, rect, &[(0.5, 0.1), (0.84, 0.24), (0.84, 0.54), (0.5, 0.9), (0.16, 0.54), (0.16, 0.24), (0.5, 0.1)], color, 0.085);
            line(painter, rect, &[(0.33, 0.5), (0.46, 0.63), (0.68, 0.38)], color, 0.085);
        }
        "wifi" => {
            let c = p(rect, 0.5, 0.82);
            painter.circle_filled(c, 0.07 * rect.width(), color);
            for (k, r) in [(0.28f32, 0.085), (0.44, 0.08)] {
                let mut pts = Vec::new();
                for i in 0..=16 {
                    let ang = -std::f32::consts::FRAC_PI_2 + (i as f32 / 16.0 - 0.5) * 1.7;
                    pts.push(p(rect, 0.5 + k * ang.cos(), 0.82 + k * ang.sin()));
                }
                painter.add(Shape::line(pts, Stroke::new(w(rect, r), color)));
            }
        }
        "info" => {
            let c = p(rect, 0.5, 0.5);
            painter.circle_stroke(c, 0.38 * rect.width(), Stroke::new(w(rect, 0.085), color));
            painter.circle_filled(p(rect, 0.5, 0.3), 0.05 * rect.width(), color);
            line(painter, rect, &[(0.5, 0.46), (0.5, 0.72)], color, 0.09);
        }
        _ => {}
    }
}