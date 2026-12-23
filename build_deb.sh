#!/bin/bash
set -e
cd "$(dirname "$0")"
VER=$(grep '^version' Cargo.toml | head -1 | cut -d'"' -f2)
export PATH="$HOME/.cargo/bin:$PATH"
cargo build --release --offline
STAGE="dist/stage"; rm -rf dist; mkdir -p "$STAGE/DEBIAN" "$STAGE/usr/bin" "$STAGE/usr/share/applications" "$STAGE/usr/share/icons/hicolor/256x256/apps" "$STAGE/usr/share/fonts/opentype/source-han-sans-cn"
install -m755 target/release/daily-checkin "$STAGE/usr/bin/daily-checkin"
install -m644 daily-checkin.desktop "$STAGE/usr/share/applications/daily-checkin.desktop"
install -m644 assets/icon-256.png "$STAGE/usr/share/icons/hicolor/256x256/apps/daily-checkin.png"
install -m644 assets/fonts/*.otf "$STAGE/usr/share/fonts/opentype/source-han-sans-cn/"
cat > "$STAGE/DEBIAN/control" <<EOF
Package: daily-checkin-native
Version: $VER
Section: utils
Priority: optional
Architecture: amd64
Maintainer: mcajun87 <mcajun87@users.noreply.github.com>
Depends: libgtk-3-0, libc6 (>= 2.34)
Description: 每日签到 Linux 原生版（纯 Rust + GTK3，无 WebView）
EOF
cat > "$STAGE/DEBIAN/postinst" <<'EOF'
#!/bin/sh
if command -v fc-cache >/dev/null 2>&1; then fc-cache -f >/dev/null 2>&1 || true; fi
if command -v update-desktop-database >/dev/null 2>&1; then update-desktop-database -q /usr/share/applications >/dev/null 2>&1 || true; fi
exit 0
EOF
chmod 755 "$STAGE/DEBIAN/postinst"
dpkg-deb --build --root-owner-group "$STAGE" "dist/daily-checkin-native_${VER}_amd64.deb" >/dev/null
ls -lh "dist/daily-checkin-native_${VER}_amd64.deb"
