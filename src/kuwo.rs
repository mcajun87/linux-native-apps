//! 酷我音乐匿名音源（并入自 lx-music-native / lx-music-desktop 的 kw 协议）
//! 搜索：search.kuwo.cn/r.s；播放/下载直链：antiserver.kuwo.cn/anti.s；封面：img4.kuwo.cn
use crate::model::*;
use std::io::Read;
use std::time::Duration;

fn client() -> Result<reqwest::blocking::Client, String> {
    reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(25))
        .user_agent("Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 Chrome/120 Safari/537.36")
        .build().map_err(|e| format!("创建网络客户端失败: {e}"))
}

fn enc(s: &str) -> String {
    let mut o = String::new();
    for b in s.as_bytes() {
        if b.is_ascii_alphanumeric() || matches!(*b, b'-' | b'_' | b'.' | b'~') { o.push(*b as char); }
        else { o.push_str(&format!("%{:02X}", b)); }
    }
    o
}
fn unescape(s: &str) -> String { s.replace("&amp;", "&").replace("&quot;", "\"").replace("&#39;", "'").replace("&lt;", "<").replace("&gt;", ">") }

/// 解析 MINFO 大小（如 "size:11.42Mb"）为字节数
fn parse_size_mb(minfo: &str, bitrate: u32) -> i64 {
    for seg in minfo.split(';') {
        if seg.contains(&format!("bitrate:{bitrate}")) {
            for part in seg.split(',') {
                if let Some(v) = part.strip_prefix("size:") {
                    let v = v.trim();
                    if let Some(num) = v.strip_suffix("Mb").or_else(|| v.strip_suffix("mb")) {
                        if let Ok(x) = num.trim().parse::<f64>() { return (x * 1024.0 * 1024.0) as i64; }
                    }
                }
            }
        }
    }
    0
}

pub fn search(keyword: &str, page: i32) -> Result<(Vec<Song>, i64, i64), String> {
    let url = format!("http://search.kuwo.cn/r.s?client=kt&all={}&pn={}&rn=30&uid=794762570&ver=kwplayer_ar_9.2.2.1&vipver=1&show_copyright_off=1&newver=1&ft=music&cluster=0&strategy=2012&encoding=utf8&rformat=json&vermerge=1&mobi=1&issubtitle=1", enc(keyword), (page.max(1) - 1) * 30);
    let text = client()?.get(&url).send().map_err(|e| format!("酷我搜索请求失败：{e}"))?.text().map_err(|e| format!("读取酷我响应失败：{e}"))?;
    let v: serde_json::Value = serde_json::from_str(&text).map_err(|e| format!("解析酷我返回失败：{e}"))?;
    let total = v["TOTAL"].as_i64().or_else(|| v["TOTAL"].as_str().and_then(|s| s.parse().ok())).unwrap_or(0);
    let mut out = Vec::new();
    for it in v["abslist"].as_array().cloned().unwrap_or_default() {
        let get = |k: &str| it[k].as_str().map(|s| s.to_string()).or_else(|| it[k].as_i64().map(|n| n.to_string())).unwrap_or_default();
        let rid = get("MUSICRID").replace("MUSIC_", "");
        if rid.is_empty() { continue; }
        let name = unescape(&get("SONGNAME"));
        if name.is_empty() { continue; }
        let artist = unescape(&get("ARTIST")).replace('&', "、");
        let album = unescape(&get("ALBUM"));
        let interval = get("DURATION").parse::<i64>().unwrap_or(0);
        let minfo = get("MINFO");
        let pic = get("web_albumpic_short");
        let cover = if pic.is_empty() { String::new() } else { format!("https://img4.kuwo.cn/star/albumcover/{pic}") };
        let size320 = parse_size_mb(&minfo, 320);
        let size128 = parse_size_mb(&minfo, 128);
        out.push(Song {
            mid: rid,
            name,
            subtitle: if get("SUBTITLE").is_empty() { String::new() } else { format!("({})", unescape(&get("SUBTITLE"))) },
            interval,
            singer: if artist.is_empty() { vec![] } else { vec![Singer { mid: get("ARTISTID"), name: artist }] },
            album: Album { mid: String::new(), name: album, pmid: String::new() },
            file: SongFile { media_mid: String::new(), size_flac: 0, size_320mp3: size320, size_192ogg: 0, size_128mp3: size128 },
            source: "kuwo".into(),
            cover_url: cover,
        });
    }
    let has_next = (page as i64) * 30 < total;
    let nextpage = if has_next { page as i64 + 1 } else { 0 };
    Ok((out, total, nextpage))
}

pub fn play_url(rid: &str) -> Result<String, String> {
    let rid = rid.trim().replace("MUSIC_", "");
    let url = format!("http://antiserver.kuwo.cn/anti.s?type=convert_url&rid=MUSIC_{}&format=mp3&response=url", rid);
    let text = client()?.get(&url).send().map_err(|e| format!("获取酷我播放地址失败：{e}"))?.text().map_err(|e| e.to_string())?;
    let u = text.trim().to_string();
    if u.starts_with("http") && !u.contains("404") && !u.contains("refuse") { Ok(u) }
    else { Err(format!("酷我音源未返回有效地址：{}", u.chars().take(80).collect::<String>())) }
}

/// 下载音频直链（强制 HTTP/1.1 + 超时，规避 kw-bj CDN 的 HTTP/2 拒连）
pub fn fetch_audio(url: &str, mut progress: impl FnMut(u64, u64), cancel: &std::sync::atomic::AtomicBool) -> Result<Vec<u8>, String> {
    let c = reqwest::blocking::Client::builder().no_proxy().http1_only().tcp_nodelay(true)
        .timeout(Duration::from_secs(120)).connect_timeout(Duration::from_secs(12))
        .user_agent("Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 Chrome/120 Safari/537.36").build().map_err(|e| format!("创建下载客户端失败: {e}"))?;
    let mut last_err = String::new();
    for candidate in [url.to_string(), url.replace("https://", "http://")] {
        if cancel.load(std::sync::atomic::Ordering::Relaxed) { return Err("已取消".into()); }
        let resp_r = c.get(&candidate).header("Referer", "https://www.kuwo.cn/").send();
        let mut resp = match resp_r { Ok(r) => r, Err(e) => { let mut msg = e.to_string(); let mut src = std::error::Error::source(&e); while let Some(se) = src { msg.push_str(&format!(": {se}")); src = se.source(); } last_err = msg; continue; } };
        if !resp.status().is_success() { last_err = format!("HTTP {}", resp.status()); continue; }
        let total = resp.content_length().unwrap_or(0);
        let mut out: Vec<u8> = Vec::with_capacity(total as usize);
        let mut buf = [0u8; 65536];
        let mut last = std::time::Instant::now();
        let mut read_err = None;
        loop {
            if cancel.load(std::sync::atomic::Ordering::Relaxed) { return Err("已取消".into()); }
            match resp.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => { out.extend_from_slice(&buf[..n]); if last.elapsed().as_millis() >= 120 { progress(out.len() as u64, total); last = std::time::Instant::now(); } }
                Err(e) => { read_err = Some(e.to_string()); break; }
            }
        }
        if let Some(e) = read_err { last_err = format!("读取音频流失败: {e}"); continue; }
        progress(out.len() as u64, total.max(out.len() as u64));
        return Ok(out);
    }
    Err(format!("下载酷我音频失败: {last_err}"))
}

pub fn lyric(rid: &str) -> String {
    // 酷我歌词接口（失败时静默返回空）
    let rid = rid.trim().replace("MUSIC_", "");
    let url = format!("https://m.kuwo.cn/newh5/singles/songinfoandlrc?musicId={rid}");
    let Ok(c) = client() else { return String::new(); };
    let Ok(resp) = c.get(&url).header("Referer", "https://www.kuwo.cn/").send() else { return String::new(); };
    let Ok(v) = resp.json::<serde_json::Value>() else { return String::new(); };
    let mut rows: Vec<(f64, String)> = v["data"]["lrclist"].as_array().map(|a| a.iter().filter_map(|x| {
        let t = x["time"].as_str().and_then(|s| s.parse::<f64>().ok()).or_else(|| x["time"].as_f64())?;
        let s = x["lineLyric"].as_str().unwrap_or("").to_string();
        Some((t, s))
    }).collect()).unwrap_or_default();
    rows.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    rows.into_iter().map(|(t, s)| { let m = (t / 60.0) as u64; let sec = t - (m as f64) * 60.0; format!("[{:02}:{:05.2}]{}\n", m, sec, s) }).collect()
}
