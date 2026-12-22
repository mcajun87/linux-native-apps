#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "$0")" && pwd)"
OUT="${1:-$ROOT/dist}"
VER="0.2.0"
PKG="youjmusic-native"
BIN="$ROOT/target/release/$PKG"
[ -x "$BIN" ] || { echo "请先 cargo build --release"; exit 1; }
mkdir -p "$OUT"

STAGE="$(mktemp -d /tmp/youzi-deb.XXXXXX)"; PSTAGE=""; SSTAGE=""
trap 'rm -rf "$STAGE" "$PSTAGE" "$SSTAGE"' EXIT
chmod 755 "$STAGE"
mkdir -p "$STAGE/DEBIAN" "$STAGE/usr/bin" "$STAGE/usr/share/applications" \
  "$STAGE/usr/share/icons/hicolor/512x512/apps" "$STAGE/usr/share/icons/hicolor/256x256/apps" \
  "$STAGE/usr/share/icons/hicolor/128x128/apps" "$STAGE/usr/share/doc/$PKG"
install -m 755 "$BIN" "$STAGE/usr/bin/$PKG"
cp "$ROOT/assets/app-icon.png" "$STAGE/usr/share/icons/hicolor/512x512/apps/$PKG.png"
cp "$ROOT/assets/logo.png" "$STAGE/usr/share/icons/hicolor/256x256/apps/$PKG.png"
cp "$ROOT/assets/icon.png" "$STAGE/usr/share/icons/hicolor/128x128/apps/$PKG.png"
cat > "$STAGE/usr/share/applications/$PKG.desktop" <<'DESK'
[Desktop Entry]
Type=Application
Name=柚见音乐
Name[en]=youjmusic
GenericName=Music Downloader & Player
Comment=QQ 音乐 / 网易云音乐 / 酷我音乐三源搜索、下载、QMC2 解密、10 段均衡器与本地播放的 Linux 原生音乐中心
Exec=/usr/bin/youjmusic-native
Icon=youjmusic-native
Terminal=false
Categories=AudioVideo;Audio;Player;Network;GTK;
Keywords=music;qqmusic;netease;kuwo;qmc2;eq;音乐;下载;播放器;歌单;
StartupWMClass=youjmusic-native
DESK
cp "$ROOT/README.md" "$STAGE/usr/share/doc/$PKG/README.md"
cp "$ROOT/使用说明.md" "$STAGE/usr/share/doc/$PKG/使用说明.md"
cp "$ROOT/LICENSE" "$STAGE/usr/share/doc/$PKG/copyright"
SIZE_KB="$(du -sk "$STAGE/usr" | awk '{print $1}')"
cat > "$STAGE/DEBIAN/control" <<EOF2
Package: $PKG
Version: $VER
Section: sound
Priority: optional
Architecture: amd64
Installed-Size: $SIZE_KB
Depends: libgtk-3-0 | libgtk-3-0t64, fonts-noto-cjk, xdg-utils
Maintainer: Local Build <build@localhost>
Description: 柚见音乐（youjmusic）Linux 原生版（纯 Rust + GTK3）
 按 happy1256/youjmusic 0.1.2 源码语义重做：QQ 音乐 / 网易云音乐双音源搜索与分页、
 多档音质下载与自动降级、纯 Rust QMC2 解密（.mflac/.mgg）、封面与 LRC 歌词落盘、
 并发下载队列、本地音乐库（添加时间倒序/手动排序/分组/重复检测清理）、歌单新建与
 导入 QQ/网易云歌单及批量下载、底部播放条与全屏歌词播放页（rodio 纯 Rust 播放
 FLAC/OGG/MP3/WAV）、6 套主题与背景图片自定义。界面为 GTK3 原生控件，
 不含 Electron / WebView / WebKit / Python / 网页壳。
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

PSTAGE="$(mktemp -d /tmp/youzi-portable.XXXXXX)"
PDIR="$PSTAGE/$PKG-$VER-linux-x64"; mkdir -p "$PDIR/assets"
install -m 755 "$BIN" "$PDIR/$PKG"
cp "$ROOT/assets/app-icon.png" "$ROOT/assets/logo.png" "$ROOT/assets/icon.png" "$PDIR/assets/"
cp "$ROOT/README.md" "$ROOT/使用说明.md" "$PDIR/"
cat > "$PDIR/run.sh" <<'RUN'
#!/bin/sh
cd "$(dirname "$0")"
exec ./youjmusic-native "$@"
RUN
chmod +x "$PDIR/run.sh"
tar -C "$PSTAGE" -czf "$OUT/${PKG}-${VER}-linux-x64.tar.gz" "$PKG-$VER-linux-x64"; echo "$OUT/${PKG}-${VER}-linux-x64.tar.gz"

SSTAGE="$(mktemp -d /tmp/youzi-src.XXXXXX)"
SDIR="$SSTAGE/$PKG-$VER"; mkdir -p "$SDIR/src" "$SDIR/assets"
cp "$ROOT/Cargo.toml" "$ROOT/Cargo.lock" "$ROOT/build_deb.sh" "$ROOT/README.md" "$ROOT/使用说明.md" "$ROOT/LICENSE" "$SDIR/"
cp "$ROOT"/src/*.rs "$SDIR/src/"
cp "$ROOT"/assets/* "$SDIR/assets/"
tar -C "$SSTAGE" -czf "$OUT/${PKG}-${VER}-src.tar.gz" "$PKG-$VER"; echo "$OUT/${PKG}-${VER}-src.tar.gz"
