#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"; VER=1.2.0
APPDIR=$(mktemp -d /tmp/sogou-appdir.XXXXXX); trap 'rm -rf "$APPDIR"' EXIT
cp -a root/. "$APPDIR/"
sed -i 's#\["/usr/bin/sogou-ime-setup", "--quiet"\]#[os.environ.get("SOGOU_IM_SETUP", "/usr/bin/sogou-ime-setup"), "--quiet"]#' "$APPDIR/usr/bin/sogou-ime-config"
install -m644 assets/CustomPinyinDictionary.dict "$APPDIR/usr/share/fcitx5/pinyin/dictionaries/CustomPinyinDictionary.dict" 2>/dev/null || true
cat > "$APPDIR/sogou-ime-config.desktop" <<'D'
[Desktop Entry]
Type=Application
Name=搜狗风格输入法设置
Name[en]=Sogou-style IME Settings
Exec=sogou-ime-config
Icon=fcitx
Terminal=false
Categories=Settings;Utility;
D
cp "$APPDIR/sogou-ime-config.desktop" "$APPDIR/usr/share/applications/sogou-ime-config.desktop"
cp "$APPDIR/usr/share/icons/hicolor/256x256/apps/fcitx.png" "$APPDIR/fcitx.png"
cat > "$APPDIR/AppRun" <<'R'
#!/bin/sh
HERE="$(dirname "$(readlink -f "$0")")"
export SOGOU_IM_SETUP="$HERE/usr/bin/sogou-ime-setup"
export SOGOU_IME_BUNDLE="$HERE"
exec /usr/bin/python3 "$HERE/usr/bin/sogou-ime-config" "$@"
R
chmod +x "$APPDIR/AppRun" "$APPDIR/usr/bin/"*; mkdir -p dist
ARCH=x86_64 /home/user/.local/lib/squashfs-root/AppRun "$APPDIR" "$(pwd)/dist/fcitx5-sogou-ime_${VER}_x86_64.AppImage" >/dev/null 2>&1
chmod +x "dist/fcitx5-sogou-ime_${VER}_x86_64.AppImage"
