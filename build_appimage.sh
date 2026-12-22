#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"; VER=1.0.0; BIN=target/release/foobar2000-plus-native
[ -x "$BIN" ] || { echo "请先 cargo build --release --offline"; exit 1; }
APPDIR=$(mktemp -d /tmp/fb-appdir.XXXXXX); trap 'rm -rf "$APPDIR"' EXIT
mkdir -p "$APPDIR/usr/bin" "$APPDIR/usr/share/applications" "$APPDIR/usr/share/icons/hicolor/512x512/apps"
install -m755 "$BIN" "$APPDIR/usr/bin/foobar2000-plus-native"; install -m644 assets/icon.png "$APPDIR/foobar2000-plus-native.png"; install -m644 assets/icon.png "$APPDIR/usr/share/icons/hicolor/512x512/apps/foobar2000-plus-native.png"
cat > "$APPDIR/foobar2000-plus-native.desktop" <<'D'
[Desktop Entry]
Type=Application
Name=foobar2000 Plus
Exec=foobar2000-plus-native
Icon=foobar2000-plus-native
Terminal=false
Categories=AudioVideo;Audio;Player;
MimeType=audio/mpeg;audio/flac;audio/x-wav;audio/ogg;audio/mp4;audio/x-ape;
D
cp "$APPDIR/foobar2000-plus-native.desktop" "$APPDIR/usr/share/applications/"
cat > "$APPDIR/AppRun" <<'R'
#!/bin/sh
HERE="$(dirname "$(readlink -f "$0")")"
exec "$HERE/usr/bin/foobar2000-plus-native" "$@"
R
chmod +x "$APPDIR/AppRun"; mkdir -p dist
ARCH=x86_64 /home/user/.local/lib/squashfs-root/AppRun "$APPDIR" "$(pwd)/dist/foobar2000-plus-native_${VER}_x86_64.AppImage" >/dev/null 2>&1
chmod +x dist/foobar2000-plus-native_${VER}_x86_64.AppImage
