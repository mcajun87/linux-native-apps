//! RSS & BMF 页面：BMF 工作台（番剧订阅/资源/本地目录）与 AniBT / Mikan / Comicat / Anime Garden 四个资源源。
use crate::app::*;
use crate::model::*;
use crate::net;
use gtk::prelude::*;
use std::rc::Rc;

fn tv_box(text: &str) -> gtk::ScrolledWindow {
    let tv = gtk::TextView::new();
    tv.buffer().unwrap().set_text(text);
    tv.set_wrap_mode(gtk::WrapMode::WordChar);
    tv.set_left_margin(6); tv.set_right_margin(6); tv.set_top_margin(4); tv.set_bottom_margin(4);
    let sw = gtk::ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
    sw.set_policy(gtk::PolicyType::Automatic, gtk::PolicyType::Automatic);
    sw.set_size_request(-1, 92);
    sw.add(&tv);
    sw
}

impl App {
    pub fn copy_clipboard(&self, text: &str, what: &str) {
        let cb = gtk::Clipboard::get(&gtk::gdk::SELECTION_CLIPBOARD); cb.set_text(text); self.toast(&format!("{what}已复制到剪贴板"));
    }

    /// 调用本机外部播放器（ffplay / mpv）播放本地文件，并写入播放记录。
    pub fn play_local(self: &Rc<Self>, subject_id: i64, subject_title: &str, cover: &str, ep: i64, file: &str) {
        if !std::path::Path::new(file).exists() { self.toast("文件不存在或已被移动"); return; }
        let player = self.state.borrow().settings.player.clone();
        match net::spawn_player(&player, file) {
            Ok(_) => {
                {
                    let mut st = self.state.borrow_mut();
                    let now = chrono::Local::now().format("%Y-%m-%d %H:%M").to_string();
                    let name = std::path::Path::new(file).file_name().and_then(|s| s.to_str()).unwrap_or(file).to_string();
                    st.add_history(PlayRecord { subject_id, subject_title: subject_title.to_string(), cover: cover.to_string(), ep, file: file.to_string(), title: name, updated_at: now });
                    st.save();
                }
                self.toast(&format!("已调用本机播放器 {} 播放：{}", if player == "mpv" { "mpv" } else { "ffplay" }, std::path::Path::new(file).file_name().and_then(|s| s.to_str()).unwrap_or(file)));
                if matches!(*self.page.borrow(), Page::Playback) { self.render(); }
            }
            Err(e) => self.toast(&e),
        }
    }

    pub fn render_rss(self: &Rc<Self>) {
        let tab = self.ui.borrow().rss_tab.clone();
        let header = self.page_header("RSS & BMF", "多站点资源订阅与搜索：BMF 工作台 · AniBT · Mikan · Comicat · Anime Garden");
        self.content.pack_start(&header, false, false, 0);
        let tabs = hbox(4);
        for (id, label) in [("bmf", "BMF 工作台"), ("anibt", "AniBT"), ("mikan", "Mikan"), ("comicat", "Comicat"), ("animegarden", "Anime Garden")] {
            let b = btn(label, if tab == id { "tab tab-active" } else { "tab" });
            let a = self.clone(); let id2 = id.to_string();
            b.connect_clicked(move |_| a.select_rss_tab(&id2));
            tabs.pack_start(&b, false, false, 0);
        }
        self.content.pack_start(&tabs, false, false, 0);
        self.content.pack_start(&divider(), false, false, 0);
        match tab.as_str() {
            "bmf" => self.render_bmf_body(),
            "animegarden" => self.render_ag_body(),
            _ => self.render_feed_body(),
        }
    }

    pub fn select_rss_tab(self: &Rc<Self>, tab: &str) {
        {
            let mut ui = self.ui.borrow_mut();
            ui.rss_tab = tab.to_string();
            ui.rss_query.clear();
            ui.rss_data.clear(); ui.rss_err.clear(); ui.rss_loaded_tab.clear(); ui.rss_base.clear();
            ui.ag_data.clear(); ui.ag_err.clear(); ui.ag_page = 1; ui.ag_pages = 1;
            ui.bmf_err.clear();
            ui.rss_auto_loaded = true;
        }
        self.render();
        if tab == "bmf" { self.load_bmf(); }
        else if tab == "animegarden" { self.load_ag(1); }
        else { self.load_rss_current(); }
    }

    pub fn load_rss_current(self: &Rc<Self>) {
        let (tab, query, cat, settings) = {
            let mut ui = self.ui.borrow_mut();
            ui.rss_token += 1; ui.rss_loading = true; ui.rss_err.clear(); ui.rss_loaded_tab.clear();
            (ui.rss_tab.clone(), ui.rss_query.clone(), ui.comicat_cat.clone(), self.state.borrow().settings.clone())
        };
        if matches!(*self.page.borrow(), Page::Rss) { self.render(); }
        let token = self.ui.borrow().rss_token;
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let (res, base) = match tab.as_str() {
                "anibt" => (net::anibt_feed(&query), "anibt.net".to_string()),
                "mikan" => match net::mikan_feed(&settings, if query.trim().is_empty() { None } else { Some(query.as_str()) }) {
                    Ok((items, base)) => (Ok(items), base), Err(e) => (Err(e), String::new()),
                },
                "comicat" => (net::comicat_feed(&cat, &query), "comicat.org".to_string()),
                _ => (Ok(Vec::new()), String::new()),
            };
            let _ = tx.send(UiMsg::Rss { token, tab, res, base });
        });
    }

    pub fn load_ag(self: &Rc<Self>, page: u32) {
        let token = { let mut ui = self.ui.borrow_mut(); ui.ag_token += 1; ui.ag_loading = true; ui.ag_err.clear(); ui.ag_token };
        if matches!(*self.page.borrow(), Page::Rss) { self.render(); }
        let q = self.ui.borrow().rss_query.clone();
        let tx = self.tx.clone();
        std::thread::spawn(move || { let res = net::animegarden_search(&q, page); let _ = tx.send(UiMsg::Ag { token, page, res }); });
    }

    pub fn load_bmf(self: &Rc<Self>) {
        let subs: Vec<BmfSub> = self.state.borrow().subscriptions.iter().filter(|s| s.enabled).cloned().collect();
        {
            let mut ui = self.ui.borrow_mut();
            ui.bmf_loading = !subs.is_empty(); ui.bmf_err.clear();
        }
        if matches!(*self.page.borrow(), Page::Rss) { self.render(); }
        if subs.is_empty() {
            // 没有启用订阅时仍加载已有缓存，不发请求
            self.ui.borrow_mut().bmf_loading = false;
            return;
        }
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let mut handles = Vec::new();
            for sub in subs {
                let url = sub.rss_urls.first().cloned().unwrap_or_default();
                let id = sub.id; let tx2 = tx.clone();
                handles.push(std::thread::spawn(move || {
                    let res = net::fetch_rss_url(&url);
                    let _ = tx2.send(UiMsg::BmfSub { id, res });
                }));
            }
            for h in handles { let _ = h.join(); }
            let _ = tx.send(UiMsg::BmfDone);
        });
    }

    fn start_http_download_ui(self: &Rc<Self>, title: &str, url: &str, kind: &str, filename: &str) {
        if kind != "http" && url.starts_with("magnet:") {
            self.copy_clipboard(url, "磁力链接");
            self.toast("磁力链接已复制：请使用外部 BT 客户端（qBittorrent / Transmission）打开下载");
            return;
        }
        self.start_download(title, url, kind, filename);
    }

    // ---------------- BMF 工作台 ----------------

    fn render_bmf_body(self: &Rc<Self>) {
        let (loading, err, query) = { let ui = self.ui.borrow(); (ui.bmf_loading, ui.bmf_err.clone(), ui.rss_query.clone()) };
        let subs: Vec<BmfSub> = self.state.borrow().subscriptions.clone();
        let total = subs.len();
        let bar = hbox(8);
        let search_e = entry(&query, "筛选订阅标题", "input entry-small");
        search_e.set_size_request(220, -1); search_e.set_hexpand(false);
        {
            let a1 = self.clone(); let a2 = self.clone(); let e2 = search_e.clone();
            search_e.connect_changed(move |_| { a1.ui.borrow_mut().rss_query = e2.text().to_string(); });
            search_e.connect_activate(move |_| { a2.render(); });
        }
        bar.pack_start(&lbl(&format!("BMF 工作台 · 共 {} 个订阅", total), "caption"), false, false, 0);
        bar.pack_start(&spacer(), true, true, 0);
        bar.pack_end(&search_e, false, false, 0);
        let refresh = btn("↻ 刷新全部资源", "btn-soft"); { let a = self.clone(); refresh.connect_clicked(move |_| a.load_bmf()); }
        bar.pack_end(&refresh, false, false, 0);
        let add = btn("＋ 添加订阅", "btn-primary"); { let a = self.clone(); add.connect_clicked(move |_| a.add_bmf_dialog()); }
        bar.pack_end(&add, false, false, 0);
        self.content.pack_start(&bar, false, false, 0);
        if loading { let l = lbl("正在检查订阅 RSS 更新并拉取最新资源…", "muted"); self.content.pack_start(&l, false, false, 0); }
        if !err.is_empty() { let e = &err; let eb = vbox(0); eb.style_context().add_class("banner-error"); eb.pack_start(&lbl(&e, ""), false, false, 0); self.content.pack_start(&eb, false, false, 0); }
        if subs.is_empty() {
            let boxw = vbox(8); boxw.set_margin_top(26);
            let t = lbl("BMF 工作台还没有订阅", "empty-title"); t.set_xalign(0.5); boxw.pack_start(&t, false, false, 0);
            let s = lbl("在番剧详情页点击「加入 BMF 工作台」，或点右上角「添加订阅」并填写 RSS 地址与本地目录。", "muted"); s.set_xalign(0.5); s.set_line_wrap(true); s.set_max_width_chars(64); boxw.pack_start(&s, false, false, 0);
            let add = btn("＋ 添加第一个订阅", "btn-primary"); add.set_halign(gtk::Align::Center); { let a = self.clone(); add.connect_clicked(move |_| a.add_bmf_dialog()); }
            boxw.pack_start(&add, false, false, 0);
            self.content.pack_start(&boxw, false, false, 0);
            return;
        }
        let ui_bmf = self.ui.borrow().bmf_items.clone();
        let mut shown = 0;
        for sub in subs {
            if !query.trim().is_empty() && !sub.title.to_lowercase().contains(&query.to_lowercase()) { continue; }
            shown += 1;
            let card = vbox(8); card.style_context().add_class("card");
            let top = hbox(12);
            top.pack_start(&self.cover_image(&sub.cover, 66, 92), false, false, 0);
            let info = vbox(4); info.set_hexpand(true);
            info.pack_start(&lbl(&sub.title, "subtitle"), false, false, 0);
            let mut meta_bits = Vec::new();
            if sub.subject_id > 0 { meta_bits.push(format!("Bangumi #{}", sub.subject_id)); }
            meta_bits.push(format!("RSS {} 条", sub.rss_urls.len()));
            if !sub.last_fetch.is_empty() { meta_bits.push(format!("上次检查 {}", sub.last_fetch)); } else { meta_bits.push("尚未检查更新".into()); }
            info.pack_start(&lbl(&meta_bits.join(" · "), "caption"), false, false, 0);
            let dirl = lbl(&format!("本地目录：{}", sub.local_dir), "muted"); dirl.set_ellipsize(gtk::pango::EllipsizeMode::Middle); dirl.set_selectable(true);
            info.pack_start(&dirl, false, false, 0);
            let rss_l = lbl(&format!("RSS：{}", sub.rss_urls.first().cloned().unwrap_or_else(|| "（未填写）".into())), "dim");
            rss_l.set_ellipsize(gtk::pango::EllipsizeMode::Middle); rss_l.set_selectable(true);
            info.pack_start(&rss_l, false, false, 0);
            top.pack_start(&info, true, true, 0);
            let acts = vbox(5);
            let b1 = btn("↻ 检查更新", "btn-soft");
            { let a = self.clone(); let sid = sub.id; let url = sub.rss_urls.first().cloned().unwrap_or_default(); b1.connect_clicked(move |_| {
                let tx = a.tx.clone(); let url = url.clone();
                std::thread::spawn(move || { let res = net::fetch_rss_url(&url); let _ = tx.send(UiMsg::BmfSub { id: sid, res }); });
                a.toast("正在检查订阅 RSS…");
            }); }
            let b2 = btn("✎ 编辑", "btn");
            { let a = self.clone(); let sid = sub.id; b2.connect_clicked(move |_| a.edit_bmf_dialog(sid)); }
            let b3 = btn("🗑 删除", "btn-danger");
            { let a = self.clone(); let sid = sub.id; b3.connect_clicked(move |_| {
                a.state.borrow_mut().subscriptions.retain(|s| s.id != sid);
                a.state.borrow().save();
                a.ui.borrow_mut().bmf_items.remove(&sid);
                a.toast("订阅已删除");
                a.render();
            }); }
            acts.pack_start(&b1, false, false, 0); acts.pack_start(&b2, false, false, 0); acts.pack_start(&b3, false, false, 0);
            top.pack_end(&acts, false, false, 0);
            card.pack_start(&top, false, false, 0);
            // 最新资源
            let items = ui_bmf.get(&sub.id).cloned().filter(|v| !v.is_empty()).unwrap_or_else(|| sub.latest.clone());
            let res_head = hbox(8);
            res_head.pack_start(&lbl(&format!("最新资源（{}）", items.len()), "h3"), false, false, 0);
            res_head.pack_start(&spacer(), true, true, 0);
            let bsub = btn("查看条目详情", "btn-ghost");
            { let a = self.clone(); let sid = sub.subject_id; bsub.set_visible(sid > 0); bsub.connect_clicked(move |_| a.open_detail(sid)); }
            res_head.pack_end(&bsub, false, false, 0);
            card.pack_start(&res_head, false, false, 0);
            if items.is_empty() {
                card.pack_start(&lbl("暂无缓存资源，点击「检查更新」拉取该订阅的 RSS 条目。", "muted"), false, false, 0);
            } else {
                for it in items.iter().take(5) {
                    let row = self.rss_item_row(it, false);
                    card.pack_start(&row, false, false, 0);
                }
                if items.len() > 5 { card.pack_start(&lbl(&format!("… 其余 {} 条资源已保存在订阅状态中", items.len() - 5), "dim"), false, false, 0); }
            }
            // 本地文件
            let local = scan_local_videos(&sub.local_dir);
            let lh = hbox(8);
            lh.pack_start(&lbl(&format!("本地文件（{}）", local.len()), "h3"), false, false, 0);
            lh.pack_start(&spacer(), true, true, 0);
            let bdir = btn("打开目录", "btn-ghost");
            { let d = sub.local_dir.clone(); bdir.connect_clicked(move |_| {
                let _ = std::fs::create_dir_all(&d);
                let _ = net::open_path(&d);
            }); }
            lh.pack_end(&bdir, false, false, 0);
            card.pack_start(&lh, false, false, 0);
            if local.is_empty() {
                card.pack_start(&lbl("目录中暂无视频文件（支持 mkv / mp4 / avi / webm / mov / ts / flv / m4v，递归三层扫描）。", "muted"), false, false, 0);
            } else {
                for f in local.iter().take(6) {
                    let row = hbox(8); row.style_context().add_class("row-card");
                    let fname = f.file_name().and_then(|s| s.to_str()).unwrap_or("").to_string();
                    let fl = lbl(&fname, "rss-title"); fl.set_hexpand(true); fl.set_ellipsize(gtk::pango::EllipsizeMode::Middle);
                    row.pack_start(&fl, true, true, 0);
                    let epno = episode_number_from_name(&fname);
                    let bp = btn("▶ 播放", "btn-soft");
                    { let a = self.clone(); let path = f.to_string_lossy().to_string(); let t = sub.title.clone(); let c = sub.cover.clone(); let sid = sub.subject_id; bp.connect_clicked(move |_| a.play_local(sid, &t, &c, epno, &path)); }
                    row.pack_end(&bp, false, false, 0);
                    card.pack_start(&row, false, false, 0);
                }
            }
            self.content.pack_start(&card, false, false, 0);
        }
        if shown == 0 { let l = lbl("没有匹配当前筛选的订阅", "muted"); self.content.pack_start(&l, false, false, 0); }
    }

    fn add_bmf_dialog(self: &Rc<Self>) {
        let dlg = gtk::Dialog::with_buttons(Some("添加 BMF 订阅"), Some(&self.window),
            gtk::DialogFlags::MODAL | gtk::DialogFlags::DESTROY_WITH_PARENT,
            &[("取消", gtk::ResponseType::Cancel), ("保存", gtk::ResponseType::Accept)]);
        dlg.set_default_size(560, 460);
        let area = dlg.content_area();
        let form = vbox(8);
        form.set_margin_start(14); form.set_margin_end(14); form.set_margin_top(12); form.set_margin_bottom(12);
        form.pack_start(&lbl("番剧标题（必填）", "caption"), false, false, 0);
        let title_e = entry("", "例如：葬送的芙莉莲", "input");
        form.pack_start(&title_e, false, false, 0);
        form.pack_start(&lbl("Bangumi 条目 ID（可选，便于关联条目详情）", "caption"), false, false, 0);
        let sid_e = entry("", "例如：400602", "input");
        form.pack_start(&sid_e, false, false, 0);
        form.pack_start(&lbl("封面图 URL（可选）", "caption"), false, false, 0);
        let cover_e = entry("", "https://…", "input");
        form.pack_start(&cover_e, false, false, 0);
        form.pack_start(&lbl("RSS 地址（每行一个，支持 AniBT / Mikan / Comicat 或任意标准 RSS）", "caption"), false, false, 0);
        let urls_tv = tv_box("");
        form.pack_start(&urls_tv, false, false, 0);
        form.pack_start(&lbl("本地目录（扫描其中的视频文件，默认数据目录/downloads/标题）", "caption"), false, false, 0);
        let dir_e = entry("", "留空则使用默认目录", "input");
        form.pack_start(&dir_e, false, false, 0);
        area.pack_start(&form, true, true, 0);
        dlg.show_all();
        let a = self.clone();
        let title_e2 = title_e.clone(); let sid_e2 = sid_e.clone(); let cover_e2 = cover_e.clone();
        let urls_buf = urls_tv.children().first().and_then(|w| w.clone().downcast::<gtk::Viewport>().ok()).and_then(|vp| vp.children().first().cloned()).and_then(|w| w.downcast::<gtk::TextView>().ok()).map(|tv| tv.buffer().unwrap());
        let dir_e2 = dir_e.clone();
        dlg.connect_response(move |dlg, resp| {
            if resp == gtk::ResponseType::Accept {
                let title = title_e2.text().to_string().trim().to_string();
                if title.is_empty() { a.toast("请填写番剧标题"); return; }
                let urls: Vec<String> = urls_buf.as_ref().map(|b| { let (s, e) = b.bounds(); b.text(&s, &e, false).map(|g| g.to_string()).unwrap_or_default() }).unwrap_or_default()
                    .lines().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
                let urls = if urls.is_empty() { vec![format!("https://anibt.net/rss/magnets.xml?q={}", title)] } else { urls };
                let sid: i64 = sid_e2.text().to_string().trim().parse().unwrap_or(0);
                let dir = dir_e2.text().to_string().trim().to_string();
                let local_dir = if dir.is_empty() { downloads_dir().join(sanitize_name(&title)).to_string_lossy().to_string() } else { dir };
                let id = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(1);
                a.state.borrow_mut().subscriptions.push(BmfSub { id, subject_id: sid, title: title.clone(), cover: cover_e2.text().to_string().trim().to_string(), rss_urls: urls, local_dir, enabled: true, last_fetch: String::new(), latest: Vec::new() });
                a.state.borrow().save();
                dlg.close();
                a.toast(&format!("已添加订阅：《{title}》"));
                a.render();
                a.load_bmf();
            } else { dlg.close(); }
        });
    }

    fn edit_bmf_dialog(self: &Rc<Self>, sub_id: u64) {
        let Some(sub) = self.state.borrow().subscriptions.iter().find(|s| s.id == sub_id).cloned() else { return; };
        let dlg = gtk::Dialog::with_buttons(Some("编辑 BMF 订阅"), Some(&self.window),
            gtk::DialogFlags::MODAL | gtk::DialogFlags::DESTROY_WITH_PARENT,
            &[("取消", gtk::ResponseType::Cancel), ("保存", gtk::ResponseType::Accept)]);
        dlg.set_default_size(560, 470);
        let form = vbox(8);
        form.set_margin_start(14); form.set_margin_end(14); form.set_margin_top(12); form.set_margin_bottom(12);
        form.pack_start(&lbl("番剧标题", "caption"), false, false, 0);
        let title_e = entry(&sub.title, "", "input"); form.pack_start(&title_e, false, false, 0);
        form.pack_start(&lbl("Bangumi 条目 ID", "caption"), false, false, 0);
        let sid_e = entry(&if sub.subject_id > 0 { sub.subject_id.to_string() } else { String::new() }, "", "input"); form.pack_start(&sid_e, false, false, 0);
        form.pack_start(&lbl("封面 URL", "caption"), false, false, 0);
        let cover_e = entry(&sub.cover, "", "input"); form.pack_start(&cover_e, false, false, 0);
        form.pack_start(&lbl("RSS 地址（每行一个）", "caption"), false, false, 0);
        let urls_tv = tv_box(&sub.rss_urls.join("\n")); form.pack_start(&urls_tv, false, false, 0);
        form.pack_start(&lbl("本地目录", "caption"), false, false, 0);
        let dir_e = entry(&sub.local_dir, "", "input"); form.pack_start(&dir_e, false, false, 0);
        let en = gtk::CheckButton::with_label("启用自动资源检查"); en.set_active(sub.enabled); form.pack_start(&en, false, false, 0);
        dlg.content_area().pack_start(&form, true, true, 0);
        dlg.show_all();
        let a = self.clone();
        let title_e2 = title_e.clone(); let sid_e2 = sid_e.clone(); let cover_e2 = cover_e.clone();
        let urls_buf = urls_tv.children().first().and_then(|w| w.clone().downcast::<gtk::Viewport>().ok()).and_then(|vp| vp.children().first().cloned()).and_then(|w| w.downcast::<gtk::TextView>().ok()).map(|tv| tv.buffer().unwrap());
        let dir_e2 = dir_e.clone(); let en2 = en.clone();
        dlg.connect_response(move |dlg, resp| {
            if resp == gtk::ResponseType::Accept {
                {
                    let mut st = a.state.borrow_mut();
                    if let Some(s) = st.subscriptions.iter_mut().find(|s| s.id == sub_id) {
                        s.title = title_e2.text().to_string().trim().to_string();
                        s.subject_id = sid_e2.text().to_string().trim().parse().unwrap_or(0);
                        s.cover = cover_e2.text().to_string().trim().to_string();
                        let urls: Vec<String> = urls_buf.as_ref().map(|b| { let (st2, e) = b.bounds(); b.text(&st2, &e, false).map(|g| g.to_string()).unwrap_or_default() }).unwrap_or_default().lines().map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect();
                        s.rss_urls = urls;
                        s.local_dir = dir_e2.text().to_string().trim().to_string();
                        s.enabled = en2.is_active();
                    }
                    st.save();
                }
                dlg.close();
                a.toast("订阅已保存");
                a.render();
                a.load_bmf();
            } else { dlg.close(); }
        });
    }

    // ---------------- 资源源页面 ----------------

    fn render_feed_body(self: &Rc<Self>) {
        let (tab, query, cat, loading, err, items, base, loaded_tab, cat_opt, settings) = {
            let ui = self.ui.borrow();
            let st = self.state.borrow();
            (ui.rss_tab.clone(), ui.rss_query.clone(), ui.comicat_cat.clone(), ui.rss_loading, ui.rss_err.clone(),
             ui.rss_data.clone(), ui.rss_base.clone(), ui.rss_loaded_tab.clone(), ui.comicat_cat.clone(), st.settings.clone())
        };
        let (source_name, placeholder, note): (&str, &str, String) = match tab.as_str() {
            "anibt" => ("AniBT 磁力 RSS", "搜索 AniBT 资源（标题关键词，留空显示最新）", "https://anibt.net/rss/magnets.xml · 默认 CHS + CHT 语言 · 支持 q 查询".to_string()),
            "mikan" => ("Mikan 资源搜索", "搜索 Mikan 番剧 / 字幕组 / 标题", format!("Mikan 镜像（配置 {}，不可用时自动回退 mikanime.tv / mikanani.me）", settings.mikan_base)),
            _ => ("Comicat RSS 分类", "搜索 Comicat 资源（留空按分类浏览）", "https://www.comicat.org · 分类 RSS 与站内搜索 /rss-关键词.xml".to_string()),
        };
        let bar = hbox(8);
        let qe = entry(&query, placeholder, "input");
        let search = btn("⌕ 搜索", "btn-primary");
        let refresh = btn("↻ 刷新", "btn-soft");
        bar.pack_start(&qe, true, true, 0);
        bar.pack_start(&search, false, false, 0);
        bar.pack_start(&refresh, false, false, 0);
        self.content.pack_start(&bar, false, false, 0);
        if tab == "comicat" {
            let crow = hbox(6);
            crow.pack_start(&lbl("分类", "caption"), false, false, 4);
            for c in ["全部", "动画", "Raw", "OVA / 剧场版", "合集"] {
                let b = btn(c, if cat == c { "seg seg-active" } else { "seg" });
                let a = self.clone(); let c2 = c.to_string();
                b.connect_clicked(move |_| {
                    { let mut ui = a.ui.borrow_mut(); ui.comicat_cat = c2.clone(); ui.rss_loaded_tab.clear(); }
                    a.render(); a.load_rss_current();
                });
                crow.pack_start(&b, false, false, 0);
            }
            self.content.pack_start(&crow, false, false, 0);
        }
        {
            let a = self.clone(); let qe2 = qe.clone(); let tab2 = tab.clone();
            let run = move || {
                a.ui.borrow_mut().rss_query = qe2.text().to_string();
                let _ = &tab2;
                a.load_rss_current();
            };
            let run2 = run.clone(); search.connect_clicked(move |_| run2());
            qe.connect_activate(move |_| run());
            let a2 = self.clone(); let q2 = qe.clone();
            refresh.connect_clicked(move |_| { a2.ui.borrow_mut().rss_query = q2.text().to_string(); a2.load_rss_current(); });
        }
        let mut info = format!("{source_name} · {note}");
        if !base.is_empty() { info.push_str(&format!(" · 当前源 {base}")); }
        self.content.pack_start(&lbl(&info, "dim"), false, false, 0);
        if loading {
            let l = lbl(&format!("正在获取 {source_name}…"), "subtitle"); l.set_xalign(0.5); l.set_margin_top(36);
            self.content.pack_start(&l, false, false, 0);
        }
        if !err.is_empty() { let e = &err;
            let eb = vbox(4); eb.style_context().add_class("banner-error");
            eb.pack_start(&lbl(&format!("资源获取失败：{e}"), ""), false, false, 0);
            let retry = btn("重试", "btn-soft"); { let a = self.clone(); retry.connect_clicked(move |_| a.load_rss_current()); }
            eb.pack_start(&retry, false, false, 0);
            self.content.pack_start(&eb, false, false, 0);
        }
        if !loading && err.is_empty() && items.is_empty() && loaded_tab == tab {
            let l = lbl("没有获取到资源条目，试试更换关键词或切换资源源。", "muted"); l.set_margin_top(24);
            self.content.pack_start(&l, false, false, 0);
        }
        if !items.is_empty() {
            let head = hbox(8);
            head.pack_start(&lbl(&format!("共 {} 条资源 {}", items.len(), if query.trim().is_empty() { "" } else { "（搜索结果）" }), "caption"), false, false, 0);
            head.pack_start(&spacer(), true, true, 0);
            if loading { head.pack_end(&lbl("正在刷新…", "muted"), false, false, 0); }
            self.content.pack_start(&head, false, false, 0);
            for it in items.iter() {
                let row = self.rss_item_row(it, true);
                self.content.pack_start(&row, false, false, 0);
            }
        }
    }

    pub fn rss_item_row(self: &Rc<Self>, it: &RssItem, show_source: bool) -> gtk::Box {
        let card = vbox(5); card.style_context().add_class("row-card");
        let title = if it.title.trim().is_empty() { "（无标题资源）".to_string() } else { strip_newlines(&strip_html(&it.title)) };
        let tl = lbl(&title, "rss-title");
        tl.set_line_wrap(true);
        card.pack_start(&tl, false, false, 0);
        let meta = hbox(6);
        if show_source && !it.source.is_empty() { meta.pack_start(&badge(&it.source, "badge badge-src"), false, false, 0); }
        if !it.group_name.is_empty() { meta.pack_start(&badge(&format!("字幕组 {}", it.group_name), "badge badge-ghost"), false, false, 0); }
        if !it.resolution.is_empty() { meta.pack_start(&badge(&it.resolution, "badge badge-src"), false, false, 0); }
        if !it.language.is_empty() { meta.pack_start(&badge(&format!("语言 {}", it.language), "badge badge-src"), false, false, 0); }
        if !it.subtitle.is_empty() { meta.pack_start(&badge(&format!("字幕 {}", it.subtitle), "badge badge-src"), false, false, 0); }
        if !it.format.is_empty() { meta.pack_start(&badge(&it.format, "badge badge-src"), false, false, 0); }
        let mut bits = Vec::new();
        if it.size > 0 { bits.push(fmt_bytes(it.size)); }
        if !it.pub_date.is_empty() { bits.push(strip_newlines(&it.pub_date)); }
        if !it.category.is_empty() { bits.push(it.category.clone()); }
        if !bits.is_empty() { let bl = lbl(&bits.join(" · "), "rss-meta"); bl.set_ellipsize(gtk::pango::EllipsizeMode::End); meta.pack_start(&bl, false, false, 0); }
        meta.pack_start(&spacer(), true, true, 0);
        // 操作按钮
        let dl_url = if !it.torrent.is_empty() { it.torrent.clone() } else if it.link.ends_with(".torrent") { it.link.clone() } else { String::new() };
        if !dl_url.is_empty() && !dl_url.starts_with("magnet:") {
            let fname = if dl_url.contains(".torrent") || it.source == "AniBT" || it.source == "Comicat" || it.source == "Mikan" {
                format!("{}.torrent", sanitize_name(&title))
            } else { sanitize_name(&title) };
            let bd = btn("⬇ 下载种子", "btn-soft");
            {
                let a = self.clone(); let u = dl_url.clone(); let t = title.clone(); let f = fname.clone(); let k = if it.source == "AniBT" || it.source == "Comicat" || it.source == "Mikan" { "torrent" } else { "http" };
                bd.connect_clicked(move |_| a.start_http_download_ui(&t, &u, k, &f));
            }
            meta.pack_end(&bd, false, false, 0);
        }
        if !it.magnet.is_empty() {
            let bm = btn("复制磁力", "btn-soft");
            { let a = self.clone(); let m = it.magnet.clone(); bm.connect_clicked(move |_| a.copy_clipboard(&m, "磁力链接")); }
            meta.pack_end(&bm, false, false, 0);
        }
        if !it.link.is_empty() {
            let bl = btn("↗ 打开页面", "btn-icon");
            { let u = it.link.clone(); bl.connect_clicked(move |_| { let _ = net::open_external(&u); }); }
            meta.pack_end(&bl, false, false, 0);
        }
        if it.torrent.is_empty() && it.magnet.is_empty() && !it.link.is_empty() && !dl_url.is_empty() {
            // 无种子/磁力，仅提供打开链接
        }
        card.pack_start(&meta, false, false, 0);
        card
    }

    fn render_ag_body(self: &Rc<Self>) {
        let (query, loading, err, items, page, pages) = {
            let ui = self.ui.borrow();
            (ui.rss_query.clone(), ui.ag_loading, ui.ag_err.clone(), ui.ag_data.clone(), ui.ag_page, ui.ag_pages)
        };
        let bar = hbox(8);
        let qe = entry(&query, "搜索 Anime Garden 资源（标题 / 字幕组关键词，留空显示最新动画资源）", "input");
        let search = btn("⌕ 搜索", "btn-primary");
        let refresh = btn("↻ 刷新", "btn-soft");
        bar.pack_start(&qe, true, true, 0); bar.pack_start(&search, false, false, 0); bar.pack_start(&refresh, false, false, 0);
        self.content.pack_start(&bar, false, false, 0);
        self.content.pack_start(&lbl("api.animes.garden/resources · type=动画 · 每页 50 条 · 提供磁力、详情页与发布字幕组信息", "dim"), false, false, 0);
        {
            let a = self.clone(); let qe2 = qe.clone();
            let run = move || { a.ui.borrow_mut().rss_query = qe2.text().to_string(); a.load_ag(1); };
            let run2 = run.clone(); search.connect_clicked(move |_| run2());
            qe.connect_activate(move |_| run());
            let a2 = self.clone(); let q2 = qe.clone();
            refresh.connect_clicked(move |_| { a2.ui.borrow_mut().rss_query = q2.text().to_string(); a2.load_ag(a2.ui.borrow().ag_page.max(1)); });
        }
        if loading { let l = lbl("正在请求 Anime Garden…", "subtitle"); l.set_xalign(0.5); l.set_margin_top(36); self.content.pack_start(&l, false, false, 0); }
        if !err.is_empty() { let e = &err;
            let eb = vbox(4); eb.style_context().add_class("banner-error");
            eb.pack_start(&lbl(&format!("Anime Garden 搜索失败：{e}"), ""), false, false, 0);
            let retry = btn("重试", "btn-soft"); { let a = self.clone(); let p = page; retry.connect_clicked(move |_| a.load_ag(p)); }
            eb.pack_start(&retry, false, false, 0);
            self.content.pack_start(&eb, false, false, 0);
        }
        if !items.is_empty() {
            let info = hbox(8);
            info.pack_start(&lbl(&format!("第 {} / {} 页 · 共 {} 条", page, pages, items.len()), "caption"), false, false, 0);
            info.pack_start(&spacer(), true, true, 0);
            let prev = btn("← 上一页", "btn"); prev.set_sensitive(page > 1);
            { let a = self.clone(); prev.connect_clicked(move |_| { let p = a.ui.borrow().ag_page.saturating_sub(1).max(1); a.load_ag(p); }); }
            let next = btn("下一页 →", "btn"); next.set_sensitive(page < pages);
            { let a = self.clone(); next.connect_clicked(move |_| { let p = a.ui.borrow().ag_page + 1; a.load_ag(p); }); }
            info.pack_end(&next, false, false, 0); info.pack_end(&prev, false, false, 0);
            self.content.pack_start(&info, false, false, 0);
        }
        if !loading && err.is_empty() && items.is_empty() && page > 0 {
            let l = lbl("没有找到 Anime Garden 资源", "muted"); l.set_margin_top(20); self.content.pack_start(&l, false, false, 0);
        }
        for it in &items {
            let card = vbox(5); card.style_context().add_class("row-card");
            card.pack_start(&lbl(&strip_newlines(&strip_html(&it.title)), "rss-title"), false, false, 0);
            let meta = hbox(6);
            if !it.fansub.is_empty() { meta.pack_start(&badge(&format!("字幕组 {}", it.fansub), "badge badge-ghost"), false, false, 0); }
            if !it.publisher.is_empty() { meta.pack_start(&badge(&format!("发布者 {}", it.publisher), "badge badge-src"), false, false, 0); }
            if !it.kind.is_empty() { meta.pack_start(&badge(&it.kind, "badge badge-src"), false, false, 0); }
            let mut bits = Vec::new();
            if it.size > 0 { bits.push(fmt_bytes(it.size as u64)); }
            if !it.created_at.is_empty() { bits.push(it.created_at.clone()); }
            if !bits.is_empty() { meta.pack_start(&lbl(&bits.join(" · "), "rss-meta"), false, false, 0); }
            meta.pack_start(&spacer(), true, true, 0);
            if !it.magnet.is_empty() {
                let bm = btn("复制磁力", "btn-soft");
                { let a = self.clone(); let m = it.magnet.clone(); bm.connect_clicked(move |_| a.copy_clipboard(&m, "磁力链接")); }
                meta.pack_end(&bm, false, false, 0);
            }
            if !it.href.is_empty() {
                let bh = btn("↗ 资源详情", "btn-icon");
                { let u = it.href.clone(); bh.connect_clicked(move |_| { let _ = net::open_external(&u); }); }
                meta.pack_end(&bh, false, false, 0);
            }
            card.pack_start(&meta, false, false, 0);
            self.content.pack_start(&card, false, false, 0);
        }
    }
}