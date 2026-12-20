pub const CSS: &str = r#"
* { font-family: "Source Han Sans CN", "Source Han Sans SC", "Noto Sans CJK SC", "DejaVu Sans", sans-serif; font-size: 13px; color: #1d2433; }
window { background-color: #f3f7fc; }
button { padding: 0; background-image: none; border: none; box-shadow: none; text-shadow: none; background-color: transparent; }
label { background-color: transparent; }
scrolledwindow, viewport { background-color: transparent; }
.titlebar { min-height: 38px; background-color: #ffffff; border-bottom: 1px solid #e6edf6; }
.tb-logo { min-width: 22px; min-height: 22px; border-radius: 6px; background-image: linear-gradient(135deg, #1677ff, #4da3ff); color: #ffffff; font-weight: 800; font-size: 10px; }
.tb-logo label { color: #ffffff; font-weight: 800; font-size: 10px; }
.tb-title { font-size: 13px; font-weight: 600; color: #1d2433; }
.tb-tag { font-size: 10px; color: #1677ff; background-color: #e8f3ff; border-radius: 4px; padding: 1px 6px; }
.win-btn { min-width: 44px; min-height: 38px; color: #4a5568; font-size: 15px; }
.win-btn:hover { background-color: #eef3fa; }
.win-btn.close:hover { background-color: #e81123; }
.win-btn.close:hover label { color: #ffffff; }
.sidebar { background-color: #fbfdff; border-right: 1px solid #e6edf6; }
.brand-icon { min-width: 38px; min-height: 38px; border-radius: 10px; background-color: #e8f3ff; }
.brand-icon label { color: #1677ff; font-size: 16px; font-weight: 800; }
.brand-name { font-size: 14px; font-weight: 700; color: #142033; }
.brand-sub { font-size: 11px; color: #8a98ad; }
.nav-item { min-height: 40px; padding: 0 12px; border-radius: 9px; color: #546176; font-size: 13.5px; font-weight: 500; }
.nav-item label { color: #546176; font-size: 13.5px; font-weight: 500; }
.nav-item:hover { background-color: #eff5fc; }
.nav-item:hover label { color: #1d2433; }
.nav-item.active { background-color: #e6f1ff; }
.nav-item.active label { color: #1677ff; font-weight: 600; }
.side-card { background-color: #f0f6ff; border: 1px solid #e1edff; border-radius: 10px; }
.sc-ic { color: #1677ff; font-size: 16px; }
.sc-title { font-size: 11.5px; font-weight: 600; color: #1d4d99; }
.sc-desc { font-size: 10px; color: #7c8da6; }
.ver { font-size: 10px; color: #9aa7ba; }
.main { padding: 20px 24px 28px 24px; }
.page-title { font-size: 20px; font-weight: 700; color: #162236; }
.page-title label { font-size: 20px; font-weight: 700; color: #162236; }
.page-sub { font-size: 12px; color: #8290a5; }
.btn { min-height: 34px; padding: 0 14px; border-radius: 8px; background-color: #ffffff; border: 1px solid #dce5f0; color: #31415a; font-size: 12.5px; font-weight: 500; }
.btn label { color: #31415a; font-size: 12.5px; font-weight: 500; }
.btn:hover { background-color: #f4f8fd; }
.btn.primary { background-color: #1677ff; border-color: #1677ff; }
.btn.primary label { color: #ffffff; }
.btn.primary:hover { background-color: #0f68e6; }
.btn.small { min-height: 30px; padding: 0 10px; font-size: 11.5px; }
.card-link { color: #1677ff; font-size: 11.5px; padding: 2px 0; }
.card-link label { color: #1677ff; font-size: 11.5px; }
.hero { background-image: linear-gradient(115deg, #0d64e8 0%, #2f8cff 58%, #6fb6ff 100%); border-radius: 16px; padding: 20px 24px; }
.hero label { color: #ffffff; }
.hero-eyebrow { font-size: 11px; color: rgba(255,255,255,0.85); }
.hero-title { font-size: 24px; font-weight: 700; color: #ffffff; }
.hero-sub { font-size: 12px; color: rgba(255,255,255,0.88); }
.hero-chip { background-color: rgba(255,255,255,0.18); border: 1px solid rgba(255,255,255,0.26); border-radius: 99px; padding: 4px 10px; font-size: 11.5px; color: #ffffff; }
.hero-chip label { color: #ffffff; font-size: 11.5px; }
.hero-badge { min-width: 76px; min-height: 76px; border-radius: 20px; background-color: rgba(255,255,255,0.18); border: 1px solid rgba(255,255,255,0.26); }
.hero-badge label { font-size: 34px; color: #ffffff; }
.hero-pct { font-size: 26px; font-weight: 800; color: #ffffff; }
.hero-pct-label { font-size: 11px; color: rgba(255,255,255,0.85); }
.stat-card, .card { background-color: #ffffff; border-radius: 14px; border: 1px solid #edf2f9; padding: 14px 16px; }
.card-title { font-size: 14px; font-weight: 700; color: #1a273b; }
.card-title label { font-size: 14px; font-weight: 700; color: #1a273b; }
.stat-name { font-size: 12px; color: #6d7b91; font-weight: 500; }
.stat-val { font-size: 24px; font-weight: 700; color: #162236; }
.stat-val label { font-size: 24px; font-weight: 700; color: #162236; }
.stat-sub { font-size: 11px; color: #8b98ab; }
.stat-ic { min-width: 30px; min-height: 30px; border-radius: 9px; }
.stat-ic label { font-size: 15px; }
.ic-blue { background-color: #e8f2ff; } .ic-blue label { color: #1677ff; }
.ic-green { background-color: #eaf8f0; } .ic-green label { color: #20a65a; }
.ic-orange { background-color: #fff4e3; } .ic-orange label { color: #f08c00; }
.ic-red { background-color: #feeeee; } .ic-red label { color: #e5484d; }
progressbar { min-height: 6px; padding: 0; margin: 0; border: none; background-color: transparent; }
progressbar trough { min-height: 6px; padding: 0; border: none; background-color: #edf2f8; border-radius: 99px; border: none; }
progressbar progress { min-height: 6px; padding: 0; border: none; border-radius: 99px; background-color: #1677ff; }
progressbar.p-green progress { background-color: #20a65a; }
progressbar.p-orange progress { background-color: #f08c00; }
progressbar.p-red progress { background-color: #e5484d; }
.kv-k { font-size: 12.5px; color: #8290a5; }
.kv-v { font-size: 12.5px; font-weight: 500; color: #26344b; }
.quick-item { background-color: #f7faff; border: 1px solid #edf3fb; border-radius: 10px; padding: 9px 11px; }
.quick-name { font-size: 12.5px; font-weight: 600; color: #25344b; }
.quick-desc { font-size: 11px; color: #8795aa; }
.empty-state { padding: 22px 12px; color: #8d9bb0; font-size: 12.5px; background-color: #f8fafd; border: 1px dashed #dbe5f1; border-radius: 10px; }
.empty-state label { color: #8d9bb0; font-size: 12.5px; }
.note { font-size: 11.5px; color: #7e8da3; background-color: #f6faff; border: 1px solid #e6f0fc; border-radius: 9px; padding: 9px 12px; }
.note label { font-size: 11.5px; color: #7e8da3; }
.mini-stat { background-color: #f7faff; border: 1px solid #eaf1fb; border-radius: 10px; padding: 10px 12px; }
.ms-k { font-size: 11px; color: #8492a7; }
.ms-v { font-size: 16px; font-weight: 700; color: #1b2a40; }
.ms-v label { font-size: 16px; font-weight: 700; color: #1b2a40; }
.row-flex { padding: 11px 0; border-bottom: 1px solid #f0f4fa; }
.rf-name { font-size: 13px; font-weight: 600; color: #243248; }
.rf-desc { font-size: 11.5px; color: #8896ab; }
.switch-btn { min-width: 42px; min-height: 23px; border-radius: 12px; background-color: #c9d4e3; }
.switch-btn label { font-size: 10px; color: #ffffff; font-weight: 700; }
.switch-btn.on { background-color: #1677ff; }
.scale { min-height: 28px; } scale trough { min-height: 4px; background-color: #dce5f0; border-radius: 99px; } scale highlight { background-color: #1677ff; border-radius: 99px; }
.profile { background-color: #ffffff; border: 1.5px solid #e4ebf5; border-radius: 12px; padding: 14px; }
.profile:hover { border-color: #b9d6ff; background-color: #f9fcff; }
.profile.active { border-color: #1677ff; background-color: #f0f7ff; }
.profile .p-ic { min-width: 34px; min-height: 34px; border-radius: 9px; background-color: #eef5ff; }
.profile .p-ic label { color: #1677ff; font-size: 17px; }
.profile .p-name { font-size: 13.5px; font-weight: 700; color: #1c2b41; }
.profile .p-name label { font-size: 13.5px; font-weight: 700; color: #1c2b41; }
.profile .p-desc { font-size: 11px; color: #8593a8; }
.profile .p-desc label { font-size: 11px; color: #8593a8; }
.sensor { background-color: #f7faff; border: 1px solid #e9f0fa; border-radius: 10px; padding: 10px 12px; }
.s-top { font-size: 11.5px; color: #72829a; }
.s-val { font-size: 17px; font-weight: 700; color: #1c2c44; }
.s-val label { font-size: 17px; font-weight: 700; color: #1c2c44; }
.s-chip { font-size: 10px; color: #98a6b9; }
.info-row { padding: 9px 0; border-bottom: 1px solid #f0f4fa; }
.ik { font-size: 12.5px; color: #8290a5; }
.iv { font-size: 12.5px; font-weight: 500; color: #23334a; }
.auto-item { background-color: #fbfdff; border: 1px solid #eaf0f8; border-radius: 10px; padding: 11px 12px; margin-bottom: 8px; }
.ai-name { font-size: 13px; font-weight: 600; color: #22324a; }
.ai-exec { font-size: 11px; color: #8795aa; }
.ai-file { font-size: 10.5px; color: #a0adbe; }
combobox button { background-color: #ffffff; border: 1px solid #d7e1ee; border-radius: 8px; min-height: 32px; padding: 0 9px; }
.toast { background-color: #1d2b40; color: #ffffff; padding: 9px 16px; border-radius: 9px; font-size: 12.5px; }
.toast label { color: #ffffff; font-size: 12.5px; }
"#;
