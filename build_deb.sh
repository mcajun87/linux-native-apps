#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "$0")" && pwd)"
OUT="${1:-$ROOT/dist}"
VER="1.0.0"
PKG="minihips-native"
BIN="$ROOT/target/release/$PKG"
[ -x "$BIN" ] || { echo "请先 cargo build --release --offline"; exit 1; }
mkdir -p "$OUT"

STAGE="$(mktemp -d /tmp/minihips-deb.XXXXXX)"; trap 'rm -rf "$STAGE"' EXIT
chmod 755 "$STAGE"
mkdir -p "$STAGE/DEBIAN" "$STAGE/usr/bin" "$STAGE/usr/share/applications" "$STAGE/usr/share/icons/hicolor/256x256/apps" "$STAGE/usr/share/icons/hicolor/64x64/apps" "$STAGE/usr/share/doc/$PKG"
install -m 755 "$BIN" "$STAGE/usr/bin/$PKG"
cp "$ROOT/assets/app-icon.png" "$STAGE/usr/share/icons/hicolor/256x256/apps/$PKG.png"
cp "$ROOT/assets/icon.png" "$STAGE/usr/share/icons/hicolor/64x64/apps/$PKG.png"
cat > "$STAGE/usr/share/applications/$PKG.desktop" <<'DESK'
[Desktop Entry]
Type=Application
Name=MiniHIPS 原生版
Name[en_US]=MiniHIPS Native
GenericName=进程级文件访问控制
Comment=纯 Rust + GTK3 + ptrace 的 Linux 原生 HIPS：按进程与路径通配规则放行、拒绝或审计文件访问
Exec=/usr/bin/minihips-native
Icon=minihips-native
Terminal=false
Categories=System;Security;Monitor;
Keywords=hips;security;ptrace;seccomp;安全;访问控制;进程;
StartupWMClass=minihips-native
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
Depends: libgtk-3-0 | libgtk-3-0t64, fonts-noto-cjk
Maintainer: Local Build <build@localhost>
Description: MiniHIPS 原生版（Linux 纯 Rust 重写，GTK3 + ptrace）
 按 lyc8503/MiniHIPS 的进程级文件权限语义重做的 Linux 原生安全工具：规则管理（进程名/路径通配、
 读取/写入/任意、拒绝/审计）、ptrace 追踪 fork/clone/exec 并拦截 open/openat/openat2、命中拒绝
 返回 EACCES、实时事件流与 events.jsonl 日志、CLI 受控执行与规则清单；无 Electron/WebView/网页壳。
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

PSTAGE="$(mktemp -d /tmp/minihips-portable.XXXXXX)"; trap 'rm -rf "$STAGE" "$PSTAGE"' EXIT
PDIR="$PSTAGE/$PKG-$VER-linux-x64"; mkdir -p "$PDIR/assets"
install -m 755 "$BIN" "$PDIR/$PKG"
cp -r "$ROOT/assets/." "$PDIR/assets/"
cp "$ROOT/README.md" "$ROOT/使用说明.md" "$PDIR/"
cat > "$PDIR/run.sh" <<'RUN'
#!/bin/sh
cd "$(dirname "$0")"
exec ./minihips-native "$@"
RUN
chmod +x "$PDIR/run.sh"
tar -C "$PSTAGE" -czf "$OUT/${PKG}-${VER}-linux-x64.tar.gz" "$PKG-$VER-linux-x64"; echo "$OUT/${PKG}-${VER}-linux-x64.tar.gz"

SSTAGE="$(mktemp -d /tmp/minihips-src.XXXXXX)"; trap 'rm -rf "$STAGE" "$PSTAGE" "$SSTAGE"' EXIT
SDIR="$SSTAGE/$PKG-$VER"; mkdir -p "$SDIR/src" "$SDIR/assets"
cp "$ROOT/Cargo.toml" "$ROOT/Cargo.lock" "$ROOT/build_deb.sh" "$ROOT/README.md" "$ROOT/使用说明.md" "$SDIR/"
cp "$ROOT"/src/*.rs "$SDIR/src/"
cp -r "$ROOT/assets/." "$SDIR/assets/"
tar -C "$SSTAGE" -czf "$OUT/${PKG}-${VER}-src.tar.gz" "$PKG-$VER"; echo "$OUT/${PKG}-${VER}-src.tar.gz"