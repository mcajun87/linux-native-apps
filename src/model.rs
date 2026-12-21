//! MiniHIPS 原生版规则模型：进程 + 文件路径 + 访问类型 -> 允许 / 拒绝 / 仅审计。
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Rule {
    pub id: String,
    /// 进程名通配（匹配 comm 或可执行文件 basename），`*` 表示任意进程
    #[serde(default = "default_all")]
    pub process: String,
    /// 文件路径通配：`*` 单段，`**` 跨目录，`?` 单字符
    pub path: String,
    /// read | write | any
    #[serde(default = "default_any")]
    pub access: String,
    /// allow | deny | audit
    #[serde(default = "default_allow")]
    pub action: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub note: String,
}
fn default_all() -> String { "*".into() }
fn default_any() -> String { "any".into() }
fn default_allow() -> String { "allow".into() }
fn default_true() -> bool { true }

impl Rule {
    pub fn new(process: &str, path: &str, access: &str, action: &str, note: &str) -> Self {
        Self {
            id: format!("r{}", chrono::Local::now().timestamp_millis()),
            process: if process.trim().is_empty() { "*".into() } else { process.trim().into() },
            path: path.trim().into(),
            access: access.into(),
            action: action.into(),
            enabled: true,
            note: note.into(),
        }
    }
    pub fn access_label(&self) -> &'static str {
        match self.access.as_str() { "read" => "读取", "write" => "写入", _ => "任意" }
    }
    pub fn action_label(&self) -> &'static str {
        match self.action.as_str() { "deny" => "拒绝", "audit" => "审计", _ => "允许" }
    }
}

pub fn data_dir() -> PathBuf {
    if let Ok(d) = std::env::var("MINIHIPS_CONFIG_DIR") {
        if !d.trim().is_empty() { return PathBuf::from(d); }
    }
    let base = std::env::var("XDG_CONFIG_HOME").ok().filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| "/tmp".into())).join(".config"));
    base.join("minihips-native")
}
pub fn rules_path() -> PathBuf { data_dir().join("rules.json") }
pub fn log_path() -> PathBuf { data_dir().join("events.jsonl") }

pub fn default_rules() -> Vec<Rule> {
    vec![
        Rule { id: "default-ssh-keys".into(), process: "*".into(), path: "**/.ssh/id_*".into(), access: "read".into(), action: "deny".into(), enabled: true,
            note: "阻止被监控进程读取 SSH 私钥".into() },
        Rule { id: "default-shadow".into(), process: "*".into(), path: "/etc/shadow".into(), access: "read".into(), action: "deny".into(), enabled: true,
            note: "阻止读取系统口令哈希文件".into() },
        Rule { id: "default-keys-audit".into(), process: "*".into(), path: "**/*.key".into(), access: "any".into(), action: "audit".into(), enabled: true,
            note: "访问私钥文件时仅记录审计日志".into() },
        Rule { id: "default-secret-deny".into(), process: "*".into(), path: "**/secret*".into(), access: "any".into(), action: "deny".into(), enabled: true,
            note: "示例策略：拒绝访问文件名以 secret 开头的文件".into() },
    ]
}

pub fn load_rules(path: Option<&PathBuf>) -> Vec<Rule> {
    let p = path.cloned().unwrap_or_else(rules_path);
    if let Ok(raw) = std::fs::read_to_string(&p) {
        if let Ok(v) = serde_json::from_str::<Vec<Rule>>(&raw) { return v; }
    }
    let d = default_rules();
    let _ = save_rules_to(&p, &d);
    d
}
pub fn save_rules(rules: &[Rule]) -> Result<(), String> { save_rules_to(&rules_path(), rules) }
pub fn save_rules_to(path: &PathBuf, rules: &[Rule]) -> Result<(), String> {
    if let Some(p) = path.parent() { std::fs::create_dir_all(p).map_err(|e| e.to_string())?; }
    let raw = serde_json::to_string_pretty(rules).map_err(|e| e.to_string())?;
    std::fs::write(path, raw).map_err(|e| e.to_string())
}

/// 通配匹配：`*` 不跨 `/`，`**` 跨目录（`**/` 可匹配零层目录），`?` 匹配单个非 `/` 字符。
pub fn glob_match(pattern: &str, text: &str) -> bool {
    let p: Vec<char> = pattern.chars().collect();
    let t: Vec<char> = text.chars().collect();
    let mut memo = vec![vec![-1i8; t.len() + 1]; p.len() + 1];
    fn go(p: &[char], t: &[char], pi: usize, ti: usize, memo: &mut Vec<Vec<i8>>) -> bool {
        if memo[pi][ti] != -1 { return memo[pi][ti] == 1; }
        let res = if pi == p.len() {
            ti == t.len()
        } else if p[pi] == '*' {
            if pi + 1 < p.len() && p[pi + 1] == '*' {
                // `**` 吞掉任意字符（包括 /）
                let mut ok = go(p, t, pi + 2, ti, memo);
                if !ok && pi + 2 < p.len() && p[pi + 2] == '/' {
                    // `**/` 可以匹配零层目录
                    ok = go(p, t, pi + 3, ti, memo);
                }
                if !ok && ti < t.len() {
                    ok = go(p, t, pi, ti + 1, memo);
                }
                ok
            } else {
                // `*` 不跨 /
                let mut ok = go(p, t, pi + 1, ti, memo);
                if !ok && ti < t.len() && t[ti] != '/' {
                    ok = go(p, t, pi, ti + 1, memo);
                }
                ok
            }
        } else if p[pi] == '?' {
            ti < t.len() && t[ti] != '/' && go(p, t, pi + 1, ti + 1, memo)
        } else {
            ti < t.len() && p[pi] == t[ti] && go(p, t, pi + 1, ti + 1, memo)
        };
        memo[pi][ti] = if res { 1 } else { 0 };
        res
    }
    go(&p, &t, 0, 0, &mut memo)
}

pub fn normalize_path(raw: &str) -> String {
    let mut out: Vec<&str> = Vec::new();
    for part in raw.split('/') {
        match part {
            "" | "." => {}
            ".." => { out.pop(); }
            x => out.push(x),
        }
    }
    if raw.starts_with('/') { format!("/{}", out.join("/")) } else { out.join("/") }
}

#[derive(Clone, Debug)]
pub struct Decision {
    pub action: String,
    pub rule_id: Option<String>,
}

pub fn evaluate(rules: &[Rule], process_name: &str, exe_name: &str, path: &str, access: &str) -> Decision {
    for r in rules.iter().filter(|r| r.enabled) {
        let pm = r.process == "*" || glob_match(&r.process, process_name) || glob_match(&r.process, exe_name);
        if !pm { continue; }
        if !glob_match(&r.path, path) { continue; }
        let am = match r.access.as_str() { "read" => access == "read", "write" => access == "write", _ => true };
        if !am { continue; }
        return Decision { action: r.action.clone(), rule_id: Some(r.id.clone()) };
    }
    Decision { action: "allow".into(), rule_id: None }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn globs() {
        assert!(glob_match("**/secret*", "/tmp/a/secret.txt"));
        assert!(glob_match("**/secret*", "/tmp/secret.txt"));
        assert!(glob_match("/etc/shadow", "/etc/shadow"));
        assert!(!glob_match("/etc/shadow", "/etc/shadow.bak"));
        assert!(glob_match("*.txt", "a.txt"));
        assert!(!glob_match("*.txt", "dir/a.txt"));
        assert!(glob_match("/tmp/**/x", "/tmp/a/b/x"));
        assert!(glob_match("/tmp/**/x", "/tmp/x"));
    }
    #[test]
    fn rules_eval() {
        let rules = default_rules();
        let d = evaluate(&rules, "cat", "/usr/bin/cat", "/tmp/demo/secret.txt", "read");
        assert_eq!(d.action, "deny");
        let d = evaluate(&rules, "cat", "/usr/bin/cat", "/tmp/demo/public.txt", "read");
        assert_eq!(d.action, "allow");
    }
}