//! NPC 回复解析与规范化：与上游 js/test.js 对 `response / choices / next_action` 的消费方式对齐。
use serde::Serialize;
use serde_json::Value;

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct NpcReply {
    pub response: String,
    pub choices: Vec<String>,
    pub next_action: Vec<String>,
}

impl NpcReply {
    pub fn has_action(&self) -> bool { !self.next_action.is_empty() }
    pub fn action_text(&self) -> String { self.next_action.join("、") }
    pub fn is_goodbye_index(&self, index: usize) -> bool {
        // 上游 test.js: if (n == 2) { $gameMessage.add("好的，回见") }
        index == 2 || self.choices.get(index).map(|s| s == "没事了").unwrap_or(false)
    }
}

fn clean_choice(s: &str) -> String {
    s.trim().trim_matches('"').trim_end_matches(['。', '.']).trim().to_string()
}

/// 从模型原始文本中提取 NPC JSON；容忍 ```json 代码块、前后说明文字、next_action 为字符串或数组。
pub fn parse_npc_reply(raw: &str) -> NpcReply {
    let mut text = raw.trim().to_string();
    if text.contains("```") {
        if let Some(start) = text.find("```") {
            let after = &text[start + 3..];
            let after = if let Some(nl) = after.find('\n') { &after[nl + 1..] } else { after };
            if let Some(end) = after.rfind("```") {
                text = after[..end].trim().to_string();
            } else { text = after.trim().to_string(); }
        }
    }
    let mut value: Option<Value> = None;
    if let Ok(v) = serde_json::from_str::<Value>(&text) { value = Some(v); }
    if value.is_none() {
        if let (Some(a), Some(b)) = (text.find('{'), text.rfind('}')) {
            if b > a {
                if let Ok(v) = serde_json::from_str::<Value>(&text[a..=b]) { value = Some(v); }
            }
        }
    }
    let Some(v) = value else {
        // 非 JSON 输出：直接把文本当作 NPC 回复，并补全上游默认选项
        let response = if text.is_empty() { "（NPC 没有返回内容）".to_string() } else { text };
        return NpcReply { response, choices: default_choices(), next_action: Vec::new() };
    };
    let response = v.get("response").and_then(|x| x.as_str()).map(|s| s.trim().to_string())
        .or_else(|| v.get("content").and_then(|x| x.as_str()).map(|s| s.trim().to_string()))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "（NPC 没有给出 response 字段）".to_string());
    let mut choices: Vec<String> = Vec::new();
    if let Some(arr) = v.get("choices").and_then(|x| x.as_array()) {
        for x in arr {
            let s = match x { Value::String(s) => s.clone(), other => other.to_string() };
            let c = clean_choice(&s);
            if !c.is_empty() { choices.push(c); }
        }
    }
    let mut next_action: Vec<String> = Vec::new();
    match v.get("next_action").or_else(|| v.get("nextAction")) {
        Some(Value::Array(arr)) => for x in arr {
            let s = x.as_str().map(|s| s.trim().to_string()).unwrap_or_else(|| x.to_string());
            if !s.is_empty() { next_action.push(s); }
        },
        Some(Value::String(s)) => { let s = s.trim().trim_matches(['[', ']', '"']).to_string(); if !s.is_empty() { next_action.push(s); } }
        _ => {}
    }
    // 与上游 system_prompt 约定一致：choices 恰好 3 项，最后一项为「没事了」
    if next_action.is_empty() {
        if choices.is_empty() { choices = default_choices(); }
        while choices.len() < 3 { choices.push(if choices.len() == 2 { "没事了".into() } else { "没事情了".into() }); }
        if choices.len() > 3 { choices.truncate(3); }
        if let Some(last) = choices.last_mut() { if last != "没事了" && last != "没事了。" { *last = "没事了".into(); } }
    }
    NpcReply { response, choices, next_action }
}

pub fn default_choices() -> Vec<String> {
    vec!["你现在有空么？".into(), "没事情了".into(), "没事了".into()]
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses_upstream_examples() {
        let r = parse_npc_reply(r#"{"response":"你也好啊","choices":["你现在有空么？","没事情了","没事了"]}"#);
        assert_eq!(r.response, "你也好啊");
        assert_eq!(r.choices.len(), 3);
        assert!(!r.has_action());
        let r2 = parse_npc_reply("```json\n{\"response\":\"我们可以去钓鱼呀\",\"choices\":[\"好呀，那就出发吧\",\"还是算了吧\"],\"next_action\":[\"钓鱼\"]}\n```");
        assert_eq!(r2.next_action, vec!["钓鱼".to_string()]);
        assert!(r2.has_action());
    }
    #[test]
    fn normalizes_short_choices_and_garbage() {
        let r = parse_npc_reply(r#"{"response":"走啦","choices":["去逛逛"]}"#);
        assert_eq!(r.choices.len(), 3);
        assert_eq!(r.choices[2], "没事了");
        let r2 = parse_npc_reply("不是 JSON，只是普通回复");
        assert_eq!(r2.response, "不是 JSON，只是普通回复");
        assert_eq!(r2.choices.len(), 3);
    }
}
