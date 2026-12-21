#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "$0")" && pwd)"
OUT="${1:-$ROOT/dist}"
VER="1.0.0"
PKG="ssz-native"
BIN="$ROOT/target/release/$PKG"
[ -x "$BIN" ] || { echo "请先 cargo build --release --offline"; exit 1; }
mkdir -p "$OUT"

STAGE="$(mktemp -d /tmp/ssz-deb.XXXXXX)"; trap 'rm -rf "$STAGE"' EXIT
chmod 755 "$STAGE"
mkdir -p "$STAGE/DEBIAN" "$STAGE/usr/bin" "$STAGE/usr/share/applications" "$STAGE/usr/share/icons/hicolor/256x256/apps" "$STAGE/usr/share/icons/hicolor/64x64/apps" "$STAGE/usr/share/doc/$PKG"
install -m 755 "$BIN" "$STAGE/usr/bin/$PKG"
cp "$ROOT/assets/app-icon.png" "$STAGE/usr/share/icons/hicolor/256x256/apps/$PKG.png"
cp "$ROOT/assets/icon.png" "$STAGE/usr/share/icons/hicolor/64x64/apps/$PKG.png"
cat > "$STAGE/usr/share/applications/$PKG.desktop" <<'DESK'
[Desktop Entry]
Type=Application
Name=SSZ 原生版
Name[en_US]=SSZ Native
GenericName=主机入侵检测控制台
Comment=按 junyaoWu133/ssz 语义重做的纯 Rust + GTK3 原生 EDR 控制台：JSON/Sigma/IOC 检测、攻击链、终止进程树与自身完整性监控
Exec=/usr/bin/ssz-native
Icon=ssz-native
Terminal=false
Categories=System;Security;Monitor;
Keywords=edr;security;siem;sigma;ioc;入侵检测;安全;告警;
StartupWMClass=ssz-native
DESK
cp "$ROOT/README.md" "$STAGE/usr/share/doc/$PKG/README.md"
cp "$ROOT/使用说明.md" "$STAGE/usr/share/doc/$PKG/使用说明.md"
SIZE_KB="$(du -sk "$STAGE/usr" | awk '{print $1}')"
cat > "$STAGE/DEBIAN/control" <<EOF2
Package: $PKG
Version: $VER
Section: security
Priority: optional
Architecture: amd64
Installed-Size: $SIZE_KB
Depends: libgtk-3-0 | libgtk-3-0t64, fonts-noto-cjk, xdg-utils
Recommends: iproute2
Maintainer: Local Build <build@localhost>
Description: SSZ 原生版（Linux 纯 Rust 重写，GTK3 原生 EDR 控制台）
 按 junyaoWu133/ssz 的检测模型与交互语义重做的 Linux 原生 EDR：37 条 JSON 规则 + 4 条 Sigma + IOC 模板、
 /proc 与目录快照事件采集、跨进程攻击链与 beacon 关联、Unix Socket 引擎 IPC、告警终止进程树、历史/清空、
 自身完整性监控与开机自启；无 Electron/Vue/WebView/WebKit/Python/网页壳。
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

PSTAGE="$(mktemp -d /tmp/ssz-portable.XXXXXX)"; trap 'rm -rf "$STAGE" "$PSTAGE"' EXIT
PDIR="$PSTAGE/$PKG-$VER-linux-x64"; mkdir -p "$PDIR/assets"
install -m 755 "$BIN" "$PDIR/$PKG"
cp -r "$ROOT/assets/." "$PDIR/assets/"
cp "$ROOT/README.md" "$ROOT/使用说明.md" "$PDIR/"
cat > "$PDIR/run.sh" <<'RUN'
#!/bin/sh
cd "$(dirname "$0")"
exec ./ssz-native "$@"
RUN
chmod +x "$PDIR/run.sh"
tar -C "$PSTAGE" -czf "$OUT/${PKG}-${VER}-linux-x64.tar.gz" "$PKG-$VER-linux-x64"; echo "$OUT/${PKG}-${VER}-linux-x64.tar.gz"

SSTAGE="$(mktemp -d /tmp/ssz-src.XXXXXX)"; trap 'rm -rf "$STAGE" "$PSTAGE" "$SSTAGE"' EXIT
SDIR="$SSTAGE/$PKG-$VER"; mkdir -p "$SDIR/src" "$SDIR/assets"
cp "$ROOT/Cargo.toml" "$ROOT/Cargo.lock" "$ROOT/build_deb.sh" "$ROOT/README.md" "$ROOT/使用说明.md" "$SDIR/"
cp "$ROOT"/src/*.rs "$SDIR/src/"
cp -r "$ROOT/assets/." "$SDIR/assets/"
tar -C "$SSTAGE" -czf "$OUT/${PKG}-${VER}-src.tar.gz" "$PKG-$VER"; echo "$OUT/${PKG}-${VER}-src.tar.gz"