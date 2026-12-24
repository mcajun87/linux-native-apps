#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "$0")" && pwd)"; OUT="${1:-$ROOT/dist}"; VER="2.0.0"; PKG="sevenzip-native"
BIN="$ROOT/target/release/$PKG"; [ -x "$BIN" ] || { echo "请先 cargo build --release --offline"; exit 1; }
STAGE="$(mktemp -d /tmp/sz-deb.XXXXXX)"; trap 'rm -rf "$STAGE"' EXIT
mkdir -p "$OUT" "$STAGE/DEBIAN" "$STAGE/usr/bin" "$STAGE/usr/lib/sevenzip-native" "$STAGE/usr/share/applications" "$STAGE/usr/share/icons/hicolor/512x512/apps" "$STAGE/usr/share/doc/$PKG" "$STAGE/usr/share/sevenzip-native"
install -m 755 "$BIN" "$STAGE/usr/bin/$PKG"; install -m 755 "$ROOT/assets/7zz" "$STAGE/usr/lib/sevenzip-native/7zz"
cp "$ROOT/assets/icon.png" "$STAGE/usr/share/icons/hicolor/512x512/apps/$PKG.png"
cp -r "$ROOT/assets/icons" "$STAGE/usr/share/sevenzip-native/"
cat > "$STAGE/usr/share/applications/$PKG.desktop" <<'DESK'
[Desktop Entry]
Type=Application
Name=7-Zip 文件管理器
Name[zh_CN]=7-Zip 文件管理器
Name[en]=7-Zip File Manager
GenericName=压缩包与文件管理
Comment=纯 Rust + GTK3 原生界面，内置官方 7zz 26.06 引擎：经典 7zFM 界面、浏览、添加、解压、复制/移动/删除、测试、信息
Exec=/usr/bin/sevenzip-native %f
Icon=sevenzip-native
Terminal=false
Categories=Utility;Archiving;FileTools;
MimeType=application/x-7z-compressed;application/zip;application/x-tar;application/gzip;application/x-xz;application/x-rar-compressed;application/vnd.debian.binary-package;
Keywords=7z;zip;rar;tar;archive;解压;压缩;
StartupWMClass=sevenzip-native
DESK
cat > "$STAGE/usr/share/doc/$PKG/README.md" <<'DOC'
# 7-Zip 文件管理器（Rust 原生版）v2.0.0

本版界面完全用 **Rust + GTK3** 重写，压缩引擎使用随包附带的官方 **7-Zip 26.06 Linux 版 `7zz`**（`/usr/lib/sevenzip-native/7zz`，GPL/LGPL），不含 Electron / Node / WebView / Python。界面布局、官方工具栏图标、格式图标、菜单、路径栏、列表列、状态栏与添加/提取对话框均对照官方 7-Zip 26.06 `7zFM`。

功能：
- 经典 7zFM 主窗口：菜单栏（文件/编辑/查看/书签/工具/帮助）、7 个带官方图标工具栏按钮（添加/解压/测试/复制/移动/删除/信息）、可编辑地址栏、名称/大小/修改时间/创建时间/属性/注释列表列、状态栏，无多余常驻日志面板。
- 双模式文件列表：普通目录浏览；双击压缩包进入浏览并逐级进入内部目录；官方格式图标（7z/zip/rar/tar/gz/xz/bz2/iso/deb/rpm/wim/zst 等）。
- **添加**：官方字段布局，支持 7z/zip/tar/gzip/bzip2/xz/wim、压缩等级、方法、字典/单词/固实块、线程、分卷、密码与 AES 加密/加密文件名。
- **解压**：支持解压到指定目录、完整路径/无路径、覆盖模式、消除重复根文件夹、密码，以及只解压选中条目。
- **复制/移动/删除**：文件系统与压缩包内均可用；**测试**、**信息/属性**、**计算校验值**、**基准测试**、**选项**、**书签**、创建文件夹/文件、重命名、后退/前进。
- 加密压缩包打开时原生密码输入框；后台线程执行 7zz 并显示脉冲进度窗口。
- 命令行：`sevenzip-native --list <压缩包>` 输出 7zz 技术列表；`--version`；`SEVENZIP_NATIVE_BIN` 可覆盖引擎路径。

安装：`sudo apt install -y ./sevenzip-native_2.0.0_amd64.deb`，应用菜单启动“7-Zip 文件管理器”。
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
 纯 Rust + GTK3 界面，内置官方 7zz 26.06：照官方 7zFM 的经典菜单/工具栏/图标/对话框，支持浏览、添加、解压、复制、移动、删除、测试、查看信息。
EOF2
cat > "$STAGE/DEBIAN/postinst" <<'POST'
#!/bin/sh
set -e
command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database -q /usr/share/applications >/dev/null 2>&1 || true
exit 0
POST
chmod 755 "$STAGE/DEBIAN/postinst"
DEB="$OUT/${PKG}_${VER}_amd64.deb"; dpkg-deb --build --root-owner-group "$STAGE" "$DEB" >/dev/null; echo "$DEB"; ls -lh "$DEB"
