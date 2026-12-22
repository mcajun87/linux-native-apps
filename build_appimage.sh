#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"; VER=3.0.0; BIN=target/release/toolbox-native
[ -x "$BIN" ] || { echo "请先 cargo build --release --offline"; exit 1; }
APPDIR=$(mktemp -d /tmp/tb-appdir.XXXXXX); trap 'rm -rf "$APPDIR"' EXIT
mkdir -p "$APPDIR/usr/bin" "$APPDIR/usr/share/applications" "$APPDIR/usr/share/icons/hicolor/512x512/apps" "$APPDIR/usr/share/toolbox-native/fluent"
install -m755 "$BIN" "$APPDIR/usr/bin/toolbox-native"; cp -r assets/fluent/. "$APPDIR/usr/share/toolbox-native/fluent/"
install -m644 assets/icon.png "$APPDIR/toolbox-native.png"; install -m644 assets/icon.png "$APPDIR/usr/share/icons/hicolor/512x512/apps/toolbox-native.png"
cat > "$APPDIR/toolbox-native.desktop" <<'D'
[Desktop Entry]
Type=Application
Name=图吧工具箱 CE
Name[en]=Tuba Toolbox CE
Exec=toolbox-native
Icon=toolbox-native
Terminal=false
Categories=System;Utility;
D
cp "$APPDIR/toolbox-native.desktop" "$APPDIR/usr/share/applications/"
cat > "$APPDIR/AppRun" <<'R'
#!/bin/sh
HERE="$(dirname "$(readlink -f "$0")")"
export TOOLBOX_NATIVE_ASSETS="${TOOLBOX_NATIVE_ASSETS:-$HERE/usr/share/toolbox-native}"
exec "$HERE/usr/bin/toolbox-native" "$@"
R
chmod +x "$APPDIR/AppRun"; mkdir -p dist
ARCH=x86_64 /home/user/.local/lib/squashfs-root/AppRun "$APPDIR" "$(pwd)/dist/toolbox-native_${VER}_x86_64.AppImage" >/dev/null 2>&1
chmod +x dist/toolbox-native_${VER}_x86_64.AppImage
