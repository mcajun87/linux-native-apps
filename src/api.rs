//! GitHub REST API 客户端：ureq + 系统 TLS（Linux OpenSSL / Windows SChannel），全中文错误提示。
use serde_json::Value;
use std::io::Read;
use std::sync::Arc;
use std::time::Duration;

pub const UA: &str = "MacangNative/5.27 (Rust+egui)";

#[derive(Clone)]
pub struct Client {
    pub api: String,
    pub upload: String,
    pub token: String,
    pub timeout: u64,
}

pub fn friendly(code: u16, body: &str) -> String {
    let msg = serde_json::from_str::<Value>(body)
        .ok()
        .and_then(|v| v.get("message").and_then(|m| m.as_str()).map(|s| s.to_string()))
        .unwrap_or_default();
    let low = format!("{} {}", msg.to_lowercase(), body.to_lowercase());
    match code {
        401 => "令牌无效或已过期，请重新填写".into(),
        403 => {
            if low.contains("rate limit") {
                "当前网络已被 GitHub 限流，填写访问令牌后即可正常读取".into()
            } else {
                "没有权限执行该操作（私有仓库需要带 repo 权限的令牌）".into()
            }
        }
        404 => "找不到该资源（可能不存在，或令牌无权访问私有仓库）".into(),
        422 => {
            if body.contains("errors") {
                format!("提交内容未通过校验：{}", if msg.is_empty() { "请检查填写内容".into() } else { msg })
            } else {
                format!("提交内容未通过校验：{}", msg)
            }
        }
        409 => "仓库是空的，或当前操作存在冲突".into(),
        429 => "操作太频繁，请稍后再试".into(),
        _ => {
            if msg.is_empty() {
                format!("请求失败（HTTP {}）", code)
            } else {
                format!("请求失败（HTTP {}）：{}", code, msg)
            }
        }
    }
}

fn agent(timeout: u64) -> ureq::Agent {
    let connector = native_tls::TlsConnector::builder().build().expect("native-tls init");
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(15))
        .timeout_read(Duration::from_secs(timeout.max(5)))
        .user_agent(UA)
        .tls_connector(Arc::new(connector))
        .build()
}

impl Client {
    /// 原始请求：返回 (状态码, 响应头, 文本体)。只有网络层失败才返回 Err。
    pub fn raw(&self, method: &str, url: &str, body: Option<&Value>, accept: &str) -> Result<(u16, Vec<(String, String)>, String), String> {
        let a = agent(self.timeout);
        let mut req = a.request(method, url);
        req = req.set("Accept", accept);
        req = req.set("X-GitHub-Api-Version", "2022-11-28");
        if !self.token.is_empty() {
            req = req.set("Authorization", &format!("Bearer {}", self.token));
        }
        let result = match method {
            "GET" => req.call(),
            _ => match body {
                Some(b) => req.set("Content-Type", "application/json").send_string(&b.to_string()),
                None => req.send_string(""),
            },
        };
        match result {
            Ok(resp) => {
                let code = resp.status();
                let mut headers = Vec::new();
                for name in resp.headers_names() {
                    if let Some(v) = resp.header(&name) {
                        headers.push((name.to_lowercase(), v.to_string()));
                    }
                }
                let mut buf = String::new();
                let _ = resp.into_reader().take(8 * 1024 * 1024).read_to_string(&mut buf);
                Ok((code, headers, buf))
            }
            Err(ureq::Error::Status(code, resp)) => {
                let mut headers = Vec::new();
                for name in resp.headers_names() {
                    if let Some(v) = resp.header(&name) {
                        headers.push((name.to_lowercase(), v.to_string()));
                    }
                }
                let text = resp.into_string().unwrap_or_default();
                Ok((code, headers, text))
            }
            Err(e) => Err(format!("连接失败：{e}（检查网络，或在「我的 → 接口与网络」里更换镜像）")),
        }
    }

    pub fn abs_url(&self, path: &str) -> String {
        if path.starts_with("http://") || path.starts_with("https://") {
            path.to_string()
        } else if path.starts_with('/') {
            format!("{}{}", self.api, path)
        } else {
            format!("{}/{}", self.api, path)
        }
    }

    /// 请求并解析 JSON；非 2xx 返回中文错误。
    pub fn json(&self, method: &str, path: &str, body: Option<&Value>) -> Result<Value, String> {
        let url = self.abs_url(path);
        let (code, _h, text) = self.raw(method, &url, body, "application/vnd.github+json")?;
        if (200..300).contains(&code) {
            if text.trim().is_empty() {
                Ok(Value::Null)
            } else {
                Ok(serde_json::from_str(&text).unwrap_or(Value::String(text)))
            }
        } else {
            Err(friendly(code, &text))
        }
    }

    pub fn get(&self, path: &str) -> Result<Value, String> {
        self.json("GET", path, None)
    }

    /// 拉取当前账号仓库（最多 5 页、500 个）
    pub fn all_repos(&self) -> Result<Value, String> {
        let mut out = Vec::new();
        for page in 1..=5 {
            let v = self.get(&format!("/user/repos?per_page=100&page={}&sort=updated&affiliation=owner,collaborator", page))?;
            let arr = v.as_array().cloned().unwrap_or_default();
            let n = arr.len();
            out.extend(arr);
            if n < 100 {
                break;
            }
        }
        Ok(Value::Array(out))
    }

    /// 上传二进制文件到 uploads.github.com（Release 附件等）
    pub fn upload_bytes(&self, url: &str, data: &[u8], content_type: &str) -> Result<Value, String> {
        let a = agent(self.timeout.max(60));
        let mut req = a.post(url).set("Accept", "application/vnd.github+json").set("Content-Type", content_type);
        if !self.token.is_empty() {
            req = req.set("Authorization", &format!("Bearer {}", self.token));
        }
        match req.send_bytes(data) {
            Ok(mut r) => {
                let mut t = String::new();
                let _ = r.into_reader().read_to_string(&mut t);
                Ok(serde_json::from_str(&t).unwrap_or(Value::Null))
            }
            Err(ureq::Error::Status(code, r)) => Err(friendly(code, &r.into_string().unwrap_or_default())),
            Err(e) => Err(format!("上传失败：{e}")),
        }
    }
}

pub fn b64_encode(data: &[u8]) -> String {
    use base64::Engine;
    base64::engine::general_purpose::STANDARD.encode(data)
}

pub fn b64_decode(s: &str) -> Option<Vec<u8>> {
    use base64::Engine;
    let clean: String = s.chars().filter(|c| !c.is_whitespace()).collect();
    base64::engine::general_purpose::STANDARD.decode(clean).ok()
}

/// 对路径的每一段做 URL 编码（保留 /）
pub fn enc_path(path: &str) -> String {
    path.split('/')
        .map(|seg| percent_encoding::utf8_percent_encode(seg, percent_encoding::NON_ALPHANUMERIC).to_string())
        .collect::<Vec<_>>()
        .join("/")
}

pub fn enc_query(s: &str) -> String {
    percent_encoding::utf8_percent_encode(s, percent_encoding::NON_ALPHANUMERIC).to_string()
}

// ---------- 值读取小工具 ----------
pub fn s(v: &Value, k: &str) -> String {
    match v.get(k) {
        Some(Value::String(x)) => x.clone(),
        Some(Value::Number(n)) => n.to_string(),
        Some(Value::Bool(b)) => b.to_string(),
        _ => String::new(),
    }
}
pub fn or_null(v: &Value, k: &str) -> String {
    match v.get(k) {
        Some(Value::String(x)) => x.clone(),
        _ => String::new(),
    }
}
pub fn i(v: &Value, k: &str) -> i64 {
    match v.get(k) {
        Some(Value::Number(n)) => n.as_i64().unwrap_or(0),
        Some(Value::String(x)) => x.parse().unwrap_or(0),
        _ => 0,
    }
}
pub fn b(v: &Value, k: &str) -> bool {
    v.get(k).and_then(|x| x.as_bool()).unwrap_or(false)
}
pub fn arr(v: &Value, k: &str) -> Vec<Value> {
    v.get(k).and_then(|x| x.as_array()).cloned().unwrap_or_default()
}
