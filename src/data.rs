//! 数据模型：内置目录（来自上游 Jithub 0.5.0 的 catalog.json / summaries.json / projects.json）、
//! 开源替代、HelloGitHub 每月精选，以及搜索与格式化工具。
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Clone, Debug, Deserialize, Serialize, Default)]
pub struct Dl {
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub size: u64,
    #[serde(default)]
    pub file: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct App {
    #[serde(rename = "fullName")]
    pub full_name: String,
    pub owner: String,
    pub name: String,
    pub title: String,
    pub summary: String,
    #[serde(default)]
    pub groups: Vec<String>,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub stars: u64,
    #[serde(default)]
    pub forks: u64,
    #[serde(default)]
    pub license: String,
    #[serde(default)]
    pub language: String,
    #[serde(default)]
    pub topics: Vec<String>,
    #[serde(default)]
    pub homepage: String,
    #[serde(default)]
    pub url: String,
    #[serde(rename = "pushedAt", default)]
    pub pushed_at: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub icon: String,
    #[serde(default)]
    pub avatar: String,
    #[serde(default)]
    pub screenshots: Vec<String>,
    #[serde(default)]
    pub downloads: HashMap<String, Dl>,
    #[serde(rename = "localIcon", default)]
    pub local_icon: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Catalog {
    #[serde(rename = "generatedAt")]
    pub generated_at: String,
    #[serde(default)]
    pub labels: HashMap<String, String>,
    pub apps: Vec<App>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Topic {
    pub title: String,
    #[serde(default)]
    pub brands: Vec<String>,
    #[serde(default)]
    pub terms: Vec<String>,
    pub options: Vec<TopicOption>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct TopicOption {
    pub repo: String,
    pub license: String,
    pub language: String,
    pub effort: String,
    pub fit: String,
    pub limit: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Issue {
    pub number: u32,
    pub projects: Vec<IssueProject>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct IssueProject {
    pub repo: String,
    pub category: String,
    pub summary: String,
}

pub const PLATFORMS: [(&str, &str); 6] = [
    ("linux", "Linux"),
    ("windows", "Windows"),
    ("macos", "macOS"),
    ("android", "Android"),
    ("ios", "iOS"),
    ("web", "Web"),
];

pub fn platform_label(id: &str) -> &'static str {
    PLATFORMS.iter().find(|(k, _)| *k == id).map(|(_, v)| *v).unwrap_or("其他")
}

pub const CATS: [(&str, &str); 13] = [
    ("ai", "人工智能"),
    ("developer", "开发工具"),
    ("productivity", "效率办公"),
    ("media", "影音播放"),
    ("privacy", "安全隐私"),
    ("system", "系统工具"),
    ("servers", "服务器"),
    ("network", "网络传输"),
    ("communication", "聊天社交"),
    ("graphics", "图形设计"),
    ("reading", "阅读资讯"),
    ("games", "游戏娱乐"),
    ("other", "其他应用"),
];

pub fn cat_label(id: &str) -> &'static str {
    CATS.iter().find(|(k, _)| *k == id).map(|(_, v)| *v).unwrap_or("其他应用")
}

pub fn primary_group(app: &App) -> &str {
    app.groups.first().map(|s| s.as_str()).unwrap_or("other")
}

impl App {
    pub fn dl(&self, platform: &str) -> Option<&Dl> {
        self.downloads.get(platform).filter(|d| d.file && !d.url.is_empty())
    }

    /// 有可下载文件的平台（按固定顺序）
    pub fn platforms(&self) -> Vec<(&'static str, &'static str)> {
        PLATFORMS
            .iter()
            .filter(|(k, _)| self.dl(k).is_some())
            .map(|(k, v)| (*k, *v))
            .collect()
    }

    pub fn web_url(&self) -> Option<&str> {
        self.downloads.get("web").filter(|d| !d.url.is_empty()).map(|d| d.url.as_str())
    }
}

impl Catalog {
    pub fn load_bundled() -> Catalog {
        let raw = include_str!("../assets/apps.json");
        serde_json::from_str(raw).unwrap_or(Catalog { generated_at: String::new(), labels: HashMap::new(), apps: Vec::new() })
    }
    pub fn find(&self, full_name: &str) -> Option<&App> {
        self.apps.iter().find(|a| a.full_name.eq_ignore_ascii_case(full_name))
    }
    pub fn index(&self) -> HashMap<String, usize> {
        self.apps.iter().enumerate().map(|(i, a)| (a.full_name.to_lowercase(), i)).collect()
    }
}

pub fn load_topics() -> Vec<Topic> {
    serde_json::from_str(include_str!("../assets/alternatives.json")).unwrap_or_default()
}

pub fn load_monthly() -> Vec<Issue> {
    serde_json::from_str(include_str!("../assets/monthly.json")).unwrap_or_default()
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SortMode {
    Stars,
    Recent,
    Name,
}

impl SortMode {
    pub fn label(self) -> &'static str {
        match self {
            SortMode::Stars => "最受欢迎",
            SortMode::Recent => "最近更新",
            SortMode::Name => "按名称",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Avail {
    All,
    Linux,
    Web,
    Other,
}

impl Avail {
    pub fn label(self) -> &'static str {
        match self {
            Avail::All => "全部应用",
            Avail::Linux => "Linux 可安装",
            Avail::Web => "Web 应用",
            Avail::Other => "仅其他平台",
        }
    }
}

pub fn haystack(app: &App) -> String {
    let mut s = String::with_capacity(512);
    s.push_str(&app.title.to_lowercase());
    s.push(' ');
    s.push_str(&app.full_name.to_lowercase());
    s.push(' ');
    s.push_str(&app.summary.to_lowercase());
    s.push(' ');
    s.push_str(&app.description.to_lowercase());
    s.push(' ');
    s.push_str(&app.language.to_lowercase());
    for t in &app.topics {
        s.push(' ');
        s.push_str(&t.to_lowercase());
    }
    for g in &app.groups {
        s.push(' ');
        s.push_str(cat_label(g));
    }
    s
}

/// 搜索评分：标题/仓库名命中权重最高，其次中文简介、分类、主题、英文描述。返回 None 表示不匹配。
pub fn score(app: &App, terms: &[String]) -> Option<i64> {
    if terms.is_empty() {
        return Some(0);
    }
    let title = app.title.to_lowercase();
    let full = app.full_name.to_lowercase();
    let summary = app.summary.to_lowercase();
    let desc = app.description.to_lowercase();
    let topics = app.topics.join(" ").to_lowercase();
    let cats: String = app.groups.iter().map(|g| cat_label(g)).collect::<Vec<_>>().join(" ");
    let mut total = 0i64;
    for t in terms {
        let mut s = 0i64;
        if title == *t {
            s += 120;
        } else if title.starts_with(t.as_str()) {
            s += 80;
        } else if title.contains(t.as_str()) {
            s += 60;
        }
        if full.contains(t.as_str()) {
            s += 40;
        }
        if summary.contains(t.as_str()) {
            s += 30;
        }
        if cats.contains(t.as_str()) {
            s += 20;
        }
        if topics.contains(t.as_str()) {
            s += 16;
        }
        if desc.contains(t.as_str()) {
            s += 12;
        }
        if s == 0 {
            return None;
        }
        total += s;
    }
    Some(total)
}

pub fn tokenize(q: &str) -> Vec<String> {
    q.trim().to_lowercase().split_whitespace().map(|s| s.to_string()).collect()
}

/// 在全部应用里检索，按评分降序（同分按星标降序）。
pub fn search<'a>(apps: &'a [App], q: &str) -> Vec<&'a App> {
    let terms = tokenize(q);
    let mut hits: Vec<(i64, &App)> = apps.iter().filter_map(|a| score(a, &terms).map(|s| (s, a))).collect();
    hits.sort_by(|x, y| y.0.cmp(&x.0).then(y.1.stars.cmp(&x.1.stars)));
    hits.into_iter().map(|(_, a)| a).collect()
}

pub fn hot(n: u64) -> String {
    if n >= 1000 {
        format!("{:.1}k", n as f64 / 1000.0)
    } else {
        n.to_string()
    }
}

pub fn bytes(n: u64) -> String {
    if n < 1024 {
        return format!("{n} B");
    }
    let units = ["KB", "MB", "GB", "TB"];
    let mut v = n as f64 / 1024.0;
    let mut i = 0;
    while v >= 1024.0 && i < units.len() - 1 {
        v /= 1024.0;
        i += 1;
    }
    format!("{v:.1} {}", units[i])
}

/// "2026-12-17T10:08:36.998Z" -> "2026-12-17 18:08"
pub fn date_cn(iso: &str) -> String {
    let t = iso.trim();
    if t.len() >= 16 {
        let d = &t[..10];
        let hm = &t[11..16];
        // catalog 时间为 UTC，展示为北京时间（+8）
        if t.ends_with('Z') || t.len() >= 20 {
            if let Ok(dt) = chrono::DateTime::parse_from_rfc3339(t) {
                return dt.with_timezone(&chrono::FixedOffset::east_opt(8 * 3600).unwrap()).format("%Y-%m-%d %H:%M").to_string();
            }
        }
        return format!("{d} {hm}");
    }
    t.to_string()
}

pub fn date_only(iso: &str) -> String {
    let t = iso.trim();
    if t.len() >= 10 {
        return t[..10].to_string();
    }
    t.to_string()
}

/// 最近更新时间：x 天前 / x 个月前 / x 年前
pub fn ago(iso: &str) -> String {
    if let Ok(dt) = chrono::DateTime::parse_from_rfc3339(iso.trim()) {
        let days = (chrono::Utc::now() - dt.with_timezone(&chrono::Utc)).num_days();
        return if days <= 0 {
            "今天".into()
        } else if days < 30 {
            format!("{days} 天前")
        } else if days < 365 {
            format!("{} 个月前", days / 30)
        } else {
            format!("{} 年前", days / 365)
        };
    }
    String::new()
}

/// 平台徽章颜色
pub fn platform_color(platform: &str) -> (u8, u8, u8) {
    match platform {
        "linux" => (0x2f, 0x6b, 0xff),
        "windows" => (0x00, 0x78, 0xd4),
        "macos" => (0x6e, 0x7a, 0x8a),
        "android" => (0x3d, 0xdc, 0x84),
        "ios" => (0x9a, 0xa4, 0xb2),
        _ => (0xe8, 0x93, 0x0c),
    }
}