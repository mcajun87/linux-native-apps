#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"; VER=2.0.1; BIN=target/release/thinkpad-pc-manager-native
[ -x "$BIN" ] || { echo "请先 cargo build --release --offline"; exit 1; }
APPDIR=$(mktemp -d /tmp/tp-appdir.XXXXXX); trap 'rm -rf "$APPDIR"' EXIT
mkdir -p "$APPDIR/usr/bin" "$APPDIR/usr/share/applications" "$APPDIR/usr/share/icons/hicolor/256x256/apps" "$APPDIR/usr/share/fonts/opentype/source-han-sans-cn"
install -m755 "$BIN" "$APPDIR/usr/bin/thinkpad-pc-manager-native"; install -m644 assets/icon-256.png "$APPDIR/thinkpad-pc-manager-native.png"; install -m644 assets/icon-256.png "$APPDIR/usr/share/icons/hicolor/256x256/apps/thinkpad-pc-manager-native.png"; install -m644 assets/fonts/SourceHanSansCN-Bold.otf "$APPDIR/usr/share/fonts/opentype/source-han-sans-cn/"
cat > "$APPDIR/thinkpad-pc-manager-native.desktop" <<'D'
[Desktop Entry]
Type=Application
Name=ThinkPad 电脑管家
Name[en]=ThinkPad PC Manager
Exec=thinkpad-pc-manager-native
Icon=thinkpad-pc-manager-native
Terminal=false
Categories=System;Utility;
D
cp "$APPDIR/thinkpad-pc-manager-native.desktop" "$APPDIR/usr/share/applications/"
cat > "$APPDIR/AppRun" <<'R'
#!/bin/sh
HERE="$(dirname "$(readlink -f "$0")")"
exec "$HERE/usr/bin/thinkpad-pc-manager-native" "$@"
R
chmod +x "$APPDIR/AppRun"; mkdir -p dist
ARCH=x86_64 /home/user/.local/lib/squashfs-root/AppRun "$APPDIR" "$(pwd)/dist/thinkpad-pc-manager-native_${VER}_x86_64.AppImage" >/dev/null 2>&1
chmod +x dist/thinkpad-pc-manager-native_${VER}_x86_64.AppImage
