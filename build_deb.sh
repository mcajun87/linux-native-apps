#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "$0")" && pwd)"
OUT="${1:-$ROOT/dist}"
VER="0.13.0"
PKG="jvideo-native"
BIN="$ROOT/target/release/$PKG"
[ -x "$BIN" ] || { echo "请先 cargo build --release --offline"; exit 1; }
mkdir -p "$OUT"

STAGE="$(mktemp -d /tmp/jvideo-deb.XXXXXX)"; trap 'rm -rf "$STAGE"' EXIT
chmod 755 "$STAGE"
mkdir -p "$STAGE/DEBIAN" "$STAGE/usr/bin" "$STAGE/usr/share/applications" "$STAGE/usr/share/icons/hicolor/512x512/apps" "$STAGE/usr/share/icons/hicolor/256x256/apps" "$STAGE/usr/share/jvideo-native/assets" "$STAGE/usr/share/doc/$PKG"
install -m 755 "$BIN" "$STAGE/usr/bin/$PKG"
cp "$ROOT/assets/icons/app.png" "$STAGE/usr/share/icons/hicolor/512x512/apps/$PKG.png"
cp "$ROOT/assets/icons/app.png" "$STAGE/usr/share/icons/hicolor/256x256/apps/$PKG.png"
cp -r "$ROOT/assets/icons" "$ROOT/assets/video" "$STAGE/usr/share/jvideo-native/assets/"
cat > "$STAGE/usr/share/applications/$PKG.desktop" <<'DESK'
[Desktop Entry]
Type=Application
Name=Jvideo 影音中心
Name[en_US]=Jvideo Native
GenericName=影音中心
Comment=纯 Rust + GTK3 原生影音客户端：B站 / 网易云音乐 / 抖音 / 红果短剧 / 番茄小说 / 微信读书
Exec=/usr/bin/jvideo-native
Icon=jvideo-native
Terminal=false
Categories=AudioVideo;Video;Audio;Network;
Keywords=jvideo;bilibili;netease;douyin;hongguo;抖音;红果;短剧;
StartupWMClass=jvideo-native
DESK
cp "$ROOT/README.md" "$STAGE/usr/share/doc/$PKG/README.md"
cp "$ROOT/使用说明.md" "$STAGE/usr/share/doc/$PKG/使用说明.md"
SIZE_KB="$(du -sk "$STAGE/usr" | awk '{print $1}')"
cat > "$STAGE/DEBIAN/control" <<EOF2
Package: $PKG
Version: $VER
Section: video
Priority: optional
Architecture: amd64
Installed-Size: $SIZE_KB
Depends: libgtk-3-0 | libgtk-3-0t64, fonts-noto-cjk, xdg-utils
Recommends: ffmpeg
Maintainer: Local Build <build@localhost>
Description: Jvideo 影音中心原生版（Linux 纯 Rust + GTK3 重写）
 以 jvideo 为底座合并 mydouyin-native 与 hongguo-native：六模式影音中心；
 抖音匿名推荐流/a_bogus+SM3 签名/原生播放，红果六标签真实目录、双源搜索、
 详情选集、分集解析播放与下载管理；不含 Electron/WebView/网页壳。
EOF2
cat > "$STAGE/DEBIAN/postinst" <<'POST'
#!/bin/sh
set -e
command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database -q /usr/share/applications >/dev/null 2>&1 || true
command -v gtk-update-icon-cache >/dev/null 2>&1 && gtk-update-icon-cache -q -t -f /usr/share/icons/hicolor >/dev/null 2>&1 || true
exit 0
POST
chmod 755 "$STAGE/DEBIAN/postinst"
DEB="$OUT/jvideo_${VER}_amd64.deb"; dpkg-deb --build --root-owner-group "$STAGE" "$DEB" >/dev/null; echo "$DEB"

PSTAGE="$(mktemp -d /tmp/jvideo-portable.XXXXXX)"; trap 'rm -rf "$STAGE" "$PSTAGE"' EXIT
PDIR="$PSTAGE/jvideo-$VER-linux-amd64"; mkdir -p "$PDIR/assets"
install -m 755 "$BIN" "$PDIR/$PKG"
cp -r "$ROOT/assets/icons" "$ROOT/assets/video" "$PDIR/assets/"
cp "$ROOT/README.md" "$ROOT/使用说明.md" "$PDIR/"
cat > "$PDIR/run.sh" <<'RUN'
#!/bin/sh
cd "$(dirname "$0")"
JVIDEO_ASSETS="$PWD/assets" exec ./jvideo-native "$@"
RUN
chmod +x "$PDIR/run.sh"
tar -C "$PSTAGE" -czf "$OUT/jvideo-${VER}-linux-amd64.tar.gz" "jvideo-$VER-linux-amd64"; echo "$OUT/jvideo-${VER}-linux-amd64.tar.gz"

SSTAGE="$(mktemp -d /tmp/jvideo-src.XXXXXX)"; trap 'rm -rf "$STAGE" "$PSTAGE" "$SSTAGE"' EXIT
SDIR="$SSTAGE/jvideo-$VER"; mkdir -p "$SDIR/src" "$SDIR/assets"
cp "$ROOT/Cargo.toml" "$ROOT/Cargo.lock" "$ROOT/build_deb.sh" "$ROOT/README.md" "$ROOT/使用说明.md" "$SDIR/"
cp "$ROOT"/src/*.rs "$SDIR/src/"
cp -r "$ROOT/assets/icons" "$ROOT/assets/video" "$SDIR/assets/"
tar -C "$SSTAGE" -czf "$OUT/jvideo-${VER}-src.tar.gz" "jvideo-$VER"; echo "$OUT/jvideo-${VER}-src.tar.gz"
