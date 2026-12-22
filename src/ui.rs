//! GTK3 原生界面：主窗口外壳、侧栏、搜索页、下载队列、底部播放条、全屏播放页、歌词、队列弹层、定时刷新
use crate::app::{self, cover_button, load_image_into, load_json, save_json, track_from_local, App, BgEvent, PlayTrack};
use crate::db;
use crate::library;
use crate::model::*;
use crate::net;
use crate::theme::{self, ThemeKey};
use gtk::prelude::*;
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;
use std::time::{Duration, Instant};

thread_local! {
    static APP: RefCell<Option<Rc<RefCell<App>>>> = const { RefCell::new(None) };
    static BG_TX: RefCell<Option<glib::Sender<BgEvent>>> = const { RefCell::new(None) };
}
pub fn app_ref() -> Rc<RefCell<App>> { APP.with(|c| c.borrow().clone().expect("App 尚未初始化")) }
pub fn with_app(f: impl FnOnce(&mut App)) {
    APP.with(|c| {
        let rc = c.borrow().clone();
        if let Some(rc) = rc { if let Ok(mut a) = rc.try_borrow_mut() { f(&mut a); } }
    });
}
pub fn bg_sender() -> glib::Sender<BgEvent> { BG_TX.with(|c| c.borrow().clone().expect("后台通道尚未初始化")) }

fn icon_label(text: &str, size: i32) -> gtk::Image { let _ = size; gtk::Image::from_pixbuf(None); let _ = text; gtk::Image::new() }
fn pixbuf_from_bytes(bytes: &[u8], size: i32) -> Option<gdk_pixbuf::Pixbuf> {
    let loader = gdk_pixbuf::PixbufLoader::new();
    loader.write(bytes).ok()?; loader.close().ok()?;
    let pb = loader.pixbuf()?;
    if size > 0 { pb.scale_simple(size, size, gdk_pixbuf::InterpType::Bilinear) } else { Some(pb) }
}
fn label(text: &str, classes: &[&str]) -> gtk::Label {
    let l = gtk::Label::new(Some(text)); for c in classes { l.style_context().add_class(c); } l
}

// ═══════════════════════ 歌曲行（搜索结果） ═══════════════════════
pub fn build_song_row(song: &Song, app: &App) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    row.style_context().add_class("row-card");
    let rc = app_ref();
    let (status, cls, done, busy, qcode) = {
        let a = app;
        let (st, c) = a.task_state_for(song);
        let done = a.tasks.iter().any(|t| t.id == format!("{}:{}", song.source, song.mid) && t.status == TaskStatus::Done);
        let busy = a.tasks.iter().any(|t| t.id == format!("{}:{}", song.source, song.mid) && matches!(t.status, TaskStatus::Queued | TaskStatus::Downloading));
        (st, c, done, busy, if song.source == "netease" { a.search_quality_ne } else if song.source == "kuwo" { 0 } else { a.search_quality_qq })
    };
    let cover = cover_button(Some(&song.cover()), 52, &song.name);
    cover.set_tooltip_text(Some(if done { "播放" } else if busy { "下载中，完成后自动播放" } else { "播放（未下载会自动下载）" }));
    { let rc = rc.clone(); let sg = song.clone(); cover.connect_clicked(move |_| { click_song_cover(&rc, &sg); }); }
    row.pack_start(&cover, false, false, 0);
    let info = gtk::Box::new(gtk::Orientation::Vertical, 2); info.set_valign(gtk::Align::Center);
    let title_row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    let src_tag = gtk::Label::new(Some(if song.source == "netease" { "网易" } else if song.source == "kuwo" { "酷我" } else { "QQ" })); src_tag.style_context().add_class("source-tag");
    let name = gtk::Label::new(Some(&if song.subtitle.is_empty() { song.name.clone() } else { format!("{}（{}）", song.name, song.subtitle) }));
    name.set_halign(gtk::Align::Start); name.set_ellipsize(gtk::pango::EllipsizeMode::End); name.set_max_width_chars(38);
    title_row.pack_start(&src_tag, false, false, 0); title_row.pack_start(&name, false, false, 0);
    info.pack_start(&title_row, false, false, 0);
    let mut artist_line = song.singer_slash(); if !song.album.name.is_empty() { artist_line.push_str(&format!(" · {}", song.album.name)); }
    let sub = gtk::Label::new(Some(&artist_line)); sub.set_halign(gtk::Align::Start); sub.set_ellipsize(gtk::pango::EllipsizeMode::End); sub.set_max_width_chars(44); sub.style_context().add_class("small"); sub.style_context().add_class("dim");
    info.pack_start(&sub, false, false, 0);
    row.pack_start(&info, true, true, 0);
    // 音质 badge
    let qbadge = if song.source == "netease" {
        match qcode { 4 => "臻音".to_string(), 3 => "HiRes".to_string(), 2 => "FLAC".to_string(), 1 => "320K".to_string(), _ => "128K".to_string() }
    } else if song.source == "kuwo" { "酷我 MP3".to_string() } else { match qcode { 0 => "SQ · FLAC".to_string(), 1 => "HQ · 320K".to_string(), _ => "标准 · 192K".to_string() } };
    let qb = gtk::Label::new(Some(&qbadge)); qb.style_context().add_class("q-tag"); row.pack_start(&qb, false, false, 0);
    let dur = gtk::Label::new(Some(&fmt_duration(song.interval))); dur.style_context().add_class("tiny"); dur.style_context().add_class("dim"); row.pack_start(&dur, false, false, 0);
    let mut size_txt = fmt_size(song.quality_size(qcode).max(0) as u64); if song.source == "netease" { size_txt = format!("~{size_txt}"); }
    let sz = gtk::Label::new(Some(&size_txt)); sz.set_width_chars(8); sz.style_context().add_class("tiny"); sz.style_context().add_class("dim"); row.pack_start(&sz, false, false, 0);
    if !status.is_empty() {
        let st = gtk::Label::new(Some(&status)); st.set_width_chars(10); st.style_context().add_class(match cls.as_str() { "ok" => "status-ok", "err" => "status-err", _ => "status-warn" }); row.pack_start(&st, false, false, 0);
    }
    let dl = gtk::Button::with_label(if done { "✓" } else if busy { "…" } else { "⬇" });
    dl.style_context().add_class("icon-btn"); dl.set_tooltip_text(Some(if done { "已下载" } else { "下载" })); dl.set_sensitive(!busy && !done);
    { let rc = rc.clone(); let sg = song.clone(); dl.connect_clicked(move |_| { let mut a = rc.borrow_mut(); a.enqueue_download(sg.clone(), false); a.toast(&format!("已加入下载队列：{}", sg.name)); }); }
    row.pack_start(&dl, false, false, 0);
    row
}

fn click_song_cover(rc: &Rc<RefCell<App>>, song: &Song) {
    let id = format!("{}:{}", song.source, song.mid);
    let mut a = rc.borrow_mut();
    if let Some(t) = a.tasks.iter().find(|t| t.id == id).cloned() {
        match t.status {
            TaskStatus::Done => {
                let pt = app::track_from_unlock(&song, &t.output_path, &t.cover_path, &t.lyric_path, "");
                start_play(&mut a, pt, Some(song.clone()), true);
                return;
            }
            TaskStatus::Queued | TaskStatus::Downloading => { a.toast("下载中，完成后将自动播放并打开播放页"); save_json("autoplay_requests.json", &id); return; }
            TaskStatus::Error => {}
        }
    }
    a.enqueue_download(song.clone(), true);
}

// ═══════════════════════ 本地音乐行 ═══════════════════════
pub fn build_local_row(t: &LocalTrack, all_in_view: &[LocalTrack]) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    row.style_context().add_class("row-card");
    let (artist, title) = library::track_title_artist(&t.path, &t.name, "");
    // 排序
    let handle = label("⠿", &["dim"]); handle.set_tooltip_text(Some("上下移动调整顺序（持久化保存）")); row.pack_start(&handle, false, false, 0);
    let up = gtk::Button::with_label("↑"); up.style_context().add_class("icon-btn"); up.set_tooltip_text(Some("上移")); row.pack_start(&up, false, false, 0);
    let down = gtk::Button::with_label("↓"); down.style_context().add_class("icon-btn"); down.set_tooltip_text(Some("下移")); row.pack_start(&down, false, false, 0);
    { let rc = app_ref(); let p = t.path.clone(); up.connect_clicked(move |_| { let mut a = rc.borrow_mut(); if let Some(i) = a.lib_tracks.iter().position(|x| x.path == p) { if i > 0 { a.move_local_track(i, i - 1); } } }); }
    { let rc = app_ref(); let p = t.path.clone(); down.connect_clicked(move |_| { let mut a = rc.borrow_mut(); if let Some(i) = a.lib_tracks.iter().position(|x| x.path == p) { if i + 1 < a.lib_tracks.len() { a.move_local_track(i + 1, i); } } }); }
    // 播放按钮 + 封面
    let play = gtk::Button::with_label("▶"); play.style_context().add_class("icon-btn");
    let queue_list: Vec<PlayTrack> = all_in_view.iter().map(track_from_local).collect();
    let cur_path = t.path.clone();
    { let rc = app_ref(); let list = queue_list.clone();
        play.connect_clicked(move |_| {
            let i = list.iter().position(|x| x.path == cur_path).unwrap_or(0);
            let mut a = rc.borrow_mut();
            a.play_queue = list.clone(); a.play_index = Some(i);
            play_queue_index(&mut a, i, true);
        });
    }
    row.pack_start(&play, false, false, 0);
    let cover = cover_button(t.cover.as_deref(), 44, &title);
    { let rc = app_ref(); let list = queue_list.clone(); let p = t.path.clone();
        cover.connect_clicked(move |_| { let i = list.iter().position(|x| x.path == p).unwrap_or(0); let mut a = rc.borrow_mut(); a.play_queue = list.clone(); a.play_index = Some(i); play_queue_index(&mut a, i, true); }); }
    row.pack_start(&cover, false, false, 0);
    let tv = gtk::Box::new(gtk::Orientation::Vertical, 2); tv.set_valign(gtk::Align::Center);
    let tl = gtk::Label::new(Some(&t.name)); tl.set_halign(gtk::Align::Start); tl.set_ellipsize(gtk::pango::EllipsizeMode::End); tl.set_max_width_chars(34);
    let mut sub_txt = if artist.is_empty() { "未知歌手".to_string() } else { artist.clone() };
    if !t.source.is_empty() { sub_txt.push_str(&format!(" · 来源 {}", if t.source == "netease" { "网易云" } else if t.source == "kuwo" { "酷我音乐" } else { "QQ 音乐" })); }
    let sub = gtk::Label::new(Some(&sub_txt)); sub.set_halign(gtk::Align::Start); sub.style_context().add_class("small"); sub.style_context().add_class("dim");
    tv.pack_start(&tl, false, false, 0); tv.pack_start(&sub, false, false, 0);
    row.pack_start(&tv, true, true, 0);
    if t.lyric.is_some() { let b = label("歌词", &["q-tag"]); row.pack_start(&b, false, false, 0); }
    if t.cover.is_some() { let b = label("封面", &["q-tag"]); row.pack_start(&b, false, false, 0); }
    let fmt_l = label(&t.ext.to_uppercase(), &["legend"]); row.pack_start(&fmt_l, false, false, 0);
    let sz = label(&fmt_size(t.size), &["tiny", "dim"]); sz.set_width_chars(8); row.pack_start(&sz, false, false, 0);
    // 下一首播放
    let next_btn = gtk::Button::with_label("⏭"); next_btn.style_context().add_class("icon-btn"); next_btn.set_tooltip_text(Some("下一首播放"));
    { let rc = app_ref(); let pt = track_from_local(t);
        next_btn.connect_clicked(move |_| {
            let mut a = rc.borrow_mut();
            if let Some(i) = a.play_index { let at = (i + 1).min(a.play_queue.len()); a.play_queue.insert(at, pt.clone()); a.toast(&format!("下一首播放：{}", pt.title)); } else { a.play_queue.push(pt.clone()); a.play_index = Some(0); a.toast(&format!("已加入播放队列：{}", pt.title)); }
        }); }
    row.pack_start(&next_btn, false, false, 0);
    // 添加到歌单
    let add_btn = gtk::Button::with_label("＋"); add_btn.style_context().add_class("icon-btn"); add_btn.set_tooltip_text(Some("添加到歌单"));
    { let rc = app_ref(); let tr = t.clone(); add_btn.connect_clicked(move |_| { show_add_to_playlist_dialog(&rc, &tr); }); }
    row.pack_start(&add_btn, false, false, 0);
    // 删除
    let del = gtk::Button::with_label("🗑"); del.style_context().add_class("icon-btn"); del.set_tooltip_text(Some("删除本地歌曲（音频 + 封面 + 歌词）"));
    { let rc = app_ref(); let path = t.path.clone(); let nm = title.clone();
        del.connect_clicked(move |w| {
            let rc2 = rc.clone(); let p2 = path.clone();
            let msg = format!("确定删除「{nm}」吗？\n将同时删除：音频文件、同名封面图、同名歌词文件，删除后不可恢复。");
            crate::dialogs::confirm(&rc, w, "删除本地歌曲", &msg, "删除", move || { rc2.borrow_mut().delete_local(&p2); });
        }); }
    row.pack_start(&del, false, false, 0);
    row
}

fn show_add_to_playlist_dialog(rc: &Rc<RefCell<App>>, track: &LocalTrack) {
    let parent = rc.borrow().window.clone();
    let pls = db::list_playlists();
    let dlg = gtk::Dialog::with_buttons(Some("添加到歌单"), Some(&parent), gtk::DialogFlags::MODAL | gtk::DialogFlags::DESTROY_WITH_PARENT, &[("关闭", gtk::ResponseType::Close)]);
    dlg.set_default_size(420, -1);
    let area = dlg.content_area(); let vb = gtk::Box::new(gtk::Orientation::Vertical, 8); vb.set_border_width(16);
    let l = gtk::Label::new(Some(&format!("选择要加入的歌单（{}）", track.name))); l.set_halign(gtk::Align::Start); l.style_context().add_class("small"); l.style_context().add_class("dim"); vb.pack_start(&l, false, false, 0);
    if pls.is_empty() { let e = label("还没有歌单，请先到「我的歌单」新建", &["dim"]); vb.pack_start(&e, false, false, 12); }
    for p in pls {
        let b = gtk::Button::with_label(&format!("🎶  {}（{} 首）", p.name, p.track_count)); b.style_context().add_class("ghost");
        let rc2 = rc.clone(); let tr = track.clone(); let dlg2 = dlg.clone();
        b.connect_clicked(move |_| {
            match db::add_local_to_playlist(p.id, &tr) { Ok(_) => { rc2.borrow().toast(&format!("已添加到歌单「{}」", p.name)); dlg2.response(gtk::ResponseType::Close); }, Err(e) => rc2.borrow().toast(&e) }
        });
        vb.pack_start(&b, false, false, 0);
    }
    area.pack_start(&vb, true, true, 0);
    dlg.connect_response(|d, _| { d.close(); });
    dlg.show_all();
}

// ═══════════════════════ 播放核心 ═══════════════════════
pub fn start_play(a: &mut App, pt: PlayTrack, song: Option<Song>, open_player: bool) {
    if pt.path.is_empty() || !Path::new(&pt.path).is_file() {
        // 尝试找本地同路径；不存在则报错
        if !Path::new(&pt.path).is_file() { a.toast(&format!("无法播放：文件不存在 {}", pt.path)); return; }
    }
    let _ = song;
    let idx = a.play_queue.iter().position(|x| x.path == pt.path);
    if let Some(i) = idx { a.play_index = Some(i); } else { a.play_queue.push(pt.clone()); a.play_index = Some(a.play_queue.len() - 1); }
    let i = a.play_index.unwrap_or(0);
    play_queue_index(a, i, open_player);
}

pub fn play_queue_index(a: &mut App, i: usize, open_player: bool) {
    let Some(pt) = a.play_queue.get(i).cloned() else { return; };
    if pt.path.is_empty() || !Path::new(&pt.path).is_file() {
        // 跳过不存在的文件
        a.play_queue.remove(i);
        a.toast(&format!("文件不存在，已从队列移除：{}", pt.title));
        if a.play_queue.is_empty() { a.play_index = None; a.audio.stop(); a.ui_playing = false; a.refresh_playing_styles(); a.audio_error_ui(""); return; }
        let next = i.min(a.play_queue.len() - 1);
        a.play_index = Some(next);
        // 避免递归借用一个已移除项
        glib::idle_add_local_once(move || { with_app(|a| play_queue_index(a, next, open_player)); });
        return;
    }
    a.play_index = Some(i);
    let start = a.resume.get(&pt.path).copied().unwrap_or(0.0);
    a.audio.play(&pt.path, start);
    a.ui_playing = true;
    a.pb_title.set_text(&pt.title);
    a.pb_artist.set_text(if pt.artist.is_empty() { "未知歌手" } else { &pt.artist });
    load_image_into(&a.pb_cover, &a.pb_cover_fb, pt.cover.as_deref(), 46, &pt.title);
    a.pb_queue_btn.set_label(&format!("☰ {}", a.play_queue.len()));
    a.push_recent(&pt);
    load_lyrics_into(a, &pt);
    a.refresh_playing_styles();
    if open_player { open_player_overlay(a); }
    a.audio_error_ui("");
}

impl App {
    pub fn audio_error_ui(&self, _msg: &str) { let _ = _msg; }
}

fn open_player_overlay(a: &mut App) {
    let Some(pt) = a.current_track().cloned() else { return; };
    a.pv_title.set_text(&pt.title);
    a.pv_artist.set_text(if pt.artist.is_empty() { "未知歌手" } else { &pt.artist });
    a.pv_album.set_text(if pt.album.is_empty() { "未知专辑" } else { &pt.album });
    load_image_into(&a.pv_cover, &a.pv_cover_fb, pt.cover.as_deref(), 330, &pt.title);
    let fmt_txt = if pt.fmt.is_empty() { "本地音频".to_string() } else { format!("{} · {}", pt.fmt.to_uppercase(), if pt.source == "netease" { "网易云" } else if pt.source == "qq" { "QQ 音乐" } else if pt.source == "kuwo" { "酷我音乐" } else { "本地" }) };
    a.pv_chip_fmt.set_text(&fmt_txt);
    a.pv_chip_status.set_text(if a.ui_playing { "▶ 正在播放" } else { "⏸ 已暂停" });
    a.pv_chip_lyric.set_visible(pt.lyric.is_some());
    a.pv_box.show_all();
    a.pv_box.show();
}

// ─────────── LRC 歌词 ───────────
fn parse_lrc(text: &str) -> Vec<(f64, String)> {
    let mut out: Vec<(f64, String)> = Vec::new();
    for raw in text.lines() {
        let mut times: Vec<f64> = Vec::new();
        let mut rest = raw.trim_start();
        while rest.starts_with('[') {
            let Some(end) = rest.find(']') else { break; };
            let tag = &rest[1..end];
            if let Some(t) = parse_lrc_time(tag) { times.push(t); rest = &rest[end + 1..]; } else { break; }
        }
        let lyric = rest.trim();
        if times.is_empty() { continue; }
        for t in times {
            if !lyric.is_empty() { out.push((t, lyric.to_string())); }
        }
    }
    out.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    out.dedup_by(|a, b| (a.0 - b.0).abs() < 0.01 && a.1 == b.1);
    out
}
fn parse_lrc_time(tag: &str) -> Option<f64> {
    let clean = tag.trim(); if let Ok(v) = clean.parse::<f64>() { if v >= 0.0 && v < 60.0 { return Some(v); } }
    let (m, s) = clean.split_once(':')?;
    let mm: f64 = m.trim().parse().ok()?;
    let ss: f64 = s.trim().parse().ok()?;
    Some(mm * 60.0 + ss)
}
fn fmt_time_secs(sec: f64) -> String { let s = sec.max(0.0).round() as i64; format!("{}:{:02}", s / 60, s % 60) }

fn load_lyrics_into(a: &mut App, pt: &PlayTrack) {
    for c in a.pv_lyric_box.children() { a.pv_lyric_box.remove(&c); }
    a.pv_lyrics.clear(); a.pv_lyric_idx = -1;
    let mut text = String::new();
    if let Some(lp) = &pt.lyric { if Path::new(lp).is_file() { text = std::fs::read_to_string(lp).unwrap_or_default(); } }
    if text.trim().is_empty() && Path::new(&pt.path).is_file() { if let Some(lp) = library::find_lyric(Path::new(&pt.path)) { text = std::fs::read_to_string(lp).unwrap_or_default(); } }
    let lines = parse_lrc(&text);
    if lines.is_empty() {
        let l = label("暂无歌词", &["lyric-idle"]); l.set_halign(if a.pv_font == 1 { gtk::Align::Center } else { gtk::Align::Start }); a.pv_lyric_box.pack_start(&l, false, false, 10);
        a.pv_lyric_box.show_all(); return;
    }
    // 顶部留白
    let top = gtk::Label::new(Some(" ")); a.pv_lyric_box.pack_start(&top, false, false, 30);
    for (t, txt) in lines {
        let l = gtk::Label::new(Some(&txt));
        l.set_line_wrap(true); l.set_max_width_chars(34); l.set_xalign(if a.pv_font == 1 { 0.5 } else { 0.0 });
        l.set_halign(if a.pv_font == 1 { gtk::Align::Center } else { gtk::Align::Fill });
        l.style_context().add_class("lyric-line");
        let rc = app_ref(); let time = t; let lbl = l.clone();
        let ec = gtk::EventBox::new(); ec.add(&l);
        ec.connect_button_press_event(move |_, _| {
            rc.borrow().audio.seek(time);
            lbl.style_context().add_class("lyric-active");
            glib::Propagation::Proceed
        });
        a.pv_lyric_box.pack_start(&ec, false, false, 0);
        a.pv_lyrics.push((t, txt_unused(), l));
    }
    a.pv_lyric_box.show_all();
}
fn txt_unused() -> String { String::new() }

fn update_lyric_highlight(a: &mut App, pos: f64) {
    if a.pv_lyrics.is_empty() { return; }
    let mut idx: i64 = -1;
    for (i, (t, _, _)) in a.pv_lyrics.iter().enumerate() { if pos + 0.15 >= *t { idx = i as i64; } else { break; } }
    if idx == a.pv_lyric_idx { return; }
    if a.pv_lyric_idx >= 0 { if let Some((_, _, l)) = a.pv_lyrics.get(a.pv_lyric_idx as usize) { l.style_context().remove_class("lyric-active"); } }
    a.pv_lyric_idx = idx;
    if idx >= 0 {
        if let Some((_, _, l)) = a.pv_lyrics.get(idx as usize) {
            l.style_context().add_class("lyric-active");
            let y = l.allocation().y() as f64 + (idx as f64) * 14.0;
            let adj = a.pv_lyric_scroll.vadjustment();
            let target = (y - 160.0).clamp(adj.lower(), adj.upper() - adj.page_size());
            adj.set_value(target);
        }
    }
}

// ═══════════════════════ 定时刷新与后台事件 ═══════════════════════
fn tick(a: &mut App) {
    let snap = a.audio.snapshot();
    let cur = a.current_track().cloned();
    let mut dur = snap.duration;
    if dur <= 0.0 { dur = a.play_dur; } else { a.play_dur = dur; }
    if cur.is_some() {
        if !a.progress_dragging {
            let frac = if dur > 0.0 { (snap.position / dur).clamp(0.0, 1.0) } else { 0.0 };
            a.pb_progress.set_value(frac);
            a.pv_progress.set_value(frac);
            let txt = format!("{} / {}", fmt_time_secs(snap.position), fmt_time_secs(dur));
            a.pb_time.set_text(&txt); a.pv_time.set_text(&txt);
        }
        if !snap.error.is_empty() && a.ui_playing && snap.position == 0.0 && !snap.playing && !snap.simulated {
            // 播放出错（例如解码失败）
            if let Some(c) = &cur { a.play_dur = 0.0; a.resume.remove(&c.path); }
        }
        if a.pv_box.is_visible() { update_lyric_highlight(a, snap.position); }
    }
    let changed = a.ui_playing != snap.playing && snap.duration > 0.0;
    a.ui_playing = snap.playing;
    if changed { a.refresh_playing_styles(); if a.pv_box.is_visible() { a.pv_chip_status.set_text(if snap.playing { "▶ 正在播放" } else { "⏸ 已暂停" }); } }
    if snap.ended && cur.is_some() {
        if let Some(c) = &cur { a.resume.insert(c.path.clone(), 0.0); if let Some(t) = a.pv_lyric_idx_is_at_end() { let _ = t; } }
        a.next_track(true);
    } else if snap.playing {
        if let Some(c) = &cur {
            let pos = snap.position;
            a.resume.insert(c.path.clone(), pos);
            // 每 3 秒落盘一次
            let now = Instant::now();
            if now.duration_since(a.last_resume_flush) > Duration::from_secs(3) { a.last_resume_flush = now; save_json("resume.json", &a.resume); }
        }
    }
    a.expire_logins_if_needed();
}
impl App {
    fn pv_lyric_idx_is_at_end(&self) -> Option<()> { None }
}

// ═══════════════════════ 主界面构建 ═══════════════════════
pub fn build_ui(application: &gtk::Application) {
    // 后台事件通道
    let (tx, rx) = glib::MainContext::channel::<BgEvent>(glib::Priority::default());
    BG_TX.with(|c| *c.borrow_mut() = Some(tx));
    rx.attach(None, move |ev| { with_app(|a| a.handle_bg(ev)); glib::ControlFlow::Continue });

    let window = gtk::ApplicationWindow::new(application);
    window.set_title("柚见音乐 · youjmusic");
    window.set_default_size(1180, 780);
    window.set_size_request(900, 620);
    if let Some(pb) = pixbuf_from_bytes(include_bytes!("../assets/app-icon.png"), 128) { window.set_icon(Some(&pb)); }

    let css_provider = gtk::CssProvider::new();
    let bg_provider = gtk::CssProvider::new();
    if let Some(screen) = gtk::gdk::Screen::default() {
        gtk::StyleContext::add_provider_for_screen(&screen, &css_provider, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
        gtk::StyleContext::add_provider_for_screen(&screen, &bg_provider, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION + 1);
    }

    let overlay = gtk::Overlay::new();
    let root_box = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    root_box.style_context().add_class("root");
    window.add(&overlay);
    overlay.add(&root_box);

    // ─────────── 侧栏 ───────────
    let sidebar = gtk::Box::new(gtk::Orientation::Vertical, 8);
    sidebar.style_context().add_class("sidebar");
    sidebar.set_size_request(216, -1);
    sidebar.set_border_width(12);
    let brand = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    let logo_pb = pixbuf_from_bytes(include_bytes!("../assets/logo.png"), 38);
    let logo_widget: gtk::Widget = if let Some(pb) = logo_pb { let im = gtk::Image::from_pixbuf(Some(&pb)); im.set_size_request(38, 38); im.upcast() } else { let l = gtk::Label::new(Some("🍊")); l.style_context().add_class("logo-dot"); l.upcast() };
    let brand_txt = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let bt = label("柚见音乐", &["brand-title"]); bt.set_halign(gtk::Align::Start);
    let bs = label("youjmusic", &["tiny", "dim"]); bs.set_halign(gtk::Align::Start);
    brand_txt.pack_start(&bt, false, false, 0); brand_txt.pack_start(&bs, false, false, 0);
    brand.pack_start(&logo_widget, false, false, 0); brand.pack_start(&brand_txt, true, true, 0);
    sidebar.pack_start(&brand, false, false, 2);

    let gh_btn = gtk::Button::with_label("GitHub 开源主页"); gh_btn.style_context().add_class("ghost"); gh_btn.set_tooltip_text(Some("打开上游仓库 github.com/happy1256/youjmusic"));
    gh_btn.connect_clicked(move |_| { let _ = std::process::Command::new("xdg-open").arg("https://github.com/happy1256/youjmusic").spawn(); });
    sidebar.pack_start(&gh_btn, false, false, 0);
    let theme_btn = gtk::Button::with_label("🎨 主题 · 切换"); theme_btn.style_context().add_class("ghost");
    theme_btn.connect_clicked(move |_| { with_app(|a| { let next = (a.theme_idx + 1) % theme::THEMES.len(); a.apply_theme(next); a.rebuild_settings_if_needed(); let p = theme::palette(theme::THEMES[next].key); a.toast(&format!("{}主题 · {}", p.name, p.desc)); }); });
    sidebar.pack_start(&theme_btn, false, false, 0);

    let nav_holder = gtk::Box::new(gtk::Orientation::Vertical, 4);
    let mut nav_buttons: Vec<(String, gtk::Button, gtk::Label)> = Vec::new();
    for (key, text) in app::VIEWS {
        let b = gtk::Button::new(); b.style_context().add_class("nav-btn");
        let hb = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        let l = gtk::Label::new(Some(text)); l.set_halign(gtk::Align::Start); l.set_hexpand(true);
        let badge = gtk::Label::new(Some("0")); badge.style_context().add_class("nav-badge"); badge.hide();
        hb.pack_start(&l, true, true, 0); hb.pack_start(&badge, false, false, 0);
        b.add(&hb);
        let k = key.to_string();
        b.connect_clicked(move |_| { app_ref().borrow_mut().switch_page(&k); });
        nav_holder.pack_start(&b, false, false, 0);
        nav_buttons.push((key.to_string(), b, badge));
    }
    sidebar.pack_start(&nav_holder, false, false, 4);
    let spacer = gtk::Box::new(gtk::Orientation::Vertical, 0); sidebar.pack_start(&spacer, true, true, 0);

    // 登录卡片
    let mk_login = |title_initial: &str, sub_initial: &str| -> (gtk::Button, gtk::Label, gtk::Label, gtk::Label, gtk::Button) {
        let btn = gtk::Button::new(); btn.style_context().add_class("login-card");
        let hb = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let dot = label("○", &["dot-off"]);
        let vb = gtk::Box::new(gtk::Orientation::Vertical, 1);
        let t = label(title_initial, &["small"]); t.set_halign(gtk::Align::Start);
        let s = label(sub_initial, &["tiny", "dim"]); s.set_halign(gtk::Align::Start); s.set_ellipsize(gtk::pango::EllipsizeMode::End); s.set_max_width_chars(20);
        vb.pack_start(&t, false, false, 0); vb.pack_start(&s, false, false, 0);
        hb.pack_start(&dot, false, false, 0); hb.pack_start(&vb, true, true, 0);
        btn.add(&hb);
        let gear = gtk::Button::with_label("⚙"); gear.style_context().add_class("icon-btn"); gear.set_tooltip_text(Some("配置登录凭据…"));
        (btn, dot, t, s, gear)
    };
    let (qq_btn, qq_dot, qq_title, qq_sub, qq_gear) = mk_login("QQ 音乐 · 未登录", "点击手动配置");
    let (ne_btn, ne_dot, ne_title, ne_sub, ne_gear) = mk_login("网易云 · 未登录", "点击手动配置");
    qq_gear.connect_clicked(move |_| { let rc = app_ref(); crate::dialogs::show_login_dialog(&rc, "qq"); });
    ne_gear.connect_clicked(move |_| { let rc = app_ref(); crate::dialogs::show_login_dialog(&rc, "ne"); });
    // 登录卡片按钮在 App 构建后连接
    let _ = (&qq_btn, &ne_btn);
    let qq_wrap = gtk::Box::new(gtk::Orientation::Horizontal, 4);
    // mk_login 已返回内部 btn/gear；这里需要把两个控件放进一个容器 —— 直接构造外层包装
    let qq_holder = gtk::Box::new(gtk::Orientation::Horizontal, 2); qq_holder.pack_start(&qq_btn, true, true, 0); qq_holder.pack_start(&qq_gear, false, false, 0);
    let ne_holder = gtk::Box::new(gtk::Orientation::Horizontal, 2); ne_holder.pack_start(&ne_btn, true, true, 0); ne_holder.pack_start(&ne_gear, false, false, 0);
    let _ = qq_wrap;
    sidebar.pack_start(&qq_holder, false, false, 0); sidebar.pack_start(&ne_holder, false, false, 0);
    root_box.pack_start(&sidebar, false, false, 0);

    // ─────────── 主区 ───────────
    let main_box = gtk::Box::new(gtk::Orientation::Vertical, 0);
    root_box.pack_start(&main_box, true, true, 0);
    let root_stack = gtk::Stack::new();
    root_stack.set_vexpand(true); root_stack.set_hexpand(true);
    main_box.pack_start(&root_stack, true, true, 0);

    // ── 搜索页 ──
    let search_page = gtk::Box::new(gtk::Orientation::Vertical, 10); search_page.set_border_width(24);
    let hero = label("柚见音乐", &["hero-title"]); hero.set_halign(gtk::Align::Start); search_page.pack_start(&hero, false, false, 0);
    let hero_sub = label("QQ 音乐 / 网易云音乐 / 酷我音乐三源搜索 · 免费下载 · 自动解密 QMC2 · 10 段均衡器 · 本地播放", &["small", "dim"]); hero_sub.set_halign(gtk::Align::Start); search_page.pack_start(&hero_sub, false, false, 0);
    let src_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let search_source_qq = gtk::Button::with_label("QQ 音乐"); search_source_qq.style_context().add_class("chip");
    let search_source_ne = gtk::Button::with_label("网易云音乐"); search_source_ne.style_context().add_class("chip");
    let search_source_kuwo = gtk::Button::with_label("酷我音乐"); search_source_kuwo.style_context().add_class("chip");
    src_row.pack_start(&search_source_qq, false, false, 0); src_row.pack_start(&search_source_ne, false, false, 0); src_row.pack_start(&search_source_kuwo, false, false, 0);
    let search_chips_box = gtk::Box::new(gtk::Orientation::Horizontal, 6); src_row.pack_start(&search_chips_box, false, false, 8);
    let search_quality_box = gtk::Box::new(gtk::Orientation::Horizontal, 4); src_row.pack_start(&search_quality_box, false, false, 0);
    search_page.pack_start(&src_row, false, false, 0);
    let sbar = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let search_entry = gtk::Entry::new(); search_entry.style_context().add_class("search-entry"); search_entry.set_placeholder_text(Some("在 QQ 音乐搜索歌曲、歌手、专辑…")); search_entry.set_hexpand(true);
    let search_btn = gtk::Button::with_label("搜索"); search_btn.style_context().add_class("primary"); search_btn.set_size_request(96, -1);
    sbar.pack_start(&search_entry, true, true, 0); sbar.pack_start(&search_btn, false, false, 0);
    search_page.pack_start(&sbar, false, false, 0);
    let search_history_box = gtk::Box::new(gtk::Orientation::Horizontal, 6); search_page.pack_start(&search_history_box, false, false, 0);
    let search_gate = gtk::Box::new(gtk::Orientation::Vertical, 0); search_page.pack_start(&search_gate, false, false, 0);
    let search_meta = label("", &["small", "dim"]); search_meta.set_halign(gtk::Align::Start); search_page.pack_start(&search_meta, false, false, 0);
    let search_scroll = gtk::ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
    search_scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic); search_scroll.set_vexpand(true); search_scroll.set_hexpand(true);
    let search_results_box = gtk::Box::new(gtk::Orientation::Vertical, 4);
    search_scroll.add(&search_results_box);
    search_page.pack_start(&search_scroll, true, true, 0);
    let search_more_btn = gtk::Button::with_label("加载更多"); search_more_btn.style_context().add_class("ghost"); search_more_btn.set_halign(gtk::Align::Center);
    search_page.pack_start(&search_more_btn, false, false, 4);
    root_stack.add_named(&search_page, "search");

    // ── 下载队列页 ──
    let queue_page = gtk::Box::new(gtk::Orientation::Vertical, 10); queue_page.set_border_width(24);
    let qhead = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    let qleft = gtk::Box::new(gtk::Orientation::Vertical, 3);
    let qt = label("下载队列", &["page-title"]); qt.set_halign(gtk::Align::Start);
    let queue_sub = label("全部完成", &["small", "dim"]); queue_sub.set_halign(gtk::Align::Start);
    qleft.pack_start(&qt, false, false, 0); qleft.pack_start(&queue_sub, false, false, 0);
    let queue_clear = gtk::Button::with_label("清除已完成"); queue_clear.style_context().add_class("ghost");
    qhead.pack_start(&qleft, true, true, 0); qhead.pack_start(&queue_clear, false, false, 0);
    queue_page.pack_start(&qhead, false, false, 0);
    let qscroll = gtk::ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE); qscroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic); qscroll.set_vexpand(true);
    let queue_box = gtk::Box::new(gtk::Orientation::Vertical, 6); qscroll.add(&queue_box); queue_page.pack_start(&qscroll, true, true, 0);
    root_stack.add_named(&queue_page, "queue");

    // ── 本地音乐页 ──
    let lib_page = gtk::Box::new(gtk::Orientation::Vertical, 10); lib_page.set_border_width(24);
    let lhead = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    let lleft = gtk::Box::new(gtk::Orientation::Vertical, 3);
    let lt = label("本地音乐", &["page-title"]); lt.set_halign(gtk::Align::Start);
    let lib_sub = label("", &["small", "dim"]); lib_sub.set_halign(gtk::Align::Start); lib_sub.set_ellipsize(gtk::pango::EllipsizeMode::Middle); lib_sub.set_max_width_chars(44);
    lleft.pack_start(&lt, false, false, 0); lleft.pack_start(&lib_sub, false, false, 0);
    let lbtns = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    let lib_group_chk = gtk::CheckButton::with_label("按歌手分组");
    let open_folder_btn = gtk::Button::with_label("📂 打开文件夹"); open_folder_btn.style_context().add_class("ghost");
    let refresh_lib_btn = gtk::Button::with_label("🔄 刷新"); refresh_lib_btn.style_context().add_class("ghost");
    lbtns.pack_start(&lib_group_chk, false, false, 0); lbtns.pack_start(&open_folder_btn, false, false, 0); lbtns.pack_start(&refresh_lib_btn, false, false, 0);
    lhead.pack_start(&lleft, true, true, 0); lhead.pack_start(&lbtns, false, false, 0);
    lib_page.pack_start(&lhead, false, false, 0);
    let lib_filter_entry = gtk::Entry::new(); lib_filter_entry.set_placeholder_text(Some("筛选本地歌曲…")); lib_filter_entry.set_width_chars(32); lib_filter_entry.set_halign(gtk::Align::Start);
    lib_page.pack_start(&lib_filter_entry, false, false, 0);
    let lib_scroll = gtk::ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE); lib_scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic); lib_scroll.set_vexpand(true);
    let lib_list_box = gtk::Box::new(gtk::Orientation::Vertical, 4); lib_scroll.add(&lib_list_box); lib_page.pack_start(&lib_scroll, true, true, 0);
    root_stack.add_named(&lib_page, "library");

    // ── 歌单页 ──
    let pl_page = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let pl_stack = gtk::Stack::new(); pl_stack.set_vexpand(true);
    let pl_home_scroll = gtk::ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE); pl_home_scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    let pl_home_box = gtk::Box::new(gtk::Orientation::Vertical, 12); pl_home_box.set_border_width(24); pl_home_scroll.add(&pl_home_box);
    let pl_detail_scroll = gtk::ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE); pl_detail_scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    let pl_detail_box = gtk::Box::new(gtk::Orientation::Vertical, 12); pl_detail_box.set_border_width(24); pl_detail_scroll.add(&pl_detail_box);
    pl_stack.add_named(&pl_home_scroll, "home"); pl_stack.add_named(&pl_detail_scroll, "detail");
    pl_page.pack_start(&pl_stack, true, true, 0);
    root_stack.add_named(&pl_page, "playlist");

    // ── 最近播放页 ──
    let recent_page = gtk::Box::new(gtk::Orientation::Vertical, 10); recent_page.set_border_width(24);
    let rt = label("最近播放", &["page-title"]); rt.set_halign(gtk::Align::Start);
    let recent_sub = label("", &["small", "dim"]); recent_sub.set_halign(gtk::Align::Start);
    recent_page.pack_start(&rt, false, false, 0); recent_page.pack_start(&recent_sub, false, false, 0);
    let recent_scroll = gtk::ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE); recent_scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic); recent_scroll.set_vexpand(true);
    let recent_box = gtk::Box::new(gtk::Orientation::Vertical, 4); recent_scroll.add(&recent_box); recent_page.pack_start(&recent_scroll, true, true, 0);
    root_stack.add_named(&recent_page, "recent");

    // ── 设置页 ──
    let settings_scroll = gtk::ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE); settings_scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    let settings_box = gtk::Box::new(gtk::Orientation::Vertical, 12); settings_box.set_border_width(24); settings_scroll.add(&settings_box);
    root_stack.add_named(&settings_scroll, "settings");

    // ─────────── 底部播放条 ───────────
    let playerbar = gtk::Box::new(gtk::Orientation::Horizontal, 14);
    playerbar.style_context().add_class("playerbar"); playerbar.set_size_request(-1, 78);
    let pb_left = gtk::Box::new(gtk::Orientation::Horizontal, 10); pb_left.set_size_request(250, -1);
    let pb_cover_frame = gtk::Overlay::new(); pb_cover_frame.set_size_request(46, 46);
    let pb_cover = gtk::Image::new(); pb_cover.set_size_request(46, 46); let pb_cover_fb = label("♪", &["cover-fallback"]); pb_cover_fb.set_size_request(46, 46);
    pb_cover_frame.add(&pb_cover_fb); pb_cover_frame.add_overlay(&pb_cover);
    let pb_info = gtk::Box::new(gtk::Orientation::Vertical, 1); pb_info.set_valign(gtk::Align::Center);
    let pb_title_row = gtk::Box::new(gtk::Orientation::Horizontal, 5);
    let pb_dot = label("○", &["dot-off"]);
    let pb_title = label("未在播放", &["small"]); pb_title.set_ellipsize(gtk::pango::EllipsizeMode::End); pb_title.set_max_width_chars(18);
    pb_title_row.pack_start(&pb_dot, false, false, 0); pb_title_row.pack_start(&pb_title, false, false, 0);
    let pb_artist = label("双击任意歌曲开始播放", &["tiny", "dim"]); pb_artist.set_halign(gtk::Align::Start);
    pb_info.pack_start(&pb_title_row, false, false, 0); pb_info.pack_start(&pb_artist, false, false, 0);
    pb_left.pack_start(&pb_cover_frame, false, false, 0); pb_left.pack_start(&pb_info, true, true, 0);
    playerbar.pack_start(&pb_left, false, false, 0);

    let pb_mid = gtk::Box::new(gtk::Orientation::Vertical, 3); pb_mid.set_hexpand(true); pb_mid.set_valign(gtk::Align::Center);
    let pb_ctrl = gtk::Box::new(gtk::Orientation::Horizontal, 12); pb_ctrl.set_halign(gtk::Align::Center);
    let pb_prev = gtk::Button::with_label("⏮"); pb_prev.style_context().add_class("icon-btn");
    let pb_play_btn = gtk::Button::with_label("▶"); pb_play_btn.style_context().add_class("play-main");
    let pb_next = gtk::Button::with_label("⏭"); pb_next.style_context().add_class("icon-btn");
    pb_ctrl.pack_start(&pb_prev, false, false, 0); pb_ctrl.pack_start(&pb_play_btn, false, false, 0); pb_ctrl.pack_start(&pb_next, false, false, 0);
    let pb_prog_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let pb_progress = gtk::Scale::with_range(gtk::Orientation::Horizontal, 0.0, 1.0, 0.001); pb_progress.set_draw_value(false); pb_progress.set_hexpand(true);
    let pb_time = label("0:00 / 0:00", &["tiny", "dim"]); pb_time.set_width_chars(12);
    pb_prog_row.pack_start(&pb_progress, true, true, 0); pb_prog_row.pack_start(&pb_time, false, false, 0);
    pb_mid.pack_start(&pb_ctrl, false, false, 0); pb_mid.pack_start(&pb_prog_row, false, false, 0);
    playerbar.pack_start(&pb_mid, true, true, 0);

    let pb_right = gtk::Box::new(gtk::Orientation::Horizontal, 4);
    let pb_eq_btn = gtk::Button::with_label("🎚 EQ"); pb_eq_btn.style_context().add_class("ghost"); pb_eq_btn.set_tooltip_text(Some("10 段均衡器（千千静听音效预设）"));
    let pb_mode_btn = gtk::Button::with_label("🔁 顺序"); pb_mode_btn.style_context().add_class("ghost"); pb_mode_btn.set_tooltip_text(Some("播放模式：顺序 / 随机 / 单曲循环"));
    let pb_queue_btn = gtk::Button::with_label("☰ 0"); pb_queue_btn.style_context().add_class("ghost"); pb_queue_btn.set_tooltip_text(Some("播放列表"));
    let pb_vol_icon = label("🔊", &["small", "dim"]);
    let pb_volume = gtk::Scale::with_range(gtk::Orientation::Horizontal, 0.0, 100.0, 1.0); pb_volume.set_value(80.0); pb_volume.set_draw_value(false); pb_volume.set_size_request(84, -1);
    pb_right.pack_start(&pb_eq_btn, false, false, 0); pb_right.pack_start(&pb_mode_btn, false, false, 0); pb_right.pack_start(&pb_queue_btn, false, false, 0); pb_right.pack_start(&pb_vol_icon, false, false, 4); pb_right.pack_start(&pb_volume, false, false, 0);
    playerbar.pack_start(&pb_right, false, false, 0);
    main_box.pack_end(&playerbar, false, false, 0);

    // ─────────── 全屏播放页（覆盖层） ───────────
    let pv_box = gtk::Box::new(gtk::Orientation::Vertical, 0);
    pv_box.style_context().add_class("overlay-player"); pv_box.set_hexpand(true); pv_box.set_vexpand(true);
    let pv_top = gtk::Box::new(gtk::Orientation::Horizontal, 10); pv_top.set_border_width(18);
    let pv_top_title = label("正在播放", &["section-title"]); pv_top_title.set_halign(gtk::Align::Start);
    let pv_meta_hint = label("点击歌词行可跳转播放进度 · 左右对齐切换", &["tiny", "dim"]);
    let pv_align_btn = gtk::Button::with_label("⇔ 对齐"); pv_align_btn.style_context().add_class("ghost");
    let pv_collapse = gtk::Button::with_label("▾ 收起"); pv_collapse.style_context().add_class("ghost");
    pv_top.pack_start(&pv_top_title, false, false, 0); pv_top.pack_start(&pv_meta_hint, true, true, 6); pv_top.pack_end(&pv_collapse, false, false, 0); pv_top.pack_end(&pv_align_btn, false, false, 0);
    pv_box.pack_start(&pv_top, false, false, 0);

    let pv_main = gtk::Box::new(gtk::Orientation::Horizontal, 28); pv_main.set_vexpand(true); pv_main.set_border_width(26);
    let pv_left = gtk::Box::new(gtk::Orientation::Vertical, 12); pv_left.set_size_request(400, -1);
    let pv_cover_frame = gtk::Overlay::new(); pv_cover_frame.style_context().add_class("big-cover-frame"); pv_cover_frame.set_size_request(350, 350); pv_cover_frame.set_halign(gtk::Align::Center);
    let pv_cover_fb = label("♪", &["cover-fallback"]); pv_cover_fb.set_size_request(330, 330);
    let pv_cover = gtk::Image::new(); pv_cover_frame.add(&pv_cover_fb); pv_cover_frame.add_overlay(&pv_cover);
    let pv_title = label("未在播放", &["page-title"]); pv_title.set_halign(gtk::Align::Center); pv_title.set_ellipsize(gtk::pango::EllipsizeMode::End); pv_title.set_max_width_chars(22);
    let pv_artist = label("", &["section-title", "dim"]); pv_artist.set_halign(gtk::Align::Center);
    let pv_album = label("", &["small", "dim"]); pv_album.set_halign(gtk::Align::Center);
    let pv_chips = gtk::Box::new(gtk::Orientation::Horizontal, 6); pv_chips.set_halign(gtk::Align::Center);
    let pv_chip_status = label("▶ 正在播放", &["legend"]); let pv_chip_fmt = label("", &["q-tag"]); let pv_chip_lyric = label("歌词", &["q-tag"]);
    pv_chips.pack_start(&pv_chip_status, false, false, 0); pv_chips.pack_start(&pv_chip_fmt, false, false, 0); pv_chips.pack_start(&pv_chip_lyric, false, false, 0);
    pv_left.pack_start(&pv_cover_frame, false, false, 0); pv_left.pack_start(&pv_title, false, false, 0); pv_left.pack_start(&pv_artist, false, false, 0); pv_left.pack_start(&pv_album, false, false, 0); pv_left.pack_start(&pv_chips, false, false, 0);
    let pv_right = gtk::Box::new(gtk::Orientation::Vertical, 0); pv_right.set_hexpand(true);
    let pv_lyric_scroll = gtk::ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE); pv_lyric_scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic); pv_lyric_scroll.set_vexpand(true);
    let pv_lyric_box = gtk::Box::new(gtk::Orientation::Vertical, 4); pv_lyric_box.set_border_width(12); pv_lyric_box.set_valign(gtk::Align::Start);
    pv_lyric_scroll.add(&pv_lyric_box); pv_right.pack_start(&pv_lyric_scroll, true, true, 0);
    pv_main.pack_start(&pv_left, false, false, 0); pv_main.pack_start(&pv_right, true, true, 0);
    pv_box.pack_start(&pv_main, true, true, 0);

    let pv_bottom = gtk::Box::new(gtk::Orientation::Vertical, 10); pv_bottom.set_border_width(22);
    let pv_prog_row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    let pv_time = label("0:00 / 0:00", &["small", "dim"]); pv_time.set_width_chars(13);
    let pv_progress = gtk::Scale::with_range(gtk::Orientation::Horizontal, 0.0, 1.0, 0.001); pv_progress.set_draw_value(false); pv_progress.set_hexpand(true);
    pv_prog_row.pack_start(&pv_time, false, false, 0); pv_prog_row.pack_start(&pv_progress, true, true, 0);
    let pv_ctrl_row = gtk::Box::new(gtk::Orientation::Horizontal, 16); pv_ctrl_row.set_halign(gtk::Align::Center);
    let pv_mode_btn = gtk::Button::with_label("🔁 顺序"); pv_mode_btn.style_context().add_class("ghost");
    let pv_prev = gtk::Button::with_label("⏮"); pv_prev.style_context().add_class("icon-btn");
    let pv_play_btn = gtk::Button::with_label("▶"); pv_play_btn.style_context().add_class("play-main"); pv_play_btn.set_size_request(52, 52);
    let pv_next = gtk::Button::with_label("⏭"); pv_next.style_context().add_class("icon-btn");
    let pv_vol_icon = label("🔊", &["small", "dim"]);
    let pv_volume = gtk::Scale::with_range(gtk::Orientation::Horizontal, 0.0, 100.0, 1.0); pv_volume.set_value(80.0); pv_volume.set_draw_value(false); pv_volume.set_size_request(110, -1);
    pv_ctrl_row.pack_start(&pv_mode_btn, false, false, 0); pv_ctrl_row.pack_start(&pv_prev, false, false, 0); pv_ctrl_row.pack_start(&pv_play_btn, false, false, 0); pv_ctrl_row.pack_start(&pv_next, false, false, 0); pv_ctrl_row.pack_start(&pv_vol_icon, false, false, 4); pv_ctrl_row.pack_start(&pv_volume, false, false, 0);
    pv_bottom.pack_start(&pv_prog_row, false, false, 0); pv_bottom.pack_start(&pv_ctrl_row, false, false, 0);
    pv_box.pack_start(&pv_bottom, false, false, 0);
    overlay.add_overlay(&pv_box);

    // toast
    let toast = label("", &["toast"]); toast.set_halign(gtk::Align::Center); toast.set_valign(gtk::Align::End); toast.set_margin_bottom(96);
    overlay.add_overlay(&toast); overlay.set_overlay_pass_through(&toast, true);

    // 队列弹层占位（动态创建）
    let dummy_pop = gtk::Popover::new(None::<&gtk::Widget>); let dummy_box = gtk::Box::new(gtk::Orientation::Vertical, 4); dummy_pop.add(&dummy_box);

    // ─────────── 状态初始化 ───────────
    let ui_state: serde_json::Value = load_json("ui_state.json");
    let theme_key = ui_state["theme"].as_str().unwrap_or("grape");
    let theme_idx = theme::THEMES.iter().position(|p| theme::key_name(p.key) == theme_key).unwrap_or(0);
    let settings = App::load_settings();
    let source = ui_state["source"].as_str().unwrap_or("qq").to_string();
    let qq_q = ui_state["qq_quality"].as_i64().map(|v| v as i32).unwrap_or(1);
    let ne_q = ui_state["ne_quality"].as_i64().map(|v| v as i32).unwrap_or(1);
    let mode = match ui_state["mode"].as_str().unwrap_or("order") { "shuffle" => 1, "repeat" => 2, _ => 0 };
    let search_history: Vec<String> = load_json("search_history.json");
    let recent_raw: Vec<serde_json::Value> = load_json("recent.json");
    let recent = App::load_recent_from_json(recent_raw);
    let resume: HashMap<String, f64> = load_json("resume.json");

    let audio = crate::audio::AudioHandle::spawn();
    let eq_init = crate::audio::EqConfig::load();
    audio.set_eq(eq_init.enabled, eq_init.bands.clone());
    let qq_login = net::qq_login_state();
    let ne_login = net::ne_login_state();

    let app = App {
        window: window.clone(), root_stack: root_stack.clone(), nav_buttons, sidebar: sidebar.clone(), theme_btn: theme_btn.clone(),
        qq_dot: qq_dot.clone(), qq_title: qq_title.clone(), qq_sub: qq_sub.clone(), ne_dot: ne_dot.clone(), ne_title: ne_title.clone(), ne_sub: ne_sub.clone(),
        current_page: "search".into(), theme_idx, css_provider, bg_provider, settings,
        source, search_type: 0, search_quality_qq: qq_q, search_quality_ne: ne_q, search_keyword: String::new(),
        search_results: Vec::new(), search_page: 0, search_total: 0, search_has_next: false, search_loading: false, search_seq: 0, search_history,
        search_source_qq: search_source_qq.clone(), search_source_ne: search_source_ne.clone(), search_source_kuwo: search_source_kuwo.clone(), search_entry: search_entry.clone(), search_btn: search_btn.clone(), search_chips_box: search_chips_box.clone(), search_quality_box: search_quality_box.clone(), search_history_box: search_history_box.clone(),
        search_meta: search_meta.clone(), search_results_box: search_results_box.clone(), search_gate: search_gate.clone(), search_more_btn: search_more_btn.clone(),
        qq_login, ne_login, qq_ts: None::<Instant>, ne_ts: None,
        tasks: Vec::new(), queue_sub: queue_sub.clone(), queue_box: queue_box.clone(), queue_clear: queue_clear.clone(),
        lib_tracks: Vec::new(), lib_filter: String::new(), lib_group: false, lib_sub: lib_sub.clone(), lib_filter_entry: lib_filter_entry.clone(), lib_list_box: lib_list_box.clone(), lib_group_chk: lib_group_chk.clone(),
        pl_stack: pl_stack.clone(), pl_home_box: pl_home_box.clone(), pl_detail_box: pl_detail_box.clone(), pl_current: None, pl_name: String::new(), pl_filter: String::new(),
        recent, recent_box: recent_box.clone(), recent_sub: recent_sub.clone(), settings_box: settings_box.clone(),
        audio, play_queue: Vec::new(), play_index: None, play_mode: mode, resume,
        pb_cover: pb_cover.clone(), pb_cover_fb: pb_cover_fb.clone(), pb_title: pb_title.clone(), pb_artist: pb_artist.clone(), pb_dot: pb_dot.clone(), pb_play_btn: pb_play_btn.clone(), pb_mode_btn: pb_mode_btn.clone(), pb_queue_btn: pb_queue_btn.clone(), pb_progress: pb_progress.clone(), pb_time: pb_time.clone(), pb_volume: pb_volume.clone(),
        pv_box: pv_box.clone(), pv_cover: pv_cover.clone(), pv_cover_fb: pv_cover_fb.clone(), pv_title: pv_title.clone(), pv_artist: pv_artist.clone(), pv_album: pv_album.clone(), pv_chip_status: pv_chip_status.clone(), pv_chip_fmt: pv_chip_fmt.clone(), pv_chip_lyric: pv_chip_lyric.clone(), pv_lyric_box: pv_lyric_box.clone(), pv_lyric_scroll: pv_lyric_scroll.clone(),
        pv_lyrics: Vec::new(), pv_lyric_idx: -1, pv_progress: pv_progress.clone(), pv_time: pv_time.clone(), pv_play_btn: pv_play_btn.clone(), pv_mode_btn: pv_mode_btn.clone(), pv_volume: pv_volume.clone(), pv_font: 0,
        queue_pop: dummy_pop, queue_pop_box: dummy_box,
        toast: toast.clone(), toast_src: Rc::new(std::cell::Cell::new(0)), ui_playing: false, progress_dragging: false, bg_image: String::new(),
        last_resume_flush: Instant::now(), play_dur: 0.0,
    };
    let rc = Rc::new(RefCell::new(app));
    APP.with(|c| *c.borrow_mut() = Some(rc.clone()));

    // 登录卡片点击行为：已登录=重新检测，未登录=打开登录对话框
    {
        let rc2 = rc.clone();
        qq_btn.connect_clicked(move |_| {
            let logged = { let a = rc2.borrow(); a.qq_login.found && a.qq_active() };
            if logged { let mut a = rc2.borrow_mut(); a.detect_qq_login(); let ok = a.qq_active(); a.toast(if ok { "QQ 音乐登录态有效（已重新检测）" } else { "QQ 音乐登录态无效" }); }
            else { crate::dialogs::show_login_dialog(&rc2, "qq"); }
        });
        let rc2 = rc.clone();
        ne_btn.connect_clicked(move |_| {
            let logged = { let a = rc2.borrow(); a.ne_login.found && a.ne_active() };
            if logged { let mut a = rc2.borrow_mut(); a.detect_ne_login(); let ok = a.ne_active(); a.toast(if ok { "网易云登录态有效（已重新检测）" } else { "网易云登录态无效" }); }
            else { crate::dialogs::show_login_dialog(&rc2, "ne"); }
        });
    }
    { let mut a = rc.borrow_mut(); if a.qq_login.found { a.qq_ts = Some(Instant::now()); } if a.ne_login.found { a.ne_ts = Some(Instant::now()); } }

    // ─────────── 事件绑定 ───────────
    { let b = rc.borrow().search_source_qq.clone(); b.connect_clicked(move |_| { with_app(|a| { a.source = "qq".into(); a.search_results.clear(); a.clear_search_results(); a.refresh_search_source_ui(); let st = serde_json::json!({ "theme": theme::key_name(theme::THEMES[a.theme_idx].key), "source": "qq", "qq_quality": a.search_quality_qq, "ne_quality": a.search_quality_ne }); save_json("ui_state.json", &st); }); }); }
    { let b = rc.borrow().search_source_ne.clone(); b.connect_clicked(move |_| { with_app(|a| { a.source = "netease".into(); a.search_results.clear(); a.clear_search_results(); a.refresh_search_source_ui(); let st = serde_json::json!({ "theme": theme::key_name(theme::THEMES[a.theme_idx].key), "source": "netease", "qq_quality": a.search_quality_qq, "ne_quality": a.search_quality_ne }); save_json("ui_state.json", &st); }); }); }
    { let b = rc.borrow().search_source_kuwo.clone(); b.connect_clicked(move |_| { with_app(|a| { a.source = "kuwo".into(); a.search_results.clear(); a.clear_search_results(); a.refresh_search_source_ui(); let st = serde_json::json!({ "theme": theme::key_name(theme::THEMES[a.theme_idx].key), "source": "kuwo", "qq_quality": a.search_quality_qq, "ne_quality": a.search_quality_ne }); save_json("ui_state.json", &st); }); }); }
    { let rc2 = rc.clone(); pb_eq_btn.connect_clicked(move |_| { open_eq_dialog(&rc2); }); }
    { let rc2 = rc.clone(); let rc3 = rc.clone(); let e = rc.borrow().search_entry.clone(); let b = rc.borrow().search_btn.clone();
        e.connect_activate(move |entry| { let kw = entry.text().trim().to_string(); do_search(&rc2, &kw, false); });
        let e2 = e.clone();
        b.connect_clicked(move |_| { let kw = e2.text().trim().to_string(); do_search(&rc3, &kw, false); });
    }
    { let rc2 = rc.clone(); let b = rc.borrow().search_more_btn.clone(); b.connect_clicked(move |_| { let kw = rc2.borrow().search_keyword.clone(); if kw.is_empty() { return; } do_search_append(&rc2, &kw); }); }
    { let b = rc.borrow().queue_clear.clone(); b.connect_clicked(move |_| { with_app(|a| a.clear_finished_tasks()); }); }
    { let rc2 = rc.clone(); let b = rc.borrow().lib_group_chk.clone(); b.connect_toggled(move |c| { let mut a = rc2.borrow_mut(); a.lib_group = c.is_active(); a.render_library(); }); }
    { let rc2 = rc.clone(); let b = rc.borrow().lib_filter_entry.clone(); b.connect_changed(move |e| { let mut a = rc2.borrow_mut(); a.lib_filter = e.text().to_string(); a.render_library(); }); }
    open_folder_btn.connect_clicked(move |_| { let dir = app_ref().borrow().settings.output_dir.clone(); library::open_folder(&dir); });
    refresh_lib_btn.connect_clicked(move |_| { with_app(|a| { a.reload_library(); a.toast("本地音乐已刷新"); }); });

    // 播放控制
    pb_play_btn.connect_clicked(move |_| { with_app(|a| a.toggle_play()); });
    pv_play_btn.connect_clicked(move |_| { with_app(|a| a.toggle_play()); });
    pb_mode_btn.connect_clicked(move |_| { with_app(|a| a.cycle_mode()); });
    pv_mode_btn.connect_clicked(move |_| { with_app(|a| a.cycle_mode()); });
    pb_queue_btn.connect_clicked(move |w| { let rc2 = app_ref(); show_queue_popover(&rc2, w); });
    pb_prev.connect_clicked(move |_| { with_app(|a| a.prev_track()); });
    pb_next.connect_clicked(move |_| { with_app(|a| a.next_track(false)); });
    pv_prev.connect_clicked(move |_| { with_app(|a| a.prev_track()); });
    pv_next.connect_clicked(move |_| { with_app(|a| a.next_track(false)); });
    pb_progress.connect_change_value(move |_, _, value| { with_app(|a| { let s = a.audio.snapshot(); let dur = if s.duration > 0.0 { s.duration } else { a.play_dur }; if dur > 0.0 { a.audio.seek(value * dur); let txt = format!("{} / {}", fmt_time_secs(value * dur), fmt_time_secs(dur)); a.pb_time.set_text(&txt); a.pv_time.set_text(&txt); } }); glib::Propagation::Proceed });
    pv_progress.connect_change_value(move |_, _, value| { with_app(|a| { let s = a.audio.snapshot(); let dur = if s.duration > 0.0 { s.duration } else { a.play_dur }; if dur > 0.0 { a.audio.seek(value * dur); } }); glib::Propagation::Proceed });
    pb_volume.connect_value_changed(move |s| { with_app(|a| a.audio.set_volume((s.value() / 100.0) as f32)); });
    pv_volume.connect_value_changed(move |s| { with_app(|a| a.audio.set_volume((s.value() / 100.0) as f32)); });
    pv_collapse.connect_clicked(move |_| { with_app(|a| a.pv_box.hide()); });
    pv_align_btn.connect_clicked(move |_| { with_app(|a| { a.pv_font = 1 - a.pv_font; let center = a.pv_font == 1; for (_, _, l) in &a.pv_lyrics { l.set_xalign(if center { 0.5 } else { 0.0 }); l.set_halign(if center { gtk::Align::Center } else { gtk::Align::Fill }); } }); });

    // 主题/背景/初始页面
    {
        let mut a = rc.borrow_mut();
        let idx = a.theme_idx;
        a.apply_theme(idx);
        a.set_bg_provider();
        a.refresh_login_ui();
        a.refresh_search_source_ui();
        a.switch_page("search");
    }

    window.connect_destroy(|_| { std::process::exit(0); });
    window.show_all();
    rc.borrow().pv_box.hide();
    rc.borrow().toast.hide();
    rc.borrow().search_gate.hide();
    rc.borrow().search_meta.hide();
    rc.borrow().search_history_box.hide();
    rc.borrow().search_more_btn.hide();
    rc.borrow_mut().update_nav_badge();

    // 定时器：播放状态 250ms；登录过期检查在 tick 内
    {
        let _rc = rc.clone();
        glib::timeout_add_local(Duration::from_millis(250), move || { with_app(tick); glib::ControlFlow::Continue });
    }
}

// ═══════════════════════ 搜索触发 ═══════════════════════
pub fn do_search(rc: &Rc<RefCell<App>>, kw: &str, from_history: bool) {
    let kw = kw.trim(); if kw.is_empty() { rc.borrow().toast("请输入搜索关键词"); return; }
    let (source, qtype, seq) = {
        let mut a = rc.borrow_mut();
        if a.source == "qq" && !a.qq_active() { a.refresh_search_gate(); a.toast("需要先登录 QQ 音乐（点击左下角登录卡片）"); return; }
        if a.source == "netease" && !a.ne_active() { a.refresh_search_gate(); a.toast("需要先登录网易云音乐（点击左下角登录卡片）"); return; }
        a.search_seq += 1; let seq = a.search_seq;
        a.search_loading = true; a.search_btn.set_label("搜索中…");
        if !from_history { a.push_search_history(kw); }
        a.search_keyword = kw.to_string();
        (a.source.clone(), a.search_type, seq)
    };
    let (qq_auth, qq_uin, ne_mu) = { let a = rc.borrow(); (a.qq_login.authst.clone(), a.qq_login.uin.clone(), a.ne_login.music_u.clone()) };
    let qq_auth = if qq_auth.is_empty() { std::env::var("YOUZI_QQ_AUTHST").unwrap_or_default() } else { qq_auth };
    let qq_uin = if qq_uin.is_empty() { std::env::var("YOUZI_QQ_UIN").unwrap_or_default() } else { qq_uin };
    let ne_mu = if ne_mu.is_empty() { std::env::var("YOUZI_NE_MUSIC_U").unwrap_or_default() } else { ne_mu };
    let tx = bg_sender();
    let kw_owned = kw.to_string(); let source_c = source.clone();
    std::thread::spawn(move || {
        let res = if source_c == "qq" { net::qq_search(&kw_owned, qtype, 1, 30, &qq_auth, &qq_uin).map(|r| (r.songs, r.sum, r.nextpage)) }
            else if source_c == "kuwo" { crate::kuwo::search(&kw_owned, 1) }
            else { net::ne_search(&ne_mu, &kw_owned, 30, 0).map(|(s, total)| (s, total, if (total as usize) > 30 { 2 } else { 0 })) };
        let _ = tx.send(BgEvent::SearchDone { seq, source: source_c, qtype, page: 1, kw: kw_owned, append: false, result: res });
    });
}
fn do_search_append(rc: &Rc<RefCell<App>>, kw: &str) {
    let (source, qtype, seq, page) = {
        let mut a = rc.borrow_mut();
        a.search_seq += 1; let seq = a.search_seq;
        a.search_loading = true; a.search_more_btn.hide();
        let page = a.search_page + 1;
        (a.source.clone(), a.search_type, seq, page)
    };
    let (qq_auth, qq_uin, ne_mu) = { let a = rc.borrow(); (a.qq_login.authst.clone(), a.qq_login.uin.clone(), a.ne_login.music_u.clone()) };
    let qq_auth = if qq_auth.is_empty() { std::env::var("YOUZI_QQ_AUTHST").unwrap_or_default() } else { qq_auth };
    let qq_uin = if qq_uin.is_empty() { std::env::var("YOUZI_QQ_UIN").unwrap_or_default() } else { qq_uin };
    let ne_mu = if ne_mu.is_empty() { std::env::var("YOUZI_NE_MUSIC_U").unwrap_or_default() } else { ne_mu };
    let tx = bg_sender(); let kw_owned = kw.to_string(); let source_c = source.clone();
    std::thread::spawn(move || {
        let res = if source_c == "qq" { net::qq_search(&kw_owned, qtype, page, 30, &qq_auth, &qq_uin).map(|r| (r.songs, r.sum, r.nextpage)) }
            else if source_c == "kuwo" { crate::kuwo::search(&kw_owned, page) }
            else { net::ne_search(&ne_mu, &kw_owned, 30, ((page - 1) * 30) as i64).map(|(s, total)| (s, total, if (page as i64) * 30 < total { page as i64 + 1 } else { 0i64 })) };
        let _ = tx.send(BgEvent::SearchDone { seq, source: source_c, qtype, page, kw: kw_owned, append: true, result: res });
    });
}

// ═══════════════════════ 播放队列弹层 ═══════════════════════
pub fn show_queue_popover(rc: &Rc<RefCell<App>>, anchor: &gtk::Button) {
    let (queue, cur_idx, mode_name) = { let a = rc.borrow(); (a.play_queue.clone(), a.play_index, a.mode_name()) };
    let pop = gtk::Popover::new(Some(anchor)); pop.set_size_request(400, -1);
    let outer = gtk::Box::new(gtk::Orientation::Vertical, 6); outer.set_border_width(8);
    let head = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    let title = gtk::Label::new(None); title.set_markup(&format!("<b>播放列表</b>  <span size='small'>{} 首 · {}</span>", queue.len(), mode_name)); title.set_halign(gtk::Align::Start); title.set_hexpand(true);
    let clear = gtk::Button::with_label("清空"); clear.style_context().add_class("ghost"); clear.set_sensitive(!queue.is_empty());
    { let rc2 = rc.clone(); let p2 = pop.clone(); clear.connect_clicked(move |_| { let mut a = rc2.borrow_mut(); a.play_queue.clear(); a.play_index = None; a.audio.stop(); a.ui_playing = false; a.pb_title.set_text("未在播放"); a.pb_artist.set_text("双击任意歌曲开始播放"); a.pb_cover.clear(); a.pb_cover_fb.set_text("♪"); a.pb_cover_fb.show(); a.pb_queue_btn.set_label("☰ 0"); a.pb_progress.set_value(0.0); a.pb_time.set_text("0:00 / 0:00"); a.refresh_playing_styles(); p2.popdown(); }); }
    head.pack_start(&title, true, true, 0); head.pack_start(&clear, false, false, 0);
    outer.pack_start(&head, false, false, 0);
    let sw = gtk::ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE); sw.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic); sw.set_min_content_height(120); sw.set_max_content_height(380); sw.set_propagate_natural_height(true);
    let list = gtk::Box::new(gtk::Orientation::Vertical, 2);
    if queue.is_empty() { let l = label("播放队列是空的，去搜首歌吧", &["small", "dim"]); l.set_margin_top(14); l.set_margin_bottom(14); list.pack_start(&l, false, false, 0); }
    for (i, t) in queue.iter().enumerate() {
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 4); row.style_context().add_class(if Some(i) == cur_idx { "row-playing" } else { "row-card" });
        let num = gtk::Button::with_label(&if Some(i) == cur_idx { "▶".into() } else { format!("{}", i + 1) }); num.style_context().add_class("icon-btn");
        { let rc2 = rc.clone(); let p2 = pop.clone(); num.connect_clicked(move |_| { p2.popdown(); let mut a = rc2.borrow_mut(); play_queue_index(&mut a, i, true); }); }
        row.pack_start(&num, false, false, 0);
        let tv = gtk::Box::new(gtk::Orientation::Vertical, 0); tv.set_valign(gtk::Align::Center); tv.set_hexpand(true);
        let tl = label(&t.title, &["small"]); tl.set_halign(gtk::Align::Start); tl.set_ellipsize(gtk::pango::EllipsizeMode::End); tl.set_max_width_chars(24);
        let sl = label(if t.artist.is_empty() { "未知歌手" } else { &t.artist }, &["tiny", "dim"]); sl.set_halign(gtk::Align::Start);
        let tb = gtk::Button::new(); tb.set_relief(gtk::ReliefStyle::None); tb.add(&tv); tv.pack_start(&tl, false, false, 0); tv.pack_start(&sl, false, false, 0);
        { let rc2 = rc.clone(); let p2 = pop.clone(); tb.connect_clicked(move |_| { p2.popdown(); let mut a = rc2.borrow_mut(); play_queue_index(&mut a, i, true); }); }
        row.pack_start(&tb, true, true, 0);
        let up = gtk::Button::with_label("↑"); up.style_context().add_class("icon-btn"); up.set_sensitive(i > 0);
        { let rc2 = rc.clone(); let p2 = pop.clone(); up.connect_clicked(move |_| { p2.popdown(); let mut a = rc2.borrow_mut(); if i > 0 && i - 1 < a.play_queue.len() { a.play_queue.swap(i, i - 1); if a.play_index == Some(i) { a.play_index = Some(i - 1); } else if a.play_index == Some(i - 1) { a.play_index = Some(i); } } }); }
        let down = gtk::Button::with_label("↓"); down.style_context().add_class("icon-btn");
        { let rc2 = rc.clone(); let p2 = pop.clone(); down.connect_clicked(move |_| { p2.popdown(); let mut a = rc2.borrow_mut(); if i + 1 < a.play_queue.len() { a.play_queue.swap(i, i + 1); if a.play_index == Some(i) { a.play_index = Some(i + 1); } else if a.play_index == Some(i + 1) { a.play_index = Some(i); } } }); }
        let rm = gtk::Button::with_label("✕"); rm.style_context().add_class("icon-btn"); rm.set_tooltip_text(Some("从播放列表移除"));
        { let rc2 = rc.clone(); let p2 = pop.clone(); rm.connect_clicked(move |_| { p2.popdown(); let mut a = rc2.borrow_mut(); if i < a.play_queue.len() { let was_cur = a.play_index == Some(i); a.play_queue.remove(i); if a.play_queue.is_empty() { a.play_index = None; a.audio.stop(); a.ui_playing = false; a.pb_title.set_text("未在播放"); a.pb_artist.set_text("双击任意歌曲开始播放"); a.refresh_playing_styles(); } else if was_cur { let ni = i.min(a.play_queue.len() - 1); a.play_index = Some(ni); play_queue_index(&mut a, ni, false); } else if let Some(ci) = a.play_index { if ci > i { a.play_index = Some(ci - 1); } } a.pb_queue_btn.set_label(&format!("☰ {}", a.play_queue.len())); } }); }
        row.pack_start(&up, false, false, 0); row.pack_start(&down, false, false, 0); row.pack_start(&rm, false, false, 0);
        list.pack_start(&row, false, false, 0);
    }
    sw.add(&list); outer.pack_start(&sw, true, true, 0);
    pop.add(&outer);
    pop.connect_closed(|_| {});
    pop.show_all(); pop.popup();
    let _ = rc;
}

// ═══════════════════════ 10 段均衡器（并入自 ttplayer-native） ═══════════════════════
pub fn open_eq_dialog(rc: &Rc<RefCell<App>>) {
    use crate::audio::{EqConfig, EQ_FREQS, EQ_PRESETS};
    let cfg = Rc::new(RefCell::new(EqConfig::load().normalized()));
    let dlg = gtk::Dialog::with_buttons(Some("10 段均衡器 · 千千静听音效"), Some(&rc.borrow().window.clone()), gtk::DialogFlags::MODAL | gtk::DialogFlags::DESTROY_WITH_PARENT, &[("关闭", gtk::ResponseType::Close)]);
    dlg.set_default_size(760, -1);
    let area = dlg.content_area();
    let vb = gtk::Box::new(gtk::Orientation::Vertical, 12); vb.set_border_width(18);
    let head = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    let enable = gtk::CheckButton::with_label("启用均衡器（播放/切歌立即生效）");
    enable.set_active(cfg.borrow().enabled);
    let combo = gtk::ComboBoxText::new();
    for (i, (name, _, _)) in EQ_PRESETS.iter().enumerate() { combo.append(Some(&i.to_string()), &format!("预设：{name}")); }
    combo.set_active(Some(cfg.borrow().preset.min(EQ_PRESETS.len() - 1) as u32));
    let reset = gtk::Button::with_label("重置全部为 0 dB"); reset.style_context().add_class("ghost");
    head.pack_start(&enable, false, false, 0); head.pack_start(&combo, false, false, 0); head.pack_end(&reset, false, false, 0);
    vb.pack_start(&head, false, false, 0);
    let hint = label("拖动各频段滑块调整增益（-12 dB ~ +12 dB），设置自动保存并立即作用于当前播放。", &["small", "dim"]); hint.set_halign(gtk::Align::Start);
    vb.pack_start(&hint, false, false, 0);
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 10); row.set_halign(gtk::Align::Center);
    let syncing = Rc::new(std::cell::Cell::new(false));
    let scales: Rc<RefCell<Vec<gtk::Scale>>> = Rc::new(RefCell::new(Vec::new()));
    let freq_names = ["31 Hz", "62 Hz", "125 Hz", "250 Hz", "500 Hz", "1 kHz", "2 kHz", "4 kHz", "8 kHz", "16 kHz"];
    for i in 0..10 {
        let col = gtk::Box::new(gtk::Orientation::Vertical, 4);
        let val = label(&format!("{:+.0}", cfg.borrow().bands[i]), &["tiny", "dim"]);
        let sc = gtk::Scale::with_range(gtk::Orientation::Vertical, -12.0, 12.0, 0.5);
        sc.set_inverted(true); sc.set_draw_value(false); sc.set_size_request(38, 190); sc.set_value(cfg.borrow().bands[i]);
        let fq = label(freq_names[i], &["tiny", "dim"]);
        col.pack_start(&val, false, false, 0); col.pack_start(&sc, true, true, 0); col.pack_start(&fq, false, false, 0);
        row.pack_start(&col, false, false, 0);
        scales.borrow_mut().push(sc.clone());
        let cfg2 = cfg.clone(); let syncing2 = syncing.clone(); let val2 = val.clone(); let combo2 = combo.clone(); let rc2 = rc.clone();
        sc.connect_value_changed(move |s| {
            if syncing2.get() { return; }
            let v = (s.value() * 2.0).round() / 2.0;
            val2.set_text(&format!("{:+.1}", v));
            { let mut c = cfg2.borrow_mut(); c.bands[i] = v; c.preset = 0; }
            combo2.set_active(Some(0));
            let c = cfg2.borrow().clone(); c.save(); rc2.borrow().audio.set_eq(c.enabled, c.bands.clone());
        });
    }
    vb.pack_start(&row, false, false, 6);
    let tip = label("当前频段：31 / 62 / 125 / 250 / 500 / 1k / 2k / 4k / 8k / 16k Hz；数据保存在本机 eq.json。", &["tiny", "dim"]); tip.set_halign(gtk::Align::Start);
    vb.pack_start(&tip, false, false, 0);
    // 启用开关
    { let cfg2 = cfg.clone(); let rc2 = rc.clone(); let combo2 = combo.clone();
      enable.connect_toggled(move |c| { let mut cf = cfg2.borrow_mut(); cf.enabled = c.is_active(); let cc = cf.clone(); drop(cf); cc.save(); rc2.borrow().audio.set_eq(cc.enabled, cc.bands.clone()); rc2.borrow().toast(if cc.enabled { "均衡器已启用" } else { "均衡器已关闭" }); let _ = &combo2; }); }
    // 预设
    { let cfg2 = cfg.clone(); let scales2 = scales.clone(); let syncing2 = syncing.clone(); let enable2 = enable.clone(); let rc2 = rc.clone(); let combo_keep = combo.clone();
      combo.connect_changed(move |c| {
          let Some(idx) = c.active().map(|x| x as usize) else { return; };
          if idx == 0 && cfg2.borrow().preset == 0 && cfg2.borrow().bands.iter().all(|b| b.abs() < 0.01) { return; }
          let (_, _, bands) = EQ_PRESETS[idx.min(EQ_PRESETS.len() - 1)];
          syncing2.set(true);
          { let mut cf = cfg2.borrow_mut(); cf.preset = idx; cf.bands = bands.to_vec(); if idx != 0 { cf.enabled = true; } let cc = cf.clone(); drop(cf); cc.save(); rc2.borrow().audio.set_eq(cc.enabled, cc.bands.clone()); }
          enable2.set_active(cfg2.borrow().enabled);
          for (i, sc) in scales2.borrow().iter().enumerate() { sc.set_value(bands[i]); }
          syncing2.set(false);
          let _ = &combo_keep;
      }); }
    // 重置
    { let cfg2 = cfg.clone(); let scales2 = scales.clone(); let syncing2 = syncing.clone(); let rc2 = rc.clone();
      reset.connect_clicked(move |_| {
          syncing2.set(true);
          let mut c = cfg2.borrow_mut(); c.bands = vec![0.0; 10]; c.preset = 0; let cc = c.clone(); drop(c); cc.save(); rc2.borrow().audio.set_eq(cc.enabled, cc.bands.clone());
          for sc in scales2.borrow().iter() { sc.set_value(0.0); }
          syncing2.set(false); rc2.borrow().toast("均衡器已重置");
      }); }
    area.pack_start(&vb, true, true, 0);
    dlg.connect_response(|d, _| d.close());
    dlg.show_all();
    let _ = EQ_FREQS;
}
