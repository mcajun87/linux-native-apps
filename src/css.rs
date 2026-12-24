pub const CSS: &str = r#"
* { font-family: "Source Han Sans CN", "Source Han Sans SC", "Noto Sans CJK SC", "DejaVu Sans", sans-serif; font-size: 12.5px; color: #1f2329; }
window { background-color: #ffffff; }
button { min-height: 0; min-width: 0; padding: 0; font-size: 12px; background-image: none; text-shadow: none; box-shadow: none; -gtk-icon-shadow: none; border: none; background-color: transparent; -gtk-outline-radius: 8px; }
button:focus { outline: none; }
entry, textview, textview text { background-color: transparent; }
label { background-color: transparent; }
scrolledwindow, viewport { background-color: transparent; }
separator { background-color: #e8ebf0; min-height: 1px; min-width: 1px; }

.root { background-color: #ffffff; }
.titlebar { background-color: #f7f8fb; background-image: none; min-height: 36px; border-bottom: 1px solid #e8ebf0; padding: 0 0 0 12px; }
.tb-app { min-width: 20px; min-height: 20px; border-radius: 5px; background-color: #2563eb; color: #ffffff; font-weight: 700; font-size: 11px; }
.tb-title { font-size: 11.5px; color: #5b6472; }
.tb-btn { min-width: 42px; min-height: 36px; border-radius: 0; color: #4b5563; font-size: 14px; }
.tb-btn:hover { background-color: #e9ecf2; }
.tb-close:hover { background-color: #e5484d; color: #ffffff; }

.sidebar { background-color: #f6f7f9; border-right: 1px solid #e8ebf0; }
.sb-head { padding: 8px 10px 6px 12px; }
.sb-brand { font-size: 16px; font-weight: 700; color: #1f2329; }
.sb-chev { color: #8b93a1; font-size: 15px; }
.icon-btn { min-width: 28px; min-height: 28px; border-radius: 8px; color: #5b6472; font-size: 15px; }
.icon-btn:hover { background-color: #e9ecf1; }
.sb-search { padding: 0 8px 6px 8px; }
.sb-search entry { background-color: #ffffff; border: 1px solid #dfe3ea; border-radius: 9px; padding: 5px 8px; font-size: 12px; min-height: 28px; }
.menu-btn { min-height: 36px; padding: 0 10px; border-radius: 9px; color: #2b3038; font-size: 12.5px; }
.menu-btn:hover { background-color: #e9ecf1; }
.menu-btn.active { background-color: #e6e9ef; color: #111827; font-weight: 600; }
.menu-ic { color: #5b6472; font-size: 15px; min-width: 20px; }
.sb-scroll { padding: 0 10px 0 10px; }
.sb-section { font-size: 11px; color: #9aa1ad; margin: 9px 8px 3px 8px; }
.sb-item { min-height: 32px; padding: 0 8px; border-radius: 8px; color: #2b3038; font-size: 12.5px; }
.sb-item:hover { background-color: #eceef2; }
.sb-item.active { background-color: #e7e9ee; }
.h-item { min-height: 34px; padding: 0 6px; border-radius: 8px; color: #2b3038; }
.h-item:hover { background-color: #eceef2; }
.h-item.active { background-color: #e7e9ee; }
.h-ic { min-width: 22px; min-height: 22px; border-radius: 6px; background-color: #e6e9ef; color: #5b6472; font-size: 10px; font-weight: 700; }
.h-title { font-size: 12px; color: #2b3038; }
.h-time { color: #98a0ad; font-size: 11px; }
.history-empty { font-size: 11px; color: #9aa1ad; padding: 6px 8px; }
.sb-bottom { padding: 7px 10px 8px 10px; border-top: 1px solid #e8ebf0; }
.avatar { min-width: 28px; min-height: 28px; border-radius: 14px; background-color: #2f6fed; color: #ffffff; font-weight: 700; font-size: 12px; }
.acc-name { font-size: 12.5px; font-weight: 600; color: #1f2329; }
.acc-chev { color: #8b93a1; font-size: 13px; }

.main { background-color: #ffffff; }
.main-header { min-height: 54px; padding: 0 12px; }
.conv-title { font-size: 14px; font-weight: 700; color: #1f2329; }
.conv-sub { font-size: 10.5px; color: #9aa1ad; }
.header-ic { min-width: 30px; min-height: 30px; border-radius: 8px; color: #5b6472; font-size: 15px; }
.header-ic:hover { background-color: #f1f3f6; }

.msg-ai { background-color: #f7f8fa; border-radius: 14px; padding: 10px 14px; font-size: 12.8px; }
.msg-ai label { font-size: 12.8px; color: #1f2329; }
.msg-ai-err { background-color: #fdf0ef; }
.msg-ai-err label { color: #b42318; }
.ctx-chip label { color: inherit; }
.dark .msg-ai { background-color: #161b24; }
.dark .msg-ai label { color: #e5e7eb; }
.dark .msg-ai-err { background-color: #2b1818; }
.dark .msg-ai-err label { color: #ff8a80; }
.chat-guide { background-color: #f7f8fa; border: 1px solid #e6e9ef; border-radius: 14px; padding: 16px 18px; }
.chat-guide label { color: #5b6472; }
.dark .chat-guide { background-color: #151a23; border-color: #252d3c; }
.dark .chat-guide label { color: #aab4c6; }
.welcome-box { padding: 18px 24px 8px 24px; }
.welcome-title { font-size: 27px; font-weight: 700; color: #1f2329; }
.hero-avatar { min-width: 46px; min-height: 46px; border-radius: 23px; background-image: linear-gradient(135deg, #2563eb, #60a5fa); color: #ffffff; font-size: 21px; font-weight: 700; }
.mode-tabs { background-color: #f0f2f5; border-radius: 18px; padding: 3px; margin-bottom: 18px; }
.mode-tab { border-radius: 15px; padding: 6px 22px; min-height: 30px; }
.mode-tab-label { font-size: 13.5px; color: #5b6472; }
.mode-tab.active { background-color: #ffffff; }
.mode-tab.active .mode-tab-label { color: #1f2329; font-weight: 700; }
.cat-chip { background-color: #ffffff; border: 1px solid #e6e9ef; border-radius: 16px; padding: 7px 13px; min-height: 32px; }
.cat-chip:hover { background-color: #f5f7fa; border-color: #d8dde6; }
.cat-ic { font-size: 12px; color: #4b5563; }
.cat-name { font-size: 12px; color: #374151; font-weight: 600; }
.sug-row { border-radius: 10px; padding: 8px 10px; min-height: 40px; }
.sug-row:hover { background-color: #f4f6f9; }
.sug-row-ic { min-width: 24px; min-height: 24px; border-radius: 6px; border: 1.5px solid #6b7280; color: #4b5563; font-size: 11px; font-weight: 700; }
.sug-row-ic label { color: #4b5563; }
.sug-row-title { font-size: 13px; color: #1f2329; }
.welcome-env { font-size: 11.5px; color: #7b8494; padding: 0 30px; }
.sug-grid { padding: 8px 6px 2px 6px; }
.sug-card { background-color: #f8f9fb; border: 1px solid #eef0f4; border-radius: 12px; padding: 11px 13px; min-height: 58px; min-width: 280px; }
.sug-card:hover { background-color: #f2f4f8; border-color: #dfe3eb; }
.sug-title { font-size: 13px; font-weight: 600; color: #1f2329; }
.sug-desc { font-size: 11px; color: #8b93a1; }
.sug-icon { min-width: 28px; min-height: 28px; border-radius: 8px; color: #ffffff; font-weight: 700; font-size: 12px; }
.chips-row { padding: 8px 12px 4px 12px; }
.chip { background-color: #f0f2f5; border-radius: 9px; padding: 4px 9px; font-size: 11px; color: #5b6472; }
.chip-blue { background-color: #edf2fb; color: #2f5fb3; }

.tile-blue { background-color: #3b82f6; } .tile-green { background-color: #22c55e; } .tile-teal { background-color: #0ea5b7; }
.tile-orange { background-color: #f97316; } .tile-purple { background-color: #8b5cf6; } .tile-gray { background-color: #64748b; }
.tile-yellow { background-color: #eab308; } .tile-red { background-color: #ef4444; }

.thread-box { padding: 14px 26px 10px 26px; }
.msg-row { padding: 2px 0 8px 0; }
.msg-user { background-color: #f1f3f5; border-radius: 14px; padding: 9px 14px; font-size: 12.5px; color: #1f2329; }
.task-card { background-color: #ffffff; border: 1px solid #e6e9ef; border-radius: 14px; padding: 13px 15px; }
.tc-avatar { min-width: 26px; min-height: 26px; border-radius: 7px; background-color: #3b82f6; color: #ffffff; font-weight: 700; font-size: 12px; }
.tc-title { font-size: 14px; font-weight: 700; color: #1f2329; }
.status-pill { border-radius: 9px; padding: 2px 8px; font-size: 10.5px; font-weight: 600; }
.status-done { background-color: #e7f7ef; color: #0b8a5f; }
.status-run { background-color: #eaf2ff; color: #1668ff; }
.status-err { background-color: #fdecec; color: #d93025; }
.status-cancel { background-color: #f1f2f4; color: #6b7280; }
.tc-meta { font-size: 10.8px; color: #8b93a1; }
.steps-box { padding: 2px 0 4px 0; }
.step-row { min-height: 25px; }
.step-check { min-width: 20px; font-size: 12px; font-weight: 700; color: #22a06b; }
.step-pending { color: #c2c8d2; }
.step-text { font-size: 12px; color: #3f4652; }
.step-running .step-text { color: #1668ff; }
.tc-logs { background-color: #f7f8fa; border-radius: 8px; padding: 8px 10px; font-size: 11px; color: #5b6472; }
.tc-logs label { font-size: 11px; color: #5b6472; }
.confirm-box { background-color: #fff8e8; border: 1px solid #f2d492; border-radius: 10px; padding: 10px 12px; }
.confirm-box label { color: #5c4a1f; font-size: 12px; }
.artifact-card { background-color: #ffffff; border: 1px solid #e6e9ef; border-radius: 12px; padding: 9px 11px; }
.artifact-card:hover { border-color: #d3d9e3; }
.artifact-ic { min-width: 28px; min-height: 28px; border-radius: 7px; background-color: #3b82f6; color: #ffffff; font-weight: 700; font-size: 12px; }
.ac-name { font-size: 12.5px; font-weight: 600; color: #1f2329; }
.ac-prev { font-size: 10.8px; color: #8b93a1; }
.summary-box { background-color: #f7f8fa; border-radius: 8px; padding: 9px 11px; font-size: 11.8px; color: #4b5563; }
.summary-box label { font-size: 11.8px; color: #4b5563; }
.summary-err label { color: #b42318; }
.small-btn { border: 1px solid #dfe3ea; border-radius: 8px; padding: 4px 10px; min-height: 28px; background-color: #ffffff; font-size: 11.5px; color: #374151; }
.small-btn:hover { background-color: #f5f6f8; }
.small-btn.primary { background-color: #1668ff; color: #ffffff; border-color: #1668ff; font-weight: 600; }
.small-btn.primary:hover { background-color: #0f5be0; }

.composer-wrap { padding: 0 24px 0 24px; }
.composer { background-color: #ffffff; border: 1px solid #dfe4ec; border-radius: 18px; padding: 9px 12px 7px 12px; box-shadow: 0 2px 10px rgba(15,23,42,0.05); }
.ctx-chips { padding: 0 0 4px 0; }
.ctx-chip { background-color: #edf2fb; border-radius: 8px; padding: 3px 8px; font-size: 11px; color: #2f5fb3; }
.chip-x { color: #5b7bb5; font-size: 11px; padding: 0 2px; }
.prompt-scroll { min-height: 44px; }
.prompt-text textview, .prompt-text textview text { background-color: transparent; font-size: 13px; color: #1f2329; }
.prompt-placeholder { color: #9aa1ad; font-size: 13px; }
.composer-bar { padding: 2px 0 0 0; }
.composer-sep { color: #e3e7ed; font-size: 12px; padding: 0 2px; }
.pill { min-height: 28px; padding: 0 8px; border-radius: 8px; color: #4b5563; font-size: 11.5px; }
.pill:hover { background-color: #f2f4f7; }
.pill.active { background-color: #eef4ff; color: #1668ff; }
.pill-ic { font-size: 13px; color: #5b6472; }
.pill-dot { color: #7b8494; font-size: 10px; }
.model-trigger { padding: 0 9px; min-height: 28px; border-radius: 8px; color: #374151; font-size: 11.5px; }
.model-trigger:hover { background-color: #f2f4f7; }
.model-chev { color: #9aa1ad; font-size: 13px; }
.send-btn { min-width: 32px; min-height: 32px; border-radius: 16px; background-color: #1668ff; color: #ffffff; font-size: 16px; font-weight: 700; }
.send-btn:hover { background-color: #0f5be0; }
.send-btn.busy { background-color: #374151; }
.composer-footer { font-size: 10.5px; color: #9aa1ad; padding: 6px 0 7px 0; }

.bench { background-color: #fafbfc; border-left: 1px solid #e8ebf0; }
.bench-head { padding: 12px 12px 8px 14px; }
.bench-title { font-size: 13.5px; font-weight: 700; color: #1f2329; }
.bench-sec-head { font-size: 11.5px; color: #5b6472; padding: 10px 12px 4px 12px; }
.bench-empty { font-size: 11px; color: #9aa1ad; padding: 4px 14px 10px 14px; }
.bench-progress { margin: 2px 10px 2px 10px; padding: 9px 10px; background-color: #ffffff; border: 1px solid #e6e9ef; border-radius: 10px; }
.bp-title { font-size: 11.5px; font-weight: 600; color: #1f2329; }
.bp-meta { font-size: 10.5px; color: #8b93a1; }
.bp-dot { color: #22a06b; font-size: 11px; }
.progress trough { background-color: #e9edf4; border-radius: 3px; min-height: 5px; }
.progress progress { background-color: #1668ff; border-radius: 3px; min-height: 5px; }
.b-art-row { min-height: 42px; padding: 5px 8px; border-radius: 10px; }
.b-art-row:hover { background-color: #eef1f5; }
.b-art-name { font-size: 12px; font-weight: 500; color: #1f2329; }
.b-art-sub { font-size: 10.5px; color: #8b93a1; }
.b-skill-chips { padding: 0 12px 6px 12px; }
.skill-chip { background-color: #ffffff; border: 1px solid #e4e7ed; border-radius: 7px; padding: 4px 8px; font-size: 10.8px; color: #5b6472; }
.skill-chip:hover { background-color: #f2f4f7; }
.b-recent-row { min-height: 28px; padding: 2px 12px; font-size: 11.5px; color: #5b6472; border-radius: 7px; }
.b-recent-row:hover { background-color: #eef1f5; }
.bench-link { padding: 6px 12px; font-size: 11.5px; color: #5b6472; border-radius: 8px; }
.bench-link:hover { background-color: #eef1f5; }
.b-media-empty { font-size: 11px; color: #9aa1ad; padding: 2px 14px 8px 14px; }

popover { background-color: transparent; border: none; box-shadow: none; padding: 0; }
.pop-card { background-color: #ffffff; border: 1px solid #e4e7ed; border-radius: 12px; padding: 6px; box-shadow: 0 8px 24px rgba(15,23,42,0.16); }
.pop-item { min-height: 32px; border-radius: 8px; padding: 4px 8px; font-size: 12.2px; color: #2b3038; }
.pop-item:hover { background-color: #f2f4f7; }
.pop-item.active { background-color: #eef4ff; color: #1668ff; font-weight: 600; }
.pop-ic { min-width: 20px; font-size: 14px; color: #5b6472; }
.pop-title { font-size: 12.5px; font-weight: 600; color: #1f2329; }
.pop-desc { font-size: 10.8px; color: #8b93a1; }
.pop-sec { font-size: 10.8px; color: #9aa1ad; padding: 6px 8px 2px 8px; }
.pop-sep { margin: 5px 6px; }
.pop-check { color: #1668ff; font-size: 13px; min-width: 18px; }
.pop-dot { color: #3b82f6; min-width: 12px; font-size: 10px; }
.pop-badge { background-color: #eef4ff; color: #2563eb; border-radius: 5px; padding: 1px 5px; font-size: 9.8px; }

.quick-row { min-height: 34px; border-radius: 8px; padding: 3px 9px; }
.quick-row:hover { background-color: #f2f4f7; }
.quick-ic { min-width: 22px; font-size: 14px; color: #4b5563; }
.quick-name { font-size: 12.2px; color: #2b3038; }
.model-row { min-height: 30px; border-radius: 8px; padding: 3px 9px; }
.model-row:hover { background-color: #f2f4f7; }
.mr-name { font-size: 12.2px; color: #2b3038; }
.mr-rate { font-size: 10.5px; color: #9aa1ad; }
.model-check { color: #1668ff; font-size: 12px; font-weight: 700; }
.badge { border-radius: 5px; padding: 1px 5px; font-size: 9.5px; font-weight: 600; }
.badge.green { background-color: #e7f7ee; color: #0b8a5f; }
.badge.blue { background-color: #eaf2ff; color: #2563eb; }
.model-info { background-color: #ffffff; border-radius: 12px; padding: 12px 14px; min-width: 260px; }
.mi-title { font-size: 13px; font-weight: 700; color: #1f2329; }
.mi-desc { font-size: 11.5px; color: #6b7280; }
.mi-rate { font-size: 11px; color: #8b93a1; }
.mi-row { min-height: 32px; padding: 4px 4px; border-radius: 8px; }
.mi-row:hover { background-color: #f5f7fa; }
.mi-row-title { font-size: 12px; color: #374151; }
.mi-row-val { font-size: 12px; color: #6b7280; }
.mi-sub { padding: 2px 0 6px 8px; }
.mi-sub-btn { border-radius: 7px; padding: 4px 8px; font-size: 11.5px; color: #374151; min-height: 26px; }
.mi-sub-btn:hover { background-color: #eef2f8; }
.mi-sub-btn.on { color: #1668ff; font-weight: 700; background-color: #eef4ff; }

.toast { background-color: rgba(31,35,41,0.93); color: #ffffff; border-radius: 9px; padding: 8px 14px; font-size: 12px; box-shadow: 0 6px 20px rgba(0,0,0,0.20); margin-bottom: 78px; }

.modal-layer { background-color: rgba(15,23,42,0.30); }
.settings-panel { background-color: #ffffff; border-radius: 18px; box-shadow: 0 18px 50px rgba(15,23,42,0.25); }
.settings-left { background-color: #f7f8fb; border-right: 1px solid #e8ebf0; padding: 14px 12px 12px 12px; }
.settings-search { background-color: #ffffff; border: 1px solid #dfe3ea; border-radius: 10px; padding: 4px 8px; min-height: 32px; font-size: 12px; }
.set-acc-name { font-size: 13px; font-weight: 600; color: #1f2329; }
.set-acc-id { font-size: 10.5px; color: #8b93a1; }
.set-nav-scroll { padding: 0; }
.set-nav-item { min-height: 38px; border-radius: 9px; padding: 0 8px; font-size: 12.5px; color: #2b3038; }
.set-nav-item:hover { background-color: #eceef2; }
.set-nav-item.active { background-color: #e9ebf0; font-weight: 600; }
.set-nav-ic { min-width: 22px; min-height: 22px; border-radius: 6px; color: #ffffff; font-size: 11px; }
.settings-right { padding: 14px 20px 14px 20px; }
.settings-title { font-size: 15px; font-weight: 700; color: #1f2329; }
.settings-scroll { padding: 0 2px 0 0; }
.set-group-title { font-size: 11px; color: #8b93a1; margin: 12px 0 5px 2px; }
.set-card { background-color: #fafbfc; border: 1px solid #eef0f4; border-radius: 12px; padding: 2px 14px; }
.set-row { min-height: 48px; padding: 6px 0; border-bottom: 1px solid #f0f2f6; }
.set-row:last-child { border-bottom: none; }
.set-ic { min-width: 26px; min-height: 26px; border-radius: 7px; color: #ffffff; font-size: 12px; }
.set-title { font-size: 12.5px; font-weight: 500; color: #1f2329; }
.set-desc { font-size: 10.8px; color: #8b93a1; }
.set-val { font-size: 12px; color: #8b93a1; }
.dark .set-val { color: #8d96a8; }
.set-select { font-size: 12px; color: #5b6472; padding: 4px 6px; border-radius: 7px; min-height: 26px; }
.set-select:hover { background-color: #eef1f5; }
.set-about { background-color: #f7f8fa; border-radius: 10px; padding: 10px 12px; font-size: 11.2px; color: #7b8494; }
.set-about label { font-size: 11.2px; color: #7b8494; }
.set-field entry { background-color: #ffffff; border: 1px solid #dfe3ea; border-radius: 8px; padding: 4px 8px; min-height: 28px; font-size: 11.8px; }
.set-field entry:disabled { background-color: #f3f5f8; color: #8b93a1; }
.set-link { color: #1668ff; font-size: 11.5px; padding: 4px 6px; }
.set-link:hover { background-color: #eef4ff; border-radius: 6px; }
switch { background-color: #d9dde5; border-radius: 11px; min-width: 38px; min-height: 22px; border: none; }
switch:checked { background-color: #1668ff; }
switch slider { min-width: 18px; min-height: 18px; border-radius: 9px; background-color: #ffffff; margin: 2px; border: none; box-shadow: 0 1px 2px rgba(0,0,0,0.2); }
.set-skills-row { padding: 8px 0; }
.skill-modal-row { padding: 5px 2px; }
.skill-modal-ic { min-width: 24px; font-size: 16px; color: #1668ff; }
.skill-modal-title { font-size: 12.5px; font-weight: 600; color: #1f2329; }
.skill-modal-desc { font-size: 11px; color: #8b93a1; }

.simple-panel { background-color: #ffffff; border-radius: 16px; min-width: 470px; padding: 18px 20px 16px 20px; box-shadow: 0 18px 50px rgba(15,23,42,0.28); }
.simple-title { font-size: 14px; font-weight: 700; color: #1f2329; }
.simple-body { padding: 10px 0 12px 0; }
.simple-body label { font-size: 12px; color: #5b6472; }
.simple-input { background-color: #ffffff; border: 1px solid #1668ff; border-radius: 9px; padding: 5px 8px; min-height: 32px; font-size: 12.5px; }
.simple-foot { padding-top: 4px; }

.dark .titlebar, .titlebar.dark { background-color: #151a23; background-image: none; border-color: #252d3c; }
.dark .tb-title { color: #9aa4b6; }
.dark .tb-btn { color: #c3cad6; }
.dark .tb-btn:hover { background-color: #232b3a; }
.dark .sidebar { background-color: #11151d; border-color: #232936; }
.dark .sb-brand, .dark .conv-title, .dark .welcome-title, .dark .menu-btn, .dark .sb-item, .dark .h-title, .dark .acc-name, .dark .tc-title, .dark .ac-name, .dark .bench-title, .dark .bp-title, .dark .b-art-name, .dark .sug-title, .dark .set-title, .dark .settings-title, .dark .set-acc-name, .dark .pop-title, .dark .quick-name, .dark .mr-name, .dark .pop-item, .dark .mi-title { color: #e5e7eb; }
.dark .conv-sub, .dark .welcome-env, .dark .sb-section, .dark .sug-desc, .dark .tc-meta, .dark .ac-prev, .dark .bench-empty, .dark .bp-meta, .dark .b-art-sub, .dark .set-desc, .dark .set-acc-id, .dark .pop-desc, .dark .mr-rate, .dark .mi-desc, .dark .mi-rate, .dark .composer-footer { color: #8d96a8; }
.dark .main, .dark .root { background-color: #0f131a; }
.dark .welcome-box, .dark .content-stack { background-color: #0f131a; }
.dark .sug-card { background-color: #161b24; border-color: #242b39; }
.dark .mode-tabs { background-color: #1d2330; }
.dark .mode-tab.active { background-color: #2b3342; }
.dark .mode-tab.active .mode-tab-label { color: #f1f3f6; }
.dark .mode-tab-label { color: #9aa4b5; }
.dark .cat-chip { background-color: #161b24; border-color: #2a3242; }
.dark .cat-chip:hover { background-color: #1d2430; }
.dark .cat-name, .dark .sug-row-title { color: #e5e7eb; }
.dark .sug-row:hover { background-color: #1a202b; }
.dark .sug-row-ic { border-color: #7c8799; color: #cbd5e1; }
.dark .sug-row-ic label { color: #cbd5e1; }
.dark .sug-card:hover { background-color: #1c2330; border-color: #30394a; }
.dark .menu-btn:hover, .dark .icon-btn:hover, .dark .header-ic:hover { background-color: #1c2330; }
.dark .menu-btn.active, .dark .sb-item:hover, .dark .h-item:hover { background-color: #1c2330; }
.dark .sb-item.active, .dark .h-item.active { background-color: #232b3b; }
.dark .h-ic { background-color: #2a3344; color: #aab4c6; }
.dark .sb-bottom { border-color: #232936; }
.dark .sb-search entry, .dark .settings-search, .dark .set-field entry, .dark .settings-right entry { background-color: #1b2130; border-color: #2b3343; color: #e5e7eb; }
.dark .chip { background-color: #1d2432; color: #aab4c6; }
.dark .msg-user { background-color: #1d2533; color: #e5e7eb; }
.dark .task-card, .dark .artifact-card, .dark .bench-progress { background-color: #151a23; border-color: #252d3c; }
.dark .bench { background-color: #11151d; border-color: #232936; }
.dark .tc-logs, .dark .summary-box, .dark .tc-logs label, .dark .summary-box label { background-color: #121720; color: #aab2c0; }
.dark .composer { background-color: #171c26; border-color: #2a3242; }
.dark .prompt-text textview, .dark .prompt-text textview text { color: #e5e7eb; }
.dark .pill, .dark .model-trigger, .dark .pill-ic { color: #c3cad6; }
.dark .pill:hover, .dark .model-trigger:hover, .dark .quick-row:hover, .dark .model-row:hover, .dark .pop-item:hover, .dark .mi-row:hover, .dark .set-select:hover, .dark .skill-chip:hover, .dark .b-art-row:hover, .dark .b-recent-row:hover, .dark .bench-link:hover { background-color: #202838; }
.dark .pop-card, .dark .model-info { background-color: #171c26; border-color: #2b3343; }
.dark .badge.green { background-color: #10382b; color: #5ee0aa; }
.dark .badge.blue { background-color: #1a2c50; color: #8ab4ff; }
.dark .mi-row-title, .dark .mi-row-val, .dark .mi-sub-btn, .dark .set-select { color: #c3cad6; }
.dark .mi-sub-btn.on { background-color: #1a2c50; color: #8ab4ff; }
.dark .settings-panel { background-color: #11151d; }
.dark .settings-left { background-color: #151a23; border-color: #252d3c; }
.dark .set-card { background-color: #161b24; border-color: #242b39; }
.dark .set-row { border-color: #222a38; }
.dark .set-nav-item { color: #c3cad6; }
.dark .set-nav-item:hover { background-color: #202838; }
.dark .set-nav-item.active { background-color: #253044; color: #ffffff; }
.dark .set-about { background-color: #161b24; }
.dark .set-about label { color: #8d96a8; }
.dark .simple-panel { background-color: #171c26; }
.dark .simple-body label { color: #aab4c6; }
.dark .simple-input { background-color: #11151d; border-color: #3b82f6; color: #e5e7eb; }
.dark .skill-chip { background-color: #171c26; border-color: #2b3343; color: #aab4c6; }
.dark .skill-modal-title { color: #e5e7eb; }
.dark .set-link { color: #8ab4ff; }
.dark .summary-err label { color: #ff8a80; }
.dark .confirm-box { background-color: #2a2415; border-color: #5c4b22; }
.dark .confirm-box label { color: #f1dfae; }

.send-btn label, .send-btn.busy label, .avatar label, .tc-avatar label, .artifact-ic label, .h-ic label, .tb-app label, .tile-blue label, .tile-green label, .tile-teal label, .tile-orange label, .tile-purple label, .tile-gray label, .tile-yellow label, .tile-red label, .set-ic label, .sug-icon label, .small-btn.primary label, .tb-close:hover label, .set-nav-ic label { color: #ffffff; }
.pop-item.active label { color: #1668ff; font-weight: 600; }
.dark .pop-item.active label { color: #8ab4ff; }
.mi-sub-btn.on label { color: #1668ff; font-weight: 700; }
.dark .mi-sub-btn.on label { color: #8ab4ff; }
.pill.active label, .pill.active .pill-ic, .pill.active .pill-dot { color: #1668ff; }
.status-done label { color: #0b8a5f; }
.status-run label { color: #1668ff; }
.status-err label { color: #d93025; }
.status-cancel label { color: #6b7280; }
.step-check label { color: #22a06b; }
.step-pending label { color: #c2c8d2; }
.dark .step-pending label { color: #566074; }
.step-running .step-text { color: #1668ff; }
.step-text label { color: #3f4652; }
.dark .step-text label { color: #c3cad6; }
.tc-logs label, .summary-box label { color: #5b6472; }
.dark .tc-logs label, .dark .summary-box label { color: #aab2c0; }
.summary-err label { color: #b42318; }
.dark .summary-err label { color: #ff8a80; }
.confirm-box label { color: #5c4a1f; }
.dark .confirm-box label { color: #f1dfae; }
.simple-body label { color: #5b6472; }
.dark .simple-body label { color: #aab4c6; }
.set-about label { color: #7b8494; }
.dark .set-about label { color: #8d96a8; }
.pop-check label { color: #1668ff; }
.pop-dot label { color: #3b82f6; }
.pop-ic label, .pill-ic label, .menu-ic label, .sb-chev label, .acc-chev label, .icon-btn label, .header-ic label, .tb-btn label, .pop-desc label, .pop-sec label, .set-chev label { color: inherit; }
.mi-row-title label, .mi-row-val label { color: inherit; }
.set-title label { color: #1f2329; }
.dark .set-title label { color: #e5e7eb; }
.tb-btn label, .icon-btn label, .header-ic label { color: #5b6472; }
.dark .tb-btn label, .dark .icon-btn label, .dark .header-ic label { color: #b7bfcc; }
.tb-close:hover label { color: #ffffff; }
.quick-name label, .mr-name label, .pop-title label, .set-acc-name label, .conv-title label, .tc-title label, .welcome-title label, .settings-title label, .simple-title label, .mi-title label, .ac-name label, .sug-title label, .bench-title label, .bp-title label, .b-art-name label, .sb-brand label, .acc-name label, .set-nav-item label, .menu-btn label, .sb-item label, .h-title label { color: inherit; }
.dark .set-nav-item label { color: #b8c0cf; }
.dark .set-nav-item.active label { color: #ffffff; }
.dark .menu-btn label { color: #c3cad6; }
.dark .menu-btn.active label { color: #ffffff; }
.dark .sb-item label { color: #c3cad6; }
.dark .sb-item.active label { color: #ffffff; }
.dark .h-title label { color: #e5e7eb; }
.dark .h-item.active .h-title label { color: #ffffff; }
.dark .pop-item label { color: #e5e7eb; }
.dark .pop-item.active label { color: #8ab4ff; }
.dark .pill label, .dark .model-trigger label { color: #c3cad6; }
.dark .pill.active label { color: #8ab4ff; }
.dark .set-select label { color: #c3cad6; }
.dark .mi-sub-btn label { color: #c3cad6; }
.dark .mi-sub-btn.on label { color: #8ab4ff; }
.dark .quick-name label, .dark .mr-name label { color: #e5e7eb; }
.dark .skill-chip label { color: #aab4c6; }
.dark .set-link label { color: #8ab4ff; }
.dark .model-row label, .dark .quick-row label { color: #e5e7eb; }
.dark .set-field label { color: #aab4c6; }
.dark .set-val label { color: #8d96a8; }
.dark .conv-sub label, .dark .welcome-env label, .dark .sb-section label, .dark .set-desc label, .dark .pop-desc label { color: #8d96a8; }


/* ---------------- 豆包桌面壁纸（按 doubao-wallpaper 面板源码复刻） ---------------- */
.wp-toggle { background-color: #a13949; color: #ffffff; border-radius: 24px; padding: 8px 18px; min-height: 36px; box-shadow: 0 3px 14px rgba(72,17,35,0.22); }
.wp-toggle:hover { background-color: #8c2e3c; }
.wp-toggle label { color: #ffffff; font-size: 13px; font-weight: 600; }
.wp-panel-scroll { background-color: transparent; }
.wp-panel-scroll undershoot, .wp-panel-scroll overshoot { background: transparent; box-shadow: none; }
.wp-panel { background-color: #fffcfa; border: 1px solid #eadedb; border-radius: 19px; padding: 18px; box-shadow: 0 12px 52px rgba(50,16,28,0.22); }
.wp-title { font-size: 17px; font-weight: 700; color: #392e32; }
.wp-title label { color: #392e32; font-size: 17px; font-weight: 700; }
.wp-btn { background-color: #f3eeed; border: none; border-radius: 9px; padding: 7px 11px; min-height: 0; color: #392e32; font-size: 13px; }
.wp-btn:hover { background-color: #f5dce0; color: #a13949; }
.wp-btn label { color: inherit; font-size: 12.5px; }
.wp-tab { background-color: #f3eeed; border: none; border-radius: 9px; padding: 7px 11px; min-height: 0; color: #392e32; font-size: 13px; }
.wp-tab:hover, .wp-tab.on { background-color: #f5dce0; color: #a13949; }
.wp-tab label { color: inherit; font-size: 12.5px; }
.wp-combo { background-color: #f3eeed; border-radius: 9px; min-height: 0; padding: 0; }
.wp-combo button { background-color: #f3eeed; border: none; border-radius: 9px; padding: 5px 8px; min-height: 26px; color: #392e32; font-size: 12px; }
.wp-combo button:hover { background-color: #f5dce0; }
.wp-combo button label { color: #392e32; }
.wp-combo arrow { color: #795860; min-width: 12px; min-height: 12px; }
.wp-slider-label { color: #795860; font-size: 12px; }
.wp-output { color: #795860; font-size: 12px; }
.wp-scale trough { background-color: #eadedb; min-height: 4px; border-radius: 2px; border: none; }
.wp-scale highlight { background-color: #a13949; border-radius: 2px; }
.wp-scale slider { min-width: 14px; min-height: 14px; border-radius: 7px; background-color: #a13949; background-image: none; border: none; box-shadow: none; }
.wp-gallery-scroll { background-color: transparent; }
.wp-gallery-scroll undershoot, .wp-gallery-scroll overshoot { background: transparent; box-shadow: none; }
.wp-tile { background-color: #f3eeed; border: none; border-radius: 9px; padding: 4px; min-height: 0; min-width: 0; }
.wp-tile:hover, .wp-tile.on { background-color: #f5dce0; }
.wp-tile:disabled { opacity: 0.82; }
.wp-tile-label { font-size: 12px; color: #5c4a50; }
.wp-tile.on .wp-tile-label { color: #a13949; }
.wp-thumb { background-color: #e7dbd8; border-radius: 6px; }
.wp-thumb-ph { color: #8c6d73; font-size: 12px; }
.wp-tile-label label { color: inherit; }
.wp-check { min-width: 18px; min-height: 18px; }
.wp-check check { min-width: 16px; min-height: 16px; border-radius: 4px; background-color: rgba(255,255,255,0.88); border: 1px solid #d8c7c4; background-image: none; box-shadow: none; -gtk-icon-source: none; }
.wp-check check:checked { background-color: #a13949; border-color: #a13949; -gtk-icon-source: -gtk-icontheme("object-select-symbolic"); color: #ffffff; }
.wp-check check:disabled { opacity: 0.4; }
.wp-help { color: #795860; font-size: 12px; }
.wp-help label { color: #795860; font-size: 12px; }
.wp-note { color: #a13949; font-size: 12px; }
.wp-note label { color: #a13949; font-size: 12px; }

/* 官方账号登录对话框（纯 GTK 原生） */
.login-tab { background-color: #f2f3f5; border-radius: 17px; padding: 7px 13px; min-height: 22px; color: #5b6472; }
.login-tab:hover { background-color: #e9ebef; }
.login-tab.active { background-color: #ffffff; color: #111827; border: 1px solid #dfe3ea; font-weight: 600; }
.login-tab label { color: inherit; font-size: 12.5px; }
.login-entry { background-color: #ffffff; border: 1px solid #dfe3ea; border-radius: 12px; padding: 7px 11px; min-height: 32px; font-size: 13px; color: #111827; }
.login-entry:focus { border-color: #4c8dff; }
.login-primary { background-color: #2f6bff; border-radius: 14px; padding: 8px 18px; min-height: 24px; font-weight: 600; }
.login-primary label { color: #ffffff; font-size: 13px; font-weight: 600; }
.login-primary:hover { background-color: #235de6; }
.login-primary:disabled { background-color: #c9d7f8; }
.login-secondary { background-color: #f2f4f7; border-radius: 12px; padding: 7px 12px; min-height: 28px; }
.login-secondary label { color: #2b3444; font-size: 12.5px; }
.login-secondary:hover { background-color: #e8ebf0; }
.login-secondary:disabled { background-color: #f5f6f8; }
.login-secondary:disabled label { color: #a0a8b5; }
.login-link { background-color: transparent; padding: 5px 10px; }
.login-link label { color: #5b6472; font-size: 12.5px; }
.login-link:hover label { color: #2f6bff; }

/* ---------------- 3.9.1 统一对话框 / 设置 / 官方登录视觉（澎湃4骨架 + Material You 3 风格） ---------------- */
.settings-window, .simple-window { background-color: #f3f5f9; }
.dialog-root { background-color: #f3f5f9; }
.dialog-header { background-color: #f3f5f9; padding: 0 14px 0 22px; min-height: 46px; }
.dialog-head-title { font-size: 14px; font-weight: 700; color: #1f2329; }
.dialog-close { min-width: 32px; min-height: 32px; border-radius: 16px; color: #5b6472; font-size: 17px; }
.dialog-close:hover { background-color: #e4e8ef; color: #111827; }
.settings-panel { background-color: #ffffff; border-radius: 20px; border: 1px solid #e7eaf0; box-shadow: 0 2px 10px rgba(15,23,42,0.04); }
.settings-left { background-color: #f7f8fb; border-right: none; border-radius: 16px; padding: 8px; }
.settings-acc-card { background-color: #eaf2ff; border-radius: 14px; padding: 10px; }
.avatar-lg { min-width: 38px; min-height: 38px; border-radius: 19px; background-color: #2f6fed; color: #ffffff; font-size: 15px; font-weight: 700; }
.set-acc-name { font-size: 13px; font-weight: 700; color: #1f2329; }
.set-acc-id { font-size: 10.5px; color: #6b7688; }
.set-nav-item { min-height: 38px; border-radius: 12px; padding: 0 12px; color: #444b56; font-size: 13px; }
.set-nav-item:hover { background-color: #eceff5; }
.set-nav-item.active { background-color: #e4edff; color: #1668ff; }
.set-nav-ic { min-width: 22px; min-height: 22px; border-radius: 0; background-color: transparent; color: #7a8290; font-size: 14px; font-weight: 400; }
.set-nav-label { color: inherit; font-size: 13px; }
.set-nav-item.active .set-nav-ic { color: #1668ff; }
.set-nav-item.active .set-nav-label { color: #1668ff; font-weight: 600; }
.settings-right { padding: 0; }
.settings-title { font-size: 22px; font-weight: 700; color: #1f2329; margin-bottom: 2px; }
.set-group-title { font-size: 11.5px; font-weight: 600; color: #8b93a1; margin: 16px 0 8px 4px; }
.set-card { background-color: #f8f9fb; border: 1px solid #eef0f4; border-radius: 16px; padding: 2px 16px; }
.set-row { min-height: 54px; padding: 9px 0; border-bottom: 1px solid #eef0f4; }
.set-row:last-child { border-bottom: none; }
.set-ic { min-width: 30px; min-height: 30px; border-radius: 10px; background-color: #e9f1ff; color: #1668ff; font-size: 13px; font-weight: 700; }
.set-title { font-size: 13px; font-weight: 600; color: #1f2329; }
.set-desc { font-size: 11.2px; color: #858e9c; }
.set-val { font-size: 12px; color: #858e9c; }
.acct-hero { background-image: linear-gradient(135deg, #eaf2ff, #f6f9ff); border: 1px solid #dbe7ff; border-radius: 14px; padding: 16px; margin: 4px 0 6px 0; }
.acct-hero-name { font-size: 16px; font-weight: 700; color: #1f2329; }
.acct-hero-sub { font-size: 11.5px; color: #677386; }
.acct-pill { background-color: #dce9ff; color: #1668ff; border-radius: 10px; padding: 3px 9px; font-size: 11px; font-weight: 600; }
.small-btn { border: 1px solid #dfe3ea; border-radius: 10px; padding: 5px 13px; min-height: 30px; background-color: #ffffff; font-size: 12px; color: #374151; }
.small-btn:hover { background-color: #f3f5f8; }
.small-btn.primary { background-color: #1668ff; border-color: #1668ff; border-radius: 17px; padding: 5px 17px; color: #ffffff; font-weight: 600; }
.small-btn.primary:hover { background-color: #0f5be0; }
.set-field entry, .settings-right entry { background-color: #ffffff; border: 1px solid #dfe3ea; border-radius: 10px; padding: 5px 10px; min-height: 30px; font-size: 12px; color: #1f2329; }
.set-field entry:focus, .settings-right entry:focus { border-color: #8ab4ff; box-shadow: 0 0 0 2px rgba(22,104,255,0.10); }
.simple-panel { background-color: #ffffff; border: 1px solid #e7eaf0; border-radius: 18px; padding: 18px 20px 16px 20px; box-shadow: none; }
.simple-title { font-size: 15px; font-weight: 700; color: #1f2329; }
.simple-body { padding: 10px 0 14px 0; }
.simple-input { background-color: #ffffff; border: 1px solid #cfd8e6; border-radius: 11px; padding: 6px 10px; min-height: 34px; font-size: 12.5px; }
.simple-input:focus { border-color: #1668ff; box-shadow: 0 0 0 2px rgba(22,104,255,0.12); }

/* 官方账号登录：统一无边框窗口 + 卡片风格 */
.login-window { background-color: #f3f5f9; }
.login-panel { background-color: #ffffff; border: 1px solid #e7eaf0; border-radius: 20px; padding: 20px 24px 16px 24px; }
.login-title { font-size: 21px; font-weight: 700; color: #1f2329; }
.login-subtitle { font-size: 11.5px; color: #7b8494; }
.login-card { background-color: #f8f9fb; border: 1px solid #eef0f4; border-radius: 16px; padding: 14px; }
.login-tab { background-color: #eef0f4; border-radius: 16px; padding: 7px 14px; min-height: 22px; color: #5b6472; }
.login-tab:hover { background-color: #e5e8ee; }
.login-tab.active { background-color: #ffffff; color: #1668ff; border: 1px solid #d9e5ff; font-weight: 600; }
.login-entry { background-color: #ffffff; border: 1px solid #dfe3ea; border-radius: 12px; padding: 7px 11px; min-height: 34px; font-size: 13px; color: #111827; }
.login-entry:focus { border-color: #1668ff; box-shadow: 0 0 0 2px rgba(22,104,255,0.10); }
.login-primary { background-color: #1668ff; border-radius: 19px; padding: 8px 20px; min-height: 26px; font-weight: 600; }
.login-primary label { color: #ffffff; font-size: 13px; font-weight: 600; }
.login-primary:hover { background-color: #0f5be0; }
.login-primary:disabled { background-color: #c9d7f8; }
.login-secondary { background-color: #ffffff; border: 1px solid #dfe3ea; border-radius: 12px; padding: 7px 12px; min-height: 28px; }
.login-secondary label { color: #2b3444; font-size: 12.5px; }
.login-secondary:hover { background-color: #f2f4f7; }
.login-secondary:disabled { background-color: #f5f6f8; }
.login-secondary:disabled label { color: #a0a8b5; }
.login-link { background-color: transparent; padding: 5px 10px; }
.login-link label { color: #5b6472; font-size: 12.5px; }
.login-link:hover label { color: #1668ff; }
.login-note { font-size: 11px; color: #8b93a1; }
.login-status { font-size: 12px; color: #4b5563; }

/* 深色模式统一覆盖 */
.dark .settings-window, .dark .simple-window, .dark .login-window, .dark .dialog-root, .dark .dialog-header { background-color: #0d1117; }
.dark .dialog-head-title { color: #e5e7eb; }
.dark .dialog-head-title { color: #f2f4f8; }
.dark .dialog-close { color: #b7bfcc; }
.dark .dialog-close:hover { background-color: #232b3a; color: #ffffff; }
.dark .settings-left { background-color: #151a23; }
.dark .settings-acc-card { background-color: #1b2433; }
.dark .set-nav-item { color: #b8c0cf; }
.dark .set-nav-item:hover { background-color: #202838; }
.dark .set-nav-item.active { background-color: #1d3352; }
.dark .set-nav-ic { color: #8d96a8; background-color: transparent; }
.dark .set-nav-item.active .set-nav-ic, .dark .set-nav-item.active .set-nav-label { color: #8ab4ff; }
.dark .set-card { background-color: #151a23; border-color: #252d3c; }
.dark .set-row { border-color: #222a38; }
.dark .set-ic { background-color: #1a2c50; color: #8ab4ff; }
.dark .acct-hero { background-image: linear-gradient(135deg, #17233a, #1a2130); border-color: #2a3d5c; }
.dark .acct-hero-name { color: #e5e7eb; }
.dark .acct-hero-sub { color: #9aa4b6; }
.dark .acct-pill { background-color: #1a2c50; color: #8ab4ff; }
.dark .set-title { color: #e5e7eb; }
.dark .set-desc, .dark .set-val { color: #8d96a8; }
.dark .small-btn { background-color: #1b2130; border-color: #2b3343; color: #e5e7eb; }
.dark .small-btn:hover { background-color: #232b3a; }
.dark .small-btn.primary { background-color: #1668ff; border-color: #1668ff; color: #ffffff; }
.dark .set-field entry, .dark .settings-right entry { background-color: #1b2130; border-color: #2b3343; color: #e5e7eb; }
.dark .simple-panel { background-color: #171c26; border-color: #2b3343; }
.dark .simple-title { color: #e5e7eb; }
.dark .login-panel { background-color: #11151d; border-color: #252d3c; }
.dark .login-title { color: #e5e7eb; }
.dark .login-subtitle, .dark .login-note, .dark .login-status { color: #9aa4b6; }
.dark .login-card { background-color: #151a23; border-color: #252d3c; }
.dark .login-tab { background-color: #202838; color: #b8c0cf; }
.dark .login-tab.active { background-color: #1d3352; color: #8ab4ff; border-color: #2a3d5c; }
.dark .login-entry { background-color: #1b2130; border-color: #2b3343; color: #e5e7eb; }
.dark .login-secondary { background-color: #1b2130; border-color: #2b3343; }
.dark .login-secondary label { color: #d6dce8; }
.dark .login-link label { color: #b8c0cf; }

.dark .login-page label { color: #d6dce8; }
.dark .login-page .login-primary label { color: #ffffff; }
.dark .login-page .login-tab.active label { color: #8ab4ff; }
.dark .login-page .login-secondary label { color: #d6dce8; }
.login-page .login-primary label { color: #ffffff; }

.small-btn label { color: #374151; }
.small-btn.primary label { color: #ffffff; }
.dark .small-btn label { color: #e5e7eb; }
.dark .small-btn.primary label { color: #ffffff; }
.dark .settings-panel { border-color: #252d3c; }

"#;
