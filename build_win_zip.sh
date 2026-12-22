#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"; mkdir -p dist
STAGE=$(mktemp -d); trap 'rm -rf "$STAGE"' EXIT
cp windows/target/x86_64-pc-windows-gnu/release/foobar2000-plus-native-windows.exe "$STAGE/Foobar2000Plus.exe"
cat > "$STAGE/使用说明.txt" <<'TXT'
foobar2000 Plus Windows 原生版 1.0.0
纯 Rust + eframe 原生播放器：播放列表、ID3v2/WAV 元数据读取、WAV 使用 winmm 原生播放；若 PATH 中有 ffplay/ffmpeg 则支持更多格式播放、MP3/FLAC/WAV 转换与 EBU R128 响度分析。
TXT
(cd "$STAGE" && zip -qr /home/user/audit-foobar/dist/Foobar2000Plus_1.0.0_windows_x64.zip .)
