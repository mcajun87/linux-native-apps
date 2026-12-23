#!/bin/bash
set -e
cd "$(dirname "$0")"
VER=$(grep '^version' Cargo.toml | head -1 | cut -d'"' -f2)
export PATH="$HOME/.cargo/bin:$PATH"
cargo build --release --offline
TOOL="${APPIMAGETOOL:-$HOME/.local/lib/squashfs-root/AppRun}"
APPDIR=$(mktemp -d /tmp/checkin-appdir.XXXXXX); trap 'rm -rf "$APPDIR"' EXIT
mkdir -p "$APPDIR/usr/bin" "$APPDIR/usr/share/applications" "$APPDIR/usr/share/icons/hicolor/256x256/apps"
install -m755 target/release/daily-checkin "$APPDIR/usr/bin/daily-checkin"
install -m644 daily-checkin.desktop "$APPDIR/daily-checkin.desktop"
cp "$APPDIR/daily-checkin.desktop" "$APPDIR/usr/share/applications/daily-checkin.desktop"
install -m644 assets/icon-256.png "$APPDIR/daily-checkin.png"
cp "$APPDIR/daily-checkin.png" "$APPDIR/usr/share/icons/hicolor/256x256/apps/daily-checkin.png"
cat > "$APPDIR/AppRun" <<'EOF'
#!/bin/sh
HERE="$(dirname "$(readlink -f "$0")")"
exec "$HERE/usr/bin/daily-checkin" "$@"
EOF
chmod +x "$APPDIR/AppRun"
mkdir -p dist
ARCH=x86_64 "$TOOL" "$APPDIR" "dist/daily-checkin-native_${VER}_x86_64.AppImage"
chmod +x "dist/daily-checkin-native_${VER}_x86_64.AppImage"
echo "dist/daily-checkin-native_${VER}_x86_64.AppImage"
