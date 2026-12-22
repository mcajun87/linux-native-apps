//! 合并页：Nyaa 资源搜索（HoshimiNest）、规则化追番订阅（AniPlay）、MKV 轨道工坊（HoshimiNest）。
use crate::app::*;
use crate::extra;
use crate::net;
use crate::model::*;
use gtk::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

fn fmt_count(n: i64) -> String { if n >= 10000 { format!("{:.1}万", n as f64 / 10000.0) } else { n.to_string() } }

impl App {
    // ───────────────────────── Nyaa 资源搜索 ─────────────────────────
    pub fn render_nyaa(self: &Rc<Self>) {
        let head = self.page_header("Nyaa 资源搜索", "HoshimiNest 并入 · nyaa.si 动画资源（1_2 分类）· 磁力可用 aria2c 直接下载 · 种子进下载管理");
        self.content.pack_start(&head, false, false, 0);
        let (query, loading, err, data, searched) = { let ui = self.ui.borrow(); (ui.nyaa_query.clone(), ui.nyaa_loading, ui.nyaa_err.clone(), ui.nyaa_data.clone(), ui.nyaa_searched) };
        let bar = hbox(8);
        let qe = entry(&query, "输入番名 / 罗马音 / 字幕组，例如：Frieren", "input");
        qe.set_hexpand(true);
        let sb = btn("搜索", "btn-accent");
        let do_search = {
            let a = self.clone(); let qe2 = qe.clone();
            move || {
                let q = qe2.text().to_string().trim().to_string();
                if q.is_empty() { a.toast("请输入搜索关键词"); return; }
                let token = { let mut ui = a.ui.borrow_mut(); ui.nyaa_query = q.clone(); ui.nyaa_loading = true; ui.nyaa_err.clear(); ui.nyaa_token += 1; ui.nyaa_token };
                a.render();
                let tx = a.tx.clone();
                std::thread::spawn(move || { let res = extra::nyaa_search(&q); let _ = tx.send(UiMsg::Nyaa { token, res }); });
            }
        };
        { let f = do_search.clone(); sb.connect_clicked(move |_| f()); }
        { let f = do_search.clone(); qe.connect_activate(move |_| f()); }
        bar.pack_start(&qe, true, true, 0); bar.pack_start(&sb, false, false, 0);
        self.content.pack_start(&bar, false, false, 0);
        let chips = hbox(8);
        chips.pack_start(&lbl("快捷：", "caption"), false, false, 0);
        for kw in ["葬送的芙莉莲", "药屋少女", "间谍过家家", "Frieren", "Dandadan"] {
            let b = btn(kw, "btn-soft");
            { let a = self.clone(); let e = qe.clone(); let f = do_search.clone(); b.connect_clicked(move |_| { e.set_text(kw); let _ = &a; f(); }); }
            chips.pack_start(&b, false, false, 0);
        }
        self.content.pack_start(&chips, false, false, 0);
        if loading {
            self.content.pack_start(&lbl("正在请求 Nyaa.si…", "muted"), false, false, 0);
            return;
        }
        if !err.is_empty() {
            self.content.pack_start(&lbl(&format!("搜索失败：{err}"), "error"), false, false, 0);
            return;
        }
        if !searched {
            let tip = lbl("输入关键词开始搜索；结果可直接「磁力下载」（检测到 aria2c 时自动调用，否则复制磁力链接）或下载 .torrent 到下载管理。", "muted"); tip.set_line_wrap(true);
            self.content.pack_start(&tip, false, false, 0);
            return;
        }
        self.content.pack_start(&lbl(&format!("共 {} 条结果 · 按 Nyaa 默认排序", data.len()), "caption"), false, false, 0);
        if data.is_empty() { self.content.pack_start(&lbl("没有找到匹配资源，换个关键词试试。", "muted"), false, false, 0); return; }
        for it in data.iter().take(80) {
            let card = vbox(6); card.style_context().add_class("row-card");
            let title = lbl_selectable(&it.name, "rss-title"); title.set_line_wrap(true);
            card.pack_start(&title, false, false, 0);
            let meta = format!("{} · {} · 做种 {} / 下载 {} / 完成 {}", it.size, it.date, fmt_count(it.seeders), fmt_count(it.leechers), it.completed);
            card.pack_start(&lbl(&meta, "caption"), false, false, 0);
            let row = hbox(8);
            if !it.magnet.is_empty() {
                let bm = btn("磁力下载", "btn-accent");
                { let a = self.clone(); let m = it.magnet.clone(); let n = it.name.clone(); bm.connect_clicked(move |_| a.start_download(&n, &m, "magnet", &format!("{}.torrent", sanitize_name(&n)))); }
                row.pack_start(&bm, false, false, 0);
                let bc = btn("复制磁力", "btn-soft");
                { let a = self.clone(); let m = it.magnet.clone(); bc.connect_clicked(move |_| a.copy_clipboard(&m, "磁力链接")); }
                row.pack_start(&bc, false, false, 0);
            }
            if !it.link.is_empty() {
                let bt = btn("下载种子", "btn-soft");
                { let a = self.clone(); let l = it.link.clone(); let n = it.name.clone(); bt.connect_clicked(move |_| a.start_download(&n, &l, "torrent", &format!("{}.torrent", sanitize_name(&n)))); }
                row.pack_start(&bt, false, false, 0);
                let bo = btn("打开详情页", "btn-soft");
                { let l = it.link.clone(); bo.connect_clicked(move |_| { let _ = net::open_external(&l); }); }
                row.pack_start(&bo, false, false, 0);
            }
            card.pack_start(&row, false, false, 0);
            self.content.pack_start(&card, false, false, 0);
        }
    }

    // ───────────────────────── 规则化追番订阅（AniPlay） ─────────────────────────
    pub fn render_subscribe(self: &Rc<Self>) {
        let head = self.page_header("追番订阅", "AniPlay 并入 · 规则化自动追番：Mikan 搜索 → 字幕组/分辨率过滤 → 已下过去重 → 自动下载新集（30 分钟轮询）");
        self.content.pack_start(&head, false, false, 0);
        let rules = self.sub_rules.borrow().clone();
        let top = hbox(8);
        let add = btn("＋ 添加订阅规则", "btn-accent");
        { let a = self.clone(); add.connect_clicked(move |_| a.add_sub_dialog()); }
        top.pack_start(&add, false, false, 0);
        let check_all = btn("立即检查全部启用规则", "btn-soft");
        { let a = self.clone(); check_all.connect_clicked(move |_| {
            let ids: Vec<u64> = a.sub_rules.borrow().iter().filter(|r| r.enabled).map(|r| r.id).collect();
            if ids.is_empty() { a.toast("没有启用的订阅规则"); return; }
            for id in &ids { a.spawn_sub_check(*id); }
            a.toast(&format!("已开始检查 {} 条订阅规则…", ids.len()));
        }); }
        top.pack_start(&check_all, false, false, 0);
        let tool = if extra::aria2_available() { "aria2c：已检测到（磁力直接下载）" } else { "aria2c：未检测到（磁力将复制到剪贴板）" };
        top.pack_end(&lbl(tool, "caption"), false, false, 0);
        self.content.pack_start(&top, false, false, 0);
        let hint = lbl("规则保存在本机 subs.json。每次检查会抓取 Mikan 搜索结果，过滤字幕组/分辨率，只下载从未见过的新资源；种子由下载管理下载，完成后可到「播放」页观看。", "muted"); hint.set_line_wrap(true);
        self.content.pack_start(&hint, false, false, 0);
        if rules.is_empty() {
            let card = vbox(6); card.style_context().add_class("row-card");
            card.pack_start(&lbl("还没有订阅规则", "rss-title"), false, false, 0);
            card.pack_start(&lbl("点击「＋ 添加订阅规则」，例如关键词「葬送的芙莉莲」、字幕组「ANi」、分辨率「1080」。", "muted"), false, false, 0);
            self.content.pack_start(&card, false, false, 0);
            return;
        }
        let running: Vec<u64> = self.sub_running.borrow().iter().cloned().collect();
        for r in rules {
            let card = vbox(7); card.style_context().add_class("row-card");
            let h = hbox(8);
            let title = lbl(&format!("{}  ·  {}", r.name, r.keyword), "rss-title"); title.set_hexpand(true);
            h.pack_start(&title, false, false, 0);
            let en = gtk::CheckButton::with_label("启用");
            en.set_active(r.enabled);
            { let a = self.clone(); let id = r.id; en.connect_toggled(move |c| { let mut rules = a.sub_rules.borrow_mut(); if let Some(x) = rules.iter_mut().find(|x| x.id == id) { x.enabled = c.is_active(); } extra::save_rules(&rules); }); }
            h.pack_end(&en, false, false, 0);
            card.pack_start(&h, false, false, 0);
            let filter = format!("字幕组：{} ｜ 分辨率：{} ｜ 每次最多 {} 集 ｜ 已见 {} 条 ｜ 已下载 {} 条 ｜ 上次检查：{}",
                if r.subgroup.trim().is_empty() { "不限".into() } else { r.subgroup.clone() },
                if r.resolution.trim().is_empty() { "不限".into() } else { r.resolution.clone() },
                r.max_per_check, r.seen.len(), r.download_count,
                if r.last_check.is_empty() { "尚未检查".into() } else { r.last_check.clone() });
            card.pack_start(&lbl(&filter, "caption"), false, false, 0);
            let row = hbox(8);
            let ck = btn(if running.contains(&r.id) { "检查中…" } else { "立即检查" }, "btn-soft");
            { let a = self.clone(); let id = r.id; ck.connect_clicked(move |_| { a.spawn_sub_check(id); a.toast("已开始检查，请稍候…"); }); }
            row.pack_start(&ck, false, false, 0);
            let clr = btn("清空已下记录", "btn-soft");
            { let a = self.clone(); let id = r.id; clr.connect_clicked(move |_| { { let mut rules = a.sub_rules.borrow_mut(); if let Some(x) = rules.iter_mut().find(|x| x.id == id) { x.seen.clear(); x.download_count = 0; } extra::save_rules(&rules); } a.toast("已清空去重记录"); a.render(); }); }
            row.pack_start(&clr, false, false, 0);
            let del = btn("删除规则", "btn-soft");
            { let a = self.clone(); let id = r.id; del.connect_clicked(move |_| { { let mut rules = a.sub_rules.borrow_mut(); rules.retain(|x| x.id != id); extra::save_rules(&rules); } a.toast("规则已删除"); a.render(); }); }
            row.pack_end(&del, false, false, 0);
            card.pack_start(&row, false, false, 0);
            self.content.pack_start(&card, false, false, 0);
        }
    }

    fn add_sub_dialog(self: &Rc<Self>) {
        let dlg = gtk::Dialog::with_buttons(Some("添加追番订阅规则"), Some(&self.window), gtk::DialogFlags::MODAL | gtk::DialogFlags::DESTROY_WITH_PARENT, &[("取消", gtk::ResponseType::Cancel), ("保存", gtk::ResponseType::Accept)]);
        dlg.set_default_size(540, 420);
        let form = vbox(8); form.set_border_width(14);
        form.pack_start(&lbl("规则名称（必填）", "caption"), false, false, 0);
        let name_e = entry("", "例如：芙莉莲 第二季", "input"); form.pack_start(&name_e, false, false, 0);
        form.pack_start(&lbl("搜索关键词（必填，用于 Mikan /RSS/Search）", "caption"), false, false, 0);
        let kw_e = entry("", "例如：葬送的芙莉莲", "input"); form.pack_start(&kw_e, false, false, 0);
        form.pack_start(&lbl("字幕组关键词（逗号分隔，留空不限）", "caption"), false, false, 0);
        let sg_e = entry("", "例如：ANi, 喵萌奶茶屋, 千夏", "input"); form.pack_start(&sg_e, false, false, 0);
        form.pack_start(&lbl("分辨率（留空不限）", "caption"), false, false, 0);
        let res_e = entry("", "例如：1080 / 4K / 2160", "input"); form.pack_start(&res_e, false, false, 0);
        form.pack_start(&lbl("每次检查最多自动下载几集（1-10）", "caption"), false, false, 0);
        let max_e = entry("2", "2", "input"); form.pack_start(&max_e, false, false, 0);
        let tip = lbl("保存后默认启用；应用启动时及之后每 30 分钟自动轮询一次。", "muted"); form.pack_start(&tip, false, false, 0);
        dlg.content_area().pack_start(&form, true, true, 0);
        dlg.show_all();
        let a = self.clone();
        let (n2, k2, s2, r2, m2) = (name_e.clone(), kw_e.clone(), sg_e.clone(), res_e.clone(), max_e.clone());
        dlg.connect_response(move |d, resp| {
            if resp == gtk::ResponseType::Accept {
                let name = n2.text().to_string().trim().to_string();
                let keyword = k2.text().to_string().trim().to_string();
                if name.is_empty() || keyword.is_empty() { a.toast("请填写规则名称与搜索关键词"); return; }
                let id = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(1);
                let max = m2.text().to_string().trim().parse::<u32>().unwrap_or(2).clamp(1, 10);
                {
                    let mut rules = a.sub_rules.borrow_mut();
                    rules.insert(0, extra::SubRule { id, name: name.clone(), keyword, subgroup: s2.text().to_string().trim().to_string(), resolution: r2.text().to_string().trim().to_string(), enabled: true, max_per_check: max, seen: Vec::new(), last_check: String::new(), last_ts: 0, download_count: 0 });
                    extra::save_rules(&rules);
                }
                d.close();
                a.toast(&format!("已添加订阅规则：「{name}」"));
                a.render();
                a.spawn_sub_check(id);
            } else { d.close(); }
        });
    }

    // ───────────────────────── MKV 轨道工坊（HoshimiNest） ─────────────────────────
    pub fn render_mkv(self: &Rc<Self>) {
        let head = self.page_header("MKV 轨道工坊", "HoshimiNest 并入 · ffprobe 轨道识别 + ffmpeg -c copy 无损合并（视频/音频保留，B 版字幕设为默认轨）");
        self.content.pack_start(&head, false, false, 0);
        let a_path: Rc<RefCell<String>> = Rc::new(RefCell::new(String::new()));
        let b_path: Rc<RefCell<String>> = Rc::new(RefCell::new(String::new()));
        let card = vbox(10); card.style_context().add_class("row-card");

        // A 版
        let ra = hbox(8);
        let la = lbl("A 版（视频/正片，必选）", "caption"); la.set_size_request(190, -1);
        let a_lbl = lbl("尚未选择文件", "muted"); a_lbl.set_hexpand(true); a_lbl.set_ellipsize(gtk::pango::EllipsizeMode::Middle);
        let ba = btn("选择 A 版…", "btn-soft");
        { let w = self.window.clone(); let p = a_path.clone(); let l = a_lbl.clone(); ba.connect_clicked(move |_| { if let Some(f) = choose_file(&w, "选择 A 版视频/主文件") { *p.borrow_mut() = f.clone(); l.set_text(&f); } }); }
        ra.pack_start(&la, false, false, 0); ra.pack_start(&a_lbl, true, true, 0); ra.pack_start(&ba, false, false, 0);
        card.pack_start(&ra, false, false, 0);

        // B 版
        let rb = hbox(8);
        let lb = lbl("B 版（字幕/附属 MKV，必选）", "caption"); lb.set_size_request(190, -1);
        let b_lbl = lbl("尚未选择文件", "muted"); b_lbl.set_hexpand(true); b_lbl.set_ellipsize(gtk::pango::EllipsizeMode::Middle);
        let bb = btn("选择 B 版…", "btn-soft");
        { let w = self.window.clone(); let p = b_path.clone(); let l = b_lbl.clone(); bb.connect_clicked(move |_| { if let Some(f) = choose_file(&w, "选择 B 版字幕 / MKV 文件") { *p.borrow_mut() = f.clone(); l.set_text(&f); } }); }
        rb.pack_start(&lb, false, false, 0); rb.pack_start(&b_lbl, true, true, 0); rb.pack_start(&bb, false, false, 0);
        card.pack_start(&rb, false, false, 0);

        // 输出
        let ro = hbox(8);
        let lo = lbl("输出文件", "caption"); lo.set_size_request(190, -1);
        let default_out = downloads_dir().join("merged.mkv").to_string_lossy().to_string();
        let out_e = entry(&default_out, "输出 .mkv 路径", "input"); out_e.set_hexpand(true);
        ro.pack_start(&lo, false, false, 0); ro.pack_start(&out_e, true, true, 0);
        card.pack_start(&ro, false, false, 0);

        let actions = hbox(8);
        let probe_btn = btn("识别两条文件轨道", "btn-soft");
        let merge_btn = btn("开始无损合并", "btn-accent");
        actions.pack_start(&probe_btn, false, false, 0); actions.pack_start(&merge_btn, false, false, 0);
        card.pack_start(&actions, false, false, 0);

        let tv = gtk::TextView::new(); tv.set_editable(false); tv.set_monospace(true); tv.set_wrap_mode(gtk::WrapMode::WordChar);
        tv.buffer().unwrap().set_text("等待操作：选择 A/B 两个文件后可先「识别两条文件轨道」，再「开始无损合并」。\n需要系统已安装 ffmpeg / ffprobe（mkvmerge 非必需）。");
        let sw = gtk::ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
        sw.set_policy(gtk::PolicyType::Automatic, gtk::PolicyType::Automatic); sw.set_min_content_height(220); sw.add(&tv);
        card.pack_start(&sw, true, true, 0);
        self.content.pack_start(&card, false, false, 0);

        let tip = lbl("合并规则（参照 HoshimiNest）：A 版保留全部视频/音频轨；B 版只抽取字幕轨并设第一条为默认；使用 ffmpeg -c copy 不重新编码；若 B 版为 ass/srt 等纯字幕会自动转为 ASS 封装。", "muted"); tip.set_line_wrap(true);
        self.content.pack_start(&tip, false, false, 0);

        // 识别
        { let ap = a_path.clone(); let bp = b_path.clone(); let tv2 = tv.clone(); let a = self.clone();
          probe_btn.connect_clicked(move |_| {
              let pa = ap.borrow().clone(); let pb = bp.borrow().clone();
              if pa.is_empty() || pb.is_empty() { a.toast("请先选择 A 版与 B 版文件"); return; }
              let mut text = String::new();
              text.push_str(&format!("【A 版】{}\n", pa));
              match extra::probe_tracks(&pa) { Ok(s) => text.push_str(&s), Err(e) => text.push_str(&format!("识别失败：{e}")) }
              text.push_str(&format!("\n\n【B 版】{}\n", pb));
              match extra::probe_tracks(&pb) { Ok(s) => text.push_str(&s), Err(e) => text.push_str(&format!("识别失败：{e}")) }
              tv2.buffer().unwrap().set_text(&text);
          }); }
        // 合并
        { let ap = a_path.clone(); let bp = b_path.clone(); let oe = out_e.clone(); let tv2 = tv.clone(); let a = self.clone();
          merge_btn.connect_clicked(move |_| {
              let pa = ap.borrow().clone(); let pb = bp.borrow().clone(); let out = oe.text().to_string().trim().to_string();
              if pa.is_empty() || pb.is_empty() { a.toast("请先选择 A 版与 B 版文件"); return; }
              if out.is_empty() { a.toast("请填写输出路径"); return; }
              tv2.buffer().unwrap().set_text(&format!("正在合并（-c copy 无损封装）…\nA: {pa}\nB: {pb}\n输出: {out}\n"));
              let slot: Arc<Mutex<Option<Result<String, String>>>> = Arc::new(Mutex::new(None));
              let slot2 = slot.clone(); let tx = a.tx.clone();
              std::thread::spawn(move || {
                  let r = extra::merge_mkv(&pa, &pb, &out);
                  if let Ok(mut g) = slot2.lock() { *g = Some(r.clone()); }
                  let _ = tx.send(UiMsg::MkvDone { res: r });
              });
              let tv3 = tv2.clone();
              gtk::glib::timeout_add_local(std::time::Duration::from_millis(200), move || {
                  if let Ok(mut g) = slot.lock() {
                      if let Some(r) = g.take() {
                          match r { Ok(msg) => tv3.buffer().unwrap().set_text(&format!("✅ {msg}\n")), Err(e) => tv3.buffer().unwrap().set_text(&format!("❌ 合并失败：{e}\n")) }
                          return gtk::glib::ControlFlow::Break;
                      }
                  }
                  gtk::glib::ControlFlow::Continue
              });
          }); }
    }
}

fn choose_file(parent: &gtk::Window, title: &str) -> Option<String> {
    let dlg = gtk::FileChooserDialog::new(Some(title), Some(parent), gtk::FileChooserAction::Open);
    dlg.add_buttons(&[("取消", gtk::ResponseType::Cancel), ("选择", gtk::ResponseType::Accept)]);
    let res = dlg.run();
    let path = if res == gtk::ResponseType::Accept { dlg.file().and_then(|f| f.path()).map(|p| p.to_string_lossy().to_string()) } else { None };
    dlg.close();
    path
}
