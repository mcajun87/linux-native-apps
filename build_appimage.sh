#!/bin/bash
set -e
cd "$(dirname "$0")"
VER=1.3.1; PKG=aivideo-forge-native
export PATH="$HOME/.cargo/bin:$PATH"
[ -x "target/release/$PKG" ] || cargo build --release --offline
TOOL="${APPIMAGETOOL:-$HOME/.local/lib/squashfs-root/AppRun}"
APPDIR=$(mktemp -d /tmp/workbox-appdir.XXXXXX); trap 'rm -rf "$APPDIR"' EXIT
mkdir -p "$APPDIR/usr/bin" "$APPDIR/usr/share/applications" "$APPDIR/usr/share/icons/hicolor/256x256/apps" "$APPDIR/usr/share/fonts/opentype/source-han-sans-cn"
install -m755 "target/release/$PKG" "$APPDIR/usr/bin/$PKG"
install -m644 assets/app-icon.png "$APPDIR/$PKG.png"
cp "$APPDIR/$PKG.png" "$APPDIR/usr/share/icons/hicolor/256x256/apps/$PKG.png"
install -m644 "$PKG.desktop" "$APPDIR/$PKG.desktop"
cp "$APPDIR/$PKG.desktop" "$APPDIR/usr/share/applications/$PKG.desktop"
cp assets/fonts/*.otf "$APPDIR/usr/share/fonts/opentype/source-han-sans-cn/"
cat > "$APPDIR/AppRun" <<'EOF'
#!/bin/sh
HERE="$(dirname "$(readlink -f "$0")")"
exec "$HERE/usr/bin/aivideo-forge-native" "$@"
EOF
chmod +x "$APPDIR/AppRun"
mkdir -p dist
ARCH=x86_64 "$TOOL" "$APPDIR" "dist/${PKG}_${VER}_x86_64.AppImage"
chmod +x "dist/${PKG}_${VER}_x86_64.AppImage"
echo "dist/${PKG}_${VER}_x86_64.AppImage"
