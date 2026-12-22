//! Bilibili API 客户端：移植自上游 src/bili_meta.ts / src/qr_bili.ts / src/socks_http.ts 与 scripts/sync.py 的 B 站枚举逻辑。
use base64::Engine;
use chrono::Utc;
use md5::{Digest, Md5};
use percent_encoding::{percent_encode, AsciiSet, NON_ALPHANUMERIC};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36";
const ENC_SET: &AsciiSet = &NON_ALPHANUMERIC.remove(b'-').remove(b'_').remove(b'.').remove(b'~');

pub fn qenc(s: &str) -> String { percent_encode(s.as_bytes(), ENC_SET).to_string() }
fn now_ms() -> i64 { SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0) }
fn md5_hex(s: &str) -> String { let mut h = Md5::new(); h.update(s.as_bytes()); hex::encode(h.finalize()) }
fn strip_tags(s: &str) -> String { let re = regex::Regex::new(r"<[^>]+>").unwrap(); re.replace_all(s, "").to_string() }
fn vstr(v: &Value, k: &str) -> String {
    match v.get(k) { Some(Value::String(s)) => s.clone(), Some(Value::Number(n)) => n.to_string(), Some(Value::Bool(b)) => b.to_string(), _ => String::new() }
}
fn vnum(v: &Value, k: &str) -> i64 {
    match v.get(k) { Some(Value::Number(n)) => n.as_i64().unwrap_or_else(|| n.as_f64().unwrap_or(0.0) as i64), Some(Value::String(s)) => s.parse().unwrap_or(0), _ => 0 }
}
fn base_default() -> String { std::env::var("BILI_SYNC_BILI_BASE").ok().filter(|s| !s.trim().is_empty()).unwrap_or_else(|| "https://api.bilibili.com".into()) }
fn passport_default() -> String { std::env::var("BILI_SYNC_PASSPORT_BASE").ok().filter(|s| !s.trim().is_empty()).unwrap_or_else(|| "https://passport.bilibili.com".into()) }

#[derive(Clone)]
pub struct BiliClient {
    pub base: String,
    pub cookie: String,
    pub client: reqwest::blocking::Client,
}
impl BiliClient {
    pub fn new(base: Option<String>, cookie: String) -> Self {
        let client = reqwest::blocking::Client::builder().timeout(Duration::from_secs(25)).build().unwrap_or_else(|_| reqwest::blocking::Client::new());
        Self { base: base.unwrap_or_else(base_default), cookie, client }
    }
    pub fn from_cookie(cookie: String) -> Self { Self::new(None, cookie) }
    pub fn cookie_from_settings(st: &crate::model::AppState) -> String {
        let mut parts = vec![];
        for (key, name) in [("sessdata","SESSDATA"),("bili_jct","bili_jct"),("buvid3","buvid3"),("buvid4","buvid4"),("dedeuserid","DedeUserID"),("dedeuserid_ck_md5","DedeUserID__ckMd5"),("ac_time_value","ac_time_value")] {
            let v = st.s(key); if !v.is_empty() { parts.push(format!("{}={}", name, v)); }
        }
        parts.join("; ")
    }
    fn get_raw(&self, url: &str, with_cookie: bool) -> Result<reqwest::blocking::Response, String> {
        let mut req = self.client.get(url).header("User-Agent", UA).header("Referer", "https://www.bilibili.com/").header("Origin", "https://www.bilibili.com").header("Accept", "application/json, text/plain, */*");
        if with_cookie && !self.cookie.is_empty() { req = req.header("Cookie", &self.cookie); }
        let r = req.send().map_err(|e| format!("请求失败: {}", e))?;
        let status = r.status();
        if status.as_u16() == 412 { return Err("B站风控 HTTP 412 Precondition Failed（请稍后重试或在设置中填写 B站凭证 Cookie）".into()); }
        if !status.is_success() { return Err(format!("B站接口 HTTP {}", status)); }
        Ok(r)
    }
    fn get_json_url(&self, url: &str, with_cookie: bool) -> Result<Value, String> {
        let r = self.get_raw(url, with_cookie)?;
        let text = r.text().map_err(|e| e.to_string())?;
        serde_json::from_str(&text).map_err(|_| format!("B站接口返回非JSON: {}", text.chars().take(80).collect::<String>()))
    }
    fn api(&self, path: &str) -> Result<Value, String> { self.api_with_cookie(path, true) }
    fn api_with_cookie(&self, path: &str, with_cookie: bool) -> Result<Value, String> {
        let url = format!("{}{}", self.base.trim_end_matches('/'), path);
        let j = self.get_json_url(&url, with_cookie)?;
        let code = j.get("code").and_then(|v| v.as_i64()).unwrap_or(0);
        if code != 0 { let msg = vstr(&j, "message"); return Err(if msg.is_empty() { format!("B站接口错误 {}", code) } else { format!("B站接口错误 {}: {}", code, msg) }); }
        Ok(j)
    }
    fn get_bytes(&self, url: &str) -> Result<Vec<u8>, String> {
        let r = self.client.get(url).header("User-Agent", UA).header("Referer", "https://www.bilibili.com/").send().map_err(|e| e.to_string())?;
        if !r.status().is_success() { return Err(format!("HTTP {}", r.status())); }
        Ok(r.bytes().map_err(|e| e.to_string())?.to_vec())
    }

    fn wbi_key(&self) -> Result<String, String> {
        let j = self.api("/x/web-interface/nav").unwrap_or(Value::Null);
        let img = j.pointer("/data/wbi_img/img_url").and_then(|v| v.as_str()).unwrap_or("");
        let sub = j.pointer("/data/wbi_img/sub_url").and_then(|v| v.as_str()).unwrap_or("");
        if img.is_empty() || sub.is_empty() { return Err("未获取到 WBI key".into()); }
        let mut raw = String::new();
        for u in [img, sub] { if let Some(last) = u.rsplit('/').next() { raw.push_str(last.split('.').next().unwrap_or("")); } }
        let tab = [46,47,18,2,53,8,23,32,15,50,10,31,58,3,45,35,27,43,5,49,33,9,42,19,29,28,14,39,12,38,41,13,37,48,7,16,24,55,40,61,26,17,0,1,60,51,30,4,22,25,54,21,56,59,6,63,57,62,11,36,20,34,44,52];
        let chars: Vec<char> = raw.chars().collect();
        let key: String = tab.iter().filter_map(|&i| chars.get(i).copied()).collect();
        Ok(key.chars().take(32).collect())
    }
    fn wbi_signed(&self, path: &str, params: &[(&str, String)]) -> Result<String, String> {
        let key = self.wbi_key()?;
        let mut p: Vec<(String, String)> = params.iter().filter(|(_, v)| !v.is_empty()).map(|(k, v)| (k.to_string(), v.clone())).collect();
        p.push(("wts".into(), (now_ms() / 1000).to_string()));
        p.sort_by(|a, b| a.0.cmp(&b.0));
        let q = p.iter().map(|(k, v)| format!("{}={}", qenc(k), qenc(v))).collect::<Vec<_>>().join("&");
        let w_rid = md5_hex(&format!("{}{}", q, key));
        Ok(format!("{}?{}&w_rid={}", path, q, w_rid))
    }

    /// 解析视频源名称（对齐 resolveSourceName）
    pub fn resolve_source_name(&self, kind: &str, raw_id: &str) -> Result<String, String> {
        let id = raw_id.trim();
        if kind == "watch_later" { return Ok("稍后再看".into()); }
        match kind {
            "submission" => {
                let re1 = regex::Regex::new(r"space\.bilibili\.com/(\d+)").unwrap(); let re2 = regex::Regex::new(r"^(\d+)$").unwrap();
                let mid = re1.captures(id).or_else(|| re2.captures(id)).map(|c| c[1].to_string()).ok_or("请输入UP主 mid 或空间链接（space.bilibili.com/xxx）")?;
                let j = self.api(&format!("/x/web-interface/card?mid={}", mid))?;
                let name = j.pointer("/data/card/name").and_then(|v| v.as_str()).unwrap_or("");
                if name.is_empty() { Err("未获取到UP主名称".into()) } else { Ok(name.to_string()) }
            }
            "favorite" => {
                let fid = regex::Regex::new(r"[?&](?:fid|media_id)=(\d+)").unwrap().captures(id).or_else(|| regex::Regex::new(r"favlist/(\d+)").unwrap().captures(id)).or_else(|| regex::Regex::new(r"^(\d+)$").unwrap().captures(id)).map(|c| c[1].to_string()).ok_or("请输入收藏夹 media_id 或收藏夹链接")?;
                let j = self.api(&format!("/x/v3/fav/folder/info?media_id={}", fid))?;
                let title = j.pointer("/data/title").and_then(|v| v.as_str()).unwrap_or("");
                if title.is_empty() { Err("未获取到收藏夹名称".into()) } else { Ok(title.to_string()) }
            }
            "bangumi" => {
                let sid = regex::Regex::new(r"(?i)(?:ss|season_id=)(\d+)").unwrap().captures(id).or_else(|| regex::Regex::new(r"^(\d+)$").unwrap().captures(id)).map(|c| c[1].to_string()).ok_or("请输入番剧 ss 号或番剧链接")?;
                let j = self.api(&format!("/pgc/view/web/season?season_id={}", sid))?;
                let title = j.pointer("/result/title").or_else(|| j.pointer("/data/title")).and_then(|v| v.as_str()).unwrap_or("");
                if title.is_empty() { Err("未获取到番剧名称".into()) } else { Ok(title.to_string()) }
            }
            "manga" => Err("漫画名称无法自动获取，请手动填写名称".into()),
            "pugv" => Err("课程名称无法自动获取，请手动填写名称".into()),
            "collection" => {
                let mid = regex::Regex::new(r"space\.bilibili\.com/(\d+)").unwrap().captures(id).or_else(|| regex::Regex::new(r"^(\d+)[:,]").unwrap().captures(id)).map(|c| c[1].to_string());
                let sid = regex::Regex::new(r"[?&]sid=(\d+)").unwrap().captures(id).or_else(|| regex::Regex::new(r"/lists/(\d+)").unwrap().captures(id)).or_else(|| regex::Regex::new(r"season_id=(\d+)").unwrap().captures(id)).map(|c| c[1].to_string());
                let (Some(mid), Some(sid)) = (mid, sid) else { return Err("合集请填带 mid 和 sid 的链接（如 space.bilibili.com/xxx/lists/yyy）".into()); };
                let j = self.api(&format!("/x/polymer/web-space/seasons_series_list?mid={}&page_num=1&page_size=100", mid))?;
                let lists = j.pointer("/data/items_lists/seasons_list").or_else(|| j.pointer("/data/items_lists/series_list")).and_then(|v| v.as_array()).cloned().unwrap_or_default();
                for s in lists { let m = s.get("meta").unwrap_or(&s);
                    if vstr(m, "season_id") == sid || vstr(m, "series_id") == sid { let n = if m.get("name").is_some() { vstr(m, "name") } else { vstr(m, "title") }; if !n.is_empty() { return Ok(n); } } }
                Err("未找到该合集，请手动填写名称".into())
            }
            "youtube" => {
                let url = format!("https://www.youtube.com/oembed?url={}&format=json", qenc(id));
                let r = self.client.get(&url).header("User-Agent", UA).timeout(Duration::from_secs(12)).send().map_err(|_| "未能解析YouTube名称，请手动填写")?;
                let j: Value = r.json().unwrap_or(Value::Null);
                match j.get("title").and_then(|v| v.as_str()) { Some(t) if !t.is_empty() => Ok(t.to_string()), _ => Err("未能解析YouTube名称，请手动填写".into()) }
            }
            _ => Err("该类型不支持自动获取名称，请手动填写".into()),
        }
    }

    pub fn get_buvid(&self) -> Result<(String, String), String> {
        let j = self.api("/x/frontend/finger/spi")?;
        Ok((j.pointer("/data/b_3").and_then(|v| v.as_str()).unwrap_or("").into(), j.pointer("/data/b_4").and_then(|v| v.as_str()).unwrap_or("").into()))
    }

    pub fn search(&self, kind: &str, keyword: &str, page: u32, page_size: u32) -> Result<Vec<SearchItem>, String> {
        let st = match kind { "bangumi" => "media_bangumi", "video" => "video", _ => "bili_user" };
        let mut data: Option<Value> = None;
        let old = format!("{}/x/web-interface/search/type?keyword={}&search_type={}&page={}&page_size={}&order=totalrank&duration=0&tids=0", self.base, qenc(keyword), st, page, page_size);
        if let Ok(j) = self.get_json_url(&old, true) { if j.pointer("/data/result").and_then(|v| v.as_array()).map(|a| !a.is_empty()).unwrap_or(false) { data = Some(j["data"].clone()); } }
        if data.is_none() {
            if let Ok(qs) = self.wbi_signed("/x/web-interface/wbi/search/type", &[
                ("category_id", "".into()), ("search_type", st.into()), ("ad_resource", "5646".into()), ("__refresh__", "true".into()),
                ("page", page.to_string()), ("page_size", page_size.to_string()), ("keyword", keyword.into()), ("platform", "pc".into()), ("highlight", "1".into()),
                ("order", "".into()), ("duration", "".into()), ("from_source", "".into()), ("source_tag", "3".into()) ]) {
                if let Ok(j) = self.get_json_url(&format!("{}{}", self.base, qs), true) { if j.pointer("/data/result").and_then(|v| v.as_array()).map(|a| !a.is_empty()).unwrap_or(false) { data = Some(j["data"].clone()); } }
            }
        }
        let Some(data) = data else { return Ok(vec![]); };
        let raw = data.get("result").and_then(|v| v.as_array()).cloned().unwrap_or_default();
        let mut out = vec![];
        for x in raw {
            match kind {
                "bangumi" => out.push(SearchItem { kind: "bangumi".into(), id: format!("ss{}", vstr(&x, "season_id")), name: strip_tags(&vstr(&x, "title")),
                    sub: format!("ss{} · {}话", vstr(&x, "season_id"), vnum(&x, "ep_size")), cover: vstr(&x, "cover") }),
                "video" => out.push(SearchItem { kind: "video".into(), id: vstr(&x, "bvid"), name: strip_tags(&vstr(&x, "title")),
                    sub: format!("UP {} · 播放 {}", vstr(&x, "author"), vnum(&x, "play")), cover: vstr(&x, "pic") }),
                _ => out.push(SearchItem { kind: "user".into(), id: vstr(&x, "mid"), name: vstr(&x, "uname"),
                    sub: format!("UID {} · 粉丝 {}", vstr(&x, "mid"), vnum(&x, "fans")), cover: vstr(&x, "upic") }),
            }
        }
        Ok(out)
    }

    pub fn get_space_videos_page(&self, mid: &str, page: u32, page_size: u32, keyword: &str) -> Result<(Vec<SpaceVideo>, i64), String> {
        let mut j: Option<Value> = None;
        if let Ok(qs) = self.wbi_signed("/x/space/wbi/arc/search", &[
            ("mid", mid.into()), ("pn", page.to_string()), ("ps", page_size.to_string()), ("order", "pubdate".into()), ("tid", "0".into()),
            ("keyword", keyword.into()), ("platform", "web".into()), ("web_location", "1550101".into()) ]) {
            if let Ok(v) = self.get_json_url(&format!("{}{}", self.base, qs), true) { if v.pointer("/data/list/vlist").and_then(|x| x.as_array()).map(|a| !a.is_empty()).unwrap_or(false) { j = Some(v); } }
        }
        if j.is_none() {
            let old = format!("{}/x/space/arc/search?mid={}&pn={}&ps={}&order=pubdate", self.base, qenc(mid), page, page_size);
            if let Ok(v) = self.get_json_url(&old, true) { if v.pointer("/data/list/vlist").and_then(|x| x.as_array()).map(|a| !a.is_empty()).unwrap_or(false) { j = Some(v); } }
        }
        let Some(j) = j else { return Err("获取投稿视频失败（B站接口可能要求登录或风控）".into()); };
        let vlist = j.pointer("/data/list/vlist").and_then(|v| v.as_array()).cloned().unwrap_or_default();
        let total = j.pointer("/data/page/count").and_then(|v| v.as_i64()).unwrap_or(vlist.len() as i64);
        let list = vlist.iter().map(|v| SpaceVideo { bvid: vstr(v, "bvid"), title: vstr(v, "title"), cover: vstr(v, "pic"), created: vnum(v, "created"), length: vstr(v, "length"), play: vnum(v, "play") }).collect();
        Ok((list, total))
    }

    pub fn get_favs(&self, uid: &str) -> Result<Vec<FavFolder>, String> {
        let mut out = vec![]; let mut seen = HashSet::new();
        let mut uid = uid.trim().to_string();
        if uid.is_empty() { let j = self.api("/x/web-interface/nav")?; uid = j.pointer("/data/mid").map(|v| v.as_i64().map(|n| n.to_string()).unwrap_or_default()).unwrap_or_default(); }
        if uid.is_empty() { return Err("未登录且未提供 UID".into()); }
        if let Ok(j) = self.api(&format!("/x/v3/fav/folder/created/list-all?up_mid={}", qenc(&uid))) {
            for f in j.pointer("/data/list").and_then(|v| v.as_array()).cloned().unwrap_or_default() {
                let id = if vstr(&f, "id").is_empty() { vstr(&f, "fid") } else { vstr(&f, "id") };
                if id.is_empty() || !seen.insert(id.clone()) { continue; }
                out.push(FavFolder { id, name: vstr(&f, "title"), count: vnum(&f, "media_count"), cover: vstr(&f, "cover"), up_name: "我的收藏夹".into() });
            }
        }
        if let Ok(j) = self.api(&format!("/x/v3/fav/folder/collected/list?up_mid={}&pn=1&ps=50&platform=web", qenc(&uid))) {
            for f in j.pointer("/data/list").and_then(|v| v.as_array()).cloned().unwrap_or_default() {
                if vnum(&f, "type") != 11 { continue; }
                let id = if vstr(&f, "id").is_empty() { vstr(&f, "fid") } else { vstr(&f, "id") };
                if id.is_empty() || !seen.insert(id.clone()) { continue; }
                out.push(FavFolder { id, name: vstr(&f, "title"), count: vnum(&f, "media_count"), cover: vstr(&f, "cover"), up_name: f.pointer("/upper/name").and_then(|v| v.as_str()).unwrap_or("").into() });
            }
        }
        Ok(out)
    }

    pub fn get_collections(&self, uid: &str) -> Result<Vec<CollectionInfo>, String> {
        let mut uid = uid.trim().to_string();
        if uid.is_empty() { let j = self.api("/x/web-interface/nav")?; uid = j.pointer("/data/mid").map(|v| v.as_i64().map(|n| n.to_string()).unwrap_or_default()).unwrap_or_default(); }
        if uid.is_empty() { return Err("未登录且未提供 UID".into()); }
        let mut out = vec![]; let mut seen = HashSet::new();
        for ps in [30u32, 20, 10] {
            let mut got = false;
            for page in 1..=20 {
                let j = match self.api(&format!("/x/polymer/web-space/seasons_series_list?mid={}&page_num={}&page_size={}&web_location=333.1387", qenc(&uid), page, ps)) { Ok(j) => j, Err(_) => break };
                let empty = j.pointer("/data/items_lists/seasons_list").and_then(|v| v.as_array()).map(|a| a.is_empty()).unwrap_or(true)
                    && j.pointer("/data/items_lists/series_list").and_then(|v| v.as_array()).map(|a| a.is_empty()).unwrap_or(true);
                if empty { break; } got = true;
                for (key, ctype) in [("seasons_list", "season"), ("series_list", "series")] {
                    for s in j.pointer(&format!("/data/items_lists/{}", key)).and_then(|v| v.as_array()).cloned().unwrap_or_default() {
                        let m = s.get("meta").unwrap_or(&s);
                        let id = if ctype == "season" { let a = vstr(m, "season_id"); if a.is_empty() { vstr(m, "id") } else { a } } else { let a = vstr(m, "series_id"); if a.is_empty() { vstr(m, "id") } else { a } };
                        if id.is_empty() || !seen.insert(format!("{}:{}", ctype, id)) { continue; }
                        let name = if vstr(m, "name").is_empty() { vstr(m, "title") } else { vstr(m, "name") };
                        let cover = if vstr(m, "cover").is_empty() { vstr(m, "square_cover") } else { vstr(m, "cover") };
                        out.push(CollectionInfo { id, mid: uid.clone(), name, cover, count: if vnum(m, "total") > 0 { vnum(m, "total") } else { vnum(m, "media_count") }, up_name: String::new(), coll_type: ctype.into() });
                    }
                }
                let total = j.pointer("/data/page/total").and_then(|v| v.as_i64()).unwrap_or(0);
                if total > 0 && (page as i64) * (ps as i64) >= total { break; }
            }
            if got { break; }
        }
        if let Ok(j) = self.api(&format!("/x/v3/fav/folder/collected/list?up_mid={}&pn=1&ps=50&platform=web", qenc(&uid))) {
            for f in j.pointer("/data/list").and_then(|v| v.as_array()).cloned().unwrap_or_default() {
                if vnum(&f, "type") != 21 { continue; }
                let id = vstr(&f, "id"); if id.is_empty() || !seen.insert(format!("season:{}", id)) { continue; }
                let up_mid = f.pointer("/upper/mid").map(|v| v.as_i64().map(|n| n.to_string()).unwrap_or_default()).unwrap_or_default();
                out.push(CollectionInfo { id, mid: if up_mid.is_empty() { uid.clone() } else { up_mid }, name: vstr(&f, "title"), cover: vstr(&f, "cover"),
                    count: vnum(&f, "media_count"), up_name: f.pointer("/upper/name").and_then(|v| v.as_str()).unwrap_or("").into(), coll_type: "season".into() });
            }
        }
        out.retain(|c| !c.mid.is_empty()); Ok(out)
    }

    pub fn get_bangumi_seasons(&self, ssid: &str) -> Result<Vec<BangumiSeason>, String> {
        let re = regex::Regex::new(r"(?i)(ss)?\s*(\d+)").unwrap();
        let sid = re.captures(ssid.trim()).map(|c| c[2].to_string()).ok_or("无效的番剧 ss 号")?;
        let j = self.api(&format!("/pgc/view/web/season?season_id={}", sid))?;
        let d = j.get("result").or_else(|| j.get("data")).cloned().unwrap_or(Value::Null);
        let mut out = vec![];
        for x in d.get("seasons").and_then(|v| v.as_array()).cloned().unwrap_or_default() {
            let id = if vstr(&x, "season_id").is_empty() { vstr(&x, "id") } else { vstr(&x, "season_id") };
            let title = if vstr(&x, "season_title").is_empty() { vstr(&x, "title") } else { vstr(&x, "season_title") };
            out.push(BangumiSeason { ssid: format!("ss{}", id), title, cover: vstr(&x, "cover") });
        }
        let cur = BangumiSeason { ssid: format!("ss{}", vstr(&d, "season_id")), title: vstr(&d, "title"), cover: vstr(&d, "cover") };
        if out.is_empty() { return Ok(vec![cur]); }
        if !out.iter().any(|x| x.ssid == cur.ssid) { out.insert(0, cur); }
        Ok(out)
    }

    pub fn validate_favorite(&self, fid: &str) -> Result<FavFolder, String> {
        let raw = fid.trim();
        let id = regex::Regex::new(r"[?&](?:fid|media_id)=(\d+)").unwrap().captures(raw).or_else(|| regex::Regex::new(r"favlist/(\d+)").unwrap().captures(raw)).or_else(|| regex::Regex::new(r"^(\d+)$").unwrap().captures(raw)).map(|c| c[1].to_string()).ok_or("请输入收藏夹 media_id 或收藏夹链接")?;
        let j = self.api(&format!("/x/v3/fav/folder/info?media_id={}", id))?;
        let d = j.get("data").cloned().unwrap_or(Value::Null);
        let title = vstr(&d, "title"); if title.is_empty() { return Err("收藏夹不存在或不公开".into()); }
        Ok(FavFolder { id, name: title, count: vnum(&d, "media_count"), cover: vstr(&d, "cover"), up_name: String::new() })
    }

    pub fn get_followings(&self, uid: &str) -> Result<Vec<Following>, String> {
        let mut u = uid.trim().to_string();
        if u.is_empty() { let j = self.api("/x/web-interface/nav")?; u = j.pointer("/data/mid").map(|v| v.as_i64().map(|n| n.to_string()).unwrap_or_default()).unwrap_or_default(); }
        if u.is_empty() { return Err("未登录且未提供 UID".into()); }
        let mut out = vec![];
        for pn in 1..=5 {
            let j = match self.api(&format!("/x/relation/followings?vmid={}&pn={}&ps=50", qenc(&u), pn)) { Ok(j) => j, Err(_) => break };
            let list = j.pointer("/data/list").and_then(|v| v.as_array()).cloned().unwrap_or_default();
            if list.is_empty() { break; }
            for x in &list { out.push(Following { mid: vstr(x, "mid"), name: vstr(x, "uname"), face: vstr(x, "face") }); }
            if list.len() < 50 { break; }
        }
        Ok(out)
    }

    pub fn get_pugv_courses(&self, mid: &str) -> Result<Vec<PugvCourse>, String> {
        if !mid.chars().all(|c| c.is_ascii_digit()) || mid.is_empty() { return Err("UP主ID必须是纯数字".into()); }
        let mut out = vec![];
        for pn in 1..=5 {
            let j = match self.api(&format!("/pugv/app/web/season/page?mid={}&pn={}&ps=30", mid, pn)) { Ok(j) => j, Err(_) => break };
            let items = j.pointer("/data/items").and_then(|v| v.as_array()).cloned().unwrap_or_default();
            if items.is_empty() { break; }
            for it in &items { out.push(PugvCourse { season_id: vstr(it, "season_id"), title: vstr(it, "title"), cover: vstr(it, "cover"), episode_count: vnum(it, "episode_count") }); }
            if items.len() < 30 { break; }
        }
        Ok(out)
    }

    pub fn fav_bvids(&self, fid: &str) -> Result<Vec<BiliItem>, String> {
        let mut out = vec![];
        for pn in 1..=200u32 {
            let j = self.api(&format!("/x/v3/fav/resource/list?media_id={}&pn={}&ps=20&order=mtime&type=0&tid=0&platform=web", qenc(fid), pn))?;
            let medias = j.pointer("/data/medias").and_then(|v| v.as_array()).cloned().unwrap_or_default();
            if medias.is_empty() { break; }
            for x in &medias {
                let mt = vnum(x, "type"); if mt == 21 || mt == 24 { continue; }
                let bvid = vstr(x, "bvid"); if bvid.is_empty() { continue; }
                out.push(BiliItem { bvid, ep_id: None, title: vstr(x, "title"), cover: vstr(x, "cover"),
                    duration: vnum(x, "duration"), pubdate: vnum(x, "pubtime").max(vnum(x, "ctime")), upper: x.pointer("/upper/name").and_then(|v| v.as_str()).unwrap_or("").into(),
                    fav_time: vnum(x, "fav_time"), cid: None, desc: vstr(x, "intro") });
            }
            if !j.pointer("/data/has_more").map(|v| v.as_bool().unwrap_or(v.as_i64().unwrap_or(1) != 0)).unwrap_or(false) { break; }
        }
        Ok(out)
    }

    pub fn watch_later(&self) -> Result<Vec<BiliItem>, String> {
        let j = self.api("/x/v2/history/toview?pn=1&ps=100")?;
        let mut out = vec![];
        for x in j.pointer("/data/list").and_then(|v| v.as_array()).cloned().unwrap_or_default() {
            let bvid = vstr(&x, "bvid"); if bvid.is_empty() { continue; }
            out.push(BiliItem { bvid, ep_id: None, title: vstr(&x, "title"), cover: vstr(&x, "pic"), duration: vnum(&x, "duration") / 1000,
                pubdate: vnum(&x, "pubdate"), upper: x.pointer("/owner/name").and_then(|v| v.as_str()).unwrap_or("").into(),
                fav_time: vnum(&x, "add_at").max(vnum(&x, "fav_time")), cid: None, desc: vstr(&x, "desc") });
        }
        Ok(out)
    }

    pub fn collection_items(&self, mid: &str, sid: &str, ctype: &str) -> Result<Vec<BiliItem>, String> {
        let mut out = vec![];
        for pn in 1..=200u32 {
            let j = if ctype == "series" {
                let qs = self.wbi_signed("/x/series/archives", &[("mid", mid.into()), ("series_id", sid.into()), ("only_normal", "true".into()), ("sort", "desc".into()), ("pn", pn.to_string()), ("ps", "30".into())])?;
                self.get_json_url(&format!("{}{}", self.base, qs), true)?
            } else {
                let qs = self.wbi_signed("/x/polymer/web-space/seasons_archives_list", &[("mid", mid.into()), ("season_id", sid.into()), ("page_num", pn.to_string()), ("page_size", "30".into())])?;
                self.get_json_url(&format!("{}{}", self.base, qs), true)?
            };
            if j.get("code").and_then(|v| v.as_i64()).unwrap_or(0) != 0 { return Err(format!("合集接口错误: {}", vstr(&j, "message"))); }
            let arr = j.pointer("/data/archives").and_then(|v| v.as_array()).cloned().unwrap_or_default();
            if arr.is_empty() { break; }
            for x in &arr {
                let bvid = vstr(x, "bvid"); if bvid.is_empty() { continue; }
                out.push(BiliItem { bvid, ep_id: None, title: vstr(x, "title"), cover: vstr(x, "pic"), duration: vnum(x, "duration"),
                    pubdate: vnum(x, "pubdate"), upper: x.pointer("/stat/now_rank").map(|_| String::new()).unwrap_or_default(), fav_time: 0, cid: None, desc: vstr(x, "desc") });
            }
            let page = j.get("data").and_then(|d| d.get("page")).cloned().unwrap_or(Value::Null);
            let total = vnum(&page, "total"); let size = vnum(&page, "size").max(vnum(&page, "page_size")).max(1);
            if total > 0 && (pn as i64) * size >= total { break; }
            if arr.len() < 30 { break; }
        }
        Ok(out)
    }

    pub fn bangumi_episodes(&self, ssid: &str, skip_preview: bool) -> Result<(Vec<BiliItem>, String, String), String> {
        let sid = regex::Regex::new(r"(?i)(ss)?\s*(\d+)").unwrap().captures(ssid.trim()).map(|c| c[2].to_string()).ok_or("无效的番剧 ss 号")?;
        let j = self.api(&format!("/pgc/view/web/season?season_id={}", sid))?;
        let d = j.get("result").or_else(|| j.get("data")).cloned().unwrap_or(Value::Null);
        let title = vstr(&d, "title"); let cover = vstr(&d, "cover"); let upper = vstr(&d, "up_info").trim().to_string();
        let mut out = vec![];
        for x in d.get("episodes").and_then(|v| v.as_array()).cloned().unwrap_or_default() {
            if skip_preview && vnum(&x, "section_type") == 1 { continue; }
            let bvid = vstr(&x, "bvid"); let ep_id = vnum(&x, "id").max(vnum(&x, "ep_id"));
            let t = { let a = vstr(&x, "title"); let b = vstr(&x, "long_title"); let c = vstr(&x, "share_copy"); if !b.is_empty() { b } else if !a.is_empty() { a } else { c } };
            let cover_i = if vstr(&x, "cover").is_empty() { cover.clone() } else { vstr(&x, "cover") };
            out.push(BiliItem { bvid, ep_id: if ep_id > 0 { Some(ep_id as u64) } else { None }, title: t, cover: cover_i, duration: vnum(&x, "duration") / 1000,
                pubdate: vnum(&x, "pub_time").max(vnum(&x, "release_date")), upper: upper.clone(), fav_time: 0, cid: Some(vnum(&x, "cid") as u64), desc: vstr(&x, "desc").chars().take(500).collect() });
        }
        if out.is_empty() { return Err("该番剧没有可下载的剧集（可能需要登录或付费）".into()); }
        Ok((out, title, vstr(&d, "share_copy")))
    }

    pub fn get_view(&self, bvid: &str) -> Result<ViewInfo, String> {
        let j = self.api(&format!("/x/web-interface/view?bvid={}", qenc(bvid)))?;
        let d = j.get("data").cloned().unwrap_or(Value::Null);
        let mut pages = vec![];
        for p in d.get("pages").and_then(|v| v.as_array()).cloned().unwrap_or_default() {
            pages.push(PageInfo { cid: vnum(&p, "cid") as u64, page: vnum(&p, "page") as u32, part: vstr(&p, "part"), duration: vnum(&p, "duration") });
        }
        let aid = vnum(&d, "aid") as u64;
        if pages.is_empty() { pages.push(PageInfo { cid: d.pointer("/cid").and_then(|v| v.as_u64()).unwrap_or(0), page: 1, part: String::new(), duration: vnum(&d, "duration") }); }
        Ok(ViewInfo { bvid: vstr(&d, "bvid"), aid, title: vstr(&d, "title"), desc: vstr(&d, "desc"), pic: vstr(&d, "pic"),
            owner_name: d.pointer("/owner/name").and_then(|v| v.as_str()).unwrap_or("").into(), owner_mid: d.pointer("/owner/mid").map(|v| v.as_i64().unwrap_or(0).to_string()).unwrap_or_default(),
            owner_face: d.pointer("/owner/face").and_then(|v| v.as_str()).unwrap_or("").into(), pubdate: vnum(&d, "pubdate"), duration: vnum(&d, "duration"),
            view: vnum(&d.pointer("/stat").cloned().unwrap_or(Value::Null), "view"), like_count: vnum(&d.pointer("/stat").cloned().unwrap_or(Value::Null), "like"),
            coin: vnum(&d.pointer("/stat").cloned().unwrap_or(Value::Null), "coin"), favorite: vnum(&d.pointer("/stat").cloned().unwrap_or(Value::Null), "favorite"),
            danmaku: vnum(&d.pointer("/stat").cloned().unwrap_or(Value::Null), "danmaku"), reply: vnum(&d.pointer("/stat").cloned().unwrap_or(Value::Null), "reply"),
            share: vnum(&d.pointer("/stat").cloned().unwrap_or(Value::Null), "share"), pages, is_upower_exclusive: d.get("is_upower_exclusive").map(|v| v.as_bool().unwrap_or(false)).unwrap_or(false) })
    }

    pub fn playurl_durl(&self, bvid: &str, cid: u64, ep_id: Option<u64>) -> Result<Vec<String>, String> {
        let mut urls = vec![];
        let paths = if let Some(ep) = ep_id {
            vec![format!("/pgc/player/web/playurl?ep_id={}&cid={}&qn=64&fnval=0&fourk=0&platform=html5&high_quality=1", ep, cid),
                 format!("/pgc/player/web/playurl?ep_id={}&qn=64&fnval=0&fourk=0", ep)]
        } else {
            vec![format!("/x/player/playurl?bvid={}&cid={}&qn=64&fnval=0&platform=html5&high_quality=1", bvid, cid),
                 format!("/x/player/playurl?bvid={}&cid={}&qn=64&fnval=0&fourk=0", bvid, cid),
                 format!("/x/player/playurl?bvid={}&cid={}&qn=32&fnval=0&platform=html5", bvid, cid)]
        };
        let mut last_err = String::new();
        for p in paths {
            match self.api(&p) { Ok(j) => {
                if let Some(durl) = j.pointer("/data/durl").or_else(|| j.pointer("/result/durl")).and_then(|v| v.as_array()) {
                    for seg in durl { let u = vstr(seg, "url"); if !u.is_empty() { urls.push(u); } }
                    if !urls.is_empty() { return Ok(urls); }
                }
                last_err = "B站仅返回 DASH/受限流（无渐进 MP4 durl）".into();
            }, Err(e) => last_err = e }
        }
        Err(if last_err.is_empty() { "获取播放地址失败".into() } else { last_err })
    }

    pub fn playurl_audio(&self, bvid: &str, cid: u64, ep_id: Option<u64>) -> Result<(String, String), String> {
        let p = if let Some(ep) = ep_id { format!("/pgc/player/web/playurl?ep_id={}&cid={}&qn=64&fnval=16&fourk=1", ep, cid) }
            else { format!("/x/player/playurl?bvid={}&cid={}&qn=64&fnval=16&fourk=1", bvid, cid) };
        let j = self.api(&p)?;
        let dash = j.pointer("/data/dash").or_else(|| j.pointer("/result/dash")).cloned().unwrap_or(Value::Null);
        let mut best: Option<(i64, String)> = None;
        for a in dash.get("audio").and_then(|v| v.as_array()).cloned().unwrap_or_default() {
            let bw = vnum(&a, "bandwidth"); let u = vstr(&a, "baseUrl"); if u.is_empty() { continue; }
            if best.as_ref().map(|(b, _)| bw > *b).unwrap_or(true) { best = Some((bw, u)); }
        }
        if let Some((_, u)) = best { Ok((u, "m4a".into())) } else { Err("未获取到 DASH 音频流（可能需要登录）".into()) }
    }

    pub fn download_to(&self, url: &str, path: &std::path::Path, audit: &mut dyn FnMut(u64, u64)) -> Result<u64, String> {
        let mut r = self.client.get(url).header("User-Agent", UA).header("Referer", "https://www.bilibili.com/").send().map_err(|e| format!("下载请求失败: {}", e))?;
        if !r.status().is_success() { return Err(format!("下载失败 HTTP {}", r.status())); }
        let total = r.content_length().unwrap_or(0); let mut file = std::fs::File::create(path).map_err(|e| e.to_string())?; let mut done = 0u64; let mut buf = [0u8; 64 * 1024];
        loop { let n = std::io::Read::read(&mut r, &mut buf).map_err(|e| e.to_string())?; if n == 0 { break; } std::io::Write::write_all(&mut file, &buf[..n]).map_err(|e| e.to_string())?; done += n as u64; audit(done, total); }
        Ok(done)
    }
    pub fn fetch_cover(&self, url: &str) -> Result<Vec<u8>, String> { self.get_bytes(url) }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SearchItem { pub kind: String, pub id: String, pub name: String, pub sub: String, pub cover: String }
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SpaceVideo { pub bvid: String, pub title: String, pub cover: String, pub created: i64, pub length: String, pub play: i64 }
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct FavFolder { pub id: String, pub name: String, pub count: i64, pub cover: String, pub up_name: String }
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CollectionInfo { pub id: String, pub mid: String, pub name: String, pub cover: String, pub count: i64, pub up_name: String, pub coll_type: String }
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct BangumiSeason { pub ssid: String, pub title: String, pub cover: String }
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Following { pub mid: String, pub name: String, pub face: String }
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PugvCourse { pub season_id: String, pub title: String, pub cover: String, pub episode_count: i64 }

#[derive(Debug, Clone, Default)]
pub struct BiliItem { pub bvid: String, pub ep_id: Option<u64>, pub title: String, pub cover: String, pub duration: i64, pub pubdate: i64, pub upper: String, pub fav_time: i64, pub cid: Option<u64>, pub desc: String }
#[derive(Debug, Clone, Default)]
pub struct PageInfo { pub cid: u64, pub page: u32, pub part: String, pub duration: i64 }
#[derive(Debug, Clone, Default)]
pub struct ViewInfo { pub bvid: String, pub aid: u64, pub title: String, pub desc: String, pub pic: String, pub owner_name: String, pub owner_mid: String, pub owner_face: String,
    pub pubdate: i64, pub duration: i64, pub view: i64, pub like_count: i64, pub coin: i64, pub favorite: i64, pub danmaku: i64, pub reply: i64, pub share: i64,
    pub pages: Vec<PageInfo>, pub is_upower_exclusive: bool }

// ===== B站扫码登录（qr_bili.ts）=====
#[derive(Debug, Clone)]
pub enum QrPoll { Waiting(String), Scanned(String), Success(HashMap<String, String>), Expired(String), Failed(String) }
pub struct BiliLogin { pub passport_base: String, pub client: reqwest::blocking::Client }
impl BiliLogin {
    pub fn new() -> Self { Self { passport_base: passport_default(), client: reqwest::blocking::Client::builder().timeout(Duration::from_secs(20)).build().unwrap_or_else(|_| reqwest::blocking::Client::new()) } }
    pub fn generate(&self) -> Result<(String, String), String> {
        let url = format!("{}/x/passport-login/web/qrcode/generate", self.passport_base);
        let r = self.client.get(&url).header("User-Agent", UA).header("Referer", "https://www.bilibili.com/").send().map_err(|e| e.to_string())?;
        let status = r.status();
        let text = r.text().map_err(|e| e.to_string())?;
        let j: Value = serde_json::from_str(&text).map_err(|_| format!("B站返回了非JSON响应 (HTTP {})，可能是IP被风控", status))?;
        let code = j.get("code").and_then(|v| v.as_i64()).unwrap_or(-1);
        let key = j.pointer("/data/qrcode_key").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let qr_url = j.pointer("/data/url").and_then(|v| v.as_str()).unwrap_or("").to_string();
        if code != 0 || key.is_empty() { return Err(format!("B站二维码生成失败: {} {}", code, vstr(&j, "message"))); }
        let sess = serde_json::json!({"qrcode_key": key, "created_at": now_ms()});
        let token = base64::engine::general_purpose::STANDARD.encode(sess.to_string().as_bytes());
        Ok((token, qr_url))
    }
    pub fn poll(&self, token: &str) -> QrPoll {
        let raw = match base64::engine::general_purpose::STANDARD.decode(token) { Ok(b) => b, Err(_) => return QrPoll::Failed("会话无效".into()) };
        let sess: Value = match serde_json::from_slice(&raw) { Ok(v) => v, Err(_) => return QrPoll::Failed("会话无效".into()) };
        let created = sess.get("created_at").and_then(|v| v.as_i64()).unwrap_or(0);
        if now_ms() - created > 180_000 { return QrPoll::Expired("二维码已过期".into()); }
        let key = sess.get("qrcode_key").and_then(|v| v.as_str()).unwrap_or("");
        let url = format!("{}/x/passport-login/web/qrcode/poll?qrcode_key={}", self.passport_base, qenc(key));
        let r = match self.client.get(&url).header("User-Agent", UA).header("Referer", "https://www.bilibili.com/").send() { Ok(r) => r, Err(e) => return QrPoll::Waiting(format!("等待扫码（{}）", e.to_string().chars().take(40).collect::<String>())) };
        let mut cookies: HashMap<String, String> = HashMap::new();
        for v in r.headers().get_all("set-cookie").iter() {
            if let Ok(s) = v.to_str() { if let Some(kv) = s.split(';').next() { if let Some((k, val)) = kv.split_once('=') { cookies.entry(k.trim().to_string()).or_insert_with(|| val.trim().to_string()); } } }
        }
        let text = r.text().unwrap_or_default();
        let j: Value = match serde_json::from_str(&text) { Ok(v) => v, Err(_) => return QrPoll::Waiting("等待扫码".into()) };
        let code = j.pointer("/data/code").and_then(|v| v.as_i64()).unwrap_or(-1);
        match code {
            0 => {
                let mut cred = HashMap::new();
                let getc = |n: &str| cookies.get(n).cloned().unwrap_or_default();
                cred.insert("sessdata".into(), getc("SESSDATA")); cred.insert("bili_jct".into(), getc("bili_jct"));
                cred.insert("buvid3".into(), getc("buvid3")); cred.insert("buvid4".into(), getc("buvid4"));
                cred.insert("dedeuserid".into(), getc("DedeUserID"));
                let ticket = j.pointer("/data/ticket").and_then(|v| v.as_str()).map(|s| s.to_string()).unwrap_or_else(|| getc("ac_time_value"));
                cred.insert("ac_time_value".into(), ticket); cred.insert("dedeuserid_ck_md5".into(), getc("DedeUserID__ckMd5"));
                QrPoll::Success(cred)
            }
            86038 => QrPoll::Expired("二维码已过期".into()),
            86090 => QrPoll::Scanned("已扫码，请在手机上确认".into()),
            _ => QrPoll::Waiting("请用 B站 App 扫码并在手机上确认".into()),
        }
    }
}

pub fn utc_now_str_plus8() -> String { (Utc::now() + chrono::Duration::hours(8)).format("%Y-%m-%d %H:%M:%S").to_string() }
