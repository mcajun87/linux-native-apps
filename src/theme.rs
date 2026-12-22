//! 码仓配色：澎湃 4 骨架 + Material You 3 / M3 Expressive 色调与圆角规范；
//! 字体使用随包分发的开源思源黑体 CN Regular/Bold，并以 DejaVuSans 做后备。
use eframe::egui::{self, Color32, FontFamily, FontId, Stroke};

#[derive(Clone, Copy)]
pub struct Palette {
    pub dark: bool,
    pub bg: Color32,
    pub canvas: Color32,
    pub border: Color32,
    pub border_soft: Color32,
    pub fg: Color32,
    pub fg_muted: Color32,
    pub accent: Color32,
    pub accent_soft: Color32,
    pub green: Color32,
    pub green_soft: Color32,
    pub red: Color32,
    pub red_soft: Color32,
    pub yellow_soft: Color32,
    pub purple: Color32,
    pub card2: Color32,
}

fn c(rgb: (u8, u8, u8)) -> Color32 {
    Color32::from_rgb(rgb.0, rgb.1, rgb.2)
}

pub fn palette(dark: bool, accent_choice: &str) -> Palette {
    let mut p = if dark {
        Palette {
            dark: true,
            bg: c((0x14, 0x12, 0x18)),
            canvas: c((0x0f, 0x0d, 0x13)),
            border: c((0x49, 0x45, 0x4f)),
            border_soft: c((0x2b, 0x29, 0x30)),
            fg: c((0xe6, 0xe0, 0xe9)),
            fg_muted: c((0xca, 0xc4, 0xd0)),
            accent: c((0x8a, 0x70, 0xd6)),
            accent_soft: c((0x4f, 0x37, 0x8b)),
            green: c((0x6d, 0xd5, 0x8c)),
            green_soft: c((0x0a, 0x38, 0x18)),
            red: c((0xff, 0xb4, 0xab)),
            red_soft: c((0x69, 0x00, 0x05)),
            yellow_soft: c((0x3b, 0x2f, 0x00)),
            purple: c((0xef, 0xb8, 0xc8)),
            card2: c((0x21, 0x1f, 0x26)),
        }
    } else {
        Palette {
            dark: false,
            bg: c((0xfe, 0xf7, 0xff)),
            canvas: c((0xf7, 0xf2, 0xfa)),
            border: c((0xca, 0xc4, 0xd0)),
            border_soft: c((0xe7, 0xe0, 0xec)),
            fg: c((0x1d, 0x1b, 0x20)),
            fg_muted: c((0x49, 0x45, 0x4f)),
            accent: c((0x67, 0x50, 0xa4)),
            accent_soft: c((0xea, 0xdd, 0xff)),
            green: c((0x14, 0x6c, 0x2e)),
            green_soft: c((0xc4, 0xee, 0xd0)),
            red: c((0xba, 0x1a, 0x1a)),
            red_soft: c((0xff, 0xda, 0xd6)),
            yellow_soft: c((0xff, 0xf8, 0xc5)),
            purple: c((0x7d, 0x52, 0x60)),
            card2: c((0xf3, 0xed, 0xf7)),
        }
    };
    match accent_choice {
        "green" => {
            p.accent = if dark { c((0x6d, 0xd5, 0x8c)) } else { c((0x2e, 0x6d, 0x40)) };
            p.accent_soft = if dark { c((0x0a, 0x38, 0x18)) } else { c((0xcc, 0xf2, 0xd8)) };
        }
        "purple" => {
            p.accent = if dark { c((0x9a, 0x82, 0xdb)) } else { c((0x67, 0x50, 0xa4)) };
            p.accent_soft = if dark { c((0x4f, 0x37, 0x8b)) } else { c((0xea, 0xdd, 0xff)) };
        }
        "orange" => {
            p.accent = if dark { c((0xd9, 0x8a, 0x4e)) } else { c((0x8b, 0x50, 0x00)) };
            p.accent_soft = if dark { c((0x3b, 0x25, 0x08)) } else { c((0xff, 0xdc, 0xbe)) };
        }
        "blue" => {
            p.accent = if dark { c((0x9e, 0xc3, 0xff)) } else { c((0x2f, 0x5f, 0x9e)) };
            p.accent_soft = if dark { c((0x1b, 0x2d, 0x4a)) } else { c((0xd6, 0xe4, 0xff)) };
        }
        _ => {}
    }
    p
}

pub fn bold_family() -> FontFamily {
    FontFamily::Name("bold".into())
}

pub fn txt(s: impl Into<String>, size: f32, color: Color32, bold: bool) -> egui::RichText {
    let f = if bold { bold_family() } else { FontFamily::Proportional };
    egui::RichText::new(s.into()).font(FontId::new(size, f)).color(color)
}

pub fn mono(s: impl Into<String>, size: f32, color: Color32) -> egui::RichText {
    egui::RichText::new(s.into()).font(FontId::new(size, FontFamily::Monospace)).color(color)
}

pub fn setup_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert("sj_reg".into(), egui::FontData::from_static(include_bytes!("../assets/SourceHanSansCN-Regular.otf")).into());
    fonts.font_data.insert("sj_bold".into(), egui::FontData::from_static(include_bytes!("../assets/SourceHanSansCN-Bold.otf")).into());
    fonts.font_data.insert("fallback".into(), egui::FontData::from_static(include_bytes!("../assets/DejaVuSans.ttf")).into());
    let prop = fonts.families.entry(egui::FontFamily::Proportional).or_default();
    prop.insert(0, "sj_reg".into());
    prop.insert(1, "fallback".into());
    let mono = fonts.families.entry(egui::FontFamily::Monospace).or_default();
    mono.push("fallback".into());
    mono.push("sj_reg".into());
    let prop_list = fonts.families.entry(egui::FontFamily::Proportional).or_default().clone();
    let mut bold_list: Vec<String> = vec!["sj_bold".into(), "sj_reg".into(), "fallback".into()];
    for f in prop_list {
        if !bold_list.contains(&f) {
            bold_list.push(f);
        }
    }
    fonts.families.insert(egui::FontFamily::Name("bold".into()), bold_list);
    ctx.set_fonts(fonts);
}

pub fn apply_visuals(ctx: &egui::Context, p: &Palette) {
    let mut v = if p.dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    v.override_text_color = Some(p.fg);
    v.panel_fill = p.bg;
    v.window_fill = p.card();
    v.extreme_bg_color = p.canvas;
    v.faint_bg_color = p.card2;
    v.window_stroke = Stroke::new(1.0, p.border);
    v.window_rounding = egui::Rounding::same(24.0);
    v.selection.bg_fill = p.accent_soft;
    v.selection.stroke = Stroke::new(1.0, p.accent);
    v.hyperlink_color = p.accent;
    let r = egui::Rounding::same(16.0);
    v.widgets.noninteractive.bg_fill = p.card();
    v.widgets.noninteractive.weak_bg_fill = p.card();
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.border);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, p.fg);
    v.widgets.noninteractive.rounding = r;
    v.widgets.inactive.bg_fill = p.card();
    v.widgets.inactive.weak_bg_fill = p.card();
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, p.border);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, p.fg);
    v.widgets.inactive.rounding = r;
    v.widgets.hovered.bg_fill = p.card2;
    v.widgets.hovered.weak_bg_fill = p.card2;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, p.accent);
    v.widgets.hovered.fg_stroke = Stroke::new(1.0, p.fg);
    v.widgets.hovered.rounding = r;
    v.widgets.active.bg_fill = p.accent_soft;
    v.widgets.active.weak_bg_fill = p.accent_soft;
    v.widgets.active.bg_stroke = Stroke::new(1.0, p.accent);
    v.widgets.active.fg_stroke = Stroke::new(1.0, p.fg);
    v.widgets.active.rounding = r;
    v.widgets.open.bg_fill = p.card2;
    v.widgets.open.weak_bg_fill = p.card2;
    v.widgets.open.bg_stroke = Stroke::new(1.0, p.accent);
    v.widgets.open.fg_stroke = Stroke::new(1.0, p.fg);
    v.widgets.open.rounding = r;
    v.popup_shadow = egui::epaint::Shadow::NONE;
    v.window_shadow = egui::epaint::Shadow::NONE;
    ctx.set_visuals(v);
    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = egui::vec2(10.0, 10.0);
    style.spacing.button_padding = egui::vec2(14.0, 7.0);
    style.spacing.scroll.bar_width = 8.0;
    ctx.set_style(style);
}

impl Palette {
    pub fn card(&self) -> Color32 {
        self.bg
    }
}
