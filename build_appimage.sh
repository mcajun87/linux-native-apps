#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
VER=$(grep -m1 '^version' Cargo.toml | sed -E 's/.*"([^"]+)".*/\1/')
BIN=target/release/sevenzip-native
[ -x "$BIN" ] || { echo "请先 cargo build --release --offline"; exit 1; }
APPDIR=$(mktemp -d /tmp/7z-appdir.XXXXXX); trap 'rm -rf "$APPDIR"' EXIT
mkdir -p "$APPDIR/usr/bin" "$APPDIR/usr/lib/sevenzip-native" "$APPDIR/usr/share/applications" "$APPDIR/usr/share/icons/hicolor/512x512/apps" "$APPDIR/usr/share/sevenzip-native"
install -m755 "$BIN" "$APPDIR/usr/bin/sevenzip-native"
install -m755 assets/7zz "$APPDIR/usr/lib/sevenzip-native/7zz"
install -m644 assets/icon.png "$APPDIR/sevenzip-native.png"
install -m644 assets/icon.png "$APPDIR/usr/share/icons/hicolor/512x512/apps/sevenzip-native.png"
cp -r assets/icons "$APPDIR/usr/share/sevenzip-native/"
cat > "$APPDIR/sevenzip-native.desktop" <<'DESK'
[Desktop Entry]
Type=Application
Name=7-Zip 文件管理器
Exec=sevenzip-native
Icon=sevenzip-native
Terminal=false
Categories=Utility;FileTools;Archiving;
DESK
cp "$APPDIR/sevenzip-native.desktop" "$APPDIR/usr/share/applications/"
cat > "$APPDIR/AppRun" <<'RUN'
#!/bin/sh
HERE="$(dirname "$(readlink -f "$0")")"
export SEVENZIP_NATIVE_BIN="${SEVENZIP_NATIVE_BIN:-$HERE/usr/lib/sevenzip-native/7zz}"
export SEVENZIP_NATIVE_ASSETS="${SEVENZIP_NATIVE_ASSETS:-$HERE/usr/share/sevenzip-native}"
exec "$HERE/usr/bin/sevenzip-native" "$@"
RUN
chmod +x "$APPDIR/AppRun"; mkdir -p dist
TOOL="${APPIMAGETOOL:-/home/user/.local/lib/squashfs-root/AppRun}"
ARCH=x86_64 "$TOOL" "$APPDIR" "$(pwd)/dist/sevenzip-native_${VER}_x86_64.AppImage" >/dev/null 2>&1
chmod +x "dist/sevenzip-native_${VER}_x86_64.AppImage"; echo "dist/sevenzip-native_${VER}_x86_64.AppImage"
