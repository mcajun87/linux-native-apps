#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "$0")" && pwd)"; OUT="${1:-$ROOT/dist}"; VER="6.1.1"; PKG="deepseek-harness-native"
BIN="$ROOT/target/release/$PKG"; [ -x "$BIN" ] || { echo "请先 cargo build --release --offline"; exit 1; }
STAGE="$(mktemp -d /tmp/dsh-deb.XXXXXX)"; trap 'rm -rf "$STAGE"' EXIT
mkdir -p "$OUT" "$STAGE/DEBIAN" "$STAGE/usr/bin" "$STAGE/usr/share/applications" "$STAGE/usr/share/icons/hicolor/512x512/apps" "$STAGE/usr/share/doc/$PKG" "$STAGE/usr/share/deepseek-harness-native"
install -m 755 "$BIN" "$STAGE/usr/bin/$PKG"; strip --strip-unneeded "$STAGE/usr/bin/$PKG" 2>/dev/null || true
cp "$ROOT/assets/icon.png" "$STAGE/usr/share/icons/hicolor/512x512/apps/$PKG.png"
cp "$ROOT/assets/icon.png" "$ROOT/assets/brand.png" "$ROOT/assets/brand.svg" "$STAGE/usr/share/deepseek-harness-native/"
cp "$ROOT/README.md" "$STAGE/usr/share/doc/$PKG/README.md"
cp "$ROOT/使用说明.md" "$STAGE/usr/share/doc/$PKG/使用说明.md"
cat > "$STAGE/usr/share/applications/$PKG.desktop" <<'DESK'
[Desktop Entry]
Type=Application
Name=DeepSeek Harness Desktop（Linux 原生）
Name[zh_CN]=DeepSeek Harness Desktop（Linux 原生）
Name[en]=DeepSeek Harness Desktop Native
GenericName=AI Agent Harness
Comment=纯 Rust + GTK3 原生客户端：官方浅色界面 + Fusion 多模型协作，DeepSeek API / dsh headless，插件/任务/记忆
Exec=/usr/bin/deepseek-harness-native %U
Icon=deepseek-harness-native
Terminal=false
Categories=Development;Utility;Network;
Keywords=DeepSeek;Harness;dsh;AI;Agent;Chat;
StartupWMClass=deepseek-harness-native
DESK
SIZE_KB="$(du -sk "$STAGE/usr" | awk '{print $1}')"
cat > "$STAGE/DEBIAN/control" <<EOF
Package: $PKG
Version: $VER
Section: devel
Priority: optional
Architecture: amd64
Installed-Size: $SIZE_KB
Depends: libgtk-3-0 | libgtk-3-0t64, libc6, xdg-utils, fonts-noto-cjk
Recommends: nodejs, npm
Maintainer: Local Build <build@localhost>
Description: DeepSeek Harness Desktop Linux 原生版 v6.1.1（仅 Ubuntu 端，待补齐 Windows/Android/iOS）（纯 Rust + GTK3）
 依据官方 deepseek-ai/deepseek-harness 桌面端浅色界面重写的原生 GTK3 客户端：
 插件、自动化任务、上下文洞察、技能中枢、记忆系统与 Fusion 多模型协作；直连 DeepSeek API 或调用官方 dsh headless；
 不使用 Electron/Tauri/WebView，不加载网页。
EOF
cat > "$STAGE/DEBIAN/postinst" <<'POST'
#!/bin/sh
set -e
if command -v gtk-update-icon-cache >/dev/null 2>&1; then gtk-update-icon-cache -q -t -f /usr/share/icons/hicolor >/dev/null 2>&1 || true; fi
if command -v update-desktop-database >/dev/null 2>&1; then update-desktop-database -q /usr/share/applications >/dev/null 2>&1 || true; fi
exit 0
POST
cat > "$STAGE/DEBIAN/postrm" <<'POST'
#!/bin/sh
set -e
if command -v gtk-update-icon-cache >/dev/null 2>&1; then gtk-update-icon-cache -q -t -f /usr/share/icons/hicolor >/dev/null 2>&1 || true; fi
exit 0
POST
chmod 755 "$STAGE/DEBIAN/postinst" "$STAGE/DEBIAN/postrm"
DEB="$OUT/${PKG}_${VER}_amd64.deb"; dpkg-deb --build --root-owner-group "$STAGE" "$DEB" >/dev/null; echo "$DEB"; ls -lh "$DEB"