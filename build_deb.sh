#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "$0")" && pwd)"; OUT="${1:-$ROOT/dist}"; VER="1.0.0"; PKG="toolbox-native"
BIN="$ROOT/target/release/$PKG"; [ -x "$BIN" ] || { echo "请先 cargo build --release --offline"; exit 1; }
STAGE="$(mktemp -d /tmp/tb-deb.XXXXXX)"; trap 'rm -rf "$STAGE"' EXIT
mkdir -p "$OUT" "$STAGE/DEBIAN" "$STAGE/usr/bin" "$STAGE/usr/share/applications" "$STAGE/usr/share/icons/hicolor/512x512/apps" "$STAGE/usr/share/doc/$PKG"
install -m 755 "$BIN" "$STAGE/usr/bin/$PKG"; cp "$ROOT/assets/icon.png" "$STAGE/usr/share/icons/hicolor/512x512/apps/$PKG.png"
cat > "$STAGE/usr/share/applications/$PKG.desktop" <<'DESK'
[Desktop Entry]
Type=Application
Name=图吧工具箱
Name[zh_CN]=图吧工具箱
Name[en]=Toolbox
GenericName=硬件检测与系统工具
Comment=纯 Rust + GTK3 原生硬件检测工具：硬件概览、存储分区、温度传感器、内存信息、磁盘写入测速、系统诊断
Exec=/usr/bin/toolbox-native
Icon=toolbox-native
Terminal=false
Categories=System;Utility;
Keywords=hardware;toolbox;硬件;图吧;测速;传感器;
StartupWMClass=toolbox-native
DESK
cat > "$STAGE/usr/share/doc/$PKG/README.md" <<'DOC'
# 图吧工具箱（Rust 原生版）v1.0.0

纯 **Rust + GTK3** 原生硬件检测工具箱，不含 Electron / WebView / Python。

功能：
- **硬件概览**：读取 `/sys/class/dmi/id` 整机/主板/BIOS，`/proc/cpuinfo` 处理器型号/线程/频率，`/proc/meminfo` 内存，`/sys/class/drm` 显卡 + `lspci` 摘要，`ip -br addr` 网络接口，`/etc/os-release` 与内核版本。
- **存储与分区**：`lsblk`、`df -hT`，并对 `/sys/block` 下 sd/nvme/vd/mmcblk 设备调用 `smartctl -H -A`（未安装时给出提示）。
- **温度与传感器**：读取 `/sys/class/thermal` 温度区、`/sys/class/hwmon` 的 temp/fan/in/power 输入与标签，并附 `sensors` 输出。
- **内存与测速**：显示内存关键项；内置纯 Rust 磁盘写入测速（选择目录后写入 128 MB、`fsync`、计算平均 MB/s、自动删除临时文件）。
- **系统诊断**：一键收集 uname、lspci、lsusb、ip addr/route、lsblk、dmesg 末 80 行、systemctl --failed。
- 命令行：`toolbox-native --report` 输出全部文本报告；`--version`。

未安装的可选工具（pciutils/usbutils/smartmontools/lm-sensors）不影响使用，界面会提示缺失项。安装：`sudo apt install -y ./toolbox-native_1.0.0_amd64.deb`。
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
Description: 图吧工具箱（Linux 纯 Rust 原生重写）
 纯 Rust + GTK3 硬件工具箱：硬件概览、存储分区、温度传感器、内存/磁盘测速、系统诊断。
EOF2
cat > "$STAGE/DEBIAN/postinst" <<'POST'
#!/bin/sh
set -e
command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database -q /usr/share/applications >/dev/null 2>&1 || true
exit 0
POST
chmod 755 "$STAGE/DEBIAN/postinst"
DEB="$OUT/${PKG}_${VER}_amd64.deb"; dpkg-deb --build --root-owner-group "$STAGE" "$DEB" >/dev/null; echo "$DEB"; ls -lh "$DEB"
