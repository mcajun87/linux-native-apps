#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "$0")" && pwd)"; OUT="${1:-$ROOT/dist}"; VER="1.0.0"; PKG="openhands-native"
BIN="$ROOT/target/release/$PKG"; [ -x "$BIN" ] || { echo "请先 cargo build --release --offline"; exit 1; }
STAGE="$(mktemp -d /tmp/oh-deb.XXXXXX)"; trap 'rm -rf "$STAGE"' EXIT
mkdir -p "$OUT" "$STAGE/DEBIAN" "$STAGE/usr/bin" "$STAGE/usr/share/applications" "$STAGE/usr/share/icons/hicolor/512x512/apps" "$STAGE/usr/share/doc/$PKG"
install -m 755 "$BIN" "$STAGE/usr/bin/$PKG"; strip --strip-unneeded "$STAGE/usr/bin/$PKG" 2>/dev/null || true
cp "$ROOT/assets/icon.png" "$STAGE/usr/share/icons/hicolor/512x512/apps/$PKG.png"
cp "$ROOT/README.md" "$STAGE/usr/share/doc/$PKG/README.md"
cat > "$STAGE/usr/share/applications/$PKG.desktop" <<'DESK'
[Desktop Entry]
Type=Application
Name=OpenHands Agent Canvas（Linux 原生）
Name[zh_CN]=OpenHands Agent Canvas（Linux 原生）
Name[en]=OpenHands Agent Canvas Native
GenericName=Coding Agents & Automations
Comment=纯 Rust + GTK3 原生版：深色侧栏、会话、Automations、Customize、模型与后端设置
Exec=/usr/bin/openhands-native %U
Icon=openhands-native
Terminal=false
Categories=Development;Utility;Network;
Keywords=OpenHands;Agent;Canvas;Automations;AI;Coding;
StartupWMClass=openhands-native
DESK
SIZE_KB="$(du -sk "$STAGE/usr" | awk '{print $1}')"
cat > "$STAGE/DEBIAN/control" <<CTL
Package: $PKG
Version: $VER
Section: devel
Priority: optional
Architecture: amd64
Installed-Size: $SIZE_KB
Depends: libgtk-3-0 | libgtk-3-0t64, libc6, xdg-utils, fonts-noto-cjk
Maintainer: Local Build <build@localhost>
Description: OpenHands Agent Canvas Linux 原生版 v1.0.0（纯 Rust + GTK3）
 依据 OpenHands/OpenHands 源码与 README 界面重写：深色侧栏（New Chat/Customize/Automate/
 会话/Local）、Automations（Active/Inactive/模板/Run/Edit/Delete）、对话、Customize
 （Agents/Backends/模型）与可配置 OpenAI 兼容模型；不使用 Electron/WebView。
CTL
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
