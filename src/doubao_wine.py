#!/usr/bin/python3
# -*- coding: utf-8 -*-
"""豆包官方 Windows 客户端 · Wine 启动/部署助手（GTK3）。
真正的官方 Windows 客户端运行在独立 Wine 前缀中；本地任务与主界面仍由 Rust+GTK3 原生程序执行。
"""
import os, sys, json, shutil, subprocess, threading, time, tarfile, tempfile, select
from pathlib import Path
import gi
gi.require_version('Gtk', '3.0')
from gi.repository import Gtk, GLib, Gdk

APP_NAME = '豆包官方客户端（Wine）'
DATA_DIR = Path(os.environ.get('XDG_DATA_HOME', str(Path.home() / '.local/share'))) / 'doubao-wine'
PREFIX = DATA_DIR / 'prefix'
MARKER = DATA_DIR / 'client.json'
DEST = PREFIX / 'drive_c' / 'DoubaoOfficial'


def find_wine():
    for name in ('wine64', 'wine'):
        p = shutil.which(name)
        if p:
            return name, p
    return None, None


def wine_version():
    name, _ = find_wine()
    if not name:
        return ''
    try:
        return subprocess.run([name, '--version'], capture_output=True, text=True, timeout=8).stdout.strip()
    except Exception:
        return ''


def wine_env():
    env = os.environ.copy()
    env['WINEPREFIX'] = str(PREFIX)
    env['WINEARCH'] = 'win64'
    env.setdefault('WINEDEBUG', '-all')
    env.setdefault('WINEDLLOVERRIDES', 'winemenubuilder.exe=d')
    return env


def load_marker():
    try:
        d = json.loads(MARKER.read_text(encoding='utf-8'))
        exe = Path(d.get('exe', ''))
        if exe.exists():
            return d
    except Exception:
        pass
    return None


def save_marker(exe, kind='wine'):
    DATA_DIR.mkdir(parents=True, exist_ok=True)
    MARKER.write_text(json.dumps({'exe': str(exe), 'kind': kind, 'updated': int(time.time())}, ensure_ascii=False, indent=2), encoding='utf-8')


def scan_installed():
    """查找 Wine 前缀中已安装的豆包官方可执行文件。"""
    if not PREFIX.exists():
        return None
    found = []
    for root, dirs, files in os.walk(PREFIX / 'drive_c'):
        # skip huge caches
        dirs[:] = [d for d in dirs if d not in ('Cache', 'Code Cache', 'GPUCache', 'Temp')]
        for f in files:
            if f in ('Doubao.exe', 'DoubaoWork.exe'):
                found.append(Path(root) / f)
    if DEST.exists():
        for f in ('DoubaoWork.exe', 'Doubao.exe'):
            p = DEST / f
            if p.exists():
                found.insert(0, p)
    if found:
        # Prefer DoubaoWork / Doubao official app
        found.sort(key=lambda p: (0 if p.name == 'DoubaoWork.exe' else 1, len(str(p))))
        return found[0]
    return None


def launch_client():
    m = load_marker()
    exe = Path(m['exe']) if m else scan_installed()
    name, wpath = find_wine()
    if not name:
        return False, '未安装 Wine，请先安装 wine64 / wine'
    if not exe or not exe.exists():
        return False, '尚未部署官方 Windows 客户端，请先选择官方离线安装包部署'
    if m is None:
        save_marker(exe, 'wine')
    exe_win = 'Z:' + str(exe).replace('/', '\\')
    cmd = [name, exe_win, '--no-sandbox', '--disable-gpu']
    try:
        subprocess.Popen(cmd, env=wine_env(), stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
                         stdin=subprocess.DEVNULL, start_new_session=True)
        return True, '已启动官方 Windows 客户端：' + exe.name
    except Exception as e:
        return False, '启动失败：' + str(e)


def find_zstd():
    return shutil.which('zstd')


class _HeadReader:
    """先把探测时读到的 512 字节头部吐出来，再继续读 zstd 解压流。"""
    def __init__(self, head, stream):
        self.head = head
        self.stream = stream

    def read(self, n=-1):
        if self.head:
            if n is None or n < 0:
                h = self.head; self.head = b''
                rest = self.stream.read()
                return h + rest
            h = self.head[:n]
            self.head = self.head[n:]
            if len(h) < n:
                h += self.stream.read(n - len(h))
            return h
        return self.stream.read(n)


def _is_tar(p: Path):
    try:
        if p.stat().st_size < 512:
            return False
        with open(p, 'rb') as f:
            head = f.read(512)
        return head[257:262] == b'ustar'
    except Exception:
        return False


def _feed_zstd(proc, path, offset):
    try:
        with open(path, 'rb') as f:
            f.seek(offset)
            while True:
                chunk = f.read(4 * 1024 * 1024)
                if not chunk:
                    break
                try:
                    proc.stdin.write(chunk)
                except (BrokenPipeError, OSError):
                    break
    except Exception:
        pass
    try:
        proc.stdin.close()
    except Exception:
        pass


def _extract_tar_stream(head, stream, dest: Path, log):
    dest.mkdir(parents=True, exist_ok=True)
    base = dest.resolve()
    tf = tarfile.open(fileobj=_HeadReader(head, stream), mode='r|', encoding='utf-8', errors='replace')
    count = 0
    total = 0
    for m in tf:
        name = m.name.replace('\\', '/').lstrip('/')
        parts = [x for x in name.split('/') if x not in ('', '.')]
        if not parts or '..' in parts:
            continue
        out = dest.joinpath(*parts)
        try:
            out.resolve().relative_to(base)
        except Exception:
            continue
        if m.isdir():
            out.mkdir(parents=True, exist_ok=True)
        elif m.isfile():
            out.parent.mkdir(parents=True, exist_ok=True)
            src = tf.extractfile(m)
            if src is None:
                continue
            try:
                with open(out, 'wb') as fo:
                    while True:
                        b = src.read(1024 * 1024)
                        if not b:
                            break
                        fo.write(b)
                total += m.size
            finally:
                src.close()
        count += 1
        if count % 250 == 0:
            log('解包进度：%d 项，已写入 %.0f MB' % (count, total / 1048576.0))
    log('解包完成：%d 项，共 %.0f MB' % (count, total / 1048576.0))


def _scan_zstd_offsets(path: Path, min_remaining=10 * 1024 * 1024, limit=16):
    size = path.stat().st_size
    magic = b'\x28\xb5\x2f\xfd'
    out = []
    with open(path, 'rb') as f:
        base = 0
        tail = b''
        while True:
            chunk = f.read(8 * 1024 * 1024)
            if not chunk:
                break
            data = tail + chunk
            start = 0
            while True:
                j = data.find(magic, start)
                if j < 0:
                    break
                off = base - len(tail) + j
                if off >= 0 and size - off >= min_remaining:
                    if off not in out:
                        out.append(off)
                        if len(out) >= limit:
                            return out
                start = j + 1
            base += len(chunk)
            tail = data[-3:]
    return out


def deploy_embedded_zstd(installer: Path, dest: Path, log):
    """官方离线 exe：.rsrc\\2052\\ZIP\\133 是 zstd 流，解压后即完整 payload TAR。
    这里用系统 zstd 边解压边解 TAR，不额外落盘 1.9GB 中间文件。"""
    zstd = find_zstd()
    if not zstd:
        raise RuntimeError('离线包解压需要 zstd。Ubuntu/Debian：sudo apt install zstd；Arch：sudo pacman -S zstd')
    candidates = _scan_zstd_offsets(installer)
    if not candidates:
        raise RuntimeError('未在安装包内找到 zstd 官方载荷（请确认选的是完整离线包，而不是 9MB 在线安装器）')
    log('扫描到 %d 个 zstd 候选流，逐个探测官方 TAR 载荷…' % len(candidates))
    if dest.exists():
        shutil.rmtree(dest, ignore_errors=True)
    for off in candidates:
        log('尝试 zstd 流偏移 %d（剩余 %.0f MB）…' % (off, (installer.stat().st_size - off) / 1048576.0))
        proc = subprocess.Popen([zstd, '-dc', '--long=27'], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                stderr=subprocess.DEVNULL)
        t = threading.Thread(target=_feed_zstd, args=(proc, installer, off), daemon=True)
        t.start()
        head = b''
        deadline = time.time() + 40
        try:
            while len(head) < 512:
                if proc.poll() is not None and not select.select([proc.stdout], [], [], 0)[0]:
                    break
                r, _, _ = select.select([proc.stdout], [], [], max(0.1, min(1.0, deadline - time.time())))
                if not r:
                    if time.time() > deadline:
                        break
                    continue
                b = os.read(proc.stdout.fileno(), 512 - len(head))
                if not b:
                    break
                head += b
        except Exception:
            pass
        if len(head) >= 512 and head[257:262] == b'ustar':
            log('命中官方 TAR 载荷（偏移 %d），开始流式解包到 Wine C 盘…' % off)
            try:
                _extract_tar_stream(head, proc.stdout, dest, log)
            finally:
                try:
                    proc.kill()
                except Exception:
                    pass
                proc.wait()
            if dest.exists() and any(dest.iterdir()):
                return
        try:
            proc.kill()
        except Exception:
            pass
        try:
            proc.wait(timeout=5)
        except Exception:
            pass
        log('偏移 %d 不是官方 TAR 载荷，继续查找…' % off)
        if dest.exists():
            shutil.rmtree(dest, ignore_errors=True)
    raise RuntimeError('未能从离线安装包中解出官方 TAR 载荷')


def deploy_offline(installer_path, log, progress=None):
    """离线包一键部署：识别完整离线包 zstd 载荷/已解包 TAR，解到独立 Wine 前缀的 C 盘。"""
    installer = Path(installer_path)
    if not installer.exists():
        raise RuntimeError('找不到安装包：%s' % installer)
    name, _ = find_wine()
    if not name:
        raise RuntimeError('未安装 Wine。请先执行：sudo apt install wine64 winetricks zstd（Arch：sudo pacman -S wine winetricks zstd）')
    DATA_DIR.mkdir(parents=True, exist_ok=True)
    log('使用 Wine：%s（%s）' % (name, wine_version() or '版本未知'))
    log('初始化独立 Wine 前缀：%s' % PREFIX)
    try:
        if not (PREFIX / 'drive_c' / 'windows').exists():
            log('首次运行 wineboot 初始化前缀（可能需要 1–2 分钟）…')
            try:
                subprocess.run(['wineboot', '-u'], env=wine_env(), stdout=subprocess.DEVNULL,
                               stderr=subprocess.DEVNULL, timeout=45)
            except subprocess.TimeoutExpired:
                log('wineboot 首次初始化超时，继续检查前缀…')
        log('Wine 前缀已就绪' if (PREFIX / 'drive_c').exists() else 'Wine 前缀尚未创建（继续尝试部署）')
    except Exception as e:
        log('wineboot 提示：%s（继续尝试）' % e)

    exe_guess = scan_installed()
    if exe_guess:
        save_marker(exe_guess)
        log('检测到已安装官方客户端：%s' % exe_guess)
        return exe_guess

    if _is_tar(installer):
        log('输入文件是官方 payload TAR（%.0f MB），直接解包…' % (installer.stat().st_size / 1048576.0))
        if DEST.exists():
            shutil.rmtree(DEST, ignore_errors=True)
        with open(installer, 'rb') as f:
            head = f.read(512)
            _extract_tar_stream(head, f, DEST, log)
    elif installer.suffix.lower() == '.exe' and installer.stat().st_size > 100 * 1024 * 1024:
        log('识别为完整离线安装包（%.0f MB），使用内置 zstd 载荷直接部署（绕过安装器兼容问题）…' % (installer.stat().st_size / 1048576.0))
        deploy_embedded_zstd(installer, DEST, log)
    elif installer.suffix.lower() == '.exe':
        # 在线安装器：交给官方安装器
        log('运行官方在线安装器（请在 Wine 窗口中完成安装）…')
        r = subprocess.run([name, str(installer)], env=wine_env())
        log('安装器退出码：%s' % r.returncode)
    else:
        raise RuntimeError('不支持的文件类型：请选择完整离线包 .exe，或已解包的官方 TAR 文件（如 133~）')

    exe = scan_installed()
    if not exe:
        raise RuntimeError('部署完成但未找到 Doubao.exe / DoubaoWork.exe；若使用在线安装器崩溃，请改用完整离线包')
    save_marker(exe, 'offline-extract')
    log('官方 Windows 客户端部署完成：%s' % exe)
    return exe


def open_web_sync():
    for exe, arg in (('doubao-account-sync', None),
                     ('/usr/lib/doubao-desktop/src/doubao_account_sync.py', None),
                     ('/usr/bin/python3', '/usr/lib/doubao-desktop/src/doubao_account_sync.py')):
        if shutil.which(exe) or Path(exe).exists():
            try:
                subprocess.Popen([exe] + ([arg] if arg else []), start_new_session=True)
                return True
            except Exception:
                pass
    return False


class WineWindow(Gtk.Window):
    def __init__(self):
        super().__init__(title='豆包 · Wine 官方 Windows 客户端')
        self.set_default_size(760, 620)
        self.set_icon_name('doubao-desktop')
        hb = Gtk.HeaderBar()
        hb.set_show_close_button(True)
        hb.set_title('豆包 · Wine 官方 Windows 客户端')
        hb.set_subtitle('真正的官方 Windows 客户端 · 独立 Wine 前缀 · 本地任务仍为原生')
        self.set_titlebar(hb)
        self.busy = False

        css = Gtk.CssProvider()
        css.load_from_data(b"""
        window { background: #f5f6fa; }
        .card { background: #ffffff; border: 1px solid #e4e7ef; border-radius: 12px; padding: 14px; }
        .title { font-size: 16px; font-weight: 700; color: #1b2030; }
        .sub { color: #5c667a; font-size: 12px; }
        .key { color: #6a7388; }
        .val { color: #1d2433; font-weight: 700; }
        .hint { color: #8a6a1f; background: #fff8e6; border: 1px solid #f2dfae; border-radius: 8px; padding: 8px; }
        button.primary { background: #1668ff; color: #fff; border: none; border-radius: 8px; padding: 8px 14px; font-weight: 700; }
        button.primary:hover { background: #0f57dd; }
        button.normal { background: #eef1f8; color: #1c2436; border: none; border-radius: 8px; padding: 8px 12px; }
        button.normal:hover { background: #e3e8f3; }
        textview { font-family: monospace; font-size: 11px; }
        """)
        Gtk.StyleContext.add_provider_for_screen(Gdk.Screen.get_default(), css, Gtk.STYLE_PROVIDER_PRIORITY_APPLICATION)

        box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=10)
        box.set_margin_start(16); box.set_margin_end(16); box.set_margin_top(12); box.set_margin_bottom(14)
        self.add(box)

        # status card
        card = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=6)
        card.get_style_context().add_class('card')
        box.pack_start(card, False, False, 0)
        t = Gtk.Label(label='官方 Windows 客户端（Wine 模式）', xalign=0)
        t.get_style_context().add_class('title'); card.pack_start(t, False, False, 0)
        s = Gtk.Label(label='2026-12 核查：豆包官方离线包与官网只提供 Windows / macOS 版，未包含任何 Linux ELF 程序。\n此模式用 Wine 运行官方 Windows 版客户端；如需低内存，请使用「A：内嵌官方网页」。', xalign=0)
        s.set_line_wrap(True); s.get_style_context().add_class('sub'); card.pack_start(s, False, False, 0)

        grid = Gtk.Grid(column_spacing=12, row_spacing=5)
        card.pack_start(grid, False, False, 2)
        self.l_wine = self._row(grid, 0, 'Wine 状态')
        self.l_prefix = self._row(grid, 1, 'Wine 前缀')
        self.l_client = self._row(grid, 2, '官方客户端')
        self.l_seven = self._row(grid, 3, '解包工具')

        self.hint = Gtk.Label(label='', xalign=0)
        self.hint.set_line_wrap(True); self.hint.get_style_context().add_class('hint'); self.hint.set_no_show_all(True)
        card.pack_start(self.hint, False, False, 0)

        # buttons
        btns1 = Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL, spacing=8)
        box.pack_start(btns1, False, False, 0)
        self.btn_launch = self._btn('启动官方 Windows 客户端', 'primary')
        self.btn_launch.connect('clicked', self.on_launch)
        btns1.pack_start(self.btn_launch, False, False, 0)
        self.btn_recheck = self._btn('重新检测', 'normal')
        self.btn_recheck.connect('clicked', lambda *_: self.refresh())
        btns1.pack_start(self.btn_recheck, False, False, 0)
        self.btn_web = self._btn('改用 A：内嵌官方网页（轻量）', 'normal')
        self.btn_web.connect('clicked', self.on_web)
        btns1.pack_end(self.btn_web, False, False, 0)

        btns2 = Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL, spacing=8)
        box.pack_start(btns2, False, False, 0)
        self.btn_install = self._btn('运行官方安装器（.exe）', 'normal')
        self.btn_install.connect('clicked', lambda *_: self.on_pick(False))
        btns2.pack_start(self.btn_install, False, False, 0)
        self.btn_deploy = self._btn('离线包一键部署（安装器崩溃时用）', 'primary')
        self.btn_deploy.connect('clicked', lambda *_: self.on_pick(True))
        btns2.pack_start(self.btn_deploy, False, False, 0)
        self.btn_cmd = self._btn('复制安装 Wine 命令', 'normal')
        self.btn_cmd.connect('clicked', self.on_copy_cmd)
        btns2.pack_end(self.btn_cmd, False, False, 0)

        note = Gtk.Label(label='说明：本助手只负责部署/启动真正的官方 Windows 客户端（账号同步用）；豆包原生任务界面与本地引擎仍由 Rust+GTK3 原生程序运行。离线包可在 D:\\LeStoreDownload 找到。', xalign=0)
        note.set_line_wrap(True); note.get_style_context().add_class('sub'); box.pack_start(note, False, False, 0)

        # log
        sw = Gtk.ScrolledWindow()
        sw.set_policy(Gtk.PolicyType.AUTOMATIC, Gtk.PolicyType.AUTOMATIC)
        sw.set_min_content_height(190)
        self.tv = Gtk.TextView()
        self.tv.set_editable(False); self.tv.set_cursor_visible(False)
        self.tv.set_wrap_mode(Gtk.WrapMode.WORD_CHAR)
        sw.add(self.tv)
        box.pack_start(sw, True, True, 0)
        self.log('准备就绪。请先检查上方状态；如未安装 Wine，点击「复制安装 Wine 命令」。')
        self.refresh()

    def _row(self, grid, row, key):
        k = Gtk.Label(label=key, xalign=0); k.get_style_context().add_class('key')
        v = Gtk.Label(label='检测中…', xalign=0); v.set_selectable(False); v.get_style_context().add_class('val')
        v.set_line_wrap(True); v.set_max_width_chars(62)
        grid.attach(k, 0, row, 1, 1); grid.attach(v, 1, row, 1, 1)
        return v

    def _btn(self, text, cls):
        b = Gtk.Button(label=text)
        b.get_style_context().add_class(cls)
        return b

    def log(self, msg):
        def do():
            buf = self.tv.get_buffer()
            stamp = time.strftime('%H:%M:%S')
            buf.insert(buf.get_end_iter(), '[%s] %s\n' % (stamp, msg))
            self.tv.scroll_to_mark(buf.get_insert(), 0, False, 0, 0)
            return False
        GLib.idle_add(do)

    def refresh(self):
        name, path = find_wine()
        ver = wine_version()
        if name:
            self.l_wine.set_text('已安装：%s（%s）' % (ver or name, path))
        else:
            self.l_wine.set_text('未安装（需要 wine64 / wine）')
        self.l_prefix.set_text(str(PREFIX) + ('  ✓' if PREFIX.exists() else '  （尚未创建）'))
        m = load_marker()
        exe = Path(m['exe']) if m else scan_installed()
        if exe and exe.exists():
            self.l_client.set_text('已就绪：%s' % exe)
            self.btn_launch.set_sensitive(True)
        else:
            self.l_client.set_text('尚未部署（请选择官方 .exe 安装包）')
            self.btn_launch.set_sensitive(False)
        zstd = find_zstd()
        self.l_seven.set_text(('zstd：' + zstd) if zstd else '未找到 zstd（离线解包需要：sudo apt install zstd / Arch: sudo pacman -S zstd）')
        if not name:
            self.hint.set_text('尚未安装 Wine：Ubuntu / Debian 执行  sudo apt install wine64 winetricks；Arch 执行  sudo pacman -S wine winetricks。\n当前 Wine 6 对官方新版安装器可能出现 0xc06d007e，建议使用发行版最新 Wine（9/10/11）或「离线包一键部署」。')
            self.hint.show()
        elif not exe:
            self.hint.set_text('已检测到 Wine。请选择官方离线安装包（D:\\LeStoreDownload\\doubao_*_store_*.exe）并使用「离线包一键部署」。')
            self.hint.show()
        else:
            self.hint.hide()

    def on_web(self, *_):
        if open_web_sync():
            self.log('已打开 A 模式：内嵌官方网页登录窗口')
        else:
            self.log('无法打开网页同步窗口：请确认已安装 doubao-account-sync 与 WebKit2GTK')

    def on_copy_cmd(self, *_):
        cmd = 'sudo apt install wine64 winetricks zstd; # Arch: sudo pacman -S wine winetricks zstd'
        Gtk.Clipboard.get(Gdk.SELECTION_CLIPBOARD).set_text(cmd, -1)
        self.log('已复制安装命令：' + cmd)

    def on_launch(self, *_):
        ok, msg = launch_client()
        self.log(msg)
        if not ok:
            self.refresh()

    def on_pick(self, offline):
        dlg = Gtk.FileChooserDialog(title=('选择豆包官方离线安装包（.exe）' if offline else '选择豆包官方安装包（.exe）'),
                                    transient_for=self, action=Gtk.FileChooserAction.OPEN)
        dlg.add_buttons('取消', Gtk.ResponseType.CANCEL, '选择', Gtk.ResponseType.ACCEPT)
        f = Gtk.FileFilter(); f.set_name('安装包 (*.exe)；也可选已解包的 133~ TAR'); f.add_pattern('*.exe'); dlg.add_pattern('133~'); dlg.add_filter(f)
        fa = Gtk.FileFilter(); fa.set_name('所有文件'); fa.add_pattern('*'); dlg.add_filter(fa)
        start = None
        for cand in (Path.home() / 'Downloads', Path('/mnt/d/LeStoreDownload'), Path('/media')):
            if cand.exists():
                start = str(cand); break
        if start:
            dlg.set_current_folder(start)
        if dlg.run() == Gtk.ResponseType.ACCEPT:
            path = dlg.get_filename()
            dlg.destroy()
            if path:
                self.start_job(offline, path)
        else:
            dlg.destroy()

    def start_job(self, offline, path):
        if self.busy:
            return
        self.busy = True
        for b in (self.btn_install, self.btn_deploy, self.btn_launch, self.btn_recheck):
            b.set_sensitive(False)
        self.log('开始处理：' + path)

        def work():
            try:
                if offline:
                    exe = deploy_offline(path, self.log)
                    self.log('OK：' + str(exe))
                else:
                    # standard official installer
                    name, _ = find_wine()
                    if not name:
                        raise RuntimeError('未安装 Wine。请先安装 wine64 / winetricks')
                    subprocess.run(['wineboot', '-u'], env=wine_env(), stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, timeout=180)
                    self.log('运行官方安装器，请在弹出的 Wine 窗口完成安装…')
                    r = subprocess.run([name, path], env=wine_env())
                    self.log('安装器退出码：%s' % r.returncode)
                    exe = scan_installed()
                    if exe:
                        save_marker(exe, 'official-installer')
                        self.log('OK：' + str(exe))
                    else:
                        self.log('未检测到已安装的豆包客户端；若安装器崩溃，请改用「离线包一键部署」')
            except Exception as e:
                self.log('失败：' + str(e))
            finally:
                GLib.idle_add(self._job_done)

        threading.Thread(target=work, daemon=True).start()

    def _job_done(self):
        self.busy = False
        self.refresh()
        for b in (self.btn_install, self.btn_deploy, self.btn_recheck):
            b.set_sensitive(True)
        m = load_marker()
        self.btn_launch.set_sensitive(bool(m and Path(m['exe']).exists()))
        return False


def main():
    args = sys.argv[1:]
    if '--status' in args:
        m = load_marker()
        print('wine=%s version=%s prefix=%s client=%s' % (shutil.which('wine64') or shutil.which('wine') or '', wine_version(), PREFIX, (m or {}).get('exe', '')))
        return 0
    if '--launch' in args:
        ok, msg = launch_client()
        print(msg)
        if not ok and not (os.environ.get('DISPLAY') or os.environ.get('WAYLAND_DISPLAY')):
            return 2
        return 0 if ok else 2
    if '--deploy' in args:
        idx = args.index('--deploy')
        if idx + 1 >= len(args):
            print('用法：doubao-wine --deploy /path/to/offline.exe')
            return 2
        try:
            exe = deploy_offline(args[idx + 1], lambda s: print(s, flush=True))
            print('已部署：', exe)
            return 0
        except Exception as e:
            print('部署失败：', e, file=sys.stderr)
            return 1
    if '--web' in args:
        return 0 if open_web_sync() else 2
    win = WineWindow()
    win.connect('destroy', Gtk.main_quit)
    win.show_all()
    Gtk.main()
    return 0


if __name__ == '__main__':
    sys.exit(main())