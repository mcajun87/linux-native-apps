#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "$0")" && pwd)"
OUT="${1:-$ROOT/dist}"
VER="2.0.0"
PKG="bangumitoday-native"
BIN="$ROOT/target/release/$PKG"
[ -x "$BIN" ] || { echo "请先 cargo build --release --offline"; exit 1; }
mkdir -p "$OUT"

STAGE="$(mktemp -d /tmp/bangumitoday-deb.XXXXXX)"; trap 'rm -rf "$STAGE"' EXIT
chmod 755 "$STAGE"
mkdir -p "$STAGE/DEBIAN" "$STAGE/usr/bin" "$STAGE/usr/share/applications" "$STAGE/usr/share/icons/hicolor/512x512/apps" "$STAGE/usr/share/icons/hicolor/256x256/apps" "$STAGE/usr/share/doc/$PKG"
install -m 755 "$BIN" "$STAGE/usr/bin/$PKG"
cp "$ROOT/assets/app-icon.png" "$STAGE/usr/share/icons/hicolor/512x512/apps/$PKG.png"
cp "$ROOT/assets/icon.png" "$STAGE/usr/share/icons/hicolor/256x256/apps/$PKG.png"
cat > "$STAGE/usr/share/applications/$PKG.desktop" <<'DESK'
[Desktop Entry]
Type=Application
Name=BangumiToday 追番中心
Name[zh_CN]=BangumiToday 番组日历
GenericName=Bangumi 动画追番原生客户端
Comment=纯 Rust + GTK3 原生追番中心：放送日历、排行榜、搜索、RSS/BMF、AniPlay 规则化追番订阅、Nyaa 资源搜索、MKV 轨道工坊、下载与播放
Exec=/usr/bin/bangumitoday-native
Icon=bangumitoday-native
Terminal=false
Categories=AudioVideo;Video;Network;Utility;
Keywords=bangumi;anime;calendar;rss;bmf;anibt;mikan;番组;动画;追番;
StartupWMClass=bangumitoday-native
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
Recommends: ffmpeg | mpv
Maintainer: Local Build <build@localhost>
Description: BangumiToday 原生版（Linux 纯 Rust 重写，GTK3）
 按 BTMuli/BangumiToday 源码语义重做的番组动画桌面客户端：放送日历（周一至周日、修仙模式）、
 排行榜（趋势/评分、年份月份筛选）、多条件搜索、条目详情与逐集看过、本地收藏与 Token 账号同步、
 BMF 工作台、AniBT/Mikan/Comicat/Anime Garden 资源聚合、HTTP 种子下载队列与外部播放器播放记录、
 深浅主题与镜像设置；纯 Rust + GTK3，不含 Electron/WebView/网页壳。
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

# 便携包
PSTAGE="$(mktemp -d /tmp/bangumitoday-portable.XXXXXX)"; trap 'rm -rf "$STAGE" "$PSTAGE"' EXIT
PDIR="$PSTAGE/$PKG-$VER-linux-x64"; mkdir -p "$PDIR/assets"
install -m 755 "$BIN" "$PDIR/$PKG"
cp "$ROOT/assets/app-icon.png" "$ROOT/assets/icon.png" "$PDIR/assets/"
cp "$ROOT/README.md" "$ROOT/使用说明.md" "$PDIR/"
cat > "$PDIR/run.sh" <<'RUN'
#!/bin/sh
cd "$(dirname "$0")"
exec ./bangumitoday-native "$@"
RUN
chmod +x "$PDIR/run.sh"
tar -C "$PSTAGE" -czf "$OUT/${PKG}-${VER}-linux-x64.tar.gz" "$PKG-$VER-linux-x64"; echo "$OUT/${PKG}-${VER}-linux-x64.tar.gz"

# 源码包（不含 target）
SSTAGE="$(mktemp -d /tmp/bangumitoday-src.XXXXXX)"; trap 'rm -rf "$STAGE" "$PSTAGE" "$SSTAGE"' EXIT
SDIR="$SSTAGE/$PKG-$VER"; mkdir -p "$SDIR/src" "$SDIR/assets"
cp "$ROOT/Cargo.toml" "$ROOT/Cargo.lock" "$ROOT/build_deb.sh" "$ROOT/README.md" "$ROOT/使用说明.md" "$SDIR/"
cp "$ROOT"/src/*.rs "$SDIR/src/"
cp "$ROOT"/assets/* "$SDIR/assets/"
tar -C "$SSTAGE" -czf "$OUT/${PKG}-${VER}-src.tar.gz" "$PKG-$VER"; echo "$OUT/${PKG}-${VER}-src.tar.gz"