//! 网络层：按 Jvideo 源码（internal/bili、internal/netease）移植真实匿名接口。
use serde_json::Value;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};
use ureq::ResponseExt;

pub const UA: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";
const BILI_REF: &str = "https://www.bilibili.com/";
const NE_REF: &str = "https://music.163.com/";

fn agent() -> &'static ureq::Agent {
    static AG: OnceLock<ureq::Agent> = OnceLock::new();
    AG.get_or_init(|| {
        let mut b = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(25)))
            .timeout_connect(Some(Duration::from_secs(6)))
            .timeout_recv_response(Some(Duration::from_secs(12)))
            .timeout_recv_body(Some(Duration::from_secs(15)))
            .http_status_as_error(false)
            .user_agent(UA);
        // 信任本机系统证书库（兼容企业/代理根证书；普通桌面即系统根证书）
        if let Ok(pem) = std::fs::read("/etc/ssl/certs/ca-certificates.crt") {
            let text = String::from_utf8_lossy(&pem);
            let mut certs: Vec<ureq::tls::Certificate<'static>> = Vec::new();
            let mut cur = String::new();
            let mut inside = false;
            for line in text.lines() {
                if line.contains("BEGIN CERTIFICATE") { inside = true; cur.clear(); cur.push_str(line); cur.push('\n'); }
                else if inside {
                    cur.push_str(line); cur.push('\n');
                    if line.contains("END CERTIFICATE") {
                        if let Ok(c) = ureq::tls::Certificate::from_pem(cur.as_bytes()) { certs.push(c); }
                        inside = false;
                    }
                }
            }
            if !certs.is_empty() {
                let roots = ureq::tls::RootCerts::new_with_certs(&certs);
                b = b.tls_config(ureq::tls::TlsConfig::builder().root_certs(roots).build());
            }
        }
        b.build().into()
    })
}

fn http_text(url: &str, referer: &str, cookie: Option<&str>) -> Result<String, String> {
    let mut req = agent().get(url).header("Referer", referer).header("Accept", "application/json, text/plain, */*");
    if let Some(c) = cookie { req = req.header("Cookie", c); }
    let mut resp = req.call().map_err(|e| format!("网络请求失败：{e}"))?;
    let status = resp.status().as_u16();
    let text = resp.body_mut().read_to_string().map_err(|e| format!("读取响应失败：{e}"))?;
    if status >= 400 { return Err(format!("HTTP {status}")); }
    Ok(text)
}

fn http_json(url: &str, referer: &str, cookie: Option<&str>) -> Result<Value, String> {
    let text = http_text(url, referer, cookie)?;
    serde_json::from_str(&text).map_err(|_| format!("接口返回非 JSON：{}", text.chars().take(80).collect::<String>()))
}

// ============================== 统一卡片模型 ==============================

#[derive(Clone, Debug, PartialEq)]
pub enum CardStyle { Poster, Landscape, Book, LocalVideo }
#[derive(Clone, Debug)]
pub enum CardAction {
    Pgc { season_id: u64 },
    Ugc { bvid: String, cid: u64, title: String, author: String, cover: String, duration: u32 },
    Episode { ep_id: u64, cid: u64, title: String, season_title: String, cover: String, duration: u32 },
    Song { index: usize },
    Book { index: usize },
    LocalVideo { index: usize },
    DyVideo { index: usize },
    HgSeries { index: usize },
}
#[derive(Clone, Debug)]
pub struct CardItem {
    pub title: String,
    pub subtitle: String,
    pub cover: String,
    pub badge: String,      // 右上角角标（大会员/独家）
    pub score: String,      // 右下角评分（B站）
    pub extra: String,      // 底部信息（全8话 / 播放量 / 集数）
    pub style: CardStyle,
    pub action: CardAction,
    pub tint: u32,          // 本地生成封面色相
    pub duration: u32,
    pub desc: String,
}

impl CardItem {
    pub fn blank(title: &str) -> Self {
        CardItem { title: title.into(), subtitle: String::new(), cover: String::new(), badge: String::new(), score: String::new(), extra: String::new(), style: CardStyle::Poster, action: CardAction::Pgc { season_id: 0 }, tint: 0, duration: 0, desc: String::new() }
    }
}

pub fn html_strip(s: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    for ch in s.chars() {
        match ch { '<' => in_tag = true, '>' => in_tag = false, _ if !in_tag => out.push(ch), _ => {} }
    }
    out.replace("&amp;", "&").replace("&quot;", "\"").replace("&#39;", "'").replace("&lt;", "<").replace("&gt;", ">")
}

pub fn norm_pic(s: &str) -> String {
    if s.starts_with("//") { format!("https:{s}") } else if s.starts_with("http://") { s.replacen("http://", "https://", 1) } else { s.to_string() }
}

pub fn fmt_count(n: u64) -> String {
    if n >= 100_000_000 { format!("{:.1}亿", n as f64 / 100_000_000.0) }
    else if n >= 10_000 { format!("{:.1}万", n as f64 / 10_000.0) }
    else { n.to_string() }
}

pub fn fmt_duration(sec: u32) -> String {
    let (h, m, s) = (sec / 3600, (sec % 3600) / 60, sec % 60);
    if h > 0 { format!("{h}:{m:02}:{s:02}") } else { format!("{m:02}:{s:02}") }
}

fn parse_bili_duration(s: &str) -> u32 {
    let parts: Vec<u32> = s.split(':').filter_map(|x| x.trim().parse().ok()).collect();
    match parts.as_slice() { [a, b] => a * 60 + b, [a, b, c] => a * 3600 + b * 60 + c, _ => 0 }
}

// ============================== Bilibili ==============================

/// WBI 签名（internal/bili/wbi.go）
const WBI_TAB: [usize; 32] = [46,47,18,2,53,8,23,32,15,50,10,31,58,3,45,35,27,43,5,49,33,9,42,19,29,28,14,39,12,38,41,13];

struct BiliSession { cookie: String, mixin_key: String, at: Instant }
static BILI_SESSION: OnceLock<Mutex<Option<BiliSession>>> = OnceLock::new();

fn encode_component(s: &str) -> String {
    let mut out = String::new();
    for b in s.as_bytes() {
        match *b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(*b as char),
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

fn fetch_bili_session() -> Result<(String, String), String> {
    let spi = http_json("https://api.bilibili.com/x/frontend/finger/spi", BILI_REF, None)?;
    let b3 = spi.pointer("/data/b_3").and_then(|v| v.as_str()).unwrap_or("");
    let b4 = spi.pointer("/data/b_4").and_then(|v| v.as_str()).unwrap_or("");
    let cookie = format!("buvid3={b3}; buvid4={b4}");
    let nav = http_json("https://api.bilibili.com/x/web-interface/nav", BILI_REF, Some(&cookie))?;
    let img = nav.pointer("/data/wbi_img/img_url").and_then(|v| v.as_str()).unwrap_or("");
    let sub = nav.pointer("/data/wbi_img/sub_url").and_then(|v| v.as_str()).unwrap_or("");
    let key_part = |u: &str| u.rsplit('/').next().unwrap_or("").split('.').next().unwrap_or("").to_string();
    let raw = format!("{}{}", key_part(img), key_part(sub));
    let mixin: String = WBI_TAB.iter().filter_map(|&i| raw.chars().nth(i)).collect();
    if mixin.len() != 32 { return Err("获取 B 站 WBI 密钥失败".into()); }
    Ok((cookie, mixin))
}

fn bili_session() -> Result<(String, String), String> {
    let lock = BILI_SESSION.get_or_init(|| Mutex::new(None));
    let mut g = lock.lock().unwrap();
    if let Some(s) = g.as_ref() {
        if s.at.elapsed() < Duration::from_secs(12 * 3600) { return Ok((s.cookie.clone(), s.mixin_key.clone())); }
    }
    let (cookie, mixin_key) = fetch_bili_session()?;
    *g = Some(BiliSession { cookie: cookie.clone(), mixin_key: mixin_key.clone(), at: Instant::now() });
    Ok((cookie, mixin_key))
}

fn wbi_sign(params: &[(&str, String)], mixin_key: &str) -> String {
    use md5::{Md5, Digest};
    let mut map: Vec<(String, String)> = params.iter().map(|(k, v)| {
        let clean: String = v.chars().filter(|c| !"!'()*".contains(*c)).collect();
        (k.to_string(), clean)
    }).collect();
    let wts = chrono::Utc::now().timestamp();
    map.push(("wts".into(), wts.to_string()));
    map.sort_by(|a, b| a.0.cmp(&b.0));
    let query = map.iter().map(|(k, v)| format!("{}={}", encode_component(k), encode_component(v))).collect::<Vec<_>>().join("&");
    let mut h = Md5::new(); h.update(query.as_bytes()); h.update(mixin_key.as_bytes());
    let w_rid = h.finalize().iter().map(|b| format!("{b:02x}")).collect::<String>();
    format!("{query}&w_rid={w_rid}")
}

/// 番剧索引（internal/bili/pgc.go PGCIndexFiltered）
pub fn bili_pgc_index(season_type: u32, page: u32) -> Result<(Vec<CardItem>, bool), String> {
    let url = format!("https://api.bilibili.com/pgc/season/index/result?season_type={st}&st={st}&type=1&pagesize=20&page={page}&order=3&sort=0&is_finish=-1", st = season_type);
    let v = http_json(&url, BILI_REF, None)?;
    if v.get("code").and_then(|x| x.as_i64()).unwrap_or(-1) != 0 { return Err(format!("B 站番剧索引错误：{}", v.get("message").and_then(|x| x.as_str()).unwrap_or("未知"))); }
    let data = v.get("data").cloned().unwrap_or(Value::Null);
    let has_next = data.get("has_next").and_then(|x| x.as_i64()).unwrap_or(0) != 0;
    let mut items = Vec::new();
    if let Some(list) = data.get("list").and_then(|x| x.as_array()) {
        for it in list {
            let sid = it.get("season_id").and_then(|x| x.as_u64()).or_else(|| it.get("season_id").and_then(|x| x.as_str()).and_then(|s| s.parse().ok())).unwrap_or(0);
            let title = it.get("title").and_then(|x| x.as_str()).unwrap_or("").to_string();
            let cover = it.get("cover").and_then(|x| x.as_str()).unwrap_or("").to_string();
            let badge = it.get("badge").and_then(|x| x.as_str()).unwrap_or("").to_string();
            let score = it.get("score").map(|x| match x { Value::String(s) if s == "-" || s.is_empty() => String::new(), Value::String(s) => s.clone(), Value::Number(n) => n.to_string(), _ => String::new() }).unwrap_or_default();
            let index_show = it.get("index_show").and_then(|x| x.as_str()).unwrap_or("").to_string();
            let desc = it.get("subTitle").and_then(|x| x.as_str()).unwrap_or("").to_string();
            let mut c = CardItem::blank(&title);
            c.cover = cover; c.badge = badge; c.score = score; c.extra = index_show; c.subtitle = desc.clone(); c.desc = desc;
            c.style = CardStyle::Poster; c.action = CardAction::Pgc { season_id: sid };
            items.push(c);
        }
    }
    Ok((items, has_next))
}

#[derive(Clone, Debug)]
pub struct Episode { pub ep_id: u64, pub cid: u64, pub title: String, pub long_title: String, pub cover: String, pub badge: String, pub duration: u32 }
#[derive(Clone, Debug)]
pub struct SeasonDetail {
    pub season_id: u64, pub title: String, pub cover: String, pub desc: String, pub score: String, pub badge: String,
    pub index_show: String, pub subtitle: String, pub episodes: Vec<Episode>, pub sections: Vec<(String, Vec<Episode>)>,
}

fn parse_episodes(v: Option<&Value>) -> Vec<Episode> {
    let mut out = Vec::new();
    if let Some(arr) = v.and_then(|x| x.as_array()) {
        for e in arr {
            let ep_id = e.get("ep_id").and_then(|x| x.as_u64()).or_else(|| e.get("id").and_then(|x| x.as_u64())).unwrap_or(0);
            let cid = e.get("cid").and_then(|x| x.as_u64()).unwrap_or(0);
            let title = e.get("title").map(|x| x.as_str().map(|s| s.to_string()).unwrap_or_else(|| x.to_string())).unwrap_or_default();
            let long_title = e.get("long_title").and_then(|x| x.as_str()).unwrap_or("").to_string();
            let cover = e.get("cover").and_then(|x| x.as_str()).unwrap_or("").to_string();
            let badge = e.get("badge").and_then(|x| x.as_str()).unwrap_or("").to_string();
            let duration = (e.get("duration").and_then(|x| x.as_u64()).unwrap_or(0) / 1000) as u32;
            out.push(Episode { ep_id, cid, title, long_title, cover, badge, duration });
        }
    }
    out
}

/// 番剧详情（/pgc/view/web/season）
pub fn bili_pgc_view(season_id: u64) -> Result<SeasonDetail, String> {
    let url = format!("https://api.bilibili.com/pgc/view/web/season?season_id={season_id}");
    let v = http_json(&url, BILI_REF, None)?;
    if v.get("code").and_then(|x| x.as_i64()).unwrap_or(-1) != 0 { return Err(format!("番剧详情错误：{}", v.get("message").and_then(|x| x.as_str()).unwrap_or("未知"))); }
    let r = v.get("result").cloned().unwrap_or(Value::Null);
    let episodes = parse_episodes(r.get("episodes"));
    let mut sections = Vec::new();
    if let Some(secs) = r.get("section").and_then(|x| x.as_array()) {
        for s in secs {
            let name = s.get("title").and_then(|x| x.as_str()).unwrap_or("其他").to_string();
            let eps = parse_episodes(s.get("episodes"));
            if !eps.is_empty() { sections.push((name, eps)); }
        }
    }
    let score = r.get("rating").and_then(|x| x.get("score")).and_then(|x| x.as_f64()).filter(|x| *x > 0.0).map(|x| format!("{x:.1}")).unwrap_or_default();
    let badge = r.get("badge").and_then(|x| x.get("text")).and_then(|x| x.as_str()).unwrap_or("").to_string();
    Ok(SeasonDetail {
        season_id,
        title: r.get("title").and_then(|x| x.as_str()).unwrap_or("").to_string(),
        cover: r.get("cover").and_then(|x| x.as_str()).unwrap_or("").to_string(),
        desc: r.get("evaluate").and_then(|x| x.as_str()).unwrap_or("").to_string(),
        score, badge,
        index_show: r.get("new_ep").and_then(|x| x.get("desc")).and_then(|x| x.as_str()).or_else(|| r.get("index_show").and_then(|x| x.as_str())).unwrap_or("").to_string(),
        subtitle: r.get("subtitle").and_then(|x| x.as_str()).unwrap_or("").to_string(),
        episodes, sections,
    })
}

/// 番剧播放地址（html5 MP4，匿名可直接播放）
pub fn bili_pgc_playurl(ep_id: u64, cid: u64) -> Result<(String, bool), String> {
    let url = format!("https://api.bilibili.com/pgc/player/web/playurl?ep_id={ep_id}&cid={cid}&qn=32&fnval=0&platform=html5&high_quality=1");
    let v = http_json(&url, &format!("https://www.bilibili.com/bangumi/play/ep{ep_id}"), None)?;
    let code = v.get("code").and_then(|x| x.as_i64()).unwrap_or(-1);
    if code != 0 { return Err(format!("番剧播放地址错误：{}", v.get("message").and_then(|x| x.as_str()).unwrap_or("可能需要大会员"))); }
    let r = v.get("result").cloned().unwrap_or(Value::Null);
    let durl = r.get("durl").and_then(|x| x.as_array()).ok_or("没有可播放的视频流（可能需要大会员）")?;
    let url = durl.first().and_then(|x| x.get("url")).and_then(|x| x.as_str()).ok_or("没有可播放的视频流")?.to_string();
    let preview = r.get("is_preview").and_then(|x| x.as_i64()).unwrap_or(0) != 0;
    Ok((url, preview))
}

fn parse_ugc_card(it: &Value) -> CardItem {
    let bvid = it.get("bvid").and_then(|x| x.as_str()).unwrap_or("").to_string();
    let cid = it.get("cid").and_then(|x| x.as_u64()).unwrap_or(0);
    let title = html_strip(it.get("title").and_then(|x| x.as_str()).unwrap_or(""));
    let pic = it.get("pic").and_then(|x| x.as_str()).unwrap_or("");
    let author = it.pointer("/owner/name").and_then(|x| x.as_str()).or_else(|| it.get("author").and_then(|x| x.as_str())).unwrap_or("").to_string();
    let duration = it.get("duration").and_then(|x| x.as_u64()).map(|x| x as u32).unwrap_or_else(|| parse_bili_duration(it.get("duration").and_then(|x| x.as_str()).unwrap_or("")));
    let play = it.pointer("/stat/view").and_then(|x| x.as_u64()).or_else(|| it.get("play").and_then(|x| x.as_u64())).unwrap_or(0);
    let desc = it.get("desc").and_then(|x| x.as_str()).unwrap_or("").to_string();
    let mut c = CardItem::blank(&title);
    c.cover = norm_pic(pic); c.subtitle = author.clone(); c.author_field(author.clone());
    c.extra = format!("{} · {}", fmt_count(play), fmt_duration(duration));
    c.style = CardStyle::Landscape; c.duration = duration; c.desc = if desc.is_empty() { it.get("tag").and_then(|x| x.as_str()).unwrap_or("").to_string() } else { desc };
    c.action = CardAction::Ugc { bvid, cid, title, author, cover: c.cover.clone(), duration };
    c
}

impl CardItem {
    fn author_field(&mut self, a: String) { self.subtitle = a; }
}

pub fn bili_popular(page: u32) -> Result<(Vec<CardItem>, bool), String> {
    let url = format!("https://api.bilibili.com/x/web-interface/popular?pn={page}&ps=20");
    let v = http_json(&url, BILI_REF, bili_session().ok().map(|x| x.0).as_deref())?;
    if v.get("code").and_then(|x| x.as_i64()).unwrap_or(-1) != 0 { return Err(format!("热门接口错误：{}", v.get("message").and_then(|x| x.as_str()).unwrap_or("未知"))); }
    let d = v.get("data").cloned().unwrap_or(Value::Null);
    let items = d.get("list").and_then(|x| x.as_array()).map(|a| a.iter().map(parse_ugc_card).collect()).unwrap_or_default();
    let no_more = d.get("no_more").and_then(|x| x.as_bool()).unwrap_or(false);
    Ok((items, !no_more))
}

pub fn bili_ranking(rid: u32) -> Result<Vec<CardItem>, String> {
    let url = format!("https://api.bilibili.com/x/web-interface/ranking/v2?rid={rid}&type=all");
    let v = http_json(&url, BILI_REF, bili_session().ok().map(|x| x.0).as_deref())?;
    if v.get("code").and_then(|x| x.as_i64()).unwrap_or(-1) != 0 { return Err(format!("排行榜接口错误：{}", v.get("message").and_then(|x| x.as_str()).unwrap_or("未知"))); }
    Ok(v.pointer("/data/list").and_then(|x| x.as_array()).map(|a| a.iter().map(parse_ugc_card).collect()).unwrap_or_default())
}

/// WBI 搜索（/x/web-interface/wbi/search/type）
pub fn bili_search(keyword: &str, page: u32) -> Result<Vec<CardItem>, String> {
    let (cookie, mixin) = bili_session()?;
    let signed = wbi_sign(&[
        ("search_type", "video".into()), ("order", "totalrank".into()), ("keyword", keyword.to_string()),
        ("page", page.to_string()), ("page_size", "20".into()), ("platform", "pc".into()),
        ("web_location", "1430654".into()),
    ], &mixin);
    let url = format!("https://api.bilibili.com/x/web-interface/wbi/search/type?{signed}");
    let v = http_json(&url, BILI_REF, Some(&cookie))?;
    let code = v.get("code").and_then(|x| x.as_i64()).unwrap_or(-1);
    if code == -412 || code == -352 { return Err("B 站搜索触发风控，请稍后重试".into()); }
    if code != 0 { return Err(format!("B 站搜索错误：{}", v.get("message").and_then(|x| x.as_str()).unwrap_or("未知"))); }
    Ok(v.pointer("/data/result").and_then(|x| x.as_array()).map(|a| a.iter().filter(|x| x.get("bvid").is_some()).map(parse_ugc_card).collect()).unwrap_or_default())
}

#[derive(Clone, Debug)]
pub struct UgcDetail { pub bvid: String, pub cid: u64, pub title: String, pub author: String, pub desc: String, pub cover: String, pub duration: u32, pub play: u64 }
pub fn bili_view(bvid: &str) -> Result<UgcDetail, String> {
    let cookie = bili_session()?.0;
    let url = format!("https://api.bilibili.com/x/web-interface/view?bvid={bvid}");
    let v = http_json(&url, BILI_REF, Some(&cookie))?;
    if v.get("code").and_then(|x| x.as_i64()).unwrap_or(-1) != 0 { return Err(format!("视频详情错误：{}", v.get("message").and_then(|x| x.as_str()).unwrap_or("未知"))); }
    let d = v.get("data").cloned().unwrap_or(Value::Null);
    Ok(UgcDetail {
        bvid: bvid.to_string(),
        cid: d.get("cid").and_then(|x| x.as_u64()).unwrap_or(0),
        title: d.get("title").and_then(|x| x.as_str()).unwrap_or("").to_string(),
        author: d.pointer("/owner/name").and_then(|x| x.as_str()).unwrap_or("").to_string(),
        desc: d.get("desc").and_then(|x| x.as_str()).unwrap_or("").to_string(),
        cover: norm_pic(d.get("pic").and_then(|x| x.as_str()).unwrap_or("")),
        duration: d.get("duration").and_then(|x| x.as_u64()).unwrap_or(0) as u32,
        play: d.pointer("/stat/view").and_then(|x| x.as_u64()).unwrap_or(0),
    })
}

pub fn bili_ugc_playurl(bvid: &str, cid: u64) -> Result<String, String> {
    let url = format!("https://api.bilibili.com/x/player/playurl?bvid={bvid}&cid={cid}&qn=32&fnval=0&platform=html5&high_quality=1");
    let v = http_json(&url, &format!("https://www.bilibili.com/video/{bvid}"), bili_session().ok().map(|x| x.0).as_deref())?;
    let code = v.get("code").and_then(|x| x.as_i64()).unwrap_or(-1);
    if code != 0 { return Err(format!("播放地址错误：{}", v.get("message").and_then(|x| x.as_str()).unwrap_or("未知"))); }
    v.pointer("/data/durl/0/url").and_then(|x| x.as_str()).map(|s| s.to_string()).ok_or_else(|| "没有可播放的视频流".to_string())
}

// ============================== 网易云音乐 ==============================

#[derive(Clone, Debug)]
pub struct Song { pub id: u64, pub name: String, pub artists: String, pub album: String, pub cover: String, pub duration_ms: u64, pub fee: u64 }
impl Song {
    pub fn duration_sec(&self) -> f64 { self.duration_ms as f64 / 1000.0 }
    pub fn duration_text(&self) -> String { fmt_duration((self.duration_ms / 1000) as u32) }
}
#[derive(Clone, Debug)]
pub struct TopList { pub id: u64, pub name: String, pub cover: String, pub update: String, pub track_count: u32 }
#[derive(Clone, Debug)]
pub struct Playlist { pub id: u64, pub name: String, pub cover: String, pub desc: String, pub tracks: Vec<Song> }

fn parse_ne_song(s: &Value) -> Option<Song> {
    let id = s.get("id").and_then(|x| x.as_u64())?;
    let name = s.get("name").and_then(|x| x.as_str()).unwrap_or("").to_string();
    let mut artists = Vec::new();
    let ar_key = if s.get("ar").is_some() { "ar" } else { "artists" };
    if let Some(arr) = s.get(ar_key).and_then(|x| x.as_array()) {
        for a in arr { if let Some(n) = a.get("name").and_then(|x| x.as_str()) { artists.push(n.to_string()); } }
    }
    let al_key = if s.get("al").is_some() { "al" } else { "album" };
    let al = s.get(al_key).cloned().unwrap_or(Value::Null);
    let album = al.get("name").and_then(|x| x.as_str()).unwrap_or("").to_string();
    let mut cover = al.get("picUrl").and_then(|x| x.as_str()).unwrap_or("").to_string();
    if cover.is_empty() { cover = s.pointer("/album/picUrl").and_then(|x| x.as_str()).unwrap_or("").to_string(); }
    let duration_ms = s.get("dt").and_then(|x| x.as_u64()).or_else(|| s.get("duration").and_then(|x| x.as_u64())).unwrap_or(0);
    let fee = s.get("fee").and_then(|x| x.as_u64()).unwrap_or(0);
    Some(Song { id, name, artists: artists.join(" / "), album, cover: norm_pic(&cover), duration_ms, fee })
}

pub fn ne_toplist() -> Result<Vec<TopList>, String> {
    let v = http_json("https://music.163.com/api/toplist", NE_REF, None)?;
    let mut out = Vec::new();
    if let Some(arr) = v.get("list").and_then(|x| x.as_array()) {
        for t in arr {
            let id = t.get("id").and_then(|x| x.as_u64()).unwrap_or(0);
            if id == 0 { continue; }
            out.push(TopList {
                id,
                name: t.get("name").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                cover: norm_pic(t.get("coverImgUrl").and_then(|x| x.as_str()).unwrap_or("")),
                update: t.get("updateFrequency").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                track_count: t.get("trackCount").and_then(|x| x.as_u64()).unwrap_or(0) as u32,
            });
        }
    }
    Ok(out)
}

pub fn ne_playlist(id: u64) -> Result<Playlist, String> {
    let url = format!("https://music.163.com/api/v6/playlist/detail?id={id}&n=200");
    let v = http_json(&url, NE_REF, None)?;
    let p = v.get("playlist").cloned().ok_or("歌单不存在或接口受限")?;
    let tracks = p.get("tracks").and_then(|x| x.as_array()).map(|a| a.iter().filter_map(parse_ne_song).collect()).unwrap_or_default();
    Ok(Playlist {
        id, name: p.get("name").and_then(|x| x.as_str()).unwrap_or("").to_string(),
        cover: norm_pic(p.get("coverImgUrl").and_then(|x| x.as_str()).unwrap_or("")),
        desc: p.get("description").and_then(|x| x.as_str()).unwrap_or("").to_string(),
        tracks,
    })
}

pub fn ne_search(keyword: &str) -> Result<Vec<Song>, String> {
    let url = format!("https://music.163.com/api/search/get/web?s={}&type=1&limit=50&offset=0", encode_component(keyword));
    let v = http_json(&url, NE_REF, None)?;
    if v.get("code").and_then(|x| x.as_i64()).unwrap_or(-1) != 200 { return Err(format!("网易云搜索错误：{}", v.get("message").and_then(|x| x.as_str()).unwrap_or("未知"))); }
    Ok(v.pointer("/result/songs").and_then(|x| x.as_array()).map(|a| a.iter().filter_map(parse_ne_song).collect()).unwrap_or_default())
}

#[derive(Clone, Debug)]
pub struct LyricLine { pub time_ms: i64, pub text: String, pub trans: String }
#[derive(Clone, Debug, Default)]
pub struct Lyrics { pub lines: Vec<LyricLine>, pub instrumental: bool }

fn parse_lrc_lines(raw: &str) -> Vec<(i64, String)> {
    let mut out = Vec::new();
    for line in raw.lines() {
        let line = line.trim();
        if !line.starts_with('[') { continue; }
        let mut rest = line;
        let mut times = Vec::new();
        while rest.starts_with('[') {
            let Some(end) = rest.find(']') else { break };
            let tag = &rest[1..end];
            let parts: Vec<&str> = tag.split(':').collect();
            if parts.len() == 2 {
                if let (Ok(m), Ok(s)) = (parts[0].parse::<i64>(), parts[1].parse::<f64>()) {
                    times.push(m * 60_000 + (s * 1000.0) as i64);
                }
            }
            rest = &rest[end + 1..];
        }
        let text = rest.trim().to_string();
        for t in times { if !text.is_empty() { out.push((t, text.clone())); } }
    }
    out.sort_by_key(|x| x.0);
    out
}

pub fn ne_lyric(id: u64) -> Result<Lyrics, String> {
    let url = format!("https://music.163.com/api/song/lyric?id={id}&lv=-1&tv=-1&kv=-1");
    let v = http_json(&url, NE_REF, None)?;
    let lrc = v.pointer("/lrc/lyric").and_then(|x| x.as_str()).unwrap_or("");
    let tlyric = v.pointer("/tlyric/lyric").and_then(|x| x.as_str()).unwrap_or("");
    if lrc.trim().is_empty() && tlyric.trim().is_empty() { return Ok(Lyrics { lines: vec![], instrumental: true }); }
    let trans_map: HashMap<i64, String> = parse_lrc_lines(tlyric).into_iter().collect();
    let mut lines: Vec<LyricLine> = parse_lrc_lines(lrc).into_iter().map(|(t, text)| LyricLine { time_ms: t, trans: trans_map.get(&t).cloned().unwrap_or_default(), text }).collect();
    if lines.is_empty() {
        lines = parse_lrc_lines(tlyric).into_iter().map(|(t, text)| LyricLine { time_ms: t, trans: String::new(), text }).collect();
    }
    Ok(Lyrics { lines, instrumental: false })
}

/// 获取可播放的最终音频地址（outer/url 302 跳转；404 视为 VIP/无版权）
pub fn ne_song_url(id: u64) -> Result<String, String> {
    let url = format!("https://music.163.com/song/media/outer/url?id={id}.mp3");
    let mut resp = agent().get(&url)
        .header("Referer", NE_REF).header("Range", "bytes=0-1023")
        .call().map_err(|e| format!("获取音频地址失败：{e}"))?;
    let status = resp.status().as_u16();
    let final_uri = resp.get_uri().to_string();
    let ct = resp.headers().get("content-type").and_then(|v| v.to_str().ok()).unwrap_or("").to_string();
    if status >= 400 || final_uri.contains("/404") || ct.starts_with("text/html") {
        return Err("该歌曲为 VIP / 暂无版权，匿名账号无法播放".into());
    }
    Ok(final_uri)
}

// ============================== 封面图片缓存（异步 + BGRX 解码） ==============================

pub struct RawImage { pub w: i32, pub h: i32, pub bgrx: Vec<u8> }
static IMAGES: OnceLock<Mutex<HashMap<String, Arc<RawImage>>>> = OnceLock::new();
static IMG_DIRTY: AtomicBool = AtomicBool::new(true);
static IMG_PENDING: AtomicUsize = AtomicUsize::new(0);

fn images() -> &'static Mutex<HashMap<String, Arc<RawImage>>> { IMAGES.get_or_init(|| Mutex::new(HashMap::new())) }
pub fn images_dirty_take() -> bool { IMG_DIRTY.swap(false, Ordering::SeqCst) }
pub fn images_pending() -> usize { IMG_PENDING.load(Ordering::SeqCst) }

fn decode_raw(bytes: &[u8]) -> Option<RawImage> {
    let img = image::load_from_memory(bytes).ok()?;
    let rgba = img.to_rgba8();
    let (w, h) = (rgba.width(), rgba.height());
    let max_w = 560u32; let max_h = 760u32;
    let scale = (max_w as f32 / w as f32).min(max_h as f32 / h as f32).min(1.0);
    let (nw, nh) = (((w as f32 * scale).round() as u32).max(1), ((h as f32 * scale).round() as u32).max(1));
    let resized = if nw != w || nh != h { image::imageops::resize(&rgba, nw, nh, image::imageops::FilterType::Triangle) } else { rgba };
    let mut bgrx = Vec::with_capacity((nw * nh * 4) as usize);
    for p in resized.pixels() {
        let (r, g, b, a) = (p[0] as u16, p[1] as u16, p[2] as u16, p[3] as u16);
        // 透明 PNG 合成到接近深色底，避免封面出现白边
        let bg = 21u16;
        let mix = |c: u16| -> u8 { ((c * a + bg * (255 - a)) / 255) as u8 };
        bgrx.extend_from_slice(&[mix(b), mix(g), mix(r), 255]);
    }
    Some(RawImage { w: nw as i32, h: nh as i32, bgrx })
}

pub fn get_image(url: &str) -> Option<Arc<RawImage>> {
    if url.trim().is_empty() { return None; }
    images().lock().unwrap().get(url).cloned()
}

pub fn request_image(url: &str, referer: &str) {
    if url.trim().is_empty() { return; }
        {
        let g = images().lock().unwrap();
        if g.contains_key(url) { return; }
    }
    static REQ: OnceLock<Mutex<std::collections::HashSet<String>>> = OnceLock::new();
    let req = REQ.get_or_init(|| Mutex::new(std::collections::HashSet::new()));
    {
        let mut g = req.lock().unwrap();
        if g.contains(url) { return; }
        g.insert(url.to_string());
    }
    IMG_PENDING.fetch_add(1, Ordering::SeqCst);
    IMG_DIRTY.store(true, Ordering::SeqCst);
    let url_key = url.to_string();
    let url_owned = if let Some(rest) = url.strip_prefix("http://") { format!("https://{rest}") } else { url.to_string() };
    let url_key2 = url_owned.clone();
    let ref_owned = referer.to_string();
    std::thread::spawn(move || {
        let mut ok = false;
        match agent().get(&url_owned).header("Referer", &ref_owned).call() {
            Ok(mut resp) => {
                let st = resp.status().as_u16();
                if st < 400 {
                    match resp.body_mut().with_config().limit(12 * 1024 * 1024).read_to_vec() {
                        Ok(bytes) => {
                            if let Some(raw) = decode_raw(&bytes) {
                                let arc = Arc::new(raw);
                                let mut g = images().lock().unwrap();
                                g.insert(url_owned.clone(), arc.clone());
                                g.insert(url_key.clone(), arc);
                                ok = true;
                            }
                        }
                        Err(_) => {}
                    }
                }
            }
            Err(_) => {}
        }
        if !ok { /* 失败也标记，避免死循环重试；UI 显示占位 */ let _g = images().lock(); }
        let _ = &url_key2;
        if ok { req.lock().unwrap().remove(&url_key); } // 失败保留占位，避免反复重试刷屏
        IMG_PENDING.fetch_sub(1, Ordering::SeqCst);
        IMG_DIRTY.store(true, Ordering::SeqCst);
    });
}

pub fn image_referer(url: &str) -> &'static str {
    if url.contains("hdslb.com") || url.contains("bili") { BILI_REF }
    else if url.contains("music.126.net") { "https://music.163.com/" }
    else if url.contains("douyinpic.com") || url.contains("douyin.com") || url.contains("byteimg.com") || url.contains("bytedance.com") || url.contains("ixigua") { "https://www.douyin.com/" }
    else if url.contains("hongguoduanju.com") || url.contains("youlishipin.com") || url.contains("xifan") { "https://hongguoduanju.com/" }
    else { "https://www.bilibili.com/" }
}
