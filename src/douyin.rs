//! 抖音 Web 匿名客户端：移植 MyDouyin internal/dy 的 a_bogus 签名、ttwid 匿名设备注册与 feed/search 解析。
use serde_json::Value;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub const DY_UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0.0.0 Safari/537.36";
const BASE_QUERY: &str = "device_platform=webapp&aid=6383&channel=channel_pc_web&pc_client_type=1&version_code=190500&version_name=19.5.0&cookie_enabled=true&screen_width=1920&screen_height=1080&browser_language=zh-CN&browser_platform=Win32&browser_name=Chrome&browser_version=130.0.0.0&browser_online=true&engine_name=Blink&engine_version=130.0.0.0&os_name=Windows&os_version=10&cpu_core_num=8&device_memory=8&platform=PC";

#[derive(Clone, Debug, Default)]
pub struct DyVideo {
    pub id: String, pub desc: String, pub author: String, pub author_id: String,
    pub avatar: String, pub cover: String, pub poster: String,
    pub play_urls: Vec<String>, pub duration_ms: u64,
    pub likes: u64, pub comments: u64, pub collects: u64, pub shares: u64,
    pub created: i64,
}
impl DyVideo {
    pub fn duration(&self) -> f64 { self.duration_ms as f64 / 1000.0 }
    pub fn date_label(&self) -> String {
        if self.created <= 0 { return String::new(); }
        let d = chrono::DateTime::from_timestamp(self.created, 0).unwrap_or_default();
        format!("{}月{}日", d.month(), d.day())
    }
}
use chrono::Datelike;

fn agent() -> &'static ureq::Agent {
    static AG: OnceLock<ureq::Agent> = OnceLock::new();
    AG.get_or_init(|| {
        let mut b = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(22)))
            .timeout_connect(Some(Duration::from_secs(8)))
            .timeout_recv_response(Some(Duration::from_secs(14)))
            .timeout_recv_body(Some(Duration::from_secs(18)))
            .http_status_as_error(false)
            .user_agent(DY_UA);
        if let Ok(pem) = std::fs::read("/etc/ssl/certs/ca-certificates.crt") {
            let text = String::from_utf8_lossy(&pem);
            let mut certs: Vec<ureq::tls::Certificate<'static>> = Vec::new();
            let mut cur = String::new(); let mut inside = false;
            for line in text.lines() {
                if line.contains("BEGIN CERTIFICATE") { inside = true; cur.clear(); cur.push_str(line); cur.push('\n'); }
                else if inside { cur.push_str(line); cur.push('\n'); if line.contains("END CERTIFICATE") { if let Ok(c) = ureq::tls::Certificate::from_pem(cur.as_bytes()) { certs.push(c); } inside = false; } }
            }
            if !certs.is_empty() {
                let roots = ureq::tls::RootCerts::new_with_certs(&certs);
                b = b.tls_config(ureq::tls::TlsConfig::builder().root_certs(roots).build());
            }
        }
        b.build().into()
    })
}

fn rng_alnum(n: usize) -> String {
    const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";
    let mut s = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos() as u64;
    let mut out = String::with_capacity(n);
    for _ in 0..n { s ^= s << 13; s ^= s >> 7; s ^= s << 17; out.push(A[(s % A.len() as u64) as usize] as char); }
    out
}
fn base36(mut v: u64) -> String {
    const D: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    let mut out = Vec::new();
    if v == 0 { return "0".into(); }
    while v > 0 { out.push(D[(v % 36) as usize]); v /= 36; }
    out.reverse(); String::from_utf8_lossy(&out).into_owned()
}

static TTWID: OnceLock<Mutex<Option<String>>> = OnceLock::new();
fn ttwid_cookie() -> Result<String, String> {
    let m = TTWID.get_or_init(|| Mutex::new(None));
    if let Some(c) = m.lock().unwrap().clone() { return Ok(c); }
    let body = r#"{"region":"cn","aid":1768,"needFid":false,"service":"www.ixigua.com","migrate_info":{"ticket":"","source":"node"},"cbUrlProtocol":"https","union":true}"#;
    let mut ck = String::new();
    let mut last_err = String::new();
    for attempt in 0..3 {
        if attempt > 0 { std::thread::sleep(Duration::from_millis(450 * attempt as u64)); }
        match agent().post("https://ttwid.bytedance.com/ttwid/union/register/")
            .header("Content-Type", "application/json").send(body) {
            Ok(resp) => {
                for (name, val) in resp.headers() {
                    if name.as_str().eq_ignore_ascii_case("set-cookie") {
                        if let Ok(s) = val.to_str() {
                            for part in s.split(';') {
                                let p = part.trim();
                                if let Some(v) = p.strip_prefix("ttwid=") { if !v.is_empty() { ck = format!("ttwid={v}"); } }
                            }
                        }
                    }
                }
                if !ck.is_empty() { break; }
                last_err = "ttwid 响应未包含设备 Cookie".into();
            }
            Err(e) => { last_err = format!("ttwid 注册失败：{e}"); }
        }
    }
    if ck.is_empty() { return Err(last_err); }
    *m.lock().unwrap() = Some(ck.clone());
    Ok(ck)
}

fn api_get(path: &str, extra: &str) -> Result<Value, String> {
    let cookie = ttwid_cookie()?;
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis();
    let fp = format!("verify_{}_{}_{}_{}_{}_{}", base36(now as u64), rng_alnum(8), rng_alnum(4), rng_alnum(4), rng_alnum(4), rng_alnum(12));
    let ms = rng_alnum(107);
    let mut q = format!("{}&verifyFp={}&fp={}&{}&msToken={}", BASE_QUERY, fp, fp, extra, ms);
    let sig = crate::sign::sign(DY_UA, &q, "");
    q.push_str("&a_bogus=");
    q.push_str(&sig.replace('+', "%2B").replace('/', "%2F").replace('=', "%3D"));
    let url = format!("https://www.douyin.com{}?{}", path, q);
    let resp = agent().get(&url).header("Referer", "https://www.douyin.com/").header("Cookie", &cookie).call().map_err(|e| format!("网络请求失败：{e}"))?;
    let st = resp.status().as_u16();
    let mut resp = resp;
    let body = resp.body_mut().with_config().limit(16 * 1024 * 1024).read_to_vec().map_err(|e| format!("读取响应失败：{e}"))?;
    if st != 200 { return Err(format!("接口 HTTP {st}")); }
    if body.is_empty() { return Err("空响应（签名或登录校验被拒绝）".into()); }
    let v: Value = serde_json::from_slice(&body).map_err(|e| format!("解析 JSON 失败：{e}"))?;
    let code = v.get("status_code").and_then(|x| x.as_i64()).unwrap_or(0);
    if code != 0 { return Err(if code == 2483 { "搜索需要登录抖音账号".into() } else { format!("接口状态 {code}") }); }
    Ok(v)
}

fn u64_of(v: Option<&Value>) -> u64 { v.and_then(|x| x.as_u64().or_else(|| x.as_str().and_then(|s| s.parse().ok()))).unwrap_or(0) }
fn str_of(v: Option<&Value>) -> String { v.and_then(|x| x.as_str()).unwrap_or("").to_string() }

fn parse_video(v: &Value) -> Option<DyVideo> {
    let id = str_of(v.get("aweme_id"));
    if id.is_empty() { return None; }
    let video = v.get("video")?;
    let pa = video.get("play_addr")?;
    let mut urls: Vec<String> = pa.get("url_list").and_then(|x| x.as_array()).map(|a| a.iter().filter_map(|u| u.as_str().map(|s| s.to_string())).collect()).unwrap_or_default();
    // 优先使用 www.douyin.com/aweme/v1/play 回退端点（CDN 直链在部分网络环境会 403）
    urls.sort_by_key(|u| if u.contains("/aweme/v1/play/") { 0 } else if u.contains("v26-web") { 2 } else { 1 });
    if urls.is_empty() { return None; }
    let cover = video.pointer("/cover/url_list/0").and_then(|x| x.as_str()).unwrap_or("").to_string();
    let poster = video.pointer("/origin_cover/url_list/0").and_then(|x| x.as_str()).unwrap_or(&cover).to_string();
    let author_obj = v.get("author");
    let st = v.get("statistics");
    Some(DyVideo {
        id,
        desc: str_of(v.get("desc")),
        author: str_of(author_obj.and_then(|a| a.get("nickname"))),
        author_id: str_of(author_obj.and_then(|a| a.get("sec_uid"))),
        avatar: str_of(author_obj.and_then(|a| a.pointer("/avatar_thumb/url_list/0"))),
        cover: if cover.is_empty() { poster.clone() } else { cover },
        poster,
        play_urls: urls,
        duration_ms: u64_of(video.get("duration")),
        likes: u64_of(st.and_then(|s| s.get("digg_count"))),
        comments: u64_of(st.and_then(|s| s.get("comment_count"))),
        collects: u64_of(st.and_then(|s| s.get("collect_count"))),
        shares: u64_of(st.and_then(|s| s.get("share_count"))),
        created: v.get("create_time").and_then(|x| x.as_i64()).or_else(|| v.get("create_time").and_then(|x| x.as_str().and_then(|s| s.parse().ok()))).unwrap_or(0),
    })
}

pub fn feed(refresh_index: u32) -> Result<Vec<DyVideo>, String> {
    let extra = format!("count=10&refresh_index={}&video_type_select=1&aweme_pc_rec_raw_data=%7B%7D&globalwid=&pull_type=0", refresh_index);
    let v = api_get("/aweme/v1/web/tab/feed/", &extra)?;
    let list = v.get("aweme_list").and_then(|x| x.as_array()).cloned().unwrap_or_default();
    Ok(list.iter().filter_map(parse_video).collect())
}

pub fn search_videos(keyword: &str, offset: u32) -> Result<Vec<DyVideo>, String> {
    let enc = urlencode(keyword);
    let extra = format!("search_channel=aweme_video_web&keyword={}&search_source=normal_search&query_correct_type=1&is_filter_search=0&offset={}&count=10", enc, offset);
    let v = api_get("/aweme/v1/web/search/item/", &extra)?;
    let data = v.get("data").and_then(|x| x.as_array()).cloned().unwrap_or_default();
    let mut out = Vec::new();
    for e in data {
        if let Some(av) = e.get("aweme_info").and_then(parse_video) { out.push(av); }
        if let Some(arr) = e.get("aweme_list").and_then(|x| x.as_array()) { for a in arr { if let Some(av) = parse_video(a) { out.push(av); } } }
    }
    Ok(out)
}

pub fn urlencode(s: &str) -> String {
    let mut out = String::new();
    for b in s.as_bytes() {
        if b.is_ascii_alphanumeric() || matches!(*b, b'-' | b'_' | b'.' | b'~') { out.push(*b as char); }
        else { out.push_str(&format!("%{:02X}", b)); }
    }
    out
}

pub fn fmt_count(n: u64) -> String {
    if n >= 100_000_000 { format!("{:.1}亿", n as f64 / 100_000_000.0) }
    else if n >= 10_000 { let x = n as f64 / 10_000.0; if x >= 100.0 { format!("{:.0}万", x) } else { format!("{:.1}万", x) } }
    else { n.to_string() }
}
