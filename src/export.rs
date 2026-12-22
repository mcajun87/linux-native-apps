//! TXT 任务信息导出：语义对齐上游 selection_bar.rs（三列 TSV、转义、剪贴板公式前缀）。
use crate::model::DownloadTask;

pub fn push_task_info_cell(text: &mut String, value: &str, clipboard: bool) {
    if clipboard && value.trim_start().starts_with(['=', '+', '-', '@', '"']) { text.push('\''); }
    for ch in value.chars() {
        match ch { '\\' => text.push_str("\\\\"), '\t' => text.push_str("\\t"), '\n' => text.push_str("\\n"), '\r' => text.push_str("\\r"), _ => text.push(ch) }
    }
}

pub fn task_info_header() -> String {
    let mut text = String::new();
    for (i, key) in ["名称", "链接", "大小（字节）"].into_iter().enumerate() {
        if i > 0 { text.push('\t'); }
        push_task_info_cell(&mut text, key, false);
    }
    text
}

fn push_row(text: &mut String, name: &str, url: &str, size: Option<u64>, clipboard: bool) {
    text.push('\n');
    push_task_info_cell(text, name, clipboard);
    text.push('\t');
    push_task_info_cell(text, url, clipboard);
    text.push('\t');
    if let Some(size) = size { text.push_str(&size.to_string()); }
}

pub fn task_info_text(tasks: &[&DownloadTask], clipboard: bool) -> String {
    let mut text = task_info_header();
    for t in tasks {
        let url = t.copyable_share_url();
        push_row(&mut text, &t.name, &url, (t.size_bytes > 0).then_some(t.size_bytes), clipboard);
    }
    text
}

pub fn batch_link_info_text(entries: &[LinkEntry], clipboard: bool) -> String {
    let mut text = task_info_header();
    for e in entries {
        push_row(&mut text, &e.name, &e.url, e.size, clipboard);
    }
    text
}

pub fn decode_tsv_cell(value: &str) -> String {
    let mut out = String::new();
    let mut chars = value.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            match chars.next() { Some('\\') => out.push('\\'), Some('t') => out.push('\t'), Some('r') => out.push('\r'), Some('n') => out.push('\n'), Some(other) => { out.push('\\'); out.push(other); }, None => out.push('\\') }
        } else { out.push(ch); }
    }
    out
}

#[derive(Clone, Debug, Default)]
pub struct LinkEntry { pub url: String, pub name: String, pub size: Option<u64>, pub checksum: String, pub file_name_prefilled: bool }

pub fn percent_decode(s: &str) -> String {
    percent_encoding::percent_decode_str(s).decode_utf8().map(|c| c.into_owned()).unwrap_or_else(|_| s.to_string())
}

/// 链接显示名：HTTP/FTP 取路径末段；magnet 取 dn；eD2K 取 |name|。
pub fn link_name(url: &str) -> String {
    let u = url.trim();
    if u.to_lowercase().starts_with("magnet:") {
        if let Some(q) = u.split('?').nth(1) {
            for part in q.split('&') {
                if let Some(v) = part.strip_prefix("dn=") { return percent_decode(&v.replace('+', " ")); }
            }
        }
        return String::new();
    }
    if u.to_lowercase().starts_with("ed2k://") {
        if let Some(after) = u.strip_prefix("ed2k://|file|") {
            let mut fields = after.split('|');
            let name = fields.next().unwrap_or("");
            let size = fields.next().and_then(|s| s.parse::<u64>().ok());
            let _ = size;
            return percent_decode(name);
        }
        return String::new();
    }
    if let Some(rest) = u.split_once("://").map(|(_, r)| r) {
        let path_part = rest.split(['?', '#']).next().unwrap_or(rest);
        let after_host = path_part.find('/').map(|i| &path_part[i + 1..]).unwrap_or("");
        let last = after_host.rsplit('/').find(|s| !s.is_empty()).unwrap_or("");
        return percent_decode(last);
    }
    String::new()
}

pub fn ed2k_size(url: &str) -> Option<u64> {
    let after = url.strip_prefix("ed2k://|file|")?;
    let mut fields = after.split('|');
    let _name = fields.next()?;
    fields.next()?.parse::<u64>().ok()
}

/// 解析手动输入的链接文本。支持每行一个链接，续行缩进写 `out=名称` / `checksum=值`；
/// 以 aria2c 开头的命令按 shell 词法提取 URL 与 -o/--out；重复链接合并。
pub fn parse_entries(text: &str) -> Vec<LinkEntry> {
    let mut entries: Vec<LinkEntry> = Vec::new();
    let cleaned = text.replace('\u{feff}', "").replace("\r\n", "\n").replace('\r', "\n");
    // 合并 aria2c 续行
    let raw_lines: Vec<&str> = cleaned.lines().collect();
    let mut lines: Vec<String> = Vec::new();
    let mut i = 0;
    while i < raw_lines.len() {
        let mut line = raw_lines[i].to_string();
        let trimmed = line.trim_start();
        if trimmed.to_lowercase().starts_with("aria2c") {
            while line.ends_with('\\') && i + 1 < raw_lines.len() {
                line.pop();
                i += 1;
                line.push(' ');
                line.push_str(raw_lines[i].trim_start());
            }
        }
        lines.push(line);
        i += 1;
    }
    for line in lines {
        let trimmed = line.trim();
        if trimmed.is_empty() { continue; }
        let is_link = |s: &str| { let l = s.to_lowercase(); l.starts_with("http://") || l.starts_with("https://") || l.starts_with("ftp://") || l.starts_with("magnet:") || l.starts_with("ed2k://") };
        if line.starts_with(' ') || line.starts_with('\t') {
            if let Some(last) = entries.last_mut() {
                if let Some(v) = trimmed.strip_prefix("out=") { last.name = v.trim().to_string(); last.file_name_prefilled = false; }
                else if let Some(v) = trimmed.strip_prefix("checksum=") { last.checksum = v.trim().to_string(); }
            }
            continue;
        }
        if trimmed.to_lowercase().starts_with("aria2c") {
            if let Some(entry) = parse_aria2_line(trimmed) { push_entry(&mut entries, entry); }
            continue;
        }
        if is_link(trimmed) {
            let l = trimmed.to_lowercase();
            let nm = if l.starts_with("magnet:") || l.starts_with("ed2k://") { link_name(trimmed) } else { String::new() };
            push_entry(&mut entries, LinkEntry { url: trimmed.to_string(), name: nm, size: None, checksum: String::new(), file_name_prefilled: false });
        }
    }
    entries
}

fn push_entry(entries: &mut Vec<LinkEntry>, mut e: LinkEntry) {
    if e.url.to_lowercase().starts_with("ed2k://") { e.size = e.size.or_else(|| ed2k_size(&e.url)); }
    if entries.iter().any(|x| x.url == e.url) { return; }
    entries.push(e);
}

fn parse_aria2_line(line: &str) -> Option<LinkEntry> {
    let tokens = shell_split(line);
    let mut url = String::new(); let mut out = String::new(); let mut checksum = String::new();
    let mut i = 1;
    while i < tokens.len() {
        let t = &tokens[i];
        let l = t.to_lowercase();
        if l.starts_with("http://") || l.starts_with("https://") || l.starts_with("ftp://") || l.starts_with("magnet:") || l.starts_with("ed2k://") { if url.is_empty() { url = t.clone(); } }
        else if t == "-o" || t == "--out" { i += 1; if i < tokens.len() { out = tokens[i].clone(); } }
        else if let Some(v) = t.strip_prefix("--out=") { out = v.to_string(); }
        else if t == "--checksum" { i += 1; if i < tokens.len() { checksum = tokens[i].clone(); } }
        else if let Some(v) = t.strip_prefix("--checksum=") { checksum = v.to_string(); }
        i += 1;
    }
    if url.is_empty() { return None; }
    Some(LinkEntry { url, name: out, size: None, checksum, file_name_prefilled: false })
}

fn shell_split(s: &str) -> Vec<String> {
    let mut out = Vec::new(); let mut cur = String::new(); let mut quote: Option<char> = None; let mut escaped = false;
    for ch in s.chars() {
        if escaped { cur.push(ch); escaped = false; continue; }
        if ch == '\\' && quote != Some('\'') { escaped = true; continue; }
        if let Some(q) = quote { if ch == q { quote = None; } else { cur.push(ch); } continue; }
        if ch == '\'' || ch == '"' { quote = Some(ch); continue; }
        if ch.is_whitespace() { if !cur.is_empty() { out.push(std::mem::take(&mut cur)); } } else { cur.push(ch); }
    }
    if !cur.is_empty() { out.push(cur); }
    out
}
