//! 网络层：Bangumi API（官方 / AniBT / 自定义镜像自动回退）、Mikan / Comicat / AniBT / Anime Garden RSS 与资源搜索、
//! RSS 解析、封面图抓取与 HTTP 下载。全部基于 ureq + rustls，纯 Rust。
use crate::model::*;
use serde_json::{json, Value};
use std::io::Read;
use std::path::Path;
use std::sync::Mutex;
use std::time::Duration;

const UA: &str = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0 Safari/537.36 BangumiToday-native/1.0";
const API_MIRRORS: &[&str] = &["https://bgmapi.anibt.net", "https://api.bgmapi.com", "https://api.bangumi.vip"];
const MIKAN_MIRRORS: &[&str] = &["https://mikanime.tv", "https://mikanani.me", "https://mikanani.kas.pub"];
static ACTIVE_API: Mutex<Option<String>> = Mutex::new(None);

fn agent(timeout_secs: u64) -> ureq::Agent {
    ureq::Agent::config_builder()
        .tls_config(ureq::tls::TlsConfig::builder().root_certs(ureq::tls::RootCerts::PlatformVerifier).build())
        .timeout_global(Some(Duration::from_secs(timeout_secs)))
        .timeout_connect(Some(Duration::from_secs(timeout_secs.min(6))))
        .http_status_as_error(false)
        .user_agent(UA)
        .build().into()
}
fn agent_download() -> ureq::Agent {
    ureq::Agent::config_builder()
        .tls_config(ureq::tls::TlsConfig::builder().root_certs(ureq::tls::RootCerts::PlatformVerifier).build())
        .timeout_connect(Some(Duration::from_secs(20)))
        .timeout_per_read(Some(Duration::from_secs(60)))
        .http_status_as_error(false)
        .user_agent(UA)
        .build().into()
}
fn friendly(e: ureq::Error) -> String {
    let m = e.to_string();
    if m.to_lowercase().contains("timeout") { "连接超时，请检查网络或切换镜像".into() } else { format!("网络请求失败：{m}") }
}
fn enc(s: &str) -> String {
    let mut out = String::new();
    for b in s.as_bytes() {
        match *b { b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(*b as char),
            _ => out.push_str(&format!("%{b:02X}")) }
    }
    out
}
fn fix_url(u: &str) -> String {
    if let Some(rest) = u.strip_prefix("http://") { format!("https://{rest}") } else { u.to_string() }
}

pub fn fetch_text(url: &str, timeout_secs: u64, referer: Option<&str>) -> Result<String, String> {
    let ag = agent(timeout_secs);
    let mut req = ag.get(url).header("Accept", "application/json,text/xml,application/xml,text/html,*/*")
        .header("Accept-Language", "zh-CN,zh;q=0.9,en;q=0.6");
    if let Some(r) = referer { req = req.header("Referer", r); }
    let mut resp = req.call().map_err(friendly)?;
    let status = resp.status().as_u16();
    let text = resp.body_mut().read_to_string().map_err(|e| format!("读取响应失败：{e}")).unwrap_or_default();
    if status >= 400 { return Err(format!("HTTP {status}：{}", text.chars().take(120).collect::<String>())); }
    Ok(text)
}

pub fn fetch_bytes(url: &str, timeout_secs: u64) -> Result<Vec<u8>, String> {
    let ag = agent(timeout_secs);
    let mut resp = ag.get(url).header("Accept", "image/avif,image/webp,image/png,image/jpeg,*/*")
        .header("Referer", "https://bgm.tv/").call().map_err(friendly)?;
    let status = resp.status().as_u16();
    if status >= 400 { return Err(format!("HTTP {status}")); }
    resp.body_mut().read_to_vec().map_err(|e| format!("读取图片失败：{e}"))
}

/// 抓封面：原 URL → https → 常见图片镜像替换。
pub fn fetch_cover(url: &str) -> Result<Vec<u8>, String> {
    let mut candidates = Vec::new();
    let https = fix_url(url);
    candidates.push(https.clone());
    if let Ok(parsed) = url::Url::parse(&https) {
        let path = parsed.path();
        let query = parsed.query().map(|q| format!("?{q}")).unwrap_or_default();
        for host in ["bgmimg.anibt.net", "lain.bgm.tv", "lain.bangumi.vip"] {
            if parsed.host_str() != Some(host) {
                candidates.push(format!("https://{host}{path}{query}"));
            }
        }
    }
    let mut last = "图片加载失败".to_string();
    for c in candidates {
        match fetch_bytes(&c, 12) {
            Ok(b) if !b.is_empty() => return Ok(b),
            Ok(_) => last = "空图片".into(),
            Err(e) => last = e,
        }
    }
    Err(last)
}

fn json_call(method: &str, url: &str, body: Option<&Value>, token: Option<&str>) -> Result<Value, String> {
    let ag = agent(10);
    let mut resp = if method == "POST" {
        let mut req = ag.post(url).header("Accept", "application/json").header("Accept-Language", "zh-CN,zh;q=0.9");
        if let Some(t) = token { if !t.trim().is_empty() { req = req.header("Authorization", &format!("Bearer {}", t.trim())); } }
        let s = serde_json::to_string(body.unwrap_or(&Value::Null)).map_err(|e| e.to_string())?;
        req.header("Content-Type", "application/json").send(s).map_err(friendly)?
    } else {
        let mut req = ag.get(url).header("Accept", "application/json").header("Accept-Language", "zh-CN,zh;q=0.9");
        if let Some(t) = token { if !t.trim().is_empty() { req = req.header("Authorization", &format!("Bearer {}", t.trim())); } }
        req.call().map_err(friendly)?
    };
    let status = resp.status().as_u16();
    let text = resp.body_mut().read_to_string().map_err(|e| format!("读取响应失败：{e}")).unwrap_or_default();
    if status >= 400 { return Err(format!("HTTP {status}：{}", text.chars().take(140).collect::<String>())); }
    let v: Value = serde_json::from_str(&text).map_err(|e| format!("JSON 解析失败：{e}"))?;
    if let Some(code) = v.get("code").and_then(|x| x.as_i64()) {
        if code != 0 && v.get("data").is_none() { return Err(format!("接口返回错误 {code}：{}", v.get("error").or_else(|| v.get("message")).and_then(|x| x.as_str()).unwrap_or("未知错误"))); }
    }
    Ok(v)
}

/// 依次尝试用户配置 API → 已生效镜像 → 内置镜像（AniBT / bgmapi / bangumi.vip）。
pub fn api_call(method: &str, path_query: &str, body: Option<&Value>, token: Option<&str>) -> Result<(Value, String), String> {
    let configured = {
        // 读取当前激活 API 设置由调用方通过环境变量传入；界面层每次保存后写 BANGUMITODAY_API_OVERRIDE。
        std::env::var("BANGUMITODAY_API_BASE").unwrap_or_else(|_| DEFAULT_API.to_string())
    };
    let mut bases: Vec<String> = Vec::new();
    let push = |v: &mut Vec<String>, s: &str| { let s = s.trim().trim_end_matches('/').to_string(); if !s.is_empty() && !v.contains(&s) { v.push(s); } };
    // 若本次会话已探测到可用镜像（ACTIVE_API），优先使用它，避免每次请求都等待官方接口超时。
    if let Ok(lock) = ACTIVE_API.lock() { if let Some(active) = lock.as_ref() { push(&mut bases, active); } }
    push(&mut bases, &configured);
    for m in API_MIRRORS { push(&mut bases, m); }
    let mut last = String::new();
    for base in bases {
        let url = format!("{base}{path_query}");
        match json_call(method, &url, body, token) {
            Ok(v) => { if let Ok(mut lock) = ACTIVE_API.lock() { *lock = Some(base.clone()); } return Ok((v, base)); }
            Err(e) => last = format!("{base}：{e}"),
        }
    }
    Err(format!("Bangumi 接口不可用（已尝试官方与镜像）：{last}"))
}

fn img_from(images: &Value) -> String {
    if let Some(s) = images.as_str() { return fix_url(s); }
    for k in ["large", "common", "medium", "small", "grid"] {
        if let Some(s) = images.get(k).and_then(|x| x.as_str()) { if !s.is_empty() { return fix_url(s); } }
    }
    String::new()
}
fn num(v: &Value, key: &str) -> f64 { v.get(key).and_then(|x| x.as_f64().or_else(|| x.as_i64().map(|i| i as f64))).unwrap_or(0.0) }
fn inum(v: &Value, key: &str) -> i64 { v.get(key).and_then(|x| x.as_i64().or_else(|| x.as_f64().map(|f| f as i64))).unwrap_or(0) }
fn sval(v: &Value, key: &str) -> String { v.get(key).and_then(|x| x.as_str()).unwrap_or("").to_string() }

pub fn subject_item_from(v: &Value) -> SubjectItem {
    let rating = v.get("rating").cloned().unwrap_or(Value::Null);
    let mut score = rating.get("score").and_then(|x| x.as_f64()).unwrap_or(0.0);
    if score == 0.0 { score = num(v, "score"); }
    let mut rating_total = inum(&rating, "total");
    if rating_total == 0 { rating_total = inum(v, "collection_total"); }
    let mut rank = inum(&rating, "rank");
    if rank == 0 { rank = inum(v, "rank"); }
    let doing = v.get("collection").and_then(|c| c.get("doing")).map(|x| x.as_i64().unwrap_or(0)).unwrap_or(0);
    let collections = inum(v, "collection_total");
    let mut tags = Vec::new();
    if let Some(arr) = v.get("tags").and_then(|x| x.as_array()) {
        for t in arr.iter().take(8) {
            if let Some(n) = t.get("name").and_then(|x| x.as_str()).or_else(|| t.as_str()) { tags.push(n.to_string()); }
        }
    }
    let summary = v.get("summary").and_then(|x| x.as_str()).or_else(|| v.get("short_summary").and_then(|x| x.as_str())).unwrap_or("").to_string();
    let cover = v.get("images").map(img_from).or_else(|| v.get("image").map(img_from)).unwrap_or_default();
    SubjectItem {
        id: inum(v, "id"), name: sval(v, "name"), name_cn: sval(v, "name_cn"),
        short_summary: summary, date: sval(v, "date"), cover,
        eps: inum(v, "eps"), total_eps: inum(v, "total_episodes").max(inum(v, "eps")),
        score, rating_total, rank, doing: if doing > 0 { doing } else { collections },
        tags, platform: sval(v, "platform"),
    }
}

fn parse_calendar(v: &Value, source: &str) -> Result<CalendarData, String> {
    let arr = v.as_array().ok_or_else(|| "日历响应不是数组".to_string())?;
    let mut days = Vec::new();
    for d in arr {
        let weekday = d.get("weekday").and_then(|w| w.get("id")).and_then(|x| x.as_i64()).unwrap_or(0) as i32;
        let mut items = Vec::new();
        if let Some(list) = d.get("items").and_then(|x| x.as_array()) {
            for it in list {
                let rating = it.get("rating").cloned().unwrap_or(Value::Null);
                let mut rank = inum(it, "rank");
                if rank == 0 { rank = inum(&rating, "rank"); }
                let cover = it.get("images").map(img_from).unwrap_or_default();
                items.push(CalItem {
                    id: inum(it, "id"), name: sval(it, "name"), name_cn: sval(it, "name_cn"),
                    summary: sval(it, "summary"), air_date: sval(it, "air_date"),
                    air_weekday: inum(it, "air_weekday") as i32,
                    score: num(&rating, "score"), rating_total: inum(&rating, "total"),
                    rank, cover, doing: it.get("collection").and_then(|c| c.get("doing")).and_then(|x| x.as_i64()).unwrap_or(0),
                    total_eps: inum(it, "eps").max(inum(it, "total_episodes")), eps: inum(it, "eps"),
                });
            }
        }
        days.push(CalDay { weekday, items });
    }
    Ok(CalendarData { days, source: source.to_string() })
}

pub fn calendar(settings: &Settings) -> Result<CalendarData, String> {
    set_api_base(&settings.api_base);
    let (v, base) = api_call("GET", "/calendar", None, None)?;
    parse_calendar(&v, &short_host(&base))
}

pub fn set_api_base(base: &str) {
    if let Ok(mut lock) = ACTIVE_API.lock() { *lock = Some(base.trim().trim_end_matches('/').to_string()); }
    std::env::set_var("BANGUMITODAY_API_BASE", base.trim().trim_end_matches('/'));
}
fn short_host(url: &str) -> String { url::Url::parse(url).ok().and_then(|u| u.host_str().map(|s| s.to_string())).unwrap_or_else(|| url.to_string()) }

pub fn browse(sort: &str, page: u32, year: Option<i32>, month: Option<i32>) -> Result<BrowsePage, String> {
    let sort_p = if sort == "rank" { "rank" } else { "trends" };
    let mut q = format!("/p1/subjects?type=2&sort={sort_p}&page={}", page.max(1));
    if let Some(y) = year { q.push_str(&format!("&year={y}")); if let Some(m) = month { q.push_str(&format!("&month={m}")) } }
    if let Ok((v, base)) = api_call("GET", &q, None, None) {
        if v.get("data").is_some() || v.get("items").is_some() {
            let arr = v.get("data").or_else(|| v.get("items")).and_then(|x| x.as_array()).cloned().unwrap_or_default();
            let items: Vec<SubjectItem> = arr.iter().map(|x| {
                let s = x.get("subject").unwrap_or(x);
                let mut it = subject_item_from(s);
                if let Some(info) = x.get("info").and_then(|z| z.as_str()) { it.short_summary = info.to_string(); }
                it
            }).collect();
            let total_pages = inum(&v, "total").max(inum(&v, "total_pages")) as u32;
            return Ok(BrowsePage { total_pages: total_pages.max(1), items, source: short_host(&base) });
        }
    }
    // 回退：v0 搜索接口（支持 sort=heat/rank/score 与 air_date/rank 过滤）。
    let mut filter = json!({"type": [2], "nsfw": false});
    let mut ranges: Vec<String> = Vec::new();
    if let Some(y) = year {
        if let Some(m) = month {
            ranges.push(format!(">={y}-{m:02}-01")); ranges.push(format!("<={y}-{m:02}-31"));
        } else { ranges.push(format!(">={y}-01-01")); ranges.push(format!("<={y}-12-31")); }
    }
    if !ranges.is_empty() { filter["air_date"] = json!(ranges); }
    let v0_sort = if sort == "rank" { "rank" } else { "heat" };
    if sort == "rank" { filter["rank"] = json!([">=1"]); }
    let body = json!({"keyword": "", "sort": v0_sort, "filter": filter});
    let offset = (page.max(1) - 1) * 24;
    let (v, base) = api_call("POST", &format!("/v0/search/subjects?limit=24&offset={offset}"), Some(&body), None)?;
    let items = v.get("data").and_then(|x| x.as_array()).map(|arr| arr.iter().map(subject_item_from).collect()).unwrap_or_default();
    let total = inum(&v, "total") as u32;
    let total_pages = ((total + 23) / 24).max(1);
    Ok(BrowsePage { total_pages, items, source: format!("{}（v0 搜索回退）", short_host(&base)) })
}

fn range_filter(from: &str, to: &str) -> Vec<String> {
    let mut r = Vec::new();
    if !from.trim().is_empty() { r.push(format!(">={}", from.trim())); }
    if !to.trim().is_empty() { r.push(format!("<={}", to.trim())); }
    r
}

pub fn search(q: &SearchQuery, offset: u32) -> Result<SearchPage, String> {
    let mut filter = serde_json::Map::new();
    filter.insert("type".into(), json!(if q.types.is_empty() { vec![2] } else { q.types.clone() }));
    filter.insert("nsfw".into(), json!(q.nsfw));
    if !q.tags.is_empty() { filter.insert("tag".into(), json!(q.tags)); }
    let date = range_filter(&q.date_from, &q.date_to);
    if !date.is_empty() { filter.insert("air_date".into(), json!(date)); }
    let rating = range_filter(&q.rating_from, &q.rating_to);
    if !rating.is_empty() { filter.insert("rating".into(), json!(rating)); }
    let mut rankv = range_filter(&q.rank_from, &q.rank_to);
    if q.rank_from.trim().is_empty() && q.sort == "rank" && q.rank_to.trim().is_empty() { rankv.push(">=1".into()); }
    if !rankv.is_empty() { filter.insert("rank".into(), json!(rankv)); }
    let body = json!({"keyword": q.keyword.trim(), "sort": q.sort, "filter": Value::Object(filter)});
    let (v, base) = api_call("POST", &format!("/v0/search/subjects?limit=20&offset={offset}"), Some(&body), None)?;
    let items = v.get("data").and_then(|x| x.as_array()).map(|arr| arr.iter().map(subject_item_from).collect()).unwrap_or_default();
    let total = inum(&v, "total") as u32;
    Ok(SearchPage { total, items, source: short_host(&base) })
}

pub fn subject_bundle(id: i64) -> Result<DetailBundle, String> {
    let (v, _base) = api_call("GET", &format!("/v0/subjects/{id}"), None, None)?;
    let rating = v.get("rating").cloned().unwrap_or(Value::Null);
    let mut scores = Vec::new();
    if let Some(count) = rating.get("count").and_then(|x| x.as_object()) {
        for k in (1..=10).rev() { scores.push((k, count.get(&k.to_string()).and_then(|x| x.as_i64()).unwrap_or(0))); }
    }
    let mut infobox = Vec::new();
    if let Some(arr) = v.get("infobox").and_then(|x| x.as_array()) {
        for it in arr {
            let key = sval(it, "key");
            let value = match it.get("value") {
                Some(Value::String(s)) => s.clone(),
                Some(Value::Array(list)) => list.iter().map(|x| match x {
                    Value::Object(m) => {
                        let k = m.get("k").and_then(|z| z.as_str()).unwrap_or("");
                        let v = m.get("v").and_then(|z| z.as_str()).unwrap_or("");
                        if k.is_empty() { v.to_string() } else { format!("{k}: {v}") }
                    }
                    Value::String(s) => s.clone(), _ => String::new()
                }).filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n"),
                Some(other) => other.to_string(), None => String::new(),
            };
            if !key.is_empty() { infobox.push(InfoboxItem { key, value: value.replace("\\n", "\n") }); }
        }
    }
    let tags = v.get("tags").and_then(|x| x.as_array()).map(|arr| arr.iter().take(18).map(|t| (sval(t, "name"), inum(t, "count"))).filter(|(n, _)| !n.is_empty()).collect()).unwrap_or_default();
    let mut collection_counts = Vec::new();
    if let Some(c) = v.get("collection").and_then(|x| x.as_object()) {
        for (k, label) in [("wish", "想看"), ("collect", "看过"), ("doing", "在看"), ("on_hold", "搁置"), ("dropped", "抛弃")] {
            collection_counts.push((label.to_string(), c.get(k).and_then(|x| x.as_i64()).unwrap_or(0)));
        }
    }
    let detail = SubjectDetail {
        id: inum(&v, "id"), name: sval(&v, "name"), name_cn: sval(&v, "name_cn"), summary: sval(&v, "summary"),
        date: sval(&v, "date"), platform: sval(&v, "platform"),
        cover: v.get("images").map(img_from).unwrap_or_default(),
        eps: inum(&v, "eps"), total_eps: inum(&v, "total_episodes").max(inum(&v, "eps")),
        score: num(&rating, "score"), rating_total: inum(&rating, "total"), rank: inum(&rating, "rank"),
        scores, infobox, tags, collection_counts, nsfw: v.get("nsfw").and_then(|x| x.as_bool()).unwrap_or(false),
    };
    let h_eps = std::thread::spawn(move || {
        let mut episodes = Vec::new();
        let mut offset = 0u32;
        for _ in 0..4 {
            match api_call("GET", &format!("/v0/episodes?subject_id={id}&limit=100&offset={offset}"), None, None) {
                Ok((ev, _)) => {
                    let arr = ev.get("data").and_then(|x| x.as_array()).cloned().unwrap_or_default();
                    let n = arr.len();
                    for e in &arr {
                        episodes.push(Episode {
                            id: inum(e, "id"), ep: num(e, "ep"), sort: num(e, "sort"),
                            name: sval(e, "name"), name_cn: sval(e, "name_cn"),
                            title: sval(e, "title"), airdate: sval(e, "airdate"), duration: sval(e, "duration"),
                            desc: sval(e, "desc"), ep_type: inum(e, "type"),
                        });
                    }
                    let total = inum(&ev, "total") as usize;
                    offset += n as u32;
                    if n < 100 || episodes.len() >= total { break; }
                }
                Err(_) => break,
            }
        }
        episodes
    });
    let h_rel = std::thread::spawn(move || {
        api_call("GET", &format!("/v0/subjects/{id}/subjects"), None, None).ok()
            .and_then(|(v, _)| v.as_array().cloned()).map(|arr| arr.iter().map(|r| Relation {
                id: inum(r, "id"), relation: sval(r, "relation"), name: sval(r, "name"), name_cn: sval(r, "name_cn"),
                cover: r.get("images").map(img_from).unwrap_or_default(), type_id: inum(r, "type"),
            }).collect::<Vec<Relation>>()).unwrap_or_default()
    });
    let h_ch = std::thread::spawn(move || {
        api_call("GET", &format!("/v0/subjects/{id}/characters"), None, None).ok()
            .and_then(|(v, _)| v.as_array().cloned()).map(|arr| arr.iter().map(|c| {
                let name = sval(c, "name");
                let actors = c.get("actors").and_then(|x| x.as_array()).map(|a| a.iter().filter_map(|x| x.get("name").and_then(|n| n.as_str())).collect::<Vec<_>>().join(" / ")).unwrap_or_default();
                Character { id: inum(c, "id"), name, relation: sval(c, "relation"), actors, cover: c.get("images").map(img_from).unwrap_or_default() }
            }).collect::<Vec<Character>>()).unwrap_or_default()
    });
    let episodes = h_eps.join().unwrap_or_default();
    let relations = h_rel.join().unwrap_or_default();
    let characters = h_ch.join().unwrap_or_default();
    Ok(DetailBundle { detail, episodes, relations, characters })
}

// ---------------- RSS ----------------

pub fn parse_rss_items(xml: &str, source: &str) -> Result<Vec<RssItem>, String> {
    let doc = roxmltree::Document::parse(xml).map_err(|e| format!("RSS XML 解析失败：{e}"))?;
    let channel = doc.descendants().find(|n| n.is_element() && n.tag_name().name() == "channel")
        .ok_or_else(|| "RSS 缺少 channel 节点".to_string())?;
    let child_text = |node: roxmltree::Node, local: &str| -> String {
        node.children().find(|c| c.is_element() && c.tag_name().name() == local)
            .map(|c| c.text().unwrap_or("").trim().to_string()).unwrap_or_default()
    };
    let mut items = Vec::new();
    for item in channel.children().filter(|c| c.is_element() && c.tag_name().name() == "item") {
        let mut r = RssItem::default();
        r.source = source.to_string();
        r.title = child_text(item, "title");
        r.link = child_text(item, "link");
        r.pub_date = child_text(item, "pubDate");
        r.author = child_text(item, "author");
        r.category = child_text(item, "category");
        r.magnet = if r.link.starts_with("magnet:") { r.link.clone() } else { String::new() };
        if let Some(t) = item.children().find(|c| c.is_element() && c.tag_name().name() == "torrent") {
            let pd = child_text(t, "pubDate");
            if r.pub_date.is_empty() { r.pub_date = pd; }
            if let Ok(len) = child_text(t, "contentLength").parse::<u64>() { r.size = len; }
        }
        if let Some(enc) = item.children().find(|c| c.is_element() && c.tag_name().name() == "enclosure") {
            if let Some(u) = enc.attribute("url") { r.torrent = if u.starts_with("magnet:") { r.magnet = u.to_string(); u.to_string() } else { u.to_string() }; }
            if let Ok(len) = enc.attribute("length").unwrap_or("").parse::<u64>() { if r.size == 0 { r.size = len; } }
        }
        // AniBT 自定义命名空间字段（按 local name 匹配）
        let mut languages = Vec::new();
        for c in item.children().filter(|c| c.is_element()) {
            let ln = c.tag_name().name();
            let txt = c.text().unwrap_or("").trim().to_string();
            match ln {
                "torrentUrl" => r.torrent = txt,
                "releasePageUrl" => { if r.link.is_empty() { r.link = txt; } }
                "releaseId" => r.release_id = txt,
                "bgmId" => { if let Ok(v) = txt.parse::<i64>() { r.bgm_id = v; } }
                "groupName" => r.group_name = txt,
                "resolution" => r.resolution = txt,
                "subtitle" => r.subtitle = txt,
                "format" => r.format = txt,
                "language" => languages.push(txt),
                "fileSize" => { if let Ok(v) = txt.parse::<u64>() { r.size = v; } }
                _ => {}
            }
        }
        if r.group_name.is_empty() { r.group_name = r.author.clone(); }
        // Mikan / Comicat 等标准 RSS 没有分项字段，从标题里的 [字幕组] 与分辨率补全展示信息
        if r.group_name.is_empty() && r.title.starts_with('[') {
            if let Some(end) = r.title.find(']') {
                let g = r.title[1..end].trim();
                if !g.is_empty() && g.chars().count() <= 24 { r.group_name = g.to_string(); }
            }
        }
        if r.resolution.is_empty() {
            let low = r.title.to_ascii_lowercase();
            if low.contains("2160p") { r.resolution = "2160p".into(); }
            else if low.contains("1080p") { r.resolution = "1080p".into(); }
            else if low.contains("720p") { r.resolution = "720p".into(); }
            else if low.contains("480p") { r.resolution = "480p".into(); }
        }
        if r.subtitle.is_empty() {
            if r.title.contains("简繁") { r.subtitle = "简繁".into(); }
            else if r.title.contains("简日") || r.title.contains("简中") { r.subtitle = "简中".into(); }
            else if r.title.contains("繁日") || r.title.contains("繁中") { r.subtitle = "繁中".into(); }
        }
        if r.language.is_empty() {
            let mut lang = Vec::new();
            if r.title.contains("简") { lang.push("简"); }
            if r.title.contains("繁") { lang.push("繁"); }
            if r.title.contains("日") && r.title.contains("双语") { lang.push("日"); }
            if !lang.is_empty() { r.language = lang.join("/"); }
        }
        if !languages.is_empty() { r.language = languages.join("/"); }
        if r.magnet.is_empty() && r.link.starts_with("magnet:") { r.magnet = r.link.clone(); }
        if r.torrent.is_empty() && r.link.ends_with(".torrent") { r.torrent = r.link.clone(); }
        if !r.title.is_empty() { items.push(r); }
    }
    Ok(items)
}

fn mikan_base_candidates(settings: &Settings) -> Vec<String> {
    let mut v = Vec::new();
    let push = |v: &mut Vec<String>, s: &str| { let s = s.trim().trim_end_matches('/').to_string(); if !s.is_empty() && !v.contains(&s) { v.push(s); } };
    push(&mut v, &settings.mikan_base);
    for m in MIKAN_MIRRORS { push(&mut v, m); }
    v
}

pub fn mikan_feed(settings: &Settings, query: Option<&str>) -> Result<(Vec<RssItem>, String), String> {
    // 并发探测所有 Mikan 镜像，哪个先成功用哪个，避免不可达的默认镜像把界面卡住。
    let bases = mikan_base_candidates(settings);
    let q = query.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    let (tx, rx) = std::sync::mpsc::channel();
    let mut n = 0usize;
    for base in bases {
        let tx = tx.clone(); let q = q.clone(); n += 1;
        std::thread::spawn(move || {
            let url = match &q {
                Some(query) => format!("{base}/RSS/Search?searchstr={}", enc(query)),
                None => format!("{base}/RSS/Classic"),
            };
            let res = fetch_text(&url, 20, Some(&base)).and_then(|xml| parse_rss_items(&xml, "Mikan"));
            let _ = tx.send((base, res));
        });
    }
    drop(tx);
    let mut last = String::new();
    for _ in 0..n {
        match rx.recv_timeout(Duration::from_secs(23)) {
            Ok((base, Ok(mut items))) => {
                for it in &mut items {
                    for field in ["link", "torrent"] {
                        let val = if field == "link" { it.link.clone() } else { it.torrent.clone() };
                        if val.contains("mikanani.") || val.contains("mikanime.tv") {
                            if let Ok(mut u) = url::Url::parse(&val) {
                                if let Ok(t) = url::Url::parse(&base) { let _ = u.set_host(t.host_str()); let _ = u.set_scheme(t.scheme()); let nv = u.to_string(); if field == "link" { it.link = nv; } else { it.torrent = nv; } }
                            }
                        }
                    }
                }
                return Ok((items, base));
            }
            Ok((base, Err(e))) => { last = format!("{base}：{e}"); }
            Err(_) => break,
        }
    }
    Err(format!("Mikan 镜像均不可用：{last}"))
}

pub fn comicat_feed(category: &str, query: &str) -> Result<Vec<RssItem>, String> {
    let path = if !query.trim().is_empty() {
        let terms: Vec<String> = query.split_whitespace().map(|s| enc(s)).collect();
        format!("/rss-{}.xml", terms.join("+"))
    } else {
        match category {
            "动画" => "/rss-1.xml".into(), "Raw" => "/rss-6.xml".into(), "OVA / 剧场版" => "/rss-animovie.xml".into(),
            "合集" => "/rss-complete.xml".into(), _ => "/rss.xml".into(),
        }
    };
    let xml = fetch_text(&format!("https://www.comicat.org{path}"), 22, Some("https://www.comicat.org/"))?;
    parse_rss_items(&xml, "Comicat")
}

pub fn anibt_feed(query: &str) -> Result<Vec<RssItem>, String> {
    let mut url = "https://anibt.net/rss/magnets.xml?language=CHS&language=CHT".to_string();
    if !query.trim().is_empty() { url.push_str(&format!("&q={}", enc(query.trim()))); }
    let xml = fetch_text(&url, 28, Some("https://anibt.net/"))?;
    parse_rss_items(&xml, "AniBT")
}

pub fn animegarden_search(query: &str, page: u32) -> Result<(Vec<AgItem>, u32), String> {
    let mut url = format!("https://api.animes.garden/resources?type={}&page={}&pageSize=50&tracker=true", enc("动画"), page.max(1));
    if !query.trim().is_empty() { url.push_str(&format!("&search={}", enc(query.trim()))); }
    let text = fetch_text(&url, 20, Some("https://animes.garden/"))?;
    let v: Value = serde_json::from_str(&text).map_err(|e| format!("Anime Garden JSON 解析失败：{e}"))?;
    let arr = v.get("resources").and_then(|x| x.as_array()).cloned().unwrap_or_default();
    let items: Vec<AgItem> = arr.iter().map(|r| AgItem {
        id: r.get("providerId").and_then(|x| x.as_str()).map(|s| s.to_string()).unwrap_or_else(|| inum(r, "id").to_string()),
        title: sval(r, "title"), href: sval(r, "href"), magnet: sval(r, "magnet"),
        size: inum(r, "size"), created_at: sval(r, "createdAt"),
        fansub: r.get("fansub").and_then(|x| x.get("name")).and_then(|x| x.as_str()).unwrap_or("").to_string(),
        publisher: r.get("publisher").and_then(|x| x.get("name")).and_then(|x| x.as_str()).unwrap_or("").to_string(),
        kind: sval(r, "type"),
    }).collect();
    let total = v.get("pagination").and_then(|p| p.get("total")).and_then(|x| x.as_i64()).unwrap_or(items.len() as i64);
    let pages = ((total as u32 + 49) / 50).max(1);
    Ok((items, pages))
}

// ---------------- 下载、账号、外部程序 ----------------

pub fn download_to<F: FnMut(u64, u64) -> bool>(url: &str, part_path: &Path, mut cb: F) -> Result<u64, String> {
    let ag = agent_download();
    let mut last_err = None;
    let mut resp_opt = None;
    for attempt in 0..2 {
        match ag.get(url).header("Accept", "*/*").header("Referer", "https://anibt.net/").call() {
            Ok(r) => { resp_opt = Some(r); break; }
            Err(e) => { last_err = Some(e); if attempt == 0 { std::thread::sleep(Duration::from_millis(600)); } }
        }
    }
    let mut resp = match resp_opt { Some(r) => r, None => return Err(friendly(last_err.unwrap())) };
    let status = resp.status().as_u16();
    if status >= 400 { return Err(format!("下载请求失败（HTTP {status}）")); }
    let total = resp.headers().get("content-length").and_then(|v| v.to_str().ok()).and_then(|x| x.parse::<u64>().ok()).unwrap_or(0);
    let mut reader = resp.body_mut().as_reader();
    if let Some(p) = part_path.parent() { std::fs::create_dir_all(p).map_err(|e| format!("创建下载目录失败：{e}"))?; }
    let mut file = std::fs::File::create(part_path).map_err(|e| format!("创建文件失败：{e}"))?;
    use std::io::Write;
    let mut got = 0u64; let mut buf = [0u8; 65536]; let mut last_cb = 0u64;
    loop {
        let n = reader.read(&mut buf).map_err(|e| { eprintln!("[download] read error: {e:?}"); format!("下载中断：{e}") })?;
        if n == 0 { break; }
        file.write_all(&buf[..n]).map_err(|e| format!("写入文件失败：{e}"))?;
        got += n as u64;
        if got - last_cb >= 128 * 1024 || (total > 0 && got >= total) { last_cb = got; if !cb(got, total) { return Err("已取消".into()); } }
    }
    file.flush().ok();
    if total > 0 && got < total { return Err(format!("下载不完整：已下载 {got} / {total} 字节")); }
    if got == 0 { return Err("下载内容为空".into()); }
    cb(got, total.max(got));
    Ok(got)
}

pub fn verify_account(token: &str) -> Result<AccountInfo, String> {
    let (v, _) = api_call("GET", "/v0/me", None, Some(token))?;
    Ok(AccountInfo {
        token: token.trim().to_string(), user_id: inum(&v, "id"), username: sval(&v, "username"),
        nickname: sval(&v, "nickname"), avatar: v.get("avatar").map(img_from).unwrap_or_default(),
    })
}

/// 拉取 Bangumi 用户动画收藏（用于登录令牌后的状态导入）。
pub fn fetch_user_collections(token: &str, username: &str) -> Result<Vec<(i64, u8, i64)>, String> {
    let mut out = Vec::new();
    for (api_type, local_status) in [(1u8, 1u8), (3, 3), (2, 2), (4, 4), (5, 5)] {
        for page in 0..4 {
            let offset = page * 50;
            let path = format!("/v0/users/{username}/collections?subject_type=2&type={api_type}&limit=50&offset={offset}");
            let (v, _) = api_call("GET", &path, None, Some(token))?;
            let arr = v.get("data").and_then(|x| x.as_array()).cloned().unwrap_or_default();
            for c in &arr {
                out.push((inum(c, "subject_id"), local_status, inum(c, "ep_status")));
            }
            let total = inum(&v, "total");
            if arr.len() < 50 || (out.len() as i64) >= total || arr.is_empty() { break; }
        }
    }
    out.sort_by_key(|x| x.0); out.dedup_by_key(|x| x.0);
    Ok(out)
}

pub fn subject_by_id(token: Option<&str>, id: i64) -> Result<SubjectItem, String> {
    let (v, _) = api_call("GET", &format!("/v0/subjects/{id}"), None, token)?;
    Ok(subject_item_from(&v))
}

pub fn open_external(url: &str) -> Result<(), String> {
    std::process::Command::new("xdg-open").arg(url).spawn().map(|_| ()).map_err(|e| format!("无法调用 xdg-open：{e}"))
}
pub fn open_path(path: &str) -> Result<(), String> { open_external(path) }
pub fn spawn_player(player: &str, file: &str) -> Result<(), String> {
    let bin = if player == "mpv" { "mpv" } else { "ffplay" };
    let mut cmd = std::process::Command::new(bin);
    if bin == "ffplay" { cmd.args(["-autoexit", "-loglevel", "error", "-window_title", "BangumiToday 播放器"]); } else { cmd.args(["--force-window=yes"]); }
    cmd.arg(file);
    cmd.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    cmd.spawn().map(|_| ()).map_err(|e| format!("无法启动外部播放器 {bin}：{e}（可在设置中切换 ffplay/mpv）"))
}
/// 通用 RSS 地址抓取解析：按主机自动适配 AniBT / Mikan / Comicat，其他地址按标准 RSS 解析。
pub fn fetch_rss_url(url: &str) -> Result<Vec<RssItem>, String> {
    let u = url.trim();
    if u.is_empty() { return Err("RSS 地址为空".into()); }
    let host = url::Url::parse(u).ok().and_then(|x| x.host_str().map(|s| s.to_string())).unwrap_or_default();
    let source = if host.contains("anibt") { "AniBT" } else if host.contains("mikan") { "Mikan" } else if host.contains("comicat") { "Comicat" } else { "RSS" };
    let xml = fetch_text(u, 26, Some(&format!("https://{host}/")))?;
    parse_rss_items(&xml, source)
}
