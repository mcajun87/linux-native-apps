#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "$0")" && pwd)"
OUT="${1:-$ROOT/dist}"
VER="1.0.0"
PKG="hrsword-native"
BIN="$ROOT/target/release/$PKG"
[ -x "$BIN" ] || { echo "请先 cargo build --release --offline"; exit 1; }
mkdir -p "$OUT"

STAGE="$(mktemp -d /tmp/hrsword-deb.XXXXXX)"; trap 'rm -rf "$STAGE"' EXIT
chmod 755 "$STAGE"
mkdir -p "$STAGE/DEBIAN" "$STAGE/usr/bin" "$STAGE/usr/share/applications" "$STAGE/usr/share/icons/hicolor/256x256/apps" "$STAGE/usr/share/icons/hicolor/64x64/apps" "$STAGE/usr/share/doc/$PKG"
install -m 755 "$BIN" "$STAGE/usr/bin/$PKG"
cp "$ROOT/assets/app-icon.png" "$STAGE/usr/share/icons/hicolor/256x256/apps/$PKG.png"
cp "$ROOT/assets/logo.png" "$STAGE/usr/share/icons/hicolor/64x64/apps/$PKG.png"
cat > "$STAGE/usr/share/applications/$PKG.desktop" <<'DESK'
[Desktop Entry]
Type=Application
Name=HRSword 火绒安全分析工具
Name[en_US]=HRSword Security Analyzer
GenericName=系统安全分析工具
Comment=按 HRSword secanalysisui 界面资源与功能语义重做的 Linux 纯 Rust + GTK3 原生安全分析工具：系统监控/进程/启动项/服务/驱动/网络/系统诊断
Exec=/usr/bin/hrsword-native
Icon=hrsword-native
Terminal=false
Categories=System;Security;Monitor;
Keywords=security;analyzer;hrsword;火绒;安全;诊断;进程;网络;
StartupWMClass=hrsword-native
DESK
cp "$ROOT/README.md" "$STAGE/usr/share/doc/$PKG/README.md"
cp "$ROOT/使用说明.md" "$STAGE/usr/share/doc/$PKG/使用说明.md"
SIZE_KB="$(du -sk "$STAGE/usr" | awk '{print $1}')"
cat > "$STAGE/DEBIAN/control" <<EOF2
Package: $PKG
Version: $VER
Section: admin
Priority: optional
Architecture: amd64
Installed-Size: $SIZE_KB
Depends: libgtk-3-0 | libgtk-3-0t64, fonts-noto-cjk, xdg-utils
Recommends: iproute2, dpkg, systemd
Maintainer: Local Build <build@localhost>
Description: HRSword 火绒安全分析工具 原生版（Linux 纯 Rust 重写，GTK3）
 按 HRSword 的 secanalysisui.ui 布局/中文文案/黑白色皮肤与功能语义重做的 Linux 原生安全分析工具：
 实时系统监控（进程/文件/网络）、进程树与详情/结束进程、启动项扫描、systemd 服务管理、内核模块与存储挂载、
 TCP/UDP 连接与进程归属、一键系统体检（11 项）与系统摘要/硬件/网络配置/环境变量/已安装应用/Hosts；
 无 Electron/WebView/WebKit/Python/网页壳。
EOF2
cat > "$STAGE/DEBIAN/postinst" <<'POST'
#!/bin/sh
set -e
command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database -q /usr/share/applications >/dev/null 2>&1 || true
command -v gtk-update-icon-cache >/dev/null 2>&1 && gtk-update-icon-cache -q -t -f /usr/share/icons/hicolor >/dev/null 2>&1 || true
exit 0
POST
chmod 755 "$STAGE/DEBIAN/postinst"
DEB="$OUT/${PKG}_${VER}_amd64.deb"; dpkg-deb --build --root-owner-group "$STAGE" "$DEB" >/dev/null; echo "$DEB"

PSTAGE="$(mktemp -d /tmp/hrsword-portable.XXXXXX)"; trap 'rm -rf "$STAGE" "$PSTAGE"' EXIT
PDIR="$PSTAGE/$PKG-$VER-linux-x64"; mkdir -p "$PDIR/assets"
install -m 755 "$BIN" "$PDIR/$PKG"
cp -r "$ROOT/assets/." "$PDIR/assets/"
cp "$ROOT/README.md" "$ROOT/使用说明.md" "$PDIR/"
cat > "$PDIR/run.sh" <<'RUN'
#!/bin/sh
cd "$(dirname "$0")"
exec ./hrsword-native "$@"
RUN
chmod +x "$PDIR/run.sh"
tar -C "$PSTAGE" -czf "$OUT/${PKG}-${VER}-linux-x64.tar.gz" "$PKG-$VER-linux-x64"; echo "$OUT/${PKG}-${VER}-linux-x64.tar.gz"

SSTAGE="$(mktemp -d /tmp/hrsword-src.XXXXXX)"; trap 'rm -rf "$STAGE" "$PSTAGE" "$SSTAGE"' EXIT
SDIR="$SSTAGE/$PKG-$VER"; mkdir -p "$SDIR/src" "$SDIR/assets"
cp "$ROOT/Cargo.toml" "$ROOT/Cargo.lock" "$ROOT/build_deb.sh" "$ROOT/README.md" "$ROOT/使用说明.md" "$SDIR/"
cp "$ROOT"/src/*.rs "$SDIR/src/"
cp -r "$ROOT/assets/." "$SDIR/assets/"
tar -C "$SSTAGE" -czf "$OUT/${PKG}-${VER}-src.tar.gz" "$PKG-$VER"; echo "$OUT/${PKG}-${VER}-src.tar.gz"