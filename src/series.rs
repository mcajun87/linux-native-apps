//! 剧集名称识别，语义对齐上游 crates/downloads/src/model/series_title.rs。
use regex::Regex;
use std::sync::LazyLock;

static EPISODE: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(
    r"(?:[ ._\[\]()-][Ss][0-9]{2}[Ee][0-9]{2,3}|第[0-9]{1,3}[话話集])(?:$|[ ._\[\]()-])| - [0-9]{2,3}(?:[Vv][0-9]{1,2})?(?: +[Ee][Nn][Dd])?(?: *(?:\[[^\]]*\]|\([^)]*\)))*$"
).ok());
static SUBTITLE_LANGUAGE_SUFFIX: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r"\.[A-Za-z]{2,3}(?:[-_][A-Za-z0-9]{2,8}){0,2}$").ok());
static SUBTITLE_FLAGS: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r"(?i-u)(?:\.(?:forced|default|sdh|cc|hi))+$").ok());

pub fn series_title(name: &str) -> Option<&str> {
    let mut name = name.rsplit(['/', '\\']).next()?.trim_start_matches(' ');
    while let Some((_, rest)) = name.strip_prefix('[').and_then(|tag| tag.split_once(']')) { name = rest.trim_start_matches(' '); }
    if name.contains(" - ") {
        if let Some((stem, extension)) = name.rsplit_once('.') {
            if ["ass", "ssa", "srt", "vtt"].iter().any(|s| extension.eq_ignore_ascii_case(s)) { name = subtitle_stem(stem); }
            else if extension.eq_ignore_ascii_case("nfo") || crate::model::file_is_video(name) { name = stem; }
        }
    }
    let marker = EPISODE.as_ref()?.find(name)?;
    let title = name.get(..marker.start())?.trim_matches([' ', '.', '_', '-']);
    (!title.is_empty()).then_some(title)
}

fn subtitle_stem(stem: &str) -> &str {
    let strip_suffix = |regex: &LazyLock<Option<Regex>>, name: &str| regex.as_ref()?.find(name).map(|suffix| suffix.start());
    let stem = strip_suffix(&SUBTITLE_FLAGS, stem).and_then(|index| stem.get(..index)).unwrap_or(stem);
    let video = |name| crate::model::file_is_video(name);
    let candidate = if video(stem) { stem } else {
        let Some(base) = strip_suffix(&SUBTITLE_LANGUAGE_SUFFIX, stem).and_then(|index| stem.get(..index)) else { return stem; };
        if !video(base) { return base; }
        base
    };
    candidate.rsplit_once('.').map_or(candidate, |(base, _)| base)
}
