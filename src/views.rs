use crate::app::*;
use crate::model::*;
use crate::series;
use crate::theme::{rgb, ResolvedTheme};
use crate::ui::{self, refresh_all, with_app};
use gtk::prelude::*;
use gtk::{Align, Orientation};

pub fn lbl(text: &str, classes: &[&str]) -> gtk::Label {
    let l = gtk::Label::new(Some(text));
    l.set_xalign(0.0);
    for c in classes { l.style_context().add_class(c); }
    l
}
pub fn wrap_lbl(text: &str, classes: &[&str], max_chars: i32) -> gtk::Label {
    let l = lbl(text, classes);
    l.set_line_wrap(true);
    l.set_line_wrap_mode(gtk::pango::WrapMode::WordChar);
    l.set_max_width_chars(max_chars);
    l.set_xalign(0.0);
    l
}
pub fn btn(text: &str, classes: &[&str]) -> gtk::Button {
    let b = gtk::Button::with_label(text);
    for c in classes { b.style_context().add_class(c); }
    b
}
pub fn clear_children<C: IsA<gtk::Container>>(container: &C) {
    for child in container.children() { container.remove(&child); }
}
fn spacer(expand: bool) -> gtk::Box { let b = gtk::Box::new(Orientation::Horizontal, 0); if expand { b.set_hexpand(true); } b }
pub fn asset_image(rel: &str, size: i32) -> gtk::Image {
    let path = crate::store::asset_path(rel);
    match gdk_pixbuf::Pixbuf::from_file_at_scale(&path, size, size, true) { Ok(pb) => gtk::Image::from_pixbuf(Some(&pb)), Err(_) => gtk::Image::from_icon_name(Some("folder-download-symbolic"), gtk::IconSize::LargeToolbar) }
}
fn attach_row(grid: &gtk::Grid, row: i32, label: &str, widget: &impl IsA<gtk::Widget>) {
    let l = lbl(label, &["form-label"]);
    l.set_halign(Align::Start); l.set_valign(Align::Center);
    grid.attach(&l, 0, row, 1, 1);
    widget.set_hexpand(true);
    grid.attach(widget, 1, row, 1, 1);
}
fn domain_of(url: &str) -> String {
    if let Some((_, rest)) = url.split_once("://") { rest.split(['/', '?', '#']).next().unwrap_or(rest).to_string() } else if url.starts_with("magnet:") { "BitTorrent 磁力".into() } else if url.starts_with("ed2k://") { "eD2K".into() } else { url.chars().take(40).collect() }
}
fn status_class(s: TaskState) -> &'static str { match s { TaskState::Downloading => "status-downloading", TaskState::Completed => "status-completed", TaskState::Paused => "status-paused", TaskState::Failed => "status-failed", TaskState::Queued => "status-queued" } }

pub fn draw_rounded(cr: &gtk::cairo::Context, x: f64, y: f64, w: f64, h: f64, radius: f64) {
    let r = radius.min(w / 2.0).min(h / 2.0).max(0.0);
    cr.new_sub_path();
    cr.arc(x + w - r, y + r, r, -std::f64::consts::FRAC_PI_2, 0.0);
    cr.arc(x + w - r, y + h - r, r, 0.0, std::f64::consts::FRAC_PI_2);
    cr.arc(x + r, y + h - r, r, std::f64::consts::FRAC_PI_2, std::f64::consts::PI);
    cr.arc(x + r, y + r, r, std::f64::consts::PI, 1.5 * std::f64::consts::PI);
    cr.close_path();
}
fn set_color(cr: &gtk::cairo::Context, c: u32, alpha: f64) { let (r, g, b) = rgb(c); cr.set_source_rgba(r as f64 / 255.0, g as f64 / 255.0, b as f64 / 255.0, alpha); }

pub fn row_progress_widget(t: &DownloadTask, theme: &ResolvedTheme, width: i32, height: i32) -> gtk::DrawingArea {
    let area = gtk::DrawingArea::new();
    area.set_size_request(width, height);
    let segs = t.segments.clone();
    let total = t.size_bytes;
    let progress = t.progress();
    let accent = theme.accent; let s2 = theme.palette.surface2;
    area.connect_draw(move |_, cr| {
        let w = width as f64; let h = height as f64;
        set_color(cr, s2, 1.0); draw_rounded(cr, 0.0, 0.0, w, h, h / 2.0); cr.fill();
        if !segs.is_empty() && total > 0 {
            for seg in &segs {
                let x = seg.start as f64 / total as f64 * w;
                let sw = ((seg.end - seg.start) as f64 / total as f64 * w).max(1.0);
                set_color(cr, accent, 0.22); draw_rounded(cr, x + 0.5, 0.0, (sw - 1.0).max(1.0), h, h / 2.0); cr.fill();
                let done = seg.pos.clamp(seg.start, seg.end).saturating_sub(seg.start) as f64 / total as f64 * w;
                if done > 0.0 { set_color(cr, accent, 1.0); draw_rounded(cr, x + 0.5, 0.0, done.max(1.5).min((sw - 1.0).max(1.5)), h, h / 2.0); cr.fill(); }
            }
        } else if progress > 0.0 {
            set_color(cr, accent, 1.0); draw_rounded(cr, 0.0, 0.0, (w * progress).max(h), h, h / 2.0); cr.fill();
        }
        glib::Propagation::Proceed
    });
    area
}

pub fn detail_segment_canvas(t: &DownloadTask, theme: &ResolvedTheme, width: i32) -> gtk::DrawingArea {
    let segs = t.segments.clone();
    let n = segs.len().max(1);
    let height = ((n as i32 * 9).clamp(40, 170)) as i32;
    let area = gtk::DrawingArea::new();
    area.set_size_request(width, height);
    let total = t.size_bytes.max(1);
    let fallback_pr = t.progress();
    let accent = theme.accent; let s2 = theme.palette.surface2; let success = theme.palette.success;
    area.connect_draw(move |_, cr| {
        let w = width as f64; let h = height as f64;
        if segs.is_empty() {
            set_color(cr, s2, 1.0); draw_rounded(cr, 0.0, h / 2.0 - 5.0, w, 10.0, 5.0); cr.fill();
            let pr = fallback_pr;
            if pr > 0.0 { set_color(cr, accent, 1.0); draw_rounded(cr, 0.0, h / 2.0 - 5.0, (w * pr).max(8.0), 10.0, 5.0); cr.fill(); }
            return glib::Propagation::Proceed;
        }
        let gap = 3.0; let bh = ((h - gap * (n as f64 - 1.0)) / n as f64).max(3.0);
        for (i, seg) in segs.iter().enumerate() {
            let y = i as f64 * (bh + gap);
            set_color(cr, s2, 1.0); draw_rounded(cr, 0.0, y, w, bh, bh / 2.0); cr.fill();
            let denom = total.max(seg.end) as f64;
            let x = seg.start as f64 / denom * w;
            let sw = ((seg.end - seg.start) as f64 / denom * w).max(3.0);
            set_color(cr, accent, 0.22); draw_rounded(cr, x, y, sw, bh, bh / 2.0); cr.fill();
            let done = seg.pos.clamp(seg.start, seg.end).saturating_sub(seg.start) as f64 / denom * w;
            if done > 0.0 {
                let color = if seg.pos >= seg.end { success } else { accent };
                set_color(cr, color, 1.0); draw_rounded(cr, x, y, done.max(3.0).min(sw), bh, bh / 2.0); cr.fill();
            }
        }
        glib::Propagation::Proceed
    });
    area
}

fn theme_preview_widget(id: BuiltinThemeId, accent: AccentScheme, width: i32, height: i32) -> gtk::DrawingArea {
    let pal = id.palette();
    let ac = if accent == AccentScheme::Blue && matches!(id, BuiltinThemeId::Nord | BuiltinThemeId::WarmLight) { pal.accent } else { accent.color() };
    let area = gtk::DrawingArea::new();
    area.set_size_request(width, height);
    area.connect_draw(move |_, cr| {
        let w = width as f64; let h = height as f64;
        set_color(cr, pal.background, 1.0); draw_rounded(cr, 0.0, 0.0, w, h, 8.0); cr.fill();
        set_color(cr, pal.surface1, 1.0); draw_rounded(cr, 8.0, 8.0, w - 16.0, h - 16.0, 6.0); cr.fill();
        set_color(cr, ac, 1.0); draw_rounded(cr, 14.0, 14.0, 26.0, 8.0, 4.0); cr.fill();
        set_color(cr, pal.text_primary, 0.85); draw_rounded(cr, 46.0, 15.0, w - 66.0, 5.0, 2.5); cr.fill();
        set_color(cr, pal.surface2, 1.0); draw_rounded(cr, 14.0, 28.0, w - 28.0, 7.0, 3.5); cr.fill();
        set_color(cr, ac, 0.9); draw_rounded(cr, 14.0, 28.0, (w - 28.0) * 0.62, 7.0, 3.5); cr.fill();
        set_color(cr, pal.text_secondary, 0.9); draw_rounded(cr, 14.0, 40.0, (w - 28.0) * 0.42, 4.0, 2.0); cr.fill();
        glib::Propagation::Proceed
    });
    area
}

pub fn build_nav(app: &App) -> gtk::Widget {
    let rail = gtk::Box::new(Orientation::Vertical, 4);
    rail.style_context().add_class("rail");
    rail.set_size_request(204, -1);
    let brand_row = gtk::Box::new(Orientation::Horizontal, 10);
    brand_row.set_margin_start(8); brand_row.set_margin_top(4); brand_row.set_margin_bottom(10);
    brand_row.pack_start(&asset_image("logo/fluxdown_logo.png", 30), false, false, 0);
    let bv = gtk::Box::new(Orientation::Vertical, 1);
    bv.pack_start(&lbl("工作区", &["section-title"]), false, false, 0);
    bv.pack_start(&lbl("LOCAL · 本地下载", &["tiny", "muted"]), false, false, 0);
    brand_row.pack_start(&bv, false, false, 0);
    rail.pack_start(&brand_row, false, false, 0);

    let add_nav = |rail: &gtk::Box, icon: &str, label: &str, page: Page, badge: Option<String>| {
        let b = gtk::Button::new();
        b.style_context().add_class("nav-btn");
        if app.page == page { b.style_context().add_class("active"); }
        let h = gtk::Box::new(Orientation::Horizontal, 10);
        h.set_margin_start(2); h.set_margin_end(2);
        let ic = lbl(icon, &["bold"]); ic.set_width_chars(2); ic.set_xalign(0.5);
        h.pack_start(&ic, false, false, 0);
        let l = lbl(label, &["bold"]);
        h.pack_start(&l, false, false, 0);
        h.pack_start(&spacer(true), true, true, 0);
        if let Some(bd) = badge { let bl = lbl(&bd, &["nav-badge"]); h.pack_end(&bl, false, false, 0); }
        b.add(&h);
        b.set_tooltip_text(Some(label));
        b.connect_clicked(move |_| { with_app(|a| { a.page = page; }); if page == Page::Pt { crate::ui::open_pt_window(); } refresh_all(); });
        rail.pack_start(&b, false, false, 0);
    };
    let active = app.active_count();
    add_nav(&rail, "⇩", "下载", Page::Downloads, if active > 0 { Some(active.to_string()) } else { None });
    let queued = app.state.tasks.iter().filter(|t| t.state == TaskState::Queued).count();
    add_nav(&rail, "☰", "队列", Page::Queues, if queued > 0 { Some(queued.to_string()) } else { None });
    if app.state.settings.show_rss_nav { add_nav(&rail, "◉", "RSS 订阅", Page::Rss, if !app.state.rss_feeds.is_empty() { Some(app.state.rss_feeds.len().to_string()) } else { None }); }
    if app.state.settings.show_webhooks_nav { add_nav(&rail, "⌁", "Webhooks", Page::Webhooks, if !app.state.webhooks.is_empty() { Some(app.state.webhooks.len().to_string()) } else { None }); }
    add_nav(&rail, "◎", "站点抓取", Page::Tools, None);
    add_nav(&rail, "◈", "PT 伴侣", Page::Pt, None);
    let sep = gtk::Separator::new(Orientation::Horizontal); sep.set_margin_top(8); sep.set_margin_bottom(8); rail.pack_start(&sep, false, false, 0);
    add_nav(&rail, "⚙", "设置", Page::Settings, None);
    rail.pack_start(&spacer(true), true, true, 0);

    let footer = gtk::Box::new(Orientation::Vertical, 4);
    footer.style_context().add_class("rail-footer");
    let h1 = gtk::Box::new(Orientation::Horizontal, 6);
    h1.pack_start(&lbl("全局速度", &["tiny", "muted"]), false, false, 0);
    h1.pack_end(&lbl(&fmt_speed(app.total_speed()), &["bold", "accent-text"]), false, false, 0);
    footer.pack_start(&h1, false, false, 0);
    let active_n = app.state.tasks.iter().filter(|t| matches!(t.state, TaskState::Downloading | TaskState::Queued)).count();
    let done_n = app.state.tasks.iter().filter(|t| t.state == TaskState::Completed).count();
    footer.pack_start(&lbl(&format!("活动 {} · 排队 {} · 完成 {}", active_n, queued, done_n), &["tiny", "muted"]), false, false, 0);
    let bar = gtk::DrawingArea::new(); bar.set_size_request(170, 6);
    let speed_ratio = if app.total_speed() > 0 { 0.65 } else { 0.0 };
    let accent = app.theme.accent; let s2 = app.theme.palette.surface2;
    bar.connect_draw(move |_, cr| {
        set_color(cr, s2, 1.0); draw_rounded(cr, 0.0, 0.0, 170.0, 6.0, 3.0); cr.fill();
        if speed_ratio > 0.0 { set_color(cr, accent, 1.0); draw_rounded(cr, 0.0, 0.0, 170.0 * speed_ratio, 6.0, 3.0); cr.fill(); }
        glib::Propagation::Proceed
    });
    footer.pack_start(&bar, false, false, 0);
    let sep2 = gtk::Separator::new(Orientation::Horizontal); sep2.set_margin_top(4); footer.pack_start(&sep2, false, false, 0);
    footer.pack_start(&lbl(&format!("FluxDown 原生版 {}", APP_VERSION), &["tiny", "bold"]), false, false, 0);
    footer.pack_start(&lbl("纯 Rust · GTK3 · 无 WebView", &["tiny", "muted"]), false, false, 0);
    rail.pack_start(&footer, false, false, 0);
    rail.upcast()
}

pub fn build_content(app: &App) -> gtk::Widget {
    match app.page {
        Page::Downloads => page_downloads(app),
        Page::Queues => page_queues(app),
        Page::Rss => page_rss(app),
        Page::Webhooks => page_webhooks(app),
        Page::Tools => page_tools(app),
        Page::Pt => page_pt(app),
        Page::Settings => page_settings(app),
    }
}

fn page_header(title: &str, subtitle: &str) -> gtk::Box {
    let v = gtk::Box::new(Orientation::Vertical, 2);
    v.pack_start(&lbl(title, &["page-title"]), false, false, 0);
    v.pack_start(&lbl(subtitle, &["page-sub"]), false, false, 0);
    v
}

// ═════════════════════════ 下载页 ═════════════════════════
fn page_downloads(app: &App) -> gtk::Widget {
    let root = gtk::Box::new(Orientation::Vertical, 12);
    root.set_margin_start(20); root.set_margin_end(20); root.set_margin_top(16); root.set_margin_bottom(20);

    let head = gtk::Box::new(Orientation::Horizontal, 10);
    let total = app.state.tasks.len();
    head.pack_start(&page_header("下载", &format!("共 {} 个任务 · {} 个活动 · 总速度 {}", total, app.active_count(), fmt_speed(app.total_speed()))), false, false, 0);
    head.pack_start(&spacer(true), true, true, 0);
    let refresh_btn = btn("↻ 刷新", &["ghost-btn", "small-btn"]);
    refresh_btn.connect_clicked(move |_| { with_app(|a| { a.persist_now(); }); refresh_all(); });
    head.pack_end(&refresh_btn, false, false, 0);

    let group_check = gtk::CheckButton::with_label("按剧集分组");
    group_check.set_active(app.group_series);
    let ga = app.group_series; let _ = ga;
    group_check.connect_toggled(move |cb| { let v = cb.is_active(); with_app(|a| { a.group_series = v; }); refresh_all(); });
    head.pack_end(&group_check, false, false, 0);

    let sort_combo = gtk::ComboBoxText::new();
    for k in SortKey::ALL { sort_combo.append(Some(k.label()), k.label()); }
    sort_combo.set_active_id(Some(app.sort.label()));
    sort_combo.set_size_request(118, -1);
    sort_combo.connect_changed(move |cb| { if let Some(id) = cb.active_id() { let key = SortKey::ALL.into_iter().find(|k| k.label() == id.as_str()); if let Some(k) = key { with_app(|a| { if a.sort != k { a.sort = k; } }); refresh_all(); } } });
    let sort_wrap = gtk::Box::new(Orientation::Horizontal, 6);
    sort_wrap.pack_start(&lbl("排序", &["tiny", "muted"]), false, false, 0);
    sort_wrap.pack_start(&sort_combo, false, false, 0);
    head.pack_end(&sort_wrap, false, false, 0);
    root.pack_start(&head, false, false, 0);

    // 状态筛选 chips
    let f_row = gtk::Box::new(Orientation::Horizontal, 8);
    for f in DownloadStatusFilter::ALL {
        let text = format!("{} {}", f.label(), app.count_filter(f));
        let b = btn(&text, &["filter-chip"]); if app.filter == f { b.style_context().add_class("active"); }
        b.connect_clicked(move |_| { with_app(|a| { a.filter = f; a.selected.clear(); }); refresh_all(); });
        f_row.pack_start(&b, false, false, 0);
    }
    f_row.pack_start(&spacer(true), true, true, 0);
    let cats = app.categories();
    if !cats.is_empty() {
        let combo = gtk::ComboBoxText::new();
        combo.append(Some(""), "全部分类");
        for c in &cats { combo.append(Some(c), c); }
        combo.set_active_id(Some(app.category_filter.as_str()));
        combo.set_size_request(130, -1);
        combo.connect_changed(move |cb| { let v = cb.active_id().unwrap_or_default().to_string(); with_app(|a| { if a.category_filter != v { a.category_filter = v; } }); refresh_all(); });
        f_row.pack_end(&combo, false, false, 0);
        f_row.pack_end(&lbl("分类", &["tiny", "muted"]), false, false, 0);
    }
    root.pack_start(&f_row, false, false, 0);

    let visible = app.visible_tasks();
    // 选择操作条
    if !app.selected.is_empty() {
        let sel_bar = gtk::Box::new(Orientation::Horizontal, 8);
        sel_bar.style_context().add_class("card"); sel_bar.style_context().add_class("card-pad");
        sel_bar.pack_start(&lbl(&format!("已选 {} 项", app.selected.len()), &["bold", "accent-text"]), false, false, 0);
        let export_btn = btn("导出 TXT", &["small-btn", "ghost-btn"]);
        export_btn.connect_clicked(|_| ui::export_tasks_dialog());
        sel_bar.pack_start(&export_btn, false, false, 0);
        let copy_btn = btn("复制 TSV", &["small-btn", "ghost-btn"]);
        copy_btn.connect_clicked(|_| { let text = with_app_ret(|a| a.export_text(true)); App::copy_text_to_clipboard(&text); with_app(|a| a.toast("已复制选中任务信息到剪贴板", 1)); refresh_all(); });
        sel_bar.pack_start(&copy_btn, false, false, 0);
        let pause_btn = btn("暂停所选", &["small-btn", "ghost-btn"]);
        pause_btn.connect_clicked(|_| { with_app(|a| { let ids: Vec<String> = a.selected.iter().cloned().collect(); for id in ids { a.pause_task(&id); } a.toast("已暂停所选任务", 1); }); refresh_all(); });
        sel_bar.pack_start(&pause_btn, false, false, 0);
        let resume_btn = btn("恢复所选", &["small-btn", "ghost-btn"]);
        resume_btn.connect_clicked(|_| { with_app(|a| { let ids: Vec<String> = a.selected.iter().cloned().collect(); for id in ids { a.resume_task(&id); } a.toast("已恢复所选任务", 1); }); refresh_all(); });
        sel_bar.pack_start(&resume_btn, false, false, 0);
        let del_btn = btn("删除所选", &["small-btn", "danger-btn"]);
        del_btn.connect_clicked(|_| ui::confirm_delete_selected());
        sel_bar.pack_end(&del_btn, false, false, 0);
        let clear_btn = btn("取消选择", &["small-btn", "ghost-btn"]);
        clear_btn.connect_clicked(|_| { with_app(|a| a.selected.clear()); refresh_all(); });
        sel_bar.pack_end(&clear_btn, false, false, 0);
        root.pack_start(&sel_bar, false, false, 0);
    } else if !visible.is_empty() {
        let bar = gtk::Box::new(Orientation::Horizontal, 8);
        let all_selected = visible.iter().all(|t| app.selected.contains(&t.id));
        let select_all = gtk::CheckButton::with_label("全选当前列表");
        select_all.set_active(all_selected);
        let vis_ids: Vec<String> = visible.iter().map(|t| t.id.clone()).collect();
        select_all.connect_toggled(move |cb| { let on = cb.is_active(); let ids = vis_ids.clone(); with_app(move |a| { if on { for id in ids { a.selected.insert(id); } } else { for id in ids { a.selected.remove(&id); } } }); refresh_all(); });
        bar.pack_start(&select_all, false, false, 0);
        bar.pack_start(&spacer(true), true, true, 0);
        let copy_all = btn("复制任务列表 TSV", &["small-btn", "ghost-btn"]);
        copy_all.connect_clicked(|_| { let text = with_app_ret(|a| a.export_text(true)); App::copy_text_to_clipboard(&text); with_app(|a| a.toast("已复制任务信息到剪贴板", 1)); refresh_all(); });
        bar.pack_end(&copy_all, false, false, 0);
        root.pack_start(&bar, false, false, 0);
    }

    let compact = app.detail_id.is_some();
    let body = gtk::Box::new(Orientation::Horizontal, 10);
    let list_col = gtk::Box::new(Orientation::Vertical, 8);
    list_col.set_hexpand(true);
    if visible.is_empty() {
        let empty = gtk::Box::new(Orientation::Vertical, 10);
        empty.style_context().add_class("card"); empty.style_context().add_class("card-pad");
        empty.set_valign(Align::Center); empty.set_halign(Align::Center);
        empty.set_margin_top(50); empty.set_margin_bottom(50);
        let img = asset_image("logo/fluxdown_logo.png", 72); img.set_opacity(0.85);
        empty.pack_start(&img, false, false, 0);
        let et = lbl("暂无下载任务", &["empty-title"]); et.set_xalign(0.5); empty.pack_start(&et, false, false, 0);
        let sub = if app.state.tasks.is_empty() { "点击右上角「新建下载」添加 HTTP / HTTPS / FTP / HLS 链接".to_string() } else { "当前筛选条件下没有匹配的任务，试试切换状态或清空搜索".to_string() };
        empty.pack_start(&wrap_lbl(&sub, &["empty-sub"], 46), false, false, 0);
        let add = btn("＋ 新建下载", &["primary-btn"]);
        add.set_halign(Align::Center);
        add.connect_clicked(|_| ui::open_new_download_dialog());
        empty.pack_start(&add, false, false, 0);
        list_col.pack_start(&empty, false, false, 0);
    } else if app.group_series {
        // 按剧集名称分组
        let mut groups: Vec<(Option<String>, Vec<DownloadTask>)> = Vec::new();
        for t in &visible {
            let key = series::series_title(&t.name).map(|s| s.to_string());
            if let Some(pos) = groups.iter().position(|(k, _)| *k == key) { groups[pos].1.push(t.clone()); }
            else { groups.push((key, vec![t.clone()])); }
        }
        let mut others: Vec<DownloadTask> = Vec::new();
        for (key, items) in groups {
            if let Some(k) = key {
                let gh = gtk::Box::new(Orientation::Horizontal, 8);
                gh.pack_start(&lbl("▶", &["accent-text", "small"]), false, false, 0);
                gh.pack_start(&lbl(&format!("剧集 · {}", k), &["section-title"]), false, false, 0);
                gh.pack_start(&lbl(&format!("{} 项", items.len()), &["tiny", "muted"]), false, false, 0);
                list_col.pack_start(&gh, false, false, 0);
                for t in items { list_col.pack_start(&build_task_row(app, &t, compact), false, false, 0); }
            } else { others.extend(items); }
        }
        if !others.is_empty() {
            let gh = gtk::Box::new(Orientation::Horizontal, 8);
            gh.pack_start(&lbl("其他任务", &["section-title"]), false, false, 0);
            gh.pack_start(&lbl(&format!("{} 项", others.len()), &["tiny", "muted"]), false, false, 0);
            list_col.pack_start(&gh, false, false, 0);
            for t in &others { list_col.pack_start(&build_task_row(app, t, compact), false, false, 0); }
        }
    } else {
        for t in &visible { list_col.pack_start(&build_task_row(app, t, compact), false, false, 0); }
    }
    body.pack_start(&list_col, true, true, 0);
    if let Some(detail_id) = &app.detail_id {
        if let Some(task) = app.state.task(detail_id) {
            let detail = build_detail_panel(app, task);
            body.pack_start(&detail, false, false, 0);
        }
    }
    root.pack_start(&body, false, false, 0);
    root.upcast()
}

pub fn with_app_ret<T: Default, F: FnOnce(&mut App) -> T>(f: F) -> T {
    let mut out = T::default();
    with_app(|a| { out = f(a); });
    out
}

fn build_task_row(app: &App, t: &DownloadTask, compact: bool) -> gtk::Box {
    let row = gtk::Box::new(Orientation::Horizontal, 12);
    row.style_context().add_class("task-row");
    if app.selected.contains(&t.id) { row.style_context().add_class("selected"); }
    let cb = gtk::CheckButton::new();
    cb.set_active(app.selected.contains(&t.id));
    let tid = t.id.clone();
    cb.connect_toggled(move |c| { let on = c.is_active(); let id = tid.clone(); with_app(move |a| { if on { a.selected.insert(id.clone()); } else { a.selected.remove(&id); } }); refresh_all(); });
    cb.set_valign(Align::Center);
    row.pack_start(&cb, false, false, 0);

    let icon_name = file_icon_asset(&if t.name.is_empty() { &t.url } else { &t.name });
    let icon = asset_image(&format!("thunder/{icon_name}"), 38);
    icon.set_valign(Align::Start); icon.set_margin_top(2);
    row.pack_start(&icon, false, false, 0);

    // 名称与元信息
    let info = gtk::Box::new(Orientation::Vertical, 4);
    info.set_hexpand(true);
    info.set_valign(Align::Center);
    let name_row = gtk::Box::new(Orientation::Horizontal, 8);
    let name_lbl = lbl(&t.name, &["task-name"]);
    name_lbl.set_ellipsize(gtk::pango::EllipsizeMode::End);
    name_lbl.set_max_width_chars(if compact { 20 } else { 44 });
    name_lbl.set_tooltip_text(Some(&t.name));
    name_row.pack_start(&name_lbl, false, false, 0);
    let st_chip = lbl(&t.status_text(), &["chip", status_class(t.state)]);
    name_row.pack_start(&st_chip, false, false, 0);
    info.pack_start(&name_row, false, false, 0);
    let meta = gtk::Box::new(Orientation::Horizontal, 6);
    if !compact { meta.pack_start(&lbl(&domain_of(&t.url), &["task-meta"]), false, false, 0); let dot = lbl("·", &["task-meta"]); meta.pack_start(&dot, false, false, 0); }
    meta.pack_start(&lbl(&t.kind.label(), &["tag", "kind-chip"]), false, false, 0);
    if t.engine != EngineId::Fluxdown { meta.pack_start(&lbl(&format!("引擎 {}", t.engine.short()), &["tag", "kind-chip"]), false, false, 0); }
    if !t.category.is_empty() { meta.pack_start(&lbl(&t.category, &["tag", "cat-chip"]), false, false, 0); }
    let qn = app.state.queue_name(&t.queue_id);
    if !compact { meta.pack_start(&lbl(&qn, &["tag"]), false, false, 0); }
    if !compact && t.resumable && t.state != TaskState::Completed { meta.pack_start(&lbl("可续传", &["tag"]), false, false, 0); }
    if !compact && t.connections > 1 && matches!(t.state, TaskState::Downloading | TaskState::Paused | TaskState::Queued) { meta.pack_start(&lbl(&format!("{} 连接", t.connections), &["tag"]), false, false, 0); }
    info.pack_start(&meta, false, false, 0);
    row.pack_start(&info, true, true, 0);

    // 进度区
    let prog_col = gtk::Box::new(Orientation::Vertical, 5);
    let pw = if compact { 164 } else { 250 };
    prog_col.set_size_request(pw + 8, -1);
    prog_col.set_valign(Align::Center);
    prog_col.pack_start(&row_progress_widget(t, &app.theme, pw, 8), false, false, 0);
    let pr = t.progress() * 100.0;
    let line1 = gtk::Box::new(Orientation::Horizontal, 6);
    line1.pack_start(&lbl(&format!("{:.1}%", pr), &["bold", "small", "accent-text"]), false, false, 0);
    let size_txt = match t.state {
        TaskState::Completed => format!("{} · {}", t.size_text(), fmt_bytes(t.downloaded_bytes)),
        _ => format!("{} / {}", fmt_bytes(t.downloaded_bytes), t.size_text()),
    };
    let sl = lbl(&size_txt, &["tiny", "muted"]); sl.set_ellipsize(gtk::pango::EllipsizeMode::End); sl.set_max_width_chars(if compact { 16 } else { 28 });
    line1.pack_start(&sl, false, false, 0);
    prog_col.pack_start(&line1, false, false, 0);
    let line2 = gtk::Box::new(Orientation::Horizontal, 8);
    match t.state {
        TaskState::Downloading => {
            line2.pack_start(&lbl(&format!("↓ {}", fmt_speed(t.speed_bps)), &["tiny", "bold", "accent-text"]), false, false, 0);
            let eta = t.eta_secs();
            line2.pack_start(&lbl(&format!("剩余 {}", if eta > 0 { fmt_eta(eta) } else { "—".into() }), &["tiny", "muted"]), false, false, 0);
        }
        TaskState::Paused => { line2.pack_start(&lbl(&format!("已暂停于 {:.1}%", pr), &["tiny", "muted"]), false, false, 0); }
        _ => {}
    }
    if t.state == TaskState::Completed { line2.pack_start(&lbl(&format!("完成于 {}", if t.completed_at.is_empty() { "—" } else { &t.completed_at[5..] }), &["tiny", "muted"]), false, false, 0); }
    if t.state == TaskState::Failed { let e = lbl(&t.error, &["tiny", "error-text"]); e.set_ellipsize(gtk::pango::EllipsizeMode::End); e.set_max_width_chars(if compact { 16 } else { 30 }); line2.pack_start(&e, false, false, 0); }
    if t.state == TaskState::Queued { line2.pack_start(&lbl("等待队列调度…", &["tiny", "muted"]), false, false, 0); }
    prog_col.pack_start(&line2, false, false, 0);
    row.pack_start(&prog_col, false, false, 0);

    // 操作按钮
    let actions = gtk::Box::new(Orientation::Horizontal, 6);
    actions.set_valign(Align::Center);
    let id = t.id.clone();
    match t.state {
        TaskState::Downloading | TaskState::Queued => {
            let b = btn("暂停", &["small-btn", "ghost-btn"]); let id2 = id.clone();
            b.connect_clicked(move |_| { let id = id2.clone(); with_app(|a| a.pause_task(&id)); refresh_all(); });
            actions.pack_start(&b, false, false, 0);
        }
        TaskState::Paused | TaskState::Failed => {
            let label = if t.state == TaskState::Failed { "重试" } else { "继续" };
            let b = btn(label, &["small-btn", "ghost-btn"]); let id2 = id.clone();
            b.connect_clicked(move |_| { let id = id2.clone(); with_app(|a| a.resume_task(&id)); refresh_all(); });
            actions.pack_start(&b, false, false, 0);
        }
        TaskState::Completed => {
            if !compact {
                let b = btn("打开目录", &["small-btn", "ghost-btn"]); let path = if t.file_path.is_empty() { format!("{}/{}", t.save_dir, t.name) } else { t.file_path.clone() };
                b.connect_clicked(move |_| reveal_path(&path));
                actions.pack_start(&b, false, false, 0);
            }
        }
    }
    let detail_btn = btn("详情", &["small-btn", "ghost-btn"]); let id2 = id.clone();
    detail_btn.connect_clicked(move |_| { let id = id2.clone(); with_app(|a| { a.detail_id = if a.detail_id.as_deref() == Some(id.as_str()) { None } else { Some(id) }; }); refresh_all(); });
    actions.pack_start(&detail_btn, false, false, 0);
    let del_btn = btn("删除", &["small-btn", "danger-btn"]); let id2 = id.clone();
    del_btn.connect_clicked(move |_| { let id = id2.clone(); ui::confirm_delete_task(&id, false); });
    actions.pack_start(&del_btn, false, false, 0);
    row.pack_start(&actions, false, false, 0);
    let _ = t.paused_by_user;
    row
}

impl DownloadTask { }

fn reveal_path(path: &str) {
    if path.trim().is_empty() { return; }
    let p = std::path::Path::new(path);
    let dir = if p.is_file() || !p.exists() { p.parent().unwrap_or(p) } else { p };
    let _ = std::process::Command::new("xdg-open").arg(dir).spawn();
}

fn meta_row(key: &str, val: &str) -> gtk::Box {
    let h = gtk::Box::new(Orientation::Horizontal, 8);
    let k = lbl(key, &["meta-key"]); k.set_size_request(76, -1);
    h.pack_start(&k, false, false, 0);
    let v = wrap_lbl(val, &["meta-val"], 30);
    v.set_selectable(true);
    h.pack_start(&v, true, true, 0);
    h
}

fn build_detail_panel(app: &App, t: &DownloadTask) -> gtk::Box {
    let outer = gtk::Box::new(Orientation::Vertical, 10);
    outer.style_context().add_class("detail-panel");
    outer.set_size_request(340, -1);
    let inner = gtk::Box::new(Orientation::Vertical, 11);
    inner.set_margin_start(16); inner.set_margin_end(16); inner.set_margin_top(16); inner.set_margin_bottom(16);
    let top = gtk::Box::new(Orientation::Horizontal, 8);
    top.pack_start(&lbl("任务详情", &["section-title"]), false, false, 0);
    top.pack_start(&spacer(true), true, true, 0);
    let close = btn("×", &["icon-btn", "ghost-btn"]);
    close.connect_clicked(|_| { with_app(|a| { a.detail_id = None; }); refresh_all(); });
    top.pack_end(&close, false, false, 0);
    inner.pack_start(&top, false, false, 0);

    let name_l = wrap_lbl(&t.name, &["bold"], 38); name_l.set_markup(&format!("<span size='large' weight='bold'>{}</span>", glib::markup_escape_text(&t.name)));
    inner.pack_start(&name_l, false, false, 0);

    let btn_row = gtk::Box::new(Orientation::Horizontal, 6);
    let copy_btn = btn("复制链接", &["small-btn", "ghost-btn"]); let url = t.copyable_share_url();
    copy_btn.connect_clicked(move |_| { if !url.is_empty() { App::copy_text_to_clipboard(&url); with_app(|a| a.toast("已复制下载链接", 1)); refresh_all(); } });
    btn_row.pack_start(&copy_btn, false, false, 0);
    let folder_btn = btn("打开目录", &["small-btn", "ghost-btn"]); let p = if t.file_path.is_empty() { t.save_dir.clone() } else { t.file_path.clone() };
    folder_btn.connect_clicked(move |_| reveal_path(&p));
    btn_row.pack_start(&folder_btn, false, false, 0);
    if t.state != TaskState::Downloading {
        let redo = btn("重新下载", &["small-btn", "ghost-btn"]); let id = t.id.clone();
        redo.connect_clicked(move |_| { let id = id.clone(); with_app(|a| { a.redownload_task(&id); a.toast("已重新加入下载队列", 1); }); refresh_all(); });
        btn_row.pack_start(&redo, false, false, 0);
        let ren = btn("重命名", &["small-btn", "ghost-btn"]); let id = t.id.clone();
        ren.connect_clicked(move |_| ui::open_rename_dialog(&id));
        btn_row.pack_start(&ren, false, false, 0);
    }
    inner.pack_start(&btn_row, false, false, 0);

    let card = gtk::Box::new(Orientation::Vertical, 6);
    card.style_context().add_class("card"); card.style_context().add_class("card-pad");
    let st_row = gtk::Box::new(Orientation::Horizontal, 6);
    st_row.pack_start(&lbl("状态", &["meta-key"]), false, false, 0);
    st_row.set_size_request(0, -1);
    let chip = lbl(&t.status_text(), &["chip", status_class(t.state)]);
    let spacer_label = lbl("", &["meta-key"]); spacer_label.set_size_request(34, -1);
    st_row.pack_start(&spacer_label, false, false, 0);
    st_row.pack_start(&chip, false, false, 0);
    let sp = lbl("", &[]); sp.set_size_request(34, -1);
    let _ = sp;
    let first_row = gtk::Box::new(Orientation::Horizontal, 8);
    let k = lbl("状态", &["meta-key"]); k.set_size_request(76, -1); first_row.pack_start(&k, false, false, 0); first_row.pack_start(&chip, false, false, 0);
    card.pack_start(&first_row, false, false, 0);
    card.pack_start(&meta_row("类型 / 协议", &format!("{} · {}", t.kind.label(), if t.content_type.is_empty() { "未知内容类型" } else { &t.content_type })), false, false, 0);
    card.pack_start(&meta_row("下载引擎", t.engine.label()), false, false, 0);
    card.pack_start(&meta_row("队列 / 分类", &format!("{} · {}", app.state.queue_name(&t.queue_id), t.category)), false, false, 0);
    card.pack_start(&meta_row("大小 / 已下载", &format!("{} · {}", t.size_text(), fmt_bytes(t.downloaded_bytes))), false, false, 0);
    card.pack_start(&meta_row("速度 / 剩余", &format!("{} · {}", fmt_speed(t.speed_bps), if t.eta_secs() > 0 { fmt_eta(t.eta_secs()) } else { "—".into() })), false, false, 0);
    card.pack_start(&meta_row("连接数", &format!("{} 连接{}", t.connections, if t.supports_range { " · 支持 Range 分段" } else { " · 单流" })), false, false, 0);
    card.pack_start(&meta_row("创建时间", if t.created_at.is_empty() { "—" } else { &t.created_at }), false, false, 0);
    if !t.completed_at.is_empty() { card.pack_start(&meta_row("完成时间", &t.completed_at), false, false, 0); }
    card.pack_start(&meta_row("保存目录", if t.save_dir.is_empty() { "—" } else { &t.save_dir }), false, false, 0);
    if !t.file_path.is_empty() { card.pack_start(&meta_row("文件路径", &t.file_path), false, false, 0); }
    if !t.checksum.is_empty() { card.pack_start(&meta_row("校验值", &t.checksum), false, false, 0); }
    if t.kind == TaskKind::Hls && t.hls_total > 0 { card.pack_start(&meta_row("HLS 分片", &format!("{}/{} 已完成", t.hls_done, t.hls_total)), false, false, 0); }
    inner.pack_start(&card, false, false, 0);

    if !t.error.is_empty() {
        let e = wrap_lbl(&format!("⚠ {}", t.error), &["callout-error"], 36);
        e.set_selectable(true);
        inner.pack_start(&e, false, false, 0);
    }

    let url_row = gtk::Box::new(Orientation::Vertical, 4);
    url_row.pack_start(&lbl("下载链接", &["meta-key"]), false, false, 0);
    let share_url = t.copyable_share_url();
    let url_text = if share_url.is_empty() { t.url.as_str() } else { share_url.as_str() };
    let url_lbl = wrap_lbl(url_text, &["code-box"], 48);
    url_lbl.set_selectable(true);
    url_row.pack_start(&url_lbl, false, false, 0);
    inner.pack_start(&url_row, false, false, 0);

    let seg_box = gtk::Box::new(Orientation::Vertical, 6);
    let seg_head = gtk::Box::new(Orientation::Horizontal, 8);
    seg_head.pack_start(&lbl("分段可视化", &["section-title"]), false, false, 0);
    seg_head.pack_start(&spacer(true), true, true, 0);
    seg_head.pack_start(&lbl(&format!("{} 段", t.segments.len()), &["tiny", "muted"]), false, false, 0);
    seg_box.pack_start(&seg_head, false, false, 0);
    seg_box.pack_start(&detail_segment_canvas(t, &app.theme, 300), false, false, 0);
    if !t.segments.is_empty() && t.size_bytes > 0 {
        for (i, s) in t.segments.iter().enumerate().take(16) {
            let pct = if s.end > s.start { (s.pos.saturating_sub(s.start) as f64 / (s.end - s.start) as f64 * 100.0).min(100.0) } else { 100.0 };
            let row = gtk::Box::new(Orientation::Horizontal, 6);
            row.pack_start(&lbl(&format!("段 {:02}", i + 1), &["tiny", "muted"]), false, false, 0);
            row.pack_start(&lbl(&format!("{} – {}", fmt_bytes(s.start), fmt_bytes(s.end)), &["tiny", "mono"]), false, false, 0);
            row.pack_start(&spacer(true), true, true, 0);
            row.pack_start(&lbl(&format!("{:.0}%", pct), &["tiny", "bold"]), false, false, 0);
            if s.speed_bps > 0 { row.pack_start(&lbl(&fmt_speed(s.speed_bps), &["tiny", "accent-text"]), false, false, 0); }
            seg_box.pack_start(&row, false, false, 0);
        }
        if t.segments.len() > 16 { seg_box.pack_start(&lbl(&format!("… 其余 {} 段已省略", t.segments.len() - 16), &["tiny", "muted"]), false, false, 0); }
    } else {
        seg_box.pack_start(&lbl(if t.kind == TaskKind::Hls || t.kind == TaskKind::Dash { "流媒体分片任务按分片/轨道下载，分片进度见上方状态。" } else if t.kind == TaskKind::Ytdlp { "yt-dlp 视频任务由外部执行层下载并合并，百分比进度见上方状态。" } else if t.state == TaskState::Completed { "任务已完成。" } else { "获取文件大小后显示分段；服务器不支持 Range 时为单流下载。" }, &["tiny", "muted"]), false, false, 0);
    }
    inner.pack_start(&seg_box, false, false, 0);

    outer.pack_start(&inner, true, true, 0);
    outer
}

// ═════════════════════════ 队列页 ═════════════════════════
fn page_queues(app: &App) -> gtk::Widget {
    let root = gtk::Box::new(Orientation::Vertical, 12);
    root.set_margin_start(20); root.set_margin_end(20); root.set_margin_top(16); root.set_margin_bottom(20);
    let head = gtk::Box::new(Orientation::Horizontal, 10);
    head.pack_start(&page_header("队列管理", &format!("{} 个队列 · 命名队列 · 并发 / 限速 / 每日定时", app.state.queues.len())), false, false, 0);
    head.pack_start(&spacer(true), true, true, 0);
    let add = btn("＋ 新建队列", &["primary-btn"]);
    add.connect_clicked(|_| ui::open_queue_dialog(None));
    head.pack_end(&add, false, false, 0);
    root.pack_start(&head, false, false, 0);

    for q in &app.state.queues {
        let card = gtk::Box::new(Orientation::Vertical, 9);
        card.style_context().add_class("card"); card.style_context().add_class("card-pad");
        let top = gtk::Box::new(Orientation::Horizontal, 8);
        top.pack_start(&lbl("☰", &["accent-text", "bold"]), false, false, 0);
        top.pack_start(&lbl(&q.name, &["bold"]), false, false, 0);
        let tag = if q.id == MAIN_QUEUE_ID { "内置 · 始终运行" } else if q.id == LATER_QUEUE_ID { "内置 · 默认停止" } else { "自定义" };
        top.pack_start(&lbl(tag, &["tag", "cat-chip"]), false, false, 0);
        if !q.schedule_start.trim().is_empty() && !q.schedule_end.trim().is_empty() { top.pack_start(&lbl(&format!("定时 {}–{}", q.schedule_start, q.schedule_end), &["tag"]), false, false, 0); }
        top.pack_start(&spacer(true), true, true, 0);
        let queued = app.state.tasks.iter().filter(|t| t.queue_id == q.id && t.state == TaskState::Queued).count();
        let downloading = app.state.tasks.iter().filter(|t| t.queue_id == q.id && t.state == TaskState::Downloading).count();
        let done = app.state.tasks.iter().filter(|t| t.queue_id == q.id && t.state == TaskState::Completed).count();
        top.pack_start(&lbl(&format!("下载中 {} · 排队 {} · 已完成 {}", downloading, queued, done), &["tiny", "muted"]), false, false, 0);
        let qe = q.enabled; let qid = q.id.clone();
        let sw = gtk::Switch::new(); sw.set_active(q.enabled); sw.set_valign(Align::Center);
        if q.id == MAIN_QUEUE_ID { sw.set_sensitive(false); }
        else {
            sw.connect_state_set(move |_, active| { let id = qid.clone(); with_app(|a| { if let Some(q) = a.state.queues.iter_mut().find(|x| x.id == id) { q.enabled = active; } a.persist_now(); a.toast(if active { "队列已启用" } else { "队列已停止" }, 1); }); refresh_all(); glib::Propagation::Proceed });
        }
        let _ = qe;
        top.pack_end(&sw, false, false, 0);
        if !q.is_builtin() {
            let del = btn("删除", &["small-btn", "danger-btn"]); let id = q.id.clone(); let name = q.name.clone();
            del.connect_clicked(move |_| {
                let id = id.clone(); let name = name.clone();
                if ui::confirm_text("删除队列", &format!("确定删除队列「{}」吗？\n队列中的任务将移回主队列。", name), "删除") {
                    with_app(|a| { a.state.queues.retain(|x| x.id != id); for t in a.state.tasks.iter_mut() { if t.queue_id == id { t.queue_id = MAIN_QUEUE_ID.into(); } } a.persist_now(); a.toast("队列已删除，任务已移回主队列", 1); });
                    refresh_all();
                }
            });
            top.pack_end(&del, false, false, 0);
        }
        card.pack_start(&top, false, false, 0);

        let ctrl = gtk::Box::new(Orientation::Horizontal, 10);
        let max_label = lbl("最大并发", &["form-label"]); ctrl.pack_start(&max_label, false, false, 0);
        let max_spin = gtk::SpinButton::with_range(1.0, 16.0, 1.0); max_spin.set_value(q.max_concurrent.clamp(1, 16) as f64); max_spin.set_width_chars(4); ctrl.pack_start(&max_spin, false, false, 0);
        ctrl.pack_start(&lbl("限速 KiB/s", &["form-label"]), false, false, 0);
        let lim_spin = gtk::SpinButton::with_range(0.0, 1048576.0, 64.0); lim_spin.set_value((q.speed_limit_bps as f64 / 1024.0).round()); lim_spin.set_width_chars(7); ctrl.pack_start(&lim_spin, false, false, 0);
        ctrl.pack_start(&lbl("定时开始", &["form-label"]), false, false, 0);
        let start_entry = gtk::Entry::new(); start_entry.set_placeholder_text(Some("HH:MM")); start_entry.set_width_chars(6); start_entry.set_text(if q.is_builtin() { "" } else { &q.schedule_start });
        if q.is_builtin() { start_entry.set_sensitive(false); } ctrl.pack_start(&start_entry, false, false, 0);
        ctrl.pack_start(&lbl("结束", &["form-label"]), false, false, 0);
        let end_entry = gtk::Entry::new(); end_entry.set_placeholder_text(Some("HH:MM")); end_entry.set_width_chars(6); end_entry.set_text(if q.is_builtin() { "" } else { &q.schedule_end });
        if q.is_builtin() { end_entry.set_sensitive(false); } ctrl.pack_start(&end_entry, false, false, 0);
        ctrl.pack_start(&spacer(true), true, true, 0);
        let save = btn("保存设置", &["small-btn", "primary-btn"]); let qid = q.id.clone();
        save.connect_clicked(move |_| {
            let id = qid.clone();
            let maxc = max_spin.value() as u32; let limit = parse_bps_from_kib(lim_spin.value());
            let ss = start_entry.text().to_string(); let se = end_entry.text().to_string();
            if !ss.trim().is_empty() && parse_hhmm(&ss).is_none() { with_app(|a| a.toast("定时开始时间格式应为 HH:MM（24 小时制）", 2)); refresh_all(); return; }
            if !se.trim().is_empty() && parse_hhmm(&se).is_none() { with_app(|a| a.toast("定时结束时间格式应为 HH:MM（24 小时制）", 2)); refresh_all(); return; }
            if ss.trim().is_empty() != se.trim().is_empty() { with_app(|a| a.toast("定时开始与结束时间需同时填写或同时留空", 2)); refresh_all(); return; }
            with_app(|a| { if let Some(q) = a.state.queues.iter_mut().find(|x| x.id == id) { q.max_concurrent = maxc; q.speed_limit_bps = limit; if !q.is_builtin() { q.schedule_start = ss.trim().to_string(); q.schedule_end = se.trim().to_string(); } } a.persist_now(); a.toast("队列设置已保存", 1); });
            refresh_all();
        });
        ctrl.pack_end(&save, false, false, 0);
        card.pack_start(&ctrl, false, false, 0);

        // 队列内任务摘要
        let qtasks: Vec<&DownloadTask> = app.state.tasks.iter().filter(|t| t.queue_id == q.id).take(4).collect();
        if qtasks.is_empty() {
            card.pack_start(&lbl("队列中暂无任务。", &["tiny", "muted"]), false, false, 0);
        } else {
            for t in qtasks {
                let row = gtk::Box::new(Orientation::Horizontal, 8);
                let icon = asset_image(&format!("thunder/{}", file_icon_asset(&t.name)), 18);
                row.pack_start(&icon, false, false, 0);
                let n = lbl(&t.name, &["small"]); n.set_ellipsize(gtk::pango::EllipsizeMode::End); n.set_max_width_chars(46);
                row.pack_start(&n, false, false, 0);
                let chip = lbl(&t.status_text(), &["chip", status_class(t.state)]);
                row.pack_start(&chip, false, false, 0);
                row.pack_start(&spacer(true), true, true, 0);
                row.pack_start(&lbl(&format!("{:.1}%", t.progress() * 100.0), &["small", "muted"]), false, false, 0);
                card.pack_start(&row, false, false, 0);
            }
            let more = app.state.tasks.iter().filter(|t| t.queue_id == q.id).count();
            if more > 4 { card.pack_start(&lbl(&format!("… 该队列还有 {} 个任务", more - 4), &["tiny", "muted"]), false, false, 0); }
        }
        root.pack_start(&card, false, false, 0);
    }
    let tip = wrap_lbl("提示：主队列始终运行；自定义队列可设置每日 HH:MM–HH:MM 定时启用（跨夜如 23:00–07:00 也可识别）。带定时且当前不处于时段内的队列会暂停调度新任务。", &["callout-info"], 80);
    root.pack_start(&tip, false, false, 0);
    root.upcast()
}

// ═════════════════════════ RSS 页 ═════════════════════════
fn page_rss(app: &App) -> gtk::Widget {
    let root = gtk::Box::new(Orientation::Vertical, 12);
    root.set_margin_start(20); root.set_margin_end(20); root.set_margin_top(16); root.set_margin_bottom(20);
    let head = gtk::Box::new(Orientation::Horizontal, 10);
    head.pack_start(&page_header("RSS 订阅", &format!("{} 个订阅 · 每 {} 分钟自动刷新 · 首次抓取只收录历史", app.state.rss_feeds.len(), app.state.settings.rss_refresh_minutes)), false, false, 0);
    head.pack_start(&spacer(true), true, true, 0);
    let refresh_all_btn = btn("↻ 全部刷新", &["ghost-btn", "small-btn"]);
    refresh_all_btn.connect_clicked(|_| { let ids: Vec<String> = with_app_ret(|a| a.state.rss_feeds.iter().map(|f| f.id.clone()).collect()); if ids.is_empty() { with_app(|a| a.toast("还没有 RSS 订阅", 0)); refresh_all(); return; } with_app(|a| { for id in &ids { a.fetch_feed_async(id); } a.toast(&format!("正在刷新 {} 个订阅…", ids.len()), 1); }); refresh_all(); });
    head.pack_end(&refresh_all_btn, false, false, 0);
    let add = btn("＋ 添加订阅", &["primary-btn"]); add.connect_clicked(|_| ui::open_rss_dialog(None)); head.pack_end(&add, false, false, 0);
    root.pack_start(&head, false, false, 0);
    let info = wrap_lbl("首次抓取只收录历史条目不自动下载；之后新条目在开启「自动下载」并通过包含/排除关键词过滤时，自动加入主队列（分类：RSS）。上游的下载前二次确认在此原生版中简化为自动入队。", &["callout-info"], 90);
    root.pack_start(&info, false, false, 0);

    if app.state.rss_feeds.is_empty() {
        let empty = gtk::Box::new(Orientation::Vertical, 10);
        empty.style_context().add_class("card"); empty.style_context().add_class("card-pad");
        empty.set_halign(Align::Center); empty.set_valign(Align::Center); empty.set_margin_top(40);
        let ic = lbl("◉", &["accent-text"]); ic.set_xalign(0.5); empty.pack_start(&ic, false, false, 0);
        empty.set_size_request(540, -1);
        let et = lbl("还没有 RSS 订阅", &["empty-title"]); et.set_xalign(0.5); empty.pack_start(&et, false, false, 0);
        empty.pack_start(&wrap_lbl("添加 RSS 2.0 或 Atom 订阅地址，例如镜像站/番剧发布源。支持包含关键词与排除关键词（逗号分隔）以及无人值守自动下载。", &["empty-sub"], 44), false, false, 0);
        let b = btn("＋ 添加订阅", &["primary-btn"]); b.set_halign(Align::Center); b.connect_clicked(|_| ui::open_rss_dialog(None));
        empty.pack_start(&b, false, false, 0);
        root.pack_start(&empty, false, false, 0);
    }
    for feed in &app.state.rss_feeds {
        let card = gtk::Box::new(Orientation::Vertical, 8);
        card.style_context().add_class("card"); card.style_context().add_class("card-pad");
        let top = gtk::Box::new(Orientation::Horizontal, 8);
        top.pack_start(&lbl("◉", &["accent-text", "bold"]), false, false, 0);
        top.pack_start(&lbl(&feed.name, &["bold"]), false, false, 0);
        if feed.auto_download { top.pack_start(&lbl("自动下载", &["tag", "cat-chip"]), false, false, 0); }
        top.pack_start(&spacer(true), true, true, 0);
        let running = app.rss_running.contains(&feed.id);
        if running { top.pack_start(&lbl("抓取中…", &["tiny", "accent-text"]), false, false, 0); }
        let fetch_btn = btn(if running { "抓取中…" } else { "立即抓取" }, &["small-btn", "ghost-btn"]); fetch_btn.set_sensitive(!running);
        let fid = feed.id.clone();
        fetch_btn.connect_clicked(move |_| { let id = fid.clone(); with_app(|a| { a.fetch_feed_async(&id); a.toast("正在抓取 RSS…", 1); }); refresh_all(); });
        top.pack_end(&fetch_btn, false, false, 0);
        let edit = btn("编辑", &["small-btn", "ghost-btn"]); let f = feed.clone();
        edit.connect_clicked(move |_| ui::open_rss_dialog(Some(f.clone())));
        top.pack_end(&edit, false, false, 0);
        let del = btn("删除", &["small-btn", "danger-btn"]); let fid = feed.id.clone(); let fname = feed.name.clone();
        del.connect_clicked(move |_| { let id = fid.clone(); let name = fname.clone(); if ui::confirm_text("删除 RSS 订阅", &format!("确定删除订阅「{}」吗？已有下载任务不会受影响。", name), "删除") { with_app(|a| { a.state.rss_feeds.retain(|f| f.id != id); a.rss_running.remove(&id); a.persist_now(); a.toast("RSS 订阅已删除", 1); }); refresh_all(); } });
        top.pack_end(&del, false, false, 0);
        let fstatus = if feed.last_fetch_at.is_empty() { "尚未抓取".to_string() } else { format!("上次抓取 {}", feed.last_fetch_at) };
        top.pack_end(&lbl(&fstatus, &["tiny", "muted"]), false, false, 0);
        card.pack_start(&top, false, false, 0);
        let url_l = lbl(&feed.url, &["tiny", "muted"]); url_l.set_ellipsize(gtk::pango::EllipsizeMode::Middle); url_l.set_tooltip_text(Some(&feed.url)); card.pack_start(&url_l, false, false, 0);
        let kw = gtk::Box::new(Orientation::Horizontal, 6);
        if !feed.include_keywords.trim().is_empty() { kw.pack_start(&lbl(&format!("包含: {}", feed.include_keywords), &["tag", "cat-chip"]), false, false, 0); }
        if !feed.exclude_keywords.trim().is_empty() { kw.pack_start(&lbl(&format!("排除: {}", feed.exclude_keywords), &["tag"]), false, false, 0); }
        if kw.children().is_empty() { kw.pack_start(&lbl("关键词：不过滤（全部新条目）", &["tiny", "muted"]), false, false, 0); }
        card.pack_start(&kw, false, false, 0);
        if !feed.last_error.is_empty() { card.pack_start(&wrap_lbl(&format!("⚠ 上次错误：{}", feed.last_error), &["callout-error"], 78), false, false, 0); }
        if !feed.items.is_empty() {
            let sep = gtk::Separator::new(Orientation::Horizontal); sep.set_margin_top(2); sep.set_margin_bottom(2); card.pack_start(&sep, false, false, 0);
            card.pack_start(&lbl(&format!("最近条目（{} 条）", feed.items.len()), &["tiny", "bold", "muted"]), false, false, 0);
            for item in feed.items.iter().take(6) {
                let row = gtk::Box::new(Orientation::Horizontal, 8);
                row.pack_start(&lbl(if item.downloaded { "已下载" } else { "未处理" }, &["tag", if item.downloaded { "status-completed" } else { "status-paused" }]), false, false, 0);
                let title = lbl(if item.title.is_empty() { &item.link } else { &item.title }, &["small"]); title.set_ellipsize(gtk::pango::EllipsizeMode::End); title.set_max_width_chars(58); title.set_tooltip_text(Some(&item.link));
                row.pack_start(&title, true, true, 0);
                if !item.published.is_empty() { let pd = lbl(&item.published.chars().take(25).collect::<String>(), &["tiny", "muted"]); row.pack_start(&pd, false, false, 0); }
                card.pack_start(&row, false, false, 0);
            }
            if feed.items.len() > 6 { card.pack_start(&lbl(&format!("… 其余 {} 条已省略", feed.items.len() - 6), &["tiny", "muted"]), false, false, 0); }
        }
        root.pack_start(&card, false, false, 0);
    }
    root.upcast()
}

// ═════════════════════════ Webhooks 页 ═════════════════════════
fn page_webhooks(app: &App) -> gtk::Widget {
    let root = gtk::Box::new(Orientation::Vertical, 12);
    root.set_margin_start(20); root.set_margin_end(20); root.set_margin_top(16); root.set_margin_bottom(20);
    let head = gtk::Box::new(Orientation::Horizontal, 10);
    head.pack_start(&page_header("Webhooks", &format!("{} 个 Webhook · 任务事件 HTTP POST JSON · 可选 HMAC-SHA256 签名", app.state.webhooks.len())), false, false, 0);
    head.pack_start(&spacer(true), true, true, 0);
    let add = btn("＋ 添加 Webhook", &["primary-btn"]); add.connect_clicked(|_| ui::open_webhook_dialog(None)); head.pack_end(&add, false, false, 0);
    root.pack_start(&head, false, false, 0);
    root.pack_start(&wrap_lbl("支持事件：task.started（任务开始）、task.completed（任务完成）、task.failed（任务失败）。不勾选任何事件表示接收全部事件。请求体包含 task 快照；若填写密钥，将附加 X-FluxDown-Signature: HMAC-SHA256(secret, body) 十六进制签名。", &["callout-info"], 90), false, false, 0);
    if app.state.webhooks.is_empty() {
        let empty = gtk::Box::new(Orientation::Vertical, 10);
        empty.style_context().add_class("card"); empty.style_context().add_class("card-pad");
        empty.set_halign(Align::Center); empty.set_margin_top(40); empty.set_size_request(540, -1);
        let ic = lbl("⌁", &["accent-text"]); ic.set_xalign(0.5); empty.pack_start(&ic, false, false, 0);
        let et = lbl("还没有 Webhook", &["empty-title"]); et.set_xalign(0.5); empty.pack_start(&et, false, false, 0);
        empty.pack_start(&wrap_lbl("添加一个 HTTP 接收地址，任务开始、完成或失败时自动推送 JSON 通知，可接入自建服务、聊天机器人或自动化脚本。", &["empty-sub"], 44), false, false, 0);
        let b = btn("＋ 添加 Webhook", &["primary-btn"]); b.set_halign(Align::Center); b.connect_clicked(|_| ui::open_webhook_dialog(None)); empty.pack_start(&b, false, false, 0);
        root.pack_start(&empty, false, false, 0);
    }
    for h in &app.state.webhooks {
        let card = gtk::Box::new(Orientation::Vertical, 8);
        card.style_context().add_class("card"); card.style_context().add_class("card-pad");
        let top = gtk::Box::new(Orientation::Horizontal, 8);
        top.pack_start(&lbl("⌁", &["accent-text", "bold"]), false, false, 0);
        top.pack_start(&lbl(&h.name, &["bold"]), false, false, 0);
        if h.enabled { top.pack_start(&lbl("已启用", &["tag", "status-completed"]), false, false, 0); } else { top.pack_start(&lbl("已停用", &["tag", "status-paused"]), false, false, 0); }
        if !h.secret.trim().is_empty() { top.pack_start(&lbl("HMAC 签名", &["tag", "cat-chip"]), false, false, 0); }
        top.pack_start(&spacer(true), true, true, 0);
        let test = btn("发送测试", &["small-btn", "ghost-btn"]); let hc = h.clone(); let st_cfg = app.state.settings.clone();
        test.connect_clicked(move |_| { let cfg = hc.clone(); let st = st_cfg.clone(); with_app(|a| a.toast(&format!("正在向「{}」发送测试…", cfg.name), 1)); crate::webhook::test_hook(&cfg, &st, ui::bg_sender()); refresh_all(); });
        top.pack_end(&test, false, false, 0);
        let edit = btn("编辑", &["small-btn", "ghost-btn"]); let hc = h.clone();
        edit.connect_clicked(move |_| ui::open_webhook_dialog(Some(hc.clone())));
        top.pack_end(&edit, false, false, 0);
        let del = btn("删除", &["small-btn", "danger-btn"]); let hid = h.id.clone(); let hname = h.name.clone();
        del.connect_clicked(move |_| { let id = hid.clone(); let name = hname.clone(); if ui::confirm_text("删除 Webhook", &format!("确定删除 Webhook「{}」吗？", name), "删除") { with_app(|a| { a.state.webhooks.retain(|w| w.id != id); a.persist_now(); a.toast("Webhook 已删除", 1); }); refresh_all(); } });
        top.pack_end(&del, false, false, 0);
        card.pack_start(&top, false, false, 0);
        let url = lbl(&h.url, &["small", "muted"]); url.set_ellipsize(gtk::pango::EllipsizeMode::Middle); url.set_tooltip_text(Some(&h.url)); card.pack_start(&url, false, false, 0);
        let ev_row = gtk::Box::new(Orientation::Horizontal, 6);
        let events = if h.events.is_empty() { vec!["task.started".to_string(), "task.completed".to_string(), "task.failed".to_string()] } else { h.events.clone() };
        for e in &events { ev_row.pack_start(&lbl(event_label(e), &["tag", "kind-chip"]), false, false, 0); }
        card.pack_start(&ev_row, false, false, 0);
        root.pack_start(&card, false, false, 0);
    }
    root.upcast()
}
fn event_label(e: &str) -> &'static str { match e { "task.started" => "任务开始", "task.completed" => "任务完成", "task.failed" => "任务失败", "ping" => "测试", _ => "事件" } }

// ═════════════════════════ 站点抓取与合并工具页 ═════════════════════════

fn page_pt(_app: &App) -> gtk::Widget {
    let root = gtk::Box::new(Orientation::Vertical, 12);
    root.set_margin_start(20); root.set_margin_end(20); root.set_margin_top(16); root.set_margin_bottom(20);
    root.pack_start(&page_header("PT 伴侣 · 私有站点与做种管理", "3.0.0 三合一合并版：FluxDown 下载引擎 + PT Mate 站点/种子/下载器管理 + Lensing 协议与抓取能力，同一软件、同一分支"), false, false, 0);
    let (card, body) = settings_card("PT Mate（并入自 ptmate-native）", "私有 PT 站点聚合搜索、种子详情与下载、qBittorrent v2 / Transmission RPC / ruTorrent 任务管理、Cookie Cloud 同步、WebDAV 备份恢复；内置 41 个站点预设与多站点适配器。");
    let row = gtk::Box::new(Orientation::Horizontal, 8);
    let open = btn("打开 PT 伴侣面板", &["primary-btn"]); open.connect_clicked(|_| { crate::ui::open_pt_window(); refresh_all(); });
    row.pack_start(&open, false, false, 0);
    row.pack_start(&lbl("独立窗口共享当前应用进程，可同时管理下载任务与 PT 站点", &["small", "muted"]), false, false, 0);
    body.pack_start(&row, false, false, 0);
    root.pack_start(&card, false, false, 0);
    let (c2, b2) = settings_card("合并能力总览", "");
    for line in [
        "• FluxDown 原生：HTTP/HTTPS 动态分段、慢段接管、断点续传、FTP、HLS/m3u8 AES-128、DASH/MPD、yt-dlp、站点抓取、RSS、Webhook、校验值、队列/限速与命令行。",
        "• PT Mate 原生：41 站点预设、M-Team/NexusPHP/Unit3D/Gazelle 等适配、首页/聚合搜索、种子详情与收藏、下载器任务管理、Cookie Cloud、WebDAV 备份。",
        "• Lensing 原生：多连接分段、HLS/DASH 与 ffmpeg 合流、FTP、站点抓取/通配批量、HTTP API 与诊断等能力由 FluxDown 2.x 内核承接，本版继续统一到同一入口。",
    ] { b2.pack_start(&wrap_lbl(line, &["small"], 92), false, false, 0); }
    root.pack_start(&c2, false, false, 0);
    root.upcast()
}

fn page_tools(app: &App) -> gtk::Widget {
    let root = gtk::Box::new(Orientation::Vertical, 12);
    root.set_margin_start(20); root.set_margin_end(20); root.set_margin_top(16); root.set_margin_bottom(20);
    root.pack_start(&page_header("Download Center · 站点抓取与工具箱", "FluxDown 3.0.0 三合一合并版：原生 HTTP/FTP/HLS + DASH/MPD + yt-dlp 视频 + 站点抓取 + SOCKS5 代理 + MCP 工具服务 + A–M 兼容引擎入口"), false, false, 0);

    let (gcard, gbody) = settings_card("站点抓取 / 通配符批量下载（并入自 lensing-native）", "同站 BFS 抓取 HTML 中的 href/src 链接，按扩展名过滤资源并镜像保存到本地目录；默认仅抓取资源文件，页面上限 60、文件上限 200。");
    let grid = gtk::Grid::new(); grid.set_column_spacing(12); grid.set_row_spacing(9);
    let url_e = gtk::Entry::new(); url_e.set_placeholder_text(Some("起始页面或资源链接，例如 https://example.com/downloads/"));
    attach_row(&grid, 0, "起始 URL", &url_e);
    let depth_s = gtk::SpinButton::with_range(0.0, 5.0, 1.0); depth_s.set_value(1.0);
    attach_row(&grid, 1, "抓取深度（页面层数）", &depth_s);
    let acc_e = gtk::Entry::new(); acc_e.set_placeholder_text(Some("逗号分隔，留空=默认资源类型（zip/7z/tar/apk/deb/pdf/mp4/png/jpg…）"));
    attach_row(&grid, 2, "扩展名过滤", &acc_e);
    let dir_e = gtk::Entry::new(); dir_e.set_text(&format!("{}/grab", app.state.settings.default_save_dir));
    let browse = btn("…", &["small-btn", "ghost-btn"]); let de = dir_e.clone();
    browse.connect_clicked(move |_| ui::choose_folder_into(&de));
    let dir_row = gtk::Box::new(Orientation::Horizontal, 6); dir_row.pack_start(&dir_e, true, true, 0); dir_row.pack_start(&browse, false, false, 0);
    attach_row(&grid, 3, "保存目录", &dir_row);
    gbody.pack_start(&grid, false, false, 0);
    let action = gtk::Box::new(Orientation::Horizontal, 8);
    let start = btn(if app.grab_running { "抓取中…" } else { "开始站点抓取" }, &["primary-btn"]); start.set_sensitive(!app.grab_running);
    let ue = url_e.clone(); let ae = acc_e.clone(); let de2 = dir_e.clone(); let ds = depth_s.clone();
    start.connect_clicked(move |_| { ui::start_grab_tool(ue.text().trim().to_string(), ds.value() as i32, ae.text().trim().to_string(), de2.text().trim().to_string()); });
    action.pack_start(&start, false, false, 0);
    if app.grab_running { action.pack_start(&lbl("后台抓取中，日志实时刷新…", &["small", "accent-text"]), false, false, 0); }
    gbody.pack_start(&action, false, false, 0);
    let log_lbl = lbl("抓取日志", &["meta-key"]); gbody.pack_start(&log_lbl, false, false, 0);
    let sw = gtk::ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE); sw.set_min_content_height(220); sw.set_policy(gtk::PolicyType::Automatic, gtk::PolicyType::Automatic);
    sw.style_context().add_class("code-box");
    let tv = gtk::TextView::new(); tv.set_editable(false); tv.set_cursor_visible(false); tv.set_wrap_mode(gtk::WrapMode::WordChar);
    if let Some(buf) = tv.buffer() {
        if app.grab_log.trim().is_empty() { buf.set_text("暂无抓取日志。填写起始 URL 后点击「开始站点抓取」，或在终端运行：fluxdown-native --grab <URL> --depth 1。"); } else { buf.set_text(&app.grab_log); }
    }
    sw.add(&tv); gbody.pack_start(&sw, false, false, 0);
    root.pack_start(&gcard, false, false, 0);

    let (ycard, ybody) = settings_card("yt-dlp 视频引擎（并入自 htdlp-native）", "在「新建下载」的下载引擎中选择 yt-dlp 视频，或直接粘贴 m3u8dl:// 协议链接；视频网页自动下载并合并为 MP4，支持进度、暂停/取消、校验值与 --mcp 工具调用。");
    let (ok, ver) = crate::ytdlp::check_ytdlp(&app.state.settings.ytdlp_path);
    let row = gtk::Box::new(Orientation::Horizontal, 8);
    row.pack_start(&lbl(if ok { "✓ yt-dlp 可用" } else { "✗ 未检测到 yt-dlp" }, if ok { &["small", "accent-text"] } else { &["small", "error-text"] }), false, false, 0);
    row.pack_start(&lbl(&format!("{} · 路径：{}", ver, app.state.settings.ytdlp_path), &["small", "muted"]), false, false, 0);
    let re = btn("重新检测", &["small-btn", "ghost-btn"]); re.connect_clicked(|_| refresh_all());
    row.pack_start(&re, false, false, 0);
    ybody.pack_start(&row, false, false, 0);
    ybody.pack_start(&wrap_lbl("可执行文件路径可在 设置→下载 中修改；Linux 可安装 yt-dlp 与 ffmpeg（DASH 双轨合并同样使用 ffmpeg -c copy）。", &["tiny", "muted"], 90), false, false, 0);
    root.pack_start(&ycard, false, false, 0);

    let (mcard, mbody) = settings_card("3.0.0 三合一合并能力总览（一个分支 · 一个软件）", "");
    for line in [
        "• FluxDown 原生能力（保留）：HTTP/HTTPS 动态分段、慢段接管、断点续传、FTP、HLS/m3u8 AES-128、命名队列、三级限速、RSS、Webhook、校验值、TXT 导出、主题、CLI。",
        "• download-manager-native：多线程分段 HTTP / 断点续传 / 任务队列，已由 FluxDown 原生引擎完整覆盖；其 IDM 风格入口并入 QW 兼容引擎 M·IDM。",
        "• qwdownload-native：A–M（含 FluxDown）共 14 个引擎入口选择与任务徽标、默认引擎设置、剪贴板链接监听（通用设置）、MD5/SHA1/SHA256 校验；Ghost/XDM 入口走 yt-dlp 执行层，其余统一走 FluxDown 原生内核。",
        "• lensing-native：原生 DASH/MPD 下载器（SegmentTemplate / Timeline / SegmentList / SegmentBase、多轨并行、ffmpeg 合流、断点续传）、站点抓取工具、SOCKS5 代理。",
        "• htdlp-native：yt-dlp 视频下载、进度解析、暂停/取消、MP4 合并、m3u8dl:// 协议解析与单实例命令行转发。",
        "• sluice-native：SOCKS5 / 系统环境变量代理、MCP stdio JSON-RPC 工具服务（fluxdown-native --mcp，与界面共用 state.json）。",
    ] { mbody.pack_start(&wrap_lbl(line, &["small"], 92), false, false, 0); }
    root.pack_start(&mcard, false, false, 0);
    let sc = gtk::ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE); sc.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic); sc.add(&root); sc.upcast()
}

// ═════════════════════════ 设置页 ═════════════════════════
fn page_settings(app: &App) -> gtk::Widget {
    let root = gtk::Box::new(Orientation::Vertical, 12);
    root.set_margin_start(20); root.set_margin_end(20); root.set_margin_top(16); root.set_margin_bottom(20);
    root.pack_start(&page_header("设置", "偏好设置会自动保存到本机配置目录"), false, false, 0);
    let tabs = gtk::Box::new(Orientation::Horizontal, 2);
    tabs.style_context().add_class("segmented"); tabs.set_halign(Align::Start);
    for (tab, label) in [(SettingsTab::General, "通用"), (SettingsTab::Appearance, "外观"), (SettingsTab::Download, "下载"), (SettingsTab::Network, "连接与代理"), (SettingsTab::Automation, "自动化"), (SettingsTab::About, "关于")] {
        let b = btn(label, &[]); if app.settings_tab == tab { b.style_context().add_class("active"); }
        b.connect_clicked(move |_| { with_app(|a| { a.settings_tab = tab; }); refresh_all(); });
        tabs.pack_start(&b, false, false, 0);
    }
    root.pack_start(&tabs, false, false, 0);
    match app.settings_tab {
        SettingsTab::General => build_settings_general(app, &root),
        SettingsTab::Appearance => build_settings_appearance(app, &root),
        SettingsTab::Download => build_settings_download(app, &root),
        SettingsTab::Network => build_settings_network(app, &root),
        SettingsTab::Automation => build_settings_automation(app, &root),
        SettingsTab::About => build_settings_about(app, &root),
    }
    root.upcast()
}

fn settings_card(title: &str, sub: &str) -> (gtk::Box, gtk::Box) {
    let card = gtk::Box::new(Orientation::Vertical, 9);
    card.style_context().add_class("card"); card.style_context().add_class("card-pad");
    card.pack_start(&lbl(title, &["section-title"]), false, false, 0);
    if !sub.is_empty() { card.pack_start(&wrap_lbl(sub, &["tiny", "muted"], 90), false, false, 0); }
    let body = gtk::Box::new(Orientation::Vertical, 8);
    card.pack_start(&body, false, false, 0);
    (card, body)
}

fn build_settings_general(app: &App, root: &gtk::Box) {
    let (card, body) = settings_card("基础设置", "默认保存位置与启动行为；修改后点击对应「保存」按钮生效。");
    let row = gtk::Box::new(Orientation::Horizontal, 8);
    row.pack_start(&lbl("默认保存位置", &["form-label"]), false, false, 0);
    let entry = gtk::Entry::new(); entry.set_text(&app.state.settings.default_save_dir); entry.set_hexpand(true); row.pack_start(&entry, true, true, 0);
    let pick = btn("选择…", &["small-btn", "ghost-btn"]); let e2 = entry.clone();
    pick.connect_clicked(move |_| ui::choose_folder_into(&e2));
    row.pack_start(&pick, false, false, 0);
    let save = btn("保存", &["small-btn", "primary-btn"]); let e3 = entry.clone();
    save.connect_clicked(move |_| { let p = e3.text().trim().to_string(); if p.is_empty() { with_app(|a| a.toast("保存位置不能为空", 2)); refresh_all(); return; } let _ = std::fs::create_dir_all(&p); with_app(|a| { a.state.settings.default_save_dir = p.clone(); a.persist_now(); a.toast("默认保存位置已保存", 1); }); refresh_all(); });
    row.pack_start(&save, false, false, 0);
    body.pack_start(&row, false, false, 0);

    let cb_folder = gtk::CheckButton::with_label("新建单个本机下载时，按名称使用子文件夹（剧集识别为剧名，其余使用文件名）");
    cb_folder.set_active(app.state.settings.use_named_subfolder);
    cb_folder.connect_toggled(|cb| { let v = cb.is_active(); with_app(|a| { a.state.settings.use_named_subfolder = v; a.persist_now(); a.toast(if v { "已开启按名称使用子文件夹" } else { "已关闭按名称使用子文件夹" }, 1); }); });
    body.pack_start(&cb_folder, false, false, 0);
    let cb_auto = gtk::CheckButton::with_label("添加任务后自动开始下载（关闭后新任务默认暂停）");
    cb_auto.set_active(app.state.settings.auto_start);
    cb_auto.connect_toggled(|cb| { let v = cb.is_active(); with_app(|a| { a.state.settings.auto_start = v; a.persist_now(); a.toast(if v { "已开启添加后自动开始" } else { "新任务将默认暂停添加" }, 1); }); });
    body.pack_start(&cb_auto, false, false, 0);
    let cb_verify = gtk::CheckButton::with_label("下载完成后自动校验校验值（任务提供 checksum 时始终校验，开启后对未提供校验值的任务记录状态）");
    cb_verify.set_active(app.state.settings.verify_after_download);
    cb_verify.connect_toggled(|cb| { let v = cb.is_active(); with_app(|a| { a.state.settings.verify_after_download = v; a.persist_now(); }); });
    body.pack_start(&cb_verify, false, false, 0);
    let cb_clip = gtk::CheckButton::with_label("剪贴板链接监听（并入自 qwdownload：复制到剪贴板的 http(s)/ftp/m3u8dl 链接自动加入主队列）");
    cb_clip.set_active(app.state.settings.clipboard_watch);
    cb_clip.connect_toggled(|cb| { let v = cb.is_active(); with_app(|a| { a.state.settings.clipboard_watch = v; if v { a.clipboard_last.clear(); } a.persist_now(); a.toast(if v { "已开启剪贴板链接监听" } else { "已关闭剪贴板链接监听" }, 1); }); refresh_all(); });
    body.pack_start(&cb_clip, false, false, 0);
    root.pack_start(&card, false, false, 0);

    let (card2, body2) = settings_card("活动栏", "控制左侧导航中可选入口的显示。");
    let cb_rss = gtk::CheckButton::with_label("显示「RSS 订阅」入口");
    cb_rss.set_active(app.state.settings.show_rss_nav);
    cb_rss.connect_toggled(|cb| { let v = cb.is_active(); with_app(|a| { if a.state.settings.show_rss_nav != v { a.state.settings.show_rss_nav = v; a.persist_now(); if v { a.toast("已显示 RSS 订阅入口", 1); } else { a.toast("已隐藏 RSS 订阅入口（设置中仍可开启）", 1); } } }); refresh_all(); });
    body2.pack_start(&cb_rss, false, false, 0);
    let cb_hook = gtk::CheckButton::with_label("显示「Webhooks」入口");
    cb_hook.set_active(app.state.settings.show_webhooks_nav);
    cb_hook.connect_toggled(|cb| { let v = cb.is_active(); with_app(|a| { if a.state.settings.show_webhooks_nav != v { a.state.settings.show_webhooks_nav = v; a.persist_now(); if v { a.toast("已显示 Webhooks 入口", 1); } else { a.toast("已隐藏 Webhooks 入口（设置中仍可开启）", 1); } } }); refresh_all(); });
    body2.pack_start(&cb_hook, false, false, 0);
    root.pack_start(&card2, false, false, 0);

    let (card3, body3) = settings_card("数据与存储", "配置文件为 state.json（600 权限），下载文件保存在各任务保存目录。");
    let info = format!("配置目录：{}\n任务数：{} · 队列：{} · RSS 订阅：{} · Webhooks：{}\n持久化格式：JSON（上游桌面使用 SQLite WAL；本原生版精简为单文件 JSON，下载进度每隔约 1.5 秒落盘）。", crate::store::config_dir().display(), app.state.tasks.len(), app.state.queues.len(), app.state.rss_feeds.len(), app.state.webhooks.len());
    body3.pack_start(&wrap_lbl(&info, &["small", "muted"], 86), false, false, 0);
    let open_dir = btn("打开配置目录", &["small-btn", "ghost-btn"]);
    open_dir.connect_clicked(|_| { let p = crate::store::config_dir().to_string_lossy().to_string(); let _ = std::process::Command::new("xdg-open").arg(&p).spawn(); });
    body3.pack_start(&open_dir, false, false, 0);
    root.pack_start(&card3, false, false, 0);
}

fn build_settings_appearance(app: &App, root: &gtk::Box) {
    let s = &app.state.settings;
    let (card, body) = settings_card("明暗模式", "跟随系统时读取 GTK 的深色偏好；也可手动选择浅色或深色。");
    let seg = gtk::Box::new(Orientation::Horizontal, 2); seg.style_context().add_class("segmented"); seg.set_halign(Align::Start);
    for (m, label) in [(ThemeModePref::System, "跟随系统"), (ThemeModePref::Light, "浅色"), (ThemeModePref::Dark, "深色")] {
        let b = btn(label, &[]); if s.theme_mode == m { b.style_context().add_class("active"); }
        b.connect_clicked(move |_| { with_app(|a| { a.set_theme_mode(m); a.toast(&format!("已切换为{}模式", match m { ThemeModePref::System => "跟随系统", ThemeModePref::Light => "浅色", ThemeModePref::Dark => "深色" }), 1); }); refresh_all(); });
        seg.pack_start(&b, false, false, 0);
    }
    body.pack_start(&seg, false, false, 0);
    root.pack_start(&card, false, false, 0);

    let dark = app.theme.dark;
    let (card2, body2) = settings_card(&format!("{}主题预设", if dark { "深色" } else { "浅色" }), "内置主题来自上游 crates/theme 的调色板：默认深/浅、午夜蓝、Nord、暖阳浅色、石墨、石墨·纸面。");
    let row = gtk::Box::new(Orientation::Horizontal, 10); row.set_homogeneous(true);
    for id in BuiltinThemeId::presets_for(dark) {
        let c = gtk::Box::new(Orientation::Vertical, 6); c.style_context().add_class("theme-card"); c.set_hexpand(true);
        let active = app.theme.preset == id; if active { c.style_context().add_class("active"); }
        c.pack_start(&theme_preview_widget(id, s.accent, 170, 54), false, false, 0);
        let name_row = gtk::Box::new(Orientation::Horizontal, 4);
        name_row.pack_start(&lbl(id.label(), &["theme-name"]), false, false, 0);
        if active { name_row.pack_end(&lbl("✓ 当前", &["tiny", "accent-text", "bold"]), false, false, 0); }
        c.pack_start(&name_row, false, false, 0);
        c.pack_start(&wrap_lbl(id.description(), &["theme-desc"], 20), false, false, 0);
        let id2 = id;
        c.add_events(gtk::gdk::EventMask::BUTTON_PRESS_MASK);
        c.connect_button_press_event(move |_, _| { with_app(|a| { a.set_theme_preset(id2); a.toast(&format!("已切换主题：{}", id2.label()), 1); }); refresh_all(); glib::Propagation::Proceed });
        c.set_tooltip_text(Some("点击应用此主题"));
        row.pack_start(&c, true, true, 0);
    }
    body2.pack_start(&row, false, false, 0);
    root.pack_start(&card2, false, false, 0);

    let (card3, body3) = settings_card("强调色", "强调色会影响主按钮、选中态、进度条与活动导航项；Nord / 暖阳浅色在使用默认「蓝色」时保留主题自带强调色。");
    let arow = gtk::Box::new(Orientation::Horizontal, 8);
    for a in AccentScheme::ALL {
        let b = btn(a.label(), &["ghost-btn", "small-btn"]); if s.accent == a { b.style_context().add_class("active"); let ret = lbl("✓ ", &["bold"]); b.set_image(Some(&ret)); b.set_always_show_image(true); }
        b.connect_clicked(move |_| { with_app(|x| { x.set_accent(a); x.toast(&format!("强调色已切换：{}", a.label()), 1); }); refresh_all(); });
        arow.pack_start(&b, false, false, 0);
    }
    body3.pack_start(&arow, false, false, 0);
    root.pack_start(&card3, false, false, 0);
}

fn build_settings_download(app: &App, root: &gtk::Box) {
    let s = &app.state.settings;
    let (card, body) = settings_card("默认下载参数", "用于新建下载对话框的初始值；单任务仍可在对话框中覆盖。");
    let grid = gtk::Grid::new(); grid.set_column_spacing(12); grid.set_row_spacing(9);
    let conns = gtk::SpinButton::with_range(1.0, 32.0, 1.0); conns.set_value(s.default_connections.clamp(1, 32) as f64);
    attach_row(&grid, 0, "默认连接 / 分段数", &conns);
    let limit = gtk::SpinButton::with_range(0.0, 1048576.0, 64.0); limit.set_value((s.default_speed_limit_bps as f64 / 1024.0).round());
    attach_row(&grid, 1, "默认单任务限速（KiB/s，0=不限）", &limit);
    let global = gtk::SpinButton::with_range(0.0, 1048576.0, 64.0); global.set_value((s.global_speed_limit_bps as f64 / 1024.0).round());
    attach_row(&grid, 2, "全局总限速（KiB/s，0=不限）", &global);
    let ua = gtk::Entry::new(); ua.set_text(&s.default_user_agent); attach_row(&grid, 3, "默认 User-Agent", &ua);
    let eng_combo = gtk::ComboBoxText::new();
    for e in EngineId::ALL { eng_combo.append(Some(e.id()), e.label()); }
    eng_combo.set_active_id(Some(s.default_engine.id()));
    attach_row(&grid, 4, "默认下载引擎", &eng_combo);
    let ytdlp_entry = gtk::Entry::new(); ytdlp_entry.set_text(&s.ytdlp_path); ytdlp_entry.set_placeholder_text(Some("yt-dlp 可执行文件名或绝对路径"));
    attach_row(&grid, 5, "yt-dlp 路径", &ytdlp_entry);
    let (yt_ok, yt_ver) = crate::ytdlp::check_ytdlp(&s.ytdlp_path);
    let yt_status = lbl(&format!("yt-dlp 状态：{} {}", if yt_ok { "✓ 可用" } else { "✗ 未检测到" }, yt_ver), &["small", if yt_ok { "accent-text" } else { "error-text" }]);
    attach_row(&grid, 6, "yt-dlp 探测", &yt_status);
    body.pack_start(&grid, false, false, 0);
    let ua_row = gtk::Box::new(Orientation::Horizontal, 6);
    ua_row.pack_start(&lbl("UA 预设", &["tiny", "muted"]), false, false, 0);
    for (label, val) in [("FluxDown 默认", format!("FluxDown/{APP_VERSION} (Linux; GTK3 Native)")), ("Chrome Linux", "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36".to_string()), ("Edge Windows", "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36 Edg/131.0.0.0".to_string()), ("Safari macOS", "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.0 Safari/605.1.15".to_string())] {
        let b = btn(label, &["small-btn", "ghost-btn"]); let u = ua.clone();
        b.connect_clicked(move |_| { u.set_text(&val); });
        ua_row.pack_start(&b, false, false, 0);
    }
    body.pack_start(&ua_row, false, false, 0);
    let save = btn("保存下载设置", &["small-btn", "primary-btn"]); save.set_halign(Align::Start);
    let conns = conns.clone(); let limit = limit.clone(); let global = global.clone(); let ua = ua.clone(); let eng_combo = eng_combo.clone(); let ytdlp_entry = ytdlp_entry.clone();
    save.connect_clicked(move |_| {
        let c = conns.value() as u32; let l = parse_bps_from_kib(limit.value()); let g = parse_bps_from_kib(global.value()); let u = ua.text().trim().to_string();
        let eng = EngineId::parse(&eng_combo.active_id().unwrap_or_else(|| "fluxdown".into())); let yp = ytdlp_entry.text().trim().to_string();
        with_app(|a| { a.state.settings.default_connections = c.clamp(1, 32); a.state.settings.default_speed_limit_bps = l; a.state.settings.global_speed_limit_bps = g; if !u.is_empty() { a.state.settings.default_user_agent = u; } a.state.settings.default_engine = eng; if !yp.is_empty() { a.state.settings.ytdlp_path = yp; } a.persist_now(); a.toast("下载设置已保存", 1); });
        refresh_all();
    });
    body.pack_start(&save, false, false, 0);
    root.pack_start(&card, false, false, 0);

    let (card2, body2) = settings_card("限速与分段说明", "");
    body2.pack_start(&wrap_lbl("限速采用 token bucket：单任务、队列与全局三级同时生效，取最严格者；0 表示不限制。HTTP/HTTPS 在服务器支持 Range 时按连接数建立分段，空闲 worker 会自动接管最慢分段的后半段（慢速分段救援），实现运行时动态拆分。暂停后进度保存在 state.json，恢复时从各分段断点续传。", &["small", "muted"], 88), false, false, 0);
    root.pack_start(&card2, false, false, 0);
}

fn build_settings_network(app: &App, root: &gtk::Box) {
    let s = &app.state.settings;
    let (card, body) = settings_card("网络代理", "代理用于 HTTP/HTTPS 下载、RSS/Webhook 探测与 yt-dlp 视频任务；支持 HTTP、SOCKS5（并入自 sluice/lensing）与跟随系统环境变量。FTP 为直连。");
    let cb = gtk::CheckButton::with_label("启用代理 / 系统代理"); cb.set_active(s.proxy_enabled); body.pack_start(&cb, false, false, 0);
    let grid = gtk::Grid::new(); grid.set_column_spacing(12); grid.set_row_spacing(9);
    let proxy_combo = gtk::ComboBoxText::new();
    for (id, label) in [("http", "HTTP / HTTPS 代理"), ("socks5", "SOCKS5 代理（socks5h）"), ("system", "跟随系统环境变量（HTTP_PROXY/ALL_PROXY/NO_PROXY）")] { proxy_combo.append(Some(id), label); }
    proxy_combo.set_active_id(Some(if s.proxy_type == "socks5" || s.proxy_type == "system" { s.proxy_type.as_str() } else { "http" }));
    attach_row(&grid, 0, "代理类型", &proxy_combo);
    let host = gtk::Entry::new(); host.set_text(&s.proxy_host); attach_row(&grid, 1, "代理主机", &host);
    let port = gtk::SpinButton::with_range(1.0, 65535.0, 1.0); port.set_value(s.proxy_port as f64); attach_row(&grid, 2, "代理端口", &port);
    let user = gtk::Entry::new(); user.set_text(&s.proxy_username); user.set_placeholder_text(Some("可选")); attach_row(&grid, 3, "代理用户名", &user);
    let pass = gtk::Entry::new(); pass.set_text(&s.proxy_password); pass.set_visibility(false); pass.set_placeholder_text(Some("可选")); attach_row(&grid, 4, "代理密码", &pass);
    let ct = gtk::SpinButton::with_range(5.0, 120.0, 1.0); ct.set_value(s.connect_timeout_secs.clamp(5, 120) as f64); attach_row(&grid, 5, "连接超时（秒）", &ct);
    let rt = gtk::SpinButton::with_range(10.0, 300.0, 5.0); rt.set_value(s.receive_timeout_secs.clamp(10, 300) as f64); attach_row(&grid, 6, "探测 / 响应超时（秒）", &rt);
    body.pack_start(&grid, false, false, 0);
    let save = btn("保存网络设置", &["small-btn", "primary-btn"]); save.set_halign(Align::Start);
    let cb2 = cb.clone(); let proxy_type2 = proxy_combo.clone(); let host2 = host.clone(); let port2 = port.clone(); let user2 = user.clone(); let pass2 = pass.clone(); let ct2 = ct.clone(); let rt2 = rt.clone();
    save.connect_clicked(move |_| {
        let h = host2.text().trim().to_string();
        let ptype = proxy_type2.active_id().unwrap_or_else(|| "http".into()).to_string();
        if cb2.is_active() && ptype != "system" && h.is_empty() { with_app(|a| a.toast("启用代理时请填写代理主机", 2)); refresh_all(); return; }
        let en = cb2.is_active(); let p = port2.value() as u16; let u = user2.text().trim().to_string(); let pw = pass2.text().to_string(); let c = ct2.value() as u64; let r = rt2.value() as u64;
        with_app(|a| { a.state.settings.proxy_enabled = en; a.state.settings.proxy_type = ptype; a.state.settings.proxy_host = h; a.state.settings.proxy_port = p; a.state.settings.proxy_username = u; a.state.settings.proxy_password = pw; a.state.settings.connect_timeout_secs = c; a.state.settings.receive_timeout_secs = r; a.persist_now(); a.toast("网络设置已保存", 1); });
        refresh_all();
    });
    body.pack_start(&save, false, false, 0);
    root.pack_start(&card, false, false, 0);
    root.pack_start(&wrap_lbl("隐私说明：本原生版不包含上游的 FluxCloud 账号、匿名安装/活跃统计遥测与 CDN 众包测速网络（cdn_crowd_enabled），不会向 fluxdown.com 或任何第三方上报下载信息。", &["callout-info"], 88), false, false, 0);
}

fn build_settings_automation(app: &App, root: &gtk::Box) {
    let s = &app.state.settings;
    let (card, body) = settings_card("RSS 定时刷新", "定时检查订阅源并抓取新条目；首次抓取只收录历史。");
    let cb = gtk::CheckButton::with_label("启用 RSS 定时刷新"); cb.set_active(s.rss_enabled); body.pack_start(&cb, false, false, 0);
    let row = gtk::Box::new(Orientation::Horizontal, 8);
    row.pack_start(&lbl("刷新间隔（分钟）", &["form-label"]), false, false, 0);
    let spin = gtk::SpinButton::with_range(1.0, 1440.0, 1.0); spin.set_value(s.rss_refresh_minutes.max(1) as f64); row.pack_start(&spin, false, false, 0);
    let save = btn("保存", &["small-btn", "primary-btn"]); let cb2 = cb.clone(); let sp2 = spin.clone();
    save.connect_clicked(move |_| { let en = cb2.is_active(); let m = sp2.value() as u64; with_app(|a| { a.state.settings.rss_enabled = en; a.state.settings.rss_refresh_minutes = m.max(1); a.persist_now(); a.toast("RSS 设置已保存", 1); }); refresh_all(); });
    row.pack_start(&save, false, false, 0); body.pack_start(&row, false, false, 0);
    root.pack_start(&card, false, false, 0);

    let (card2, body2) = settings_card("Webhook 通知", "任务事件发生时向已启用的 Webhook 推送 JSON。");
    let cbw = gtk::CheckButton::with_label("启用 Webhook 事件分发"); cbw.set_active(s.webhooks_enabled);
    cbw.connect_toggled(|c| { let v = c.is_active(); with_app(|a| { a.state.settings.webhooks_enabled = v; a.persist_now(); a.toast(if v { "Webhook 分发已启用" } else { "Webhook 分发已停用" }, 1); }); });
    body2.pack_start(&cbw, false, false, 0);
    root.pack_start(&card2, false, false, 0);

    let (card3, body3) = settings_card("CLI 与本地自动化", "无界面命令行可在脚本中管理任务（配置与桌面界面共用同一 state.json）。");
    let code = "fluxdown-native --add <URL> [--dir 目录] [--name 文件名] [--queue main] [--connections 8] [--limit-kib 0] [--checksum sha256:...] [--paused]\nfluxdown-native --list [--json]\nfluxdown-native --export-txt fluxdown-tasks.txt";
    body3.pack_start(&lbl(code, &["code-box"]), false, false, 0);
    body3.pack_start(&wrap_lbl("未移植：上游的 REST/OpenAPI 服务、aria2 JSON-RPC 兼容层、MCP 15 工具服务端、FluxCloud 远程设备协同、局域网配对、浏览器扩展 Native Messaging 与 JS 插件运行时。", &["small", "muted"], 88), false, false, 0);
    root.pack_start(&card3, false, false, 0);
}

fn build_settings_about(app: &App, root: &gtk::Box) {
    let hero = gtk::Box::new(Orientation::Horizontal, 16);
    hero.style_context().add_class("card"); hero.style_context().add_class("card-pad");
    hero.pack_start(&asset_image("logo/fluxdown_logo.png", 76), false, false, 0);
    let hv = gtk::Box::new(Orientation::Vertical, 5); hv.set_hexpand(true);
    hv.pack_start(&lbl("FluxDown 下载中心 · Linux 原生版", &["page-title"]), false, false, 0);
    hv.pack_start(&lbl(&format!("{} · 纯 Rust + GTK3 · 按 zerx-lab/FluxDown 源码语义重做", APP_VERSION), &["bold", "accent-text"]), false, false, 0);
    hv.pack_start(&wrap_lbl("Downloads, Supercharged. 3.0.0 三合一合并版下载中心：以 FluxDown 为底座，合并 download-manager-native、qwdownload-native、sluice-native、lensing-native、htdlp-native——动态分段 HTTP/FTP/HLS/DASH、yt-dlp 视频、站点抓取、SOCKS5/系统代理、合并 PT Mate（41 站点预设、聚合搜索、qBittorrent/Transmission/ruTorrent、Cookie Cloud、WebDAV）。界面全部由 GTK3 原生控件绘制，不含 Electron / WebView / WebKit / Python / 网页壳。", &["small", "muted"], 88), false, false, 0);
    let tags = gtk::Box::new(Orientation::Horizontal, 6);
    for t in ["AGPL-3.0", "无 Electron", "无 WebView", "无 Python", "本地优先", "无遥测"] { tags.pack_start(&lbl(t, &["tag", "cat-chip"]), false, false, 0); }
    hv.pack_start(&tags, false, false, 0);
    hero.pack_start(&hv, true, true, 0);
    root.pack_start(&hero, false, false, 0);

    let (card, body) = settings_card("已实现（对齐上游源码语义）", "");
    for line in [
        "• HTTP/HTTPS：探测大小与 Accept-Ranges，预分配文件并按连接数分段并发下载；空闲 worker 自动拆分并接管最慢分段的后半段（慢速分段救援）；暂停保存各分段位置，恢复时断点续传；支持 sha256/sha1/md5 校验。",
        "• 单流降级：服务器不支持 Range 或大小未知时自动切回单流；连接中断可续传时自动重试，不可续传时明确报错。",
        "• FTP：PASV 被动模式、USER/PASS、TYPE I、SIZE、REST 续传与 RETR 流式落盘。",
        "• HLS：解析主播放列表（按 BANDWIDTH 选最高码率变体）与媒体播放列表，支持 #EXT-X-KEY AES-128-CBC、显式/序号 IV、#EXT-X-MAP fMP4 init 段与暂停续下。",
        "• 队列：主队列（始终运行）、稍后下载（默认停止）与自定义命名队列；最大并发、队列限速、每日 HH:MM–HH:MM 定时启用（支持跨夜）。",
        "• 限速：token bucket 实现任务 / 队列 / 全局三级限速。",
        "• RSS：RSS 2.0 与 Atom 抓取、包含/排除关键词、首次抓取只收录历史、新条目自动入队（分类 RSS）、定时刷新。",
        "• Webhook：task.started / task.completed / task.failed 事件 JSON 推送，可选 HMAC-SHA256 十六进制签名与测试发送。",
        "• 导出：中文表头 TSV「名称 / 链接 / 大小（字节）」，单次扫描转义 \\\\ \\t \\r \\n，剪贴板导出对 = + - @ 引号 开头的单元格加单引号前缀（对齐上游 selection_bar / export 规则）。",
        "• 剧集分组：移植上游 series_title 正则与字幕/视频后缀处理，使用上游测试夹具 series_title_cases.json 全量校验通过。",
        "• 主题：内置调色板对齐上游 crates/theme（默认深/浅、午夜蓝、Nord、暖阳浅色、石墨、石墨·纸面）与四强调色；明暗模式支持跟随系统。",
        "• 图标：文件类型图标采用上游 assets/icon-packs/thunder，Logo 采用上游 assets/logo/fluxdown_logo.png。",
        "• 3.0.0 三合一：FluxDown 下载引擎 + PT Mate（并入 ptmate-native 站点/种子/下载器/CookieCloud/WebDAV）+ Lensing（并入 lensing-native DASH/MPD、FTP、站点抓取等），yt-dlp 视频引擎与 m3u8dl:// 协议（htdlp-native）、A–M 兼容引擎入口与剪贴板监听（qwdownload-native）、SOCKS5/系统代理与 MCP stdio 服务（sluice-native）、多线程分段核心（download-manager-native，已由原生引擎覆盖）。",
    ] { body.pack_start(&wrap_lbl(line, &["small"], 92), false, false, 0); }
    root.pack_start(&card, false, false, 0);

    let (card2, body2) = settings_card("与上游项目的差异（如实说明）", "");
    for line in [
        "• 未移植 P2P 引擎：BitTorrent（上游使用定制 librqbit：DHT/UPnP/NAT-PMP、做种、WebSeed BEP19、PT 吸血防护等）与 eD2K（Kad DHT/服务器找源、MD4 校验）。新增 magnet:/ed2k:// 任务会被记录并标记失败，提示未内置 P2P 引擎；导出与列表仍保留。",
        "• 仍未移植：FluxCloud 账号/设备协同/设置同步、局域网配对、REST/OpenAPI HTTP 服务、aria2 JSON-RPC 兼容接口、JS 插件系统（sluice）、网盘解析器插件（lensing，如夸克/UC/123 等需内置站点算法）、模型仓库下载（lensing HuggingFace/ModelScope）、FluxGuard 与浏览器扩展 Native Messaging。MCP 服务端与外部 yt-dlp 已在本版加入。",
        "• 桌面交互差异：上游使用 GPUI 的托盘常驻、多窗口任务详情、行拖拽分组、右键菜单全量动作、命令面板与动画；本原生版为 GTK3 单窗口界面，提供核心任务操作（新建/暂停/恢复/删除/重命名/重下/详情/选择导出/剧集分组/排序/筛选）。",
        "• 持久化：上游默认 SQLite WAL（可切 PostgreSQL），本原生版使用 state.json（原子写入 + 600 权限）。",
        "• RSS：上游对「下载全部可下载条目」有二次确认；本原生版在自动下载开启且新条目匹配关键词时直接入队。",
        "• 代理：支持 HTTP、SOCKS5（socks5h）与跟随系统环境变量；PAC 脚本、多网卡分流等仍未实现。",
        "• 未内置 CDN 众包测速与任何遥测；不连接 fluxdown.com 云服务。",
    ] { body2.pack_start(&wrap_lbl(line, &["small", "muted"], 92), false, false, 0); }
    root.pack_start(&card2, false, false, 0);

    let (card3, body3) = settings_card("许可与致谢", "");
    body3.pack_start(&wrap_lbl("上游项目：zerx-lab/FluxDown（https://github.com/zerx-lab/FluxDown，源码参考 commit 756df3a）。上游以 AGPL-3.0 许可发布；本 Linux 原生重做实现沿用 AGPL-3.0，随包附带上游 LICENSE 与素材。下载、使用与分发请遵守 AGPL-3.0 及当地法律法规，仅下载你有权获取的内容。", &["small", "muted"], 92), false, false, 0);
    let row = gtk::Box::new(Orientation::Horizontal, 8);
    let cfg_btn = btn("打开配置目录", &["small-btn", "ghost-btn"]);
    cfg_btn.connect_clicked(|_| { let p = crate::store::config_dir().to_string_lossy().to_string(); let _ = std::process::Command::new("xdg-open").arg(&p).spawn(); });
    row.pack_start(&cfg_btn, false, false, 0);
    let copy_btn = btn("复制版本信息", &["small-btn", "ghost-btn"]);
    copy_btn.connect_clicked(|_| { let info = format!("FluxDown Linux 原生版 {} (Rust + GTK3)\n上游: zerx-lab/FluxDown commit 756df3a\n主题: {} / {}", APP_VERSION, with_app_ret(|a| a.theme.preset.label().to_string()), with_app_ret(|a| a.theme.preset.id().to_string())); App::copy_text_to_clipboard(&info); with_app(|a| a.toast("已复制版本信息", 1)); refresh_all(); });
    row.pack_start(&copy_btn, false, false, 0);
    body3.pack_start(&row, false, false, 0);
    root.pack_start(&card3, false, false, 0);
    let _ = app;
}
