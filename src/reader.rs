//! 番茄小说 / 微信读书模式共用的原生双页阅读器：分页、目录、查找、书签、字号排版、自动阅读。
use gtk::prelude::*;
use gtk::{Align, Box as GtkBox, Button, Dialog, DrawingArea, Entry, EventBox, Label, ScrolledWindow};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use crate::app::{text_button, App, Page};
use crate::books;
use crate::theme::Mode;
use crate::widgets;

pub struct ReaderUi {
    pub left: GtkBox,
    pub right: GtkBox,
    pub status_left: Label,
    pub status_center: Label,
    pub status_brand: Label,
    pub top_title: Label,
    pub auto_label: Label,
}

impl App {
    pub fn open_reader(self: &Rc<Self>, book_idx: usize) {
        let in_wechat = self.state.borrow().mode == Mode::Weread;
        if self.state.borrow().books.get(book_idx).is_none() { self.toast("书籍不存在"); return; }
        if let Some(a) = self.state.borrow_mut().alive_reader.take() { a.set(false); }
        if let Some(a) = self.state.borrow_mut().alive_video.take() { a.set(false); }
        self.video.stop();
        {
            let mut s = self.state.borrow_mut();
            s.page = Page::Reader; s.gen += 1;
            s.reader.book_idx = book_idx; s.reader.chapter_idx = 0; s.reader.spread_idx = 0; s.reader.auto = false; s.reader.in_wechat = in_wechat;
        }
        let book = self.state.borrow().books[book_idx].clone();
        self.push_history(if in_wechat { "微信读书" } else { "番茄小说" }, &book.title, &format!("{} · 本地书源", book.author));
        self.clear_content();
        self.sidebar.hide();
        self.header.hide();
        let accent = if in_wechat { "#1b88ee" } else { "#fa541c" };

        let root = GtkBox::new(gtk::Orientation::Vertical, 0);
        root.style_context().add_class("reader-root");
        root.set_hexpand(true); root.set_vexpand(true);

        // 顶栏
        let tool = GtkBox::new(gtk::Orientation::Horizontal, 6);
        tool.style_context().add_class("reader-tool");
        tool.set_size_request(-1, 54);
        tool.set_margin_start(22); tool.set_margin_end(22);
        let a_back = self.clone();
        let back = widgets::icon_button("chevron-left", 38, 22, false, true, if in_wechat { Mode::Weread } else { Mode::Fanqie }, None, move || { a_back.go_back(); });
        tool.pack_start(&back.area, false, false, 0);
        let top_title = Label::new(Some("")); top_title.style_context().add_class("song-title"); top_title.set_ellipsize(gtk::pango::EllipsizeMode::End); top_title.set_max_width_chars(42); top_title.set_valign(Align::Center);
        tool.pack_start(&top_title, false, false, 8);
        let sp0 = GtkBox::new(gtk::Orientation::Horizontal, 0); sp0.set_hexpand(true); tool.pack_start(&sp0, true, true, 0);
        let a_listen = self.clone();
        let listen = text_button("听书", "reader-btn", move || { a_listen.reader_listen(); });
        tool.pack_start(&listen, false, false, 0);
        let a_auto = self.clone();
        let auto_label = Label::new(Some("自动阅读"));
        let auto_btn = Button::new(); auto_btn.add(&auto_label); auto_btn.style_context().add_class("reader-btn"); auto_btn.set_valign(Align::Center);
        auto_btn.connect_clicked(move |_| { a_auto.reader_toggle_auto(); });
        tool.pack_start(&auto_btn, false, false, 0);
        let a_cat = self.clone();
        let catalog = text_button("目录", "reader-btn", move || { a_cat.reader_catalog(); });
        tool.pack_start(&catalog, false, false, 0);
        let a_find = self.clone();
        let find = text_button("查找", "reader-btn", move || { a_find.reader_find(); });
        tool.pack_start(&find, false, false, 0);
        let a_bm = self.clone();
        let bm = text_button("书签", "reader-btn", move || { a_bm.reader_toggle_bookmark(); });
        tool.pack_start(&bm, false, false, 0);
        let a_cm = self.clone();
        let cm = text_button("评论", "reader-btn", move || { a_cm.toast("本地书源未接入段评，评论数据需要番茄账号接口"); });
        tool.pack_start(&cm, false, false, 0);
        let a_font = self.clone();
        let font = text_button("Aa 排版", "reader-btn", move || { a_font.reader_cycle_font(); });
        tool.pack_start(&font, false, false, 0);
        root.pack_start(&tool, false, false, 0);

        // 正文双页
        let body_ev = EventBox::new();
        body_ev.set_hexpand(true); body_ev.set_vexpand(true);
        let body = GtkBox::new(gtk::Orientation::Horizontal, 0);
        body.set_hexpand(true); body.set_vexpand(true);
        let left = GtkBox::new(gtk::Orientation::Vertical, 0);
        left.set_hexpand(true); left.set_vexpand(true);
        left.set_margin_start(54); left.set_margin_end(34); left.set_margin_top(26); left.set_margin_bottom(10);
        let divider = DrawingArea::new(); divider.set_size_request(1, -1);
        divider.connect_draw(|_, cr| { cr.set_source_rgba(1.0, 1.0, 1.0, 0.10); cr.rectangle(0.0, 30.0, 1.0, 20000.0); cr.fill(); gtk::glib::Propagation::Proceed });
        let right = GtkBox::new(gtk::Orientation::Vertical, 0);
        right.set_hexpand(true); right.set_vexpand(true);
        right.set_margin_start(44); right.set_margin_end(54); right.set_margin_top(26); right.set_margin_bottom(10);
        body.pack_start(&left, true, true, 0);
        body.pack_start(&divider, false, false, 0);
        body.pack_start(&right, true, true, 0);
        body_ev.add(&body);
        let a_click = self.clone();
        body_ev.connect_button_press_event(move |w, ev| {
            if ev.button() == 1 {
                let (x, _) = ev.position();
                let width = w.allocated_width().max(1) as f64;
                if x < width * 0.22 { a_click.reader_turn(-1); }
                else if x > width * 0.58 { a_click.reader_turn(1); }
            }
            gtk::glib::Propagation::Stop
        });
        root.pack_start(&body_ev, true, true, 0);

        // 底部状态栏
        let status = GtkBox::new(gtk::Orientation::Horizontal, 8);
        status.style_context().add_class("reader-status");
        status.set_size_request(-1, 34);
        status.set_margin_start(22); status.set_margin_end(22);
        let status_left = Label::new(Some("")); status_left.set_valign(Align::Center);
        let status_center = Label::new(Some("")); status_center.set_valign(Align::Center); status_center.set_hexpand(true);
        let status_brand = Label::new(Some(if in_wechat { "微信读书 · 本地" } else { "番茄正文" })); status_brand.style_context().add_class("reader-chip"); status_brand.set_valign(Align::Center);
        status.pack_start(&status_left, false, false, 0);
        status.pack_start(&status_center, true, true, 0);
        status.pack_end(&status_brand, false, false, 0);
        root.pack_end(&status, false, false, 0);
        self.content.pack_start(&root, true, true, 0);
        root.show_all();

        let ui = Rc::new(ReaderUi { left, right, status_left, status_center, status_brand, top_title, auto_label });
        self.state.borrow_mut().reader_ui = Some(ui.clone());
        self.render_reader_pages();

        // 自动阅读计时器
        let alive = Rc::new(Cell::new(true));
        self.state.borrow_mut().alive_reader = Some(alive.clone());
        let app = self.clone();
        let ticks = Cell::new(0u32);
        gtk::glib::timeout_add_local(Duration::from_millis(500), move || {
            if !alive.get() { return gtk::glib::ControlFlow::Break; }
            let on = app.state.borrow().page == Page::Reader && app.state.borrow().reader.auto;
            if on {
                ticks.set(ticks.get() + 1);
                if ticks.get() >= 12 { // 每 6 秒自动翻一页
                    ticks.set(0);
                    app.reader_turn(1);
                }
            } else { ticks.set(0); }
            gtk::glib::ControlFlow::Continue
        });
        let _ = accent;
    }

    fn reader_chars_per_page(&self) -> usize {
        let win_w = self.window_width() as f64;
        let win_h = { let h = self.win.allocated_height(); if h > 300 { h as f64 } else { 920.0 } };
        let fs = self.state.borrow().reader.font_size as f64;
        let col_w = ((win_w - 108.0 - 78.0 - 1.0 - 88.0) / 2.0).max(300.0);
        let chars_per_line = ((col_w - 88.0) / (fs * 0.98)).floor().max(14.0);
        let avail_h = (win_h - 92.0 - 160.0).max(320.0);
        let lines = (avail_h / (fs * 1.65)).floor().max(6.0);
        ((chars_per_line * lines * 0.68) as usize).clamp(160, 400)
    }

    fn reader_pages_for(&self, cpp: usize) -> Vec<String> {
        let s = self.state.borrow();
        let Some(book) = s.books.get(s.reader.book_idx) else { return vec![String::new()]; };
        let Some(ch) = book.chapters.get(s.reader.chapter_idx) else { return vec![String::new()]; };
        books::paginate(&ch.content, cpp)
    }

    pub fn render_reader_pages(self: &Rc<Self>) {
        let Some(ui) = self.state.borrow().reader_ui.clone() else { return; };
        let (book, chapter_idx, font_size, in_wechat, spread_req) = {
            let s = self.state.borrow();
            let b = s.books[s.reader.book_idx].clone();
            (b, s.reader.chapter_idx, s.reader.font_size, s.reader.in_wechat, s.reader.spread_idx)
        };
        let accent = if in_wechat { "#1b88ee" } else { "#fa541c" };
        let cpp = self.reader_chars_per_page();
        let pages = books::paginate(&book.chapters[chapter_idx].content, cpp);
        let total = pages.len();
        let spreads = (total + 1) / 2;
        let spread = spread_req.min(spreads.saturating_sub(1));
        self.state.borrow_mut().reader.spread_idx = spread;
        let ch = &book.chapters[chapter_idx];
        ui.top_title.set_text(&format!("{} · {}", ch.title, book.title));

        for c in ui.left.children() { ui.left.remove(&c); }
        for c in ui.right.children() { ui.right.remove(&c); }
        // 左页
        if spread == 0 {
            let meta_top = Label::new(Some(&book.title)); meta_top.style_context().add_class("reader-page-head"); meta_top.set_halign(Align::Start); meta_top.set_xalign(0.0);
            ui.left.pack_start(&meta_top, false, false, 2);
            let ch_no = Label::new(None);
            ch_no.set_markup(&format!("<span foreground='{}' font_weight='bold' size='medium'>第 {} / {} 章</span>", accent, chapter_idx + 1, book.chapters.len()));
            ch_no.set_halign(Align::Start); ch_no.set_xalign(0.0);
            ui.left.pack_start(&ch_no, false, false, 2);
            let title = Label::new(Some(&ch.title)); title.style_context().add_class("reader-chapter-title"); title.set_halign(Align::Start); title.set_xalign(0.0); title.set_line_wrap(true); title.set_max_width_chars(18);
            ui.left.pack_start(&title, false, false, 2);
            let meta = Label::new(Some(&format!("{} · {} · {} 字", book.author, book.category, ch.content.chars().filter(|c| !c.is_whitespace()).count())));
            meta.style_context().add_class("reader-book-meta"); meta.set_halign(Align::Start); meta.set_xalign(0.0);
            ui.left.pack_start(&meta, false, false, 6);
            let underline = DrawingArea::new(); underline.set_size_request(46, 8);
            let ac = accent.to_string();
            underline.connect_draw(move |a, cr| {
                let (r, g, b) = hex_rgb(&ac);
                cr.set_source_rgb(r, g, b);
                widgets::rounded_path(cr, 0.0, 2.0, 40.0, 2.5, 1.2); cr.fill();
                let _ = a; gtk::glib::Propagation::Proceed
            });
            underline.set_halign(Align::Start);
            ui.left.pack_start(&underline, false, false, 4);
        }
        if let Some(lp) = pages.get(spread * 2) { pack_page_text(&ui.left, lp); }
        // 右页
        let head_text = if ch.title.starts_with('第') { ch.title.clone() } else { format!("第{}章 {}", to_cn_num(chapter_idx + 1), ch.title) };
        let head = Label::new(Some(&head_text));
        head.style_context().add_class("reader-page-head"); head.set_halign(Align::End); head.set_xalign(1.0);
        ui.right.pack_start(&head, false, false, 2);
        if spread * 2 + 1 < total { pack_page_text(&ui.right, &pages[spread * 2 + 1]); }
        ui.left.show_all(); ui.right.show_all();

        let p1 = spread * 2 + 1;
        let p2 = (spread * 2 + 2).min(total);
        let pct = ((spread as f64 + 1.0) / spreads as f64 * 100.0).round() as u32;
        ui.status_left.set_text(&format!("第 {} / {} 章 · {}%", chapter_idx + 1, book.chapters.len(), pct.min(100)));
        ui.status_center.set_text(&format!("第 {}–{} / {} 页", p1.min(total), p2, total));
        ui.status_brand.set_text(if in_wechat { "微信读书 · 本地" } else { "番茄正文" });
        let _ = font_size;
    }

    pub fn reader_turn(self: &Rc<Self>, delta: i32) {
        {
            let s = self.state.borrow();
            if s.page != Page::Reader { return; }
        }
        let cpp = self.reader_chars_per_page();
        let (chapter_idx, spread_idx, total_ch, total_pages) = {
            let s = self.state.borrow();
            let book = &s.books[s.reader.book_idx];
            let cur_pages = books::paginate(&book.chapters[s.reader.chapter_idx].content, cpp).len();
            (s.reader.chapter_idx, s.reader.spread_idx, book.chapters.len(), cur_pages)
        };
        let spreads = ((total_pages + 1) / 2).max(1) as i32;
        let mut new_spread = spread_idx as i32 + delta;
        if new_spread < 0 {
            if chapter_idx > 0 {
                let prev_ch = chapter_idx - 1;
                let prev_pages = {
                    let s = self.state.borrow();
                    books::paginate(&s.books[s.reader.book_idx].chapters[prev_ch].content, cpp).len()
                };
                let prev_spreads = ((prev_pages + 1) / 2).max(1);
                { let mut s = self.state.borrow_mut(); s.reader.chapter_idx = prev_ch; s.reader.spread_idx = prev_spreads - 1; }
            } else { self.toast("已经是第一页"); return; }
        } else if new_spread >= spreads {
            if chapter_idx + 1 < total_ch {
                { let mut s = self.state.borrow_mut(); s.reader.chapter_idx += 1; s.reader.spread_idx = 0; }
            } else {
                self.toast("已经是最后一页"); return;
            }
        } else {
            self.state.borrow_mut().reader.spread_idx = new_spread as usize;
        }
        self.render_reader_pages();
    }

    fn reader_toggle_auto(self: &Rc<Self>) {
        let on = { let mut s = self.state.borrow_mut(); s.reader.auto = !s.reader.auto; s.reader.auto };
        if let Some(ui) = self.state.borrow().reader_ui.clone() { ui.auto_label.set_text(if on { "自动阅读中…" } else { "自动阅读" }); }
        self.toast(if on { "已开启自动阅读：每 6 秒翻一页" } else { "已暂停自动阅读" });
    }

    fn reader_cycle_font(self: &Rc<Self>) {
        let (old_fs, old_spread) = { let s = self.state.borrow(); (s.reader.font_size, s.reader.spread_idx) };
        let new_fs = match old_fs { 17 => 19, 19 => 21, 21 => 23, _ => 17 };
        let cpp_old = self.reader_chars_per_page();
        let pages_old = self.reader_pages_for(cpp_old);
        let old_total = pages_old.len().max(1);
        let progress = ((old_spread * 2 + 1) as f64 / old_total as f64).clamp(0.0, 1.0);
        { let mut s = self.state.borrow_mut(); s.reader.font_size = new_fs; s.reader.spread_idx = 0; }
        let cpp_new = self.reader_chars_per_page();
        let pages_new = self.reader_pages_for(cpp_new);
        let new_spreads = ((pages_new.len() + 1) / 2).max(1);
        self.state.borrow_mut().reader.spread_idx = ((progress * new_spreads as f64).floor() as usize).min(new_spreads - 1);
        self.render_reader_pages();
        self.toast(&format!("字号 {} px · 双页排版", new_fs));
    }

    fn reader_toggle_bookmark(self: &Rc<Self>) {
        let msg = {
            let mut s = self.state.borrow_mut();
            let cur = (s.reader.book_idx, s.reader.chapter_idx, s.reader.spread_idx);
            if s.reader.bookmark == Some(cur) { s.reader.bookmark = None; "已移除书签".to_string() }
            else { s.reader.bookmark = Some(cur); format!("已添加书签：第 {} 章 · 第 {} 页", cur.1 + 1, cur.2 * 2 + 1) }
        };
        self.toast(&msg);
    }

    fn reader_catalog(self: &Rc<Self>) {
        let (book, cur) = { let s = self.state.borrow(); (s.books[s.reader.book_idx].clone(), s.reader.chapter_idx) };
        let dlg = Dialog::with_buttons(Some(&format!("目录 · {}（{} 章）", book.title, book.chapters.len())), Some(&self.win), gtk::DialogFlags::MODAL, &[("关闭", gtk::ResponseType::Close)]);
        dlg.set_default_size(460, 540);
        let area = dlg.content_area();
        let scroll = ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
        scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic); scroll.set_vexpand(true);
        let list = GtkBox::new(gtk::Orientation::Vertical, 4);
        list.set_margin_start(18); list.set_margin_end(18); list.set_margin_top(14); list.set_margin_bottom(14);
        let dc = dlg.clone();
        for (i, ch) in book.chapters.iter().enumerate() {
            let btn = Button::new(); btn.style_context().add_class("ep-btn"); btn.set_focus_on_click(false);
            let row = GtkBox::new(gtk::Orientation::Horizontal, 10);
            let idx = Label::new(Some(&format!("{:02}", i + 1))); idx.style_context().add_class("song-index"); idx.set_valign(Align::Center);
            let t = Label::new(Some(&ch.title)); t.style_context().add_class("song-title"); t.set_halign(Align::Start); t.set_hexpand(true);
            let wc = Label::new(Some(&format!("{} 字", ch.content.chars().count()))); wc.style_context().add_class("faint"); wc.set_valign(Align::Center);
            row.pack_start(&idx, false, false, 0); row.pack_start(&t, true, true, 0); row.pack_end(&wc, false, false, 0);
            btn.add(&row);
            if i == cur { btn.style_context().add_class("active"); }
            let app = self.clone(); let dc2 = dc.clone();
            btn.connect_clicked(move |_| { dc2.close(); { let mut s = app.state.borrow_mut(); s.reader.chapter_idx = i; s.reader.spread_idx = 0; } app.render_reader_pages(); });
            list.pack_start(&btn, false, false, 0);
        }
        scroll.add(&list); area.pack_start(&scroll, true, true, 0);
        dlg.show_all();
        let d2 = dlg.clone(); dlg.connect_response(move |_, _| { d2.close(); });
    }

    fn reader_find(self: &Rc<Self>) {
        let dlg = Dialog::with_buttons(Some("查找 · 当前章节"), Some(&self.win), gtk::DialogFlags::MODAL, &[("取消", gtk::ResponseType::Cancel), ("查找", gtk::ResponseType::Ok)]);
        dlg.set_default_size(420, -1);
        let area = dlg.content_area();
        let boxv = GtkBox::new(gtk::Orientation::Vertical, 8);
        boxv.set_margin_start(20); boxv.set_margin_end(20); boxv.set_margin_top(16); boxv.set_margin_bottom(12);
        let l = Label::new(Some("输入要查找的关键词：")); l.set_halign(Align::Start); l.style_context().add_class("detail-desc");
        let entry = Entry::new(); entry.set_placeholder_text(Some("例如：雨、桥、名字…"));
        boxv.pack_start(&l, false, false, 0); boxv.pack_start(&entry, false, false, 0);
        area.pack_start(&boxv, true, true, 0);
        dlg.show_all();
        let app = self.clone();
        dlg.connect_response(move |d, resp| {
            if resp == gtk::ResponseType::Ok {
                let q = entry.text().trim().to_string();
                d.close();
                if q.is_empty() { return; }
                let (book, ci) = { let s = app.state.borrow(); (s.books[s.reader.book_idx].clone(), s.reader.chapter_idx) };
                let content = &book.chapters[ci].content;
                match content.find(&q) {
                    Some(byte_idx) => {
                        let char_idx = content[..byte_idx].chars().count();
                        let cpp = app.reader_chars_per_page();
                        let pages = books::paginate(content, cpp);
                        let mut acc = 0usize; let mut page_i = 0usize;
                        for (i, p) in pages.iter().enumerate() { let n = p.chars().count(); if char_idx < acc + n { page_i = i; break; } acc += n; }
                        app.state.borrow_mut().reader.spread_idx = page_i / 2;
                        app.render_reader_pages();
                        app.toast(&format!("已定位到第 {} 页", page_i + 1));
                    }
                    None => app.toast(&format!("本章未找到 “{}”", q)),
                }
            } else { d.close(); }
        });
    }

    fn reader_listen(self: &Rc<Self>) {
        let (book, ci, spread) = { let s = self.state.borrow(); (s.books[s.reader.book_idx].clone(), s.reader.chapter_idx, s.reader.spread_idx) };
        let cpp = self.reader_chars_per_page();
        let pages = books::paginate(&book.chapters[ci].content, cpp);
        let mut text = String::new();
        if spread * 2 < pages.len() { text.push_str(&pages[spread * 2]); }
        if spread * 2 + 1 < pages.len() { text.push_str(&pages[spread * 2 + 1]); }
        match std::process::Command::new("spd-say").arg("-l").arg("zh").arg(&text).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn() {
            Ok(_) => self.toast("已开始朗读本页（系统 spd-say）"),
            Err(_) => self.toast("未找到 spd-say，可安装 speech-dispatcher 以启用听书"),
        }
    }
}

fn pack_page_text(container: &GtkBox, page: &str) {
    for (i, para) in page.split('\n').enumerate() {
        let p = para.trim();
        if p.is_empty() { continue; }
        let body = if i == 0 && page.starts_with('\u{3000}') { p.to_string() } else { format!("　　{}", p) };
        let l = Label::new(Some(&body));
        l.style_context().add_class("reader-page-text");
        l.set_halign(Align::Start); l.set_xalign(0.0);
        l.set_line_wrap(true); l.set_line_wrap_mode(gtk::pango::WrapMode::WordChar);
        l.set_margin_bottom(14);
        container.pack_start(&l, false, false, 0);
    }
}

fn hex_rgb(hex: &str) -> (f64, f64, f64) {
    let h = hex.trim_start_matches('#');
    let r = u8::from_str_radix(h.get(0..2).unwrap_or("ff"), 16).unwrap_or(255) as f64 / 255.0;
    let g = u8::from_str_radix(h.get(2..4).unwrap_or("ffff").get(0..2).unwrap_or("ff"), 16).unwrap_or(255) as f64 / 255.0;
    let b = u8::from_str_radix(h.get(4..6).unwrap_or("ff"), 16).unwrap_or(255) as f64 / 255.0;
    (r, g, b)
}

fn to_cn_num(n: usize) -> String {
    let d = ["零", "一", "二", "三", "四", "五", "六", "七", "八", "九", "十"];
    if n <= 10 { d[n].to_string() }
    else if n < 20 { format!("十{}", d[n - 10]) }
    else if n < 100 { let t = n / 10; let o = n % 10; if o == 0 { format!("{}十", d[t]) } else { format!("{}十{}", d[t], d[o]) } }
    else { n.to_string() }
}
