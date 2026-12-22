//! 模型提供方：豆包/火山方舟 Ark（上游 server/main.py 的 Ark SDK 调用语义）、Ollama、OpenAI 兼容、本地演示 Mock。
use crate::model::{Config, Message, UPSTREAM_ARK_MODEL};
use serde_json::{json, Value};
use std::time::Duration;

fn client() -> Result<reqwest::blocking::Client, String> {
    reqwest::blocking::Client::builder()
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(90))
        .no_proxy()
        .build()
        .map_err(|e| format!("HTTP 客户端初始化失败：{}", e))
}

fn trim_slash(s: &str) -> &str { s.trim().trim_end_matches('/') }

fn req_json(client: &reqwest::blocking::Client, url: &str, bearer: Option<&str>, body: &Value) -> Result<Value, String> {
    let mut rb = client.post(url).header("Content-Type", "application/json").json(body);
    if let Some(tok) = bearer { if !tok.trim().is_empty() { rb = rb.header("Authorization", format!("Bearer {}", tok.trim())); } }
    let resp = rb.send().map_err(|e| format!("连接 {} 失败：{}", url, e))?;
    let status = resp.status();
    let text = resp.text().unwrap_or_default();
    if !status.is_success() {
        let snippet: String = text.chars().take(400).collect();
        return Err(format!("模型接口返回 HTTP {}：{}", status.as_u16(), snippet.trim()));
    }
    serde_json::from_str::<Value>(&text).map_err(|e| format!("模型接口返回非 JSON：{}（{}）", e, text.chars().take(200).collect::<String>()))
}

fn content_of(v: &Value) -> Option<String> {
    // OpenAI / Ark: choices[0].message.content；Ollama: message.content
    let msg = v.get("choices").and_then(|c| c.get(0)).and_then(|c| c.get("message")).or_else(|| v.get("message"));
    let s = msg.and_then(|m| m.get("content")).and_then(|c| c.as_str())?;
    if s.trim().is_empty() { None } else { Some(s.to_string()) }
}

/// 上游 server/main.py 的对话行为：发送完整 chat_history（system + 多轮）。
pub fn chat(cfg: &Config, messages: &[Message]) -> Result<String, String> {
    match cfg.provider.as_str() {
        "mock" => Ok(mock_reply(messages)),
        "ollama" => {
            let base = if cfg.api_base.trim().is_empty() { crate::model::DEFAULT_OLLAMA_BASE } else { trim_slash(&cfg.api_base) };
            let model = if cfg.model.trim().is_empty() { crate::model::DEFAULT_OLLAMA_MODEL } else { cfg.model.trim() };
            let url = format!("{}/api/chat", base);
            let body = json!({"model": model, "messages": messages, "stream": false});
            let c = client()?;
            let v = req_json(&c, &url, None, &body)?;
            content_of(&v).ok_or_else(|| format!("Ollama 返回中没有 message.content：{}", v.to_string().chars().take(240).collect::<String>()))
        }
        "doubao" | "openai" => {
            let base = if cfg.api_base.trim().is_empty() {
                if cfg.provider == "doubao" { crate::model::UPSTREAM_ARK_BASE } else { "https://api.openai.com/v1" }
            } else { trim_slash(&cfg.api_base) };
            let model = if cfg.model.trim().is_empty() {
                if cfg.provider == "doubao" { UPSTREAM_ARK_MODEL } else { "gpt-4o-mini" }
            } else { cfg.model.trim() };
            if cfg.api_key.trim().is_empty() {
                return Err(format!("{} 尚未填写 API Key（模型 {}）；请在设置中填写，或切换到 Ollama / 本地演示", cfg.provider_label(), model));
            }
            let url = if base.ends_with("/chat/completions") { base.to_string() } else { format!("{}/chat/completions", base) };
            let body = json!({"model": model, "messages": messages});
            let c = client()?;
            let v = req_json(&c, &url, Some(&cfg.api_key), &body)?;
            content_of(&v).ok_or_else(|| format!("模型返回中没有 choices[0].message.content：{}", v.to_string().chars().take(240).collect::<String>()))
        }
        other => Err(format!("未知的模型提供方：{}", other)),
    }
}

/// 离线演示：按上游 system_prompt 的 JSON 约定返回可预测的回复与动作，便于验证插件交互与截图。
fn mock_reply(messages: &[Message]) -> String {
    let last = messages.iter().rev().find(|m| m.role == "user").map(|m| m.content.clone()).unwrap_or_default();
    let turns = messages.iter().filter(|m| m.role == "assistant").count();
    let l = last.to_lowercase();
    if l.contains("钓鱼") {
        return r#"{"response":"我们可以去钓鱼呀，河边正好有鱼在跳。","choices":["好呀，那就出发吧","还是算了吧","没事了"],"next_action":["钓鱼"]}"#.into();
    }
    if l.contains("唱首歌") || l.contains("唱歌") || l.contains("首歌") {
        return r#"{"response":"那我就唱首歌给你听：啦啦啦～","choices":["真好听，再来一首","一起去钓鱼吧","没事了"],"next_action":["唱首歌"]}"#.into();
    }
    if l.contains("天气") {
        return r#"{"response":"今天天气不错，微风吹着，很适合去钓鱼或者散步。","choices":["一起去钓鱼吧","唱首歌听听","没事了"]}"#.into();
    }
    if l.contains("逛逛") || l.contains("出发") {
        return r#"{"response":"好呀，我正想活动活动，我们往村口走走吧。","choices":["好呀，那就出发吧","唱首歌听听","没事了"]}"#.into();
    }
    if l.contains("有空") {
        return r#"{"response":"我现在正好有空，可以陪你聊聊天。","choices":["今天天气怎么样？","一起去逛逛吧","没事了"]}"#.into();
    }
    if l.contains("你好") || l.contains("嗨") || l.contains("hello") || l.contains("hi") {
        return r#"{"response":"你也好啊，今天看起来心情不错。","choices":["你现在有空么？","一起去逛逛吧","没事了"]}"#.into();
    }
    let replies = [
        ("听起来很有意思，我们继续聊聊吧。", ["你现在有空么？", "今天天气怎么样？", "没事了"]),
        ("我在听呢，你想去哪儿玩？", ["一起去逛逛吧", "一起去钓鱼吧", "没事了"]),
        ("哈哈，村里好久没这么热闹了。", ["唱首歌听听", "今天天气怎么样？", "没事了"]),
    ];
    let (resp, ch) = replies[turns % replies.len()];
    json!({"response": resp, "choices": ch}).to_string()
}
