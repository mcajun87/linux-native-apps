#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
mkdir -p dist
STAGE=$(mktemp -d); trap 'rm -rf "$STAGE"' EXIT
cp windows/target/x86_64-pc-windows-gnu/release/sevenzip-native-windows.exe "$STAGE/SevenZipNative.exe"
cat > "$STAGE/使用说明.txt" <<'TXT'
7-Zip 文件管理器 Windows 原生版 1.0.0
纯 Rust + eframe 原生桌面程序，使用 Windows 自带 bsdtar（tar.exe）浏览 ZIP/TAR/7Z 等压缩包、解压、把目录打包为 ZIP；不含 Electron/WebView/Python。
运行 SevenZipNative.exe 即可。
TXT
(cd "$STAGE" && zip -qr /home/user/audit-7z/dist/SevenZipNative_1.0.0_windows_x64.zip .)
echo dist/SevenZipNative_1.0.0_windows_x64.zip
