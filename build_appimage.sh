#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
export PATH="$HOME/.cargo/bin:$PATH"
VER=3.0.0
cargo build --release --offline
APPDIR=$(mktemp -d /tmp/huorong-appimage.XXXXXX)
trap 'rm -rf "$APPDIR"' EXIT
install -d "$APPDIR/usr/bin" "$APPDIR/usr/share/applications" "$APPDIR/usr/share/icons/hicolor/256x256/apps" "$APPDIR/usr/share/fonts/opentype/source-han-sans-cn" "$APPDIR/etc/fonts"
install -m755 target/release/huorong-security-native "$APPDIR/usr/bin/huorong-security-native"
install -m644 assets/icon-256.png "$APPDIR/usr/share/icons/hicolor/256x256/apps/huorong-security-native.png"
install -d "$APPDIR/usr/share/huorong-security-native/icons"
install -m644 assets/official_png/*.png "$APPDIR/usr/share/huorong-security-native/icons/"
cp "$APPDIR/usr/share/icons/hicolor/256x256/apps/huorong-security-native.png" "$APPDIR/huorong-security-native.png"
install -m644 assets/fonts/SourceHanSansCN-Regular.otf assets/fonts/SourceHanSansCN-Bold.otf "$APPDIR/usr/share/fonts/opentype/source-han-sans-cn/"
cat > "$APPDIR/huorong.desktop" <<'EOF'
[Desktop Entry]
Type=Application
Name=火绒安全软件
Name[en]=Huorong Security
Comment=火绒安全软件 Linux 原生版（对齐官方 6.0.13.5 外观）
Exec=huorong-security-native
Icon=huorong-security-native
Terminal=false
Categories=System;Security;
StartupWMClass=huorong-security-native
EOF
cp "$APPDIR/huorong.desktop" "$APPDIR/usr/share/applications/huorong-security-native.desktop"
cat > "$APPDIR/etc/fonts/fonts.conf" <<'EOF'
<?xml version="1.0"?>
<!DOCTYPE fontconfig SYSTEM "fonts.dtd">
<fontconfig>
  <dir>/usr/share/fonts</dir>
  <dir>/usr/local/share/fonts</dir>
  <dir prefix="relative">usr/share/fonts</dir>
  <include ignore_missing="yes">/etc/fonts/conf.d</include>
  <cachedir prefix="xdg">fontconfig</cachedir>
</fontconfig>
EOF
cat > "$APPDIR/AppRun" <<'EOF'
#!/bin/sh
HERE="$(dirname "$(readlink -f "$0")")"
export FONTCONFIG_FILE="$HERE/etc/fonts/fonts.conf"
export LD_LIBRARY_PATH="$HERE/usr/lib:${LD_LIBRARY_PATH:-}"
exec "$HERE/usr/bin/huorong-security-native" "$@"
EOF
chmod +x "$APPDIR/AppRun"
TOOL="${APPIMAGETOOL:-/home/user/.local/lib/squashfs-root/AppRun}"
mkdir -p dist
ARCH=x86_64 "$TOOL" "$APPDIR" "dist/huorong-security-native_${VER}_x86_64.AppImage"
chmod +x "dist/huorong-security-native_${VER}_x86_64.AppImage"
echo "dist/huorong-security-native_${VER}_x86_64.AppImage"
