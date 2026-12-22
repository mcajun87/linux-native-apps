#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"; mkdir -p dist
STAGE=$(mktemp -d); trap 'rm -rf "$STAGE"' EXIT
cp windows/target/x86_64-pc-windows-gnu/release/image-viewer-native-windows.exe "$STAGE/ImageViewerNative.exe"
cat > "$STAGE/使用说明.txt" <<'TXT'
看图王 Windows 原生版 1.0.0
纯 Rust + eframe 原生看图：打开 PNG/JPG/WebP/BMP/GIF，缩放/适应窗口/1:1、左旋右旋、水平垂直翻转、另存 PNG；图片解码使用原生 image crate，无 Electron/WebView/Python。
TXT
(cd "$STAGE" && zip -qr /home/user/audit-viewer/dist/ImageViewerNative_1.0.0_windows_x64.zip .)
