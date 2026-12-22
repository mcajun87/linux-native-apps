#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
VER=$(grep -m1 '^version' Cargo.toml | sed -E 's/.*"([^"]+)".*/\1/')
BIN=target/release/traffic-monitor-native
[ -x "$BIN" ] || { echo "请先 cargo build --release --offline"; exit 1; }
APPDIR=$(mktemp -d /tmp/tm-appdir.XXXXXX); trap 'rm -rf "$APPDIR"' EXIT
mkdir -p "$APPDIR/usr/bin" "$APPDIR/usr/share/applications" "$APPDIR/usr/share/icons/hicolor/512x512/apps" "$APPDIR/usr/share/traffic-monitor-native"
install -m755 "$BIN" "$APPDIR/usr/bin/traffic-monitor-native"
cp -r assets/skins "$APPDIR/usr/share/traffic-monitor-native/skins"
install -m644 assets/icon.png "$APPDIR/traffic-monitor-native.png"
install -m644 assets/icon.png "$APPDIR/usr/share/icons/hicolor/512x512/apps/traffic-monitor-native.png"
cat > "$APPDIR/traffic-monitor-native.desktop" <<'DESK'
[Desktop Entry]
Type=Application
Name=流量监控
Exec=traffic-monitor-native
Icon=traffic-monitor-native
Terminal=false
Categories=System;Monitor;
DESK
cp "$APPDIR/traffic-monitor-native.desktop" "$APPDIR/usr/share/applications/"
cat > "$APPDIR/AppRun" <<'RUN'
#!/bin/sh
HERE="$(dirname "$(readlink -f "$0")")"
exec "$HERE/usr/bin/traffic-monitor-native" "$@"
RUN
chmod +x "$APPDIR/AppRun"; mkdir -p dist
TOOL="${APPIMAGETOOL:-/home/user/.local/lib/squashfs-root/AppRun}"
ARCH=x86_64 "$TOOL" "$APPDIR" "$(pwd)/dist/traffic-monitor-native_${VER}_x86_64.AppImage"
chmod +x "dist/traffic-monitor-native_${VER}_x86_64.AppImage"; echo "dist/traffic-monitor-native_${VER}_x86_64.AppImage"
