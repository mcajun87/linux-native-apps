#!/usr/bin/env bash
# 构建独立软件「豆包官方 Windows 版（Wine）」3.0.0 deb（纯 Rust + GTK3）
set -euo pipefail
ROOT="$(cd "$(dirname "$0")" && pwd)"
OUT="${1:-$ROOT/dist}"
VER="3.0.0"
BIN="$ROOT/target/release/doubao-official-wine"
[ -x "$BIN" ] || { echo "找不到 target/release/doubao-official-wine，请先 cargo build --release --offline"; exit 1; }
STAGE="$(mktemp -d /tmp/doubao-wine-deb.XXXXXX)"
trap 'rm -rf "$STAGE"' EXIT
mkdir -p "$OUT" "$STAGE/DEBIAN" "$STAGE/usr/bin" "$STAGE/usr/share/applications" \
  "$STAGE/usr/share/icons/hicolor/512x512/apps" "$STAGE/usr/share/icons/hicolor/256x256/apps" \
  "$STAGE/usr/share/doc/doubao-official-wine"
install -m 755 "$BIN" "$STAGE/usr/bin/doubao-official-wine"
strip --strip-unneeded "$STAGE/usr/bin/doubao-official-wine" 2>/dev/null || true
cat > "$STAGE/usr/share/applications/doubao-official-wine.desktop" <<'DESK'
[Desktop Entry]
Type=Application
Name=豆包官方 Windows 版（Wine）
Name[zh_CN]=豆包官方 Windows 版（Wine）
Name[en]=Doubao Official Windows (Wine)
GenericName=Wine 官方 Windows 客户端
Comment=独立软件：用 Wine 运行豆包官方 Windows 客户端（不内嵌网页）
Exec=/usr/bin/doubao-official-wine %U
Icon=doubao-official-wine
Terminal=false
Categories=Network;Chat;Utility;
Keywords=Doubao;豆包;Wine;Windows;官方客户端;
StartupWMClass=doubao-official-wine
DESK
cp "$ROOT/assets/icon.png" "$STAGE/usr/share/icons/hicolor/512x512/apps/doubao-official-wine.png"
cp "$ROOT/assets/icon-256.png" "$STAGE/usr/share/icons/hicolor/256x256/apps/doubao-official-wine.png"
cat > "$STAGE/usr/share/doc/doubao-official-wine/README.md" <<'DOC'
# 豆包官方 Windows 版（Wine）v3.0.0 — 独立软件

本软件与「豆包电脑版（Linux 原生 Rust）」、豆包网页版**完全分开**：
- 它只做一件事：用 Wine 运行真正的豆包官方 Windows 客户端，并管理独立的 Wine 前缀 `~/.local/share/doubao-wine/prefix`。
- 它**不内嵌网页**、不启动浏览器同步窗口、不包含任何 Python / WebKit。
- 全部用 Rust + GTK3 编写（含 tar / zstd 解码器，不依赖系统 zstd 命令行）。

## 功能
- 状态检测：Wine 版本、Wine 前缀、官方客户端（优先 `DoubaoWork.exe`，其次 `Doubao.exe`）、解包工具。
- **离线包一键部署**：选择官方离线 `.exe`（如 `D:\LeStoreDownload\doubao_*_store_*.exe`，约 830MB），
  纯 Rust 扫描其中内嵌的 zstd 载荷（magic `28 b5 2f fd`，最多 16 个候选，头部校验 `ustar`），
  流式解包到 `~/.local/share/doubao-wine/prefix/drive_c/DoubaoOfficial`，写入 `client.json`。
- **运行官方安装器（.exe）**：走 Wine 标准安装流程（可能受 Wine 版本影响，如 Wine 6 下安装器 0xc06d007e 崩溃；崩溃时用离线一键部署）。
- **启动官方 Windows 客户端**：`wine64 Z:\...\DoubaoWork.exe --no-sandbox --disable-gpu`，独立会话。
- **复制安装 Wine 命令**、**打开官方下载页（系统浏览器，非内嵌）**。
- 命令行：`doubao-official-wine --status | --deploy <exe> | --launch | --version`。

## 与 Windows 原版的关系
本软件运行的是官方 Windows 客户端本体，但外层是 Wine；能否正常登录、渲染、被官方网页识别为在线「本地电脑」，
取决于 Wine 版本（建议较新的 Wine 9/10/11）、显卡驱动与官方客户端行为，**不能保证与 Windows 原版完全一致**。

## 运行环境
依赖：`libgtk-3-0 | libgtk-3-0t64`、`xdg-utils`、`fonts-noto-cjk`；推荐：`wine64 | wine`、`winetricks`。
安装 Wine：`sudo apt install wine64 winetricks`（Arch：`sudo pacman -S wine winetricks`）。
启动：应用菜单「豆包官方 Windows 版（Wine）」，或终端 `doubao-official-wine`。
DOC
SIZE_KB="$(du -sk "$STAGE/usr" | awk '{print $1}')"
cat > "$STAGE/DEBIAN/control" <<EOF
Package: doubao-official-wine
Version: $VER
Section: office
Priority: optional
Architecture: amd64
Installed-Size: $SIZE_KB
Depends: libgtk-3-0 | libgtk-3-0t64, xdg-utils, fonts-noto-cjk
Recommends: wine64 | wine, winetricks
Suggests: desktop-file-utils
Maintainer: Local Build <build@localhost>
Description: 豆包官方 Windows 版（Wine）—— 独立软件
 独立软件：用 Wine 运行豆包官方 Windows 客户端，管理独立 Wine 前缀，纯 Rust 离线解包官方安装包；不内嵌网页，与豆包电脑版（Linux 原生）分开安装。
EOF
cat > "$STAGE/DEBIAN/postinst" <<'POST'
#!/bin/sh
set -e
command -v fc-cache >/dev/null 2>&1 && fc-cache -f >/dev/null 2>&1 || true
command -v gtk-update-icon-cache >/dev/null 2>&1 && gtk-update-icon-cache -q -t -f /usr/share/icons/hicolor >/dev/null 2>&1 || true
command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database -q /usr/share/applications >/dev/null 2>&1 || true
exit 0
POST
chmod 755 "$STAGE/DEBIAN/postinst"
DEB="$OUT/doubao-official-wine_${VER}_amd64.deb"
dpkg-deb --build --root-owner-group "$STAGE" "$DEB" >/dev/null
echo "$DEB"
ls -lh "$DEB"
