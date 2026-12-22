#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
VER=$(grep -m1 '^version' Cargo.toml | sed -E 's/.*"([^"]+)".*/\1/')
BIN=target/release/deepseek-harness-native
[ -x "$BIN" ] || { echo "请先 cargo build --release --offline"; exit 1; }
APPDIR=$(mktemp -d /tmp/dsh-appdir.XXXXXX); trap 'rm -rf "$APPDIR"' EXIT
mkdir -p "$APPDIR/usr/bin" "$APPDIR/usr/share/applications" "$APPDIR/usr/share/icons/hicolor/256x256/apps" "$APPDIR/usr/share/deepseek-harness-native"
install -m755 "$BIN" "$APPDIR/usr/bin/deepseek-harness-native"
install -m644 assets/icon.png "$APPDIR/deepseek-harness-native.png"
install -m644 assets/icon.png "$APPDIR/usr/share/icons/hicolor/256x256/apps/deepseek-harness-native.png"
install -m644 assets/icon.png assets/brand.png assets/brand.svg "$APPDIR/usr/share/deepseek-harness-native/"
cat > "$APPDIR/deepseek-harness-native.desktop" <<'DESK'
[Desktop Entry]
Type=Application
Name=DeepSeek Harness Desktop
Exec=deepseek-harness-native %U
Icon=deepseek-harness-native
Terminal=false
Categories=Development;Utility;Network;
DESK
cp "$APPDIR/deepseek-harness-native.desktop" "$APPDIR/usr/share/applications/"
cat > "$APPDIR/AppRun" <<'RUN'
#!/bin/sh
HERE="$(dirname "$(readlink -f "$0")")"
exec "$HERE/usr/bin/deepseek-harness-native" "$@"
RUN
chmod +x "$APPDIR/AppRun"; mkdir -p dist
TOOL="${APPIMAGETOOL:-/home/user/.local/lib/squashfs-root/AppRun}"
ARCH=x86_64 "$TOOL" "$APPDIR" "$(pwd)/dist/deepseek-harness-native_${VER}_x86_64.AppImage"
chmod +x "dist/deepseek-harness-native_${VER}_x86_64.AppImage"
