#!/usr/bin/env bash
# 构建豆包 Linux 原生桌面客户端 2.2.0 deb（Rust + GTK3，非 Electron；账号同步可选 A 网页内嵌 / B Wine 官方客户端）
set -euo pipefail
ROOT="$(cd "$(dirname "$0")" && pwd)"
OUT="${1:-$ROOT/dist}"
VER="2.2.0"
BIN="$ROOT/target/release/doubao-desktop"
[ -x "$BIN" ] || BIN="$ROOT/target/debug/doubao-desktop"
[ -x "$BIN" ] || { echo "找不到已编译的 doubao-desktop，请先 cargo build --release --offline"; exit 1; }
STAGE="$(mktemp -d /tmp/doubao-deb.XXXXXX)"
trap 'rm -rf "$STAGE"' EXIT

mkdir -p "$OUT" "$STAGE/DEBIAN" "$STAGE/usr/bin" "$STAGE/usr/lib/doubao-desktop/src" \
  "$STAGE/usr/share/applications" "$STAGE/usr/share/icons/hicolor/512x512/apps" \
  "$STAGE/usr/share/icons/hicolor/256x256/apps" "$STAGE/usr/share/fonts/opentype/doubao-desktop" \
  "$STAGE/usr/share/doc/doubao-desktop"

install -m 755 "$BIN" "$STAGE/usr/bin/doubao-desktop"
strip --strip-unneeded "$STAGE/usr/bin/doubao-desktop" 2>/dev/null || true
install -m 644 "$ROOT/src/worker.py" "$STAGE/usr/lib/doubao-desktop/src/worker.py"
install -m 755 "$ROOT/src/doubao_account_sync.py" "$STAGE/usr/lib/doubao-desktop/src/doubao_account_sync.py"
install -m 755 "$ROOT/src/doubao_wine.py" "$STAGE/usr/lib/doubao-desktop/src/doubao_wine.py"
cat > "$STAGE/usr/bin/doubao-account-sync" <<'WRAP'
#!/bin/sh
exec /usr/bin/python3 /usr/lib/doubao-desktop/src/doubao_account_sync.py "$@"
WRAP
chmod 755 "$STAGE/usr/bin/doubao-account-sync"
cat > "$STAGE/usr/bin/doubao-wine" <<'WRAP2'
#!/bin/sh
exec /usr/bin/python3 /usr/lib/doubao-desktop/src/doubao_wine.py "$@"
WRAP2
chmod 755 "$STAGE/usr/bin/doubao-wine"
cp -a "$ROOT/vendor" "$STAGE/usr/lib/doubao-desktop/vendor"
find "$STAGE/usr/lib/doubao-desktop/vendor" -name '__pycache__' -type d -prune -exec rm -rf {} +
cp "$ROOT/assets/doubao-desktop.desktop" "$STAGE/usr/share/applications/doubao-desktop.desktop"
cp "$ROOT/assets/icon.png" "$STAGE/usr/share/icons/hicolor/512x512/apps/doubao-desktop.png"
cp "$ROOT/assets/icon-256.png" "$STAGE/usr/share/icons/hicolor/256x256/apps/doubao-desktop.png"
cp "$ROOT/assets/fonts/SourceHanSansCN-Bold.otf" "$STAGE/usr/share/fonts/opentype/doubao-desktop/"
cp "$ROOT/assets/fonts/SourceHanSansCN-Regular.otf" "$STAGE/usr/share/fonts/opentype/doubao-desktop/"
chmod 644 "$STAGE/usr/share/fonts/opentype/doubao-desktop/"*.otf

cat > "$STAGE/usr/share/doc/doubao-desktop/README.md" <<'DOC'
# 豆包 电脑版 · Linux 原生桌面客户端 v2.2.0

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

## 账号与多端同步（2.2.0：A 网页内嵌 / B Wine 官方 Windows 客户端，二选一）
2026-12 逐层核查豆包官方离线包（外层 PE → .rsrc zstd → 完整 TAR，约 4700 个成员）：0 个 ELF、0 个 .so/.desktop/AppImage，全部是 Windows PE/DLL；官网下载页也只列 Windows / macOS。结论：目前没有官方 Linux 原生包。
- **A. 内嵌官方网页（轻量，默认推荐）**：账号菜单 →「登录豆包账号」→「A 内嵌官方网页」，或「工作台」页 →「A：内嵌官方网页」。用系统 WebKit2GTK 打开豆包官方工作台（https://www.doubao.com/chat/），持久登录态，支持扫码/手机号登录。依赖：python3-gi、gir1.2-gtk-3.0、gir1.2-webkit2-4.0。
- **B. Wine 运行官方 Windows 客户端（真正的官方客户端，可选）**：账号菜单 →「登录豆包账号」→「B Wine 官方客户端」，或「工作台」页 →「B：Wine 官方客户端」。
  - 助手会先检测 Wine；如尚未安装，点击窗口里的「复制安装 Wine 命令」：
    `sudo apt install wine64 winetricks zstd`（Arch：`sudo pacman -S wine winetricks zstd`）。本软件包不把 Wine 设为强制依赖。
  - 推荐「离线包一键部署」：选择从官网/商店下载的完整离线安装包（如 `D:\LeStoreDownload\doubao_client_*_store_*.exe`，约 830MB），助手自动扫描官方 PE 资源中的 zstd 流，边解压边解出完整 TAR 到独立 Wine 前缀 `~/.local/share/doubao-wine/prefix/drive_c/DoubaoOfficial`，**不需要 7-Zip，不需要联网，也不受官方安装器在 Wine 6 下 0xc06d007e 崩溃影响**。
  - 「运行官方安装器」走标准安装流程；如官方安装器在旧 Wine 下崩溃，请改用上面的离线包一键部署，或升级到较新的 Wine 9/10/11。
  - 注意：Wine 运行官方 Chromium/Electron 客户端在不同 Wine 版本与显卡驱动下兼容性有差异；若启动异常，请用 A 模式或更新 Wine/显卡驱动。
- 两种模式只用于「账号与多端同步」；本地任务（Word/PPT/Excel、整理、终端等）仍由 Rust+GTK3 原生引擎在本机执行，不依赖网页、不依赖 Wine。
- 模型面板中的 19 个模型与倍率为界面偏好选项；本地任务由本机 Python 引擎完成，不调用云端大模型。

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
Suggests: wine64 | wine, winetricks, zstd, libnotify-bin, desktop-file-utils
Maintainer: Local Build <build@localhost>
Description: 豆包 Linux 原生桌面客户端（Rust + GTK3；账号同步可选 A 网页 / B Wine）
 照 Windows 端豆包桌面客户端界面重写的原生 GTK3 应用，内置本地工作任务引擎与原生 API 对话；账号同步可选内嵌官方网页或 Wine 运行官方 Windows 客户端。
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