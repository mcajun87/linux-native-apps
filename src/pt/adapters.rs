//! 站点适配器：按上游 lib/services/api/*.dart 重实现
//! M-Team / NexusPHP API / RousiPro / Unit3D / Gazelle / NexusPHPWeb(infoFinder) / PigGo(降级 NexusPHPWeb)
use crate::pt::html::{self, Document};
use crate::pt::model::*;
use crate::pt::sites;
use base64::Engine;
use md5::{Digest, Md5};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::time::Duration;

pub const UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/143.0.0.0 Safari/537.36";

pub fn client_for(prefs: &Prefs, allow_self_signed: bool) -> Result<reqwest::blocking::Client, String> {
    let mut b = reqwest::blocking::Client::builder()
        .connect_timeout(Duration::from_secs(prefs.connect_timeout_secs.max(3)))
        .timeout(Duration::from_secs(prefs.receive_timeout_secs.max(5)))
        .user_agent(UA);
    if allow_self_signed { b = b.danger_accept_invalid_certs(true); }
    if prefs.proxy_enabled && !prefs.proxy_host.trim().is_empty() {
        let auth = if !prefs.proxy_username.is_empty() { format!("{}:{}@", prefs.proxy_username, prefs.proxy_password) } else { String::new() };
        let url = format!("http://{}{}:{}", auth, prefs.proxy_host.trim(), prefs.proxy_port);
        if let Ok(p) = reqwest::Proxy::all(&url) { b = b.proxy(p); }
    }
    b.build().map_err(|e| format!("创建 HTTP 客户端失败: {e}"))
}

fn as_str(v: &Value) -> String { match v { Value::String(s) => s.clone(), Value::Null => String::new(), other => other.to_string() } }
fn v_get<'a>(v: &'a Value, k: &str) -> &'a Value { v.get(k).unwrap_or(&Value::Null) }
fn to_i64(v: &Value) -> i64 {
    match v { Value::Number(n) => n.as_i64().or_else(|| n.as_f64().map(|f| f as i64)).unwrap_or(0), Value::String(s) => s.trim().parse().unwrap_or_else(|_| parse_size(s)), _ => 0 }
}
fn to_f64(v: &Value) -> f64 {
    match v { Value::Number(n) => n.as_f64().unwrap_or(0.0), Value::String(s) => s.trim().parse().unwrap_or(0.0), _ => 0.0 }
}
fn page_of(v: &Value) -> i64 { to_i64(v).max(1) }

fn json_body(resp: reqwest::blocking::Response) -> Result<Value, String> {
    let status = resp.status();
    let text = resp.text().map_err(|e| format!("读取响应失败: {e}"))?;
    let trimmed = text.trim_start();
    // 某些站点返回 JSON 字符串（Gazelle 偶发），兼容之
    if trimmed.starts_with('"') {
        if let Ok(Value::String(inner)) = serde_json::from_str::<Value>(trimmed) { if let Ok(v) = serde_json::from_str::<Value>(&inner) { return Ok(v); } }
    }
    serde_json::from_str::<Value>(&text).map_err(|_| { let snip: String = text.chars().take(180).collect(); format!("站点返回非 JSON（HTTP {}）: {}", status.as_u16(), snip.replace('\n', " ")) })
}
fn ensure_ok(resp: reqwest::blocking::Response) -> Result<reqwest::blocking::Response, String> {
    let st = resp.status();
    if st.is_success() { Ok(resp) } else { Err(format!("HTTP {}: {}", st.as_u16(), st.canonical_reason().unwrap_or("请求失败"))) }
}

// ═══════════════════════ 公开入口 ═══════════════════════

pub fn search_site(prefs: &Prefs, cfg: &SiteConfig, keyword: &str, page: i64, only_fav: bool, additional: &HashMap<String, String>) -> Result<TorrentSearchResult, String> {
    let r = match cfg.site_type {
        SiteType::MTeam => search_mteam(prefs, cfg, keyword, page, only_fav, additional),
        SiteType::NexusPHP => search_nexusphp(prefs, cfg, keyword, page, only_fav, additional),
        SiteType::RousiPro => search_rousi(prefs, cfg, keyword, page, only_fav, additional),
        SiteType::Unit3D => search_unit3d(prefs, cfg, keyword, page, only_fav, additional),
        SiteType::Gazelle => search_gazelle(prefs, cfg, keyword, page, only_fav, additional),
        _ => search_nexusphp_web(prefs, cfg, keyword, page, only_fav, additional),
    }?;
    Ok(r)
}

pub fn fetch_profile(prefs: &Prefs, cfg: &SiteConfig) -> Result<MemberProfile, String> {
    let mut p = match cfg.site_type {
        SiteType::MTeam => profile_mteam(prefs, cfg),
        SiteType::NexusPHP => profile_nexusphp(prefs, cfg),
        SiteType::RousiPro => profile_rousi(prefs, cfg),
        SiteType::Unit3D => profile_unit3d(prefs, cfg),
        SiteType::Gazelle => profile_gazelle(prefs, cfg),
        _ => profile_nexusphp_web(prefs, cfg),
    }?;
    p.fetched_at = now_str();
    Ok(p)
}

pub fn fetch_detail(prefs: &Prefs, cfg: &SiteConfig, item: &TorrentItem) -> Result<String, String> {
    match cfg.site_type {
        SiteType::MTeam => detail_mteam(prefs, cfg, &item.id),
        SiteType::NexusPHP => detail_nexusphp(prefs, cfg, item),
        SiteType::RousiPro => detail_rousi(prefs, cfg, &item.id),
        SiteType::Unit3D => Ok(item.description.clone()),
        SiteType::Gazelle => detail_gazelle(prefs, cfg, &item.id),
        _ => detail_nexusphp_web(prefs, cfg, item),
    }
}

pub fn gen_dl_token(prefs: &Prefs, cfg: &SiteConfig, item: &TorrentItem, profile: Option<&MemberProfile>) -> Result<String, String> {
    match cfg.site_type {
        SiteType::MTeam => {
            let c = client_for(prefs, false)?;
            let r = c.post(format!("{}/api/torrent/genDlToken", cfg.base())).header("x-api-key", cfg.api_key.trim()).header("Accept", "application/json")
                .form(&[("id", item.id.as_str())]).send().map_err(|e| format!("生成下载链接失败: {e}"))?;
            let v = json_body(ensure_ok(r)?)?;
            if as_str(v_get(&v, "code")) != "0" { return Err(format!("生成下载链接失败: {}", as_str(v_get(&v, "message")))); }
            let url = v_get(&v, "data").as_str().unwrap_or("").to_string();
            if url.is_empty() { Err("下载链接为空".into()) } else { Ok(url) }
        }
        SiteType::NexusPHP => {
            if !item.download_url.is_empty() { return Ok(item.download_url.clone()); }
            let pass = if !cfg.pass_key.is_empty() { cfg.pass_key.clone() } else { profile.map(|p| p.pass_key.clone()).unwrap_or_default() };
            let uid = if !cfg.user_id.is_empty() { cfg.user_id.clone() } else { profile.map(|p| p.user_id.clone()).unwrap_or_default() };
            if pass.is_empty() || uid.is_empty() { return Err("站点配置缺少 passKey 或 userId，无法生成下载链接".into()); }
            let jwt = nexusphp_dl_hash(&pass, &item.id, &uid);
            Ok(format!("{}/download.php?downhash={}.{}", cfg.base(), uid, jwt))
        }
        SiteType::RousiPro => {
            let c = client_for(prefs, false)?;
            let r = c.get(format!("{}/api/v1/torrents/{}", cfg.base(), item.id)).bearer_auth(api_cred(cfg)).header("Accept", "application/json").send().map_err(|e| format!("生成下载链接失败: {e}"))?;
            let v = json_body(ensure_ok(r)?)?;
            if to_i64(v_get(&v, "code")) != 0 { return Err(format!("生成下载链接失败: {}", as_str(v_get(&v, "message")))); }
            let d = v_get(&v, "data");
            let u = as_str(v_get(d, "download_url"));
            if !u.is_empty() { return Ok(u); }
            if to_f64(v_get(d, "price")) > 0.0 || as_str(v_get(d, "is_purchased")) == "false" { Err("NEED_PURCHASE（该种子需要先购买）".into()) } else { Err("无法获取下载链接".into()) }
        }
        SiteType::Unit3D => {
            if !item.download_url.is_empty() { return Ok(html::absolute_url(&cfg.base(), &item.download_url)); }
            Err("该种子未提供下载链接".into())
        }
        SiteType::Gazelle => {
            if !item.download_url.is_empty() && item.download_url.starts_with("http") { return Ok(item.download_url.clone()); }
            let pass = profile.map(|p| p.pass_key.clone()).unwrap_or_default();
            let auth = profile.map(|p| p.auth_key.clone()).unwrap_or_default();
            let kv = sites::parse_cookie_kv(cfg.cred());
            let pk = if !cfg.pass_key.is_empty() { cfg.pass_key.clone() } else if !pass.is_empty() { pass } else { kv.get("passkey").or_else(|| kv.get("torrent_pass")).cloned().unwrap_or_default() };
            let ak = if !cfg.auth_key.is_empty() { cfg.auth_key.clone() } else if !auth.is_empty() { auth } else { kv.get("authkey").cloned().unwrap_or_default() };
            Ok(sites::build_download_url(&SiteConfig { pass_key: pk, auth_key: ak, ..cfg.clone() }, &item.id, "", ""))
        }
        _ => {
            if !item.download_url.is_empty() { return Ok(item.download_url.clone()); }
            { let pk = profile.map(|p| p.pass_key.clone()).unwrap_or_default(); let uid = profile.map(|p| p.user_id.clone()).unwrap_or_default(); Ok(sites::build_download_url(cfg, &item.id, &pk, &uid)) }
        }
    }
}

pub fn toggle_collection(prefs: &Prefs, cfg: &SiteConfig, torrent_id: &str, make: bool) -> Result<(), String> {
    match cfg.site_type {
        SiteType::MTeam => {
            let c = client_for(prefs, false)?;
            let r = c.post(format!("{}/api/torrent/collection", cfg.base())).header("x-api-key", cfg.api_key.trim()).header("Accept", "application/json")
                .form(&[("id", torrent_id), ("make", if make { "true" } else { "false" })]).send().map_err(|e| format!("收藏操作失败: {e}"))?;
            let v = json_body(ensure_ok(r)?)?;
            if as_str(v_get(&v, "code")) != "0" { return Err(format!("收藏操作失败: {}", as_str(v_get(&v, "message")))); }
            Ok(())
        }
        SiteType::NexusPHP => {
            let c = client_for(prefs, false)?;
            let ep = if make { "/api/v1/bookmarks" } else { "/api/v1/bookmarks/delete" };
            let r = c.post(format!("{}{}", cfg.base(), ep)).bearer_auth(api_cred(cfg)).header("Accept", "application/json").form(&[("torrent_id", torrent_id)]).send().map_err(|e| format!("收藏操作失败: {e}"))?;
            let v = json_body(ensure_ok(r)?)?;
            if !v_get(&v, "ret").is_null() && to_i64(v_get(&v, "ret")) != 0 { return Err(format!("收藏操作失败: {}", as_str(v_get(&v, "msg")))); }
            Ok(())
        }
        SiteType::Gazelle => {
            let c = client_for(prefs, false)?;
            let action = if make { "add" } else { "remove" };
            let r = c.get(format!("{}/bookmarks.php", cfg.base())).header("Cookie", cookie_header(cfg)).query(&[("action", action), ("type", "torrent"), ("id", torrent_id)]).send().map_err(|e| format!("收藏操作失败: {e}"))?;
            ensure_ok(r)?; Ok(())
        }
        SiteType::RousiPro => Err("该站点 API 不支持收藏".into()),
        SiteType::Unit3D => Err("该站点不支持通过 API 收藏".into()),
        _ => {
            let finder = cfg.info_finder.as_ref().ok_or("站点缺少 infoFinder 配置")?;
            let req = cfg.request.as_ref().and_then(|r| r.get(if make { "collect" } else { "unCollect" })).cloned();
            let (path, method, params, headers) = match req {
                Some(r) => (as_str(v_get(&r, "path")), as_str(v_get(&r, "method")), r.get("params").cloned().unwrap_or(json!({})), r.get("headers").cloned().unwrap_or(json!({}))),
                None => { let _ = finder; (if make { "/bookmark.php".to_string() } else { "/bookmark.php".to_string() }, "GET".to_string(), json!({"action": if make {"add"} else {"delete"}, "id": torrent_id}), json!({})) }
            };
            let (path, params) = substitute_request(&path, &params, cfg, &HashMap::from([("torrentId".to_string(), torrent_id.to_string())]), "");
            let c = client_for(prefs, false)?;
            let mut rb = if method.eq_ignore_ascii_case("POST") { c.post(format!("{}{}", cfg.base(), ensure_slash(&path))).header("Cookie", cookie_header(cfg)).form(&params) } else { c.get(format!("{}{}", cfg.base(), ensure_slash(&path))).header("Cookie", cookie_header(cfg)).query(&params) };
            rb = rb.header("Referer", format!("{}/", cfg.base())).header("User-Agent", UA);
            if let Some(o) = headers.as_object() { for (k, v) in o { if let Some(vs) = v.as_str() { if !k.starts_with('备') { rb = rb.header(k.as_str(), vs); } } } }
            ensure_ok(rb.send().map_err(|e| format!("收藏操作失败: {e}"))?)?;
            Ok(())
        }
    }
}

// ═══════════════════════ M-Team ═══════════════════════
fn mteam_post(prefs: &Prefs, cfg: &SiteConfig, path: &str, body: Option<&Value>, form: Option<&[(&str, &str)]>) -> Result<Value, String> {
    let c = client_for(prefs, false)?;
    let mut rb = c.post(format!("{}{}", cfg.base(), path)).header("x-api-key", cfg.api_key.trim()).header("Accept", "application/json").header("User-Agent", UA);
    if let Some(f) = form { rb = rb.form(f); } else if let Some(b) = body { rb = rb.json(b); } else { rb = rb.json(&json!({})); }
    let r = rb.send().map_err(|e| format!("请求 M-Team 失败: {e}"))?;
    let v = json_body(ensure_ok(r)?)?;
    if as_str(v_get(&v, "code")) != "0" { return Err(format!("M-Team 返回错误: {}", as_str(v_get(&v, "message")))); }
    Ok(v.get("data").cloned().unwrap_or(Value::Null))
}

fn search_mteam(prefs: &Prefs, cfg: &SiteConfig, keyword: &str, page: i64, only_fav: bool, additional: &HashMap<String, String>) -> Result<TorrentSearchResult, String> {
    let mut body = json!({"visible": 1, "pageNumber": page.max(1), "pageSize": 30});
    if !keyword.trim().is_empty() { body["keyword"] = json!(keyword.trim()); }
    if only_fav { body["onlyFav"] = json!(1); }
    for (k, v) in additional {
        if k == "mode" { body["mode"] = json!(v); continue; }
        if let Ok(j) = serde_json::from_str::<Value>(v) { body[k] = j; } else { body[k] = json!(v); }
    }
    let d = mteam_post(prefs, cfg, "/api/torrent/search", Some(&body), None)?;
    let list = d.get("data").and_then(|x| x.as_array()).cloned().unwrap_or_default();
    let tids: Vec<Value> = list.iter().map(|it| v_get(it, "id").clone()).collect();
    let mut history_map: HashMap<String, i64> = HashMap::new();
    let mut peer_set: Vec<String> = vec![];
    if !tids.is_empty() {
        if let Ok(h) = mteam_post(prefs, cfg, "/api/tracker/queryHistory", Some(&json!({"tids": tids})), None) {
            if let Some(hm) = h.get("historyMap").and_then(|x| x.as_object()) { for (k, v) in hm { history_map.insert(k.clone(), to_i64(v_get(v, "timesCompleted"))); } }
            if let Some(pm) = h.get("peerMap").and_then(|x| x.as_object()) { for (k, _) in pm { peer_set.push(k.clone()); } }
        }
    }
    let mut items = Vec::new();
    for it in &list {
        let status = v_get(it, "status");
        let promo = v_get(status, "promotionRule");
        let mut discount_s = as_str(v_get(promo, "discount"));
        if discount_s.is_empty() || discount_s == "null" { discount_s = as_str(v_get(status, "discount")); }
        let mut end_s = as_str(v_get(promo, "endTime"));
        if end_s.is_empty() || end_s == "null" { end_s = as_str(v_get(status, "discountEndTime")); }
        let topping = to_i64(v_get(status, "toppingLevel"));
        if topping == 1 { discount_s = "FREE".into(); end_s = as_str(v_get(status, "toppingEndTime")); }
        let name = as_str(v_get(it, "name"));
        let small = as_str(v_get(it, "smallDescr"));
        let imgs: Vec<String> = v_get(it, "imageList").as_array().map(|a| a.iter().map(|x| x.to_string().trim_matches('"').to_string()).collect()).unwrap_or_default();
        let mut tags = TagType::match_text(&format!("{} {}", name, small), Some(&cfg.tag_mapping));
        if let Some(ls) = v_get(it, "labelsNew").as_array() {
            for l in ls { let s = as_str(l); if let Some(t) = TagType::from_map_value(cfg.tag_mapping.get(&s).map(|x| x.as_str()).unwrap_or(&s)) { if !tags.contains(&t) { tags.push(t); } } }
        }
        let id = as_str(v_get(it, "id"));
        let ds = match history_map.get(&id) { Some(&t) if t > 0 => "completed", Some(_) if peer_set.contains(&id) => "downloading", _ => "" };
        items.push(TorrentItem {
            id: id.clone(), name, small_descr: small, discount: DiscountType::parse(&discount_s), discount_end_time: parse_time_str(&json!(end_s)),
            seeders: to_i64(v_get(status, "seeders")), leechers: to_i64(v_get(status, "leechers")), size_bytes: to_i64(v_get(it, "size")),
            cover: imgs.first().cloned().unwrap_or_default(), image_list: imgs, download_status: ds.into(),
            collection: v_get(it, "collection").as_bool().unwrap_or(false), created_date: parse_time_str(v_get(it, "createdDate")),
            douban_rating: as_str(v_get(it, "doubanRating")), imdb_rating: as_str(v_get(it, "imdbRating")), is_top: topping > 0,
            tags, comments: to_i64(v_get(status, "comments")), site_id: cfg.id.clone(), site_name: cfg.name.clone(),
            detail_url: format!("{}/detail/{}", cfg.base(), id), ..Default::default()
        });
    }
    Ok(TorrentSearchResult { page_number: page_of(v_get(&d, "pageNumber")), page_size: to_i64(v_get(&d, "pageSize")).max(30), total: to_i64(v_get(&d, "total")), total_pages: page_of(v_get(&d, "totalPages")), items })
}
fn profile_mteam(prefs: &Prefs, cfg: &SiteConfig) -> Result<MemberProfile, String> {
    let d = mteam_post(prefs, cfg, "/api/member/profile", None, Some(&[]))?;
    let mc = v_get(&d, "memberCount");
    let ms = v_get(&d, "memberStatus");
    let mut p = MemberProfile {
        username: as_str(v_get(&d, "username")), bonus: to_f64(v_get(mc, "bonus")), share_rate: to_f64(v_get(mc, "shareRate")),
        uploaded_bytes: to_i64(v_get(mc, "uploaded")), downloaded_bytes: to_i64(v_get(mc, "downloaded")),
        user_id: as_str(v_get(&d, "id")), last_access: parse_time_str(v_get(ms, "lastBrowse")), ..Default::default()
    };
    if let Ok(bd) = mteam_post(prefs, cfg, "/api/tracker/mybonus", None, Some(&[])) { p.bonus_per_hour = to_f64(v_get(v_get(&bd, "formulaParams"), "finalBs")); }
    if let Ok(sd) = mteam_post(prefs, cfg, "/api/tracker/myPeerStatistics", None, Some(&[])) { p.seeding_size_bytes = to_i64(v_get(&sd, "seederSize")); }
    Ok(p)
}

fn detail_mteam(prefs: &Prefs, cfg: &SiteConfig, id: &str) -> Result<String, String> {
    let d = mteam_post(prefs, cfg, "/api/torrent/detail", None, Some(&[("id", id)]))?;
    Ok(as_str(v_get(&d, "descr")))
}

// ═══════════════════════ NexusPHP API ═══════════════════════
fn api_cred(cfg: &SiteConfig) -> String { if !cfg.api_key.is_empty() { cfg.api_key.trim().to_string() } else { cfg.cred().trim().to_string() } }
pub fn nexusphp_dl_hash(passkey: &str, id: &str, userid: &str) -> String {
    let date = chrono::Local::now().format("%Y%m%d").to_string();
    let key = format!("{:x}", Md5::digest(format!("{}{}{}", passkey, date, userid).as_bytes()));
    let header = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(r#"{"alg":"HS256","typ":"JWT"}"#);
    let exp = chrono::Local::now().timestamp() + 3600;
    let payload_json = format!("{{\"id\":\"{}\",\"exp\":{}}}", id.replace('"', ""), exp);
    let payload = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(payload_json.as_bytes());
    let signing_input = format!("{}.{}", header, payload);
    use hmac::{Hmac, Mac};
    let mut mac = <Hmac<sha2::Sha256> as Mac>::new_from_slice(key.as_bytes()).unwrap();
    mac.update(signing_input.as_bytes());
    let sig = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes());
    format!("{}.{}", signing_input, sig)
}

fn profile_nexusphp(prefs: &Prefs, cfg: &SiteConfig) -> Result<MemberProfile, String> {
    let c = client_for(prefs, false)?;
    let r = c.get(format!("{}/api/v1/profile", cfg.base())).bearer_auth(api_cred(cfg)).header("Accept", "application/json")
        .query(&[("include_fields[user]", "seeding_leeching_data")]).send().map_err(|e| format!("获取用户资料失败: {e}"))?;
    let v = json_body(ensure_ok(r)?)?;
    if to_i64(v_get(&v, "ret")) != 0 { return Err(format!("获取用户资料失败: {}", as_str(v_get(&v, "msg")))); }
    let d = v_get(v_get(&v, "data"), "data");
    Ok(MemberProfile {
        username: as_str(v_get(d, "username")), bonus: to_f64(v_get(d, "bonus")), share_rate: to_f64(v_get(d, "share_ratio")),
        uploaded_bytes: to_i64(v_get(d, "uploaded")), downloaded_bytes: to_i64(v_get(d, "downloaded")), user_id: as_str(v_get(d, "id")),
        last_access: parse_time_str(v_get(d, "last_access")), bonus_per_hour: to_f64(v_get(d, "seed_bonus_per_hour")),
        seeding_size_bytes: to_i64(v_get(v_get(d, "seeding_leeching_data"), "seeding_size")), ..Default::default()
    })
}

fn search_nexusphp(prefs: &Prefs, cfg: &SiteConfig, keyword: &str, page: i64, only_fav: bool, additional: &HashMap<String, String>) -> Result<TorrentSearchResult, String> {
    let c = client_for(prefs, false)?;
    let mut url = format!("{}/api/v1/torrents", cfg.base());
    let mut q: Vec<(String, String)> = vec![("page".into(), page.max(1).to_string()), ("per_page".into(), "30".into()), ("include_fields[torrent]".into(), "download_url,has_bookmarked,active_status".into())];
    if !keyword.trim().is_empty() { q.push(("filter[title]".into(), keyword.trim().into())); }
    if only_fav { q.push(("filter[bookmark]".into(), "1".into())); }
    for (k, v) in additional {
        if k == "category" {
            let mut it = v.splitn(2, '#');
            let cat = it.next().unwrap_or("");
            if !cat.is_empty() { url.push_str(&format!("/{}", cat)); }
            if let Some(sub) = it.next() { if !sub.is_empty() { q.push(("filter[category]".into(), sub.into())); } }
        } else { q.push((k.clone(), v.clone())); }
    }
    let r = c.get(&url).bearer_auth(api_cred(cfg)).header("Accept", "application/json").header("Content-Type", "application/json").query(&q).send().map_err(|e| format!("搜索失败: {e}"))?;
    let v = json_body(ensure_ok(r)?)?;
    if to_i64(v_get(&v, "ret")) != 0 { return Err(format!("搜索失败: {}", as_str(v_get(&v, "msg")))); }
    let d = v_get(&v, "data");
    let meta = v_get(d, "meta");
    let mut items = Vec::new();
    for it in v_get(d, "data").as_array().cloned().unwrap_or_default() {
        let mut promo = "Normal".to_string();
        if let Some(p) = it.get("promotion_info") { if !p.is_null() { promo = as_str(v_get(p, "text")); } }
        let name = as_str(v_get(&it, "name")); let small = as_str(v_get(&it, "small_descr"));
        let mut tags = TagType::match_text(&format!("{} {}", name, small), Some(&cfg.tag_mapping));
        if let Some(tl) = it.get("tags").and_then(|x| x.as_array()) {
            for t in tl { let tn = as_str(v_get(t, "name")); let mapped = cfg.tag_mapping.get(&tn).map(|x| x.as_str()).unwrap_or(&tn); if let Some(tt) = TagType::from_map_value(mapped) { if !tags.contains(&tt) { tags.push(tt); } } }
        }
        let ds = { let s = as_str(v_get(v_get(&it, "active_status"), "active_status")).to_lowercase(); if s == "leeching" { "downloading" } else if s == "seeding" || s == "inactivity" { "completed" } else { "" } };
        let id = as_str(v_get(&it, "id"));
        items.push(TorrentItem {
            id: id.clone(), name, small_descr: small, discount: DiscountType::parse(&promo), discount_end_time: String::new(),
            download_url: as_str(v_get(&it, "download_url")), seeders: to_i64(v_get(&it, "seeders")), leechers: to_i64(v_get(&it, "leechers")),
            size_bytes: to_i64(v_get(&it, "size")), download_status: ds.into(), collection: v_get(&it, "has_bookmarked").as_bool().unwrap_or(false),
            cover: as_str(v_get(&it, "cover")), created_date: parse_time_str(&json!(format!("{}:00", as_str(v_get(&it, "added"))))),
            is_top: as_str(v_get(&it, "pos_state")) != "normal", tags, comments: to_i64(v_get(&it, "comments")),
            site_id: cfg.id.clone(), site_name: cfg.name.clone(), detail_url: format!("{}/details.php?id={}", cfg.base(), id), ..Default::default()
        });
    }
    Ok(TorrentSearchResult { page_number: page_of(v_get(meta, "current_page")), page_size: to_i64(v_get(meta, "per_page")).max(1), total: to_i64(v_get(meta, "total")), total_pages: page_of(v_get(meta, "last_page")), items })
}
fn detail_nexusphp(prefs: &Prefs, cfg: &SiteConfig, item: &TorrentItem) -> Result<String, String> {
    if !item.description.is_empty() { return Ok(item.description.clone()); }
    let c = client_for(prefs, false)?;
    let r = c.get(format!("{}/api/v1/detail/{}?includes=extra", cfg.base(), item.id)).bearer_auth(api_cred(cfg)).header("Accept", "application/json").send().map_err(|e| format!("获取种子详情失败: {e}"))?;
    let v = json_body(ensure_ok(r)?)?;
    Ok(as_str(v_get(v_get(v_get(v_get(&v, "data"), "data"), "extra"), "descr")))
}

// ═══════════════════════ RousiPro ═══════════════════════
fn rousi_promo(t: i64) -> DiscountType {
    match t { 2 => DiscountType::Free, 4 => DiscountType::TwoXFree, 5 => DiscountType::P50, 6 => DiscountType::TwoX50, 7 => DiscountType::P30, _ => DiscountType::Normal }
}
fn profile_rousi(prefs: &Prefs, cfg: &SiteConfig) -> Result<MemberProfile, String> {
    let c = client_for(prefs, false)?;
    let r = c.get(format!("{}/api/v1/profile", cfg.base())).bearer_auth(api_cred(cfg)).header("Accept", "application/json").query(&[("include_fields[user]", "seeding_leeching_data")]).send().map_err(|e| format!("获取用户资料失败: {e}"))?;
    let v = json_body(ensure_ok(r)?)?;
    if to_i64(v_get(&v, "code")) != 0 { return Err(format!("获取用户资料失败: {}", as_str(v_get(&v, "message")))); }
    let d = v_get(&v, "data");
    Ok(MemberProfile {
        username: as_str(v_get(d, "username")), bonus: to_f64(v_get(d, "karma")), share_rate: to_f64(v_get(d, "ratio")),
        uploaded_bytes: to_i64(v_get(d, "uploaded")), downloaded_bytes: to_i64(v_get(d, "downloaded")), user_id: as_str(v_get(d, "id")),
        last_access: parse_time_str(v_get(d, "last_active_at")), bonus_per_hour: to_f64(v_get(d, "seeding_karma_per_hour")),
        seeding_size_bytes: to_i64(v_get(v_get(d, "seeding_leeching_data"), "seeding_size")), ..Default::default()
    })
}
fn search_rousi(prefs: &Prefs, cfg: &SiteConfig, keyword: &str, page: i64, _only_fav: bool, additional: &HashMap<String, String>) -> Result<TorrentSearchResult, String> {
    let c = client_for(prefs, false)?;
    let mut q = vec![("page".to_string(), page.max(1).to_string()), ("page_size".into(), "30".into())];
    if !keyword.trim().is_empty() { q.push(("keyword".into(), keyword.trim().into())); }
    if let Some(cat) = additional.get("category") { q.push(("category".into(), cat.clone())); }
    let r = c.get(format!("{}/api/v1/torrents", cfg.base())).bearer_auth(api_cred(cfg)).header("Accept", "application/json").query(&q).send().map_err(|e| format!("搜索失败: {e}"))?;
    let v = json_body(ensure_ok(r)?)?;
    if to_i64(v_get(&v, "code")) != 0 { return Err(format!("搜索失败: {}", as_str(v_get(&v, "message")))); }
    let d = v_get(&v, "data");
    let mut items = Vec::new();
    for m in v_get(d, "torrents").as_array().cloned().unwrap_or_default() {
        let title = as_str(v_get(&m, "title"));
        let id = { let u = as_str(v_get(&m, "uuid")); if u.is_empty() { as_str(v_get(&m, "id")) } else { u } };
        let promo = m.get("promotion").cloned().unwrap_or(Value::Null);
        items.push(TorrentItem {
            id: id.clone(), name: title.clone(), small_descr: as_str(v_get(&m, "subtitle")), discount: rousi_promo(to_i64(v_get(&promo, "type"))),
            discount_end_time: parse_time_str(v_get(&promo, "until")), seeders: to_i64(v_get(&m, "seeders")), leechers: to_i64(v_get(&m, "leechers")),
            size_bytes: to_i64(v_get(&m, "size")), created_date: parse_time_str(v_get(&m, "created_at")), cover: as_str(v_get(&m, "cover_image")),
            tags: TagType::match_text(&title, Some(&cfg.tag_mapping)), site_id: cfg.id.clone(), site_name: cfg.name.clone(), detail_url: format!("{}/details.php?id={}", cfg.base(), id), ..Default::default()
        });
    }
    Ok(TorrentSearchResult { page_number: page_of(v_get(d, "page")), page_size: to_i64(v_get(d, "page_size")).max(1), total: to_i64(v_get(d, "total")), total_pages: page_of(v_get(d, "total_pages")), items })
}
fn detail_rousi(prefs: &Prefs, cfg: &SiteConfig, id: &str) -> Result<String, String> {
    let c = client_for(prefs, false)?;
    let r = c.get(format!("{}/api/v1/torrents/{}", cfg.base(), id)).bearer_auth(api_cred(cfg)).header("Accept", "application/json").send().map_err(|e| format!("获取种子详情失败: {e}"))?;
    let v = json_body(ensure_ok(r)?)?;
    let info = v_get(&v, "data");
    let mut out = String::new();
    if let Some(imgs) = info.get("images").and_then(|x| x.as_array()) { for im in imgs { let u = as_str(v_get(im, "url")); if !u.is_empty() { out.push_str(&format!("[img]{}[/img]\n", u)); } } if !out.is_empty() { out.push('\n'); } }
    out.push_str(&as_str(v_get(info, "description")));
    Ok(out)
}

// ═══════════════════════ Unit3D ═══════════════════════
fn profile_unit3d(prefs: &Prefs, cfg: &SiteConfig) -> Result<MemberProfile, String> {
    let c = client_for(prefs, false)?;
    let r = c.get(format!("{}/api/users", cfg.base())).bearer_auth(api_cred(cfg)).header("Accept", "application/json").send().map_err(|e| format!("获取用户资料失败: {e}"))?;
    let v = json_body(ensure_ok(r)?)?;
    let arr = v_get(&v, "data").as_array().cloned().unwrap_or_default();
    let mut user = arr.first().cloned().ok_or("未找到当前用户数据")?;
    for u in &arr { let attrs = u.get("attributes").unwrap_or(u); if v_get(u, "is_me").as_bool() == Some(true) || v_get(attrs, "is_me").as_bool() == Some(true) { user = u.clone(); break; } }
    let attrs = user.get("attributes").unwrap_or(&user);
    Ok(MemberProfile { username: as_str(v_get(attrs, "username")), share_rate: to_f64(v_get(attrs, "ratio")), uploaded_bytes: to_i64(v_get(attrs, "uploaded")), downloaded_bytes: to_i64(v_get(attrs, "downloaded")), user_id: as_str(v_get(&user, "id")), ..Default::default() })
}
fn search_unit3d(prefs: &Prefs, cfg: &SiteConfig, keyword: &str, page: i64, _only_fav: bool, additional: &HashMap<String, String>) -> Result<TorrentSearchResult, String> {
    let c = client_for(prefs, false)?;
    let mut q: Vec<(String, String)> = vec![("page".into(), page.max(1).to_string()), ("perPage".into(), "30".into())];
    if !keyword.trim().is_empty() { q.push(("name".into(), keyword.trim().into())); }
    for (k, v) in additional { q.push((k.clone(), v.clone())); }
    let r = c.get(format!("{}/api/torrents/filter", cfg.base())).bearer_auth(api_cred(cfg)).header("Accept", "application/json").query(&q).send().map_err(|e| format!("搜索失败: {e}"))?;
    let v = json_body(ensure_ok(r)?)?;
    let mut items = Vec::new();
    for it in v_get(&v, "data").as_array().cloned().unwrap_or_default() {
        let a = if it.get("attributes").is_some() { v_get(&it, "attributes") } else { &it };
        let meta = v_get(a, "meta");
        let discount = if v_get(a, "freeleech").as_bool() == Some(true) || as_str(v_get(a, "freeleech_type")) == "Free" { DiscountType::Free } else if v_get(a, "doubleup").as_bool() == Some(true) || as_str(v_get(a, "freeleech_type")) == "Double Up" { DiscountType::TwoXFree } else { DiscountType::Normal };
        let id = { let x = as_str(v_get(&it, "id")); if x.is_empty() { as_str(v_get(a, "id")) } else { x } };
        let name = as_str(v_get(a, "name"));
        let mut dl = as_str(v_get(a, "download_link")); if !dl.is_empty() { dl = html::absolute_url(&cfg.base(), &dl); }
        items.push(TorrentItem { id: id.clone(), name: name.clone(), small_descr: as_str(v_get(a, "subhead")), description: as_str(v_get(a, "description")),
            size_bytes: to_i64(v_get(a, "size")), created_date: parse_time_str(v_get(a, "created_at")), seeders: to_i64(v_get(a, "seeders")), leechers: to_i64(v_get(a, "leechers")),
            discount, cover: { let p = as_str(v_get(meta, "poster")); if p.is_empty() { as_str(v_get(a, "poster")) } else { p } }, comments: to_i64(v_get(a, "comments")),
            download_url: dl, tags: TagType::match_text(&name, Some(&cfg.tag_mapping)), site_id: cfg.id.clone(), site_name: cfg.name.clone(), detail_url: format!("{}/torrents/{}", cfg.base(), id), ..Default::default() });
    }
    let meta = v_get(&v, "meta");
    Ok(TorrentSearchResult { page_number: page.max(1), page_size: 30, total: to_i64(v_get(meta, "total")), total_pages: page_of(v_get(meta, "last_page")), items })
}

// ═══════════════════════ Gazelle ═══════════════════════
fn gazelle_get(prefs: &Prefs, cfg: &SiteConfig, query: &[(String, String)]) -> Result<Value, String> {
    let c = client_for(prefs, false)?;
    let r = c.get(format!("{}/ajax.php", cfg.base())).header("Cookie", cookie_header(cfg)).header("Accept", "application/json").query(query).send().map_err(|e| format!("请求 Gazelle 失败: {e}"))?;
    let v = json_body(ensure_ok(r)?)?;
    if as_str(v_get(&v, "status")) != "success" { return Err(format!("请求失败: {}", as_str(v_get(&v, "error")))); }
    Ok(v.get("response").cloned().unwrap_or(Value::Null))
}
fn html_unescape(s: &str) -> String { s.replace("&amp;", "&").replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&#39;", "'") }
fn profile_gazelle(prefs: &Prefs, cfg: &SiteConfig) -> Result<MemberProfile, String> {
    let d = gazelle_get(prefs, cfg, &[("action".into(), "index".into())])?;
    let us = v_get(&d, "userstats");
    Ok(MemberProfile { username: as_str(v_get(&d, "username")), bonus: to_f64(v_get(us, "bonusPoints")), share_rate: to_f64(v_get(us, "ratio")),
        uploaded_bytes: to_i64(v_get(us, "uploaded")), downloaded_bytes: to_i64(v_get(us, "downloaded")), user_id: as_str(v_get(&d, "id")),
        pass_key: as_str(v_get(&d, "passkey")), auth_key: as_str(v_get(&d, "authkey")), last_access: parse_time_str(v_get(us, "lastAccess")),
        bonus_per_hour: to_f64(v_get(us, "seedingBonusPointsPerHour")), seeding_size_bytes: to_i64(v_get(us, "seedingSize")), ..Default::default() })
}
fn search_gazelle(prefs: &Prefs, cfg: &SiteConfig, keyword: &str, page: i64, only_fav: bool, additional: &HashMap<String, String>) -> Result<TorrentSearchResult, String> {
    let mut q: Vec<(String, String)> = vec![("action".into(), if only_fav { "bookmarks".into() } else { "browse".into() }), ("page".into(), page.max(1).to_string())];
    if only_fav { q.push(("type".into(), "torrents".into())); }
    if !keyword.trim().is_empty() { q.push(("searchstr".into(), keyword.trim().into())); }
    for (k, v) in additional { q.push((k.clone(), v.clone())); }
    let d = gazelle_get(prefs, cfg, &q)?;
    let groups = d.get(if only_fav { "bookmarks" } else { "results" }).and_then(|x| x.as_array()).cloned().unwrap_or_default();
    let mut items = Vec::new();
    for g in &groups {
        let gname = { let a = as_str(v_get(g, "groupName")); if a.is_empty() { as_str(v_get(g, "name")) } else { a } };
        let artist = html_unescape(&as_str(v_get(g, "artist")));
        let cover = { let c = as_str(v_get(g, "cover")); if c.is_empty() { as_str(v_get(g, "image")) } else { c } };
        for t in v_get(g, "torrents").as_array().cloned().unwrap_or_default() {
            let id = { let a = as_str(v_get(&t, "torrentId")); if a.is_empty() { as_str(v_get(&t, "id")) } else { a } };
            let extra = ["remasterTitle", "resolution", "source", "codec", "subtitles"].iter().map(|k| as_str(v_get(&t, k))).filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" ");
            let title = format!("{}{} - {} / {} {}", if artist.is_empty() { String::new() } else { format!("{} - ", artist) }, gname, as_str(v_get(&t, "format")), as_str(v_get(&t, "encoding")), if extra.is_empty() { String::new() } else { format!("[{}]", extra) });
            let free = if only_fav { v_get(&t, "freeTorrent").as_bool() == Some(true) || v_get(&t, "isFreeleech").as_bool() == Some(true) } else { v_get(&t, "isFreeleech").as_bool() == Some(true) };
            let mut item = TorrentItem { id, name: title.clone(), discount: if free { DiscountType::Free } else { DiscountType::Normal }, seeders: to_i64(v_get(&t, "seeders")), leechers: to_i64(v_get(&t, "leechers")),
                size_bytes: to_i64(v_get(&t, "size")), created_date: parse_time_str(v_get(&t, "time")), cover: cover.clone(), douban_rating: as_str(v_get(g, "doubanRating")), imdb_rating: as_str(v_get(g, "imdbRating")),
                collection: v_get(g, "bookmarked").as_bool() == Some(true), tags: TagType::match_text(&title, Some(&cfg.tag_mapping)), site_id: cfg.id.clone(), site_name: cfg.name.clone(), ..Default::default() };
            item.detail_url = format!("{}/torrents.php?torrentid={}", cfg.base(), item.id);
            item.download_url = sites::build_download_url(cfg, &item.id, "", "");
            items.push(item);
        }
    }
    let pages = page_of(v_get(&d, "pages"));
    let total = to_i64(v_get(&d, "total")).max(items.len() as i64);
    Ok(TorrentSearchResult { page_number: page.max(1), page_size: 30, total, total_pages: pages, items })
}
fn detail_gazelle(prefs: &Prefs, cfg: &SiteConfig, id: &str) -> Result<String, String> {
    let v = gazelle_get(prefs, cfg, &[("action".into(), "torrent".into()), ("id".into(), id.to_string())])?;
    let t = v_get(&v, "torrent");
    let mut s = as_str(v_get(t, "description"));
    if s.is_empty() { s = as_str(v_get(&v, "wikiBody")); }
    Ok(s)
}

// ═══════════════════════ NexusPHPWeb（infoFinder / HTML）═══════════════════════
fn cookie_header(cfg: &SiteConfig) -> String {
    let raw = cfg.cred().trim().to_string();
    if raw.is_empty() { return String::new(); }
    if raw.contains('=') { raw } else { format!("uid={}; passkey={}", cfg.user_id, raw) }
}
fn ensure_slash(p: &str) -> String { if p.starts_with('/') { p.to_string() } else { format!("/{}", p) } }

fn subst(vars: &HashMap<String, String>, s: &str) -> String {
    let mut out = s.to_string();
    for (k, v) in vars { out = out.replace(&format!("{{{}}}", k), v); }
    out
}
fn substitute_request(path: &str, params: &Value, cfg: &SiteConfig, extra: &HashMap<String, String>, pass_key: &str) -> (String, Vec<(String, String)>) {
    let mut vars: HashMap<String, String> = HashMap::new();
    vars.insert("baseUrl".into(), cfg.base());
    vars.insert("passKey".into(), pass_key.to_string());
    vars.insert("userId".into(), cfg.user_id.clone());
    for (k, v) in extra { vars.insert(k.clone(), v.clone()); }
    let p = subst(&vars, path);
    let mut q = Vec::new();
    if let Some(o) = params.as_object() {
        for (k, v) in o {
            let raw = if let Some(s) = v.as_str() { s.to_string() } else if v.is_null() { String::new() } else { v.to_string() };
            // 与上游一致：占位符未提供值时省略参数
            if raw.contains("{categoryId}") && vars.get("categoryId").map(|x| x.is_empty()).unwrap_or(true) { continue; }
            if raw.contains("{onlyFav}") && vars.get("onlyFav").map(|x| x.is_empty()).unwrap_or(true) { continue; }
            q.push((k.clone(), subst(&vars, &raw)));
        }
    }
    (p, q)
}

fn req_value<'a>(cfg: &'a SiteConfig, path: &[&str]) -> Option<&'a Value> {
    let mut cur = cfg.request.as_ref()?;
    for p in path { cur = cur.get(*p)?; }
    Some(cur)
}

fn search_nexusphp_web(prefs: &Prefs, cfg: &SiteConfig, keyword: &str, page: i64, only_fav: bool, additional: &HashMap<String, String>) -> Result<TorrentSearchResult, String> {
    let finder = cfg.info_finder.clone().unwrap_or(Value::Null);
    let cat_raw = additional.get("category").cloned().unwrap_or_default();
    let special = cat_raw.starts_with("special");
    let category_id = if special || cat_raw.contains('#') { cat_raw.rsplit('#').next().unwrap_or("").to_string() } else { cat_raw.clone() };
    let action = if special { "special" } else { "normal" };
    let req_cfg = req_value(cfg, &["search", action]).cloned().unwrap_or_else(|| json!({"path": if special {"/special.php"} else {"/torrents.php"}, "method": "GET", "params": {"incldead": 1, "inclbookmarked": "{onlyFav}", "search": "{keyword}", "page": "{page}", "pageSize": "{pageSize}", "cat": "{categoryId}"}}));
    let method = as_str(v_get(&req_cfg, "method")); let method = if method.is_empty() { "GET".to_string() } else { method };
    let path_tpl = { let p = as_str(v_get(&req_cfg, "path")); if p.is_empty() { "/torrents.php".into() } else { p } };
    let mut vars = HashMap::new();
    vars.insert("keyword".into(), keyword.to_string());
    vars.insert("page".into(), (page.max(1) - 1).to_string());
    vars.insert("pageSize".into(), "100".into());
    vars.insert("categoryId".into(), category_id.clone());
    vars.insert("onlyFav".into(), if only_fav { "1".into() } else { String::new() });
    let pass_key = { let pk = as_str(v_get(cfg.info_finder.as_ref().unwrap_or(&Value::Null), "passKey")); let _ = pk; if !cfg.pass_key.is_empty() { cfg.pass_key.clone() } else { let kv = sites::parse_cookie_kv(cfg.cred()); kv.get("passkey").cloned().unwrap_or_default() } };
    vars.insert("passKey".into(), pass_key.clone());
    let (path, mut qs) = substitute_request(&path_tpl, v_get(&req_cfg, "params"), cfg, &vars, &pass_key);
    for (k, v) in additional { if k != "category" { qs.push((k.clone(), v.clone())); } }
    let url = format!("{}{}", cfg.base(), ensure_slash(&path));
    let c = client_for(prefs, false)?;
    let mut rb = if method.eq_ignore_ascii_case("POST") { c.post(&url).header("Cookie", cookie_header(cfg)).header("Content-Type", "application/x-www-form-urlencoded").form(&qs) } else { c.get(&url).header("Cookie", cookie_header(cfg)).query(&qs) };
    rb = rb.header("User-Agent", UA).header("Referer", format!("{}/", cfg.base()));
    let r = ensure_ok(rb.send().map_err(|e| format!("请求站点失败: {e}"))?)?;
    let final_url = r.url().to_string();
    let html = r.text().map_err(|e| format!("读取页面失败: {e}"))?;
    Ok(parse_nexusphp_web_html(&html, &final_url, cfg, &finder, page, &pass_key))
}

fn rule_val(doc: &Document, row: usize, fields: &Value, name: &str, vars: &HashMap<String, String>) -> String {
    let rule = match fields.get(name) { Some(r) if !r.is_null() && r.as_object().map(|o| !o.is_empty()).unwrap_or(false) => r, _ => return String::new() };
    if let Some(v) = rule.get("value").and_then(|x| x.as_str()) { return subst(vars, v); }
    html::finder_field(doc, row, rule).unwrap_or_default()
}

pub fn parse_nexusphp_web_html(html_text: &str, final_url: &str, cfg: &SiteConfig, finder: &Value, page: i64, pass_key: &str) -> TorrentSearchResult {
    let doc = Document::parse(html_text);
    let base = { let u = final_url.split('?').next().unwrap_or(""); let b = cfg.base(); if u.starts_with(b.as_str()) { b } else { b } };
    let mut base_vars: HashMap<String, String> = HashMap::new();
    base_vars.insert("baseUrl".into(), base.clone()); base_vars.insert("passKey".into(), pass_key.to_string()); base_vars.insert("userId".into(), cfg.user_id.clone());
    // 先尝试 infoFinder 配置
    let sec = finder.get("search").cloned().unwrap_or(Value::Null);
    let rows_sel = sec.get("rows").and_then(|r| r.get("selector")).and_then(|s| s.as_str()).unwrap_or("");
    let fields = sec.get("fields").cloned().unwrap_or(json!({}));
    let mut items: Vec<TorrentItem> = Vec::new();
    if !rows_sel.is_empty() {
        let rows = html::select_extended(&doc, 0, rows_sel);
        for row in rows {
            let id = rule_val(&doc, row, &fields, "torrentId", &base_vars);
            if id.is_empty() { continue; }
            let mut vars = base_vars.clone(); vars.insert("torrentId".into(), id.clone());
            let name = rule_val(&doc, row, &fields, "torrentName", &vars);
            if name.is_empty() { continue; }
            items.push(build_web_item(&doc, row, &fields, &base_vars, &mut vars, id, name, cfg, final_url));
        }
    }
    // 兜底：通用 NexusPHP 表格解析（当配置缺失或选择器不匹配时）
    if items.is_empty() { items = parse_generic_nexusphp(html_text, base.as_str(), cfg, pass_key); }
    // 总页数
    let mut total_pages = 1i64;
    if let Some(tp) = finder.get("totalPages") { let v = html::finder_section_field(&doc, &json!({"totalPages": tp}), "totalPages", "totalPages"); if let Ok(n) = v.trim().parse::<i64>() { total_pages = n.max(1); } }
    if total_pages <= 1 { total_pages = parse_total_pages_generic(html_text).max(1); }
    TorrentSearchResult { page_number: page.max(1), page_size: 100, total: items.len() as i64 * total_pages.max(1), total_pages, items }
}

fn build_web_item(doc: &Document, row: usize, fields: &Value, base_vars: &HashMap<String, String>, vars: &mut HashMap<String, String>, id: String, name: String, cfg: &SiteConfig, _final_url: &str) -> TorrentItem {
    let get = |k: &str| rule_val(doc, row, fields, k, vars);
    let descr = get("description");
    let tag_s = get("tag");
    let discount_s = get("discount");
    let end_s = get("discountEndTime");
    let mut dl = get("downloadUrl");
    if dl.starts_with("##") { dl = dl[2..].to_string(); }
    if dl.is_empty() { dl = sites::build_download_url(cfg, &id, pass_key_of(vars), cfg.user_id.as_str()); }
    else if !dl.starts_with("http") && dl.starts_with('/') { dl = format!("{}{}", cfg.base(), dl); }
    let seeders_s = get("seedersText"); let leechers_s = get("leechersText"); let size_s = get("sizeText");
    let dl_status_s = get("downloadStatus");
    let collection_s = get("collection"); let is_top_s = get("isTop"); let cover_s = get("cover");
    let create_s = get("createDate"); let douban = get("doubanRating"); let imdb = get("imdbRating");
    let _ = base_vars;
    let download_status = if dl_status_s.trim().is_empty() { String::new() } else { let n = dl_status_s.trim().parse::<i64>().unwrap_or(-1); if n >= 100 { "completed".into() } else if n > 0 { "downloading".into() } else { String::new() } };
    let mut tags = TagType::match_text(&format!("{} {} {}", name, descr, tag_s), Some(&cfg.tag_mapping));
    for t in tag_s.split(|c: char| c == ',' || c == ' ' || c == '|' || c == '，') { let t = t.trim(); if t.is_empty() { continue; } let mapped = cfg.tag_mapping.get(t).map(|x| x.as_str()).unwrap_or(t); if let Some(tt) = TagType::from_map_value(mapped) { if !tags.contains(&tt) { tags.push(tt); } } }
    // 收藏图标判断（上游按选择器能否命中 + 文本判断）
    let col_hit = !collection_s.is_empty() || { let r = fields.get("collection"); r.and_then(|x| html::finder_field(doc, row, x)).map(|s| !s.is_empty()).unwrap_or(false) };
    let col_bool = col_hit && { let l = collection_s.to_lowercase(); !(l.contains("none") || l.contains("unbookmark") || l.contains("del") || l.contains("uncollect")) };
    TorrentItem {
        id: id.clone(), name, small_descr: descr, discount: DiscountType::parse(&discount_s), discount_end_time: end_s, download_url: dl,
        detail_url: format!("{}/details.php?id={}", cfg.base(), id), seeders: first_num(&seeders_s), leechers: first_num(&leechers_s), size_bytes: parse_size(&size_s),
        cover: cover_s, download_status, collection: col_bool, created_date: create_s, douban_rating: douban, imdb_rating: imdb,
        is_top: !is_top_s.is_empty(), tags, site_id: cfg.id.clone(), site_name: cfg.name.clone(), ..Default::default()
    }
}
fn pass_key_of(vars: &HashMap<String, String>) -> &str { vars.get("passKey").map(|s| s.as_str()).unwrap_or("") }
fn first_num(s: &str) -> i64 {
    let re = regex::Regex::new(r"-?\d+").unwrap();
    re.find(s).and_then(|m| m.as_str().parse().ok()).unwrap_or(0)
}
fn parse_total_pages_generic(html: &str) -> i64 {
    let mut max = 0;
    let re = regex::Regex::new(r#"(?i)maxpage\s*=\s*(\d+)|[?&](?:page|p)=(\d+)"#).unwrap();
    for c in re.captures_iter(html) { for i in 1..=2 { if let Some(m) = c.get(i) { if let Ok(n) = m.as_str().parse::<i64>() { max = max.max(n); } } } }
    max.max(1)
}

/// 通用 NexusPHP 种子表解析：直接对经典 `table.torrents tr` + `details.php?id=` 做正则抓取。
fn parse_generic_nexusphp(html: &str, base: &str, cfg: &SiteConfig, pass_key: &str) -> Vec<TorrentItem> {
    let doc = Document::parse(html);
    let mut out = Vec::new();
    let tables = doc.select(0, "table.torrents, table.torrent_table");
    let mut rows: Vec<usize> = Vec::new();
    for t in tables { for r in doc.select(t, "tr") { if !rows.contains(&r) { rows.push(r); } } }
    if rows.is_empty() { for r in doc.select(0, "tr") { if doc.text_of(r).contains("details.php") { rows.push(r); } } }
    let re_id = regex::Regex::new(r"details\.php\?id=(\d+)").unwrap();
    let re_href = regex::Regex::new(r#"href\s*=\s*["']([^"']*details\.php\?id=\d+[^"']*)["']"#).unwrap();
    for r in rows {
        let t = doc.text_of(r);
        if t.trim().is_empty() { continue; }
        let mut id = String::new(); let mut href = String::new();
        for h in re_href.captures_iter(&t) { let _ = h; break; }
        // 查找名为 a[href*="details.php?id="] 的元素属性（text_of 不含属性，重新用选择器）
        for a in doc.select(r, "a") {
            if let Some(h) = doc.attr(a, "href") { if h.contains("details.php?id=") { if let Some(c) = re_id.captures(h) { id = c[1].to_string(); href = h.to_string(); break; } } }
        }
        if id.is_empty() { continue; }
        let _ = href;
        let links = doc.select(r, "a");
        let mut name = String::new();
        for a in &links { if doc.attr(*a, "href").map(|h| h.contains("details.php?id=")).unwrap_or(false) { let txt = doc.text_of(*a); if txt.len() > name.len() { name = txt; } } }
        if name.is_empty() { name = t.chars().take(120).collect(); }
        // 优惠图标
        let mut discount = DiscountType::Normal; let mut end_s = String::new();
        for im in doc.select(r, "img") {
            let cls = doc.attr(im, "class").unwrap_or(""); let alt = doc.attr(im, "alt").unwrap_or(""); let title = doc.attr(im, "title").unwrap_or("");
            if cls.starts_with("pro_") || alt.to_lowercase().contains("free") || title.contains("免费") { discount = DiscountType::parse(alt); if discount == DiscountType::Normal { discount = DiscountType::Free; } }
            if let Some(om) = doc.attr(im, "onmouseover") { if let Some(c) = regex::Regex::new(r#"<span title=\"(.*?)\""#).unwrap().captures(om) { if end_s.is_empty() { end_s = c[1].to_string(); } } }
        }
        // 列：size 通常为第 5 列，seeders 6，leechers 7
        let tds = doc.select(r, "td");
        let cols: Vec<String> = tds.iter().map(|&x| doc.text_of(x)).collect();
        let find_size = cols.iter().find(|c| regex::Regex::new(r"(?i)\d+(\.\d+)?\s*(GB|MB|KB|TB|GiB|MiB|GiB)").unwrap().is_match(c) && c.trim().len() < 30).cloned().unwrap_or_default();
        let mut nums: Vec<i64> = Vec::new();
        for c in cols.iter().rev() { let tr = c.trim(); if let Ok(n) = tr.replace(',', "").parse::<i64>() { nums.push(n); } if nums.len() >= 4 { break; } }
        let (seeders, leechers) = if nums.len() >= 2 { (nums[1], nums[0]) } else { (0, 0) };
        let time = { let re_t = regex::Regex::new(r"\d{4}-\d{2}-\d{2}\s+\d{2}:\d{2}(:\d{2})?").unwrap(); re_t.find(&t).map(|m| m.as_str().to_string()).unwrap_or_default() };
        let mut dl = sites::build_download_url(cfg, &id, pass_key, &cfg.user_id);
        if dl.contains("download.php") && !pass_key.is_empty() && dl.contains("passkey=") { /* ok */ }
        let tags = TagType::match_text(&name, Some(&cfg.tag_mapping));
        if !out.iter().any(|x: &TorrentItem| x.id == id) {
            out.push(TorrentItem { id: id.clone(), name, discount, discount_end_time: end_s, download_url: std::mem::take(&mut dl), detail_url: format!("{}/details.php?id={}", base, id),
                seeders, leechers, size_bytes: parse_size(&find_size), created_date: time, tags, site_id: cfg.id.clone(), site_name: cfg.name.clone(), ..Default::default() });
        }
    }
    out
}

fn profile_nexusphp_web(prefs: &Prefs, cfg: &SiteConfig) -> Result<MemberProfile, String> {
    let finder = cfg.info_finder.clone().unwrap_or(Value::Null);
    let c = client_for(prefs, false)?;
    let mut p = MemberProfile::default();
    let ui = finder.get("userInfo").cloned().unwrap_or(Value::Null);
    let ui_path = as_str(v_get(&ui, "path")); let ui_path = if ui_path.is_empty() { "usercp.php".to_string() } else { ui_path };
    let r = c.get(format!("{}/{}", cfg.base(), ui_path.trim_start_matches('/'))).header("Cookie", cookie_header(cfg)).header("User-Agent", UA).header("Referer", format!("{}/", cfg.base())).send().map_err(|e| format!("获取用户资料失败: {e}"))?;
    let html_text = ensure_ok(r)?.text().map_err(|e| e.to_string())?;
    let doc = Document::parse(&html_text);
    let field = |name: &str| -> String {
        let rule = ui.get("fields").and_then(|f| f.get(name));
        if let Some(rule) = rule {
            if let Some(rows) = ui.get("rows") {
                let sel = rows.get("selector").and_then(|s| s.as_str()).unwrap_or("");
                let rows_v = if sel.is_empty() { vec![0usize] } else { html::select_extended(&doc, 0, sel) };
                for row in rows_v { if let Some(v) = html::finder_field(&doc, row, rule) { if !v.trim().is_empty() { return v; } } }
            }
        }
        String::new()
    };
    p.user_id = field("userId"); p.username = field("userName");
    let _ratio_s = field("ratio");
    p.share_rate = field("ratio").trim().parse().unwrap_or(0.0);
    p.uploaded_bytes = parse_size(&field("upload"));
    p.downloaded_bytes = parse_size(&field("download"));
    p.bonus = field("bonus").replace(',', "").trim().parse().unwrap_or(0.0);
    p.last_access = now_str();
    // PassKey
    if let Some(pk) = finder.get("passKey") {
        let path = as_str(v_get(pk, "path")); let path = if path.is_empty() { "usercp.php".into() } else { path };
        if path == ui_path {
            if let Some(rows) = pk.get("rows") { let sel = rows.get("selector").and_then(|s| s.as_str()).unwrap_or(""); if !sel.is_empty() {
                if let Some(row) = html::select_extended(&doc, 0, sel).into_iter().next() { if let Some(rule) = pk.get("fields").and_then(|f| f.get("passKey")) { p.pass_key = html::finder_field(&doc, row, rule).unwrap_or_default(); } }
            } }
        } else {
            if let Ok(r2) = c.get(format!("{}/{}", cfg.base(), path.trim_start_matches('/'))).header("Cookie", cookie_header(cfg)).header("User-Agent", UA).send() {
                if let Ok(t2) = ensure_ok(r2).and_then(|x| x.text().map_err(|e| e.to_string())) {
                    let d2 = Document::parse(&t2);
                    p.pass_key = html::finder_section_field(&d2, &finder, "passKey", "passKey");
                }
            }
        }
    }
    if p.pass_key.is_empty() { p.pass_key = sites::parse_cookie_kv(cfg.cred()).get("passkey").cloned().unwrap_or_default(); }
    // 每小时魔力（可选）
    if let Some(bph) = finder.get("bonusPerHour") {
        let path = as_str(v_get(bph, "path")); if !path.is_empty() {
            if let Ok(r3) = c.get(format!("{}/{}", cfg.base(), path.trim_start_matches('/'))).header("Cookie", cookie_header(cfg)).header("User-Agent", UA).send() {
                if let Ok(t3) = ensure_ok(r3).and_then(|x| x.text().map_err(|e| e.to_string())) { let d3 = Document::parse(&t3); p.bonus_per_hour = html::finder_section_field(&d3, &finder, "bonusPerHour", "bonusPerHour").trim().parse().unwrap_or(0.0); }
            }
        }
    }
    if p.username.is_empty() && p.user_id.is_empty() && p.uploaded_bytes == 0 && p.downloaded_bytes == 0 { return Err("未能解析用户资料，请检查 Cookie 是否有效或站点 infoFinder 配置".into()); }
    if !p.user_id.is_empty() { /* keep */ }
    Ok(p)
}

fn detail_nexusphp_web(prefs: &Prefs, cfg: &SiteConfig, item: &TorrentItem) -> Result<String, String> {
    if !item.description.is_empty() { return Ok(item.description.clone()); }
    let finder = cfg.info_finder.clone().unwrap_or(Value::Null);
    let c = client_for(prefs, false)?;
    let url = if !item.detail_url.is_empty() { item.detail_url.clone() } else { format!("{}/details.php?id={}", cfg.base(), item.id) };
    let r = c.get(&url).header("Cookie", cookie_header(cfg)).header("User-Agent", UA).header("Referer", format!("{}/", cfg.base())).send().map_err(|e| format!("获取种子详情失败: {e}"))?;
    let t = ensure_ok(r)?.text().map_err(|e| e.to_string())?;
    let doc = Document::parse(&t);
    let rows_sel = finder.get("detail").and_then(|d| d.get("rows")).and_then(|r| r.get("selector")).and_then(|s| s.as_str()).unwrap_or("div#kdescr");
    let nodes = html::select_extended(&doc, 0, rows_sel);
    if let Some(&n) = nodes.first() { let txt = doc.text_of(n); if !txt.is_empty() { return Ok(txt); } }
    // 兜底 #kdescr 正则
    if let Some(pos) = t.find("id=\"kdescr\"") { let rest = &t[pos..]; let end = rest.find("</td>").unwrap_or(rest.len().min(8000)); let frag = Document::parse(&format!("<div>{}</div>", &rest[rest.find('>').map(|x| x + 1).unwrap_or(0)..end])); let txt = frag.text_of(0); if !txt.is_empty() { return Ok(txt); } }
    Ok("（页面未包含可解析的简介，可能需要登录 Cookie 或站点结构特殊）".into())
}