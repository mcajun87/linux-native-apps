use crate::engine;
use crate::events::BgEvent;
use crate::export::{self, LinkEntry};
use crate::model::*;
use crate::rss;
use crate::series;
use crate::webhook;

#[test]
fn series_fixture_matches_upstream() {
    let path = crate::store::asset_path("series_title_cases.json");
    let data = std::fs::read_to_string(&path).expect("fixture readable");
    let cases: Vec<(String, Option<String>)> = serde_json::from_str(&data).expect("fixture json");
    let mut failed = Vec::new();
    for (name, expected) in &cases {
        let got = series::series_title(name);
        if got.as_deref() != expected.as_deref() {
            failed.push(format!("{name}: expected {:?}, got {:?}", expected, got));
        }
    }
    assert!(failed.is_empty(), "{} / {} cases failed:\n{}", failed.len(), cases.len(), failed.join("\n"));
    assert!(cases.len() >= 30);
}

#[test]
fn txt_cell_escaping_and_clipboard_formula_prefix() {
    let mut s = String::new();
    export::push_task_info_cell(&mut s, "a\\b\tc\nd\re", false);
    assert_eq!(s, "a\\\\b\\tc\\nd\\re");
    let mut c = String::new();
    export::push_task_info_cell(&mut c, "=1+1", true);
    assert_eq!(c, "'=1+1");
    let mut c2 = String::new();
    export::push_task_info_cell(&mut c2, "  +SUM(A1)", true);
    assert_eq!(c2, "'  +SUM(A1)");
    let mut c3 = String::new();
    export::push_task_info_cell(&mut c3, "=1+1", false);
    assert_eq!(c3, "=1+1");
    for p in ["-", "@", "\""] {
        let mut x = String::new();
        export::push_task_info_cell(&mut x, &format!("{p}danger"), true);
        assert_eq!(x, format!("'{p}danger"));
    }
    assert_eq!(export::decode_tsv_cell("a\\\\b\\tc\\nd\\re"), "a\\b\tc\nd\re");
    // 单遍解码：不能把 \\t 二次解成 tab
    assert_eq!(export::decode_tsv_cell("\\\\t"), "\\t");
}

#[test]
fn txt_header_and_rows() {
    assert_eq!(export::task_info_header(), "名称\t链接\t大小（字节）");
    let mut t = DownloadTask { id: "a".into(), name: "Show.S01E01.mkv".into(), url: "https://example.com/a.mkv".into(), size_bytes: 1234, downloaded_bytes: 0, state: TaskState::Completed, ..Default::default() };
    let text = export::task_info_text(&[&t], false);
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[1], "Show.S01E01.mkv\thttps://example.com/a.mkv\t1234");
    t.size_bytes = 0;
    assert_eq!(export::task_info_text(&[&t], false).lines().nth(1).unwrap(), "Show.S01E01.mkv\thttps://example.com/a.mkv\t");
    let mut t2 = t.clone(); t2.name = "=evil".into();
    assert_eq!(export::task_info_text(&[&t2], true).lines().nth(1).unwrap(), "'=evil\thttps://example.com/a.mkv\t");
    let entries = vec![LinkEntry { url: "https://x/y.zip".into(), name: "y.zip".into(), size: Some(10), checksum: String::new(), file_name_prefilled: false }];
    assert_eq!(export::batch_link_info_text(&entries, false), "名称\t链接\t大小（字节）\ny.zip\thttps://x/y.zip\t10");
}

#[test]
fn parse_entries_out_checksum_aria2c_dedupe() {
    let text = "https://example.com/dir/file%20one.bin\n  out=电影 第一集.mkv\n  checksum=sha256:abcdef\nhttps://example.com/dir/file%20one.bin\n# comment\nmagnet:?xt=urn:btih:0123456789abcdef&dn=Ubuntu%20ISO\ned2k://|file|Test%20File.iso|1048576|ABCDEF|\n";
    let entries = export::parse_entries(text);
    assert_eq!(entries.len(), 3, "entries = {:?}", entries);
    assert_eq!(entries[0].url, "https://example.com/dir/file%20one.bin");
    assert_eq!(entries[0].name, "电影 第一集.mkv");
    assert_eq!(entries[0].checksum, "sha256:abcdef");
    assert_eq!(entries[1].url, "magnet:?xt=urn:btih:0123456789abcdef&dn=Ubuntu%20ISO");
    assert_eq!(entries[1].name, "Ubuntu ISO");
    assert_eq!(entries[2].url, "ed2k://|file|Test%20File.iso|1048576|ABCDEF|");
    assert_eq!(entries[2].name, "Test File.iso");
    assert_eq!(entries[2].size, Some(1048576));
    let aria = "aria2c --dir=/tmp --out=renamed.bin \\\n  https://example.com/a/raw.bin\n";
    let ae = export::parse_entries(aria);
    assert_eq!(ae.len(), 1);
    assert_eq!(ae[0].name, "renamed.bin");
    assert_eq!(ae[0].url, "https://example.com/a/raw.bin");
    assert_eq!(export::link_name("https://example.com/a/%E4%B8%AD%E6%96%87.mp4?x=1"), "中文.mp4");
}

#[test]
fn rss_and_atom_parse_and_keywords() {
    let rss_xml = r#"<?xml version="1.0"?><rss><channel><title>Feed</title>
      <item><title><![CDATA[Show - 05 [1080p]]]></title><link>https://example.com/5</link><pubDate>Mon, 01 Jan 2026</pubDate></item>
      <item><title>Weather &amp; News</title><link>https://example.com/w</link></item>
    </channel></rss>"#;
    let items = rss::parse_feed(rss_xml);
    assert_eq!(items.len(), 2);
    assert_eq!(items[0].title, "Show - 05 [1080p]");
    assert_eq!(items[0].link, "https://example.com/5");
    assert_eq!(items[1].title, "Weather & News");
    let atom = r#"<feed xmlns="http://www.w3.org/2005/Atom"><entry><title>Atom Ep</title><link rel="alternate" href="https://e.com/a"/><updated>2026-01-02T00:00:00Z</updated></entry></feed>"#;
    let ai = rss::parse_feed(atom);
    assert_eq!(ai.len(), 1);
    assert_eq!(ai[0].title, "Atom Ep");
    assert_eq!(ai[0].link, "https://e.com/a");
    assert_eq!(ai[0].published, "2026-01-02T00:00:00Z");
    assert!(rss::matches_keywords(&items[0], "1080p,HEVC", "预告"));
    assert!(!rss::matches_keywords(&items[0], "4K", ""));
    assert!(!rss::matches_keywords(&items[0], "", "1080p"));
    assert!(rss::matches_keywords(&items[1], "", ""));
    assert_eq!(rss::xml_unescape("a &lt;b&gt; &amp; &quot;c&quot; &#39;d&#x27;"), "a <b> & \"c\" 'd'");
}

#[test]
fn webhook_hmac_and_payload() {
    assert_eq!(webhook::sign("key", b"The quick brown fox jumps over the lazy dog"), "f7bc83f430538424b13298e6aa6fb143ef4d59a14946175997479dbc2d1a3cd8");
    let t = DownloadTask { id: "id1".into(), name: "demo.bin".into(), url: "https://e.com/demo.bin".into(), size_bytes: 100, downloaded_bytes: 50, state: TaskState::Downloading, ..Default::default() };
    let p = webhook::build_payload("task.started", &t);
    assert_eq!(p["event"], "task.started");
    assert_eq!(p["task"]["id"], "id1");
    assert_eq!(p["task"]["name"], "demo.bin");
    assert_eq!(p["task"]["state"], "downloading");
}

#[test]
fn model_progress_filter_schedule() {
    let mut t = DownloadTask { size_bytes: 1000, downloaded_bytes: 250, state: TaskState::Downloading, ..Default::default() };
    assert!((t.progress() - 0.25).abs() < 1e-9);
    t.size_bytes = 0; assert_eq!(t.progress(), 0.0);
    t.size_bytes = 1000; t.state = TaskState::Completed; assert_eq!(t.progress(), 1.0);
    let f = DownloadStatusFilter::Incomplete;
    assert!(f.matches(&DownloadTask { state: TaskState::Downloading, ..Default::default() }));
    assert!(f.matches(&DownloadTask { state: TaskState::Queued, ..Default::default() }));
    assert!(!f.matches(&DownloadTask { state: TaskState::Completed, ..Default::default() }));
    assert!(DownloadStatusFilter::Failed.matches(&DownloadTask { state: TaskState::Failed, ..Default::default() }));
    let q = QueueConfig { schedule_start: "23:00".into(), schedule_end: "07:00".into(), ..QueueConfig::main() };
    assert!(q.in_schedule(parse_hhmm("23:30").unwrap()));
    assert!(q.in_schedule(parse_hhmm("06:59").unwrap()));
    assert!(!q.in_schedule(parse_hhmm("12:00").unwrap()));
    let day = QueueConfig { schedule_start: "09:00".into(), schedule_end: "17:00".into(), ..QueueConfig::main() };
    assert!(day.in_schedule(parse_hhmm("09:00").unwrap()));
    assert!(!day.in_schedule(parse_hhmm("08:59").unwrap()));
    assert!(parse_hhmm("24:00").is_none());
    assert_eq!(fmt_bytes(1048576), "1.00 MB");
    assert_eq!(u32::from(TaskKind::Http.is_p2p()), 0);
    assert!(TaskKind::Magnet.is_p2p());
    let _ = BgEvent::Wake;
    let _ = engine::build_client(&Settings::default(), "ua");
}


#[test]
fn v2_engine_protocol_and_proxy_client() {
    use crate::model::*;
    assert_eq!(TaskKind::from_url("https://e.com/a.mpd"), TaskKind::Dash);
    assert_eq!(TaskKind::from_url("m3u8dl://abc"), TaskKind::Ytdlp);
    assert_eq!(EngineId::parse("ghost").short(), "C·Ghost");
    assert_eq!(EngineId::ALL.len(), 14);
    let p = crate::ytdlp::parse_m3u8dl("m3u8dl:%22https%3A%2F%2Fexample.com%2Fv%2Fdemo.m3u8%3Ftoken%3Dabc%2520x%22%20--save-name%20%22Encoded%20Title%22%20--save-dir%20%22%2Ftmp%2Fdl%22").unwrap();
    assert_eq!(p.url, "https://example.com/v/demo.m3u8?token=abc%20x");
    assert_eq!(p.save_name, "Encoded Title");
    assert_eq!(p.save_dir, "/tmp/dl");
    let mut st = Settings::default();
    st.proxy_enabled = true; st.proxy_type = "socks5".into(); st.proxy_host = "127.0.0.1".into(); st.proxy_port = 1080;
    assert!(crate::engine::build_client(&st, "test").is_ok());
    st.proxy_type = "system".into();
    assert!(crate::engine::build_client(&st, "test").is_ok());
    let mut t = DownloadTask { kind: TaskKind::Dash, state: TaskState::Completed, size_bytes: 100, downloaded_bytes: 100, hls_done: 100, hls_total: 100, ..Default::default() };
    assert_eq!(t.size_text(), "100 B");
    t.state = TaskState::Downloading;
    assert_eq!(t.size_text(), "分片 100/100");
}
