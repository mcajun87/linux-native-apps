#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "$0")" && pwd)"; OUT="${1:-$ROOT/dist}"; VER="1.0.0"; PKG="odin-assistant"
BIN="$ROOT/target/release/$PKG"; [ -x "$BIN" ] || { echo "请先 cargo build --release --offline"; exit 1; }
STAGE="$(mktemp -d /tmp/odin-deb.XXXXXX)"; trap 'rm -rf "$STAGE"' EXIT
mkdir -p "$OUT" "$STAGE/DEBIAN" "$STAGE/usr/bin" "$STAGE/usr/share/applications" "$STAGE/usr/share/icons/hicolor/512x512/apps" "$STAGE/usr/share/doc/$PKG"
install -m 755 "$BIN" "$STAGE/usr/bin/$PKG"; strip --strip-unneeded "$STAGE/usr/bin/$PKG" 2>/dev/null || true
cp "$ROOT/assets/icon.png" "$STAGE/usr/share/icons/hicolor/512x512/apps/$PKG.png"
cat > "$STAGE/usr/share/applications/$PKG.desktop" <<'DESK'
[Desktop Entry]
Type=Application
Name=搞机助手
Name[zh_CN]=搞机助手（Odin4 线刷）
Name[en]=Odin Assistant
GenericName=Android 刷机与 ADB 工具
Comment=纯 Rust + GTK3：odin4 线刷（BL/AP/CP/CSC）+ ADB 快捷工具
Exec=/usr/bin/odin-assistant
Icon=odin-assistant
Terminal=false
Categories=System;Utility;Development;
Keywords=Odin;odin4;ADB;三星;刷机;搞机助手;
StartupWMClass=odin-assistant
DESK
cat > "$STAGE/usr/share/doc/$PKG/README.md" <<'DOC'
# 搞机助手（Odin4 线刷 + ADB 快捷工具）v1.0.0

纯 Rust + GTK3 原生 GTK 界面；不内嵌网页。底层刷机调用 Linux 原生 **odin4**（`Llucs/odin4` v7.3.1，Thor USB 协议），
ADB 快捷操作调用系统 `adb` / `fastboot`。

## 功能
- 后端检测：显示 odin4 / adb / fastboot 路径与版本；启动时自动提示缺失项。
- **Odin4 线刷**：BL / AP / CP / CSC / UMS 固件文件选择、可选指定 USB 设备路径、选项：
  `--check-only`（仅校验 PIT/固件，不写入）、`--reboot`、`--redownload`、`--allow-unknown`、`--efs-clear`、`--bl-update`。
  实际刷入前必须经过确认对话框；日志实时显示 odin4 输出；可停止（杀进程组）。
- **ADB 快捷工具**：设备序列号（留空自动）、查看设备信息（`adb devices -l`）、重启系统 / Recovery / Bootloader / Download、安装 APK。
- **检测设备**：依次运行 `adb devices -l`、`fastboot devices`、`odin4 -l`。
- 命令行：`odin-assistant --detect`（打印 odin4/adb/fastboot/heimdall 检测结果）、`--version`。

## 安装 odin4 与权限
- 从 `https://github.com/Llucs/odin4/releases` 下载 Linux 版本并放入 PATH（如 `/usr/local/bin/odin4`）。
- USB 权限：将 `odin4` 仓库的 `udev/60-odin4.rules` 复制到 `/etc/udev/rules.d/60-odin4.rules` 并执行 `sudo udevadm control --reload-rules && sudo udevadm trigger`。
- 本 deb 推荐安装 `adb`、`fastboot`，但不会自动拉取大型 Android SDK。
- 现代三星 Download Mode 机型优先 odin4；旧机型可另用 heimdall。刷机有风险，请确认固件与机型完全匹配并提前备份数据。
DOC
SIZE_KB="$(du -sk "$STAGE/usr" | awk '{print $1}')"
cat > "$STAGE/DEBIAN/control" <<EOF
Package: $PKG
Version: $VER
Section: utils
Priority: optional
Architecture: amd64
Installed-Size: $SIZE_KB
Depends: libgtk-3-0 | libgtk-3-0t64, fonts-noto-cjk
Recommends: adb, fastboot
Suggests: heimdall-flash, android-tools-adb
Maintainer: Local Build <build@localhost>
Description: 搞机助手（Odin4 线刷 + ADB 快捷工具）
 纯 Rust + GTK3 原生刷机界面：选择 BL/AP/CP/CSC 固件、校验、确认后调用 odin4 刷入；附带 ADB 重启/安装 APK/设备检测。
EOF
cat > "$STAGE/DEBIAN/postinst" <<'POST'
#!/bin/sh
set -e
command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database -q /usr/share/applications >/dev/null 2>&1 || true
exit 0
POST
chmod 755 "$STAGE/DEBIAN/postinst"
DEB="$OUT/${PKG}_${VER}_amd64.deb"; dpkg-deb --build --root-owner-group "$STAGE" "$DEB" >/dev/null; echo "$DEB"; ls -lh "$DEB"
