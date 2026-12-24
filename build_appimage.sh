#!/usr/bin/env bash
# 构建豆包电脑版 3.10.1 便携 AppImage（纯 Rust + GTK3，不内嵌网页）
set -euo pipefail
ROOT="$(cd "$(dirname "$0")" && pwd)"
OUT="${1:-$ROOT/dist}"
VER="3.10.1"
BIN="$ROOT/target/release/doubao-desktop"
WORKER="$ROOT/target/release/doubao-worker"
[ -x "$BIN" ] || { echo "找不到 target/release/doubao-desktop，请先 cargo build --release"; exit 1; }
[ -x "$WORKER" ] || { echo "找不到 target/release/doubao-worker"; exit 1; }
APP="$ROOT/dist/AppDir"; rm -rf "$APP"
mkdir -p "$APP/usr/bin" "$APP/usr/share/applications" "$APP/usr/share/icons/hicolor/512x512/apps"
install -m 755 "$BIN" "$APP/usr/bin/doubao-desktop"
install -m 755 "$WORKER" "$APP/usr/bin/doubao-worker"
cp "$ROOT/assets/icon.png" "$APP/doubao-desktop.png"
cp "$ROOT/assets/icon.png" "$APP/usr/share/icons/hicolor/512x512/apps/doubao-desktop.png"
cp "$ROOT/assets/doubao-desktop.desktop" "$APP/doubao-desktop.desktop"
cp "$ROOT/assets/doubao-desktop.desktop" "$APP/usr/share/applications/doubao-desktop.desktop"
cat > "$APP/AppRun" <<'RUN'
#!/bin/sh
HERE="$(dirname "$(readlink -f "$0")")"
export DOUBAO_WORKER="$HERE/usr/bin/doubao-worker"
exec "$HERE/usr/bin/doubao-desktop" "$@"
RUN
chmod +x "$APP/AppRun"
ARCH=x86_64 /home/user/.local/lib/squashfs-root/AppRun "$APP" "$OUT/Doubao_Desktop_${VER}_x86_64.AppImage" 2>&1 | tail -2
rm -rf "$APP"
echo "$OUT/Doubao_Desktop_${VER}_x86_64.AppImage"
