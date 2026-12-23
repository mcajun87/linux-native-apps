#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "$0")" && pwd)"
OUT="${1:-$ROOT/dist}"
VER="1.0.0"; PKG="minihips-native"; BIN="$ROOT/target/release/$PKG"
[ -x "$BIN" ] || { echo "请先 cargo build --release --offline"; exit 1; }
mkdir -p "$OUT"
APP="$ROOT/dist/AppDir"; rm -rf "$APP"; mkdir -p "$APP/usr/bin" "$APP/usr/share/applications" "$APP/usr/share/icons/hicolor/256x256/apps"
install -m 755 "$BIN" "$APP/usr/bin/$PKG"
cp "$ROOT/assets/app-icon.png" "$APP/$PKG.png"
cp "$ROOT/assets/app-icon.png" "$APP/usr/share/icons/hicolor/256x256/apps/$PKG.png"
cat > "$APP/$PKG.desktop" <<DESK
[Desktop Entry]
Type=Application
Name=MiniHIPS 原生版
Name[en_US]=MiniHIPS Native
Comment=Linux 进程级文件访问控制
Exec=minihips-native
Icon=$PKG
Terminal=false
Categories=System;Security;Monitor;
StartupWMClass=minihips-native
DESK
cat > "$APP/AppRun" <<RUN
#!/bin/sh
HERE="\$(dirname "\$(readlink -f "\$0")")"
exec "\$HERE/usr/bin/$PKG" "\$@"
RUN
chmod +x "$APP/AppRun"
ARCH=x86_64 /home/user/.local/lib/squashfs-root/AppRun "$APP" "$OUT/MiniHIPS_${VER}_x86_64.AppImage" 2>&1 | tail -2
echo "$OUT/MiniHIPS_${VER}_x86_64.AppImage"
