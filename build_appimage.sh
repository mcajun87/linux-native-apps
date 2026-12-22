#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
VER=$(grep -m1 '^version' Cargo.toml | sed -E 's/.*"([^"]+)".*/\1/')
BIN=target/release/doubao-web
[ -x "$BIN" ] || { echo "请先 cargo build --release --offline"; exit 1; }
APPDIR=$(mktemp -d /tmp/doubao-web-appdir.XXXXXX)
trap 'rm -rf "$APPDIR"' EXIT
mkdir -p "$APPDIR/usr/bin" "$APPDIR/usr/share/applications" "$APPDIR/usr/share/icons/hicolor/256x256/apps"
install -m755 "$BIN" "$APPDIR/usr/bin/doubao-web"
install -m644 assets/icon-256.png "$APPDIR/doubao-web.png"
install -m644 assets/icon-256.png "$APPDIR/usr/share/icons/hicolor/256x256/apps/doubao-web.png"
cat > "$APPDIR/doubao-web.desktop" <<'DESK'
[Desktop Entry]
Type=Application
Name=豆包网页版
Exec=doubao-web
Icon=doubao-web
Terminal=false
Categories=Network;Office;
DESK
cp "$APPDIR/doubao-web.desktop" "$APPDIR/usr/share/applications/"
cat > "$APPDIR/AppRun" <<'RUN'
#!/bin/sh
HERE="$(dirname "$(readlink -f "$0")")"
exec "$HERE/usr/bin/doubao-web" "$@"
RUN
chmod +x "$APPDIR/AppRun"
mkdir -p dist
TOOL="${APPIMAGETOOL:-/home/user/.local/lib/squashfs-root/AppRun}"
ARCH=x86_64 "$TOOL" "$APPDIR" "$(pwd)/dist/doubao-web_${VER}_x86_64.AppImage"
chmod +x "dist/doubao-web_${VER}_x86_64.AppImage"
echo "dist/doubao-web_${VER}_x86_64.AppImage"
