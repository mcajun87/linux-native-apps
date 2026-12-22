//! 页面渲染：全部由 egui 原生控件绘制，布局与文案对照上游「码仓」。
use crate::api::{self, s};
use crate::app::{open_url, App, EditState, Modal, View};
use crate::theme::{self, Palette};
use crate::ui;
use eframe::egui::{self, Align, Align2, Color32, FontId, Frame, Layout, Margin, Rounding, Sense, Stroke, Ui};
use serde_json::{json, Value};

pub fn render(app: &mut App, ui: &mut Ui) {
    let pal = app.pal;
    match app.view.clone() {
        View::Home => view_home(app, ui, &pal),
        View::Cloud => view_cloud(app, ui, &pal),
        View::Hot => view_hot(app, ui, &pal),
        View::Store => view_store(app, ui, &pal),
        View::StoreApp { full } => view_store_detail(app, ui, &pal, &full),
        View::Me => view_me(app, ui, &pal),
        View::RepoList(kind) => view_repo_list(app, ui, &pal, &kind),
        View::Repo { full, tab } => {
            view_repo_head(app, ui, &pal, &full, &tab);
            view_repo_tabs(app, ui, &pal, &full, &tab);
            match tab.as_str() {
                "code" => tab_code(app, ui, &pal, &full),
                "commits" => tab_commits(app, ui, &pal, &full),
                "issues" => tab_issues(app, ui, &pal, &full),
                "pulls" => tab_pulls(app, ui, &pal, &full),
                "releases" => tab_releases(app, ui, &pal, &full),
                "actions" => tab_actions(app, ui, &pal, &full),
                _ => {}
            }
        }
        View::Blob { .. } => view_blob(app, ui, &pal),
        View::Commit { .. } => view_commit(app, ui, &pal),
        View::Issue { .. } => view_issue(app, ui, &pal),
        View::Pull { .. } => view_pull(app, ui, &pal),
        View::Search => view_search(app, ui, &pal),
        View::User { login } => view_user(app, ui, &pal, &login),
        View::Gists => view_gists(app, ui, &pal),
        View::Notifications => view_notifs(app, ui, &pal),
    }
}

// ---------------- 小控件 ----------------
fn ico(ui: &mut Ui, pal: &Palette, ch: &str, color: Color32) {
    let (r, _) = ui.allocate_exact_size(egui::vec2(26.0, 26.0), Sense::hover());
    let a = if pal.dark { 42u8 } else { 22u8 };
    let bg = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), a);
    ui.painter().rect_filled(r, Rounding::same(7.0), bg);
    ui.painter().text(r.center(), Align2::CENTER_CENTER, ch, FontId::new(13.0, theme::bold_family()), color);
}

fn grow(ui: &mut Ui, pal: &Palette, id: impl std::hash::Hash, ch: &str, color: Color32, t1: &str, t2: &str) -> bool {
    ui::click_row(ui, pal, id, |ui| {
        ui.horizontal(|ui| {
            ico(ui, pal, ch, color);
            ui.add_space(2.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                ui.label(theme::txt(t1, 14.0, pal.fg, true));
                if !t2.is_empty() {
                    ui.label(theme::txt(t2, 12.2, pal.fg_muted, false));
                }
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(theme::txt("›", 17.0, pal.fg_muted, false));
            });
        });
    })
    .clicked()
}

fn stat_cell(ui: &mut Ui, pal: &Palette, value: &str, label: &str) {
    Frame::none().fill(pal.canvas).stroke(Stroke::new(1.0, pal.border_soft)).rounding(Rounding::same(16.0)).inner_margin(Margin::symmetric(6.0, 9.0)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.vertical_centered(|ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            ui.label(theme::txt(value, 17.5, pal.fg, true));
            ui.label(theme::txt(label, 11.5, pal.fg_muted, false));
        });
    });
}

fn parse_hex(h: &str) -> Color32 {
    let h = h.trim_start_matches('#');
    if h.len() >= 6 {
        if let (Ok(r), Ok(g), Ok(b)) = (u8::from_str_radix(&h[0..2], 16), u8::from_str_radix(&h[2..4], 16), u8::from_str_radix(&h[4..6], 16)) {
            return Color32::from_rgb(r, g, b);
        }
    }
    Color32::from_rgb(0x8b, 0x94, 0x9e)
}

fn label_pill(ui: &mut Ui, text: &str, hex: &str) {
    let rgb = parse_hex(hex);
    let lum = 0.299 * rgb.r() as f32 + 0.587 * rgb.g() as f32 + 0.114 * rgb.b() as f32;
    let fg = if lum > 150.0 { Color32::from_rgb(0x1f, 0x23, 0x28) } else { Color32::WHITE };
    Frame::none().fill(rgb).rounding(Rounding::same(20.0)).inner_margin(Margin::symmetric(8.0, 2.0)).show(ui, |ui| {
        ui.label(theme::txt(text, 11.3, fg, true));
    });
}

fn seg(ui: &mut Ui, pal: &Palette, label: &str, active: bool) -> bool {
    let b = egui::Button::new(theme::txt(label, 13.0, if active { Color32::WHITE } else { pal.fg }, active))
        .fill(if active { pal.accent } else { pal.bg })
        .stroke(Stroke::new(1.0, if active { pal.accent } else { pal.border }))
        .rounding(Rounding::same(16.0))
        .min_size(egui::vec2(0.0, 32.0));
    ui.add(b).clicked()
}

/// 仓库列表行；返回是否点击
fn repo_row(ui: &mut Ui, pal: &Palette, r: &Value) -> bool {
    let full = s(r, "full_name");
    let name = s(r, "name");
    let owner = r.get("owner").map(|o| s(o, "login")).unwrap_or_default();
    let desc = s(r, "description");
    let lang = s(r, "language");
    let stars = api::i(r, "stargazers_count");
    let private = api::b(r, "private");
    let archived = api::b(r, "archived");
    let fork = api::b(r, "fork");
    let pushed = s(r, "pushed_at");
    let id = format!("rr:{}", full);
    ui::click_row(ui, pal, id, |ui| {
        ui.horizontal(|ui| {
            ui::avatar(ui, pal, &owner, 30.0);
            ui.vertical(|ui| {
                ui.set_width((ui.available_width() - 90.0).max(140.0));
                ui.spacing_mut().item_spacing.y = 1.5;
                ui.horizontal(|ui| {
                    ui.label(theme::txt(&name, 14.2, pal.fg, true));
                    if private {
                        ui::badge(ui, pal, "私有");
                    }
                    if archived {
                        ui::pill(ui, "已归档", pal.fg, pal.yellow_soft);
                    }
                    if fork {
                        ui::badge(ui, pal, "复刻");
                    }
                });
                let mut sub: Vec<String> = vec![full.clone()];
                if !lang.is_empty() {
                    sub.push(ui::lang_name(&lang));
                }
                if !desc.is_empty() {
                    sub.push(desc.chars().take(48).collect::<String>());
                }
                if !pushed.is_empty() {
                    sub.push(format!("更新于 {}", ui::fmt_ago(&pushed)));
                }
                ui.label(theme::txt(sub.join(" · "), 12.3, pal.fg_muted, false));
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(theme::txt(format!("★ {}", ui::knum(stars)), 12.6, pal.fg, false));
            });
        });
    })
    .clicked()
}

// ---------------- 首页：仓库 ----------------
fn view_home(app: &mut App, ui: &mut Ui, pal: &Palette) {
    if !app.logged() {
        ui::empty_state(ui, pal, "还没有连接 GitHub 账号", "连接后即可浏览你的仓库、通知与云端操作");
        ui.vertical_centered(|ui| {
            if ui::btn(ui, pal, "连接 GitHub", true).clicked() {
                app.modal = Modal::Login;
                app.form.token.clear();
            }
        });
        ui.add_space(16.0);
        ui::panel(ui, pal, |ui| {
            ui.set_width(ui.available_width());
            ui.label(theme::txt("连接步骤", 14.0, pal.fg, true));
            for (i, step) in [
                "打开 GitHub 网页 → Settings → Developer settings",
                "Personal access tokens → Tokens (classic) → Generate new token",
                "勾选 repo、read:user 权限并生成令牌",
                "回到码仓填写令牌，令牌只保存在本机",
            ].iter().enumerate() {
                ui.label(theme::txt(format!("{}. {}", i + 1, step), 13.0, pal.fg_muted, false));
            }
        });
        return;
    }
    let data = app.resp.get("repos").cloned();
    match data {
        None => ui::loading(ui, pal, "仓库列表"),
        Some(Err(e)) => {
            if ui::error_box(ui, pal, &e, Some("重试")) {
                app.reload("repos");
            }
        }
        Some(Ok(v)) => {
            let arr = v.as_array().cloned().unwrap_or_default();
            ui.horizontal(|ui| {
                ui.label(theme::txt(format!("@{} · {} 个仓库", app.store.s.user(), arr.len()), 15.5, pal.fg, true));
                let upd = app.home_updated.map(|t| t.elapsed().as_secs()).unwrap_or(0);
                let ut = if upd < 5 { "刚刚".to_string() } else { format!("{} 秒前", upd) };
                ui.label(theme::txt(format!("· 更新时间：{}", ut), 12.3, pal.fg_muted, false));
                if ui::btn_sm(ui, pal, "刷新", false).clicked() {
                    app.reload("repos");
                }
            });
            ui.add_space(2.0);
            ui.horizontal_wrapped(|ui| {
                for (k, label) in [("all", "全部"), ("public", "公开"), ("private", "私有"), ("archived", "已归档")] {
                    if seg(ui, pal, label, app.home_filter == k) {
                        app.home_filter = k.to_string();
                    }
                }
                ui.add_space(6.0);
                ui.label(theme::txt("排序：", 12.3, pal.fg_muted, false));
                for (k, label) in [("updated", "最近更新"), ("stars", "星标数"), ("name", "名称")] {
                    if seg(ui, pal, label, app.home_sort == k) {
                        app.home_sort = k.to_string();
                    }
                }
            });
            if !app.search_q.trim().is_empty() {
                ui.horizontal(|ui| {
                    ui.label(theme::txt(format!("搜索关键词：「{}」", app.search_q.trim()), 12.5, pal.accent, true));
                    if ui::btn_sm(ui, pal, "清除", false).clicked() {
                        app.search_q.clear();
                    }
                });
            }
            ui::section_title(ui, pal, "操作");
            ui.label(theme::txt("云端能力", 11.5, pal.fg_muted, false));
            if grow(ui, pal, "h-new", "建", pal.accent, "新建云端仓库", "在 GitHub 上创建一个新仓库") {
                app.form.repo_name.clear();
                app.form.repo_desc.clear();
                app.form.repo_private = false;
                app.modal = Modal::NewRepo;
            }
            ui.add_space(4.0);
            if grow(ui, pal, "h-search", "搜", pal.accent, "搜索仓库 / 用户 / 代码", "在 GitHub 全站搜索") {
                app.go(View::Search);
            }
            ui.add_space(4.0);
            if grow(ui, pal, "h-stars", "星", pal.purple, "我 Star 的仓库", "收藏的仓库都在这里") {
                app.go(View::RepoList("stars".into()));
            }
            ui.add_space(4.0);
            if grow(ui, pal, "h-notifs", "知", pal.green, "通知", "未读的 Issue、PR 与讨论") {
                app.go(View::Notifications);
            }

            // 过滤 + 排序
            let kw = app.search_q.trim().to_lowercase();
            let mut list: Vec<Value> = arr
                .into_iter()
                .filter(|r| {
                    match app.home_filter.as_str() {
                        "public" => !api::b(r, "private"),
                        "private" => api::b(r, "private"),
                        "archived" => api::b(r, "archived"),
                        _ => true,
                    }
                })
                .filter(|r| {
                    if kw.is_empty() {
                        return true;
                    }
                    let hay = format!("{} {} {}", s(r, "name"), s(r, "full_name"), s(r, "description")).to_lowercase();
                    hay.contains(&kw)
                })
                .collect();
            match app.home_sort.as_str() {
                "stars" => list.sort_by(|a, b| api::i(b, "stargazers_count").cmp(&api::i(a, "stargazers_count"))),
                "name" => list.sort_by(|a, b| s(a, "name").to_lowercase().cmp(&s(b, "name").to_lowercase())),
                _ => {}
            }
            ui::section_title(ui, pal, &format!("仓库列表（{}）", list.len()));
            if list.is_empty() {
                ui::empty_state(ui, pal, "没有匹配的仓库", "换个关键词或筛选条件试试");
                return;
            }
            let mut go_full: Option<String> = None;
            for r in &list {
                if repo_row(ui, pal, r) {
                    go_full = Some(s(r, "full_name"));
                }
                ui.add_space(2.0);
            }
            if let Some(full) = go_full {
                app.store.s.touch_recent(&full);
                app.store.save();
                app.code_sub.remove(&full);
                app.go(View::Repo { full, tab: "code".into() });
            }
        }
    }
}

// ---------------- 云端首页 ----------------
fn view_cloud(app: &mut App, ui: &mut Ui, pal: &Palette) {
    if !app.logged() {
        ui::empty_state(ui, pal, "填一个访问令牌，就能完成 GitHub 的日常操作", "全部操作直连 GitHub 官方接口，令牌只保存在本机");
        ui.vertical_centered(|ui| {
            if ui::btn(ui, pal, "填写令牌", true).clicked() {
                app.modal = Modal::Login;
                app.form.token.clear();
            }
            ui.add_space(4.0);
            if ui::btn(ui, pal, "打开令牌页面", false).clicked() {
                open_url("https://github.com/settings/tokens");
            }
        });
        ui.add_space(12.0);
        ui::panel(ui, pal, |ui| {
            ui.set_width(ui.available_width());
            ui.label(theme::txt("如何生成令牌", 14.0, pal.fg, true));
            for (i, step) in [
                "打开 GitHub 网页 → 右上角头像 → Settings",
                "左侧最下方 Developer settings → Personal access tokens → Tokens (classic)",
                "Generate new token (classic)，勾选 repo、read:user",
                "复制 ghp_ 开头的令牌，回到码仓粘贴即可",
            ].iter().enumerate() {
                ui.label(theme::txt(format!("{}. {}", i + 1, step), 13.0, pal.fg_muted, false));
            }
        });
        return;
    }
    let user_v = app.resp.get("user").cloned();
    let rate_v = app.resp.get("rate").cloned();
    match user_v {
        None => ui::loading(ui, pal, "账号信息"),
        Some(Err(e)) => {
            if ui::error_box(ui, pal, &e, Some("重试")) {
                app.reload("user");
            }
        }
        Some(Ok(user)) => {
            let scopes = app.store.s.scopes.clone();
            if !scopes.is_empty() && !scopes.contains("repo") {
                Frame::none().fill(pal.yellow_soft).stroke(Stroke::new(1.0, pal.border)).rounding(Rounding::same(8.0)).inner_margin(Margin::symmetric(12.0, 9.0)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(theme::txt("这个令牌没有 repo 权限，读私有仓库、上传、关闭问题都会失败", 13.0, pal.fg, false));
                        if ui::btn_sm(ui, pal, "重填令牌", false).clicked() {
                            app.modal = Modal::Login;
                            app.form.token.clear();
                        }
                    });
                });
                ui.add_space(6.0);
            }
            let login = s(&user, "login");
            let name = s(&user, "name");
            let bio = s(&user, "bio");
            let is_org = s(&user, "type") == "Organization";
            let remaining = rate_v.as_ref().and_then(|r| r.as_ref().ok()).map(|v| format!("{}/{}", api::i(&v["resources"]["core"], "remaining"), api::i(&v["resources"]["core"], "limit"))).unwrap_or_else(|| "—".into());
            let unread = match app.resp.get("notifs_unread") {
                Some(Ok(v)) => v.as_array().map(|a| a.len()).unwrap_or(0),
                _ => 0,
            };
            let recent = app.store.s.recent.clone();

            // 头部卡片
            ui::card(ui, pal, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui::avatar(ui, pal, &login, 46.0);
                    ui.add_space(4.0);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        ui.horizontal(|ui| {
                            ui.label(theme::txt(format!("@{}", login), 19.0, pal.fg, true));
                            if is_org {
                                ui::pill(ui, "组织", pal.purple, pal.accent_soft);
                            }
                            if !name.is_empty() {
                                ui.label(theme::txt(&name, 14.0, pal.fg, false));
                            }
                        });
                        ui.label(theme::txt(if bio.is_empty() { "还没有填写简介".to_string() } else { bio.clone() }, 13.0, pal.fg_muted, false));
                    });
                });
                ui.add_space(8.0);
                let vals = [
                    (format!("{}", api::i(&user, "public_repos")), "公开仓库"),
                    (format!("{}", api::i(&user, "total_private_repos")), "私有仓库"),
                    (format!("{}", api::i(&user, "followers")), "关注者"),
                    (format!("{}", api::i(&user, "following")), "我的关注"),
                    (remaining.clone(), "剩余额度"),
                ];
                ui.columns(5, |cols| {
                    for (i, (v, l)) in vals.iter().enumerate() {
                        stat_cell(&mut cols[i], pal, v, l);
                    }
                });
            });
            ui.add_space(8.0);
            // 三张卡：未读通知 / 最近访问 / 待发操作
            let mut card_hit = [false; 3];
            let recent_first = app.store.s.recent.first().cloned();
            ui.columns(3, |cols| {
                let c0 = &mut cols[0];
                card_hit[0] = ui::click_row(c0, pal, "c-notif", |ui| {
                    ui.horizontal(|ui| {
                        ico(ui, pal, "知", pal.accent);
                        ui.vertical(|ui| {
                            ui.label(theme::txt("未读通知", 12.0, pal.fg_muted, false));
                            ui.label(theme::txt(if unread == 0 { "√ 都处理完了".to_string() } else { format!("{} 条未读", unread) }, 15.0, if unread == 0 { pal.green } else { pal.fg }, true));
                        });
                    });
                })
                .clicked();
                let c1 = &mut cols[1];
                let rf = recent_first.clone();
                card_hit[1] = ui::click_row(c1, pal, "c-recent", |ui| {
                    ui.horizontal(|ui| {
                        ico(ui, pal, "近", pal.purple);
                        ui.vertical(|ui| {
                            ui.label(theme::txt("最近访问", 12.0, pal.fg_muted, false));
                            ui.label(theme::txt(rf.clone().unwrap_or_else(|| "暂无".into()), 14.0, pal.fg, true));
                        });
                    });
                })
                .clicked();
                let c2 = &mut cols[2];
                card_hit[2] = ui::click_row(c2, pal, "c-queue", |ui| {
                    ui.horizontal(|ui| {
                        ico(ui, pal, "队", pal.green);
                        ui.vertical(|ui| {
                            ui.label(theme::txt("待发操作", 12.0, pal.fg_muted, false));
                            ui.label(theme::txt("没有积压", 15.0, pal.green, true));
                        });
                    });
                })
                .clicked();
            });
            if card_hit[0] {
                app.go(View::Notifications);
            }
            if card_hit[1] {
                if let Some(f) = recent_first.clone() {
                    app.code_sub.remove(&f);
                    app.go(View::Repo { full: f, tab: "code".into() });
                }
            }
            // 多账号切换
            if app.store.s.accounts.len() > 1 {
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label(theme::txt("切换账号：", 12.3, pal.fg_muted, false));
                    let accs = app.store.s.accounts.clone();
                    let mut switch_to: Option<String> = None;
                    for a in &accs {
                        let active = a.login == app.store.s.current;
                        if ui::pill(ui, &format!("@{}", a.login), if active { Color32::WHITE } else { pal.fg }, if active { pal.accent } else { pal.card2 }).interact(Sense::click()).clicked() && !active {
                            switch_to = Some(a.login.clone());
                        }
                    }
                    if let Some(l) = switch_to {
                        app.store.s.current = l.clone();
                        app.store.s.scopes.clear();
                        app.store.save();
                        app.invalidate_all();
                        app.toast_ok(format!("已切换到 @{}", l));
                    }
                });
            }
            // 近 30 天活跃
            ui::section_title(ui, pal, "近 30 天活跃");
            ui::card(ui, pal, |ui| {
                ui.set_width(ui.available_width());
                let ev_tag = format!("events:{}", login);
                match app.resp.get(&ev_tag).cloned() {
                    None => ui::loading(ui, pal, "活跃记录"),
                    Some(Err(e)) => { ui.label(theme::txt(format!("活跃记录加载失败：{}", e), 12.5, pal.fg_muted, false)); }
                    Some(Ok(evs)) => {
                        let arr = evs.as_array().cloned().unwrap_or_default();
                        let mut counts = [0i64; 30];
                        let today = chrono::Local::now().date_naive();
                        for ev in &arr {
                            if s(ev, "type") == "PushEvent" {
                                if let Ok(dt) = chrono::DateTime::parse_from_rfc3339(&s(ev, "created_at")) {
                                    let day = dt.with_timezone(&chrono::Local).date_naive();
                                    let diff = (today - day).num_days();
                                    if (0..30).contains(&diff) {
                                        let size = ev.get("payload").map(|p| api::i(p, "size")).unwrap_or(0).max(1);
                                        counts[(29 - diff) as usize] += size;
                                    }
                                }
                            }
                        }
                        let maxc = counts.iter().copied().max().unwrap_or(1).max(1) as f32;
                        let total: i64 = counts.iter().sum();
                        ui.horizontal(|ui| {
                            ui.label(theme::txt(format!("近 30 天共推送 {} 次提交", total), 13.0, pal.fg, true));
                            ui.label(theme::txt(format!("· {} 条公开事件", arr.len()), 12.3, pal.fg_muted, false));
                        });
                        ui.add_space(4.0);
                        let avail = ui.available_width();
                        let (rect, _) = ui.allocate_exact_size(egui::vec2(avail, 72.0), Sense::hover());
                        let n = 30;
                        let gap = 3.5;
                        let bw = ((rect.width() - gap * (n as f32 - 1.0)) / n as f32).max(2.0);
                        for i in 0..n {
                            let h = 6.0 + (counts[i] as f32 / maxc) * 36.0;
                            let x = rect.left() + i as f32 * (bw + gap);
                            let bar = egui::Rect::from_min_max(egui::pos2(x, rect.bottom() - h), egui::pos2(x + bw, rect.bottom()));
                            let color = if counts[i] == 0 { pal.card2 } else { pal.green };
                            ui.painter().rect_filled(bar, Rounding::same(3.0), color);
                        }
                        ui.horizontal(|ui| {
                            ui.label(theme::txt("30 天前", 11.0, pal.fg_muted, false));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.label(theme::txt("今天", 11.0, pal.fg_muted, false));
                            });
                        });
                    }
                }
            });

            // 我的仓库
            ui::section_title(ui, pal, "我的仓库");
            let mut nav: Option<View> = None;
            let mut open_modal: Option<Modal> = None;
            let login2 = login.clone();
            if grow(ui, pal, "c-all", "仓", pal.accent, "全部仓库", &format!("@{} 名下的仓库按最近更新排列", login)) {
                nav = Some(View::Home);
            }
            ui.add_space(4.0);
            if grow(ui, pal, "c-new", "建", pal.green, "新建仓库", "创建一个新的云端仓库") {
                app.form.repo_name.clear();
                app.form.repo_desc.clear();
                app.form.repo_private = false;
                open_modal = Some(Modal::NewRepo);
            }
            ui.add_space(4.0);
            if grow(ui, pal, "c-stars", "星", pal.purple, "我 Star 的仓库", "收藏的仓库都在这里") {
                nav = Some(View::RepoList("stars".into()));
            }
            ui.add_space(4.0);
            if grow(ui, pal, "c-issues", "问", pal.red, "我打开的 Issue", &format!("is:issue is:open author:{}", login)) {
                app.submitted = Some(("issues".into(), format!("is:issue is:open author:{}", login)));
                app.search_kind = "issues".into();
                app.search_q2 = format!("is:issue is:open author:{}", login);
                nav = Some(View::Search);
            }
            ui.add_space(4.0);
            if grow(ui, pal, "c-pulls", "合", pal.green, "我提的 PR", &format!("is:pr author:{}", login)) {
                app.submitted = Some(("issues".into(), format!("is:pr author:{}", login)));
                app.search_kind = "issues".into();
                app.search_q2 = format!("is:pr author:{}", login);
                nav = Some(View::Search);
            }
            ui.add_space(4.0);
            if grow(ui, pal, "c-notifs", "知", pal.accent, "通知", &format!("未读 {} 条 · 全部通知", unread)) {
                nav = Some(View::Notifications);
            }
            ui.add_space(4.0);
            if grow(ui, pal, "c-gists", "片", pal.purple, "代码片段（Gist）", "查看你的 Gist 列表") {
                nav = Some(View::Gists);
            }

            ui::section_title(ui, pal, "发现");
            if grow(ui, pal, "c-search", "搜", pal.accent, "搜索仓库 / 用户 / 代码 / 问题", "在全站范围内查找") {
                nav = Some(View::Search);
            }
            ui.add_space(4.0);
            if grow(ui, pal, "c-profile", "我", pal.purple, "我的主页", &format!("查看 @{} 的公开主页", login)) {
                nav = Some(View::User { login: login2 });
            }

            ui::section_title(ui, pal, "账号");
            if grow(ui, pal, "c-look", "观", pal.accent, "外观与阅读", "深浅色、字号、密度、强调色、代码高亮") {
                nav = Some(View::Me);
            }
            ui.add_space(4.0);
            if grow(ui, pal, "c-storage", "存", pal.green, "存储与缓存", &format!("当前内存缓存 {} 条接口响应", app.resp.len())) {
                open_modal = Some(Modal::Storage);
            }
            ui.add_space(4.0);
            if grow(ui, pal, "c-about", "关", pal.purple, "关于码仓", &format!("码仓 v{} · 原生桌面版", crate::store::APP_VER)) {
                open_modal = Some(Modal::About);
            }
            ui.add_space(4.0);
            if grow(ui, pal, "c-token", "换", pal.red, "更换令牌", "重新填写或切换账号") {
                app.form.token.clear();
                open_modal = Some(Modal::Login);
            }
            ui.add_space(8.0);
            ui.vertical_centered(|ui| {
                if let Some(Ok(v)) = &rate_v {
                    let core = &v["resources"]["core"];
                    let reset_ts = api::i(core, "reset");
                    let reset_dt = chrono::DateTime::from_timestamp(reset_ts, 0).map(|d| d.with_timezone(&chrono::Local).format("%H:%M").to_string()).unwrap_or_default();
                    ui.label(theme::txt(format!("接口额度 {}/{} · 每小时重置（下次 {}）", api::i(core, "remaining"), api::i(core, "limit"), reset_dt), 11.8, pal.fg_muted, false));
                }
                ui.label(theme::txt(format!("码仓 v{}", crate::store::APP_VER), 11.5, pal.fg_muted, false));
            });
            if let Some(md) = open_modal {
                app.modal = md;
            }
            if let Some(v) = nav {
                if let View::Repo { ref full, .. } = v {
                    app.code_sub.remove(full);
                }
                app.go(v);
            }
        }
    }
}

// ---------------- 热门 ----------------
fn asset_kind(name: &str) -> &'static str {
    let n = name.to_lowercase();
    if n.ends_with(".apk") || n.ends_with(".aab") || n.ends_with(".xapk") || n.ends_with(".apks") { "android" }
    else if n.ends_with(".exe") || n.ends_with(".msi") || n.ends_with(".msix") || n.ends_with(".msixbundle") { "windows" }
    else if n.ends_with(".deb") || n.ends_with(".rpm") || n.ends_with(".appimage") { "linux" }
    else if n.ends_with(".ipa") { "ios" }
    else if n.ends_with(".dmg") || n.ends_with(".pkg") { "macos" }
    else if n.ends_with(".zip") || n.ends_with(".7z") || n.ends_with(".tar.gz") || n.ends_with(".tgz") { "archive" }
    else { "other" }
}

fn asset_kind_label(k: &str) -> &'static str {
    match k {
        "android" => "Android", "windows" => "Windows", "linux" => "Linux",
        "ios" => "iOS", "macos" => "macOS", "archive" => "压缩包", _ => "文件",
    }
}

fn view_store(app: &mut App, ui: &mut Ui, pal: &Palette) {
    ui.horizontal(|ui| {
        ui.label(theme::txt("GitHub 软件商店", 21.0, pal.fg, true));
        ui::pill(ui, "开源客户端", pal.accent, pal.accent_soft);
    });
    ui.label(theme::txt("发现 GitHub 上可下载的 Windows / Android / Linux / iOS 软件；安装前请核对项目来源与许可证。", 12.8, pal.fg_muted, false));
    ui.add_space(8.0);
    let mut do_search = false;
    ui.horizontal(|ui| {
        let resp = ui::text_input(ui, pal, "storeq", &mut app.store_q, "搜索软件名、关键词或仓库 owner/repo…", (ui.available_width() - 96.0).max(160.0));
        if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            do_search = true;
        }
        if ui::btn(ui, pal, "搜索", true).clicked() {
            do_search = true;
        }
    });
    ui.add_space(6.0);
    let mut pick: Option<usize> = None;
    ui.horizontal_wrapped(|ui| {
        for (i, label) in ["热门推荐", "最近更新", "安卓 APK", "Windows", "Linux", "iOS"].iter().enumerate() {
            if seg(ui, pal, label, app.store_kind == i && app.store_submitted.is_empty() && app.store_q.trim().is_empty()) {
                pick = Some(i);
            }
        }
    });
    if let Some(i) = pick {
        app.store_kind = i;
        app.store_q.clear();
        app.store_submitted.clear();
        app.reload("store:");
    }
    if do_search {
        app.store_submitted = app.store_q.trim().to_string();
        app.store_kind = 0;
        app.reload("store:");
    }
    ui.add_space(8.0);
    let (_, _, title) = app.store_spec();
    let tag = format!("store:{}:{}", app.store_kind, app.store_submitted);
    match app.resp.get(&tag).cloned() {
        None => ui::loading(ui, pal, "正在发现可下载的开源软件"),
        Some(Err(e)) => {
            if ui::error_box(ui, pal, &e, Some("重试")) {
                app.reload("store:");
            }
        }
        Some(Ok(v)) => {
            let items = api::arr(&v, "items");
            let total = api::i(&v, "total_count");
            ui.label(theme::txt(format!("{title} · 共 {total} 个结果（显示前 {} 个）", items.len()), 12.5, pal.fg_muted, true));
            ui.add_space(4.0);
            if items.is_empty() {
                ui::empty_state(ui, pal, "没有找到可下载软件", "换个关键词或分类试试");
                return;
            }
            let mut go: Option<String> = None;
            for r in &items {
                let full = s(r, "full_name");
                if repo_row(ui, pal, r) {
                    go = Some(full);
                }
                ui.add_space(2.0);
            }
            if let Some(full) = go {
                app.go(View::StoreApp { full });
            }
        }
    }
}

fn view_store_detail(app: &mut App, ui: &mut Ui, pal: &Palette, full: &str) {
    let tag = format!("repo:{full}");
    let data = app.resp.get(&tag).cloned();
    match data {
        None => ui::loading(ui, pal, "软件信息"),
        Some(Err(e)) => {
            if ui::error_box(ui, pal, &e, Some("重试")) {
                app.reload(&tag);
            }
        }
        Some(Ok(repo)) => {
            let name = s(&repo, "name");
            let desc = s(&repo, "description");
            let html = s(&repo, "html_url");
            let lang = s(&repo, "language");
            let stars = api::i(&repo, "stargazers_count");
            let forks = api::i(&repo, "forks_count");
            let topics = repo.get("topics").and_then(|t| t.as_array()).cloned().unwrap_or_default();
            ui::card(ui, pal, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(theme::txt(if name.is_empty() { full.rsplit('/').next().unwrap_or(full) } else { &name }, 19.0, pal.fg, true));
                    ui.label(theme::txt(full, 12.2, pal.fg_muted, false));
                });
                if !desc.is_empty() {
                    ui.add_space(3.0);
                    ui.label(theme::txt(&desc, 13.5, pal.fg, false));
                }
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    ui::pill(ui, &format!("★ {}", ui::knum(stars)), pal.accent, pal.accent_soft);
                    ui::pill(ui, &format!("{} 复刻", ui::knum(forks)), pal.fg_muted, pal.card2);
                    if !lang.is_empty() { ui::pill(ui, &ui::lang_name(&lang), pal.fg_muted, pal.card2); }
                    for t in topics.iter().take(8) { if let Some(tx) = t.as_str() { ui::pill(ui, &format!("# {tx}"), pal.fg_muted, pal.card2); } }
                });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui::btn_sm(ui, pal, "在浏览器打开仓库", false).clicked() && !html.is_empty() { open_url(&html); }
                    if ui::btn_sm(ui, pal, "刷新", false).clicked() { app.reload(&format!("releases:{full}")); app.reload(&tag); }
                });
            });
            ui.add_space(8.0);
            ui.label(theme::txt("发布版本与下载", 15.0, pal.fg, true));
            ui.add_space(4.0);
            tab_releases(app, ui, pal, full);
        }
    }
}

fn view_hot(app: &mut App, ui: &mut Ui, pal: &Palette) {
    ui.horizontal(|ui| {
        for (i, label) in ["全站热门", "我的星标", "我的仓库"].iter().enumerate() {
            if seg(ui, pal, label, app.hot_kind == i) {
                app.hot_kind = i;
            }
        }
    });
    if !app.logged() {
        ui::empty_state(ui, pal, "先填云端访问令牌，才能看热门排行", "令牌只保存在本机，不会上传到任何第三方");
        ui.vertical_centered(|ui| {
            if ui::btn(ui, pal, "去填写", true).clicked() {
                app.modal = Modal::Login;
                app.form.token.clear();
            }
        });
        return;
    }
    let (tag, title) = match app.hot_kind {
        1 => ("hot:starred", "我的星标"),
        2 => ("hot:mine", "我的仓库"),
        _ => ("hot:all", "全站热门"),
    };
    let data = app.resp.get(tag).cloned();
    match data {
        None => ui::loading(ui, pal, &format!("{}排行", title)),
        Some(Err(e)) => {
            if ui::error_box(ui, pal, &e, Some("重试")) {
                app.reload(tag);
            }
        }
        Some(Ok(v)) => {
            let mut items = if app.hot_kind == 0 { api::arr(&v, "items") } else { v.as_array().cloned().unwrap_or_default() };
            if app.hot_kind != 0 {
                items.sort_by(|a, b| api::i(b, "stargazers_count").cmp(&api::i(a, "stargazers_count")));
            }
            let total = items.len();
            if total == 0 {
                ui::empty_state(ui, pal, "暂无数据", "换个榜单看看");
                return;
            }
            let mut go_full: Option<String> = None;
            for (i, r) in items.iter().enumerate() {
                let full = s(r, "full_name");
                let name = s(r, "name");
                let lang = s(r, "language");
                let desc = s(r, "description");
                let stars = api::i(r, "stargazers_count");
                let pushed = s(r, "pushed_at");
                let private = api::b(r, "private");
                let rank_color = match i {
                    0 => Color32::from_rgb(0xd4, 0x9e, 0x2a),
                    1 => Color32::from_rgb(0x8b, 0x94, 0x9e),
                    2 => Color32::from_rgb(0xc0, 0x7a, 0x3a),
                    _ => pal.fg_muted,
                };
                let clicked = ui::click_row(ui, pal, ("hotrow", &full), |ui| {
                    ui.horizontal(|ui| {
                        let (rr, _) = ui.allocate_exact_size(egui::vec2(30.0, 26.0), Sense::hover());
                        ui.painter().text(rr.center(), Align2::CENTER_CENTER, format!("{}", i + 1), FontId::new(if i < 3 { 16.0 } else { 13.5 }, if i < 3 { theme::bold_family() } else { egui::FontFamily::Proportional }), rank_color);
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 1.0;
                            ui.horizontal(|ui| {
                                ui.label(theme::txt(&name, 14.5, pal.fg, true));
                                if private {
                                    ui::badge(ui, pal, "私有");
                                }
                            });
                            let mut sub = vec![full.clone()];
                            if !lang.is_empty() {
                                sub.push(ui::lang_name(&lang));
                            }
                            if !desc.is_empty() {
                                sub.push(desc.chars().take(56).collect::<String>());
                            }
                            if !pushed.is_empty() {
                                sub.push(format!("更新于 {}", ui::fmt_ago(&pushed)));
                            }
                            ui.label(theme::txt(sub.join(" · "), 12.3, pal.fg_muted, false));
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(theme::txt(format!("★ {}", ui::knum(stars)), 13.0, pal.fg, true));
                        });
                    });
                })
                .clicked();
                if clicked {
                    go_full = Some(full);
                }
                ui.add_space(2.0);
            }
            ui.add_space(6.0);
            ui.vertical_centered(|ui| {
                ui.label(theme::txt(format!("共 {} 个仓库 · 点任意一行进入", total), 12.3, pal.fg_muted, false));
            });
            if let Some(full) = go_full {
                app.store.s.touch_recent(&full);
                app.store.save();
                app.code_sub.remove(&full);
                app.go(View::Repo { full, tab: "code".into() });
            }
        }
    }
}

// ---------------- 我的（设置） ----------------
fn view_me(app: &mut App, ui: &mut Ui, pal: &Palette) {
    let dark_now = pal.dark;
    let user = app.store.s.user().to_string();
    let accounts_n = app.store.s.accounts.len();
    let ep_default = app.store.s.is_default_api();
    let ep_api = app.store.s.api.clone();
    let timeout = app.store.s.timeout;

    ui::section_title(ui, pal, "账号");
    let t2 = if user.is_empty() { "未连接".to_string() } else { format!("{} · 已保存令牌{}", user, if accounts_n > 1 { format!(" · 共 {} 个账号可切", accounts_n) } else { String::new() }) };
    if grow(ui, pal, "me-acct", "钥", pal.accent, "云端账号与令牌", &t2) {
        app.form.token.clear();
        app.modal = Modal::Login;
    }
    ui.add_space(4.0);
    if grow(ui, pal, "me-revoke", "票", pal.red, "令牌管理 / 吊销", if user.is_empty() { "本机没有令牌，可去网页删除历史令牌" } else { "在 GitHub 侧真正作废当前令牌" }) {
        app.modal = Modal::Revoke;
    }
    ui.add_space(4.0);
    if grow(ui, pal, "me-check", "检", pal.green, "令牌存储自检", if user.is_empty() { "尚未保存令牌" } else { "令牌已保存，可正常调用接口" }) {
        app.modal = Modal::TokenCheck;
    }
    ui.add_space(4.0);
    let ep_sub = format!("{} · 超时 {}s", if ep_default { "官方地址 · 连不上可换成镜像".to_string() } else { ep_api.clone() }, timeout);
    if grow(ui, pal, "me-ep", "网", pal.purple, "接口与网络", &ep_sub) {
        app.form.api = app.store.s.api.clone();
        app.form.upload = app.store.s.upload.clone();
        app.form.timeout = app.store.s.timeout.to_string();
        app.modal = Modal::Endpoint;
    }

    ui::section_title(ui, pal, "上传");
    if grow(ui, pal, "me-upload", "传", pal.accent, "上传到云端仓库", "先选仓库，再在代码页新建或编辑文件") {
        app.go(View::RepoList("mine".into()));
    }

    ui::section_title(ui, pal, "外观");
    let theme_sub = match app.store.s.theme.as_str() {
        "auto" => format!("当前：跟随系统（{}）", if dark_now { "深色" } else { "浅色" }),
        "dark" => "当前：深色".to_string(),
        _ => "当前：浅色".to_string(),
    };
    if grow(ui, pal, "me-theme", "色", pal.accent, "深浅色模式", &theme_sub) {
        app.store.s.theme = match app.store.s.theme.as_str() {
            "light" => "dark".into(),
            "dark" => "auto".into(),
            _ => "light".into(),
        };
        app.store.save();
    }
    ui.add_space(4.0);
    let fs_label = match app.store.s.fs.as_str() { "s" => "小", "l" => "大", _ => "标准" };
    if grow(ui, pal, "me-fs", "字", pal.purple, "字号", &format!("当前：{}（点击切换）", fs_label)) {
        app.store.s.fs = match app.store.s.fs.as_str() { "m" => "s".into(), "s" => "l".into(), _ => "m".into() };
        app.store.save();
    }
    ui.add_space(4.0);
    let dn_label = match app.store.s.density.as_str() { "s" => "紧凑", "l" => "宽松", _ => "标准" };
    if grow(ui, pal, "me-dn", "密", pal.green, "显示密度", &format!("当前：{}（点击切换）", dn_label)) {
        app.store.s.density = match app.store.s.density.as_str() { "m" => "s".into(), "s" => "l".into(), _ => "m".into() };
        app.store.save();
    }
    ui.add_space(4.0);
    let acc_label = match app.store.s.accent.as_str() { "green" => "青绿", "purple" => "紫韵（M3 默认）", "orange" => "琥珀", "blue" => "晴蓝", _ => "紫韵（M3 默认）" };
    if grow(ui, pal, "me-accent", "彩", pal.accent, "Material You 色调", &format!("当前：{}（点击切换）", acc_label)) {
        app.store.s.accent = match app.store.s.accent.as_str() { "" => "green".into(), "green" => "blue".into(), "blue" => "orange".into(), _ => String::new() };
        app.store.save();
    }
    ui.add_space(4.0);
    let mono_label = match app.store.s.mono.as_str() { "mono" => "等宽优先", "tight" => "紧凑等宽", _ => "跟随系统" };
    if grow(ui, pal, "me-mono", "体", pal.purple, "代码字体", &format!("当前：{}（点击切换）", mono_label)) {
        app.store.s.mono = match app.store.s.mono.as_str() { "" => "mono".into(), "mono" => "tight".into(), _ => String::new() };
        app.store.save();
    }
    ui.add_space(4.0);
    let hl_on = app.store.s.hl;
    if grow(ui, pal, "me-hl", "亮", pal.green, "代码高亮", if hl_on { "已开启 · 按语言着色，本地计算" } else { "已关闭 · 纯文本" }) {
        app.store.s.hl = !hl_on;
        app.store.save();
    }
    ui.add_space(4.0);
    if grow(ui, pal, "me-cmd", "键", pal.accent, "快捷跳转", "命令面板 · 搜仓库、直达任意功能（Ctrl+K）") {
        app.cmd_q.clear();
        app.modal = Modal::Command;
    }
    ui.add_space(4.0);
    let zh_on = app.store.s.zh;
    if grow(ui, pal, "me-zh", "译", pal.purple, "自动中文化", if zh_on { "已开启 · 界面与语言名称为中文" } else { "已关闭" }) {
        app.store.s.zh = !zh_on;
        app.store.save();
    }

    ui::section_title(ui, pal, "存储");
    if grow(ui, pal, "me-cache", "清", pal.green, "清理浏览缓存", &format!("{} 条 · 点击查看并清理", app.resp.len())) {
        app.modal = Modal::Storage;
    }

    ui::section_title(ui, pal, "排查");
    if grow(ui, pal, "me-diag", "诊", pal.red, "诊断与基准", "接口地址、账号、缓存 · 出问题导出报告") {
        app.modal = Modal::Diag;
    }

    ui::section_title(ui, pal, "关于");
    if grow(ui, pal, "me-update", "新", pal.accent, "检查更新", &format!("当前 v{} · 连不上也能打开在线最新版", crate::store::APP_VER)) {
        app.update_info = None;
        app.modal = Modal::Update;
    }
    ui.add_space(4.0);
    if grow(ui, pal, "me-crash", "志", pal.fg_muted, "导出诊断信息", "复制诊断信息到剪贴板，方便定位问题") {
        let txt = format!(
            "码仓 v{} 原生桌面版\n系统：{} {}\nAPI：{}\n超时：{}s\n账号：{}\n令牌：{}\n缓存：{} 条\n最近访问：{}",
            crate::store::APP_VER,
            std::env::consts::OS,
            std::env::consts::ARCH,
            app.store.s.api_base(),
            app.store.s.timeout,
            if user.is_empty() { "未连接".to_string() } else { format!("@{}", user) },
            if app.store.s.token().is_empty() { "无".to_string() } else { "已保存".to_string() },
            app.resp.len(),
            app.store.s.recent.join("、"),
        );
        ui.ctx().copy_text(txt);
        app.toast_ok("诊断信息已复制到剪贴板");
    }
    ui.add_space(10.0);
    if grow(ui, pal, "me-exit", "退", pal.red, "退出软件", "仅关闭码仓窗口，不执行任何系统关机、重启、睡眠或锁屏操作") {
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
    }
    ui.add_space(18.0);
    ui.vertical_centered(|ui| {
        ui.label(theme::txt(format!("码仓 v{}", crate::store::APP_VER), 12.0, pal.fg_muted, false));
    });
}

// ---------------- 仓库列表（我的仓库 / 我 Star 的） ----------------
fn view_repo_list(app: &mut App, ui: &mut Ui, pal: &Palette, kind: &str) {
    let (tag, title, empty_sub) = if kind == "mine" {
        ("repos", "我的仓库", "在首页新建一个云端仓库吧")
    } else {
        ("starred_repos", "我 Star 的仓库", "在仓库页点「星标」收藏感兴趣的仓库")
    };
    ui.horizontal(|ui| {
        ui.label(theme::txt(title, 19.0, pal.fg, true));
        if ui::btn_sm(ui, pal, "刷新", false).clicked() {
            app.reload(tag);
        }
    });
    if !app.logged() {
        ui::empty_state(ui, pal, "还没有连接 GitHub 账号", "连接后才能查看");
        return;
    }
    match app.resp.get(tag).cloned() {
        None => ui::loading(ui, pal, title),
        Some(Err(e)) => {
            if ui::error_box(ui, pal, &e, Some("重试")) {
                app.reload(tag);
            }
        }
        Some(Ok(v)) => {
            let arr = v.as_array().cloned().unwrap_or_default();
            if arr.is_empty() {
                ui::empty_state(ui, pal, "这里还是空的", empty_sub);
                return;
            }
            ui.label(theme::txt(format!("共 {} 个仓库", arr.len()), 12.5, pal.fg_muted, false));
            ui.add_space(4.0);
            let mut go_full: Option<String> = None;
            for r in &arr {
                if repo_row(ui, pal, r) {
                    go_full = Some(s(r, "full_name"));
                }
                ui.add_space(2.0);
            }
            if let Some(full) = go_full {
                app.store.s.touch_recent(&full);
                app.store.save();
                app.code_sub.remove(&full);
                app.go(View::Repo { full, tab: "code".into() });
            }
        }
    }
}

// ---------------- 仓库主页 ----------------
fn view_repo_head(app: &mut App, ui: &mut Ui, pal: &Palette, full: &str, tab: &str) {
    let rtag = format!("repo:{full}");
    let repo = match app.resp.get(&rtag).cloned() {
        None => {
            ui::loading(ui, pal, "仓库信息");
            return;
        }
        Some(Err(e)) => {
            if ui::error_box(ui, pal, &e, Some("重试")) {
                app.reload(&rtag);
            }
            return;
        }
        Some(Ok(v)) => v,
    };
    let name = s(&repo, "name");
    let desc = s(&repo, "description");
    let private = api::b(&repo, "private");
    let archived = api::b(&repo, "archived");
    let stars = api::i(&repo, "stargazers_count");
    let forks = api::i(&repo, "forks_count");
    let watchers = api::i(&repo, "subscribers_count");
    let open_issues = api::i(&repo, "open_issues_count");
    let lang = s(&repo, "language");
    let size = api::i(&repo, "size");
    let pushed = s(&repo, "pushed_at");
    let starred = matches!(app.resp.get(&format!("starred:{full}")), Some(Ok(Value::Bool(true))));

    ui.horizontal_wrapped(|ui| {
        ui.label(theme::txt(&name, 21.0, pal.fg, true));
        if private {
            ui::badge(ui, pal, "私有仓库");
        } else {
            ui::pill(ui, "公开仓库", pal.green, pal.green_soft);
        }
        if archived {
            ui::pill(ui, "已归档", pal.fg, pal.yellow_soft);
        }
        ui.label(theme::txt(full, 12.5, pal.fg_muted, false));
    });
    ui.add_space(2.0);
    if desc.is_empty() {
        ui.label(theme::txt("暂无简介", 13.8, pal.fg_muted, false));
    } else {
        ui.label(theme::txt(desc, 13.8, pal.fg, false));
    }
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        ui.label(theme::txt(format!("★ {} 星标", ui::knum(stars)), 12.8, pal.fg, false));
        ui.label(theme::txt(format!("· {} 复刻", ui::knum(forks)), 12.8, pal.fg_muted, false));
        ui.label(theme::txt(format!("· {} 关注", ui::knum(watchers)), 12.8, pal.fg_muted, false));
        ui.label(theme::txt(format!("· {} 待办", ui::knum(open_issues)), 12.8, pal.fg_muted, false));
        if !lang.is_empty() {
            ui.label(theme::txt(format!("· {}", ui::lang_name(&lang)), 12.8, pal.fg_muted, false));
        }
    });
    ui.add_space(6.0);
    // 操作条
    ui.horizontal_wrapped(|ui| {
        let star_label = if starred { "已星标" } else { "星标" };
        let sb = ui::btn(ui, pal, star_label, starred);
        if sb.clicked() {
            if !app.logged() {
                app.form.token.clear();
                app.modal = Modal::Login;
            } else if !app.star_pending.contains(full) {
                app.star_pending.insert(full.to_string());
                let inv = vec![format!("starred:{full}"), format!("repo:{full}"), "hot:".to_string(), "repos".to_string(), "starred_repos".to_string(), "userrepos:".to_string()];
                let invs: Vec<&str> = inv.iter().map(|x| x.as_str()).collect();
                if starred {
                    app.act_full(full, "DELETE", &format!("/user/starred/{full}"), None, "已取消星标", &invs, None, false, false);
                } else {
                    app.act_full(full, "PUT", &format!("/user/starred/{full}"), None, "已星标", &invs, None, false, false);
                }
            }
        }
        if ui::btn(ui, pal, "复刻", false).clicked() {
            if !app.logged() {
                app.modal = Modal::Login;
            } else {
                app.act("POST", &format!("/repos/{full}/forks"), None, "已发起复刻，稍后可在你的仓库里看到", &["repos"]);
            }
        }
        if ui::btn(ui, pal, "分享", false).clicked() {
            let url = format!("https://github.com/{full}");
            ui.ctx().copy_text(url);
            app.toast_ok("仓库链接已复制到剪贴板");
        }
        if ui::btn(ui, pal, "刷新", false).clicked() {
            app.reload(&format!("repo:{full}"));
            app.reload(&format!("contents:{full}:"));
            app.reload(&format!("commits:{full}:"));
            app.reload(&format!("readme:{full}:"));
            app.toast_ok("已刷新");
        }
    });
    if tab == "code" {
        ui.add_space(6.0);
        let pushed_label = if pushed.is_empty() { "—".to_string() } else { ui::fmt_ago(&pushed) };
        let lang_label = if lang.is_empty() { "—".to_string() } else { lang.clone() };
        let size_label = ui::fmt_bytes((size.max(0) as u64) * 1024);
        ui.columns(4, |cols| {
            stat_cell(&mut cols[0], pal, &format!("{}", open_issues), "待办");
            stat_cell(&mut cols[1], pal, &size_label, "体积");
            stat_cell(&mut cols[2], pal, &lang_label, "主要语言");
            stat_cell(&mut cols[3], pal, &pushed_label, "最近提交");
        });
    }
    ui.add_space(8.0);
}

fn view_repo_tabs(app: &mut App, ui: &mut Ui, pal: &Palette, full: &str, tab: &str) {
    let mut nav: Option<String> = None;
    ui.horizontal_wrapped(|ui| {
        for (key, label) in [("code", "代码"), ("commits", "提交"), ("issues", "问题"), ("pulls", "合并"), ("releases", "发布"), ("actions", "流水线")] {
            let active = tab == key;
            let b = egui::Button::new(theme::txt(label, 13.8, if active { pal.accent } else { pal.fg_muted }, active))
                .fill(if active { pal.accent_soft } else { Color32::TRANSPARENT })
                .stroke(Stroke::NONE)
                .rounding(Rounding::same(7.0))
                .min_size(egui::vec2(64.0, 30.0));
            if ui.add(b).clicked() && !active {
                nav = Some(key.to_string());
            }
        }
    });
    hline_local(ui, pal);
    ui.add_space(6.0);
    if let Some(k) = nav {
        if k == "issues" {
            app.issue_state = "open".into();
        }
        if k == "pulls" {
            app.pull_state = "open".into();
        }
        app.go(View::Repo { full: full.to_string(), tab: k });
    }
}

fn hline_local(ui: &mut Ui, pal: &Palette) {
    let w = ui.available_width();
    let (r, _) = ui.allocate_exact_size(egui::vec2(w, 1.0), Sense::hover());
    ui.painter().rect_filled(r, Rounding::ZERO, pal.border_soft);
}

enum CodeAct {
    Dir(String),
    Blob(String),
    Commit(String),
    Tab(&'static str),
}

fn tab_code(app: &mut App, ui: &mut Ui, pal: &Palette, full: &str) {
    let repo = match app.resp.get(&format!("repo:{full}")).cloned() {
        Some(Ok(v)) => v,
        _ => return,
    };
    let def = s(&repo, "default_branch");
    let r = app.branch_of(full, &def);
    let branches: Vec<String> = match app.resp.get(&format!("branches:{full}")).cloned() {
        Some(Ok(Value::Array(a))) => {
            let mut v: Vec<String> = a.iter().map(|b| s(b, "name")).filter(|x| !x.is_empty()).collect();
            if !v.contains(&r) {
                v.insert(0, r.clone());
            }
            v
        }
        _ => vec![r.clone()],
    };
    let dir = app.code_sub.get(full).cloned().unwrap_or_default();
    let mut new_branch: Option<String> = None;
    let mut new_dir: Option<String> = None;
    let mut act: Option<CodeAct> = None;

    // 工具栏
    ui.horizontal_wrapped(|ui| {
        egui::ComboBox::from_id_salt(("brsel", full)).width(200.0).selected_text(theme::txt(&r, 13.0, pal.fg, true)).show_ui(ui, |ui| {
            for b in &branches {
                if ui.selectable_label(*b == r, b).clicked() && *b != r {
                    new_branch = Some(b.clone());
                }
            }
        });
        if ui::btn_sm(ui, pal, "新建文件", true).clicked() {
            app.editing = Some(EditState { path: String::new(), sha: String::new(), content: String::new(), message: String::new(), new: true, original: String::new() });
            app.replace_view(View::Blob { full: full.to_string(), path: String::new(), git_ref: r.clone(), new_file: true });
        }
        if ui::btn_sm(ui, pal, "刷新", false).clicked() {
            app.reload(&format!("contents:{full}:"));
            app.reload(&format!("commits:{full}:"));
            app.reload(&format!("readme:{full}:"));
            app.reload(&format!("branches:{full}"));
        }
    });
    ui.add_space(2.0);
    // 面包屑
    ui.horizontal_wrapped(|ui| {
        let root_click = ui.add(egui::Label::new(theme::txt("根目录", 13.0, if dir.is_empty() { pal.fg } else { pal.accent }, dir.is_empty())).sense(Sense::click()));
        if root_click.clicked() && !dir.is_empty() {
            new_dir = Some(String::new());
        }
        let mut acc = String::new();
        for part in dir.split('/').filter(|x| !x.is_empty()) {
            if !acc.is_empty() {
                acc.push('/');
            }
            acc.push_str(part);
            ui.label(theme::txt("/", 13.0, pal.fg_muted, false));
            let is_last = acc == dir;
            let l = ui.add(egui::Label::new(theme::txt(part, 13.0, if is_last { pal.fg } else { pal.accent }, is_last)).sense(Sense::click()));
            if l.clicked() && !is_last {
                new_dir = Some(acc.clone());
            }
        }
    });
    ui.add_space(6.0);

    // 目录内容
    let ctag = format!("contents:{full}:{r}:{dir}");
    let contents = app.resp.get(&ctag).cloned();
    let readme_tag = format!("readme:{full}:{r}");
    let rd: Option<(String, String)> = if dir.is_empty() {
        match app.resp.get(&readme_tag).cloned() {
            Some(Ok(v)) => {
                let nm = s(&v, "name");
                let content = api::b64_decode(&s(&v, "content")).map(|b| String::from_utf8_lossy(&b).into_owned());
                content.map(|c| (if nm.is_empty() { "README".to_string() } else { nm }, c))
            }
            _ => None,
        }
    } else {
        None
    };

    let avail = ui.available_width();
    let side_by_side = avail >= 920.0 && rd.is_some() && dir.is_empty();
    let draw_contents = |ui: &mut Ui, act: &mut Option<CodeAct>| {
        match &contents {
            None => ui::loading(ui, pal, "目录内容"),
            Some(Err(e)) => {
                if ui::error_box(ui, pal, e, None) {}
                ui.label(theme::txt("可能原因：仓库为空、分支不存在，或令牌无权访问。", 12.3, pal.fg_muted, false));
            }
            Some(Ok(v)) => {
                let mut items = v.as_array().cloned().unwrap_or_default();
                items.sort_by(|a, b| {
                    let da = s(a, "type") == "dir";
                    let db = s(b, "type") == "dir";
                    db.cmp(&da).then(s(a, "name").to_lowercase().cmp(&s(b, "name").to_lowercase()))
                });
                if items.is_empty() {
                    ui.label(theme::txt("这个目录是空的", 13.0, pal.fg_muted, false));
                } else {
                    Frame::none().stroke(Stroke::new(1.0, pal.border)).rounding(Rounding::same(10.0)).inner_margin(Margin::symmetric(4.0, 4.0)).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        for it in &items {
                            let is_dir = s(it, "type") == "dir";
                            let nm = s(it, "name");
                            let path = s(it, "path");
                            let size = api::i(it, "size");
                            let clicked = ui::click_row(ui, pal, ("ct", full, &path), |ui| {
                                ui.horizontal(|ui| {
                                    let (ir, _) = ui.allocate_exact_size(egui::vec2(20.0, 20.0), Sense::hover());
                                    let glyph = if is_dir { "▸" } else { ui::file_icon(&nm, false) };
                                    ui.painter().text(ir.center(), Align2::CENTER_CENTER, glyph, FontId::new(13.0, egui::FontFamily::Monospace), if is_dir { pal.accent } else { pal.fg_muted });
                                    ui.label(theme::txt(&nm, 13.5, if is_dir { pal.accent } else { pal.fg }, is_dir));
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if !is_dir {
                                            ui.label(theme::txt(ui::fmt_bytes(size.max(0) as u64), 12.0, pal.fg_muted, false));
                                        }
                                    });
                                });
                            })
                            .clicked();
                            if clicked {
                                if is_dir {
                                    *act = Some(CodeAct::Dir(path));
                                } else {
                                    *act = Some(CodeAct::Blob(path));
                                }
                            }
                        }
                    });
                }
            }
        }
    };

    if side_by_side {
        let left_w = ((avail - 16.0) * 0.37).max(300.0);
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(egui::vec2(left_w, 0.0), Layout::top_down(Align::Min), |ui| {
                ui.set_width(left_w);
                draw_contents(ui, &mut act);
            });
            ui.add_space(6.0);
            ui.vertical(|ui| {
                ui.set_width((avail - left_w - 22.0).max(280.0));
                if let Some((nm, content)) = &rd {
                    ui::card(ui, pal, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(theme::txt(format!("README · {}", nm), 13.0, pal.fg_muted, true));
                        ui.add_space(2.0);
                        ui::markdown(ui, pal, content);
                    });
                }
            });
        });
    } else {
        draw_contents(ui, &mut act);
        if let Some((nm, content)) = &rd {
            ui.add_space(8.0);
            ui::card(ui, pal, |ui| {
                ui.set_width(ui.available_width());
                ui.label(theme::txt(format!("README · {}", nm), 13.0, pal.fg_muted, true));
                ui.add_space(2.0);
                ui::markdown(ui, pal, content);
            });
        }
    }

    // 最近提交
    ui.add_space(10.0);
    let ctag2 = format!("commits:{full}:{r}");
    match app.resp.get(&ctag2).cloned() {
        Some(Ok(Value::Array(commits))) if !commits.is_empty() => {
            ui.horizontal(|ui| {
                ui.label(theme::txt("最近提交", 14.0, pal.fg, true));
                if ui::btn_sm(ui, pal, "查看全部提交", false).clicked() {
                    act = Some(CodeAct::Tab("commits"));
                }
            });
            ui.add_space(2.0);
            for c in commits.iter().take(5) {
                let sha = s(c, "sha");
                let msg = c.get("commit").map(|x| s(x, "message")).unwrap_or_default();
                let first = msg.lines().next().unwrap_or("").to_string();
                let author = c.get("commit").and_then(|x| x.get("author")).map(|a| s(a, "name")).unwrap_or_default();
                let date = c.get("commit").and_then(|x| x.get("author")).map(|a| s(a, "date")).unwrap_or_default();
                let clicked = ui::click_row(ui, pal, ("rc", full, &sha), |ui| {
                    ui.horizontal(|ui| {
                        ui::avatar(ui, pal, &author, 24.0);
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 0.5;
                            ui.label(theme::txt(&first, 13.3, pal.fg, true));
                            ui.label(theme::txt(format!("{} · {}", author, ui::fmt_ago(&date)), 11.8, pal.fg_muted, false));
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(theme::mono(sha.chars().take(7).collect::<String>(), 12.0, pal.fg_muted));
                        });
                    });
                })
                .clicked();
                if clicked {
                    act = Some(CodeAct::Commit(sha));
                }
                ui.add_space(2.0);
            }
        }
        _ => {}
    }

    if let Some(b) = new_branch {
        app.branch_sel.insert(full.to_string(), b);
        app.code_sub.remove(full);
    }
    if let Some(d) = new_dir {
        app.code_sub.insert(full.to_string(), d);
    }
    if let Some(a) = act {
        match a {
            CodeAct::Dir(d) => {
                app.code_sub.insert(full.to_string(), d);
            }
            CodeAct::Blob(p) => {
                app.editing = None;
                app.go(View::Blob { full: full.to_string(), path: p, git_ref: r, new_file: false });
            }
            CodeAct::Commit(sha) => {
                app.go(View::Commit { full: full.to_string(), sha });
            }
            CodeAct::Tab(t) => {
                app.go(View::Repo { full: full.to_string(), tab: t.to_string() });
            }
        }
    }
}

fn tab_commits(app: &mut App, ui: &mut Ui, pal: &Palette, full: &str) {
    let repo = match app.resp.get(&format!("repo:{full}")).cloned() {
        Some(Ok(v)) => v,
        _ => return,
    };
    let r = app.branch_of(full, &api::s(&repo, "default_branch"));
    let tag = format!("commits:{full}:{r}");
    match app.resp.get(&tag).cloned() {
        None => ui::loading(ui, pal, "提交记录"),
        Some(Err(e)) => {
            if ui::error_box(ui, pal, &e, Some("重试")) {
                app.reload(&tag);
            }
        }
        Some(Ok(v)) => {
            let arr = v.as_array().cloned().unwrap_or_default();
            if arr.is_empty() {
                ui::empty_state(ui, pal, "这个分支还没有提交", "");
                return;
            }
            let mut go: Option<String> = None;
            for c in &arr {
                let sha = s(c, "sha");
                let msg = c.get("commit").map(|x| s(x, "message")).unwrap_or_default();
                let first = msg.lines().next().unwrap_or("").to_string();
                let author = c.get("commit").and_then(|x| x.get("author")).map(|a| s(a, "name")).unwrap_or_default();
                let date = c.get("commit").and_then(|x| x.get("author")).map(|a| s(a, "date")).unwrap_or_default();
                let login = c.get("author").map(|a| s(a, "login")).unwrap_or_default();
                let av = if login.is_empty() { author.clone() } else { login.clone() };
                let clicked = ui::click_row(ui, pal, ("cm", full, &sha), |ui| {
                    ui.horizontal(|ui| {
                        ui::avatar(ui, pal, &av, 28.0);
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 1.0;
                            ui.label(theme::txt(&first, 13.8, pal.fg, true));
                            ui.label(theme::txt(format!("{} · {} · {}", author, ui::fmt_ago(&date), ui::fmt_full(&date)), 12.0, pal.fg_muted, false));
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(theme::mono(sha.chars().take(7).collect::<String>(), 12.3, pal.fg_muted));
                        });
                    });
                })
                .clicked();
                if clicked {
                    go = Some(sha);
                }
                ui.add_space(2.0);
            }
            if let Some(sha) = go {
                app.go(View::Commit { full: full.to_string(), sha });
            }
        }
    }
}

// ---------------- 问题 ----------------
fn tab_issues(app: &mut App, ui: &mut Ui, pal: &Palette, full: &str) {
    let mut new_state: Option<String> = None;
    let mut open_new = false;
    ui.horizontal(|ui| {
        for (k, l) in [("open", "开启中"), ("closed", "已关闭"), ("all", "全部")] {
            if seg(ui, pal, l, app.issue_state == k) && app.issue_state != k {
                new_state = Some(k.to_string());
            }
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui::btn_sm(ui, pal, "新建 Issue", true).clicked() {
                open_new = true;
            }
        });
    });
    if open_new {
        if !app.logged() {
            app.modal = Modal::Login;
        } else {
            app.form.title.clear();
            app.form.body.clear();
            app.modal = Modal::NewIssue(full.to_string());
        }
    }
    if let Some(st) = new_state {
        app.issue_state = st;
        return;
    }
    let tag = format!("issues:{full}:{}", app.issue_state);
    match app.resp.get(&tag).cloned() {
        None => ui::loading(ui, pal, "问题列表"),
        Some(Err(e)) => {
            if ui::error_box(ui, pal, &e, Some("重试")) {
                app.reload(&tag);
            }
        }
        Some(Ok(v)) => {
            let arr: Vec<Value> = v.as_array().cloned().unwrap_or_default().into_iter().filter(|it| it.get("pull_request").map(|x| x.is_null()).unwrap_or(true)).collect();
            if arr.is_empty() {
                ui::empty_state(ui, pal, "没有符合条件的问题", "可以点右上角新建一个 Issue");
                return;
            }
            let mut go: Option<u64> = None;
            for it in &arr {
                let num = api::i(it, "number") as u64;
                let title = s(it, "title");
                let state = s(it, "state");
                let user = it.get("user").map(|u| s(u, "login")).unwrap_or_default();
                let created = s(it, "created_at");
                let comments = api::i(it, "comments");
                let labels = api::arr(it, "labels");
                let clicked = ui::click_row(ui, pal, ("iss", full, num), |ui| {
                    ui.horizontal(|ui| {
                        let (r, _) = ui.allocate_exact_size(egui::vec2(16.0, 22.0), Sense::hover());
                        let col = if state == "open" { pal.green } else { pal.purple };
                        ui.painter().circle_filled(r.center(), 5.0, col);
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 1.5;
                            ui.horizontal_wrapped(|ui| {
                                ui.label(theme::txt(&title, 14.0, pal.fg, true));
                                for l in &labels {
                                    label_pill(ui, &s(l, "name"), &s(l, "color"));
                                }
                            });
                            ui.label(theme::txt(format!("#{} · {} · {} · 评论 {}", num, user, ui::fmt_ago(&created), comments), 12.2, pal.fg_muted, false));
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(theme::txt("›", 17.0, pal.fg_muted, false));
                        });
                    });
                })
                .clicked();
                if clicked {
                    go = Some(num);
                }
                ui.add_space(2.0);
            }
            if let Some(num) = go {
                app.go(View::Issue { full: full.to_string(), num });
            }
        }
    }
}

// ---------------- 合并请求 ----------------
fn tab_pulls(app: &mut App, ui: &mut Ui, pal: &Palette, full: &str) {
    let mut new_state: Option<String> = None;
    let mut open_new = false;
    ui.horizontal(|ui| {
        for (k, l) in [("open", "开启中"), ("closed", "已关闭"), ("all", "全部")] {
            if seg(ui, pal, l, app.pull_state == k) && app.pull_state != k {
                new_state = Some(k.to_string());
            }
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui::btn_sm(ui, pal, "新建 Pull Request", true).clicked() {
                open_new = true;
            }
        });
    });
    if open_new {
        if !app.logged() {
            app.modal = Modal::Login;
        } else {
            let def = app.resp.get(&format!("repo:{full}")).cloned().and_then(|r| r.ok()).map(|r| s(&r, "default_branch")).unwrap_or_else(|| "main".into());
            app.form.title.clear();
            app.form.body.clear();
            app.form.head.clear();
            app.form.base = def;
            app.modal = Modal::NewPull(full.to_string());
        }
    }
    if let Some(st) = new_state {
        app.pull_state = st;
        return;
    }
    let tag = format!("pulls:{full}:{}", app.pull_state);
    match app.resp.get(&tag).cloned() {
        None => ui::loading(ui, pal, "合并请求列表"),
        Some(Err(e)) => {
            if ui::error_box(ui, pal, &e, Some("重试")) {
                app.reload(&tag);
            }
        }
        Some(Ok(v)) => {
            let arr = v.as_array().cloned().unwrap_or_default();
            if arr.is_empty() {
                ui::empty_state(ui, pal, "没有符合条件的合并请求", "可以点右上角新建一个 Pull Request");
                return;
            }
            let mut go: Option<u64> = None;
            for it in &arr {
                let num = api::i(it, "number") as u64;
                let title = s(it, "title");
                let state = s(it, "state");
                let merged = api::b(it, "merged_at") || it.get("merged_at").map(|x| !x.is_null()).unwrap_or(false);
                let user = it.get("user").map(|u| s(u, "login")).unwrap_or_default();
                let created = s(it, "created_at");
                let head = it.get("head").map(|h| s(h, "label")).unwrap_or_default();
                let base = it.get("base").map(|b| s(b, "label")).unwrap_or_default();
                let clicked = ui::click_row(ui, pal, ("pr", full, num), |ui| {
                    ui.horizontal(|ui| {
                        let (st_txt, fg, bg) = if merged { ("已合并", pal.purple, pal.accent_soft) } else if state == "open" { ("开启中", pal.green, pal.green_soft) } else { ("已关闭", pal.red, pal.red_soft) };
                        ui::pill(ui, st_txt, fg, bg);
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 1.0;
                            ui.label(theme::txt(&title, 14.0, pal.fg, true));
                            ui.label(theme::txt(format!("#{} · {} · {} · {} ← {}", num, user, ui::fmt_ago(&created), base, head), 12.2, pal.fg_muted, false));
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(theme::txt("›", 17.0, pal.fg_muted, false));
                        });
                    });
                })
                .clicked();
                if clicked {
                    go = Some(num);
                }
                ui.add_space(2.0);
            }
            if let Some(num) = go {
                app.go(View::Pull { full: full.to_string(), num });
            }
        }
    }
}

// ---------------- 发布 ----------------
fn tab_releases(app: &mut App, ui: &mut Ui, pal: &Palette, full: &str) {
    let tag = format!("releases:{full}");
    match app.resp.get(&tag).cloned() {
        None => ui::loading(ui, pal, "发布版本"),
        Some(Err(e)) => {
            if ui::error_box(ui, pal, &e, Some("重试")) {
                app.reload(&tag);
            }
        }
        Some(Ok(v)) => {
            let arr = v.as_array().cloned().unwrap_or_default();
            if arr.is_empty() {
                ui::empty_state(ui, pal, "还没有发布版本", "推送标签 tag 后即可在这里看到 Release");
                return;
            }
            for (idx, rel) in arr.iter().enumerate() {
                let tag_name = s(rel, "tag_name");
                let name = s(rel, "name");
                let author = rel.get("author").map(|a| s(a, "login")).unwrap_or_default();
                let date = s(rel, "published_at");
                let body = s(rel, "body");
                let html = s(rel, "html_url");
                let mut assets = api::arr(rel, "assets");
                let host_kind = if cfg!(target_os = "windows") { "windows" } else if cfg!(target_os = "linux") { "linux" } else { "other" };
                assets.sort_by_key(|a| {
                    let k = asset_kind(&s(a, "name"));
                    if k == host_kind { 0 } else if k == "archive" { 1 } else { 2 }
                });
                ui::card(ui, pal, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal_wrapped(|ui| {
                        ui.label(theme::txt(&tag_name, 15.5, pal.fg, true));
                        if idx == 0 {
                            ui::pill(ui, "最新", pal.green, pal.green_soft);
                        }
                        if !name.is_empty() && name != tag_name {
                            ui.label(theme::txt(&name, 13.5, pal.fg_muted, false));
                        }
                    });
                    ui.label(theme::txt(format!("{} 发布于 {}", author, ui::fmt_ago(&date)), 12.2, pal.fg_muted, false));
                    ui.add_space(4.0);
                    if body.trim().is_empty() {
                        ui.label(theme::txt("（没有更新说明）", 12.8, pal.fg_muted, false));
                    } else {
                        ui::markdown(ui, pal, &body);
                    }
                    if !assets.is_empty() {
                        ui.add_space(4.0);
                        ui.label(theme::txt(format!("附件（{}）", assets.len()), 12.5, pal.fg_muted, true));
                        for a in &assets {
                            let kind = asset_kind(&s(a, "name"));
                            let clicked = ui::click_row(ui, pal, ("asset", &tag_name, s(a, "id")), |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(theme::txt(s(a, "name"), 13.2, if kind == host_kind { pal.accent } else { pal.fg }, false));
                                    if kind == host_kind { ui::pill(ui, "当前系统", pal.green, pal.green_soft); }
                                    else { ui::pill(ui, asset_kind_label(kind), pal.fg_muted, pal.card2); }
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        ui.label(theme::txt(format!("{} · 下载 {}", ui::fmt_bytes(api::i(a, "size").max(0) as u64), api::i(a, "download_count")), 11.8, pal.fg_muted, false));
                                    });
                                });
                            }).clicked();
                            if clicked {
                                app.download_asset(s(a, "browser_download_url"), s(a, "name"));
                            }
                        }
                    }
                    ui.add_space(4.0);
                    if ui::btn_sm(ui, pal, "在浏览器打开", false).clicked() && !html.is_empty() {
                        open_url(&html);
                    }
                });
                ui.add_space(8.0);
            }
        }
    }
}

// ---------------- 流水线 ----------------
fn tab_actions(app: &mut App, ui: &mut Ui, pal: &Palette, full: &str) {
    let tag = format!("runs:{full}");
    match app.resp.get(&tag).cloned() {
        None => ui::loading(ui, pal, "流水线记录"),
        Some(Err(e)) => {
            if ui::error_box(ui, pal, &e, Some("重试")) {
                app.reload(&tag);
            }
        }
        Some(Ok(v)) => {
            let runs = api::arr(&v, "workflow_runs");
            if runs.is_empty() {
                ui::empty_state(ui, pal, "还没有流水线记录", "仓库配置 GitHub Actions 工作流后会显示在这里");
                return;
            }
            for r in &runs {
                let title = {
                    let d = s(r, "display_title");
                    if d.is_empty() { s(r, "name") } else { d }
                };
                let wname = s(r, "name");
                let num = api::i(r, "run_number");
                let branch = s(r, "head_branch");
                let event = s(r, "event");
                let status = s(r, "status");
                let concl = s(r, "conclusion");
                let created = s(r, "created_at");
                let html = s(r, "html_url");
                let (st_txt, fg, bg) = match concl.as_str() {
                    "success" => ("成功", pal.green, pal.green_soft),
                    "failure" | "timed_out" => ("失败", pal.red, pal.red_soft),
                    "cancelled" => ("已取消", pal.fg_muted, pal.card2),
                    "skipped" => ("已跳过", pal.fg_muted, pal.card2),
                    _ => {
                        if status == "in_progress" {
                            ("进行中", pal.accent, pal.accent_soft)
                        } else {
                            ("排队中", pal.fg_muted, pal.card2)
                        }
                    }
                };
                ui::click_row(ui, pal, ("run", full, num), |ui| {
                    ui.horizontal(|ui| {
                        ui::pill(ui, st_txt, fg, bg);
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 1.0;
                            ui.label(theme::txt(&title, 13.8, pal.fg, true));
                            ui.label(theme::txt(format!("{} · #{} · {} · {} · {}", wname, num, branch, event, ui::fmt_ago(&created)), 12.0, pal.fg_muted, false));
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui::btn_sm(ui, pal, "查看", false).clicked() && !html.is_empty() {
                                open_url(&html);
                            }
                        });
                    });
                });
                ui.add_space(2.0);
            }
        }
    }
}

// ---------------- 文件查看 / 编辑 ----------------
fn lang_for_ext(name: &str) -> &'static str {
    let ext = name.rsplit('.').next().unwrap_or("").to_lowercase();
    match ext.as_str() {
        "rs" => "rust",
        "py" => "python",
        "js" | "mjs" | "cjs" => "javascript",
        "ts" | "tsx" => "typescript",
        "kt" | "kts" => "kotlin",
        "java" => "java",
        "c" | "h" => "c",
        "cpp" | "cc" | "hpp" => "cpp",
        "go" => "go",
        "sh" | "bash" | "zsh" => "shell",
        "json" => "json",
        "yml" | "yaml" => "yaml",
        "toml" => "toml",
        "xml" => "xml",
        "html" | "htm" => "html",
        "css" | "scss" => "css",
        "md" | "markdown" => "markdown",
        "diff" | "patch" => "diff",
        _ => "text",
    }
}

fn edit_editor(app: &mut App, ui: &mut Ui, pal: &Palette, full: &str, git_ref: &str) {
    let is_new = app.editing.as_ref().map(|e| e.new).unwrap_or(true);
    ui.horizontal_wrapped(|ui| {
        ui.label(theme::txt(if is_new { "新建文件" } else { "编辑文件" }, 18.0, pal.fg, true));
        ui.label(theme::txt(format!("{} · 分支 {}", full, git_ref), 12.5, pal.fg_muted, false));
    });
    ui.add_space(4.0);
    if app.editing.is_none() {
        app.editing = Some(EditState { path: String::new(), sha: String::new(), content: String::new(), message: String::new(), new: true, original: String::new() });
    }
    {
        let ed = app.editing.as_mut().unwrap();
        if is_new {
            ui.label(theme::txt("文件路径（可含目录，例如 docs/README.md）", 12.5, pal.fg_muted, true));
            ui::text_input(ui, pal, "ed_path", &mut ed.path, "path/to/file.md", 520.0);
        } else {
            ui.label(theme::txt(format!("文件：{}", ed.path), 13.0, pal.fg, true));
        }
        ui.label(theme::txt("提交说明", 12.5, pal.fg_muted, true));
        ui::text_input(ui, pal, "ed_msg", &mut ed.message, if is_new { "创建文件" } else { "更新文件" }, 520.0);
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label(theme::txt("文件内容", 12.5, pal.fg_muted, true));
            ui.label(theme::txt(format!("{} 字符", ed.content.chars().count()), 11.8, pal.fg_muted, false));
            if ui::btn_sm(ui, pal, "恢复原文", false).clicked() && !is_new {
                ed.content = ed.original.clone();
            }
        });
        egui::ScrollArea::vertical().id_salt(("ed_scroll", full, ed.path.clone())).max_height(380.0).show(ui, |ui| {
            let te = egui::TextEdit::multiline(&mut ed.content)
                .desired_width(f32::INFINITY)
                .desired_rows(16)
                .font(egui::FontId::new(12.8, egui::FontFamily::Monospace))
                .text_color(pal.fg)
                .margin(Margin::symmetric(10.0, 8.0));
            Frame::none().fill(pal.canvas).stroke(Stroke::new(1.0, pal.border)).rounding(Rounding::same(8.0)).show(ui, |ui| {
                ui.add(te);
            });
        });
    }
    let (path_val, msg_val, content_val, sha_val) = {
        let ed = app.editing.as_ref().unwrap();
        (ed.path.trim().trim_start_matches('/').to_string(), ed.message.trim().to_string(), ed.content.clone(), ed.sha.clone())
    };
    ui.add_space(6.0);
    let mut cancel = false;
    let mut submit = false;
    ui.horizontal(|ui| {
        if ui::btn(ui, pal, if is_new { "创建并提交" } else { "保存并提交" }, true).clicked() {
            submit = true;
        }
        if ui::btn(ui, pal, "取消", false).clicked() {
            cancel = true;
        }
    });
    if submit {
        if path_val.is_empty() {
            app.toast_err("请填写文件路径");
        } else if !app.logged() {
            app.modal = Modal::Login;
        } else {
            let msg = if msg_val.is_empty() { format!("{} {}", if is_new { "创建" } else { "更新" }, path_val) } else { msg_val };
            let mut body = json!({"message": msg, "content": api::b64_encode(content_val.as_bytes()), "branch": git_ref});
            if !is_new && !sha_val.is_empty() {
                body["sha"] = json!(sha_val);
            }
            let inv = vec![format!("contents:{full}:"), format!("commits:{full}:"), format!("repo:{full}"), format!("blob:{full}:")];
            let invs: Vec<&str> = inv.iter().map(|x| x.as_str()).collect();
            let next = View::Blob { full: full.to_string(), path: path_val.clone(), git_ref: git_ref.to_string(), new_file: false };
            app.act_full("savefile", "PUT", &format!("/repos/{full}/contents/{}", api::enc_path(&path_val)), Some(body), "已提交到分支", &invs, Some(next), true, false);
        }
    }
    if cancel {
        app.editing = None;
        if is_new {
            app.replace_view(View::Repo { full: full.to_string(), tab: "code".into() });
        }
    }
}

fn view_blob(app: &mut App, ui: &mut Ui, pal: &Palette) {
    let (full, path, git_ref, new_file) = match &app.view {
        View::Blob { full, path, git_ref, new_file } => (full.clone(), path.clone(), git_ref.clone(), *new_file),
        _ => return,
    };
    if new_file {
        edit_editor(app, ui, pal, &full, &git_ref);
        return;
    }
    let is_editing = app.editing.as_ref().map(|e| e.path == path).unwrap_or(false);
    if is_editing {
        edit_editor(app, ui, pal, &full, &git_ref);
        return;
    }
    let tag = format!("blob:{full}:{git_ref}:{path}");
    let data = app.resp.get(&tag).cloned();
    let name = path.rsplit('/').next().unwrap_or(&path).to_string();
    let parent = match path.rfind('/') {
        Some(i) => path[..i].to_string(),
        None => String::new(),
    };
    // 头部
    let mut back_clicked = false;
    let mut edit_clicked = false;
    let mut hist_clicked = false;
    ui.horizontal_wrapped(|ui| {
        if ui::btn_sm(ui, pal, "‹ 返回目录", false).clicked() {
            back_clicked = true;
        }
        ui.label(theme::txt(&name, 17.5, pal.fg, true));
        ui::pill(ui, &format!("分支 {}", git_ref), pal.fg_muted, pal.card2);
        if !app.logged() {
            // 未登录也能看公开文件
        } else if ui::btn_sm(ui, pal, "编辑", true).clicked() {
            edit_clicked = true;
        }
        if ui::btn_sm(ui, pal, "提交历史", false).clicked() {
            hist_clicked = true;
        }
        if ui::btn_sm(ui, pal, "刷新", false).clicked() {
            app.reload(&tag);
        }
    });
    ui.label(theme::txt(format!("{}/{}", full, path), 12.2, pal.fg_muted, false));
    ui.add_space(6.0);
    if back_clicked {
        app.code_sub.insert(full.clone(), parent);
        app.replace_view(View::Repo { full, tab: "code".into() });
        return;
    }
    if hist_clicked {
        app.replace_view(View::Repo { full, tab: "commits".into() });
        return;
    }
    let file = match data {
        None => {
            ui::loading(ui, pal, "文件内容");
            return;
        }
        Some(Err(e)) => {
            if ui::error_box(ui, pal, &e, Some("重试")) {
                app.reload(&tag);
            }
            return;
        }
        Some(Ok(v)) => v,
    };
    let size = api::i(&file, "size") as u64;
    let sha = s(&file, "sha");
    let enc = s(&file, "encoding");
    let bytes = if enc == "base64" || enc.is_empty() { api::b64_decode(&s(&file, "content")) } else { None };
    ui.horizontal(|ui| {
        ui.label(theme::txt(format!("{} · {}", ui::fmt_bytes(size), ui::lang_name(lang_for_ext(&name)).replace("text 语言", "纯文本").replace("markdown（文档）", "Markdown").replace("markdown 语言", "Markdown")), 12.2, pal.fg_muted, false));
        ui.label(theme::mono(sha.chars().take(10).collect::<String>(), 11.5, pal.fg_muted));
    });
    ui.add_space(4.0);
    if ui::is_image_path(&name) {
        if let Some(b) = &bytes {
            if !app.img_tex.contains_key(&tag) {
                if let Ok(img) = image::load_from_memory(b) {
                    let rgba = img.to_rgba8();
                    let (w, h) = rgba.dimensions();
                    let ci = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba);
                    let tex = ui.ctx().load_texture(format!("img:{tag}"), ci, egui::TextureOptions::LINEAR);
                    app.img_tex.insert(tag.clone(), tex);
                }
            }
            if let Some(tex) = app.img_tex.get(&tag) {
                let avail = ui.available_width().min(680.0);
                let (tw, th) = (tex.size()[0] as f32, tex.size()[1] as f32);
                let scale = (avail / tw).min(1.0);
                ui::panel(ui, pal, |ui| {
                    ui.add(egui::Image::new((tex.id(), egui::vec2(tw * scale, th * scale))));
                });
            } else {
                ui::panel(ui, pal, |ui| {
                    ui.label(theme::txt(format!("图片无法解码（{}），可能是特殊格式。", ui::fmt_bytes(size)), 13.0, pal.fg_muted, false));
                });
            }
        } else {
            ui::panel(ui, pal, |ui| {
                ui.label(theme::txt("文件过大，接口没有返回内容。", 13.0, pal.fg_muted, false));
            });
        }
        return;
    }
    if ui::is_binary_ext(&name) || bytes.is_none() {
        ui::panel(ui, pal, |ui| {
            ui.set_width(ui.available_width());
            ui.label(theme::txt(format!("二进制文件（{}）不支持直接预览", ui::fmt_bytes(size)), 13.5, pal.fg, true));
            ui.label(theme::txt("可以返回目录查看其它文件，或在 GitHub 网页端下载。", 12.5, pal.fg_muted, false));
        });
        return;
    }
    let bytes = bytes.unwrap();
    let text = String::from_utf8_lossy(&bytes).into_owned();
    let ext = name.rsplit('.').next().unwrap_or("").to_lowercase();
    let is_md = ext == "md" || ext == "markdown";
    if is_md {
        let raw = app.md_raw.contains(&tag);
        ui.horizontal(|ui| {
            if seg(ui, pal, "预览", !raw) && raw {
                app.md_raw.remove(&tag);
            }
            if seg(ui, pal, "源码", raw) && !raw {
                app.md_raw.insert(tag.clone());
            }
        });
        ui.add_space(4.0);
        if raw {
            ui::code_block_mode(ui, pal, &text, "markdown", app.store.s.hl);
        } else {
            ui::card(ui, pal, |ui| {
                ui.set_width(ui.available_width());
                ui::markdown(ui, pal, &text);
            });
        }
    } else {
        ui::code_block_mode(ui, pal, &text, lang_for_ext(&name), app.store.s.hl);
    }
    if edit_clicked {
        app.editing = Some(EditState { path: path.clone(), sha, content: text, message: String::new(), new: false, original: String::new() });
        // original 记录为进入编辑时的内容
        if let Some(ed) = app.editing.as_mut() {
            ed.original = ed.content.clone();
        }
    }
}

// ---------------- 提交详情 ----------------
fn view_commit(app: &mut App, ui: &mut Ui, pal: &Palette) {
    let (full, sha) = match &app.view {
        View::Commit { full, sha } => (full.clone(), sha.clone()),
        _ => return,
    };
    let tag = format!("commit:{full}:{sha}");
    let data = app.resp.get(&tag).cloned();
    let mut back = false;
    let mut open_browser = false;
    ui.horizontal(|ui| {
        if ui::btn_sm(ui, pal, "‹ 返回", false).clicked() {
            back = true;
        }
        ui.label(theme::txt("提交详情", 18.0, pal.fg, true));
        if ui::btn_sm(ui, pal, "在浏览器打开", false).clicked() {
            open_browser = true;
        }
    });
    if back {
        app.back();
        return;
    }
    if open_browser {
        open_url(&format!("https://github.com/{full}/commit/{sha}"));
    }
    ui.add_space(4.0);
    match data {
        None => ui::loading(ui, pal, "提交详情"),
        Some(Err(e)) => {
            if ui::error_box(ui, pal, &e, Some("重试")) {
                app.reload(&tag);
            }
        }
        Some(Ok(c)) => {
            let msg = c.get("commit").map(|x| s(x, "message")).unwrap_or_default();
            let mut lines = msg.lines();
            let title = lines.next().unwrap_or("").to_string();
            let body: String = lines.collect::<Vec<_>>().join("\n");
            let body = body.trim().to_string();
            let author = c.get("commit").and_then(|x| x.get("author")).map(|a| s(a, "name")).unwrap_or_default();
            let date = c.get("commit").and_then(|x| x.get("author")).map(|a| s(a, "date")).unwrap_or_default();
            let login = c.get("author").map(|a| s(a, "login")).unwrap_or_default();
            let av = if login.is_empty() { author.clone() } else { login.clone() };
            ui::card(ui, pal, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui::avatar(ui, pal, &av, 34.0);
                    ui.vertical(|ui| {
                        ui.label(theme::txt(&title, 16.0, pal.fg, true));
                        ui.label(theme::txt(format!("{} · {} · {}", author, ui::fmt_full(&date), sha.chars().take(10).collect::<String>()), 12.3, pal.fg_muted, false));
                    });
                });
                if !body.is_empty() {
                    ui.add_space(6.0);
                    ui.label(theme::txt(body, 13.5, pal.fg, false));
                }
                let st = c.get("stats").cloned().unwrap_or(Value::Null);
                if !st.is_null() {
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.label(theme::txt(format!("共 {} 个文件变更", api::i(&st, "total")), 12.5, pal.fg_muted, false));
                        ui.label(theme::txt(format!("+{}", api::i(&st, "additions")), 12.8, pal.green, true));
                        ui.label(theme::txt(format!("-{}", api::i(&st, "deletions")), 12.8, pal.red, true));
                    });
                }
            });
            ui.add_space(8.0);
            let files = api::arr(&c, "files");
            if files.is_empty() {
                if let Some(el) = c.get("files") {
                    if el.is_null() {
                        ui.label(theme::txt("这次提交的改动文件较多，GitHub 没有返回逐文件差异。", 12.5, pal.fg_muted, false));
                    }
                }
            }
            for f in &files {
                let fname = s(f, "filename");
                let status = s(f, "status");
                let add = api::i(f, "additions");
                let del = api::i(f, "deletions");
                let patch = s(f, "patch");
                let (st_txt, st_col) = match status.as_str() {
                    "added" => ("新增", pal.green),
                    "removed" => ("删除", pal.red),
                    "modified" => ("修改", pal.accent),
                    "renamed" => ("重命名", pal.purple),
                    _ => ("变更", pal.fg_muted),
                };
                ui::card(ui, pal, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal_wrapped(|ui| {
                        ui.label(theme::txt(&fname, 13.3, pal.fg, true));
                        ui::pill(ui, st_txt, st_col, pal.card2);
                        ui.label(theme::txt(format!("+{}", add), 12.3, pal.green, true));
                        ui.label(theme::txt(format!("-{}", del), 12.3, pal.red, true));
                    });
                    if !patch.is_empty() {
                        ui.add_space(4.0);
                        ui::code_block_mode(ui, pal, &patch, "diff", true);
                    } else {
                        ui.label(theme::txt("（没有差异文本：二进制文件或改动过大）", 12.0, pal.fg_muted, false));
                    }
                });
                ui.add_space(6.0);
            }
        }
    }
}

// ---------------- Issue 详情 ----------------
fn view_issue(app: &mut App, ui: &mut Ui, pal: &Palette) {
    let (full, num) = match &app.view {
        View::Issue { full, num } => (full.clone(), *num),
        _ => return,
    };
    let tag = format!("issue:{full}:{num}");
    let data = app.resp.get(&tag).cloned();
    let mut back = false;
    let mut open_browser = false;
    ui.horizontal(|ui| {
        if ui::btn_sm(ui, pal, "‹ 返回", false).clicked() {
            back = true;
        }
        ui.label(theme::txt(format!("问题 #{}", num), 18.0, pal.fg, true));
        if ui::btn_sm(ui, pal, "在浏览器打开", false).clicked() {
            open_browser = true;
        }
    });
    if back {
        app.back();
        return;
    }
    if open_browser {
        open_url(&format!("https://github.com/{full}/issues/{num}"));
    }
    ui.add_space(4.0);
    let issue = match data {
        None => {
            ui::loading(ui, pal, "问题内容");
            return;
        }
        Some(Err(e)) => {
            if ui::error_box(ui, pal, &e, Some("重试")) {
                app.reload(&tag);
            }
            return;
        }
        Some(Ok(v)) => v,
    };
    let title = s(&issue, "title");
    let state = s(&issue, "state");
    let user = issue.get("user").map(|u| s(u, "login")).unwrap_or_default();
    let created = s(&issue, "created_at");
    let body = s(&issue, "body");
    let labels = api::arr(&issue, "labels");
    let is_pull = issue.get("pull_request").map(|x| !x.is_null()).unwrap_or(false);
    ui::card(ui, pal, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_wrapped(|ui| {
            ui.label(theme::txt(&title, 18.5, pal.fg, true));
            if state == "open" {
                ui::pill(ui, "开启中", pal.green, pal.green_soft);
            } else {
                ui::pill(ui, "已关闭", pal.purple, pal.accent_soft);
            }
        });
        ui.horizontal(|ui| {
            ui::avatar(ui, pal, &user, 22.0);
            ui.label(theme::txt(format!("{} 创建于 {}", user, ui::fmt_ago(&created)), 12.3, pal.fg_muted, false));
            for l in &labels {
                label_pill(ui, &s(l, "name"), &s(l, "color"));
            }
        });
        ui.add_space(6.0);
        if body.trim().is_empty() {
            ui.label(theme::txt("（没有问题描述）", 13.0, pal.fg_muted, false));
        } else {
            ui::markdown(ui, pal, &body);
        }
    });
    ui.add_space(6.0);
    if app.logged() && !is_pull {
        let mut action: Option<(&str, &str)> = None;
        ui.horizontal(|ui| {
            if state == "open" {
                if ui::btn_sm(ui, pal, "关闭问题", false).clicked() {
                    action = Some(("closed", "问题已关闭"));
                }
            } else if ui::btn_sm(ui, pal, "重新打开", true).clicked() {
                action = Some(("open", "问题已重新打开"));
            }
            if ui::btn_sm(ui, pal, "刷新", false).clicked() {
                app.reload(&format!("issue_comments:{full}:{num}"));
                app.reload(&tag);
            }
        });
        if let Some((st, okm)) = action {
            let inv = vec![format!("issue:{full}:{num}"), format!("issue_comments:{full}:{num}"), format!("issues:{full}:"), format!("repo:{full}")];
            let invs: Vec<&str> = inv.iter().map(|x| x.as_str()).collect();
            app.act("PATCH", &format!("/repos/{full}/issues/{num}"), Some(json!({"state": st})), okm, &invs);
        }
    }
    // 评论
    ui::section_title(ui, pal, "评论");
    let ctag = format!("issue_comments:{full}:{num}");
    match app.resp.get(&ctag).cloned() {
        None => { ui.horizontal(|ui| { ui.spinner(); ui.label(theme::txt("正在加载评论…", 12.8, pal.fg_muted, false)); }); }
        Some(Err(e)) => { ui.label(theme::txt(format!("评论加载失败：{}", e), 12.5, pal.fg_muted, false)); }
        Some(Ok(Value::Array(cs))) => {
            if cs.is_empty() {
                ui.label(theme::txt("还没有评论", 13.0, pal.fg_muted, false));
            }
            for (i, c) in cs.iter().enumerate() {
                let cu = c.get("user").map(|u| s(u, "login")).unwrap_or_default();
                let cbody = s(c, "body");
                let cdate = s(c, "created_at");
                ui::card(ui, pal, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui::avatar(ui, pal, &cu, 24.0);
                        ui.label(theme::txt(&cu, 13.2, pal.fg, true));
                        ui.label(theme::txt(format!("{} · 第 {} 条评论", ui::fmt_ago(&cdate), i + 1), 11.8, pal.fg_muted, false));
                    });
                    ui.add_space(4.0);
                    ui::markdown(ui, pal, &cbody);
                });
                ui.add_space(6.0);
            }
        }
        _ => {}
    }
    ui.add_space(8.0);
    ui.label(theme::txt("发表评论", 13.5, pal.fg, true));
    if !app.logged() {
        ui.label(theme::txt("连接 GitHub 令牌后才能发表评论。", 12.5, pal.fg_muted, false));
        return;
    }
    ui::multi_input(ui, pal, "comment_box", &mut app.form.comment, "写下你的评论（支持 Markdown）…", 4);
    ui.add_space(4.0);
    if ui::btn(ui, pal, "发表评论", true).clicked() {
        let text = app.form.comment.trim().to_string();
        if text.is_empty() {
            app.toast_err("评论内容不能为空");
        } else {
            let inv = vec![format!("issue_comments:{full}:{num}"), format!("issue:{full}:{num}"), format!("issues:{full}:")];
            let invs: Vec<&str> = inv.iter().map(|x| x.as_str()).collect();
            app.act_full("comment", "POST", &format!("/repos/{full}/issues/{num}/comments"), Some(json!({"body": text})), "评论已发表", &invs, None, false, false);
        }
    }
}

// ---------------- Pull Request 详情 ----------------
fn view_pull(app: &mut App, ui: &mut Ui, pal: &Palette) {
    let (full, num) = match &app.view {
        View::Pull { full, num } => (full.clone(), *num),
        _ => return,
    };
    let tag = format!("pull:{full}:{num}");
    let data = app.resp.get(&tag).cloned();
    let mut back = false;
    let mut open_browser = false;
    ui.horizontal(|ui| {
        if ui::btn_sm(ui, pal, "‹ 返回", false).clicked() {
            back = true;
        }
        ui.label(theme::txt(format!("合并请求 #{}", num), 18.0, pal.fg, true));
        if ui::btn_sm(ui, pal, "在浏览器打开", false).clicked() {
            open_browser = true;
        }
    });
    if back {
        app.back();
        return;
    }
    if open_browser {
        open_url(&format!("https://github.com/{full}/pull/{num}"));
    }
    ui.add_space(4.0);
    let pull = match data {
        None => {
            ui::loading(ui, pal, "合并请求内容");
            return;
        }
        Some(Err(e)) => {
            if ui::error_box(ui, pal, &e, Some("重试")) {
                app.reload(&tag);
            }
            return;
        }
        Some(Ok(v)) => v,
    };
    let title = s(&pull, "title");
    let state = s(&pull, "state");
    let merged = pull.get("merged_at").map(|x| !x.is_null()).unwrap_or(false);
    let merged_at = s(&pull, "merged_at");
    let user = pull.get("user").map(|u| s(u, "login")).unwrap_or_default();
    let created = s(&pull, "created_at");
    let body = s(&pull, "body");
    let head = pull.get("head").map(|h| s(h, "label")).unwrap_or_default();
    let base = pull.get("base").map(|b| s(b, "label")).unwrap_or_default();
    let commits = api::i(&pull, "commits");
    let changed = api::i(&pull, "changed_files");
    let additions = api::i(&pull, "additions");
    let deletions = api::i(&pull, "deletions");
    let mergeable = pull.get("mergeable").and_then(|x| x.as_bool());
    ui::card(ui, pal, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_wrapped(|ui| {
            ui.label(theme::txt(&title, 18.5, pal.fg, true));
            if merged {
                ui::pill(ui, "已合并", pal.purple, pal.accent_soft);
            } else if state == "open" {
                ui::pill(ui, "开启中", pal.green, pal.green_soft);
            } else {
                ui::pill(ui, "已关闭", pal.red, pal.red_soft);
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui::avatar(ui, pal, &user, 22.0);
            ui.label(theme::txt(format!("{} 创建于 {}", user, ui::fmt_ago(&created)), 12.3, pal.fg_muted, false));
            ui.label(theme::txt(format!("· 希望合并 {} ← {}", base, head), 12.3, pal.fg_muted, false));
        });
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            ui.label(theme::txt(format!("{} 个提交", commits), 12.3, pal.fg_muted, false));
            ui.label(theme::txt(format!("· {} 个文件变更", changed), 12.3, pal.fg_muted, false));
            ui.label(theme::txt(format!("+{}", additions), 12.5, pal.green, true));
            ui.label(theme::txt(format!("-{}", deletions), 12.5, pal.red, true));
            if merged {
                ui.label(theme::txt(format!("· 合并于 {}", ui::fmt_ago(&merged_at)), 12.3, pal.purple, true));
            } else if state == "open" {
                if let Some(m) = mergeable {
                    if m {
                        ui.label(theme::txt("· 可以合并", 12.3, pal.green, true));
                    } else {
                        ui.label(theme::txt("· 存在冲突，暂时不能合并", 12.3, pal.red, true));
                    }
                }
            }
        });
        ui.add_space(6.0);
        if body.trim().is_empty() {
            ui.label(theme::txt("（没有描述）", 13.0, pal.fg_muted, false));
        } else {
            ui::markdown(ui, pal, &body);
        }
    });
    ui.add_space(6.0);
    if app.logged() {
        let mut merge_click = false;
        let mut close_click = false;
        let mut reopen_click = false;
        ui.horizontal(|ui| {
            if state == "open" && !merged {
                if ui::btn_sm(ui, pal, "合并 Pull Request", true).clicked() {
                    merge_click = true;
                }
                if ui::btn_sm(ui, pal, "关闭", false).clicked() {
                    close_click = true;
                }
            } else if state == "closed" && !merged {
                if ui::btn_sm(ui, pal, "重新打开", true).clicked() {
                    reopen_click = true;
                }
            }
            if ui::btn_sm(ui, pal, "刷新", false).clicked() {
                app.reload(&format!("pull_files:{full}:{num}"));
                app.reload(&tag);
            }
        });
        let inv = vec![format!("pull:{full}:{num}"), format!("pull_files:{full}:{num}"), format!("pulls:{full}:"), format!("repo:{full}")];
        let invs: Vec<&str> = inv.iter().map(|x| x.as_str()).collect();
        if merge_click {
            app.act("PUT", &format!("/repos/{full}/pulls/{num}/merge"), Some(json!({"merge_method": "merge"})), "合并请求已合并", &invs);
        }
        if close_click {
            app.act("PATCH", &format!("/repos/{full}/pulls/{num}"), Some(json!({"state": "closed"})), "合并请求已关闭", &invs);
        }
        if reopen_click {
            app.act("PATCH", &format!("/repos/{full}/pulls/{num}"), Some(json!({"state": "open"})), "合并请求已重新打开", &invs);
        }
    }
    ui::section_title(ui, pal, "文件改动");
    let ftag = format!("pull_files:{full}:{num}");
    match app.resp.get(&ftag).cloned() {
        None => { ui::loading(ui, pal, "改动文件"); }
        Some(Err(e)) => { ui.label(theme::txt(format!("改动文件加载失败：{}", e), 12.5, pal.fg_muted, false)); }
        Some(Ok(Value::Array(files))) => {
            for f in &files {
                let fname = s(f, "filename");
                let status = s(f, "status");
                let add = api::i(f, "additions");
                let del = api::i(f, "deletions");
                let patch = s(f, "patch");
                let (st_txt, st_col) = match status.as_str() {
                    "added" => ("新增", pal.green),
                    "removed" => ("删除", pal.red),
                    "renamed" => ("重命名", pal.purple),
                    _ => ("修改", pal.accent),
                };
                ui::card(ui, pal, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal_wrapped(|ui| {
                        ui.label(theme::txt(&fname, 13.3, pal.fg, true));
                        ui::pill(ui, st_txt, st_col, pal.card2);
                        ui.label(theme::txt(format!("+{}", add), 12.3, pal.green, true));
                        ui.label(theme::txt(format!("-{}", del), 12.3, pal.red, true));
                    });
                    if !patch.is_empty() {
                        ui.add_space(4.0);
                        ui::code_block_mode(ui, pal, &patch, "diff", true);
                    }
                });
                ui.add_space(6.0);
            }
        }
        _ => {}
    }
}

// ---------------- 搜索 ----------------
fn view_search(app: &mut App, ui: &mut Ui, pal: &Palette) {
    ui.label(theme::txt("搜索 GitHub", 19.0, pal.fg, true));
    ui.add_space(2.0);
    let mut kind = app.search_kind.clone();
    let mut trigger = false;
    ui.horizontal_wrapped(|ui| {
        let w = (ui.available_width() - 300.0).max(180.0);
        let resp = ui::text_input(ui, pal, "sq", &mut app.search_q2, "输入关键词，例如 rust egui、author:mcajun87…", w);
        if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            trigger = true;
        }
        egui::ComboBox::from_id_salt("skind").width(110.0).selected_text(theme::txt(match kind.as_str() { "users" => "用户", "issues" => "问题", "code" => "代码", _ => "仓库" }, 13.0, pal.fg, true)).show_ui(ui, |ui| {
            for (k, l) in [("repositories", "仓库"), ("users", "用户"), ("issues", "问题"), ("code", "代码")] {
                if ui.selectable_label(kind == k, l).clicked() {
                    kind = k.to_string();
                }
            }
        });
        if ui::btn(ui, pal, "搜索", true).clicked() {
            trigger = true;
        }
    });
    app.search_kind = kind.clone();
    if trigger {
        let q = app.search_q2.trim().to_string();
        if q.is_empty() {
            app.toast_err("请输入搜索关键词");
        } else {
            app.submitted = Some((kind.clone(), q));
            app.invalidate(&["search:".to_string()]);
        }
    }
    ui.add_space(4.0);
    let Some((skind, q)) = app.submitted.clone() else {
        ui::empty_state(ui, pal, "输入关键词开始搜索", "支持仓库、用户、问题（Issue/PR）和代码；代码搜索需要登录令牌");
        return;
    };
    let tag = format!("search:{skind}:{q}");
    match app.resp.get(&tag).cloned() {
        None => ui::loading(ui, pal, "搜索结果"),
        Some(Err(e)) => {
            if ui::error_box(ui, pal, &e, Some("重试")) {
                app.reload(&tag);
            }
            if skind == "code" {
                ui.label(theme::txt("提示：GitHub 代码搜索必须携带有效令牌，且只能搜索你有权访问的仓库。", 12.3, pal.fg_muted, false));
            }
        }
        Some(Ok(v)) => {
            let total = api::i(&v, "total_count");
            let items = api::arr(&v, "items");
            ui.label(theme::txt(format!("「{}」共找到 {} 条结果（显示前 {} 条）", q, total, items.len()), 12.5, pal.fg_muted, false));
            ui.add_space(4.0);
            if items.is_empty() {
                ui::empty_state(ui, pal, "没有找到相关结果", "换个关键词，或调整搜索类型试试");
                return;
            }
            match skind.as_str() {
                "repositories" => {
                    let mut go: Option<String> = None;
                    for r in &items {
                        if repo_row(ui, pal, r) {
                            go = Some(s(r, "full_name"));
                        }
                        ui.add_space(2.0);
                    }
                    if let Some(full) = go {
                        app.code_sub.remove(&full);
                        app.go(View::Repo { full, tab: "code".into() });
                    }
                }
                "users" => {
                    let mut go: Option<String> = None;
                    for u in &items {
                        let login = s(u, "login");
                        let typ = s(u, "type");
                        let clicked = ui::click_row(ui, pal, ("su", &login), |ui| {
                            ui.horizontal(|ui| {
                                ui::avatar(ui, pal, &login, 32.0);
                                ui.vertical(|ui| {
                                    ui.spacing_mut().item_spacing.y = 1.0;
                                    ui.label(theme::txt(&login, 14.2, pal.fg, true));
                                    ui.label(theme::txt(if typ == "Organization" { "组织" } else { "用户" }, 12.0, pal.fg_muted, false));
                                });
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    ui.label(theme::txt("›", 17.0, pal.fg_muted, false));
                                });
                            });
                        })
                        .clicked();
                        if clicked {
                            go = Some(login);
                        }
                        ui.add_space(2.0);
                    }
                    if let Some(l) = go {
                        app.go(View::User { login: l });
                    }
                }
                "issues" => {
                    let mut go: Option<View> = None;
                    for it in &items {
                        let num = api::i(it, "number") as u64;
                        let title = s(it, "title");
                        let state = s(it, "state");
                        let user = it.get("user").map(|u| s(u, "login")).unwrap_or_default();
                        let created = s(it, "created_at");
                        let rurl = s(it, "repository_url");
                        let full = rurl.rsplit("/repos/").next().unwrap_or("").to_string();
                        let is_pr = it.get("pull_request").map(|x| !x.is_null()).unwrap_or(false);
                        let labels = api::arr(it, "labels");
                        let clicked = ui::click_row(ui, pal, ("si", &full, skind.clone(), num, &title), |ui| {
                            ui.horizontal(|ui| {
                                let (r, _) = ui.allocate_exact_size(egui::vec2(16.0, 22.0), Sense::hover());
                                ui.painter().circle_filled(r.center(), 5.0, if state == "open" { pal.green } else { pal.purple });
                                ui.vertical(|ui| {
                                    ui.spacing_mut().item_spacing.y = 1.5;
                                    ui.horizontal_wrapped(|ui| {
                                        ui.label(theme::txt(&title, 14.0, pal.fg, true));
                                        if is_pr {
                                            ui::pill(ui, "PR", pal.purple, pal.accent_soft);
                                        }
                                        for l in &labels {
                                            label_pill(ui, &s(l, "name"), &s(l, "color"));
                                        }
                                    });
                                    ui.label(theme::txt(format!("{} · #{} · {} · {} · {}", full, num, user, ui::fmt_ago(&created), if state == "open" { "开启中" } else { "已关闭" }), 12.2, pal.fg_muted, false));
                                });
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    ui.label(theme::txt("›", 17.0, pal.fg_muted, false));
                                });
                            });
                        })
                        .clicked();
                        if clicked && !full.is_empty() {
                            go = Some(if is_pr { View::Pull { full, num } } else { View::Issue { full, num } });
                        }
                        ui.add_space(2.0);
                    }
                    if let Some(v) = go {
                        app.go(v);
                    }
                }
                _ => {
                    let mut go: Option<String> = None;
                    for it in &items {
                        let fname = s(it, "name");
                        let path = s(it, "path");
                        let full = it.get("repository").map(|r| s(r, "full_name")).unwrap_or_default();
                        let clicked = ui::click_row(ui, pal, ("sc", &full, &path), |ui| {
                            ui.horizontal(|ui| {
                                ico(ui, pal, "码", pal.accent);
                                ui.vertical(|ui| {
                                    ui.spacing_mut().item_spacing.y = 1.0;
                                    ui.label(theme::txt(&fname, 14.0, pal.fg, true));
                                    ui.label(theme::txt(format!("{} · {}", full, path), 12.2, pal.fg_muted, false));
                                });
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    ui.label(theme::txt("›", 17.0, pal.fg_muted, false));
                                });
                            });
                        })
                        .clicked();
                        if clicked && !full.is_empty() {
                            go = Some(full);
                        }
                        ui.add_space(2.0);
                    }
                    if let Some(full) = go {
                        app.code_sub.remove(&full);
                        app.go(View::Repo { full, tab: "code".into() });
                    }
                }
            }
        }
    }
}

// ---------------- 用户主页 ----------------
fn view_user(app: &mut App, ui: &mut Ui, pal: &Palette, login: &str) {
    let tag = format!("user:{login}");
    let repo_tag = format!("userrepos:{login}");
    let data = app.resp.get(&tag).cloned();
    let mut back = false;
    let mut open_browser = false;
    ui.horizontal(|ui| {
        if ui::btn_sm(ui, pal, "‹ 返回", false).clicked() {
            back = true;
        }
        ui.label(theme::txt("用户主页", 18.0, pal.fg, true));
        if ui::btn_sm(ui, pal, "在浏览器打开", false).clicked() {
            open_browser = true;
        }
    });
    if back {
        app.back();
        return;
    }
    if open_browser {
        open_url(&format!("https://github.com/{login}"));
    }
    ui.add_space(4.0);
    match data {
        None => { ui::loading(ui, pal, "用户资料"); return; }
        Some(Err(e)) => {
            if ui::error_box(ui, pal, &e, Some("重试")) {
                app.reload(&tag);
            }
            return;
        }
        Some(Ok(u)) => {
            let name = s(&u, "name");
            let bio = s(&u, "bio");
            let typ = s(&u, "type");
            let company = s(&u, "company");
            let location = s(&u, "location");
            let blog = s(&u, "blog");
            let created = s(&u, "created_at");
            let html = s(&u, "html_url");
            ui::card(ui, pal, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui::avatar(ui, pal, login, 64.0);
                    ui.add_space(6.0);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        ui.horizontal(|ui| {
                            ui.label(theme::txt(if name.is_empty() { login.to_string() } else { name.clone() }, 19.0, pal.fg, true));
                            ui.label(theme::txt(format!("@{}", login), 13.5, pal.fg_muted, false));
                            ui::pill(ui, if typ == "Organization" { "组织" } else { "用户" }, pal.accent, pal.accent_soft);
                        });
                        if !bio.is_empty() {
                            ui.label(theme::txt(&bio, 13.5, pal.fg, false));
                        }
                        let mut bits: Vec<String> = Vec::new();
                        if !company.is_empty() {
                            bits.push(format!("公司 {}", company));
                        }
                        if !location.is_empty() {
                            bits.push(format!("位置 {}", location));
                        }
                        if !created.is_empty() {
                            bits.push(format!("加入于 {}", ui::fmt_iso_day(&created)));
                        }
                        if !bits.is_empty() {
                            ui.label(theme::txt(bits.join(" · "), 12.3, pal.fg_muted, false));
                        }
                        if !blog.is_empty() {
                            let url = if blog.starts_with("http") { blog.clone() } else { format!("https://{}", blog) };
                            if ui.add(egui::Label::new(theme::txt(&url, 12.5, pal.accent, false)).sense(Sense::click())).clicked() {
                                open_url(&url);
                            }
                        }
                    });
                });
                ui.add_space(8.0);
                ui.columns(3, |cols| {
                    stat_cell(&mut cols[0], pal, &format!("{}", api::i(&u, "public_repos")), "公开仓库");
                    stat_cell(&mut cols[1], pal, &format!("{}", api::i(&u, "followers")), "粉丝");
                    stat_cell(&mut cols[2], pal, &format!("{}", api::i(&u, "following")), "关注");
                });
                ui.add_space(4.0);
                if !html.is_empty() && ui::btn_sm(ui, pal, "打开 GitHub 主页", false).clicked() {
                    open_url(&html);
                }
            });
            ui::section_title(ui, pal, "最近更新的仓库");
            match app.resp.get(&repo_tag).cloned() {
                None => ui::loading(ui, pal, "仓库列表"),
                Some(Err(e)) => { ui.label(theme::txt(format!("仓库加载失败：{}", e), 12.5, pal.fg_muted, false)); }
                Some(Ok(Value::Array(rs))) => {
                    if rs.is_empty() {
                        ui.label(theme::txt("这个用户还没有公开仓库", 13.0, pal.fg_muted, false));
                    }
                    let mut go: Option<String> = None;
                    for r in &rs {
                        if repo_row(ui, pal, r) {
                            go = Some(s(r, "full_name"));
                        }
                        ui.add_space(2.0);
                    }
                    if let Some(full) = go {
                        app.code_sub.remove(&full);
                        app.go(View::Repo { full, tab: "code".into() });
                    }
                }
                _ => {}
            }
        }
    }
}

// ---------------- 代码片段（Gist） ----------------
fn view_gists(app: &mut App, ui: &mut Ui, pal: &Palette) {
    ui.horizontal(|ui| {
        ui.label(theme::txt("代码片段（Gist）", 19.0, pal.fg, true));
        if ui::btn_sm(ui, pal, "刷新", false).clicked() {
            app.reload("gists");
        }
        if ui::btn_sm(ui, pal, "打开 Gist 网页", false).clicked() {
            open_url("https://gist.github.com");
        }
    });
    if !app.logged() {
        ui::empty_state(ui, pal, "先连接 GitHub 账号", "连接后可查看你的 Gist 代码片段");
        return;
    }
    match app.resp.get("gists").cloned() {
        None => ui::loading(ui, pal, "代码片段"),
        Some(Err(e)) => {
            if ui::error_box(ui, pal, &e, Some("重试")) {
                app.reload("gists");
            }
            ui.label(theme::txt("提示：Gist 需要 classic 令牌勾选 gist 权限；没有权限时接口会返回 404/403。", 12.3, pal.fg_muted, false));
        }
        Some(Ok(Value::Array(arr))) => {
            if arr.is_empty() {
                ui::empty_state(ui, pal, "还没有代码片段", "在 GitHub 网页创建 Gist 后会显示在这里");
                return;
            }
            for g in &arr {
                let id = s(g, "id");
                let desc = s(g, "description");
                let public = api::b(g, "public");
                let updated = s(g, "updated_at");
                let html = s(g, "html_url");
                let files_obj = g.get("files").cloned().unwrap_or(Value::Null);
                let file_keys: Vec<String> = files_obj.as_object().map(|m| m.keys().cloned().collect()).unwrap_or_default();
                let open = *app.gist_open.get(&id).unwrap_or(&false);
                ui::card(ui, pal, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 1.5;
                            ui.label(theme::txt(if desc.is_empty() { "（无描述）".to_string() } else { desc.clone() }, 14.3, pal.fg, true));
                            ui.label(theme::txt(format!("{} · {} 个文件 · 更新于 {}", if public { "公开" } else { "私密" }, file_keys.len(), ui::fmt_ago(&updated)), 12.2, pal.fg_muted, false));
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui::btn_sm(ui, pal, if open { "收起" } else { "展开" }, false).clicked() {
                                app.gist_open.insert(id.clone(), !open);
                            }
                        });
                    });
                    ui.add_space(2.0);
                    ui.horizontal_wrapped(|ui| {
                        for k in &file_keys {
                            if let Some(f) = files_obj.get(k) {
                                ui::pill(ui, &format!("{} · {}", k, ui::fmt_bytes(api::i(f, "size").max(0) as u64)), pal.fg, pal.card2);
                            }
                        }
                    });
                    if open {
                        let gtag = format!("gist:{id}");
                        ui.add_space(4.0);
                        match app.resp.get(&gtag).cloned() {
                            None => { ui.horizontal(|ui| { ui.spinner(); ui.label(theme::txt("正在加载片段内容…", 12.5, pal.fg_muted, false)); }); }
                            Some(Err(e)) => { ui.label(theme::txt(format!("加载失败：{}", e), 12.5, pal.red, false)); }
                            Some(Ok(gv)) => {
                                if let Some(fo) = gv.get("files").and_then(|x| x.as_object()) {
                                    for (fname, f) in fo {
                                        ui.label(theme::txt(fname, 13.0, pal.fg, true));
                                        let content = s(f, "content");
                                        let lang = lang_for_ext(fname);
                                        ui::code_block_mode(ui, pal, &content, lang, app.store.s.hl);
                                        ui.add_space(4.0);
                                    }
                                }
                            }
                        }
                    }
                    ui.add_space(2.0);
                    if ui::btn_sm(ui, pal, "在浏览器打开", false).clicked() && !html.is_empty() {
                        open_url(&html);
                    }
                });
                ui.add_space(8.0);
            }
        }
        _ => {}
    }
}

// ---------------- 通知 ----------------
fn notif_type_zh(t: &str) -> &'static str {
    match t {
        "Issue" => "问题",
        "PullRequest" => "合并请求",
        "Release" => "发布",
        "Commit" => "提交",
        "Discussion" => "讨论",
        "CheckSuite" => "检查",
        "RepositoryInvitation" => "仓库邀请",
        "RepositoryVulnerabilityAlert" => "安全提醒",
        _ => "通知",
    }
}

fn view_notifs(app: &mut App, ui: &mut Ui, pal: &Palette) {
    ui.horizontal_wrapped(|ui| {
        ui.label(theme::txt("通知", 19.0, pal.fg, true));
        if ui::btn_sm(ui, pal, "刷新", false).clicked() {
            app.reload("notifs");
            app.reload("notifs_unread");
        }
        let mut mark_all = false;
        if app.logged() && ui::btn_sm(ui, pal, "全部标为已读", false).clicked() {
            mark_all = true;
        }
        let _ = mark_all;
        if mark_all {
            app.act("PUT", "/notifications", None, "已全部标为已读", &["notifs", "notifs_unread"]);
        }
    });
    if !app.logged() {
        ui::empty_state(ui, pal, "先填写云端访问令牌", "连接后才能看到你的 GitHub 通知");
        return;
    }
    match app.resp.get("notifs").cloned() {
        None => ui::loading(ui, pal, "通知"),
        Some(Err(e)) => {
            if ui::error_box(ui, pal, &e, Some("重试")) {
                app.reload("notifs");
            }
        }
        Some(Ok(Value::Array(arr))) => {
            if arr.is_empty() {
                ui::empty_state(ui, pal, "√ 都处理完了", "暂时没有新的通知");
                return;
            }
            let mut to_read: Option<String> = None;
            for n in &arr {
                let id = s(n, "id");
                let unread = api::b(n, "unread");
                let reason = s(n, "reason");
                let updated = s(n, "updated_at");
                let subject = n.get("subject").cloned().unwrap_or(Value::Null);
                let title = s(&subject, "title");
                let typ = notif_type_zh(&s(&subject, "type"));
                let repo = n.get("repository").map(|r| s(r, "full_name")).unwrap_or_default();
                let repo_url = n.get("repository").map(|r| s(r, "html_url")).unwrap_or_default();
                let clicked = ui::click_row(ui, pal, ("nt", &id), |ui| {
                    ui.horizontal(|ui| {
                        let (r, _) = ui.allocate_exact_size(egui::vec2(14.0, 22.0), Sense::hover());
                        if unread {
                            ui.painter().circle_filled(r.center(), 4.5, pal.accent);
                        } else {
                            ui.painter().circle_stroke(r.center(), 4.0, Stroke::new(1.0, pal.border));
                        }
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 1.0;
                            ui.label(theme::txt(&title, 14.0, pal.fg, unread));
                            ui.label(theme::txt(format!("{} · {} · {} · {}", repo, typ, reason, ui::fmt_ago(&updated)), 12.2, pal.fg_muted, false));
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if unread && ui::btn_sm(ui, pal, "标为已读", false).clicked() {
                                to_read = Some(id.clone());
                            }
                            if ui::btn_sm(ui, pal, "打开", false).clicked() {
                                if !repo_url.is_empty() {
                                    open_url(&repo_url);
                                }
                            }
                        });
                    });
                });
                let _ = clicked;
                ui.add_space(2.0);
            }
            if let Some(id) = to_read {
                app.act("PATCH", &format!("/notifications/threads/{id}"), None, "已标为已读", &["notifs", "notifs_unread"]);
            }
        }
        _ => {}
    }
}
