//! 网络层：红果官网目录/榜单/详情公开页、红果搜索接口、西饭官方 App 接口，以及 URL 解析与外部播放器启动。
use crate::hg_model::*;
use crate::hg_parser;
use regex::Regex;
use serde_json::Value;
use std::io::Read;
use std::time::Duration;

const UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/122.0.0.0 Safari/537.36";

pub fn site_base() -> String { std::env::var("HONGGUO_SITE").unwrap_or_else(|_| "https://hongguoduanju.com".into()).trim_end_matches('/').to_string() }
pub fn xifan_base() -> String { std::env::var("HONGGUO_XIFAN").unwrap_or_else(|_| "https://xifan-api-cn.youlishipin.com".into()).trim_end_matches('/').to_string() }

fn system_tls() -> Option<ureq::tls::TlsConfig> {
    // 与 jvideo 网络层一致：直接读取系统 CA 证书包，不依赖 ureq 的 platform-verifier 可选特性
    let pem = std::fs::read("/etc/ssl/certs/ca-certificates.crt").ok()?;
    let text = String::from_utf8_lossy(&pem);
    let mut certs: Vec<ureq::tls::Certificate<'static>> = Vec::new();
    let mut cur = String::new(); let mut inside = false;
    for line in text.lines() {
        if line.contains("BEGIN CERTIFICATE") { inside = true; cur.clear(); cur.push_str(line); cur.push('\n'); }
        else if inside { cur.push_str(line); cur.push('\n'); if line.contains("END CERTIFICATE") { if let Ok(c) = ureq::tls::Certificate::from_pem(cur.as_bytes()) { certs.push(c); } inside = false; } }
    }
    if certs.is_empty() { return None; }
    Some(ureq::tls::TlsConfig::builder().root_certs(ureq::tls::RootCerts::new_with_certs(&certs)).build())
}
pub fn agent(timeout_secs: u64) -> ureq::Agent {
    let mut b = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(timeout_secs)))
        .timeout_connect(Some(Duration::from_secs(15)))
        .http_status_as_error(false)
        .user_agent(UA);
    if let Some(tls) = system_tls() { b = b.tls_config(tls); }
    b.build().into()
}
pub fn download_agent() -> ureq::Agent {
    let mut b = ureq::Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(25)))
        .timeout_per_read(Some(Duration::from_secs(60)))
        .http_status_as_error(false)
        .user_agent(UA);
    if let Some(tls) = system_tls() { b = b.tls_config(tls); }
    b.build().into()
}

fn friendly(e: ureq::Error) -> String {
    let msg = e.to_string();
    if msg.contains("timeout") || msg.contains("Timeout") { "连接超时，请检查网络后重试".into() } else { format!("网络请求失败：{msg}") }
}

pub fn fetch_text(url: &str, timeout_secs: u64, referer: Option<&str>) -> Result<String, String> {
    let ag = agent(timeout_secs);
    let mut req = ag.get(url).header("Accept", "text/html,application/json,*/*").header("Accept-Language", "zh-CN,zh;q=0.9");
    if let Some(r) = referer { req = req.header("Referer", r); }
    let mut resp = req.call().map_err(friendly)?;
    let status = resp.status().as_u16();
    let text = resp.body_mut().read_to_string().map_err(|e| format!("读取响应失败：{e}")).unwrap_or_default();
    if status >= 400 {
        if text.contains("Access Denied") || status == 444 { return Err(format!("来源接口拒绝本次请求（HTTP {status}）")); }
        return Err(format!("来源请求失败（HTTP {status}）"));
    }
    Ok(text)
}

pub fn fetch_bytes(url: &str, timeout_secs: u64) -> Result<Vec<u8>, String> {
    let ag = agent(timeout_secs);
    let mut resp = ag.get(url).header("Accept", "image/avif,image/webp,image/png,image/jpeg,*/*").call().map_err(friendly)?;
    let status = resp.status().as_u16();
    if status >= 400 { return Err(format!("HTTP {status}")); }
    resp.body_mut().read_to_vec().map_err(|e| format!("读取图片失败：{e}"))
}

fn enc(s: &str) -> String {
    let mut out = String::new();
    for b in s.as_bytes() { match b { b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(*b as char), _ => out.push_str(&format!("%{b:02X}")) } }
    out
}

pub fn is_ranking(cat: &str) -> bool { matches!(cat, "hot-drama" | "hot-real-drama" | "hot-comic-drama" | "hot-ai-drama") }

pub fn browse(source: &str, category: &str, genre: &str, page: u32) -> Result<BrowseResult, String> {
    if source == "xifan" {
        let base = xifan_base();
        let genres = match fetch_xifan_genres() { Ok(g) => g, Err(e) => return Err(e) };
        let selected = if !genre.is_empty() { genres.iter().find(|(s, _)| s == genre).cloned() }
            else { genres.iter().find(|(_, l)| l == "都市").cloned().or_else(|| genres.first().cloned()) };
        let (slug, label, id) = match selected {
            Some((s, l)) => { let id = s.split('-').next().and_then(|x| x.parse::<i64>().ok()).unwrap_or(0); (s, l, id) }
            _ => return Err("西饭没有返回可用分类".into()),
        };
        let url = format!("{base}/xifan/drama/portalPage?reqType=aggregationPage&offset={}&categoryId={id}&categoryNames={}&categoryVersion=1&version=2001001&androidVersionCode=28",
            (page.max(1) - 1) * 30, enc(&label));
        let raw = fetch_text(&url, 12, None)?;
        let v: Value = serde_json::from_str(&raw).map_err(|_| "西饭返回异常数据".to_string())?;
        if v.get("ret").and_then(|x| x.as_i64()) != Some(0) { return Err("西饭来源暂不可用，请稍后重试".into()); }
        let result = v.get("result").ok_or("西饭返回结果为空")?;
        Ok(hg_parser::parse_xifan_list(result, page.max(1), &genres, &slug))
    } else {
        let base = site_base();
        let ranking = is_ranking(category);
        if category == "comic" && !ranking {
            return Ok(BrowseResult { page: 1, message: "漫画属于图文阅读，暂不支持视频播放或下载；请切换「漫剧」或打开来源页面阅读。".into(), ..Default::default() });
        }
        let url = if ranking {
            format!("{base}/rank/{category}{}?page={}", "", page.max(1))
        } else {
            format!("{base}/category/{}{}{}", enc(category), if genre.is_empty() { String::new() } else { format!("/{}", enc(genre)) }, if page > 1 { format!("?page={page}") } else { String::new() })
        };
        let html = fetch_text(&url, 15, Some(&format!("{base}/")))?;
        if ranking { hg_parser::parse_rank(&html, category, page.max(1), &base) } else { hg_parser::parse_catalog(&html, category, page.max(1), &base) }
    }
}

fn fetch_xifan_genres() -> Result<Vec<(String, String)>, String> {
    let base = xifan_base();
    let url = format!("{base}/xifan/drama/portalPage?reqType=duanjuCategory&version=2001001&androidVersionCode=28");
    let raw = fetch_text(&url, 12, None)?;
    let v: Value = serde_json::from_str(&raw).map_err(|_| "西饭分类返回异常数据".to_string())?;
    if v.get("ret").and_then(|x| x.as_i64()) != Some(0) { return Err("西饭来源暂不可用，请稍后重试".into()); }
    let genres = hg_parser::parse_xifan_genres(v.get("result").unwrap_or(&Value::Null));
    if genres.is_empty() { return Err("西饭没有返回可用分类".into()); }
    Ok(genres)
}

pub fn search_hongguo(keyword: &str, page: u32) -> Result<(Vec<Series>, u32), String> {
    let base = site_base();
    let url = format!("{base}/api/search/result?aid=8662&query={}&page={}", enc(keyword), page.max(1));
    let raw = fetch_text(&url, 12, Some(&format!("{base}/")))?;
    hg_parser::parse_hongguo_search(&raw, &base)
}

pub fn search_xifan(keyword: &str, page: u32) -> Result<(Vec<Series>, u32), String> {
    let base = xifan_base();
    let url = format!("{base}/xifan/search/getSearchList?keyword={}&pageIndex={}&version=2001001&androidVersionCode=28", enc(keyword), page.max(1));
    let raw = fetch_text(&url, 12, None)?;
    let v: Value = serde_json::from_str(&raw).map_err(|_| "西饭搜索返回异常数据".to_string())?;
    if v.get("ret").and_then(|x| x.as_i64()) != Some(0) { return Err("西饭搜索暂不可用".into()); }
    let r = hg_parser::parse_xifan_list(v.get("result").unwrap_or(&Value::Null), page.max(1), &[], "");
    let total = r.results.len() as u32;
    Ok((r.results, total))
}

pub fn detail(series_id: &str) -> Result<Detail, String> {
    if let Some(rest) = series_id.strip_prefix("xifan:") {
        let parts: Vec<&str> = rest.split(':').collect();
        if parts.len() != 2 { return Err("西饭剧集编号无效".into()); }
        let base = xifan_base();
        let url = format!("{base}/xifan/drama/getDuanjuInfo?source={}&duanjuId={}&version=2001001&androidVersionCode=28", enc(parts[0]), enc(parts[1]));
        let raw = fetch_text(&url, 12, None)?;
        let v: Value = serde_json::from_str(&raw).map_err(|_| "西饭详情返回异常数据".to_string())?;
        if v.get("ret").and_then(|x| x.as_i64()) != Some(0) { return Err("西饭详情暂不可用，请稍后重试".into()); }
        hg_parser::parse_xifan_detail(v.get("result").ok_or("西饭详情为空")?, series_id)
    } else {
        if series_id.len() < 6 || !series_id.chars().all(|c| c.is_ascii_digit()) { return Err("剧集编号无效".into()); }
        let base = site_base();
        let url = format!("{base}/detail?series_id={series_id}");
        let html = fetch_text(&url, 15, Some(&format!("{base}/")))?;
        hg_parser::parse_detail(&html, series_id, &base)
    }
}

/// 解析某集可播放/可下载的直接地址。红果走官网播放页公开明文 MP4，西饭返回官方 App 的 302 播放地址。
pub fn resolve_play(series_id: &str, vid: &str, play_url: &str) -> Result<String, String> {
    if series_id.starts_with("xifan:") {
        if !play_url.starts_with("https://") && !play_url.starts_with("http://") { return Err("西饭未提供有效 HTTPS 播放地址".into()); }
        return Ok(play_url.to_string());
    }
    let base = site_base();
    let url = format!("{base}/player/{}/{vid}", enc(series_id));
    let html = fetch_text(&url, 15, Some(&format!("{base}/")))?;
    let re = Regex::new(r#""contentUrl"\s*:\s*"([^"]+)""#).unwrap();
    if let Some(c) = re.captures(&html) {
        let u = c[1].replace("\\u002F", "/").replace("\\/", "/").replace("\\u0026", "&");
        if u.starts_with("https://") || u.starts_with("http://") { return Ok(u); }
    }
    Err("官网公开页未提供本集明文播放地址，可能为锁定/预览集".into())
}

pub fn friendly_http_error(prefix: &str, msg: &str) -> String {
    let m = msg.replace("来源接口拒绝本次请求", "接口拒绝本次请求");
    format!("{prefix}：{m}")
}

// ---------- 外部播放器 ----------
fn which(cmd: &str) -> Option<String> {
    if cmd.contains('/') { return if std::path::Path::new(cmd).exists() { Some(cmd.to_string()) } else { None }; }
    let path = std::env::var("PATH").unwrap_or_default();
    for dir in path.split(':') {
        let p = std::path::Path::new(dir).join(cmd);
        if p.exists() { return Some(p.to_string_lossy().to_string()); }
    }
    None
}

pub fn launch_player(url: &str, referer: Option<&str>, pref: &str) -> Result<String, String> {
    let want = if pref == "auto" || pref.contains("自动") { "auto" } else if pref.contains("mpv") { "mpv" } else if pref.contains("ffplay") { "ffplay" } else if pref.contains("系统") { "xdg-open" } else { "auto" };
    let referer = referer.unwrap_or("https://hongguoduanju.com/");
    if want == "mpv" || want == "auto" {
        if let Some(bin) = which("mpv") {
            let mut c = std::process::Command::new(bin);
            c.arg("--force-window=yes").arg("--keep-open=no").arg("--title=红果短剧")
                .arg(format!("--http-header-fields=Referer: {referer}")).arg(url)
                .stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
            c.spawn().map_err(|e| format!("启动 mpv 失败：{e}"))?;
            return Ok("mpv".into());
        }
    }
    if want == "ffplay" || want == "auto" {
        if let Some(bin) = which("ffplay") {
            let mut c = std::process::Command::new(bin);
            c.arg("-autoexit").arg("-window_title").arg("红果短剧").arg("-referer").arg(referer).arg(url)
                .stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
            c.spawn().map_err(|e| format!("启动 ffplay 失败：{e}"))?;
            return Ok("ffplay".into());
        }
    }
    if want == "xdg-open" || want == "auto" {
        if let Some(bin) = which("xdg-open") {
            std::process::Command::new(bin).arg(url).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null())
                .spawn().map_err(|e| format!("启动系统播放器失败：{e}"))?;
            return Ok("系统默认播放器".into());
        }
    }
    Err("未找到可用播放器：请安装 mpv 或 ffmpeg（ffplay），或选择「系统默认播放器」".into())
}

/// 下载回调：参数为已下载字节、总字节。返回 Ok(()) 表示继续，Err(()) 表示用户停止。
pub fn download_to<F: FnMut(u64, u64) -> bool>(url: &str, referer: Option<&str>, part_path: &str, mut cb: F) -> Result<u64, String> {
    let ag = download_agent();
    let mut req = ag.get(url).header("Accept", "*/*");
    if let Some(r) = referer { req = req.header("Referer", r); }
    let mut resp = req.call().map_err(friendly)?;
    let status = resp.status().as_u16();
    if status >= 400 { return Err(format!("下载请求失败（HTTP {status}）")); }
    let total = resp.headers().get("content-length").and_then(|v| v.to_str().ok()).and_then(|x| x.parse::<u64>().ok()).unwrap_or(0);
    let mut reader = resp.body_mut().as_reader();
    if let Some(p) = std::path::Path::new(part_path).parent() { std::fs::create_dir_all(p).map_err(|e| format!("创建下载目录失败：{e}"))?; }
    let mut file = std::fs::File::create(part_path).map_err(|e| format!("创建文件失败：{e}"))?;
    use std::io::Write;
    let mut got = 0u64; let mut buf = [0u8; 65536]; let mut last_cb = 0u64;
    loop {
        let n = reader.read(&mut buf).map_err(|e| format!("下载中断：{e}"))?;
        if n == 0 { break; }
        file.write_all(&buf[..n]).map_err(|e| format!("写入文件失败：{e}"))?;
        got += n as u64;
        if got - last_cb >= 128 * 1024 || (total > 0 && got >= total) { last_cb = got; if !cb(got, total) { return Err("__STOPPED__".into()); } }
    }
    file.flush().ok();
    if total > 0 && got < total { return Err(format!("下载不完整：已下载 {got} / {total} 字节")); }
    if got == 0 { return Err("下载内容为空".into()); }
    if !cb(got, total.max(got)) { return Err("__STOPPED__".into()); }
    Ok(got)
}