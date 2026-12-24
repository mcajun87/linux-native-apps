#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"; VER=2.2.0; BIN=target/release/foobar2000-plus-native
[ -x "$BIN" ] || { echo "请先 cargo build --release --offline"; exit 1; }
APPDIR=$(mktemp -d /tmp/fb-appdir.XXXXXX); trap 'rm -rf "$APPDIR"' EXIT
mkdir -p "$APPDIR/usr/bin" "$APPDIR/usr/lib/foobar2000-plus-native" "$APPDIR/usr/share/foobar2000-plus-native/monkey/official/buttons" "$APPDIR/usr/share/applications" "$APPDIR/usr/share/icons/hicolor/512x512/apps"
install -m755 "$BIN" "$APPDIR/usr/bin/foobar2000-plus-native"
install -m755 assets/monkey/bin/mac "$APPDIR/usr/lib/foobar2000-plus-native/mac"
install -m755 assets/monkey/lib/libMAC.so.17 "$APPDIR/usr/lib/foobar2000-plus-native/libMAC.so.17"
install -m644 assets/monkey/official/app.png assets/monkey/official/monkey_watermark.png "$APPDIR/usr/share/foobar2000-plus-native/monkey/official/"
install -m644 assets/monkey/official/buttons/*.png "$APPDIR/usr/share/foobar2000-plus-native/monkey/official/buttons/"
install -m644 assets/icon.png "$APPDIR/usr/share/foobar2000-plus-native/icon.png"
install -m644 assets/icon.png "$APPDIR/foobar2000-plus-native.png"
install -m644 assets/icon.png "$APPDIR/usr/share/icons/hicolor/512x512/apps/foobar2000-plus-native.png"
cat > "$APPDIR/foobar2000-plus-native.desktop" <<'D'
[Desktop Entry]
Type=Application
Name=foobar2000 Plus
Name[zh_CN]=foobar2000 Plus
GenericName=高级音频播放与转换
Comment=按官方 foobar2000 v2.25.10（foobox8 浅色布局）重做的纯 Rust + GTK3 原生播放器
Exec=foobar2000-plus-native %F
Icon=foobar2000-plus-native
Terminal=false
Categories=AudioVideo;Audio;Player;
MimeType=audio/mpeg;audio/flac;audio/x-wav;audio/ogg;audio/mp4;audio/x-ape;
Keywords=foobar;audio;music;player;音乐;播放器;转换;标签;
StartupWMClass=foobar2000-plus-native
D
cp "$APPDIR/foobar2000-plus-native.desktop" "$APPDIR/usr/share/applications/"
cat > "$APPDIR/AppRun" <<'R'
#!/bin/sh
HERE="$(dirname "$(readlink -f "$0")")"
exec "$HERE/usr/bin/foobar2000-plus-native" "$@"
R
chmod +x "$APPDIR/AppRun"; mkdir -p dist
ARCH=x86_64 /home/user/.local/lib/squashfs-root/AppRun "$APPDIR" "$(pwd)/dist/foobar2000-plus-native_${VER}_x86_64.AppImage" >/dev/null 2>&1
chmod +x dist/foobar2000-plus-native_${VER}_x86_64.AppImage; echo dist/foobar2000-plus-native_${VER}_x86_64.AppImage
