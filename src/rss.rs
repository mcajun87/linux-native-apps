//! RSS 2.0 / Atom 抓取与解析（纯 Rust 自写轻量 XML 扫描，无外部解析器依赖）。
use crate::events::ProbeInfo;
use crate::model::{RssItem, Settings};

pub fn fetch_feed(url: &str, settings: &Settings, timeout_secs: u64) -> Result<(Vec<RssItem>, String), String> {
    let ua = if settings.default_user_agent.trim().is_empty() { "FluxDown/2.0.0" } else { settings.default_user_agent.trim() };
    let client = crate::engine::build_client(settings, ua)?;
    let resp = client.get(url).timeout(std::time::Duration::from_secs(timeout_secs.max(5))).send().map_err(|e| format!("请求失败: {e}"))?;
    let status = resp.status();
    if !status.is_success() { return Err(format!("服务器返回 HTTP {}", status.as_u16())); }
    let text = resp.text().map_err(|e| format!("读取响应失败: {e}"))?;
    Ok((parse_feed(&text), String::new()))
}

pub fn xml_unescape(s: &str) -> String {
    let mut out = String::new(); let bytes: Vec<char> = s.chars().collect(); let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == '&' {
            let mut j = i + 1; let mut ent = String::new();
            while j < bytes.len() && bytes[j] != ';' && j - i < 12 { ent.push(bytes[j]); j += 1; }
            if j < bytes.len() && bytes[j] == ';' {
                let decoded = match ent.as_str() { "amp" => Some('&'), "lt" => Some('<'), "gt" => Some('>'), "quot" => Some('"'), "apos" => Some('\''), _ => {
                    if let Some(hex) = ent.strip_prefix("#x").or_else(|| ent.strip_prefix("#X")) { u32::from_str_radix(hex, 16).ok().and_then(char::from_u32) }
                    else if let Some(dec) = ent.strip_prefix('#') { dec.parse::<u32>().ok().and_then(char::from_u32) } else { None }
                } };
                if let Some(c) = decoded { out.push(c); i = j + 1; continue; }
            }
        }
        out.push(bytes[i]); i += 1;
    }
    out
}

fn strip_cdata(s: &str) -> String {
    let t = s.trim();
    if let Some(inner) = t.strip_prefix("<![CDATA[").and_then(|x| x.strip_suffix("]]>")) { inner.to_string() } else { xml_unescape(t) }
}

fn block_contents<'a>(xml: &'a str, tag: &str) -> Vec<&'a str> {
    let mut out = Vec::new();
    let open = format!("<{tag}");
    let close = format!("</{tag}>");
    let mut rest = xml;
    while let Some(pos) = rest.find(&open) {
        let after = &rest[pos + open.len()..];
        if !(after.starts_with('>') || after.starts_with(' ') || after.starts_with('\t') || after.starts_with('\n') || after.starts_with('\r')) { rest = after; continue; }
        let Some(gt) = after.find('>') else { break; };
        let body_start = pos + open.len() + gt + 1;
        let Some(end_rel) = rest[body_start..].find(&close) else { break; };
        out.push(&rest[body_start..body_start + end_rel]);
        rest = &rest[body_start + end_rel + close.len()..];
    }
    out
}

fn tag_text(block: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}");
    let close = format!("</{tag}>");
    let mut pos = 0usize;
    while let Some(p) = block[pos..].find(&open) {
        let abs = pos + p;
        let after = &block[abs + open.len()..];
        if !(after.starts_with('>') || after.starts_with(' ')) { pos = abs + open.len(); continue; }
        let gt = after.find('>')?;
        let start = abs + open.len() + gt + 1;
        let end = block[start..].find(&close)? + start;
        return Some(strip_cdata(&block[start..end]).trim().to_string());
    }
    None
}

fn attr_value(tag_text: &str, attr: &str) -> Option<String> {
    let pat = format!("{attr}=\"");
    if let Some(p) = tag_text.find(&pat) { let rest = &tag_text[p + pat.len()..]; return rest.find('"').map(|e| xml_unescape(&rest[..e])); }
    let pat2 = format!("{attr}='");
    if let Some(p) = tag_text.find(&pat2) { let rest = &tag_text[p + pat2.len()..]; return rest.find('\'').map(|e| xml_unescape(&rest[..e])); }
    None
}

fn atom_link(block: &str) -> Option<(String, String)> {
    let mut pos = 0usize;
    while let Some(p) = block[pos..].find("<link") {
        let abs = pos + p; let after = &block[abs + 5..];
        if !(after.starts_with(' ') || after.starts_with('>') || after.starts_with('/')) { pos = abs + 5; continue; }
        let end = after.find('>').map(|x| abs + 5 + x).unwrap_or(block.len());
        let tag = &block[abs..end];
        let href = attr_value(tag, "href");
        let rel = attr_value(tag, "rel").unwrap_or_default();
        let title = attr_value(tag, "title").unwrap_or_default();
        pos = end + 1;
        if let Some(h) = href { if rel.is_empty() || rel == "alternate" { return Some((h, title)); } }
    }
    None
}

pub fn parse_feed(xml: &str) -> Vec<RssItem> {
    let mut items = Vec::new();
    let rss_items = block_contents(xml, "item");
    if !rss_items.is_empty() {
        for b in rss_items {
            let title = tag_text(b, "title").map(|t| xml_unescape(&t)).unwrap_or_default();
            let mut link = tag_text(b, "link").unwrap_or_default();
            if link.trim().is_empty() { if let Some(guid) = tag_text(b, "guid") { if guid.starts_with("http") { link = guid; } } }
            if link.trim().is_empty() {
                if let Some(p) = b.find("<enclosure") { let end = b[p..].find('>').map(|x| p + x).unwrap_or(b.len()); link = attr_value(&b[p..end], "url").unwrap_or_default(); }
            }
            let published = tag_text(b, "pubDate").or_else(|| tag_text(b, "dc:date")).or_else(|| tag_text(b, "published")).unwrap_or_default();
            items.push(RssItem { title: xml_unescape(title.trim()), link: xml_unescape(link.trim()), published: published.trim().to_string(), downloaded: false });
        }
    } else {
        for b in block_contents(xml, "entry") {
            let title = tag_text(b, "title").map(|t| xml_unescape(&t)).unwrap_or_default();
            let (link, _) = atom_link(b).unwrap_or_default();
            let link = if link.is_empty() { tag_text(b, "id").unwrap_or_default() } else { link };
            let published = tag_text(b, "published").or_else(|| tag_text(b, "updated")).unwrap_or_default();
            items.push(RssItem { title: xml_unescape(title.trim()), link: xml_unescape(link.trim()), published: published.trim().to_string(), downloaded: false });
        }
    }
    let mut seen = std::collections::HashSet::new();
    items.retain(|i| !i.link.is_empty() && seen.insert(i.link.clone()));
    items.truncate(120);
    items
}

pub fn matches_keywords(item: &RssItem, include: &str, exclude: &str) -> bool {
    let hay = format!("{} {}", item.title, item.link).to_lowercase();
    let inc: Vec<&str> = include.split([',', '，', ';', '；']).map(|s| s.trim()).filter(|s| !s.is_empty()).collect();
    let exc: Vec<&str> = exclude.split([',', '，', ';', '；']).map(|s| s.trim()).filter(|s| !s.is_empty()).collect();
    if !exc.is_empty() && exc.iter().any(|k| hay.contains(&k.to_lowercase())) { return false; }
    if !inc.is_empty() && !inc.iter().any(|k| hay.contains(&k.to_lowercase())) { return false; }
    true
}

pub fn probe_url(url: &str, settings: &crate::model::Settings, ua: &str) -> Result<ProbeInfo, String> {
    crate::engine::probe_url(url, settings, ua)
}
