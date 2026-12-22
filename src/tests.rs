use crate::bili::qenc;
use crate::cloud139::{go_escape, sign};
use crate::danmaku::{ass_color, ass_time, elems_to_ass, parse_danmaku_protobuf};
use crate::model::*;
use crate::nfo::{episode_nfo, movie_nfo, sanitize, VideoInfo};
use crate::qrcode::QrCode;

#[test]
fn model_schema_counts() {
    let schema = schema();
    assert_eq!(schema.len(), 19, "19 个设置分组");
    let total: usize = schema.iter().map(|g| g.fields.len()).sum();
    assert_eq!(total, 185, "185 项设置字段");
    let st = AppState::default();
    assert!(st.b("nfo_enabled"));
    assert!(!st.b("mobile139_enabled"));
    assert_eq!(st.queues.deletions.len(), 0);
    assert_eq!(st.sources.len(), 0);
}

#[test]
fn source_reldir_and_keyword_match() {
    let st = AppState::default();
    let mut s = Source::new(1, "submission", "测试UP", "2");
    let rel = s.rel_dir(&st.settings);
    assert!(rel.starts_with("/Downloads/"), "rel_dir = {}", rel);
    assert_eq!(clean_rel("//a//b/"), "/a/b");
    assert_eq!(clean_rel(""), "");
    assert!(keyword_match(&s, "任意标题"));
    s.keyword_filters = "教程,评测".into();
    assert!(keyword_match(&s, "这是一个教程视频"));
    assert!(!keyword_match(&s, "无关内容"));
    s.blacklist_keywords = "广告".into();
    assert!(!keyword_match(&s, "教程视频 含广告"));
    s.cloud_dir = "MyVault/Videos".into();
    assert_eq!(s.rel_dir(&st.settings), "/MyVault/Videos");
}

#[test]
fn cloud139_sign_vectors() {
    let s = sign("{\"catalogID\":\"/\",\"a\":\"b\"}", "2026-12-22 08:00:00", "abcdefghijklmnop");
    assert_eq!(s, "F84F8106E8531A5D9FDDA0D043E0D8E3");
    assert_eq!(go_escape("a b/c"), "a%20b%2Fc");
    assert_eq!(qenc("测试"), "%E6%B5%8B%E8%AF%95");
}

#[test]
fn danmaku_protobuf_and_ass() {
    fn varint(mut v: u64) -> Vec<u8> { let mut out = vec![]; loop { let mut b = (v & 0x7f) as u8; v >>= 7; if v != 0 { b |= 0x80; } out.push(b); if v == 0 { break; } } out }
    fn fv(field: u64, v: u64) -> Vec<u8> { let mut o = varint(field << 3); o.extend(varint(v)); o }
    fn fb(field: u64, b: &[u8]) -> Vec<u8> { let mut o = varint((field << 3) | 2); o.extend(varint(b.len() as u64)); o.extend_from_slice(b); o }
    let mut elem = vec![];
    elem.extend(fv(2, 12000)); elem.extend(fv(3, 1)); elem.extend(fv(4, 25)); elem.extend(fv(5, 16711680));
    elem.extend(fb(7, "hello 弹幕".as_bytes())); elem.extend(fv(8, 1700000000)); elem.extend(fv(11, 0));
    let mut buf = vec![]; buf.extend(fb(1, &elem));
    let got = parse_danmaku_protobuf(&buf);
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].progress, 12000);
    assert_eq!(got[0].mode, 1);
    assert_eq!(got[0].fontsize, 25);
    assert_eq!(got[0].color, 16711680);
    assert_eq!(got[0].content, "hello 弹幕");
    assert_eq!(ass_time(3723004), "1:02:03.00");
    assert_eq!(ass_color(0x00ff00), "00ff00");
    let ass = elems_to_ass(&got, "测试视频", 1920, 1080, &AppState::default());
    assert!(ass.contains("[Script Info]"));
    assert!(ass.contains("Dialogue:"));
    assert!(ass.contains("hello 弹幕"));
}

#[test]
fn nfo_generation() {
    let st = AppState::default();
    let mut info = VideoInfo::default();
    info.id = "BV1xx411c7mD".into(); info.title = "测试<b>粗体</b>&标题".into(); info.original_title = "orig".into();
    info.uploader = "测试UP".into(); info.uploader_id = "2".into(); info.upload_date = "20261222".into();
    info.description = "简介 line1\nline2".into(); info.duration = 125; info.view_count = 1000; info.like_count = 50;
    info.thumbnail = "https://example.com/cover.jpg".into(); info.tags = vec!["测试".into(), "教程".into()];
    let m = movie_nfo(&info, &st);
    assert!(m.contains("<movie>"));
    assert!(m.contains("<title>"));
    assert!(m.contains("测试粗体&amp;标题"), "nfo title: {}", m);
    assert!(!m.contains("<b>"));
    assert!(m.contains("<runtime>2</runtime>"));
    let e = episode_nfo(&info, 1, 3, &st);
    assert!(e.contains("<episodedetails>"));
    assert!(e.contains("<episode>3</episode>"));
    assert!(e.contains("<season>1</season>"));
    assert_eq!(sanitize("a\u{0001}b"), "ab");
}

#[test]
fn qr_encoder_basic() {
    let q = QrCode::encode_text("https://example.com/login?sid=0123456789abcdef&vid=xyz").expect("qr");
    assert!(q.size >= 21);
    assert_eq!(q.modules.len(), q.size);
    assert_eq!(q.modules[0].len(), q.size);
    // top-left finder pattern
    assert!(q.modules[0][0]); assert!(q.modules[0][6]); assert!(!q.modules[1][1]); assert!(q.modules[3][3]);
    // top-right & bottom-left finders
    assert!(q.modules[0][q.size - 1]); assert!(q.modules[q.size - 1][0]);
    let short = QrCode::encode_text("hi").unwrap();
    assert_eq!(short.size, 21, "version 1 for short text");
    assert!(QrCode::encode_text(&"x".repeat(400)).is_none());
    // deterministic
    let q2 = QrCode::encode_text("https://example.com/login?sid=0123456789abcdef&vid=xyz").unwrap();
    assert_eq!(q.modules, q2.modules);
}
