#!/usr/bin/env bash
# 构建豆包 Linux 原生桌面客户端 2.0.0 deb（Rust + GTK3，非 Electron / 非 WebView）
set -euo pipefail
ROOT="$(cd "$(dirname "$0")" && pwd)"
OUT="${1:-$ROOT/dist}"
VER="2.1.1"
BIN="$ROOT/target/release/doubao-desktop"
[ -x "$BIN" ] || BIN="$ROOT/target/debug/doubao-desktop"
[ -x "$BIN" ] || { echo "找不到已编译的 doubao-desktop，请先 cargo build --release --offline"; exit 1; }
STAGE="$(mktemp -d /tmp/doubao-deb.XXXXXX)"
trap 'rm -rf "$STAGE"' EXIT

mkdir -p "$OUT" "$STAGE/DEBIAN" "$STAGE/usr/bin" "$STAGE/usr/lib/doubao-desktop/src" \
  "$STAGE/usr/share/applications" "$STAGE/usr/share/icons/hicolor/512x512/apps" \
  "$STAGE/usr/share/icons/hicolor/256x256/apps" "$STAGE/usr/share/fonts/opentype/source-han-sans-cn" \
  "$STAGE/usr/share/doc/doubao-desktop"

install -m 755 "$BIN" "$STAGE/usr/bin/doubao-desktop"
strip --strip-unneeded "$STAGE/usr/bin/doubao-desktop" 2>/dev/null || true
install -m 644 "$ROOT/src/worker.py" "$STAGE/usr/lib/doubao-desktop/src/worker.py"
install -m 755 "$ROOT/src/doubao_account_sync.py" "$STAGE/usr/lib/doubao-desktop/src/doubao_account_sync.py"
cat > "$STAGE/usr/bin/doubao-account-sync" <<'WRAP'
#!/bin/sh
exec /usr/bin/python3 /usr/lib/doubao-desktop/src/doubao_account_sync.py "$@"
WRAP
chmod 755 "$STAGE/usr/bin/doubao-account-sync"
cp -a "$ROOT/vendor" "$STAGE/usr/lib/doubao-desktop/vendor"
find "$STAGE/usr/lib/doubao-desktop/vendor" -name '__pycache__' -type d -prune -exec rm -rf {} +
cp "$ROOT/assets/doubao-desktop.desktop" "$STAGE/usr/share/applications/doubao-desktop.desktop"
cp "$ROOT/assets/icon.png" "$STAGE/usr/share/icons/hicolor/512x512/apps/doubao-desktop.png"
cp "$ROOT/assets/icon-256.png" "$STAGE/usr/share/icons/hicolor/256x256/apps/doubao-desktop.png"
cp "$ROOT/assets/fonts/SourceHanSansCN-Bold.otf" "$STAGE/usr/share/fonts/opentype/source-han-sans-cn/"
cp "$ROOT/assets/fonts/SourceHanSansCN-Regular.otf" "$STAGE/usr/share/fonts/opentype/source-han-sans-cn/"
chmod 644 "$STAGE/usr/share/fonts/opentype/source-han-sans-cn/"*.otf

cat > "$STAGE/usr/share/doc/doubao-desktop/README.md" <<'DOC'
# 豆包 电脑版 · Linux 原生桌面客户端 v2.1.1

用 Rust + GTK3 编写的原生 Linux 桌面软件（不是网页壳，不使用 Electron / Tauri / WebView），
界面照 Windows 端豆包桌面客户端（工作模式）布局还原。

## 已实现（全部原生）
- 无边框标题栏（拖拽移动、双击最大化、最小化/最大化/关闭），左侧豆包工作菜单、项目区、最近任务、账号菜单。
- 主区：欢迎页 6 张推荐卡、任务线程卡片、API 对话页、云端工作台原生说明页。
- 底部输入区：附件、工作模式、本地电脑运行、项目、技能·插件、更多、模型选择器（19 个模型、倍率、推理强度、上下文窗口）、发送/停止。
- 右侧「对话产物」面板：进度、产物列表（打开/复制路径）、技能快捷项、最近任务。
- 设置弹窗 10 页签：账号/订阅/通用/插件/外观/通知/工作模式/快捷键/数据/关于；支持搜索过滤、浅色/深色主题、开机自启、API 配置、默认输出目录、清空历史。
- 本地工作任务（真实执行，无需登录）：Word / PPT / Excel / Markdown 生成、文件夹整理（移动前必须确认）、
  Makefile/CMake/Cargo/Go/npm 项目识别与编译、终端命令（先确认后执行）；路径为本机真实路径。
- 原生 API 对话：通过原生 HTTPS（ureq + rustls，系统根证书）调用火山方舟或任意 OpenAI 兼容 /chat/completions 接口，
  API Key 只保存在本机 ~/.config/doubao-desktop/state.json。

## 账号与多端同步（2.1.1 新增，经用户确认启用官方组件）
- 账号菜单 →「登录豆包账号」→「打开官方账号同步」，或左侧「工作台」→「打开官方账号同步」。
- 该窗口调用系统 WebKit2GTK 内嵌豆包官方网页工作台（https://www.doubao.com/chat/），使用持久化登录态，支持扫码/手机号登录，登录后云端对话与手机端同步。
- 官方组件只用于账号/云端同步；本地任务（Word/PPT/Excel、整理、终端等）仍由 Rust+GTK3 原生引擎在本机执行。
- 依赖：python3-gi、gir1.2-gtk-3.0、gir1.2-webkit2-4.0（Ubuntu 22.04 可直接 apt 安装）。若系统缺少 WebKit2GTK，请执行：
  sudo apt install -y gir1.2-webkit2-4.0 libwebkit2gtk-4.0-37
模型面板中的 19 个模型与倍率为界面偏好选项；本地任务由本机 Python 引擎完成，不调用云端大模型。

## 运行环境
Ubuntu 22.04 / 24.04（或 Debian 12+ 等 GTK3 桌面发行版），依赖：libgtk-3-0、python3、xdg-utils、fonts-noto-cjk；
可选 libnotify-bin（桌面通知）。启动：应用菜单搜索「豆包」，或终端执行 doubao-desktop。

配置目录：~/.config/doubao-desktop/state.json；默认输出：~/Documents/豆包工作任务/。
DOC

SIZE_KB="$(du -sk "$STAGE/usr" | awk '{print $1}')"
cat > "$STAGE/DEBIAN/control" <<EOF
Package: doubao-desktop
Version: $VER
Section: office
Priority: optional
Architecture: amd64
Installed-Size: $SIZE_KB
Depends: python3, libgtk-3-0 | libgtk-3-0t64, xdg-utils, fonts-noto-cjk, python3-gi, gir1.2-gtk-3.0, gir1.2-webkit2-4.0 | gir1.2-webkit2-4.1
Recommends: libnotify-bin, desktop-file-utils
Maintainer: Local Build <build@localhost>
Description: 豆包 Linux 原生桌面客户端（Rust + GTK3，非网页壳）
 照 Windows 端豆包桌面客户端界面重写的原生 GTK3 应用，内置本地工作任务引擎与原生 API 对话。
EOF
cat > "$STAGE/DEBIAN/postinst" <<'DOC'
#!/bin/sh
set -e
command -v fc-cache >/dev/null 2>&1 && fc-cache -f >/dev/null 2>&1 || true
command -v gtk-update-icon-cache >/dev/null 2>&1 && gtk-update-icon-cache -q -t -f /usr/share/icons/hicolor >/dev/null 2>&1 || true
command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database -q /usr/share/applications >/dev/null 2>&1 || true
exit 0
DOC
chmod 755 "$STAGE/DEBIAN/postinst"

DEB="$OUT/doubao-desktop_${VER}_amd64.deb"
dpkg-deb --build --root-owner-group "$STAGE" "$DEB" >/dev/null
echo "$DEB"
ls -lh "$DEB"