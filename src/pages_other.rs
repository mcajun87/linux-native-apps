//! 下载管理、我的收藏、播放记录与本地视频、应用设置页面。
use crate::app::*;
use crate::model::*;
use crate::net;
use gtk::prelude::*;
use std::rc::Rc;

fn hex_rgb(hex: &str) -> (f64, f64, f64) {
    let h = hex.trim().trim_start_matches('#');
    if h.len() >= 6 {
        let r = u8::from_str_radix(&h[0..2], 16).unwrap_or(96) as f64 / 255.0;
        let g = u8::from_str_radix(&h[2..4], 16).unwrap_or(205) as f64 / 255.0;
        let b = u8::from_str_radix(&h[4..6], 16).unwrap_or(255) as f64 / 255.0;
        (r, g, b)
    } else { (0.38, 0.8, 1.0) }
}
fn tv_buffer(text: &str) -> (gtk::TextView, gtk::TextBuffer) {
    let tv = gtk::TextView::new();
    let buf = tv.buffer().unwrap();
    buf.set_text(text);
    tv.set_wrap_mode(gtk::WrapMode::WordChar);
    tv.set_left_margin(8); tv.set_right_margin(8); tv.set_top_margin(6); tv.set_bottom_margin(6);
    (tv, buf)
}

impl App {
    // ---------------- 下载 ----------------

    pub fn start_download(self: &Rc<Self>, title: &str, url: &str, kind: &str, filename: &str) {
        if url.starts_with("magnet:") {
            if crate::extra::aria2_available() {
                let dir = downloads_dir();
                let _ = std::fs::create_dir_all(&dir);
                let mut id = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(1);
                {
                    let mut st = self.state.borrow_mut();
                    while st.downloads.iter().any(|t| t.id == id) { id += 1; }
                    st.downloads.insert(0, DownloadTask {
                        id, title: title.to_string(), url: url.to_string(), kind: "magnet".into(), status: "running".into(),
                        path: dir.to_string_lossy().to_string(), total_bytes: 0, note: "aria2c 正在下载磁力任务（完成后文件在下载目录）".into(),
                        created_at: chrono::Local::now().format("%Y-%m-%d %H:%M").to_string(),
                    });
                    st.save();
                }
                let tx = self.tx.clone(); let u = url.to_string(); let d = dir.to_string_lossy().to_string();
                std::thread::spawn(move || {
                    let res = std::process::Command::new("aria2c")
                        .args(["--dir", &d, "--seed-time=0", "--summary-interval=0", "--console-log-level=error", "--bt-stop-timeout=1800", &u])
                        .output();
                    let fin: Result<u64, String> = match res {
                        Ok(o) if o.status.success() => Ok(0),
                        Ok(o) => Err(format!("aria2c 退出失败：{}", String::from_utf8_lossy(&o.stderr).lines().last().unwrap_or("未知错误"))),
                        Err(e) => Err(format!("aria2c 启动失败：{e}")),
                    };
                    let _ = tx.send(UiMsg::Download { id, fin: Some(fin) });
                });
                self.toast("已添加磁力任务：aria2c 正在下载（下载管理可查看）");
                if matches!(*self.page.borrow(), Page::Downloads) { self.render(); }
            } else {
                self.copy_clipboard(url, "磁力链接");
                self.toast("未找到 aria2c：磁力链接已复制，请用外部 BT 客户端（qBittorrent / Transmission）下载");
            }
            return;
        }
        if !url.starts_with("http://") && !url.starts_with("https://") {
            self.toast("不支持的下载地址（仅支持 http/https 与磁力复制）");
            return;
        }
        let mut fname = if filename.trim().is_empty() { sanitize_name(title) } else { sanitize_name(filename) };
        if kind == "torrent" && !fname.to_lowercase().ends_with(".torrent") { fname.push_str(".torrent"); }
        let mut dest = downloads_dir().join(&fname);
        let mut n = 1;
        while dest.exists() { dest = downloads_dir().join(format!("{fname}-{n}")); n += 1; }
        let mut id = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(1);
        {
            let mut st = self.state.borrow_mut();
            while st.downloads.iter().any(|t| t.id == id) { id += 1; }
            st.downloads.insert(0, DownloadTask {
                id, title: title.to_string(), url: url.to_string(), kind: kind.to_string(), status: "running".into(),
                path: dest.to_string_lossy().to_string(), total_bytes: 0, note: "正在连接并下载…".into(),
                created_at: chrono::Local::now().format("%Y-%m-%d %H:%M").to_string(),
            });
            st.save();
        }
        self.launch_download(id);
        self.toast(&format!("已开始下载：{fname}"));
        if matches!(*self.page.borrow(), Page::Downloads) { self.render(); }
    }

    fn launch_download(self: &Rc<Self>, task_id: u64) {
        let (url, dest) = {
            let st = self.state.borrow();
            match st.downloads.iter().find(|t| t.id == task_id) { Some(t) => (t.url.clone(), t.path.clone()), None => return }
        };
        let part = format!("{dest}.part");
        let dest_clone = dest.clone();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let res = net::download_to(&url, std::path::Path::new(&part), |_, _| true);
            let fin = match res {
                Ok(n) => match std::fs::rename(&part, &dest_clone) {
                    Ok(_) => Ok(n),
                    Err(e) => { let _ = std::fs::remove_file(&part); Err(format!("重命名下载文件失败：{e}")) }
                },
                Err(e) => { let _ = std::fs::remove_file(&part); Err(e) }
            };
            let _ = tx.send(UiMsg::Download { id: task_id, fin: Some(fin) });
        });
    }

    pub fn retry_download(self: &Rc<Self>, id: u64) {
        {
            let mut st = self.state.borrow_mut();
            if let Some(t) = st.downloads.iter_mut().find(|t| t.id == id) {
                if t.url.starts_with("magnet:") { let u = t.url.clone(); drop(st); self.copy_clipboard(&u, "磁力链接"); return; }
                let mut dest = std::path::PathBuf::from(&t.path);
                let fname = dest.file_name().and_then(|s| s.to_str()).unwrap_or("download").to_string();
                let mut k = 1;
                while dest.exists() { dest = downloads_dir().join(format!("{fname}-{k}")); k += 1; }
                t.path = dest.to_string_lossy().to_string();
                t.status = "running".into(); t.note = "正在重试…".into(); t.total_bytes = 0;
            } else { return; }
            st.save();
        }
        self.launch_download(id);
        self.toast("已重新开始下载任务");
        self.render();
    }

    pub fn render_downloads(self: &Rc<Self>) {
        let header = self.page_header("下载管理", "HTTP 种子 / 视频文件下载队列 · 磁力链接复制后交给外部 BT 客户端");
        let add = btn("＋ 手动添加", "btn-primary"); { let a = self.clone(); add.connect_clicked(move |_| a.add_download_dialog()); }
        header.pack_end(&add, false, false, 0);
        self.content.pack_start(&header, false, false, 0);
        let (query, tasks) = { let st = self.state.borrow(); (self.ui.borrow().dl_query.clone(), st.downloads.clone()) };
        let running = tasks.iter().filter(|t| t.status == "running" || t.status == "queued").count();
        let done = tasks.iter().filter(|t| t.status == "done").count();
        let failed = tasks.iter().filter(|t| t.status == "failed").count();
        let bar = hbox(8);
        bar.pack_start(&lbl(&format!("共 {} 个任务 · 进行中 {} · 已完成 {} · 失败 {}", tasks.len(), running, done, failed), "caption"), false, false, 0);
        bar.pack_start(&spacer(), true, true, 0);
        let qe = entry(&query, "搜索任务标题 / 文件名（回车筛选）", "input entry-small"); qe.set_size_request(250, -1); qe.set_hexpand(false);
        { let a1 = self.clone(); let a2 = self.clone(); let q2 = qe.clone(); qe.connect_changed(move |_| { a1.ui.borrow_mut().dl_query = q2.text().to_string(); }); qe.connect_activate(move |_| a2.render()); }
        bar.pack_end(&qe, false, false, 0);
        let bclean = btn("清理已完成", "btn-ghost");
        { let a = self.clone(); bclean.connect_clicked(move |_| { a.state.borrow_mut().downloads.retain(|t| t.status != "done" && t.status != "failed"); a.state.borrow().save(); a.toast("已清理已完成与失败任务记录（不删除磁盘文件）"); a.render(); }); }
        bar.pack_end(&bclean, false, false, 0);
        self.content.pack_start(&bar, false, false, 0);
        let note = lbl(&format!("下载目录：{} · 种子文件可用外部 BT 客户端打开；应用内置 HTTP 下载器，不含 BitTorrent 引擎。", downloads_dir().to_string_lossy()), "dim");
        note.set_selectable(true);
        self.content.pack_start(&note, false, false, 0);

        let shown: Vec<&DownloadTask> = tasks.iter().filter(|t| query.trim().is_empty() || t.title.to_lowercase().contains(&query.to_lowercase()) || t.path.to_lowercase().contains(&query.to_lowercase())).collect();
        if shown.is_empty() {
            let boxw = vbox(6); boxw.set_margin_top(28);
            let t = lbl(if tasks.is_empty() { "还没有下载任务" } else { "没有匹配的下载任务" }, "empty-title"); t.set_xalign(0.5); boxw.pack_start(&t, false, false, 0);
            let s = lbl("在 RSS & BMF、Mikan、AniBT、Comicat 资源条目点击「下载种子」，或点击右上角「手动添加」输入 HTTP 地址。", "muted"); s.set_xalign(0.5); boxw.pack_start(&s, false, false, 0);
            self.content.pack_start(&boxw, false, false, 0);
            return;
        }
        for t in shown {
            let card = vbox(6); card.style_context().add_class("row-card");
            let top = hbox(8);
            let tl = lbl(&t.title, "subtitle"); tl.set_hexpand(true); tl.set_ellipsize(gtk::pango::EllipsizeMode::End);
            top.pack_start(&tl, true, true, 0);
            let status_txt = match t.status.as_str() { "running" => "下载中", "queued" => "等待中", "done" => "已完成", "failed" => "失败", "magnet" => "磁力（外部）", _ => "未知" };
            let scls = match t.status.as_str() { "done" => "badge badge-done2", "failed" => "badge badge-drop", "running" | "queued" => "badge badge-doing", _ => "badge badge-ghost" };
            top.pack_end(&badge(status_txt, scls), false, false, 0);
            top.pack_end(&badge(if t.kind == "torrent" { "种子 .torrent" } else if t.kind == "magnet" { "磁力" } else { "HTTP 文件" }, "badge badge-src"), false, false, 0);
            card.pack_start(&top, false, false, 0);
            let ul = lbl(&format!("来源：{}", t.url), "rss-meta"); ul.set_ellipsize(gtk::pango::EllipsizeMode::Middle); ul.set_selectable(true);
            card.pack_start(&ul, false, false, 0);
            let pl = lbl(&format!("保存到：{}", t.path), "caption"); pl.set_ellipsize(gtk::pango::EllipsizeMode::Middle); pl.set_selectable(true);
            card.pack_start(&pl, false, false, 0);
            let note_txt = if t.note.is_empty() { format!("创建于 {}", t.created_at) } else { format!("{} · 创建于 {}", t.note, t.created_at) };
            card.pack_start(&lbl(&note_txt, "muted"), false, false, 0);
            // 进度条
            if t.status == "running" {
                let pb = gtk::ProgressBar::new(); pb.pulse(); pb.style_context().add_class("progress"); pb.set_size_request(-1, -1);
                card.pack_start(&pb, false, false, 0);
            }
            let acts = hbox(6);
            if t.status == "done" {
                if video_ext_ok(std::path::Path::new(&t.path)) || t.kind == "video" {
                    let bp = btn("▶ 播放", "btn-soft");
                    { let a = self.clone(); let p = t.path.clone(); let title2 = t.title.clone(); bp.connect_clicked(move |_| a.play_local(0, &title2, "", episode_number_from_name(&title2), &p)); }
                    acts.pack_start(&bp, false, false, 0);
                }
                let bo = btn("打开文件", "btn-soft");
                { let p = t.path.clone(); bo.connect_clicked(move |_| { let _ = net::open_path(&p); }); }
                acts.pack_start(&bo, false, false, 0);
                let bd = btn("打开所在目录", "btn");
                { let p = std::path::Path::new(&t.path).parent().map(|x| x.to_string_lossy().to_string()).unwrap_or_default(); bd.connect_clicked(move |_| { let _ = net::open_path(&p); }); }
                acts.pack_start(&bd, false, false, 0);
            }
            if t.status == "failed" || t.status == "queued" {
                let br = btn("↻ 重试", "btn-soft");
                { let a = self.clone(); let id = t.id; br.connect_clicked(move |_| a.retry_download(id)); }
                acts.pack_start(&br, false, false, 0);
            }
            if t.url.starts_with("magnet:") || t.kind == "magnet" || t.url.ends_with(".torrent") {
                let bc = btn("复制链接", "btn");
                { let a = self.clone(); let u = t.url.clone(); bc.connect_clicked(move |_| a.copy_clipboard(&u, "下载链接")); }
                acts.pack_start(&bc, false, false, 0);
            }
            let bre = btn("重新下载", "btn-ghost");
            { let a = self.clone(); let id = t.id; let ok = t.status == "done"; bre.set_visible(ok); bre.connect_clicked(move |_| a.retry_download(id)); }
            acts.pack_start(&bre, false, false, 0);
            acts.pack_start(&spacer(), true, true, 0);
            let del = btn("删除任务", "btn-danger");
            { let a = self.clone(); let id = t.id; del.connect_clicked(move |_| { a.state.borrow_mut().downloads.retain(|x| x.id != id); a.state.borrow().save(); a.toast("任务已从列表删除"); a.render(); }); }
            acts.pack_end(&del, false, false, 0);
            card.pack_start(&acts, false, false, 0);
            self.content.pack_start(&card, false, false, 0);
        }
    }

    fn add_download_dialog(self: &Rc<Self>) {
        let dlg = gtk::Dialog::with_buttons(Some("手动添加下载任务"), Some(&self.window),
            gtk::DialogFlags::MODAL | gtk::DialogFlags::DESTROY_WITH_PARENT,
            &[("取消", gtk::ResponseType::Cancel), ("开始下载", gtk::ResponseType::Accept)]);
        dlg.set_default_size(560, 330);
        let form = vbox(8); form.set_margin_start(14); form.set_margin_end(14); form.set_margin_top(12); form.set_margin_bottom(12);
        form.pack_start(&lbl("任务标题（必填）", "caption"), false, false, 0);
        let title_e = entry("", "例如：葬送的芙莉莲 第 01 话", "input"); form.pack_start(&title_e, false, false, 0);
        form.pack_start(&lbl("下载地址（http/https 种子或文件 URL；磁力链接将写入任务仅作记录/复制）", "caption"), false, false, 0);
        let url_e = entry("", "https://…/xxx.torrent 或 magnet:?xt=…", "input"); form.pack_start(&url_e, false, false, 0);
        form.pack_start(&lbl("保存文件名（可选，留空按标题生成；.torrent 自动补全扩展名）", "caption"), false, false, 0);
        let name_e = entry("", "例如：frieren-01.torrent", "input"); form.pack_start(&name_e, false, false, 0);
        let hint = lbl("内置下载器仅支持 HTTP(S) 直链下载；不支持 BitTorrent DHT/Peer 协议与 Magnet 解析，磁力请配合外部 BT 客户端使用。", "dim"); hint.set_line_wrap(true);
        form.pack_start(&hint, false, false, 0);
        dlg.content_area().pack_start(&form, true, true, 0);
        dlg.show_all();
        let a = self.clone();
        let te = title_e.clone(); let ue = url_e.clone(); let ne = name_e.clone();
        dlg.connect_response(move |dlg, resp| {
            if resp == gtk::ResponseType::Accept {
                let title = te.text().to_string().trim().to_string();
                let url = ue.text().to_string().trim().to_string();
                if title.is_empty() || url.is_empty() { a.toast("请填写任务标题与下载地址"); return; }
                let name = ne.text().to_string().trim().to_string();
                let kind = if url.starts_with("magnet:") { "magnet" } else if url.to_lowercase().contains(".torrent") { "torrent" } else { "http" };
                if url.starts_with("magnet:") {
                    let mut id = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(1);
                    { let mut st = a.state.borrow_mut(); while st.downloads.iter().any(|t| t.id == id) { id += 1; }
                      st.downloads.insert(0, DownloadTask { id, title: title.clone(), url: url.clone(), kind: "magnet".into(), status: "magnet".into(), path: String::new(), total_bytes: 0, note: "磁力链接已复制，需外部 BT 客户端下载".into(), created_at: chrono::Local::now().format("%Y-%m-%d %H:%M").to_string() }); st.save(); }
                    gtk::Clipboard::get(&gtk::gdk::SELECTION_CLIPBOARD).set_text(&url);
                    dlg.close(); a.toast("磁力链接已复制并记录任务"); a.render();
                } else {
                    dlg.close();
                    a.start_download(&title, &url, kind, &name);
                }
            } else { dlg.close(); }
        });
    }

    // ---------------- 收藏 ----------------

    pub fn collection_enter(self: &Rc<Self>) {
        // 进入收藏页仅使用本地状态，不自动请求网络（同步需显式点击）
        if matches!(*self.page.borrow(), Page::Collection) { self.render(); }
    }

    pub fn render_collection(self: &Rc<Self>) {
        let (account, all, filter) = {
            let st = self.state.borrow();
            let mut v: Vec<CollectionEntry> = st.collections.values().cloned().collect();
            v.sort_by(|a, b| b.updated_at.cmp(&a.updated_at).then(a.title.cmp(&b.title)));
            (st.account.clone(), v, self.ui.borrow().collection_filter)
        };
        let header = self.page_header("我的收藏", "本地收藏状态与观看进度 · 数据保存在 ~/.local/share/bangumitoday-native/state.json");
        if let Some(acc) = &account {
            let name = if acc.nickname.is_empty() { acc.username.clone() } else { acc.nickname.clone() };
            header.pack_end(&badge(&format!("Bangumi @{}", acc.username), "badge badge-doing"), false, false, 0);
            let sync = btn("↻ 同步账号收藏", "btn-soft");
            { let a = self.clone(); let acc2 = acc.clone(); sync.connect_clicked(move |_| a.sync_account(&acc2)); }
            header.pack_end(&sync, false, false, 0);
            let logout = btn("退出登录", "btn-ghost");
            { let a = self.clone(); logout.connect_clicked(move |_| { a.state.borrow_mut().account = None; a.state.borrow().save(); a.toast("已退出 Bangumi 账号（本地收藏与进度保留）"); a.render(); }); }
            header.pack_end(&logout, false, false, 0);
            let _ = name;
        } else {
            let login = btn("登录 Bangumi（Token）", "btn-primary"); { let a = self.clone(); login.connect_clicked(move |_| a.show_token_dialog()); }
            header.pack_end(&login, false, false, 0);
        }
        self.content.pack_start(&header, false, false, 0);

        if account.is_none() {
            let ban = hbox(10); ban.style_context().add_class("banner-info");
            ban.pack_start(&lbl("当前为本地模式：未登录也可收藏、标记「看过」并记录观看进度；登录 Bangumi 仅用于验证 Token 与导入账号收藏状态。", "caption"), false, false, 0);
            ban.pack_start(&spacer(), true, true, 0);
            let import_btn = btn("Token 登录 / 导入", "btn-soft"); { let a = self.clone(); import_btn.connect_clicked(move |_| a.show_token_dialog()); }
            ban.pack_end(&import_btn, false, false, 0);
            self.content.pack_start(&ban, false, false, 0);
        }
        let tabs = hbox(4);
        let mut counts = [0usize; 6];
        counts[0] = all.len();
        for e in &all { if (1..=5).contains(&e.status) { counts[e.status as usize] += 1; } }
        let defs: [(u8, &str); 6] = [(0, "全部"), (1, "想看"), (2, "看过"), (3, "在看"), (4, "搁置"), (5, "抛弃")];
        for (code, label) in defs {
            let b = btn(&format!("{label} {}", counts[code as usize]), if filter == code { "tab tab-active" } else { "tab" });
            let a = self.clone();
            b.connect_clicked(move |_| { a.ui.borrow_mut().collection_filter = code; a.render(); });
            tabs.pack_start(&b, false, false, 0);
        }
        self.content.pack_start(&tabs, false, false, 0);
        self.content.pack_start(&divider(), false, false, 0);
        let shown: Vec<&CollectionEntry> = all.iter().filter(|e| filter == 0 || e.status == filter).collect();
        let cap = hbox(8);
        cap.pack_start(&lbl(&format!("共 {} 部", shown.len()), "caption"), false, false, 0);
        if filter > 0 { cap.pack_start(&lbl(&format!("（当前筛选：{}）", status_label(filter)), "dim"), false, false, 0); }
        self.content.pack_start(&cap, false, false, 0);
        if shown.is_empty() {
            let boxw = vbox(6); boxw.set_margin_top(28);
            let t = lbl(if all.is_empty() { "收藏夹还是空的" } else { "该状态下没有收藏条目" }, "empty-title"); t.set_xalign(0.5); boxw.pack_start(&t, false, false, 0);
            let s = lbl("在放送日历、排行榜、搜索结果或条目详情页点击「收藏」即可加入；条目详情支持标记想看 / 看过 / 在看 / 搁置 / 抛弃与单集进度。", "muted"); s.set_xalign(0.5); s.set_line_wrap(true); s.set_max_width_chars(70); boxw.pack_start(&s, false, false, 0);
            let go = btn("去放送日历看看", "btn-primary"); go.set_halign(gtk::Align::Center); { let a = self.clone(); go.connect_clicked(move |_| { a.ui.borrow_mut().show_ranking = false; a.navigate(Page::Home); }); }
            boxw.pack_start(&go, false, false, 0);
            self.content.pack_start(&boxw, false, false, 0);
            return;
        }
        let grid = gtk::Grid::new(); grid.set_column_spacing(14); grid.set_row_spacing(14); grid.set_column_homogeneous(true);
        for (i, e) in shown.iter().enumerate() {
            let card = vbox(7); card.style_context().add_class("item-card"); card.set_hexpand(true);
            let top = hbox(10);
            let cbtn = gtk::Button::new(); cbtn.set_relief(gtk::ReliefStyle::None); cbtn.style_context().add_class("flat-link");
            cbtn.add(&self.cover_image(&e.cover, 92, 130));
            { let a = self.clone(); let id = e.subject_id; cbtn.connect_clicked(move |_| a.open_detail(id)); }
            top.pack_start(&cbtn, false, false, 0);
            let info = vbox(3); info.set_hexpand(true);
            let title = if e.title.trim().is_empty() { e.name.clone() } else { e.title.clone() };
            let tb = gtk::Button::new(); tb.set_relief(gtk::ReliefStyle::None); tb.style_context().add_class("flat-link");
            let tlbl = lbl(&title, "subtitle"); tlbl.set_max_width_chars(24); tlbl.set_ellipsize(gtk::pango::EllipsizeMode::End); tlbl.set_lines(2);
            tb.add(&tlbl); tb.set_halign(gtk::Align::Start);
            { let a = self.clone(); let id = e.subject_id; tb.connect_clicked(move |_| a.open_detail(id)); }
            info.pack_start(&tb, false, false, 0);
            if !e.name.is_empty() && e.name != e.title { let n = lbl(&e.name, "muted"); n.set_ellipsize(gtk::pango::EllipsizeMode::End); info.pack_start(&n, false, false, 0); }
            let sr = hbox(5);
            sr.pack_start(&lbl(&stars(e.score), "stars"), false, false, 0);
            if e.score > 0.0 { sr.pack_start(&lbl(&format!("{:.1}", e.score), "accent-label"), false, false, 0); }
            sr.pack_start(&badge(status_label(e.status), &format!("badge {}", status_class(e.status))), false, false, 0);
            info.pack_start(&sr, false, false, 0);
            let mut bits = Vec::new();
            if !e.date.is_empty() { bits.push(e.date.clone()); }
            if !e.platform.is_empty() { bits.push(e.platform.clone()); }
            if !bits.is_empty() { info.pack_start(&lbl(&bits.join(" · "), "caption"), false, false, 0); }
            let prog = if e.total_eps > 0 { format!("观看进度：{} / {} 集", e.watched.len(), e.total_eps) } else { format!("已标记看过 {} 集", e.watched.len()) };
            info.pack_start(&lbl(&prog, "muted"), false, false, 0);
            info.pack_start(&lbl(&format!("更新于 {}", e.updated_at), "dim"), false, false, 0);
            top.pack_start(&info, true, true, 0);
            card.pack_start(&top, false, false, 0);
            let acts = hbox(5);
            let bdetail = btn("查看详情", "btn-soft");
            { let a = self.clone(); let id = e.subject_id; bdetail.connect_clicked(move |_| a.open_detail(id)); }
            acts.pack_start(&bdetail, false, false, 0);
            let bcycle = btn("切换状态", "btn-icon");
            { let a = self.clone(); let e2 = (*e).clone(); let t2 = title.clone(); bcycle.connect_clicked(move |_| { a.cycle_collect(e2.subject_id, &t2, &e2.name, &e2.cover, e2.score, &e2.date, &e2.platform, e2.total_eps); a.render(); }); }
            acts.pack_start(&bcycle, false, false, 0);
            let bweb = btn("↗", "btn-icon");
            { let url = self.site_subject_url(e.subject_id); bweb.connect_clicked(move |_| { let _ = net::open_external(&url); }); }
            acts.pack_start(&bweb, false, false, 0);
            acts.pack_start(&spacer(), true, true, 0);
            let brem = btn("移除", "btn-danger");
            { let a = self.clone(); let key = e.subject_id.to_string(); brem.connect_clicked(move |_| { a.state.borrow_mut().collections.remove(&key); a.state.borrow().save(); a.toast("已从收藏移除"); a.render(); }); }
            acts.pack_end(&brem, false, false, 0);
            card.pack_start(&acts, false, false, 0);
            grid.attach(&card, (i % 2) as i32, (i / 2) as i32, 1, 1);
        }
        self.content.pack_start(&grid, false, false, 0);
    }

    pub fn show_token_dialog(self: &Rc<Self>) {
        let dlg = gtk::Dialog::with_buttons(Some("登录 Bangumi / 导入收藏"), Some(&self.window),
            gtk::DialogFlags::MODAL | gtk::DialogFlags::DESTROY_WITH_PARENT,
            &[("取消", gtk::ResponseType::Cancel), ("验证并登录", gtk::ResponseType::Accept)]);
        dlg.set_default_size(600, 380);
        let form = vbox(8); form.set_margin_start(14); form.set_margin_end(14); form.set_margin_top(12); form.set_margin_bottom(12);
        form.pack_start(&lbl("Bangumi Personal Access Token", "subtitle"), false, false, 0);
        let hint = lbl("上游 BangumiToday 的 OAuth 依赖构建时注入的 getBgmAppId() / secret 凭证，本原生版不内置任何第三方应用凭证，也不伪造登录。请粘贴你自己的 Bangumi Token：应用将调用 /v0/me 验证身份；验证成功后可一键导入你的动画收藏状态。", "muted");
        hint.set_line_wrap(true); hint.set_max_width_chars(72); form.pack_start(&hint, false, false, 0);
        let tok = entry("", "粘贴 access_token（只保存在本机 state.json）", "input");
        tok.set_visibility(false); form.pack_start(&tok, false, false, 0);
        let linkrow = hbox(8);
        linkrow.pack_start(&lbl("获取 Token：", "caption"), false, false, 0);
        let link = btn("↗ 打开 Bangumi 个人令牌页面", "btn-soft");
        link.connect_clicked(move |_| { let _ = net::open_external("https://next.bangumi.tv/"); });
        linkrow.pack_start(&link, false, false, 0);
        form.pack_start(&linkrow, false, false, 0);
        let exempt = lbl("说明：登录不会同步「单集看过」明细到 Bangumi 服务器；本地观看进度单独保存，二者不会互相覆盖已导入条目的本地进度。", "dim"); exempt.set_line_wrap(true);
        form.pack_start(&exempt, false, false, 0);
        dlg.content_area().pack_start(&form, true, true, 0);
        dlg.show_all();
        let a = self.clone(); let t2 = tok.clone();
        dlg.connect_response(move |dlg, resp| {
            if resp == gtk::ResponseType::Accept {
                let token = t2.text().to_string().trim().to_string();
                if token.is_empty() { a.toast("请粘贴 Bangumi Token"); return; }
                dlg.close();
                let tx = a.tx.clone();
                std::thread::spawn(move || {
                    match net::verify_account(&token) {
                        Ok(acc) => { let msg = format!("登录成功：{}（@{}）", if acc.nickname.is_empty() { acc.username.clone() } else { acc.nickname.clone() }, acc.username); let _ = tx.send(UiMsg::Account { ok: true, msg, acc: Some(acc) }); }
                        Err(e) => { let _ = tx.send(UiMsg::Account { ok: false, msg: format!("Token 验证失败：{e}"), acc: None }); }
                    }
                });
                a.toast("正在验证 Token（/v0/me）…");
            } else { dlg.close(); }
        });
    }

    fn sync_account(self: &Rc<Self>, acc: &AccountInfo) {
        let token = acc.token.clone(); let username = acc.username.clone();
        if token.trim().is_empty() || username.trim().is_empty() { self.toast("账号信息不完整，请重新登录"); return; }
        self.toast("正在拉取账号收藏并补全缺失条目信息（最多 40 部）…");
        let tx = self.tx.clone();
        let existing: Vec<CollectionEntry> = self.state.borrow().collections.values().cloned().collect();
        std::thread::spawn(move || {
            let res: Result<Vec<CollectionEntry>, String> = (|| {
                let tuples = net::fetch_user_collections(&token, &username)?;
                let mut out = Vec::new();
                let mut new_count = 0;
                for (sid, status, _ep_status) in tuples {
                    if let Some(old) = existing.iter().find(|e| e.subject_id == sid) {
                        let mut ne = old.clone(); ne.status = status;
                        ne.updated_at = chrono::Local::now().format("%Y-%m-%d %H:%M").to_string();
                        out.push(ne);
                    } else if new_count < 40 {
                        new_count += 1;
                        if let Ok(s) = net::subject_by_id(Some(&token), sid) {
                            out.push(CollectionEntry {
                                subject_id: sid, title: display_title(&s.name, &s.name_cn), name: s.name, cover: s.cover,
                                score: s.score, date: s.date, platform: s.platform, status, total_eps: s.total_eps,
                                watched: Vec::new(), updated_at: chrono::Local::now().format("%Y-%m-%d %H:%M").to_string(),
                            });
                        }
                    }
                }
                Ok(out)
            })();
            match res {
                Ok(entries) => { let n = entries.len(); let _ = tx.send(UiMsg::Sync { ok: true, msg: format!("已同步 {n} 部收藏状态（单集看过明细保留本地记录，不回写服务器）"), entries }); }
                Err(e) => { let _ = tx.send(UiMsg::Sync { ok: false, msg: format!("同步收藏失败：{e}"), entries: Vec::new() }); }
            }
        });
    }

    // ---------------- 播放 ----------------

    pub fn render_playback(self: &Rc<Self>) {
        let tab = self.ui.borrow().playback_tab.clone();
        if tab == "local" && self.ui.borrow().local_dir.is_empty() {
            let d = downloads_dir();
            let files: Vec<String> = scan_local_videos(&d.to_string_lossy()).into_iter().map(|p| p.to_string_lossy().to_string()).collect();
            { let mut ui = self.ui.borrow_mut(); ui.local_dir = d.to_string_lossy().to_string(); ui.local_files = files; }
        }
        let header = self.page_header("播放", "播放记录与本地视频 · 原生界面调用本机 ffplay / mpv 外部播放器");
        let refresh = btn("↻ 刷新", "btn-soft");
        { let a = self.clone(); refresh.connect_clicked(move |_| {
            if a.ui.borrow().playback_tab == "local" {
                let d = a.ui.borrow().local_dir.clone();
                let files: Vec<String> = scan_local_videos(&d).into_iter().map(|p| p.to_string_lossy().to_string()).collect();
                let n = files.len();
                a.ui.borrow_mut().local_files = files;
                a.render(); a.toast(&format!("已扫描到 {n} 个视频文件"));
            } else { a.render(); }
        }); }
        header.pack_end(&refresh, false, false, 0);
        self.content.pack_start(&header, false, false, 0);
        let tabs = hbox(4);
        for (id, label) in [("history", "播放记录"), ("local", "本地视频")] {
            let b = btn(label, if tab == id { "tab tab-active" } else { "tab" });
            let a = self.clone(); let id2 = id.to_string();
            b.connect_clicked(move |_| {
                { let mut ui = a.ui.borrow_mut(); ui.playback_tab = id2.clone(); ui.playback_query.clear(); }
                if id2 == "local" { a.scan_local_dir_silent(); }
                a.render();
            });
            tabs.pack_start(&b, false, false, 0);
        }
        self.content.pack_start(&tabs, false, false, 0);
        self.content.pack_start(&divider(), false, false, 0);
        if tab == "local" { self.render_playback_local(); } else { self.render_playback_history(); }
    }

    fn scan_local_dir_silent(self: &Rc<Self>) {
        let mut ui = self.ui.borrow_mut();
        if ui.local_dir.trim().is_empty() { ui.local_dir = downloads_dir().to_string_lossy().to_string(); }
        let d = ui.local_dir.clone();
        let files: Vec<String> = scan_local_videos(&d).into_iter().map(|p| p.to_string_lossy().to_string()).collect();
        ui.local_files = files;
    }

    fn render_playback_history(self: &Rc<Self>) {
        let (query, history) = { let st = self.state.borrow(); (self.ui.borrow().playback_query.clone(), st.history.clone()) };
        let bar = hbox(8);
        let qe = entry(&query, "搜索播放记录（条目标题 / 文件名，回车筛选）", "input"); qe.set_size_request(340, -1); qe.set_hexpand(false);
        { let a1 = self.clone(); let a2 = self.clone(); let q2 = qe.clone(); qe.connect_changed(move |_| { a1.ui.borrow_mut().playback_query = q2.text().to_string(); }); qe.connect_activate(move |_| a2.render()); }
        bar.pack_start(&qe, false, false, 0);
        bar.pack_start(&lbl(&format!("共 {} 条播放记录", history.len()), "caption"), false, false, 0);
        bar.pack_start(&spacer(), true, true, 0);
        let clear = btn("清空播放记录", "btn-danger");
        { let a = self.clone(); clear.connect_clicked(move |_| { a.state.borrow_mut().history.clear(); a.state.borrow().save(); a.toast("播放记录已清空"); a.render(); }); }
        bar.pack_end(&clear, false, false, 0);
        self.content.pack_start(&bar, false, false, 0);
        let shown: Vec<&PlayRecord> = history.iter().filter(|h| query.trim().is_empty() || h.title.to_lowercase().contains(&query.to_lowercase()) || h.subject_title.to_lowercase().contains(&query.to_lowercase()) || h.file.to_lowercase().contains(&query.to_lowercase())).collect();
        if shown.is_empty() {
            let boxw = vbox(6); boxw.set_margin_top(28);
            let t = lbl(if history.is_empty() { "暂无播放记录" } else { "没有匹配的播放记录" }, "empty-title"); t.set_xalign(0.5);
            let s = lbl("在 BMF 工作台或「本地视频」中选择文件播放后，会自动记录条目、集数与文件路径；支持从记录一键续播。", "muted"); s.set_xalign(0.5);
            boxw.pack_start(&t, false, false, 0); boxw.pack_start(&s, false, false, 0);
            self.content.pack_start(&boxw, false, false, 0);
            return;
        }
        for h in shown {
            let card = hbox(10); card.style_context().add_class("row-card");
            if !h.cover.is_empty() { card.pack_start(&self.cover_image(&h.cover, 48, 66), false, false, 0); }
            let info = vbox(2); info.set_hexpand(true);
            let title = if h.subject_title.is_empty() { h.title.clone() } else { format!("{} · 第 {} 集", h.subject_title, h.ep) };
            info.pack_start(&lbl(&title, "subtitle"), false, false, 0);
            let fl = lbl(&h.file, "rss-meta"); fl.set_ellipsize(gtk::pango::EllipsizeMode::Middle); fl.set_selectable(true); info.pack_start(&fl, false, false, 0);
            info.pack_start(&lbl(&format!("{} · {}", h.title, h.updated_at), "dim"), false, false, 0);
            card.pack_start(&info, true, true, 0);
            let plays = hbox(5);
            let bp = btn("▶ 播放", "btn-soft");
            { let a = self.clone(); let h2 = h.clone(); bp.connect_clicked(move |_| a.play_local(h2.subject_id, &h2.subject_title, &h2.cover, h2.ep, &h2.file)); }
            plays.pack_start(&bp, false, false, 0);
            if h.subject_id > 0 {
                let bd = btn("条目详情", "btn-icon");
                { let a = self.clone(); let sid = h.subject_id; bd.connect_clicked(move |_| a.open_detail(sid)); }
                plays.pack_start(&bd, false, false, 0);
            }
            let bdir = btn("打开目录", "btn-icon");
            { let p = std::path::Path::new(&h.file).parent().map(|x| x.to_string_lossy().to_string()).unwrap_or_default(); bdir.connect_clicked(move |_| { let _ = net::open_path(&p); }); }
            plays.pack_start(&bdir, false, false, 0);
            let bdel = btn("删除", "btn-danger");
            { let a = self.clone(); let file = h.file.clone(); bdel.connect_clicked(move |_| { a.state.borrow_mut().history.retain(|x| x.file != file); a.state.borrow().save(); a.toast("已删除该条播放记录"); a.render(); }); }
            plays.pack_end(&bdel, false, false, 0);
            card.pack_end(&plays, false, false, 0);
            self.content.pack_start(&card, false, false, 0);
        }
    }

    fn render_playback_local(self: &Rc<Self>) {
        let (dir, query, files) = { let ui = self.ui.borrow(); (ui.local_dir.clone(), ui.playback_query.clone(), ui.local_files.clone()) };
        let bar = hbox(8);
        let de = entry(&dir, "本地视频目录路径", "input");
        let scan = btn("扫描目录", "btn-primary");
        let choose = btn("选择目录…", "btn-soft");
        bar.pack_start(&de, true, true, 0); bar.pack_start(&choose, false, false, 0); bar.pack_start(&scan, false, false, 0);
        self.content.pack_start(&bar, false, false, 0);
        let bar2 = hbox(8);
        let qe = entry(&query, "按文件名筛选（回车）", "input entry-small"); qe.set_size_request(280, -1); qe.set_hexpand(false);
        { let a1 = self.clone(); let a2 = self.clone(); let q2 = qe.clone(); qe.connect_changed(move |_| { a1.ui.borrow_mut().playback_query = q2.text().to_string(); }); qe.connect_activate(move |_| a2.render()); }
        bar2.pack_start(&lbl(&format!("目录内共 {} 个视频文件（递归三层，支持 mkv/mp4/avi/webm/mov/ts/flv/m4v）", files.len()), "caption"), false, false, 0);
        bar2.pack_start(&spacer(), true, true, 0);
        bar2.pack_end(&qe, false, false, 0);
        self.content.pack_start(&bar2, false, false, 0);
        {
            let a = self.clone(); let de2 = de.clone();
            let rescan = move || {
                let d = de2.text().to_string().trim().to_string();
                let fs: Vec<String> = scan_local_videos(&d).into_iter().map(|p| p.to_string_lossy().to_string()).collect();
                let n = fs.len();
                { let mut ui = a.ui.borrow_mut(); ui.local_dir = d; ui.local_files = fs; }
                a.render();
                a.toast(&format!("扫描完成：找到 {n} 个视频文件"));
            };
            let r2 = rescan.clone(); scan.connect_clicked(move |_| r2());
            de.connect_activate(move |_| rescan());
            let a = self.clone(); let de3 = de.clone();
            let choose2 = choose.clone();
            choose2.connect_clicked(move |_| a.choose_dir_dialog(de3.clone()));
        }
        let note = lbl("提示：如需在播放时自动标记单集完成，可播放后在条目详情页点击「看过」；超分（Anime4K / AnimeJaNai）与内置 mpv 不在本原生版实现范围内。", "dim"); note.set_line_wrap(true);
        self.content.pack_start(&note, false, false, 0);
        let shown: Vec<&String> = files.iter().filter(|f| query.trim().is_empty() || f.to_lowercase().contains(&query.to_lowercase())).collect();
        if shown.is_empty() {
            let boxw = vbox(6); boxw.set_margin_top(24);
            let t = lbl("该目录下没有找到视频文件", "empty-title"); t.set_xalign(0.5); boxw.pack_start(&t, false, false, 0);
            let s = lbl("可修改上方目录路径（如 BMF 订阅的本地目录）后回车或点击「扫描目录」；也可在 BMF 工作台的订阅卡片中直接播放订阅目录里的文件。", "muted"); s.set_xalign(0.5); s.set_line_wrap(true); s.set_max_width_chars(68); boxw.pack_start(&s, false, false, 0);
            self.content.pack_start(&boxw, false, false, 0);
            return;
        }
        for f in shown {
            let path = std::path::Path::new(f);
            let fname = path.file_name().and_then(|s| s.to_str()).unwrap_or(f).to_string();
            let size = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
            let card = hbox(10); card.style_context().add_class("row-card");
            let info = vbox(2); info.set_hexpand(true);
            let tl = lbl(&fname, "rss-title"); tl.set_ellipsize(gtk::pango::EllipsizeMode::Middle); info.pack_start(&tl, false, false, 0);
            let parent = path.parent().map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
            let ml = lbl(&format!("{} · {} · 识别集数 E{}", fmt_bytes(size), parent, episode_number_from_name(&fname)), "rss-meta"); ml.set_ellipsize(gtk::pango::EllipsizeMode::Middle);
            info.pack_start(&ml, false, false, 0);
            card.pack_start(&info, true, true, 0);
            let ep = episode_number_from_name(&fname);
            let bp = btn("▶ 播放", "btn-soft");
            { let a = self.clone(); let p = f.clone(); let t = fname.clone(); bp.connect_clicked(move |_| a.play_local(0, "本地视频", "", ep, &p)); let _ = t; }
            card.pack_end(&bp, false, false, 0);
            let bdir = btn("打开目录", "btn-ghost");
            { let p = parent.clone(); bdir.connect_clicked(move |_| { let _ = net::open_path(&p); }); }
            card.pack_end(&bdir, false, false, 0);
            self.content.pack_start(&card, false, false, 0);
        }
    }

    fn choose_dir_dialog(self: &Rc<Self>, target: gtk::Entry) {
        let dlg = gtk::FileChooserDialog::new(Some("选择本地视频目录"), Some(&self.window), gtk::FileChooserAction::SelectFolder);
        dlg.add_button("取消", gtk::ResponseType::Cancel);
        dlg.add_button("选择", gtk::ResponseType::Accept);
        let cur = target.text().to_string();
        if !cur.trim().is_empty() { let _ = dlg.set_current_folder(&cur); }
        let a = self.clone();
        dlg.connect_response(move |dlg, resp| {
            if resp == gtk::ResponseType::Accept {
                if let Some(path) = dlg.file().and_then(|f| f.path()) {
                    let d = path.to_string_lossy().to_string();
                    target.set_text(&d);
                    let fs: Vec<String> = scan_local_videos(&d).into_iter().map(|p| p.to_string_lossy().to_string()).collect();
                    let n = fs.len();
                    { let mut ui = a.ui.borrow_mut(); ui.local_dir = d; ui.local_files = fs; }
                    a.render();
                    a.toast(&format!("已选择目录，找到 {n} 个视频文件"));
                }
            }
            dlg.close();
        });
        dlg.show_all();
    }

    // ---------------- 设置 ----------------

    pub fn render_settings(self: &Rc<Self>) {
        let settings = self.state.borrow().settings.clone();
        let account = self.state.borrow().account.clone();
        let header = self.page_header("应用设置", &format!("BangumiToday 原生版 v{VERSION} · 上游基线 {UPSTREAM_VERSION}（MIT）· Rust + GTK3"));
        self.content.pack_start(&header, false, false, 0);

        // 外观
        let look = vbox(12); look.style_context().add_class("setting-card");
        look.pack_start(&lbl("外观", "setting-title"), false, false, 0);
        let theme_row = hbox(8);
        let tl = lbl("主题模式", "setting-sub"); tl.set_size_request(130, -1);
        theme_row.pack_start(&tl, false, false, 0);
        for (val, label) in [("system", "跟随系统"), ("light", "浅色模式"), ("dark", "深色模式")] {
            let b = btn(label, if settings.theme == val { "seg seg-active" } else { "seg" });
            let a = self.clone(); let v2 = val.to_string();
            b.connect_clicked(move |_| { a.state.borrow_mut().settings.theme = v2.clone(); a.state.borrow().save(); a.apply_theme(); a.toast(&format!("主题已切换：{label}")); a.render(); });
            theme_row.pack_start(&b, false, false, 0);
        }
        look.pack_start(&theme_row, false, false, 0);
        let accent_row = hbox(8);
        let al = lbl("主题色（Fluent Accent）", "setting-sub"); al.set_size_request(130, -1);
        accent_row.pack_start(&al, false, false, 0);
        let colors: [(&str, &str); 10] = [("#60cdff", "Fluent 青"), ("#0078d4", "蓝"), ("#0099bc", "青蓝"), ("#00b7c3", "青绿"), ("#038387", "深青"), ("#498205", "绿"), ("#8764b8", "紫"), ("#c239b3", "洋红"), ("#d13438", "红"), ("#ffb900", "琥珀")];
        for (hex, name) in colors {
            let da = gtk::DrawingArea::new(); da.set_size_request(26, 26);
            let hx = hex.to_string(); let active = settings.accent.eq_ignore_ascii_case(hex);
            da.connect_draw(move |_, cr| {
                let (r, g, b) = hex_rgb(&hx);
                cr.set_source_rgb(r, g, b);
                cr.arc(13.0, 13.0, 10.0, 0.0, std::f64::consts::PI * 2.0); cr.fill_preserve();
                if active { cr.set_source_rgb(1.0, 1.0, 1.0); cr.set_line_width(2.4); } else { cr.set_source_rgb(0.35, 0.35, 0.35); cr.set_line_width(1.0); }
                cr.stroke();
                glib::Propagation::Proceed
            });
            let b = gtk::Button::new(); b.set_relief(gtk::ReliefStyle::None); b.style_context().add_class("flat-link"); b.add(&da); b.set_tooltip_text(Some(name));
            let a = self.clone(); let h2 = hex.to_string(); let n2 = name.to_string();
            b.connect_clicked(move |_| { a.state.borrow_mut().settings.accent = h2.clone(); a.state.borrow().save(); a.apply_theme(); a.toast(&format!("主题色已切换：{n2}")); a.render(); });
            accent_row.pack_start(&b, false, false, 0);
        }
        accent_row.pack_start(&lbl(&format!("当前 {}", settings.accent), "dim"), false, false, 6);
        look.pack_start(&accent_row, false, false, 0);
        self.content.pack_start(&look, false, false, 0);

        // 网络与镜像
        let netcard = vbox(10); netcard.style_context().add_class("setting-card");
        netcard.pack_start(&lbl("网络与镜像", "setting-title"), false, false, 0);
        netcard.pack_start(&lbl("Bangumi API 请求按顺序自动回退：配置地址 → bgmapi.anibt.net → api.bgmapi.com → api.bangumi.vip。官方接口在部分网络不可达时无需手动改配置。", "setting-sub"), false, false, 0);
        let grid = gtk::Grid::new(); grid.set_column_spacing(10); grid.set_row_spacing(8);
        let api_e = entry(&settings.api_base, DEFAULT_API, "input");
        let site_e = entry(&settings.site_base, DEFAULT_SITE, "input");
        let img_e = entry(&settings.image_base, DEFAULT_IMAGE, "input");
        let mikan_e = entry(&settings.mikan_base, DEFAULT_MIKAN, "input");
        let fields: Vec<(&str, gtk::Entry)> = vec![("Bangumi API", api_e.clone()), ("Bangumi 站点（浏览器打开）", site_e.clone()), ("图片镜像", img_e.clone()), ("Mikan 主地址", mikan_e.clone())];
        for (i, (name, e)) in fields.iter().enumerate() {
            let l = lbl(name, "caption"); l.set_size_request(190, -1);
            grid.attach(&l, 0, i as i32, 1, 1); grid.attach(e, 1, i as i32, 1, 1);
        }
        let prow = hbox(8);
        prow.pack_start(&lbl("本机播放器", "caption"), false, false, 0);
        let player_c = make_combo(&["ffplay（推荐，本机已安装）", "mpv（需自行安装）"], if settings.player == "mpv" { 1 } else { 0 });
        player_c.set_size_request(230, -1);
        prow.pack_start(&player_c, false, false, 0);
        prow.pack_start(&lbl("仅调用本机外部程序播放本地视频，不内嵌 libmpv/解码器", "dim"), false, false, 0);
        grid.attach(&prow, 0, fields.len() as i32, 2, 1);
        netcard.pack_start(&grid, false, false, 0);
        let nacts = hbox(8);
        let save_btn = btn("保存网络设置", "btn-primary");
        {
            let a = self.clone(); let api2 = api_e.clone(); let site2 = site_e.clone(); let img2 = img_e.clone(); let mikan2 = mikan_e.clone(); let pc2 = player_c.clone();
            save_btn.connect_clicked(move |_| {
                {
                    let mut st = a.state.borrow_mut();
                    st.settings.api_base = api2.text().to_string().trim().trim_end_matches('/').to_string();
                    st.settings.site_base = site2.text().to_string().trim().trim_end_matches('/').to_string();
                    st.settings.image_base = img2.text().to_string().trim().trim_end_matches('/').to_string();
                    st.settings.mikan_base = mikan2.text().to_string().trim().trim_end_matches('/').to_string();
                    st.settings.player = if pc2.active().unwrap_or(0) == 1 { "mpv".into() } else { "ffplay".into() };
                    st.save();
                }
                net::set_api_base(&a.state.borrow().settings.api_base);
                a.toast("网络设置已保存（下次请求立即生效）");
                a.render();
            });
        }
        let reset_btn = btn("恢复默认镜像", "btn-ghost");
        { let a = self.clone(); reset_btn.connect_clicked(move |_| {
            { let mut st = a.state.borrow_mut(); let s = &mut st.settings; s.api_base = DEFAULT_API.into(); s.site_base = DEFAULT_SITE.into(); s.image_base = DEFAULT_IMAGE.into(); s.mikan_base = DEFAULT_MIKAN.into(); s.player = "ffplay".into(); st.save(); }
            net::set_api_base(DEFAULT_API);
            a.toast("已恢复默认网络与镜像设置"); a.render();
        }); }
        let probe_btn = btn("检测当前 API 可用性", "btn-soft");
        { let a = self.clone(); probe_btn.connect_clicked(move |_| {
            let tx = a.tx.clone(); let _ = &tx;
            let st = a.state.borrow().settings.clone();
            std::thread::spawn(move || { let res = net::calendar(&st); let msg = match res { Ok(d) => format!("API 可用：{} 天放送日历，当前源 {}", d.days.len(), d.source), Err(e) => format!("API 检测失败：{e}") }; let _ = tx.send(UiMsg::Toast(msg)); });
            a.toast("正在检测 Bangumi API 镜像…");
        }); }
        nacts.pack_start(&save_btn, false, false, 0); nacts.pack_start(&reset_btn, false, false, 0); nacts.pack_start(&probe_btn, false, false, 0);
        netcard.pack_start(&nacts, false, false, 0);
        self.content.pack_start(&netcard, false, false, 0);

        // 账号
        let acccard = vbox(10); acccard.style_context().add_class("setting-card");
        acccard.pack_start(&lbl("Bangumi 账号", "setting-title"), false, false, 0);
        if let Some(acc) = &account {
            let masked = if acc.token.chars().count() > 10 { format!("{}…{}", acc.token.chars().take(4).collect::<String>(), acc.token.chars().rev().take(4).collect::<String>()) } else { "••••••".into() };
            acccard.pack_start(&lbl(&format!("已登录：{}（@{}）· 用户 ID {} · Token {}", if acc.nickname.is_empty() { acc.username.clone() } else { acc.nickname.clone() }, acc.username, acc.user_id, masked), ""), false, false, 0);
            let arow = hbox(8);
            let sync = btn("↻ 同步账号收藏状态", "btn-soft"); { let a = self.clone(); let acc2 = acc.clone(); sync.connect_clicked(move |_| a.sync_account(&acc2)); }
            let logout = btn("退出登录", "btn-ghost"); { let a = self.clone(); logout.connect_clicked(move |_| { a.state.borrow_mut().account = None; a.state.borrow().save(); a.toast("已退出登录"); a.render(); }); }
            arow.pack_start(&sync, false, false, 0); arow.pack_start(&logout, false, false, 0);
            acccard.pack_start(&arow, false, false, 0);
        } else {
            acccard.pack_start(&lbl("未登录。本地收藏、观看进度与 BMF 订阅无需登录即可使用；如需导入 Bangumi 账号收藏，请使用自己的 Personal Access Token 登录（原生版不内置 OAuth 凭证，不伪造账号登录）。", "setting-sub"), false, false, 0);
            let login = btn("登录 Bangumi（Token）", "btn-primary"); login.set_halign(gtk::Align::Start); { let a = self.clone(); login.connect_clicked(move |_| a.show_token_dialog()); }
            acccard.pack_start(&login, false, false, 0);
        }
        self.content.pack_start(&acccard, false, false, 0);

        // RSS / BMF 行为
        let rsscard = vbox(9); rsscard.style_context().add_class("setting-card");
        rsscard.pack_start(&lbl("RSS & BMF 默认行为", "setting-title"), false, false, 0);
        rsscard.pack_start(&lbl("AniBT RSS 默认请求 language=CHS & language=CHT 双语资源；Mikan 默认优先配置地址，超时后自动回退 mikanime.tv / mikanani.me；Comicat 默认 /rss.xml。BMF 订阅支持每行一个 RSS 地址与本地目录扫描。", "setting-sub"), false, false, 0);
        let brow = hbox(8);
        let go_bmf = btn("打开 BMF 工作台", "btn-soft"); { let a = self.clone(); go_bmf.connect_clicked(move |_| { a.navigate(Page::Rss); }); }
        let go_feed = btn("打开资源源（AniBT / Mikan / Comicat / Anime Garden）", "btn-soft");
        { let a = self.clone(); go_feed.connect_clicked(move |_| { a.select_rss_tab("anibt"); }); }
        let checkall = btn("立即检查全部订阅", "btn-primary"); { let a = self.clone(); checkall.connect_clicked(move |_| a.load_bmf()); }
        brow.pack_start(&go_bmf, false, false, 0); brow.pack_start(&go_feed, false, false, 0); brow.pack_start(&checkall, false, false, 0);
        rsscard.pack_start(&brow, false, false, 0);
        rsscard.pack_start(&lbl("限制说明：上游的 BMF 后台自动调度、Tracker/Peer 详情与后台下载引擎未移植；订阅资源检查为手动触发，磁力/种子交给外部 BT 客户端，HTTP 直链由内置下载队列处理。", "dim"), false, false, 0);
        self.content.pack_start(&rsscard, false, false, 0);

        // 存储与缓存
        let store = vbox(9); store.style_context().add_class("setting-card");
        store.pack_start(&lbl("存储与缓存", "setting-title"), false, false, 0);
        let state_size = std::fs::metadata(state_path()).map(|m| m.len()).unwrap_or(0);
        let dl_bytes: u64 = self.state.borrow().downloads.iter().map(|t| std::fs::metadata(&t.path).map(|m| m.len()).unwrap_or(0)).sum();
        store.pack_start(&lbl(&format!("数据目录：{}", data_dir().to_string_lossy()), "setting-sub"), false, false, 0);
        store.pack_start(&lbl(&format!("state.json：{} · 收藏 {} 部 · BMF 订阅 {} 个 · 下载任务 {} 个（已下载文件 {}）· 播放记录 {} 条", fmt_bytes(state_size), self.state.borrow().collections.len(), self.state.borrow().subscriptions.len(), self.state.borrow().downloads.len(), fmt_bytes(dl_bytes), self.state.borrow().history.len()), "setting-sub"), false, false, 0);
        let srow = hbox(8);
        let odir = btn("打开数据目录", "btn-soft"); { let d = data_dir().to_string_lossy().to_string(); odir.connect_clicked(move |_| { let _ = std::fs::create_dir_all(&d); let _ = net::open_path(&d); }); }
        let odl = btn("打开下载目录", "btn-soft"); { let d = downloads_dir().to_string_lossy().to_string(); odl.connect_clicked(move |_| { let _ = std::fs::create_dir_all(&d); let _ = net::open_path(&d); }); }
        let cleandl = btn("清理下载记录", "btn-ghost"); { let a = self.clone(); cleandl.connect_clicked(move |_| { a.state.borrow_mut().downloads.retain(|t| t.status == "running"); a.state.borrow().save(); a.toast("已清理已结束的下载记录（磁盘文件保留）"); a.render(); }); }
        let clearhist = btn("清空播放记录", "btn-ghost"); { let a = self.clone(); clearhist.connect_clicked(move |_| { a.state.borrow_mut().history.clear(); a.state.borrow().save(); a.toast("播放记录已清空"); a.render(); }); }
        srow.pack_start(&odir, false, false, 0); srow.pack_start(&odl, false, false, 0); srow.pack_start(&cleandl, false, false, 0); srow.pack_start(&clearhist, false, false, 0);
        store.pack_start(&srow, false, false, 0);
        self.content.pack_start(&store, false, false, 0);

        // 应用徽章 / 关于
        let appcard = vbox(10); appcard.style_context().add_class("card");
        let inner = hbox(16);
        let logo = gtk::Image::from_pixbuf(Some(&gdk_pixbuf::Pixbuf::from_read(&include_bytes!("../assets/logo.png")[..]).unwrap()));
        logo.set_pixel_size(76);
        let logo_box = hbox(0); logo_box.style_context().add_class("app-badge"); logo_box.pack_start(&logo, false, false, 0);
        inner.pack_start(&logo_box, false, false, 0);
        let about = vbox(4); about.set_hexpand(true);
        about.pack_start(&lbl("BangumiToday 原生版", "subtitle"), false, false, 0);
        about.pack_start(&lbl(&format!("版本 {VERSION} · 上游基线 BTMuli/BangumiToday {UPSTREAM_VERSION}（MIT License）"), "caption"), false, false, 0);
        about.pack_start(&lbl("按上游 Flutter 项目源码语义用 Rust + GTK3 原生重做：放送日历、排行榜、搜索、条目详情、收藏进度、RSS & BMF、下载与播放记录，无 WebView / 网页壳。", "muted"), false, false, 0);
        let btns = hbox(6);
        let gh = btn("↗ 上游 GitHub 仓库", "btn-soft"); gh.connect_clicked(move |_| { let _ = net::open_external("https://github.com/BTMuli/BangumiToday"); });
        let site = btn("↗ Bangumi 官网", "btn-soft"); site.connect_clicked(move |_| { let _ = net::open_external("https://bgm.tv/"); });
        let upd = btn("↻ 检测更新", "btn-soft");
        { let a = self.clone(); upd.connect_clicked(move |_| {
            let tx = a.tx.clone();
            std::thread::spawn(move || {
                let msg = match net::fetch_text("https://api.github.com/repos/BTMuli/BangumiToday/releases/latest", 12, None) {
                    Ok(t) => match serde_json::from_str::<serde_json::Value>(&t) {
                        Ok(v) => {
                            let tag = v.get("tag_name").and_then(|x| x.as_str()).unwrap_or("未知");
                            let name = v.get("name").and_then(|x| x.as_str()).unwrap_or("");
                            format!("上游最新 Release：{tag} {name}（当前原生版 v{VERSION}，上游基线 {UPSTREAM_VERSION}；原生版为独立重做，不继承上游安装包）")
                        }
                        Err(e) => format!("解析更新信息失败：{e}"),
                    },
                    Err(e) => format!("检测更新失败：{e}"),
                };
                let _ = tx.send(UiMsg::Toast(msg));
            });
            a.toast("正在向 GitHub API 检测上游更新…");
        }); }
        btns.pack_start(&gh, false, false, 0); btns.pack_start(&site, false, false, 0); btns.pack_start(&upd, false, false, 0);
        about.pack_start(&btns, false, false, 0);
        inner.pack_start(&about, true, true, 0);
        appcard.pack_start(&inner, false, false, 0);
        self.content.pack_start(&appcard, false, false, 0);

        // 功能边界（如实披露）
        let scope = vbox(6); scope.style_context().add_class("banner-info");
        scope.pack_start(&lbl("原生版与上游的差异（如实披露）", "h3"), false, false, 0);
        for line in [
            "• 账号：上游 OAuth 依赖外部注入的 getBgmAppId()/secret；原生版不内置客户端凭证，改为本机收藏 + 可选个人 Token（调用 /v0/me 验证，支持导入收藏状态）。",
            "• 播放：不内嵌 libmpv / media_kit，不移植 Anime4K / AnimeJaNai 超分；本地视频调用系统 ffplay 或 mpv 外部播放器，播放记录由本应用维护。",
            "• 下载：不含 BitTorrent DHT/Peer 引擎；HTTP(S) 种子与直链由内置 Rust 下载队列下载，磁力链接复制/交给 qBittorrent 等外部客户端。",
            "• 数据源：官方 api.bgm.tv 在部分网络超时，请求自动回退到 bgmapi.anibt.net 等镜像；镜像无 P1 浏览接口时排行榜自动回退到 /v0/search/subjects。Mikan 地址不可达时自动回退 mikanime.tv / mikanani.me。",
            "• 未移植：bangumi-data 放送时间星期补全、BMF 后台自动调度与 Tracker/Peer 详情、应用内字体/主题资源包、Windows/macOS 托盘与关闭最小化、开发者工具与脚本扩展。",
        ] { let l = lbl(line, "caption"); l.set_line_wrap(true); l.set_max_width_chars(110); scope.pack_start(&l, false, false, 0); }
        self.content.pack_start(&scope, false, false, 0);
    }
}