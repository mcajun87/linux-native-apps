#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "$0")" && pwd)"
OUT="${1:-$ROOT/dist}"
VER="2.0.0"
PKG="fluxdown-native"
BIN="$ROOT/target/release/$PKG"
[ -x "$BIN" ] || { echo "请先 cargo build --release --offline"; exit 1; }
mkdir -p "$OUT"

STAGE="$(mktemp -d /tmp/fluxdown-deb.XXXXXX)"; PSTAGE=""; SSTAGE=""
trap 'rm -rf "$STAGE" "$PSTAGE" "$SSTAGE"' EXIT
chmod 755 "$STAGE"
mkdir -p "$STAGE/DEBIAN" "$STAGE/usr/bin" "$STAGE/usr/share/applications" \
  "$STAGE/usr/share/icons/hicolor/512x512/apps" "$STAGE/usr/share/icons/hicolor/256x256/apps" \
  "$STAGE/usr/share/icons/hicolor/128x128/apps" "$STAGE/usr/share/doc/$PKG" \
  "$STAGE/usr/share/$PKG"
install -m 755 "$BIN" "$STAGE/usr/bin/$PKG"
ICON="$ROOT/assets/logo/fluxdown_classic.png"
if command -v convert >/dev/null 2>&1; then
  convert "$ICON" -resize 512x512 "$STAGE/usr/share/icons/hicolor/512x512/apps/$PKG.png"
  convert "$ICON" -resize 256x256 "$STAGE/usr/share/icons/hicolor/256x256/apps/$PKG.png"
  convert "$ICON" -resize 128x128 "$STAGE/usr/share/icons/hicolor/128x128/apps/$PKG.png"
else
  for s in 512 256 128; do cp "$ICON" "$STAGE/usr/share/icons/hicolor/${s}x${s}/apps/$PKG.png"; done
fi
cp -r "$ROOT/assets" "$STAGE/usr/share/$PKG/assets"
cat > "$STAGE/usr/share/applications/$PKG.desktop" <<'DESK'
[Desktop Entry]
Type=Application
Name=FluxDown 下载中心
Name[zh_CN]=FluxDown 下载管理器
GenericName=Download Manager
Comment=下载中心合并版：HTTP/FTP/HLS/DASH、yt-dlp 视频、站点抓取、SOCKS5 代理、MCP 工具服务（Linux 原生版）
Exec=/usr/bin/fluxdown-native
Icon=fluxdown-native
Terminal=false
Categories=Network;FileTransfer;GTK;
Keywords=download;http;ftp;hls;m3u8;rss;webhook;aria2;下载;下载器;断点续传;
StartupWMClass=fluxdown-native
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
Description: FluxDown Linux 原生版（纯 Rust + GTK3）
 按 zerx-lab/FluxDown 源码语义重做的桌面下载管理器：HTTP/HTTPS 动态分段与
 慢段接管、FTP、HLS/m3u8 AES-128 解密、队列与三级限速、RSS 自动抓取入队、
 Webhook JSON 事件通知（HMAC-SHA256）、任务导出、七套主题。界面为 GTK3 原生
 控件绘制，不含 Electron / WebView / WebKit / Python / 网页壳。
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

PSTAGE="$(mktemp -d /tmp/fluxdown-portable.XXXXXX)"
PDIR="$PSTAGE/$PKG-$VER-linux-x64"; mkdir -p "$PDIR"
install -m 755 "$BIN" "$PDIR/$PKG"
cp -r "$ROOT/assets" "$PDIR/assets"
cp "$ROOT/README.md" "$ROOT/使用说明.md" "$ROOT/LICENSE" "$PDIR/"
cat > "$PDIR/run.sh" <<'RUN'
#!/bin/sh
cd "$(dirname "$0")"
exec ./fluxdown-native "$@"
RUN
chmod +x "$PDIR/run.sh"
tar -C "$PSTAGE" -czf "$OUT/${PKG}-${VER}-linux-x64.tar.gz" "$PKG-$VER-linux-x64"; echo "$OUT/${PKG}-${VER}-linux-x64.tar.gz"

SSTAGE="$(mktemp -d /tmp/fluxdown-src.XXXXXX)"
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
