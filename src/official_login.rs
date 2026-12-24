//! 官方账号登录（纯原生 HTTP + GTK，不内嵌网页）：二维码扫码 + 手机号短信验证码。
//! 扫码协议对齐官方 doubao-cli 0.23.4 headless 登录：
//! GET /chat/ 建立匿名会话 → GET /passport/web/get_qrcode/ 取二维码 →
//! 低频轮询 /passport/web/check_qrconnect/ → confirmed 后跟随受信 redirect →
//! GET /passport/account/info/v2/ 核验登录账号。
use crate::dock;
use crate::dock::client::url_encode;
use base64::Engine;
use gtk::glib;
use gtk::prelude::*;
use serde_json::Value;
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const ORIGIN: &str = "https://www.doubao.com";
const NEXT: &str = "https://www.doubao.com";
const QR_PATH: &str = "/passport/web/get_qrcode/";
const CHECK_PATH: &str = "/passport/web/check_qrconnect/";
const ACCOUNT_PATH: &str = "/passport/account/info/v2/";
const CSRF_PATH: &str = "/passport/safe/csrf_token/";
const SEND_CODE_PATH: &str = "/passport/web/send_code/";
const SMS_LOGIN_PATH: &str = "/passport/web/sms_login/";
const USER_AGENT: &str = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";
const POLL_INTERVAL: Duration = Duration::from_millis(2000);

#[derive(Clone, Debug)]
pub struct QrLoginResult {
    pub user_id: String,
    pub nickname: String,
    pub cookie: String,
    pub query: String,
    pub device_id: String,
    pub web_id: String,
}

enum LoginEvent {
    QrReady {
        png: Vec<u8>,
        hint: String,
    },
    Status(String),
    Success(QrLoginResult),
    Error(String),
}

struct Client {
    agent: ureq::Agent,
    cookies: BTreeMap<String, String>,
    web_id: String,
    device_id: String,
}

fn rand53() -> String {
    use std::sync::atomic::AtomicU64;
    static SEQ: AtomicU64 = AtomicU64::new(0x9e3779b97f4a7c15);
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(0);
    let seq = SEQ.fetch_add(0x9e3779b97f4a7c15, Ordering::Relaxed);
    let mut x = nanos ^ seq.rotate_left(17) ^ 0x2545F4914F6CDD1D;
    x ^= x >> 12;
    x ^= x << 25;
    x ^= x >> 27;
    x = x.wrapping_mul(0x2545F4914F6CDD1D);
    // 1 .. 2^53-1，十进制稳定
    let v = (x & ((1u64 << 53) - 1)).max(1);
    v.to_string()
}

impl Client {
    fn new() -> Result<Self, String> {
        let mut cfg = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(20)))
            .http_status_as_error(false);
        let tls = ureq::tls::TlsConfig::builder()
            .root_certs(ureq::tls::RootCerts::PlatformVerifier)
            .build();
        cfg = cfg.tls_config(tls);
        let agent: ureq::Agent = cfg.build().into();
        Ok(Self {
            agent,
            cookies: BTreeMap::new(),
            web_id: rand53(),
            device_id: rand53(),
        })
    }

    fn cookie_header(&self) -> String {
        self.cookies.iter().map(|(k, v)| format!("{}={}", k, v)).collect::<Vec<_>>().join("; ")
    }

    fn csrf(&self) -> Option<&str> {
        self.cookies.get("passport_csrf_token").map(|s| s.as_str())
    }

    fn absorb_cookies(&mut self, resp: &ureq::http::Response<ureq::Body>) {
        for v in resp.headers().get_all("set-cookie") {
            let Ok(s) = v.to_str() else { continue };
            let Some(pair) = s.split(';').next() else { continue };
            let Some((k, val)) = pair.split_once('=') else { continue };
            let k = k.trim();
            let val = val.trim();
            if k.is_empty() { continue; }
            if val.is_empty() || val.eq_ignore_ascii_case("deleted") {
                self.cookies.remove(k);
            } else {
                self.cookies.insert(k.to_string(), val.to_string());
            }
        }
    }

    fn get(&mut self, url: &str) -> Result<(u16, Option<String>, String), String> {
        let mut req = self.agent.get(url)
            .header("User-Agent", USER_AGENT)
            .header("Accept", "application/json, text/plain, */*")
            .header("Accept-Language", "zh-CN,zh;q=0.9")
            .header("Referer", "https://www.doubao.com/chat/");
        let cookie = self.cookie_header();
        if !cookie.is_empty() { req = req.header("Cookie", &cookie); }
        if let Some(csrf) = self.csrf() { req = req.header("x-tt-passport-csrf-token", csrf); }
        let mut resp = req.call().map_err(|e| format!("连接官方登录服务失败：{}", e))?;
        let status = resp.status().as_u16();
        let location = resp.headers().get("location").and_then(|x| x.to_str().ok()).map(|s| s.to_string());
        self.absorb_cookies(&resp);
        let text = resp.body_mut().read_to_string().map_err(|e| format!("读取官方登录响应失败：{}", e))?;
        Ok((status, location, text))
    }

    fn url(&self, path: &str, passport: bool, extra: &[(&str, &str)]) -> String {
        let aid = if passport { "497858" } else { "1044603" };
        let mut pairs: Vec<(String, String)> = vec![
            ("aid".into(), aid.into()),
            ("device_platform".into(), "web".into()),
            ("samantha_web".into(), "1".into()),
            ("version_code".into(), "20800".into()),
            ("language".into(), "zh".into()),
            ("region".into(), "CN".into()),
            ("sys_region".into(), "CN".into()),
            ("web_id".into(), self.web_id.clone()),
            ("device_id".into(), self.device_id.clone()),
        ];
        if !passport {
            pairs.push(("pc_version".into(), "2.32.10".into()));
            pairs.push(("doubao_pc_version".into(), "2.32.10".into()));
        }
        for (k, v) in extra { pairs.push(((*k).to_string(), (*v).to_string())); }
        let qs = pairs.iter().map(|(k, v)| format!("{}={}", url_encode(k), url_encode(v))).collect::<Vec<_>>().join("&");
        format!("{}{}?{}", ORIGIN, path, qs)
    }

    fn json(&mut self, url: &str) -> Result<Value, String> {
        let (status, _, text) = self.get(url)?;
        if status >= 400 {
            return Err(format!("官方登录接口返回 HTTP {}：{}", status, text.chars().take(120).collect::<String>()));
        }
        let v: Value = serde_json::from_str(&text).map_err(|_| format!("官方登录接口返回了无效 JSON（HTTP {}）", status))?;
        Ok(v)
    }

    fn post_form(&mut self, url: &str, body: &str) -> Result<(u16, String), String> {
        let mut req = self.agent.post(url)
            .header("User-Agent", USER_AGENT)
            .header("Accept", "application/json, text/plain, */*")
            .header("Accept-Language", "zh-CN,zh;q=0.9")
            .header("Content-Type", "application/x-www-form-urlencoded; charset=UTF-8")
            .header("Referer", "https://www.doubao.com/chat/")
            .header("Origin", ORIGIN);
        let cookie = self.cookie_header();
        if !cookie.is_empty() { req = req.header("Cookie", &cookie); }
        if let Some(csrf) = self.csrf() { req = req.header("x-tt-passport-csrf-token", csrf); }
        let mut resp = req.send(body.as_bytes()).map_err(|e| format!("连接官方登录服务失败：{}", e))?;
        let status = resp.status().as_u16();
        self.absorb_cookies(&resp);
        let text = resp.body_mut().read_to_string().map_err(|e| format!("读取官方登录响应失败：{}", e))?;
        Ok((status, text))
    }

    fn start_phone_session(&mut self) -> Result<(), String> {
        self.bootstrap()?;
        let url = format!("{}{}?aid=497858&language=zh", ORIGIN, CSRF_PATH);
        let v = self.json(&url)?;
        let token = v.get("data").and_then(|x| x.get("passport_csrf_token")).and_then(|x| x.as_str()).unwrap_or("").to_string();
        if !token.is_empty() {
            self.cookies.insert("passport_csrf_token".into(), token);
        }
        if self.csrf().unwrap_or("").is_empty() {
            return Err("无法获取登录校验令牌，请稍后重试".into());
        }
        Ok(())
    }

    fn result_from_session(&mut self) -> Result<QrLoginResult, String> {
        if !self.cookies.contains_key("sessionid") && !self.cookies.contains_key("sessionid_ss") {
            let url = self.url("/chat/", true, &[]);
            let _ = self.get(&url);
        }
        if !self.cookies.contains_key("sessionid") && !self.cookies.contains_key("sessionid_ss") {
            return Err("登录成功但未获取到会话 Cookie，请重试".into());
        }
        let (uid, nickname) = self.account()?;
        let cookie = self.cookie_header();
        if cookie.is_empty() { return Err("登录完成但未获取到会话 Cookie".into()); }
        let query = format!(
            "aid=1044603&device_platform=web&samantha_web=1&pc_version=2.32.10&doubao_pc_version=2.32.10&version_code=20800&language=zh&region=CN&sys_region=CN&web_id={}&device_id={}",
            self.web_id, self.device_id
        );
        Ok(QrLoginResult {
            user_id: uid,
            nickname,
            cookie,
            query,
            device_id: self.device_id.clone(),
            web_id: self.web_id.clone(),
        })
    }

    fn response_data<'a>(payload: &'a Value, op: &str) -> Result<&'a serde_json::Map<String, Value>, String> {
        let data = payload.get("data").and_then(|x| x.as_object()).ok_or_else(|| format!("官方二维码{}响应缺少数据", op))?;
        let err = data.get("error_code").and_then(|x| x.as_i64())
            .or_else(|| payload.get("error_code").and_then(|x| x.as_i64())).unwrap_or(0);
        let captcha = data.get("captcha").and_then(|x| x.as_str()).unwrap_or("");
        if err != 0 || !captcha.is_empty() {
            let desc = data.get("description").and_then(|x| x.as_str())
                .or_else(|| payload.get("message").and_then(|x| x.as_str())).unwrap_or("");
            if err == 22 || !captcha.is_empty() {
                return Err("官方要求完成安全校验，请稍后重试或先在系统浏览器完成官方登录。".into());
            }
            return Err(format!("官方二维码{}失败（错误码 {}）{}", op, err, if desc.is_empty() { String::new() } else { format!("：{}", desc) }));
        }
        Ok(data)
    }

    fn bootstrap(&mut self) -> Result<(), String> {
        // 与官方 CLI 一致先访问站点建立匿名服务 Cookie（/ 会 302 到 /chat/）。
        let url = self.url("/chat/", true, &[]);
        let (status, loc, _) = self.get(&url)?;
        if status >= 400 { return Err(format!("访问豆包登录页失败（HTTP {}）", status)); }
        if let Some(l) = loc {
            if l.starts_with(ORIGIN) && l != url {
                let _ = self.get(&l);
            }
        }
        Ok(())
    }

    fn account(&mut self) -> Result<(String, String), String> {
        let url = self.url(ACCOUNT_PATH, true, &[]);
        let v = self.json(&url)?;
        let data = v.get("data").and_then(|x| x.as_object()).ok_or("核验登录账号失败：响应缺少账号数据")?;
        let err = data.get("error_code").and_then(|x| x.as_i64()).unwrap_or(0);
        if err != 0 { return Err(format!("核验登录账号失败（错误码 {}）", err)); }
        let uid = data.get("user_id_str").or_else(|| data.get("user_id"))
            .map(|x| match x { Value::String(s) => s.clone(), Value::Number(n) => n.to_string(), _ => String::new() })
            .unwrap_or_default();
        let visitor = data.get("is_visitor_account").and_then(|x| x.as_bool()).unwrap_or(false);
        if visitor || uid.is_empty() || !uid.chars().all(|c| c.is_ascii_digit()) || uid.starts_with('0') || uid.len() < 6 {
            return Err("扫码已完成，但官方未返回有效登录账号（可能尚未确认或会话已失效）".into());
        }
        let nickname = data.get("name").or_else(|| data.get("nickname")).or_else(|| data.get("screen_name"))
            .and_then(|x| x.as_str()).unwrap_or("").trim().to_string();
        Ok((uid, nickname))
    }
}

fn strip_copy_markup(s: &str) -> String {
    let mut out = String::new();
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '[' {
            let mut tag = String::new();
            for c2 in chars.by_ref() {
                if c2 == ']' { break; }
                tag.push(c2);
            }
            if tag.starts_with('/') || tag.starts_with("color") { continue; }
            out.push('['); out.push_str(&tag); out.push(']');
        } else {
            out.push(c);
        }
    }
    out.trim().to_string()
}

fn qr_hint(data: &serde_json::Map<String, Value>) -> String {
    let raw = data.get("copywriting").and_then(|x| x.as_str()).unwrap_or("");
    if let Ok(v) = serde_json::from_str::<Value>(raw) {
        let title = v.get("title").and_then(|x| x.as_str()).unwrap_or("");
        let desc = v.get("desc").and_then(|x| x.as_str()).unwrap_or("");
        let t = strip_copy_markup(title);
        let d = strip_copy_markup(desc);
        if !d.is_empty() || !t.is_empty() {
            return if t.is_empty() { d } else if d.is_empty() { t } else { format!("{}：{}", t, d) };
        }
    }
    "请打开官方豆包手机 App，扫描下方二维码并确认登录".into()
}

fn decode_qr_png(s: &str) -> Result<Vec<u8>, String> {
    let b64 = if let Some(rest) = s.strip_prefix("data:image/png;base64,") {
        rest
    } else if s.starts_with("data:image/") {
        s.split_once(',').map(|(_, r)| r).unwrap_or("")
    } else {
        return Err("官方返回的二维码不是可显示的 PNG 图片".into());
    };
    base64::engine::general_purpose::STANDARD.decode(b64.trim()).map_err(|e| format!("二维码图片解码失败：{}", e))
}

fn valid_redirect(raw: &str, base: &str) -> Result<String, String> {
    let s = raw.trim();
    let url = if s.starts_with("https://") {
        s.to_string()
    } else if s.starts_with('/') {
        format!("{}{}", ORIGIN, s)
    } else if s.starts_with("http://") {
        return Err("官方登录返回了不安全的非 HTTPS 重定向".into());
    } else {
        let prefix = base.rsplit_once('/').map(|(p, _)| p).unwrap_or(ORIGIN);
        format!("{}/{}", prefix.trim_end_matches('/'), s.trim_start_matches('/'))
    };
    let rest = url.strip_prefix("https://").ok_or("官方登录重定向不是 HTTPS 地址")?;
    let host = rest.split('/').next().unwrap_or("").split(':').next().unwrap_or("");
    if host != "www.doubao.com" && host != "doubao.com" {
        return Err("官方登录返回了豆包域名之外的重定向，已拒绝".into());
    }
    if rest.contains('@') { return Err("官方登录重定向包含非法用户信息".into()); }
    Ok(url)
}

fn redirect_target(v: &Value) -> Result<Option<String>, String> {
    let data = v.get("data").and_then(|x| x.as_object()).ok_or("官方确认响应缺少数据")?;
    let keys = ["redirect_url", "redirectUrl", "redirect", "url", "next"];
    let mut found: Vec<String> = Vec::new();
    for source in [Some(data), data.get("extra").and_then(|x| x.as_object())].into_iter().flatten() {
        for k in keys {
            if let Some(s) = source.get(k).and_then(|x| x.as_str()) {
                let t = s.trim();
                if !t.is_empty() && !found.iter().any(|x| x == t) { found.push(t.to_string()); }
            }
        }
    }
    if found.len() > 1 { return Err("官方确认响应包含多个不一致的重定向目标".into()); }
    Ok(found.into_iter().next())
}

fn follow_confirm(client: &mut Client, confirmed: &Value) -> Result<(), String> {
    let Some(first) = redirect_target(confirmed)? else { return Ok(()); };
    let mut url = valid_redirect(&first, ORIGIN)?;
    for _ in 0..5 {
        let (status, loc, _) = client.get(&url)?;
        if status >= 400 { return Err(format!("完成官方登录重定向失败（HTTP {}）", status)); }
        if !(300..400).contains(&status) { return Ok(()); }
        let loc = loc.ok_or("官方登录重定向缺少目标地址")?;
        url = valid_redirect(&loc, &url)?;
    }
    Err("官方登录重定向次数过多".into())
}

fn login_worker(tx: mpsc::Sender<LoginEvent>, stop: Arc<AtomicBool>) {
    let run = || -> Result<QrLoginResult, String> {
        let mut client = Client::new()?;
        if stop.load(Ordering::Relaxed) { return Err("已取消".into()); }
        client.bootstrap()?;
        let qr_url = client.url(QR_PATH, true, &[("next", NEXT)]);
        let issued = client.json(&qr_url)?;
        let data = Client::response_data(&issued, "获取")?;
        let token = data.get("token").and_then(|x| x.as_str()).unwrap_or("").to_string();
        if token.is_empty() { return Err("官方未返回二维码 token".into()); }
        let qr_raw = data.get("qrcode").and_then(|x| x.as_str()).unwrap_or("").to_string();
        let png = decode_qr_png(&qr_raw)?;
        let hint = qr_hint(data);
        let _ = tx.send(LoginEvent::QrReady { png, hint });
        let mut last_status = String::new();
        loop {
            if stop.load(Ordering::Relaxed) { return Err("已取消".into()); }
            std::thread::sleep(POLL_INTERVAL);
            if stop.load(Ordering::Relaxed) { return Err("已取消".into()); }
            let check_url = client.url(CHECK_PATH, true, &[("next", NEXT), ("token", &token)]);
            let payload = client.json(&check_url)?;
            let check = Client::response_data(&payload, "状态查询")?;
            let status = check.get("status").and_then(|x| x.as_str()).unwrap_or("");
            match status {
                "new" => {
                    if last_status != "new" { let _ = tx.send(LoginEvent::Status("等待扫码…".into())); last_status = "new".into(); }
                }
                "scanned" => {
                    if last_status != "scanned" { let _ = tx.send(LoginEvent::Status("已扫码，请在手机上确认登录…".into())); last_status = "scanned".into(); }
                }
                "confirmed" => {
                    let _ = tx.send(LoginEvent::Status("已确认，正在完成登录…".into()));
                    follow_confirm(&mut client, &payload)?;
                    let (uid, nickname) = client.account()?;
                    let cookie = client.cookie_header();
                    if cookie.is_empty() { return Err("登录完成但未获取到会话 Cookie".into()); }
                    let query = format!(
                        "aid=1044603&device_platform=web&samantha_web=1&pc_version=2.32.10&doubao_pc_version=2.32.10&version_code=20800&language=zh&region=CN&sys_region=CN&web_id={}&device_id={}",
                        client.web_id, client.device_id
                    );
                    return Ok(QrLoginResult { user_id: uid, nickname, cookie, query, device_id: client.device_id.clone(), web_id: client.web_id.clone() });
                }
                "expired" => return Err("二维码已过期，请点击「刷新二维码」重新获取".into()),
                "cancelled" | "canceled" | "rejected" => return Err("已在手机上取消登录".into()),
                other => return Err(format!("官方二维码状态异常：{}", if other.is_empty() { "未知" } else { other })),
            }
        }
    };
    if let Err(e) = run() {
        if !stop.load(Ordering::Relaxed) { let _ = tx.send(LoginEvent::Error(e)); }
    }
}

fn enc5(v: &str) -> String {
    let mut out = String::with_capacity(v.len() * 2);
    for b in v.as_bytes() {
        out.push_str(&format!("{:02x}", b ^ 5));
    }
    out
}

fn number_field(data: &serde_json::Map<String, Value>, key: &str) -> Option<u64> {
    data.get(key).and_then(|x| x.as_u64().or_else(|| x.as_str().and_then(|s| s.trim().parse::<u64>().ok())))
}

fn passport_data<'a>(payload: &'a Value, action: &str) -> Result<&'a serde_json::Map<String, Value>, String> {
    let data = payload.get("data").and_then(|x| x.as_object());
    let code = data.and_then(|d| d.get("error_code")).and_then(|x| x.as_i64())
        .or_else(|| payload.get("error_code").and_then(|x| x.as_i64()))
        .unwrap_or(-1);
    if code == 0 {
        return data.ok_or_else(|| format!("官方{}响应缺少数据", action));
    }
    let desc = data.and_then(|d| d.get("description")).and_then(|x| x.as_str()).filter(|s| !s.trim().is_empty())
        .or_else(|| data.and_then(|d| d.get("message")).and_then(|x| x.as_str()).filter(|s| !s.trim().is_empty()))
        .or_else(|| payload.get("message").and_then(|x| x.as_str()).filter(|s| !s.trim().is_empty()))
        .unwrap_or("").trim().to_string();
    let extra = match code {
        1206 => "，请稍后再试，不要连续点击发送".to_string(),
        1203 => "，请检查验证码是否填写正确或已过期".to_string(),
        2046 => "，官方要求完成新设备/身份验证，请先在官方豆包 App 或网页完成验证后再试".to_string(),
        _ => String::new(),
    };
    if desc.is_empty() {
        Err(format!("官方{}失败（错误码 {}）{}", action, code, extra))
    } else {
        Err(format!("官方{}失败（错误码 {}）：{}{}", action, code, desc, extra))
    }
}

/// 发送官方登录短信验证码；返回（提示文案, 官方建议的重发等待秒数）。
fn send_sms_code(client: &mut Client, phone: &str) -> Result<(String, u64), String> {
    if client.csrf().unwrap_or("").is_empty() {
        return Err("登录会话已失效，请关闭窗口后重新打开".into());
    }
    let full = format!("+86 {}", phone);
    let body = format!(
        "mix_mode=1&mobile={}&type={}&is6Digits=1&fixed_mix_mode=1",
        enc5(&full), enc5("24")
    );
    let url = format!("{}{}?aid=497858&language=zh&account_app_language=zh-CN&multi_login=1", ORIGIN, SEND_CODE_PATH);
    let (status, text) = client.post_form(&url, &body)?;
    if !(200..300).contains(&status) {
        return Err(format!("网络请求失败（HTTP {}），请稍后重试", status));
    }
    let payload: Value = serde_json::from_str(&text).map_err(|_| "短信接口返回异常，请稍后重试".to_string())?;
    let data = passport_data(&payload, "验证码发送")?;
    let retry = number_field(data, "retry_time")
        .or_else(|| payload.get("retry_time").and_then(|x| x.as_u64()))
        .unwrap_or(60)
        .clamp(30, 300);
    let desc = data.get("description").and_then(|x| x.as_str()).unwrap_or("").trim();
    let msg = if desc.is_empty() { "验证码已发送，请查收短信".to_string() } else { desc.to_string() };
    Ok((msg, retry))
}

/// 用手机号 + 短信验证码调用官方 passport 接口登录，并核验会话。
fn sms_login(client: &mut Client, phone: &str, sms_code: &str) -> Result<QrLoginResult, String> {
    if client.csrf().unwrap_or("").is_empty() {
        return Err("登录会话已失效，请关闭窗口后重新打开".into());
    }
    let full = format!("+86 {}", phone);
    let body = format!(
        "mix_mode=1&mobile={}&code={}&fixed_mix_mode=1",
        enc5(&full), enc5(sms_code)
    );
    let url = format!("{}{}?aid=497858&language=zh&account_app_language=zh-CN&multi_login=1", ORIGIN, SMS_LOGIN_PATH);
    let (status, text) = client.post_form(&url, &body)?;
    if !(200..300).contains(&status) {
        return Err(format!("网络请求失败（HTTP {}），请稍后重试", status));
    }
    let payload: Value = serde_json::from_str(&text).map_err(|_| "登录接口返回异常，请稍后重试".to_string())?;
    passport_data(&payload, "短信登录")?;
    let _ = follow_confirm(client, &payload);
    client.result_from_session()
}

enum PhoneCmd {
    SendCode(String),
    Login { phone: String, code: String },
    Stop,
}

enum PhoneEvent {
    CodeSent { message: String, retry_after: u64 },
    CodeFailed(String),
    LoginOk(QrLoginResult),
    LoginFailed(String),
}

fn phone_worker(rx: mpsc::Receiver<PhoneCmd>, tx: mpsc::Sender<PhoneEvent>) {
    let mut client: Option<Client> = None;
    while let Ok(cmd) = rx.recv() {
        match cmd {
            PhoneCmd::Stop => break,
            PhoneCmd::SendCode(phone) => {
                let res: Result<(String, u64), String> = (|| {
                    if client.is_none() {
                        let mut c = Client::new()?;
                        c.start_phone_session()?;
                        client = Some(c);
                    }
                    send_sms_code(client.as_mut().expect("phone client"), &phone)
                })();
                match res {
                    Ok((message, retry_after)) => { let _ = tx.send(PhoneEvent::CodeSent { message, retry_after }); }
                    Err(e) => { let _ = tx.send(PhoneEvent::CodeFailed(e)); }
                }
            }
            PhoneCmd::Login { phone, code } => {
                let res: Result<QrLoginResult, String> = (|| {
                    if client.is_none() {
                        let mut c = Client::new()?;
                        c.start_phone_session()?;
                        client = Some(c);
                    }
                    sms_login(client.as_mut().expect("phone client"), &phone, &code)
                })();
                match res {
                    Ok(r) => { let _ = tx.send(PhoneEvent::LoginOk(r)); }
                    Err(e) => { let _ = tx.send(PhoneEvent::LoginFailed(e)); }
                }
            }
        }
    }
}

/// 将官方登录成功后取得的 session 同步进「豆包驿站」账号池（直接写入，不再重复请求身份接口）。
pub fn sync_to_dock(res: &QrLoginResult) -> Result<String, String> {
    let mut query = BTreeMap::new();
    let pairs = [
        ("aid", "1044603"), ("device_platform", "web"), ("samantha_web", "1"),
        ("pc_version", "2.32.10"), ("doubao_pc_version", "2.32.10"), ("version_code", "20800"),
        ("language", "zh"), ("region", "CN"), ("sys_region", "CN"),
        ("web_id", res.web_id.as_str()), ("device_id", res.device_id.as_str()),
    ];
    for (k, v) in pairs { query.insert(k.to_string(), v.to_string()); }
    let name = if res.nickname.trim().is_empty() { format!("豆包账号 {}", res.user_id) } else { res.nickname.trim().to_string() };
    let handle = dock::global();
    let acc = handle.add_account_from_session(&name, &res.cookie, USER_AGENT, "", "https://www.doubao.com/chat/", query, &res.user_id, &res.nickname, "doubao");
    let _ = handle.add_activity("account", "success", "官方账号登录", &acc, &format!("官方账号登录成功（用户 {}）", res.user_id), "", "", None);
    Ok(acc.name)
}

fn pixbuf_from_png(png: &[u8], size: i32) -> Option<gdk_pixbuf::Pixbuf> {
    let img = image::load_from_memory(png).ok()?.to_rgba8();
    let (w, h) = img.dimensions();
    let data = glib::Bytes::from_owned(img.into_raw());
    let pb = gdk_pixbuf::Pixbuf::from_bytes(&data, gdk_pixbuf::Colorspace::Rgb, true, 8, w as i32, h as i32, (w * 4) as i32);
    pb.scale_simple(size, size, gdk_pixbuf::InterpType::Bilinear)
}


fn valid_phone(phone: &str) -> bool {
    let b = phone.as_bytes();
    b.len() == 11 && b[0] == b'1' && (b'3'..=b'9').contains(&b[1]) && b.iter().all(|c| c.is_ascii_digit())
}

/// 打开原生 GTK 官方登录对话框（二维码扫码 / 手机号短信验证码）；登录成功后回调 QrLoginResult。
pub fn open_dialog<F: Fn(QrLoginResult) + 'static>(parent: &gtk::Window, on_success: F) {
    let dlg = gtk::Window::new(gtk::WindowType::Toplevel);
    dlg.set_transient_for(Some(parent));
    dlg.set_modal(true);
    dlg.set_title("官方账号登录");
    dlg.set_decorated(false);
    dlg.set_default_size(540, 720);
    dlg.set_size_request(520, 690);
    dlg.set_position(gtk::WindowPosition::CenterOnParent);
    dlg.style_context().add_class("login-window");
    if parent.style_context().has_class("dark") {
        dlg.style_context().add_class("dark");
    }

    let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
    root.style_context().add_class("dialog-root");
    let header = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    header.style_context().add_class("dialog-header");
    header.set_size_request(-1, 46);
    let htitle = gtk::Label::new(Some("官方账号登录"));
    htitle.style_context().add_class("dialog-head-title");
    htitle.set_valign(gtk::Align::Center);
    header.pack_start(&htitle, false, false, 0);
    let hspacer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    hspacer.set_hexpand(true);
    header.pack_start(&hspacer, true, true, 0);
    let header_close = gtk::Button::new();
    header_close.set_relief(gtk::ReliefStyle::None);
    header_close.set_focus_on_click(false);
    header_close.style_context().add_class("dialog-close");
    header_close.add(&gtk::Label::new(Some("×")));
    header_close.set_valign(gtk::Align::Center);
    header.pack_end(&header_close, false, false, 0);
    root.pack_start(&header, false, false, 0);

    let body = gtk::Box::new(gtk::Orientation::Vertical, 0);
    body.set_margin_start(16);
    body.set_margin_end(16);
    body.set_margin_bottom(16);
    let panel = gtk::Box::new(gtk::Orientation::Vertical, 8);
    panel.style_context().add_class("login-panel");
    let area = gtk::Box::new(gtk::Orientation::Vertical, 8);
    area.set_halign(gtk::Align::Fill);
    area.set_hexpand(true);

    let title = gtk::Label::new(Some("登录豆包账号"));
    title.style_context().add_class("login-title");
    title.set_halign(gtk::Align::Start);
    title.set_margin_top(2);
    area.pack_start(&title, false, false, 0);
    let subtitle = gtk::Label::new(Some("纯原生登录 · 不内嵌网页、不打开浏览器"));
    subtitle.style_context().add_class("login-subtitle");
    subtitle.set_halign(gtk::Align::Start);
    area.pack_start(&subtitle, false, false, 0);

    let stack = gtk::Stack::new();
    stack.set_transition_type(gtk::StackTransitionType::Crossfade);
    stack.set_transition_duration(160);
    let tab_row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    tab_row.set_halign(gtk::Align::Start);
    tab_row.set_margin_top(10);
    tab_row.set_margin_bottom(4);
    let tab_qr = gtk::Button::with_label("▣ 二维码扫码登录");
    let tab_sms = gtk::Button::with_label("✆ 手机号验证码登录");
    tab_qr.style_context().add_class("login-tab");
    tab_sms.style_context().add_class("login-tab");
    tab_qr.style_context().add_class("active");
    tab_row.pack_start(&tab_qr, false, false, 0);
    tab_row.pack_start(&tab_sms, false, false, 0);
    area.pack_start(&tab_row, false, false, 0);

    // ---------------- 二维码扫码页 ----------------
    let qr_page = gtk::Box::new(gtk::Orientation::Vertical, 8);
    qr_page.style_context().add_class("login-card");
    qr_page.style_context().add_class("login-page");
    qr_page.set_margin_top(6);
    qr_page.set_margin_start(8);
    qr_page.set_margin_end(8);
    let qr_title = gtk::Label::new(Some("使用官方手机端扫码登录"));
    qr_title.set_markup("<span size='large' weight='bold'>使用官方手机端扫码登录</span>");
    qr_page.pack_start(&qr_title, false, false, 0);

    let hint = gtk::Label::new(Some("正在获取官方登录二维码…"));
    hint.set_line_wrap(true);
    hint.set_max_width_chars(42);
    hint.set_justify(gtk::Justification::Center);
    hint.set_halign(gtk::Align::Center);
    qr_page.pack_start(&hint, false, false, 0);

    let image = gtk::Image::new();
    image.set_size_request(220, 220);
    image.set_halign(gtk::Align::Center);
    image.set_margin_top(4);
    image.set_margin_bottom(4);
    qr_page.pack_start(&image, false, false, 0);

    let status = gtk::Label::new(Some("请稍候…"));
    status.set_line_wrap(true);
    status.set_max_width_chars(42);
    status.set_justify(gtk::Justification::Center);
    status.set_halign(gtk::Align::Center);
    qr_page.pack_start(&status, false, false, 0);

    let note = gtk::Label::new(Some("二维码由豆包官方登录接口实时生成，仅在本机显示；不会打开浏览器或加载网页。请在手机上确认后等待自动完成登录。"));
    note.set_line_wrap(true);
    note.set_max_width_chars(44);
    note.set_justify(gtk::Justification::Center);
    note.set_halign(gtk::Align::Center);
    note.set_opacity(0.62);
    qr_page.pack_start(&note, false, false, 0);

    let refresh = gtk::Button::with_label("刷新二维码");
    refresh.style_context().add_class("login-secondary");
    refresh.set_halign(gtk::Align::Center);
    refresh.set_margin_top(6);
    qr_page.pack_start(&refresh, false, false, 0);
    stack.add_named(&qr_page, "qr");

    // ---------------- 手机号验证码页 ----------------
    let sms_page = gtk::Box::new(gtk::Orientation::Vertical, 10);
    sms_page.style_context().add_class("login-card");
    sms_page.style_context().add_class("login-page");
    sms_page.set_margin_top(10);
    sms_page.set_margin_bottom(4);
    sms_page.set_margin_start(10);
    sms_page.set_margin_end(10);
    sms_page.set_halign(gtk::Align::Center);

    let sms_title = gtk::Label::new(Some("使用手机号 + 短信验证码登录"));
    sms_title.set_markup("<span size='large' weight='bold'>使用手机号 + 短信验证码登录</span>");
    sms_page.pack_start(&sms_title, false, false, 0);

    let sms_hint = gtk::Label::new(Some("验证码由豆包官方接口发送到本机手机号，登录成功后自动保存官方会话。"));
    sms_hint.set_line_wrap(true);
    sms_hint.set_max_width_chars(44);
    sms_hint.set_justify(gtk::Justification::Center);
    sms_hint.set_halign(gtk::Align::Center);
    sms_page.pack_start(&sms_hint, false, false, 0);

    let phone_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    phone_row.set_halign(gtk::Align::Center);
    phone_row.set_margin_top(6);
    let prefix = gtk::Label::new(Some("+86"));
    prefix.set_margin_start(4);
    let phone_entry = gtk::Entry::new();
    phone_entry.set_placeholder_text(Some("请输入 11 位手机号"));
    phone_entry.set_max_length(11);
    phone_entry.set_width_chars(22);
    phone_entry.set_input_purpose(gtk::InputPurpose::Digits);
    phone_entry.style_context().add_class("login-entry");
    phone_row.pack_start(&prefix, false, false, 0);
    phone_row.pack_start(&phone_entry, false, false, 0);
    sms_page.pack_start(&phone_row, false, false, 0);

    let code_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    code_row.set_halign(gtk::Align::Center);
    let code_entry = gtk::Entry::new();
    code_entry.set_placeholder_text(Some("请输入 6 位短信验证码"));
    code_entry.set_max_length(6);
    code_entry.set_width_chars(22);
    code_entry.set_input_purpose(gtk::InputPurpose::Digits);
    code_entry.style_context().add_class("login-entry");
    let send_btn = gtk::Button::with_label("获取验证码");
    send_btn.style_context().add_class("login-secondary");
    code_row.pack_start(&code_entry, false, false, 0);
    code_row.pack_start(&send_btn, false, false, 0);
    sms_page.pack_start(&code_row, false, false, 0);

    let login_btn = gtk::Button::with_label("登录官方账号");
    login_btn.style_context().add_class("login-primary");
    login_btn.set_halign(gtk::Align::Center);
    login_btn.set_size_request(300, 40);
    login_btn.set_margin_top(4);
    sms_page.pack_start(&login_btn, false, false, 0);

    let sms_status = gtk::Label::new(Some("输入手机号并获取短信验证码"));
    sms_status.set_line_wrap(true);
    sms_status.set_max_width_chars(44);
    sms_status.set_justify(gtk::Justification::Center);
    sms_status.set_halign(gtk::Align::Center);
    sms_page.pack_start(&sms_status, false, false, 0);

    let sms_note = gtk::Label::new(Some("说明：豆包官方账号体系暂不支持手机号+密码登录；本窗口提供官方实际支持的二维码扫码与手机号短信验证码两种原生登录方式。"));
    sms_note.set_line_wrap(true);
    sms_note.set_max_width_chars(46);
    sms_note.set_justify(gtk::Justification::Center);
    sms_note.set_halign(gtk::Align::Center);
    sms_note.set_opacity(0.62);
    sms_page.pack_start(&sms_note, false, false, 0);
    stack.add_named(&sms_page, "sms");

    area.pack_start(&stack, true, true, 0);

    let bottom = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    bottom.set_halign(gtk::Align::Center);
    let cancel = gtk::Button::with_label("关闭");
    cancel.style_context().add_class("login-link");
    bottom.pack_start(&cancel, false, false, 0);
    area.pack_start(&bottom, false, false, 0);
    panel.pack_start(&area, true, true, 0);
    body.pack_start(&panel, true, true, 0);
    root.pack_start(&body, true, true, 0);
    dlg.add(&root);

    let (phone_tx, phone_rx) = mpsc::channel::<PhoneCmd>();
    let (phone_evt_tx, phone_evt_rx) = mpsc::channel::<PhoneEvent>();
    std::thread::spawn(move || phone_worker(phone_rx, phone_evt_tx));
    let phone_evt_rx = Rc::new(RefCell::new(phone_evt_rx));

    #[derive(Default)]
    struct Active {
        stop: Option<Arc<AtomicBool>>,
        gen: u64,
    }
    let active = Rc::new(RefCell::new(Active::default()));
    let dialog_gen = Rc::new(Cell::new(0u64));
    let countdown_gen = Rc::new(Cell::new(0u64));
    let send_locked = Rc::new(Cell::new(false));
    let on_success: Rc<dyn Fn(QrLoginResult)> = Rc::new(on_success);

    let cleanup: Rc<dyn Fn()> = {
        let active = active.clone();
        let phone_tx = phone_tx.clone();
        let dialog_gen = dialog_gen.clone();
        let countdown_gen = countdown_gen.clone();
        Rc::new(move || {
            dialog_gen.set(dialog_gen.get() + 1);
            countdown_gen.set(countdown_gen.get() + 1);
            let mut a = active.borrow_mut();
            a.gen += 1;
            if let Some(old) = a.stop.take() { old.store(true, Ordering::Relaxed); }
            let _ = phone_tx.send(PhoneCmd::Stop);
        })
    };

    let stop_qr: Rc<dyn Fn()> = {
        let active = active.clone();
        Rc::new(move || {
            let mut a = active.borrow_mut();
            a.gen += 1;
            if let Some(old) = a.stop.take() { old.store(true, Ordering::Relaxed); }
        })
    };

    let qr_dialog_gen = dialog_gen.clone();
    let start_qr: Rc<dyn Fn()> = {
        let active = active.clone();
        let hint = hint.clone();
        let status = status.clone();
        let image = image.clone();
        let dlg = dlg.clone();
        let on_success = on_success.clone();
        let cleanup = cleanup.clone();
        let dialog_gen = qr_dialog_gen.clone();
        Rc::new(move || {
            let mut a = active.borrow_mut();
            if let Some(old) = a.stop.take() { old.store(true, Ordering::Relaxed); }
            a.gen += 1;
            let gen = a.gen;
            let stop = Arc::new(AtomicBool::new(false));
            a.stop = Some(stop.clone());
            drop(a);

            hint.set_text("正在获取官方登录二维码…");
            status.set_text("请稍候…");
            image.set_from_pixbuf(None);

            let (tx, rx) = mpsc::channel::<LoginEvent>();
            let stop_worker = stop.clone();
            std::thread::spawn(move || login_worker(tx, stop_worker));
            let rx = Rc::new(RefCell::new(rx));
            let image = image.clone();
            let hint = hint.clone();
            let status = status.clone();
            let active = active.clone();
            let on_success = on_success.clone();
            let cleanup = cleanup.clone();
            let dialog_gen = dialog_gen.clone();
            let gen0 = dialog_gen.get();
            let dlg_for_worker = dlg.clone();
            glib::timeout_add_local(Duration::from_millis(150), move || {
                if active.borrow().gen != gen || dialog_gen.get() != gen0 { return glib::ControlFlow::Break; }
                match rx.borrow_mut().try_recv() {
                    Ok(LoginEvent::QrReady { png, hint: h }) => {
                        hint.set_text(&h);
                        status.set_text("等待扫码…（请使用手机端扫描上方二维码）");
                        if let Some(pb) = pixbuf_from_png(&png, 220) {
                            image.set_from_pixbuf(Some(&pb));
                        } else {
                            status.set_text("二维码图片解码失败，请点击「刷新二维码」重试");
                        }
                        glib::ControlFlow::Continue
                    }
                    Ok(LoginEvent::Status(s)) => { status.set_text(&s); glib::ControlFlow::Continue }
                    Ok(LoginEvent::Success(res)) => {
                        status.set_text("登录成功，正在保存会话…");
                        cleanup();
                        on_success(res);
                        dlg_for_worker.close();
                        glib::ControlFlow::Break
                    }
                    Ok(LoginEvent::Error(e)) => {
                        if e == "__restart__" { return glib::ControlFlow::Break; }
                        status.set_text(&format!("登录未完成：{}", e));
                        hint.set_text("二维码不可用，请点击「刷新二维码」重试");
                        image.set_from_pixbuf(None);
                        glib::ControlFlow::Continue
                    }
                    Err(mpsc::TryRecvError::Empty) => glib::ControlFlow::Continue,
                    Err(mpsc::TryRecvError::Disconnected) => glib::ControlFlow::Break,
                }
            });
        })
    };

    // 手机号验证码：重发倒计时
    let begin_countdown: Rc<dyn Fn(u32)> = {
        let btn = send_btn.clone();
        let countdown_gen = countdown_gen.clone();
        let locked = send_locked.clone();
        Rc::new(move |secs: u32| {
            let secs = secs.max(1);
            let gen = countdown_gen.get() + 1;
            countdown_gen.set(gen);
            let remain = Rc::new(Cell::new(secs));
            locked.set(true);
            btn.set_sensitive(false);
            btn.set_label(&format!("重新发送（{}秒）", secs));
            let btn2 = btn.clone();
            let countdown_gen2 = countdown_gen.clone();
            let locked2 = locked.clone();
            glib::timeout_add_seconds_local(1, move || {
                if countdown_gen2.get() != gen { return glib::ControlFlow::Break; }
                let r = remain.get().saturating_sub(1);
                remain.set(r);
                if r == 0 {
                    locked2.set(false);
                    btn2.set_sensitive(true);
                    btn2.set_label("获取验证码");
                    glib::ControlFlow::Break
                } else {
                    btn2.set_label(&format!("重新发送（{}秒）", r));
                    glib::ControlFlow::Continue
                }
            });
        })
    };

    {
        let tx = phone_tx.clone();
        let phone_entry = phone_entry.clone();
        let send_btn = send_btn.clone();
        let login_btn = login_btn.clone();
        let sms_status = sms_status.clone();
        let locked = send_locked.clone();
        send_btn.clone().connect_clicked(move |_| {
            if locked.get() { return; }
            let phone = phone_entry.text().trim().to_string();
            if !valid_phone(&phone) {
                sms_status.set_text("请输入正确的 11 位手机号（中国大陆 +86）");
                return;
            }
            locked.set(true);
            send_btn.set_sensitive(false);
            send_btn.set_label("发送中…");
            login_btn.set_sensitive(false);
            sms_status.set_text("正在请求官方发送短信验证码…");
            let _ = tx.send(PhoneCmd::SendCode(phone));
        });
    }
    {
        let tx = phone_tx.clone();
        let phone_entry = phone_entry.clone();
        let code_entry = code_entry.clone();
        let login_btn2 = login_btn.clone();
        let sms_status = sms_status.clone();
        login_btn.connect_clicked(move |_| {
            let phone = phone_entry.text().trim().to_string();
            let code = code_entry.text().trim().to_string();
            if !valid_phone(&phone) {
                sms_status.set_text("请输入正确的 11 位手机号（中国大陆 +86）");
                return;
            }
            if code.len() != 6 || !code.chars().all(|c| c.is_ascii_digit()) {
                sms_status.set_text("请输入短信中的 6 位数字验证码");
                return;
            }
            login_btn2.set_sensitive(false);
            sms_status.set_text("正在调用官方接口登录，请稍候…");
            let _ = tx.send(PhoneCmd::Login { phone, code });
        });
    }

    // 手机号验证码登录事件轮询
    {
        let phone_evt_rx = phone_evt_rx.clone();
        let dialog_gen = dialog_gen.clone();
        let cleanup = cleanup.clone();
        let on_success = on_success.clone();
        let dlg = dlg.clone();
        let sms_status = sms_status.clone();
        let send_btn = send_btn.clone();
        let login_btn = login_btn.clone();
        let send_locked = send_locked.clone();
        let begin_countdown = begin_countdown.clone();
        let gen0 = dialog_gen.get();
        glib::timeout_add_local(Duration::from_millis(100), move || {
            if dialog_gen.get() != gen0 { return glib::ControlFlow::Break; }
            loop {
                match phone_evt_rx.borrow_mut().try_recv() {
                    Ok(PhoneEvent::CodeSent { message, retry_after }) => {
                        sms_status.set_text(&message);
                        login_btn.set_sensitive(true);
                        begin_countdown(retry_after as u32);
                    }
                    Ok(PhoneEvent::CodeFailed(e)) => {
                        send_locked.set(false);
                        send_btn.set_sensitive(true);
                        send_btn.set_label("获取验证码");
                        login_btn.set_sensitive(true);
                        sms_status.set_text(&format!("验证码发送失败：{}", e));
                    }
                    Ok(PhoneEvent::LoginOk(res)) => {
                        sms_status.set_text("登录成功，正在保存会话…");
                        cleanup();
                        on_success(res);
                        dlg.close();
                        return glib::ControlFlow::Break;
                    }
                    Ok(PhoneEvent::LoginFailed(e)) => {
                        login_btn.set_sensitive(true);
                        sms_status.set_text(&format!("登录未完成：{}", e));
                    }
                    Err(mpsc::TryRecvError::Empty) => break,
                    Err(mpsc::TryRecvError::Disconnected) => return glib::ControlFlow::Break,
                }
            }
            glib::ControlFlow::Continue
        });
    }

    {
        let stack2 = stack.clone();
        let tab_qr2 = tab_qr.clone();
        let tab_sms2 = tab_sms.clone();
        tab_qr.connect_clicked(move |_| {
            tab_qr2.style_context().add_class("active");
            tab_sms2.style_context().remove_class("active");
            stack2.set_visible_child_name("qr");
        });
    }
    {
        let stack2 = stack.clone();
        let tab_qr2 = tab_qr.clone();
        let tab_sms2 = tab_sms.clone();
        tab_sms.connect_clicked(move |_| {
            tab_sms2.style_context().add_class("active");
            tab_qr2.style_context().remove_class("active");
            stack2.set_visible_child_name("sms");
        });
    }
    {
        let start_qr = start_qr.clone();
        refresh.connect_clicked(move |_| start_qr());
    }
    {
        let stop_qr = stop_qr.clone();
        let start_qr = start_qr.clone();
        stack.connect_visible_child_name_notify(move |s| {
            if s.visible_child_name().as_deref() == Some("qr") {
                start_qr();
            } else {
                stop_qr();
            }
        });
    }
    {
        let cleanup1 = cleanup.clone();
        let dlg2 = dlg.clone();
        cancel.connect_clicked(move |_| {
            cleanup1();
            dlg2.close();
        });
        let cleanup2 = cleanup.clone();
        let dlg3 = dlg.clone();
        header_close.connect_clicked(move |_| {
            cleanup2();
            dlg3.close();
        });
    }
    {
        let cleanup = cleanup.clone();
        dlg.connect_delete_event(move |_, _| {
            cleanup();
            glib::Propagation::Proceed
        });
    }

    dlg.show_all();
    dlg.present();
    start_qr();
}
