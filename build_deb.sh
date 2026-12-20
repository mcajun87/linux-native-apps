#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "$0")" && pwd)"; OUT="${1:-$ROOT/dist}"; VER="1.0.0"; PKG="sevenzip-native"
BIN="$ROOT/target/release/$PKG"; [ -x "$BIN" ] || { echo "请先 cargo build --release --offline"; exit 1; }
STAGE="$(mktemp -d /tmp/sz-deb.XXXXXX)"; trap 'rm -rf "$STAGE"' EXIT
mkdir -p "$OUT" "$STAGE/DEBIAN" "$STAGE/usr/bin" "$STAGE/usr/lib/sevenzip-native" "$STAGE/usr/share/applications" "$STAGE/usr/share/icons/hicolor/512x512/apps" "$STAGE/usr/share/doc/$PKG"
install -m 755 "$BIN" "$STAGE/usr/bin/$PKG"; install -m 755 "$ROOT/assets/7zz" "$STAGE/usr/lib/sevenzip-native/7zz"
cp "$ROOT/assets/icon.png" "$STAGE/usr/share/icons/hicolor/512x512/apps/$PKG.png"
cat > "$STAGE/usr/share/applications/$PKG.desktop" <<'DESK'
[Desktop Entry]
Type=Application
Name=7-Zip 文件管理器
Name[zh_CN]=7-Zip 文件管理器
Name[en]=7-Zip File Manager
GenericName=压缩包与文件管理
Comment=纯 Rust + GTK3 原生界面，内置官方 7zz 26.02 引擎：浏览、添加、解压、测试压缩包
Exec=/usr/bin/sevenzip-native %f
Icon=sevenzip-native
Terminal=false
Categories=Utility;Archiving;FileTools;
MimeType=application/x-7z-compressed;application/zip;application/x-tar;application/gzip;application/x-xz;application/x-rar-compressed;application/vnd.debian.binary-package;
Keywords=7z;zip;rar;tar;archive;解压;压缩;
StartupWMClass=sevenzip-native
DESK
cat > "$STAGE/usr/share/doc/$PKG/README.md" <<'DOC'
# 7-Zip 文件管理器（Rust 原生版）v1.0.0

旧版是 Electron 壳；本版界面完全用 **Rust + GTK3** 重写，压缩引擎使用随包附带的官方 **7-Zip 26.02 Linux 版 `7zz`**（`/usr/lib/sevenzip-native/7zz`，GPL/LGPL），不含 Electron / Node / WebView。

功能：
- 双模式文件列表：普通目录浏览；双击 `.7z/.zip/.tar/.tar.gz/.xz/.rar/.iso/.deb/.rpm` 等压缩包进入浏览，支持逐级进入压缩包内目录。
- **添加到压缩包…**：多选文件/目录后另存为压缩包，按扩展名决定格式（`.7z`、`.zip`、`.tar`、`.tar.gz` 等）。
- **解压到…**：把当前压缩包全部内容解压到指定目录。
- **测试**：调用 `7zz t` 校验压缩包完整性；**信息**：输出技术信息。
- 底部实时日志显示完整 7zz 命令、输出与退出状态；后台线程执行，界面不卡死。
- 命令行：`sevenzip-native --list <压缩包>` 输出 7zz 技术列表；`--version`；`SEVENZIP_NATIVE_BIN` 可覆盖引擎路径。

安装：`sudo apt install -y ./sevenzip-native_1.0.0_amd64.deb`，应用菜单启动“7-Zip 文件管理器”。
DOC
SIZE_KB="$(du -sk "$STAGE/usr" | awk '{print $1}')"
cat > "$STAGE/DEBIAN/control" <<EOF2
Package: $PKG
Version: $VER
Section: utils
Priority: optional
Architecture: amd64
Installed-Size: $SIZE_KB
Depends: libgtk-3-0 | libgtk-3-0t64, fonts-noto-cjk
Maintainer: Local Build <build@localhost>
Description: 7-Zip 文件管理器（Linux 纯 Rust 原生重写）
 纯 Rust + GTK3 界面，内置官方 7zz 26.02：浏览目录与压缩包、添加、解压、测试、查看信息。
EOF2
cat > "$STAGE/DEBIAN/postinst" <<'POST'
#!/bin/sh
set -e
command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database -q /usr/share/applications >/dev/null 2>&1 || true
exit 0
POST
chmod 755 "$STAGE/DEBIAN/postinst"
DEB="$OUT/${PKG}_${VER}_amd64.deb"; dpkg-deb --build --root-owner-group "$STAGE" "$DEB" >/dev/null; echo "$DEB"; ls -lh "$DEB"
