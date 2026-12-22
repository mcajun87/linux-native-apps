//! NFO 生成：移植自上游 scripts/nfo.py（对齐 bili-sync-up utils/nfo.rs）
use crate::model::{bval, sval, AppState};
use serde_json::Value;

#[derive(Debug, Clone, Default)]
pub struct Staff { pub name: String, pub title: String, pub face: String, pub mid: String }

#[derive(Debug, Clone, Default)]
pub struct VideoInfo {
    pub id: String, pub title: String, pub original_title: String, pub uploader: String, pub uploader_id: String, pub uploader_face: String,
    pub upload_date: String, pub fav_time: String, pub duration: i64, pub description: String,
    pub view_count: i64, pub like_count: i64, pub coin_count: i64, pub comment_count: i64, pub danmaku_count: i64,
    pub favorite_count: i64, pub repost_count: i64, pub thumbnail: String, pub rating_score: String, pub series: String,
    pub tagline: String, pub staff: Vec<Staff>, pub categories: Vec<String>, pub tags: Vec<String>,
    pub season_number: Option<i64>, pub episode_number: Option<i64>,
}

pub fn sanitize(s: &str) -> String {
    s.chars().filter(|&c| matches!(c, '\t' | '\r' | '\n') || (c as u32 >= 0x20 && c as u32 <= 0xD7FF) || (c as u32 >= 0xE000 && c as u32 <= 0xFFFD) || (c as u32 >= 0x10000 && c as u32 <= 0x10FFFF)).collect()
}
pub fn x(s: &str) -> String {
    sanitize(s).replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}
pub fn clean(s: &str) -> String {
    let re = regex::Regex::new(r"<[^>]+>").unwrap();
    re.replace_all(s, "").to_string()
}
pub fn cdata(s: &str) -> String { format!("<![CDATA[{}]]>", sanitize(s).replace("]]>", "]]]]><![CDATA[>")) }
fn date(uploaded: &str) -> String {
    if uploaded.len() >= 8 { format!("{}-{}-{}", &uploaded[..4], &uploaded[4..6], &uploaded[6..8]) } else { String::new() }
}
fn cfg_bool(st: &AppState, key: &str, def: bool) -> bool { st.settings.get(key).map(bval).unwrap_or(def) }
fn cfg_str(st: &AppState, key: &str, def: &str) -> String { st.settings.get(key).map(sval).filter(|s| !s.is_empty()).unwrap_or_else(|| def.to_string()) }

fn actor_name(uploader: &str, st: &AppState) -> String {
    let nm = clean(uploader).trim().to_string();
    if !nm.is_empty() { return nm; }
    match cfg_str(st, "nfo_empty_upper_strategy", "skip").to_lowercase().as_str() {
        "placeholder" => clean(&cfg_str(st, "nfo_empty_upper_placeholder", "官方内容")),
        "default" => clean(&cfg_str(st, "nfo_empty_upper_default_name", "哔哩哔哩")),
        _ => String::new(),
    }
}
fn staff_info(info: &VideoInfo) -> (String, String) {
    let names: Vec<String> = info.staff.iter().filter_map(|s| { let n = clean(&s.name).trim().to_string(); if n.is_empty() { None } else { Some(n) } }).collect();
    let director = info.staff.iter().find(|s| { let t = clean(&s.title); ["导演", "監督", "监督", "总导演"].iter().any(|k| t.contains(k)) }).map(|s| clean(&s.name).trim().to_string()).unwrap_or_default();
    (names.join(", "), director)
}
fn actor_block(info: &VideoInfo, uploader: &str, st: &AppState) -> Vec<String> {
    if !cfg_bool(st, "nfo_include_actor_info", true) { return vec![]; }
    let mut lines = vec![];
    if !info.staff.is_empty() {
        let mut idx = 0;
        for s in &info.staff {
            let nm = clean(&s.name).trim().to_string(); if nm.is_empty() { continue; }
            idx += 1;
            let role = { let t = clean(if s.title.is_empty() { "参与者" } else { &s.title }).trim().to_string(); if t.is_empty() { "参与者".to_string() } else { t } };
            lines.push("  <actor>".into()); lines.push(format!("    <name>{}</name>", x(&nm))); lines.push(format!("    <role>{}</role>", x(&role)));
            if !s.face.is_empty() { lines.push(format!("    <thumb>{}</thumb>", x(&s.face))); }
            if !s.mid.is_empty() && s.mid.chars().all(|c| c.is_ascii_digit()) && s.mid != "0" { lines.push(format!("    <profile>https://space.bilibili.com/{}</profile>", s.mid)); }
            lines.push(format!("    <order>{}</order>", idx)); lines.push("  </actor>".into());
        }
        if !lines.is_empty() { return lines; }
    }
    let aname = actor_name(uploader, st); if aname.is_empty() { return vec![]; }
    lines.push("  <actor>".into()); lines.push(format!("    <name>{}</name>", x(&aname))); lines.push("    <role>UP主</role>".into());
    if !info.uploader_face.is_empty() { lines.push(format!("    <thumb>{}</thumb>", x(&info.uploader_face))); }
    if !info.uploader_id.is_empty() && info.uploader_id.chars().all(|c| c.is_ascii_digit()) && info.uploader_id != "0" { lines.push(format!("    <profile>https://space.bilibili.com/{}</profile>", info.uploader_id)); }
    lines.push("    <order>1</order>".into()); lines.push("  </actor>".into()); lines
}

pub fn movie_nfo(info: &VideoInfo, st: &AppState) -> String {
    let title = clean(&info.title);
    let orig = if info.original_title.is_empty() { title.clone() } else { clean(&info.original_title) };
    let uploader = clean(&info.uploader);
    let studio = if uploader.is_empty() { clean(&cfg_str(st, "nfo_default_studio", "")) } else { uploader.clone() };
    let mut uploaded = info.upload_date.clone();
    if cfg_str(st, "nfo_time_type", "favtime") == "favtime" && !info.fav_time.is_empty() { uploaded = info.fav_time.clone(); }
    let desc = clean(&info.description).chars().take(2000).collect::<String>();
    let include_genre = cfg_bool(st, "nfo_include_genre", true);
    let include_bili = cfg_bool(st, "nfo_include_bilibili_info", true);
    let mut l: Vec<String> = vec![
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>".into(), "<movie>".into(),
        format!("  <title>{}</title>", x(&title)), format!("  <originaltitle>{}</originaltitle>", x(&orig)),
        format!("  <sorttitle>{}</sorttitle>", x(&title)), format!("  <studio>{}</studio>", x(&studio)),
        format!("  <year>{}</year>", x(if uploaded.len() >= 4 { &uploaded[..4] } else { "" })),
        format!("  <premiered>{}</premiered>", date(&uploaded)), format!("  <aired>{}</aired>", date(&uploaded)),
        format!("  <runtime>{}</runtime>", info.duration / 60), format!("  <plot>{}</plot>", cdata(&desc)),
        "  <outline/>".into(), "  <lockdata>true</lockdata>".into(), format!("  <dateadded>{}</dateadded>", date(&uploaded)),
        format!("  <uniqueid type=\"bilibili\" default=\"true\">{}</uniqueid>", x(&info.id)),
    ];
    let tagline = clean(&info.tagline).trim().to_string(); if !tagline.is_empty() { l.push(format!("  <tagline>{}</tagline>", x(&tagline))); }
    if !info.rating_score.is_empty() && info.rating_score != "0" { l.push(format!("  <userrating>{}</userrating>", x(&info.rating_score))); }
    let set = clean(&info.series).trim().to_string();
    if !set.is_empty() { l.push("  <set>".into()); l.push(format!("    <name>{}</name>", x(&set))); l.push("  </set>".into()); }
    let (credits, director) = staff_info(info);
    if !credits.is_empty() { l.push(format!("  <credits>{}</credits>", x(&credits))); }
    if !director.is_empty() { l.push(format!("  <director>{}</director>", x(&director))); }
    let country = clean(&cfg_str(st, "nfo_default_country", "")); if !country.is_empty() { l.push(format!("  <country>{}</country>", x(&country))); }
    let mpaa = clean(&cfg_str(st, "nfo_default_mpaa", "")); if !mpaa.is_empty() { l.push(format!("  <mpaa>{}</mpaa>", x(&mpaa))); }
    if !info.thumbnail.is_empty() { l.push(format!("  <thumb>{}</thumb>", x(&info.thumbnail))); l.push(format!("  <fanart>{}</fanart>", x(&info.thumbnail))); }
    if include_bili {
        for (label, key, val) in [("播放量","view_count",info.view_count),("点赞数","like_count",info.like_count),("投币数","coin_count",info.coin_count),
            ("评论数","comment_count",info.comment_count),("弹幕数","danmaku_count",info.danmaku_count),("收藏数","favorite_count",info.favorite_count),("分享数","repost_count",info.repost_count)] {
            if val > 0 { l.push(format!("  <tag>{}: {}</tag>", label, val)); }
            let _ = key;
        }
    }
    if include_genre {
        let mut seen = vec![];
        for c in info.categories.iter().chain(info.tags.iter()) { let c = clean(c); if !c.is_empty() && !seen.contains(&c) { seen.push(c); if seen.len() >= 10 { break; } } }
        for c in seen { l.push(format!("  <genre>{}</genre>", x(&c))); }
    }
    l.extend(actor_block(info, &uploader, st)); l.push("</movie>".into()); l.join("\n") + "\n"
}

pub fn episode_nfo(info: &VideoInfo, season: i64, episode: i64, st: &AppState) -> String {
    let title = clean(&info.title); let uploader = clean(&info.uploader);
    let mut uploaded = info.upload_date.clone();
    if cfg_str(st, "nfo_time_type", "favtime") == "favtime" && !info.fav_time.is_empty() { uploaded = info.fav_time.clone(); }
    let desc: String = clean(&info.description).chars().take(2000).collect();
    let mut l: Vec<String> = vec![
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>".into(), "<episodedetails>".into(),
        format!("  <title>{}</title>", x(&title)), format!("  <season>{}</season>", season), format!("  <episode>{}</episode>", episode),
        format!("  <showtitle>{}</showtitle>", x(&uploader)), format!("  <studio>{}</studio>", x(&uploader)),
        format!("  <aired>{}</aired>", date(&uploaded)), format!("  <runtime>{}</runtime>", info.duration / 60),
        format!("  <plot>{}</plot>", cdata(&desc)), "  <outline/>".into(), "  <lockdata>true</lockdata>".into(),
        format!("  <uniqueid type=\"bilibili\" default=\"true\">{}</uniqueid>", x(&info.id)),
    ];
    if !info.thumbnail.is_empty() { l.push(format!("  <thumb>{}</thumb>", x(&info.thumbnail))); }
    let tagline = clean(&info.tagline).trim().to_string(); if !tagline.is_empty() { l.push(format!("  <tagline>{}</tagline>", x(&tagline))); }
    if !info.rating_score.is_empty() && info.rating_score != "0" { l.push(format!("  <userrating>{}</userrating>", x(&info.rating_score))); }
    let mpaa = clean(&cfg_str(st, "nfo_default_mpaa", "")); if !mpaa.is_empty() { l.push(format!("  <mpaa>{}</mpaa>", x(&mpaa))); }
    if cfg_bool(st, "nfo_include_bilibili_info", true) {
        for (label, val) in [("播放量", info.view_count), ("点赞数", info.like_count), ("投币数", info.coin_count)] { if val > 0 { l.push(format!("  <tag>{}: {}</tag>", label, val)); } }
    }
    let (credits, director) = staff_info(info);
    if !credits.is_empty() { l.push(format!("  <credits>{}</credits>", x(&credits))); }
    if !director.is_empty() { l.push(format!("  <director>{}</director>", x(&director))); }
    l.extend(actor_block(info, &uploader, st)); l.push("</episodedetails>".into()); l.join("\n") + "\n"
}

pub fn tvshow_nfo(show_name: &str, uploader: &str, intro: &str, uploaded: &str, poster_url: &str, fanart_url: &str, st: &AppState, uploader_face: &str, uploader_id: &str, rating: &str, view_count: i64, like_count: i64, total_seasons: i64, total_episodes: i64) -> String {
    let sn = clean(show_name);
    let mut l: Vec<String> = vec![
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>".into(), "<tvshow>".into(),
        format!("  <title>{}</title>", x(&sn)), format!("  <originaltitle>{}</originaltitle>", x(&sn)), format!("  <showtitle>{}</showtitle>", x(&sn)),
        format!("  <studio>{}</studio>", x(&{ let u = clean(uploader); if u.is_empty() { clean(&cfg_str(st, "nfo_default_studio", "")) } else { u } })),
        format!("  <year>{}</year>", x(if uploaded.len() >= 4 { &uploaded[..4] } else { "" })),
        format!("  <premiered>{}</premiered>", date(uploaded)), format!("  <plot>{}</plot>", cdata(&clean(intro))),
        "  <outline/>".into(), "  <lockdata>true</lockdata>".into(), format!("  <status>{}</status>", x(&cfg_str(st, "nfo_default_tvshow_status", "Continuing"))),
    ];
    let country = clean(&cfg_str(st, "nfo_default_country", "")); if !country.is_empty() { l.push(format!("  <country>{}</country>", x(&country))); }
    let mpaa = clean(&cfg_str(st, "nfo_default_mpaa", "")); if !mpaa.is_empty() { l.push(format!("  <mpaa>{}</mpaa>", x(&mpaa))); }
    if total_seasons > 0 { l.push(format!("  <totalseasons>{}</totalseasons>", total_seasons)); }
    if total_episodes > 0 { l.push(format!("  <totalepisodes>{}</totalepisodes>", total_episodes)); }
    if !rating.is_empty() && rating != "0" { l.push(format!("  <userrating>{}</userrating>", x(rating))); }
    if cfg_bool(st, "nfo_include_bilibili_info", true) {
        if view_count > 0 { l.push(format!("  <tag>播放量: {}</tag>", view_count)); }
        if like_count > 0 { l.push(format!("  <tag>点赞数: {}</tag>", like_count)); }
    }
    if !poster_url.is_empty() { l.push(format!("  <thumb aspect=\"poster\">{}</thumb>", x(poster_url))); }
    if !fanart_url.is_empty() { l.push(format!("  <fanart><thumb>{}</thumb></fanart>", x(fanart_url))); }
    let fi = VideoInfo { uploader_face: uploader_face.into(), uploader_id: uploader_id.into(), ..Default::default() };
    l.extend(actor_block(&fi, uploader, st)); l.push("</tvshow>".into()); l.join("\n") + "\n"
}

pub fn season_nfo(show_name: &str, season: i64, intro: &str, uploaded: &str, st: &AppState, rating: &str, total_episodes: i64) -> String {
    let sn = clean(show_name);
    let mut l: Vec<String> = vec![
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>".into(), "<season>".into(),
        format!("  <title>{} 第{}季</title>", x(&sn), season), format!("  <seasonnumber>{}</seasonnumber>", season), format!("  <showtitle>{}</showtitle>", x(&sn)),
        format!("  <year>{}</year>", x(if uploaded.len() >= 4 { &uploaded[..4] } else { "" })), format!("  <premiered>{}</premiered>", date(uploaded)),
        format!("  <plot>{}</plot>", cdata(&clean(intro))), "  <outline/>".into(), "  <lockdata>true</lockdata>".into(),
    ];
    if !rating.is_empty() && rating != "0" { l.push(format!("  <userrating>{}</userrating>", x(rating))); }
    if total_episodes > 0 { l.push(format!("  <totalepisodes>{}</totalepisodes>", total_episodes)); }
    let mpaa = clean(&cfg_str(st, "nfo_default_mpaa", "")); if !mpaa.is_empty() { l.push(format!("  <mpaa>{}</mpaa>", x(&mpaa))); }
    l.push("</season>".into()); l.join("\n") + "\n"
}

pub fn should_use_series(src: &crate::model::Source, st: &AppState) -> bool {
    match src.kind.as_str() {
        "bangumi" => true,
        "collection" => { let cus = st.settings.get("collection_use_season_structure").map(bval).unwrap_or(true); cus || src.collection_aggregate_enabled }
        _ => false,
    }
}

/// 解析插件式字段（与上游保持一致的最小状态 JSON）
pub fn info_from_json(v: &Value) -> VideoInfo {
    let get_s = |k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
    let get_i = |k: &str| v.get(k).and_then(|x| x.as_i64()).unwrap_or(0);
    VideoInfo { id: get_s("id"), title: get_s("title"), original_title: get_s("original_title"), uploader: get_s("uploader"),
        uploader_id: get_s("uploader_id"), uploader_face: get_s("uploader_face"), upload_date: get_s("upload_date"), fav_time: get_s("fav_time"),
        duration: get_i("duration"), description: get_s("description"), view_count: get_i("view_count"), like_count: get_i("like_count"),
        coin_count: get_i("coin_count"), comment_count: get_i("comment_count"), danmaku_count: get_i("danmaku_count"),
        favorite_count: get_i("favorite_count"), repost_count: get_i("repost_count"), thumbnail: get_s("thumbnail"),
        rating_score: get_s("rating_score"), series: get_s("series"), tagline: get_s("tagline"), ..Default::default() }
}
