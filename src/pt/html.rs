//! 轻量容错 HTML 解析 + CSS 选择器子集，用于解释上游 assets/site_configs.json 中
//! NexusPHPWeb 站点的 infoFinder 规则（tag/#id/.class/[attr*]/[attr~=regex]/:nth-child/:contains/`:last-node`/next 轴）。
use regex::Regex;

#[derive(Clone, Debug)]
pub struct Node { pub tag: String, pub attrs: Vec<(String, String)>, pub children: Vec<usize>, pub parent: Option<usize>, pub text: String }

#[derive(Clone, Debug, Default)]
pub struct Document { pub nodes: Vec<Node> }
const VOID: &[&str] = &["area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "param", "source", "track", "wbr"];

fn decode_entities(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let re = Regex::new(r"&(#x?[0-9a-fA-F]+|[a-zA-Z]+);").unwrap();
    let mut last = 0;
    for c in re.captures_iter(s) {
        let m = c.get(0).unwrap();
        out.push_str(&s[last..m.start()]);
        let e = &c[1];
        let rep = match e {
            "amp" => Some('&'), "lt" => Some('<'), "gt" => Some('>'), "quot" => Some('"'), "apos" | "#39" => Some('\''), "nbsp" => Some(' '), "mdash" => Some('—'), "ndash" => Some('–'), "hellip" => Some('…'), "copy" => Some('©'),
            _ => {
                if let Some(hex) = e.strip_prefix("#x").or_else(|| e.strip_prefix("#X")) { u32::from_str_radix(hex, 16).ok().and_then(char::from_u32) }
                else if let Some(dec) = e.strip_prefix('#') { dec.parse::<u32>().ok().and_then(char::from_u32) } else { None }
            }
        };
        if let Some(ch) = rep { out.push(ch); } else { out.push_str(m.as_str()); }
        last = m.end();
    }
    out.push_str(&s[last..]);
    out
}

fn parse_attrs(src: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let re = Regex::new(r#"(?s)([^\s=/>]+)(?:\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s>]+)))?"#).unwrap();
    for c in re.captures_iter(src) {
        let name = c[1].to_lowercase();
        let val = c.get(2).or(c.get(3)).or(c.get(4)).map(|m| m.as_str().to_string()).unwrap_or_default();
        out.push((name, decode_entities(&val)));
    }
    out
}

impl Document {
    pub fn parse(html: &str) -> Document {
        let mut doc = Document::default();
        doc.nodes.push(Node { tag: "#root".into(), attrs: vec![], children: vec![], parent: None, text: String::new() });
        let mut stack: Vec<usize> = vec![0];
        let bytes = html.as_bytes();
        let mut i = 0usize;
        let mut lower = html.to_lowercase();
        while i < bytes.len() {
            if bytes[i] == b'<' {
                if html[i..].starts_with("<!--") {
                    if let Some(end) = html[i + 4..].find("-->") { i = i + 4 + end + 3; continue; }
                    break;
                }
                if html[i..].starts_with("<!") || html[i..].starts_with("<?") {
                    if let Some(end) = html[i..].find('>') { i = i + end + 1; continue; }
                    break;
                }
                if html[i..].starts_with("</") {
                    if let Some(end) = html[i..].find('>') {
                        let name = html[i + 2..i + end].trim().to_lowercase();
                        if let Some(pos) = stack.iter().rposition(|&n| doc.nodes[n].tag == name) {
                            if pos > 0 { stack.truncate(pos); }
                        }
                        i = i + end + 1;
                        continue;
                    }
                    break;
                }
                // 开始标签（容忍属性值中出现 >）
                let mut j = i + 1;
                let mut quote: Option<u8> = None;
                while j < bytes.len() {
                    let c = bytes[j];
                    if let Some(q) = quote { if c == q { quote = None; } }
                    else if c == b'"' || c == b'\'' { quote = Some(c); }
                    else if c == b'>' { break; }
                    j += 1;
                }
                if j >= bytes.len() { break; }
                let inner = &html[i + 1..j];
                let self_close = inner.trim_end().ends_with('/');
                let mut name_end = 0;
                for (k, ch) in inner.char_indices() {
                    if ch.is_whitespace() || ch == '/' || ch == '>' { break; }
                    name_end = k + ch.len_utf8();
                }
                let name = inner[..name_end].to_lowercase();
                let rest = &inner[name_end..];
                if !name.is_empty() {
                    if name == "tr" && doc.nodes[*stack.last().unwrap()].tag == "table" {
                        let tp = *stack.last().unwrap();
                        let tid2 = doc.nodes.len();
                        doc.nodes.push(Node { tag: "tbody".into(), attrs: vec![], children: vec![], parent: Some(tp), text: String::new() });
                        doc.nodes[tp].children.push(tid2);
                        stack.push(tid2);
                    }
                    let parent = *stack.last().unwrap();
                    let id = doc.nodes.len();
                    doc.nodes.push(Node { tag: name.clone(), attrs: parse_attrs(if self_close { rest.trim_end().trim_end_matches('/') } else { rest }), children: vec![], parent: Some(parent), text: String::new() });
                    doc.nodes[parent].children.push(id);
                    if name == "script" || name == "style" {
                        let close = format!("</{}", name);
                        if let Some(end) = lower[i..].find(&close) {
                            let close_gt = lower[i + end..].find('>').map(|x| i + end + x + 1).unwrap_or(bytes.len());
                            let raw = &html[j + 1..i + end];
                            let tid = doc.nodes.len();
                            doc.nodes.push(Node { tag: "#text".into(), attrs: vec![], children: vec![], parent: Some(id), text: raw.to_string() });
                            doc.nodes[id].children.push(tid);
                            i = close_gt;
                            continue;
                        }
                    }
                    if !self_close && !VOID.contains(&name.as_str()) { stack.push(id); }
                }
                i = j + 1;
                continue;
            }
            // 文本节点
            let start = i;
            while i < bytes.len() && bytes[i] != b'<' { i += 1; }
            let raw = &html[start..i];
            if !raw.is_empty() {
                let parent = *stack.last().unwrap();
                let tid = doc.nodes.len();
                doc.nodes.push(Node { tag: "#text".into(), attrs: vec![], children: vec![], parent: Some(parent), text: decode_entities(raw) });
                doc.nodes[parent].children.push(tid);
            }
        }
        let _ = &mut lower;
        doc
    }

    pub fn attr<'a>(&'a self, id: usize, name: &str) -> Option<&'a str> {
        self.nodes[id].attrs.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str())
    }
    pub fn text_of(&self, id: usize) -> String {
        let mut s = String::new();
        self.collect_text(id, &mut s);
        let ws = Regex::new(r"\s+").unwrap();
        ws.replace_all(s.trim(), " ").trim().to_string()
    }
    fn collect_text(&self, id: usize, out: &mut String) {
        let n = &self.nodes[id];
        if n.tag == "#text" { out.push_str(&n.text); out.push(' '); return; }
        if n.tag == "script" || n.tag == "style" { return; }
        for &c in &n.children { self.collect_text(c, out); }
        if n.tag == "br" || n.tag == "p" || n.tag == "div" || n.tag == "tr" || n.tag == "li" { out.push(' '); }
        if let Some(t) = self.attr(id, "title") { if n.tag == "img" { out.push_str(t); out.push(' '); } }
    }
    pub fn raw_text_of(&self, id: usize) -> String {
        let mut s = String::new();
        for &c in &self.nodes[id].children { if self.nodes[c].tag == "#text" { s.push_str(&self.nodes[c].text); } }
        s
    }
    pub fn descendants(&self, id: usize) -> Vec<usize> {
        let mut out = Vec::new();
        self.walk(id, &mut out);
        out
    }
    fn walk(&self, id: usize, out: &mut Vec<usize>) {
        for &c in &self.nodes[id].children { if self.nodes[c].tag != "#text" { out.push(c); self.walk(c, out); } }
    }
    fn prev_elem(&self, id: usize) -> Option<usize> {
        let p = self.nodes[id].parent?;
        let ch: Vec<usize> = self.nodes[p].children.iter().copied().filter(|&c| self.nodes[c].tag != "#text").collect();
        let pos = ch.iter().position(|&c| c == id)?;
        if pos > 0 { Some(ch[pos - 1]) } else { None }
    }
    fn next_elem(&self, id: usize) -> Option<usize> {
        let p = self.nodes[id].parent?;
        let ch: Vec<usize> = self.nodes[p].children.iter().copied().filter(|&c| self.nodes[c].tag != "#text").collect();
        let pos = ch.iter().position(|&c| c == id)?;
        ch.get(pos + 1).copied()
    }
    fn elem_index(&self, id: usize) -> (usize, usize) {
        if let Some(p) = self.nodes[id].parent {
            let ch: Vec<usize> = self.nodes[p].children.iter().copied().filter(|&c| self.nodes[c].tag != "#text").collect();
            let pos = ch.iter().position(|&c| c == id).unwrap_or(0);
            (pos + 1, ch.len())
        } else { (1, 1) }
    }

    /// 查询：返回所有匹配元素（文档顺序）。scope 为搜索根（含自身）。
    pub fn select(&self, scope: usize, selector: &str) -> Vec<usize> {
        let mut out = Vec::new();
        for sel in split_top(selector, ',') {
            let sel = sel.trim();
            if sel.is_empty() { continue; }
            let steps = parse_complex(sel);
            if steps.is_empty() { continue; }
            let mut cands = vec![scope];
            cands.extend(self.descendants(scope));
            for id in cands {
                if self.nodes[id].tag == "#text" { continue; }
                if self.matches_complex(id, &steps, steps.len() - 1) && !out.contains(&id) { out.push(id); }
            }
        }
        out
    }
    pub fn select_one(&self, scope: usize, selector: &str) -> Option<usize> { self.select(scope, selector).into_iter().next() }

    fn matches_complex(&self, id: usize, steps: &[(Option<char>, String)], idx: usize) -> bool {
        if !self.matches_compound(id, &steps[idx].1) { return false; }
        if idx == 0 { return true; }
        let comb = steps[idx].0.unwrap_or(' ');
        match comb {
            '>' => if let Some(p) = self.nodes[id].parent { self.matches_complex(p, steps, idx - 1) } else { false },
            '+' => if let Some(p) = self.prev_elem(id) { self.matches_complex(p, steps, idx - 1) } else { false },
            'n' => if let Some(p) = self.next_elem(id) { self.matches_complex(p, steps, idx - 1) } else { false },
            _ => {
                let mut cur = self.nodes[id].parent;
                while let Some(p) = cur {
                    if self.nodes[p].tag != "#text" && self.matches_complex(p, steps, idx - 1) { return true; }
                    cur = self.nodes[p].parent;
                }
                false
            }
        }
    }

    fn matches_compound(&self, id: usize, sel: &str) -> bool {
        let n = &self.nodes[id];
        if n.tag == "#text" { return false; }
        // 拆分复合选择器为简单段
        let mut s = sel.trim();
        if s.is_empty() { return false; }
        // tag
        let mut rest = s;
        let tag_end = rest.find(|c: char| c == '#' || c == '.' || c == '[' || c == ':').unwrap_or(rest.len());
        let tag = &rest[..tag_end];
        if !tag.is_empty() && tag != "*" {
            if n.tag != tag.to_lowercase() { return false; }
        }
        rest = &rest[tag_end..];
        s = rest;
        while !s.is_empty() {
            let c = s.chars().next().unwrap();
            if c == '#' {
                let end = s[1..].find(|x: char| x == '#' || x == '.' || x == '[' || x == ':').map(|x| x + 1).unwrap_or(s.len());
                let val = &s[1..end];
                if self.attr(id, "id") != Some(val) { return false; }
                s = &s[end..];
            } else if c == '.' {
                let end = s[1..].find(|x: char| x == '#' || x == '.' || x == '[' || x == ':').map(|x| x + 1).unwrap_or(s.len());
                let val = &s[1..end];
                let cls = self.attr(id, "class").unwrap_or("");
                if !cls.split_whitespace().any(|k| k == val) { return false; }
                s = &s[end..];
            } else if c == '[' {
                let mut depth = 0; let mut end = s.len();
                for (k, ch) in s.char_indices() { if ch == '[' { depth += 1; } else if ch == ']' { depth -= 1; if depth == 0 { end = k + 1; break; } } }
                let inner = &s[1..end - 1];
                if !self.match_attr(id, inner) { return false; }
                s = &s[end..];
            } else if c == ':' {
                // 读取伪类名与可选括号参数
                let mut k = 1;
                while k < s.len() && (s.as_bytes()[k].is_ascii_alphanumeric() || s.as_bytes()[k] == b'-') { k += 1; }
                let name = s[1..k].to_lowercase();
                let mut arg = String::new();
                if k < s.len() && s.as_bytes()[k] == b'(' {
                    let mut depth = 0; let mut end = s.len();
                    for (kk, ch) in s.char_indices().skip(k) { if ch == '(' { depth += 1; } else if ch == ')' { depth -= 1; if depth == 0 { end = kk + 1; break; } } }
                    arg = s[k + 1..end - 1].to_string();
                    k = end;
                }
                if !self.match_pseudo(id, &name, &arg) { return false; }
                s = &s[k..];
            } else if c == ' ' { s = &s[1..]; } else {
                // 未知符号（例如上游 `:last-node` 被拆为 -node）——跳过到下一个标记
                let end = s[1..].find(|x: char| x == '#' || x == '.' || x == '[' || x == ':').map(|x| x + 1).unwrap_or(s.len());
                s = &s[end..];
            }
        }
        true
    }

    fn match_attr(&self, id: usize, inner: &str) -> bool {
        let inner = inner.trim();
        if let Some(pos) = inner.find("~=") {
            let k = inner[..pos].trim(); let pat = inner[pos + 2..].trim().trim_matches(|c| c == '"' || c == '\'');
            let v = self.attr(id, k).unwrap_or("");
            return Regex::new(pat).map(|r| r.is_match(v)).unwrap_or(false);
        }
        if let Some(pos) = inner.find("==") {
            let k = inner[..pos].trim(); let v2 = inner[pos + 2..].trim().trim_matches(|c| c == '"' || c == '\'');
            return self.attr(id, k) == Some(v2);
        }
        if let Some(pos) = inner.find("^=") {
            let k = inner[..pos].trim(); let v2 = inner[pos + 2..].trim().trim_matches(|c| c == '"' || c == '\'');
            return self.attr(id, k).map(|v| v.starts_with(v2)).unwrap_or(false);
        }
        if let Some(pos) = inner.find("$=") {
            let k = inner[..pos].trim(); let v2 = inner[pos + 2..].trim().trim_matches(|c| c == '"' || c == '\'');
            return self.attr(id, k).map(|v| v.ends_with(v2)).unwrap_or(false);
        }
        if let Some(pos) = inner.find("*=") {
            let k = inner[..pos].trim(); let v2 = inner[pos + 2..].trim().trim_matches(|c| c == '"' || c == '\'');
            return self.attr(id, k).map(|v| v.contains(v2)).unwrap_or(false);
        }
        if let Some(pos) = inner.find('=') {
            let k = inner[..pos].trim(); let v2 = inner[pos + 1..].trim().trim_matches(|c| c == '"' || c == '\'');
            return self.attr(id, k) == Some(v2);
        }
        self.attr(id, inner).is_some()
    }

    fn match_pseudo(&self, id: usize, name: &str, arg: &str) -> bool {
        match name {
            "nth-child" | "nth-last-child" => {
                let a = arg.trim();
                let (idx, len) = self.elem_index(id);
                if a.is_empty() { return true; }
                let pos = if name == "nth-last-child" { len - idx + 1 } else { idx };
                if a == "odd" { return pos % 2 == 1; }
                if a == "even" { return pos % 2 == 0; }
                if let Ok(n) = a.parse::<usize>() { return pos == n; }
                // an+b
                let re = Regex::new(r"^([+-]?\d*)n(?:\s*([+-]\s*\d+))?$").unwrap();
                if let Some(c) = re.captures(a) {
                    let an: i64 = match &c[1] { "" | "+" => 1, "-" => -1, s => s.parse().unwrap_or(1) };
                    let b: i64 = c.get(2).map(|m| m.as_str().replace(' ', "").parse().unwrap_or(0)).unwrap_or(0);
                    let p = pos as i64;
                    if an == 0 { return p == b; }
                    let diff = p - b;
                    return diff % an == 0 && diff / an >= 0;
                }
                false
            }
            "first-child" => self.elem_index(id).0 == 1,
            "last-child" => { let (i, l) = self.elem_index(id); i == l }
            "contains" => {
                let t = self.text_of(id);
                for alt in arg.split("||") { let a = alt.trim().trim_matches(|c| c == '\'' || c == '"'); if !a.is_empty() && t.contains(a) { return true; } }
                false
            }
            "last-node" => { let (i, l) = self.elem_index(id); i == l }
            "first-node" => self.elem_index(id).0 == 1,
            "not" => !self.matches_compound(id, arg),
            _ => true,
        }
    }
}

fn split_top(s: &str, sep: char) -> Vec<String> {
    let mut out = Vec::new(); let mut cur = String::new(); let mut depth = 0; let mut quote: Option<char> = None;
    for ch in s.chars() {
        if let Some(q) = quote { cur.push(ch); if ch == q { quote = None; } continue; }
        match ch {
            '"' | '\'' => { quote = Some(ch); cur.push(ch); }
            '[' | '(' => { depth += 1; cur.push(ch); }
            ']' | ')' => { depth -= 1; cur.push(ch); }
            _ if ch == sep && depth == 0 => { out.push(cur.clone()); cur.clear(); }
            _ => cur.push(ch),
        }
    }
    out.push(cur); out
}

/// 将复合选择器拆为 (combinator_to_prev, compound)
fn parse_complex(sel: &str) -> Vec<(Option<char>, String)> {
    let mut parts: Vec<(Option<char>, String)> = Vec::new();
    let mut cur = String::new(); let mut depth = 0; let mut quote: Option<char> = None;
    let mut pending: Option<char> = None;
    let chars: Vec<char> = sel.chars().collect();
    let mut i = 0;
    let flush = |parts: &mut Vec<(Option<char>, String)>, cur: &mut String, pending: &mut Option<char>| {
        let t = cur.trim().to_string();
        if !t.is_empty() { parts.push((*pending, t)); *pending = Some(' '); }
        cur.clear();
    };
    while i < chars.len() {
        let ch = chars[i];
        if let Some(q) = quote { cur.push(ch); if ch == q { quote = None; } i += 1; continue; }
        match ch {
            '"' | '\'' => { quote = Some(ch); cur.push(ch); }
            '[' | '(' => { depth += 1; cur.push(ch); }
            ']' | ')' => { depth -= 1; cur.push(ch); }
            _ if depth == 0 && ch.is_whitespace() => { flush(&mut parts, &mut cur, &mut pending); }
            _ if depth == 0 && (ch == '>' || ch == '+') => {
                flush(&mut parts, &mut cur, &mut pending);
                pending = Some(ch); i += 1; continue;
            }
            _ => cur.push(ch),
        }
        i += 1;
    }
    flush(&mut parts, &mut cur, &mut pending);
    if let Some(first) = parts.first_mut() { first.0 = None; }
    parts
}

// ═══════════════ infoFinder 解释器 ═══════════════
use serde_json::Value;

fn finder_get<'a>(finder: &'a Value, section: &str) -> Option<&'a Value> { finder.get(section) }

/// 在文档中按 rows.selector 找行节点
pub fn finder_rows(doc: &Document, finder: &Value, section: &str) -> Vec<usize> {
    let sec = match finder_get(finder, section) { Some(v) => v, None => return vec![] };
    let rows_sel = sec.get("rows").and_then(|r| r.get("selector")).and_then(|s| s.as_str()).unwrap_or("");
    if rows_sel.is_empty() { return vec![]; }
    select_extended(doc, 0, rows_sel)
}

/// 支持上游 `> next` / `> nextParsed` 兄弟轴与 `>  >` 容错的选择器
pub fn select_extended(doc: &Document, root: usize, selector: &str) -> Vec<usize> {
    let mut sel = selector.trim().replace(">  >", " ");
    while sel.contains(">  ") { sel = sel.replace(">  ", "> "); }
    // 拆分出最后一个 next 轴
    let mut current: Vec<usize> = vec![root];
    let mut first = true;
    loop {
        let markers = ["> nextParsed", "> next"];
        let mut found: Option<(usize, usize)> = None;
        for m in markers {
            if let Some(pos) = sel.find(m) { found = Some((pos, m.len())); break; }
        }
        let (pos, mlen) = match found { Some(x) => x, None => break };
        let prefix = sel[..pos].trim();
        let mut nexts: Vec<usize> = Vec::new();
        for &r in &current {
            let bases: Vec<usize> = if prefix.is_empty() { vec![if first { r } else { r }] } else { doc.select(r, prefix) };
            for b in bases { if let Some(nx) = doc.next_elem(b) { if !nexts.contains(&nx) { nexts.push(nx); } } }
        }
        current = nexts;
        first = false;
        sel = sel[pos + mlen..].trim_start().trim_start_matches('>').trim_start().to_string();
    }
    if sel.trim().is_empty() { return current; }
    let mut out = Vec::new();
    for &r in &current { for n in doc.select(r, sel.trim()) { if !out.contains(&n) { out.push(n); } } }
    out
}

/// 按字段规则提取 (值, 匹配节点)
pub fn finder_field(doc: &Document, row: usize, rule: &Value) -> Option<String> {
    if rule.is_null() || rule.as_object().map(|o| o.is_empty()).unwrap_or(false) { return None; }
    let selector = rule.get("selector").and_then(|s| s.as_str()).unwrap_or("");
    let attribute = rule.get("attribute").and_then(|s| s.as_str()).unwrap_or("text");
    if let Some(v) = rule.get("value").and_then(|x| x.as_str()) {
        return Some(v.to_string());
    }
    let node = if selector.trim().is_empty() { Some(row) } else { select_extended(doc, row, selector).into_iter().next() };
    node.map(|n| field_value(doc, n, rule, attribute))
}
fn field_value(doc: &Document, node: usize, rule: &Value, attribute: &str) -> String {
    let mut v = if attribute == "text" || attribute.is_empty() {
        let raw = doc.raw_text_of(node);
        if !raw.trim().is_empty() { raw.trim().to_string() } else { doc.text_of(node) }
    } else if attribute == "html" || attribute == "innerHTML" { doc.text_of(node) }
    else { doc.attr(node, attribute).map(|s| s.to_string()).unwrap_or_default() };
    if let Some(f) = rule.get("filter") {
        if f.get("name").and_then(|x| x.as_str()) == Some("regexp") {
            let pat = f.get("args").and_then(|x| x.as_str()).unwrap_or("");
            let rep = f.get("value").and_then(|x| x.as_str()).unwrap_or("$1");
            if let Ok(re) = Regex::new(pat) {
                if let Some(c) = re.captures(&v) {
                    let mut out = rep.to_string();
                    for i in (0..c.len()).rev() { out = out.replace(&format!("${i}"), c.get(i).map(|m| m.as_str()).unwrap_or("")); }
                    v = out;
                } else { v = String::new(); }
            }
        }
    }
    if let Some(t) = rule.get("time") {
        // yyyy-MM-dd HH:mm:ss 字符串直接保留，其余尝试解析
        let fmt = t.get("format").and_then(|x| x.as_str()).unwrap_or("");
        if !fmt.is_empty() && !fmt.contains("yyyy-MM-dd HH:mm:ss") {
            let naive_fmt = fmt.replace("yyyy", "%Y").replace("MM", "%m").replace("dd", "%d").replace("HH", "%H").replace("mm", "%M").replace("ss", "%S");
            let zone = t.get("zone").and_then(|x| x.as_str()).unwrap_or("+08:00");
            let rfc = format!("{} {} {}", v, if zone.is_empty() { "+08:00" } else { zone }, "");
            if let Ok(dt) = chrono::DateTime::parse_from_str(rfc.trim(), "%Y-%m-%d %H:%M:%S %:z") { v = dt.with_timezone(&chrono::Local).format("%Y-%m-%d %H:%M:%S").to_string(); }
        }
    }
    v.trim().to_string()
}
pub fn finder_section_field(doc: &Document, finder: &Value, section: &str, field: &str) -> String {
    let rows = finder_rows(doc, finder, section);
    let rule = finder.get(section).and_then(|s| s.get("fields")).and_then(|f| f.get(field));
    if let (Some(rule), Some(row)) = (rule, rows.first()) { return finder_field(doc, *row, rule).unwrap_or_default(); }
    String::new()
}

/// 在文档中取页面基础地址链接的 host
pub fn absolute_url(base: &str, href: &str) -> String {
    let h = href.trim();
    if h.starts_with("http://") || h.starts_with("https://") { return h.to_string(); }
    let base = base.trim_end_matches('/');
    if h.starts_with("//") { return format!("https:{}", h); }
    if h.starts_with('/') { return format!("{}{}", base, h); }
    format!("{}/{}", base, h)
}