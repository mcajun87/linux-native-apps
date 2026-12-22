//! 网络层：QQ 音乐 musicu.fcg 接口 + 网易云 eapi（AES-128-ECB + MD5 摘要）
//! 纯 Rust reqwest blocking + rustls；所有基址均可通过环境变量覆盖（自建反代 / 本地测试）。
use crate::model::*;
use aes::cipher::{BlockEncrypt, KeyInit};
use aes::Aes128;
use md5::{Digest, Md5};
use serde_json::{json, Value};
use std::time::Duration;
use std::io::Read;

const QQ_UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36";
const NE_UA: &str = "NeteaseMusic/3.1.44.205670(205670);Dalvik/2.1.0 (Linux; U; Android 14)";
const EAPI_KEY: &[u8; 16] = b"e82ckenh8dichen8";

fn env_base(k: &str, def: &str) -> String {
    std::env::var(k).ok().filter(|v| !v.trim().is_empty()).unwrap_or_else(|| def.to_string()).trim_end_matches('/').to_string()
}
pub fn qq_api_base() -> String { env_base("YOUZI_QQ_API_BASE", "https://u.y.qq.com") }
pub fn qq_playlist_base() -> String { env_base("YOUZI_QQ_PLAYLIST_BASE", "https://c.y.qq.com") }
pub fn qq_cdn_base() -> String { env_base("YOUZI_QQ_CDN_BASE", "http://dl.stream.qqmusic.qq.com") }
pub fn ne_api_base() -> String { env_base("YOUZI_NE_API_BASE", "https://interface.music.163.com") }

pub fn cfg_dir() -> std::path::PathBuf {
    if let Ok(d) = std::env::var("YOUZI_CONFIG_DIR") { if !d.trim().is_empty() { return std::path::PathBuf::from(d); } }
    let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".into());
    std::path::PathBuf::from(home).join(".config").join("youjmusic-native")
}

fn client_qq() -> Result<reqwest::blocking::Client, String> {
    reqwest::blocking::Client::builder().no_proxy().timeout(Duration::from_secs(30)).build().map_err(|e| e.to_string())
}
fn client_ne() -> Result<reqwest::blocking::Client, String> {
    // 网易云对 HTTP/2 指纹会风控(-460)：强制 HTTP/1.1
    reqwest::blocking::Client::builder().no_proxy().tcp_nodelay(true).http1_only().timeout(Duration::from_secs(30)).build().map_err(|e| e.to_string())
}
fn client_dl() -> Result<reqwest::blocking::Client, String> {
    reqwest::blocking::Client::builder().no_proxy().tcp_nodelay(true).build().map_err(|e| e.to_string())
}

// ═══════════════════ QQ 音乐 ═══════════════════

pub fn musicu_post(body: &Value) -> Result<Value, String> {
    let c = client_qq()?;
    let resp = c.post(format!("{}/cgi-bin/musicu.fcg", qq_api_base()))
        .header("Content-Type", "application/json")
        .header("User-Agent", QQ_UA)
        .header("Referer", "https://y.qq.com/")
        .json(body).send().map_err(|e| format!("请求 QQ 音乐失败: {e}"))?;
    let text = resp.text().map_err(|e| e.to_string())?;
    serde_json::from_str(&text).map_err(|e| format!("JSON 解析失败: {e} / {}", &text[..200.min(text.len())]))
}

pub fn parse_song(v: &Value) -> Song {
    let singer = v.get("singer").and_then(|s| s.as_array()).map(|arr| arr.iter().map(|s| Singer {
        mid: s.get("mid").and_then(|x| x.as_str()).unwrap_or("").into(),
        name: s.get("name").and_then(|x| x.as_str()).unwrap_or("").into(),
    }).collect()).unwrap_or_default();
    let album = v.get("album").map(|a| Album {
        mid: a.get("mid").and_then(|x| x.as_str()).unwrap_or("").into(),
        name: a.get("name").and_then(|x| x.as_str()).unwrap_or("").into(),
        pmid: a.get("pmid").and_then(|x| x.as_str()).unwrap_or("").into(),
    }).unwrap_or_default();
    let file = v.get("file").map(|f| SongFile {
        media_mid: f.get("media_mid").and_then(|x| x.as_str()).unwrap_or("").into(),
        size_flac: f.get("size_flac").and_then(|x| x.as_i64()).unwrap_or(0),
        size_320mp3: f.get("size_320mp3").and_then(|x| x.as_i64()).unwrap_or(0),
        size_192ogg: f.get("size_192ogg").and_then(|x| x.as_i64()).unwrap_or(0),
        size_128mp3: f.get("size_128mp3").and_then(|x| x.as_i64()).unwrap_or(0),
    }).unwrap_or_default();
    Song {
        mid: v.get("mid").and_then(|x| x.as_str()).unwrap_or("").into(),
        name: v.get("name").and_then(|x| x.as_str()).unwrap_or("").into(),
        subtitle: v.get("subtitle").and_then(|x| x.as_str()).unwrap_or("").into(),
        interval: v.get("interval").and_then(|x| x.as_i64()).unwrap_or(0),
        singer, album, file, source: "qq".into(), cover_url: String::new(),
    }
}

pub fn qq_comm(authst: &str, uin: &str) -> Value {
    json!({ "authst": authst, "ct": "19", "cv": "1859", "uin": uin, "tmeLoginType": "3" })
}

/// search_type: 0=单曲 1=歌手 2=专辑 3=歌单 7=歌词 8=用户
pub fn qq_search(query: &str, search_type: i32, page_num: i32, num_per_page: i32, authst: &str, uin: &str) -> Result<SearchResult, String> {
    let body = json!({
        "comm": qq_comm(authst, uin),
        "req_1": { "method": "DoSearchForQQMusicDesktop", "module": "music.search.SearchCgiService",
            "param": { "num_per_page": num_per_page, "page_num": page_num, "query": query, "search_type": search_type, "remoteplace": "txt.yqq.center" } }
    });
    let resp = musicu_post(&body)?;
    let data = &resp["req_1"]["data"];
    let meta = &data["meta"];
    let songs = data["body"]["song"]["list"].as_array().map(|a| a.iter().map(parse_song).collect()).unwrap_or_default();
    Ok(SearchResult {
        sum: meta.get("sum").and_then(|x| x.as_i64()).unwrap_or(0),
        nextpage: meta.get("nextpage").and_then(|x| x.as_i64()).unwrap_or(-1),
        curpage: meta.get("curpage").and_then(|x| x.as_i64()).unwrap_or(1),
        songs,
    })
}

pub fn qq_get_download_url(filename: &str, songmid: &str, authst: &str, uin: &str) -> Result<DownloadInfo, String> {
    let body = json!({
        "comm": qq_comm(authst, uin),
        "req_1": { "module": "music.vkey.GetEDownUrl", "method": "CgiGetEDownUrl",
            "param": { "filename": [filename], "guid": "10000", "songmid": [songmid], "songtype": [1], "uin": uin, "loginflag": 1, "platform": "27", "ctx": 1 } }
    });
    let resp = musicu_post(&body)?;
    let item = &resp["req_1"]["data"]["midurlinfo"][0];
    Ok(DownloadInfo {
        purl: item.get("purl").and_then(|x| x.as_str()).unwrap_or("").into(),
        result: item.get("result").and_then(|x| x.as_i64()).unwrap_or(-1),
        filename: item.get("filename").and_then(|x| x.as_str()).unwrap_or("").into(),
        songmid: item.get("songmid").and_then(|x| x.as_str()).unwrap_or("").into(),
        ekey: item.get("ekey").and_then(|x| x.as_str()).unwrap_or("").into(),
    })
}

pub fn qq_get_ekey(filename: &str, songmid: &str, authst: &str, uin: &str) -> Result<String, String> {
    let body = json!({
        "comm": qq_comm(authst, uin),
        "req_1": { "module": "music.vkey.GetEVkey", "method": "CgiGetEVkey",
            "param": { "filename": [filename], "guid": "10000", "songmid": [songmid], "songtype": [1], "uin": uin, "loginflag": 1, "platform": "27", "ctx": 1 } }
    });
    let resp = musicu_post(&body)?;
    let item = &resp["req_1"]["data"]["midurlinfo"][0];
    let result = item.get("result").and_then(|x| x.as_i64()).unwrap_or(-1);
    if result != 0 { return Err(format!("取 ekey 失败: result={result} (账号无该资源权限?)")); }
    Ok(item.get("ekey").and_then(|x| x.as_str()).unwrap_or("").into())
}

pub fn qq_get_lyric(songmid: &str, authst: &str, uin: &str) -> Result<String, String> {
    let body = json!({
        "comm": { "authst": authst, "ct": "11", "cv": "1003006", "uin": uin, "tmeLoginType": "3", "format": "json" },
        "req_1": { "module": "music.musichallSong.PlayLyricInfo", "method": "GetPlayLyricInfo", "param": { "songMID": songmid, "songID": 0 } }
    });
    let resp = musicu_post(&body)?;
    let b64 = resp["req_1"]["data"].get("lyric").and_then(|x| x.as_str()).unwrap_or("");
    if b64.is_empty() { return Ok(String::new()); }
    use base64::Engine;
    let raw = base64::engine::general_purpose::STANDARD.decode(b64).map_err(|e| format!("歌词解码失败: {e}"))?;
    Ok(String::from_utf8_lossy(&raw).to_string())
}

// ═══════════════════ 网易云音乐 eapi ═══════════════════

fn hex_lower(b: &[u8]) -> String { b.iter().map(|x| format!("{x:02x}")).collect() }

fn eapi_params(url: &str, payload: &Value) -> Result<String, String> {
    let text = serde_json::to_string(payload).map_err(|e| e.to_string())?;
    let mut h = Md5::new();
    h.update(format!("nobody{url}use{text}md5forencrypt").as_bytes());
    let digest = hex_lower(&h.finalize());
    let data = format!("{url}-36cd479b6b5-{text}-36cd479b6b5-{digest}");
    let mut bytes = data.into_bytes();
    let pad = 16 - bytes.len() % 16;
    bytes.extend(std::iter::repeat(pad as u8).take(pad));
    let cipher = Aes128::new(aes::cipher::generic_array::GenericArray::from_slice(EAPI_KEY));
    for chunk in bytes.chunks_mut(16) {
        let block = aes::cipher::generic_array::GenericArray::from_mut_slice(chunk);
        cipher.encrypt_block(block);
    }
    Ok(bytes.iter().map(|b| format!("{b:02X}")).collect())
}

pub fn ne_eapi(music_u: &str, path: &str, payload: Value) -> Result<Value, String> {
    let api_url = format!("/api{path}");
    let params = eapi_params(&api_url, &payload)?;
    let c = client_ne()?;
    let resp = c.post(format!("{}/eapi{path}", ne_api_base()))
        .header("User-Agent", NE_UA)
        .header("Referer", "https://music.163.com/")
        .header("Origin", "https://music.163.com")
        .header("Accept", "*/*")
        .header("Accept-Language", "zh-CN,zh;q=0.9")
        .header("Cookie", format!("MUSIC_U={music_u}; os=pc; appver=3.1.44.205670; channel=netease; osver=Microsoft-Windows-11; deviceId=youziqqmusic"))
        .form(&[("params", params)]).send().map_err(|e| format!("请求网易云失败: {e}"))?;
    let status = resp.status();
    let txt = resp.text().map_err(|e| e.to_string())?;
    if !status.is_success() { return Err(format!("网易云 HTTP {status}: {}", txt.chars().take(120).collect::<String>())); }
    serde_json::from_str(&txt).map_err(|e| format!("解析网易云响应失败: {e} ({})", txt.chars().take(120).collect::<String>()))
}

pub fn ne_to_song(v: &Value) -> Song {
    let id = v["id"].as_i64().unwrap_or(0);
    let ar = v["ar"].as_array().or_else(|| v["artists"].as_array());
    let singer = ar.map(|a| a.iter().map(|x| Singer {
        mid: x["id"].as_i64().map(|i| i.to_string()).unwrap_or_default(),
        name: x["name"].as_str().unwrap_or("").to_string(),
    }).collect()).unwrap_or_default();
    let al = if v["al"].is_null() { &v["album"] } else { &v["al"] };
    Song {
        mid: if id > 0 { id.to_string() } else { String::new() },
        name: v["name"].as_str().unwrap_or("").into(),
        subtitle: v["alia"].as_array().and_then(|a| a.first()).and_then(|x| x.as_str()).unwrap_or("").into(),
        interval: v["dt"].as_i64().or_else(|| v["duration"].as_i64()).unwrap_or(0) / 1000,
        singer,
        album: Album { mid: al["id"].as_i64().map(|i| i.to_string()).unwrap_or_default(), name: al["name"].as_str().unwrap_or("").into(), pmid: String::new() },
        file: SongFile::default(), source: "netease".into(),
        cover_url: al["picUrl"].as_str().unwrap_or("").into(),
    }
}

fn fill_details(music_u: &str, songs: &mut [Song]) {
    let ids: Vec<Value> = songs.iter().filter_map(|s| s.mid.parse::<i64>().ok()).map(|i| json!({ "id": i })).collect();
    if ids.is_empty() { return; }
    let Ok(c) = serde_json::to_string(&ids) else { return; };
    let Ok(v) = ne_eapi(music_u, "/v3/song/detail", json!({ "c": c })) else { return; };
    let Some(arr) = v["songs"].as_array() else { return; };
    let mut pic: std::collections::HashMap<String, (String, i64)> = std::collections::HashMap::new();
    for x in arr {
        let id = x["id"].as_i64().unwrap_or(0).to_string();
        let u = x["al"]["picUrl"].as_str().or_else(|| x["album"]["picUrl"].as_str()).unwrap_or("").to_string();
        let dt = x["dt"].as_i64().or_else(|| x["duration"].as_i64()).unwrap_or(0) / 1000;
        pic.insert(id, (u, dt));
    }
    for s in songs.iter_mut() {
        if let Some((u, dt)) = pic.get(&s.mid) {
            if s.cover_url.is_empty() { s.cover_url = u.clone(); }
            if s.interval == 0 { s.interval = *dt; }
        }
    }
}

pub fn ne_search(music_u: &str, keyword: &str, limit: i64, offset: i64) -> Result<(Vec<Song>, i64), String> {
    let v = ne_eapi(music_u, "/search/get", json!({ "s": keyword, "type": 1, "limit": limit, "offset": offset, "total": true }))?;
    let mut songs: Vec<Song> = v["result"]["songs"].as_array().map(|a| a.iter().map(ne_to_song).collect()).unwrap_or_default();
    fill_details(music_u, &mut songs);
    let total = v["result"]["songCount"].as_i64().unwrap_or(songs.len() as i64);
    Ok((songs, total))
}

pub fn ne_level_of(q: i32) -> &'static str {
    match q { 0 => "standard", 1 => "exhigh", 2 => "lossless", 3 => "hires", 4 => "jyeffect", _ => "exhigh" }
}
pub fn ne_level_label(q: i32) -> &'static str {
    match q { 0 => "标准 128k", 1 => "极高 320k", 2 => "无损", 3 => "高解析度无损", 4 => "高清臻音", _ => "极高 320k" }
}
#[derive(Debug, Clone)]
pub struct NeUrl { pub url: String, pub size: i64, pub br: i64, pub kind: String }

pub fn ne_song_url(music_u: &str, id: i64, quality: i32) -> Result<(NeUrl, i32), String> {
    let order: Vec<i32> = match quality { 0 => vec![0, 1, 2], 1 => vec![1, 2, 0], 2 => vec![2, 1, 0], 3 => vec![3, 2, 1], 4 => vec![4, 3, 2], _ => vec![1, 2, 0] };
    let mut last = String::from("无可用音质");
    for q in order {
        let v = ne_eapi(music_u, "/song/enhance/download/url/v1", json!({ "id": id, "level": ne_level_of(q) }))?;
        let d = &v["data"];
        let url = d["url"].as_str().unwrap_or("");
        if !url.is_empty() {
            return Ok((NeUrl { url: url.to_string(), size: d["size"].as_i64().unwrap_or(0), br: d["br"].as_i64().unwrap_or(0), kind: d["type"].as_str().unwrap_or("mp3").to_string() }, q));
        }
        last = format!("{} 无直链 (code={})", ne_level_label(q), d["code"].as_i64().unwrap_or(-1));
    }
    Err(format!("获取网易云下载链接失败: {last}"))
}

pub fn ne_lyric(music_u: &str, id: i64) -> Result<String, String> {
    let v = ne_eapi(music_u, "/song/lyric", json!({ "id": id, "lv": -1, "tv": -1, "csrf_token": "" }))?;
    Ok(v["lrc"]["lyric"].as_str().unwrap_or("").into())
}

pub fn ne_verify(music_u: &str) -> NeLogin {
    match ne_eapi(music_u, "/nuser/account/get", json!({})) {
        Ok(v) => {
            let profile = &v["profile"];
            let nickname = profile["nickname"].as_str().unwrap_or("");
            if nickname.is_empty() {
                NeLogin { message: "MUSIC_U 无效或已过期".into(), ..Default::default() }
            } else {
                NeLogin { found: true, nickname: nickname.into(), user_id: profile["userId"].as_i64().unwrap_or(0), vip_type: profile["vipType"].as_i64().unwrap_or(0), music_u: music_u.into(), message: String::new() }
            }
        }
        Err(e) => NeLogin { message: e, ..Default::default() },
    }
}

pub fn ne_user_playlists(music_u: &str, uid: i64) -> Result<Vec<NePlaylist>, String> {
    let v = ne_eapi(music_u, "/user/playlist", json!({ "uid": uid, "limit": 1000, "offset": 0, "includeVideo": true }))?;
    let Some(arr) = v["playlist"].as_array() else { return Err("网易云歌单列表为空".into()); };
    let mut out = Vec::new();
    for p in arr {
        let id = p["id"].as_i64().unwrap_or(0);
        if id <= 0 { continue; }
        let creator = p["creator"]["userId"].as_i64().unwrap_or(0);
        out.push(NePlaylist { id: id.to_string(), name: p["name"].as_str().unwrap_or("未命名歌单").into(), cover: p["coverImgUrl"].as_str().unwrap_or("").into(), song_count: p["trackCount"].as_i64().unwrap_or(0), kind: if creator == uid { "created".into() } else { "fav".into() } });
    }
    Ok(out)
}

pub fn ne_playlist_songs(music_u: &str, id: &str) -> Result<(String, String, Vec<Song>), String> {
    let v = ne_eapi(music_u, "/v6/playlist/detail", json!({ "id": id.parse::<i64>().unwrap_or(0), "n": 1000, "s": 0 }))?;
    let pl = &v["playlist"];
    let songs = pl["tracks"].as_array().map(|a| a.iter().map(ne_to_song).collect::<Vec<_>>()).unwrap_or_default();
    Ok((pl["name"].as_str().unwrap_or("网易云歌单").into(), pl["coverImgUrl"].as_str().unwrap_or("").into(), songs))
}

// ═══════════════════ QQ 歌单 ═══════════════════

fn slice_json(text: &str) -> &str {
    match (text.find('{'), text.rfind('}')) { (Some(a), Some(b)) if b > a => &text[a..=b], _ => text }
}
fn clean_cover(url: &str) -> String { url.split('?').next().unwrap_or(url).trim().to_string() }

pub fn qq_my_playlists(authst: &str, uin: &str) -> Result<Vec<QqPlaylist>, String> {
    let c = client_qq()?;
    let cookie = format!("uin=o{uin}; qm_keyst={authst}; qqmusic_key={authst}");
    let mut out: Vec<QqPlaylist> = Vec::new();
    let url = format!("{}/rsc/fcgi-bin/fcg_user_created_diss?hostuin={uin}&sin=0&size=200&format=json", qq_playlist_base());
    let resp = c.get(&url).header("User-Agent", QQ_UA).header("Referer", "https://y.qq.com/portal/profile.html").header("Cookie", cookie.clone()).send().map_err(|e| format!("获取自建歌单失败: {e}"))?;
    if !resp.status().is_success() { return Err(format!("获取自建歌单失败: HTTP {}", resp.status())); }
    let text = resp.text().map_err(|e| e.to_string())?;
    let v: Value = serde_json::from_str(slice_json(&text)).map_err(|e| format!("自建歌单解析失败: {e}"))?;
    if let Some(list) = v["data"]["disslist"].as_array() {
        for x in list {
            let tid = x["tid"].as_i64().unwrap_or(0);
            if tid <= 0 { continue; }
            out.push(QqPlaylist { id: tid.to_string(), name: x["diss_name"].as_str().unwrap_or("未命名歌单").into(), cover: clean_cover(x["diss_cover"].as_str().unwrap_or("")), song_count: x["song_cnt"].as_i64().unwrap_or(0), kind: "created".into() });
        }
    }
    let url = format!("{}/fav/fcgi-bin/fcg_get_profile_order_asset.fcg?ct=20&cid=205360956&userid={uin}&reqtype=3&sin=0&size=100&g_tk=5381&format=json", qq_playlist_base());
    if let Ok(resp) = c.get(&url).header("User-Agent", QQ_UA).header("Referer", "https://y.qq.com/portal/profile.html").header("Cookie", cookie).send() {
        if resp.status().is_success() {
            if let Ok(text) = resp.text() {
                if let Ok(v) = serde_json::from_str::<Value>(slice_json(&text)) {
                    if let Some(list) = v["data"]["cdlist"].as_array() {
                        for x in list {
                            let id = x["dissid"].as_i64().unwrap_or(0);
                            let id = if id > 0 { id } else { x["dissid"].as_str().unwrap_or("0").parse::<i64>().unwrap_or(0) };
                            if id <= 0 { continue; }
                            out.push(QqPlaylist { id: id.to_string(), name: x["dissname"].as_str().unwrap_or("收藏歌单").into(), cover: clean_cover(x["logo"].as_str().unwrap_or("")), song_count: x["songnum"].as_i64().unwrap_or(0), kind: "fav".into() });
                        }
                    }
                }
            }
        }
    }
    Ok(out)
}

pub fn qq_playlist_songs(disstid: &str, authst: &str, uin: &str) -> Result<(String, Vec<Song>), String> {
    let body = json!({
        "comm": { "authst": authst, "ct": "19", "cv": "1859", "uin": uin, "tmeLoginType": "3", "format": "json" },
        "req_1": { "module": "music.srfDissInfo.DissInfo", "method": "CgiGetDiss",
            "param": { "disstid": disstid.parse::<i64>().unwrap_or(0), "dirid": 0, "tag": 1, "song_begin": 0, "song_num": 500, "userinfo": 1, "orderlist": 1 } }
    });
    let resp = musicu_post(&body)?;
    let req = &resp["req_1"];
    let code = req["code"].as_i64().unwrap_or(-1);
    if code != 0 { return Err(format!("获取歌单详情失败: code={code}")); }
    let data = &req["data"];
    let name = data["dirinfo"]["title"].as_str().or_else(|| data["dirinfo"]["dissname"].as_str()).unwrap_or("QQ 音乐歌单").to_string();
    let songs = data["songlist"].as_array().map(|a| a.iter().map(parse_song).collect()).unwrap_or_default();
    Ok((name, songs))
}

// ═══════════════════ 登录态（Linux 本地凭据 / 环境变量） ═══════════════════

fn read_cred(name: &str) -> Option<Value> {
    let p = cfg_dir().join(name);
    std::fs::read_to_string(p).ok().and_then(|s| serde_json::from_str(&s).ok())
}

/// Linux 没有 Windows 客户端进程内存可扫描：从环境变量或本地凭据文件（手动登录）读取 QQ 登录态
pub fn qq_login_state() -> LoginState {
    let env_t = std::env::var("YOUZI_QQ_AUTHST").ok().unwrap_or_default();
    let env_u = std::env::var("YOUZI_QQ_UIN").ok().unwrap_or_default();
    if !env_t.trim().is_empty() && !env_u.trim().is_empty() {
        return LoginState { authst: env_t.trim().into(), uin: env_u.trim().into(), found: true, vip: std::env::var("YOUZI_QQ_VIP").map(|v| v == "1" || v == "true").unwrap_or(false), message: "已从环境变量读取 QQ 音乐登录态".into() };
    }
    if let Some(v) = read_cred("qq_login.json") {
        let authst = v["authst"].as_str().unwrap_or("").trim().to_string();
        let uin = v["uin"].as_str().unwrap_or("").trim().to_string();
        if !authst.is_empty() && !uin.is_empty() {
            return LoginState { authst, uin, found: true, vip: v["vip"].as_bool().unwrap_or(false), message: "已从本地凭据读取 QQ 音乐登录态".into() };
        }
    }
    LoginState { found: false, message: "未配置 QQ 音乐登录态（Linux 无客户端进程内存可扫描）：点击卡片手动粘贴 authst / uin".into(), ..Default::default() }
}

pub fn save_qq_cred(authst: &str, uin: &str, vip: bool) {
    let _ = std::fs::create_dir_all(cfg_dir());
    let p = cfg_dir().join("qq_login.json");
    let _ = std::fs::write(&p, serde_json::to_string_pretty(&json!({ "authst": authst, "uin": uin, "vip": vip })).unwrap_or_default());
    #[cfg(unix)] { use std::os::unix::fs::PermissionsExt; let _ = std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o600)); }
}
pub fn clear_qq_cred() { let _ = std::fs::remove_file(cfg_dir().join("qq_login.json")); }

pub fn ne_login_state() -> NeLogin {
    let env_u = std::env::var("YOUZI_NE_MUSIC_U").ok().unwrap_or_default();
    if !env_u.trim().is_empty() {
        let mut r = ne_verify(env_u.trim());
        if std::env::var("YOUZI_NE_UID").is_ok() && r.found { r.user_id = std::env::var("YOUZI_NE_UID").unwrap().parse().unwrap_or(r.user_id); }
        if std::env::var("YOUZI_NE_NICK").is_ok() && r.found { r.nickname = std::env::var("YOUZI_NE_NICK").unwrap(); }
        if std::env::var("YOUZI_NE_VIPTYPE").is_ok() && r.found { r.vip_type = std::env::var("YOUZI_NE_VIPTYPE").unwrap().parse().unwrap_or(r.vip_type); }
        if !r.message.is_empty() && !r.found { return r; }
        r.message = "已从环境变量读取网易云登录态".into();
        return r;
    }
    if let Some(v) = read_cred("ne_login.json") {
        let mu = v["music_u"].as_str().unwrap_or("").trim().to_string();
        if !mu.is_empty() {
            let mut r = ne_verify(&mu);
            if r.found {
                if let Some(uid) = v["user_id"].as_i64() { r.user_id = uid; }
                if let Some(nick) = v["nickname"].as_str() { if !nick.is_empty() { r.nickname = nick.into(); } }
                r.vip_type = v["vip_type"].as_i64().unwrap_or(r.vip_type);
                r.message = "已从本地凭据读取网易云登录态".into();
                return r;
            }
            // 离线/网络失败时保留本地缓存的显示信息，但标记 found=false 提示重检
            return r;
        }
    }
    NeLogin { found: false, message: "未检测到网易云登录态（Linux 无客户端进程内存可扫描）：点击卡片手动粘贴 MUSIC_U".into(), ..Default::default() }
}

pub fn save_ne_cred(n: &NeLogin) {
    let _ = std::fs::create_dir_all(cfg_dir());
    let p = cfg_dir().join("ne_login.json");
    let _ = std::fs::write(&p, serde_json::to_string_pretty(&json!({ "music_u": n.music_u, "nickname": n.nickname, "user_id": n.user_id, "vip_type": n.vip_type })).unwrap_or_default());
    #[cfg(unix)] { use std::os::unix::fs::PermissionsExt; let _ = std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o600)); }
}
pub fn clear_ne_cred() { let _ = std::fs::remove_file(cfg_dir().join("ne_login.json")); }

pub fn fetch_bytes(url: &str, ua: &str, referer: &str) -> Result<Vec<u8>, String> {
    let c = client_dl()?;
    let mut req = c.get(url).header("User-Agent", ua);
    if !referer.is_empty() { req = req.header("Referer", referer); }
    let resp = req.send().map_err(|e| format!("请求失败: {e}"))?;
    if !resp.status().is_success() { return Err(format!("HTTP {}", resp.status())); }
    Ok(resp.bytes().map_err(|e| e.to_string())?.to_vec())
}

pub fn download_stream(url: &str, ua: &str, referer: &str, mut on_progress: impl FnMut(u64, u64)) -> Result<Vec<u8>, String> {
    let c = client_dl()?;
    let mut req = c.get(url).header("User-Agent", ua);
    if !referer.is_empty() { req = req.header("Referer", referer); }
    let mut resp = req.send().map_err(|e| format!("请求失败: {e}"))?;
    if !resp.status().is_success() { return Err(format!("HTTP {}", resp.status())); }
    let total = resp.content_length().unwrap_or(0);
    let mut out: Vec<u8> = Vec::with_capacity(total as usize);
    let mut buf = [0u8; 65536];
    let mut last = std::time::Instant::now();
    loop {
        let n = resp.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 { break; }
        out.extend_from_slice(&buf[..n]);
        if last.elapsed().as_millis() >= 120 { on_progress(out.len() as u64, total); last = std::time::Instant::now(); }
    }
    on_progress(out.len() as u64, total.max(out.len() as u64));
    Ok(out)
}