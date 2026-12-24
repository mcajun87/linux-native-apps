pub const CSS: &str = r#"
* { font-family: "Source Han Sans CN", "Source Han Sans SC", "Noto Sans CJK SC", "DejaVu Sans", sans-serif; font-size: 13px; color: #1f1f1f; }
window { background-color: #f7f7f7; border-radius: 10px; }
.root { background-color: #f7f7f7; }
button { padding: 0; background-image: none; border: none; box-shadow: none; text-shadow: none; background-color: transparent; outline: none; }
button:focus { outline: none; box-shadow: none; }
label { background-color: transparent; }
scrolledwindow, viewport { background-color: transparent; border: none; }
.sidebar { background-color: #ffffff; border-right: 1px solid #efefef; }
.side-div { background-color: #f0f0f0; border: none; }
.side-btn { min-width: 56px; min-height: 56px; border-radius: 8px; padding: 0; margin: 0; }
.side-btn:hover { background-color: #f6f6f6; }
.side-btn.active { background-color: transparent; }
.nav-badge { background-color: #ff4d4f; color: #ffffff; font-size: 9px; font-weight: 700; border-radius: 8px; padding: 1px 4px; margin-top: 5px; margin-right: 5px; }
.topbar { background-color: #f7f7f7; }
.top-title { font-size: 20px; font-weight: 500; color: #1a1a1a; }
.win-btn { min-width: 30px; min-height: 26px; padding: 0; border-radius: 4px; color: #555555; font-size: 14px; background-color: transparent; border: none; box-shadow: none; }
.win-btn label { font-size: 14px; color: #666666; }
.win-btn:hover { background-color: #ececec; }
.sub-desc { font-size: 12px; color: #8a8a8a; }
.home-root { padding-top: 16px; }
.home-days { font-size: 20px; font-weight: 500; color: #1a1a1a; }
.home-sub { font-size: 14px; color: #333333; margin-top: 10px; }
.scan-main { border-radius: 20px 0 0 20px; min-height: 40px; }
.scan-drop { background-color: #ff8a00; border-radius: 0 20px 20px 0; min-width: 32px; min-height: 40px; border-left: 1px solid rgba(255,255,255,0.35); }
.scan-drop:hover { background-color: #f57f00; }
.scan-drop-label { color: #ffffff; font-size: 14px; }
.rec-arrow { min-width: 20px; min-height: 20px; border-radius: 10px; color: #999999; font-size: 16px; }
.rec-arrow:hover { background-color: #efefef; color: #ff8a00; }
.rec-title { font-size: 12px; color: #666666; font-weight: 600; }
.rec-text { font-size: 13px; color: #333333; margin-top: 12px; }
.link-orange { padding: 0; min-height: 22px; }
.link-orange label { color: #ff8a00; font-size: 13px; }
.link-orange:hover label { color: #e67a00; }
.quick-round { padding: 4px 6px; border-radius: 8px; min-width: 76px; min-height: 66px; }
.quick-round:hover { background-color: #f2f2f2; }
.quick-round-label { font-size: 11px; color: #444444; }
.footer-ver { font-size: 11px; color: #999999; }
.scan-state { font-size: 16px; font-weight: 500; color: #222222; }
.progress { min-height: 4px; border-radius: 2px; }
progressbar trough { min-height: 4px; background-color: #eeeeee; border-radius: 2px; border: none; }
progressbar progress { min-height: 4px; background-color: #ff8a00; border-radius: 2px; }
.btn { min-height: 34px; padding: 0 16px; border-radius: 17px; background-color: #ffffff; border: 1px solid #d9d9d9; color: #333333; font-size: 13px; }
.btn label { color: #333333; font-size: 13px; }
.btn:hover { background-color: #f5f5f5; }
.btn.small { min-height: 28px; padding: 0 12px; font-size: 12px; border-radius: 14px; }
.btn.small label { font-size: 12px; }
.btn-orange { background-color: #ff8a00; border-color: #ff8a00; }
.btn-orange label { color: #ffffff; font-weight: 500; }
.btn-orange:hover { background-color: #f57f00; border-color: #f57f00; }
.btn-outline { background-color: #ffffff; border-color: #dcdcdc; }
.btn-outline:hover { background-color: #f7f7f7; }
.btn-text { min-height: 26px; padding: 0 4px; }
.btn-text label { color: #ff8a00; font-size: 12px; }
.card { background-color: #ffffff; border: 1px solid #ececec; border-radius: 6px; padding: 14px 16px; }
.card-title { font-size: 14px; font-weight: 600; color: #222222; }
.row-card { background-color: #ffffff; border: 1px solid #ececec; border-radius: 4px; padding: 8px 14px; min-height: 46px; }
.row-title { font-size: 13px; font-weight: 500; color: #222222; }
.row-sub { font-size: 11.5px; color: #888888; }
.kv-k { font-size: 12px; color: #777777; }
.kv-v { font-size: 12px; font-weight: 500; color: #222222; }
.empty { font-size: 12px; color: #999999; padding: 18px 4px; }
.note { font-size: 11px; color: #999999; }
.tag-green { background-color: #fff3e0; color: #d97700; border-radius: 4px; padding: 2px 8px; font-size: 11px; font-weight: 600; }
.tag-red { background-color: #fdecec; color: #d64545; border-radius: 4px; padding: 2px 8px; font-size: 11px; font-weight: 600; }
.cat-item { border-radius: 6px; min-height: 74px; padding: 0; }
.cat-item:hover { background-color: #f4f4f4; }
.cat-item.selected { background-color: #ffffff; border: 1px solid #ececec; }
.cat-title { font-size: 14px; font-weight: 500; color: #222222; }
.cat-count { font-size: 11px; color: #888888; }
.prot-row { background-color: #ffffff; border: 1px solid #ececec; border-radius: 4px; padding: 6px 12px; min-height: 38px; }
.prot-title { font-size: 13.5px; color: #222222; }
.gear-btn { min-width: 26px; min-height: 26px; border-radius: 13px; color: #999999; font-size: 13px; }
.gear-btn:hover { background-color: #f2f2f2; }
switch.hr-switch { min-width: 38px; min-height: 20px; border-radius: 12px; background-color: #d9d9d9; border: none; box-shadow: none; }
switch.hr-switch:checked { background-color: #ff8a00; }
switch.hr-switch slider { min-width: 16px; min-height: 16px; border-radius: 8px; background-color: #ffffff; border: none; box-shadow: 0 0 2px rgba(0,0,0,0.25); margin: 2px; }
.kid-tile { background-color: #ffffff; border: 1px solid #ededed; border-radius: 6px; padding: 0; }
.kid-tile:hover { background-color: #fcfcfc; border-color: #ffe0bd; }
.kid-title { font-size: 14px; font-weight: 500; color: #222222; }
.kid-desc { font-size: 11px; color: #888888; }
.tag-on { background-color: #fff3e0; color: #e07b00; border-radius: 4px; padding: 2px 6px; font-size: 10px; }
.tag-off { background-color: #f1f1f1; color: #999999; border-radius: 4px; padding: 2px 6px; font-size: 10px; }
.tool-section { font-size: 14px; font-weight: 600; color: #333333; margin-top: 4px; }
.tool-tile { background-color: #ffffff; border: 1px solid #eeeeee; border-radius: 5px; padding: 0; }
.tool-tile:hover { background-color: #fbfbfb; border-color: #ffdab3; }
.tool-title { font-size: 13px; font-weight: 500; color: #222222; }
.tool-desc { font-size: 10.5px; color: #999999; }
.toast { background-color: #333333; border-radius: 6px; padding: 8px 16px; }
.toast label { color: #ffffff; font-size: 12px; }

.btn.win-btn { background-color: transparent; border: none; box-shadow: none; padding: 0; min-width: 30px; min-height: 26px; border-radius: 4px; }
.btn.link-orange { background-color: transparent; border: none; box-shadow: none; padding: 0; min-height: 22px; }
.btn.gear-btn { background-color: transparent; border: none; box-shadow: none; border-radius: 13px; }
switch.hr-switch { min-width: 44px; min-height: 24px; border-radius: 12px; background-image: none; background-color: #d9d9d9; border: none; box-shadow: none; }
switch.hr-switch:checked { background-image: none; background-color: #ff8a00; }
switch.hr-switch slider { min-width: 20px; min-height: 20px; border-radius: 10px; background-image: none; background-color: #ffffff; border: none; box-shadow: 0 0 2px rgba(0,0,0,0.2); margin: 2px; }


.pill-toggle { min-width: 42px; min-height: 24px; border-radius: 12px; background-color: #d9d9d9; border: none; box-shadow: none; padding: 3px; }
.pill-toggle label.pill-knob { min-width: 18px; min-height: 18px; border-radius: 9px; background-color: #ffffff; border: none; box-shadow: 0 0 2px rgba(0,0,0,0.2); }
.pill-toggle.on { background-color: #ff8a00; }
.btn.rec-arrow { background-color: transparent; border: none; box-shadow: none; padding: 0; min-width: 20px; min-height: 20px; }


tooltip.background, tooltip, .tooltip { background-color: #ffffff; color: #333333; border: none; border-radius: 0; box-shadow: none; padding: 4px 8px; }
tooltip label { color: #333333; font-size: 11px; padding: 0; margin: 0; }
dialog, messagedialog { background-color: #ffffff; border-radius: 8px; }
dialog button { min-height: 30px; min-width: 68px; padding: 0 14px; border-radius: 6px; border: 1px solid #d9d9d9; background-color: #ffffff; }
dialog button:hover { background-color: #f5f5f5; }
dialog button label { color: #333333; font-size: 12px; }
messagedialog .dialog-action-area button label { color: #333333; }

"#;
