//! Jithub 配色与字体：浅色/深色两套 Material 风格色板，思源黑体 CN Regular/Bold。
use eframe::egui::{self, Color32, FontFamily, FontId, Stroke};

#[derive(Clone, Copy)]
pub struct Palette {
    pub dark: bool,
    pub bg: Color32,
    pub sidebar: Color32,
    pub card: Color32,
    pub card2: Color32,
    pub border: Color32,
    pub text: Color32,
    pub text2: Color32,
    pub muted: Color32,
    pub accent: Color32,
    pub accent_soft: Color32,
    pub green: Color32,
    pub red: Color32,
    pub warn: Color32,
}

pub fn palette(dark: bool) -> Palette {
    if dark {
        Palette {
            dark: true,
            bg: Color32::from_rgb(0x0d, 0x11, 0x17),
            sidebar: Color32::from_rgb(0x0a, 0x0e, 0x14),
            card: Color32::from_rgb(0x16, 0x1c, 0x26),
            card2: Color32::from_rgb(0x1c, 0x24, 0x32),
            border: Color32::from_rgb(0x23, 0x2c, 0x3b),
            text: Color32::from_rgb(0xe8, 0xee, 0xf7),
            text2: Color32::from_rgb(0xa9, 0xb4, 0xc4),
            muted: Color32::from_rgb(0x7d, 0x8a, 0x9c),
            accent: Color32::from_rgb(0x4b, 0x86, 0xff),
            accent_soft: Color32::from_rgb(0x1a, 0x2a, 0x4d),
            green: Color32::from_rgb(0x22, 0xc5, 0x5e),
            red: Color32::from_rgb(0xff, 0x6b, 0x6b),
            warn: Color32::from_rgb(0xf5, 0x9e, 0x0b),
        }
    } else {
        Palette {
            dark: false,
            bg: Color32::from_rgb(0xf4, 0xf6, 0xfb),
            sidebar: Color32::from_rgb(0xed, 0xf1, 0xf8),
            card: Color32::from_rgb(0xff, 0xff, 0xff),
            card2: Color32::from_rgb(0xf0, 0xf3, 0xf9),
            border: Color32::from_rgb(0xe3, 0xe8, 0xf1),
            text: Color32::from_rgb(0x10, 0x18, 0x28),
            text2: Color32::from_rgb(0x47, 0x54, 0x67),
            muted: Color32::from_rgb(0x7c, 0x87, 0x98),
            accent: Color32::from_rgb(0x2f, 0x6b, 0xff),
            accent_soft: Color32::from_rgb(0xe6, 0xee, 0xff),
            green: Color32::from_rgb(0x16, 0xa3, 0x4a),
            red: Color32::from_rgb(0xe5, 0x48, 0x4d),
            warn: Color32::from_rgb(0xd9, 0x77, 0x06),
        }
    }
}

pub fn bold_family() -> FontFamily {
    FontFamily::Name("bold".into())
}

pub fn regular(size: f32, color: Color32) -> egui::RichText {
    egui::RichText::new("").size(size).color(color)
}

pub fn txt(s: impl Into<String>, size: f32, color: Color32, bold: bool) -> egui::RichText {
    let f = if bold { bold_family() } else { FontFamily::Proportional };
    egui::RichText::new(s.into()).font(FontId::new(size, f)).color(color)
}

pub fn apply_visuals(ctx: &egui::Context, p: &Palette) {
    let mut v = if p.dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    v.override_text_color = Some(p.text);
    v.panel_fill = p.bg;
    v.window_fill = p.card;
    v.extreme_bg_color = p.card2;
    v.faint_bg_color = p.card2;
    v.window_stroke = Stroke::new(1.0, p.border);
    v.selection.bg_fill = p.accent_soft;
    v.selection.stroke = Stroke::new(1.0, p.accent);
    v.hyperlink_color = p.accent;
    let r = egui::Rounding::same(8.0);
    v.widgets.noninteractive.bg_fill = p.card;
    v.widgets.noninteractive.weak_bg_fill = p.card;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.border);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, p.text2);
    v.widgets.noninteractive.rounding = r;
    v.widgets.inactive.bg_fill = p.card;
    v.widgets.inactive.weak_bg_fill = p.card;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, p.border);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, p.text);
    v.widgets.inactive.rounding = r;
    v.widgets.hovered.bg_fill = p.card2;
    v.widgets.hovered.weak_bg_fill = p.card2;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, p.accent);
    v.widgets.hovered.fg_stroke = Stroke::new(1.0, p.text);
    v.widgets.hovered.rounding = r;
    v.widgets.active.bg_fill = p.accent_soft;
    v.widgets.active.weak_bg_fill = p.accent_soft;
    v.widgets.active.bg_stroke = Stroke::new(1.0, p.accent);
    v.widgets.active.fg_stroke = Stroke::new(1.0, p.text);
    v.widgets.active.rounding = r;
    v.widgets.open.bg_fill = p.card2;
    v.widgets.open.weak_bg_fill = p.card2;
    v.widgets.open.bg_stroke = Stroke::new(1.0, p.accent);
    v.widgets.open.fg_stroke = Stroke::new(1.0, p.text);
    v.widgets.open.rounding = r;
    v.popup_shadow = egui::epaint::Shadow::NONE;
    v.window_shadow = egui::epaint::Shadow::NONE;
    ctx.set_visuals(v);
    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = egui::vec2(8.0, 8.0);
    style.spacing.button_padding = egui::vec2(10.0, 5.0);
    style.spacing.combo_width = 150.0;
    style.spacing.scroll.bar_width = 8.0;
    ctx.set_style(style);
}