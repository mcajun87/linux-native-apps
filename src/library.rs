//! 本地音乐库：扫描下载目录 music/、同名封面与歌词关联、去重、排序、删除、歌单导入占位
use crate::db;
use crate::model::*;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub const AUDIO_EXTS: &[&str] = &["flac", "mp3", "ogg", "m4a", "wav", "aac"];
pub fn norm(s: &str) -> String { s.trim().to_lowercase().split_whitespace().collect::<Vec<_>>().join(" ") }
pub fn song_key(singer: &str, title: &str) -> String {
    let mut h = Sha256::new(); h.update(format!("{}-{}", norm(singer), norm(title)).as_bytes());
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}
pub fn key_of_stem(stem: &str) -> String {
    match stem.split_once(" - ") { Some((a, b)) => song_key(a.trim(), b.trim()), None => song_key("", stem.trim()) }
}
pub fn quality_rank(fmt: &str, size: i64) -> (i32, i64) {
    let f = match fmt.to_lowercase().as_str() { "wav" => 5, "flac" => 4, "m4a" => 3, "ogg" => 2, "mp3" => 1, _ => 0 };
    (f, size)
}
pub fn music_dir(root: &str) -> PathBuf { Path::new(root).join("music") }
pub fn covers_dir(root: &str) -> PathBuf { Path::new(root).join("covers") }
pub fn lyrics_dir(root: &str) -> PathBuf { Path::new(root).join("lyrics") }

fn find_asset(audio: &Path, sub: &str, exts: &[&str]) -> Option<String> {
    let root = audio.parent()?.parent()?;
    let stem = audio.file_stem()?.to_str()?;
    let dir = root.join(sub);
    for e in exts { let p = dir.join(format!("{stem}.{e}")); if p.is_file() { return Some(p.to_string_lossy().to_string()); } }
    None
}
pub fn find_cover(audio: &Path) -> Option<String> { find_asset(audio, "covers", &["jpg", "jpeg", "png", "webp"]) }
pub fn find_lyric(audio: &Path) -> Option<String> { find_asset(audio, "lyrics", &["lrc"]) }

pub fn scan(root: &str) -> Result<Vec<LocalTrack>, String> {
    let dir = music_dir(root);
    if !dir.is_dir() { return Ok(Vec::new()); }
    let added = db::load_added();
    let sources = db::load_sources();
    let mut out = Vec::new();
    let rd = std::fs::read_dir(&dir).map_err(|e| format!("读取音乐目录失败: {e}"))?;
    for ent in rd.flatten() {
        let p = ent.path();
        if !p.is_file() { continue; }
        let ext = p.extension().and_then(|s| s.to_str()).unwrap_or("").to_lowercase();
        if !AUDIO_EXTS.contains(&ext.as_str()) { continue; }
        let meta = match ent.metadata() { Ok(m) => m, Err(_) => continue };
        let path = p.to_string_lossy().to_string();
        let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_string();
        let mtime = meta.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs() as i64).unwrap_or(0);
        let added_at = added.get(&path).copied().unwrap_or(mtime);
        let source = sources.get(&path).cloned().unwrap_or_default();
        out.push(LocalTrack { name: stem.clone(), song_key: key_of_stem(&stem), path, size: meta.len(), ext, cover: find_cover(&p), lyric: find_lyric(&p), source, mtime, added_at });
    }
    Ok(out)
}

/// 默认排序：按添加时间倒序；手动拖拽过的按手动顺序，新添加（未拖过）排最前
pub fn sort_tracks(list: &mut [LocalTrack], order: &HashMap<String, i64>) {
    list.sort_by(|a, b| {
        let has = |p: &str| order.get(p).copied();
        match (has(&a.path), has(&b.path)) {
            (Some(x), Some(y)) => x.cmp(&y),
            (Some(_), None) => std::cmp::Ordering::Greater,
            (None, Some(_)) => std::cmp::Ordering::Less,
            (None, None) => b.added_at.cmp(&a.added_at),
        }
    });
}

pub fn delete_track(path: &str) -> Result<Vec<String>, String> {
    let p = Path::new(path);
    if !p.exists() { return Err(format!("文件不存在: {path}")); }
    let mut extras = Vec::new();
    if let Some(c) = find_cover(p) { extras.push(c); }
    if let Some(l) = find_lyric(p) { extras.push(l); }
    // 也尝试 API 记录的封面路径
    std::fs::remove_file(p).map_err(|e| format!("删除音频失败 [{path}]: {e}"))?;
    let mut removed = vec![path.to_string()];
    for f in extras { if std::fs::remove_file(&f).is_ok() { removed.push(f); } }
    db::remove_local_meta(path);
    Ok(removed)
}

pub fn find_duplicates(tracks: &[LocalTrack]) -> Vec<DupGroup> {
    let mut map: HashMap<String, Vec<&LocalTrack>> = HashMap::new();
    for t in tracks { map.entry(t.song_key.clone()).or_default().push(t); }
    let mut out = Vec::new();
    for (_, mut files) in map {
        if files.len() < 2 { continue; }
        files.sort_by(|a, b| quality_rank(&b.ext, b.size as i64).cmp(&quality_rank(&a.ext, a.size as i64)));
        let title = files[0].name.clone();
        out.push(DupGroup { title, files: files.iter().map(|t| DupFile { path: t.path.clone(), size: t.size as i64, fmt: t.ext.clone() }).collect() });
    }
    out
}

pub fn cleanup_duplicates(tracks: &[LocalTrack]) -> String {
    let groups = find_duplicates(tracks);
    if groups.is_empty() { return "没有发现重复歌曲".into(); }
    let mut removed = 0usize; let mut failed = 0usize;
    for g in &groups {
        for f in g.files.iter().skip(1) {
            match delete_track(&f.path) { Ok(_) => removed += 1, Err(_) => failed += 1 }
        }
    }
    format!("已清理 {removed} 个低音质重复文件（保留最高音质），失败 {failed} 个")
}

pub fn open_folder(path: &str) {
    let p = Path::new(path);
    let music = p.join("music"); let target = if music.is_dir() { music } else { p.to_path_buf() };
    let _ = std::process::Command::new("xdg-open").arg(target).spawn();
}

pub fn sanitize_filename(s: &str) -> String {
    let mut out: String = s.chars().map(|c| if r#"/\:*?"<>|"#.contains(c) || (c as u32) < 32 { '_' } else { c }).collect();
    while out.ends_with('.') || out.ends_with(' ') { out.pop(); }
    if out.trim().is_empty() { "未命名".into() } else { out.trim().to_string() }
}

/// 歌单占位/本地曲目 -> 播放器队列项
pub fn track_title_artist(path: &str, fallback_title: &str, fallback_artist: &str) -> (String, String) {
    if !path.is_empty() {
        if let Some(stem) = Path::new(path).file_stem().and_then(|s| s.to_str()) {
            if let Some((a, b)) = stem.split_once(" - ") { return (b.trim().to_string(), a.trim().to_string()); }
            return (stem.to_string(), if fallback_artist.is_empty() { String::new() } else { fallback_artist.to_string() });
        }
    }
    (fallback_title.to_string(), fallback_artist.to_string())
}