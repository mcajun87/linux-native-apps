//! GTK3 Fluent Light 样式（延续本项目系列界面规范：浅色卡片、蓝色主按钮、圆角任务卡）。
pub fn css() -> String { r#"
* { font-family: "Noto Sans CJK SC", "Noto Sans SC", "Microsoft YaHei", "WenQuanYi Micro Hei", Sans; font-size: 13px; }
window.app-root, window.dialog-root, window { background-color: #F3F3F3; color: #1B1B1B; }
.titlebar { background-color: #F9F9F9; border-bottom: 1px solid #E5E5E5; }
.titlebar-title { font-size: 16px; font-weight: 700; color: #1B1B1B; }
.titlebar-sub { font-size: 12px; color: #6B6B6B; }
.titlebar-ver { font-size: 12px; color: #6B6B6B; padding: 2px 8px; background-color: #ECECEC; border-radius: 10px; }
.toolbar { }
button { background-image: none; box-shadow: none; text-shadow: none; border: 1px solid #DADADA; border-radius: 7px; background-color: #FFFFFF; color: #1B1B1B; padding: 6px 12px; min-height: 20px; }
button:hover { background-color: #F7F7F7; }
button:active { background-color: #EDEDED; }
button.primary { background-color: #0067C0; border-color: #0067C0; color: #FFFFFF; font-weight: 600; }
button.primary:hover { background-color: #005A9E; border-color: #005A9E; }
button.primary:active { background-color: #004C87; }
button.primary:disabled { background-color: #A6C8E8; border-color: #A6C8E8; }
button.soft { background-color: #FFFFFF; border-color: #E0E0E0; }
button.ghost { background-color: transparent; border-color: transparent; }
button.ghost:hover { background-color: #E9E9E9; }
button.choice { background-color: #FFFFFF; border: 1px solid #D6DCE5; border-radius: 10px; padding: 8px 12px; }
button.choice:hover { border-color: #0067C0; background-color: #F4F9FF; }
button.choice-last { background-color: #F7F7F7; color: #555555; }
button.icon-btn { padding: 4px 7px; min-height: 18px; }
entry, spinbutton, textview { background-image: none; background-color: #FFFFFF; border: 1px solid #D9D9D9; border-radius: 6px; box-shadow: none; color: #1B1B1B; padding: 5px 8px; }
entry:focus, spinbutton:focus, textview:focus { border-color: #0067C0; }
entry:disabled { background-color: #F1F1F1; color: #8A8A8A; }
spinbutton button { padding: 2px 8px; border-radius: 5px; }
.card { background-color: #FFFFFF; border: 1px solid #E5E5E5; border-radius: 12px; padding: 14px; }
.section-title { font-size: 14px; font-weight: 700; color: #1B1B1B; margin-top: 4px; }
.field-label { font-size: 12px; color: #5C5C5C; }
.hint { font-size: 11px; color: #777777; }
.dim { color: #888888; font-size: 12px; }
.badge { font-size: 11px; color: #0067C0; background-color: #E8F2FC; border-radius: 9px; padding: 2px 8px; }
.badge-mock { color: #7A4B00; background-color: #FFF1D6; }
.badge-ok { color: #0F7B0F; background-color: #E7F5E7; }
.badge-err { color: #C42B1C; background-color: #FCE9E7; }
.api-dot-on { color: #0F7B0F; }
.api-dot-off { color: #C42B1C; }
.chat-scroll { background-color: #F7F7F7; border: 1px solid #ECECEC; border-radius: 10px; }
.chat-npc { background-color: #FFFFFF; border: 1px solid #E7E7E7; border-radius: 12px; padding: 10px 12px; }
.chat-user { background-color: #D7EAFB; border: 1px solid #C3DDF5; border-radius: 12px; padding: 9px 12px; }
.chat-name { font-size: 11px; color: #6B6B6B; font-weight: 600; }
.chat-text { font-size: 14px; color: #1B1B1B; }
.chat-sys { font-size: 12px; color: #777777; }
.empty-glyph { font-size: 34px; color: #0067C0; background-color: #E8F2FC; border-radius: 32px; }
.empty-title { font-size: 16px; font-weight: 700; color: #1B1B1B; }
.empty-sub { font-size: 12px; color: #6B6B6B; }
.action-banner { background-color: #FFF5E1; border: 1px solid #F2D49B; border-radius: 8px; padding: 7px 10px; color: #6B4A00; font-size: 12px; }
.action-live { background-color: #EAF7EE; border: 1px solid #B9E0C5; border-radius: 8px; padding: 7px 10px; color: #145A2B; font-size: 12px; }
.log-view { font-family: "DejaVu Sans Mono", monospace; font-size: 11px; background-color: #FAFAFA; border: 1px solid #E8E8E8; border-radius: 8px; padding: 6px 8px; color: #4A4A4A; }
.footer { background-color: #F9F9F9; border-top: 1px solid #E5E5E5; padding: 6px 18px; }
.footer-text { font-size: 12px; color: #6B6B6B; }
.dialog-title { font-size: 24px; font-weight: 700; color: #1B1B1B; }
.dialog-sub { font-size: 12px; color: #6B6B6B; }
.status-text { font-size: 12px; color: #6B6B6B; }
.error-text { font-size: 12px; color: #C42B1C; font-weight: 600; }
.balloon-btn { padding: 4px 7px; font-size: 12px; border-radius: 6px; }
"#.to_string() }
