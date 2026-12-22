//! 各功能页面：发现 / 应用分类 / 开源替代 / AI 助手 / 热门排行 / 每月精选 / 我的收藏 / 下载中心 / 软件库 / 设置。
use crate::app::{accent_button, blend, button_at, card_frame, ghost_button, icon_button, icon_button_at, link_text, pill, round_button, soft_button, soft_frame, AiMsg, InstalledPkg, JithubApp, Page, TexState};
use crate::data::{self, App, Avail, SortMode};
use crate::net;
use crate::store::Transfer;
use crate::theme;
use eframe::egui::{self, Align, Align2, Color32, CursorIcon, FontId, Frame, Layout, Margin, Rect, Rounding, ScrollArea, Sense, Stroke, Ui, Vec2};
use std::time::Instant;

pub const HERO_REPOS: [&str; 5] = [
    "lively-community/lively",
    "rustdesk/rustdesk",
    "siyuan-note/siyuan",
    "localsend/localsend",
    "qier222/YesPlayMusic",
];

pub const PICKS: [&str; 15] = [
    "microsoft/PowerToys",
    "rustdesk/rustdesk",
    "siyuan-note/siyuan",
    "Flow-Launcher/Flow.Launcher",
    "GopeedLab/gopeed",
    "qier222/YesPlayMusic",
    "microsoft/terminal",
    "Genymobile/scrcpy",
    "team-spotube/spotube",
    "localsend/localsend",
    "ShareX/ShareX",
    "obsproject/obs-studio",
    "FreeCAD/FreeCAD",
    "pbatard/rufus",
    "marktext/marktext",
];

/// 粗略估算字符串在给定字号下的宽度并截断（中文按满宽、ASCII 按 0.56 宽）
pub fn fit_text(text: &str, size: f32, max_w: f32, bold: bool) -> String {
    let k = if bold { 1.04 } else { 1.0 };
    let width = |c: char| -> f32 {
        let cw = c as u32;
        if cw > 0x2e80 {
            size * k
        } else {
            size * 0.56 * k
        }
    };
    let total: f32 = text.chars().map(width).sum();
    if total <= max_w {
        return text.to_string();
    }
    let budget = (max_w - size).max(0.0);
    let mut acc = 0.0;
    let mut out = String::new();
    for c in text.chars() {
        let w = width(c);
        if acc + w > budget {
            break;
        }
        acc += w;
        out.push(c);
    }
    out.push('…');
    out
}

impl JithubApp {
    pub fn paint_icon_at(&mut self, ui: &Ui, full_name: &str, title: &str, rect: Rect) {
        let ctx = ui.ctx().clone();
        self.ensure_icon(&ctx, full_name);
        let pal = self.pal;
        let mut done = false;
        if let Some(Some(tex)) = self.icon_tex.get(full_name) {
            ui.painter().image(tex.id(), rect, Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
            done = true;
        }
        if !done {
            let p = ui.painter();
            p.rect_filled(rect, Rounding::same(rect.width() * 0.22), pal.accent_soft);
            let ch: String = title.chars().next().unwrap_or('?').to_uppercase().collect();
            p.text(rect.center(), Align2::CENTER_CENTER, ch, FontId::new(rect.width() * 0.42, theme::bold_family()), pal.accent);
        }
    }

    fn paint_letter_icon(&self, ui: &Ui, title: &str, rect: Rect, color_seed: &str) {
        let pal = self.pal;
        let p = ui.painter();
        let seed: u32 = color_seed.bytes().fold(7u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32));
        let palette = [(0x2f, 0x6b, 0xff), (0x7c, 0x3a, 0xed), (0x0e, 0xa5, 0xe9), (0x10, 0xb9, 0x81), (0xf5, 0x9e, 0x0b), (0xef, 0x44, 0x44), (0xec, 0x48, 0x99)];
        let c = palette[(seed as usize) % palette.len()];
        let bg = Color32::from_rgb(c.0, c.1, c.2);
        p.rect_filled(rect, Rounding::same(rect.width() * 0.22), bg);
        let ch: String = title.chars().next().unwrap_or('?').to_uppercase().collect();
        p.text(rect.center(), Align2::CENTER_CENTER, ch, FontId::new(rect.width() * 0.42, theme::bold_family()), Color32::WHITE);
        let _ = pal;
    }

    // ======================= 搜索 =======================

    pub fn page_search(&mut self, ui: &mut Ui) {
        let pal = self.pal;
        let q = self.query.trim().to_string();
        let hits: Vec<usize> = data::search(&self.catalog.apps, &q).into_iter().map(|a| self.index[&a.full_name.to_lowercase()]).collect();
        Frame::none().inner_margin(Margin::symmetric(26.0, 6.0)).show(ui, |ui| {
            ScrollArea::vertical().id_salt("search-scroll").auto_shrink([false, false]).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(theme::txt(format!("搜索「{q}」"), 22.0, pal.text, true));
                    ui.label(theme::txt(format!("{} 个结果", hits.len()), 14.0, pal.muted, false));
                });
                ui.add_space(8.0);
                if hits.is_empty() {
                    ui.add_space(20.0);
                    ui.label(theme::txt("没有找到匹配的应用。试试更短的关键词，或按分类浏览。", 15.0, pal.text2, false));
                    return;
                }
                self.grid_cards(ui, &hits, 3);
                ui.add_space(24.0);
            });
        });
    }

    /// 三列/多列应用卡片网格
    pub fn grid_cards(&mut self, ui: &mut Ui, ids: &[usize], cols: usize) {
        let gap = 16.0;
        let total_w = ui.available_width();
        let w = ((total_w - gap * (cols as f32 - 1.0)) / cols as f32).max(160.0);
        let h = 78.0;
        let mut i = 0;
        while i < ids.len() {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for k in 0..cols {
                    if i + k < ids.len() {
                        self.app_card_cell(ui, ids[i + k], w, h);
                    } else {
                        let (_, _) = ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());
                    }
                }
            });
            ui.add_space(4.0);
            i += cols;
        }
    }

    pub fn app_card_cell(&mut self, ui: &mut Ui, idx: usize, w: f32, h: f32) {
        let pal = self.pal;
        let app = self.catalog.apps[idx].clone();
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click());
        let hover = resp.hovered();
        {
            let p = ui.painter();
            p.rect_filled(rect, Rounding::same(14.0), pal.card);
            p.rect_stroke(rect, Rounding::same(14.0), Stroke::new(1.0, if hover { blend(pal.border, pal.accent, 0.55) } else { pal.border }));
        }
        let icon_rect = Rect::from_min_size(egui::pos2(rect.left() + 16.0, rect.center().y - 23.0), Vec2::splat(46.0));
        self.paint_icon_at(ui, &app.full_name, &app.title, icon_rect);
        let btn_w = 58.0;
        let btn_h = 30.0;
        let btn_rect = Rect::from_center_size(egui::pos2(rect.right() - 16.0 - btn_w / 2.0, rect.center().y), Vec2::new(btn_w, btn_h));
        let text_x = icon_rect.right() + 13.0;
        let text_w = (btn_rect.left() - 10.0 - text_x).max(30.0);
        let hover_pos = ui.ctx().pointer_hover_pos();
        let bhover = hover && hover_pos.map(|p| btn_rect.contains(p)).unwrap_or(false);
        let p = ui.painter();
        p.text(egui::pos2(text_x, rect.center().y - 12.0), Align2::LEFT_CENTER, fit_text(&app.title, 15.0, text_w, true), FontId::new(15.0, theme::bold_family()), pal.text);
        let sub = format!("{} · {}", data::cat_label(data::primary_group(&app)), format!("☆ {}", data::hot(app.stars)));
        p.text(egui::pos2(text_x, rect.center().y + 11.0), Align2::LEFT_CENTER, fit_text(&sub, 12.5, text_w, false), FontId::new(12.5, egui::FontFamily::Proportional), pal.muted);
        p.rect_filled(btn_rect, Rounding::same(9.0), if bhover { pal.accent } else { pal.accent_soft });
        p.text(btn_rect.center(), Align2::CENTER_CENTER, if app.dl("linux").is_some() { "获取" } else { "查看" }, FontId::new(13.0, theme::bold_family()), if bhover { Color32::WHITE } else { pal.accent });
        if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
            self.open_detail(ui.ctx(), &app.full_name);
        }
    }

    /// 排行/列表行（带序号、图标、标题、简介、右侧指标）
    pub fn rank_row(&mut self, ui: &mut Ui, idx: usize, rank: Option<usize>, right_text: &str, note: &str, w: f32) {
        let pal = self.pal;
        let app = self.catalog.apps[idx].clone();
        let h = 64.0;
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click());
        if resp.hovered() {
            ui.painter().rect_filled(rect, Rounding::same(12.0), blend(pal.card, pal.accent_soft, 0.45));
        }
        let mut x = rect.left() + 8.0;
        if let Some(r) = rank {
            let col = if r <= 2 { pal.accent } else { pal.muted };
            ui.painter().text(egui::pos2(x + 10.0, rect.center().y), Align2::CENTER_CENTER, format!("{}", r + 1), FontId::new(15.0, theme::bold_family()), col);
            x += 30.0;
        }
        let icon_rect = Rect::from_min_size(egui::pos2(x, rect.center().y - 20.0), Vec2::splat(40.0));
        self.paint_icon_at(ui, &app.full_name, &app.title, icon_rect);
        let tx = icon_rect.right() + 12.0;
        let right_w = 88.0;
        let text_w = (rect.right() - right_w - 12.0 - tx).max(40.0);
        let p = ui.painter();
        p.text(egui::pos2(tx, rect.center().y - 11.0), Align2::LEFT_CENTER, fit_text(&app.title, 14.5, text_w, true), FontId::new(14.5, theme::bold_family()), pal.text);
        let sub = if note.is_empty() { app.summary.clone() } else { format!("{} · {}", app.summary, note) };
        p.text(egui::pos2(tx, rect.center().y + 10.0), Align2::LEFT_CENTER, fit_text(&sub, 12.5, text_w, false), FontId::new(12.5, egui::FontFamily::Proportional), pal.muted);
        p.text(egui::pos2(rect.right() - 14.0, rect.center().y), Align2::RIGHT_CENTER, right_text, FontId::new(12.5, egui::FontFamily::Proportional), pal.muted);
        if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
            self.open_detail(ui.ctx(), &app.full_name);
        }
    }

    // ======================= 发现 =======================

    pub fn page_explore(&mut self, ui: &mut Ui) {
        let pal = self.pal;
        Frame::none().inner_margin(Margin::symmetric(26.0, 6.0)).show(ui, |ui| {
            ScrollArea::vertical().id_salt("explore-scroll").auto_shrink([false, false]).show(ui, |ui| {
                // ---------- Hero 轮播 ----------
                let mut heroes: Vec<usize> = HERO_REPOS.iter().filter_map(|r| self.index.get(&r.to_lowercase()).copied()).collect();
                if heroes.len() < 3 {
                    heroes = self.catalog.apps.iter().enumerate().filter(|(_, a)| !a.screenshots.is_empty()).take(5).map(|(i, _)| i).collect();
                }
                if !heroes.is_empty() {
                    if self.hero >= heroes.len() {
                        self.hero = 0;
                    }
                    if self.hero_at.elapsed().as_secs_f32() > 7.0 {
                        self.hero = (self.hero + 1) % heroes.len();
                        self.hero_at = Instant::now();
                    }
                    let idx = heroes[self.hero];
                    let app = self.catalog.apps[idx].clone();
                    let w = ui.available_width().max(300.0);
                    let h = 252.0;
                    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click());
                    let rnd = Rounding::same(18.0);
                    ui.painter().rect_filled(rect, rnd, Color32::from_rgb(0x0f, 0x1a, 0x33));
                    // 背景截图（右侧）
                    if let Some(shot) = app.screenshots.first() {
                        let key = shot.clone();
                        self.request_image(ui.ctx(), &key);
                        let mut ready = None;
                        if let Some(TexState::Ready(tex, dim)) = self.img_tex.get(&key) {
                            ready = Some((tex.id(), *dim));
                        }
                        if let Some((id, dim)) = ready {
                            let area = Rect::from_min_max(egui::pos2(rect.left() + rect.width() * 0.42, rect.top()), rect.max);
                            let scale = (area.width() / dim.x).max(area.height() / dim.y);
                            let draw = Vec2::new(dim.x * scale, dim.y * scale);
                            let target = Rect::from_center_size(area.center(), draw);
                            let cp = ui.painter().with_clip_rect(rect.intersect(area).shrink2(Vec2::splat(0.0)));
                            cp.image(id, target, Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::from_rgba_unmultiplied(255, 255, 255, 235));
                        }
                    }
                    // 左侧文字
                    {
                        let p = ui.painter();
                        let tx = rect.left() + 34.0;
                        let max_w = rect.width() * 0.5;
                        p.text(egui::pos2(tx, rect.top() + 86.0), Align2::LEFT_CENTER, fit_text(&app.title, 34.0, max_w, true), FontId::new(34.0, theme::bold_family()), Color32::WHITE);
                        p.text(egui::pos2(tx, rect.top() + 130.0), Align2::LEFT_CENTER, fit_text(&app.summary, 15.5, max_w, false), FontId::new(15.5, egui::FontFamily::Proportional), Color32::from_rgb(0xd7, 0xe1, 0xf5));
                        let sub = format!("{} · ☆ {}", data::cat_label(data::primary_group(&app)), data::hot(app.stars));
                        p.text(egui::pos2(tx, rect.top() + 158.0), Align2::LEFT_CENTER, sub, FontId::new(13.0, egui::FontFamily::Proportional), Color32::from_rgb(0x9f, 0xb2, 0xd4));
                        // 查看详情按钮
                        let br = Rect::from_min_size(egui::pos2(tx, rect.top() + 180.0), Vec2::new(132.0, 40.0));
                        let hover_pos = ui.ctx().pointer_hover_pos();
                        let bh = resp.hovered() && hover_pos.map(|q| br.contains(q)).unwrap_or(false);
                        p.rect_filled(br, Rounding::same(20.0), if bh { Color32::from_rgb(0xea, 0xf1, 0xff) } else { Color32::WHITE });
                        p.text(br.center(), Align2::CENTER_CENTER, "查看详情  →", FontId::new(14.5, theme::bold_family()), Color32::from_rgb(0x10, 0x18, 0x28));
                        // 圆点
                        let n = heroes.len();
                        let dots_w = n as f32 * 18.0;
                        let dx = rect.center().x - dots_w / 2.0 + 8.0;
                        for i in 0..n {
                            let c = egui::pos2(dx + i as f32 * 18.0, rect.bottom() - 20.0);
                            if i == self.hero {
                                p.rect_filled(Rect::from_center_size(c, Vec2::new(18.0, 5.0)), Rounding::same(3.0), Color32::WHITE);
                            } else {
                                p.circle_filled(c, 2.6, Color32::from_rgba_unmultiplied(255, 255, 255, 120));
                            }
                        }
                        // 左右箭头
                        for (k, ic) in [(0usize, "back"), (1usize, "next")] {
                            let cc = egui::pos2(rect.right() - 34.0 - (1 - k) as f32 * 44.0, rect.bottom() - 30.0);
                            let cr = Rect::from_center_size(cc, Vec2::splat(34.0));
                            p.circle_filled(cc, 17.0, Color32::from_rgba_unmultiplied(0, 0, 0, 70));
                            let ir = Rect::from_center_size(cc, Vec2::splat(15.0));
                            crate::icons::draw(p, ic, ir, Color32::WHITE);
                            if resp.clicked() {
                                if let Some(pos) = hover_pos {
                                    if cr.contains(pos) {
                                        if k == 0 {
                                            self.hero = (self.hero + n - 1) % n;
                                        } else {
                                            self.hero = (self.hero + 1) % n;
                                        }
                                        self.hero_at = Instant::now();
                                    }
                                }
                            }
                        }
                    }
                    if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                        let hover_pos = ui.ctx().pointer_hover_pos();
                        let on_arrow = hover_pos
                            .map(|pos| {
                                let a = Rect::from_center_size(egui::pos2(rect.right() - 34.0, rect.bottom() - 30.0), Vec2::splat(34.0));
                                let b = Rect::from_center_size(egui::pos2(rect.right() - 78.0, rect.bottom() - 30.0), Vec2::splat(34.0));
                                a.contains(pos) || b.contains(pos)
                            })
                            .unwrap_or(false);
                        if !on_arrow {
                            self.open_detail(ui.ctx(), &app.full_name);
                        }
                    }
                    ui.add_space(18.0);
                }

                // ---------- 精选应用 ----------
                self.title_row(ui, "精选应用", Some(("查看全部", Page::Apps)));
                ui.add_space(4.0);
                let mut picks: Vec<usize> = PICKS.iter().filter_map(|r| self.index.get(&r.to_lowercase()).copied()).collect();
                picks.truncate(6);
                if picks.len() < 6 {
                    for i in 0..self.catalog.apps.len() {
                        if picks.len() >= 6 {
                            break;
                        }
                        if !picks.contains(&i) {
                            picks.push(i);
                        }
                    }
                }
                self.grid_cards(ui, &picks, 3);
                ui.add_space(18.0);

                // ---------- 热门排行 ----------
                self.title_row(ui, "热门排行", Some(("查看全部", Page::Charts)));
                ui.add_space(4.0);
                let top: Vec<usize> = (0..self.catalog.apps.len().min(6)).collect();
                let col_w = ((ui.available_width() - 20.0) / 2.0).max(240.0);
                let rows = (top.len() + 1) / 2;
                for r in 0..rows {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 20.0;
                        for c in 0..2 {
                            let k = r + c * rows;
                            if k < top.len() {
                                let idx = top[k];
                                let stars = self.catalog.apps[idx].stars;
                                self.rank_row(ui, idx, Some(k), &format!("☆ {}", data::hot(stars)), "", col_w);
                            }
                        }
                    });
                }
                ui.add_space(28.0);
            });
        });
    }

    // ======================= 应用分类 =======================

    pub fn page_apps(&mut self, ui: &mut Ui) {
        let pal = self.pal;
        Frame::none().inner_margin(Margin::symmetric(26.0, 6.0)).show(ui, |ui| {
            ScrollArea::vertical().id_salt("apps-scroll").auto_shrink([false, false]).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(theme::txt("全部应用", 26.0, pal.text, true));
                    ui.add_space(4.0);
                    ui.label(theme::txt(format!("{}", self.filtered_apps().len()), 14.0, pal.muted, false));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(theme::txt("Linux", 14.0, pal.muted, false));
                    });
                });
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    let cur = self.cat_filter.as_deref().map(data::cat_label).unwrap_or("全部分类");
                    egui::ComboBox::from_id_salt("cat-filter").width(160.0).selected_text(theme::txt(cur, 14.0, pal.text, false)).show_ui(ui, |ui| {
                        if ui.selectable_label(self.cat_filter.is_none(), "全部分类").clicked() {
                            self.cat_filter = None;
                        }
                        for (id, label) in data::CATS {
                            let sel = self.cat_filter.as_deref() == Some(id);
                            if ui.selectable_label(sel, label).clicked() {
                                self.cat_filter = Some(id.to_string());
                            }
                        }
                    });
                    egui::ComboBox::from_id_salt("sort-mode").width(130.0).selected_text(theme::txt(self.sort.label(), 14.0, pal.text, false)).show_ui(ui, |ui| {
                        for m in [SortMode::Stars, SortMode::Recent, SortMode::Name] {
                            if ui.selectable_label(self.sort == m, m.label()).clicked() {
                                self.sort = m;
                            }
                        }
                    });
                    egui::ComboBox::from_id_salt("avail").width(150.0).selected_text(theme::txt(self.avail.label(), 14.0, pal.text, false)).show_ui(ui, |ui| {
                        for a in [Avail::All, Avail::Linux, Avail::Web, Avail::Other] {
                            if ui.selectable_label(self.avail == a, a.label()).clicked() {
                                self.avail = a;
                            }
                        }
                    });
                });
                ui.add_space(10.0);
                let ids = self.filtered_apps();
                if ids.is_empty() {
                    ui.add_space(24.0);
                    ui.label(theme::txt("没有符合条件的应用，换个分类或筛选条件试试。", 15.0, pal.text2, false));
                } else {
                    self.grid_cards(ui, &ids, 3);
                }
                ui.add_space(28.0);
            });
        });
    }

    pub fn filtered_apps(&self) -> Vec<usize> {
        let mut ids: Vec<usize> = self
            .catalog
            .apps
            .iter()
            .enumerate()
            .filter(|(_, a)| {
                if let Some(c) = &self.cat_filter {
                    if !a.groups.iter().any(|g| g == c) {
                        return false;
                    }
                }
                match self.avail {
                    Avail::All => true,
                    Avail::Linux => a.dl("linux").is_some(),
                    Avail::Web => a.web_url().is_some(),
                    Avail::Other => a.dl("linux").is_none() && a.web_url().is_none(),
                }
            })
            .map(|(i, _)| i)
            .collect();
        match self.sort {
            SortMode::Stars => {}
            SortMode::Recent => ids.sort_by(|a, b| self.catalog.apps[*b].pushed_at.cmp(&self.catalog.apps[*a].pushed_at)),
            SortMode::Name => ids.sort_by(|a, b| self.catalog.apps[*a].title.to_lowercase().cmp(&self.catalog.apps[*b].title.to_lowercase())),
        }
        ids
    }

    // ======================= 开源替代 =======================

    pub fn page_alts(&mut self, ui: &mut Ui) {
        let pal = self.pal;
        Frame::none().inner_margin(Margin::symmetric(26.0, 6.0)).show(ui, |ui| {
            ScrollArea::vertical().id_salt("alts-scroll").auto_shrink([false, false]).show(ui, |ui| {
                ui.label(theme::txt("开源替代", 26.0, pal.text, true));
                ui.label(theme::txt(format!("{} 个用途场景 · 数据来自上游 Jithub 的开源替代清单", self.topics.len()), 13.5, pal.muted, false));
                ui.add_space(10.0);
                for topic in self.topics.clone() {
                    let frame = card_frame(&pal).inner_margin(Margin::symmetric(18.0, 14.0));
                    frame.show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.label(theme::txt(&topic.title, 17.5, pal.text, true));
                            for b in &topic.brands {
                                pill(ui, &format!("替代 {b}"), pal.text2, pal.card2, 12.0);
                            }
                        });
                        ui.add_space(6.0);
                        for opt in &topic.options {
                            let idx = self.index.get(&opt.repo.to_lowercase()).copied();
                            soft_frame(&pal).inner_margin(Margin::symmetric(14.0, 11.0)).show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    let title = idx.map(|i| self.catalog.apps[i].title.clone()).unwrap_or_else(|| opt.repo.split('/').last().unwrap_or(&opt.repo).to_string());
                                    if let Some(i) = idx {
                                        let (ir, _) = ui.allocate_exact_size(Vec2::splat(38.0), Sense::hover());
                                        self.paint_icon_at(ui, &self.catalog.apps[i].full_name.clone(), &title, ir);
                                    } else {
                                        let (ir, _) = ui.allocate_exact_size(Vec2::splat(38.0), Sense::hover());
                                        self.paint_letter_icon(ui, &title, ir, &opt.repo);
                                    }
                                    ui.vertical(|ui| {
                                        ui.horizontal(|ui| {
                                            ui.label(theme::txt(&title, 15.0, pal.text, true));
                                            ui.label(theme::txt(&opt.repo, 12.0, pal.muted, false));
                                        });
                                        ui.horizontal(|ui| {
                                            pill(ui, &opt.license, pal.text2, pal.card, 11.5);
                                            pill(ui, &format!("中文：{}", opt.language), pal.text2, pal.card, 11.5);
                                            pill(ui, &format!("上手：{}", opt.effort), pal.text2, pal.card, 11.5);
                                        });
                                    });
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if idx.is_some() {
                                            if soft_button(ui, "查看详情", Vec2::new(84.0, 30.0), &pal).clicked() {
                                                self.open_detail(ui.ctx(), &opt.repo);
                                            }
                                        } else if ghost_button(ui, "GitHub ↗", Vec2::new(86.0, 30.0), &pal).clicked() {
                                            net::open_external(&format!("https://github.com/{}", opt.repo));
                                        }
                                    });
                                });
                                ui.add_space(4.0);
                                ui.label(theme::txt(&opt.fit, 13.5, pal.text2, false));
                                ui.label(theme::txt(format!("迁移提醒：{}", opt.limit), 12.5, pal.muted, false));
                            });
                            ui.add_space(6.0);
                        }
                    });
                    ui.add_space(12.0);
                }
                ui.add_space(24.0);
            });
        });
    }

    // ======================= AI 助手 =======================

    pub fn page_assistant(&mut self, ui: &mut Ui) {
        let pal = self.pal;
        Frame::none().inner_margin(Margin::symmetric(26.0, 6.0)).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(theme::txt("AI 助手", 26.0, pal.text, true));
                let online = !self.store.settings.ai_key.is_empty();
                pill(ui, if online { "在线模型" } else { "内置本地助手" }, if online { pal.green } else { pal.accent }, if online { blend(pal.card, pal.green, 0.16) } else { pal.accent_soft }, 12.0);
            });
            let avail_h = ui.available_height();
            let msg_h = (avail_h - 70.0).max(120.0);
            let full_w = ui.available_width();
            ui.allocate_ui_with_layout(Vec2::new(full_w, msg_h), Layout::top_down(Align::Min), |ui| {
            ui.set_width(full_w);
            ui.set_max_height(msg_h);
            ScrollArea::vertical().id_salt("assistant-scroll").max_height(msg_h).auto_shrink([false, false]).show(ui, |ui| {
                if self.ai_messages.is_empty() {
                    let frame = card_frame(&pal).inner_margin(Margin::symmetric(18.0, 16.0));
                    frame.show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(theme::txt("想找一款软件？直接说要做什么", 17.0, pal.text, true));
                        ui.add_space(4.0);
                        ui.label(theme::txt("未填写 API Key 时使用内置本地助手：从 591 款应用的中文简介、分类与主题里检索；在「设置 → AI 助手」填写 OpenAI 兼容接口后，可由在线模型回答并推荐应用。", 13.5, pal.text2, false));
                        ui.add_space(10.0);
                        ui.horizontal_wrapped(|ui| {
                            for s in ["找一款录屏软件", "远程协助", "好用的下载工具", "本地笔记与知识库", "看漫画和电子书的", "管理密码"] {
                                if soft_button(ui, s, Vec2::new(16.0 + s.chars().count() as f32 * 14.5, 32.0), &pal).clicked() {
                                    self.ai_input = s.to_string();
                                    self.send_assistant(ui.ctx());
                                }
                            }
                        });
                    });
                    ui.add_space(8.0);
                }
                let msgs = self.ai_messages.clone();
                for (i, msg) in msgs.iter().enumerate() {
                    if msg.user {
                        ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                            let frame = Frame::none().fill(pal.accent).rounding(Rounding::same(14.0)).inner_margin(Margin::symmetric(14.0, 10.0));
                            let fw = (ui.available_width() * 0.72).max(120.0);
                            frame.show(ui, |ui| {
                                ui.set_max_width(fw);
                                ui.label(theme::txt(&msg.text, 14.5, Color32::WHITE, false));
                            });
                        });
                    } else {
                        let frame = Frame::none().fill(pal.card).stroke(Stroke::new(1.0, pal.border)).rounding(Rounding::same(14.0)).inner_margin(Margin::symmetric(16.0, 12.0));
                        frame.show(ui, |ui| {
                            ui.set_max_width(ui.available_width() * 0.86);
                            ui.label(theme::txt(&msg.text, 14.5, pal.text, false));
                            if !msg.apps.is_empty() {
                                ui.add_space(6.0);
                                for full in &msg.apps {
                                    if let Some(idx) = self.index.get(&full.to_lowercase()).copied() {
                                        self.assistant_app_row(ui, idx);
                                    }
                                }
                            }
                        });
                    }
                    ui.add_space(if i + 1 == msgs.len() { 4.0 } else { 6.0 });
                }
                if self.ai_busy {
                    ui.label(theme::txt("AI 正在思考…", 13.5, pal.muted, false));
                }
            });
            });
            ui.add_space(6.0);
            // 输入栏
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                let send_w = 84.0;
                let field_w = (ui.available_width() - send_w - 10.0).max(160.0);
                let mut input = std::mem::take(&mut self.ai_input);
                let mut enter = false;
                let fr = Frame::none().fill(pal.card).stroke(Stroke::new(1.0, pal.border)).rounding(Rounding::same(12.0)).inner_margin(Margin::symmetric(14.0, 8.0));
                fr.show(ui, |ui| {
                    ui.set_width(field_w - 28.0);
                    let te = egui::TextEdit::singleline(&mut input).frame(false).hint_text(theme::txt("告诉 AI 助手你想做什么，例如：找一款录屏软件", 14.5, pal.muted, false)).desired_width(field_w - 28.0).vertical_align(Align::Center);
                    let r = ui.add(te);
                    if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        enter = true;
                    }
                });
                self.ai_input = input;
                if enter {
                    self.send_assistant(ui.ctx());
                }
                let busy = self.ai_busy;
                let label = if busy { "思考中" } else { "发送" };
                if accent_button(ui, label, Vec2::new(send_w, 36.0), &pal).clicked() && !busy {
                    self.send_assistant(ui.ctx());
                }
            });
        });
    }

    fn assistant_app_row(&mut self, ui: &mut Ui, idx: usize) {
        let pal = self.pal;
        let app = self.catalog.apps[idx].clone();
        let w = ui.available_width();
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 54.0), Sense::click());
        ui.painter().rect_filled(rect, Rounding::same(10.0), pal.card2);
        let ir = Rect::from_min_size(egui::pos2(rect.left() + 10.0, rect.center().y - 17.0), Vec2::splat(34.0));
        self.paint_icon_at(ui, &app.full_name, &app.title, ir);
        let tx = ir.right() + 10.0;
        let tw = rect.right() - tx - 12.0;
        ui.painter().text(egui::pos2(tx, rect.center().y - 9.0), Align2::LEFT_CENTER, fit_text(&format!("{}  ·  ☆ {}", app.title, data::hot(app.stars)), 13.5, tw, true), FontId::new(13.5, theme::bold_family()), pal.text);
        ui.painter().text(egui::pos2(tx, rect.center().y + 9.0), Align2::LEFT_CENTER, fit_text(&format!("{} · {}", data::cat_label(data::primary_group(&app)), app.summary), 12.0, tw, false), FontId::new(12.0, egui::FontFamily::Proportional), pal.muted);
        if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
            self.open_detail(ui.ctx(), &app.full_name);
        }
    }

    pub fn send_assistant(&mut self, ctx: &egui::Context) {
        let text = self.ai_input.trim().to_string();
        if text.is_empty() || self.ai_busy {
            return;
        }
        self.ai_input.clear();
        self.ai_messages.push(AiMsg { user: true, text: text.clone(), apps: Vec::new() });
        self.ai_scroll = true;
        if !self.store.settings.ai_key.is_empty() {
            self.ai_busy = true;
            let tx = self.tx.clone();
            let ctx2 = ctx.clone();
            let base = self.store.settings.ai_base.trim().trim_end_matches('/').to_string();
            let key = self.store.settings.ai_key.clone();
            let model = self.store.settings.ai_model.clone();
            // 目录摘要
            let mut cat = String::new();
            for a in &self.catalog.apps {
                cat.push_str(&format!("{}/{}/{}: {}\n", a.full_name, a.title, data::cat_label(data::primary_group(a)), a.summary));
            }
            let history_txt: String = self.ai_messages.iter().rev().take(6).rev().map(|m| format!("{}: {}", if m.user { "用户" } else { "助手" }, m.text)).collect::<Vec<_>>().join("\n");
            std::thread::spawn(move || {
                let url = format!("{base}/chat/completions");
                let body = serde_json::json!({
                    "model": model,
                    "temperature": 0.3,
                    "messages": [
                        {"role": "system", "content": format!("你是 Jithub 的开源软件助手，帮助用户从下面的应用目录中挑选软件。请用简体中文简洁回答（不超过 150 字），并在末尾用「推荐：owner/repo」列出 1 到 3 个最合适的仓库名。\n\n应用目录：\n{cat}")},
                        {"role": "user", "content": history_txt}
                    ]
                });
                let res = net::post_json(&url, &[("Authorization", &format!("Bearer {key}")), ("Content-Type", "application/json")], &body.to_string(), 60)
                    .and_then(|s| {
                        let v: serde_json::Value = serde_json::from_str(&s).map_err(|e| format!("返回解析失败：{e}"))?;
                        v["choices"][0]["message"]["content"].as_str().map(|s| s.to_string()).ok_or_else(|| "AI 返回内容为空".to_string())
                    });
                let _ = tx.send(crate::app::Ev::Ai { res });
                ctx2.request_repaint();
            });
        } else {
            let (reply, apps) = local_assistant(&self.catalog, &text);
            self.ai_messages.push(AiMsg { user: false, text: reply, apps });
            self.ai_scroll = true;
        }
    }

    // ======================= 热门排行 =======================

    pub fn page_charts(&mut self, ui: &mut Ui) {
        let pal = self.pal;
        Frame::none().inner_margin(Margin::symmetric(26.0, 6.0)).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(theme::txt("热门排行", 26.0, pal.text, true));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(theme::txt(format!("目录更新于 {}", data::date_cn(&self.catalog.generated_at.clone())), 12.5, pal.muted, false));
                });
            });
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                for (i, label) in ["最多星标", "最多 Fork", "最近更新"].iter().enumerate() {
                    let active = self.charts_tab == i as u8;
                    let fg = if active { pal.accent } else { pal.text2 };
                    let fill = if active { pal.accent_soft } else { pal.card };
                    if round_button(ui, label, FontId::new(14.0, if active { theme::bold_family() } else { egui::FontFamily::Proportional }), fg, fill, Some(if active { pal.accent } else { pal.border }), Vec2::new(96.0, 32.0), 16.0).clicked() {
                        self.charts_tab = i as u8;
                    }
                }
            });
            ui.add_space(8.0);
            ScrollArea::vertical().id_salt("charts-scroll").auto_shrink([false, false]).show(ui, |ui| {
                let mut ids: Vec<usize> = (0..self.catalog.apps.len()).collect();
                match self.charts_tab {
                    0 => ids.sort_by(|a, b| self.catalog.apps[*b].stars.cmp(&self.catalog.apps[*a].stars)),
                    1 => ids.sort_by(|a, b| self.catalog.apps[*b].forks.cmp(&self.catalog.apps[*a].forks)),
                    _ => {
                        ids.retain(|i| self.catalog.apps[*i].stars >= 500);
                        ids.sort_by(|a, b| self.catalog.apps[*b].pushed_at.cmp(&self.catalog.apps[*a].pushed_at));
                    }
                }
                ids.truncate(60);
                let w = ui.available_width();
                for (rank, idx) in ids.iter().enumerate() {
                    let app = self.catalog.apps[*idx].clone();
                    let (right, note) = match self.charts_tab {
                        0 => (format!("☆ {}", data::hot(app.stars)), String::new()),
                        1 => (format!("{} forks", data::hot(app.forks)), String::new()),
                        _ => (data::date_only(&app.pushed_at), data::ago(&app.pushed_at)),
                    };
                    self.rank_row(ui, *idx, Some(rank), &right, &note, w);
                }
                ui.add_space(24.0);
            });
        });
    }

    // ======================= 每月精选 =======================

    pub fn page_monthly(&mut self, ui: &mut Ui) {
        let pal = self.pal;
        Frame::none().inner_margin(Margin::symmetric(26.0, 6.0)).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(theme::txt("每月精选", 26.0, pal.text, true));
                ui.label(theme::txt("HelloGitHub 月刊 · 每月挑选有趣、实用的开源项目", 13.5, pal.muted, false));
            });
            ui.add_space(6.0);
            if self.issues.is_empty() {
                ui.label(theme::txt("没有可用的月刊数据", 15.0, pal.text2, false));
                return;
            }
            let avail_h = ui.available_height();
            let total_w = ui.available_width();
            let left_w = 176.0;
            let right_w = (total_w - left_w - 12.0).max(300.0);
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                // 左侧期号列表
                ui.allocate_ui_with_layout(Vec2::new(left_w, avail_h), Layout::top_down(Align::Min), |ui| {
                ui.set_width(left_w);
                ScrollArea::vertical().id_salt("monthly-issues").max_width(left_w).max_height(avail_h - 8.0).auto_shrink([false, false]).show(ui, |ui| {
                    ui.set_width(168.0);
                    for (i, issue) in self.issues.iter().enumerate() {
                        let active = i == self.monthly_sel;
                        let w = ui.available_width();
                        let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 54.0), Sense::click());
                        if active {
                            ui.painter().rect_filled(rect, Rounding::same(10.0), pal.accent_soft);
                        } else if resp.hovered() {
                            ui.painter().rect_filled(rect, Rounding::same(10.0), pal.card);
                        }
                        let col = if active { pal.accent } else { pal.text };
                        ui.painter().text(egui::pos2(rect.left() + 14.0, rect.center().y - 9.0), Align2::LEFT_CENTER, format!("第 {} 期", issue.number), FontId::new(14.5, if active { theme::bold_family() } else { egui::FontFamily::Proportional }), col);
                        ui.painter().text(egui::pos2(rect.left() + 14.0, rect.center().y + 10.0), Align2::LEFT_CENTER, format!("{} 个项目", issue.projects.len()), FontId::new(12.0, egui::FontFamily::Proportional), pal.muted);
                        if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                            self.monthly_sel = i;
                        }
                    }
                });
                });
                ui.add_space(8.0);
                // 右侧期内容
                let sel = self.monthly_sel.min(self.issues.len() - 1);
                let issue = self.issues[sel].clone();
                ui.allocate_ui_with_layout(Vec2::new(right_w, avail_h), Layout::top_down(Align::Min), |ui| {
                ui.set_width(right_w);
                ScrollArea::vertical().id_salt(("monthly-issue", sel)).max_height(avail_h - 8.0).auto_shrink([false, false]).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(theme::txt(format!("《HelloGitHub》第 {} 期", issue.number), 20.0, pal.text, true));
                        if ghost_button(ui, "在浏览器打开月刊 ↗", Vec2::new(148.0, 30.0), &pal).clicked() {
                            net::open_external(&format!("https://github.com/521xueweihan/HelloGitHub/blob/master/content/HelloGitHub{}.md", issue.number));
                        }
                    });
                    ui.add_space(4.0);
                    for (n, p) in issue.projects.iter().enumerate() {
                        let idx = self.index.get(&p.repo.to_lowercase()).copied();
                        let title = idx.map(|i| self.catalog.apps[i].title.clone()).unwrap_or_else(|| p.repo.split('/').last().unwrap_or(&p.repo).to_string());
                        let w = ui.available_width();
                        let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 68.0), Sense::click());
                        let hover = resp.hovered();
                        ui.painter().rect_filled(rect, Rounding::same(12.0), if hover { blend(pal.card, pal.accent_soft, 0.4) } else { pal.card });
                        ui.painter().rect_stroke(rect, Rounding::same(12.0), Stroke::new(1.0, pal.border));
                        ui.painter().text(egui::pos2(rect.left() + 16.0, rect.center().y), Align2::LEFT_CENTER, format!("{}", n + 1), FontId::new(14.0, theme::bold_family()), pal.muted);
                        let ir = Rect::from_min_size(egui::pos2(rect.left() + 38.0, rect.center().y - 20.0), Vec2::splat(40.0));
                        if let Some(i) = idx {
                            let full = self.catalog.apps[i].full_name.clone();
                            self.paint_icon_at(ui, &full, &title, ir);
                        } else {
                            self.paint_letter_icon(ui, &title, ir, &p.repo);
                        }
                        let tx = ir.right() + 12.0;
                        let btn_w = 92.0;
                        let tw = (rect.right() - btn_w - 18.0 - tx).max(50.0);
                        let pnt = ui.painter();
                        let ttl = if p.repo.contains('/') && idx.is_none() { format!("{}  ·  {}", title, p.repo) } else { title.clone() };
                        pnt.text(egui::pos2(tx, rect.center().y - 11.0), Align2::LEFT_CENTER, fit_text(&ttl, 14.5, tw, true), FontId::new(14.5, theme::bold_family()), pal.text);
                        pnt.text(egui::pos2(tx, rect.center().y + 10.0), Align2::LEFT_CENTER, fit_text(&p.summary, 12.8, tw, false), FontId::new(12.8, egui::FontFamily::Proportional), pal.muted);
                        // 分类小胶囊
                        let cat_txt = &p.category;
                        let cr = Rect::from_min_size(egui::pos2(rect.right() - btn_w - 18.0 - 62.0, rect.center().y - 11.0), Vec2::new(58.0, 22.0));
                        ui.painter().rect_filled(cr, Rounding::same(11.0), pal.card2);
                        ui.painter().text(cr.center(), Align2::CENTER_CENTER, fit_text(cat_txt, 11.5, 50.0, false), FontId::new(11.5, egui::FontFamily::Proportional), pal.text2);
                        let br = Rect::from_center_size(egui::pos2(rect.right() - 16.0 - btn_w / 2.0, rect.center().y), Vec2::new(btn_w, 30.0));
                        let bcol = if idx.is_some() { pal.accent } else { pal.text2 };
                        let bbg = if idx.is_some() { pal.accent_soft } else { pal.card2 };
                        ui.painter().rect_filled(br, Rounding::same(9.0), bbg);
                        ui.painter().text(br.center(), Align2::CENTER_CENTER, if idx.is_some() { "查看详情" } else { "GitHub ↗" }, FontId::new(13.0, theme::bold_family()), bcol);
                        if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                            if let Some(i) = idx {
                                let full = self.catalog.apps[i].full_name.clone();
                                self.open_detail(ui.ctx(), &full);
                            } else {
                                net::open_external(&format!("https://github.com/{}", p.repo));
                            }
                        }
                    }
                    ui.add_space(20.0);
                });
                });
            });
        });
    }

    // ======================= 我的收藏 =======================

    pub fn page_favorites(&mut self, ui: &mut Ui) {
        let pal = self.pal;
        Frame::none().inner_margin(Margin::symmetric(26.0, 6.0)).show(ui, |ui| {
            ScrollArea::vertical().id_salt("fav-scroll").auto_shrink([false, false]).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(theme::txt("我的收藏", 26.0, pal.text, true));
                    ui.label(theme::txt(format!("{} 个应用", self.store.favorites.len()), 14.0, pal.muted, false));
                });
                ui.add_space(8.0);
                let ids: Vec<usize> = self.store.favorites.iter().filter_map(|f| self.index.get(&f.to_lowercase()).copied()).collect();
                if ids.is_empty() {
                    let frame = card_frame(&pal).inner_margin(Margin::symmetric(22.0, 26.0));
                    frame.show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.vertical_centered(|ui| {
                            ui.add_space(12.0);
                            ui.label(theme::txt("还没有收藏任何应用", 17.0, pal.text, true));
                            ui.add_space(4.0);
                            ui.label(theme::txt("在应用详情页点右上角的心形按钮，就会出现在这里。", 13.5, pal.text2, false));
                            ui.add_space(10.0);
                            if accent_button(ui, "去发现", Vec2::new(110.0, 36.0), &pal).clicked() {
                                self.page = Page::Explore;
                                self.query.clear();
                            }
                            ui.add_space(8.0);
                        });
                    });
                } else {
                    self.grid_cards(ui, &ids, 3);
                }
                ui.add_space(24.0);
            });
        });
    }

    // ======================= 下载中心 =======================

    pub fn page_downloads(&mut self, ui: &mut Ui) {
        let pal = self.pal;
        Frame::none().inner_margin(Margin::symmetric(26.0, 6.0)).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(theme::txt("下载中心", 26.0, pal.text, true));
                let active = self.store.history.iter().filter(|t| t.status == "downloading" || t.status == "queued").count();
                if active > 0 {
                    pill(ui, &format!("{active} 个进行中"), pal.accent, pal.accent_soft, 12.5);
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let dir = self.store.settings.download_dir.clone();
                    if ghost_button(ui, "打开下载目录", Vec2::new(120.0, 32.0), &pal).clicked() {
                        let _ = std::fs::create_dir_all(&dir);
                        net::open_path(&dir);
                    }
                });
            });
            ui.add_space(6.0);
            ScrollArea::vertical().id_salt("dl-scroll").auto_shrink([false, false]).show(ui, |ui| {
                let list: Vec<Transfer> = self.store.history.clone();
                if list.is_empty() {
                    let frame = card_frame(&pal).inner_margin(Margin::symmetric(22.0, 26.0));
                    frame.show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.vertical_centered(|ui| {
                            ui.add_space(12.0);
                            ui.label(theme::txt("没有下载任务", 17.0, pal.text, true));
                            ui.add_space(4.0);
                            ui.label(theme::txt("在应用详情页选择平台后点击「下载文件」，任务会显示在这里。", 13.5, pal.text2, false));
                            ui.add_space(10.0);
                            if accent_button(ui, "去发现应用", Vec2::new(124.0, 36.0), &pal).clicked() {
                                self.page = Page::Explore;
                                self.query.clear();
                            }
                            ui.add_space(8.0);
                        });
                    });
                }
                for t in &list {
                    self.transfer_row(ui, t);
                    ui.add_space(8.0);
                }
                ui.add_space(24.0);
            });
        });
    }

    fn transfer_row(&mut self, ui: &mut Ui, t: &Transfer) {
        let pal = self.pal;
        let w = ui.available_width();
        let h = 84.0;
        let (rect, _) = ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());
        ui.painter().rect_filled(rect, Rounding::same(14.0), pal.card);
        ui.painter().rect_stroke(rect, Rounding::same(14.0), Stroke::new(1.0, pal.border));
        let idx = self.index.get(&t.repo.to_lowercase()).copied();
        let ir = Rect::from_min_size(egui::pos2(rect.left() + 16.0, rect.top() + 14.0), Vec2::splat(40.0));
        if let Some(i) = idx {
            let title = self.catalog.apps[i].title.clone();
            let full = self.catalog.apps[i].full_name.clone();
            self.paint_icon_at(ui, &full, &title, ir);
        } else {
            self.paint_letter_icon(ui, &t.title, ir, &t.repo);
        }
        let tx = ir.right() + 12.0;
        let ctrl_w = 150.0;
        let tw = (rect.right() - ctrl_w - 16.0 - tx).max(80.0);
        // 速度采样
        let mut speed_txt = String::new();
        if t.status == "downloading" {
            let now = Instant::now();
            let entry = self.speed_sample.entry(t.id).or_insert((t.done, now));
            let dt = entry.1.elapsed().as_secs_f64();
            if dt > 0.55 {
                let bps = if t.done >= entry.0 { (t.done - entry.0) as f64 / dt } else { 0.0 };
                if bps > 512.0 {
                    speed_txt = format!("{}/s", data::bytes(bps as u64));
                }
                *entry = (t.done, now);
            } else if t.done <= entry.0 {
                // 沿用上次采样显示的近似值
            }
            if speed_txt.is_empty() {
                if let Ok(g) = std::fs::metadata(format!("{}.part", t.path)) {
                    let _ = g;
                }
            }
        } else {
            self.speed_sample.remove(&t.id);
        }
        {
            let p = ui.painter();
            p.text(egui::pos2(tx, rect.top() + 22.0), Align2::LEFT_CENTER, fit_text(&format!("{}  ·  {}", t.title, t.name), 14.0, tw, true), FontId::new(14.0, theme::bold_family()), pal.text);
            let (status_txt, col) = match t.status.as_str() {
                "downloading" => (format!("下载中 {}{}", if speed_txt.is_empty() { String::new() } else { format!("· {speed_txt} ") }, if t.size > 0 { format!("{} / {}", data::bytes(t.done), data::bytes(t.size)) } else { data::bytes(t.done) }), pal.accent),
                "queued" => ("排队中…".to_string(), pal.muted),
                "paused" => (format!("已暂停 · {} / {}", data::bytes(t.done), data::bytes(t.size)), pal.warn),
                "complete" => (format!("已完成 · {}", data::bytes(t.done)), pal.green),
                "failed" => (format!("下载失败 · {}", if t.message.is_empty() { "未知错误" } else { t.message.as_str() }), pal.red),
                "cancelled" => ("已取消".to_string(), pal.muted),
                other => (other.to_string(), pal.muted),
            };
            p.text(egui::pos2(tx, rect.top() + 42.0), Align2::LEFT_CENTER, fit_text(&status_txt, 12.3, tw, false), FontId::new(12.3, egui::FontFamily::Proportional), col);
            // 进度条
            let bar = Rect::from_min_size(egui::pos2(tx, rect.top() + 58.0), Vec2::new(tw, 6.0));
            p.rect_filled(bar, Rounding::same(3.0), pal.card2);
            let frac = if t.status == "complete" { 1.0 } else if t.size > 0 { (t.done as f32 / t.size as f32).clamp(0.0, 1.0) } else { 0.0 };
            if frac > 0.0 {
                let fill = match t.status.as_str() {
                    "complete" => pal.green,
                    "paused" => pal.warn,
                    "failed" => pal.red,
                    _ => pal.accent,
                };
                let fr = Rect::from_min_size(bar.min, Vec2::new((tw * frac).max(4.0), 6.0));
                p.rect_filled(fr, Rounding::same(3.0), fill);
            }
            if t.status == "complete" {
                p.text(egui::pos2(tx, rect.top() + 72.0), Align2::LEFT_CENTER, fit_text(&t.path, 11.0, w - (tx - rect.left()) - 20.0, false), FontId::new(11.0, egui::FontFamily::Proportional), pal.muted);
            }
        }
        // 右侧控制按钮（在行矩形内手动排布）
        let cy = rect.center().y;
        let right = rect.right() - 14.0;
        let bh = 30.0;
        match t.status.as_str() {
            "downloading" | "queued" => {
                let cancel_r = Rect::from_center_size(egui::pos2(right - 16.0, cy), Vec2::new(32.0, bh));
                let pause_r = Rect::from_center_size(egui::pos2(right - 54.0, cy), Vec2::new(32.0, bh));
                if icon_button_at(ui, cancel_r, "trash", blend(pal.text2, pal.red, 0.5), blend(pal.card2, pal.red, 0.12)) {
                    self.dl.cancel(t.id);
                }
                if icon_button_at(ui, pause_r, "pause", pal.accent, pal.accent_soft) {
                    self.dl.pause(t.id);
                }
            }
            "paused" | "failed" | "cancelled" => {
                if button_at(ui, Rect::from_center_size(egui::pos2(right - 24.0, cy), Vec2::new(48.0, bh)), if t.status == "failed" { "重试" } else { "继续" }, 13.5, true, pal.accent, pal.accent_soft, None) {
                    self.resume_transfer(ui.ctx(), t.id);
                }
                let rem_r = Rect::from_center_size(egui::pos2(right - 74.0, cy), Vec2::new(32.0, bh));
                if icon_button_at(ui, rem_r, "trash", blend(pal.text2, pal.red, 0.5), blend(pal.card2, pal.red, 0.12)) {
                    self.remove_transfer(t.id);
                }
            }
            "complete" => {
                if button_at(ui, Rect::from_center_size(egui::pos2(right - 40.0, cy), Vec2::new(80.0, bh)), "打开文件", 13.5, true, pal.accent, pal.accent_soft, None) {
                    net::open_path(&t.path);
                }
                if button_at(ui, Rect::from_center_size(egui::pos2(right - 112.0, cy), Vec2::new(60.0, bh)), "文件夹", 13.0, false, pal.text2, pal.card2, Some(pal.border)) {
                    if let Some(dir) = std::path::Path::new(&t.path).parent() {
                        net::open_path(&dir.to_string_lossy());
                    }
                }
                let rem_r = Rect::from_center_size(egui::pos2(right - 158.0, cy), Vec2::new(32.0, bh));
                if icon_button_at(ui, rem_r, "trash", pal.muted, pal.card2) {
                    self.remove_transfer(t.id);
                }
            }
            _ => {}
        }
    }

    // ======================= 软件库 =======================

    pub fn page_library(&mut self, ui: &mut Ui) {
        let pal = self.pal;
        Frame::none().inner_margin(Margin::symmetric(26.0, 6.0)).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(theme::txt("软件库", 26.0, pal.text, true));
                ui.label(theme::txt("已下载的软件与本机 dpkg 已安装软件", 13.5, pal.muted, false));
            });
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                for (i, label) in ["下载记录", "系统已安装（dpkg）"].iter().enumerate() {
                    let active = self.lib_tab == i as u8;
                    let fg = if active { pal.accent } else { pal.text2 };
                    let fill = if active { pal.accent_soft } else { pal.card };
                    if round_button(ui, label, FontId::new(14.0, if active { theme::bold_family() } else { egui::FontFamily::Proportional }), fg, fill, Some(if active { pal.accent } else { pal.border }), Vec2::new(if i == 0 { 96.0 } else { 156.0 }, 32.0), 16.0).clicked() {
                        self.lib_tab = i as u8;
                        if i == 1 && !self.installed_loading && self.installed.is_empty() {
                            self.load_installed(ui.ctx());
                        }
                    }
                }
            });
            ui.add_space(8.0);
            if self.lib_tab == 0 {
                ScrollArea::vertical().id_salt("lib-dl").auto_shrink([false, false]).show(ui, |ui| {
                    let done: Vec<Transfer> = self.store.history.iter().filter(|t| t.status == "complete").cloned().collect();
                    if done.is_empty() {
                        ui.add_space(16.0);
                        ui.label(theme::txt("还没有下载完成的软件。在详情页下载后会记录在这里，可打开文件或所在文件夹。", 14.5, pal.text2, false));
                    }
                    for t in &done {
                        let exists = std::path::Path::new(&t.path).exists();
                        let frame = card_frame(&pal).inner_margin(Margin::symmetric(16.0, 12.0));
                        frame.show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                let iw = ui.available_width() - 190.0;
                                ui.vertical(|ui| {
                                    ui.set_width(iw.max(120.0));
                                    ui.label(theme::txt(format!("{} · {}", t.title, t.repo), 14.5, pal.text, true));
                                    ui.label(theme::txt(format!("{}  ·  {}  ·  {}", t.name, data::bytes(t.done), data::date_cn(&chrono::DateTime::from_timestamp(t.created, 0).map(|d| d.to_rfc3339()).unwrap_or_default())), 12.0, pal.muted, false));
                                    ui.label(theme::txt(&t.path, 11.5, if exists { pal.muted } else { pal.red }, false));
                                });
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if ghost_button(ui, "所在文件夹", Vec2::new(104.0, 30.0), &pal).clicked() {
                                        if let Some(dir) = std::path::Path::new(&t.path).parent() {
                                            net::open_path(&dir.to_string_lossy());
                                        }
                                    }
                                    if soft_button(ui, "打开文件", Vec2::new(84.0, 30.0), &pal).clicked() {
                                        net::open_path(&t.path);
                                    }
                                    if !exists {
                                        pill(ui, "文件已不存在", pal.red, blend(pal.card, pal.red, 0.15), 12.0);
                                    }
                                });
                            });
                        });
                        ui.add_space(8.0);
                    }
                    ui.add_space(20.0);
                });
            } else {
                ui.horizontal(|ui| {
                    let mut filter = std::mem::take(&mut self.lib_filter);
                    let fr = Frame::none().fill(pal.card).stroke(Stroke::new(1.0, pal.border)).rounding(Rounding::same(10.0)).inner_margin(Margin::symmetric(12.0, 6.0));
                    fr.show(ui, |ui| {
                        ui.set_width(280.0);
                        ui.add(egui::TextEdit::singleline(&mut filter).frame(false).hint_text(theme::txt("筛选已安装软件包…", 13.5, pal.muted, false)).desired_width(280.0).vertical_align(Align::Center));
                    });
                    self.lib_filter = filter;
                    ui.label(theme::txt(format!("{} 个软件包", self.installed.len()), 13.0, pal.muted, false));
                    if ghost_button(ui, "刷新", Vec2::new(64.0, 30.0), &pal).clicked() {
                        self.load_installed(ui.ctx());
                    }
                    if self.installed_loading {
                        ui.label(theme::txt("正在读取 dpkg 列表…", 13.0, pal.muted, false));
                    }
                });
                ui.add_space(6.0);
                let f = self.lib_filter.trim().to_lowercase();
                ScrollArea::vertical().id_salt("lib-sys").auto_shrink([false, false]).show(ui, |ui| {
                    let mut shown = 0;
                    for pkg in &self.installed {
                        if !f.is_empty() && !format!("{} {} {}", pkg.name, pkg.version, pkg.summary).to_lowercase().contains(&f) {
                            continue;
                        }
                        shown += 1;
                        if shown > 400 {
                            break;
                        }
                        let w = ui.available_width();
                        let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 44.0), Sense::hover());
                        if (shown as usize) % 2 == 1 {
                            ui.painter().rect_filled(rect, Rounding::same(8.0), pal.card);
                        }
                        ui.painter().text(egui::pos2(rect.left() + 12.0, rect.center().y), Align2::LEFT_CENTER, fit_text(&pkg.name, 13.5, 240.0, true), FontId::new(13.5, theme::bold_family()), pal.text);
                        ui.painter().text(egui::pos2(rect.left() + 262.0, rect.center().y), Align2::LEFT_CENTER, fit_text(&pkg.version, 12.5, 140.0, false), FontId::new(12.5, egui::FontFamily::Proportional), pal.accent);
                        ui.painter().text(egui::pos2(rect.left() + 410.0, rect.center().y), Align2::LEFT_CENTER, fit_text(&pkg.summary, 12.5, w - 420.0, false), FontId::new(12.5, egui::FontFamily::Proportional), pal.muted);
                    }
                    if shown > 400 {
                        ui.label(theme::txt("仅显示前 400 个，输入关键词可缩小范围", 12.5, pal.muted, false));
                    }
                    ui.add_space(20.0);
                });
            }
        });
    }

    pub fn load_installed(&mut self, ctx: &egui::Context) {
        self.installed_loading = true;
        let tx = self.tx.clone();
        let ctx2 = ctx.clone();
        std::thread::spawn(move || {
            let out = std::process::Command::new("dpkg-query").arg("-W").arg("-f=${Package}\\t${Version}\\t${binary:Summary}\\n").output();
            let mut list = Vec::new();
            if let Ok(o) = out {
                let text = String::from_utf8_lossy(&o.stdout);
                for line in text.lines() {
                    let mut it = line.splitn(3, '\t');
                    let name = it.next().unwrap_or("").trim();
                    if name.is_empty() {
                        continue;
                    }
                    let version = it.next().unwrap_or("").trim();
                    let summary = it.next().unwrap_or("").trim();
                    list.push(InstalledPkg { name: name.to_string(), version: version.to_string(), summary: summary.to_string() });
                }
            }
            list.sort_by(|a, b| a.name.cmp(&b.name));
            let _ = tx.send(crate::app::Ev::Installed(list));
            ctx2.request_repaint();
        });
    }

    // ======================= 设置 =======================

    pub fn page_settings(&mut self, ui: &mut Ui) {
        let pal = self.pal;
        Frame::none().inner_margin(Margin::symmetric(26.0, 6.0)).show(ui, |ui| {
            ScrollArea::vertical().id_salt("settings-scroll").auto_shrink([false, false]).show(ui, |ui| {
                ui.label(theme::txt("设置", 26.0, pal.text, true));
                ui.add_space(6.0);
                let mut changed = false;

                // 外观
                card_frame(&pal).inner_margin(Margin::symmetric(18.0, 14.0)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(theme::txt("外观", 16.5, pal.text, true));
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.label(theme::txt("主题", 14.0, pal.text2, false));
                        ui.add_space(16.0);
                        for (val, label) in [("system", "跟随系统"), ("light", "浅色"), ("dark", "深色")] {
                            let active = self.store.settings.theme == val;
                            let fg = if active { pal.accent } else { pal.text2 };
                            let fill = if active { pal.accent_soft } else { pal.card };
                            if round_button(ui, label, FontId::new(14.0, if active { theme::bold_family() } else { egui::FontFamily::Proportional }), fg, fill, Some(if active { pal.accent } else { pal.border }), Vec2::new(96.0, 32.0), 16.0).clicked() {
                                self.store.settings.theme = val.to_string();
                                changed = true;
                            }
                        }
                    });
                });
                ui.add_space(10.0);

                // 下载
                card_frame(&pal).inner_margin(Margin::symmetric(18.0, 14.0)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(theme::txt("下载", 16.5, pal.text, true));
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.label(theme::txt("下载目录", 14.0, pal.text2, false));
                        ui.add_space(10.0);
                        if text_field(ui, &mut self.store.settings.download_dir, "~/Downloads/Jithub", 380.0, &pal) {
                            changed = true;
                        }
                        if ghost_button(ui, "打开目录", Vec2::new(84.0, 32.0), &pal).clicked() {
                            let d = self.store.settings.download_dir.clone();
                            let _ = std::fs::create_dir_all(&d);
                            net::open_path(&d);
                        }
                    });
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.label(theme::txt("镜像加速", 14.0, pal.text2, false));
                        ui.add_space(10.0);
                        if toggle(ui, &mut self.store.settings.use_mirror, &pal).clicked() {
                            changed = true;
                        }
                        ui.add_space(8.0);
                        ui.label(theme::txt("镜像前缀", 14.0, pal.text2, false));
                        if text_field(ui, &mut self.store.settings.mirror_prefix, "https://gh-proxy.com/", 260.0, &pal) {
                            changed = true;
                        }
                    });
                    ui.label(theme::txt("启用后，GitHub 下载地址会先走镜像前缀（默认 https://gh-proxy.com/），镜像失败时自动回退 GitHub 直连。", 12.3, pal.muted, false));
                });
                ui.add_space(10.0);

                // GitHub
                card_frame(&pal).inner_margin(Margin::symmetric(18.0, 14.0)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(theme::txt("GitHub", 16.5, pal.text, true));
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.label(theme::txt("访问令牌 Token", 14.0, pal.text2, false));
                        ui.add_space(10.0);
                        if text_field(ui, &mut self.store.settings.gh_token, "可选：ghp_… 或 github_pat_…", 420.0, &pal) {
                            changed = true;
                        }
                    });
                    ui.label(theme::txt("可选。填写后用于读取 README、发行说明时提高 GitHub API 限额；只保存在本机配置文件 store.json，不会上传。", 12.3, pal.muted, false));
                });
                ui.add_space(10.0);

                // AI 助手
                card_frame(&pal).inner_margin(Margin::symmetric(18.0, 14.0)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(theme::txt("AI 助手", 16.5, pal.text, true));
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.label(theme::txt("API 地址", 14.0, pal.text2, false));
                        ui.add_space(10.0);
                        if text_field(ui, &mut self.store.settings.ai_base, "https://api.openai.com/v1", 420.0, &pal) {
                            changed = true;
                        }
                    });
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.label(theme::txt("API Key", 14.0, pal.text2, false));
                        ui.add_space(10.0);
                        if text_field(ui, &mut self.store.settings.ai_key, "留空则使用内置本地助手", 420.0, &pal) {
                            changed = true;
                        }
                    });
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.label(theme::txt("模型", 14.0, pal.text2, false));
                        ui.add_space(10.0);
                        if text_field(ui, &mut self.store.settings.ai_model, "gpt-4o-mini / deepseek-chat / …", 420.0, &pal) {
                            changed = true;
                        }
                    });
                    ui.label(theme::txt("支持任意 OpenAI 兼容的 /chat/completions 接口：OpenAI、DeepSeek、硅基流动、Ollama（http://127.0.0.1:11434/v1）等。Key 只保存在本机。", 12.3, pal.muted, false));
                });
                ui.add_space(10.0);

                // 关于
                card_frame(&pal).inner_margin(Margin::symmetric(18.0, 14.0)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(theme::txt("数据与关于", 16.5, pal.text, true));
                    ui.add_space(4.0);
                    ui.label(theme::txt(format!("应用目录：{} 款应用 · 生成于 {}", self.catalog.apps.len(), data::date_cn(&self.catalog.generated_at.clone())), 13.0, pal.text2, false));
                    ui.label(theme::txt(format!("配置文件：{}", self.paths.store_file().display()), 12.3, pal.muted, false));
                    ui.label(theme::txt(format!("缓存目录：{}", self.paths.cache_dir.display()), 12.3, pal.muted, false));
                    ui.label(theme::txt("Jithub 0.5.0 原生桌面版 · Rust + egui（OpenGL 自绘界面，不内嵌网页）· 按上游 Jensen-AI-dot/Jithub 的数据与界面语义重做", 12.3, pal.muted, false));
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        if ghost_button(ui, "上游项目 ↗", Vec2::new(100.0, 30.0), &pal).clicked() {
                            net::open_external("https://github.com/Jensen-AI-dot/Jithub");
                        }
                        if ghost_button(ui, "HelloGitHub ↗", Vec2::new(110.0, 30.0), &pal).clicked() {
                            net::open_external("https://github.com/521xueweihan/HelloGitHub");
                        }
                        if ghost_button(ui, "重置目录缓存", Vec2::new(116.0, 30.0), &pal).clicked() {
                            let _ = std::fs::remove_file(self.paths.catalog_file());
                            self.catalog = data::Catalog::load_bundled();
                            self.rebuild_index();
                            self.icon_tex.clear();
                            self.toast("已恢复为内置目录");
                        }
                    });
                });
                ui.add_space(24.0);
                if changed {
                    self.persist();
                }
            });
        });
    }
}

fn text_field(ui: &mut Ui, value: &mut String, hint: &str, width: f32, pal: &crate::theme::Palette) -> bool {
    let fr = Frame::none().fill(pal.card2).stroke(Stroke::new(1.0, pal.border)).rounding(Rounding::same(9.0)).inner_margin(Margin::symmetric(11.0, 6.0));
    let before = value.clone();
    fr.show(ui, |ui| {
        ui.set_width(width - 22.0);
        ui.add(egui::TextEdit::singleline(value).frame(false).hint_text(theme::txt(hint, 13.5, pal.muted, false)).desired_width(width - 22.0).text_color(pal.text).vertical_align(Align::Center));
    });
    before != *value
}

fn toggle(ui: &mut Ui, value: &mut bool, pal: &crate::theme::Palette) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(44.0, 24.0), Sense::click());
    let on = *value;
    ui.painter().rect_filled(rect, Rounding::same(12.0), if on { pal.accent } else { pal.card2 });
    if !on {
        ui.painter().rect_stroke(rect, Rounding::same(12.0), Stroke::new(1.0, pal.border));
    }
    let knob_x = if on { rect.right() - 12.0 } else { rect.left() + 12.0 };
    ui.painter().circle_filled(egui::pos2(knob_x, rect.center().y), 8.0, Color32::WHITE);
    if resp.clone().on_hover_cursor(CursorIcon::PointingHand).clicked() {
        *value = !on;
    }
    resp
}

/// 本地助手：关键词/意图 → 目录检索，返回回复文本与推荐应用仓库名
pub fn local_assistant(catalog: &data::Catalog, query: &str) -> (String, Vec<String>) {
    let q = query.trim();
    // 常见意图 → 更贴近目录描述的检索词
    let expansions: [(&[&str], &[&str]); 21] = [
        (&["录屏", "录视频", "屏幕录制", "录制屏幕", "录教程"], &["screen recorder recording", "录屏"]),
        (&["截图", "截屏", "抓图"], &["screenshot capture", "截图"]),
        (&["笔记", "记笔记", "知识库", "记事", "备忘录"], &["notes markdown note", "笔记"]),
        (&["下载", "下载器", "下载工具", "多线程", "磁力", "种子"], &["download manager", "下载"]),
        (&["远程", "远控", "远程桌面", "远程协助", "帮人"], &["remote desktop", "远程"]),
        (&["播放器", "看视频", "影片", "电影", "追剧"], &["video player", "播放器"]),
        (&["音乐", "听歌", "歌曲", "歌"], &["music player", "音乐"]),
        (&["漫画", "看漫"], &["manga comic", "漫画"]),
        (&["电子书", "看书", "阅读", "epub", "小说", "rss"], &["ebook reader rss", "阅读"]),
        (&["密码", "密码管理器", "两步验证", "2fa"], &["password manager", "密码"]),
        (&["压缩", "解压", "7z", "压缩包"], &["archive compression", "压缩"]),
        (&["终端", "命令行", "shell", "terminal"], &["terminal shell", "终端"]),
        (&["编辑器", "文本编辑", "代码编辑", "ide", "写代码"], &["editor code", "编辑器"]),
        (&["ai", "聊天", "大模型", "llm", "本地模型", "ollama", "gpt"], &["llm local ai chat", "人工智能"]),
        (&["ai编程", "vibe", "编程助手"], &["coding agent ai", "人工智能"]),
        (&["代理", "vpn", "翻墙", "科学上网", "梯子", "加速器"], &["proxy vpn", "网络"]),
        (&["文件传输", "互传", "传文件", "局域网传输", "隔空"], &["file transfer sharing", "传输"]),
        (&["投屏", "手机投屏", "安卓控制"], &["scrcpy mirroring", "投屏"]),
        (&["同步", "网盘", "备份"], &["sync backup", "同步"]),
        (&["网速", "流量", "监控", "系统监视", "测温", "硬件"], &["monitor system", "监控"]),
        (&["壁纸", "动态壁纸", "桌面"], &["wallpaper", "壁纸"]),
    ];
    let lower = q.to_lowercase();
    let mut terms: Vec<String> = Vec::new();
    for (keys, adds) in expansions {
        if keys.iter().any(|k| lower.contains(k)) {
            for a in adds {
                for t in a.split_whitespace() {
                    if !terms.iter().any(|x| x == t) {
                        terms.push(t.to_string());
                    }
                }
            }
        }
    }
    // 直接词 + 去掉常见虚词
    let stop = ["找一款", "找找", "帮我", "推荐", "有没有", "什么", "哪个", "软件", "工具", "应用", "的", "一款", "好用", "想", "要", "用"];
    let mut cleaned = lower.clone();
    for s in stop {
        cleaned = cleaned.replace(s, " ");
    }
    let mut direct: Vec<String> = cleaned.split(|c: char| c.is_whitespace() || "，。,.!?！？、".contains(c)).filter(|s| !s.is_empty()).map(|s| s.to_string()).collect();
    if direct.len() > 4 {
        direct.truncate(4);
    }
    terms.extend(direct.iter().cloned());

    let mut hits: Vec<(i64, &App)> = Vec::new();
    for app in &catalog.apps {
        let mut best = 0i64;
        // 组合检索：对每个 term 单独评分并累加命中的
        for t in &terms {
            if let Some(s) = data::score(app, &vec![t.clone()]) {
                best += s;
            }
        }
        // 原始整句检索
        let full_terms = data::tokenize(&lower);
        if !full_terms.is_empty() {
            if let Some(s) = data::score(app, &full_terms) {
                best += s * 2;
            }
        }
        if best > 0 {
            hits.push((best, app));
        }
    }
    hits.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.stars.cmp(&a.1.stars)));
    hits.truncate(4);
    let repos: Vec<String> = hits.iter().map(|(_, a)| a.full_name.clone()).collect();
    if repos.is_empty() {
        return ("暂时没找到很贴合的应用。可以换个说法（例如「录屏」「下载」「笔记」「远程协助」），或者在顶部搜索框直接搜关键词。".to_string(), repos);
    }
    let names: Vec<String> = hits.iter().map(|(_, a)| format!("{}（{}）", a.title, a.summary)).collect();
    let reply = format!("为你找到 {} 款相关应用：\n{}\n\n点击下面的条目查看详情并下载。", repos.len(), names.iter().enumerate().map(|(i, n)| format!("{}. {}", i + 1, n)).collect::<Vec<_>>().join("\n"));
    (reply, repos)
}

impl JithubApp {
    pub fn fake_installed_marker(&self) -> bool {
        self.installed_loading && self.installed.is_empty()
    }
    pub fn installed_placeholder(&self) -> Option<&InstalledPkg> {
        self.installed.first()
    }
}