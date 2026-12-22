#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"; mkdir -p dist
STAGE=$(mktemp -d); trap 'rm -rf "$STAGE"' EXIT
cp windows/target/x86_64-pc-windows-gnu/release/thinkpad-native-windows.exe "$STAGE/ThinkPadManager.exe"
cat > "$STAGE/使用说明.txt" <<'TXT'
ThinkPad 电脑管家 Windows 原生版 2.0.1
纯 Rust + eframe、Lenovo Vantage 风格原生界面：PowerShell CIM 读取硬件与 Win32_Battery 电池、powercfg 真实切换节能/平衡/高性能电源计划、只读查看注册表 Run 启动项。
未内置 ThinkPad EC 驱动，不提供 80% 充电阈值/风扇转速控制。
TXT
(cd "$STAGE" && zip -qr /home/user/audit-thinkpad/dist/ThinkPadManager_2.0.1_windows_x64.zip .)
