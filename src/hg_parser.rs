//! 解析层：移植上游 `src/native/catalog.js`、`hongguo.js`、`hongguo-search.js`、`xifan.js` 的解析规则。
//! 只读取来源页面里的 `_ROUTER_DATA` JSON 字面量，不执行任何脚本。
use crate::hg_model::*;
use regex::Regex;
use serde_json::Value;

const SITE: &str = "https://hongguoduanju.com";

pub fn clean_text(s: &str) -> String {
    let mut out = s.to_string();
    for (a, b) in [("&lt;", "<"), ("&gt;", ">"), ("&quot;", "\""), ("&#0?39;", "'"), ("&amp;", "&"), ("&nbsp;", " ")] {
        out = out.replace(a, b);
    }
    let re = Regex::new(r"<[^>]{1,80}>").unwrap();
    let stripped = re.replace_all(&out, "").trim().to_string();
    stripped.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn compatible_cover(raw: &str, base: &str) -> String {
    let u = raw.replace("\\u002F", "/").replace("\\/", "/").replace("\\u0026", "&").replace("&amp;", "&").trim().to_string();
    if u.is_empty() { return String::new(); }
    let u = if u.starts_with("//") { format!("https:{u}") } else if u.starts_with("/") { format!("{}{}", base.trim_end_matches('/'), u) } else { u };
    let lower = u.to_lowercase();
    if lower.contains(".heic") || lower.contains(".heif") { return String::new(); }
    if u.starts_with("http://") || u.starts_with("https://") { u } else { String::new() }
}

fn s(v: &Value, k: &str) -> String {
    match v.get(k) { Some(Value::String(x)) => x.trim().to_string(), Some(Value::Number(x)) => x.to_string(), _ => String::new() }
}
fn u32v(v: &Value, k: &str) -> u32 {
    match v.get(k) { Some(Value::Number(x)) => x.as_u64().unwrap_or(0) as u32,
        Some(Value::String(x)) => x.trim().parse::<u64>().unwrap_or(0).min(u32::MAX as u64) as u32, _ => 0 }
}
fn tags_of(v: &Value, key: &str) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(arr) = v.get(key).and_then(|x| x.as_array()) {
        for it in arr {
            let label = match it { Value::String(x) => x.clone(), _ => s(it, "name").or_else_nonempty(|| s(it, "tag_name")).or_else_nonempty(|| s(it, "title")) };
            let t = clean_text(&label);
            if !t.is_empty() && !out.contains(&t) { out.push(t); }
            if out.len() >= 4 { break; }
        }
    }
    out
}
trait OrElse { fn or_else_nonempty<F: FnOnce() -> String>(self, f: F) -> String; }
impl OrElse for String { fn or_else_nonempty<F: FnOnce() -> String>(self, f: F) -> String { if self.is_empty() { f() } else { self } } }

pub fn metadata(v: &Value) -> (String, String) {
    let label = s(v, "episode_right_text").chars().take(80).collect::<String>();
    let completion = if Regex::new(r"^(?:全\s*\d+\s*集|已完结|完结)$").unwrap().is_match(&label) { "completed" }
        else if Regex::new(r"连载|更新至\s*\d+\s*集").unwrap().is_match(&label) { "ongoing" } else { "unknown" };
    (label, completion.to_string())
}

/// 从 HTML 中提取 `_ROUTER_DATA = {...}` 的 JSON 对象（对应上游 readRouterData）。
pub fn extract_router_json(html: &str) -> Result<Value, String> {
    let bytes = html.as_bytes();
    let needle = b"_ROUTER_DATA";
    let pos = bytes.windows(needle.len()).position(|w| w == needle).ok_or_else(|| "来源页面未返回目录数据，请重试".to_string())?;
    let start = bytes[pos..].iter().position(|&b| b == b'{').map(|i| pos + i).ok_or_else(|| "目录数据不完整".to_string())?;
    let mut depth = 0i32; let mut quoted = false; let mut escaped = false;
    for i in start..bytes.len() {
        let c = bytes[i];
        if quoted {
            if escaped { escaped = false; } else if c == b'\\' { escaped = true; } else if c == b'"' { quoted = false; }
        } else if c == b'"' { quoted = true; } else if c == b'{' { depth += 1; }
        else if c == b'}' { depth -= 1; if depth == 0 { return serde_json::from_str(&html[start..=i]).map_err(|e| format!("来源目录 JSON 解析失败：{e}")); } }
    }
    Err("来源目录数据不完整，请重试".to_string())
}

pub fn parse_catalog(html: &str, category: &str, page: u32, site_base: &str) -> Result<BrowseResult, String> {
    let router = extract_router_json(html)?;
    let loader = router.get("loaderData").and_then(|x| x.as_object()).ok_or("来源页面未返回目录数据")?;
    let data = loader.values().find(|v| {
        v.pointer("/categoryRoute/contentType").and_then(|x| x.as_str()) == Some(category)
            || (v.get("categoryRoute").is_some() && v.get("recommendList").is_some())
    }).or_else(|| loader.values().find(|v| v.get("recommendList").is_some()))
        .ok_or("来源目录暂不可用，请重试或打开来源页面")?;
    if data.get("isSuccess").and_then(|x| x.as_bool()) == Some(false) { return Err("来源目录暂不可用，请重试".into()); }
    let rows = data.get("recommendList").and_then(|x| x.as_array()).ok_or("来源目录缺少片单")?;
    let mut seen = std::collections::HashSet::new();
    let mut results = Vec::new();
    for item in rows {
        let id = s(item, "series_id"); let title = clean_text(&s(item, "series_name"));
        if id.len() < 6 || !id.chars().all(|c| c.is_ascii_digit()) || title.is_empty() || !seen.insert(id.clone()) { continue; }
        let (label, comp) = metadata(item);
        results.push(Series {
            id: id.clone(), title, cover: compatible_cover(&s(item, "series_cover"), site_base),
            description: clean_text(&s(item, "series_intro")), tags: tags_of(item, "tags"),
            episode_count: u32v(item, "episode_cnt"), episode_label: label, completion: comp,
            source: "hongguo".into(), url: format!("{SITE}/detail?series_id={id}"), ..Default::default()
        });
    }
    let mut genres = Vec::new();
    if let Some(rows) = data.get("selectorList").and_then(|x| x.as_array()) {
        let re = Regex::new(r"^[a-z0-9-]+$").unwrap();
        for row in rows {
            if let Some(items) = row.get("items").and_then(|x| x.as_array()) {
                for it in items {
                    let slug = s(it, "selector_item_id"); let label = clean_text(&s(it, "show_name"));
                    if re.is_match(&slug) && !label.is_empty() && !genres.iter().any(|(a, _): &(String, String)| a == &slug) { genres.push((slug, label)); }
                }
            }
        }
    }
    let pg = data.get("pagination");
    let cur = pg.and_then(|p| p.get("pageNum")).and_then(|x| x.as_u64()).unwrap_or(page as u64) as u32;
    let total = pg.and_then(|p| p.get("total")).and_then(|x| x.as_u64()).unwrap_or(0) as u32;
    let total_pages = pg.and_then(|p| p.get("totalPages")).and_then(|x| x.as_u64()).unwrap_or(0) as u32;
    let page_title = data.pointer("/seo/title").and_then(|x| x.as_str()).unwrap_or("").to_string();
    Ok(BrowseResult { results, page: cur.max(1), total, total_pages, genres, page_title, updated: String::new(),
        message: if category == "comic" { "漫画属于图文阅读，暂不支持视频播放或下载；请切换「漫剧」或打开来源页面阅读。".into() } else { String::new() }, has_more: total_pages > cur })
}

pub fn parse_rank(html: &str, category: &str, page: u32, site_base: &str) -> Result<BrowseResult, String> {
    let router = extract_router_json(html)?;
    let loader = router.get("loaderData").and_then(|x| x.as_object()).ok_or("来源榜单暂不可用，请重试")?;
    let mut updated = String::new();
    let mut entries: Vec<&Value> = Vec::new();
    let mut cur = page; let mut total_pages = 0u32;
    for (k, v) in loader {
        if !k.starts_with("rank_") { continue; }
        if updated.is_empty() { updated = s(v, "updatedText"); }
        if let Some(c) = v.get("content") {
            if c.get("isSuccess").and_then(|x| x.as_bool()) != Some(false) {
                if let Some(list) = c.get("rankList").and_then(|x| x.as_array()) { entries.extend(list.iter()); }
                if let Some(pg) = c.get("pagination") {
                    cur = pg.get("pageNum").and_then(|x| x.as_u64()).unwrap_or(page as u64) as u32;
                    total_pages = pg.get("totalPages").and_then(|x| x.as_u64()).unwrap_or(0) as u32;
                }
            }
        }
    }
    if entries.is_empty() {
        // 兜底：SSR 卡片（对应上游 parseRanking 的 article 回退）
        let re_head = Regex::new(r#"<h2[^>]*id="?rank-title-(\d+)"?[^>]*>([\s\S]*?)</h2>"#).unwrap();
        let re_img = Regex::new(r#"<img[^>]*\bsrc="([^"]+)""#).unwrap();
        let mut seen = std::collections::HashSet::new();
        let mut results = Vec::new();
        for cap in re_head.captures_iter(html) {
            let id = cap[1].to_string(); if !seen.insert(id.clone()) { continue; }
            let title = clean_text(&cap[2]); if title.is_empty() { continue; }
            let cover = re_img.captures(&html[cap.get(0).unwrap().start()..]).map(|c| compatible_cover(&c[1], site_base)).unwrap_or_default();
            results.push(Series { id: id.clone(), title, cover, rank: results.len() as u32 + 1, source: "hongguo".into(),
                url: format!("{SITE}/detail?series_id={id}"), ..Default::default() });
        }
        if results.is_empty() { return Err("来源榜单暂不可用，请重试".into()); }
        return Ok(BrowseResult { results, page, total_pages: total_pages.max(1), updated, ..Default::default() });
    }
    let mut seen = std::collections::HashSet::new();
    let mut results = Vec::new();
    for it in entries {
        let id = { let a = s(it, "seriesId"); if a.is_empty() { s(it, "id") } else { a } };
        let title = clean_text(if s(it, "title").is_empty() { s(it, "series_name") } else { s(it, "title") }.as_str());
        let rank = u32v(it, "rank");
        if id.len() < 6 || !id.chars().all(|c| c.is_ascii_digit()) || title.is_empty() || rank == 0 || !seen.insert(id.clone()) { continue; }
        let (label, comp) = metadata(it);
        let episode_count = { let n = u32v(it, "episodeCount"); if n > 0 { n } else if let Some(v) = it.get("episodeVids").and_then(|x| x.as_array()) { v.len() as u32 } else { u32v(it, "episode_cnt") } };
        let heat = { let h = s(it, "heatText"); if h.is_empty() { s(it, "primaryMetricText") } else { h } };
        results.push(Series {
            id: id.clone(), title, cover: compatible_cover(if s(it, "cover").is_empty() { s(it, "series_cover") } else { s(it, "cover") }.as_str(), site_base),
            description: clean_text(&s(it, "description").or_else_nonempty(|| s(it, "series_intro"))),
            tags: tags_of(it, "tags"), episode_count, episode_label: label, completion: comp,
            source: "hongguo".into(), rank, heat, url: format!("{SITE}/detail?series_id={id}"),
        });
    }
    results.sort_by_key(|x| x.rank);
    Ok(BrowseResult { results, page: cur.max(1), total: 0, total_pages: total_pages.max(1), genres: vec![], page_title: String::new(), updated,
        message: String::new(), has_more: total_pages > cur })
}

pub fn parse_detail(html: &str, series_id: &str, site_base: &str) -> Result<Detail, String> {
    let router = extract_router_json(html)?;
    let loader = router.get("loaderData").and_then(|x| x.as_object()).ok_or("官网页面未找到剧集数据")?;
    let mut data: Option<&Value> = None; let mut detail_val: Option<&Value> = None;
    for v in loader.values() {
        if v.get("isSuccess").and_then(|x| x.as_bool()) == Some(false) { continue; }
        if let Some(sd) = v.get("seriesDetail") {
            if s(sd, "series_id") == series_id { data = Some(v); detail_val = Some(sd); break; }
        }
        if let Some(page) = v.get("detail_page") {
            if let Some(sd) = page.get("seriesDetail") {
                if s(sd, "series_id") == series_id { data = Some(page); detail_val = Some(sd); break; }
            }
        }
    }
    // 详情页偶尔把 detail_page 再包一层
    if detail_val.is_none() {
        for v in loader.values() {
            if let Some(dp) = v.get("detail_page") {
                if let Some(sd) = dp.get("seriesDetail") { if s(sd, "series_id") == series_id { data = Some(dp); detail_val = Some(sd); break; } }
            }
        }
    }
    let data = data.ok_or("官网返回的剧集与请求不一致或缺少剧集身份")?;
    let sd = detail_val.ok_or("官网缺少剧集信息")?;
    let mut episodes = Vec::new();
    if let Some(vids) = sd.get("vid_list").and_then(|x| x.as_array()) {
        for (i, v) in vids.iter().enumerate() {
            let vid = match v { Value::String(x) => x.clone(), Value::Number(x) => x.to_string(), _ => continue };
            if vid.is_empty() { continue; }
            episodes.push(Episode { index: i as u32 + 1, title: format!("第 {} 集", i + 1), vid, locked: false, play_url: String::new() });
        }
    }
    let accessible = sd.get("accessible_episode_cnt").and_then(|x| if x.is_number() { x.as_u64() } else { x.as_str().and_then(|z| z.parse().ok()) }).map(|x| x as u32);
    if let Some(n) = accessible { for ep in &mut episodes { if ep.index > n { ep.locked = true; } } }
    let total = u32v(sd, "episode_cnt").max(episodes.len() as u32);
    let raw_name = s(sd, "series_name");
    let title = clean_text(if raw_name.is_empty() { "未命名短剧" } else { raw_name.as_str() });
    let (label, comp) = metadata(sd);
    let rating = data.pointer("/seriesSocialInfo/rating").and_then(|x| x.as_f64()).or_else(|| sd.get("rating").and_then(|x| x.as_f64()));
    let cover = compatible_cover(&s(sd, "series_cover"), site_base);
    let note = if episodes.len() < total as usize {
        format!("官网公开分集 {} 集 / 全剧 {} 集；其余分集由上游 App 签名接口提供，原生版不内置该签名接口，未列出分集可在来源页面查看。", episodes.len(), total)
    } else { format!("官网公开分集 {} 集", episodes.len()) };
    Ok(Detail {
        series: Series { id: series_id.to_string(), title, cover, description: clean_text(&s(sd, "series_intro")), tags: tags_of(sd, "tags"),
            episode_count: total, episode_label: label, completion: comp, source: "hongguo".into(), url: format!("{SITE}/detail?series_id={series_id}"), ..Default::default() },
        episodes, accessible, note, rating,
    })
}

pub fn parse_hongguo_search(raw: &str, site_base: &str) -> Result<(Vec<Series>, u32), String> {
    let payload: Value = serde_json::from_str(raw).map_err(|_| "红果搜索接口返回异常数据".to_string())?;
    if let Some(code) = payload.get("code") { if code != 0 && code != "0" && !code.is_null() { return Err("红果搜索服务暂不可用，请稍后重试".into()); } }
    let arr = payload.get("searchList").and_then(|x| x.as_array()).ok_or("红果搜索返回异常数据")?;
    let mut results = Vec::new(); let mut seen = std::collections::HashSet::new();
    for item in arr {
        let v = item.get("video_data").filter(|x| x.as_object().map(|o| !o.is_empty()).unwrap_or(false)).unwrap_or(item);
        let mut id = s(v, "series_id"); if id.is_empty() { id = s(item, "series_id"); } if id.is_empty() { id = s(item, "keyword"); }
        id = id.trim().to_string();
        let mut title = clean_text(&s(v, "series_name")); if title.is_empty() { title = clean_text(&s(v, "series_title")); }
        if title.is_empty() { title = clean_text(&s(item, "name")); } if title.is_empty() { title = clean_text(&s(v, "title")); }
        if id.len() < 6 || !id.chars().all(|c| c.is_ascii_digit()) || title.is_empty() || !seen.insert(id.clone()) { continue; }
        let cover = { let c = s(v, "series_cover"); compatible_cover(if c.is_empty() { s(v, "cover") } else { c }.as_str(), site_base) };
        let mut tags = tags_of(v, "tags"); if tags.is_empty() { tags = tags_of(v, "category_list"); }
        let right = s(v, "episode_right_text");
        let re = Regex::new(r"(\d+)\s*集").unwrap();
        let ep_count = { let n = u32v(v, "episode_cnt"); if n > 0 { n } else { re.captures(&right).and_then(|c| c[1].parse().ok()).unwrap_or(0) } };
        let (label, comp) = metadata(v);
        results.push(Series { id: id.clone(), title, cover, description: clean_text(&s(v, "series_intro")), tags,
            episode_count: ep_count, episode_label: label, completion: comp, source: "hongguo".into(), url: format!("{SITE}/detail?series_id={id}"), ..Default::default() });
    }
    if results.is_empty() && !arr.is_empty() { return Err("红果搜索返回的条目无法识别".into()); }
    Ok((results, payload.get("totalCount").and_then(|x| x.as_u64()).unwrap_or(0) as u32))
}

// ---------- 西饭 ----------
pub fn xifan_contents(result: &Value) -> Vec<&Value> {
    let mut out = Vec::new();
    if let Some(els) = result.get("elements").and_then(|x| x.as_array()) {
        for el in els { if let Some(cs) = el.get("contents").and_then(|x| x.as_array()) { out.extend(cs.iter()); } }
    }
    out
}

pub fn parse_xifan_genres(result: &Value) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for c in xifan_contents(result) {
        if let Some(cat) = c.get("categoryItemVo") {
            let label = clean_text(&s(cat, "oppoCategory"));
            let id = cat.get("categoryId").and_then(|x| x.as_i64()).unwrap_or(0);
            if id > 0 && !label.is_empty() {
                let hexname: String = label.as_bytes().iter().map(|b| format!("{b:02x}")).collect();
                let slug = format!("{id}-{hexname}");
                if !out.iter().any(|(a, _)| a == &slug) { out.push((slug, label)); }
            }
        }
    }
    out
}

pub fn parse_xifan_list(result: &Value, page: u32, genres: &[(String, String)], filter_genre: &str) -> BrowseResult {
    let mut results = Vec::new(); let mut seen = std::collections::HashSet::new();
    for c in xifan_contents(result) {
        if let Some(v) = c.get("duanjuVo") {
            let source = s(v, "source"); let duanju = s(v, "duanjuId"); let title = clean_text(&s(v, "title"));
            if source.is_empty() || duanju.is_empty() || title.is_empty() { continue; }
            let id = format!("xifan:{source}:{duanju}");
            if !seen.insert(id.clone()) { continue; }
            results.push(Series { id: id.clone(), title, cover: compatible_cover(&s(v, "coverImageUrl"), ""), description: clean_text(&s(v, "desc")),
                tags: tags_of(v, "categories"), episode_count: u32v(v, "total"), source: "xifan".into(), url: String::new(),
                episode_label: format!("全 {} 集", u32v(v, "total")), ..Default::default() });
        }
    }
    // 西饭把“未指定题材”由调用方选默认；返回时始终附带全部分类
    let mut g: Vec<(String, String)> = vec![(String::new(), "全部".into())];
    g.extend(genres.iter().filter(|(slug, _)| slug != filter_genre).cloned());
    let has_more = result.get("hasMore").and_then(|x| x.as_bool()) == Some(true) && !results.is_empty();
    BrowseResult { results, page, total: 0, total_pages: if has_more { page + 1 } else { page }, genres: g,
        page_title: "西饭短剧".into(), message: "西饭为官方 App 聚合目录，支持全部分集在线播放与下载。".into(), has_more, ..Default::default() }
}

pub fn parse_xifan_detail(result: &Value, series_id: &str) -> Result<Detail, String> {
    let source = s(result, "source"); let duanju = s(result, "duanjuId");
    if format!("xifan:{source}:{duanju}") != series_id { return Err("西饭返回的剧集与请求不一致".into()); }
    let eps = result.get("episodeList").and_then(|x| x.as_array()).ok_or("西饭缺少分集列表")?;
    let title = clean_text(&s(result, "title"));
    let cover = compatible_cover(&s(result, "coverImageUrl"), "");
    let mut episodes = Vec::new();
    for e in eps {
        let ep_id = s(e, "episodeId"); if ep_id.is_empty() { continue; }
        let idx = u32v(e, "index");
        let mut ep_title = clean_text(&s(e, "title")); if ep_title.is_empty() { ep_title = format!("第 {idx} 集"); }
        let unlock = match e.get("unlock") { Some(Value::Bool(b)) => *b, Some(Value::String(x)) => x == "True" || x == "true", _ => false };
        episodes.push(Episode { index: if idx == 0 { episodes.len() as u32 + 1 } else { idx }, title: ep_title,
            vid: format!("{series_id}:{ep_id}"), locked: !unlock, play_url: s(e, "playUrl") });
    }
    episodes.sort_by_key(|x| x.index);
    if episodes.is_empty() { return Err("西饭分集列表为空".into()); }
    let total = episodes.len() as u32;
    Ok(Detail {
        series: Series { id: series_id.to_string(), title: if title.is_empty() { "未命名短剧".into() } else { title.clone() }, cover,
            description: clean_text(&s(result, "desc").or_else_nonempty(|| s(result, "description"))), tags: tags_of(result, "categories"),
            episode_count: total, episode_label: format!("全 {total} 集"), source: "xifan".into(), url: String::new(),
            completion: if total > 0 { "completed".into() } else { "unknown".into() }, ..Default::default() },
        episodes, accessible: None, note: "西饭分集来自官方 App 接口；标记「锁定」的分集当前未开放。".into(), rating: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn strips_markup() {
        assert_eq!(clean_text("那场<tag>婚</tag>礼没办成"), "那场婚礼没办成");
        assert!(compatible_cover("https://a/b.heic", "").is_empty());
    }
    #[test]
    fn extracts_router_data() {
        let html = r#"<script>window._ROUTER_DATA = {"loaderData":{"k":{"a":"}"}}}</script>"#;
        let v = extract_router_json(html).unwrap();
        assert_eq!(v["loaderData"]["k"]["a"], "}");
    }
    #[test]
    fn parse_search_payload() {
        let raw = r#"{"code":0,"totalCount":1,"searchList":[{"video_data":{"series_id":"12345678","series_name":"一村人养一个神","series_cover":"https://x/a.jpg","episode_cnt":"80","tags":["逆袭","爽文"]}}]}"#;
        let (r, total) = parse_hongguo_search(raw, "https://hongguoduanju.com").unwrap();
        assert_eq!(total, 1); assert_eq!(r[0].id, "12345678"); assert_eq!(r[0].episode_count, 80); assert_eq!(r[0].tags.len(), 2);
    }
    #[test]
    fn parse_xifan_items() {
        let raw: Value = serde_json::from_str(r#"{"elements":[{"contents":[{"duanjuVo":{"source":"huasheng","duanjuId":"5302","title":"那场<tag>婚</tag>礼没办成","total":55,"categories":["现代"],"coverImageUrl":"https://x/c.jpg"}}]}]}"#).unwrap();
        let r = parse_xifan_list(&raw, 1, &[], "");
        assert_eq!(r.results[0].id, "xifan:huasheng:5302"); assert_eq!(r.results[0].title, "那场婚礼没办成");
    }
}