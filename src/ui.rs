use crate::app::*;
use crate::model::*;
use gtk::gdk;
use gtk::glib;
use gtk::pango;
use gtk::prelude::*;
use gtk::{
    Adjustment, Align, Box as GBox, Button, CssProvider, Entry, EventBox, Grid, Label, Orientation, Overlay, PolicyType,
    Popover, PositionType, ProgressBar, ReliefStyle, ScrolledWindow, Separator, Stack, StackTransitionType, Switch,
    TextView, Window, WindowPosition, WindowType, STYLE_PROVIDER_PRIORITY_APPLICATION,
};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

pub struct SimpleAction {
    pub label: String,
    pub primary: bool,
    pub action: Option<Rc<dyn Fn()>>,
}

pub struct Ui {
    pub window: Window,
    pub root_overlay: Overlay,
    pub wp_bg: gtk::Image,
    pub wp_tint: EventBox,
    pub wp: RefCell<Option<Rc<crate::wallpaper::WallpaperUi>>>,
    pub root: GBox,
    pub titlebar: GBox,
    pub btn_tb_min: Button,
    pub btn_tb_max: Button,
    pub btn_tb_close: Button,
    pub sidebar: GBox,
    pub sb_head_btn: Button,
    pub sb_search_box: GBox,
    pub sb_search_entry: Entry,
    pub sb_scroll: ScrolledWindow,
    pub nav_buttons: Vec<(Button, String)>,
    pub btn_create_project: Button,
    pub btn_proj_chev: Button,
    pub project_list_box: GBox,
    pub history_box: GBox,
    pub btn_account: Button,
    pub account_avatar: Label,
    pub account_name: Label,
    pub btn_settings: Button,
    pub btn_nav_back: Button,
    pub btn_nav_fwd: Button,
    pub btn_toggle_sidebar: Button,
    pub btn_head_new: Button,
    pub btn_head_more: Button,
    pub btn_head_share: Button,
    pub btn_head_call: Button,
    pub conv_title: Label,
    pub conv_sub: Label,
    pub content_stack: Stack,
    pub welcome_cards_box: Grid,
    pub welcome_env: Label,
    pub welcome_title: Label,
    pub tab_chat: Button,
    pub tab_work: Button,
    pub work_scroll: ScrolledWindow,
    pub thread_box: GBox,
    pub chat_scroll: ScrolledWindow,
    pub chat_box: GBox,
    pub cloud_page: GBox,
    pub btn_cloud_chat: Button,
    pub btn_cloud_wine: Button,
    pub btn_cloud_settings: Button,
    pub composer_wrap: GBox,
    pub composer: GBox,
    pub ctx_chips: GBox,
    pub prompt_overlay: Overlay,
    pub prompt_view: TextView,
    pub prompt_placeholder: Label,
    pub prompt_scroll: ScrolledWindow,
    pub btn_attach: Button,
    pub btn_work_pill: Button,
    pub work_pill_label: Label,
    pub btn_run_pill: Button,
    pub run_pill_label: Label,
    pub btn_project_pill: Button,
    pub project_pill_label: Label,
    pub btn_skill_pill: Button,
    pub btn_more_pill: Button,
    pub btn_model: Button,
    pub model_label: Label,
    pub btn_send: Button,
    pub send_label: Label,
    pub bench: GBox,
    pub bench_body: GBox,
    pub btn_bench_menu: Button,
    pub pop_proj: Popover,
    pub pop_proj_new: Button,
    pub pop_proj_folder: Button,
    pub pop_proj_list: GBox,
    pub pop_model: Popover,
    pub model_left_box: GBox,
    pub model_list_box: GBox,
    pub model_sub_open: RefCell<Option<String>>,
    pub pop_more: Popover,
    pub more_usage_lbl: Label,
    pub more_plan_btn: Button,
    pub more_goal_btn: Button,
    pub more_plan_check: Label,
    pub more_goal_check: Label,
    pub more_canvas_btn: Button,
    pub more_feedback_btn: Button,
    pub more_board_btn: Button,
    pub popovers: RefCell<Vec<Popover>>,
    pub settings_dialog: Window,
    pub simple_dialog: Window,
    pub settings_panel: Grid,
    pub settings_left: GBox,
    pub settings_nav: GBox,
    pub settings_title: Label,
    pub settings_content: GBox,
    pub settings_scroll: ScrolledWindow,
    pub settings_search: Entry,
    pub settings_acc_avatar: Label,
    pub settings_acc_name: Label,
    pub settings_acc_id: Label,
    pub settings_nav_buttons: RefCell<Vec<(Button, String)>>,
    pub simple_panel: GBox,
    pub simple_title: Label,
    pub simple_body: GBox,
    pub simple_foot: GBox,
    pub toast: Label,
    pub toast_seq: RefCell<u64>,
    pub settings_tab: RefCell<String>,
    pub settings_advanced_api: RefCell<bool>,
}

pub fn vbox(sp: i32) -> GBox {
    GBox::new(Orientation::Vertical, sp)
}

pub fn hbox(sp: i32) -> GBox {
    GBox::new(Orientation::Horizontal, sp)
}

pub fn label(text: &str, class: &str) -> Label {
    let l = Label::new(Some(text));
    if !class.is_empty() {
        l.style_context().add_class(class);
    }
    l
}

pub fn icon_button(class: &str, icon: &str) -> Button {
    let b = Button::new();
    b.set_relief(ReliefStyle::None);
    b.set_focus_on_click(false);
    b.style_context().add_class(class);
    let l = label(icon, "");
    b.add(&l);
    b
}

pub fn small_button(text: &str, primary: bool) -> Button {
    let b = Button::new();
    b.set_relief(ReliefStyle::None);
    b.set_focus_on_click(false);
    b.style_context().add_class("small-btn");
    if primary {
        b.style_context().add_class("primary");
    }
    let l = label(text, "");
    b.add(&l);
    b
}

pub fn menu_button(icon: &str, text: &str) -> Button {
    let b = Button::new();
    b.set_relief(ReliefStyle::None);
    b.set_focus_on_click(false);
    b.style_context().add_class("menu-btn");
    let row = hbox(8);
    row.set_hexpand(true);
    let ic = label(icon, "menu-ic");
    ic.set_size_request(20, -1);
    let t = label(text, "");
    t.set_halign(Align::Start);
    t.set_hexpand(true);
    row.add(&ic);
    row.add(&t);
    b.add(&row);
    b
}

pub fn pill_button(icon: &str, text: &str, with_dot: bool) -> (Button, Label) {
    let b = Button::new();
    b.set_relief(ReliefStyle::None);
    b.set_focus_on_click(false);
    b.style_context().add_class("pill");
    let row = hbox(4);
    let ic = label(icon, "pill-ic");
    row.add(&ic);
    let t = label(text, "");
    row.add(&t);
    if with_dot {
        let d = label("⌄", "pill-dot");
        row.add(&d);
    }
    b.add(&row);
    (b, t)
}

fn make_popover(anchor: &impl IsA<gtk::Widget>) -> Popover {
    let p = Popover::new(Some(anchor));
    p.set_modal(true);
    p.set_position(PositionType::Bottom);
    p
}

fn sep_h() -> Separator {
    let s = Separator::new(Orientation::Horizontal);
    s.style_context().add_class("pop-sep");
    s
}

impl Ui {
    pub fn new(data: &AppData) -> Rc<Ui> {
        let window = Window::new(WindowType::Toplevel);
        window.set_title("豆包");
        window.set_default_size(1280, 800);
        window.set_size_request(1040, 660);
        window.set_decorated(false);
        window.set_position(WindowPosition::Center);
        let root_overlay = Overlay::new();
        window.add(&root_overlay);

        // ---------------- title bar ----------------
        let titlebar = hbox(8);
        titlebar.style_context().add_class("titlebar");
        let tb_app = label("豆", "tb-app");
        tb_app.set_valign(Align::Center);
        titlebar.add(&tb_app);
        let tb_title = label("豆包", "tb-title");
        tb_title.set_valign(Align::Center);
        titlebar.add(&tb_title);
        let tb_spacer = hbox(0);
        tb_spacer.set_hexpand(true);
        titlebar.add(&tb_spacer);
        let btn_tb_min = icon_button("tb-btn", "—");
        let btn_tb_max = icon_button("tb-btn", "□");
        let btn_tb_close = icon_button("tb-btn", "×");
        btn_tb_close.style_context().add_class("tb-close");
        for b in [&btn_tb_min, &btn_tb_max, &btn_tb_close] {
            b.set_valign(Align::Center);
        }
        titlebar.pack_end(&btn_tb_close, false, false, 0);
        titlebar.pack_end(&btn_tb_max, false, false, 0);
        titlebar.pack_end(&btn_tb_min, false, false, 0);

        // ---------------- root body ----------------
        let root = vbox(0);
        root.style_context().add_class("root");
        root.set_hexpand(true);
        root.set_vexpand(true);
        root.pack_start(&titlebar, false, false, 0);

        let body = hbox(0);
        body.set_hexpand(true);
        body.set_vexpand(true);
        root.pack_start(&body, true, true, 0);

        // ---------------- sidebar ----------------
        let sidebar = vbox(0);
        sidebar.style_context().add_class("sidebar");
        sidebar.set_size_request(248, -1);

        let sb_head = hbox(4);
        sb_head.style_context().add_class("sb-head");
        let sb_brand = label("豆包", "sb-brand");
        let sb_chev = label("⌄", "sb-chev");
        let sb_head_spacer = hbox(0);
        sb_head_spacer.set_hexpand(true);
        let sb_head_btn = icon_button("icon-btn", "⌕");
        sb_head_btn.set_tooltip_text(Some("搜索对话与项目"));
        sb_head.add(&sb_brand);
        sb_head.add(&sb_chev);
        sb_head.add(&sb_head_spacer);
        sb_head.add(&sb_head_btn);
        sidebar.pack_start(&sb_head, false, false, 0);

        let sb_search_box = hbox(0);
        sb_search_box.style_context().add_class("sb-search");
        let sb_search_entry = Entry::new();
        sb_search_entry.set_placeholder_text(Some("搜索对话与项目…"));
        sb_search_entry.set_hexpand(true);
        sb_search_box.add(&sb_search_entry);
        sb_search_box.set_no_show_all(true);
        sidebar.pack_start(&sb_search_box, false, false, 0);

        let sb_scroll = ScrolledWindow::new(Adjustment::NONE, Adjustment::NONE);
        sb_scroll.set_policy(PolicyType::Never, PolicyType::Automatic);
        sb_scroll.set_vexpand(true);
        sb_scroll.set_hexpand(true);
        let sb_inner = vbox(1);
        sb_inner.style_context().add_class("sb-scroll");
        sb_inner.set_margin_bottom(8);

        let mut nav_buttons = Vec::new();
        let mut add_nav = |icon: &str, text: &str, key: &str, inner: &GBox| {
            let b = menu_button(icon, text);
            b.set_halign(Align::Fill);
            inner.add(&b);
            nav_buttons.push((b.clone(), key.to_string()));
            b
        };
        let btn_new_task = add_nav("＋", "新工作任务", "task", &sb_inner);
        let btn_new_chat = add_nav("◯", "新对话", "chat", &sb_inner);
        let btn_open_bench = add_nav("▤", "工作台", "bench", &sb_inner);
        let btn_ai_create = add_nav("✧", "AI 创作", "create", &sb_inner);
        let btn_cron = add_nav("◷", "定时任务", "cron", &sb_inner);
        let btn_plugins = add_nav("◈", "插件·技能", "plugins", &sb_inner);
        let btn_library = add_nav("▥", "资料库", "library", &sb_inner);
        let _btn_memory = add_nav("◎", "长期记忆", "memory", &sb_inner);
        let btn_canvas = add_nav("▷", "画布助手", "canvas", &sb_inner);
        let btn_dock = add_nav("❖", "豆包驿站", "dock", &sb_inner);
        let btn_connect = add_nav("⇄", "豆包连接", "connect", &sb_inner);
        let btn_checkin = add_nav("✓", "签到中心", "checkin", &sb_inner);
        let btn_invite = add_nav("🎟", "小豆邀请码", "invite", &sb_inner);
        let btn_scan = add_nav("▣", "官方账号登录", "scanlogin", &sb_inner);
        let _ = &btn_scan;
        let _ = &btn_connect;
        let _ = &btn_dock;
        let _ = &btn_canvas;
        let btn_side_more = add_nav("⋯", "更多", "more", &sb_inner);

        let pin_lbl = label("置顶", "sb-section");
        pin_lbl.set_halign(Align::Start);
        pin_lbl.set_margin_top(8);
        sb_inner.add(&pin_lbl);
        let _btn_main_chat = add_nav("◉", "主对话", "main", &sb_inner);

        let proj_head = hbox(4);
        proj_head.set_margin_top(10);
        let proj_lbl = label("项目", "sb-section");
        proj_lbl.set_halign(Align::Start);
        sb_inner.add(&proj_lbl);
        let btn_create_project = menu_button("⊞", "创建新项目");
        btn_create_project.set_hexpand(true);
        let btn_proj_chev = icon_button("icon-btn", "⌄");
        btn_proj_chev.set_tooltip_text(Some("项目列表"));
        let proj_rows = hbox(2);
        proj_rows.add(&btn_create_project);
        proj_rows.add(&btn_proj_chev);
        sb_inner.add(&proj_rows);
        let project_list_box = vbox(1);
        sb_inner.add(&project_list_box);

        let recent_lbl = label("最近", "sb-section");
        recent_lbl.set_halign(Align::Start);
        sb_inner.add(&recent_lbl);
        let history_box = vbox(1);
        sb_inner.add(&history_box);

        sb_scroll.add(&sb_inner);
        sidebar.pack_start(&sb_scroll, true, true, 0);

        let sb_bottom = vbox(4);
        sb_bottom.style_context().add_class("sb-bottom");
        let bottom_row = hbox(4);
        let btn_account = Button::new();
        btn_account.set_relief(ReliefStyle::None);
        btn_account.set_focus_on_click(false);
        btn_account.style_context().add_class("menu-btn");
        btn_account.set_hexpand(true);
        let acc_row = hbox(8);
        acc_row.set_hexpand(true);
        let account_avatar = label("豆", "avatar");
        account_avatar.set_valign(Align::Center);
        let account_name = label("未登录", "acc-name");
        account_name.set_halign(Align::Start);
        account_name.set_hexpand(true);
        account_name.set_ellipsize(pango::EllipsizeMode::End);
        let acc_chev = label("⌃", "acc-chev");
        acc_row.add(&account_avatar);
        acc_row.add(&account_name);
        acc_row.add(&acc_chev);
        btn_account.add(&acc_row);
        let btn_settings = icon_button("icon-btn", "⚙");
        btn_settings.set_tooltip_text(Some("设置"));
        bottom_row.add(&btn_account);
        bottom_row.add(&btn_settings);
        sb_bottom.add(&bottom_row);
        sidebar.pack_end(&sb_bottom, false, false, 0);

        body.pack_start(&sidebar, false, false, 0);

        // ---------------- center ----------------
        let main_col = vbox(0);
        main_col.style_context().add_class("main");
        main_col.set_hexpand(true);
        main_col.set_vexpand(true);

        let main_header = hbox(2);
        main_header.style_context().add_class("main-header");
        let btn_toggle_sidebar = icon_button("icon-btn", "◧");
        btn_toggle_sidebar.set_tooltip_text(Some("收起/展开侧边栏"));
        let btn_nav_back = icon_button("icon-btn", "‹");
        let btn_nav_fwd = icon_button("icon-btn", "›");
        btn_nav_fwd.set_sensitive(false);
        let conv_box = vbox(0);
        conv_box.set_margin_start(6);
        conv_box.set_hexpand(true);
        let conv_title = label("新对话", "conv-title");
        conv_title.set_halign(Align::Start);
        conv_title.set_ellipsize(pango::EllipsizeMode::End);
        conv_title.set_max_width_chars(34);
        let conv_sub = label("本地电脑 · 等待你的任务", "conv-sub");
        conv_sub.set_halign(Align::Start);
        conv_sub.set_ellipsize(pango::EllipsizeMode::End);
        conv_box.add(&conv_title);
        conv_box.add(&conv_sub);
        let btn_head_new = icon_button("header-ic", "＋");
        btn_head_new.set_tooltip_text(Some("新任务"));
        let btn_head_more = icon_button("header-ic", "⋯");
        btn_head_more.set_tooltip_text(Some("对话操作"));
        let btn_head_share = icon_button("header-ic", "⇪");
        btn_head_share.set_tooltip_text(Some("复制对话摘要"));
        let btn_head_call = icon_button("header-ic", "☎");
        btn_head_call.set_tooltip_text(Some("语音通话"));
        main_header.add(&btn_toggle_sidebar);
        main_header.add(&btn_nav_back);
        main_header.add(&btn_nav_fwd);
        main_header.add(&conv_box);
        main_header.add(&btn_head_new);
        main_header.add(&btn_head_more);
        main_header.add(&btn_head_share);
        main_header.add(&btn_head_call);
        main_col.pack_start(&main_header, false, false, 0);

        let content_stack = Stack::new();
        content_stack.set_transition_type(StackTransitionType::None);
        content_stack.set_transition_duration(0);
        content_stack.set_hexpand(true);
        content_stack.set_vexpand(true);

        // welcome page
        let welcome_holder = vbox(0);
        welcome_holder.set_hexpand(true);
        welcome_holder.set_vexpand(true);
        let welcome_box = vbox(10);
        welcome_box.style_context().add_class("welcome-box");
        welcome_box.set_halign(Align::Center);
        welcome_box.set_valign(Align::Center);
        // 官方工作台顶部「对话 / 工作」胶囊切换
        let tabs_box = hbox(0);
        tabs_box.style_context().add_class("mode-tabs");
        tabs_box.set_halign(Align::Center);
        let tab_chat = Button::new();
        tab_chat.set_relief(ReliefStyle::None);
        tab_chat.set_focus_on_click(false);
        tab_chat.style_context().add_class("mode-tab");
        tab_chat.add(&label("对话", "mode-tab-label"));
        let tab_work = Button::new();
        tab_work.set_relief(ReliefStyle::None);
        tab_work.set_focus_on_click(false);
        tab_work.style_context().add_class("mode-tab");
        tab_work.style_context().add_class("active");
        tab_work.add(&label("工作", "mode-tab-label"));
        tabs_box.add(&tab_chat);
        tabs_box.add(&tab_work);
        welcome_box.add(&tabs_box);

        let welcome_title = label("豆包工作", "welcome-title");
        let hero_row = hbox(10);
        hero_row.set_halign(Align::Center);
        let hero_avatar = label("豆", "hero-avatar");
        hero_avatar.set_size_request(46, 46);
        hero_avatar.set_xalign(0.5);
        hero_avatar.set_yalign(0.5);
        let hero_suffix = label("，办公需求帮你干", "welcome-title");
        hero_row.add(&welcome_title);
        hero_row.add(&hero_avatar);
        hero_row.add(&hero_suffix);
        welcome_box.add(&hero_row);

        let welcome_env = label(&env_summary("", &os_name(), &home_dir(), &detect_tools()), "welcome-env");
        welcome_env.set_line_wrap(true);
        welcome_env.set_justify(gtk::Justification::Center);
        welcome_env.set_max_width_chars(76);
        welcome_box.add(&welcome_env);
        let welcome_cards_box = Grid::new();
        welcome_cards_box.set_column_spacing(0);
        welcome_cards_box.set_row_spacing(6);
        welcome_cards_box.style_context().add_class("sug-grid");
        welcome_cards_box.set_halign(Align::Center);
        welcome_box.add(&welcome_cards_box);
        welcome_holder.pack_start(&welcome_box, true, true, 0);
        content_stack.add_named(&welcome_holder, "welcome");

        // work page
        let work_scroll = ScrolledWindow::new(Adjustment::NONE, Adjustment::NONE);
        work_scroll.set_policy(PolicyType::Never, PolicyType::Automatic);
        work_scroll.set_hexpand(true);
        work_scroll.set_vexpand(true);
        let thread_box = vbox(10);
        thread_box.style_context().add_class("thread-box");
        work_scroll.add(&thread_box);
        content_stack.add_named(&work_scroll, "work");

        // chat page
        let chat_scroll = ScrolledWindow::new(Adjustment::NONE, Adjustment::NONE);
        chat_scroll.set_policy(PolicyType::Never, PolicyType::Automatic);
        chat_scroll.set_hexpand(true);
        chat_scroll.set_vexpand(true);
        let chat_box = vbox(10);
        chat_box.style_context().add_class("thread-box");
        chat_scroll.add(&chat_box);
        content_stack.add_named(&chat_scroll, "chat");

        // cloud page
        let cloud_page = vbox(12);
        cloud_page.style_context().add_class("welcome-box");
        cloud_page.set_halign(Align::Center);
        cloud_page.set_valign(Align::Center);
        cloud_page.set_margin_top(40);
        let cloud_title = label("豆包网页版与官方客户端", "welcome-title");
        cloud_title.set_halign(Align::Start);
        let cloud_desc = label(
            "本软件是独立的豆包电脑版（Linux 原生 Rust 客户端），不内嵌官方网页，也不把其他软件合并进同一个程序：\n• 豆包网页版：独立网页，用系统浏览器打开 https://www.doubao.com/chat/（网页是网页，不在本软件里内嵌）\n• 豆包电脑版：就是本软件，纯 Rust + GTK3 原生界面 + 本地电脑任务引擎\n• 豆包官方 Windows 版（Wine）：另一个独立软件安装包，用 Wine 运行官方 Windows 客户端；兼容性取决于 Wine，不等同于官方 Linux 原生版",
            "",
        );
        cloud_desc.set_line_wrap(true);
        cloud_desc.set_max_width_chars(70);
        cloud_desc.set_xalign(0.0);
        cloud_desc.style_context().add_class("welcome-env");
        let cloud_note = label(
            "关于「本地电脑」：\n• 官方网页版里的「本地电脑」只识别已安装、登录并在线的官方电脑版；本软件不是官方客户端，官方网页不会把本软件识别为官方「本地电脑」。\n• 本软件的「本地电脑运行」是自带 Rust 本地任务引擎：Word / PPT / Excel / PDF / 数据分析 / 可视化图表 / 开题报告 / 论文精读 / Markdown、文件夹整理、终端命令，均在本机真实执行并产出文件，不依赖官方云端。\n• 若要与 Windows 版官方「本地电脑」完全一致，只能使用单独的「豆包官方 Windows 版（Wine）」软件；能否在 Wine 下正常登录并被网页识别，取决于官方客户端与 Wine 兼容性。\n\n其他能力：官方账号对话（登录后直接使用官方会话原生直连）、可选的第三方 API 对接、项目管理、历史记录、产物打开与复制路径、原生画布助手（通过本机 Chromium 调试协议 CDP）。未接入：云电脑、官方插件市场、语音/视频通话。",
            "",
        );
        cloud_note.set_line_wrap(true);
        cloud_note.set_max_width_chars(78);
        cloud_note.set_xalign(0.0);
        cloud_note.set_justify(gtk::Justification::Left);
        cloud_note.style_context().add_class("set-about");
        let cloud_btns = hbox(8);
        let btn_cloud_chat = small_button("打开豆包网页版（浏览器）", true);
        let btn_cloud_wine = small_button("官方 Windows 版说明", false);
        let btn_cloud_settings = small_button("账号与登录", false);
        cloud_btns.add(&btn_cloud_chat);
        cloud_btns.add(&btn_cloud_wine);
        cloud_btns.add(&btn_cloud_settings);
        cloud_page.add(&cloud_title);
        cloud_page.add(&cloud_desc);
        cloud_page.add(&cloud_note);
        cloud_page.add(&cloud_btns);
        content_stack.add_named(&cloud_page, "cloud");

        main_col.pack_start(&content_stack, true, true, 0);

        // composer
        let composer_wrap = vbox(0);
        composer_wrap.style_context().add_class("composer-wrap");
        let composer = vbox(4);
        composer.style_context().add_class("composer");
        let ctx_chips = hbox(6);
        ctx_chips.style_context().add_class("ctx-chips");
        ctx_chips.set_no_show_all(true);
        let prompt_overlay = Overlay::new();
        let prompt_scroll = ScrolledWindow::new(Adjustment::NONE, Adjustment::NONE);
        prompt_scroll.style_context().add_class("prompt-scroll");
        prompt_scroll.set_policy(PolicyType::Never, PolicyType::Automatic);
        prompt_scroll.set_min_content_height(44);
        prompt_scroll.set_max_content_height(150);
        prompt_scroll.set_propagate_natural_height(true);
        let prompt_view = TextView::new();
        prompt_view.style_context().add_class("prompt-text");
        prompt_view.set_wrap_mode(gtk::WrapMode::WordChar);
        prompt_view.set_left_margin(2);
        prompt_view.set_right_margin(2);
        prompt_view.set_top_margin(4);
        prompt_view.set_bottom_margin(4);
        prompt_view.set_accepts_tab(false);
        prompt_scroll.add(&prompt_view);
        prompt_overlay.add(&prompt_scroll);
        let prompt_placeholder = label("把任务交给豆包工作，/ 使用技能或 @ 添加资料", "prompt-placeholder");
        prompt_placeholder.set_halign(Align::Start);
        prompt_placeholder.set_valign(Align::Start);
        prompt_placeholder.set_margin_start(4);
        prompt_placeholder.set_margin_top(8);
        prompt_placeholder.set_can_focus(false);
        prompt_overlay.add_overlay(&prompt_placeholder);
        prompt_overlay.set_overlay_pass_through(&prompt_placeholder, true);

        let composer_bar = hbox(3);
        composer_bar.style_context().add_class("composer-bar");
        let btn_attach = icon_button("pill", "＋");
        btn_attach.set_tooltip_text(Some("添加本地文件夹、文件或技能"));
        let (btn_work_pill, work_pill_label) = pill_button("✓", "全部允许", true);
        let (btn_run_pill, run_pill_label) = pill_button("▣", "本地运行", true);
        let (btn_project_pill, project_pill_label) = pill_button("▸", "项目", true);
        let (btn_skill_pill, _) = pill_button("✧", "技能插件", false);
        let (btn_more_pill, _) = pill_button("⋯", "", false);
        btn_more_pill.set_tooltip_text(Some("更多：用量、计划、目标、画板"));
        let bar_spacer = hbox(0);
        bar_spacer.set_hexpand(true);
        let btn_model = Button::new();
        btn_model.set_relief(ReliefStyle::None);
        btn_model.set_focus_on_click(false);
        btn_model.style_context().add_class("model-trigger");
        let model_row = hbox(4);
        let model_label = label(&format!("{} {}", data.settings.model_name, data.settings.model_reasoning), "");
        let model_chev = label("⌄", "model-chev");
        model_row.add(&model_label);
        model_row.add(&model_chev);
        btn_model.add(&model_row);
        let btn_send = Button::new();
        btn_send.set_relief(ReliefStyle::None);
        btn_send.set_focus_on_click(false);
        btn_send.style_context().add_class("send-btn");
        let send_label = label("↑", "");
        btn_send.add(&send_label);
        btn_send.set_tooltip_text(Some("发送（Enter）"));
        for b in [&btn_work_pill, &btn_run_pill, &btn_project_pill, &btn_skill_pill, &btn_more_pill] {
            b.set_valign(Align::Center);
        }
        composer_bar.add(&btn_attach);
        composer_bar.add(&btn_work_pill);
        composer_bar.add(&btn_run_pill);
        composer_bar.add(&btn_project_pill);
        composer_bar.add(&btn_skill_pill);
        composer_bar.add(&btn_more_pill);
        composer_bar.add(&bar_spacer);
        composer_bar.add(&btn_model);
        composer_bar.add(&btn_send);
        composer.add(&ctx_chips);
        composer.add(&prompt_overlay);
        composer.add(&composer_bar);
        composer_wrap.add(&composer);
        let footer = label("内容由 AI 生成，请核实重要信息 · 本地任务由本机真实执行", "composer-footer");
        footer.set_halign(Align::Center);
        composer_wrap.pack_start(&footer, false, false, 0);
        main_col.pack_start(&composer_wrap, false, false, 0);
        body.pack_start(&main_col, true, true, 0);

        // ---------------- bench ----------------
        let bench = vbox(0);
        bench.style_context().add_class("bench");
        bench.set_size_request(286, -1);
        let bench_head = hbox(4);
        bench_head.style_context().add_class("bench-head");
        let bench_title = label("对话产物", "bench-title");
        bench_title.set_hexpand(true);
        bench_title.set_halign(Align::Start);
        let btn_bench_menu = icon_button("icon-btn", "☰");
        btn_bench_menu.set_tooltip_text(Some("产物面板说明"));
        bench_head.add(&bench_title);
        bench_head.add(&btn_bench_menu);
        bench.pack_start(&bench_head, false, false, 0);
        let bench_scroll = ScrolledWindow::new(Adjustment::NONE, Adjustment::NONE);
        bench_scroll.set_policy(PolicyType::Never, PolicyType::Automatic);
        bench_scroll.set_vexpand(true);
        let bench_body = vbox(0);
        bench_scroll.add(&bench_body);
        bench.pack_start(&bench_scroll, true, true, 0);
        body.pack_start(&bench, false, false, 0);

        // ---------------- project popover ----------------
        let pop_proj = make_popover(&btn_proj_chev);
        let pop_proj_card = vbox(2);
        pop_proj_card.style_context().add_class("pop-card");
        pop_proj_card.set_size_request(240, -1);
        let pop_proj_new = Button::new();
        pop_proj_new.set_relief(ReliefStyle::None);
        pop_proj_new.style_context().add_class("pop-item");
        let pn_row = hbox(8);
        pn_row.add(&label("⊞", "pop-ic"));
        let pn_lbl = label("创建新项目", "");
        pn_lbl.set_halign(Align::Start);
        pn_lbl.set_hexpand(true);
        pn_row.add(&pn_lbl);
        pop_proj_new.add(&pn_row);
        let pop_proj_folder = Button::new();
        pop_proj_folder.set_relief(ReliefStyle::None);
        pop_proj_folder.style_context().add_class("pop-item");
        let pf_row = hbox(8);
        pf_row.add(&label("▸", "pop-ic"));
        let pf_lbl = label("通过本地文件夹创建项目", "");
        pf_lbl.set_halign(Align::Start);
        pf_lbl.set_hexpand(true);
        pf_row.add(&pf_lbl);
        pop_proj_folder.add(&pf_row);
        let pop_proj_list = vbox(1);
        pop_proj_card.add(&pop_proj_new);
        pop_proj_card.add(&pop_proj_folder);
        pop_proj_card.add(&sep_h());
        pop_proj_card.add(&pop_proj_list);
        pop_proj.add(&pop_proj_card);
        pop_proj.set_position(PositionType::Top);

        // ---------------- model popover ----------------
        let pop_model = make_popover(&btn_model);
        pop_model.set_position(PositionType::Top);
        let model_card = hbox(0);
        model_card.style_context().add_class("pop-card");
        let model_left_box = vbox(2);
        model_left_box.style_context().add_class("model-info");
        model_left_box.set_size_request(286, -1);
        let model_sep = Separator::new(Orientation::Vertical);
        let model_scroll = ScrolledWindow::new(Adjustment::NONE, Adjustment::NONE);
        model_scroll.set_policy(PolicyType::Never, PolicyType::Automatic);
        model_scroll.set_propagate_natural_height(true);
        model_scroll.set_max_content_height(560);
        model_scroll.set_min_content_width(300);
        let model_list_box = vbox(1);
        model_list_box.set_margin_start(6);
        model_list_box.set_margin_end(2);
        model_list_box.set_margin_top(2);
        model_list_box.set_margin_bottom(2);
        model_scroll.add(&model_list_box);
        model_card.add(&model_left_box);
        model_card.add(&model_sep);
        model_card.add(&model_scroll);
        pop_model.add(&model_card);

        // ---------------- more popover ----------------
        let pop_more = make_popover(&btn_more_pill);
        pop_more.set_position(PositionType::Top);
        let more_card = vbox(2);
        more_card.style_context().add_class("pop-card");
        more_card.set_size_request(238, -1);
        let more_usage_lbl = label("本次会话用量 —", "pop-desc");
        more_usage_lbl.set_halign(Align::Start);
        more_usage_lbl.set_margin_start(8);
        more_usage_lbl.set_margin_top(4);
        more_card.add(&more_usage_lbl);
        more_card.add(&sep_h());

        let mut make_more_row = |icon: &str, text: &str| -> (Button, Label, Label) {
            let b = Button::new();
            b.set_relief(ReliefStyle::None);
            b.style_context().add_class("pop-item");
            let row = hbox(8);
            let ic = label(icon, "pop-ic");
            ic.set_size_request(20, -1);
            let t = label(text, "");
            t.set_halign(Align::Start);
            t.set_hexpand(true);
            let chk = label("", "pop-check");
            row.add(&ic);
            row.add(&t);
            row.add(&chk);
            b.add(&row);
            (b, chk, t)
        };
        let (more_plan_btn, more_plan_check, _) = make_more_row("▤", "计划");
        let (more_goal_btn, more_goal_check, _) = make_more_row("◎", "目标");
        let (more_canvas_btn, _, _) = make_more_row("▦", "打开画布");
        let (more_feedback_btn, _, _) = make_more_row("✎", "反馈");
        let (more_board_btn, _, _) = make_more_row("◫", "画板");
        more_card.add(&more_plan_btn);
        more_card.add(&more_goal_btn);
        more_card.add(&sep_h());
        more_card.add(&more_canvas_btn);
        more_card.add(&more_feedback_btn);
        more_card.add(&more_board_btn);
        pop_more.add(&more_card);

        let popovers: RefCell<Vec<Popover>> = RefCell::new(vec![pop_proj.clone(), pop_model.clone(), pop_more.clone()]);

        // ---------------- native dialogs（独立无边框窗口，统一使用应用内设计与配色） ----------------
        let settings_panel = Grid::new();
        settings_panel.style_context().add_class("settings-panel");
        settings_panel.set_hexpand(true);
        settings_panel.set_vexpand(true);
        settings_panel.set_size_request(948, 668);
        let settings_left = vbox(6);
        settings_left.style_context().add_class("settings-left");
        settings_left.set_size_request(224, -1);
        settings_left.set_hexpand(false);
        settings_left.set_margin_top(14);
        settings_left.set_margin_bottom(14);
        settings_left.set_margin_start(12);
        settings_left.set_margin_end(4);
        let set_acc_row = vbox(0);
        set_acc_row.style_context().add_class("settings-acc-card");
        set_acc_row.set_margin_bottom(8);
        let acc_line = hbox(10);
        let settings_acc_avatar = label("豆", "avatar");
        settings_acc_avatar.style_context().add_class("avatar-lg");
        settings_acc_avatar.set_size_request(38, 38);
        settings_acc_avatar.set_valign(Align::Center);
        let set_acc_box = vbox(0);
        let settings_acc_name = label("未登录", "set-acc-name");
        settings_acc_name.set_halign(Align::Start);
        let settings_acc_id = label("登录官方账号", "set-acc-id");
        settings_acc_id.set_halign(Align::Start);
        set_acc_box.add(&settings_acc_name);
        set_acc_box.add(&settings_acc_id);
        acc_line.add(&settings_acc_avatar);
        acc_line.add(&set_acc_box);
        set_acc_row.add(&acc_line);
        settings_left.add(&set_acc_row);
        // 搜索框保留对象以兼容快捷键/过滤接口，但不在侧栏显示，保持界面简洁
        let settings_search = Entry::new();
        settings_search.style_context().add_class("settings-search");
        settings_search.set_placeholder_text(Some("搜索设置"));
        settings_search.set_no_show_all(true);
        let set_nav_scroll = ScrolledWindow::new(Adjustment::NONE, Adjustment::NONE);
        set_nav_scroll.style_context().add_class("set-nav-scroll");
        set_nav_scroll.set_policy(PolicyType::Never, PolicyType::Automatic);
        set_nav_scroll.set_vexpand(true);
        let settings_nav = vbox(3);
        let mut settings_nav_buttons = Vec::new();
        let tabs: [(&str, &str); 11] = [
            ("账号", "◉"),
            ("订阅", "✦"),
            ("通用", "⚙"),
            ("记忆", "◎"),
            ("插件", "◇"),
            ("外观", "◐"),
            ("通知", "◔"),
            ("工作模式", "▣"),
            ("快捷键", "⌘"),
            ("数据", "▤"),
            ("关于", "ⓘ"),
        ];
        for (name, ic) in tabs {
            let b = Button::new();
            b.set_relief(ReliefStyle::None);
            b.set_focus_on_click(false);
            b.style_context().add_class("set-nav-item");
            let row = hbox(10);
            row.set_hexpand(true);
            let glyph = label(ic, "set-nav-ic");
            glyph.set_valign(Align::Center);
            let t = label(name, "set-nav-label");
            t.set_halign(Align::Start);
            t.set_hexpand(true);
            t.set_valign(Align::Center);
            row.add(&glyph);
            row.add(&t);
            b.add(&row);
            settings_nav.add(&b);
            settings_nav_buttons.push((b, name.to_string()));
        }
        set_nav_scroll.add(&settings_nav);
        settings_left.add(&set_nav_scroll);
        let version_lbl = label("豆包 3.11.0 · 原生版", "set-acc-id");
        version_lbl.set_halign(Align::Start);
        version_lbl.set_margin_top(4);
        settings_left.add(&version_lbl);
        settings_panel.attach(&settings_left, 0, 0, 1, 1);

        let settings_right = vbox(2);
        settings_right.style_context().add_class("settings-right");
        settings_right.set_hexpand(true);
        settings_right.set_margin_top(22);
        settings_right.set_margin_bottom(16);
        settings_right.set_margin_start(26);
        settings_right.set_margin_end(22);
        let settings_title = label("通用", "settings-title");
        settings_title.set_halign(Align::Start);
        settings_title.set_margin_bottom(4);
        let settings_scroll = ScrolledWindow::new(Adjustment::NONE, Adjustment::NONE);
        settings_scroll.style_context().add_class("settings-scroll");
        settings_scroll.set_policy(PolicyType::Never, PolicyType::Automatic);
        settings_scroll.set_vexpand(true);
        settings_scroll.set_hexpand(true);
        let settings_content = vbox(0);
        settings_content.set_margin_end(2);
        settings_scroll.add(&settings_content);
        settings_right.add(&settings_title);
        settings_right.add(&settings_scroll);
        settings_right.set_vexpand(true);
        settings_right.set_valign(Align::Fill);
        settings_left.set_vexpand(true);
        settings_left.set_valign(Align::Fill);
        settings_panel.attach(&settings_right, 1, 0, 1, 1);

        let settings_dialog = Window::new(WindowType::Toplevel);
        settings_dialog.set_title("设置");
        settings_dialog.set_decorated(false);
        settings_dialog.set_transient_for(Some(&window));
        settings_dialog.set_modal(true);
        settings_dialog.set_default_size(984, 742);
        settings_dialog.set_position(WindowPosition::CenterOnParent);
        settings_dialog.style_context().add_class("settings-window");
        let sd_root = vbox(0);
        sd_root.style_context().add_class("dialog-root");
        let sd_header = hbox(8);
        sd_header.style_context().add_class("dialog-header");
        sd_header.set_size_request(-1, 46);
        let sd_htitle = label("设置", "dialog-head-title");
        sd_htitle.set_valign(Align::Center);
        sd_header.add(&sd_htitle);
        let sd_spacer = hbox(0);
        sd_spacer.set_hexpand(true);
        sd_header.add(&sd_spacer);
        let sd_close = icon_button("dialog-close", "×");
        sd_close.set_valign(Align::Center);
        { let d = settings_dialog.clone(); sd_close.connect_clicked(move |_| { d.hide(); }); }
        sd_header.add(&sd_close);
        sd_root.add(&sd_header);
        let sd_body = vbox(0);
        sd_body.set_margin_start(16);
        sd_body.set_margin_end(16);
        sd_body.set_margin_bottom(16);
        sd_body.add(&settings_panel);
        sd_root.add(&sd_body);
        settings_dialog.add(&sd_root);
        {
            let win = settings_dialog.clone();
            sd_header.add_events(gdk::EventMask::BUTTON_PRESS_MASK);
            sd_header.connect_button_press_event(move |_, ev| {
                if ev.button() == 1 {
                    if let Some(dev) = ev.device() {
                        let (rx, ry) = ev.root();
                        win.begin_move_drag(1, rx as i32, ry as i32, ev.time());
                    }
                }
                glib::Propagation::Proceed
            });
        }
        settings_dialog.hide();

        // simple modal panel (提示 / 确认 / 输入)
        let simple_panel = vbox(0);
        simple_panel.style_context().add_class("simple-panel");
        simple_panel.set_halign(Align::Fill);
        simple_panel.set_valign(Align::Fill);
        simple_panel.set_hexpand(true);
        simple_panel.set_vexpand(true);
        let simple_title = label("提示", "simple-title");
        simple_title.set_halign(Align::Start);
        let simple_body = vbox(8);
        simple_body.style_context().add_class("simple-body");
        let simple_foot = hbox(8);
        simple_foot.style_context().add_class("simple-foot");
        simple_foot.set_halign(Align::End);
        simple_panel.add(&simple_title);
        simple_panel.add(&simple_body);
        simple_panel.add(&simple_foot);
        let simple_dialog = Window::new(WindowType::Toplevel);
        simple_dialog.set_title("豆包");
        simple_dialog.set_decorated(false);
        simple_dialog.set_transient_for(Some(&window));
        simple_dialog.set_modal(true);
        simple_dialog.set_default_size(520, 260);
        simple_dialog.set_position(WindowPosition::CenterOnParent);
        simple_dialog.style_context().add_class("simple-window");
        let sim_root = vbox(0);
        sim_root.style_context().add_class("dialog-root");
        let sim_header = hbox(8);
        sim_header.style_context().add_class("dialog-header");
        sim_header.set_size_request(-1, 46);
        let sim_htitle = label("豆包", "dialog-head-title");
        sim_htitle.set_valign(Align::Center);
        sim_header.add(&sim_htitle);
        let sim_spacer = hbox(0);
        sim_spacer.set_hexpand(true);
        sim_header.add(&sim_spacer);
        let sim_close = icon_button("dialog-close", "×");
        sim_close.set_valign(Align::Center);
        { let d = simple_dialog.clone(); sim_close.connect_clicked(move |_| { d.hide(); }); }
        sim_header.add(&sim_close);
        sim_root.add(&sim_header);
        let sim_body_wrap = vbox(0);
        sim_body_wrap.set_margin_start(16);
        sim_body_wrap.set_margin_end(16);
        sim_body_wrap.set_margin_bottom(16);
        sim_body_wrap.add(&simple_panel);
        sim_root.add(&sim_body_wrap);
        simple_dialog.add(&sim_root);
        {
            let win = simple_dialog.clone();
            sim_header.add_events(gdk::EventMask::BUTTON_PRESS_MASK);
            sim_header.connect_button_press_event(move |_, ev| {
                if ev.button() == 1 {
                    if let Some(dev) = ev.device() {
                        let (rx, ry) = ev.root();
                        win.begin_move_drag(1, rx as i32, ry as i32, ev.time());
                    }
                }
                glib::Propagation::Proceed
            });
        }
        simple_dialog.hide();

        let toast = label("", "toast");
        toast.set_halign(Align::Center);
        toast.set_valign(Align::End);
        toast.set_no_show_all(true);

        // 壁纸背景层：位于所有界面之下，纯 GTK 原生绘制（不内嵌网页）
        let wp_scene = Overlay::new();
        wp_scene.set_hexpand(true);
        wp_scene.set_vexpand(true);
        let wp_bg = gtk::Image::new();
        wp_bg.set_halign(Align::Fill);
        wp_bg.set_valign(Align::Fill);
        wp_bg.set_hexpand(true);
        wp_bg.set_vexpand(true);
        let wp_tint = EventBox::new();
        wp_tint.style_context().add_class("wp-tint");
        wp_tint.set_hexpand(true);
        wp_tint.set_vexpand(true);
        wp_scene.add(&wp_bg);
        wp_scene.add_overlay(&wp_tint);
        wp_scene.set_overlay_pass_through(&wp_tint, true);
        root_overlay.add(&wp_scene);
        root_overlay.add_overlay(&root);
        root_overlay.add_overlay(&toast);
        root_overlay.set_overlay_pass_through(&toast, true);

        window.show_all();
        toast.hide();

        let ui = Rc::new(Ui {
            window,
            root_overlay,
            wp_bg,
            wp_tint,
            wp: RefCell::new(None),
            root,
            titlebar,
            btn_tb_min,
            btn_tb_max,
            btn_tb_close,
            sidebar,
            sb_head_btn,
            sb_search_box,
            sb_search_entry,
            sb_scroll,
            nav_buttons,
            btn_create_project,
            btn_proj_chev,
            project_list_box,
            history_box,
            btn_account,
            account_avatar,
            account_name,
            btn_settings,
            btn_nav_back,
            btn_nav_fwd,
            btn_toggle_sidebar,
            btn_head_new,
            btn_head_more,
            btn_head_share,
            btn_head_call,
            conv_title,
            conv_sub,
            content_stack,
            welcome_cards_box,
            welcome_env,
            welcome_title,
            tab_chat,
            tab_work,
            work_scroll,
            thread_box,
            chat_scroll,
            chat_box,
            cloud_page,
            btn_cloud_chat,
            btn_cloud_wine,
            btn_cloud_settings,
            composer_wrap,
            composer,
            ctx_chips,
            prompt_overlay,
            prompt_view,
            prompt_placeholder,
            prompt_scroll,
            btn_attach,
            btn_work_pill,
            work_pill_label,
            btn_run_pill,
            run_pill_label,
            btn_project_pill,
            project_pill_label,
            btn_skill_pill,
            btn_more_pill,
            btn_model,
            model_label,
            btn_send,
            send_label,
            bench,
            bench_body,
            btn_bench_menu,
            pop_proj,
            pop_proj_new,
            pop_proj_folder,
            pop_proj_list,
            pop_model,
            model_left_box,
            model_list_box,
            model_sub_open: RefCell::new(None),
            pop_more,
            more_usage_lbl,
            more_plan_btn,
            more_goal_btn,
            more_plan_check,
            more_goal_check,
            more_canvas_btn,
            more_feedback_btn,
            more_board_btn,
            popovers,
            settings_dialog,
            simple_dialog,
            settings_panel,
            settings_left,
            settings_nav,
            settings_title,
            settings_content,
            settings_scroll,
            settings_search,
            settings_acc_avatar,
            settings_acc_name,
            settings_acc_id,
            settings_nav_buttons: RefCell::new(settings_nav_buttons),
            simple_panel,
            simple_title,
            simple_body,
            simple_foot,
            toast,
            toast_seq: RefCell::new(0),
            settings_tab: RefCell::new("通用".into()),
            settings_advanced_api: RefCell::new(false),
        });
        // btn_new_task is the header new-task button too; keep it in nav_buttons (already cloned)
        let _ = (&btn_new_chat, &btn_open_bench, &btn_ai_create, &btn_cron, &btn_plugins, &btn_library, &btn_side_more);
        ui
    }
}

pub fn clear_box(container: &GBox) {
    for c in container.children() {
        c.hide();
        container.remove(&c);
    }
}

pub fn add_show<T: IsA<gtk::Widget>, C: IsA<gtk::Container>>(container: &C, child: &T) {
    child.show_all();
    container.add(child);
}

pub fn show_dynamic<W: IsA<gtk::Widget>>(w: &W) {
    w.show_all();
    w.queue_resize();
    let mut cur = w.parent();
    while let Some(p) = cur {
        p.queue_resize();
        cur = p.parent();
    }
}

pub fn kind_tile(kind: &str) -> &'static str {
    match kind {
        "word" => "tile-blue",
        "excel" => "tile-green",
        "ppt" => "tile-orange",
        "markdown" => "tile-purple",
        "compressed" => "tile-yellow",
        "pdf" => "tile-red",
        "code" => "tile-gray",
        "log" => "tile-gray",
        _ => "tile-blue",
    }
}

pub fn kind_name(kind: &str) -> &'static str {
    match kind {
        "word" => "Word 文档",
        "excel" => "Excel 表格",
        "ppt" => "PPT 演示文稿",
        "markdown" => "Markdown 文档",
        "log" => "执行日志",
        "svg" => "SVG 可视化图表",
        "compressed" => "压缩包",
        "pdf" => "PDF 文档",
        "code" => "代码/脚本",
        _ => "文件",
    }
}

fn set_clipboard(text: &str) {
    gtk::Clipboard::get(&gdk::SELECTION_CLIPBOARD).set_text(text);
}

impl Ui {
    pub fn apply_theme(self: &Rc<Self>, dark: bool) {
        let ctx = self.window.style_context();
        if dark { ctx.add_class("dark"); } else { ctx.remove_class("dark"); }
        for d in [self.settings_dialog.style_context(), self.simple_dialog.style_context()] {
            if dark { d.add_class("dark"); } else { d.remove_class("dark"); }
        }
        let tctx = self.titlebar.style_context();
        if dark { tctx.add_class("dark"); } else { tctx.remove_class("dark"); }
        for p in self.popovers.borrow().iter() {
            let c = p.style_context();
            if dark { c.add_class("dark"); } else { c.remove_class("dark"); }
        }
        let wp = self.wp.borrow().clone();
        if let Some(w) = wp { w.apply_theme(); }
    }

    pub fn toast(self: &Rc<Self>, text: &str) {
        self.toast.set_text(text);
        self.toast.show();
        let seq = {
            let mut s = self.toast_seq.borrow_mut();
            *s += 1;
            *s
        };
        let ui = self.clone();
        glib::timeout_add_local(Duration::from_millis(2600), move || {
            if *ui.toast_seq.borrow() == seq {
                ui.toast.hide();
            }
            glib::ControlFlow::Break
        });
    }

    pub fn set_prompt(self: &Rc<Self>, text: &str) {
        let buf = self.prompt_view.buffer().expect("prompt buffer");
        buf.set_text(text);
        self.prompt_placeholder.set_visible(text.is_empty());
    }

    pub fn get_prompt(&self) -> String {
        let buf = self.prompt_view.buffer().expect("prompt buffer");
        let (s, e) = buf.bounds();
        buf.text(&s, &e, false).unwrap_or_default().trim().to_string()
    }

    pub fn focus_prompt(&self) {
        self.prompt_view.grab_focus();
    }

    pub fn update_send_button(self: &Rc<Self>, running: bool) {
        self.send_label.set_text(if running { "■" } else { "↑" });
        let ctx = self.btn_send.style_context();
        if running { ctx.add_class("busy"); } else { ctx.remove_class("busy"); }
        self.btn_send.set_tooltip_text(Some(if running { "停止当前任务" } else { "发送（Enter）" }));
    }

    pub fn close_modal(self: &Rc<Self>) {
        if self.simple_dialog.get_visible() {
            self.simple_dialog.hide();
        } else {
            self.settings_dialog.hide();
        }
    }

    pub fn open_simple(self: &Rc<Self>, title: &str, body: &str, actions: Vec<SimpleAction>) {
        self.simple_dialog.set_title(title);
        self.simple_title.set_text(title);
        clear_box(&self.simple_body);
        let l = label(body, "");
        l.set_line_wrap(true);
        l.set_max_width_chars(52);
        l.set_xalign(0.0);
        l.set_justify(gtk::Justification::Left);
        l.set_selectable(true);
        self.simple_body.add(&l);
        clear_box(&self.simple_foot);
        let ui = self.clone();
        for act in actions {
            let b = small_button(&act.label, act.primary);
            let act_ui = ui.clone();
            let cb = act.action.clone();
            b.connect_clicked(move |_| {
                act_ui.close_modal();
                if let Some(f) = &cb { f(); }
            });
            self.simple_foot.add(&b);
        }
        self.simple_panel.show_all();
        self.simple_dialog.resize(520, 1);
        self.simple_dialog.show_all();
        self.simple_dialog.present();
    }

    pub fn open_input_modal(
        self: &Rc<Self>,
        title: &str,
        hint: &str,
        initial: &str,
        ok_label: &str,
        on_ok: Rc<dyn Fn(String)>,
        on_cancel: Option<Rc<dyn Fn()>>,
    ) {
        self.simple_dialog.set_title(title);
        self.simple_title.set_text(title);
        clear_box(&self.simple_body);
        let h = label(hint, "");
        h.set_line_wrap(true);
        h.set_max_width_chars(48);
        h.set_xalign(0.0);
        self.simple_body.add(&h);
        let entry = Entry::new();
        entry.style_context().add_class("simple-input");
        entry.set_text(initial);
        entry.set_width_chars(40);
        entry.set_activates_default(true);
        self.simple_body.add(&entry);
        clear_box(&self.simple_foot);
        let ui = self.clone();
        let ui_cancel = self.clone();
        let cancel = small_button("取消", false);
        cancel.connect_clicked(move |_| {
            ui_cancel.close_modal();
            if let Some(f) = &on_cancel { f(); }
        });
        let ok = small_button(ok_label, true);
        let entry_ok = entry.clone();
        let do_ok: Rc<dyn Fn()> = Rc::new(move || {
            let txt = entry_ok.text().to_string().trim().to_string();
            ui.close_modal();
            on_ok(txt);
        });
        let do_ok2 = do_ok.clone();
        ok.connect_clicked(move |_| do_ok2());
        let entry_act = entry.clone();
        let do_ok3 = do_ok.clone();
        entry.connect_activate(move |_| { let _ = &entry_act; do_ok3(); });
        self.simple_foot.add(&cancel);
        self.simple_foot.add(&ok);
        self.simple_panel.show_all();
        self.simple_dialog.resize(520, 1);
        self.simple_dialog.show_all();
        self.simple_dialog.present();
        entry.grab_focus();
        entry.select_region(0, -1);
    }

    pub fn open_settings(self: &Rc<Self>, state: &SharedState, tab: &str) {
        *self.settings_tab.borrow_mut() = tab.to_string();
        self.settings_dialog.show_all();
        self.settings_dialog.present();
        self.render_settings(state);
    }

    pub fn set_view(self: &Rc<Self>, state: &SharedState, view: View) {
        state.borrow_mut().view = view;
        self.refresh_view(state);
        self.refresh_composer(state);
        self.refresh_sidebar(state);
    }

    pub fn refresh_all(self: &Rc<Self>, state: &SharedState) {
        let (dark, acc, acc_sub, model_name, reason) = {
            let s = state.borrow();
            let official_logged = !s.data.settings.official_cookie.trim().is_empty()
                && !s.data.settings.official_user_id.trim().is_empty();
            let acc = if official_logged {
                let nick = s.data.settings.official_nickname.trim();
                if nick.is_empty() { "豆包用户".to_string() } else { nick.to_string() }
            } else {
                "未登录".to_string()
            };
            let acc_sub = if official_logged {
                format!("官方账号 · {}", s.data.settings.official_user_id)
            } else {
                "点击登录官方账号".to_string()
            };
            (
                s.data.settings.theme == "深色",
                acc,
                acc_sub,
                s.data.settings.model_name.clone(),
                s.data.settings.model_reasoning.clone(),
            )
        };
        self.apply_theme(dark);
        self.welcome_title.set_text("豆包工作");
        self.welcome_env.set_text(&env_summary("", &os_name(), &home_dir(), &detect_tools()));
        let is_chat = matches!(state.borrow().view, View::Chat);
        if is_chat {
            self.tab_chat.style_context().add_class("active");
            self.tab_work.style_context().remove_class("active");
        } else {
            self.tab_work.style_context().add_class("active");
            self.tab_chat.style_context().remove_class("active");
        }
        self.account_name.set_text(&acc);
        self.settings_acc_name.set_text(&acc);
        self.settings_acc_id.set_text(&acc_sub);
        self.model_label.set_text(&format!("{} {}", model_name, reason));
        self.refresh_sidebar(state);
        self.refresh_composer(state);
        self.refresh_view(state);
    }

    pub fn refresh_sidebar(self: &Rc<Self>, state: &SharedState) {
        let (records, projects, active_proj, active_view, filter) = {
            let s = state.borrow();
            let filter = if self.sb_search_box.get_visible() { self.sb_search_entry.text().to_string().trim().to_lowercase() } else { String::new() };
            (s.data.history.clone(), s.data.projects.clone(), s.data.active_project.clone(), s.view.clone(), filter)
        };
        // projects
        clear_box(&self.project_list_box);
        let mut shown_proj = 0;
        for p in &projects {
            if !filter.is_empty() && !p.name.to_lowercase().contains(&filter) && !p.path.to_lowercase().contains(&filter) { continue; }
            shown_proj += 1;
            let b = Button::new();
            b.set_relief(ReliefStyle::None);
            b.set_focus_on_click(false);
            b.style_context().add_class("sb-item");
            let is_active = active_proj.as_deref() == Some(p.id.as_str());
            if is_active { b.style_context().add_class("active"); }
            let row = hbox(6);
            row.set_margin_start(2);
            row.add(&label(if is_active { "▾" } else { "▸" }, "sb-chev"));
            let t = label(&p.name, "");
            t.set_halign(Align::Start);
            t.set_hexpand(true);
            t.set_ellipsize(pango::EllipsizeMode::End);
            t.set_max_width_chars(16);
            row.add(&t);
            b.add(&row);
            b.set_tooltip_text(Some(&p.path));
            let ui = self.clone();
            let st = state.clone();
            let pid = p.id.clone();
            let pname = p.name.clone();
            b.connect_clicked(move |_| {
                let now_active = {
                    let mut s = st.borrow_mut();
                    if s.data.active_project.as_deref() == Some(pid.as_str()) {
                        s.data.active_project = None;
                        None
                    } else {
                        s.data.active_project = Some(pid.clone());
                        Some(pname.clone())
                    }
                };
                save_state(&st);
                ui.refresh_all(&st);
                match now_active {
                    Some(n) => ui.toast(&format!("已切换到项目：{}", n)),
                    None => ui.toast("已取消项目选择"),
                }
            });
            self.project_list_box.add(&b);
        }
        if shown_proj == 0 {
            let l = label(if projects.is_empty() { "暂无项目，点击上方创建" } else { "没有匹配的项目" }, "history-empty");
            l.set_halign(Align::Start);
            self.project_list_box.add(&l);
        }
        self.project_list_box.show_all();

        // history
        clear_box(&self.history_box);
        let mut shown = 0;
        for rec in &records {
            if !filter.is_empty() {
                let hay = format!("{} {} {}", rec.title, rec.prompt, rec.project_name).to_lowercase();
                if !hay.contains(&filter) { continue; }
            }
            shown += 1;
            if shown > 40 { break; }
            let b = Button::new();
            b.set_relief(ReliefStyle::None);
            b.set_focus_on_click(false);
            b.style_context().add_class("h-item");
            let is_active = matches!(&active_view, View::Work(id) if id == &rec.id);
            if is_active { b.style_context().add_class("active"); }
            let row = hbox(8);
            row.set_hexpand(true);
            let tt = if !rec.task_type.is_empty() { rec.task_type.as_str() } else { rec.artifact_kind.as_str() };
            let ic = match tt {
                "word" => "W", "excel" => "X", "ppt" => "P", "md" | "markdown" => "M", "shell" => ">_", "organize" => "▤", _ => "豆",
            };
            let icl = label(ic, "h-ic");
            icl.set_valign(Align::Start);
            icl.set_margin_top(4);
            let tb = vbox(0);
            tb.set_hexpand(true);
            let ttl = if rec.title.trim().is_empty() { short_prompt(&rec.prompt) } else { rec.title.clone() };
            let title = label(&ttl, "h-title");
            title.set_halign(Align::Start);
            title.set_ellipsize(pango::EllipsizeMode::End);
            title.set_max_width_chars(17);
            let time = label(&format!("{} · {}", rel_time(rec.ts), rec.status), "h-time");
            time.set_halign(Align::Start);
            tb.add(&title);
            tb.add(&time);
            row.add(&icl);
            row.add(&tb);
            b.add(&row);
            let ui = self.clone();
            let st = state.clone();
            let rid = rec.id.clone();
            b.connect_clicked(move |_| {
                st.borrow_mut().view = View::Work(rid.clone());
                ui.refresh_view(&st);
                ui.refresh_composer(&st);
                ui.refresh_sidebar(&st);
            });
            self.history_box.add(&b);
        }
        if shown == 0 {
            let l = label(if records.is_empty() { "还没有任务记录" } else { "没有匹配的对话" }, "history-empty");
            l.set_halign(Align::Start);
            self.history_box.add(&l);
        }
        self.history_box.show_all();
        self.refresh_proj_popup(state);
    }

    pub fn refresh_proj_popup(self: &Rc<Self>, state: &SharedState) {
        clear_box(&self.pop_proj_list);
        let projects = state.borrow().data.projects.clone();
        let active_proj = state.borrow().data.active_project.clone();
        if projects.is_empty() {
            let l = label("还没有项目", "pop-desc");
            l.set_halign(Align::Start);
            l.set_margin_start(8);
            l.set_margin_top(4);
            l.set_margin_bottom(4);
            self.pop_proj_list.add(&l);
        }
        for p in projects {
            let b = Button::new();
            b.set_relief(ReliefStyle::None);
            b.style_context().add_class("pop-item");
            if active_proj.as_deref() == Some(p.id.as_str()) { b.style_context().add_class("active"); }
            let row = hbox(8);
            row.add(&label("▸", "pop-ic"));
            let t = label(&p.name, "");
            t.set_halign(Align::Start);
            t.set_hexpand(true);
            t.set_ellipsize(pango::EllipsizeMode::End);
            t.set_max_width_chars(18);
            row.add(&t);
            if active_proj.as_deref() == Some(p.id.as_str()) {
                row.add(&label("✓", "pop-check"));
            }
            b.add(&row);
            b.set_tooltip_text(Some(&p.path));
            let ui = self.clone();
            let st = state.clone();
            let pid = p.id.clone();
            let pname = p.name.clone();
            b.connect_clicked(move |_| {
                ui.pop_proj.popdown();
                st.borrow_mut().data.active_project = Some(pid.clone());
                save_state(&st);
                ui.refresh_all(&st);
                ui.toast(&format!("已切换到项目：{}", pname));
            });
            self.pop_proj_list.add(&b);
        }
        self.pop_proj_list.show_all();
    }

    pub fn refresh_more_popup(self: &Rc<Self>, state: &SharedState) {
        let (n_task, n_art, plan, goal, name) = {
            let s = state.borrow();
            let n_art: usize = s.data.history.iter().map(|r| r.artifacts.len()).sum();
            (s.data.history.len(), n_art, s.data.settings.plan_mode, s.data.settings.goal_mode, s.data.settings.model_name.clone())
        };
        self.more_usage_lbl.set_text(&format!("本次会话 · {} 个任务 / {} 个产物（{}）", n_task, n_art, name));
        self.more_plan_check.set_text(if plan { "✓" } else { "" });
        self.more_goal_check.set_text(if goal { "✓" } else { "" });
    }

    pub fn refresh_composer(self: &Rc<Self>, state: &SharedState) {
        let (view, running, run_mode, model_name, reason, quick, active_name, draft_folder, draft_files, prompt_empty) = {
            let s = state.borrow();
            let proj_name = s.data.active_project.as_ref().and_then(|pid| s.data.projects.iter().find(|p| &p.id == pid)).map(|p| p.name.clone());
            let buf = self.prompt_view.buffer().expect("prompt buffer");
            let (a, b) = buf.bounds();
            let pe = buf.text(&a, &b, false).unwrap_or_default().trim().is_empty();
            (s.view.clone(), s.running.is_some(), s.data.settings.run_mode.clone(), s.data.settings.model_name.clone(), s.data.settings.model_reasoning.clone(), s.data.settings.model_quick.clone(), proj_name, s.drafts.folder.clone(), s.drafts.files.clone(), pe)
        };
        clear_box(&self.ctx_chips);
        let mut has_chip = false;
        if let Some(pn) = &active_name {
            let l = label(&format!("▸ 项目：{}", pn), "ctx-chip");
            l.set_valign(Align::Center);
            self.ctx_chips.add(&l);
            has_chip = true;
        }
        if let Some(f) = &draft_folder {
            has_chip = true;
            let b = Button::new();
            b.set_relief(ReliefStyle::None);
            b.style_context().add_class("ctx-chip");
            let row = hbox(4);
            row.add(&label(&format!("▸ 文件夹：{}", base_name(f)), ""));
            row.add(&label("×", "chip-x"));
            b.add(&row);
            b.set_tooltip_text(Some(f));
            let ui = self.clone();
            let st = state.clone();
            b.connect_clicked(move |_| {
                st.borrow_mut().drafts.folder = None;
                ui.refresh_composer(&st);
            });
            self.ctx_chips.add(&b);
        }
        for f in &draft_files {
            has_chip = true;
            let b = Button::new();
            b.set_relief(ReliefStyle::None);
            b.style_context().add_class("ctx-chip");
            let row = hbox(4);
            row.add(&label(&format!("▸ 文件：{}", base_name(f)), ""));
            row.add(&label("×", "chip-x"));
            b.add(&row);
            b.set_tooltip_text(Some(f));
            let ui = self.clone();
            let st = state.clone();
            let fp = f.clone();
            b.connect_clicked(move |_| {
                st.borrow_mut().drafts.files.retain(|x| x != &fp);
                ui.refresh_composer(&st);
            });
            self.ctx_chips.add(&b);
        }
        if has_chip {
            self.ctx_chips.show_all();
            self.ctx_chips.set_visible(true);
        } else {
            self.ctx_chips.set_visible(false);
        }
        let work_text = match &view {
            View::Chat => "对话",
            View::Cloud => "工作台",
            _ => "全部允许",
        };
        self.work_pill_label.set_text(work_text);
        self.run_pill_label.set_text(if run_mode == "cloud" { "云端运行" } else { "本地运行" });
        self.project_pill_label.set_text(&match &active_name { Some(n) => format!("项目：{}", n), None => "项目".into() });
        let mtext = if quick.is_empty() { format!("{} {}", model_name, reason) } else { quick.clone() };
        self.model_label.set_text(&mtext);
        let can_chat = {
            let s = state.borrow();
            (!s.data.settings.official_cookie.trim().is_empty() && !s.data.settings.official_user_id.trim().is_empty())
                || !s.data.settings.api_key.trim().is_empty()
        };
        let ph = match &view {
            View::Chat => if can_chat { "输入消息，Enter 发送（官方账号对话，不加载网页）" } else { "登录官方账号后输入消息，Enter 发送" },
            _ => "把任务交给豆包工作，/ 使用技能或 @ 添加资料",
        };
        self.prompt_placeholder.set_text(ph);
        self.prompt_placeholder.set_visible(prompt_empty);
        self.update_send_button(running);
    }

    pub fn refresh_view(self: &Rc<Self>, state: &SharedState) {
        let view = state.borrow().view.clone();
        let running = state.borrow().running.is_some();
        let (acc, name, model_name, reason) = {
            let s = state.borrow();
            (s.data.settings.account_name.clone(), s.data.settings.model_name.clone(), s.data.settings.model_reasoning.clone(), s.data.settings.model_reasoning.clone())
        };
        let _ = (acc, model_name, reason);
        let active_key = match &view {
            View::Welcome => "task",
            View::Chat => "chat",
            View::Cloud => "bench",
            View::Work(_) => "",
        };
        for (b, k) in &self.nav_buttons {
            if k == active_key { b.style_context().add_class("active"); } else { b.style_context().remove_class("active"); }
        }
        match &view {
            View::Welcome => {
                self.content_stack.set_visible_child_name("welcome");
                self.conv_title.set_text("新对话");
                self.conv_sub.set_text("本地电脑 · 等待你的任务");
                self.composer_wrap.show();
            }
            View::Work(id) => {
                self.content_stack.set_visible_child_name("work");
                let rec = state.borrow().data.history.iter().find(|r| &r.id == id).cloned();
                if let Some(r) = rec {
                    let ttl = if r.title.trim().is_empty() { short_prompt(&r.prompt) } else { r.title.clone() };
                    self.conv_title.set_text(&ttl);
                    self.conv_sub.set_text(&format!("{} · {}", r.device_label, r.status));
                }
                self.composer_wrap.show();
                self.render_thread(state);
                let adj = self.work_scroll.vadjustment();
                glib::timeout_add_local_once(Duration::from_millis(30), move || {
                    adj.set_value((adj.upper() - adj.page_size()).max(0.0));
                });
            }
            View::Chat => {
                self.content_stack.set_visible_child_name("chat");
                self.conv_title.set_text("对话");
                self.conv_sub.set_text("官方账号对话 · 原生会话（不加载网页）");
                self.composer_wrap.show();
                self.render_chat(state, state.borrow().chat_busy);
                let adj = self.chat_scroll.vadjustment();
                glib::timeout_add_local_once(Duration::from_millis(30), move || {
                    adj.set_value((adj.upper() - adj.page_size()).max(0.0));
                });
            }
            View::Cloud => {
                self.content_stack.set_visible_child_name("cloud");
                self.conv_title.set_text("云端工作台");
                self.conv_sub.set_text("网页是网页 · 电脑版纯 Rust 原生 · 不内嵌网页");
                self.composer_wrap.hide();
            }
        }
        self.update_send_button(running);
        self.refresh_composer(state);
        self.refresh_bench(state);
    }

    pub fn refresh_bench(self: &Rc<Self>, state: &SharedState) {
        clear_box(&self.bench_body);
        let (view, running_id, history) = {
            let s = state.borrow();
            (s.view.clone(), s.running.as_ref().map(|r| r.record_id.clone()), s.data.history.clone())
        };
        let cur_id = match &view {
            View::Work(id) => Some(id.clone()),
            _ => running_id.clone(),
        };
        let cur_rec = cur_id.as_ref().and_then(|id| history.iter().find(|r| &r.id == id)).cloned();

        // progress section
        if let Some(r) = &cur_rec {
            if !r.steps.is_empty() || r.status == "运行中" || r.status == "等待确认" {
                let box_ = vbox(4);
                box_.style_context().add_class("bench-progress");
                let head = hbox(4);
                let title_txt = match r.status.as_str() {
                    "运行中" => "正在执行任务",
                    "等待确认" => "等待你的确认",
                    "已完成" => "最近任务已完成",
                    "失败" => "最近任务执行失败",
                    "已取消" | "已停止" | "已中断" => "最近任务已停止",
                    _ => "任务状态",
                };
                let t = label(title_txt, "bp-title");
                t.set_hexpand(true);
                t.set_halign(Align::Start);
                let dot = label(if r.status == "已完成" { "●" } else if r.status == "运行中" || r.status == "等待确认" { "◐" } else { "○" }, "bp-dot");
                head.add(&t);
                head.add(&dot);
                box_.add(&head);
                let total = r.steps.len();
                let done_n = r.steps.iter().filter(|s| s.status == "done").count();
                let meta = label(&format!("已完成 {}/{} 步 · {}", done_n, total, if r.title.trim().is_empty() { short_prompt(&r.prompt) } else { short_prompt(&r.title) }), "bp-meta");
                meta.set_halign(Align::Start);
                meta.set_ellipsize(pango::EllipsizeMode::End);
                meta.set_max_width_chars(34);
                box_.add(&meta);
                let pb = ProgressBar::new();
                pb.set_show_text(false);
                let frac = if total > 0 { (done_n as f64) / (total as f64) } else if r.status == "运行中" { 0.05 } else { 0.0 };
                pb.set_fraction(frac.clamp(0.0, 1.0));
                box_.add(&pb);
                add_show(&self.bench_body, &box_);
            }
        } else {
            let l = label("暂无进行中的任务", "bench-empty");
            l.set_halign(Align::Start);
            add_show(&self.bench_body, &l);
        }

        // artifacts
        let art_head = hbox(0);
        let ah = label("文档 / 产物", "bench-sec-head");
        ah.set_halign(Align::Start);
        ah.set_hexpand(true);
        art_head.add(&ah);
        add_show(&self.bench_body, &art_head);
        let arts = cur_rec.as_ref().map(|r| r.artifacts.clone()).unwrap_or_default();
        if arts.is_empty() {
            let l = label("暂无产物，任务完成后会显示在这里。", "bench-empty");
            l.set_halign(Align::Start);
            l.set_line_wrap(true);
            l.set_max_width_chars(36);
            add_show(&self.bench_body, &l);
        } else {
            for a in arts {
                let b = Button::new();
                b.set_relief(ReliefStyle::None);
                b.set_focus_on_click(false);
                b.style_context().add_class("b-art-row");
                let row = hbox(8);
                row.set_hexpand(true);
                let ic = label(kind_letter(&a.kind), "artifact-ic");
                ic.style_context().add_class(kind_tile(&a.kind));
                ic.set_size_request(28, 28);
                ic.set_valign(Align::Center);
                let tb = vbox(0);
                tb.set_hexpand(true);
                let nm = label(&a.name, "b-art-name");
                nm.set_halign(Align::Start);
                nm.set_ellipsize(pango::EllipsizeMode::Middle);
                nm.set_max_width_chars(20);
                let sub = label(&format!("{} · {}", kind_name(&a.kind), a.size_text), "b-art-sub");
                sub.set_halign(Align::Start);
                tb.add(&nm);
                tb.add(&sub);
                row.add(&ic);
                row.add(&tb);
                b.add(&row);
                b.set_tooltip_text(Some(&a.path));
                let ui = self.clone();
                let path = a.path.clone();
                let nm2 = a.name.clone();
                b.connect_clicked(move |_| {
                    open_path(&path);
                    ui.toast(&format!("正在打开：{}", nm2));
                });
                add_show(&self.bench_body, &b);
            }
        }

        // skills
        let sk_head = hbox(0);
        let sh = label("技能", "bench-sec-head");
        sh.set_halign(Align::Start);
        sk_head.add(&sh);
        add_show(&self.bench_body, &sk_head);
        let chips_grid = Grid::new();
        chips_grid.set_column_spacing(6);
        chips_grid.set_row_spacing(6);
        chips_grid.style_context().add_class("b-skill-chips");
        let skills = [
            ("W   Word 文档", "写一份项目周报"),
            ("P   PPT 演示", "做一份公司季度总结 PPT 演示文稿"),
            ("X   Excel 表格", "做一份销售数据统计表并汇总分析"),
            ("PDF PDF 文档", "把这份项目方案导出成 PDF 文档"),
            ("▥   数据分析", "做一份销售数据分析报告并生成图表"),
            ("◔   可视化图表", "把季度销售数据做成可视化图表"),
            ("R   开题报告", "帮我写一份关于人工智能教育应用的开题报告"),
            ("📖 论文精读", "帮我精读这篇论文并生成论文精读笔记"),
            (">_  脚本/终端", "运行命令：echo doubao-ok > /tmp/doubao-native-ok.txt && cat /tmp/doubao-native-ok.txt"),
            ("M   Markdown", "把我的需求整理成一份 Markdown 需求说明文档"),
            ("▤   整理文件", "整理我的下载文件夹"),
        ];
        for (i, (nm, pr)) in skills.iter().enumerate() {
            let b = Button::new();
            b.set_relief(ReliefStyle::None);
            b.style_context().add_class("skill-chip");
            let l = label(nm, "");
            b.add(&l);
            let ui = self.clone();
            let st = state.clone();
            let prompt = pr.to_string();
            b.connect_clicked(move |_| {
                st.borrow_mut().view = View::Welcome;
                ui.set_prompt(&prompt);
                ui.refresh_view(&st);
                ui.focus_prompt();
                ui.toast("已填入示例任务，可直接发送或修改");
            });
            chips_grid.attach(&b, (i % 2) as i32, (i / 2) as i32, 1, 1);
        }
        add_show(&self.bench_body, &chips_grid);

        // recent
        let recent_head = hbox(0);
        let rh = label("最近任务", "bench-sec-head");
        rh.set_halign(Align::Start);
        recent_head.add(&rh);
        add_show(&self.bench_body, &recent_head);
        let mut shown_recent = 0;
        for r in history.iter() {
            if cur_id.as_deref() == Some(r.id.as_str()) { continue; }
            shown_recent += 1;
            if shown_recent > 5 { break; }
            let b = Button::new();
            b.set_relief(ReliefStyle::None);
            b.style_context().add_class("b-recent-row");
            let row = hbox(6);
            row.set_hexpand(true);
            let ttl = if r.title.trim().is_empty() { short_prompt(&r.prompt) } else { r.title.clone() };
            let t = label(&ttl, "");
            t.set_halign(Align::Start);
            t.set_hexpand(true);
            t.set_ellipsize(pango::EllipsizeMode::End);
            t.set_max_width_chars(22);
            let tm = label(&rel_time(r.ts), "b-art-sub");
            row.add(&t);
            row.add(&tm);
            b.add(&row);
            let ui = self.clone();
            let st = state.clone();
            let rid = r.id.clone();
            b.connect_clicked(move |_| {
                st.borrow_mut().view = View::Work(rid.clone());
                ui.refresh_view(&st);
                ui.refresh_sidebar(&st);
            });
            add_show(&self.bench_body, &b);
        }
        if shown_recent == 0 {
            let l = label("暂无更多历史任务", "bench-empty");
            l.set_halign(Align::Start);
            add_show(&self.bench_body, &l);
        }

        // media
        let med_head = hbox(0);
        let mh = label("图片 / 视频", "bench-sec-head");
        mh.set_halign(Align::Start);
        med_head.add(&mh);
        add_show(&self.bench_body, &med_head);
        let mut media_items: Vec<(String, String)> = Vec::new();
        for r in history.iter() {
            for a in r.artifacts.iter() {
                let lower = a.path.to_lowercase();
                let is_media = lower.ends_with(".png") || lower.ends_with(".jpg") || lower.ends_with(".jpeg") || lower.ends_with(".gif") || lower.ends_with(".webp")
                    || lower.ends_with(".mp4") || lower.ends_with(".mov") || lower.ends_with(".mkv") || lower.ends_with(".avi") || lower.ends_with(".webm")
                    || a.kind == "image" || a.kind == "video";
                if is_media && !media_items.iter().any(|(p, _)| p == &a.path) {
                    let nm = if a.name.trim().is_empty() { std::path::Path::new(&a.path).file_name().map(|x| x.to_string_lossy().to_string()).unwrap_or_else(|| a.path.clone()) } else { a.name.clone() };
                    media_items.push((a.path.clone(), nm));
                }
            }
        }
        if media_items.is_empty() {
            let med_empty = label("暂无图片或视频", "b-media-empty");
            med_empty.set_halign(Align::Start);
            add_show(&self.bench_body, &med_empty);
        } else {
            for (path, name) in media_items.into_iter().take(6) {
                let b = Button::new();
                b.set_relief(ReliefStyle::None);
                b.style_context().add_class("b-recent-row");
                let row = hbox(6);
                row.set_hexpand(true);
                let t = label(&name, "");
                t.set_halign(Align::Start);
                t.set_hexpand(true);
                t.set_ellipsize(pango::EllipsizeMode::Middle);
                row.add(&t);
                row.add(&label("打开", "b-art-sub"));
                b.add(&row);
                b.connect_clicked(move |_| { let _ = std::process::Command::new("xdg-open").arg(&path).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn(); });
                add_show(&self.bench_body, &b);
            }
        }

        // view all
        let b = Button::new();
        b.set_relief(ReliefStyle::None);
        b.style_context().add_class("bench-link");
        let row = hbox(6);
        let bl = label("查看全部对话  →", "");
        bl.set_halign(Align::Start);
        row.add(&bl);
        b.add(&row);
        let ui = self.clone();
        let st = state.clone();
        b.connect_clicked(move |_| {
            let hist = st.borrow().data.history.clone();
            if hist.is_empty() {
                ui.toast("还没有历史对话");
                return;
            }
            let mut txt = String::new();
            for (i, r) in hist.iter().take(20).enumerate() {
                txt.push_str(&format!("{}. {}　{} · {}\n", i + 1, if r.title.trim().is_empty() { short_prompt(&r.prompt) } else { r.title.clone() }, rel_time(r.ts), r.status));
            }
            ui.open_simple("全部对话（最近 20 条）", &txt, vec![SimpleAction { label: "关闭".into(), primary: true, action: None }]);
        });
        add_show(&self.bench_body, &b);
        show_dynamic(&self.bench_body);
    }

    pub fn render_chat(self: &Rc<Self>, state: &SharedState, thinking: bool) {
        clear_box(&self.chat_box);
        let (msgs, has_key, api_model, busy, sel_model, official_logged, official_name, official_uid) = {
            let s = state.borrow();
            let off = !s.data.settings.official_cookie.trim().is_empty() && !s.data.settings.official_user_id.trim().is_empty();
            (s.data.chat.clone(), !s.data.settings.api_key.trim().is_empty(), resolve_api_model(&s.data.settings), s.chat_busy, s.data.settings.model_name.clone(), off, s.data.settings.official_nickname.clone(), s.data.settings.official_user_id.clone())
        };
        if !official_logged && !has_key {
            let guide = vbox(8);
            guide.style_context().add_class("chat-guide");
            let t = label("登录豆包官方账号", "pop-title");
            t.set_halign(Align::Start);
            let d = label("登录官方账号后即可直接与豆包对话，不需要填写任何 API Key。支持二维码扫码、手机号短信验证码两种官方登录方式（纯原生，不内嵌网页）。\n\n「本地任务」（Word/PPT/Excel/PDF/数据分析/可视化/开题报告/论文精读/整理/终端）不需要账号也不需要 API，可直接使用。", "");
            d.set_line_wrap(true);
            d.set_max_width_chars(68);
            d.set_xalign(0.0);
            guide.add(&t);
            guide.add(&d);
            let btns = hbox(8);
            let b1 = small_button("登录官方账号", true);
            let ui = self.clone();
            let st_b1 = state.clone();
            b1.connect_clicked(move |_| { open_official_login(&ui, &st_b1); });
            let b2 = small_button("使用 API Key（可选）", false);
            let ui2 = self.clone();
            let st2 = state.clone();
            b2.connect_clicked(move |_| {
                *ui2.settings_advanced_api.borrow_mut() = true;
                ui2.open_settings(&st2, "账号");
            });
            let b3 = small_button("返回本地任务", false);
            let ui3 = self.clone();
            let st3 = state.clone();
            b3.connect_clicked(move |_| {
                st3.borrow_mut().view = View::Welcome;
                ui3.refresh_view(&st3);
            });
            btns.add(&b1);
            btns.add(&b2);
            btns.add(&b3);
            guide.add(&btns);
            self.chat_box.add(&guide);
        }
        if msgs.is_empty() && official_logged {
            let nick = if official_name.trim().is_empty() { "豆包用户" } else { official_name.trim() };
            let d = label(&format!("已登录官方账号：{}（userId {}）\n直接在下方输入内容即可与豆包对话，不需要 API Key。", nick, official_uid), "pop-desc");
            d.set_line_wrap(true);
            d.set_max_width_chars(64);
            d.set_xalign(0.0);
            d.set_margin_top(8);
            d.set_margin_bottom(8);
            self.chat_box.add(&d);
        }
        if msgs.is_empty() && has_key && !official_logged {
            let d = label(&format!("第三方 API 对话已就绪（可选方式）\n当前模型：{} → {}\n在下方输入内容并回车发送；登录官方账号后无需配置 API Key。", sel_model, if api_model.is_empty() { "（未绑定，请到设置填写 Endpoint ID）" } else { api_model.as_str() }), "pop-desc");
            d.set_line_wrap(true);
            d.set_max_width_chars(64);
            d.set_xalign(0.0);
            d.set_margin_top(8);
            d.set_margin_bottom(8);
            self.chat_box.add(&d);
        }
        for m in msgs {
            let row = hbox(0);
            let is_user = m.role == "user";
            row.set_halign(if is_user { Align::End } else { Align::Start });
            let is_err = !is_user && m.content.starts_with("请求失败：");
            let bubble = vbox(0);
            bubble.style_context().add_class(if is_user { "msg-user" } else { "msg-ai" });
            if is_err { bubble.style_context().add_class("msg-ai-err"); }
            let l = label(&m.content, "");
            l.set_line_wrap(true);
            l.set_line_wrap_mode(pango::WrapMode::WordChar);
            l.set_max_width_chars(72);
            l.set_xalign(0.0);
            l.set_selectable(true);
            bubble.add(&l);
            row.add(&bubble);
            self.chat_box.add(&row);
        }
        if thinking || busy {
            let row = hbox(0);
            row.set_halign(Align::Start);
            let bubble = vbox(0);
            bubble.style_context().add_class("msg-ai");
            let l = label("正在思考…", "pop-desc");
            bubble.add(&l);
            row.add(&bubble);
            self.chat_box.add(&row);
        }
        show_dynamic(&self.chat_box);
    }

    pub fn render_thread(self: &Rc<Self>, state: &SharedState) {
        clear_box(&self.thread_box);
        let view = state.borrow().view.clone();
        let rec = match &view {
            View::Work(id) => state.borrow().data.history.iter().find(|r| &r.id == id).cloned(),
            _ => None,
        };
        let rec = match rec { Some(r) => r, None => return };
        let is_running = state.borrow().running.as_ref().map(|r| r.record_id == rec.id).unwrap_or(false);

        // user bubble
        let user_row = hbox(0);
        user_row.set_halign(Align::End);
        let ub = vbox(0);
        ub.style_context().add_class("msg-user");
        let ul = label(&rec.prompt, "");
        ul.set_line_wrap(true);
        ul.set_line_wrap_mode(pango::WrapMode::WordChar);
        ul.set_max_width_chars(74);
        ul.set_xalign(0.0);
        ul.set_selectable(true);
        ub.add(&ul);
        user_row.add(&ub);
        self.thread_box.add(&user_row);

        // assistant task card
        let card = vbox(8);
        card.style_context().add_class("task-card");

        let head = hbox(8);
        let avatar = label("豆", "tc-avatar");
        avatar.set_valign(Align::Start);
        let ttl_rc = if rec.title.trim().is_empty() { short_prompt(&rec.prompt) } else { rec.title.clone() };
        let title = label(&ttl_rc, "tc-title");
        title.set_halign(Align::Start);
        title.set_hexpand(true);
        title.set_line_wrap(true);
        title.set_line_wrap_mode(pango::WrapMode::WordChar);
        title.set_max_width_chars(46);
        let (status_txt, status_cls) = match rec.status.as_str() {
            "已完成" => ("已完成", "status-done"),
            "运行中" => ("执行中", "status-run"),
            "等待确认" => ("等待确认", "status-run"),
            "失败" => ("失败", "status-err"),
            "已取消" => ("已取消", "status-cancel"),
            "已停止" => ("已停止", "status-cancel"),
            "已中断" => ("已中断", "status-cancel"),
            _ => (rec.status.as_str(), "status-cancel"),
        };
        let pill = label(status_txt, "status-pill");
        pill.style_context().add_class(status_cls);
        pill.set_valign(Align::Start);
        head.add(&avatar);
        head.add(&title);
        head.add(&pill);
        card.add(&head);

        let meta = label(&format!(
            "工作模式：{} · 工作设备：{} · 确认方式：{} · 工作目录：{}",
            rec.mode_label, rec.device_label, rec.confirm_label,
            rec.context_folder.clone().unwrap_or_else(|| "默认工作目录".into())
        ), "tc-meta");
        meta.set_halign(Align::Start);
        meta.set_line_wrap(true);
        meta.set_max_width_chars(72);
        card.add(&meta);

        if !rec.steps.is_empty() {
            let steps_box = vbox(1);
            steps_box.style_context().add_class("steps-box");
            for st in &rec.steps {
                let row = hbox(4);
                row.style_context().add_class("step-row");
                if st.status == "running" { row.style_context().add_class("step-running"); }
                let sym = match st.status.as_str() {
                    "done" => "✓",
                    "running" => "◐",
                    "error" => "✕",
                    _ => "○",
                };
                let chk = label(sym, "step-check");
                if st.status == "pending" || st.status == "error" { chk.style_context().add_class("step-pending"); }
                chk.set_valign(Align::Start);
                let txt = label(&st.text, "step-text");
                txt.set_halign(Align::Start);
                txt.set_hexpand(true);
                txt.set_line_wrap(true);
                txt.set_line_wrap_mode(pango::WrapMode::WordChar);
                txt.set_max_width_chars(66);
                row.add(&chk);
                row.add(&txt);
                steps_box.add(&row);
            }
            card.add(&steps_box);
        }

        if !rec.logs.is_empty() {
            let logs_box = vbox(2);
            logs_box.style_context().add_class("tc-logs");
            let take_n = 6usize.min(rec.logs.len());
            let tail = &rec.logs[rec.logs.len() - take_n..];
            let ll = label(&tail.join("\n"), "");
            ll.set_halign(Align::Start);
            ll.set_line_wrap(true);
            ll.set_line_wrap_mode(pango::WrapMode::Char);
            ll.set_max_width_chars(68);
            ll.set_selectable(true);
            ll.set_xalign(0.0);
            ll.set_justify(gtk::Justification::Left);
            logs_box.add(&ll);
            card.add(&logs_box);
        }

        if let Some(c) = &rec.confirm {
            if c.pending {
                let cb = vbox(6);
                cb.style_context().add_class("confirm-box");
                let ml = label(&format!("需要确认：{}", c.message), "");
                ml.set_line_wrap(true);
                ml.set_max_width_chars(68);
                ml.set_xalign(0.0);
                cb.add(&ml);
                let btns = hbox(8);
                let allow = small_button("允许", true);
                let deny = small_button("拒绝", false);
                let ui1 = self.clone();
                let st1 = state.clone();
                allow.connect_clicked(move |_| answer_confirm(&ui1, &st1, true));
                let ui2 = self.clone();
                let st2 = state.clone();
                deny.connect_clicked(move |_| answer_confirm(&ui2, &st2, false));
                btns.add(&allow);
                btns.add(&deny);
                cb.add(&btns);
                card.add(&cb);
            } else if !c.answer.is_empty() {
                let answered = label(if c.answer == "yes" { "已允许执行该操作" } else { "已拒绝该操作，任务继续执行剩余步骤" }, "pop-desc");
                answered.set_halign(Align::Start);
                card.add(&answered);
            }
        }

        // artifacts
        for a in &rec.artifacts {
            let ac = hbox(10);
            ac.style_context().add_class("artifact-card");
            let ic = label(kind_letter(&a.kind), "artifact-ic");
            ic.style_context().add_class(kind_tile(&a.kind));
            ic.set_valign(Align::Center);
            ic.set_size_request(30, 30);
            let info = vbox(0);
            info.set_hexpand(true);
            let nm = label(&a.name, "ac-name");
            nm.set_halign(Align::Start);
            nm.set_ellipsize(pango::EllipsizeMode::Middle);
            nm.set_max_width_chars(46);
            let sub_txt = if a.preview.trim().is_empty() { format!("{} · {}", kind_name(&a.kind), a.size_text) } else { format!("{} · {} · {}", kind_name(&a.kind), a.size_text, a.preview) };
            let sub = label(&sub_txt, "ac-prev");
            sub.set_halign(Align::Start);
            sub.set_ellipsize(pango::EllipsizeMode::End);
            sub.set_max_width_chars(52);
            info.add(&nm);
            info.add(&sub);
            let b_open = small_button("打开", false);
            let b_copy = small_button("复制路径", false);
            let ui1 = self.clone();
            let p1 = a.path.clone();
            let n1 = a.name.clone();
            b_open.connect_clicked(move |_| {
                open_path(&p1);
                ui1.toast(&format!("正在打开：{}", n1));
            });
            let ui2 = self.clone();
            let p2 = a.path.clone();
            b_copy.connect_clicked(move |_| {
                set_clipboard(&p2);
                ui2.toast("已复制产物路径");
            });
            ac.add(&ic);
            ac.add(&info);
            ac.add(&b_open);
            ac.add(&b_copy);
            ac.set_tooltip_text(Some(&a.path));
            card.add(&ac);
        }

        if !rec.summary.trim().is_empty() {
            let sb = vbox(0);
            sb.style_context().add_class("summary-box");
            if rec.status == "失败" { sb.style_context().add_class("summary-err"); }
            let sl = label(&rec.summary, "");
            sl.set_line_wrap(true);
            sl.set_line_wrap_mode(pango::WrapMode::WordChar);
            sl.set_max_width_chars(70);
            sl.set_xalign(0.0);
            sl.set_selectable(true);
            sb.add(&sl);
            card.add(&sb);
        }

        if !rec.out_dir.trim().is_empty() {
            let out_row = hbox(6);
            let ol = label(&format!("输出目录：{}", rec.out_dir), "pop-desc");
            ol.set_halign(Align::Start);
            ol.set_hexpand(true);
            ol.set_ellipsize(pango::EllipsizeMode::Middle);
            ol.set_max_width_chars(58);
            let oc = small_button("复制目录", false);
            let ui_c = self.clone();
            let od = rec.out_dir.clone();
            oc.connect_clicked(move |_| { set_clipboard(&od); ui_c.toast("已复制输出目录"); });
            out_row.add(&ol);
            out_row.add(&oc);
            card.add(&out_row);
        }

        // footer actions
        let foot = hbox(8);
        if is_running || rec.status == "等待确认" {
            let stop = small_button("停止任务", false);
            let ui = self.clone();
            let st = state.clone();
            stop.connect_clicked(move |_| stop_worker(&ui, &st));
            foot.add(&stop);
        } else {
            let rerun = small_button("重新运行", false);
            let ui = self.clone();
            let st = state.clone();
            let rid = rec.id.clone();
            rerun.connect_clicked(move |_| retry_record(&ui, &st, &rid));
            let od_open = small_button("打开输出目录", true);
            let ui2 = self.clone();
            let od = rec.out_dir.clone();
            od_open.connect_clicked(move |_| {
                if od.trim().is_empty() { ui2.toast("该任务没有输出目录"); } else { open_path(&od); }
            });
            foot.add(&rerun);
            foot.add(&od_open);
        }
        card.add(&foot);
        self.thread_box.add(&card);
        show_dynamic(&self.thread_box);
    }

    pub fn rebuild_model_popup(self: &Rc<Self>, state: &SharedState) {
        clear_box(&self.model_list_box);
        clear_box(&self.model_left_box);
        let (model_name, reasoning, context, quick, out_rate_total) = {
            let s = state.borrow();
            (s.data.settings.model_name.clone(), s.data.settings.model_reasoning.clone(), s.data.settings.model_context.clone(), s.data.settings.model_quick.clone(), 0u32)
        };
        let _ = out_rate_total;
        // quick rows
        let qsec = label("快捷档", "pop-sec");
        qsec.set_halign(Align::Start);
        self.model_list_box.add(&qsec);
        let quicks = [("⚡", "较快", "0.01x"), ("◐", "均衡", "0.25x"), ("◎", "深度", "0.50x")];
        for (ic, nm, rate) in quicks {
            let b = Button::new();
            b.set_relief(ReliefStyle::None);
            b.style_context().add_class("quick-row");
            let row = hbox(8);
            let icl = label(ic, "quick-ic");
            row.add(&icl);
            let nl = label(nm, "quick-name");
            nl.set_halign(Align::Start);
            nl.set_hexpand(true);
            row.add(&nl);
            let rl = label(rate, "mr-rate");
            row.add(&rl);
            let want = format!("{} {}", nm, rate);
            if quick == want {
                let ck = label("✓", "model-check");
                row.add(&ck);
            }
            b.add(&row);
            let ui = self.clone();
            let st = state.clone();
            let w2 = want.clone();
            b.connect_clicked(move |_| {
                {
                    let mut s = st.borrow_mut();
                    s.data.settings.model_quick = w2.clone();
                }
                save_state(&st);
                ui.rebuild_model_popup(&st);
                ui.refresh_composer(&st);
                ui.toast(&format!("已选择快捷档：{}", w2));
            });
            self.model_list_box.add(&b);
        }
        self.model_list_box.add(&sep_h());
        // models
        for m in MODELS {
            let b = Button::new();
            b.set_relief(ReliefStyle::None);
            b.style_context().add_class("model-row");
            let row = hbox(6);
            row.set_hexpand(true);
            let ck_holder = label(if quick.is_empty() && model_name == m.name { "✓" } else { "" }, "model-check");
            ck_holder.set_size_request(16, -1);
            row.add(&ck_holder);
            let nm = label(m.name, "mr-name");
            nm.set_halign(Align::Start);
            row.add(&nm);
            if !m.badge.is_empty() {
                let bd = label(m.badge, "badge");
                bd.style_context().add_class(m.badge_cls);
                row.add(&bd);
            }
            let sp = hbox(0);
            sp.set_hexpand(true);
            row.add(&sp);
            let rt = label(m.rate, "mr-rate");
            row.add(&rt);
            b.add(&row);
            b.set_tooltip_text(Some(m.desc));
            let ui = self.clone();
            let st = state.clone();
            let mname = m.name.to_string();
            let mdesc = m.desc.to_string();
            let mid = m.api_model.to_string();
            b.connect_clicked(move |_| {
                {
                    let mut s = st.borrow_mut();
                    s.data.settings.model_name = mname.clone();
                    s.data.settings.model_quick = String::new();
                    // 选择模型时同步绑定实际请求的火山方舟 Model ID，避免界面与请求模型不一致
                    if !mid.is_empty() {
                        s.data.settings.api_model = mid.clone();
                    } else if is_ark_url(&s.data.settings.api_url) {
                        s.data.settings.api_model = String::new();
                    }
                }
                save_state(&st);
                ui.rebuild_model_popup(&st);
                ui.refresh_composer(&st);
                ui.model_label.set_text(&format!("{} {}", mname, st.borrow().data.settings.model_reasoning));
                if mid.is_empty() {
                    ui.toast(&format!("已切换模型：{}（请在 设置 → 账号 手动填写模型 Endpoint ID）", mname));
                } else {
                    ui.toast(&format!("已切换模型：{} → 请求模型 {}", mname, mid));
                }
                let _ = &mdesc;
            });
            self.model_list_box.add(&b);
        }

        // info panel
        let info = model_info(&model_name);
        let head = hbox(6);
        let title = label(info.name, "mi-title");
        title.set_halign(Align::Start);
        title.set_hexpand(true);
        head.add(&title);
        if !info.badge.is_empty() {
            let bd = label(info.badge, "badge");
            bd.style_context().add_class(info.badge_cls);
            head.add(&bd);
        }
        self.model_left_box.add(&head);
        let desc = label(info.desc, "mi-desc");
        desc.set_line_wrap(true);
        desc.set_line_wrap_mode(pango::WrapMode::WordChar);
        desc.set_max_width_chars(30);
        desc.set_xalign(0.0);
        self.model_left_box.add(&desc);
        let bind_txt = if info.api_model.is_empty() { "请求模型：未收录（需在设置中手动填写 Endpoint ID）".to_string() } else { format!("火山方舟请求模型：{}", info.api_model) };
        let bind = label(&bind_txt, "mi-rate");
        bind.set_line_wrap(true);
        bind.set_line_wrap_mode(pango::WrapMode::WordChar);
        bind.set_max_width_chars(34);
        bind.set_xalign(0.0);
        self.model_left_box.add(&bind);
        let rate_row = hbox(4);
        let r1 = label("模型费率", "mi-rate");
        let sp = hbox(0);
        sp.set_hexpand(true);
        let r2 = label(info.rate, "mi-rate");
        rate_row.add(&r1);
        rate_row.add(&sp);
        rate_row.add(&r2);
        self.model_left_box.add(&rate_row);
        self.model_left_box.add(&sep_h());

        let open_sub = self.model_sub_open.borrow().clone();

        // reasoning row
        let rb = Button::new();
        rb.set_relief(ReliefStyle::None);
        rb.style_context().add_class("mi-row");
        let rrow = hbox(4);
        rrow.set_hexpand(true);
        let rt = label("推理强度", "mi-row-title");
        rt.set_halign(Align::Start);
        rt.set_hexpand(true);
        let rv = label(&format!("{}  ⌄", reasoning), "mi-row-val");
        rrow.add(&rt);
        rrow.add(&rv);
        rb.add(&rrow);
        let ui = self.clone();
        let st_rb = state.clone();
        rb.connect_clicked(move |_| {
            let mut o = ui.model_sub_open.borrow_mut();
            *o = if o.as_deref() == Some("reason") { None } else { Some("reason".into()) };
            drop(o);
            ui.rebuild_model_popup(&st_rb);
        });
        self.model_left_box.add(&rb);
        if open_sub.as_deref() == Some("reason") {
            let sub = hbox(4);
            sub.style_context().add_class("mi-sub");
            for lv in REASON_LEVELS {
                let b = Button::new();
                b.set_relief(ReliefStyle::None);
                b.style_context().add_class("mi-sub-btn");
                if *lv == reasoning { b.style_context().add_class("on"); }
                let l = label(lv, "");
                b.add(&l);
                let ui2 = self.clone();
                let st2 = state.clone();
                let lv2 = lv.to_string();
                b.connect_clicked(move |_| {
                    st2.borrow_mut().data.settings.model_reasoning = lv2.clone();
                    save_state(&st2);
                    *ui2.model_sub_open.borrow_mut() = None;
                    ui2.rebuild_model_popup(&st2);
                    ui2.refresh_composer(&st2);
                });
                sub.add(&b);
            }
            self.model_left_box.add(&sub);
        }

        // context row
        let cb = Button::new();
        cb.set_relief(ReliefStyle::None);
        cb.style_context().add_class("mi-row");
        let crow = hbox(4);
        crow.set_hexpand(true);
        let ct = label("上下文窗口", "mi-row-title");
        ct.set_halign(Align::Start);
        ct.set_hexpand(true);
        let cv = label(&format!("{}  ⌄", context), "mi-row-val");
        crow.add(&ct);
        crow.add(&cv);
        cb.add(&crow);
        let ui = self.clone();
        let st_cb = state.clone();
        cb.connect_clicked(move |_| {
            let mut o = ui.model_sub_open.borrow_mut();
            *o = if o.as_deref() == Some("context") { None } else { Some("context".into()) };
            drop(o);
            ui.rebuild_model_popup(&st_cb);
        });
        self.model_left_box.add(&cb);
        if open_sub.as_deref() == Some("context") {
            let sub = hbox(4);
            sub.style_context().add_class("mi-sub");
            for sz in CONTEXT_SIZES {
                let b = Button::new();
                b.set_relief(ReliefStyle::None);
                b.style_context().add_class("mi-sub-btn");
                if *sz == context { b.style_context().add_class("on"); }
                let l = label(sz, "");
                b.add(&l);
                let ui2 = self.clone();
                let st2 = state.clone();
                let sz2 = sz.to_string();
                b.connect_clicked(move |_| {
                    st2.borrow_mut().data.settings.model_context = sz2.clone();
                    save_state(&st2);
                    *ui2.model_sub_open.borrow_mut() = None;
                    ui2.rebuild_model_popup(&st2);
                    ui2.refresh_composer(&st2);
                });
                sub.add(&b);
            }
            self.model_left_box.add(&sub);
        }

        let tip = label("模型列表取自 Windows 端豆包界面；登录官方账号后对话会自动匹配官方工作模型，无需配置 API。只有在「设置 → 账号 → 高级（可选）」使用第三方 API 时，才需要填写 Endpoint ID。", "pop-desc");
        tip.set_line_wrap(true);
        tip.set_max_width_chars(32);
        tip.set_xalign(0.0);
        tip.set_margin_top(8);
        self.model_left_box.add(&tip);
        self.model_left_box.show_all();
        self.model_list_box.show_all();
    }
}

fn set_row(icon: &str, color: &str, title: &str, desc: &str, right: &impl IsA<gtk::Widget>) -> GBox {
    let row = hbox(10);
    row.style_context().add_class("set-row");
    if !icon.is_empty() {
        let ic = label(icon, "set-ic");
        ic.style_context().add_class(color);
        ic.set_size_request(30, 30);
        ic.set_valign(Align::Center);
        row.add(&ic);
    }
    let tb = vbox(1);
    tb.set_hexpand(true);
    tb.set_valign(Align::Center);
    let t = label(title, "set-title");
    t.set_halign(Align::Start);
    tb.add(&t);
    if !desc.is_empty() {
        let d = label(desc, "set-desc");
        d.set_halign(Align::Start);
        d.set_line_wrap(true);
        d.set_line_wrap_mode(pango::WrapMode::WordChar);
        d.set_max_width_chars(54);
        tb.add(&d);
    }
    row.add(&tb);
    right.as_ref().set_valign(Align::Center);
    row.add(right);
    row
}

fn switch_widget<F: Fn(bool) + 'static>(active: bool, on: F) -> Switch {
    let sw = Switch::new();
    sw.set_active(active);
    sw.set_valign(Align::Center);
    sw.set_halign(Align::End);
    sw.connect_state_set(move |_, v| {
        on(v);
        glib::Propagation::Proceed
    });
    sw
}

fn pick_folder(parent: &Window, title: &str) -> Option<String> {
    let d = gtk::FileChooserNative::new(Some(title), Some(parent), gtk::FileChooserAction::SelectFolder, Some("选择"), Some("取消"));
    let resp = d.run();
    let path = d.filename().map(|p| p.to_string_lossy().to_string());
    d.hide();
    if resp == gtk::ResponseType::Accept { path } else { None }
}

fn pick_files(parent: &Window, title: &str) -> Vec<String> {
    let d = gtk::FileChooserNative::new(Some(title), Some(parent), gtk::FileChooserAction::Open, Some("添加"), Some("取消"));
    d.set_select_multiple(true);
    let resp = d.run();
    let paths: Vec<String> = if resp == gtk::ResponseType::Accept {
        d.filenames().into_iter().map(|p| p.to_string_lossy().to_string()).collect()
    } else { Vec::new() };
    d.hide();
    paths
}

impl Ui {
    pub fn filter_settings_nav(&self) {
        let q = self.settings_search.text().to_string().trim().to_lowercase();
        for (b, name) in self.settings_nav_buttons.borrow().iter() {
            let show = q.is_empty() || name.to_lowercase().contains(&q);
            b.set_visible(show);
        }
    }

    pub fn select_button(self: &Rc<Self>, options: &[&str], current: &str, on_pick: Rc<dyn Fn(String)>) -> Button {
        let b = Button::new();
        b.set_relief(ReliefStyle::None);
        b.set_focus_on_click(false);
        b.style_context().add_class("set-select");
        let row = hbox(4);
        let l = label(current, "");
        row.add(&l);
        let c = label("⌄", "acc-chev");
        row.add(&c);
        b.add(&row);
        let opts: Vec<String> = options.iter().map(|s| s.to_string()).collect();
        let cur = current.to_string();
        let ui = self.clone();
        b.connect_clicked(move |btn| {
            let p = make_popover(btn);
            p.set_position(PositionType::Bottom);
            if ui.window.style_context().has_class("dark") { p.style_context().add_class("dark"); }
            let card = vbox(2);
            card.style_context().add_class("pop-card");
            card.set_size_request(168, -1);
            for o in &opts {
                let ib = Button::new();
                ib.set_relief(ReliefStyle::None);
                ib.style_context().add_class("pop-item");
                if o == &cur { ib.style_context().add_class("active"); }
                let r = hbox(6);
                r.set_hexpand(true);
                let ol = label(o, "");
                ol.set_halign(Align::Start);
                ol.set_hexpand(true);
                r.add(&ol);
                if o == &cur { r.add(&label("✓", "pop-check")); }
                ib.add(&r);
                let p2 = p.clone();
                let cb = on_pick.clone();
                let o2 = o.clone();
                ib.connect_clicked(move |_| {
                    p2.popdown();
                    cb(o2.clone());
                });
                card.add(&ib);
            }
            p.add(&card);
            p.show_all();
            ui.popovers.borrow_mut().push(p.clone());
            p.popup();
        });
        b
    }

    fn add_group(&self, title: &str) -> GBox {
        let t = label(title, "set-group-title");
        t.set_halign(Align::Start);
        self.settings_content.add(&t);
        let card = vbox(0);
        card.style_context().add_class("set-card");
        self.settings_content.add(&card);
        card
    }

    pub fn render_settings(self: &Rc<Self>, state: &SharedState) {
        let tab = self.settings_tab.borrow().clone();
        self.settings_title.set_text(&tab);
        for (b, name) in self.settings_nav_buttons.borrow().iter() {
            if name == &tab { b.style_context().add_class("active"); } else { b.style_context().remove_class("active"); }
        }
        clear_box(&self.settings_content);
        let (settings, rec_count, projects_count, api_has_key) = {
            let s = state.borrow();
            (s.data.settings.clone(), s.data.history.len(), s.data.projects.len(), !s.data.settings.api_key.trim().is_empty())
        };
        let _ = api_has_key;
        match tab.as_str() {
            "账号" => {
                let off_logged = !settings.official_cookie.trim().is_empty() && !settings.official_user_id.trim().is_empty();
                let nick = if settings.official_nickname.trim().is_empty() { "豆包用户".to_string() } else { settings.official_nickname.trim().to_string() };
                let off_card = self.add_group("官方账号");
                let hero = vbox(10);
                hero.style_context().add_class("acct-hero");
                let line = hbox(12);
                let av = label("豆", "avatar-lg");
                av.set_valign(Align::Center);
                let info = vbox(2);
                info.set_hexpand(true);
                let name_lbl = label(if off_logged { &nick } else { "未登录官方账号" }, "acct-hero-name");
                name_lbl.set_halign(Align::Start);
                let sub_txt = if off_logged {
                    format!("官方账号 {} · 直接对话，无需 API Key", settings.official_user_id)
                } else {
                    "使用官方手机端扫码或手机号验证码登录，登录后即可直接与豆包对话".to_string()
                };
                let sub_lbl = label(&sub_txt, "acct-hero-sub");
                sub_lbl.set_halign(Align::Start);
                sub_lbl.set_line_wrap(true);
                sub_lbl.set_max_width_chars(50);
                info.add(&name_lbl);
                info.add(&sub_lbl);
                let off_btn = small_button(if off_logged { "切换账号" } else { "登录官方账号" }, true);
                off_btn.set_valign(Align::Center);
                {
                    let ui_o = self.clone();
                    let st_o = state.clone();
                    off_btn.connect_clicked(move |_| {
                        let ui2 = ui_o.clone();
                        let st2 = st_o.clone();
                        crate::official_login::open_dialog(&ui_o.window, move |res| {
                            let sync = crate::official_login::sync_to_dock(&res);
                            {
                                let mut stb = st2.borrow_mut();
                                let s = &mut stb.data.settings;
                                s.official_cookie = res.cookie.clone();
                                s.official_user_id = res.user_id.clone();
                                s.official_nickname = res.nickname.clone();
                                s.official_device_id = res.device_id.clone();
                                s.official_web_id = res.web_id.clone();
                                s.official_logged_at = chrono::Utc::now().timestamp();
                                if !res.nickname.trim().is_empty() { s.account_name = res.nickname.clone(); }
                                s.account_id = res.user_id.clone();
                            }
                            save_state(&st2);
                            ui2.refresh_all(&st2);
                            ui2.open_settings(&st2, "账号");
                            let msg = match sync {
                                Ok(name) => format!("官方账号登录成功：{}（userId {}）", name, res.user_id),
                                Err(e) => format!("官方账号登录成功（userId {}），同步官方会话失败：{}", res.user_id, e),
                            };
                            ui2.toast(&msg);
                        });
                    });
                }
                line.add(&av);
                line.add(&info);
                line.add(&off_btn);
                hero.add(&line);
                if off_logged {
                    let strip = hbox(8);
                    let st_pill = label("官方账号直连", "acct-pill");
                    let tip = label("直接使用官方账号会话进行原生流式对话，不需要填写 API Key", "acct-hero-sub");
                    tip.set_hexpand(true);
                    tip.set_halign(Align::Start);
                    strip.add(&st_pill);
                    strip.add(&tip);
                    hero.add(&strip);
                }
                off_card.add(&hero);
                if off_logged {
                    let logout_row = hbox(8);
                    let ltxt = vbox(1);
                    ltxt.set_hexpand(true);
                    let lt = label("退出官方账号", "set-title");
                    lt.set_halign(Align::Start);
                    let ld = label("仅清除本机保存的官方登录会话，历史对话与本地产物不受影响", "set-desc");
                    ld.set_halign(Align::Start);
                    ltxt.add(&lt);
                    ltxt.add(&ld);
                    let btn_logout = small_button("退出登录", false);
                    {
                        let ui_l = self.clone();
                        let st_l = state.clone();
                        btn_logout.connect_clicked(move |_| {
                            {
                                let mut stb = st_l.borrow_mut();
                                let s = &mut stb.data.settings;
                                let old_uid = s.official_user_id.clone();
                                s.official_cookie.clear();
                                s.official_user_id.clear();
                                s.official_nickname.clear();
                                s.official_device_id.clear();
                                s.official_web_id.clear();
                                s.official_logged_at = 0;
                                if !old_uid.is_empty() && s.account_id == old_uid { s.account_name.clear(); s.account_id.clear(); }
                            }
                            save_state(&st_l);
                            ui_l.refresh_all(&st_l);
                            ui_l.open_settings(&st_l, "账号");
                            ui_l.toast("已退出官方账号");
                        });
                    }
                    logout_row.add(&ltxt);
                    logout_row.add(&btn_logout);
                    let wrap = vbox(0);
                    wrap.style_context().add_class("set-row");
                    wrap.set_margin_top(6);
                    wrap.add(&logout_row);
                    off_card.add(&wrap);
                }

                // 第三方 API 仅作为可选高级能力，默认收起，不打扰普通用户
                let api_open = *self.settings_advanced_api.borrow();
                let adv_card = self.add_group("高级（可选）");
                let adv_row = hbox(10);
                adv_row.style_context().add_class("set-row");
                let adv_txt = vbox(1);
                adv_txt.set_hexpand(true);
                let adv_title = label("第三方模型 API", "set-title");
                adv_title.set_halign(Align::Start);
                let adv_desc = label("仅在使用自己的火山方舟 / OpenAI 兼容 API Key 时展开；登录官方账号后无需配置任何 API。", "set-desc");
                adv_desc.set_halign(Align::Start);
                adv_desc.set_line_wrap(true);
                adv_desc.set_line_wrap_mode(pango::WrapMode::WordChar);
                adv_desc.set_max_width_chars(54);
                adv_txt.add(&adv_title);
                adv_txt.add(&adv_desc);
                let btn_adv = small_button(if api_open { "收起" } else { "配置" }, false);
                {
                    let ui_a = self.clone();
                    let st_a = state.clone();
                    btn_adv.connect_clicked(move |_| {
                        let cur = *ui_a.settings_advanced_api.borrow();
                        *ui_a.settings_advanced_api.borrow_mut() = !cur;
                        ui_a.render_settings(&st_a);
                    });
                }
                adv_row.add(&adv_txt);
                adv_row.add(&btn_adv);
                adv_card.add(&adv_row);

                if api_open {
                    let api_card = self.add_group("第三方模型 API · 原生 HTTP 对话（可选）");
                let key_entry = Entry::new();
                key_entry.set_placeholder_text(Some("粘贴火山方舟 API Key（仅保存在本机）"));
                key_entry.set_visibility(false);
                key_entry.set_text(&settings.api_key);
                key_entry.set_width_chars(26);
                key_entry.set_visibility(true);
                let ui_k = self.clone();
                let st_k = state.clone();
                key_entry.connect_changed(move |e| {
                    st_k.borrow_mut().data.settings.api_key = e.text().to_string().trim().to_string();
                    save_state(&st_k);
                    let _ = &ui_k;
                });
                api_card.add(&set_row("钥", "tile-blue", "API Key", "火山方舟 / OpenAI 兼容服务的密钥；仅保存在本机 ~/.config/doubao-desktop/state.json", &key_entry));

                let url_entry = Entry::new();
                url_entry.set_placeholder_text(Some("https://ark.cn-beijing.volces.com/api/v3/chat/completions"));
                url_entry.set_text(&settings.api_url);
                url_entry.set_width_chars(30);
                let ui_u = self.clone();
                let st_u = state.clone();
                url_entry.connect_changed(move |e| {
                    st_u.borrow_mut().data.settings.api_url = e.text().to_string().trim().to_string();
                    save_state(&st_u);
                    let _ = &ui_u;
                });
                api_card.add(&set_row("链", "tile-teal", "API 地址", "可填写完整 chat/completions 地址，或只填到 /api/v3（会自动补全）", &url_entry));

                let bound_model = resolve_api_model(&settings);
                let model_entry = Entry::new();
                model_entry.set_placeholder_text(Some("deepseek-v4-1-flash-261214（随所选模型自动切换）"));
                model_entry.set_text(&settings.api_model);
                model_entry.set_width_chars(30);
                let ui_m = self.clone();
                let st_m = state.clone();
                model_entry.connect_changed(move |e| {
                    st_m.borrow_mut().data.settings.api_model = e.text().to_string().trim().to_string();
                    save_state(&st_m);
                    let _ = &ui_m;
                });
                api_card.add(&set_row("模", "tile-purple", "模型 Endpoint ID", "随模型选择器自动切换为火山方舟官方 Model ID；也可手动填 ep- 推理接入点或其他兼容服务模型名", &model_entry));
                let bind_lbl = label(&format!("当前界面所选「{}」→ 实际请求模型：{}", settings.model_name, if bound_model.is_empty() { "未绑定（请手动填写）" } else { bound_model.as_str() }), "set-desc");
                bind_lbl.set_line_wrap(true);
                bind_lbl.set_xalign(0.0);
                api_card.add(&bind_lbl);

                let go = hbox(8);
                go.set_margin_top(10);
                go.set_margin_bottom(4);
                let btn_test = small_button("测试连接并验证模型", false);
                {
                    let ui_t = self.clone();
                    let st_t = state.clone();
                    btn_test.connect_clicked(move |_| {
                        let (key, url, model, sel) = {
                            let s = st_t.borrow();
                            (s.data.settings.api_key.trim().to_string(), s.data.settings.api_url.clone(), resolve_api_model(&s.data.settings), s.data.settings.model_name.clone())
                        };
                        if key.is_empty() {
                            ui_t.open_simple("测试连接", "尚未填写 API Key。请先到火山方舟控制台 → API Key 管理 创建并填入上方输入框。", vec![SimpleAction { label: "知道了".into(), primary: true, action: None }]);
                            return;
                        }
                        if model.is_empty() {
                            ui_t.open_simple("测试连接", &format!("当前所选模型「{}」尚未绑定火山方舟官方 Model ID。请在「模型 Endpoint ID」中手动填写模型 ID 或 ep- 推理接入点。", sel), vec![SimpleAction { label: "知道了".into(), primary: true, action: None }]);
                            return;
                        }
                        ui_t.toast(&format!("正在测试 {}（{}）…", sel, model));
                        let (tx, rx) = std::sync::mpsc::channel::<Result<crate::app::ApiOutcome, String>>();
                        let model_req = model.clone();
                        std::thread::spawn(move || {
                            let msgs = vec![ChatMsg { role: "user".into(), content: "请只回复四个字：连接成功".into() }];
                            let _ = tx.send(crate::app::call_chat_once(&key, &url, &model_req, &msgs));
                        });
                        let ui_c = ui_t.clone();
                        let sel_show = sel.clone();
                        let model_show = model.clone();
                        gtk::glib::timeout_add_local(std::time::Duration::from_millis(80), move || match rx.try_recv() {
                            Ok(res) => {
                                let (title, body) = match res {
                                    Ok(out) => {
                                        let real = if out.model.is_empty() { "（服务端未返回 model 字段）".to_string() } else { out.model.clone() };
                                        let matched = if out.model.is_empty() { "无法确认" } else if out.model == model_show || out.model.starts_with(&model_show) || model_show.starts_with(&out.model) { "一致" } else { "不一致，请检查 Endpoint/模型 ID" };
                                        ("连接成功".to_string(), format!("请求模型：{}\n服务端实际返回模型：{}\n模型核对：{}\n耗时：{} ms\nToken 用量：{}\n\n模型回复：\n{}\n\n说明：请求由火山方舟（豆包平台）OpenAI 兼容接口返回；若返回模型为 deepseek-*，即为豆包平台托管的 DeepSeek。", model_show, real, matched, out.latency_ms, if out.usage.is_empty() { "未知" } else { out.usage.as_str() }, out.content))
                                    }
                                    Err(e) => ("连接失败".to_string(), format!("请求模型：{}\n错误：{}\n\n常见原因：API Key 无效/过期、未在方舟控制台开通该模型、账户余额不足、网络不可达。", model_show, e)),
                                };
                                ui_c.open_simple(&title, &body, vec![SimpleAction { label: "知道了".into(), primary: true, action: None }]);
                                let _ = &sel_show;
                                gtk::glib::ControlFlow::Break
                            }
                            Err(std::sync::mpsc::TryRecvError::Empty) => gtk::glib::ControlFlow::Continue,
                            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                                ui_c.toast("测试连接线程异常结束");
                                gtk::glib::ControlFlow::Break
                            }
                        });
                    });
                }
                go.add(&btn_test);
                let btn_go = small_button("前往 API 对话", true);
                let ui_g = self.clone();
                let st_g = state.clone();
                btn_go.connect_clicked(move |_| {
                    ui_g.close_modal();
                    st_g.borrow_mut().view = View::Chat;
                    ui_g.refresh_all(&st_g);
                    ui_g.focus_prompt();
                });
                let btn_how = small_button("如何获取 API Key", false);
                let ui_h = self.clone();
                let st_h = state.clone();
                let has_key_now = !settings.api_key.trim().is_empty();
                btn_how.connect_clicked(move |_| {
                    let _ = &st_h;
                    let body = if has_key_now {
                        "已配置 API Key。若对话返回“网络请求失败”或 HTTP 4xx/5xx，本客户端会把服务端错误原样显示在对话气泡中。\n\n火山方舟：登录控制台 → API Key 管理 → 创建 API Key；在模型广场开通模型或创建推理接入点，把接入点 ID 填入“模型 Endpoint ID”。\n\n其他 OpenAI 兼容服务：填写 Base URL（如 https://…/v1）与模型名即可。"
                    } else {
                        "还没有配置 API Key。\n\n火山方舟（豆包平台）：登录控制台 → API Key 管理 → 创建 API Key，复制到“API Key”；在模型广场开通所需模型。模型选择器会自动把「DeepSeek V4.1 Flash」绑定到 deepseek-v4-1-flash-261214、「DeepSeek V4 Pro」绑定到 deepseek-v4-pro-ga-260813，无需手填；也可填自己的 ep- 推理接入点。填好后点“测试连接并验证模型”。\n\n其他 OpenAI 兼容服务：填写 Base URL（如 https://…/v1）与模型名即可。\n\n本客户端只通过 ureq + rustls 原生发起 HTTPS 请求，不加载任何网页。"
                    };
                    ui_h.open_simple("模型 API 配置说明", body, vec![SimpleAction { label: "知道了".into(), primary: true, action: None }]);
                });
                go.add(&btn_go);
                go.add(&btn_how);
                self.settings_content.add(&go);
                }
            }
            "订阅" => {
                let card = self.add_group("当前版本");
                let fixed = label("本地原生客户端", "set-val");
                card.add(&set_row("免", "tile-green", "当前版本", "本地任务与官方账号登录均为本地原生实现；订阅状态、支付与礼品卡兑换未接入。", &fixed));
                let gift_fixed = label("未接入（请在官方客户端操作）", "set-val");
                card.add(&set_row("礼", "tile-orange", "礼品卡 / 订阅", "本客户端不接入支付与礼品卡接口；官方账号登录（扫码 / 短信验证码）请到「账号」页。", &gift_fixed));
                let note = self.add_group("说明");
                let l = label("原生版把重心放在本机可真实执行的能力：本地任务（Word/PPT/Excel/PDF/数据分析/可视化/开题报告/论文精读/Markdown/文件夹整理/终端命令）、官方账号登录后直接对话、项目与产物管理，以及官方账号二维码 / 手机号验证码登录。第三方 API 仅作为高级可选能力。订阅支付、云电脑、官方插件市场与语音通话不在本客户端内。", "set-about");
                l.set_line_wrap(true);
                l.set_max_width_chars(70);
                l.set_xalign(0.0);
                l.set_margin_top(8);
                l.set_margin_bottom(8);
                note.add(&l);
            }
            "通用" => {
                let card = self.add_group("偏好设置");
                let out_row = hbox(6);
                let b_change = small_button("更改", false);
                let b_open = small_button("打开", false);
                let ui = self.clone();
                let st = state.clone();
                let cur_out = default_out_base(&state.borrow().data);
                b_change.connect_clicked(move |_| {
                    if let Some(dir) = pick_folder(&ui.window, "选择默认输出目录") {
                        st.borrow_mut().data.settings.out_dir = dir.clone();
                        save_state(&st);
                        ui.refresh_all(&st);
                        ui.render_settings(&st);
                        ui.toast(&format!("默认输出目录已设为：{}", dir));
                    }
                });
                let ui_o = self.clone();
                let out_open = cur_out.clone();
                b_open.connect_clicked(move |_| {
                    let _ = std::fs::create_dir_all(&out_open);
                    open_path(&out_open);
                });
                out_row.add(&b_change);
                out_row.add(&b_open);
                card.add(&set_row("夹", "tile-blue", "默认输出目录", &cur_out, &out_row));

                let ui_sel = self.clone();
                let st_sel = state.clone();
                let mode_sel = self.select_button(&["打开新对话", "记忆上次"], &settings.default_open_mode, Rc::new(move |v| {
                    st_sel.borrow_mut().data.settings.default_open_mode = v;
                    save_state(&st_sel);
                    ui_sel.render_settings(&st_sel);
                    ui_sel.toast("已更新启动时打开方式偏好");
                }));
                card.add(&set_row("启", "tile-teal", "启动时打开", "打开新对话：每次启动显示欢迎页；记忆上次：恢复上次查看的任务。", &mode_sel));

                let sw_auto = switch_widget(settings.auto_start, {
                    let ui = self.clone();
                    let st = state.clone();
                    move |v| {
                        let ok = autostart_set(v);
                        if ok {
                            st.borrow_mut().data.settings.auto_start = v;
                            save_state(&st);
                            ui.toast(if v { "已开启开机自启（~/.config/autostart）" } else { "已关闭开机自启" });
                        } else {
                            ui.toast("写入自启配置失败，请检查 ~/.config/autostart 权限");
                        }
                    }
                });
                card.add(&set_row("⏻", "tile-gray", "开机自动启动", "在桌面登录后自动运行豆包（写入 ~/.config/autostart/doubao-desktop.desktop）", &sw_auto));

                let lang_fixed = label("中文（简体） / English / 繁體中文 · Noto CJK", "set-val");
                card.add(&set_row("文", "tile-yellow", "界面语言", "本版本界面文字为简体中文；可通过系统字体显示繁体与英文内容。", &lang_fixed));

                let qcard = self.add_group("问答");
                let ui_conf = self.clone();
                let st_conf = state.clone();
                let conf_sel = self.select_button(&["每次确认", "自动执行"], if settings.confirm_mode == "auto" { "自动执行" } else { "每次确认" }, Rc::new(move |v| {
                    st_conf.borrow_mut().data.settings.confirm_mode = if v == "自动执行" { "auto" } else { "confirm" }.into();
                    save_state(&st_conf);
                    ui_conf.render_settings(&st_conf);
                    ui_conf.refresh_all(&st_conf);
                    ui_conf.toast("已更新执行确认方式");
                }));
                qcard.add(&set_row("确", "tile-blue", "执行确认", "“每次确认”：移动文件、运行终端命令等敏感操作前先询问；“自动执行”：不再逐条询问（文件夹整理始终要求确认）。", &conf_sel));

                let ui_send = self.clone();
                let st_send = state.clone();
                let send_sel = self.select_button(&["Enter 发送", "Ctrl+Enter 发送"], &settings.send_key, Rc::new(move |v| {
                    st_send.borrow_mut().data.settings.send_key = v;
                    save_state(&st_send);
                    ui_send.render_settings(&st_send);
                    ui_send.toast("已更新发送快捷键");
                }));
                qcard.add(&set_row("键", "tile-purple", "发送方式", "Enter 发送时，Shift+Enter 换行；Ctrl+Enter 发送时，单独 Enter 换行。", &send_sel));

                let ui_fu = self.clone();
                let st_fu = state.clone();
                let fu_fixed = label("需先停止当前任务", "set-val");
                let _ = (&st_fu, &ui_fu);
                qcard.add(&set_row("聊", "tile-teal", "后续消息", "本地任务执行中请先停止当前任务再发送新内容；排队/打断模式本版未接入，已停用以免误导。", &fu_fixed));

                let sw_video = switch_widget(false, |_| {});
                sw_video.set_sensitive(false);
                qcard.add(&set_row("▷", "tile-red", "关联推荐视频", "原生版未接入在线视频推荐源，此项已停用；不会凭空展示推荐视频。", &sw_video));
            }
            "外观" => {
                let card = self.add_group("主题");
                let ui = self.clone();
                let st = state.clone();
                let theme_sel = self.select_button(&["浅色", "深色"], &settings.theme, Rc::new(move |v| {
                    st.borrow_mut().data.settings.theme = v.clone();
                    save_data(&st.borrow().data);
                    ui.apply_theme(v == "深色");
                    ui.render_settings(&st);
                    ui.toast(if v == "深色" { "已切换到深色主题" } else { "已切换到浅色主题" });
                }));
                card.add(&set_row("◐", "tile-blue", "外观主题", "浅色 / 深色即时切换，覆盖主界面、侧栏、产物面板、弹层与设置窗口。", &theme_sel));
                let fixed = label("GTK3 原生控件 + CSS", "set-val");
                card.add(&set_row("窗", "tile-teal", "界面风格", "无边框自绘标题栏（可拖拽、双击最大化、最小化/最大化/关闭），布局对照 Windows 端豆包。", &fixed));
                let f2 = label("Noto Sans CJK SC（思源黑体）", "set-val");
                card.add(&set_row("字", "tile-purple", "界面字体", "默认使用系统 Noto Sans CJK SC；缺少时回退 DejaVu Sans。", &f2));
                let f3 = label("豆包蓝 #1668FF", "set-val");
                card.add(&set_row("彩", "tile-yellow", "强调色", "发送按钮、选中态、链接与进度条统一使用豆包蓝。", &f3));
            }
            "通知" => {
                let card = self.add_group("通知");
                let sw_done = switch_widget(settings.notify_done, {
                    let ui = self.clone();
                    let st = state.clone();
                    move |v| { st.borrow_mut().data.settings.notify_done = v; save_state(&st); ui.toast(if v { "任务完成时通知：开" } else { "任务完成时通知：关" }); }
                });
                card.add(&set_row("✓", "tile-green", "任务完成时通知", "调用系统 notify-send 发送桌面通知，并在窗口底部显示提示。", &sw_done));
                let sw_err = switch_widget(settings.notify_error, {
                    let ui = self.clone();
                    let st = state.clone();
                    move |v| { st.borrow_mut().data.settings.notify_error = v; save_state(&st); ui.toast(if v { "任务失败时通知：开" } else { "任务失败时通知：关" }); }
                });
                card.add(&set_row("!", "tile-red", "任务失败时通知", "任务异常退出时发送系统桌面通知。", &sw_err));
                let sw_snd = switch_widget(settings.notify_sound, {
                    let ui = self.clone();
                    let st = state.clone();
                    move |v| { st.borrow_mut().data.settings.notify_sound = v; save_state(&st); ui.toast(if v { "提示音：开" } else { "提示音：关" }); }
                });
                card.add(&set_row("♪", "tile-blue", "提示音", "任务完成或失败时播放系统提示音（beep）。", &sw_snd));
                let note = self.add_group("说明");
                let l = label("桌面通知依赖系统安装的 notify-send（libnotify-bin）。若系统没有该命令，程序不会报错，仍会在窗口内显示 toast 提示与执行结果。", "set-about");
                l.set_line_wrap(true);
                l.set_max_width_chars(70);
                l.set_xalign(0.0);
                l.set_margin_top(8);
                l.set_margin_bottom(8);
                note.add(&l);
            }
            "插件" => {
                let card = self.add_group("内置技能（本地任务引擎）");
                let skills: [(&str, &str, &str, &str); 6] = [
                    ("W", "tile-blue", "Word 文档", "生成 .docx：项目周报、报告、方案、总结等，含标题、正文与表格排版（纯 Rust 写入 OOXML）。"),
                    ("P", "tile-orange", "PPT 演示文稿", "生成 .pptx：封面、目录、内容页、阶段计划与总结页（纯 Rust 写入 OOXML）。"),
                    ("X", "tile-green", "Excel 表格", "生成 .xlsx：数据表、筛选与表头样式（纯 Rust 写入 OOXML）。"),
                    (">_", "tile-purple", "脚本 / 终端命令", "在所选工作目录真实执行命令或编译步骤，执行前弹出确认；输出写入日志与报告。"),
                    ("M", "tile-teal", "Markdown 文档", "生成结构化的 Markdown 需求说明/方案文档。"),
                    ("▤", "tile-gray", "文件夹整理", "扫描文件夹顶层文件，按图片/文档/音频/压缩包/代码等分类，确认后移动并生成汇总表。"),
                ];
                for (ic, color, title, desc) in skills {
                    let row = hbox(10);
                    row.style_context().add_class("set-row");
                    let tile = label(ic, "set-ic");
                    tile.style_context().add_class(color);
                    tile.set_size_request(26, 26);
                    tile.set_valign(Align::Center);
                    let tb = vbox(1);
                    tb.set_hexpand(true);
                    let t = label(title, "set-title");
                    t.set_halign(Align::Start);
                    let d = label(desc, "set-desc");
                    d.set_halign(Align::Start);
                    d.set_line_wrap(true);
                    d.set_max_width_chars(58);
                    tb.add(&t);
                    tb.add(&d);
                    row.add(&tile);
                    row.add(&tb);
                    row.add(&label("内置", "set-val"));
                    card.add(&row);
                }
                let note = self.add_group("插件市场");
                let l = label("官方插件市场未在本原生版接入（本软件不内嵌官方网页；官方网页版请在系统浏览器打开，官方 Windows 客户端是另一个独立的 Wine 软件包）。上面的技能由本机 Rust 任务引擎实际执行，全部离线可用。", "set-about");
                l.set_line_wrap(true);
                l.set_max_width_chars(70);
                l.set_xalign(0.0);
                l.set_margin_top(8);
                l.set_margin_bottom(8);
                note.add(&l);
            }
            "工作模式" => {
                let card = self.add_group("工作模式");
                let dev = label("本地电脑运行（唯一实际执行方式）", "set-val");
                card.add(&set_row("▣", "tile-blue", "运行设备", "所有任务都在本机 Linux 真实执行；云端运行未接入，不会假装可用。", &dev));
                let sw_plan = switch_widget(settings.plan_mode, {
                    let ui = self.clone();
                    let st = state.clone();
                    move |v| { st.borrow_mut().data.settings.plan_mode = v; save_state(&st); ui.refresh_all(&st); }
                });
                card.add(&set_row("▤", "tile-teal", "计划模式", "开启后任务卡片记录为“计划模式”，并在「…」菜单中显示勾选。", &sw_plan));
                let sw_goal = switch_widget(settings.goal_mode, {
                    let ui = self.clone();
                    let st = state.clone();
                    move |v| { st.borrow_mut().data.settings.goal_mode = v; save_state(&st); ui.refresh_all(&st); }
                });
                card.add(&set_row("◎", "tile-purple", "目标模式", "开启后任务卡片记录为“目标模式”，用于长任务标记。", &sw_goal));

                let mcard = self.add_group("默认模型偏好");
                let names: Vec<&str> = MODELS.iter().map(|m| m.name).collect();
                let ui_m = self.clone();
                let st_m = state.clone();
                let msel = self.select_button(&names, &settings.model_name, Rc::new(move |v| {
                    {
                        let mut s = st_m.borrow_mut();
                        s.data.settings.model_name = v.clone();
                        s.data.settings.model_quick = String::new();
                    }
                    save_state(&st_m);
                    ui_m.rebuild_model_popup(&st_m);
                    ui_m.refresh_all(&st_m);
                    ui_m.render_settings(&st_m);
                    ui_m.toast(&format!("默认模型已设为：{}", v));
                }));
                mcard.add(&set_row("模", "tile-blue", "默认模型", "与输入框下方模型选择器联动；官方账号对话自动匹配官方工作模型，仅第三方 API 使用 Endpoint ID。", &msel));
                let ui_r = self.clone();
                let st_r = state.clone();
                let rsel = self.select_button(REASON_LEVELS, &settings.model_reasoning, Rc::new(move |v| {
                    st_r.borrow_mut().data.settings.model_reasoning = v;
                    save_state(&st_r);
                    ui_r.refresh_all(&st_r);
                    ui_r.render_settings(&st_r);
                }));
                mcard.add(&set_row("思", "tile-purple", "推理强度", "模型面板中的“推理强度”偏好（低 / 中 / 高 / 极高 / 最高）。", &rsel));
                let ui_c = self.clone();
                let st_c = state.clone();
                let csel = self.select_button(CONTEXT_SIZES, &settings.model_context, Rc::new(move |v| {
                    st_c.borrow_mut().data.settings.model_context = v;
                    save_state(&st_c);
                    ui_c.render_settings(&st_c);
                }));
                mcard.add(&set_row("窗", "tile-teal", "上下文窗口", "模型面板中的“上下文窗口”偏好（256K / 300K / 1M）。", &csel));
            }
            "快捷键" => {
                let card = self.add_group("快捷键");
                let rows: [(&str, &str, &str); 6] = [
                    ("Enter", "发送消息", "当发送方式为 Enter 发送时；Shift+Enter 换行"),
                    ("Ctrl+Enter", "发送消息", "当发送方式为 Ctrl+Enter 发送时；Enter 换行"),
                    ("Ctrl+V", "粘贴文本或截图", "在输入框中粘贴剪贴板内容"),
                    ("Ctrl+N", "新建任务", "清空当前对话并回到欢迎页"),
                    ("Ctrl+B", "收起 / 展开侧边栏", "切换左侧豆包工作栏显示"),
                    ("Ctrl+,", "打开设置", "打开设置弹窗"),
                ];
                for (k, title, desc) in rows {
                    let kl = label(k, "set-val");
                    card.add(&set_row("⌨", "tile-gray", title, desc, &kl));
                }
            }
            "记忆" => {
                let memories = state.borrow().data.memories.clone();
                let mem_enabled = state.borrow().data.settings.memory_enabled;
                let active_n = memories.iter().filter(|m| m.enabled && !m.content.trim().is_empty()).count();
                let card = self.add_group("长期记忆设置");
                let ui_sw = self.clone();
                let st_sw = state.clone();
                let sw = switch_widget(mem_enabled, move |v| {
                    st_sw.borrow_mut().data.settings.memory_enabled = v;
                    save_state(&st_sw);
                    if v { ui_sw.toast("已在对话中启用长期记忆"); } else { ui_sw.toast("已暂停注入长期记忆；已保存的记忆不会丢失"); }
                });
                card.add(&set_row("◎", "tile-purple", "启用长期记忆", &format!("已保存 {} 条，启用 {} 条。本软件不再受官方客户端 10 条上限限制，可保存任意多条；官方账号对话与 API 对话都会自动参考启用的记忆。", memories.len(), active_n), &sw));

                let add_card = self.add_group("添加记忆");
                let add_row = hbox(6);
                let e_add = Entry::new();
                e_add.set_placeholder_text(Some("输入需要长期记住的信息，例如：我的常用输出目录是 D:\\Work\\交付"));
                e_add.set_hexpand(true);
                e_add.set_width_chars(46);
                let b_add = small_button("添加记忆", true);
                add_row.add(&e_add);
                add_row.add(&b_add);
                add_card.add(&add_row);
                let add_hint = label("记忆仅保存在本机 ~/.config/doubao-desktop/state.json；可无限添加、单独停用或删除，不会因为超过 10 条要求先删除旧记忆。", "set-desc");
                add_hint.set_halign(Align::Start);
                add_hint.set_line_wrap(true);
                add_hint.set_max_width_chars(62);
                add_card.add(&add_hint);
                {
                    let ui_a = self.clone();
                    let st_a = state.clone();
                    let entry = e_add.clone();
                    b_add.connect_clicked(move |_| {
                        let t = entry.text().to_string().trim().to_string();
                        if t.is_empty() { ui_a.toast("请输入要记住的内容"); return; }
                        let now = now_ms();
                        {
                            let mut s = st_a.borrow_mut();
                            s.data.memories.push(MemoryItem { id: format!("m{}", now), content: t, created_at: now, updated_at: now, enabled: true });
                        }
                        save_state(&st_a);
                        ui_a.open_settings(&st_a, "记忆");
                        ui_a.toast("已添加长期记忆，不限条数");
                    });
                }
                let list_card = self.add_group(&format!("我的记忆（{} 条，不限数量）", memories.len()));
                if memories.is_empty() {
                    let empty = label("还没有长期记忆。在上方输入一条信息并点击「添加记忆」，之后对话会自动参考。", "set-desc");
                    empty.set_halign(Align::Start);
                    empty.set_line_wrap(true);
                    empty.set_max_width_chars(62);
                    list_card.add(&empty);
                } else {
                    for m in memories.iter().rev() {
                        let row = vbox(5);
                        row.style_context().add_class("set-row");
                        let top = hbox(6);
                        let entry = Entry::new();
                        entry.set_text(&m.content);
                        entry.set_hexpand(true);
                        entry.set_width_chars(36);
                        let ui_t = self.clone();
                        let st_t = state.clone();
                        let id_t = m.id.clone();
                        let sw_t = switch_widget(m.enabled, move |v| {
                            {
                                let mut s = st_t.borrow_mut();
                                if let Some(x) = s.data.memories.iter_mut().find(|x| x.id == id_t) { x.enabled = v; x.updated_at = now_ms(); }
                            }
                            save_state(&st_t);
                            ui_t.toast(if v { "已启用该条记忆" } else { "已停用该条记忆（仍保留，不会删除）" });
                        });
                        let b_save = small_button("保存", false);
                        let ui_s = self.clone();
                        let st_s = state.clone();
                        let id_s = m.id.clone();
                        let entry_s = entry.clone();
                        b_save.connect_clicked(move |_| {
                            let t = entry_s.text().to_string().trim().to_string();
                            if t.is_empty() { ui_s.toast("记忆内容不能为空；如需移除请点「删除」"); return; }
                            {
                                let mut s = st_s.borrow_mut();
                                if let Some(x) = s.data.memories.iter_mut().find(|x| x.id == id_s) { x.content = t; x.updated_at = now_ms(); }
                            }
                            save_state(&st_s);
                            ui_s.toast("已保存记忆修改");
                        });
                        let b_del = small_button("删除", false);
                        let ui_d = self.clone();
                        let st_d = state.clone();
                        let id_d = m.id.clone();
                        b_del.connect_clicked(move |_| {
                            st_d.borrow_mut().data.memories.retain(|x| x.id != id_d);
                            save_state(&st_d);
                            ui_d.open_settings(&st_d, "记忆");
                            ui_d.toast("已删除该条长期记忆");
                        });
                        top.add(&entry);
                        top.add(&sw_t);
                        top.add(&b_save);
                        top.add(&b_del);
                        row.add(&top);
                        let state_txt = if m.enabled { "启用中" } else { "已停用" };
                        let meta = label(&format!("{} · 更新于 {}", state_txt, rel_time(m.updated_at)), "set-desc");
                        meta.set_halign(Align::Start);
                        row.add(&meta);
                        list_card.add(&row);
                        list_card.add(&sep_h());
                    }
                }

                let manage_card = self.add_group("管理");
                let clear_btn = small_button("清空全部记忆", false);
                let ui_c = self.clone();
                let st_c = state.clone();
                clear_btn.connect_clicked(move |_| {
                    let n = st_c.borrow().data.memories.len();
                    if n == 0 { ui_c.toast("没有记忆可清空"); return; }
                    let ui_ok = ui_c.clone();
                    let st_ok = st_c.clone();
                    ui_c.open_simple("清空全部长期记忆", &format!("将删除本机保存的 {} 条长期记忆，删除后无法恢复。是否继续？", n), vec![
                        SimpleAction { label: "取消".into(), primary: false, action: Some(Rc::new({ let u = ui_c.clone(); let s = st_c.clone(); move || u.open_settings(&s, "记忆") })) },
                        SimpleAction { label: "清空".into(), primary: true, action: Some(Rc::new(move || {
                            st_ok.borrow_mut().data.memories.clear();
                            save_state(&st_ok);
                            ui_ok.open_settings(&st_ok, "记忆");
                            ui_ok.toast("已清空全部长期记忆");
                        })) },
                    ]);
                });
                manage_card.add(&set_row("清", "tile-red", "清空全部记忆", "只清空长期记忆，不影响登录会话、历史记录和本地产物。", &clear_btn));
            }
            "数据" => {
                let card = self.add_group("数据与目录");
                let row_btns = hbox(6);
                let b_hist_open = small_button("查看历史目录", false);
                let b_clear = small_button("清空历史", false);
                let ui = self.clone();
                let st = state.clone();
                b_hist_open.connect_clicked(move |_| {
                    let d = config_dir();
                    let _ = std::fs::create_dir_all(&d);
                    open_path(&d.to_string_lossy());
                });
                let ui_cl = self.clone();
                let st_cl = state.clone();
                b_clear.connect_clicked(move |_| {
                    let n = st_cl.borrow().data.history.len();
                    if n == 0 { ui_cl.toast("没有历史记录可清空"); return; }
                    let ui_ok = ui_cl.clone();
                    let st_ok = st_cl.clone();
                    ui_cl.open_simple("清空历史记录", &format!("将删除本机保存的 {} 条任务历史（不会删除已经生成的产物文件与输出目录）。是否继续？", n), vec![
                        SimpleAction { label: "取消".into(), primary: false, action: Some(Rc::new({ let u = ui_cl.clone(); let s = st_cl.clone(); move || u.open_settings(&s, "数据") })) },
                        SimpleAction { label: "清空".into(), primary: true, action: Some(Rc::new(move || {
                            st_ok.borrow_mut().data.history.clear();
                            save_state(&st_ok);
                            ui_ok.refresh_all(&st_ok);
                            ui_ok.open_settings(&st_ok, "数据");
                            ui_ok.toast("已清空历史记录");
                        })) },
                    ]);
                });
                row_btns.add(&b_hist_open);
                row_btns.add(&b_clear);
                card.add(&set_row("史", "tile-blue", "任务历史", &format!("当前保存 {} 条任务记录 · 项目 {} 个 · 配置目录 {}", rec_count, projects_count, config_dir().to_string_lossy()), &row_btns));

                let out_btns = hbox(6);
                let b_change = small_button("更改", false);
                let b_open = small_button("打开", false);
                let ui_ch = self.clone();
                let st_ch = state.clone();
                b_change.connect_clicked(move |_| {
                    if let Some(dir) = pick_folder(&ui_ch.window, "选择默认输出目录") {
                        st_ch.borrow_mut().data.settings.out_dir = dir.clone();
                        save_state(&st_ch);
                        ui_ch.refresh_all(&st_ch);
                        ui_ch.render_settings(&st_ch);
                        ui_ch.toast(&format!("默认输出目录已设为：{}", dir));
                    }
                });
                let ui_op = self.clone();
                let out_dir_now = default_out_base(&state.borrow().data);
                let od2 = out_dir_now.clone();
                b_open.connect_clicked(move |_| {
                    let _ = std::fs::create_dir_all(&od2);
                    open_path(&od2);
                });
                out_btns.add(&b_change);
                out_btns.add(&b_open);
                card.add(&set_row("夹", "tile-teal", "默认输出目录", &out_dir_now, &out_btns));

                let cfg_row = hbox(6);
                let b_cfg = small_button("打开所在目录", false);
                let ui_cf = self.clone();
                b_cfg.connect_clicked(move |_| {
                    let d = config_dir();
                    let _ = std::fs::create_dir_all(&d);
                    open_path(&d.to_string_lossy());
                });
                cfg_row.add(&b_cfg);
                card.add(&set_row("⚙", "tile-gray", "配置文件", &format!("{}（保存设置、历史记录、项目与对话）", state_file().to_string_lossy()), &cfg_row));

                let rcard = self.add_group("重置");
                let b_reset = small_button("重置设置", false);
                let ui_r = self.clone();
                let st_r = state.clone();
                b_reset.connect_clicked(move |_| {
                    let ui_ok = ui_r.clone();
                    let st_ok = st_r.clone();
                    ui_r.open_simple("重置设置", "将把偏好设置恢复为默认值（保留官方登录状态、API 配置、项目、历史记录与对话内容）。是否继续？", vec![
                        SimpleAction { label: "取消".into(), primary: false, action: Some(Rc::new({ let u = ui_r.clone(); let s = st_r.clone(); move || u.open_settings(&s, "数据") })) },
                        SimpleAction { label: "重置".into(), primary: true, action: Some(Rc::new(move || {
                            {
                                let mut s = st_ok.borrow_mut();
                                let old = s.data.settings.clone();
                                let mut def = Settings::default();
                                // 保留已登录的官方账号会话与 API 配置；不再保留历史遗留的示例昵称。
                                def.official_cookie = old.official_cookie;
                                def.official_user_id = old.official_user_id;
                                def.official_nickname = old.official_nickname;
                                def.official_device_id = old.official_device_id;
                                def.official_web_id = old.official_web_id;
                                def.official_logged_at = old.official_logged_at;
                                if !def.official_cookie.trim().is_empty() && !def.official_user_id.trim().is_empty() {
                                    def.account_name = old.account_name;
                                    def.account_id = old.account_id;
                                }
                                def.api_key = old.api_key;
                                def.api_url = old.api_url;
                                def.api_model = old.api_model;
                                s.data.settings = def;
                            }
                            save_state(&st_ok);
                            ui_ok.refresh_all(&st_ok);
                            ui_ok.open_settings(&st_ok, "数据");
                            ui_ok.toast("已重置偏好设置");
                        })) },
                    ]);
                });
                rcard.add(&set_row("↺", "tile-red", "重置所有设置", "恢复默认主题、确认方式、通知、模型偏好等，不会删除历史产物、官方登录与 API Key。", &b_reset));
            }
            "关于" => {
                let card = self.add_group("豆包 Linux 原生桌面客户端");
                let v = label("3.11.0", "set-val");
                card.add(&set_row("豆", "tile-blue", "版本", "Rust + GTK3 原生实现（非 Electron、非 WebView、不加载网页）", &v));
                let a = label("x86_64 · Ubuntu 22.04+", "set-val");
                card.add(&set_row("芯", "tile-teal", "架构 / 平台", "纯 Rust + 系统 GTK3（libgtk-3-0）与 Noto CJK 字体，无 WebView / Electron", &a));
                let lx = label("GPL-3.0（程序代码）", "set-val");
                card.add(&set_row("©", "tile-gray", "许可", "第三方库：gtk-rs(MIT)、ureq(MIT/Apache-2.0)、rustls、serde(MIT/Apache-2.0)、chrono(MIT)、zip(MIT)、tungstenite(MIT)", &lx));
                let l1 = label("界面：使用 GTK3 原生控件与 CSS 还原 Windows 端豆包布局，包括侧栏、底部输入框、模型面板、产物面板与设置弹窗。\n\n本地任务：由随包安装的 Rust 本地任务引擎 doubao-worker 在后台真实执行（Word / PPT / Excel / PDF / 数据分析 / 可视化图表 / 开题报告 / 论文精读 / Markdown、文件夹整理、终端命令），纯 Rust 写入 OOXML，不依赖 Python，也不加载网页。\n\n账号对话：登录官方账号（二维码扫码 / 手机号短信验证码）后，使用官方账号会话原生直连豆包对话，无需填写 API Key；也保留可选的第三方 API Key 供高级用户使用，仅保存在本机。\n\n账号与网页：本软件不内嵌网页、不混合账号模式；豆包网页版用系统浏览器打开，官方 Windows 客户端（Wine）是独立软件。画布助手可单独使用（需本机 Chromium 调试端口）；云电脑、插件市场、语音/视频通话未接入。", "set-about");
                l1.set_line_wrap(true);
                l1.set_max_width_chars(72);
                l1.set_xalign(0.0);
                l1.set_margin_top(8);
                l1.set_margin_bottom(8);
                card.add(&l1);

                let brow = hbox(8);
                let b_update = small_button("检查更新", false);
                let ui_u = self.clone();
                b_update.connect_clicked(move |_| ui_u.toast("当前为本地安装包版本，未接入更新服务器"));
                let b_lic = small_button("开源许可说明", false);
                let ui_l = self.clone();
                b_lic.connect_clicked(move |_| {
                    ui_l.open_simple("开源许可", "本程序使用以下开源组件：\n\n• GTK 3 / gtk-rs（MIT）——原生界面控件\n• glib / gdk / pango / cairo（MIT）——窗口、事件、字体与绘图\n• ureq 3（MIT / Apache-2.0）与 rustls（Apache-2.0 / ISC / MIT）——原生 HTTPS 请求\n• serde / serde_json（MIT / Apache-2.0）——设置与历史持久化\n• chrono（MIT / Apache-2.0）——时间格式化\n• libc（MIT / Apache-2.0）——向子进程发送 SIGTERM\n• zip / gdk-pixbuf / image / gif / sha2 / tungstenite / base64（MIT/Apache-2.0）——压缩、图像处理、哈希、WebSocket 与编码\n• OOXML 文档生成由本项目用 Rust 直接写入，不依赖 Python 库\n\n详细许可文本请参见各项目官方仓库。", vec![SimpleAction { label: "关闭".into(), primary: true, action: None }]);
                });
                brow.add(&b_update);
                brow.add(&b_lic);
                brow.set_margin_top(10);
                self.settings_content.add(&brow);
            }
            _ => {}
        }
        self.filter_settings_nav();
        self.settings_content.show_all();
        let adj = self.settings_scroll.vadjustment();
        adj.set_value(0.0);
    }
}

fn popup_menu(
    ui: &Rc<Ui>,
    anchor: &impl IsA<gtk::Widget>,
    pos: PositionType,
    items: Vec<(&str, &str, &str, Rc<dyn Fn()>)>,
) -> Popover {
    let p = make_popover(anchor);
    p.set_position(pos);
    if ui.window.style_context().has_class("dark") { p.style_context().add_class("dark"); }
    let card = vbox(2);
    card.style_context().add_class("pop-card");
    card.set_size_request(228, -1);
    for (icon, title, desc, action) in items {
        let b = Button::new();
        b.set_relief(ReliefStyle::None);
        b.set_focus_on_click(false);
        b.style_context().add_class("pop-item");
        let row = hbox(8);
        row.set_hexpand(true);
        let ic = label(icon, "pop-ic");
        ic.set_size_request(20, -1);
        let tb = vbox(0);
        tb.set_hexpand(true);
        let t = label(title, "");
        t.set_halign(Align::Start);
        tb.add(&t);
        if !desc.is_empty() {
            let d = label(desc, "pop-desc");
            d.set_halign(Align::Start);
            d.set_line_wrap(true);
            d.set_max_width_chars(28);
            tb.add(&d);
        }
        row.add(&ic);
        row.add(&tb);
        b.add(&row);
        let p2 = p.clone();
        b.connect_clicked(move |_| {
            p2.popdown();
            action();
        });
        card.add(&b);
    }
    p.add(&card);
    p.show_all();
    ui.popovers.borrow_mut().push(p.clone());
    p.popup();
    p
}

fn new_project_flow(ui: &Rc<Ui>, state: &SharedState) {
    let ui2 = ui.clone();
    let st2 = state.clone();
    ui.open_input_modal(
        "创建新项目",
        "输入项目名称。项目文件夹将创建在 ~/Projects/<项目名> 下，可在项目列表随时切换；也可以点项目面板里的“通过本地文件夹创建项目”使用已有目录。",
        "",
        "创建",
        Rc::new(move |name| {
            let name = name.trim().to_string();
            if name.is_empty() {
                ui2.toast("项目名称不能为空");
                return;
            }
            let path = format!("{}/Projects/{}", home_dir(), name);
            let _ = std::fs::create_dir_all(&path);
            let id = format!("p{}", now_ms());
            {
                let mut s = st2.borrow_mut();
                s.data.projects.push(Project { id: id.clone(), name: name.clone(), path: path.clone(), ts: now_ms() });
                s.data.active_project = Some(id);
            }
            save_state(&st2);
            ui2.refresh_all(&st2);
            ui2.toast(&format!("已创建并切换到项目：{}（{}）", name, path));
        }),
        None,
    );
}

pub fn handle_send(ui: &Rc<Ui>, state: &SharedState, from_button: bool) {
    if state.borrow().running.is_some() {
        if from_button {
            stop_worker(ui, state);
        } else {
            // 弹确认：允许通过发送键停止，避免误触只提示
            let ui2 = ui.clone();
            let st2 = state.clone();
            ui.open_simple("停止当前任务？", "当前有本地任务正在执行，是否立即停止并终止子进程？", vec![
                SimpleAction { label: "继续运行".into(), primary: false, action: None },
                SimpleAction { label: "停止任务".into(), primary: true, action: Some(Rc::new(move || stop_worker(&ui2, &st2))) },
            ]);
        }
        return;
    }
    let prompt = ui.get_prompt();
    if prompt.is_empty() {
        ui.toast("请输入任务内容");
        ui.focus_prompt();
        return;
    }
    let view = state.borrow().view.clone();
    match view {
        View::Chat => send_chat(ui, state, prompt),
        View::Cloud => ui.toast("云端工作台未接入，请切换到「工作」或「账号对话」"),
        _ => start_worker(ui, state, prompt),
    }
}

fn build_welcome(ui: &Rc<Ui>, state: &SharedState) {
    for c in ui.welcome_cards_box.children() {
        ui.welcome_cards_box.remove(&c);
    }
    // 分类胶囊（参考官方豆包工作首页）
    let chips = hbox(8);
    chips.set_halign(Align::Center);
    chips.set_margin_bottom(10);
    let items: [(&str, &str, &str); 7] = [
        ("▭", "做 PPT", "做一份公司季度总结 PPT 演示文稿"),
        ("✎", "写文档", "写一份项目周报"),
        ("▥", "分析数据", "做一份销售数据统计表，包含区域、销售额、同比增长，并做汇总分析"),
        ("✦", "视觉创作", "帮我写一份视觉创作方案："),
        ("⌁", "金融服务", "帮我写一份金融服务方案："),
        ("◈", "营销推广", "帮我写一份营销推广方案："),
        ("⋯", "更多", ""),
    ];
    for (ic, name, prompt) in items {
        let b = Button::new();
        b.set_relief(ReliefStyle::None);
        b.set_focus_on_click(false);
        b.style_context().add_class("cat-chip");
        let row = hbox(5);
        row.add(&label(ic, "cat-ic"));
        row.add(&label(name, "cat-name"));
        b.add(&row);
        if prompt.is_empty() {
            let u = ui.clone();
            b.connect_clicked(move |_| u.open_simple("更多能力", "本地任务引擎（纯 Rust）实际支持：Word / PPT / Excel / PDF / 数据分析 / 可视化图表 / 开题报告 / 论文精读 / Markdown / 文件夹整理 / 终端命令。\n官方插件市场与云端技能需要官方账号环境；豆包网页版请用系统浏览器打开，官方 Windows 客户端是独立的 Wine 软件包，本软件不内嵌网页。", vec![SimpleAction { label: "知道了".into(), primary: true, action: None }]));
        } else {
            let ui2 = ui.clone();
            let st2 = state.clone();
            let p = prompt.to_string();
            b.connect_clicked(move |_| {
                st2.borrow_mut().view = View::Welcome;
                ui2.set_prompt(&p);
                ui2.refresh_view(&st2);
                ui2.focus_prompt();
                ui2.toast("已填入示例任务，可直接修改后发送");
            });
        }
        chips.add(&b);
    }
    chips.show_all();
    ui.welcome_cards_box.attach(&chips, 0, 0, 2, 1);

    // 参考官方首页的三条建议任务
    let cards: [(&str, &str, &str); 3] = [
        ("▤", "帮我起草一份需求文档 PRD", "帮我起草一份需求文档 PRD"),
        ("▣", "做一份新人入职培训 PPT", "做一份新人入职培训 PPT 演示文稿"),
        ("✎", "帮我写一篇 5 分钟发言稿，上台照着讲就行", "帮我写一篇 5 分钟发言稿，上台照着讲就行"),
    ];
    for (i, (ic, title, prompt)) in cards.iter().enumerate() {
        let b = Button::new();
        b.set_relief(ReliefStyle::None);
        b.set_focus_on_click(false);
        b.style_context().add_class("sug-row");
        let row = hbox(12);
        row.set_halign(Align::Start);
        let tile = label(ic, "sug-row-ic");
        tile.set_size_request(24, 24);
        tile.set_valign(Align::Center);
        let t = label(title, "sug-row-title");
        t.set_halign(Align::Start);
        row.add(&tile);
        row.add(&t);
        b.add(&row);
        b.set_size_request(720, 44);
        b.set_halign(Align::Start);
        let ui2 = ui.clone();
        let st2 = state.clone();
        let p = prompt.to_string();
        b.connect_clicked(move |_| {
            st2.borrow_mut().view = View::Welcome;
            ui2.set_prompt(&p);
            ui2.refresh_view(&st2);
            ui2.focus_prompt();
            ui2.toast("已填入任务描述，按 Enter 或点 ↑ 发送");
        });
        b.show_all();
        ui.welcome_cards_box.attach(&b, 0, (i + 1) as i32, 2, 1);
    }
    show_dynamic(&ui.welcome_cards_box);
}

fn open_official_login(ui: &Rc<Ui>, state: &SharedState) {
    let ui2 = ui.clone();
    let st2 = state.clone();
    crate::official_login::open_dialog(&ui.window, move |res| {
        let sync = crate::official_login::sync_to_dock(&res);
        {
            let mut stb = st2.borrow_mut();
            let s = &mut stb.data.settings;
            s.official_cookie = res.cookie.clone();
            s.official_user_id = res.user_id.clone();
            s.official_nickname = res.nickname.clone();
            s.official_device_id = res.device_id.clone();
            s.official_web_id = res.web_id.clone();
            s.official_logged_at = chrono::Utc::now().timestamp();
            if !res.nickname.trim().is_empty() { s.account_name = res.nickname.clone(); }
            s.account_id = res.user_id.clone();
        }
        save_state(&st2);
        ui2.refresh_all(&st2);
        let msg = match sync {
            Ok(name) => format!("官方账号登录成功：{}（userId {}），已可直接对话", name, res.user_id),
            Err(e) => format!("官方账号登录成功（userId {}），初始化官方会话失败：{}", res.user_id, e),
        };
        ui2.toast(&msg);
    });
}
pub fn bind_events(ui: &Rc<Ui>, state: &SharedState) {
    // window close
    {
        let w = ui.window.clone();
        ui.window.connect_destroy(move |_| { let _ = &w; gtk::main_quit(); });
    }
    // title bar drag + double click
    {
        let win = ui.window.clone();
        ui.titlebar.connect_button_press_event(move |_, ev| {
            if let Some(eb) = ev.downcast_ref::<gdk::EventButton>() {
                if eb.button() == 1 {
                    if ev.event_type() == gdk::EventType::DoubleButtonPress {
                        if win.is_maximized() { win.unmaximize(); } else { win.maximize(); }
                    } else if ev.event_type() == gdk::EventType::ButtonPress {
                        let (rx, ry) = eb.root();
                        win.begin_move_drag(1, rx as i32, ry as i32, eb.time());
                    }
                    return glib::Propagation::Stop;
                }
            }
            glib::Propagation::Proceed
        });
    }
    {
        let w = ui.window.clone();
        ui.btn_tb_min.connect_clicked(move |_| w.iconify());
    }
    {
        let w = ui.window.clone();
        ui.btn_tb_max.connect_clicked(move |_| {
            if w.is_maximized() { w.unmaximize(); } else { w.maximize(); }
        });
    }
    {
        let w = ui.window.clone();
        ui.btn_tb_close.connect_clicked(move |_| w.close());
    }

    // sidebar search
    {
        let ui2 = ui.clone();
        let st2 = state.clone();
        ui.sb_head_btn.connect_clicked(move |_| {
            let vis = ui2.sb_search_box.get_visible();
            if vis {
                ui2.sb_search_entry.set_text("");
                ui2.sb_search_box.set_visible(false);
            } else {
                ui2.sb_search_box.set_visible(true);
                ui2.sb_search_entry.grab_focus();
            }
            ui2.refresh_sidebar(&st2);
        });
        let ui3 = ui.clone();
        let st3 = state.clone();
        ui.sb_search_entry.connect_changed(move |_| { ui3.refresh_sidebar(&st3); });
    }
    {
        let sb = ui.sidebar.clone();
        let sw = ui.sb_scroll.clone();
        ui.btn_toggle_sidebar.connect_clicked(move |_| {
            if sb.get_visible() { sb.hide(); } else { sb.show(); let _ = &sw; }
        });
    }
    {
        let ui2 = ui.clone();
        ui.btn_nav_back.connect_clicked(move |_| ui2.toast("使用左侧「最近」列表切换历史任务"));
    }
    {
        let ui2 = ui.clone();
        ui.btn_nav_fwd.connect_clicked(move |_| ui2.toast("使用左侧「最近」列表切换历史任务"));
    }

    // nav buttons
    for (b, key) in ui.nav_buttons.iter() {
        let ui2 = ui.clone();
        let st2 = state.clone();
        let k = key.clone();
        let sk = ui.btn_skill_pill.clone();
        let _ = sk;
        b.connect_clicked(move |_| match k.as_str() {
            "task" | "main" => {
                st2.borrow_mut().view = View::Welcome;
                ui2.refresh_all(&st2);
                ui2.focus_prompt();
            }
            "chat" => {
                st2.borrow_mut().view = View::Chat;
                ui2.refresh_all(&st2);
                ui2.focus_prompt();
            }
            "bench" => {
                st2.borrow_mut().view = View::Cloud;
                ui2.refresh_all(&st2);
            }
            "create" => {
                st2.borrow_mut().view = View::Welcome;
                ui2.set_prompt("帮我创作一段产品宣传文案：");
                ui2.refresh_view(&st2);
                ui2.focus_prompt();
                ui2.toast("已填入 AI 创作示例，修改后按 Enter 发送");
            }
            "cron" => {
                let ui3 = ui2.clone();
                let st3 = st2.clone();
                crate::cron::open_window(&ui2.window, &st3, &ui3);
            }
            "canvas" => {
                let _ = crate::canvas::ui::open_window(Some(&ui2.window), crate::canvas::global());
            }
            "dock" => {
                let _ = crate::dock::ui::open_window(Some(&ui2.window), crate::dock::global());
            }
            "connect" => {
                crate::connect::ui::open_window(Some(&ui2.window));
            }
            "checkin" => {
                crate::checkin::ui::open_window(Some(&ui2.window));
            }
            "invite" => {
                crate::invite::ui::open_window(Some(&ui2.window));
            }
            "scanlogin" => {
                open_official_login(&ui2, &st2);
            }
            "plugins" => {
                let body = "本原生版内置 11 类本地任务技能，由纯 Rust 本地任务引擎真实执行：\n\nW  Word 文档 — 项目周报、报告、方案、总结（.docx）\nP  PPT 演示文稿 — 封面、目录、内容页（.pptx）\nX  Excel 表格 — 数据表、汇总表（.xlsx）\nPDF  PDF 文档 — Word 排版后由 LibreOffice 导出真实 PDF（缺少 LibreOffice 时明确报错并提示安装，不生成丢失中文的残次文件）\n▥  数据分析 — 读取附件 CSV/TSV，计算均值/中位数/极值/合计并生成报告与 SVG 图表\n◔  可视化图表 — 原生绘制 SVG 图表与说明\nR  开题报告 — 摘要/背景/研究问题/文献/方法/进度/预期成果/参考文献\n📖  论文精读 — 附件 PDF/TXT 抽取原文 + 结构化精读笔记与可复现清单\n>_ 脚本 / 终端 — 在所选目录执行命令，执行前需确认\nM  Markdown — 结构化需求说明 / 方案文档\n▤  文件夹整理 — 分类、确认后移动、生成汇总表\n\n使用方式：直接在输入框描述任务（如“写一份项目周报”），本地引擎会自动识别类型；也可以点输入框下方「技能·插件」快速填入。\n\n官方插件市场需要登录官方账号并加载网页，本原生版未接入；豆包网页版请在系统浏览器打开，官方 Windows 客户端是独立的 Wine 软件包。";
                ui2.open_simple("技能·插件", body, vec![SimpleAction { label: "知道了".into(), primary: true, action: None }]);
            }
            "library" => {
                let s = st2.borrow();
                let out_dir = default_out_base(&s.data);
                let body = format!("资料库由三部分组成（全部保存在本机）：\n\n• 项目：{} 个，项目文件夹随项目切换\n• 任务历史：{} 条，记录任务步骤、日志、确认与产物\n• 产物文件：输出到 {}\n• 配置文件：{}\n\n点击下方“打开输出目录”可在文件管理器中查看生成的文件。", s.data.projects.len(), s.data.history.len(), out_dir, state_file().to_string_lossy());
                drop(s);
                let od = default_out_base(&st2.borrow().data);
                ui2.open_simple("资料库", &body, vec![
                    SimpleAction { label: "打开输出目录".into(), primary: false, action: Some(Rc::new(move || { let _ = std::fs::create_dir_all(&od); open_path(&od); })) },
                    SimpleAction { label: "关闭".into(), primary: true, action: None },
                ]);
            }
            "memory" => {
                ui2.open_settings(&st2, "记忆");
            }
            "more" => {
                let anchor = ui2.nav_buttons.iter().find(|(_, kk)| kk == "more").map(|(bb, _)| bb.clone());
                if let Some(anchor) = anchor {
                    let a1 = ui2.clone();
                    let a2 = ui2.clone();
                    let a3 = ui2.clone();
                    let a4 = ui2.clone();
                    let a5 = ui2.clone();
                    popup_menu(&ui2, &anchor, PositionType::Right, vec![
                        ("▯", "手机版", "需要官方手机客户端", Rc::new(move || a1.toast("手机版请使用官方手机客户端；本机运行的是 Linux 原生桌面版"))),
                        ("◎", "网页版", "独立网页：用系统浏览器打开", Rc::new(move || { open_web_version(); a2.toast("已在系统浏览器打开豆包网页版（独立网页，不在本软件内嵌）"); })),
                        ("▣", "电脑版", "当前：Linux 原生版 3.11.0", Rc::new(move || a3.toast("当前运行豆包电脑版 Linux 原生版 3.11.0（纯 Rust + GTK3）"))),
                        ("⚙", "开发者", "纯 Rust + GTK3（本地引擎也为 Rust）", Rc::new(move || a4.toast("技术栈：Rust + GTK3 原生界面；Rust 本地任务引擎 doubao-worker；ureq + rustls 原生 HTTPS；无 WebView / Electron / Python"))),
                        ("?", "帮助与反馈", "查看随包使用说明", Rc::new(move || a5.toast("使用说明见安装目录 /usr/share/doc/doubao-desktop/README.md 或交付包内文档"))),
                    ]);
                }
            }
            _ => {}
        });
    }
    // header new task
    {
        let ui2 = ui.clone();
        let st2 = state.clone();
        ui.btn_head_new.connect_clicked(move |_| {
            st2.borrow_mut().view = View::Welcome;
            ui2.set_prompt("");
            ui2.refresh_all(&st2);
            ui2.focus_prompt();
        });
    }
    // project creation
    {
        let ui2 = ui.clone();
        let st2 = state.clone();
        ui.btn_create_project.connect_clicked(move |_| new_project_flow(&ui2, &st2));
    }
    {
        let ui2 = ui.clone();
        let st2 = state.clone();
        ui.btn_proj_chev.connect_clicked(move |_| {
            ui2.refresh_proj_popup(&st2);
            ui2.pop_proj.set_relative_to(Some(&ui2.btn_proj_chev));
            ui2.pop_proj.show_all();
            ui2.pop_proj.popup();
        });
    }
    {
        let ui2 = ui.clone();
        let st2 = state.clone();
        ui.pop_proj_new.connect_clicked(move |_| {
            ui2.pop_proj.popdown();
            new_project_flow(&ui2, &st2);
        });
    }
    {
        let ui2 = ui.clone();
        let st2 = state.clone();
        ui.pop_proj_folder.connect_clicked(move |_| {
            ui2.pop_proj.popdown();
            if let Some(path) = pick_folder(&ui2.window, "选择项目文件夹") {
                let name = base_name(&path);
                let mut s = st2.borrow_mut();
                if let Some(p) = s.data.projects.iter().find(|p| p.path == path) {
                    let id = p.id.clone();
                    s.data.active_project = Some(id);
                } else {
                    let id = format!("p{}", now_ms());
                    s.data.projects.push(Project { id: id.clone(), name: name.clone(), path: path.clone(), ts: now_ms() });
                    s.data.active_project = Some(id);
                }
                drop(s);
                save_state(&st2);
                ui2.refresh_all(&st2);
                ui2.toast(&format!("已切换到项目：{}", name));
            }
        });
    }

    // account button & settings
    {
        let ui2 = ui.clone();
        let st_acc = state.clone();
        ui.btn_account.connect_clicked(move |_| {
            let logged = {
                let s = st_acc.borrow();
                !s.data.settings.official_cookie.trim().is_empty() && !s.data.settings.official_user_id.trim().is_empty()
            };
            let u = ui2.clone();
            let u2 = ui2.clone();
            let u3 = ui2.clone();
            let u4 = ui2.clone();
            let u5 = ui2.clone();
            let u6 = ui2.clone();
            let u7 = ui2.clone();
            let u8 = ui2.clone();
            let u_login = ui2.clone();
            let s1 = st_acc.clone();
            let s2 = st_acc.clone();
            let s3 = st_acc.clone();
            let s4 = st_acc.clone();
            let s_login = st_acc.clone();
            let mut items: Vec<(&str, &str, &str, Rc<dyn Fn()>)> = Vec::new();
            if !logged {
                items.push(("▣", "登录官方账号", "二维码扫码或手机号验证码登录", Rc::new(move || open_official_login(&u_login, &s_login))));
            }
            items.extend(vec![
                ("⚙", "设置", "", Rc::new(move || u.open_settings(&s1, "通用")) as Rc<dyn Fn()>),
                ("◐", "外观设置", "", Rc::new(move || u2.open_settings(&s2, "外观"))),
                
                ("↻", "检查更新", "当前 3.11.0 本地安装包", Rc::new(move || u4.toast("当前为 3.11.0 本地安装包版本，未接入更新服务器"))),
                ("◇", "免费豆包工作", "", Rc::new(move || u5.open_settings(&s3, "订阅"))),
                ("▤", "订阅", "", Rc::new(move || u6.open_settings(&s4, "订阅"))),
                ("＋", "账号与网页版", "网页是网页 · 本软件不内嵌官方网页", Rc::new(move || {
                    let body = "本软件是纯 Rust 原生豆包电脑版，不内嵌官方网页，也不把网页登录态伪装成本机账号：\n\n• 官方网页版：点击「打开豆包网页版」在系统浏览器中登录（独立网页，不在本软件里）。\n• 官方 Windows 客户端：已拆分为独立软件「豆包官方 Windows 版（Wine）」（终端命令 doubao-official-wine / 应用菜单），本程序不内嵌也不合并该功能。\n• 本地任务：不依赖账号，由本机 Rust 本地引擎真实执行并产出文件。\n\n关于「本地电脑」：官方网页的『本地电脑』只识别已安装并登录的官方电脑版，本 Rust 客户端不会被官方网页识别为官方设备；自带本地引擎与官方云端『本地电脑』不等同。";
                    u7.open_simple("账号与网页版", body, vec![
                        SimpleAction { label: "打开豆包网页版（浏览器）".into(), primary: true, action: Some(Rc::new(|| { open_web_version(); })) },
                        SimpleAction { label: "取消".into(), primary: false, action: None },
                    ]);
                })),
                ("⇥", "退出", "", Rc::new(move || { let w = u8.window.clone(); w.close(); })),
            ]);
            popup_menu(&ui2, &ui2.btn_account, PositionType::Top, items);
        });
    }
    {
        let ui2 = ui.clone();
        let st2 = state.clone();
        ui.btn_settings.connect_clicked(move |_| ui2.open_settings(&st2, "通用"));
    }

    // header more / share / call
    {
        let ui2 = ui.clone();
        let st2 = state.clone();
        ui.btn_head_more.connect_clicked(move |_| {
            let cur_id = match &st2.borrow().view { View::Work(id) => Some(id.clone()), _ => None };
            let u1 = ui2.clone(); let s1 = st2.clone(); let c1 = cur_id.clone();
            let u2 = ui2.clone(); let s2 = st2.clone(); let c2 = cur_id.clone();
            let u3 = ui2.clone(); let s3 = st2.clone(); let c3 = cur_id.clone();
            popup_menu(&ui2, &ui2.btn_head_more, PositionType::Bottom, vec![
                ("⧉", "复制对话摘要", "", Rc::new(move || { copy_summary(&u1, &s1, c1.as_deref()); })),
                ("✎", "重命名对话", "", Rc::new(move || { rename_current(&u2, &s2, c2.as_deref()); })),
                ("⌫", "删除当前对话", "", Rc::new(move || { delete_current(&u3, &s3, c3.as_deref()); })),
            ]);
        });
    }
    {
        let ui2 = ui.clone();
        let st2 = state.clone();
        ui.btn_head_share.connect_clicked(move |_| {
            let cur_id = match &st2.borrow().view { View::Work(id) => Some(id.clone()), _ => None };
            copy_summary(&ui2, &st2, cur_id.as_deref());
        });
    }
    {
        let ui2 = ui.clone();
        ui.btn_head_call.connect_clicked(move |_| ui2.toast("语音通话需要官方云端服务与麦克风录音，本原生版未接入"));
    }

    // prompt
    {
        let ui2 = ui.clone();
        ui.prompt_view.buffer().expect("prompt buffer").connect_changed(move |_| {
            let buf = ui2.prompt_view.buffer().expect("prompt buffer");
            let (s, e) = buf.bounds();
            let empty = buf.text(&s, &e, false).unwrap_or_default().trim().is_empty();
            ui2.prompt_placeholder.set_visible(empty);
        });
    }
    {
        let ui2 = ui.clone();
        let st2 = state.clone();
        ui.prompt_view.connect_key_press_event(move |_, ev| {
            let key = ev.keyval();
            let mods = ev.state();
            let ctrl = mods.contains(gdk::ModifierType::CONTROL_MASK);
            let shift = mods.contains(gdk::ModifierType::SHIFT_MASK);
            if key == gdk::keys::constants::Return || key == gdk::keys::constants::KP_Enter {
                let send_key = st2.borrow().data.settings.send_key.clone();
                let should_send = if send_key.starts_with("Ctrl") { ctrl } else { !shift && !ctrl };
                if should_send {
                    handle_send(&ui2, &st2, false);
                    return glib::Propagation::Stop;
                }
            }
            glib::Propagation::Proceed
        });
    }
    // composer buttons
    {
        let ui2 = ui.clone();
        let st2 = state.clone();
        ui.btn_send.connect_clicked(move |_| handle_send(&ui2, &st2, true));
    }
    {
        let ui2 = ui.clone();
        let st2 = state.clone();
        ui.btn_attach.connect_clicked(move |_| {
            let u1 = ui2.clone(); let s1 = st2.clone();
            let u2 = ui2.clone(); let s2 = st2.clone();
            let u3 = ui2.clone(); let s3 = st2.clone();
            let u4 = ui2.clone(); let s4 = st2.clone();
            popup_menu(&ui2, &ui2.btn_attach, PositionType::Top, vec![
                ("▸", "选择本地文件夹", "任务工作目录（也可在设置里改项目）", Rc::new(move || {
                    if let Some(dir) = pick_folder(&u1.window, "选择任务工作文件夹") {
                        s1.borrow_mut().drafts.folder = Some(dir.clone());
                        u1.refresh_composer(&s1);
                        u1.toast(&format!("已添加文件夹：{}", dir));
                    }
                })),
                ("▤", "添加本地文件", "把文件路径传给任务上下文", Rc::new(move || {
                    let fs = pick_files(&u2.window, "选择本地文件");
                    if !fs.is_empty() {
                        let n = fs.len();
                        let mut s = s2.borrow_mut();
                        for f in fs { if !s.drafts.files.contains(&f) { s.drafts.files.push(f); } }
                        drop(s);
                        u2.refresh_composer(&s2);
                        u2.toast(&format!("已添加 {} 个文件", n));
                    }
                })),
                ("✧", "从技能开始…", "选择一个内置技能并填入输入框", Rc::new(move || { let _ = &s3; show_skills(&u3, &s3); })),
                ("▤", "打开输出目录", "查看任务生成的文件", Rc::new(move || {
                    let od = default_out_base(&s4.borrow().data);
                    let _ = std::fs::create_dir_all(&od);
                    open_path(&od);
                })),
            ]);
        });
    }
    {
        let ui2 = ui.clone();
        let st2 = state.clone();
        ui.btn_work_pill.connect_clicked(move |_| {
            let mk = |u: &Rc<Ui>, st: &SharedState, v: View| -> Rc<dyn Fn()> {
                let u = u.clone(); let st = st.clone();
                Rc::new(move || { st.borrow_mut().view = v.clone(); u.refresh_all(&st); u.focus_prompt(); })
            };
            popup_menu(&ui2, &ui2.btn_work_pill, PositionType::Top, vec![
                ("▤", "工作 · 本地任务", "Word / PPT / Excel / PDF / 分析 / 整理", mk(&ui2, &st2, View::Welcome)),
                ("✦", "账号对话", "官方账号直连，不加载网页", mk(&ui2, &st2, View::Chat)),
                ("▦", "云端工作台", "原生说明页（官方云端能力未接入）", mk(&ui2, &st2, View::Cloud)),
            ]);
        });
    }
    {
        let ui2 = ui.clone();
        let st2 = state.clone();
        ui.btn_run_pill.connect_clicked(move |_| {
            let u1 = ui2.clone();
            let u2 = ui2.clone(); let s2 = st2.clone();
            popup_menu(&ui2, &ui2.btn_run_pill, PositionType::Top, vec![
                ("☁", "云端运行", "需要官方账号与云端环境，原生版未接入", Rc::new(move || u1.toast("云端运行未接入；任务由本机 Linux 真实执行"))),
                ("▣", "本地电脑运行 ✓", "当前实际执行方式", Rc::new(move || {
                    s2.borrow_mut().data.settings.run_mode = "local".into();
                    save_state(&s2);
                    u2.refresh_composer(&s2);
                    u2.toast("运行设备：本地电脑");
                })),
            ]);
        });
    }
    {
        let ui2 = ui.clone();
        let st2 = state.clone();
        ui.btn_project_pill.connect_clicked(move |_| {
            ui2.refresh_proj_popup(&st2);
            ui2.pop_proj.set_relative_to(Some(&ui2.btn_project_pill));
            ui2.pop_proj.show_all();
            ui2.pop_proj.popup();
        });
    }
    {
        let ui2 = ui.clone();
        let st2 = state.clone();
        ui.btn_skill_pill.connect_clicked(move |_| {
            let skills = [
                ("W", "Word 文档", "写一份项目周报"),
                ("P", "PPT 演示文稿", "做一份公司季度总结 PPT 演示文稿"),
                ("X", "Excel 表格", "做一份销售数据统计表并汇总分析"),
                ("PDF", "PDF 文档", "把这份项目方案导出成 PDF 文档"),
                ("▥", "数据分析", "做一份销售数据分析报告并生成图表"),
                ("◔", "可视化图表", "把季度销售数据做成可视化图表"),
                ("R", "开题报告", "帮我写一份关于人工智能教育应用的开题报告"),
                ("📖", "论文精读", "帮我精读这篇论文并生成论文精读笔记"),
                (">_", "脚本 / 终端命令", "运行命令：echo doubao-ok > /tmp/doubao-native-ok.txt && cat /tmp/doubao-native-ok.txt"),
                ("M", "Markdown 文档", "把我的需求整理成一份 Markdown 需求说明文档"),
                ("▤", "文件夹整理", "整理我的下载文件夹"),
            ];
            let mut items: Vec<(&str, &str, &str, Rc<dyn Fn()>)> = Vec::new();
            let names: Vec<&'static str> = skills.iter().map(|s| s.1).collect();
            let prompts: Vec<&'static str> = skills.iter().map(|s| s.2).collect();
            let _ = names;
            for (i, (ic, nm, pr)) in skills.iter().enumerate() {
                let u = ui2.clone();
                let st = st2.clone();
                let prompt = pr.to_string();
                let label_str: &'static str = Box::leak(format!("{} · {}", nm, pr).into_boxed_str());
                let icon: &'static str = Box::leak(ic.to_string().into_boxed_str());
                let _ = i;
                items.push((icon, label_str, "", Rc::new(move || {
                    st.borrow_mut().view = View::Welcome;
                    u.set_prompt(&prompt);
                    u.refresh_view(&st);
                    u.focus_prompt();
                    u.toast(&format!("已填入示例：{}", prompt));
                })));
            }
            let _ = prompts;
            popup_menu(&ui2, &ui2.btn_skill_pill, PositionType::Top, items);
        });
    }
    {
        let ui2 = ui.clone();
        let st2 = state.clone();
        ui.btn_more_pill.connect_clicked(move |_| {
            ui2.refresh_more_popup(&st2);
            ui2.pop_more.set_relative_to(Some(&ui2.btn_more_pill));
            ui2.pop_more.show_all();
            ui2.pop_more.popup();
        });
    }
    {
        let ui2 = ui.clone();
        let st2 = state.clone();
        ui.btn_model.connect_clicked(move |_| {
            ui2.pop_model.set_relative_to(Some(&ui2.btn_model));
            ui2.rebuild_model_popup(&st2);
            ui2.pop_model.show_all();
            ui2.pop_model.popup();
        });
    }
    {
        let ui2 = ui.clone();
        let st2 = state.clone();
        ui.btn_cloud_chat.connect_clicked(move |_| {
            open_web_version();
            ui2.toast("已在系统浏览器打开豆包网页版（独立网页，不在本软件内嵌）");
        });
    }
    {
        let ui2 = ui.clone();
        let st2 = state.clone();
        let _ = &st2;
        ui.btn_cloud_wine.connect_clicked(move |_| {
            ui2.open_simple("豆包官方 Windows 版（Wine）· 独立软件", "官方 Windows 客户端已从本软件拆分为独立的软件包，不在豆包电脑版内嵌或合并：\n\n• 应用菜单搜索「豆包官方 Windows 版（Wine）」\n• 或终端执行 doubao-official-wine\n• 该软件用 Wine 运行豆包官方 Windows 客户端，兼容性取决于 Wine 版本与显卡驱动\n\n本软件（豆包电脑版）保持纯 Rust 原生，不加载网页、不内嵌 WebView。", vec![SimpleAction { label: "知道了".into(), primary: true, action: None }]);
        });
    }
    {
        let ui2 = ui.clone();
        let st2 = state.clone();
        ui.btn_cloud_settings.connect_clicked(move |_| ui2.open_settings(&st2, "账号"));
    }
    {
        let ui2 = ui.clone();
        ui.btn_bench_menu.connect_clicked(move |_| {
            ui2.open_simple("对话产物", "右侧「对话产物」面板显示当前任务的执行进度、生成的文档/产物、内置技能与最近任务。\n\n• 点击产物可调用系统默认程序打开\n• 点击产物卡片上的“复制路径”可复制完整路径\n• 所有任务产物写入输出目录（默认 ~/Documents/豆包工作任务）\n• 图片/视频区目前为空：本地引擎生成的是 Word / Excel / PPT / Markdown 与汇总表，不包含在线视频", vec![SimpleAction { label: "知道了".into(), primary: true, action: None }]);
        });
    }
    // more popover buttons
    {
        let ui2 = ui.clone(); let st2 = state.clone();
        ui.more_plan_btn.connect_clicked(move |_| {
            let v = { let mut s = st2.borrow_mut(); s.data.settings.plan_mode = !s.data.settings.plan_mode; s.data.settings.plan_mode };
            save_state(&st2);
            ui2.refresh_more_popup(&st2);
            ui2.refresh_all(&st2);
            ui2.pop_more.show_all();
            ui2.pop_more.popup();
            ui2.toast(if v { "计划模式：开" } else { "计划模式：关" });
        });
        let ui3 = ui.clone(); let st3 = state.clone();
        ui.more_goal_btn.connect_clicked(move |_| {
            let v = { let mut s = st3.borrow_mut(); s.data.settings.goal_mode = !s.data.settings.goal_mode; s.data.settings.goal_mode };
            save_state(&st3);
            ui3.refresh_more_popup(&st3);
            ui3.refresh_all(&st3);
            ui3.pop_more.show_all();
            ui3.pop_more.popup();
            ui3.toast(if v { "目标模式：开" } else { "目标模式：关" });
        });
        let ui4 = ui.clone();
        ui.more_canvas_btn.connect_clicked(move |_| { ui4.pop_more.popdown(); let _ = crate::canvas::ui::open_window(Some(&ui4.window), crate::canvas::global()); });
        let ui5 = ui.clone();
        ui.more_feedback_btn.connect_clicked(move |_| {
            ui5.pop_more.popdown();
            ui5.open_simple("反馈", "本客户端为本地安装包版本，不会自动上传遥测或日志。\n\n如遇问题，请保留以下信息并通过交付渠道反馈：\n• 任务输入与复现步骤\n• 界面底部提示或任务卡片中的错误信息\n• Linux 发行版与版本（/etc/os-release）\n• 配置文件：~/.config/doubao-desktop/state.json", vec![SimpleAction { label: "知道了".into(), primary: true, action: None }]);
        });
        let ui6 = ui.clone();
        ui.more_board_btn.connect_clicked(move |_| { ui6.pop_more.popdown(); ui6.toast("画板属于官方云端工作台，本原生版未接入"); });
    }

    // settings modal
    for (b, name) in ui.settings_nav_buttons.borrow().iter() {
        let ui2 = ui.clone();
        let st2 = state.clone();
        let nm = name.clone();
        b.connect_clicked(move |_| {
            *ui2.settings_tab.borrow_mut() = nm.clone();
            ui2.render_settings(&st2);
        });
    }
    {
        let ui2 = ui.clone();
        ui.settings_search.connect_changed(move |_| ui2.filter_settings_nav());
    }
    {
        let ui2 = ui.clone();
        let st2 = state.clone();
        ui.tab_chat.connect_clicked(move |_| {
            st2.borrow_mut().view = View::Chat;
            ui2.refresh_all(&st2);
            ui2.focus_prompt();
        });
        let ui3 = ui.clone();
        let st3 = state.clone();
        ui.tab_work.connect_clicked(move |_| {
            st3.borrow_mut().view = View::Welcome;
            ui3.refresh_all(&st3);
            ui3.focus_prompt();
        });
    }
    {
        let d = ui.settings_dialog.clone();
        d.connect_delete_event(|w, _| { w.hide(); glib::Propagation::Stop });
        let d2 = ui.simple_dialog.clone();
        d2.connect_delete_event(|w, _| { w.hide(); glib::Propagation::Stop });
    }

    // global shortcuts
    {
        let ui2 = ui.clone();
        let st2 = state.clone();
        ui.window.connect_key_press_event(move |_, ev| {
            let key = ev.keyval();
            let ctrl = ev.state().contains(gdk::ModifierType::CONTROL_MASK);
            if key == gdk::keys::constants::Escape && (ui2.settings_dialog.get_visible() || ui2.simple_dialog.get_visible()) {
                ui2.close_modal();
                return glib::Propagation::Stop;
            }
            if ctrl && key == gdk::keys::constants::n {
                st2.borrow_mut().view = View::Welcome;
                ui2.set_prompt("");
                ui2.refresh_all(&st2);
                ui2.focus_prompt();
                return glib::Propagation::Stop;
            }
            if ctrl && key == gdk::keys::constants::b {
                if ui2.sidebar.get_visible() { ui2.sidebar.hide(); } else { ui2.sidebar.show(); }
                return glib::Propagation::Stop;
            }
            if ctrl && key == gdk::keys::constants::comma {
                ui2.open_settings(&st2, "通用");
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        });
    }

    // welcome cards
    build_welcome(ui, state);
}

fn current_record(state: &SharedState, id: Option<&str>) -> Option<Record> {
    let s = state.borrow();
    match id {
        Some(i) => s.data.history.iter().find(|r| r.id == i).cloned(),
        None => {
            if matches!(s.view, View::Chat) {
                if s.data.chat.is_empty() { None } else {
                    let txt: Vec<String> = s.data.chat.iter().map(|m| format!("{}：{}", if m.role == "user" { "用户" } else { "助手" }, m.content)).collect();
                    Some(Record { title: "账号对话".into(), summary: txt.join("\n\n"), prompt: "账号对话".into(), ..Default::default() })
                }
            } else { None }
        }
    }
}

fn copy_summary(ui: &Rc<Ui>, state: &SharedState, id: Option<&str>) {
    let rec = current_record(state, id);
    match rec {
        Some(r) => {
            let text = if !r.summary.trim().is_empty() { format!("{}\n\n{}", r.title, r.summary) } else if !r.prompt.trim().is_empty() { r.prompt.clone() } else { "暂无内容可复制".into() };
            set_clipboard(&text);
            ui.toast("已复制对话摘要");
        }
        None => ui.toast("当前没有可复制的对话内容"),
    }
}

fn rename_current(ui: &Rc<Ui>, state: &SharedState, id: Option<&str>) {
    let id = match id { Some(i) => i.to_string(), None => { ui.toast("请先打开一条任务对话再重命名"); return; } };
    let old = state.borrow().data.history.iter().find(|r| r.id == id).map(|r| r.title.clone()).unwrap_or_default();
    let ui_ok = ui.clone();
    let st_ok = state.clone();
    let id_ok = id.clone();
    ui.open_input_modal("重命名对话", "输入新的对话标题", &old, "保存", Rc::new(move |txt| {
        if !txt.trim().is_empty() {
            if let Some(r) = st_ok.borrow_mut().data.history.iter_mut().find(|r| r.id == id_ok) { r.title = txt.trim().to_string(); }
            save_state(&st_ok);
            ui_ok.refresh_all(&st_ok);
            ui_ok.toast("已重命名对话");
        }
    }), None);
}

fn delete_current(ui: &Rc<Ui>, state: &SharedState, id: Option<&str>) {
    match id {
        Some(i) => {
            let id = i.to_string();
            let is_running = state.borrow().running.as_ref().map(|r| r.record_id == id).unwrap_or(false);
            if is_running {
                if let Some(pid) = state.borrow().running.as_ref().map(|r| r.pid) {
                    if pid > 0 { unsafe { libc::kill(pid, libc::SIGTERM); } }
                }
                state.borrow_mut().running = None;
            }
            {
                let mut s = state.borrow_mut();
                s.data.history.retain(|r| r.id != id);
                s.view = View::Welcome;
            }
            save_state(state);
            ui.update_send_button(false);
            ui.refresh_all(state);
            ui.toast("已删除当前任务记录（产物文件仍保留在输出目录）");
        }
        None => {
            if !state.borrow().data.chat.is_empty() || matches!(state.borrow().view, View::Chat) {
                let ui2 = ui.clone();
                let st2 = state.clone();
                ui.open_simple("清空对话记录", "将清空本机保存的对话消息，是否继续？", vec![
                    SimpleAction { label: "取消".into(), primary: false, action: None },
                    SimpleAction { label: "清空".into(), primary: true, action: Some(Rc::new(move || {
                        let mut s = st2.borrow_mut();
                        s.data.chat.clear();
                        s.chat_busy = false;
                        let _ = &ui2;
                        drop(s);
                        save_state(&st2);
                        ui2.render_chat(&st2, false);
                        ui2.toast("已清空对话记录");
                    })) },
                ]);
            } else {
                ui.toast("当前没有可删除的对话");
            }
        }
    }
}

fn show_skills(ui: &Rc<Ui>, state: &SharedState) {
    let skills = [
        ("W", "Word 文档", "写一份项目周报"),
        ("P", "PPT 演示文稿", "做一份公司季度总结 PPT 演示文稿"),
        ("X", "Excel 表格", "做一份销售数据统计表并汇总分析"),
        ("PDF", "PDF 文档", "把这份项目方案导出成 PDF 文档"),
        ("▥", "数据分析", "做一份销售数据分析报告并生成图表"),
        ("◔", "可视化图表", "把季度销售数据做成可视化图表"),
        ("R", "开题报告", "帮我写一份关于人工智能教育应用的开题报告"),
        ("📖", "论文精读", "帮我精读这篇论文并生成论文精读笔记"),
        (">_", "脚本 / 终端命令", "运行命令：echo doubao-ok > /tmp/doubao-native-ok.txt && cat /tmp/doubao-native-ok.txt"),
        ("M", "Markdown 文档", "把我的需求整理成一份 Markdown 需求说明文档"),
        ("▤", "文件夹整理", "整理我的下载文件夹"),
    ];
    let mut actions = Vec::new();
    for (_, nm, pr) in skills {
        let u = ui.clone();
        let st = state.clone();
        let prompt = pr.to_string();
        actions.push(SimpleAction {
            label: nm.to_string(),
            primary: false,
            action: Some(Rc::new(move || {
                st.borrow_mut().view = View::Welcome;
                u.set_prompt(&prompt);
                u.refresh_all(&st);
                u.focus_prompt();
                u.toast(&format!("已填入任务：{}", prompt));
            })),
        });
    }
    actions.push(SimpleAction { label: "关闭".into(), primary: true, action: None });
    ui.open_simple("从技能开始", "点击下方任一技能，会把示例任务填入输入框，按 Enter 即可在本地真实执行。", actions);
}


/// 用系统默认浏览器打开独立的豆包网页版（不在本软件内嵌网页，不使用 WebKit/WebView）。
pub fn open_web_version() {
    let _ = std::process::Command::new("xdg-open")
        .arg("https://www.doubao.com/chat/")
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn();
}
