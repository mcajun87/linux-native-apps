pub const CSS: &str = r#"
* { font-family: "Source Han Sans CN", "Source Han Sans SC", "Noto Sans CJK SC", "DejaVu Sans", sans-serif; font-size: 13px; color: #1c2433; }
window { background-color: #f4f6fa; }
button { padding: 0; background-image: none; border: none; box-shadow: none; text-shadow: none; background-color: transparent; }
label { background-color: transparent; }
scrolledwindow, viewport { background-color: transparent; }
.titlebar { min-height: 38px; background-color: #ffffff; border-bottom: 1px solid #e9edf4; }
.tb-logo { min-width: 22px; min-height: 22px; border-radius: 6px; background-color: #ff7a1a; color: #ffffff; font-weight: 800; font-size: 10px; }
.tb-logo label { color: #ffffff; font-weight: 800; font-size: 10px; }
.tb-title { font-size: 13px; font-weight: 600; color: #1c2433; }
.tb-tag { font-size: 10px; color: #ff6a00; background-color: #fff0e5; border-radius: 4px; padding: 1px 6px; }
.win-btn { min-width: 44px; min-height: 38px; color: #4a5568; font-size: 15px; }
.win-btn:hover { background-color: #f1f4f9; }
.sidebar { background-color: #ffffff; border-right: 1px solid #e9edf4; }
.brand-icon { min-width: 38px; min-height: 38px; border-radius: 10px; background-color: #fff0e5; }
.brand-icon label { color: #ff6a00; font-size: 18px; font-weight: 800; }
.brand-name { font-size: 15px; font-weight: 800; color: #162033; }
.brand-sub { font-size: 10.5px; color: #8c99ac; }
.nav-item { min-height: 38px; padding: 0 12px; border-radius: 14px; color: #546176; font-size: 13.5px; font-weight: 500; }
.nav-item label { color: #546176; font-size: 13.5px; font-weight: 500; }
.nav-item:hover { background-color: #f7f9fc; }
.nav-item.active { background-color: #fff0e5; }
.nav-item.active label { color: #ff6a00; font-weight: 700; }
.side-card { background-color: #fff8f2; border: 1px solid #ffe3cd; border-radius: 10px; }
.sc-ic { color: #ff6a00; font-size: 16px; }
.sc-title { font-size: 11.5px; font-weight: 700; color: #a84a00; }
.sc-desc { font-size: 10px; color: #b08263; }
.ver { font-size: 10px; color: #9aa7ba; }
.main { padding: 18px 24px 24px 24px; }
.page-title { font-size: 20px; font-weight: 800; color: #162236; }
.page-title label { font-size: 20px; font-weight: 800; color: #162236; }
.page-sub { font-size: 12px; color: #8290a5; }
.btn { min-height: 36px; padding: 0 16px; border-radius: 14px; background-color: #ffffff; border: 1px solid #dce3ee; color: #31415a; font-size: 12.5px; font-weight: 500; }
.btn label { color: #31415a; font-size: 12.5px; font-weight: 500; }
.btn:hover { background-color: #f4f7fc; }
.btn.primary { background-color: #ff7a1a; border-color: #ff7a1a; }
.btn.primary label { color: #ffffff; }
.btn.primary:hover { background-color: #f06a08; }
.btn.small { min-height: 28px; padding: 0 9px; font-size: 11.5px; }
.card { background-color: #ffffff; border-radius: 20px; border: 1px solid #e9eef6; padding: 16px 18px; }
.card-title { font-size: 14px; font-weight: 800; color: #1a273b; }
.card-title label { font-size: 14px; font-weight: 800; color: #1a273b; }
.hero { background-image: linear-gradient(115deg, #ff6a00 0%, #ff8a2b 58%, #ffb15c 100%); border-radius: 24px; padding: 22px 24px; }
.hero label { color: #ffffff; }
.hero-title { font-size: 24px; font-weight: 800; color: #ffffff; }
.hero-sub { font-size: 12px; color: rgba(255,255,255,0.9); }
.hero-badge { min-width: 86px; min-height: 86px; border-radius: 24px; background-color: rgba(255,255,255,0.18); border: 1px solid rgba(255,255,255,0.3); }
.hero-badge label { font-size: 40px; color: #ffffff; }
.tile { background-color: #ffffff; border-radius: 18px; border: 1px solid #e9eef6; padding: 12px 14px; }
.tile-title { font-size: 13px; font-weight: 700; color: #1a273b; }
.tile-sub { font-size: 11px; color: #8592a6; }
.tile-on { font-size: 11px; color: #1f9d55; font-weight: 700; }
.tile-off { font-size: 11px; color: #d64545; font-weight: 700; }
.switch-btn { min-width: 44px; min-height: 24px; border-radius: 12px; background-color: #dfe5ee; color: #8b97aa; font-size: 11px; }
.switch-btn label { color: #7e8a9e; font-size: 11px; font-weight: 700; }
.switch-btn.on { background-color: #ff7a1a; }
.switch-btn.on label { color: #ffffff; }
.list-row { background-color: #ffffff; border: 1px solid #e9eef6; border-radius: 16px; padding: 10px 12px; }
.row-title { font-size: 12.5px; font-weight: 600; color: #223047; }
.row-sub { font-size: 11px; color: #8895a9; }
.empty { font-size: 12px; color: #8f9bb0; padding: 16px; }
.kv-k { font-size: 12px; color: #7c899d; }
.kv-v { font-size: 12px; font-weight: 600; color: #223047; }
.progress { min-height: 6px; border-radius: 3px; }
progressbar trough { min-height: 6px; background-color: #eef1f6; border-radius: 3px; }
progressbar progress { min-height: 6px; background-color: #ff7a1a; border-radius: 3px; }
.toast { background-color: #1f2937; border-radius: 10px; padding: 8px 16px; }
.toast label { color: #ffffff; font-size: 12.5px; }
.tag-red { background-color: #fdecec; color: #d64545; border-radius: 5px; padding: 1px 7px; font-size: 10.5px; font-weight: 700; }
.tag-green { background-color: #e9f8ef; color: #1f9d55; border-radius: 5px; padding: 1px 7px; font-size: 10.5px; font-weight: 700; }
.note { font-size: 11px; color: #8a97aa; }
"#;
