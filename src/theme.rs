//! 码仓配色（照抄上游 CSS 变量）与字体：思源黑体 CN Regular/Bold + egui 默认字体回退。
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
            bg: c((0x0d, 0x11, 0x17)),
            canvas: c((0x01, 0x04, 0x09)),
            border: c((0x30, 0x36, 0x3d)),
            border_soft: c((0x21, 0x26, 0x2d)),
            fg: c((0xe6, 0xed, 0xf3)),
            fg_muted: c((0x8b, 0x94, 0x9e)),
            accent: c((0x44, 0x93, 0xf8)),
            accent_soft: c((0x12, 0x1d, 0x2f)),
            green: c((0x3f, 0xb9, 0x50)),
            green_soft: c((0x0f, 0x24, 0x17)),
            red: c((0xf8, 0x51, 0x49)),
            red_soft: c((0x2d, 0x12, 0x14)),
            yellow_soft: c((0x22, 0x1d, 0x05)),
            purple: c((0xa3, 0x71, 0xf7)),
            card2: c((0x16, 0x1b, 0x22)),
        }
    } else {
        Palette {
            dark: false,
            bg: c((0xff, 0xff, 0xff)),
            canvas: c((0xf6, 0xf8, 0xfa)),
            border: c((0xd0, 0xd7, 0xde)),
            border_soft: c((0xe6, 0xea, 0xef)),
            fg: c((0x1f, 0x23, 0x28)),
            fg_muted: c((0x59, 0x63, 0x6e)),
            accent: c((0x09, 0x69, 0xda)),
            accent_soft: c((0xdd, 0xf4, 0xff)),
            green: c((0x1a, 0x7f, 0x37)),
            green_soft: c((0xda, 0xfb, 0xe1)),
            red: c((0xcf, 0x22, 0x2e)),
            red_soft: c((0xff, 0xeb, 0xe9)),
            yellow_soft: c((0xff, 0xf8, 0xc5)),
            purple: c((0x82, 0x50, 0xdf)),
            card2: c((0xf3, 0xf5, 0xf8)),
        }
    };
    match accent_choice {
        "green" => {
            p.accent = if dark { c((0x3f, 0xb9, 0x50)) } else { c((0x1a, 0x7f, 0x37)) };
            p.accent_soft = if dark { c((0x0f, 0x24, 0x17)) } else { c((0xda, 0xfb, 0xe1)) };
        }
        "purple" => {
            p.accent = if dark { c((0xa3, 0x71, 0xf7)) } else { c((0x82, 0x50, 0xdf)) };
            p.accent_soft = if dark { c((0x23, 0x1b, 0x36)) } else { c((0xf3, 0xee, 0xff)) };
        }
        "orange" => {
            p.accent = if dark { c((0xf0, 0x88, 0x3e)) } else { c((0xbc, 0x4c, 0x00)) };
            p.accent_soft = if dark { c((0x2b, 0x1c, 0x10)) } else { c((0xff, 0xf1, 0xe0)) };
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
    v.window_rounding = egui::Rounding::same(12.0);
    v.selection.bg_fill = p.accent_soft;
    v.selection.stroke = Stroke::new(1.0, p.accent);
    v.hyperlink_color = p.accent;
    let r = egui::Rounding::same(8.0);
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
    style.spacing.item_spacing = egui::vec2(8.0, 8.0);
    style.spacing.button_padding = egui::vec2(10.0, 5.0);
    style.spacing.scroll.bar_width = 8.0;
    ctx.set_style(style);
}

impl Palette {
    pub fn card(&self) -> Color32 {
        self.bg
    }
}
