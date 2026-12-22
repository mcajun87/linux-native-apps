//! 通用控件、中文格式化与 Markdown 渲染。
use crate::theme::{self, Palette};
use chrono::{DateTime, Local};
use eframe::egui::{self, Color32, Frame, Margin, Response, RichText, Rounding, Sense, Stroke, Ui};
use pulldown_cmark::{Event as MdEv, HeadingLevel, Options, Parser, Tag, TagEnd};

pub fn fmt_ago(iso: &str) -> String {
    let t = match DateTime::parse_from_rfc3339(iso) {
        Ok(t) => t.with_timezone(&Local),
        Err(_) => return String::new(),
    };
    let now = Local::now();
    let df = (now - t).num_seconds();
    if df < 0 {
        return fmt_full(iso);
    }
    if df < 60 {
        "刚刚".into()
    } else if df < 3600 {
        format!("{} 分钟前", df / 60)
    } else if df < 86400 {
        format!("{} 小时前", df / 3600)
    } else if df < 86400 * 30 {
        format!("{} 天前", df / 86400)
    } else {
        t.format("%Y年%-m月%-d日").to_string()
    }
}

pub fn fmt_full(iso: &str) -> String {
    match DateTime::parse_from_rfc3339(iso) {
        Ok(t) => t.with_timezone(&Local).format("%Y-%m-%d %H:%M").to_string(),
        Err(_) => iso.to_string(),
    }
}

pub fn fmt_iso_day(iso: &str) -> String {
    match DateTime::parse_from_rfc3339(iso) {
        Ok(t) => t.with_timezone(&Local).format("%Y-%m-%d").to_string(),
        Err(_) => iso.to_string(),
    }
}

pub fn fmt_bytes(n: u64) -> String {
    if n < 1024 {
        format!("{} B", n)
    } else if n < 1024 * 1024 {
        format!("{:.1} KB", n as f64 / 1024.0)
    } else if n < 1024 * 1024 * 1024 {
        format!("{:.1} MB", n as f64 / 1024.0 / 1024.0)
    } else {
        format!("{:.2} GB", n as f64 / 1024.0 / 1024.0 / 1024.0)
    }
}

pub fn knum(n: i64) -> String {
    if n >= 10_000 {
        format!("{:.1}万", n as f64 / 10_000.0)
    } else if n >= 1000 {
        format!("{:.1}k", n as f64 / 1000.0)
    } else {
        format!("{}", n)
    }
}

pub fn fmt_num(n: i64) -> String {
    if n >= 100_000_000 {
        format!("{:.1}亿", n as f64 / 100_000_000.0)
    } else if n >= 10_000 {
        format!("{:.1}万", n as f64 / 10_000.0)
    } else {
        format!("{}", n)
    }
}

pub fn lang_zh(l: &str) -> &'static str {
    match l {
        "JavaScript" => "脚本语言",
        "TypeScript" => "强类型脚本",
        "Python" => "Python 语言",
        "HTML" => "网页结构",
        "CSS" => "网页样式",
        "Java" => "Java 语言",
        "Go" => "Go 语言",
        "Rust" => "Rust 语言",
        "C" => "C 语言",
        "C++" => "C++ 语言",
        "C#" => "C# 语言",
        "Shell" => "命令行脚本",
        "Dockerfile" => "容器构建",
        "Makefile" => "构建脚本",
        "Markdown" => "文档",
        "Ruby" => "Ruby 语言",
        "PHP" => "PHP 语言",
        "Swift" => "Swift 语言",
        "Kotlin" => "Kotlin 语言",
        "Vue" => "Vue 界面",
        "SCSS" => "样式预处理",
        _ => "",
    }
}

pub fn lang_name(l: &str) -> String {
    if l.is_empty() {
        return String::new();
    }
    let zh = lang_zh(l);
    if zh.is_empty() {
        format!("{} 语言", l)
    } else {
        format!("{}（{}）", l, zh)
    }
}

pub fn file_icon(name: &str, is_dir: bool) -> &'static str {
    if is_dir {
        return "▸";
    }
    let ext = name.rsplit('.').next().unwrap_or("").to_lowercase();
    match ext.as_str() {
        "rs" => "⚙",
        "md" | "markdown" | "txt" => "¶",
        "json" | "yml" | "yaml" | "toml" | "xml" => "≡",
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "svg" | "ico" => "▣",
        "zip" | "gz" | "tar" | "7z" => "▤",
        "sh" | "bat" | "ps1" => "›",
        "html" | "css" | "js" | "ts" | "vue" => "◇",
        "kt" | "java" | "py" | "c" | "cpp" | "h" | "go" => "◆",
        _ => "·",
    }
}

pub fn is_image_path(name: &str) -> bool {
    let ext = name.rsplit('.').next().unwrap_or("").to_lowercase();
    matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "ico")
}

pub fn is_binary_ext(name: &str) -> bool {
    let ext = name.rsplit('.').next().unwrap_or("").to_lowercase();
    matches!(
        ext.as_str(),
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "ico" | "pdf" | "zip" | "gz" | "tar" | "7z" | "apk" | "exe" | "dll" | "so" | "jar" | "mp3" | "mp4" | "wav" | "ogg" | "ttf" | "otf" | "woff" | "woff2" | "deb" | "bin"
    )
}

pub fn card(ui: &mut Ui, pal: &Palette, add: impl FnOnce(&mut Ui)) -> egui::InnerResponse<()> {
    Frame::none()
        .fill(pal.bg)
        .stroke(Stroke::new(1.0, pal.border_soft))
        .rounding(Rounding::same(22.0))
        .inner_margin(Margin::symmetric(16.0, 14.0))
        .show(ui, add)
}

pub fn panel(ui: &mut Ui, pal: &Palette, add: impl FnOnce(&mut Ui)) -> egui::InnerResponse<()> {
    Frame::none()
        .fill(pal.canvas)
        .stroke(Stroke::new(1.0, pal.border))
        .rounding(Rounding::same(22.0))
        .inner_margin(Margin::symmetric(16.0, 14.0))
        .show(ui, add)
}

/// 可点击的分组行（圆角、悬停色，右侧 › 由调用方放置）
pub fn click_row(ui: &mut Ui, pal: &Palette, id: impl std::hash::Hash, add: impl FnOnce(&mut Ui)) -> Response {
    let pid = ui.make_persistent_id(id);
    let bg = ui.painter().add(egui::Shape::Noop);
    let ir = Frame::none()
        .fill(Color32::TRANSPARENT)
        .rounding(Rounding::same(20.0))
        .inner_margin(Margin::symmetric(14.0, 12.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui);
        });
    let rect = ir.response.rect;
    let inter = ui.interact(rect, pid, Sense::click());
    let (fill, stroke) = if inter.hovered() { (pal.card2, pal.accent) } else { (pal.bg, pal.border_soft) };
    ui.painter().set(bg, egui::Shape::rect_filled(rect, Rounding::same(20.0), fill));
    ui.painter().rect_stroke(rect, Rounding::same(20.0), Stroke::new(1.0, stroke));
    inter
}

pub fn btn(ui: &mut Ui, pal: &Palette, label: &str, primary: bool) -> Response {
    let (fill, stroke, fg) = if primary {
        (pal.accent, Stroke::new(1.0, pal.accent), Color32::WHITE)
    } else {
        (pal.bg, Stroke::new(1.0, pal.border), pal.fg)
    };
    let b = egui::Button::new(theme::txt(label, 13.5, fg, primary))
        .fill(fill)
        .stroke(stroke)
        .rounding(Rounding::same(18.0))
        .min_size(egui::vec2(0.0, 34.0));
    ui.add(b)
}

pub fn btn_sm(ui: &mut Ui, pal: &Palette, label: &str, primary: bool) -> Response {
    let (fill, stroke, fg) = if primary {
        (pal.accent, Stroke::new(1.0, pal.accent), Color32::WHITE)
    } else {
        (pal.bg, Stroke::new(1.0, pal.border), pal.fg)
    };
    let b = egui::Button::new(theme::txt(label, 12.5, fg, primary))
        .fill(fill)
        .stroke(stroke)
        .rounding(Rounding::same(16.0))
        .min_size(egui::vec2(0.0, 28.0));
    ui.add(b)
}

pub fn pill(ui: &mut Ui, text: &str, fg: Color32, bg: Color32) -> Response {
    Frame::none()
        .fill(bg)
        .rounding(Rounding::same(20.0))
        .inner_margin(Margin::symmetric(8.0, 2.0))
        .show(ui, |ui| {
            ui.label(theme::txt(text, 11.5, fg, true));
        })
        .response
}

pub fn badge(ui: &mut Ui, pal: &Palette, text: &str) -> Response {
    pill(ui, text, pal.fg_muted, pal.card2)
}

pub fn section_title(ui: &mut Ui, pal: &Palette, text: &str) {
    ui.add_space(10.0);
    ui.label(theme::txt(text, 12.5, pal.fg_muted, true));
    ui.add_space(2.0);
}

pub fn hline(ui: &mut Ui, pal: &Palette) {
    let w = ui.available_width();
    let (r, _) = ui.allocate_exact_size(egui::vec2(w, 1.0), Sense::hover());
    ui.painter().rect_filled(r, Rounding::ZERO, pal.border_soft);
}

pub fn error_box(ui: &mut Ui, pal: &Palette, msg: &str, retry_label: Option<&str>) -> bool {
    let mut clicked = false;
    Frame::none()
        .fill(pal.red_soft)
        .stroke(Stroke::new(1.0, pal.red.gamma_multiply(0.4)))
        .rounding(Rounding::same(18.0))
        .inner_margin(Margin::symmetric(12.0, 10.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(theme::txt(msg, 13.0, pal.red, false));
            if let Some(l) = retry_label {
                ui.add_space(4.0);
                if btn_sm(ui, pal, l, false).clicked() {
                    clicked = true;
                }
            }
        });
    clicked
}

pub fn empty_state(ui: &mut Ui, pal: &Palette, big: &str, sub: &str) {
    ui.add_space(26.0);
    ui.vertical_centered(|ui| {
        ui.label(theme::txt(big, 15.5, pal.fg, true));
        if !sub.is_empty() {
            ui.add_space(4.0);
            ui.label(theme::txt(sub, 13.0, pal.fg_muted, false));
        }
    });
    ui.add_space(26.0);
}

pub fn loading(ui: &mut Ui, pal: &Palette, what: &str) {
    ui.add_space(18.0);
    ui.horizontal(|ui| {
        ui.spinner();
        ui.label(theme::txt(format!("正在加载{}…", what), 13.0, pal.fg_muted, false));
    });
}

pub fn text_input(ui: &mut Ui, pal: &Palette, id: &str, value: &mut String, hint: &str, width: f32) -> Response {
    let te = egui::TextEdit::singleline(value)
        .hint_text(theme::txt(hint, 13.0, pal.fg_muted, false))
        .desired_width(width)
        .font(egui::FontId::proportional(13.5))
        .text_color(pal.fg)
        .margin(Margin::symmetric(10.0, 8.0));
    ui.push_id(id, |ui| {
        Frame::none().fill(pal.card2).stroke(Stroke::new(1.0, pal.border_soft)).rounding(Rounding::same(16.0)).show(ui, |ui| ui.add(te)).inner
    })
    .inner
}

pub fn multi_input(ui: &mut Ui, pal: &Palette, id: &str, value: &mut String, hint: &str, rows: usize) -> Response {
    let te = egui::TextEdit::multiline(value)
        .hint_text(theme::txt(hint, 13.0, pal.fg_muted, false))
        .desired_width(f32::INFINITY)
        .desired_rows(rows)
        .font(egui::FontId::proportional(13.5))
        .text_color(pal.fg)
        .margin(Margin::symmetric(10.0, 8.0));
    ui.push_id(id, |ui| {
        Frame::none().fill(pal.card2).stroke(Stroke::new(1.0, pal.border_soft)).rounding(Rounding::same(16.0)).show(ui, |ui| ui.add(te)).inner
    })
    .inner
}

pub fn avatar(ui: &mut Ui, pal: &Palette, login: &str, size: f32) {
    let (r, _) = ui.allocate_exact_size(egui::vec2(size, size), Sense::hover());
    ui.painter().circle_filled(r.center(), size * 0.5, pal.accent_soft);
    ui.painter().circle_stroke(r.center(), size * 0.5, Stroke::new(1.0, pal.border));
    let ch = login.chars().next().unwrap_or('?').to_uppercase().to_string();
    ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, ch, egui::FontId::new(size * 0.46, theme::bold_family()), pal.accent);
}

// ---------------- Markdown ----------------
#[derive(Debug)]
enum MdBlock {
    Heading(u8, String),
    Para(String),
    Code(String),
    Item(String),
    Quote(String),
    Rule,
    Table(Vec<Vec<String>>),
}

/// 把 README 里的原始 HTML 片段转成可读纯文本：去标签、解码常见实体、保留换行。
fn html_to_text(raw: &str) -> String {
    let mut out = String::new();
    let mut chars = raw.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '<' {
            let mut tag = String::new();
            for t in chars.by_ref() {
                if t == '>' {
                    break;
                }
                tag.push(t);
            }
            let low = tag.trim().to_ascii_lowercase();
            let name: String = low.chars().take_while(|ch| ch.is_ascii_alphanumeric() || *ch == '/').collect();
            if name == "br" || name == "br/" || name == "br /" || name == "/p" || name == "/div" || name == "/li" || name == "/tr" || name == "/h1" || name == "/h2" || name == "/h3" {
                out.push('\n');
            }
        } else {
            out.push(c);
        }
    }
    let decoded = out
        .replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .replace("&middot;", "·");
    let mut lines: Vec<String> = Vec::new();
    for line in decoded.lines() {
        let collapsed: String = line.split_whitespace().collect::<Vec<_>>().join(" ");
        if !collapsed.is_empty() {
            lines.push(collapsed);
        }
    }
    lines.join("\n")
}

fn parse_md(src: &str) -> Vec<MdBlock> {
    let mut blocks = Vec::new();
    let mut buf = String::new();
    let mut code = String::new();
    let mut html_buf = String::new();
    let mut in_html = false;
    let mut in_code = false;
    let mut heading = 0u8;
    let mut in_item = false;
    let mut in_quote = false;
    let mut in_table = false;
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut cell = String::new();
    let flush = |buf: &mut String, blocks: &mut Vec<MdBlock>, heading: u8, in_item: bool, in_quote: bool| {
        let t = buf.trim().to_string();
        if !t.is_empty() {
            if heading > 0 {
                blocks.push(MdBlock::Heading(heading, t));
            } else if in_item {
                blocks.push(MdBlock::Item(t));
            } else if in_quote {
                blocks.push(MdBlock::Quote(t));
            } else {
                blocks.push(MdBlock::Para(t));
            }
        }
        buf.clear();
    };
    let mut opts = Options::empty();
    opts.insert(Options::ENABLE_TABLES);
    for ev in Parser::new_ext(src, opts) {
        match ev {
            MdEv::Start(Tag::Table(_)) => {
                in_table = true;
                rows.clear();
                row.clear();
                cell.clear();
            }
            MdEv::End(TagEnd::Table) => {
                in_table = false;
                if !rows.is_empty() {
                    blocks.push(MdBlock::Table(std::mem::take(&mut rows)));
                }
            }
            MdEv::Start(Tag::TableHead) | MdEv::Start(Tag::TableRow) => {
                row.clear();
            }
            MdEv::End(TagEnd::TableHead) | MdEv::End(TagEnd::TableRow) => {
                if !row.is_empty() {
                    rows.push(std::mem::take(&mut row));
                }
            }
            MdEv::Start(Tag::TableCell) => {
                cell.clear();
            }
            MdEv::End(TagEnd::TableCell) => {
                row.push(cell.trim().to_string());
                cell.clear();
            }
            MdEv::Text(t) | MdEv::Code(t) | MdEv::Html(t) if in_table => {
                cell.push_str(&t);
            }
            MdEv::Start(Tag::HtmlBlock) => {
                in_html = true;
                html_buf.clear();
            }
            MdEv::End(TagEnd::HtmlBlock) => {
                in_html = false;
                let txt = html_to_text(&html_buf);
                if !txt.is_empty() {
                    blocks.push(MdBlock::Para(txt));
                }
                html_buf.clear();
            }
            MdEv::Start(Tag::CodeBlock(_)) => {
                in_code = true;
                code.clear();
            }
            MdEv::End(TagEnd::CodeBlock) => {
                in_code = false;
                blocks.push(MdBlock::Code(code.trim_end().to_string()));
            }
            MdEv::Start(Tag::Heading { level, .. }) => {
                heading = match level {
                    HeadingLevel::H1 => 1,
                    HeadingLevel::H2 => 2,
                    _ => 3,
                };
            }
            MdEv::End(TagEnd::Heading(_)) => {
                flush(&mut buf, &mut blocks, heading, false, false);
                heading = 0;
            }
            MdEv::Start(Tag::Item) => {
                in_item = true;
            }
            MdEv::End(TagEnd::Item) => {
                flush(&mut buf, &mut blocks, heading, true, false);
                in_item = false;
            }
            MdEv::Start(Tag::BlockQuote(_)) => in_quote = true,
            MdEv::End(TagEnd::BlockQuote(_)) => {
                flush(&mut buf, &mut blocks, 0, false, true);
                in_quote = false;
            }
            MdEv::Start(Tag::Paragraph) => {}
            MdEv::End(TagEnd::Paragraph) => {
                flush(&mut buf, &mut blocks, heading, in_item, in_quote);
            }
            MdEv::Rule => blocks.push(MdBlock::Rule),
            MdEv::Text(t) => {
                if in_code {
                    code.push_str(&t);
                } else {
                    buf.push_str(&t);
                }
            }
            MdEv::Html(t) => {
                if in_code {
                    code.push_str(&t);
                } else if in_html {
                    html_buf.push_str(&t);
                } else if t.trim_start().to_ascii_lowercase().starts_with("<br") {
                    buf.push('\n');
                }
                // 其他内联 HTML 标签（如 <img>、<span>）直接忽略，避免把原始标签显示给用户
            }
            MdEv::Code(t) => {
                if in_code {
                    code.push_str(&t);
                } else {
                    buf.push('`');
                    buf.push_str(&t);
                    buf.push('`');
                }
            }
            MdEv::SoftBreak => buf.push(' '),
            MdEv::HardBreak => buf.push('\n'),
            MdEv::Start(Tag::Link { dest_url, .. }) => {
                let _ = dest_url;
            }
            _ => {}
        }
    }
    if !buf.trim().is_empty() {
        flush(&mut buf, &mut blocks, heading, in_item, in_quote);
    }
    blocks
}

pub fn markdown(ui: &mut Ui, pal: &Palette, src: &str) {
    for b in parse_md(src) {
        match b {
            MdBlock::Heading(lv, t) => {
                ui.add_space(6.0);
                let size = match lv { 1 => 21.0, 2 => 18.0, _ => 15.5 };
                ui.label(theme::txt(t, size, pal.fg, true));
                hline(ui, pal);
            }
            MdBlock::Para(t) => {
                ui.add_space(3.0);
                ui.add(egui::Label::new(theme::txt(t, 14.0, pal.fg, false)).wrap());
                ui.add_space(3.0);
            }
            MdBlock::Item(t) => {
                ui.horizontal_wrapped(|ui| {
                    ui.label(theme::txt("•", 14.0, pal.fg_muted, true));
                    ui.add(egui::Label::new(theme::txt(t, 14.0, pal.fg, false)).wrap());
                });
            }
            MdBlock::Quote(t) => {
                Frame::none().fill(pal.canvas).inner_margin(Margin::symmetric(10.0, 6.0)).show(ui, |ui| {
                    ui.label(theme::txt(t, 13.5, pal.fg_muted, false));
                });
            }
            MdBlock::Rule => {
                ui.add_space(4.0);
                hline(ui, pal);
                ui.add_space(4.0);
            }
            MdBlock::Code(t) => {
                code_block(ui, pal, &t, "");
            }
            MdBlock::Table(rows) => {
                let ncols = rows.iter().map(|r| r.len()).max().unwrap_or(1).max(1);
                let mut colw = vec![48.0f32; ncols];
                for r in &rows {
                    for (ci, c) in r.iter().enumerate() {
                        if ci < ncols {
                            let chars = c.chars().count() as f32;
                            colw[ci] = colw[ci].max((chars * 12.2 + 16.0).clamp(56.0, 340.0));
                        }
                    }
                }
                Frame::none().fill(pal.canvas).stroke(Stroke::new(1.0, pal.border_soft)).rounding(Rounding::same(8.0)).inner_margin(Margin::symmetric(8.0, 6.0)).show(ui, |ui| {
                    egui::ScrollArea::horizontal().id_salt(("mdtable", rows.len(), rows.first().map(|r| r.join("|")).unwrap_or_default())).show(ui, |ui| {
                        egui::Grid::new(("mdgrid", rows.len(), rows.first().map(|r| r.join("|")).unwrap_or_default()))
                            .striped(true)
                            .spacing([12.0, 6.0])
                            .show(ui, |ui| {
                                for (ri, r) in rows.iter().enumerate() {
                                    for ci in 0..ncols {
                                        let txt = r.get(ci).cloned().unwrap_or_default();
                                        let w = colw[ci];
                                        ui.allocate_ui_with_layout(egui::vec2(w, 16.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                                            ui.set_max_width(w);
                                            if ri == 0 {
                                                ui.add(egui::Label::new(theme::txt(txt, 12.8, pal.fg, true)).wrap());
                                            } else {
                                                ui.add(egui::Label::new(theme::txt(txt, 12.5, pal.fg, false)).wrap());
                                            }
                                        });
                                    }
                                    ui.end_row();
                                }
                            });
                    });
                });
                ui.add_space(4.0);
            }
        }
    }
}

const KEYWORDS: &[&str] = &[
    "fn", "let", "mut", "pub", "use", "impl", "struct", "enum", "trait", "match", "if", "else", "for", "while", "loop", "return", "self", "Self", "const", "static",
    "def", "class", "import", "from", "as", "try", "except", "finally", "with", "lambda", "pass", "raise", "yield", "None", "True", "False", "and", "or", "not", "in", "is",
    "function", "var", "async", "await", "export", "default", "new", "this", "typeof", "instanceof", "throw", "catch", "switch", "case", "break", "continue", "null", "undefined", "true", "false", "package", "func", "type", "interface", "map", "chan", "go", "defer", "range", "val", "fun", "object", "when", "override", "private", "public", "protected", "final", "void", "int", "long", "float", "double", "boolean", "char", "byte", "string",
    "if", "then", "fi", "do", "done", "echo", "export", "local",
];

fn highlight_line(line: &str, pal: &Palette) -> Vec<(String, Color32)> {
    let mut out: Vec<(String, Color32)> = Vec::new();
    let chars: Vec<char> = line.chars().collect();
    let n = chars.len();
    let mut i = 0;
    let mut cur = String::new();
    let mut cur_color = pal.fg;
    let push = |out: &mut Vec<(String, Color32)>, cur: &mut String, color: Color32| {
        if !cur.is_empty() {
            out.push((std::mem::take(cur), color));
        }
    };
    while i < n {
        let c = chars[i];
        // 注释
        if (c == '/' && i + 1 < n && chars[i + 1] == '/') || (c == '#' && cur.trim().is_empty()) {
            if !cur.is_empty() {
                push(&mut out, &mut cur, cur_color);
            }
            out.push((chars[i..].iter().collect(), pal.fg_muted));
            return out;
        }
        if c == '"' || c == '\'' || c == '`' {
            if !cur.is_empty() {
                push(&mut out, &mut cur, cur_color);
            }
            let quote = c;
            let mut s = String::new();
            s.push(c);
            i += 1;
            while i < n {
                s.push(chars[i]);
                if chars[i] == '\\' && i + 1 < n {
                    i += 1;
                    s.push(chars[i]);
                } else if chars[i] == quote {
                    i += 1;
                    break;
                }
                i += 1;
            }
            out.push((s, pal.green));
            continue;
        }
        if c.is_ascii_digit() && (cur.is_empty() || !chars[i - 1].is_alphanumeric() && chars[i - 1] != '_') {
            if !cur.is_empty() {
                push(&mut out, &mut cur, cur_color);
            }
            let mut s = String::new();
            while i < n && (chars[i].is_ascii_alphanumeric() || chars[i] == '.' || chars[i] == '_' || chars[i] == 'x') {
                s.push(chars[i]);
                i += 1;
            }
            out.push((s, pal.accent));
            continue;
        }
        if c.is_alphabetic() || c == '_' {
            let mut s = String::new();
            while i < n && (chars[i].is_alphanumeric() || chars[i] == '_') {
                s.push(chars[i]);
                i += 1;
            }
            let color = if KEYWORDS.contains(&s.as_str()) { pal.red } else { pal.fg };
            if color != cur_color {
                push(&mut out, &mut cur, cur_color);
                cur_color = color;
            }
            cur.push_str(&s);
            continue;
        }
        cur.push(c);
        i += 1;
    }
    push(&mut out, &mut cur, cur_color);
    out
}

pub fn code_block(ui: &mut Ui, pal: &Palette, code: &str, lang: &str) {
    code_block_mode(ui, pal, code, lang, true);
}

pub fn code_block_mode(ui: &mut Ui, pal: &Palette, code: &str, lang: &str, hl: bool) {
    let mono_font = |s: String, color: Color32| RichText::new(s).font(egui::FontId::new(12.8, egui::FontFamily::Monospace)).color(color);
    let frame = Frame::none().fill(pal.canvas).stroke(Stroke::new(1.0, pal.border_soft)).rounding(Rounding::same(8.0)).inner_margin(Margin::symmetric(12.0, 10.0));
    frame.show(ui, |ui| {
        ui.set_width(ui.available_width());
        egui::ScrollArea::horizontal().id_salt(("codeblock", code.len(), lang)).show(ui, |ui| {
            for line in code.lines() {
                if lang == "diff" {
                    let color = if line.starts_with('+') { pal.green } else if line.starts_with('-') { pal.red } else if line.starts_with("@@") { pal.accent } else { pal.fg };
                    ui.label(mono_font(line.to_string(), color));
                } else if !hl {
                    ui.label(mono_font(if line.is_empty() { " ".into() } else { line.to_string() }, pal.fg));
                } else {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        if line.is_empty() {
                            ui.label(mono_font(" ".into(), pal.fg));
                        } else {
                            for (seg, color) in highlight_line(line, pal) {
                                ui.label(mono_font(seg, color));
                            }
                        }
                    });
                }
            }
        });
    });
}
