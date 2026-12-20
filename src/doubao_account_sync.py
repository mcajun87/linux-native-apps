#!/usr/bin/python3
# -*- coding: utf-8 -*-
"""豆包账号同步窗口：内嵌官方网页登录态（WebKit2GTK 持久会话）。
仅用于账号登录、云端对话/任务同步；本地任务仍由 Rust+GTK3 原生客户端执行。
"""
import os, sys, signal
import gi
gi.require_version('Gtk', '3.0')
gi.require_version('WebKit2', '4.0')
from gi.repository import Gtk, WebKit2, GLib
try:
    gi.require_version('Gdk', '3.0')
    from gi.repository import Gdk
    css = Gtk.CssProvider()
    css.load_from_data(b"""
    window { background: #f7f8fa; }
    headerbar { background: #ffffff; border-bottom: 1px solid #e6e8ee; min-height: 46px; }
    .navbtn { min-width: 34px; padding: 6px 10px; border-radius: 8px; background: #f1f3f7; color: #1f2330; border: none; box-shadow: none; }
    .navbtn:hover { background: #e5e9f2; }
    .badge { color: #5b6478; font-size: 12px; }
    """)
    Gtk.StyleContext.add_provider_for_screen(Gdk.Screen.get_default(), css, Gtk.STYLE_PROVIDER_PRIORITY_APPLICATION)
except Exception as e:
    print('css skipped:', e, file=sys.stderr)

HOME_URL = os.environ.get('DOUBAO_SYNC_URL', 'https://www.doubao.com/chat/')

class SyncWindow(Gtk.Window):
    def __init__(self):
        super().__init__(title='豆包 · 账号与多端同步（官方网页登录态）')
        self.set_default_size(1180, 820)
        self.set_icon_name('doubao-desktop')
        hb = Gtk.HeaderBar()
        hb.set_show_close_button(True)
        hb.set_title('豆包 · 账号与多端同步')
        hb.set_subtitle('登录后自动同步官方云端对话与任务 · 本地任务仍在本机执行')
        self.set_titlebar(hb)

        btn_back = Gtk.Button(label='←'); btn_back.get_style_context().add_class('navbtn'); btn_back.set_tooltip_text('后退')
        btn_fwd = Gtk.Button(label='→'); btn_fwd.get_style_context().add_class('navbtn'); btn_fwd.set_tooltip_text('前进')
        btn_reload = Gtk.Button(label='↻'); btn_reload.get_style_context().add_class('navbtn'); btn_reload.set_tooltip_text('刷新')
        btn_home = Gtk.Button(label='首页'); btn_home.get_style_context().add_class('navbtn')
        for b in (btn_back, btn_fwd, btn_reload, btn_home): hb.pack_start(b)

        self.status = Gtk.Label(label='正在连接豆包…')
        self.status.get_style_context().add_class('badge')
        hb.pack_end(self.status)

        # 持久化登录态：默认 WebKitGTK 数据目录 ~/.local/share/webkitgtk 与 ~/.cache/webkitgtk
        self.ctx = WebKit2.WebContext()
        self.view = WebKit2.WebView.new_with_context(self.ctx)
        self.view.set_size_request(400, 300)
        s = self.view.get_settings()
        for k, v in (('enable-smooth-scrolling', True), ('enable-page-cache', True),
                     ('enable-developer-extras', False), ('allow-file-access-from-file-urls', False),
                     ('enable-back-forward-navigation-gestures', True), ('media-playback-requires-user-gesture', True)):
            try: s.set_property(k, v)
            except Exception: pass
        # 滚动条深色不刺眼
        try:
            ucm = WebKit2.UserContentManager()
            self.view = WebKit2.WebView.new_with_user_content_manager(ucm)
        except Exception:
            pass
        self.view.connect('load-changed', self.on_load)
        self.view.connect('load-failed', self.on_fail)
        self.view.connect('create', self.on_popup)
        btn_back.connect('clicked', lambda *_: self.view.go_back())
        btn_fwd.connect('clicked', lambda *_: self.view.go_forward())
        btn_reload.connect('clicked', lambda *_: self.view.reload())
        btn_home.connect('clicked', lambda *_: self.view.load_uri(HOME_URL))
        self.view.load_uri(HOME_URL)
        self.add(self.view)
        self.connect('delete-event', Gtk.main_quit)

    def on_load(self, view, event):
        if event == WebKit2.LoadEvent.STARTED:
            self.status.set_text('加载中…')
        elif event == WebKit2.LoadEvent.FINISHED:
            uri = view.get_uri() or ''
            self.status.set_text('官方网页登录态 · 已连接' if 'doubao.com' in uri else uri[:48])

    def on_fail(self, view, event, uri, err):
        self.status.set_text('网络不可用，请检查网络或代理后点击刷新')
        return False

    def on_popup(self, view, action, req):
        # 登录/协议等新窗口在同一个内嵌视图打开，避免跳到外部无登录态浏览器
        try:
            req.get_url() and view.load_uri(req.get_url())
        except Exception:
            pass
        return None

if __name__ == '__main__':
    signal.signal(signal.SIGINT, signal.SIG_DFL)
    w = SyncWindow()
    w.show_all()
    Gtk.main()
