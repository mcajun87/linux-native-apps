#!/bin/bash
set -e
cd "$(dirname "$0")"
VER="0.13.0"; PKG="jvideo-native"
export PATH="$HOME/.cargo/bin:$PATH"
[ -x "target/release/$PKG" ] || cargo build --release --offline
TOOL="${APPIMAGETOOL:-$HOME/.local/lib/squashfs-root/AppRun}"
APPDIR=$(mktemp -d /tmp/jvideo-appdir.XXXXXX); trap 'rm -rf "$APPDIR"' EXIT
mkdir -p "$APPDIR/usr/bin" "$APPDIR/usr/share/applications" "$APPDIR/usr/share/icons/hicolor/512x512/apps" "$APPDIR/usr/share/jvideo-native" "$APPDIR/usr/share/fonts/opentype/source-han-sans-cn"
install -m755 "target/release/$PKG" "$APPDIR/usr/bin/$PKG"
install -m644 assets/icons/app.png "$APPDIR/$PKG.png"
cp "$APPDIR/$PKG.png" "$APPDIR/usr/share/icons/hicolor/512x512/apps/$PKG.png"
cp -r assets/icons assets/video "$APPDIR/usr/share/jvideo-native/"
cp assets/fonts/*.otf "$APPDIR/usr/share/fonts/opentype/source-han-sans-cn/"
cat > "$APPDIR/$PKG.desktop" <<'DESK'
[Desktop Entry]
Type=Application
Name=Jvideo 影音中心
GenericName=影音中心
Comment=纯 Rust + GTK3 原生影音客户端：B站 / 网易云音乐 / 抖音 / 红果短剧 / 番茄小说 / 微信读书
Exec=jvideo-native
Icon=jvideo-native
Terminal=false
Categories=AudioVideo;Video;Audio;Network;
StartupWMClass=jvideo-native
DESK
cp "$APPDIR/$PKG.desktop" "$APPDIR/usr/share/applications/$PKG.desktop"
cat > "$APPDIR/AppRun" <<'EOF'
#!/bin/sh
HERE="$(dirname "$(readlink -f "$0")")"
export XDG_DATA_DIRS="$HERE/usr/share:${XDG_DATA_DIRS:-/usr/local/share:/usr/share}"
exec "$HERE/usr/bin/jvideo-native" "$@"
EOF
chmod +x "$APPDIR/AppRun"
mkdir -p dist
ARCH=x86_64 "$TOOL" "$APPDIR" "dist/${PKG}_${VER}_x86_64.AppImage"
chmod +x "dist/${PKG}_${VER}_x86_64.AppImage"
echo "dist/${PKG}_${VER}_x86_64.AppImage"
