//! 暗色控制台样式，色板与尺寸对齐 public/index.html。

pub const CSS: &str = r#"
window, window.background, dialog, .background {
  background-color: #0f1318;
  color: #e6edf3;
  font-family: "Noto Sans CJK SC", "Source Han Sans SC", "WenQuanYi Micro Hei", "Segoe UI", "Microsoft YaHei", sans-serif;
  font-size: 14px;
}
label { color: #e6edf3; }
label.h1 { font-size: 20px; font-weight: 700; }
label.sub { color: #8b98a5; font-size: 12px; }
label.dim { color: #8b98a5; font-size: 12px; }
label.oktxt { color: #3fb950; font-size: 12px; }
label.field-label { color: #8b98a5; font-size: 12px; }
label.last { color: #8b98a5; font-size: 12px; }
label.meta { color: #8b98a5; font-size: 12px; }

button {
  background-image: none;
  background-color: #1d252e;
  color: #e6edf3;
  border: 1px solid #2a333e;
  border-radius: 6px;
  padding: 7px 14px;
  font-size: 13px;
  box-shadow: none;
  text-shadow: none;
  -gtk-icon-shadow: none;
  min-height: 0;
}
button:hover { border-color: #58a6ff; background-color: #222c37; }
button:active { background-color: #26313d; }
button.primary { background-color: #1f6feb; border-color: #1f6feb; }
button.primary:hover { background-color: #388bfd; border-color: #388bfd; }
button:disabled { opacity: 0.5; }
button.small { padding: 5px 10px; }

label.pill {
  padding: 2px 10px;
  border-radius: 99px;
  font-size: 12px;
  border: 1px solid #2a333e;
  color: #8b98a5;
}
label.pill.on { color: #3fb950; border-color: #3fb950; }
label.pill.run { color: #d29922; border-color: #d29922; }

box.card {
  background-color: #171d24;
  border: 1px solid #2a333e;
  border-radius: 10px;
  padding: 14px 16px;
}
box.card.off { opacity: 0.55; }
label.name { font-size: 16px; font-weight: 700; }

label.badge {
  padding: 1px 8px;
  border-radius: 99px;
  font-size: 11px;
  border: 1px solid #2a333e;
  color: #8b98a5;
}
label.badge.ok { color: #3fb950; border-color: #3fb950; }
label.badge.warn { color: #d29922; border-color: #d29922; }

switch {
  background-color: #2a333e;
  background-image: none;
  border: none;
  border-radius: 99px;
  box-shadow: none;
  min-width: 40px;
  min-height: 22px;
}
switch:checked { background-color: #3fb950; }
switch slider {
  background-color: #ffffff;
  background-image: none;
  border: none;
  border-radius: 99px;
  box-shadow: none;
  min-width: 16px;
  min-height: 16px;
  margin: 3px;
}
checkbutton { color: #e6edf3; padding: 0; min-height: 0; }
checkbutton label { color: #e6edf3; font-size: 13px; }
checkbutton check {
  background-color: #0f1318;
  background-image: none;
  border: 1px solid #2a333e;
  border-radius: 4px;
  min-width: 15px;
  min-height: 15px;
  margin: 0 6px 0 0;
  padding: 0;
  box-shadow: none;
  -gtk-icon-source: none;
}
checkbutton check:hover { border-color: #58a6ff; }
checkbutton check:checked {
  background-color: #1f6feb;
  border-color: #1f6feb;
  -gtk-icon-source: -gtk-icontheme("object-select-symbolic");
  color: #ffffff;
}
checkbutton check:checked:hover { background-color: #388bfd; border-color: #388bfd; }

box.edit {
  border-top: 1px dashed #2a333e;
  padding-top: 12px;
  margin-top: 12px;
}

box.logbox {
  background-color: #171d24;
  border: 1px solid #2a333e;
  border-radius: 10px;
}
box.loghd { border-bottom: 1px solid #2a333e; padding: 10px 14px; }
box.runout-wrap { border-top: 1px solid #2a333e; }

scrolledwindow, viewport { background-color: transparent; border: none; }
scrolledwindow.plain { background-color: transparent; }
textview, textview text {
  background-color: transparent;
  color: #8b98a5;
  font-family: "DejaVu Sans Mono", "Noto Sans Mono CJK SC", "Consolas", monospace;
  font-size: 12px;
}
textview.runout text { color: #58a6ff; }
textview.editor text {
  background-color: #0f1318;
  color: #e6edf3;
  border: 1px solid #2a333e;
  border-radius: 6px;
  font-family: "DejaVu Sans Mono", "Noto Sans Mono CJK SC", "Consolas", monospace;
  font-size: 13px;
}
textview.editor text:focus { border-color: #58a6ff; }

entry {
  background-color: #0f1318;
  background-image: none;
  color: #e6edf3;
  border: 1px solid #2a333e;
  border-radius: 6px;
  padding: 6px 8px;
  font-size: 13px;
  box-shadow: none;
  min-height: 0;
}
entry:focus { border-color: #58a6ff; }

label.toast {
  background-color: #1d252e;
  border: 1px solid #2a333e;
  border-radius: 8px;
  padding: 9px 18px;
  color: #e6edf3;
  font-size: 13px;
}
"#;
