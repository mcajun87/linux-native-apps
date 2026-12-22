use crate::model::{AccentScheme, BuiltinThemeId, Palette, ThemeModePref};
use gtk::prelude::*;

#[derive(Clone, Copy, Debug)]
pub struct ResolvedTheme {
    pub palette: Palette,
    pub accent: u32,
    pub accent_fg: u32,
    pub preset: BuiltinThemeId,
    pub dark: bool,
}

pub fn hex(c: u32) -> String { format!("#{:06X}", c & 0xFFFFFF) }
pub fn rgb(c: u32) -> (u8, u8, u8) { (((c >> 16) & 0xFF) as u8, ((c >> 8) & 0xFF) as u8, (c & 0xFF) as u8) }
pub fn rgba(c: u32, a: f32) -> String { let (r, g, b) = rgb(c); format!("rgba({}, {}, {}, {:.2})", r, g, b, a.clamp(0.0, 1.0)) }
pub fn contrast_fg(c: u32) -> u32 {
    let (r, g, b) = rgb(c);
    let lin = |v: u8| { let x = v as f32 / 255.0; if x <= 0.03928 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) } };
    if 0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b) > 0.5 { 0x111827 } else { 0xFFFFFF }
}

pub fn system_prefers_dark() -> bool {
    if let Ok(v) = std::env::var("FLUXDOWN_FORCE_DARK") { if v == "1" { return true; } if v == "0" { return false; } }
    gtk::Settings::default().map(|s| s.is_gtk_application_prefer_dark_theme()).unwrap_or(false)
}

pub fn resolve(mode: ThemeModePref, preset: &str, accent: AccentScheme) -> ResolvedTheme {
    let dark = match mode { ThemeModePref::Dark => true, ThemeModePref::Light => false, ThemeModePref::System => system_prefers_dark() };
    let id = if preset != "auto" { BuiltinThemeId::parse(preset).filter(|p| p.dark() == dark) } else { None }.unwrap_or_else(|| BuiltinThemeId::default_for(dark));
    let mut palette = id.palette();
    let accent_color = if accent == AccentScheme::Blue && matches!(id, BuiltinThemeId::Nord | BuiltinThemeId::WarmLight) { palette.accent } else { accent.color() };
    let accent_fg = if accent_color == palette.accent { palette.accent_foreground.unwrap_or_else(|| contrast_fg(accent_color)) } else { contrast_fg(accent_color) };
    palette.accent = accent_color;
    ResolvedTheme { palette, accent: accent_color, accent_fg, preset: id, dark }
}

pub fn build_css(t: &ResolvedTheme) -> String {
    let p = &t.palette;
    let bg = hex(p.background); let s1 = hex(p.surface1); let s2 = hex(p.surface2);
    let text = hex(p.text_primary); let muted = hex(p.text_secondary); let border = hex(p.border);
    let accent = hex(t.accent); let accent_fg = hex(t.accent_fg);
    let error = hex(p.error); let success = hex(p.success); let warning = hex(p.warning); let info = hex(p.info);
    let accent_soft = rgba(t.accent, if p.dark { 0.18 } else { 0.12 });
    let success_soft = rgba(p.success, if p.dark { 0.17 } else { 0.12 });
    let warning_soft = rgba(p.warning, if p.dark { 0.17 } else { 0.13 });
    let error_soft = rgba(p.error, if p.dark { 0.17 } else { 0.12 });
    let info_soft = rgba(p.info, if p.dark { 0.17 } else { 0.12 });
    let hover = if p.dark { rgba(0xFFFFFF, 0.07) } else { rgba(0x000000, 0.05) };
    let selection = rgba(t.accent, if p.dark { 0.28 } else { 0.18 });
    format!(r#"
* {{ outline-color: {accent}; }}
window.app-window, .app-window {{ background-color: {bg}; color: {text}; font-family: "Noto Sans CJK SC", "Source Han Sans SC", "Microsoft YaHei", "DejaVu Sans", sans-serif; font-size: 13px; }}
label {{ color: {text}; }}
.muted {{ color: {muted}; }}
.tiny {{ font-size: 11px; }}
.small {{ font-size: 12px; }}
.bold {{ font-weight: 700; }}
.extra-bold {{ font-weight: 800; }}
.mono {{ font-family: "DejaVu Sans Mono", "Noto Sans Mono", monospace; }}
.accent-text {{ color: {accent}; }}
.error-text {{ color: {error}; }}
.success-text {{ color: {success}; }}
.warning-text {{ color: {warning}; }}
.header {{ background-color: {s1}; border-bottom: 1px solid {border}; padding: 0px 16px; min-height: 64px; }}
.brand-title {{ font-size: 19px; font-weight: 800; }}
.brand-sub {{ font-size: 11px; color: {muted}; }}
.page-title {{ font-size: 22px; font-weight: 800; }}
.page-sub {{ font-size: 12px; color: {muted}; }}
.section-title {{ font-size: 14px; font-weight: 700; }}
.card {{ background-color: {s1}; border: 1px solid {border}; border-radius: 12px; }}
.card-pad {{ padding: 14px 16px; }}
.rail {{ background-color: {s1}; border-right: 1px solid {border}; padding: 12px 10px; }}
.nav-btn {{ background-color: transparent; background-image: none; border: none; border-radius: 10px; padding: 10px 12px; box-shadow: none; text-shadow: none; color: {text}; }}
.nav-btn:hover {{ background-color: {hover}; }}
.nav-btn.active {{ background-color: {accent_soft}; color: {accent}; font-weight: 700; }}
.nav-btn.active label {{ color: {accent}; font-weight: 700; }}
.nav-badge {{ background-color: {s2}; color: {muted}; border-radius: 999px; padding: 1px 8px; font-size: 11px; font-weight: 600; }}
.nav-btn.active .nav-badge {{ background-color: {accent}; color: {accent_fg}; }}
.rail-footer {{ background-color: {s2}; border-radius: 12px; padding: 12px; }}
button {{ background-color: {s2}; background-image: none; color: {text}; border: 1px solid {border}; border-radius: 8px; padding: 7px 12px; box-shadow: none; text-shadow: none; -gtk-icon-shadow: none; }}
button:hover {{ background-color: {hover}; border-color: {accent}; }}
button:active {{ background-color: {accent_soft}; }}
button:disabled {{ opacity: 0.45; }}
button label {{ color: {text}; }}
.primary-btn {{ background-color: {accent}; background-image: none; color: {accent_fg}; border-color: {accent}; font-weight: 700; padding: 8px 16px; }}
.primary-btn:hover {{ background-color: {accent}; background-image: none; border-color: {accent}; }}
.primary-btn label {{ color: {accent_fg}; font-weight: 700; }}
.ghost-btn {{ background-color: transparent; background-image: none; border: 1px solid {border}; }}
.ghost-btn:hover {{ background-color: {hover}; }}
.danger-btn {{ background-color: transparent; background-image: none; border: 1px solid {border}; color: {error}; }}
.danger-btn label {{ color: {error}; }}
.danger-btn:hover {{ background-color: {error_soft}; border-color: {error}; }}
.icon-btn {{ padding: 5px 9px; min-width: 0; }}
.small-btn {{ padding: 4px 10px; font-size: 12px; border-radius: 7px; }}
.small-btn label {{ font-size: 12px; }}
.pill-btn {{ border-radius: 999px; padding: 4px 13px; }}
.filter-chip {{ background-color: transparent; background-image: none; border: 1px solid {border}; border-radius: 999px; padding: 5px 15px; }}
.filter-chip:hover {{ background-color: {hover}; }}
.filter-chip.active {{ background-color: {accent}; background-image: none; border-color: {accent}; }}
.filter-chip.active label {{ color: {accent_fg}; font-weight: 700; }}
.chip {{ border-radius: 999px; padding: 2px 9px; font-size: 11px; font-weight: 700; }}
.status-downloading {{ background-color: {accent_soft}; color: {accent}; }}
.status-completed {{ background-color: {success_soft}; color: {success}; }}
.status-paused {{ background-color: {s2}; color: {muted}; }}
.status-failed {{ background-color: {error_soft}; color: {error}; }}
.status-queued {{ background-color: {warning_soft}; color: {warning}; }}
.tag {{ background-color: {s2}; color: {muted}; border-radius: 6px; padding: 1px 7px; font-size: 11px; }}
.cat-chip {{ background-color: {accent_soft}; color: {accent}; }}
.kind-chip {{ background-color: {info_soft}; color: {info}; }}
.task-row {{ background-color: {s1}; border: 1px solid {border}; border-radius: 12px; padding: 12px 14px; }}
.task-row:hover {{ border-color: {accent}; }}
.task-row.selected {{ border-color: {accent}; background-color: {selection}; }}
.task-name {{ font-weight: 700; font-size: 14px; }}
.task-meta {{ font-size: 11px; color: {muted}; }}
.detail-panel {{ background-color: {s1}; border-left: 1px solid {border}; }}
.meta-key {{ color: {muted}; font-size: 12px; }}
.meta-val {{ font-weight: 600; font-size: 12px; }}
.code-box {{ background-color: {s2}; border-radius: 8px; padding: 8px 10px; font-family: "DejaVu Sans Mono", monospace; font-size: 11px; color: {text}; }}
.callout-error {{ background-color: {error_soft}; border: 1px solid {error}; border-radius: 8px; padding: 8px 10px; color: {error}; }}
.callout-warn {{ background-color: {warning_soft}; border: 1px solid {warning}; border-radius: 8px; padding: 8px 10px; color: {warning}; }}
.callout-info {{ background-color: {info_soft}; border: 1px solid {info}; border-radius: 8px; padding: 8px 10px; color: {info}; }}
.callout-success {{ background-color: {success_soft}; border: 1px solid {success}; border-radius: 8px; padding: 8px 10px; color: {success}; }}
entry {{ background-color: {s2}; color: {text}; border: 1px solid {border}; border-radius: 8px; padding: 7px 10px; caret-color: {accent}; }}
entry:focus {{ border-color: {accent}; }}
entry selection {{ background-color: {accent}; color: {accent_fg}; }}
textview {{ background-color: {s2}; color: {text}; border-radius: 8px; }}
textview text {{ background-color: {s2}; color: {text}; }}
textview text selection {{ background-color: {accent}; color: {accent_fg}; }}
spinbutton {{ background-color: {s2}; color: {text}; border: 1px solid {border}; border-radius: 8px; }}
spinbutton entry {{ border: none; background-color: transparent; border-radius: 0; }}
spinbutton button {{ border: none; background-color: transparent; padding: 0 6px; border-radius: 0; }}
combobox button {{ border-radius: 8px; }}
combobox arrow {{ color: {muted}; }}
checkbutton {{ background-image: none; box-shadow: none; }}
checkbutton check {{ background-color: {s2}; border: 1px solid {border}; border-radius: 5px; -gtk-icon-source: none; color: {accent_fg}; }}
checkbutton check:checked {{ background-color: {accent}; border-color: {accent}; -gtk-icon-source: -gtk-icontheme("object-select-symbolic"); }}
switch {{ background-image: none; box-shadow: none; background-color: {s2}; border: 1px solid {border}; border-radius: 999px; }}
switch:checked {{ background-color: {accent}; border-color: {accent}; }}
switch slider {{ background-color: {text}; border-radius: 999px; border: none; min-width: 18px; min-height: 18px; }}
switch:checked slider {{ background-color: {accent_fg}; }}
dialog {{ background-color: {bg}; }}
dialog label {{ color: {text}; }}
.dialog-root {{ background-color: {bg}; color: {text}; padding: 18px 20px; }}
.dialog-title {{ font-size: 19px; font-weight: 800; }}
.dialog-sub {{ font-size: 12px; color: {muted}; }}
.hint {{ font-size: 11px; color: {muted}; }}
.form-label {{ font-size: 12px; font-weight: 600; color: {text}; }}
.theme-card {{ background-color: {s1}; border: 1px solid {border}; border-radius: 12px; padding: 10px; }}
.theme-card.active {{ border: 2px solid {accent}; }}
.theme-name {{ font-weight: 700; font-size: 13px; }}
.theme-desc {{ font-size: 11px; color: {muted}; }}
.segmented {{ background-color: {s2}; border-radius: 10px; padding: 3px; }}
.segmented button {{ background-color: transparent; background-image: none; border: none; box-shadow: none; border-radius: 8px; padding: 6px 14px; }}
.segmented button.active {{ background-color: {accent}; background-image: none; }}
.segmented button.active label {{ color: {accent_fg}; font-weight: 700; }}
.empty-title {{ font-size: 17px; font-weight: 700; }}
.empty-sub {{ font-size: 12px; color: {muted}; }}
.toast {{ background-color: {s2}; border: 1px solid {border}; border-radius: 999px; padding: 8px 20px; font-weight: 600; }}
.toast-success {{ border-color: {success}; color: {success}; }}
.toast-error {{ border-color: {error}; color: {error}; }}
separator {{ background-color: {border}; min-height: 1px; min-width: 1px; }}
scrollbar {{ background-color: transparent; }}
scrollbar slider {{ background-color: {border}; border-radius: 999px; min-width: 6px; min-height: 6px; }}
scrollbar slider:hover {{ background-color: {muted}; }}
progressbar trough {{ background-color: {s2}; border-radius: 999px; min-height: 6px; }}
progressbar progress {{ background-color: {accent}; border-radius: 999px; min-height: 6px; }}
tooltip {{ background-color: {s2}; color: {text}; border: 1px solid {border}; }}
popover {{ background-color: {s1}; color: {text}; border: 1px solid {border}; border-radius: 10px; }}
popover modelbutton:hover {{ background-color: {hover}; }}
menuitem:hover {{ background-color: {hover}; }}
"#)
}

pub fn apply_theme(t: &ResolvedTheme) {
    let css = build_css(t);
    let provider = gtk::CssProvider::new();
    if let Err(e) = provider.load_from_data(css.as_bytes()) {
        eprintln!("CSS load error: {e}");
        let _ = std::fs::write("/tmp/fluxdown_css_error.txt", format!("{e}\n\n{css}"));
    }
    if let Some(screen) = gdk::Screen::default() {
        gtk::StyleContext::add_provider_for_screen(&screen, &provider, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION + 10);
    }
}
