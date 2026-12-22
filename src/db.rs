//! SQLite 持久化：歌单、本地排序 / 添加时间 / 音源、本地索引（对齐上游 library.rs / playlist.rs 表结构）
use crate::model::*;
use rusqlite::{params, Connection};
use std::path::PathBuf;

pub fn now_ms() -> i64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0) }
pub fn db_path() -> PathBuf { crate::net::cfg_dir().join("youzi.db") }
pub fn open() -> Result<Connection, String> {
    let _ = std::fs::create_dir_all(crate::net::cfg_dir());
    let c = Connection::open(db_path()).map_err(|e| format!("打开数据库失败: {e}"))?;
    init(&c)?;
    Ok(c)
}
fn init(c: &Connection) -> Result<(), String> {
    c.execute_batch("
        CREATE TABLE IF NOT EXISTS local_order (path TEXT PRIMARY KEY, sort_order INTEGER NOT NULL);
        CREATE TABLE IF NOT EXISTS local_added (path TEXT PRIMARY KEY, added_at INTEGER NOT NULL);
        CREATE TABLE IF NOT EXISTS local_source (path TEXT PRIMARY KEY, source TEXT NOT NULL);
        CREATE TABLE IF NOT EXISTS local_song (path TEXT PRIMARY KEY, size INTEGER, fmt TEXT, song_key TEXT, title TEXT, artist TEXT, cover TEXT, lyric TEXT, mtime INTEGER, added_at INTEGER);
        CREATE TABLE IF NOT EXISTS playlist (id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT NOT NULL, cover TEXT, source TEXT DEFAULT '', created_at INTEGER NOT NULL, sort_order INTEGER NOT NULL DEFAULT 0);
        CREATE TABLE IF NOT EXISTS playlist_track (
            id INTEGER PRIMARY KEY AUTOINCREMENT, playlist_id INTEGER NOT NULL, path TEXT NOT NULL,
            title TEXT NOT NULL DEFAULT '', artist TEXT NOT NULL DEFAULT '', cover TEXT,
            added_at INTEGER NOT NULL, downloaded INTEGER NOT NULL DEFAULT 0,
            songmid TEXT, media_mid TEXT, album_mid TEXT, source TEXT DEFAULT '',
            lyric TEXT, format TEXT, size INTEGER NOT NULL DEFAULT 0
        );
        CREATE INDEX IF NOT EXISTS idx_pt_pl ON playlist_track(playlist_id);
    ").map_err(|e| format!("初始化数据库失败: {e}"))?;
    let _ = c.execute("ALTER TABLE playlist ADD COLUMN sort_order INTEGER NOT NULL DEFAULT 0", []);
    Ok(())
}
pub fn load_added() -> std::collections::HashMap<String, i64> {
    let mut m = std::collections::HashMap::new();
    if let Ok(c) = open() { if let Ok(mut st) = c.prepare("SELECT path, added_at FROM local_added") { if let Ok(rows) = st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))) { for r in rows.flatten() { m.insert(r.0, r.1); } } } }
    m
}
pub fn load_order() -> std::collections::HashMap<String, i64> {
    let mut m = std::collections::HashMap::new();
    if let Ok(c) = open() { if let Ok(mut st) = c.prepare("SELECT path, sort_order FROM local_order") { if let Ok(rows) = st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))) { for r in rows.flatten() { m.insert(r.0, r.1); } } } }
    m
}
pub fn load_sources() -> std::collections::HashMap<String, String> {
    let mut m = std::collections::HashMap::new();
    if let Ok(c) = open() { if let Ok(mut st) = c.prepare("SELECT path, source FROM local_source") { if let Ok(rows) = st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))) { for r in rows.flatten() { m.insert(r.0, r.1); } } } }
    m
}
pub fn save_added(path: &str, ts: i64) { if let Ok(c) = open() { let _ = c.execute("INSERT OR IGNORE INTO local_added (path, added_at) VALUES (?1, ?2)", params![path, ts]); } }
pub fn save_order(paths: &[String]) {
    if let Ok(mut c) = open() {
        if let Ok(tx) = c.transaction() {
            let _ = tx.execute("DELETE FROM local_order", []);
            for (i, p) in paths.iter().enumerate() { let _ = tx.execute("INSERT INTO local_order (path, sort_order) VALUES (?1, ?2)", params![p, i as i64]); }
            let _ = tx.commit();
        }
    }
}
pub fn save_source(path: &str, source: &str) {
    if let Ok(c) = open() { let _ = c.execute("INSERT INTO local_source (path, source) VALUES (?1, ?2) ON CONFLICT(path) DO UPDATE SET source = excluded.source", params![path, source]); }
}
pub fn remove_local_meta(path: &str) {
    if let Ok(c) = open() {
        for sql in ["DELETE FROM local_added WHERE path = ?1", "DELETE FROM local_order WHERE path = ?1", "DELETE FROM local_source WHERE path = ?1", "DELETE FROM playlist_track WHERE path = ?1"] {
            let _ = c.execute(sql, params![path]);
        }
    }
}
pub fn rebuild_local_index(tracks: &[LocalTrack]) {
    if let Ok(mut c) = open() {
        if let Ok(tx) = c.transaction() {
            let _ = tx.execute("DELETE FROM local_song", []);
            for t in tracks {
                let stem = std::path::Path::new(&t.path).file_stem().and_then(|s| s.to_str()).unwrap_or(&t.name);
                let (artist, title) = stem.split_once(" - ").map(|(a, b)| (a.trim().to_string(), b.trim().to_string())).unwrap_or_else(|| (String::new(), stem.to_string()));
                let _ = tx.execute("INSERT OR REPLACE INTO local_song (path, size, fmt, song_key, title, artist, cover, lyric, mtime, added_at) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)",
                    params![t.path, t.size as i64, t.ext, t.song_key, title, artist, t.cover, t.lyric, t.mtime, t.added_at]);
            }
            let _ = tx.commit();
        }
    }
}
pub fn migrate_local_paths(from: &str, to: &str) {
    if let Ok(c) = open() {
        for (t, col) in [("local_order", "path"), ("local_source", "path"), ("local_added", "path"), ("local_song", "path"), ("playlist_track", "path")] {
            let sql = format!("UPDATE {t} SET {col} = REPLACE({col}, ?1, ?2) WHERE {col} LIKE ?3");
            let _ = c.execute(&sql, params![from, to, format!("%{from}%")]);
        }
    }
}

// ─────────── 歌单 ───────────
pub fn list_playlists() -> Vec<Playlist> {
    let mut out = Vec::new();
    let Ok(c) = open() else { return out; };
    let Ok(mut st) = c.prepare("SELECT p.id, p.name, p.created_at, COALESCE(p.cover,''), COALESCE(p.source,''), (SELECT COUNT(*) FROM playlist_track t WHERE t.playlist_id = p.id) FROM playlist p ORDER BY p.sort_order ASC, p.id ASC") else { return out; };
    if let Ok(rows) = st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?, r.get::<_, String>(3)?, r.get::<_, String>(4)?, r.get::<_, i64>(5)?))) {
        for (id, name, created_at, cover, source, count) in rows.flatten() {
            let cover = if !cover.is_empty() { Some(cover) } else {
                c.query_row("SELECT cover FROM playlist_track WHERE playlist_id = ?1 AND downloaded = 1 AND cover IS NOT NULL AND cover <> '' ORDER BY id ASC LIMIT 1", params![id], |r| r.get::<_, String>(0)).ok()
            };
            out.push(Playlist { id, name, track_count: count, created_at, cover, source });
        }
    }
    out
}
pub fn create_playlist(name: &str) -> Result<i64, String> {
    let c = open()?; let n = name.trim(); if n.is_empty() { return Err("歌单名不能为空".into()); }
    let mx: i64 = c.query_row("SELECT COALESCE(MAX(sort_order),0) FROM playlist", [], |r| r.get(0)).unwrap_or(0);
    c.execute("INSERT INTO playlist (name, source, created_at, sort_order) VALUES (?1, '', ?2, ?3)", params![n, now_ms(), mx + 1]).map_err(|e| e.to_string())?;
    Ok(c.last_insert_rowid())
}
pub fn rename_playlist(id: i64, name: &str) -> Result<(), String> {
    let n = name.trim(); if n.is_empty() { return Err("歌单名不能为空".into()); }
    open()?.execute("UPDATE playlist SET name = ?1 WHERE id = ?2", params![n, id]).map_err(|e| e.to_string())?; Ok(())
}
pub fn delete_playlist(id: i64) -> Result<(), String> {
    let c = open()?; c.execute("DELETE FROM playlist_track WHERE playlist_id = ?1", params![id]).map_err(|e| e.to_string())?;
    c.execute("DELETE FROM playlist WHERE id = ?1", params![id]).map_err(|e| e.to_string())?; Ok(())
}
pub fn set_playlist_cover(id: i64, cover: Option<&str>) { if let Ok(c) = open() { let _ = c.execute("UPDATE playlist SET cover = ?1 WHERE id = ?2", params![cover, id]); } }
pub fn playlist_tracks(pid: i64) -> Vec<PlaylistTrack> {
    let mut out = Vec::new();
    let Ok(c) = open() else { return out; };
    let Ok(mut st) = c.prepare("SELECT id, playlist_id, path, title, artist, cover, added_at, downloaded, songmid, media_mid, album_mid, COALESCE(source,''), lyric, format, size FROM playlist_track WHERE playlist_id = ?1 ORDER BY id ASC") else { return out; };
    if let Ok(rows) = st.query_map(params![pid], |r| Ok(PlaylistTrack {
        id: r.get(0)?, playlist_id: r.get(1)?, path: r.get(2)?, title: r.get(3)?, artist: r.get(4)?, cover: r.get(5)?, added_at: r.get(6)?,
        downloaded: r.get::<_, i64>(7)? != 0, songmid: r.get(8)?, media_mid: r.get(9)?, album_mid: r.get(10)?, source: r.get(11)?, lyric: r.get(12)?, format: r.get(13)?, size: r.get(14)?,
    })) {
        for r in rows.flatten() { out.push(r); }
    }
    out
}
pub fn add_local_to_playlist(pid: i64, t: &LocalTrack) -> Result<(), String> {
    let c = open()?;
    let dup: i64 = c.query_row("SELECT COUNT(*) FROM playlist_track WHERE playlist_id = ?1 AND path = ?2", params![pid, t.path], |r| r.get(0)).unwrap_or(0);
    if dup > 0 { return Err("该歌曲已在歌单中".into()); }
    let stem = std::path::Path::new(&t.path).file_stem().and_then(|s| s.to_str()).unwrap_or(&t.name);
    let (artist, title) = stem.split_once(" - ").map(|(a, b)| (a.trim().to_string(), b.trim().to_string())).unwrap_or_else(|| (String::new(), stem.to_string()));
    c.execute("INSERT INTO playlist_track (playlist_id, path, title, artist, cover, added_at, downloaded, source, lyric, format, size) VALUES (?1,?2,?3,?4,?5,?6,1,?7,?8,?9,?10)",
        params![pid, t.path, title, artist, t.cover, now_ms(), t.source, t.lyric, t.ext, t.size as i64]).map_err(|e| e.to_string())?;
    Ok(())
}
#[allow(clippy::too_many_arguments)]
pub fn insert_pending_track(pid: i64, song: &Song, artist: &str, cover: Option<&str>, cover_saved: bool) -> Result<i64, String> {
    let c = open()?;
    let _ = cover_saved;
    let path = format!("{}:{}", song.source, song.mid);
    c.execute("INSERT INTO playlist_track (playlist_id, path, title, artist, cover, added_at, downloaded, songmid, media_mid, album_mid, source, size) VALUES (?1,?2,?3,?4,?5,?6,0,?7,?8,?9,?10,0)",
        params![pid, path, song.name, artist, cover, now_ms(), song.mid, song.file.media_mid, song.album.mid, song.source]).map_err(|e| e.to_string())?;
    Ok(c.last_insert_rowid())
}
pub fn mark_track_downloaded(pid: i64, songmid: &str, path: &str, cover: Option<&str>, lyric: Option<&str>, format: &str, size: i64) {
    if let Ok(c) = open() {
        let _ = c.execute("UPDATE playlist_track SET downloaded = 1, path = ?1, cover = COALESCE(?2, cover), lyric = COALESCE(?3, lyric), format = ?4, size = ?5 WHERE playlist_id = ?6 AND songmid = ?7",
            params![path, cover, lyric, format, size, pid, songmid]);
        // 补齐同歌单里相同 songmid 的未下载占位
        let _ = c.execute("UPDATE playlist_track SET downloaded = 1 WHERE playlist_id = ?1 AND songmid = ?2 AND downloaded = 0", params![pid, songmid]);
    }
}
pub fn remove_playlist_track(id: i64) { if let Ok(c) = open() { let _ = c.execute("DELETE FROM playlist_track WHERE id = ?1", params![id]); } }
pub fn move_playlist_track(pid: i64, from: usize, to: usize) {
    let mut tr = playlist_tracks(pid); if from >= tr.len() || to >= tr.len() || from == to { return; }
    let it = tr.remove(from); tr.insert(to, it);
    if let Ok(mut c) = open() { if let Ok(tx) = c.transaction() {
        for (i, t) in tr.iter().enumerate() { let _ = tx.execute("UPDATE playlist_track SET id = ?1 WHERE id = ?2", params![-(i as i64 + 1), t.id]); }
        for (i, t) in tr.iter().enumerate() { let _ = tx.execute("UPDATE playlist_track SET id = ?1 WHERE id = ?2", params![t.id, -(i as i64 + 1)]); }
        let _ = tx.commit();
    } }
}
pub fn find_playlists_with_track(path: &str) -> Vec<(i64, String)> {
    let mut out = Vec::new();
    if let Ok(c) = open() {
        if let Ok(mut st) = c.prepare("SELECT DISTINCT p.id, p.name FROM playlist p JOIN playlist_track t ON t.playlist_id = p.id WHERE t.path = ?1") {
            if let Ok(rows) = st.query_map(params![path], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))) { for r in rows.flatten() { out.push(r); } }
        }
    }
    out
}

pub fn move_playlist(id: i64, dir: i64) {
    let pls: Vec<i64> = list_playlists().iter().map(|p| p.id).collect();
    let Some(i) = pls.iter().position(|x| *x == id) else { return; };
    let j = (i as i64 + dir).clamp(0, pls.len() as i64 - 1) as usize;
    if i == j { return; }
    let mut order = pls.clone(); let it = order.remove(i); order.insert(j, it);
    if let Ok(c) = open() { for (k, pid) in order.iter().enumerate() { let _ = c.execute("UPDATE playlist SET sort_order = ?1 WHERE id = ?2", params![k as i64 + 1, pid]); } }
}
