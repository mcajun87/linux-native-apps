//! 对话框：登录（QQ authst/uin、网易云 MUSIC_U）、确认框
use crate::app::{App, BgEvent};
use crate::net;
use gtk::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;
type SharedApp = Rc<RefCell<App>>;

pub fn confirm(rc: &SharedApp, parent: &impl IsA<gtk::Widget>, title: &str, message: &str, action: &str, on_ok: impl FnOnce() + 'static) {
    let win = rc.borrow().window.clone();
    let dlg = gtk::Dialog::with_buttons(Some(title), Some(&win), gtk::DialogFlags::MODAL | gtk::DialogFlags::DESTROY_WITH_PARENT, &[("取消", gtk::ResponseType::Cancel), (action, gtk::ResponseType::Accept)]);
    dlg.set_default_size(420, -1);
    let area = dlg.content_area(); let vb = gtk::Box::new(gtk::Orientation::Vertical, 10); vb.set_border_width(18);
    let l = gtk::Label::new(Some(message)); l.set_line_wrap(true); l.set_max_width_chars(44); l.set_halign(gtk::Align::Start); l.style_context().add_class("small");
    vb.pack_start(&l, false, false, 0); area.pack_start(&vb, true, true, 0);
    let once = std::cell::Cell::new(Some(on_ok));
    dlg.connect_response(move |d, resp| { d.close(); if resp == gtk::ResponseType::Accept { if let Some(f) = once.take() { f(); } } });
    dlg.show_all();
    let _ = parent;
}

pub fn show_login_dialog(rc: &SharedApp, which: &str) {
    let parent = rc.borrow().window.clone();
    let dlg = gtk::Dialog::with_buttons(Some("登录凭据（Linux 手动配置）"), Some(&parent), gtk::DialogFlags::MODAL | gtk::DialogFlags::DESTROY_WITH_PARENT, &[("关闭", gtk::ResponseType::Close)]);
    dlg.set_default_size(560, -1);
    let area = dlg.content_area();
    let root = gtk::Box::new(gtk::Orientation::Vertical, 14); root.set_border_width(18);
    let intro = gtk::Label::new(Some("上游 Windows 版通过扫描 QQMusic.exe / cloudmusic.exe 进程内存自动获取登录态；Linux 没有这些客户端，也无法跨平台读取其内存。这里改为手动粘贴，保存后与上游一致按 30 分钟本地缓存并在到期后重新检测（凭据文件权限 0600）。"));
    intro.set_line_wrap(true); intro.set_max_width_chars(64); intro.set_halign(gtk::Align::Start); intro.style_context().add_class("small"); intro.style_context().add_class("dim");
    root.pack_start(&intro, false, false, 0);

    let (qq_authst, qq_uin, ne_mu) = { let a = rc.borrow(); (a.qq_login.authst.clone(), a.qq_login.uin.clone(), a.ne_login.music_u.clone()) };

    // QQ 音乐卡片
    let qq_card = gtk::Box::new(gtk::Orientation::Vertical, 8); qq_card.style_context().add_class("glass-card");
    let qh = gtk::Label::new(None); qh.set_markup("<b>QQ 音乐</b>"); qh.set_halign(gtk::Align::Start); qh.style_context().add_class("section-title");
    let qd = gtk::Label::new(Some("在已登录 QQ 音乐的电脑/手机上抓取 authst（即 qm_keyst / qqmusic_key）与 uin（QQ 号），也支持环境变量 YOUZI_QQ_AUTHST / YOUZI_QQ_UIN / YOUZI_QQ_VIP=1。")); qd.set_line_wrap(true); qd.set_max_width_chars(62); qd.set_halign(gtk::Align::Start); qd.style_context().add_class("tiny"); qd.style_context().add_class("dim");
    let auth_entry = gtk::Entry::new(); auth_entry.set_placeholder_text(Some("authst / qm_keyst")); auth_entry.set_text(&qq_authst);
    let uin_entry = gtk::Entry::new(); uin_entry.set_placeholder_text(Some("uin（QQ 号，数字）")); uin_entry.set_text(&qq_uin);
    let vip_chk = gtk::CheckButton::with_label("该账号为 VIP（仅影响侧栏显示）"); vip_chk.set_active(rc.borrow().qq_login.vip);
    let qrow = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let qsave = gtk::Button::with_label("保存 QQ 登录态"); qsave.style_context().add_class("primary");
    let qclear = gtk::Button::with_label("清除 QQ 凭据"); qclear.style_context().add_class("ghost");
    let qnote = gtk::Label::new(Some("保存后点击侧栏登录卡片可按新凭据重新检测")); qnote.style_context().add_class("tiny"); qnote.style_context().add_class("dim");
    qrow.pack_start(&qsave, false, false, 0); qrow.pack_start(&qclear, false, false, 0);
    qq_card.pack_start(&qh, false, false, 0); qq_card.pack_start(&qd, false, false, 0); qq_card.pack_start(&auth_entry, false, false, 0); qq_card.pack_start(&uin_entry, false, false, 0); qq_card.pack_start(&vip_chk, false, false, 0); qq_card.pack_start(&qrow, false, false, 0); qq_card.pack_start(&qnote, false, false, 0);
    { let rc2 = rc.clone(); let a_e = auth_entry.clone(); let u_e = uin_entry.clone(); let v = vip_chk.clone(); let dlg2 = dlg.clone();
        qsave.connect_clicked(move |_| {
            let auth = a_e.text().trim().to_string(); let uin = u_e.text().trim().to_string();
            if auth.is_empty() || uin.is_empty() { rc2.borrow().toast("authst 和 uin 都不能为空"); return; }
            net::save_qq_cred(&auth, &uin, v.is_active());
            { let mut a = rc2.borrow_mut(); a.detect_qq_login(); a.toast("QQ 音乐登录态已保存（本地 0600 权限）"); }
            dlg2.response(gtk::ResponseType::Close);
        }); }
    { let rc2 = rc.clone(); let a_e = auth_entry.clone(); let u_e = uin_entry.clone();
        qclear.connect_clicked(move |_| { net::clear_qq_cred(); a_e.set_text(""); u_e.set_text(""); { let mut a = rc2.borrow_mut(); a.detect_qq_login(); a.toast("已清除 QQ 音乐本地凭据"); } }); }
    root.pack_start(&qq_card, false, false, 0);

    // 网易云卡片
    let ne_card = gtk::Box::new(gtk::Orientation::Vertical, 8); ne_card.style_context().add_class("glass-card");
    let nh = gtk::Label::new(None); nh.set_markup("<b>网易云音乐</b>"); nh.set_halign(gtk::Align::Start); nh.style_context().add_class("section-title");
    let nd = gtk::Label::new(Some("粘贴网页版/客户端 Cookie 里的 MUSIC_U（通常为很长的十六进制串）。保存时会调用 /nuser/account/get 验证昵称与 VIP；也支持环境变量 YOUZI_NE_MUSIC_U。")); nd.set_line_wrap(true); nd.set_max_width_chars(62); nd.set_halign(gtk::Align::Start); nd.style_context().add_class("tiny"); nd.style_context().add_class("dim");
    let mu_entry = gtk::Entry::new(); mu_entry.set_placeholder_text(Some("MUSIC_U")); mu_entry.set_text(&ne_mu);
    let nrow = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let nsave = gtk::Button::with_label("验证并保存网易云凭据"); nsave.style_context().add_class("primary");
    let nclear = gtk::Button::with_label("清除网易云凭据"); nclear.style_context().add_class("ghost");
    let nnote = gtk::Label::new(Some("验证需要访问网易云接口；验证失败会提示原因，不会写入无效凭据")); nnote.style_context().add_class("tiny"); nnote.style_context().add_class("dim");
    nrow.pack_start(&nsave, false, false, 0); nrow.pack_start(&nclear, false, false, 0);
    ne_card.pack_start(&nh, false, false, 0); ne_card.pack_start(&nd, false, false, 0); ne_card.pack_start(&mu_entry, false, false, 0); ne_card.pack_start(&nrow, false, false, 0); ne_card.pack_start(&nnote, false, false, 0);
    { let rc2 = rc.clone(); let e = mu_entry.clone(); let dlg2 = dlg.clone();
        nsave.connect_clicked(move |_| {
            let mu = e.text().trim().to_string();
            if mu.is_empty() { rc2.borrow().toast("MUSIC_U 不能为空"); return; }
            rc2.borrow().toast("正在验证网易云登录态…");
            dlg2.response(gtk::ResponseType::Close);
            let tx = crate::ui::bg_sender();
            std::thread::spawn(move || {
                let mut ne = net::ne_verify(&mu);
                if ne.found { ne.music_u = mu; net::save_ne_cred(&ne); }
                let _ = tx.send(BgEvent::NeLoginDone { ne, from_dialog: true });
            });
        }); }
    { let rc2 = rc.clone(); let e = mu_entry.clone();
        nclear.connect_clicked(move |_| { net::clear_ne_cred(); e.set_text(""); { let mut a = rc2.borrow_mut(); a.detect_ne_login(); a.toast("已清除网易云本地凭据"); } }); }
    root.pack_start(&ne_card, false, false, 0);

    let tip = gtk::Label::new(Some("也可以用环境变量启动：YOUZI_QQ_AUTHST=… YOUZI_QQ_UIN=… YOUZI_NE_MUSIC_U=… youjmusic-native")); tip.set_line_wrap(true); tip.set_max_width_chars(64); tip.set_halign(gtk::Align::Start); tip.style_context().add_class("tiny"); tip.style_context().add_class("dim");
    root.pack_start(&tip, false, false, 0);

    area.pack_start(&root, true, true, 0);
    dlg.connect_response(move |d, _| d.close());
    dlg.show_all();
    let _ = which;
}