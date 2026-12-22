#!/usr/bin/env bash
# 生成 Linux x86_64 AppImage（纯 Rust 原生二进制，不内嵌 WebView）
set -euo pipefail
export PATH="$HOME/.cargo/bin:$PATH"
cd "$(dirname "$0")"
VER=$(grep -m1 '^version' Cargo.toml | sed -E 's/.*"([^"]+)".*/\1/')
CARGO_NET_OFFLINE=true cargo build --release
APPDIR=$(mktemp -d /tmp/macang-appimage.XXXXXX)
trap 'rm -rf "$APPDIR"' EXIT
install -d "$APPDIR/usr/bin" "$APPDIR/usr/share/applications" "$APPDIR/usr/share/icons/hicolor/256x256/apps"
install -m755 target/release/macang-desktop "$APPDIR/usr/bin/macang-store"
install -m644 assets/icon.png "$APPDIR/usr/share/icons/hicolor/256x256/apps/macang.png"
cp assets/icon.png "$APPDIR/macang.png"
cat > "$APPDIR/macang.desktop" <<'EOF'
[Desktop Entry]
Type=Application
Name=码仓商店
Name[en]=Macang
Comment=原生全中文 GitHub 客户端（Rust + egui）
Exec=macang-store
Icon=macang
Terminal=false
Categories=Development;Network;
StartupWMClass=macang-store
EOF
cp "$APPDIR/macang.desktop" "$APPDIR/usr/share/applications/macang.desktop"
cat > "$APPDIR/AppRun" <<'EOF'
#!/bin/sh
HERE="$(dirname "$(readlink -f "$0")")"
export LD_LIBRARY_PATH="$HERE/usr/lib:${LD_LIBRARY_PATH:-}"
exec "$HERE/usr/bin/macang-store" "$@"
EOF
chmod +x "$APPDIR/AppRun"
TOOL="${APPIMAGETOOL:-/tmp/squashfs-root/AppRun}"
mkdir -p dist
ARCH=x86_64 "$TOOL" "$APPDIR" "dist/MacangStore_${VER}_x86_64.AppImage"
chmod +x "dist/MacangStore_${VER}_x86_64.AppImage"
echo "dist/MacangStore_${VER}_x86_64.AppImage"
