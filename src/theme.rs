//! 调色板与样式：直接取自 Jvideo 源码 internal/app/theme.go 的 darkPal / lightPal 与各模式 accent。
use gtk::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode { Bili, Douyin, Hongguo, Netease, Fanqie, Weread }
impl Mode {
    pub const ALL: [Mode; 6] = [Mode::Bili, Mode::Douyin, Mode::Hongguo, Mode::Netease, Mode::Fanqie, Mode::Weread];
    pub fn brand(self) -> &'static str { match self { Mode::Bili => "B站", Mode::Douyin => "抖音", Mode::Hongguo => "红果", Mode::Netease => "网易云", Mode::Fanqie => "番茄", Mode::Weread => "微信读书" } }
    pub fn icon(self) -> &'static str { match self { Mode::Bili => "bilibili", Mode::Douyin => "douyin", Mode::Hongguo => "hongguo", Mode::Netease => "netease", Mode::Fanqie => "fanqie", Mode::Weread => "weread" } }
    pub fn accent(self) -> u32 { match self { Mode::Bili => 0xfb7299, Mode::Douyin => 0xfe2c55, Mode::Hongguo => 0xff4d3d, Mode::Netease => 0xec4141, Mode::Fanqie => 0xfa541c, Mode::Weread => 0x1b88ee } }
    pub fn placeholder(self) -> &'static str { match self {
        Mode::Bili => "搜索视频、番剧、UP主或粘贴 BV 号",
        Mode::Douyin => "搜索你感兴趣的内容",
        Mode::Hongguo => "搜索短剧、漫剧、演员…",
        Mode::Netease => "搜索歌曲、歌手、专辑…",
        Mode::Fanqie => "搜索书名、作者、关键词…",
        Mode::Weread => "搜索书名、作者…",
    } }
    pub fn index(self) -> usize { Mode::ALL.iter().position(|m| *m == self).unwrap_or(0) }
}

pub fn hex_to_rgba(hex: u32, a: f64) -> (f64, f64, f64, f64) { (((hex >> 16) & 255) as f64 / 255.0, ((hex >> 8) & 255) as f64 / 255.0, (hex & 255) as f64 / 255.0, a) }

#[derive(Clone, Copy)]
pub struct Pal {
    pub dark: bool, pub bg: u32, pub raised: u32, pub popover: u32, pub well: u32,
    pub text: (f64, f64, f64, f64), pub muted: (f64, f64, f64, f64), pub faint: (f64, f64, f64, f64), pub strong: u32,
    pub hairline: (f64, f64, f64, f64), pub hover: (f64, f64, f64, f64), pub accent: u32,
    pub card_border: (f64, f64, f64, f64), pub card_hover: (f64, f64, f64, f64),
}

pub fn pal(dark: bool, mode: Mode) -> Pal {
    let accent = mode.accent();
    if dark {
        Pal { dark: true, bg: 0x000000, raised: 0x15161c, popover: 0x1b1c23, well: 0x15161c,
            text: (1.0, 1.0, 1.0, 0.94), muted: (1.0, 1.0, 1.0, 0.56), faint: (1.0, 1.0, 1.0, 0.34), strong: 0xffffff,
            hairline: (1.0, 1.0, 1.0, 0.08), hover: (1.0, 1.0, 1.0, 0.06), accent,
            card_border: (1.0, 1.0, 1.0, 0.10), card_hover: (1.0, 1.0, 1.0, 0.36) }
    } else {
        Pal { dark: false, bg: 0xf5f7fb, raised: 0xffffff, popover: 0xffffff, well: 0xe4e7ee,
            text: (17.0/255.0, 20.0/255.0, 30.0/255.0, 0.92), muted: (17.0/255.0, 20.0/255.0, 30.0/255.0, 0.56), faint: (17.0/255.0, 20.0/255.0, 30.0/255.0, 0.38), strong: 0x11141e,
            hairline: (15.0/255.0, 23.0/255.0, 42.0/255.0, 0.08), hover: (15.0/255.0, 23.0/255.0, 42.0/255.0, 0.05), accent,
            card_border: (15.0/255.0, 23.0/255.0, 42.0/255.0, 0.08), card_hover: (15.0/255.0, 23.0/255.0, 42.0/255.0, 0.22) }
    }
}

pub fn css(dark: bool, mode: Mode) -> String {
    let p = pal(dark, mode);
    let acc = format!("#{:06x}", p.accent);
    let bg = format!("#{:06x}", p.bg);
    let raised = format!("#{:06x}", p.raised);
    let pop = format!("#{:06x}", p.popover);
    let well = format!("#{:06x}", p.well);
    let strong = format!("#{:06x}", p.strong);
    let rgba = |c: (f64, f64, f64, f64)| format!("rgba({:.0},{:.0},{:.0},{:.2})", c.0 * 255.0, c.1 * 255.0, c.2 * 255.0, c.3);
    let text = rgba(p.text); let muted = rgba(p.muted); let faint = rgba(p.faint);
    let hover = rgba(p.hover); let hair = rgba(p.hairline);
    let search_tint = if dark { "#08090d" } else { "#ffffff" };
    let search_border = if dark { "rgba(255,255,255,0.16)" } else { "rgba(15,23,42,0.09)" };
    let pill_bg = if dark { "rgba(255,255,255,0.05)" } else { "rgba(255,255,255,0.88)" };
    let pill_hover = if dark { "rgba(255,255,255,0.11)" } else { "#ffffff" };
    let pill_border = if dark { "rgba(255,255,255,0.10)" } else { "rgba(15,23,42,0.08)" };
    let pop_border = if dark { "rgba(255,255,255,0.12)" } else { "rgba(15,23,42,0.10)" };
    let scroll_col = if dark { "rgba(255,255,255,0.18)" } else { "rgba(15,23,42,0.20)" };
    format!(r#"
* {{ outline: none; -gtk-icon-shadow: none; text-shadow: none; }}
window, dialog {{ background-color: {bg}; color: {text}; }}
.app-root {{ background-color: {bg}; color: {text}; font-family: "Noto Sans CJK SC", "Noto Sans SC", "Source Han Sans SC", "WenQuanYi Micro Hei", sans-serif; font-size: 14px; }}
label {{ color: {text}; }}
button {{ background-image: none; background-color: transparent; border: none; box-shadow: none; text-shadow: none; padding: 0; min-height: 0; min-width: 0; color: {text}; font-family: inherit; }}
button:hover {{ background-color: {hover}; }}
button:active {{ background-color: {hover}; }}
entry {{ background-image: none; background-color: transparent; border: none; box-shadow: none; color: {text}; caret-color: {acc}; font-size: 15px; }}
entry selection {{ background-color: {acc}; color: #ffffff; }}
scrollbar {{ background-color: transparent; border: none; }}
scrollbar slider {{ background-color: {scroll_col}; border-radius: 4px; min-width: 6px; min-height: 6px; margin: 2px; }}
scrollbar trough {{ background-color: transparent; }}
.brand-btn {{ border-radius: 12px; padding: 6px 8px; }}
.brand-label {{ font-size: 20px; font-weight: 700; color: {strong}; }}
.search-shell {{ background-color: {search_tint}; border: 1px solid {search_border}; border-radius: 23px; padding: 0 6px 0 16px; min-height: 44px; }}
.search-shell:focus-within {{ border-color: {acc}; }}
.search-entry {{ min-height: 34px; padding: 0 4px; }}
.search-entry placeholder, .search-entry image {{ color: {faint}; }}
.search-btn {{ border-radius: 18px; padding: 6px 12px; margin: 4px 0; }}
.search-btn label {{ font-weight: 600; font-size: 14px; color: {text}; }}
.icon-btn {{ border-radius: 18px; padding: 5px; }}
.pill-btn {{ background-color: {pill_bg}; border: 1px solid {pill_border}; border-radius: 19px; padding: 7px 14px; }}
.pill-btn:hover {{ background-color: {pill_hover}; }}
.pill-btn label {{ font-weight: 600; color: {text}; }}
.tab-btn {{ padding: 9px 2px 11px 2px; margin-right: 28px; border-bottom: 3px solid transparent; border-radius: 0; }}
.tab-btn label {{ color: {muted}; font-size: 18px; font-weight: 600; }}
.tab-btn:hover {{ background-color: transparent; }}
.tab-btn:hover label {{ color: {strong}; }}
.tab-btn.active label {{ color: {strong}; }}
.tab-btn.active {{ border-bottom: 3px solid {acc}; }}
.chip-btn {{ background-color: {pill_bg}; border: 1px solid {pill_border}; border-radius: 18px; padding: 8px 18px; margin-right: 6px; }}
.chip-btn label {{ color: {muted}; font-weight: 600; font-size: 14px; }}
.chip-btn.active {{ background-color: {acc}; border-color: {acc}; }}
.chip-btn.active label {{ color: #ffffff; }}
.accent-btn {{ background-color: {acc}; border-radius: 21px; padding: 9px 22px; }}
.accent-btn:hover {{ opacity: 0.9; background-color: {acc}; }}
.accent-btn label {{ color: #ffffff; font-weight: 700; font-size: 14px; }}
.ghost-btn {{ background-color: {pill_bg}; border: 1px solid {pill_border}; border-radius: 18px; padding: 8px 16px; }}
.ghost-btn:hover {{ background-color: {pill_hover}; }}
.ghost-btn label {{ color: {text}; font-weight: 600; font-size: 13px; }}
.ep-btn {{ background-color: {pill_bg}; border: 1px solid {pill_border}; border-radius: 10px; padding: 9px 13px; }}
.ep-btn:hover {{ background-color: {pill_hover}; }}
.ep-btn label {{ color: {text}; font-size: 13px; }}
.ep-btn.active {{ border-color: {acc}; }}
.ep-btn.active label {{ color: {acc}; font-weight: 700; }}
.poster-title {{ color: {text}; font-size: 14px; font-weight: 700; }}
.poster-sub {{ color: {muted}; font-size: 12px; }}
.section-title {{ color: {strong}; font-size: 24px; font-weight: 700; }}
.detail-title {{ color: {strong}; font-size: 32px; font-weight: 800; }}
.detail-sub {{ color: {muted}; font-size: 15px; }}
.detail-desc {{ color: {muted}; font-size: 14px; }}
.meta {{ color: {muted}; font-size: 13px; }}
.faint {{ color: {faint}; font-size: 12px; }}
.badge-pink {{ background-color: #fb7299; border-radius: 6px; padding: 3px 9px; }}
.badge-pink label {{ color: #ffffff; font-size: 11px; font-weight: 700; }}
.badge-amber {{ background-color: transparent; padding: 2px 2px; }}
.badge-amber label {{ color: #ff9f43; font-size: 17px; font-weight: 800; }}
.toast {{ background-color: {pop}; color: {text}; border: 1px solid {pop_border}; border-radius: 20px; padding: 10px 22px; font-size: 14px; }}
.loading {{ color: {muted}; font-size: 15px; }}
.empty-title {{ color: {strong}; font-size: 18px; font-weight: 700; }}
.empty-sub {{ color: {muted}; font-size: 14px; }}
.banner {{ background-color: {pop}; border: 1px solid {pop_border}; border-radius: 12px; padding: 10px 16px; }}
.banner label {{ color: {muted}; font-size: 13px; }}
.hr {{ background-color: {hair}; min-height: 1px; }}
menu, .menu, popover {{ background-color: {pop}; color: {text}; border: 1px solid {pop_border}; border-radius: 12px; padding: 6px; }}
menu menuitem {{ padding: 9px 16px; border-radius: 8px; color: {text}; min-height: 20px; }}
menu menuitem:hover {{ background-color: {hover}; }}
menu menuitem label {{ color: {text}; font-size: 14px; }}
list, list row {{ background-color: transparent; color: {text}; }}
/* 网易云发现页 */
.tl-row {{ border-radius: 10px; padding: 8px 10px; }}
.tl-row:hover {{ background-color: {hover}; }}
.tl-row.active {{ background-color: {hover}; }}
.tl-name {{ color: {text}; font-size: 14px; font-weight: 600; }}
.tl-sub {{ color: {faint}; font-size: 12px; }}
.music-head-title {{ color: {strong}; font-size: 26px; font-weight: 800; }}
.song-index {{ color: {faint}; font-size: 13px; }}
.song-title {{ color: {text}; font-size: 14px; }}
.song-sub {{ color: {muted}; font-size: 13px; }}
.song-row {{ border-radius: 8px; padding: 7px 10px; }}
.song-row:hover {{ background-color: {hover}; }}
.song-row.playing {{ background-color: {hover}; }}
.song-row.playing .song-title {{ color: {acc}; font-weight: 700; }}
/* 全屏歌词播放器 */
.music-bg {{ background-color: #030304; }}
.music-title {{ color: #ffffff; font-size: 36px; font-weight: 800; }}
.music-artist {{ color: rgba(255,255,255,0.68); font-size: 19px; }}
.music-album {{ color: rgba(255,255,255,0.42); font-size: 15px; }}
.music-time {{ color: rgba(255,255,255,0.48); font-size: 12px; }}
.music-quality {{ color: rgba(255,255,255,0.52); font-size: 13px; }}
.lyric-idle {{ color: rgba(255,255,255,0.42); font-size: 24px; font-weight: 600; }}
.lyric-active {{ color: #ffffff; font-size: 27px; font-weight: 800; }}
.lyric-trans {{ color: rgba(255,255,255,0.34); font-size: 15px; }}
.lyric-trans-active {{ color: rgba(255,255,255,0.72); font-size: 17px; font-weight: 600; }}
.lyric-empty {{ color: rgba(255,255,255,0.5); font-size: 20px; }}
.circle-play {{ background-color: {acc}; border-radius: 26px; }}
.circle-play:hover {{ opacity: 0.9; background-color: {acc}; }}
.music-cover-shell {{ border-radius: 18px; }}
/* 阅读器 */
.reader-root {{ background-color: #050506; }}
.reader-tool {{ background-color: rgba(20,21,26,0.96); border-bottom: 1px solid rgba(255,255,255,0.08); }}
.reader-btn {{ border-radius: 14px; padding: 6px 10px; }}
.reader-btn label {{ color: rgba(255,255,255,0.82); font-size: 13px; font-weight: 600; }}
.reader-chapter-title {{ color: #ffffff; font-size: 32px; font-weight: 800; }}
.reader-book-meta {{ color: rgba(255,255,255,0.46); font-size: 13px; }}
.reader-page-text {{ color: rgba(255,255,255,0.90); font-size: 19px; }}
.reader-page-head {{ color: rgba(255,255,255,0.38); font-size: 12px; }}
.reader-status {{ background-color: rgba(20,21,26,0.96); border-top: 1px solid rgba(255,255,255,0.08); }}
.reader-status label {{ color: rgba(255,255,255,0.5); font-size: 12px; }}
.reader-page-divider {{ background-color: rgba(255,255,255,0.10); min-width: 1px; }}
.reader-chip {{ background-color: rgba(255,255,255,0.10); border-radius: 10px; padding: 2px 8px; }}
.reader-chip label {{ color: rgba(255,255,255,0.56); font-size: 11px; }}
"#)
}

pub fn install_css(dark: bool, mode: Mode) -> gtk::CssProvider {
    let provider = gtk::CssProvider::new();
    if let Err(e) = provider.load_from_data(css(dark, mode).as_bytes()) { eprintln!("CSS 加载失败: {e}"); }
    if let Some(screen) = gtk::gdk::Screen::default() {
        gtk::StyleContext::add_provider_for_screen(&screen, &provider, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
    }
    provider
}
