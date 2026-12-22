//! 六套主题（与上游 lib/theme.tsx + styles/global.css 的 CSS 变量一一对应）
#[derive(Clone, Copy, PartialEq)]
pub enum ThemeKey { Grape, Mint, Ocean, Ember, Day, Cream }

pub struct Palette {
    pub key: ThemeKey, pub name: &'static str, pub desc: &'static str, pub is_light: bool,
    pub bg0: &'static str, pub bg1: &'static str, pub bg2: &'static str, pub bg3: &'static str,
    pub glass: &'static str, pub glass2: &'static str, pub glass_hover: &'static str,
    pub stroke: &'static str, pub stroke_strong: &'static str,
    pub text: &'static str, pub text2: &'static str, pub text3: &'static str,
    pub brand: &'static str, pub brand2: &'static str, pub brand_soft: &'static str,
    pub brand_grad_a: &'static str, pub brand_grad_b: &'static str, pub brand_fg: &'static str,
    pub mint: &'static str, pub danger: &'static str, pub success: &'static str,
    pub app_a: &'static str, pub app_b: &'static str, pub app_c: &'static str,
    pub panel_a: &'static str, pub panel_b: &'static str,
    pub bar: &'static str,
}

pub const THEMES: [Palette; 6] = [
    Palette { key: ThemeKey::Grape, name: "紫夜", desc: "深紫 + 柚子黄", is_light: false,
        bg0: "#161020", bg1: "#1e1629", bg2: "#271d33", bg3: "#32253f",
        glass: "rgba(255,255,255,0.055)", glass2: "rgba(255,255,255,0.085)", glass_hover: "rgba(255,255,255,0.12)",
        stroke: "rgba(255,255,255,0.09)", stroke_strong: "rgba(255,255,255,0.18)",
        text: "#f4f0f9", text2: "#b6acc4", text3: "#7e738d",
        brand: "#ffc93c", brand2: "#ff9f43", brand_soft: "rgba(255,201,60,0.16)",
        brand_grad_a: "#ffd75e", brand_grad_b: "#ff9f43", brand_fg: "#2b1a00",
        mint: "#63d8c6", danger: "#ff6f6f", success: "#65d98f",
        app_a: "#1a1226", app_b: "#161020", app_c: "#120d1b", panel_a: "#2a2037", panel_b: "#201827",
        bar: "rgba(28,20,38,0.82)" },
    Palette { key: ThemeKey::Mint, name: "青绿", desc: "墨绿 + 青绿", is_light: false,
        bg0: "#0b1a18", bg1: "#0f2320", bg2: "#132f2a", bg3: "#1a3d37",
        glass: "rgba(180,255,238,0.06)", glass2: "rgba(180,255,238,0.095)", glass_hover: "rgba(180,255,238,0.14)",
        stroke: "rgba(180,255,238,0.1)", stroke_strong: "rgba(180,255,238,0.2)",
        text: "#edf9f5", text2: "#a5c6bd", text3: "#6d8f88",
        brand: "#3ee0b0", brand2: "#14b48c", brand_soft: "rgba(62,224,176,0.15)",
        brand_grad_a: "#6ef3c9", brand_grad_b: "#14b48c", brand_fg: "#04221b",
        mint: "#8fe8ff", danger: "#ff8080", success: "#57e39b",
        app_a: "#0d2420", app_b: "#0b1a18", app_c: "#08120f", panel_a: "#14302b", panel_b: "#0e211e",
        bar: "rgba(14,34,30,0.84)" },
    Palette { key: ThemeKey::Ocean, name: "深海", desc: "深蓝 + 亮蓝", is_light: false,
        bg0: "#0a111c", bg1: "#0e1725", bg2: "#122032", bg3: "#182a40",
        glass: "rgba(150,200,255,0.055)", glass2: "rgba(150,200,255,0.085)", glass_hover: "rgba(150,200,255,0.12)",
        stroke: "rgba(150,200,255,0.1)", stroke_strong: "rgba(150,200,255,0.2)",
        text: "#eef5fd", text2: "#a6bdd6", text3: "#6f8399",
        brand: "#4fa8ff", brand2: "#2f7fd8", brand_soft: "rgba(79,168,255,0.16)",
        brand_grad_a: "#6fbcff", brand_grad_b: "#2f7fd8", brand_fg: "#04152b",
        mint: "#5ce0d0", danger: "#ff7b7b", success: "#57e39b",
        app_a: "#0f1c2e", app_b: "#0a111c", app_c: "#070c14", panel_a: "#14243a", panel_b: "#0d1826",
        bar: "rgba(10,22,36,0.85)" },
    Palette { key: ThemeKey::Ember, name: "落日", desc: "暖棕 + 落日橙", is_light: false,
        bg0: "#17100d", bg1: "#211610", bg2: "#2b1d16", bg3: "#38271d",
        glass: "rgba(255,220,190,0.055)", glass2: "rgba(255,220,190,0.085)", glass_hover: "rgba(255,220,190,0.12)",
        stroke: "rgba(255,220,190,0.1)", stroke_strong: "rgba(255,220,190,0.2)",
        text: "#fbf2ea", text2: "#cbb2a0", text3: "#93796a",
        brand: "#e8722f", brand2: "#c8551c", brand_soft: "rgba(232,114,47,0.18)",
        brand_grad_a: "#ff9250", brand_grad_b: "#c8551c", brand_fg: "#220d02",
        mint: "#ffcc7a", danger: "#ff7373", success: "#7fd98f",
        app_a: "#241812", app_b: "#17100d", app_c: "#0f0a08", panel_a: "#2e2018", panel_b: "#1d1410",
        bar: "rgba(26,17,13,0.86)" },
    Palette { key: ThemeKey::Day, name: "晨光", desc: "浅灰紫 + 紫", is_light: true,
        bg0: "#f3f1f8", bg1: "#ffffff", bg2: "#ece9f4", bg3: "#e1dcee",
        glass: "rgba(28,20,46,0.045)", glass2: "rgba(28,20,46,0.07)", glass_hover: "rgba(28,20,46,0.09)",
        stroke: "rgba(28,20,46,0.1)", stroke_strong: "rgba(28,20,46,0.2)",
        text: "#1f1830", text2: "#524468", text3: "#8a7d9c",
        brand: "#7c4dff", brand2: "#5c2fd6", brand_soft: "rgba(124,77,255,0.14)",
        brand_grad_a: "#9668ff", brand_grad_b: "#5c2fd6", brand_fg: "#ffffff",
        mint: "#0f9e86", danger: "#d84343", success: "#1f9e5a",
        app_a: "#fbfaff", app_b: "#f3f1f8", app_c: "#eae6f5", panel_a: "#ffffff", panel_b: "#f4f1fb",
        bar: "rgba(255,255,255,0.9)" },
    Palette { key: ThemeKey::Cream, name: "奶油", desc: "米黄 + 焦糖橙", is_light: true,
        bg0: "#fbf5e9", bg1: "#fffdf8", bg2: "#f5ecdb", bg3: "#ecdfc8",
        glass: "rgba(60,42,22,0.045)", glass2: "rgba(60,42,22,0.07)", glass_hover: "rgba(60,42,22,0.09)",
        stroke: "rgba(60,42,22,0.11)", stroke_strong: "rgba(60,42,22,0.2)",
        text: "#3a2b1a", text2: "#6d5842", text3: "#9c8a74",
        brand: "#c96a1f", brand2: "#a1500f", brand_soft: "rgba(201,106,31,0.14)",
        brand_grad_a: "#e88e3e", brand_grad_b: "#a1500f", brand_fg: "#ffffff",
        mint: "#1d8a6a", danger: "#c8392f", success: "#3f8f4a",
        app_a: "#fffdf7", app_b: "#fbf5e9", app_c: "#f3ead9", panel_a: "#fffdf9", panel_b: "#f8f1e3",
        bar: "rgba(255,252,245,0.92)" },
];

pub fn key_name(k: ThemeKey) -> &'static str { match k { ThemeKey::Grape => "grape", ThemeKey::Mint => "mint", ThemeKey::Ocean => "ocean", ThemeKey::Ember => "ember", ThemeKey::Day => "day", ThemeKey::Cream => "cream" } }
pub fn from_name(s: &str) -> ThemeKey {
    match s { "mint" => ThemeKey::Mint, "ocean" => ThemeKey::Ocean, "ember" => ThemeKey::Ember, "day" => ThemeKey::Day, "cream" => ThemeKey::Cream, _ => ThemeKey::Grape }
}
pub fn palette(k: ThemeKey) -> &'static Palette { THEMES.iter().find(|p| p.key == k).unwrap_or(&THEMES[0]) }

pub fn build_css(p: &Palette) -> String {
    let shadow = if p.is_light { "rgba(28,20,46,0.14)" } else { "rgba(0,0,0,0.45)" };
    format!(r#"
* {{ font-family: "PingFang SC", "Microsoft YaHei", "Noto Sans CJK SC", "Source Han Sans SC", sans-serif; }}
window, .root {{ background-color: {bg0}; color: {text}; }}
.root {{ background-image: linear-gradient(160deg, {app_a}, {app_b} 48%, {app_c}); }}
label {{ color: {text}; }}
.dim {{ color: {text2}; }}
.dim2 {{ color: {text3}; }}
.small {{ font-size: 12px; }}
.tiny {{ font-size: 11px; }}
.hero-title {{ font-size: 34px; font-weight: 800; color: {text}; }}
.page-title {{ font-size: 28px; font-weight: 800; color: {text}; }}
.section-title {{ font-size: 17px; font-weight: 700; color: {text}; }}
.brand-title {{ font-size: 18px; font-weight: 800; color: {text}; }}
.logo-dot {{ background-image: linear-gradient(135deg, {brand_grad_a}, {brand_grad_b}); border-radius: 12px; color: {brand_fg}; font-size: 18px; font-weight: 800; min-width: 38px; min-height: 38px; padding: 0; border: none; }}
sidebar, .sidebar {{ background-color: rgba(0,0,0,0.16); border-right: 1px solid {stroke}; }}
.sidebar-light {{ background-color: rgba(255,255,255,0.45); }}
button {{ background: none; border: none; box-shadow: none; color: {text}; padding: 6px 10px; border-radius: 10px; outline: none; -gtk-outline-radius: 10px; }}
button:hover {{ background-color: {glass_hover}; }}
button:disabled {{ opacity: 0.45; }}
.nav-btn {{ padding: 10px 14px; border-radius: 14px; font-size: 14px; font-weight: 600; color: {text2}; }}
.nav-btn:hover {{ background-color: {glass_hover}; color: {text}; }}
.nav-active {{ background-image: linear-gradient(135deg, {brand_grad_a}, {brand_grad_b}); color: {brand_fg}; font-weight: 800; }}
.nav-active:hover {{ background-image: linear-gradient(135deg, {brand_grad_a}, {brand_grad_b}); color: {brand_fg}; }}
.nav-badge {{ background-color: {danger}; color: #ffffff; border-radius: 9px; font-size: 10px; font-weight: 700; padding: 1px 6px; }}
.glass-card {{ background-color: {glass}; border: 1px solid {stroke}; border-radius: 20px; padding: 18px; }}
.glass-sub {{ background-color: {glass}; border: 1px solid {stroke}; border-radius: 14px; padding: 12px; }}
.panel-card {{ background-image: linear-gradient(165deg, {panel_a}, {panel_b}); border: 1px solid {stroke}; border-radius: 20px; padding: 18px; }}
.primary {{ background-image: linear-gradient(135deg, {brand_grad_a}, {brand_grad_b}); color: {brand_fg}; font-weight: 700; border-radius: 12px; padding: 9px 16px; }}
.primary:hover {{ background-image: linear-gradient(135deg, {brand_grad_a}, {brand_grad_b}); color: {brand_fg}; opacity: 0.92; }}
.ghost {{ background-color: {glass}; border: 1px solid {stroke}; border-radius: 12px; color: {text}; padding: 8px 14px; }}
.ghost:hover {{ background-color: {glass_hover}; }}
.chip {{ background-color: {glass}; border: 1px solid {stroke}; border-radius: 999px; color: {text2}; padding: 5px 13px; font-size: 12px; }}
.chip:hover {{ background-color: {glass_hover}; color: {text}; }}
.chip-active {{ background-color: {brand_soft}; border: 1px solid {brand}; color: {brand}; font-weight: 700; }}
.source-tag {{ background-color: {brand_soft}; color: {brand}; border-radius: 6px; font-size: 10px; font-weight: 700; padding: 1px 6px; }}
.q-tag {{ background-color: {glass2}; color: {text2}; border-radius: 6px; font-size: 10px; padding: 1px 6px; }}
.status-ok {{ color: {success}; font-size: 11px; }}
.status-warn {{ color: {brand}; font-size: 11px; }}
.status-err {{ color: {danger}; font-size: 11px; }}
.dot-ok {{ color: {success}; font-size: 12px; }}
.dot-off {{ color: {text3}; font-size: 12px; }}
.login-card {{ background-color: {glass}; border: 1px solid {stroke}; border-radius: 14px; padding: 10px 12px; }}
.login-card:hover {{ background-color: {glass_hover}; border-color: {stroke_strong}; }}
entry {{ background-color: {glass}; border: 1px solid {stroke}; border-radius: 12px; color: {text}; padding: 9px 12px; caret-color: {brand}; }}
entry:focus {{ border-color: {brand}; background-color: {glass2}; }}
entry image {{ color: {text3}; }}
.search-entry {{ min-height: 26px; font-size: 14px; }}
scale trough {{ background-color: {glass2}; border-radius: 999px; min-height: 5px; }}
scale highlight {{ background-image: linear-gradient(90deg, {brand_grad_a}, {brand_grad_b}); border-radius: 999px; min-height: 5px; }}
scale slider {{ background-image: none; background-color: {text}; border: 2px solid {bg1}; border-radius: 50%; min-width: 12px; min-height: 12px; box-shadow: none; margin: -4px; }}
progressbar trough {{ background-color: {glass2}; border-radius: 999px; min-height: 6px; min-width: 40px; }}
progressbar progress {{ background-image: linear-gradient(90deg, {brand_grad_a}, {brand_grad_b}); border-radius: 999px; min-height: 6px; }}
combobox button {{ background-color: {glass}; border: 1px solid {stroke}; border-radius: 10px; padding: 6px 10px; color: {text}; }}
checkbutton {{ color: {text2}; }}
switch {{ background-color: {bg3}; border-radius: 999px; border: none; }}
switch:checked {{ background-image: linear-gradient(135deg, {brand_grad_a}, {brand_grad_b}); }}
switch slider {{ background-color: #ffffff; border-radius: 50%; min-width: 18px; min-height: 18px; }}
scrolledwindow, viewport {{ background: transparent; }}
scrolledwindow overshoot, scrolledwindow undershoot {{ background: none; }}
scrollbar {{ background: transparent; border: none; }}
scrollbar slider {{ background-color: {glass2}; border-radius: 6px; min-width: 6px; min-height: 6px; }}
scrollbar slider:hover {{ background-color: {stroke_strong}; }}
row, list, list row {{ background: transparent; color: {text}; }}
list row:hover {{ background-color: {glass}; }}
.row-card {{ background-color: transparent; border-radius: 14px; padding: 8px 10px; border: 1px solid transparent; }}
.row-card:hover {{ background-color: {glass}; border-color: {stroke}; }}
.row-playing {{ background-color: {brand_soft}; border: 1px solid {brand}; border-radius: 14px; padding: 8px 10px; }}
.playing-row-light {{ background-color: {glass}; border-radius: 14px; }}
.playerbar {{ background-color: {bar}; border-top: 1px solid {stroke}; padding: 10px 18px; }}
.play-main {{ min-width: 44px; min-height: 44px; border-radius: 50%; background-image: linear-gradient(135deg, {brand_grad_a}, {brand_grad_b}); color: {brand_fg}; font-size: 18px; font-weight: 800; padding: 0; }}
.play-main:hover {{ background-image: linear-gradient(135deg, {brand_grad_a}, {brand_grad_b}); color: {brand_fg}; opacity: 0.92; }}
.icon-btn {{ min-width: 34px; min-height: 34px; border-radius: 50%; padding: 0; font-size: 15px; color: {text2}; background-color: transparent; }}
.icon-btn:hover {{ background-color: {glass_hover}; color: {text}; }}
.cover-frame {{ background-color: {bg2}; border-radius: 12px; border: 1px solid {stroke}; padding: 0; }}
.cover-fallback {{ background-image: linear-gradient(135deg, {bg2}, {bg3}); color: {brand}; font-weight: 800; border-radius: 12px; }}
.overlay-player {{ background-color: {bg0}; background-image: linear-gradient(160deg, {app_a}, {app_b} 50%, {app_c}); }}
.big-cover-frame {{ background-color: {bg2}; border-radius: 26px; border: 1px solid {stroke_strong}; }}
.lyric-line {{ font-size: 16px; color: {text3}; padding: 7px 12px; border-radius: 10px; }}
.lyric-active {{ font-size: 20px; font-weight: 800; color: {brand}; padding: 7px 12px; }}
.lyric-idle {{ font-size: 14px; color: {text2}; }}
.toast {{ background-color: {bg3}; color: {text}; border: 1px solid {stroke_strong}; border-radius: 999px; padding: 9px 20px; font-size: 13px; }}
popover.background {{ background-color: {bg1}; border: 1px solid {stroke_strong}; border-radius: 16px; padding: 8px; }}
popover.background > contents {{ background-color: transparent; padding: 4px; }}
.dialog-bg {{ background-color: {bg1}; color: {text}; }}
dialog {{ background-color: {bg1}; color: {text}; }}
dialog .dialog-vbox {{ background-color: {bg1}; }}
.detail-cover {{ background-color: {bg3}; border-radius: 16px; }}
.gate-box {{ background-color: {glass}; border: 1px dashed {stroke_strong}; border-radius: 20px; padding: 30px; }}
.sep {{ background-color: {stroke}; min-height: 1px; }}
.card-shadow {{ box-shadow: 0 10px 30px {shadow}; }}
.ttl-tag {{ background-color: {glass2}; color: {text3}; border-radius: 6px; font-size: 10px; padding: 1px 5px; }}
.legend {{ background-color: {brand_soft}; color: {brand}; border-radius: 10px; padding: 2px 8px; font-size: 11px; font-weight: 700; }}
scale.slim slider {{ min-width: 8px; min-height: 8px; }}
"#, shadow = shadow, bg0 = p.bg0, bg1 = p.bg1, bg2 = p.bg2, bg3 = p.bg3, glass = p.glass, glass2 = p.glass2, glass_hover = p.glass_hover,
        stroke = p.stroke, stroke_strong = p.stroke_strong, text = p.text, text2 = p.text2, text3 = p.text3,
        brand = p.brand, brand_soft = p.brand_soft, brand_grad_a = p.brand_grad_a, brand_grad_b = p.brand_grad_b, brand_fg = p.brand_fg,
        danger = p.danger, success = p.success, app_a = p.app_a, app_b = p.app_b, app_c = p.app_c, panel_a = p.panel_a, panel_b = p.panel_b, bar = p.bar)
}