//! 动态页面：我的歌单（首页 / 详情 / 导入）、设置、以及各类对话框
use crate::app::{load_json, save_json, App, PlayTrack};
use crate::db;
use crate::download;
use crate::library;
use crate::model::*;
use crate::net;
use crate::theme;
use gtk::prelude::*;
use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

type SharedApp = Rc<RefCell<App>>;

// ═══════════════════════ 我的歌单：首页 ═══════════════════════
pub fn build_playlist_home(app: &mut App) {
    let root = app.pl_home_box.clone();
    for c in root.children() { root.remove(&c); }
    let pls = db::list_playlists();
    let content = gtk::Box::new(gtk::Orientation::Vertical, 14);
    // 头部
    let head = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    let left = gtk::Box::new(gtk::Orientation::Vertical, 4);
    let t = gtk::Label::new(Some("我的歌单")); t.set_halign(gtk::Align::Start); t.style_context().add_class("page-title");
    let sub = gtk::Label::new(Some(&format!("{} 个歌单", pls.len()))); sub.set_halign(gtk::Align::Start); sub.style_context().add_class("small"); sub.style_context().add_class("dim");
    left.pack_start(&t, false, false, 0); left.pack_start(&sub, false, false, 0);
    head.pack_start(&left, true, true, 0);
    let rc = crate::ui::app_ref();
    let new_btn = gtk::Button::with_label("＋ 新建歌单"); new_btn.style_context().add_class("primary");
    new_btn.connect_clicked(move |_| { show_new_playlist_dialog(&rc); });
    head.pack_start(&new_btn, false, false, 0);
    let rc = crate::ui::app_ref();
    let iq = gtk::Button::with_label("导入 QQ 音乐歌单"); iq.style_context().add_class("ghost");
    iq.connect_clicked(move |_| { choose_playlist_source(&rc, "qq"); });
    head.pack_start(&iq, false, false, 0);
    let rc = crate::ui::app_ref();
    let inet = gtk::Button::with_label("导入网易云歌单"); inet.style_context().add_class("ghost");
    inet.connect_clicked(move |_| { choose_playlist_source(&rc, "netease"); });
    head.pack_start(&inet, false, false, 0);
    content.pack_start(&head, false, false, 0);

    if pls.is_empty() {
        let gate = gtk::Box::new(gtk::Orientation::Vertical, 10);
        gate.style_context().add_class("gate-box"); gate.set_valign(gtk::Align::Center);
        let i = gtk::Label::new(None); i.set_markup("<span size='42000'>🎶</span>");
        let l = gtk::Label::new(Some("还没有歌单")); l.style_context().add_class("section-title");
        let d = gtk::Label::new(Some("点击右上角「新建歌单」把喜欢的歌收进来，或导入 QQ 音乐 / 网易云歌单")); d.style_context().add_class("small"); d.style_context().add_class("dim"); d.set_line_wrap(true); d.set_max_width_chars(60); d.set_justify(gtk::Justification::Center);
        gate.pack_start(&i, false, false, 0); gate.pack_start(&l, false, false, 0); gate.pack_start(&d, false, false, 0);
        content.pack_start(&gate, true, true, 20);
        root.pack_start(&content, true, true, 0); root.show_all(); return;
    }

    let flow = gtk::FlowBox::new();
    flow.set_valign(gtk::Align::Start); flow.set_max_children_per_line(4); flow.set_min_children_per_line(2);
    flow.set_selection_mode(gtk::SelectionMode::None); flow.set_homogeneous(true);
    flow.set_column_spacing(14); flow.set_row_spacing(14);
    // 新建歌单卡片
    let nb = gtk::Button::new();
    nb.style_context().add_class("glass-card");
    let nbv = gtk::Box::new(gtk::Orientation::Vertical, 6);
    let plus = gtk::Label::new(None); plus.set_markup("<span size='30000' weight='300'>＋</span>");
    let nl = gtk::Label::new(Some("新建歌单")); nl.style_context().add_class("section-title");
    let nd = gtk::Label::new(Some("把喜欢的歌收进来")); nd.style_context().add_class("small"); nd.style_context().add_class("dim");
    nbv.set_valign(gtk::Align::Center); nbv.pack_start(&plus, false, false, 0); nbv.pack_start(&nl, false, false, 0); nbv.pack_start(&nd, false, false, 0);
    nb.add(&nbv); nb.set_valign(gtk::Align::Fill);
    let rc = crate::ui::app_ref();
    nb.connect_clicked(move |_| { show_new_playlist_dialog(&rc); });
    flow.add(&nb);

    for (index, p) in pls.iter().enumerate() {
        let card = gtk::Box::new(gtk::Orientation::Vertical, 8);
        card.style_context().add_class("panel-card");
        let top = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        let pic = crate::app::cover_button(p.cover.as_deref(), 148, &p.name);
        pic.set_size_request(148, 148);
        top.pack_start(&pic, false, false, 0);
        card.pack_start(&top, false, false, 0);
        let name = gtk::Label::new(Some(&p.name)); name.set_halign(gtk::Align::Start); name.set_ellipsize(gtk::pango::EllipsizeMode::End); name.set_max_width_chars(20);
        name.style_context().add_class("section-title");
        let meta_row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        let cnt = gtk::Label::new(Some(&format!("{} 首歌曲", p.track_count))); cnt.style_context().add_class("small"); cnt.style_context().add_class("dim");
        meta_row.pack_start(&cnt, false, false, 0);
        let src_tag = gtk::Label::new(Some(match p.source.as_str() { "qq" => "QQ 音乐", "netease" => "网易云", "kuwo" => "酷我", _ => "本地" }));
        src_tag.style_context().add_class("source-tag"); meta_row.pack_start(&src_tag, false, false, 0);
        let open_btn = gtk::Button::with_label("打开歌单"); open_btn.style_context().add_class("ghost");
        let rc = crate::ui::app_ref(); let pid = p.id;
        open_btn.connect_clicked(move |_| { rc.borrow_mut().open_playlist(pid); });
        let arrows = gtk::Box::new(gtk::Orientation::Horizontal, 4);
        let left_b = gtk::Button::with_label("←"); left_b.style_context().add_class("icon-btn"); left_b.set_sensitive(index > 0); left_b.set_tooltip_text(Some("前移歌单"));
        let pid = p.id;
        left_b.connect_clicked(move |_| { db::move_playlist(pid, -1); crate::ui::with_app(|a| a.rebuild_playlists_home()); });
        let right_b = gtk::Button::with_label("→"); right_b.style_context().add_class("icon-btn"); right_b.set_sensitive(index + 1 < pls.len()); right_b.set_tooltip_text(Some("后移歌单"));
        let pid = p.id;
        right_b.connect_clicked(move |_| { db::move_playlist(pid, 1); crate::ui::with_app(|a| a.rebuild_playlists_home()); });
        arrows.pack_start(&left_b, false, false, 0); arrows.pack_start(&open_btn, true, true, 0); arrows.pack_start(&right_b, false, false, 0);
        card.pack_start(&name, false, false, 0); card.pack_start(&meta_row, false, false, 0); card.pack_start(&arrows, false, false, 0);
        // 点击封面打开
        let rc = crate::ui::app_ref(); let pid = p.id;
        pic.connect_clicked(move |_| { rc.borrow_mut().open_playlist(pid); });
        flow.add(&card);
    }
    content.pack_start(&flow, false, false, 0);
    root.pack_start(&content, true, true, 0);
    root.show_all();
}

// ═══════════════════════ 我的歌单：详情 ═══════════════════════
pub fn build_playlist_detail(app: &mut App) {
    let Some(pid) = app.pl_current else { return; };
    let root = app.pl_detail_box.clone();
    for c in root.children() { root.remove(&c); }
    let pls = db::list_playlists();
    let Some(pl) = pls.iter().find(|p| p.id == pid).cloned() else { app.rebuild_playlists_home(); return; };
    let tracks = db::playlist_tracks(pid);
    let content = gtk::Box::new(gtk::Orientation::Vertical, 12);
    // 标题行
    let head = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    let back = gtk::Button::with_label("← 我的歌单"); back.style_context().add_class("ghost");
    back.connect_clicked(move |_| { crate::ui::with_app(|a| a.rebuild_playlists_home()); });
    head.pack_start(&back, false, false, 0);
    // 封面（点击选择）
    let cover_box = gtk::Overlay::new();
    let cover_btn = crate::app::cover_button(pl.cover.as_deref(), 92, &pl.name);
    cover_btn.set_tooltip_text(Some("点击更换歌单封面"));
    cover_box.add(&cover_btn);
    let cover_hint = gtk::Label::new(Some("换封面")); cover_hint.style_context().add_class("tiny");
    cover_box.add_overlay(&cover_hint); cover_box.set_overlay_pass_through(&cover_hint, true);
    head.pack_start(&cover_box, false, false, 0);
    let rc = crate::ui::app_ref(); let pid2 = pid;
    cover_btn.connect_clicked(move |w| { pick_playlist_cover(&rc, w, pid2); });
    let info = gtk::Box::new(gtk::Orientation::Vertical, 4); info.set_valign(gtk::Align::Center);
    let name_row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    let name_entry = gtk::Entry::new(); name_entry.set_text(&pl.name); name_entry.set_width_chars(24);
    let rename_btn = gtk::Button::with_label("重命名"); rename_btn.style_context().add_class("ghost");
    let rc = crate::ui::app_ref(); let pid3 = pid;
    let ne_for_rename = name_entry.clone();
    rename_btn.connect_clicked(move |_| {
        let name = ne_for_rename.text().trim().to_string();
        match db::rename_playlist(pid3, &name) { Ok(_) => { let mut a = rc.borrow_mut(); a.toast("歌单已重命名"); build_playlist_detail(&mut a); }, Err(e) => rc.borrow().toast(&e) }
    });
    let del_btn = gtk::Button::with_label("删除歌单"); del_btn.style_context().add_class("ghost");
    let rc = crate::ui::app_ref(); let name_for_del = pl.name.clone();
    del_btn.connect_clicked(move |w| {
        let rc2 = rc.clone(); let nm = name_for_del.clone();
        crate::dialogs::confirm(&rc, w, "删除歌单", &format!("确定删除歌单「{nm}」吗？歌单内的本地音频文件不会被删除。"), "删除", move || {
            let _ = db::delete_playlist(pid3); let mut a = rc2.borrow_mut(); a.toast("歌单已删除"); a.rebuild_playlists_home();
        });
    });
    name_row.pack_start(&name_entry, false, false, 0); name_row.pack_start(&rename_btn, false, false, 0); name_row.pack_start(&del_btn, false, false, 0);
    let cnt_label = gtk::Label::new(Some(&format!("{} 首歌曲", tracks.len()))); cnt_label.set_halign(gtk::Align::Start); cnt_label.style_context().add_class("small"); cnt_label.style_context().add_class("dim");
    let meta = gtk::Label::new(Some(match pl.source.as_str() { "qq" => "来源：QQ 音乐", "netease" => "来源：网易云音乐", "kuwo" => "来源：酷我音乐", _ => "来源：本地 / 手动添加" })); meta.set_halign(gtk::Align::Start); meta.style_context().add_class("small"); meta.style_context().add_class("dim");
    info.pack_start(&name_row, false, false, 0); info.pack_start(&cnt_label, false, false, 0); info.pack_start(&meta, false, false, 0);
    head.pack_start(&info, true, true, 0);
    content.pack_start(&head, false, false, 0);

    // 工具栏
    let bar = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let filter_entry = gtk::Entry::new(); filter_entry.set_placeholder_text(Some("在这个歌单里搜索歌曲 / 歌手")); filter_entry.set_text(&app.pl_filter); filter_entry.set_width_chars(26);
    bar.pack_start(&filter_entry, false, false, 0);
    let add_btn = gtk::Button::with_label("＋ 从本地添加"); add_btn.style_context().add_class("ghost");
    let rc = crate::ui::app_ref();
    add_btn.connect_clicked(move |_| { show_add_local_dialog(&rc, pid); });
    bar.pack_start(&add_btn, false, false, 0);
    let pending_count = tracks.iter().filter(|t| !t.downloaded).count();
    let dl_all = gtk::Button::with_label(&format!("⬇ 下载全部未下载（{pending_count}）")); dl_all.style_context().add_class("primary"); dl_all.set_sensitive(pending_count > 0);
    let rc = crate::ui::app_ref();
    dl_all.connect_clicked(move |_| { show_download_all_dialog(&rc, pid); });
    bar.pack_start(&dl_all, false, false, 0);
    let hint = gtk::Label::new(Some("歌曲行可用 ↑ ↓ 调整顺序")); hint.style_context().add_class("tiny"); hint.style_context().add_class("dim");
    bar.pack_end(&hint, false, false, 0);
    content.pack_start(&bar, false, false, 0);

    let list_box = gtk::Box::new(gtk::Orientation::Vertical, 4);
    content.pack_start(&list_box, false, false, 0);
    root.pack_start(&content, true, true, 0);

    // 过滤 + 渲染
    let render = {
        let rc = crate::ui::app_ref();
        move |filter: &str, a: &mut App| {
            for c in list_box.children() { list_box.remove(&c); }
            let f = filter.trim().to_lowercase();
            let all = db::playlist_tracks(pid);
            let shown: Vec<(usize, PlaylistTrack)> = all.iter().enumerate().filter(|(_, t)| f.is_empty() || format!("{} {}", t.title, t.artist).to_lowercase().contains(&f)).map(|(i, t)| (i, t.clone())).collect();
            if all.is_empty() {
                let b = gtk::Box::new(gtk::Orientation::Vertical, 8); b.set_valign(gtk::Align::Center);
                let i = gtk::Label::new(None); i.set_markup("<span size='36000'>🎵</span>");
                let t = gtk::Label::new(Some("这个歌单还是空的")); t.style_context().add_class("section-title");
                let d = gtk::Label::new(Some("点击「从本地添加」把歌曲放进来，或导入音乐平台歌单")); d.style_context().add_class("small"); d.style_context().add_class("dim");
                b.pack_start(&i, false, false, 0); b.pack_start(&t, false, false, 0); b.pack_start(&d, false, false, 0);
                list_box.pack_start(&b, true, true, 30); list_box.show_all(); return;
            }
            if shown.is_empty() {
                let t = gtk::Label::new(Some("没有匹配的歌曲")); t.style_context().add_class("section-title"); list_box.pack_start(&t, false, false, 24); list_box.show_all(); return;
            }
            let downloaded: Vec<PlayTrack> = all.iter().filter(|t| t.downloaded).map(pt_from_pl_track).collect();
            for (idx, t) in shown {
                let row = gtk::Box::new(gtk::Orientation::Horizontal, 8); row.style_context().add_class("row-card");
                let handle = gtk::Label::new(Some("⠿")); handle.style_context().add_class("dim"); handle.set_tooltip_text(Some("拖动/箭头排序")); row.pack_start(&handle, false, false, 0);
                let up = gtk::Button::with_label("↑"); up.style_context().add_class("icon-btn"); up.set_sensitive(idx > 0); up.set_tooltip_text(Some("上移"));
                let down = gtk::Button::with_label("↓"); down.style_context().add_class("icon-btn"); down.set_sensitive(idx + 1 < all.len()); down.set_tooltip_text(Some("下移"));
                { let rc = crate::ui::app_ref(); let cur_filter = filter.to_string();
                  up.connect_clicked(move |_| { db::move_playlist_track(pid, idx, idx - 1); { let mut a = rc.borrow_mut(); a.pl_filter = cur_filter.clone(); } build_playlist_detail(&mut rc.borrow_mut()); }); }
                { let rc = crate::ui::app_ref(); let cur_filter = filter.to_string();
                  down.connect_clicked(move |_| { db::move_playlist_track(pid, idx, idx + 1); { let mut a = rc.borrow_mut(); a.pl_filter = cur_filter.clone(); } build_playlist_detail(&mut rc.borrow_mut()); }); }
                row.pack_start(&up, false, false, 0); row.pack_start(&down, false, false, 0);
                // 播放 / 封面
                let cover_src = if t.downloaded { t.cover.clone() } else { t.cover.clone().filter(|c| Path::new(c).is_file()) };
                let play_btn = gtk::Button::new();
                if t.downloaded { play_btn.style_context().add_class("cover-frame");
                    if let Some(c) = &cover_src { if Path::new(c).is_file() { if let Ok(pb) = gdk_pixbuf::Pixbuf::from_file_at_scale(c, 44, 44, false) { play_btn.add(&gtk::Image::from_pixbuf(Some(&pb))); } } else { let l = gtk::Label::new(Some("▶")); play_btn.add(&l); } } else { let l = gtk::Label::new(Some("▶")); play_btn.add(&l); }
                    let rc = crate::ui::app_ref(); let cur = t.clone(); let dq = downloaded.clone();
                    play_btn.connect_clicked(move |_| {
                        let pt = pt_from_pl_track(&cur);
                        let i = dq.iter().position(|x| x.path == pt.path).unwrap_or(0);
                        let mut a = rc.borrow_mut();
                        a.play_queue = dq.clone(); a.play_index = Some(i);
                        crate::ui::play_queue_index(&mut a, i, true);
                    });
                } else {
                    play_btn.set_label("未下载"); play_btn.style_context().add_class("q-tag"); play_btn.set_sensitive(false);
                }
                row.pack_start(&play_btn, false, false, 0);
                let tv = gtk::Box::new(gtk::Orientation::Vertical, 2); tv.set_valign(gtk::Align::Center);
                let title = gtk::Label::new(Some(&t.title)); title.set_halign(gtk::Align::Start); title.set_ellipsize(gtk::pango::EllipsizeMode::End); title.set_max_width_chars(34);
                let artist = if t.artist.is_empty() { "未知歌手".to_string() } else { t.artist.clone() };
                let sub = gtk::Label::new(Some(&format!("{} · {}", artist, if t.downloaded { t.format.clone().unwrap_or_else(|| "本地".into()).to_uppercase() } else { format!("未下载 · {}", match t.source.as_str() { "netease" => "网易云", "kuwo" => "酷我音乐", _ => "QQ 音乐" }) })));
                sub.set_halign(gtk::Align::Start); sub.style_context().add_class("small"); sub.style_context().add_class("dim");
                tv.pack_start(&title, false, false, 0); tv.pack_start(&sub, false, false, 0);
                row.pack_start(&tv, true, true, 0);
                if t.downloaded && t.size > 0 { let sz = gtk::Label::new(Some(&fmt_size(t.size as u64))); sz.style_context().add_class("tiny"); sz.style_context().add_class("dim"); row.pack_start(&sz, false, false, 0); }
                // 单曲下载
                if !t.downloaded {
                    let db_btn = gtk::Button::with_label("⬇ 下载"); db_btn.style_context().add_class("ghost");
                    let rc = crate::ui::app_ref(); let tr = t.clone();
                    db_btn.connect_clicked(move |_| {
                        let song = song_from_pl_track(&tr);
                        let mut a = rc.borrow_mut();
                        a.enqueue_download(song, false);
                        a.toast("已加入下载队列");
                    });
                    row.pack_start(&db_btn, false, false, 0);
                }
                let rm = gtk::Button::with_label("✕"); rm.style_context().add_class("icon-btn"); rm.set_tooltip_text(Some("从歌单移除"));
                let rc = crate::ui::app_ref(); let tid = t.id;
                rm.connect_clicked(move |_| { db::remove_playlist_track(tid); build_playlist_detail(&mut rc.borrow_mut()); });
                row.pack_start(&rm, false, false, 0);
                list_box.pack_start(&row, false, false, 0);
            }
            list_box.show_all();
            a.pl_filter = filter.to_string();
        }
    };
    let render = Rc::new(render);
    let rf = filter_entry.clone();
    { let render = render.clone(); let rc = crate::ui::app_ref(); filter_entry.connect_changed(move |_| { let mut a = rc.borrow_mut(); render(&rf.text(), &mut a); }); }
    root.show_all();
    render("", app);
}

fn pt_from_pl_track(t: &PlaylistTrack) -> PlayTrack {
    if Path::new(&t.path).is_file() {
        let stem = Path::new(&t.path).file_stem().and_then(|s| s.to_str()).unwrap_or(&t.title);
        let (a, b) = stem.split_once(" - ").map(|(x, y)| (x.trim().to_string(), y.trim().to_string())).unwrap_or((t.artist.clone(), t.title.clone()));
        let cover = if t.cover.as_deref().map(|c| Path::new(c).is_file()).unwrap_or(false) { t.cover.clone() } else { library::find_cover(Path::new(&t.path)) };
        let lyric = if t.lyric.as_deref().map(|c| Path::new(c).is_file()).unwrap_or(false) { t.lyric.clone() } else { library::find_lyric(Path::new(&t.path)) };
        PlayTrack { path: t.path.clone(), title: b, artist: a, album: String::new(), cover, lyric, fmt: t.format.clone().unwrap_or_default(), source: t.source.clone() }
    } else {
        PlayTrack { path: t.path.clone(), title: t.title.clone(), artist: t.artist.clone(), album: String::new(), cover: t.cover.clone().filter(|c| Path::new(c).is_file()), lyric: None, fmt: t.format.clone().unwrap_or_default(), source: t.source.clone() }
    }
}
fn song_from_pl_track(t: &PlaylistTrack) -> Song {
    Song { mid: t.songmid.clone().unwrap_or_default(), name: t.title.clone(), subtitle: String::new(), interval: 0,
        singer: vec![Singer { mid: String::new(), name: if t.artist.is_empty() { "未知歌手".into() } else { t.artist.clone() } }],
        album: Album { mid: t.album_mid.clone().unwrap_or_default(), name: String::new(), pmid: String::new() },
        file: SongFile { media_mid: t.media_mid.clone().unwrap_or_default(), ..Default::default() },
        source: if t.source.is_empty() { "qq".into() } else { t.source.clone() },
        cover_url: t.cover.clone().filter(|c| c.starts_with("http")).unwrap_or_default() }
}

// ═══════════════════════ 设置 ═══════════════════════
fn card(title: &str, desc: &str) -> (gtk::Box, gtk::Box) {
    let outer = gtk::Box::new(gtk::Orientation::Vertical, 10);
    outer.style_context().add_class("panel-card");
    let h = gtk::Label::new(None); h.set_markup(&format!("<b>{}</b>", glib::markup_escape_text(title))); h.set_halign(gtk::Align::Start); h.style_context().add_class("section-title");
    outer.pack_start(&h, false, false, 0);
    if !desc.is_empty() { let d = gtk::Label::new(Some(desc)); d.set_halign(gtk::Align::Start); d.set_line_wrap(true); d.set_max_width_chars(78); d.style_context().add_class("small"); d.style_context().add_class("dim"); outer.pack_start(&d, false, false, 0); }
    let body = gtk::Box::new(gtk::Orientation::Vertical, 8);
    outer.pack_start(&body, false, false, 0);
    (outer, body)
}

pub fn build_settings(app: &mut App) {
    let root = app.settings_box.clone();
    for c in root.children() { root.remove(&c); }
    let content = gtk::Box::new(gtk::Orientation::Vertical, 14);
    let title = gtk::Label::new(Some("设置")); title.set_halign(gtk::Align::Start); title.style_context().add_class("page-title");
    let sub = gtk::Label::new(Some("下载与本地音乐共用同一个目录")); sub.set_halign(gtk::Align::Start); sub.style_context().add_class("small"); sub.style_context().add_class("dim");
    content.pack_start(&title, false, false, 0); content.pack_start(&sub, false, false, 0);

    // 1. 下载目录
    let (c1, b1) = card("📁 下载目录", "下载时会自动创建 music / covers / lyrics 子目录；更改目录后会把旧目录的文件复制迁移过去。");
    let row1 = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let dir_entry = gtk::Entry::new(); dir_entry.set_text(&app.settings.output_dir); dir_entry.set_hexpand(true);
    let browse = gtk::Button::with_label("浏览…"); browse.style_context().add_class("ghost");
    let save_dir = gtk::Button::with_label("保存"); save_dir.style_context().add_class("primary");
    row1.pack_start(&dir_entry, true, true, 0); row1.pack_start(&browse, false, false, 0); row1.pack_start(&save_dir, false, false, 0);
    let eff = gtk::Label::new(Some(&format!("当前生效: {}", app.settings.output_dir))); eff.set_halign(gtk::Align::Start); eff.style_context().add_class("tiny"); eff.style_context().add_class("dim"); eff.set_ellipsize(gtk::pango::EllipsizeMode::Middle);
    b1.pack_start(&row1, false, false, 0); b1.pack_start(&eff, false, false, 0);
    { let rc = crate::ui::app_ref(); let e = dir_entry.clone(); let w = app.window.clone();
        browse.connect_clicked(move |_| { choose_folder(&w, "选择下载目录", &e, |_| {}); });
        let e2 = dir_entry.clone(); let eff2 = eff.clone();
        save_dir.connect_clicked(move |_| {
            let newdir = e2.text().trim().to_string(); if newdir.is_empty() { rc.borrow().toast("目录不能为空"); return; }
            let old = rc.borrow().settings.output_dir.clone();
            if old != newdir {
                let old_p = Path::new(&old); let new_p = Path::new(&newdir);
                let mut migrated = 0;
                for sub in ["music", "covers", "lyrics"] {
                    let src = old_p.join(sub); let dst = new_p.join(sub);
                    if src.is_dir() { let _ = std::fs::create_dir_all(&dst); if let Ok(rd) = std::fs::read_dir(&src) { for e in rd.flatten() { let p = e.path(); if p.is_file() { let t = dst.join(e.file_name()); if !t.exists() && std::fs::copy(&p, &t).is_ok() { migrated += 1; } } } } }
                }
                let _ = std::fs::create_dir_all(new_p.join("music"));
                db::migrate_local_paths(&old, &newdir);
                { let mut a = rc.borrow_mut(); a.settings.output_dir = newdir.clone(); a.save_settings(); a.lib_sub.set_text(&newdir); a.reload_library(); a.rebuild_settings(); }
                eff2.set_text(&format!("当前生效: {newdir}"));
                rc.borrow().toast(&format!("下载目录已保存，迁移了 {migrated} 个文件"));
            } else { rc.borrow().toast("目录未变化"); }
        });
    }
    content.pack_start(&c1, false, false, 0);

    // 2. 同时下载数
    let (c2, b2) = card("⚡ 同时下载数", &format!("并行任务 {} 个 · 其余任务自动排队", app.settings.max_concurrent));
    let row2 = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    let scale2 = gtk::Scale::with_range(gtk::Orientation::Horizontal, 1.0, 10.0, 1.0);
    scale2.set_value(app.settings.max_concurrent as f64); scale2.set_draw_value(false); scale2.set_hexpand(true); scale2.set_digits(0);
    let val2 = gtk::Label::new(Some(&format!("并行任务 {} 个", app.settings.max_concurrent))); val2.set_width_chars(14); val2.set_halign(gtk::Align::Start);
    row2.pack_start(&scale2, true, true, 0); row2.pack_start(&val2, false, false, 0);
    b2.pack_start(&row2, false, false, 0);
    { let rc = crate::ui::app_ref(); let v = val2.clone(); scale2.connect_value_changed(move |s| { let n = s.value().round() as i32; v.set_text(&format!("并行任务 {n} 个")); { let mut a = rc.borrow_mut(); a.settings.max_concurrent = n; a.save_settings(); } rc.borrow_mut().pump_downloads(); }); }
    content.pack_start(&c2, false, false, 0);

    // 3. 重复歌曲检测
    let (c3, b3) = card("🗂 重复歌曲检测", "按「歌手 + 歌名」生成 SHA256 键识别重复歌曲（同一首歌不同音质也算重复），保留音质最高的一份。");
    let row3 = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let detect = gtk::Button::with_label("🔍 检测重复"); detect.style_context().add_class("ghost");
    let clean = gtk::Button::with_label("🧹 一键清理（保留最高音质）"); clean.style_context().add_class("ghost");
    let res3 = gtk::Label::new(Some("")); res3.set_halign(gtk::Align::Start); res3.set_line_wrap(true); res3.set_max_width_chars(72); res3.style_context().add_class("small");
    row3.pack_start(&detect, false, false, 0); row3.pack_start(&clean, false, false, 0);
    b3.pack_start(&row3, false, false, 0); b3.pack_start(&res3, false, false, 0);
    { let rc = crate::ui::app_ref(); let res = res3.clone();
        detect.connect_clicked(move |_| {
            { let a = rc.borrow(); let _ = a; }
            rc.borrow_mut().reload_library();
            let (groups, files, gs) = rc.borrow().local_duplicates_report();
            if groups == 0 { res.set_text("没有发现重复歌曲（同一首歌不同音质也算重复）"); }
            else {
                let mut lines: Vec<String> = gs.iter().map(|g| format!("• {}：{}", g.title, g.files.iter().map(|f| format!("{} {:.1}MB", f.fmt.to_uppercase(), f.size as f64 / 1048576.0)).collect::<Vec<_>>().join(" / "))).collect();
                lines.truncate(4);
                res.set_text(&format!("发现 {groups} 组重复（共 {files} 个文件）：\n{}", lines.join("\n")));
            }
        }); }
    { let rc = crate::ui::app_ref(); let res = res3.clone();
        clean.connect_clicked(move |_| { let msg = { let mut a = rc.borrow_mut(); a.reload_library(); library::cleanup_duplicates(&a.lib_tracks) }; res.set_text(&msg); rc.borrow_mut().reload_library(); rc.borrow().toast(&msg); }); }
    content.pack_start(&c3, false, false, 0);

    // 4. 界面背景图片
    let (c4, b4) = card("🖼 界面背景图片", "支持 jpg / png / webp；遮罩浓度与压暗会让背景更柔和，保证文字清晰。");
    let row4 = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let bg_preview = gtk::Label::new(Some(if app.settings.background_image.is_empty() { "还没有设置背景图片" } else { &app.settings.background_image }));
    bg_preview.set_halign(gtk::Align::Start); bg_preview.set_ellipsize(gtk::pango::EllipsizeMode::Middle); bg_preview.set_max_width_chars(52); bg_preview.style_context().add_class("small"); bg_preview.style_context().add_class("dim");
    let pick_bg = gtk::Button::with_label(if app.settings.background_image.is_empty() { "选择图片…" } else { "更换图片…" }); pick_bg.style_context().add_class("ghost");
    let clear_bg = gtk::Button::with_label("清除"); clear_bg.style_context().add_class("ghost"); clear_bg.set_sensitive(!app.settings.background_image.is_empty());
    row4.pack_start(&bg_preview, true, true, 0); row4.pack_start(&pick_bg, false, false, 0); row4.pack_start(&clear_bg, false, false, 0);
    b4.pack_start(&row4, false, false, 0);
    let fade_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let fade_l = gtk::Label::new(Some(&format!("遮罩浓度 {}%", app.settings.background_fade))); fade_l.set_width_chars(13); fade_l.set_halign(gtk::Align::Start); fade_l.style_context().add_class("small");
    let fade_s = gtk::Scale::with_range(gtk::Orientation::Horizontal, 0.0, 95.0, 1.0); fade_s.set_value(app.settings.background_fade as f64); fade_s.set_draw_value(false); fade_s.set_hexpand(true);
    fade_row.pack_start(&fade_l, false, false, 0); fade_row.pack_start(&fade_s, true, true, 0); b4.pack_start(&fade_row, false, false, 0);
    let dim_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let dim_l = gtk::Label::new(Some(&format!("背景压暗 {}%", app.settings.background_dim))); dim_l.set_width_chars(13); dim_l.set_halign(gtk::Align::Start); dim_l.style_context().add_class("small");
    let dim_s = gtk::Scale::with_range(gtk::Orientation::Horizontal, 0.0, 85.0, 1.0); dim_s.set_value(app.settings.background_dim as f64); dim_s.set_draw_value(false); dim_s.set_hexpand(true);
    dim_row.pack_start(&dim_l, false, false, 0); dim_row.pack_start(&dim_s, true, true, 0); b4.pack_start(&dim_row, false, false, 0);
    {
        let rc = crate::ui::app_ref(); let w = app.window.clone(); let prev = bg_preview.clone(); let pb = pick_bg.clone(); let cb = clear_bg.clone();
        let rc_clear = rc.clone();
        pick_bg.connect_clicked(move |_| {
            let rc3 = rc.clone(); let prev2 = prev.clone(); let pb2 = pb.clone(); let cb2 = cb.clone();
            let start = Path::new(&rc.borrow().settings.background_image).parent().map(|p| p.to_path_buf());
            choose_image(&w, "选择界面背景图片", start, move |path| {
                let p_show = path.clone();
                { let mut a = rc3.borrow_mut(); a.settings.background_image = path; a.save_settings(); a.apply_bg_css(); }
                prev2.set_text(&p_show); pb2.set_label("更换图片…"); cb2.set_sensitive(true);
            });
        });
        clear_bg.connect_clicked(move |_| { let mut a = rc_clear.borrow_mut(); a.settings.background_image.clear(); a.apply_bg_css(); a.save_settings(); a.rebuild_settings(); a.toast("已清除背景图片"); });
    }
    { let rc = crate::ui::app_ref(); let l = fade_l.clone(); fade_s.connect_value_changed(move |s| { let v = s.value().round() as i32; l.set_text(&format!("遮罩浓度 {v}%")); let mut a = rc.borrow_mut(); a.settings.background_fade = v; a.apply_bg_css(); a.save_settings(); }); }
    { let rc = crate::ui::app_ref(); let l = dim_l.clone(); dim_s.connect_value_changed(move |s| { let v = s.value().round() as i32; l.set_text(&format!("背景压暗 {v}%")); let mut a = rc.borrow_mut(); a.settings.background_dim = v; a.apply_bg_css(); a.save_settings(); }); }
    content.pack_start(&c4, false, false, 0);

    // 5. 文字明暗
    let (c5, b5) = card("🔤 文字明暗", "0 偏浅（适合深色主题）/ 100 偏深，切换主题时自动重置为合适值。");
    let ink_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let ink_l = gtk::Label::new(Some(&format!("文字明暗 {}", app.settings.background_ink))); ink_l.set_width_chars(13); ink_l.set_halign(gtk::Align::Start); ink_l.style_context().add_class("small");
    let ink_s = gtk::Scale::with_range(gtk::Orientation::Horizontal, 0.0, 100.0, 1.0); ink_s.set_value(app.settings.background_ink.max(0) as f64); ink_s.set_draw_value(false); ink_s.set_hexpand(true);
    ink_row.pack_start(&ink_l, false, false, 0); ink_row.pack_start(&ink_s, true, true, 0); b5.pack_start(&ink_row, false, false, 0);
    { let rc = crate::ui::app_ref(); let l = ink_l.clone(); ink_s.connect_value_changed(move |s| { let v = s.value().round() as i32; l.set_text(&format!("文字明暗 {v}")); let mut a = rc.borrow_mut(); a.settings.background_ink = v; a.save_settings(); }); }
    content.pack_start(&c5, false, false, 0);

    // 6. 默认下载音质
    let (c6, b6) = card("🎚 默认下载音质", "QQ 音乐：SQ 无损（加密 QMC2 自动解密）/ HQ 320k OGG / 标准 192k OGG；下载时不可用会自动降级到更低档位。");
    let qrow = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    for (code, title, hint) in [(0, "FLAC", "SQ 无损品质 · 加密 QMC2 自动解密"), (1, "320K", "HQ 高品质 320k OGG"), (2, "192K", "标准品质 192k OGG")] {
        let b = gtk::Button::new(); b.set_hexpand(true);
        b.style_context().add_class(if app.settings.quality == code { "glass-card" } else { "glass-sub" });
        let vb = gtk::Box::new(gtk::Orientation::Vertical, 4);
        let t = gtk::Label::new(None); t.set_markup(&format!("<b>{}</b>{}", title, if app.settings.quality == code { "  ✓" } else { "" })); t.style_context().add_class("section-title");
        let h = gtk::Label::new(Some(hint)); h.style_context().add_class("tiny"); h.style_context().add_class("dim"); h.set_line_wrap(true);
        vb.pack_start(&t, false, false, 0); vb.pack_start(&h, false, false, 0); b.add(&vb);
        let rc = crate::ui::app_ref();
        b.connect_clicked(move |_| { { let mut a = rc.borrow_mut(); a.settings.quality = code; a.save_settings(); a.rebuild_settings(); } rc.borrow().toast(&format!("默认下载音质已设为 {title}")); });
        qrow.pack_start(&b, true, true, 0);
    }
    b6.pack_start(&qrow, false, false, 0);
    let sw_row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    let sw_l = gtk::Label::new(Some("🖼 保存封面图片")); sw_l.style_context().add_class("small");
    let sw = gtk::Switch::new(); sw.set_active(app.settings.save_cover); sw.set_halign(gtk::Align::Start);
    sw_row.pack_start(&sw_l, false, false, 0); sw_row.pack_start(&sw, false, false, 0);
    b6.pack_start(&sw_row, false, false, 0);
    { let rc = crate::ui::app_ref(); sw.connect_state_set(move |_, active| { let mut a = rc.borrow_mut(); a.settings.save_cover = active; a.save_settings(); glib::Propagation::Proceed }); }
    content.pack_start(&c6, false, false, 0);

    // 7. 关于
    let (c7, b7) = card("关于", "");
    let about_row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    let logo = gtk::Label::new(None); logo.set_markup("<span size='32000'>🍊</span>");
    let av = gtk::Box::new(gtk::Orientation::Vertical, 2);
    let an = gtk::Label::new(None); an.set_markup("<b>柚见音乐（youjmusic）</b>"); an.set_halign(gtk::Align::Start);
    let ad = gtk::Label::new(Some("开源免费的本地音乐下载与播放器 · Linux 纯 Rust 原生重做版（GTK3 + rodio + SQLite）\nQQ 音乐 / 网易云音乐双源搜索 · QMC2 解密 · 本地音乐库 · 歌单 · 纯 Rust 播放器")); ad.set_halign(gtk::Align::Start); ad.set_line_wrap(true); ad.set_max_width_chars(64); ad.style_context().add_class("small"); ad.style_context().add_class("dim");
    av.pack_start(&an, false, false, 0); av.pack_start(&ad, false, false, 0);
    about_row.pack_start(&logo, false, false, 0); about_row.pack_start(&av, true, true, 0);
    b7.pack_start(&about_row, false, false, 0);
    let ver = gtk::Label::new(Some("界面版本：youjmusic-native 0.2.0 · 合并 lx-music-native / ttplayer-native")); ver.set_halign(gtk::Align::Start); ver.style_context().add_class("tiny"); ver.style_context().add_class("dim");
    b7.pack_start(&ver, false, false, 0);
    content.pack_start(&c7, false, false, 0);

    // 重新渲染时保留名称输入：把当前歌单名放回 app
    let _ = &app.pl_name;
    root.pack_start(&content, false, false, 0);
    root.show_all();
}

// ═══════════════════════ 通用文件选择 ═══════════════════════
pub fn choose_folder(parent: &gtk::ApplicationWindow, title: &str, entry: &gtk::Entry, on_done: impl Fn(String) + 'static + Clone) {
    let dlg = gtk::FileChooserDialog::new(Some(title), Some(parent), gtk::FileChooserAction::SelectFolder);
    dlg.add_button("取消", gtk::ResponseType::Cancel); dlg.add_button("选择", gtk::ResponseType::Accept);
    dlg.set_default_size(760, 540);
    if let Some(h) = std::env::var_os("HOME") { dlg.set_current_folder(h); }
    let e = entry.clone();
    dlg.connect_response(move |d, resp| {
        if resp == gtk::ResponseType::Accept {
            if let Some(f) = d.file() { if let Some(p) = f.path() { let s = p.to_string_lossy().to_string(); e.set_text(&s); (on_done)(s); } }
        }
        d.close();
    });
    dlg.show_all();
}
pub fn choose_image(parent: &gtk::ApplicationWindow, title: &str, start: Option<std::path::PathBuf>, on_done: impl Fn(String) + 'static + Clone) {
    let dlg = gtk::FileChooserDialog::new(Some(title), Some(parent), gtk::FileChooserAction::Open);
    dlg.add_button("取消", gtk::ResponseType::Cancel); dlg.add_button("选择", gtk::ResponseType::Accept);
    dlg.set_default_size(760, 540);
    let f = gtk::FileFilter::new(); f.set_name(Some("图片 (*.jpg, *.png, *.webp)")); f.add_mime_type("image/*"); f.add_pattern("*.jpg"); f.add_pattern("*.jpeg"); f.add_pattern("*.png"); f.add_pattern("*.webp"); dlg.add_filter(f.clone());
    if let Some(h) = std::env::var_os("HOME") { dlg.set_current_folder(start.unwrap_or_else(|| std::path::PathBuf::from(h))); }
    dlg.connect_response(move |d, resp| {
        if resp == gtk::ResponseType::Accept { if let Some(f) = d.file() { if let Some(p) = f.path() { (on_done)(p.to_string_lossy().to_string()); } } }
        d.close();
    });
    dlg.show_all();
}

// ═══════════════════════ 歌单对话框 ═══════════════════════
pub fn show_new_playlist_dialog(rc: &SharedApp) {
    let parent = rc.borrow().window.clone();
    let dlg = gtk::Dialog::with_buttons(Some("新建歌单"), Some(&parent), gtk::DialogFlags::MODAL | gtk::DialogFlags::DESTROY_WITH_PARENT, &[("取消", gtk::ResponseType::Cancel), ("创建", gtk::ResponseType::Accept)]);
    dlg.set_default_size(420, -1);
    let area = dlg.content_area(); let vb = gtk::Box::new(gtk::Orientation::Vertical, 10); vb.set_border_width(18);
    let l = gtk::Label::new(Some("给歌单起个名字")); l.set_halign(gtk::Align::Start); l.style_context().add_class("small"); l.style_context().add_class("dim");
    let e = gtk::Entry::new(); e.set_placeholder_text(Some("例如：深夜循环")); e.set_activates_default(true);
    vb.pack_start(&l, false, false, 0); vb.pack_start(&e, false, false, 0); area.pack_start(&vb, true, true, 0);
    dlg.set_default_response(gtk::ResponseType::Accept);
    let rc2 = rc.clone(); let e2 = e.clone();
    dlg.connect_response(move |d, resp| {
        if resp == gtk::ResponseType::Accept {
            let name = e2.text().trim().to_string();
            match db::create_playlist(&name) { Ok(pid) => { d.close(); let mut a = rc2.borrow_mut(); a.toast(&format!("已创建歌单「{name}」")); a.open_playlist(pid); }, Err(err) => { rc2.borrow().toast(&err); } }
        } else { d.close(); }
    });
    dlg.show_all();
}

pub fn pick_playlist_cover(rc: &SharedApp, parent_widget: &impl IsA<gtk::Widget>, pid: i64) {
    let parent = rc.borrow().window.clone();
    let dlg = gtk::FileChooserDialog::new(Some("选择歌单封面"), Some(&parent), gtk::FileChooserAction::Open);
    dlg.add_button("取消", gtk::ResponseType::Cancel); dlg.add_button("选择", gtk::ResponseType::Accept); dlg.set_default_size(760, 540);
    let f = gtk::FileFilter::new(); f.set_name(Some("图片 (*.jpg, *.png, *.webp)")); f.add_mime_type("image/*"); f.add_pattern("*.jpg"); f.add_pattern("*.jpeg"); f.add_pattern("*.png"); f.add_pattern("*.webp"); dlg.add_filter(f.clone());
    if let Some(h) = std::env::var_os("HOME") { dlg.set_current_folder(h); }
    let rc2 = rc.clone();
    dlg.connect_response(move |d, resp| {
        if resp == gtk::ResponseType::Accept { if let Some(path) = d.file().and_then(|f| f.path()) {
            let src = path.to_string_lossy().to_string();
            d.close();
            let out = { let a = rc2.borrow(); let dir = Path::new(&a.settings.output_dir).join("covers"); let _ = std::fs::create_dir_all(&dir); dir.join(format!("_playlist_{pid}_{}.jpg", db::now_ms())) };
            if std::fs::copy(&src, &out).is_ok() { let osp = out.to_string_lossy().to_string(); db::set_playlist_cover(pid, Some(&osp)); let mut a = rc2.borrow_mut(); a.toast("歌单封面已更新"); build_playlist_detail(&mut a); }
            return;
        } }
        d.close();
    });
    dlg.show_all();
    let _ = parent_widget;
}

pub fn choose_playlist_source(rc: &SharedApp, source: &str) {
    let (logged, qq_auth, qq_uin, ne_mu, ne_uid) = {
        let a = rc.borrow();
        (if source == "qq" { a.qq_active() } else { a.ne_active() }, a.qq_login.authst.clone(), a.qq_login.uin.clone(), a.ne_login.music_u.clone(), a.ne_login.user_id)
    };
    if !logged { rc.borrow().toast(if source == "qq" { "需要先登录 QQ 音乐（点击左下角登录卡片）" } else { "需要先登录网易云音乐（点击左下角登录卡片）" }); return; }
    rc.borrow().toast(if source == "qq" { "正在读取 QQ 音乐歌单…" } else { "正在读取网易云歌单…" });
    let qq_auth = if qq_auth.is_empty() { std::env::var("YOUZI_QQ_AUTHST").unwrap_or_default() } else { qq_auth };
    let qq_uin = if qq_uin.is_empty() { std::env::var("YOUZI_QQ_UIN").unwrap_or_default() } else { qq_uin };
    let ne_mu = if ne_mu.is_empty() { std::env::var("YOUZI_NE_MUSIC_U").unwrap_or_default() } else { ne_mu };
    let ne_uid = if ne_uid == 0 { std::env::var("YOUZI_NE_UID").ok().and_then(|s| s.parse().ok()).unwrap_or(0) } else { ne_uid };
    let src = source.to_string();
    let tx = crate::ui::bg_sender();
    std::thread::spawn(move || {
        let res: Result<Vec<(String, String, String, i64, String)>, String> = if src == "qq" {
            net::qq_my_playlists(&qq_auth, &qq_uin).map(|v| v.into_iter().map(|p| (p.id, p.name, p.cover, p.song_count, p.kind)).collect())
        } else {
            net::ne_user_playlists(&ne_mu, ne_uid).map(|v| v.into_iter().map(|p| (p.id, p.name, p.cover, p.song_count, p.kind)).collect())
        };
        let _ = tx.send(crate::app::BgEvent::PlaylistsLoaded { source: src, result: res });
    });
}

pub fn show_import_list_dialog(rc: &SharedApp, source: &str, list: Vec<(String, String, String, i64, String)>) {
    let parent = rc.borrow().window.clone();
    let title = if source == "qq" { "导入 QQ 音乐歌单" } else { "导入网易云歌单" };
    let dlg = gtk::Dialog::with_buttons(Some(title), Some(&parent), gtk::DialogFlags::MODAL | gtk::DialogFlags::DESTROY_WITH_PARENT, &[("关闭", gtk::ResponseType::Close)]);
    dlg.set_default_size(560, 600);
    let area = dlg.content_area(); let vb = gtk::Box::new(gtk::Orientation::Vertical, 8); vb.set_border_width(14);
    let note = gtk::Label::new(Some(&format!("共 {} 个歌单，点击「导入」创建到我的歌单", list.len()))); note.set_halign(gtk::Align::Start); note.style_context().add_class("small"); note.style_context().add_class("dim"); vb.pack_start(&note, false, false, 0);
    let sw = gtk::ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE); sw.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic); sw.set_vexpand(true);
    let lb = gtk::Box::new(gtk::Orientation::Vertical, 4);
    if list.is_empty() { let l = gtk::Label::new(Some("没有可用歌单")); l.style_context().add_class("dim"); lb.pack_start(&l, false, false, 20); }
    for (id, name, cover, count, kind) in list {
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 10); row.style_context().add_class("glass-sub");
        let cv = crate::app::cover_button(Some(&cover), 42, &name);
        let tv = gtk::Box::new(gtk::Orientation::Vertical, 2); tv.set_valign(gtk::Align::Center);
        let nl = gtk::Label::new(Some(&name)); nl.set_halign(gtk::Align::Start); nl.set_ellipsize(gtk::pango::EllipsizeMode::End); nl.set_max_width_chars(26);
        let meta = gtk::Label::new(Some(&format!("{} 首 · {} · {}", count, if kind == "created" { "创建" } else { "收藏" }, if source == "qq" { "QQ 音乐" } else { "网易云" }))); meta.set_halign(gtk::Align::Start); meta.style_context().add_class("tiny"); meta.style_context().add_class("dim");
        tv.pack_start(&nl, false, false, 0); tv.pack_start(&meta, false, false, 0);
        row.pack_start(&cv, false, false, 0); row.pack_start(&tv, true, true, 0);
        let btn = gtk::Button::with_label("导入"); btn.style_context().add_class("primary");
        let rc2 = rc.clone(); let src2 = source.to_string(); let nm = name.clone(); let cov = cover.clone();
        let dlg_b = dlg.clone();
        btn.connect_clicked(move |_| { dlg_b.close(); import_playlist_songs(&rc2, &src2, &id, &nm, &cov, count); });
        row.pack_start(&btn, false, false, 0);
        lb.pack_start(&row, false, false, 0);
    }
    sw.add(&lb); vb.pack_start(&sw, true, true, 0); area.pack_start(&vb, true, true, 0);
    dlg.connect_response(move |d, _| d.close());
    dlg.show_all();
}

fn import_playlist_songs(rc: &SharedApp, source: &str, pl_id: &str, name: &str, cover_url: &str, count: i64) {
    let pid = match db::create_playlist(name) { Ok(p) => p, Err(e) => { rc.borrow().toast(&e); return; } };
    if let Ok(c) = db::open() { let _ = c.execute("UPDATE playlist SET source = ?1 WHERE id = ?2", rusqlite::params![source, pid]); }
    rc.borrow().toast(&format!("正在导入「{name}」（约 {count} 首）…"));
    let (qq_auth, qq_uin, ne_mu, out_dir) = { let a = rc.borrow(); (a.qq_login.authst.clone(), a.qq_login.uin.clone(), a.ne_login.music_u.clone(), a.settings.output_dir.clone()) };
    let qq_auth = if qq_auth.is_empty() { std::env::var("YOUZI_QQ_AUTHST").unwrap_or_default() } else { qq_auth };
    let qq_uin = if qq_uin.is_empty() { std::env::var("YOUZI_QQ_UIN").unwrap_or_default() } else { qq_uin };
    let ne_mu = if ne_mu.is_empty() { std::env::var("YOUZI_NE_MUSIC_U").unwrap_or_default() } else { ne_mu };
    let src = source.to_string(); let id_s = pl_id.to_string(); let cover_s = cover_url.to_string(); let name_s = name.to_string();
    let tx = crate::ui::bg_sender();
    std::thread::spawn(move || {
        let mut saved_cover = String::new();
        if !cover_s.is_empty() {
            let cd = Path::new(&out_dir).join("covers"); let _ = std::fs::create_dir_all(&cd);
            let target = cd.join(format!("_playlist_{pid}.jpg"));
            if let Ok(b) = net::fetch_bytes(&cover_s, "Mozilla/5.0", if src == "qq" { "https://y.qq.com/" } else { "https://music.163.com/" }) {
                if !b.is_empty() && std::fs::write(&target, b).is_ok() { saved_cover = target.to_string_lossy().to_string(); }
            }
        }
        let res: Result<Vec<Song>, String> = if src == "qq" {
            net::qq_playlist_songs(&id_s, &qq_auth, &qq_uin).map(|(_n, s)| s)
        } else {
            net::ne_playlist_songs(&ne_mu, &id_s).map(|(_n, _c, s)| s)
        };
        let _ = tx.send(crate::app::BgEvent::ImportDone { pid, name: name_s, saved_cover, source: src, result: res });
    });
}

pub fn show_download_all_dialog(rc: &SharedApp, pid: i64) {
    let parent = rc.borrow().window.clone();
    let source = { db::list_playlists().iter().find(|p| p.id == pid).map(|p| p.source.clone()).unwrap_or_default() };
    let is_ne = source == "netease";
    let dlg = gtk::Dialog::with_buttons(Some("选择下载音质"), Some(&parent), gtk::DialogFlags::MODAL | gtk::DialogFlags::DESTROY_WITH_PARENT, &[("取消", gtk::ResponseType::Cancel), ("开始下载", gtk::ResponseType::Accept)]);
    dlg.set_default_size(430, -1);
    let area = dlg.content_area(); let vb = gtk::Box::new(gtk::Orientation::Vertical, 8); vb.set_border_width(18);
    let l = gtk::Label::new(Some("未下载的歌曲将按所选音质加入下载队列（不可用时自动降级）")); l.set_line_wrap(true); l.set_max_width_chars(42); l.set_halign(gtk::Align::Start); l.style_context().add_class("small"); l.style_context().add_class("dim"); vb.pack_start(&l, false, false, 0);
    let combo = gtk::ComboBoxText::new();
    let opts: Vec<(&str, i32)> = if is_ne { vec![("高清臻音", 4), ("高解析度无损 HiRes", 3), ("无损 FLAC", 2), ("极高 320K", 1), ("标准 128K", 0)] } else { vec![("SQ 无损品质（FLAC）", 0), ("HQ 高品质（320k OGG）", 1), ("标准品质（192k OGG）", 2)] };
    for (i, (n, _)) in opts.iter().enumerate() { combo.append(Some(&i.to_string()), n); }
    combo.set_active(Some(if is_ne { 3 } else { 0 }));
    vb.pack_start(&combo, false, false, 0); area.pack_start(&vb, true, true, 0); dlg.set_default_response(gtk::ResponseType::Accept);
    let rc2 = rc.clone();
    dlg.connect_response(move |d, resp| {
        if resp == gtk::ResponseType::Accept {
            let idx = combo.active().unwrap_or(0) as usize; let q = opts.get(idx).map(|x| x.1).unwrap_or(1);
            d.close();
            let tracks = db::playlist_tracks(pid);
            let mut queued = 0usize;
            let mut a = rc2.borrow_mut();
            if is_ne { a.search_quality_ne = q; } else { a.search_quality_qq = q; }
            for t in tracks.into_iter().filter(|t| !t.downloaded) {
                if t.songmid.as_deref().unwrap_or("").is_empty() { continue; }
                let song = song_from_pl_track(&t);
                a.enqueue_download(song, false);
                queued += 1;
            }
            a.toast(&format!("已加入队列 {queued} 首"));
        } else { d.close(); }
    });
    dlg.show_all();
}

pub fn show_add_local_dialog(rc: &SharedApp, pid: i64) {
    let parent = rc.borrow().window.clone();
    let tracks = { rc.borrow().lib_tracks.clone() };
    let dlg = gtk::Dialog::with_buttons(Some("从本地音乐添加歌曲"), Some(&parent), gtk::DialogFlags::MODAL | gtk::DialogFlags::DESTROY_WITH_PARENT, &[("完成", gtk::ResponseType::Close)]);
    dlg.set_default_size(560, 580);
    let area = dlg.content_area(); let vb = gtk::Box::new(gtk::Orientation::Vertical, 8); vb.set_border_width(14);
    let note = gtk::Label::new(Some(&format!("本地音乐共 {} 首，点击「添加」加入歌单", tracks.len()))); note.set_halign(gtk::Align::Start); note.style_context().add_class("small"); note.style_context().add_class("dim"); vb.pack_start(&note, false, false, 0);
    let sw = gtk::ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE); sw.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic); sw.set_vexpand(true);
    let lb = gtk::Box::new(gtk::Orientation::Vertical, 4);
    if tracks.is_empty() { let l = gtk::Label::new(Some("本地音乐为空，请先下载歌曲或刷新本地音乐")); l.style_context().add_class("dim"); lb.pack_start(&l, false, false, 20); }
    for t in tracks {
        let (artist, title) = library::track_title_artist(&t.path, &t.name, "");
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 8); row.style_context().add_class("glass-sub");
        let info = gtk::Label::new(Some(&format!("{} - {}  [{}]", if artist.is_empty() { "未知歌手" } else { &artist }, title, t.ext.to_uppercase()))); info.set_halign(gtk::Align::Start); info.set_ellipsize(gtk::pango::EllipsizeMode::Middle); info.set_hexpand(true);
        let btn = gtk::Button::with_label("添加"); btn.style_context().add_class("ghost");
        let rc2 = rc.clone(); let tr = t.clone(); let b2 = btn.clone();
        btn.connect_clicked(move |_| {
            match db::add_local_to_playlist(pid, &tr) { Ok(_) => { b2.set_label("已添加"); b2.set_sensitive(false); crate::ui::with_app(|a| a.toast("已加入歌单")); }, Err(e) => rc2.borrow().toast(&e) }
        });
        row.pack_start(&info, true, true, 0); row.pack_start(&btn, false, false, 0);
        lb.pack_start(&row, false, false, 0);
    }
    sw.add(&lb); vb.pack_start(&sw, true, true, 0); area.pack_start(&vb, true, true, 0);
    dlg.connect_response(move |d, _| { d.close(); crate::ui::with_app(|a| { if a.current_page == "playlist" && a.pl_current.is_some() { build_playlist_detail(a); } }); });
    dlg.show_all();
}

// 供主题切换后刷新设置页用（未直接使用但保留接口）
pub fn theme_swatch_css(p: &theme::Palette) -> String { format!("background-image: linear-gradient(135deg, {}, {}); border-radius: 8px;", p.brand_grad_a, p.brand_grad_b) }