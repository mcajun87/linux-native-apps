#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
VER=$(grep -m1 '^version' Cargo.toml | sed -E 's/.*"([^"]+)".*/\1/')
BIN=target/release/odin-assistant
[ -x "$BIN" ] || { echo "请先 cargo build --release --offline"; exit 1; }
APPDIR=$(mktemp -d /tmp/odin-appdir.XXXXXX); trap 'rm -rf "$APPDIR"' EXIT
mkdir -p "$APPDIR/usr/bin" "$APPDIR/usr/share/applications" "$APPDIR/usr/share/icons/hicolor/512x512/apps"
install -m755 "$BIN" "$APPDIR/usr/bin/odin-assistant"
install -m644 assets/icon.png "$APPDIR/odin-assistant.png"
install -m644 assets/icon.png "$APPDIR/usr/share/icons/hicolor/512x512/apps/odin-assistant.png"
cat > "$APPDIR/odin-assistant.desktop" <<'DESK'
[Desktop Entry]
Type=Application
Name=搞机助手
Exec=odin-assistant
Icon=odin-assistant
Terminal=false
Categories=System;Utility;Development;
DESK
cp "$APPDIR/odin-assistant.desktop" "$APPDIR/usr/share/applications/"
cat > "$APPDIR/AppRun" <<'RUN'
#!/bin/sh
HERE="$(dirname "$(readlink -f "$0")")"
exec "$HERE/usr/bin/odin-assistant" "$@"
RUN
chmod +x "$APPDIR/AppRun"; mkdir -p dist
TOOL="${APPIMAGETOOL:-/home/user/.local/lib/squashfs-root/AppRun}"
ARCH=x86_64 "$TOOL" "$APPDIR" "$(pwd)/dist/odin-assistant_${VER}_x86_64.AppImage" >/dev/null 2>&1
chmod +x "dist/odin-assistant_${VER}_x86_64.AppImage"; echo "dist/odin-assistant_${VER}_x86_64.AppImage"
