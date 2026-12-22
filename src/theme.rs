//! GTK3 原生主题：参考上游 src/index.html 的珊瑚渐变品牌色与 shadcn 风格明暗配色。

pub fn is_dark(theme_setting: &str) -> bool {
    match theme_setting {
        "dark" => true,
        "light" => false,
        _ => std::env::var("BILI_SYNC_FORCE_DARK").map(|v| v != "0").unwrap_or(true),
    }
}

pub fn css(dark: bool) -> String {
    let (bg, sidebar, card, card2, border, fg, muted, primary, primary_hover, input_bg, accent, ok, warn, bad, info, code_bg) = if dark {
        ("#0d111c", "#131826", "#171c2b", "#1e2537", "rgba(255,255,255,0.09)", "#eef2f8", "#8f9bb3", "#ed6d6b", "#f07c78", "#101522", "#222a3d", "#34d399", "#fbbf24", "#f87171", "#60a5fa", "#0b0f19")
    } else {
        ("#f5f6fa", "#ffffff", "#ffffff", "#f3f5f9", "#e2e6ee", "#172033", "#667389", "#e35d5b", "#d94f4d", "#ffffff", "#f0f2f7", "#0f9f6e", "#b45309", "#dc2626", "#2563eb", "#f6f8fb")
    };
    format!(r#"
* {{ outline-color: transparent; }}
window, .app-root {{ background-color: {bg}; color: {fg}; font-family: "Noto Sans CJK SC", "Noto Sans SC", "Microsoft YaHei", "WenQuanYi Micro Hei", sans-serif; font-size: 14px; }}
label {{ color: {fg}; }}
.muted {{ color: {muted}; }}
.dim {{ color: {muted}; font-size: 12px; }}
.sidebar {{ background-color: {sidebar}; border-right: 1px solid {border}; }}
.brand-logo {{ border-radius: 9px; background-image: linear-gradient(135deg, #ed6d6b, #f0b076); background-color: #ed6d6b; min-width: 34px; min-height: 34px; }}
.brand-title {{ font-size: 15px; font-weight: 700; color: {fg}; }}
.brand-sub {{ font-size: 12px; color: {muted}; }}
.nav-section {{ color: {muted}; font-size: 11px; font-weight: 600; letter-spacing: 1px; margin: 10px 12px 2px 12px; }}
.nav-item {{ background: transparent; background-image: none; border: none; box-shadow: none; border-radius: 9px; padding: 9px 12px; color: {fg}; font-weight: 500; }}
.nav-item:hover {{ background-color: {accent}; }}
.nav-item.active {{ background-color: {accent}; color: {fg}; font-weight: 700; box-shadow: inset 3px 0 0 {primary}; }}
.nav-ico {{ font-size: 15px; color: {muted}; min-width: 22px; }}
.nav-item.active .nav-ico {{ color: {primary}; }}
.sidebar-footer {{ border-top: 1px solid {border}; padding: 10px 14px; color: {muted}; font-size: 12px; }}
.main-scroll {{ background-color: {bg}; }}
.page-head-title {{ font-size: 23px; font-weight: 800; color: {fg}; }}
.page-head-sub {{ font-size: 13px; color: {muted}; }}
.card {{ background-color: {card}; border: 1px solid {border}; border-radius: 12px; padding: 16px 18px; }}
.card-title {{ font-size: 15px; font-weight: 700; color: {fg}; }}
.card-sub {{ font-size: 12px; color: {muted}; }}
button {{ background-image: none; box-shadow: none; text-shadow: none; border: 1px solid {primary}; border-radius: 8px; padding: 7px 14px; background-color: {primary}; color: #ffffff; font-weight: 600; min-height: 18px; }}
button:hover {{ background-color: {primary_hover}; border-color: {primary_hover}; }}
button:disabled {{ background-color: {card2}; color: {muted}; border-color: {border}; }}
button.ghost {{ background-color: transparent; color: {fg}; border: 1px solid {border}; font-weight: 500; }}
button.ghost:hover {{ background-color: {accent}; border-color: {border}; }}
button.outline {{ background-color: transparent; color: {fg}; border: 1px solid {border}; }}
button.outline:hover {{ background-color: {accent}; }}
button.danger {{ background-color: transparent; color: {bad}; border: 1px solid {bad}; }}
button.danger:hover {{ background-color: {bad}; color: #ffffff; }}
button.link {{ background: transparent; background-image: none; border: none; padding: 2px 4px; color: {primary}; font-weight: 500; }}
button.small {{ padding: 3px 9px; font-size: 12px; min-height: 14px; border-radius: 6px; }}
button.icon-btn {{ padding: 6px 9px; border-radius: 8px; background-color: transparent; color: {fg}; border: 1px solid {border}; }}
button.icon-btn:hover {{ background-color: {accent}; }}
button.seg {{ background-color: transparent; color: {muted}; border: 1px solid transparent; border-radius: 7px; padding: 5px 13px; font-weight: 500; }}
button.seg:hover {{ background-color: {card2}; color: {fg}; }}
button.seg.on {{ background-color: {card}; color: {fg}; border-color: {border}; font-weight: 700; box-shadow: 0 1px 2px rgba(0,0,0,0.12); }}
.segbar {{ background-color: {card2}; border-radius: 9px; padding: 3px; border: 1px solid {border}; }}
entry, textview, textview text {{ background-color: {input_bg}; background-image: none; color: {fg}; border: 1px solid {border}; border-radius: 8px; caret-color: {fg}; }}
entry {{ padding: 6px 9px; min-height: 20px; }}
entry:focus, textview:focus {{ border-color: {primary}; }}
entry selection, textview text selection {{ background-color: {primary}; color: #ffffff; }}
spinbutton {{ background-color: {input_bg}; color: {fg}; border: 1px solid {border}; border-radius: 8px; }}
spinbutton entry {{ border: none; }}
combobox button, combobox > box > button {{ background-color: {input_bg}; color: {fg}; border: 1px solid {border}; font-weight: 400; padding: 6px 10px; border-radius: 8px; }}
combobox button:hover {{ background-color: {accent}; }}
combobox arrow {{ color: {muted}; }}
checkbutton, radiobutton {{ color: {fg}; }}
checkbutton check, radiobutton radio {{ background-color: {input_bg}; border: 1px solid {border}; background-image: none; }}
checkbutton check:checked, radiobutton radio:checked {{ background-color: {primary}; border-color: {primary}; color: #ffffff; }}
menu, .menu {{ background-color: {card}; color: {fg}; border: 1px solid {border}; padding: 4px; }}
menuitem {{ color: {fg}; padding: 6px 10px; }}
menuitem:hover {{ background-color: {accent}; }}
scrollbar {{ background-color: transparent; border: none; }}
scrollbar slider {{ background-color: {muted}; border-radius: 5px; min-width: 6px; min-height: 6px; opacity: 0.45; }}
scrolledwindow undershoot, scrolledwindow overshoot {{ background-color: transparent; }}
separator {{ background-color: {border}; min-height: 1px; }}
.badge {{ border-radius: 10px; padding: 2px 8px; font-size: 11px; font-weight: 600; background-color: {card2}; color: {fg}; border: 1px solid {border}; }}
.badge.ok {{ color: {ok}; border-color: {ok}; background-color: alpha({ok}, 0.12); }}
.badge.bad {{ color: {bad}; border-color: {bad}; background-color: alpha({bad}, 0.12); }}
.badge.warn {{ color: {warn}; border-color: {warn}; background-color: alpha({warn}, 0.12); }}
.badge.info {{ color: {info}; border-color: {info}; background-color: alpha({info}, 0.12); }}
.badge.primary {{ color: #ffffff; background-color: {primary}; border-color: {primary}; }}
.tag {{ border-radius: 6px; padding: 1px 7px; font-size: 11px; background-color: {card2}; color: {muted}; border: 1px solid {border}; }}
.stat-card {{ background-color: {card}; border: 1px solid {border}; border-radius: 12px; padding: 14px 16px; }}
.stat-value {{ font-size: 26px; font-weight: 800; color: {fg}; }}
.stat-label {{ font-size: 12px; color: {muted}; }}
.stat-ico {{ font-size: 18px; border-radius: 9px; padding: 6px 9px; background-color: {card2}; color: {primary}; }}
.hero {{ border-radius: 14px; background-image: linear-gradient(120deg, #ed6d6b, #f0b076); padding: 20px 22px; }}
.hero-title {{ color: #ffffff; font-size: 20px; font-weight: 800; }}
.hero-sub {{ color: rgba(255,255,255,0.9); font-size: 13px; }}
.hero button {{ background-color: rgba(255,255,255,0.95); color: #b8433f; border-color: transparent; }}
.hero button:hover {{ background-color: #ffffff; }}
.list-row {{ padding: 11px 4px; border-bottom: 1px solid {border}; }}
.list-row:last-child {{ border-bottom: none; }}
.source-card, .video-card {{ background-color: {card}; border: 1px solid {border}; border-radius: 12px; }}
.video-card:hover, .source-card:hover {{ border-color: {primary}; }}
.cover {{ background-color: {card2}; border-radius: 10px; }}
.cover-ph {{ background-image: linear-gradient(135deg, #2a3350, #1b2238); border-radius: 10px; }}
.video-title {{ font-weight: 700; color: {fg}; }}
.video-meta {{ font-size: 12px; color: {muted}; }}
.field-label {{ font-size: 12px; color: {muted}; font-weight: 500; }}
.set-nav-item {{ background: transparent; background-image: none; border: none; box-shadow: none; border-radius: 8px; padding: 8px 11px; color: {fg}; font-weight: 500; }}
.set-nav-item:hover {{ background-color: {accent}; }}
.set-nav-item.active {{ background-color: {accent}; color: {primary}; font-weight: 700; }}
.logbox {{ background-color: {code_bg}; border: 1px solid {border}; border-radius: 10px; padding: 10px; font-family: "JetBrains Mono", "DejaVu Sans Mono", monospace; font-size: 12px; }}
.log-line {{ font-family: "DejaVu Sans Mono", monospace; font-size: 12px; }}
.mono {{ font-family: "DejaVu Sans Mono", monospace; font-size: 12px; }}
.toast {{ background-color: {card}; border: 1px solid {border}; border-radius: 10px; padding: 10px 16px; box-shadow: 0 8px 24px rgba(0,0,0,0.28); color: {fg}; }}
.toast.bad {{ border-color: {bad}; }}
.toast.ok {{ border-color: {ok}; }}
.dialog-card {{ background-color: {card}; border: 1px solid {border}; border-radius: 14px; padding: 18px; }}
.dialog-title {{ font-size: 17px; font-weight: 800; color: {fg}; }}
.search-box {{ min-width: 240px; }}
.qr-frame {{ background-color: #ffffff; border-radius: 12px; padding: 10px; border: 1px solid {border}; }}
progressbar trough, .progress trough {{ background-color: {card2}; border-radius: 5px; min-height: 8px; border: none; }}
progressbar progress, .progress progress {{ background-color: {primary}; background-image: none; border-radius: 5px; min-height: 8px; border: none; }}
.inline-code {{ font-family: "DejaVu Sans Mono", monospace; font-size: 12px; background-color: {card2}; border-radius: 5px; padding: 1px 5px; color: {fg}; }}
"#)
}
