#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"; VER=1.0.0; BIN=target/release/image-viewer-native
[ -x "$BIN" ] || { echo "请先 cargo build --release --offline"; exit 1; }
APPDIR=$(mktemp -d /tmp/iv-appdir.XXXXXX); trap 'rm -rf "$APPDIR"' EXIT
mkdir -p "$APPDIR/usr/bin" "$APPDIR/usr/share/applications" "$APPDIR/usr/share/icons/hicolor/512x512/apps"
install -m755 "$BIN" "$APPDIR/usr/bin/image-viewer-native"
install -m644 assets/icon.png "$APPDIR/image-viewer-native.png"; install -m644 assets/icon.png "$APPDIR/usr/share/icons/hicolor/512x512/apps/image-viewer-native.png"
cat > "$APPDIR/image-viewer-native.desktop" <<'D'
[Desktop Entry]
Type=Application
Name=看图王
Name[en]=Image Viewer
Exec=image-viewer-native
Icon=image-viewer-native
Terminal=false
Categories=Graphics;Viewer;
MimeType=image/png;image/jpeg;image/webp;image/bmp;image/gif;image/tiff;image/x-icon;
D
cp "$APPDIR/image-viewer-native.desktop" "$APPDIR/usr/share/applications/"
cat > "$APPDIR/AppRun" <<'R'
#!/bin/sh
HERE="$(dirname "$(readlink -f "$0")")"
exec "$HERE/usr/bin/image-viewer-native" "$@"
R
chmod +x "$APPDIR/AppRun"; mkdir -p dist
ARCH=x86_64 /home/user/.local/lib/squashfs-root/AppRun "$APPDIR" "$(pwd)/dist/image-viewer-native_${VER}_x86_64.AppImage" >/dev/null 2>&1
chmod +x dist/image-viewer-native_${VER}_x86_64.AppImage
