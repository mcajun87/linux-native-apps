#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"; mkdir -p dist
STAGE=$(mktemp -d); trap 'rm -rf "$STAGE"' EXIT
cp windows/target/x86_64-pc-windows-gnu/release/toolbox-native-windows.exe "$STAGE/ToolboxNative.exe"
cat > "$STAGE/使用说明.txt" <<'TXT'
图吧工具箱 CE Windows 原生版 3.0.0
纯 Rust + eframe 原生程序：硬件信息（PowerShell CIM 查询 CPU/内存/系统/显卡/主板/BIOS）、单线程整数跑分、64MB 磁盘写入测速、存储概览、环境变量、工具目录。
TXT
(cd "$STAGE" && zip -qr /home/user/audit-toolbox/dist/ToolboxNative_3.0.0_windows_x64.zip .)
