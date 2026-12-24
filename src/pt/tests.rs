use crate::pt::model::*;
use crate::pt::html::Document;
use crate::pt::cookiecloud;
use crate::pt::backup;
use crate::pt::{aes_test_support::*};

#[test]
fn discount_parse_variants() {
    assert_eq!(DiscountType::parse("FREE"), DiscountType::Free);
    assert_eq!(DiscountType::parse("2XFREE"), DiscountType::TwoXFree);
    assert_eq!(DiscountType::parse("50%"), DiscountType::P50);
    assert_eq!(DiscountType::parse("PERCENT_70"), DiscountType::P70);
    assert_eq!(DiscountType::parse("NORMAL"), DiscountType::Normal);
    assert_eq!(DiscountType::parse(""), DiscountType::Normal);
}

#[test]
fn tag_match_text() {
    let tags = TagType::match_text("Dune 2026 2160p UHD BluRay H265 中字 DOVI", None);
    assert!(tags.contains(&TagType::FourK));
    assert!(tags.contains(&TagType::H265));
    assert!(tags.contains(&TagType::WebDl) == false);
    assert!(tags.contains(&TagType::BluRay));
    assert!(tags.contains(&TagType::Dovi));
    assert!(tags.contains(&TagType::Chinese));
}

#[test]
fn html_selectors_and_next_axis() {
    let html = r#"<html><body><table class="torrentname"><tr><td class="row"><a href="/details.php?id=7">Dune</a></td></tr></table><div id="kdescr">简介文本</div><a id="dl" href="/download.php?id=7&passkey=p">下载</a></body></html>"#;
    let doc = Document::parse(html);
    let rows = doc.select(0, "table.torrentname tr");
    assert_eq!(rows.len(), 1);
    let link = doc.select_one(rows[0], "a").unwrap();
    assert_eq!(doc.text_of(link), "Dune");
    assert_eq!(doc.attr(link, "href"), Some("/details.php?id=7"));
    assert_eq!(doc.text_of(doc.select_one(0, "#kdescr").unwrap()), "简介文本");
    assert_eq!(crate::pt::html::absolute_url("https://pt.example/", "/details.php?id=7"), "https://pt.example/details.php?id=7");
}

#[test]
fn cookiecloud_decrypt_salted_and_fixed() {
    let uuid = "my-uuid"; let pass = "ccpass";
    let plain = r#"{"cookie_data":{"example.com":[{"name":"uid","value":"1"}]}}"#;
    let seed = format!("{:x}", <md5::Md5 as md5::Digest>::digest(format!("{}-{}", uuid, pass).as_bytes()));
    let key_seed = &seed[..16];
    // salted AES-256-CBC
    let salt = [1u8,2,3,4,5,6,7,8];
    let keyiv = cookiecloud::derive_openssl_key_iv(key_seed.as_bytes(), &salt);
    let ct = aes_cbc_encrypt_256(&keyiv[..32], &keyiv[32..48], plain.as_bytes());
    let mut raw = b"Salted__".to_vec(); raw.extend_from_slice(&salt); raw.extend_from_slice(&ct);
    let enc = base64::Engine::encode(&base64::engine::general_purpose::STANDARD, &raw);
    assert_eq!(cookiecloud::decrypt_payload(&enc, uuid, pass).unwrap(), plain);
    // fixed key AES-128-CBC zero IV
    let fixed: [u8;16] = <md5::Md5 as md5::Digest>::digest(key_seed.as_bytes()).into();
    let ct2 = aes_cbc_encrypt_128(&fixed, &[0u8;16], plain.as_bytes());
    let enc2 = base64::Engine::encode(&base64::engine::general_purpose::STANDARD, &ct2);
    assert_eq!(cookiecloud::decrypt_payload(&enc2, uuid, pass).unwrap(), plain);
}

#[test]
fn backup_roundtrip() {
    let mut st = crate::pt::store::default_state();
    st.sites[0].is_active = true;
    if let Some(s) = st.sites.iter_mut().find(|s| s.id == st.active_site_id && s.is_active) { s.cookie = "uid=1; passkey=abc".into(); s.pass_key = "abc".into(); }
    let text = backup::export_json(&st);
    let back = backup::import_json(&text).unwrap();
    assert_eq!(back.active_site_id, st.active_site_id);
    assert_eq!(back.sites.len(), st.sites.len());
    assert_eq!(back.prefs.default_category, st.prefs.default_category);
    assert!(back.sites.iter().any(|s| s.pass_key == "abc"));
}

#[test]
fn site_host_strips_port() {
    let mut c = crate::pt::store::default_state().sites[0].clone();
    c.base_url = "http://127.0.0.1:8765/mt".into();
    assert_eq!(c.host(), "127.0.0.1");
    c.base_url = "https://pt.example.com/".into();
    assert_eq!(c.host(), "pt.example.com");
}

#[test]
fn size_parse_basic() {
    assert_eq!(parse_size("1.50 GB"), (1.5f64 * 1024.0 * 1024.0 * 1024.0) as i64);
    assert_eq!(parse_size("2.00 TB"), (2.0f64 * 1024.0 * 1024.0 * 1024.0 * 1024.0) as i64);
}
