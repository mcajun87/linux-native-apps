#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "$0")" && pwd)"; OUT="${1:-$ROOT/dist}"; VER="1.0.0"; PKG="foobar2000-plus-native"
BIN="$ROOT/target/release/$PKG"; [ -x "$BIN" ] || { echo "请先 cargo build --release --offline"; exit 1; }
STAGE="$(mktemp -d /tmp/fb-deb.XXXXXX)"; trap 'rm -rf "$STAGE"' EXIT
mkdir -p "$OUT" "$STAGE/DEBIAN" "$STAGE/usr/bin" "$STAGE/usr/share/applications" "$STAGE/usr/share/icons/hicolor/512x512/apps" "$STAGE/usr/share/doc/$PKG"
install -m 755 "$BIN" "$STAGE/usr/bin/$PKG"; cp "$ROOT/assets/icon.png" "$STAGE/usr/share/icons/hicolor/512x512/apps/$PKG.png"
cat > "$STAGE/usr/share/applications/$PKG.desktop" <<'DESK'
[Desktop Entry]
Type=Application
Name=foobar2000 Plus
Name[zh_CN]=foobar2000 Plus
GenericName=高级音频播放与转换
Comment=纯 Rust + GTK3 原生界面：播放列表、标签编辑、FLAC/MP3/WAV/OGG/Opus/AAC 转换、EBU R128 响度分析
Exec=/usr/bin/foobar2000-plus-native %F
Icon=foobar2000-plus-native
Terminal=false
Categories=AudioVideo;Audio;Player;
MimeType=audio/mpeg;audio/flac;audio/x-wav;audio/ogg;audio/mp4;audio/x-ape;
Keywords=foobar;audio;music;player;音乐;播放器;转换;标签;
StartupWMClass=foobar2000-plus-native
DESK
cat > "$STAGE/usr/share/doc/$PKG/README.md" <<'DOC'
# foobar2000 Plus（Rust 原生版）v1.0.0

纯 **Rust + GTK3** 桌面音频工具，不含 Electron / WebView / Python。播放调用系统 ffplay，元数据/标签/转码/响度分析调用 ffmpeg/ffprobe（依赖：`ffmpeg`）。

功能：
- **播放列表**：添加多文件/整个文件夹；ffprobe 读取标题、艺术家、专辑、时长、格式；双击播放、上一首/下一首、暂停/继续（SIGSTOP/SIGCONT）、停止、播放结束自动下一首；顶部 Now Playing 与进度条。
- **标签编辑**：读取/写入标题、艺术家、专辑、流派、年份、备注；写入使用 `ffmpeg -c copy -metadata` 无损重封装后原子替换。
- **格式转换**：FLAC 无损 / MP3（128–320k）/ WAV PCM 16bit / OGG Vorbis / Opus / AAC M4A；选择选中项或全部，输出到源目录或指定目录，实时日志与进度条。
- **音频分析**：EBU R128 响度（Integrated LUFS / LRA / True Peak）与完整 ffprobe 信息。
- 命令行：`foobar2000-plus-native --version`，可带音频文件/文件夹启动。

安装：`sudo apt install -y ./foobar2000-plus-native_1.0.0_amd64.deb`。
DOC
SIZE_KB="$(du -sk "$STAGE/usr" | awk '{print $1}')"
cat > "$STAGE/DEBIAN/control" <<EOF2
Package: $PKG
Version: $VER
Section: sound
Priority: optional
Architecture: amd64
Installed-Size: $SIZE_KB
Depends: libgtk-3-0 | libgtk-3-0t64, ffmpeg, fonts-noto-cjk
Maintainer: Local Build <build@localhost>
Description: foobar2000 Plus（Linux 纯 Rust 原生重写）
 纯 Rust + GTK3：播放列表、标签编辑、格式转换（FLAC/MP3/WAV/OGG/Opus/AAC）、EBU R128 响度分析。
EOF2
cat > "$STAGE/DEBIAN/postinst" <<'POST'
#!/bin/sh
set -e
command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database -q /usr/share/applications >/dev/null 2>&1 || true
exit 0
POST
chmod 755 "$STAGE/DEBIAN/postinst"
DEB="$OUT/${PKG}_${VER}_amd64.deb"; dpkg-deb --build --root-owner-group "$STAGE" "$DEB" >/dev/null; echo "$DEB"; ls -lh "$DEB"
