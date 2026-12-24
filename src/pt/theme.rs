//! 三套主题：晴空（默认浅色）/ 蓝天（可选浅色）/ 月夜（默认深色），取色自上游 AGENTS.md 与 design/README.md
use crate::pt::model::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ThemeKey { Sunny, Blue, Moon }
impl ThemeKey {
    pub fn name(&self) -> &'static str { match self { ThemeKey::Sunny => "sunny", ThemeKey::Blue => "blue", ThemeKey::Moon => "moon" } }
    pub fn from_name(s: &str) -> ThemeKey { match s { "blue" => ThemeKey::Blue, "moon" => ThemeKey::Moon, _ => ThemeKey::Sunny } }
    pub fn display(&self) -> &'static str { match self { ThemeKey::Sunny => "晴空", ThemeKey::Blue => "蓝天", ThemeKey::Moon => "月夜" } }
    pub fn desc(&self) -> &'static str { match self { ThemeKey::Sunny => "默认浅色 · 暖阳金黄与奶油白", ThemeKey::Blue => "可选浅色 · 清澈天蓝", ThemeKey::Moon => "默认深色 · 藏蓝夜空与月光" } }
    pub fn is_dark(&self) -> bool { matches!(self, ThemeKey::Moon) }
    pub fn css(&self) -> String { build_css(*self) }
}

pub struct Palette { pub hdr_a: &'static str, pub hdr_b: &'static str, pub bg: &'static str, pub card: &'static str, pub card2: &'static str, pub border: &'static str, pub search: &'static str, pub subbtn: &'static str,
    pub title: &'static str, pub body: &'static str, pub sub: &'static str, pub hint: &'static str, pub gold: &'static str, pub gold_fg: &'static str, pub orange_a: &'static str, pub orange_b: &'static str, pub orange_fg: &'static str,
    pub up: &'static str, pub down: &'static str, pub accent: &'static str, pub accent_soft: &'static str, pub card_shadow: &'static str, pub sidebar: &'static str, pub header_text: &'static str, pub header_sub: &'static str }
pub fn palette(k: ThemeKey) -> Palette {
    match k {
        ThemeKey::Sunny => Palette { hdr_a: "#FFDA50", hdr_b: "#FFF6E9", bg: "#FFF6E9", card: "#FFFCF8", card2: "#FFFFFF", border: "#F1E3CF", search: "#FFFFFF", subbtn: "#FFFCF8",
            title: "#101E46", body: "#343942", sub: "#606572", hint: "#8A8D98", gold: "#FFD338", gold_fg: "#101E46", orange_a: "#FFBB50", orange_b: "#FF861A", orange_fg: "#FFFFFF",
            up: "#238335", down: "#BB5000", accent: "#FF9D2E", accent_soft: "#FFF0D6", card_shadow: "rgba(160,110,20,0.16)", sidebar: "#FFFCF8", header_text: "#101E46", header_sub: "#6B5A20" },
        ThemeKey::Blue => Palette { hdr_a: "#69C7FF", hdr_b: "#EAF7FF", bg: "#EAF7FF", card: "#FFFFFF", card2: "#F7FCFF", border: "#D6EBFA", search: "#FFFFFF", subbtn: "#FFFFFF",
            title: "#10264D", body: "#334155", sub: "#5B7085", hint: "#8496A8", gold: "#FFD338", gold_fg: "#101E46", orange_a: "#FFBB50", orange_b: "#FF861A", orange_fg: "#FFFFFF",
            up: "#238335", down: "#BB5000", accent: "#2E9BFF", accent_soft: "#DDF1FF", card_shadow: "rgba(30,110,180,0.15)", sidebar: "#FFFFFF", header_text: "#10264D", header_sub: "#2F5D8A" },
        ThemeKey::Moon => Palette { hdr_a: "#151945", hdr_b: "#0D1230", bg: "#0D1230", card: "#1C2452", card2: "#222B5C", border: "#2E386B", search: "#1C2452", subbtn: "#1C2452",
            title: "#FFF8EE", body: "#E4E8FF", sub: "#BBC4E2", hint: "#8F99C4", gold: "#FFD338", gold_fg: "#101E46", orange_a: "#FFBB50", orange_b: "#FF861A", orange_fg: "#FFFFFF",
            up: "#85E991", down: "#FFA451", accent: "#FFB347", accent_soft: "#2A3566", card_shadow: "rgba(0,0,0,0.45)", sidebar: "#141A40", header_text: "#FFF8EE", header_sub: "#BBC4E2" },
    }
}

fn tag_css(p: &Palette) -> String {
    let mut s = String::new();
    for t in TagType::ALL {
        s.push_str(&format!(".tag-{} {{ background-color: {}; color: #FFFFFF; }}\n", t.key(), t.color()));
    }
    s.push_str(&format!(".chip-green {{ background-color: rgba(35,131,53,0.16); color: {}; }}\n", if p.title == "#FFF8EE" { "#85E991" } else { "#1C7A32" }));
    s.push_str(".chip-yellow { background-color: rgba(255,190,40,0.22); color: #9A6200; }\n.chip-blue { background-color: rgba(40,140,220,0.18); color: #1768A8; }\n");
    s
}

pub fn build_css(k: ThemeKey) -> String {
    let p = palette(k);
    let input_fg = p.title;
    format!(r#"
* {{ font-family: "Noto Sans CJK SC", "Source Han Sans SC", "PingFang SC", "Microsoft YaHei", sans-serif; }}
window, .root {{ background-color: {bg}; color: {body}; }}
.root {{ background-image: linear-gradient(180deg, {hdr_a} 0px, {hdr_b} 120px, {bg} 240px); background-repeat: no-repeat; }}
label {{ color: {body}; }}
.dim {{ color: {sub}; }}
.dim2 {{ color: {hint}; }}
.tiny {{ font-size: 11px; }}
.small {{ font-size: 12px; }}
.mid {{ font-size: 13px; }}
.title {{ color: {title}; font-weight: 800; }}
.h1 {{ font-size: 24px; font-weight: 800; color: {title}; }}
.h2 {{ font-size: 17px; font-weight: 800; color: {title}; }}
.h3 {{ font-size: 14px; font-weight: 700; color: {title}; }}
.stat-up {{ color: {up}; font-weight: 700; }}
.stat-down {{ color: {down}; font-weight: 700; }}
.header {{ background-image: linear-gradient(180deg, {hdr_a}, {hdr_b}); background-color: {hdr_a}; border-bottom-left-radius: 26px; border-bottom-right-radius: 26px; }}
.header label {{ color: {header_text}; }}
.header .dim {{ color: {header_sub}; }}
.header-btn {{ background-color: rgba(255,255,255,0.55); border-radius: 14px; padding: 6px 10px; color: {header_text}; font-weight: 700; }}
.header-btn:hover {{ background-color: rgba(255,255,255,0.85); }}
.moon .header-btn {{ background-color: rgba(255,255,255,0.10); }}
.moon .header-btn:hover {{ background-color: rgba(255,255,255,0.18); }}
.moon .header {{ background-image: linear-gradient(180deg, {hdr_a}, {hdr_b}); border-bottom: 1px solid #2A3166; border-radius: 0; }}
.logo-title {{ font-size: 22px; font-weight: 900; color: {header_text}; }}
brand, .brand {{ color: {header_text}; }}
button {{ background: none; border: none; box-shadow: none; color: {title}; padding: 6px 10px; border-radius: 12px; outline: none; -gtk-outline-radius: 12px; text-shadow: none; -gtk-icon-shadow: none; }}
button:hover {{ background-color: rgba(255,170,60,0.12); }}
button:active {{ background-color: rgba(255,150,40,0.22); }}
button:disabled {{ opacity: 0.45; }}
entry {{ background-color: {search}; color: {input_fg}; border: 1px solid {border}; border-radius: 20px; padding: 8px 14px; min-height: 22px; box-shadow: none; caret-color: {title}; }}
entry:focus {{ border-color: {orange_b}; }}
entry selection {{ background-color: {gold}; color: {gold_fg}; }}
textview, textview text {{ background-color: {card}; color: {body}; }}
textview border {{ background-color: {border}; }}
combobox button, .combo button {{ background-color: {subbtn}; border: 1px solid {border}; border-radius: 14px; padding: 6px 12px; color: {title}; font-weight: 600; }}
combobox arrow {{ color: {sub}; }}
spinbutton {{ background-color: {search}; border: 1px solid {border}; border-radius: 12px; color: {input_fg}; }}
spinbutton entry {{ border: none; background: transparent; padding: 4px 6px; }}
checkbutton check {{ border-radius: 6px; border: 1px solid {border}; background-color: {search}; }}
switch {{ background-color: {border}; border-radius: 14px; }}
switch:checked {{ background-color: {accent}; }}
scale trough {{ background-color: {border}; border-radius: 6px; min-height: 6px; }}
scale highlight {{ background-color: {orange_b}; border-radius: 6px; }}
scale slider {{ background-color: {gold}; border-radius: 50%; min-width: 16px; min-height: 16px; }}
scrollbar slider {{ background-color: {border}; border-radius: 6px; min-width: 6px; min-height: 24px; }}
.sidebar {{ background-color: {sidebar}; border: 1px solid {border}; border-radius: 20px; padding: 12px 10px; }}
.moon .sidebar {{ background-color: {sidebar}; }}
.nav-btn {{ padding: 11px 16px; border-radius: 16px; font-size: 14px; font-weight: 700; color: {title}; background: transparent; }}
.nav-btn:hover {{ background-color: {accent_soft}; }}
.nav-active {{ background-color: {gold}; color: {gold_fg}; border-radius: 16px; font-weight: 800; padding: 11px 16px; }}
.nav-active:hover {{ background-color: {gold}; color: {gold_fg}; }}
.nav-active label {{ color: {gold_fg}; }}
.nav-ico {{ font-size: 17px; }}
.card {{ background-color: {card}; border: 1px solid {border}; border-radius: 16px; padding: 14px; }}
.card:hover {{ border-color: {accent}; }}
.card-flat {{ background-color: {card}; border-radius: 16px; padding: 14px; }}
.subcard {{ background-color: {card2}; border: 1px solid {border}; border-radius: 14px; padding: 12px; }}
.section {{ background-color: {card}; border: 1px solid {border}; border-radius: 18px; padding: 16px; }}
.section-title {{ font-size: 15px; font-weight: 800; color: {title}; }}
.orange-pill {{ background-image: linear-gradient(180deg, {orange_a}, {orange_b}); color: {orange_fg}; font-weight: 800; border-radius: 16px; padding: 8px 16px; border: none; }}
.orange-pill:hover {{ background-image: linear-gradient(180deg, {orange_a}, {orange_b}); opacity: 0.92; }}
.orange-pill label {{ color: {orange_fg}; }}
.gold-pill {{ background-color: {gold}; color: {gold_fg}; font-weight: 800; border-radius: 15px; padding: 7px 15px; }}
.gold-pill:hover {{ background-color: {gold}; }}
.gold-pill label {{ color: {gold_fg}; }}
.soft-pill {{ background-color: {subbtn}; color: {title}; border: 1px solid {border}; border-radius: 15px; padding: 6px 14px; font-weight: 600; }}
.soft-pill:hover {{ background-color: {accent_soft}; }}
.chip {{ border-radius: 10px; padding: 3px 9px; font-size: 11px; font-weight: 800; }}
.chip-plain {{ background-color: {accent_soft}; color: {sub}; border-radius: 10px; padding: 3px 8px; font-size: 11px; font-weight: 700; }}
.heart {{ color: #FF6B3D; font-size: 18px; padding: 2px 8px; }}
.pop-btn {{ border-radius: 14px; padding: 8px 14px; font-weight: 700; background-color: {subbtn}; color: {title}; border: 1px solid {border}; }}
.pop-btn:hover {{ background-color: {accent_soft}; }}
.tab-active {{ background-color: {gold}; color: {gold_fg}; border-radius: 14px; padding: 6px 14px; font-weight: 800; }}
.tab-inactive {{ background-color: transparent; color: {sub}; border-radius: 14px; padding: 6px 12px; font-weight: 600; }}
.tab-inactive:hover {{ background-color: {accent_soft}; }}
.row-active {{ background-color: {accent_soft}; }}
.sep {{ background-color: {border}; min-height: 1px; }}
.toast {{ background-color: #101E46; color: #FFFFFF; border-radius: 16px; padding: 10px 18px; font-weight: 600; }}
.toast label {{ color: #FFFFFF; }}
.moon .toast {{ background-color: #2A3566; color: #FFF8EE; }}
.moon .toast label {{ color: #FFF8EE; }}
.error-toast {{ background-color: #B42318; border-radius: 16px; padding: 10px 18px; }}
.error-toast label {{ color: #FFFFFF; }}
.success-toast {{ background-color: #1D7A3E; border-radius: 16px; padding: 10px 18px; }}
.success-toast label {{ color: #FFFFFF; }}
.statusbar {{ background-color: rgba(0,0,0,0.03); border-top: 1px solid {border}; }}
.moon .statusbar {{ background-color: rgba(255,255,255,0.03); }}
.theme-card {{ background-color: {card}; border: 2px solid {border}; border-radius: 16px; padding: 10px; }}
.theme-selected {{ border: 2px solid {gold}; }}
.theme-sunny {{ border-radius: 10px; min-height: 64px; background-image: linear-gradient(180deg, #FFDA50, #FFF6E9); }}
.theme-blue {{ border-radius: 10px; min-height: 64px; background-image: linear-gradient(180deg, #69C7FF, #EAF7FF); }}
.theme-moon {{ border-radius: 10px; min-height: 64px; background-image: linear-gradient(180deg, #151945, #0D1230); }}
.big-num {{ font-size: 22px; font-weight: 900; color: {title}; }}
.rate-good {{ color: {up}; font-weight: 800; }}
.rate-bad {{ color: {down}; font-weight: 800; }}
.descr {{ color: {body}; font-size: 13px; }}
.link {{ color: {orange_b}; font-weight: 700; }}
.cover-placeholder {{ background-image: linear-gradient(135deg, {hdr_a}, {orange_b}); border-radius: 10px; }}
.cover-placeholder label {{ color: #FFFFFF; font-weight: 800; font-size: 13px; }}
.state-downloading {{ background-color: rgba(255,134,26,0.18); color: #C25E00; border-radius: 10px; padding: 3px 9px; font-size: 11px; font-weight: 800; }}
.state-paused {{ background-color: rgba(128,128,128,0.18); color: {sub}; border-radius: 10px; padding: 3px 9px; font-size: 11px; font-weight: 800; }}
.state-seeding {{ background-color: rgba(35,131,53,0.18); color: {up}; border-radius: 10px; padding: 3px 9px; font-size: 11px; font-weight: 800; }}
.state-other {{ background-color: rgba(60,120,200,0.16); color: {accent}; border-radius: 10px; padding: 3px 9px; font-size: 11px; font-weight: 800; }}
.moon .state-downloading {{ color: #FFA451; background-color: rgba(255,164,81,0.18); }}
.about-hero {{ border-radius: 20px; padding: 6px; background-image: linear-gradient(120deg, {hdr_a}, {hdr_b}); }}
.about-hero label {{ color: {header_text}; }}
.about-hero .dim {{ color: {header_sub}; }}
.about-hero .h1, .about-hero .h3 {{ color: {header_text}; }}
.month-tag {{ font-size: 10px; color: {hint}; }}
.hdr-title {{ color: {header_text}; }}
.tip-card {{ background-color: {accent_soft}; border-radius: 14px; padding: 12px; border: 1px solid {border}; }}
input, spinbutton text {{ color: {title}; }}
.warn {{ color: {down}; font-weight: 700; }}
dialog {{ background-color: {card}; color: {body}; }}
dialog label {{ color: {body}; }}
dialog .h1, dialog .h2, dialog .h3 {{ color: {title}; }}
dialog entry, dialog spinbutton {{ background-color: {search}; color: {body}; }}
popover {{ background-color: {card}; }}
popover label {{ color: {body}; }}
treeview {{ background-color: transparent; color: {body}; }}
treeview:selected {{ background-color: {accent_soft}; color: {title}; }}
{{TAGS}}
"#, bg = p.bg, hdr_a = p.hdr_a, hdr_b = p.hdr_b, card = p.card, card2 = p.card2, border = p.border, search = p.search, subbtn = p.subbtn, title = p.title, body = p.body, sub = p.sub, hint = p.hint,
        gold = p.gold, gold_fg = p.gold_fg, orange_a = p.orange_a, orange_b = p.orange_b, orange_fg = p.orange_fg, up = p.up, down = p.down, accent = p.accent, accent_soft = p.accent_soft, sidebar = p.sidebar,
        header_text = p.header_text, header_sub = p.header_sub, input_fg = input_fg).replace("{TAGS}", &tag_css(&p))
}