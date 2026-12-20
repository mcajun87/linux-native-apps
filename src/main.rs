//! 豆包输入法（Linux 原生方案）—— 纯 Rust + GTK3 设置面板与配置应用器。
//! 输入法引擎使用系统 Fcitx5 + 中文拼音/双拼 + 云拼音（与 deepin 搜狗/星火方案同路线），
//! 本程序负责豆包风格蓝白圆角候选窗主题、词库/双拼/云拼音/模糊音配置、环境变量与自启写入。
//! 输入法后端是 Fcitx5 原生进程；本程序自身不加载任何网页，不使用 Python。
use gtk::prelude::*;
use gtk::{Align, Box as GBox, Button, CheckButton, ComboBoxText, HeaderBar, Label, Orientation, ScrolledWindow, TextView, Window, WrapMode};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const VERSION: &str = "1.0.0";
const SCHEMES: [(&str, &str); 7] = [
    ("Xiaohe", "小鹤双拼"), ("Ziranma", "自然码"), ("Microsoft", "微软双拼"), ("Ziguang", "紫光双拼"),
    ("ABC", "智能ABC"), ("PinyinJiaJia", "拼音加加"), ("Zhongwenzhixing", "中文之星"),
];

#[derive(Serialize, Deserialize, Clone)]
struct Settings {
    dark: bool,
    vertical: bool,
    page_size: i32,
    shuangpin: bool,
    scheme: String,
    cloud: bool,
    prediction: bool,
    emoji: bool,
    fuzzy_zh: bool,
    fuzzy_ch: bool,
    fuzzy_sh: bool,
    fuzzy_en: bool,
    fuzzy_in: bool,
}
impl Default for Settings {
    fn default() -> Self {
        Self { dark: true, vertical: false, page_size: 7, shuangpin: false, scheme: "Xiaohe".into(), cloud: true, prediction: true, emoji: true, fuzzy_zh: true, fuzzy_ch: true, fuzzy_sh: true, fuzzy_en: true, fuzzy_in: true }
    }
}
fn home() -> PathBuf { PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| "/tmp".into())) }
fn cfg_dir() -> PathBuf {
    let b = std::env::var("XDG_CONFIG_HOME").ok().filter(|s| !s.is_empty()).map(PathBuf::from).unwrap_or_else(|| home().join(".config"));
    b.join("doubao-ime")
}
fn settings_path() -> PathBuf { cfg_dir().join("settings.json") }
fn load_settings() -> Settings { fs::read_to_string(settings_path()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default() }
fn save_settings(s: &Settings) -> Result<(), String> {
    fs::create_dir_all(cfg_dir()).map_err(|e| e.to_string())?;
    let j = serde_json::to_string_pretty(s).map_err(|e| e.to_string())?;
    fs::write(settings_path(), j).map_err(|e| e.to_string())
}
fn write_file(path: &Path, content: &str) -> Result<(), String> {
    if let Some(p) = path.parent() { fs::create_dir_all(p).map_err(|e| format!("创建目录 {} 失败：{}", p.display(), e))?; }
    fs::write(path, content).map_err(|e| format!("写入 {} 失败：{}", path.display(), e))
}
fn tf(v: bool) -> &'static str { if v { "True" } else { "False" } }
fn summary(s: &Settings) -> String {
    let sp = if s.shuangpin { format!("双拼（{}）", SCHEMES.iter().find(|(id, _)| *id == s.scheme).map(|(_, n)| *n).unwrap_or("小鹤")) } else { "全拼".into() };
    format!("{} · {} · {}{} · 每页 {} 个候选", if s.dark { "深色" } else { "浅色" }, if s.vertical { "竖排" } else { "横排" }, sp, if s.cloud { " · 云拼音" } else { "" }, s.page_size)
}

/// 应用设置：写 Fcitx5 配置、环境变量、自启，并通知 Fcitx5 重载。
fn apply(s: &Settings) -> Result<String, String> {
    save_settings(s)?;
    let cfg = home().join(".config/fcitx5");
    let conf = cfg.join("conf");
    let mut pinyin = String::new();
    pinyin.push_str(&format!("ShuangpinProfile={}\n", s.scheme));
    pinyin.push_str("ShowShuangpinMode=True\n");
    pinyin.push_str(&format!("PageSize={}\n", s.page_size));
    pinyin.push_str("SpellEnabled=True\n");
    pinyin.push_str(&format!("EmojiEnabled={}\n", tf(s.emoji)));
    pinyin.push_str("ChaiziEnabled=False\n");
    pinyin.push_str(&format!("CloudPinyinEnabled={}\n", tf(s.cloud)));
    pinyin.push_str("CloudPinyinIndex=2\nPreeditInApplication=True\nPreeditCursorPositionAtBeginning=True\nPinyinInPreedit=False\n");
    pinyin.push_str(&format!("Prediction={}\nPredictionSize={}\nFirstRun=False\n\n", tf(s.prediction), if s.prediction { 5 } else { 0 }));
    pinyin.push_str("[Fuzzy]\n");
    for (k, v) in [("Z_ZH", s.fuzzy_zh), ("C_CH", s.fuzzy_ch), ("S_SH", s.fuzzy_sh), ("EN_ENG", s.fuzzy_en), ("IN_ING", s.fuzzy_in)] {
        pinyin.push_str(&format!("{}={}\n", k, tf(v)));
    }
    for (k, v) in [("VE_UE", false), ("NG_GN", false), ("AN_ANG", false), ("IAN_IANG", false), ("UAN_UANG", false), ("F_H", false), ("L_N", false), ("U_OU", false), ("V_U", false), ("Inner", false), ("InnerShort", false), ("PartialFinal", false), ("PartialSp", false)] {
        pinyin.push_str(&format!("{}={}\n", k, tf(v)));
    }
    write_file(&conf.join("pinyin.conf"), &pinyin)?;
    write_file(&conf.join("cloudpinyin.conf"), &format!("MinimumPinyinLength=3\nBackend=Baidu\n"))?;
    let theme = if s.dark { "Doubao-Dark" } else { "Doubao-Light" };
    write_file(&conf.join("classicui.conf"), &format!("Theme={}\nDarkTheme=Doubao-Dark\nUseDarkTheme=False\nFont=\"Noto Sans CJK SC 11\"\nMenuFont=\"Noto Sans CJK SC 10\"\nTrayFont=\"Noto Sans CJK SC 10\"\nVertical Candidate List={}\nWheelForPaging=True\nPerScreenDPI=True\n", theme, tf(s.vertical)))?;
    let im = if s.shuangpin { "shuangpin" } else { "pinyin" };
    let profile = format!("[Groups/0]\nName=Default\nDefault Layout=us\nDefaultIM={}\n\n[Groups/0/Items/0]\nName=keyboard-us\nLayout=\n\n[Groups/0/Items/1]\nName={}\nLayout=\n\n[GroupOrder]\n0=Default\n", im, im);
    write_file(&cfg.join("profile"), &profile)?;
    // 环境变量（systemd user environment 必须是 KEY=VALUE）
    let envdir = home().join(".config/environment.d");
    write_file(&envdir.join("90-fcitx5-doubao.conf"), "GTK_IM_MODULE=fcitx\nQT_IM_MODULE=fcitx\nQT_IM_MODULES=wayland;fcitx\nXMODIFIERS=@im=fcitx\nSDL_IM_MODULE=fcitx\nGLFW_IM_MODULE=ibus\n")?;
    if let Ok(xprof) = fs::read_to_string(home().join(".xprofile")) {
        if !xprof.contains("GTK_IM_MODULE=fcitx") { let _ = fs::write(home().join(".xprofile"), format!("{}\nexport GTK_IM_MODULE=fcitx\nexport QT_IM_MODULE=fcitx\nexport XMODIFIERS=@im=fcitx\n", xprof)); }
    } else { let _ = fs::write(home().join(".xprofile"), "export GTK_IM_MODULE=fcitx\nexport QT_IM_MODULE=fcitx\nexport XMODIFIERS=@im=fcitx\n"); }
    write_file(&home().join(".xinputrc"), "# generated by doubao-ime\nrun_im fcitx5\n")?;
    write_file(&home().join(".config/autostart/fcitx5-doubao.desktop"), "[Desktop Entry]\nType=Application\nName=Fcitx 5\nExec=fcitx5 -d\nX-GNOME-Autostart-enabled=true\nNoDisplay=true\n")?;
    // 重载/重启 Fcitx5（若正在运行）
    let mut reloaded = false;
    for args in [vec!["-r"], vec!["--exit"], vec!["-d"]] {
        let prog = if args[0] == "-d" { "fcitx5" } else { "fcitx5-remote" };
        if path_which(prog).is_some() {
            if Command::new(prog).args(&args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok() && args[0] == "-r" { reloaded = true; }
        }
    }
    let mut msg = format!("已应用并重启输入法：{}", summary(s));
    if !Path::new("/usr/share/fcitx5/themes/Doubao-Dark").exists() && !Path::new("/usr/share/fcitx5/themes/Doubao-Light").exists() {
        msg.push_str("（警告：未找到系统主题目录，请确认完整安装 doubao-ime deb）");
    }
    if !reloaded { msg.push_str("；未检测到运行中的 fcitx5，首次登录后生效"); }
    Ok(msg)
}
fn path_which(name: &str) -> Option<PathBuf> {
    for d in std::env::var("PATH").unwrap_or_default().split(':') { if d.is_empty() { continue; } let p = Path::new(d).join(name); if p.is_file() { return Some(p); } }
    None
}

fn apply_css() {
    let css = b"
    window { background: #f4f7ff; }
    .card { background: #ffffff; border: 1px solid #e1e8f7; border-radius: 14px; padding: 14px; }
    .hero { background: linear-gradient(135deg, #1668ff, #5b8cff); border-radius: 14px; padding: 16px; }
    .hero-title { color: #ffffff; font-size: 20px; font-weight: 800; }
    .hero-sub { color: #dbe7ff; font-size: 12px; }
    .title { font-size: 14px; font-weight: 700; color: #17233d; }
    .sub { color: #5d6b85; font-size: 12px; }
    .key { color: #6a7892; font-size: 12px; }
    button.primary { background: #1668ff; color: #fff; border: none; border-radius: 10px; padding: 10px 20px; font-weight: 700; }
    button.primary:hover { background: #0f57dd; }
    button.normal { background: #eef3ff; color: #1c2e55; border: none; border-radius: 8px; padding: 6px 12px; }
    combobox button { border-radius: 9px; }
    ";
    if let Some(screen) = gtk::gdk::Screen::default() {
        let p = gtk::CssProvider::new(); let _ = p.load_from_data(css);
        gtk::StyleContext::add_provider_for_screen(&screen, &p, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
    }
}
fn label(text: &str, cls: &str) -> Label { let l = Label::new(Some(text)); l.set_halign(Align::Start); l.set_xalign(0.0); l.style_context().add_class(cls); l }

fn run_gui() -> i32 {
    if gtk::init().is_err() { eprintln!("无法初始化 GTK3（请检查 DISPLAY / WAYLAND_DISPLAY）"); return 1; }
    apply_css();
    let s0 = load_settings();
    let win = Window::new(gtk::WindowType::Toplevel);
    win.set_title("豆包输入法设置"); win.set_default_size(760, 720);
    let hb = HeaderBar::new(); hb.set_show_close_button(true); hb.set_title(Some("豆包输入法设置")); hb.set_subtitle(Some("Fcitx5 原生拼音/双拼 · 豆包蓝白圆角候选窗 · 纯 Rust + GTK3"));
    win.set_titlebar(Some(&hb));
    let outer = GBox::new(Orientation::Vertical, 0);
    let sw = ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>);
    sw.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic); sw.set_vexpand(true);
    sw.add(&outer); win.add(&sw);
    let root = GBox::new(Orientation::Vertical, 12);
    root.set_margin_start(18); root.set_margin_end(18); root.set_margin_top(16); root.set_margin_bottom(16);
    outer.pack_start(&root, true, true, 0);

    let hero = GBox::new(Orientation::Vertical, 4); hero.style_context().add_class("hero"); root.pack_start(&hero, false, false, 0);
    hero.pack_start(&label("豆包输入法", "hero-title"), false, false, 0);
    hero.pack_start(&label("基于 Linux 标准 Fcitx5 拼音/双拼 + 云拼音 + 150 万词大词库；原生蓝白圆角候选窗。参考 deepin 搜狗输入法与星火应用商店的 Fcitx5 方案，不自造输入法引擎。", "hero-sub"), false, false, 0);

    let look = GBox::new(Orientation::Vertical, 8); look.style_context().add_class("card"); root.pack_start(&look, false, false, 0);
    look.pack_start(&label("外观与候选窗", "title"), false, false, 0);
    let lrow = GBox::new(Orientation::Horizontal, 10); look.pack_start(&lrow, false, false, 0);
    lrow.pack_start(&label("主题", "key"), false, false, 0);
    let cb_theme = ComboBoxText::new(); cb_theme.append(Some("dark"), "深色（豆包蓝）"); cb_theme.append(Some("light"), "浅色（白蓝）");
    cb_theme.set_active_id(Some(if s0.dark { "dark" } else { "light" })); lrow.pack_start(&cb_theme, false, false, 0);
    lrow.pack_start(&label("排列", "key"), false, false, 0);
    let cb_orient = ComboBoxText::new(); cb_orient.append(Some("h"), "横排"); cb_orient.append(Some("v"), "竖排");
    cb_orient.set_active_id(Some(if s0.vertical { "v" } else { "h" })); lrow.pack_start(&cb_orient, false, false, 0);
    lrow.pack_start(&label("每页候选", "key"), false, false, 0);
    let cb_page = ComboBoxText::new(); for n in [5, 7, 9] { cb_page.append(Some(&n.to_string()), &format!("{} 个", n)); }
    cb_page.set_active_id(Some(&s0.page_size.to_string())); lrow.pack_start(&cb_page, false, false, 0);

    let input = GBox::new(Orientation::Vertical, 8); input.style_context().add_class("card"); root.pack_start(&input, false, false, 0);
    input.pack_start(&label("输入方案", "title"), false, false, 0);
    let irow = GBox::new(Orientation::Horizontal, 10); input.pack_start(&irow, false, false, 0);
    let cb_shuang = CheckButton::with_label("双拼输入"); cb_shuang.set_active(s0.shuangpin); irow.pack_start(&cb_shuang, false, false, 0);
    irow.pack_start(&label("双拼方案", "key"), false, false, 0);
    let cb_scheme = ComboBoxText::new(); for (id, name) in SCHEMES { cb_scheme.append(Some(id), name); }
    cb_scheme.set_active_id(Some(&s0.scheme)); irow.pack_start(&cb_scheme, false, false, 0);

    let enh = GBox::new(Orientation::Vertical, 8); enh.style_context().add_class("card"); root.pack_start(&enh, false, false, 0);
    enh.pack_start(&label("智能增强", "title"), false, false, 0);
    let er1 = GBox::new(Orientation::Horizontal, 12); enh.pack_start(&er1, false, false, 0);
    let cb_cloud = CheckButton::with_label("云拼音（百度）"); cb_cloud.set_active(s0.cloud); er1.pack_start(&cb_cloud, false, false, 0);
    let cb_pred = CheckButton::with_label("联想预测"); cb_pred.set_active(s0.prediction); er1.pack_start(&cb_pred, false, false, 0);
    let cb_emoji = CheckButton::with_label("Emoji 候选"); cb_emoji.set_active(s0.emoji); er1.pack_start(&cb_emoji, false, false, 0);
    let er2 = GBox::new(Orientation::Horizontal, 12); enh.pack_start(&er2, false, false, 0);
    er2.pack_start(&label("模糊音：", "key"), false, false, 0);
    let cb_f1 = CheckButton::with_label("z / zh"); cb_f1.set_active(s0.fuzzy_zh); er2.pack_start(&cb_f1, false, false, 0);
    let cb_f2 = CheckButton::with_label("c / ch"); cb_f2.set_active(s0.fuzzy_ch); er2.pack_start(&cb_f2, false, false, 0);
    let cb_f3 = CheckButton::with_label("s / sh"); cb_f3.set_active(s0.fuzzy_sh); er2.pack_start(&cb_f3, false, false, 0);
    let cb_f4 = CheckButton::with_label("en / eng"); cb_f4.set_active(s0.fuzzy_en); er2.pack_start(&cb_f4, false, false, 0);
    let cb_f5 = CheckButton::with_label("in / ing"); cb_f5.set_active(s0.fuzzy_in); er2.pack_start(&cb_f5, false, false, 0);

    let info = GBox::new(Orientation::Vertical, 6); info.style_context().add_class("card"); root.pack_start(&info, false, false, 0);
    info.pack_start(&label("当前状态", "title"), false, false, 0);
    let has_dict = Path::new("/usr/share/fcitx5/pinyin/dictionaries/CustomPinyinDictionary.dict").exists();
    let has_fx = path_which("fcitx5").is_some();
    let st = label(&format!("设置：{} ｜ Fcitx5：{} ｜ 大词库：{}", summary(&s0), if has_fx { "已安装" } else { "未安装（请安装 fcitx5）" }, if has_dict { "已安装（150 万词）" } else { "未安装" }), "sub");
    info.pack_start(&st, false, false, 0);
    let note = label("应用后按 Ctrl+空格 切换中英文；首次使用请注销并重新登录，使输入法环境变量生效。词库/主题来自 Fcitx5 标准目录，不联网更新。", "key");
    note.set_line_wrap(true); note.set_max_width_chars(80); info.pack_start(&note, false, false, 0);

    let bottom = GBox::new(Orientation::Horizontal, 10); root.pack_start(&bottom, false, false, 0);
    let btn_apply = Button::with_label("应用并重启输入法"); btn_apply.style_context().add_class("primary");
    bottom.pack_start(&btn_apply, false, false, 0);
    let result = label("", "sub"); result.set_line_wrap(true); result.set_max_width_chars(56); bottom.pack_start(&result, false, false, 0);

    {
        let r = result.clone();
        btn_apply.connect_clicked(move |_| {
            let s = Settings {
                dark: cb_theme.active_id().map(|x| x == "dark").unwrap_or(true),
                vertical: cb_orient.active_id().map(|x| x == "v").unwrap_or(false),
                page_size: cb_page.active_id().and_then(|x| x.parse().ok()).unwrap_or(7),
                shuangpin: cb_shuang.is_active(),
                scheme: cb_scheme.active_id().map(|x| x.to_string()).unwrap_or_else(|| "Xiaohe".into()),
                cloud: cb_cloud.is_active(), prediction: cb_pred.is_active(), emoji: cb_emoji.is_active(),
                fuzzy_zh: cb_f1.is_active(), fuzzy_ch: cb_f2.is_active(), fuzzy_sh: cb_f3.is_active(), fuzzy_en: cb_f4.is_active(), fuzzy_in: cb_f5.is_active(),
            };
            match apply(&s) { Ok(m) => r.set_text(&m), Err(e) => r.set_text(&format!("应用失败：{}", e)) }
        });
    }
    win.show_all();
    win.connect_destroy(|_| gtk::main_quit());
    gtk::main();
    0
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--version") { println!("doubao-ime {}", VERSION); return; }
    if args.iter().any(|a| a == "--status") { println!("{}", summary(&load_settings())); return; }
    if args.iter().any(|a| a == "--apply") {
        match apply(&load_settings()) { Ok(m) => { println!("{}", m); return; } Err(e) => { eprintln!("应用失败：{}", e); std::process::exit(1); } }
    }
    if args.iter().any(|a| a == "--help") { println!("豆包输入法设置 {}\n用法：doubao-ime-config（GTK3 设置面板） / --apply（写入 Fcitx5 配置并重载）/ --status / --version", VERSION); return; }
    std::process::exit(run_gui());
}
