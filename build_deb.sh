#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "$0")" && pwd)"
OUT="${1:-$ROOT/dist}"
VER="1.0.0"
PKG="bilisync-native"
BIN="$ROOT/target/release/$PKG"
[ -x "$BIN" ] || { echo "请先 cargo build --release --offline"; exit 1; }
mkdir -p "$OUT"

STAGE="$(mktemp -d /tmp/bilisync-deb.XXXXXX)"; PSTAGE=""; SSTAGE=""
trap 'rm -rf "$STAGE" "$PSTAGE" "$SSTAGE"' EXIT
chmod 755 "$STAGE"
mkdir -p "$STAGE/DEBIAN" "$STAGE/usr/bin" "$STAGE/usr/share/applications" \
  "$STAGE/usr/share/icons/hicolor/512x512/apps" "$STAGE/usr/share/icons/hicolor/256x256/apps" \
  "$STAGE/usr/share/icons/hicolor/128x128/apps" "$STAGE/usr/share/doc/$PKG" \
  "$STAGE/usr/share/$PKG"
install -m 755 "$BIN" "$STAGE/usr/bin/$PKG"
cp "$ROOT/assets/icons/bilisync-native.png" "$STAGE/usr/share/icons/hicolor/512x512/apps/$PKG.png"
cp "$ROOT/assets/icons/bilisync-native-256.png" "$STAGE/usr/share/icons/hicolor/256x256/apps/$PKG.png"
cp "$ROOT/assets/icons/bilisync-native-128.png" "$STAGE/usr/share/icons/hicolor/128x128/apps/$PKG.png"
cp -r "$ROOT/assets" "$STAGE/usr/share/$PKG/assets"
cat > "$STAGE/usr/share/applications/$PKG.desktop" <<'DESK'
[Desktop Entry]
Type=Application
Name=Bili Sync
Name[zh_CN]=Bili Sync 视频同步
GenericName=Bilibili Video Sync
Comment=将 B 站视频自动下载到本地并同步到移动云盘 139（Linux 纯 Rust 原生版）
Exec=/usr/bin/bilisync-native
Icon=bilisync-native
Terminal=false
Categories=Network;FileTransfer;GTK;
Keywords=bilibili;b站;video;sync;139;移动云盘;download;同步;
StartupWMClass=bilisync-native
DESK
cp "$ROOT/README.md" "$STAGE/usr/share/doc/$PKG/README.md"
cp "$ROOT/使用说明.md" "$STAGE/usr/share/doc/$PKG/使用说明.md"
cp "$ROOT/LICENSE" "$STAGE/usr/share/doc/$PKG/copyright"
SIZE_KB="$(du -sk "$STAGE/usr" | awk '{print $1}')"
cat > "$STAGE/DEBIAN/control" <<EOF2
Package: $PKG
Version: $VER
Section: net
Priority: optional
Architecture: amd64
Installed-Size: $SIZE_KB
Depends: libgtk-3-0 | libgtk-3-0t64, fonts-noto-cjk, xdg-utils
Maintainer: Local Build <build@localhost>
Description: Bili Sync Linux 原生版（纯 Rust + GTK3）
 按 icezxf/bili-sync-cf 源码语义重做的桌面视频同步工具：B站 UP 主投稿、收藏夹、
 稍后再看、合集、番剧自动下载，生成 NFO/封面/弹幕 ASS，并支持移动云盘 139
 分片上传同步、B站与139扫码登录。界面全部由 GTK3 原生控件绘制，不含
 Electron / WebView / WebKit / Python / 网页壳。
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

PSTAGE="$(mktemp -d /tmp/bilisync-portable.XXXXXX)"
PDIR="$PSTAGE/$PKG-$VER-linux-x64"; mkdir -p "$PDIR"
install -m 755 "$BIN" "$PDIR/$PKG"
cp -r "$ROOT/assets" "$PDIR/assets"
cp "$ROOT/README.md" "$ROOT/使用说明.md" "$ROOT/LICENSE" "$PDIR/"
cat > "$PDIR/run.sh" <<'RUN'
#!/bin/sh
cd "$(dirname "$0")"
exec ./bilisync-native "$@"
RUN
chmod +x "$PDIR/run.sh"
tar -C "$PSTAGE" -czf "$OUT/${PKG}-${VER}-linux-x64.tar.gz" "$PKG-$VER-linux-x64"; echo "$OUT/${PKG}-${VER}-linux-x64.tar.gz"

SSTAGE="$(mktemp -d /tmp/bilisync-src.XXXXXX)"
SDIR="$SSTAGE/$PKG-$VER"; mkdir -p "$SDIR/src"
cp "$ROOT/Cargo.toml" "$ROOT/Cargo.lock" "$ROOT/build_deb.sh" "$ROOT/README.md" "$ROOT/使用说明.md" "$ROOT/LICENSE" "$SDIR/"
cp "$ROOT"/src/*.rs "$SDIR/src/"
cp -r "$ROOT/assets" "$SDIR/assets"
cat > "$SDIR/.gitignore" <<'GI'
/target
/dist
*.bak
GI
tar -C "$SSTAGE" -czf "$OUT/${PKG}-${VER}-src.tar.gz" "$PKG-$VER"; echo "$OUT/${PKG}-${VER}-src.tar.gz"
