#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "$0")" && pwd)"; OUT="${1:-$ROOT/dist}"; VER="2.2.0"; PKG="foobar2000-plus-native"
BIN="$ROOT/target/release/$PKG"; [ -x "$BIN" ] || { echo "请先 cargo build --release --offline"; exit 1; }
STAGE="$(mktemp -d /tmp/fb-deb.XXXXXX)"; trap 'rm -rf "$STAGE"' EXIT
mkdir -p "$OUT" "$STAGE/DEBIAN" "$STAGE/usr/bin" "$STAGE/usr/lib/$PKG" "$STAGE/usr/share/foobar2000-plus-native/monkey/official/buttons" "$STAGE/usr/share/applications" "$STAGE/usr/share/icons/hicolor/512x512/apps" "$STAGE/usr/share/doc/$PKG"
install -m 755 "$BIN" "$STAGE/usr/bin/$PKG"
install -m 755 "$ROOT/assets/monkey/bin/mac" "$STAGE/usr/lib/$PKG/mac"
install -m 755 "$ROOT/assets/monkey/lib/libMAC.so.17" "$STAGE/usr/lib/$PKG/libMAC.so.17"
install -m 644 "$ROOT/assets/monkey/official/app.png" "$ROOT/assets/monkey/official/monkey_watermark.png" "$STAGE/usr/share/foobar2000-plus-native/monkey/official/"
install -m 644 "$ROOT"/assets/monkey/official/buttons/*.png "$STAGE/usr/share/foobar2000-plus-native/monkey/official/buttons/"
install -m 644 "$ROOT/assets/icon.png" "$STAGE/usr/share/foobar2000-plus-native/icon.png"
install -m 644 "$ROOT/assets/icon.png" "$STAGE/usr/share/icons/hicolor/512x512/apps/$PKG.png"
cat > "$STAGE/usr/share/applications/$PKG.desktop" <<'DESK'
[Desktop Entry]
Type=Application
Name=foobar2000 Plus
Name[zh_CN]=foobar2000 Plus
GenericName=高级音频播放与转换
Comment=按官方 foobar2000 v2.25.10（foobox8 浅色布局）重做的纯 Rust + GTK3 原生播放器：播放列表、标签编辑、转换、EBU R128 分析
Exec=/usr/bin/foobar2000-plus-native %F
Icon=foobar2000-plus-native
Terminal=false
Categories=AudioVideo;Audio;Player;
MimeType=audio/mpeg;audio/flac;audio/x-wav;audio/ogg;audio/mp4;audio/x-ape;
Keywords=foobar;audio;music;player;音乐;播放器;转换;标签;
StartupWMClass=foobar2000-plus-native
DESK
cp "$ROOT/README.md" "$STAGE/usr/share/doc/$PKG/README.md"
SIZE_KB="$(du -sk "$STAGE/usr" | awk '{print $1}')"
cat > "$STAGE/DEBIAN/control" <<EOF2
Package: $PKG
Version: $VER
Section: sound
Priority: optional
Architecture: amd64
Installed-Size: $SIZE_KB
Depends: libgtk-3-0 | libgtk-3-0t64, ffmpeg, fonts-noto-cjk
Maintainer: Local Build <build@localhost>
Description: foobar2000 Plus 2.2.0（Linux 纯 Rust + GTK3 原生版）
 对照官方 foobar2000 v2.25.10 汉化版 foobox8 浅色布局重做界面：
 左侧播放列表标签与过滤、右侧按专辑分组播放列表、封面/状态/标题/艺术家列；
 真实播放、标签编辑、FLAC/MP3/WAV/OGG/Opus/AAC 转换、EBU R128 响度分析；
 内嵌 Monkey's Audio 无损工具（官方 MAC 13.72 引擎，WAV⇄APE 压缩/解压/校验）。
EOF2
cat > "$STAGE/DEBIAN/postinst" <<'POST'
#!/bin/sh
set -e
command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database -q /usr/share/applications >/dev/null 2>&1 || true
exit 0
POST
chmod 755 "$STAGE/DEBIAN/postinst"
DEB="$OUT/${PKG}_${VER}_amd64.deb"; dpkg-deb --build --root-owner-group "$STAGE" "$DEB" >/dev/null; echo "$DEB"; ls -lh "$DEB"
