#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "$0")" && pwd)"; OUT="${1:-$ROOT/dist}"; VER="1.3.1"; PKG="aivideo-forge-native"
BIN="$ROOT/target/release/$PKG"; [ -x "$BIN" ] || { echo "请先 cargo build --release --offline"; exit 1; }
STAGE="$(mktemp -d /tmp/avf-deb.XXXXXX)"; trap 'rm -rf "$STAGE"' EXIT
mkdir -p "$OUT" "$STAGE/DEBIAN" "$STAGE/usr/bin" "$STAGE/usr/share/applications" "$STAGE/usr/share/icons/hicolor/512x512/apps" "$STAGE/usr/share/doc/$PKG"
install -m 755 "$BIN" "$STAGE/usr/bin/$PKG"
cp "$ROOT/assets/app-icon.png" "$STAGE/usr/share/icons/hicolor/512x512/apps/$PKG.png"
cat > "$STAGE/usr/share/applications/$PKG.desktop" <<'DESK'
[Desktop Entry]
Type=Application
Name=AIVideoForge
Name[zh_CN]=AIVideoForge 视频生成工作台
GenericName=多平台 AI 视频生成工作台
Comment=纯 Rust + GTK3 原生多平台 AI 视频生成工作台（火山方舟/豆包、极客智坊、APIZZZ、快手可灵与自定义平台）
Exec=/usr/bin/aivideo-forge-native
Icon=aivideo-forge-native
Terminal=false
Categories=AudioVideo;Video;Graphics;
Keywords=video;ai;seedance;doubao;视频生成;豆包;
StartupWMClass=aivideo-forge-native
DESK
cp "$ROOT/README.md" "$STAGE/usr/share/doc/$PKG/README.md"
cp "$ROOT/使用说明.md" "$STAGE/usr/share/doc/$PKG/使用说明.md"
SIZE_KB="$(du -sk "$STAGE/usr" | awk '{print $1}')"
cat > "$STAGE/DEBIAN/control" <<EOF2
Package: $PKG
Version: $VER
Section: graphics
Priority: optional
Architecture: amd64
Installed-Size: $SIZE_KB
Depends: libgtk-3-0 | libgtk-3-0t64, fonts-noto-cjk, xdg-utils
Maintainer: Local Build <build@localhost>
Description: AIVideoForge 原生版（Linux 纯 Rust 重写，GTK3/Cairo）
 多平台 AI 视频生成工作台：视频生成、任务管理、配置与模型；支持 Seedance/火山方舟、极客智坊、APIZZZ、快手可灵及自定义平台。
EOF2
cat > "$STAGE/DEBIAN/postinst" <<'POST'
#!/bin/sh
set -e
command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database -q /usr/share/applications >/dev/null 2>&1 || true
exit 0
POST
chmod 755 "$STAGE/DEBIAN/postinst"
DEB="$OUT/${PKG}_${VER}_amd64.deb"; dpkg-deb --build --root-owner-group "$STAGE" "$DEB" >/dev/null; echo "$DEB"; ls -lh "$DEB"
