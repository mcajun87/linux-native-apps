//! 下载与解锁：QQ 音乐 QMC2 加密流降级链 + 网易云 eapi 直链；封面 / 歌词落盘
use crate::library::{covers_dir, lyrics_dir, music_dir, sanitize_filename};
use crate::model::*;
use crate::net;
use crate::qmc2;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Quality { Flac, Ogg320, Mp3_320, Ogg192, Mp3_128 }
impl Quality {
    pub fn from_code(code: i32) -> Self { match code { 0 => Quality::Flac, 1 => Quality::Ogg320, 2 => Quality::Ogg192, 3 => Quality::Mp3_320, 4 => Quality::Mp3_128, _ => Quality::Ogg320 } }
    pub fn prefix(self) -> &'static str { match self { Quality::Flac => "F0M0", Quality::Ogg320 => "O8M0", Quality::Mp3_320 => "M800", Quality::Ogg192 => "O6M0", Quality::Mp3_128 => "M500" } }
    pub fn ext(self) -> &'static str { match self { Quality::Flac => "flac", Quality::Ogg320 | Quality::Ogg192 => "ogg", Quality::Mp3_320 | Quality::Mp3_128 => "mp3" } }
    pub fn cdn_ext(self) -> &'static str { match self { Quality::Flac => "mflac", Quality::Ogg320 | Quality::Ogg192 => "mgg", Quality::Mp3_320 | Quality::Mp3_128 => "mp3" } }
    pub fn is_encrypted(self) -> bool { matches!(self, Quality::Flac | Quality::Ogg320 | Quality::Ogg192) }
    pub fn label(self) -> &'static str { match self { Quality::Flac => "SQ 无损品质", Quality::Ogg320 => "HQ 高品质 320k", Quality::Mp3_320 => "HQ 高品质 320k MP3", Quality::Ogg192 => "标准品质 192k", Quality::Mp3_128 => "标准品质 128k" } }
    pub fn fallback_chain(self) -> Vec<Quality> {
        const ORDER: [Quality; 5] = [Quality::Flac, Quality::Ogg320, Quality::Mp3_320, Quality::Ogg192, Quality::Mp3_128];
        let idx = ORDER.iter().position(|&q| q == self).unwrap_or(0);
        let mut chain = vec![self];
        chain.extend(ORDER.iter().skip(idx + 1).copied());
        chain.extend(ORDER.iter().take(idx).copied());
        chain
    }
}
pub fn build_filename(media_mid: &str, quality: Quality) -> String { format!("{}{}.{}", quality.prefix(), media_mid, quality.cdn_ext()) }
fn audio_magic_ok(ext: &str, data: &[u8]) -> bool {
    match ext {
        "flac" => data.starts_with(b"fLaC"),
        "ogg" => data.starts_with(b"OggS"),
        "mp3" => data.starts_with(b"ID3") || (data.len() > 1 && data[0] == 0xff && (data[1] & 0xe0) == 0xe0),
        _ => !data.is_empty(),
    }
}

/// 下载 QQ 音乐并解密（真实语义：按偏好音质及其降级链依次尝试 GetEDownUrl -> GetEVkey -> QMC2 解密 -> 魔数校验）
pub fn download_qq(song: &Song, singer_name: &str, output_dir: &str, save_cover: bool, authst: &str, uin: &str, quality: i32, progress: &mut dyn FnMut(u64, u64), cancel: &AtomicBool) -> Result<UnlockResult, String> {
    if song.file.media_mid.is_empty() { return Err("缺少 media_mid，无法构造下载文件名".into()); }
    let preferred = Quality::from_code(quality);
    let mut last_err = String::new();
    let mut picked: Option<(Quality, Vec<u8>)> = None;
    for (idx, cand) in preferred.fallback_chain().into_iter().enumerate() {
        if cancel.load(Ordering::Relaxed) { return Err("已取消".into()); }
        if idx > 0 { progress(0, 0); }
        let fname = build_filename(&song.file.media_mid, cand);
        let dl = match net::qq_get_download_url(&fname, &song.mid, authst, uin) {
            Ok(d) => d, Err(e) => { last_err = format!("{} 获取下载链接失败: {e}", cand.label()); continue; }
        };
        if dl.result != 0 || dl.purl.is_empty() { last_err = format!("{} 不可用 (result={})", cand.label(), dl.result); continue; }
        let url = format!("{}/{}", net::qq_cdn_base(), dl.purl.trim_start_matches('/'));
        let bytes = match net::download_stream(&url, "Mozilla/5.0", "https://y.qq.com/", |d, t| progress(d, t)) {
            Ok(b) => b, Err(e) => { last_err = format!("{}: {e}", cand.label()); continue; }
        };
        let decrypted = if cand.is_encrypted() {
            let ekey = match net::qq_get_ekey(&fname, &song.mid, authst, uin) { Ok(k) => k, Err(e) => { last_err = format!("{} 获取 ekey 失败: {e}", cand.label()); continue; } };
            match decrypt_bytes(&bytes, &ekey) {
                Ok(d) => d, Err(e) => { last_err = format!("{} 解密失败: {e}", cand.label()); continue; }
            }
        } else { bytes };
        if decrypted.is_empty() { last_err = format!("{} 解密结果为空", cand.label()); continue; }
        if !audio_magic_ok(cand.ext(), &decrypted) { last_err = format!("{} 返回的不是有效音频文件, 尝试降级", cand.label()); continue; }
        picked = Some((cand, decrypted));
        break;
    }
    let (q, data) = picked.ok_or_else(|| format!("所有音质均下载失败。最后一次错误：{last_err}"))?;
    let downgraded = q != preferred;
    finalize(song, singer_name, output_dir, save_cover, q.ext(), q.label(), q.is_encrypted(), data, downgraded, progress)
}

/// 下载酷我 MP3 直链（并入自 lx-music-native 的酷我音源）
pub fn download_kuwo(song: &Song, singer_name: &str, output_dir: &str, save_cover: bool, progress: &mut dyn FnMut(u64, u64), cancel: &AtomicBool) -> Result<UnlockResult, String> {
    if cancel.load(Ordering::Relaxed) { return Err("已取消".into()); }
    let url = crate::kuwo::play_url(&song.mid)?;
    let bytes = crate::kuwo::fetch_audio(&url, |d, t| progress(d, t), cancel)?;
    if bytes.is_empty() { return Err("酷我下载结果为空".into()); }
    if !audio_magic_ok("mp3", &bytes) { return Err("酷我返回的不是有效 MP3 音频".into()); }
    finalize(song, singer_name, output_dir, save_cover, "mp3", "酷我 MP3", false, bytes, false, progress)
}

pub fn download_netease(song: &Song, singer_name: &str, output_dir: &str, save_cover: bool, music_u: &str, netease_quality: i32, progress: &mut dyn FnMut(u64, u64), cancel: &AtomicBool) -> Result<UnlockResult, String> {
    let id: i64 = song.mid.parse().map_err(|_| "网易云歌曲 ID 无效".to_string())?;
    if cancel.load(Ordering::Relaxed) { return Err("已取消".into()); }
    let (u, actual_q) = net::ne_song_url(music_u, id, netease_quality)?;
    let bytes = net::download_stream(&u.url, "Mozilla/5.0", "https://music.163.com/", |d, t| progress(d, t))?;
    if bytes.is_empty() { return Err("下载结果为空".into()); }
    let ext = if u.kind.eq_ignore_ascii_case("flac") { "flac" } else { "mp3" };
    let label = net::ne_level_label(actual_q);
    let downgraded = actual_q < netease_quality;
    finalize(song, singer_name, output_dir, save_cover, ext, label, false, bytes, downgraded, progress)
}

#[allow(clippy::too_many_arguments)]
fn finalize(song: &Song, singer_name: &str, output_dir: &str, save_cover: bool, ext: &str, label: &str, was_encrypted: bool, data: Vec<u8>, downgraded: bool, _progress: &mut dyn FnMut(u64, u64)) -> Result<UnlockResult, String> {
    let root = Path::new(output_dir);
    let mdir = music_dir(output_dir); let cdir = covers_dir(output_dir); let ldir = lyrics_dir(output_dir);
    for d in [root.to_path_buf(), mdir.clone(), cdir.clone(), ldir.clone()] { std::fs::create_dir_all(&d).map_err(|e| format!("创建目录失败 [{}]: {e}", d.display()))?; }
    let safe = sanitize_filename(&format!("{singer_name} - {}", song.name));
    let out_path = mdir.join(format!("{safe}.{ext}"));
    std::fs::write(&out_path, &data).map_err(|e| format!("写入文件失败 [{}]: {e}", out_path.display()))?;
    let mut cover_path = String::new();
    if save_cover {
        let curl = if !song.cover_url.is_empty() { song.cover_url.clone() } else if song.source == "qq" && !song.album.mid.is_empty() { song.cover() } else { String::new() };
        if !curl.is_empty() {
            let cover_ref = if song.source == "kuwo" { "https://www.kuwo.cn/" } else { "https://y.qq.com/" };
            if let Ok(img) = net::fetch_bytes(&curl, "Mozilla/5.0", cover_ref) {
                if !img.is_empty() {
                    let cp = cdir.join(format!("{safe}.jpg"));
                    if std::fs::write(&cp, &img).is_ok() { cover_path = cp.to_string_lossy().to_string(); }
                }
            }
        }
    }
    let mut lyric_path = String::new();
    let lyric = if song.source == "netease" {
        if let Ok(id) = song.mid.parse::<i64>() { net::ne_lyric(&crate::net::ne_login_state().music_u, id).unwrap_or_default() } else { String::new() }
    } else if song.source == "kuwo" {
        crate::kuwo::lyric(&song.mid)
    } else { net::qq_get_lyric(&song.mid, "", "").unwrap_or_default() };
    // QQ 歌词接口需要登录态参数时才成功；调用方下载完成后由 UI 可再次补齐（见 download_qq_with_lyric）
    if !lyric.trim().is_empty() {
        let lp = ldir.join(format!("{safe}.lrc"));
        if std::fs::write(&lp, lyric.as_bytes()).is_ok() { lyric_path = lp.to_string_lossy().to_string(); }
    }
    let size = data.len() as u64;
    let _ = was_encrypted;
    let fmt = format!("已保存 {} · {}", label, fmt_size(size));
    Ok(UnlockResult { success: true, output_path: out_path.to_string_lossy().to_string(), format: ext.into(), quality: label.into(), downgraded, size, cover_path, lyric_path, message: if downgraded { format!("{fmt}（音质降级）") } else { fmt } })
}

/// 带登录态的 QQ 下载（补歌词：用当前登录态调用 GetPlayLyricInfo）
#[allow(clippy::too_many_arguments)]
pub fn download_qq_with_auth(song: &Song, singer_name: &str, output_dir: &str, save_cover: bool, authst: &str, uin: &str, quality: i32, progress: &mut dyn FnMut(u64, u64), cancel: &AtomicBool) -> Result<UnlockResult, String> {
    let mut r = download_qq(song, singer_name, output_dir, save_cover, authst, uin, quality, progress, cancel)?;
    if r.lyric_path.is_empty() {
        if let Ok(lrc) = net::qq_get_lyric(&song.mid, authst, uin) {
            if !lrc.trim().is_empty() {
                let safe = sanitize_filename(&format!("{singer_name} - {}", song.name));
                let lp = lyrics_dir(output_dir).join(format!("{safe}.lrc"));
                if std::fs::write(&lp, lrc.as_bytes()).is_ok() { r.lyric_path = lp.to_string_lossy().to_string(); }
            }
        }
    }
    Ok(r)
}

/// 下载单张封面到 covers/，返回路径（失败返回 None）
pub fn fetch_cover_to(url: &str, output_dir: &str, stem: &str) -> Option<String> {
    let cdir = covers_dir(output_dir); let _ = std::fs::create_dir_all(&cdir);
    let img = net::fetch_bytes(url, "Mozilla/5.0", "https://y.qq.com/").ok()?;
    if img.is_empty() { return None; }
    let p = cdir.join(format!("{}.jpg", sanitize_filename(stem)));
    std::fs::write(&p, img).ok()?;
    Some(p.to_string_lossy().to_string())
}

/// QMC2 内存解密：解析 ekey -> 识别 musicex footer 得到音频长度 -> 解密
pub fn decrypt_bytes(data: &[u8], ekey: &str) -> Result<Vec<u8>, String> {
    let key = qmc2::parse_ekey(ekey).map_err(|e| format!("ekey 解析失败: {e}"))?;
    let audio_size = match crate::footer::parse(data) { Some(f) => (f.audio_size as usize).min(data.len()), None => data.len() };
    let mut buf = data[..audio_size].to_vec();
    let cipher = qmc2::make_cipher(key);
    cipher.decrypt(&mut buf, 0);
    Ok(buf)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rodio::Source;
    /// 上游 qmc2.rs 单元测试里的真实 ekey（用于离线验证 QMC2 管线与 mock 数据准备）
    const TEST_EKEY: &str = "OXg1N0FkZm5fdiKQh+mIlC2BmhrTrP6Ep8RqKZKM9aB/vDDB4ydYiDcWGlwSfWNpMWMNf/m/Jjz/5+C6aIQnmMT4xImU6R5OKq1SgvzfQ8HDPFI1RdMDyuedy+3lEE5wiz3Wgzxn9ttIhlnVccpX80IDUZ/cRx9qk46xnVZ5VelIAlGou0g8RuIIfbrzbn7pDtFHw63x3/F3SIf/HzJ9lj2hqcsNWIHo+1Ku+YxuhB1tnv7Yj1QQpOU9UOgtT1P9CUDHNIASdXMiBO12t9ZrtlJbow5Qbhc8DiXhiXbXlwfsUnD1auDt19OWvT5WDC1nSI/C9iYfPt5OCuE+PvVkSBrAZ0EXX/UUg2Jn4ZAvVUppuMiOXBCxIObQvXXnsVUIfwQMnPltlILwThbHNfXmKLM4bDKI7xIncttO9WvEf7MAUMPFHKpHVOuNo8I8haxIKXgabaGzz9FArI5uCCQpTy+EO4mrSlGnEKppUOwI5+jYTdFH/qHJf7Qnqd38Xt3G9Vu12MUKnNeTdRubVWdfer/z+aGgdtUcnBNdrfCqzKCwt6DqQ+NjZn6OFQ3cPw95P5Kkf8nvK5iqej2hwSbFW6zZ6E0cLPLO741S2QwQGpZt+ZL6aCRsYp8VKLp0yEyVmjIxwog92V039/nXPANyUAoGjELzMBg4xK3AXuWDa2UewlJLnAs4ARC21R6KeMu7";
    #[test]
    fn mock_prep_and_decrypt_roundtrip() {
        let plain = std::fs::read("/tmp/youzi_mock/cdn/plain.flac").unwrap();
        let key = qmc2::parse_ekey(TEST_EKEY).unwrap();
        assert!(key.len() > 300, "真实 ekey 应解出 RC4 长密钥");
        let cipher = qmc2::make_cipher(key);
        let mut enc = plain.clone();
        cipher.decrypt(&mut enc, 0);
        assert_ne!(enc, plain, "加密后内容应变化");
        std::fs::write("/tmp/youzi_mock/cdn/F0M0mmid001.mflac", &enc).unwrap();
        let dec = decrypt_bytes(&enc, TEST_EKEY).unwrap();
        assert_eq!(dec, plain, "QMC2 解密往返应还原原始 FLAC");
        let dec_path = "/tmp/youzi_mock/cdn/dec_roundtrip.flac";
        std::fs::write(dec_path, &dec).unwrap();
        let d = rodio::Decoder::new(std::io::BufReader::new(std::fs::File::open(dec_path).unwrap())).unwrap();
        assert!(d.total_duration().unwrap().as_secs_f64() > 7.0, "rodio 应能解码解密后的 FLAC");
    }
    #[test]
    fn decode_other_formats() {
        for f in ["/tmp/youzi_mock/cdn/plain.ogg", "/tmp/youzi_mock/cdn/ne_song.mp3"] {
            let d = rodio::Decoder::new(std::io::BufReader::new(std::fs::File::open(f).unwrap())).unwrap();
            eprintln!("{f} duration = {:?}", d.total_duration());
        }
    }
}
