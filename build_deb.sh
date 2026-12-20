#!/bin/bash
set -e
cd "$(dirname "$0")"
export PATH="$HOME/.cargo/bin:$PATH"
cargo build --release --offline
VER=2.0.1
STAGE="dist/stage"
rm -rf dist && mkdir -p "$STAGE/DEBIAN" "$STAGE/usr/bin" "$STAGE/usr/share/applications" "$STAGE/usr/share/icons/hicolor/256x256/apps" "$STAGE/usr/share/fonts/opentype/source-han-sans-cn" "$STAGE/usr/share/doc/thinkpad-pc-manager-native"
cp target/release/thinkpad-pc-manager-native "$STAGE/usr/bin/thinkpad-pc-manager-native"
cp assets/icon-256.png "$STAGE/usr/share/icons/hicolor/256x256/apps/thinkpad-pc-manager-native.png"
cp assets/fonts/SourceHanSansCN-Bold.otf "$STAGE/usr/share/fonts/opentype/source-han-sans-cn/"
chmod 644 "$STAGE/usr/share/fonts/opentype/source-han-sans-cn/"*.otf
cat > "$STAGE/usr/share/applications/thinkpad-pc-manager-native.desktop" <<'DESK'
[Desktop Entry]
Type=Application
Name=ThinkPad 电脑管家
Name[en]=ThinkPad PC Manager
Comment=ThinkPad 原生硬件管理（电池养护、性能模式、温度风扇、启动项）
Exec=thinkpad-pc-manager-native
Icon=thinkpad-pc-manager-native
Terminal=false
Categories=System;Utility;
StartupWMClass=thinkpad-pc-manager-native
DESK
cat > "$STAGE/usr/share/doc/thinkpad-pc-manager-native/README.md" <<'DOC'
# ThinkPad 电脑管家 Linux 原生版 2.0.0

Rust + GTK3 原生桌面应用（无 Electron / Chromium / WebView），常驻内存约 10–20 MB。
功能：首页仪表盘、电池养护与充电阈值、平台性能模式、温度/风扇传感器、硬件信息、用户启动项开关、刷新间隔设置。
DOC
cat > "$STAGE/DEBIAN/control" <<CTL
Package: thinkpad-pc-manager-native
Version: $VER
Section: utils
Priority: optional
Architecture: amd64
Depends: libgtk-3-0, libc6 (>= 2.34)
Maintainer: Local Build <local@localhost>
Installed-Size: $(du -sk "$STAGE/usr" | cut -f1)
Description: ThinkPad 电脑管家 Linux 原生版
 Rust + GTK3 native desktop manager for ThinkPad: battery care, charge thresholds,
 platform performance profiles, hwmon sensors, hardware info and autostart items.
CTL
cat > "$STAGE/DEBIAN/postinst" <<'POST'
#!/bin/sh
command -v fc-cache >/dev/null 2>&1 && fc-cache -f >/dev/null 2>&1 || true
exit 0
POST
chmod 755 "$STAGE/DEBIAN/postinst"
dpkg-deb --build --root-owner-group "$STAGE" "dist/thinkpad-pc-manager-native_${VER}_amd64.deb" >/dev/null
ls -lh "dist/thinkpad-pc-manager-native_${VER}_amd64.deb"
