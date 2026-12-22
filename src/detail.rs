//! 应用详情页：项目介绍、应用截图、README、更新日志与下载。
use crate::app::{accent_button, blend, card_frame, ghost_button, icon_button, link_text, pill, round_button, soft_frame, Ev, JithubApp};
use crate::data::{self, App};
use crate::net;
use crate::theme;
use eframe::egui::{self, Align, Align2, Color32, CursorIcon, FontId, Frame, Layout, Margin, Rounding, ScrollArea, Sense, Stroke, Ui, Vec2};
use std::sync::mpsc::Sender;

pub enum Fetch<T> {
    Loading,
    Done(T),
    Err(String),
}

pub struct Detail {
    pub full: String,
    pub platform: String,
    /// 0 项目介绍 · 1 更新日志 · 2 应用截图
    pub tab: u8,
    pub readme: Fetch<String>,
    pub release: Fetch<RelInfo>,
    pub translated: Option<String>,
}

#[derive(Clone)]
pub struct RelInfo {
    pub tag: String,
    pub name: String,
    pub published: String,
    pub body: String,
    pub assets: Vec<(String, u64)>,
}

fn trim_chars(s: &str, n: usize) -> String {
    let mut out: String = s.chars().take(n).collect();
    if s.chars().count() > n {
        out.push_str("\n…");
    }
    out
}

pub fn spawn_readme(tx: Sender<Ev>, ctx: egui::Context, full: String, token: String) {
    std::thread::spawn(move || {
        let auth = if token.is_empty() { None } else { Some(format!("Bearer {token}")) };
        let mut headers: Vec<(&str, &str)> = vec![("Accept", "application/vnd.github.raw")];
        if let Some(a) = auth.as_deref() {
            headers.push(("Authorization", a));
        }
        let mut res = net::get_string(&format!("https://api.github.com/repos/{full}/readme"), &headers, 25);
        if res.is_err() {
            res = net::get_string(&format!("https://raw.githubusercontent.com/{full}/HEAD/README.md"), &[], 25);
        }
        if res.is_err() {
            let m = net::mirror_url(net::DEFAULT_MIRROR, &format!("https://raw.githubusercontent.com/{full}/HEAD/README.md"));
            res = net::get_string(&m, &[], 30);
        }
        let res = res.map(|t| trim_chars(t.trim(), 80000));
        let _ = tx.send(Ev::Readme { key: full, res });
        ctx.request_repaint();
    });
}

pub fn spawn_release(tx: Sender<Ev>, ctx: egui::Context, full: String, token: String) {
    std::thread::spawn(move || {
        let auth = if token.is_empty() { None } else { Some(format!("Bearer {token}")) };
        let mut headers: Vec<(&str, &str)> = vec![("Accept", "application/vnd.github+json")];
        if let Some(a) = auth.as_deref() {
            headers.push(("Authorization", a));
        }
        let res = net::get_string(&format!("https://api.github.com/repos/{full}/releases/latest"), &headers, 25).and_then(|s| {
            let v: serde_json::Value = serde_json::from_str(&s).map_err(|e| format!("解析失败：{e}"))?;
            let mut assets = Vec::new();
            if let Some(arr) = v["assets"].as_array() {
                for a in arr {
                    let name = a["name"].as_str().unwrap_or("").to_string();
                    let size = a["size"].as_u64().unwrap_or(0);
                    if !name.is_empty() {
                        assets.push((name, size));
                    }
                }
            }
            Ok(RelInfo {
                tag: v["tag_name"].as_str().unwrap_or("").to_string(),
                name: v["name"].as_str().unwrap_or("").to_string(),
                published: v["published_at"].as_str().unwrap_or("").to_string(),
                body: v["body"].as_str().unwrap_or("").to_string(),
                assets,
            })
        });
        let res = match res {
            Ok(r) => Ok(r),
            Err(e) => {
                // GitHub API 未登录时限流（403/429），回退到公开发行版 Atom 源（不受 API 限额影响）
                let api_msg = if e.contains("403") || e.contains("429") {
                    format!("GitHub API 限流（{e}），可稍后重试或在设置中填写 Token")
                } else {
                    e
                };
                match net::get_string(&format!("https://github.com/{full}/releases.atom"), &[("Accept", "application/atom+xml")], 25) {
                    Ok(xml) => match parse_atom_release(&xml) {
                        Some(r) => Ok(r),
                        None => Err(api_msg),
                    },
                    Err(_) => Err(api_msg),
                }
            }
        };
        let _ = tx.send(Ev::Release { key: full, res });
        ctx.request_repaint();
    });
}

impl JithubApp {
    pub fn detail_view(&mut self, ui: &mut Ui) {
        let pal = self.pal;
        let Some(d) = self.detail.as_ref() else { return };
        let full = d.full.clone();
        let tab = d.tab;
        let mut platform = d.platform.clone();
        let Some(idx) = self.index.get(&full.to_lowercase()).copied() else {
            self.detail = None;
            return;
        };
        let app = self.catalog.apps[idx].clone();

        Frame::none().inner_margin(Margin::symmetric(26.0, 6.0)).show(ui, |ui| {
            // 顶部返回栏
            ui.horizontal(|ui| {
                if icon_button(ui, "back", 34.0, pal.text, pal.card2).clicked() {
                    self.detail = None;
                }
                ui.label(theme::txt("应用详情", 15.0, pal.text2, false));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let fav = self.store.is_favorite(&app.full_name);
                    let label = if fav { "已收藏" } else { "收藏" };
                    let w = 92.0;
                    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 34.0), Sense::click());
                    let hover = resp.hovered();
                    let bg = if fav { blend(pal.card, pal.red, 0.14) } else if hover { pal.card2 } else { pal.card };
                    ui.painter().rect_filled(rect, Rounding::same(17.0), bg);
                    ui.painter().rect_stroke(rect, Rounding::same(17.0), Stroke::new(1.0, if fav { blend(pal.border, pal.red, 0.4) } else { pal.border }));
                    let ir = egui::Rect::from_center_size(egui::pos2(rect.left() + 24.0, rect.center().y), Vec2::splat(16.0));
                    crate::icons::draw(ui.painter(), if fav { "heart" } else { "heart_o" }, ir, if fav { pal.red } else { pal.text2 });
                    ui.painter().text(egui::pos2(rect.left() + 38.0, rect.center().y), Align2::LEFT_CENTER, label, FontId::new(14.0, theme::bold_family()), if fav { pal.red } else { pal.text2 });
                    if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                        let on = self.store.toggle_favorite(&app.full_name);
                        self.persist();
                        self.toast(if on { format!("已收藏 · {}", app.title) } else { format!("已取消收藏 · {}", app.title) });
                    }
                });
            });
            ui.add_space(4.0);

            ScrollArea::vertical().id_salt(("detail-scroll", full.clone())).auto_shrink([false, false]).show(ui, |ui| {
                let avail_h = ui.available_height();
                let _ = avail_h;
                ui.horizontal_top(|ui| {
                    // ============ 左列 ============
                    ui.allocate_ui_with_layout(Vec2::new(318.0, 10.0), Layout::top_down(Align::Min), |ui| {
                        ui.set_width(318.0);
                        Frame::none().fill(pal.card).stroke(Stroke::new(1.0, pal.border)).rounding(Rounding::same(16.0)).inner_margin(Margin::symmetric(18.0, 18.0)).show(ui, |ui| {
                            ui.set_width(300.0);
                            let (ir, _) = ui.allocate_exact_size(Vec2::splat(82.0), Sense::hover());
                            self.paint_icon_at(ui, &app.full_name, &app.title, ir);
                            ui.add_space(6.0);
                            ui.label(theme::txt(&app.title, 24.0, pal.text, true));
                            let repo_resp = ui.add(egui::Label::new(theme::txt(&app.full_name, 12.5, pal.muted, false)).sense(Sense::click()));
                            if repo_resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                                net::open_external(&app.url);
                            }
                            ui.add_space(4.0);
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                let (sr, _) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                                crate::icons::draw(ui.painter(), "star_o", sr, pal.muted);
                                ui.label(theme::txt(format!("{}", thousands(app.stars)), 13.0, pal.text2, false));
                                ui.label(theme::txt("·", 13.0, pal.muted, false));
                                ui.label(theme::txt(data::cat_label(data::primary_group(&app)), 13.0, pal.text2, false));
                                if !app.license.is_empty() && app.license != "NOASSERTION" {
                                    ui.label(theme::txt("·", 13.0, pal.muted, false));
                                    ui.label(theme::txt(&app.license, 13.0, pal.muted, false));
                                }
                            });
                            if !app.version.is_empty() {
                                ui.add_space(4.0);
                                pill(ui, &app.version, pal.text2, pal.card2, 12.0);
                            }
                            ui.add_space(6.0);
                            ui.label(theme::txt(&app.summary, 15.0, pal.text, false));
                            ui.add_space(12.0);

                            // 下载框
                            Frame::none().fill(pal.card2).rounding(Rounding::same(14.0)).inner_margin(Margin::symmetric(14.0, 14.0)).show(ui, |ui| {
                                ui.set_width(272.0);
                                ui.horizontal(|ui| {
                                    let plats = app.platforms();
                                    if plats.is_empty() {
                                        ui.label(theme::txt("Web 应用", 14.5, pal.text, true));
                                    } else {
                                        // 平台选择
                                        let cur_label = data::platform_label(&platform);
                                        egui::ComboBox::from_id_salt("detail-platform").width(132.0).selected_text(theme::txt(cur_label, 14.0, pal.text, true)).show_ui(ui, |ui| {
                                            for (k, label) in &plats {
                                                if ui.selectable_label(platform == *k, *label).clicked() {
                                                    platform = k.to_string();
                                                }
                                            }
                                        });
                                    }
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if link_text(ui, "全部发行版 ↗", pal.accent, 12.5).clicked() {
                                            net::open_external(&format!("{}/releases", app.url));
                                        }
                                    });
                                });
                                ui.add_space(8.0);
                                if let Some(dl) = app.dl(&platform) {
                                    ui.horizontal(|ui| {
                                        ui.label(theme::txt(truncate_mid(&dl.name, 30), 12.3, pal.text2, false));
                                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                            ui.label(theme::txt(data::bytes(dl.size), 12.3, pal.muted, false));
                                        });
                                    });
                                    ui.add_space(8.0);
                                    if accent_button(ui, "↓  下载文件", Vec2::new(272.0, 42.0), &pal).clicked() {
                                        self.start_download(ui.ctx(), &app, &platform);
                                    }
                                    ui.add_space(6.0);
                                    ui.label(theme::txt("下载后校验文件大小。文件来自 GitHub Releases 原始地址，国内网络慢时可在设置里开启镜像加速。", 11.5, pal.muted, false));
                                } else if let Some(web) = app.web_url() {
                                    ui.label(theme::txt(format!("Web 应用：{web}"), 12.5, pal.text2, false));
                                    ui.add_space(8.0);
                                    let web_s = web.to_string();
                                    if accent_button(ui, "打开 Web 版 ↗", Vec2::new(272.0, 42.0), &pal).clicked() {
                                        net::open_external(&web_s);
                                    }
                                } else {
                                    ui.label(theme::txt("该平台暂无目录安装包，可前往 GitHub Releases 查看全部文件。", 12.5, pal.muted, false));
                                }
                            });
                            ui.add_space(12.0);
                            if link_text(ui, "访问 GitHub 仓库 ↗", pal.accent, 13.5).clicked() {
                                net::open_external(&app.url);
                            }
                            if !app.homepage.is_empty() {
                                ui.add_space(4.0);
                                let hp = app.homepage.clone();
                                if link_text(ui, &format!("官网：{}", truncate_mid(&hp, 34)), pal.accent, 12.5).clicked() {
                                    net::open_external(&hp);
                                }
                            }
                        });
                    });
                    ui.add_space(18.0);

                    // ============ 右列 ============
                    ui.vertical(|ui| {
                        let rw = ui.available_width().max(300.0);
                        ui.set_width(rw);
                        // 标签页（自绘分配矩形 + interact，避免被外层滚动区吞掉点击）
                        let mut clicked_tab: Option<u8> = None;
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            for (i, label) in ["项目介绍", "更新日志", "应用截图"].iter().enumerate() {
                                let active = tab == i as u8;
                                let col = if active { pal.accent } else { pal.text2 };
                                let (rect, r) = ui.allocate_exact_size(Vec2::new(88.0, 34.0), Sense::click());
                                if r.hovered() && !active {
                                    ui.painter().rect_filled(rect, Rounding::same(8.0), blend(pal.card, pal.border, 0.45));
                                }
                                ui.painter().text(rect.center() - Vec2::new(0.0, 2.0), Align2::CENTER_CENTER, *label, FontId::new(15.5, if active { theme::bold_family() } else { egui::FontFamily::Proportional }), col);
                                if active {
                                    ui.painter().rect_filled(egui::Rect::from_min_size(egui::pos2(rect.center().x - 22.0, rect.bottom() - 4.0), Vec2::new(44.0, 3.0)), Rounding::same(1.5), pal.accent);
                                }
                                if r.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                                    clicked_tab = Some(i as u8);
                                }
                            }
                        });
                        if let Some(t) = clicked_tab {
                            if let Some(d) = self.detail.as_mut() {
                                d.tab = t;
                            }
                        }
                        let (line, _) = ui.allocate_exact_size(Vec2::new(rw, 1.0), Sense::hover());
                        ui.painter().rect_filled(line, Rounding::ZERO, pal.border);
                        ui.add_space(10.0);

                        match tab {
                            0 => {
                                ui.label(theme::txt(&app.summary, 17.0, pal.text, true));
                                if !app.description.is_empty() && app.description != app.summary {
                                    ui.add_space(4.0);
                                    ui.label(theme::txt(&app.description, 14.0, pal.text2, false));
                                }
                                if !app.topics.is_empty() {
                                    ui.add_space(8.0);
                                    ui.horizontal_wrapped(|ui| {
                                        ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                                        for t in app.topics.iter().take(14) {
                                            pill(ui, t, pal.text2, pal.card2, 12.0);
                                        }
                                    });
                                }
                                ui.add_space(14.0);
                                // 截图预览
                                if !app.screenshots.is_empty() {
                                    ui.label(theme::txt("应用截图", 17.5, pal.text, true));
                                    ui.add_space(6.0);
                                    let cols_w = (rw - 14.0) / 2.0;
                                    let shots: Vec<String> = app.screenshots.iter().take(6).cloned().collect();
                                    let mut i = 0;
                                    while i < shots.len() {
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 14.0;
                                            for k in 0..2 {
                                                if i + k < shots.len() {
                                                    let url = shots[i + k].clone();
                                                    let r = self.remote_image(ui, &url, Vec2::new(cols_w, 200.0), 10.0);
                                                    if r.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                                                        net::open_external(&url);
                                                    }
                                                }
                                            }
                                        });
                                        ui.add_space(10.0);
                                        i += 2;
                                    }
                                }
                                ui.add_space(8.0);
                                ui.label(theme::txt("项目 README", 17.5, pal.text, true));
                                ui.add_space(4.0);
                                let (readme_state, copied) = match self.detail.as_ref() {
                                    Some(d) => (
                                        match &d.readme {
                                            Fetch::Loading => 0,
                                            Fetch::Done(t) => 1,
                                            Fetch::Err(e) => 2,
                                        },
                                        if readme_is_long(d) { true } else { false },
                                    ),
                                    None => (0, false),
                                };
                                let _ = copied;
                                match readme_state {
                                    1 => {
                                        let text = match self.detail.as_ref() {
                                            Some(d) => match &d.readme {
                                                Fetch::Done(t) => t.clone(),
                                                _ => String::new(),
                                            },
                                            None => String::new(),
                                        };
                                        let cleaned = clean_readme(&text);
                                        let shown = trim_chars(&cleaned, 5000);
                                        Frame::none().fill(pal.card).stroke(Stroke::new(1.0, pal.border)).rounding(Rounding::same(12.0)).inner_margin(Margin::symmetric(16.0, 14.0)).show(ui, |ui| {
                                            ui.set_width(rw - 34.0);
                                            ui.label(theme::txt(&shown, 13.3, pal.text2, false));
                                        });
                                        ui.add_space(6.0);
                                        if link_text(ui, "在 GitHub 上查看完整 README ↗", pal.accent, 13.0).clicked() {
                                            net::open_external(&format!("{full}#readme"));
                                        }
                                    }
                                    2 => {
                                        let msg = match self.detail.as_ref() {
                                            Some(d) => match &d.readme {
                                                Fetch::Err(e) => e.clone(),
                                                _ => String::new(),
                                            },
                                            None => String::new(),
                                        };
                                        ui.label(theme::txt(format!("README 获取失败：{msg}（项目可能没有 README，或 GitHub API 限流）"), 13.0, pal.muted, false));
                                        if ghost_button(ui, "重试获取", Vec2::new(90.0, 30.0), &pal).clicked() {
                                            let tx = self.tx.clone();
                                            let token = self.store.settings.gh_token.clone();
                                            self.detail.as_mut().unwrap().readme = Fetch::Loading;
                                            spawn_readme(tx, ui.ctx().clone(), full.clone(), token);
                                        }
                                    }
                                    _ => {
                                        ui.label(theme::txt("正在获取 README…", 13.0, pal.muted, false));
                                    }
                                }
                            }
                            1 => {
                                let state = match self.detail.as_ref().map(|d| &d.release) {
                                    Some(Fetch::Done(r)) => Some(Ok(r.clone())),
                                    Some(Fetch::Err(e)) => Some(Err(e.clone())),
                                    _ => None,
                                };
                                match state {
                                    None => {
                                        ui.label(theme::txt("正在获取最新发行说明…", 13.5, pal.muted, false));
                                    }
                                    Some(Err(e)) => {
                                        ui.label(theme::txt(format!("获取发行说明失败：{e}"), 13.5, pal.muted, false));
                                        ui.add_space(6.0);
                                        if ghost_button(ui, "重试", Vec2::new(80.0, 30.0), &pal).clicked() {
                                            let tx = self.tx.clone();
                                            let token = self.store.settings.gh_token.clone();
                                            self.detail.as_mut().unwrap().release = Fetch::Loading;
                                            spawn_release(tx, ui.ctx().clone(), full.clone(), token);
                                        }
                                    }
                                    Some(Ok(rel)) => {
                                        ui.horizontal(|ui| {
                                            pill(ui, &format!("最新版本 {}", if rel.tag.is_empty() { "—" } else { &rel.tag }), pal.green, blend(pal.card, pal.green, 0.14), 12.5);
                                            if !rel.published.is_empty() {
                                                ui.label(theme::txt(format!("发布于 {}", data::date_only(&rel.published)), 12.5, pal.muted, false));
                                            }
                                        });
                                        ui.add_space(8.0);
                                        Frame::none().fill(pal.card).stroke(Stroke::new(1.0, pal.border)).rounding(Rounding::same(12.0)).inner_margin(Margin::symmetric(16.0, 14.0)).show(ui, |ui| {
                                            ui.set_width(rw - 34.0);
                                            if rel.body.trim().is_empty() {
                                                ui.label(theme::txt("这个版本没有填写发行说明。", 13.5, pal.muted, false));
                                            } else {
                                                ui.label(theme::txt(&trim_chars(rel.body.trim(), 4000), 13.3, pal.text2, false));
                                            }
                                        });
                                        if !rel.assets.is_empty() {
                                            ui.add_space(10.0);
                                            ui.label(theme::txt(format!("发行版文件（{} 个）", rel.assets.len()), 15.0, pal.text, true));
                                            ui.add_space(4.0);
                                            for (name, size) in rel.assets.iter().take(30) {
                                                ui.horizontal(|ui| {
                                                    ui.label(theme::txt(truncate_mid(name, 56), 12.8, pal.text2, false));
                                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                        ui.label(theme::txt(data::bytes(*size), 12.3, pal.muted, false));
                                                    });
                                                });
                                            }
                                        }
                                        ui.add_space(8.0);
                                        if link_text(ui, "在 GitHub 打开发布页 ↗", pal.accent, 13.0).clicked() {
                                            net::open_external(&format!("{}/releases", app.url));
                                        }
                                    }
                                }
                            }
                            _ => {
                                if app.screenshots.is_empty() {
                                    ui.add_space(12.0);
                                    ui.label(theme::txt("这个项目在目录里没有登记应用截图。", 14.0, pal.text2, false));
                                } else {
                                    let cols_w = (rw - 14.0) / 2.0;
                                    let shots: Vec<String> = app.screenshots.iter().take(8).cloned().collect();
                                    let mut i = 0;
                                    while i < shots.len() {
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 14.0;
                                            for k in 0..2 {
                                                if i + k < shots.len() {
                                                    let url = shots[i + k].clone();
                                                    let r = self.remote_image(ui, &url, Vec2::new(cols_w, 260.0), 12.0);
                                                    if r.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                                                        net::open_external(&url);
                                                    }
                                                }
                                            }
                                        });
                                        ui.add_space(12.0);
                                        i += 2;
                                    }
                                }
                            }
                        }
                        ui.add_space(20.0);
                    });
                });
                ui.add_space(24.0);
            });
        });
        // 回写平台选择
        if let Some(d) = self.detail.as_mut() {
            d.platform = platform;
        }
    }

    pub fn _detail_unused(&self, _app: &App, _ui: &Ui) {}
}

fn readme_is_long(d: &Detail) -> bool {
    matches!(&d.readme, Fetch::Done(_))
}

/// 把 GitHub README 的原始 Markdown/HTML 粗略清洗成适合直接阅读的纯文本
pub fn clean_readme(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for raw_line in raw.lines() {
        let mut l = raw_line.trim_end().to_string();
        // HTML 注释
        loop {
            let a = l.find("<!--");
            let b = l.find("-->");
            match (a, b) {
                (Some(a), Some(b)) if b > a => {
                    l.replace_range(a..b + 3, "");
                }
                _ => break,
            }
        }
        l = strip_md_images(&l);
        l = strip_md_links(&l);
        l = strip_html_tags(&l);
        let t = l.trim_start();
        if t.starts_with("```") {
            continue;
        }
        if t.chars().all(|c| c == '-' || c == '=' || c == '*' || c == '_' || c == ' ') && !t.is_empty() {
            continue;
        }
        if t.starts_with('|') && t.chars().all(|c| c == '|' || c == '-' || c == ':' || c == ' ') {
            continue;
        }
        let mut line = t.to_string();
        // 标题：去掉开头的 #
        let hashes = line.chars().take_while(|c| *c == '#').count();
        if hashes > 0 && line[hashes..].starts_with(' ') {
            line = format!("【{}】", line[hashes..].trim());
        } else if let Some(rest) = line.strip_prefix("> ") {
            line = rest.trim().to_string();
        }
        line = line.replace("**", "").replace("__", "").replace("`", "");
        if line.starts_with('|') && line.ends_with('|') {
            line = line.trim_matches('|').split('|').map(|c| c.trim()).filter(|c| !c.is_empty()).collect::<Vec<_>>().join("  ·  ");
        }
        out.push_str(line.trim_end());
        out.push('\n');
    }
    // 压缩连续空行
    let mut res = String::with_capacity(out.len());
    let mut blanks = 0;
    for line in out.lines() {
        if line.trim().is_empty() {
            blanks += 1;
            if blanks > 1 {
                continue;
            }
        } else {
            blanks = 0;
        }
        res.push_str(line);
        res.push('\n');
    }
    res.trim().to_string()
}

fn strip_md_images(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find("![") {
        out.push_str(&rest[..i]);
        let after = &rest[i + 2..];
        if let Some(close) = after.find(']') {
            let tail = &after[close + 1..];
            if tail.starts_with('(') {
                if let Some(paren) = tail[1..].find(')') {
                    rest = &tail[1 + paren + 1..];
                    continue;
                }
            }
        }
        out.push_str("![");
        rest = after;
    }
    out.push_str(rest);
    out
}

fn strip_md_links(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find('[') {
        out.push_str(&rest[..i]);
        let after = &rest[i + 1..];
        if let Some(close) = after.find(']') {
            let tail = &after[close + 1..];
            if tail.starts_with('(') {
                if let Some(paren) = tail[1..].find(')') {
                    let label = &after[..close];
                    // 只保留可读文字（徽章式链接常为空，直接跳过）
                    out.push_str(label.trim());
                    rest = &tail[1 + paren + 1..];
                    continue;
                }
            }
        }
        out.push('[');
        rest = after;
    }
    out.push_str(rest);
    out
}

fn strip_html_tags(s: &str) -> String {
    let mut out = String::new();
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '<' {
            let mut tag = String::new();
            let mut closed = false;
            while let Some(n) = chars.peek().copied() {
                if n == '>' {
                    chars.next();
                    closed = true;
                    break;
                }
                if tag.len() > 1500 {
                    break;
                }
                tag.push(n);
                chars.next();
            }
            if closed {
                let low = tag.to_lowercase();
                let t = low.trim().trim_start_matches('/');
                if t.starts_with("br") || t.starts_with("p") || t.starts_with("div") || t.starts_with("h1") || t.starts_with("h2") || t.starts_with("h3") || t.starts_with("li") || t.starts_with("tr") || t == "hr" {
                    out.push('\n');
                }
            } else {
                out.push('<');
                out.push_str(&tag);
            }
        } else {
            out.push(c);
        }
    }
    out
}

fn thousands(n: u64) -> String {
    let s = n.to_string();
    let bytes = s.as_bytes();
    let mut out = String::new();
    for (i, c) in bytes.iter().enumerate() {
        if i > 0 && (bytes.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(*c as char);
    }
    out
}

fn truncate_mid(s: &str, max: usize) -> String {
    let count = s.chars().count();
    if count <= max {
        return s.to_string();
    }
    let head: String = s.chars().take(max / 2 - 1).collect();
    let tail: String = s.chars().skip(count - (max / 2 - 1)).collect();
    format!("{head}…{tail}")
}
fn xml_unescape(s: &str) -> String {
    let mut out = s.to_string();
    for (a, b) in [("&lt;", "<"), ("&gt;", ">"), ("&quot;", "\""), ("&#39;", "'"), ("&#x27;", "'"), ("&apos;", "'"), ("&nbsp;", " "), ("&amp;", "&")] {
        out = out.replace(a, b);
    }
    // 数字实体
    let mut res = String::new();
    let mut rest = out.as_str();
    while let Some(i) = rest.find("&#") {
        res.push_str(&rest[..i]);
        let after = &rest[i + 2..];
        if let Some(semi) = after.find(';') {
            let code_str = &after[..semi];
            let code = if let Some(hex) = code_str.strip_prefix('x').or_else(|| code_str.strip_prefix('X')) {
                u32::from_str_radix(hex, 16).ok()
            } else {
                code_str.parse::<u32>().ok()
            };
            if let Some(c) = code.and_then(char::from_u32) {
                res.push(c);
                rest = &after[semi + 1..];
                continue;
            }
        }
        res.push_str("&#");
        rest = after;
    }
    res.push_str(rest);
    res
}

fn tag_text(block: &str, tag: &str) -> String {
    let open = format!("<{tag}");
    let close = format!("</{tag}>");
    let Some(a) = block.find(&open) else { return String::new() };
    let Some(gt) = block[a..].find('>') else { return String::new() };
    let start = a + gt + 1;
    let Some(b) = block[start..].find(&close) else { return String::new() };
    xml_unescape(block[start..start + b].trim())
}

/// 解析 releases.atom 的第一个 <entry>
fn parse_atom_release(xml: &str) -> Option<RelInfo> {
    let a = xml.find("<entry")?;
    let entry = &xml[a..];
    let title = tag_text(entry, "title");
    let updated = tag_text(entry, "updated");
    let content_raw = tag_text(entry, "content");
    let body = clean_readme(&xml_unescape(&content_raw)).chars().take(4000).collect::<String>();
    if title.is_empty() && body.is_empty() {
        return None;
    }
    Some(RelInfo {
        tag: title.clone(),
        name: title,
        published: updated,
        body,
        assets: Vec::new(),
    })
}
