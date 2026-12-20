#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "$0")" && pwd)"; OUT="${1:-$ROOT/dist}"; VER="1.0.0"; PKG="image-viewer-native"
BIN="$ROOT/target/release/$PKG"; [ -x "$BIN" ] || { echo "请先 cargo build --release --offline"; exit 1; }
STAGE="$(mktemp -d /tmp/iv-deb.XXXXXX)"; trap 'rm -rf "$STAGE"' EXIT
mkdir -p "$OUT" "$STAGE/DEBIAN" "$STAGE/usr/bin" "$STAGE/usr/share/applications" "$STAGE/usr/share/icons/hicolor/512x512/apps" "$STAGE/usr/share/doc/$PKG"
install -m 755 "$BIN" "$STAGE/usr/bin/$PKG"; cp "$ROOT/assets/icon.png" "$STAGE/usr/share/icons/hicolor/512x512/apps/$PKG.png"
cat > "$STAGE/usr/share/applications/$PKG.desktop" <<'DESK'
[Desktop Entry]
Type=Application
Name=看图王
Name[zh_CN]=看图王
Name[en]=Image Viewer
GenericName=图片浏览器
Comment=纯 Rust + GTK3 原生看图软件：缩放、旋转、翻转、上一张/下一张、幻灯片、文件夹列表
Exec=/usr/bin/image-viewer-native %F
Icon=image-viewer-native
Terminal=false
Categories=Graphics;Viewer;
MimeType=image/png;image/jpeg;image/webp;image/bmp;image/gif;image/tiff;image/x-icon;
Keywords=image;viewer;photo;看图;图片;壁纸;
StartupWMClass=image-viewer-native
DESK
cat > "$STAGE/usr/share/doc/$PKG/README.md" <<'DOC'
# 看图王（Rust 原生版）v1.0.0

纯 **Rust + GTK3 + GDK-Pixbuf** 图片浏览器，不含 Electron / WebView / Python。

功能：
- 支持 PNG / JPG / JPEG / WebP / BMP / GIF / TIFF / ICO / TGA / PPM 等常见格式（由 GDK-Pixbuf 解码，自动按 EXIF 方向校正）。
- 工具栏：打开图片、打开文件夹、上一张/下一张、放大/缩小、适应窗口、1:1、左旋/右旋、水平/垂直翻转、幻灯片（2 秒自动播放）。
- 左侧文件夹图片列表可点击切换；底部状态栏显示文件名、原始分辨率、文件大小、第几张/共几张。
- 滚轮缩放、滚轮/滚动条平移；键盘快捷键：←/→ 或 PageUp/PageDown 切换，+/- 缩放，0 适应窗口，1 实际大小，Esc 停止幻灯片。
- 命令行可带图片或文件夹参数：`image-viewer-native 图片路径`；`--version` 输出版本。

安装：`sudo apt install -y ./image-viewer-native_1.0.0_amd64.deb`。
DOC
SIZE_KB="$(du -sk "$STAGE/usr" | awk '{print $1}')"
cat > "$STAGE/DEBIAN/control" <<EOF2
Package: $PKG
Version: $VER
Section: graphics
Priority: optional
Architecture: amd64
Installed-Size: $SIZE_KB
Depends: libgtk-3-0 | libgtk-3-0t64, fonts-noto-cjk
Maintainer: Local Build <build@localhost>
Description: 看图王（Linux 纯 Rust 原生重写）
 纯 Rust + GTK3 图片浏览器：缩放、旋转、翻转、幻灯片、文件夹缩略导航，支持常见图片格式。
EOF2
cat > "$STAGE/DEBIAN/postinst" <<'POST'
#!/bin/sh
set -e
command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database -q /usr/share/applications >/dev/null 2>&1 || true
exit 0
POST
chmod 755 "$STAGE/DEBIAN/postinst"
DEB="$OUT/${PKG}_${VER}_amd64.deb"; dpkg-deb --build --root-owner-group "$STAGE" "$DEB" >/dev/null; echo "$DEB"; ls -lh "$DEB"
