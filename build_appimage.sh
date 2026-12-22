#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
VER=$(grep -m1 '^version' Cargo.toml | sed -E 's/.*"([^"]+)".*/\1/')
BIN=target/release/doubao-ime
[ -x "$BIN" ] || { echo "请先 cargo build --release --offline"; exit 1; }
APPDIR=$(mktemp -d /tmp/ime-appdir.XXXXXX); trap 'rm -rf "$APPDIR"' EXIT
mkdir -p "$APPDIR/usr/bin" "$APPDIR/usr/share/applications" "$APPDIR/usr/share/icons/hicolor/512x512/apps" "$APPDIR/usr/share/fcitx5/themes" "$APPDIR/usr/share/fcitx5/pinyin/dictionaries"
install -m755 "$BIN" "$APPDIR/usr/bin/doubao-ime-config"
ln -sf doubao-ime-config "$APPDIR/usr/bin/doubao-ime"
install -m644 assets/icon.png "$APPDIR/doubao-ime.png"
install -m644 assets/icon.png "$APPDIR/usr/share/icons/hicolor/512x512/apps/doubao-ime.png"
cp -a themes/Doubao-Dark themes/Doubao-Light "$APPDIR/usr/share/fcitx5/themes/"
install -m644 assets/DoubaoPinyinDictionary.dict "$APPDIR/usr/share/fcitx5/pinyin/dictionaries/"
cat > "$APPDIR/doubao-ime.desktop" <<'DESK'
[Desktop Entry]
Type=Application
Name=豆包输入法设置
Name[zh_CN]=豆包输入法设置
Name[en]=Doubao IME Settings
Exec=doubao-ime-config
Icon=doubao-ime
Terminal=false
Categories=Utility;Settings;
DESK
cp "$APPDIR/doubao-ime.desktop" "$APPDIR/usr/share/applications/"
cat > "$APPDIR/AppRun" <<'RUN'
#!/bin/sh
HERE="$(dirname "$(readlink -f "$0")")"
exec "$HERE/usr/bin/doubao-ime-config" "$@"
RUN
chmod +x "$APPDIR/AppRun"; mkdir -p dist
TOOL="${APPIMAGETOOL:-/home/user/.local/lib/squashfs-root/AppRun}"
ARCH=x86_64 "$TOOL" "$APPDIR" "$(pwd)/dist/doubao-ime_${VER}_x86_64.AppImage" >/dev/null 2>&1
chmod +x "dist/doubao-ime_${VER}_x86_64.AppImage"; echo "dist/doubao-ime_${VER}_x86_64.AppImage"
