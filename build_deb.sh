#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "$0")" && pwd)"; OUT="${1:-$ROOT/dist}"; VER="2.0.0"; PKG="toolbox-native"
BIN="$ROOT/target/release/$PKG"; [ -x "$BIN" ] || { echo "请先 cargo build --release --offline"; exit 1; }
STAGE="$(mktemp -d /tmp/tb-deb.XXXXXX)"; trap 'rm -rf "$STAGE"' EXIT
mkdir -p "$OUT" "$STAGE/DEBIAN" "$STAGE/usr/bin" "$STAGE/usr/share/applications" "$STAGE/usr/share/icons/hicolor/512x512/apps" "$STAGE/usr/share/toolbox-native/icons" "$STAGE/usr/share/doc/$PKG"
install -m 755 "$BIN" "$STAGE/usr/bin/$PKG"; cp "$ROOT/assets/icon.png" "$STAGE/usr/share/icons/hicolor/512x512/apps/$PKG.png"
cp "$ROOT"/assets/icons/*.png "$STAGE/usr/share/toolbox-native/icons/"
cat > "$STAGE/usr/share/applications/$PKG.desktop" <<'DESK'
[Desktop Entry]
Type=Application
Name=图吧工具箱
Name[zh_CN]=图吧工具箱
Name[en]=Toolbox
GenericName=硬件检测与系统工具
Comment=纯 Rust + GTK3 原生工具箱，复刻图吧工具箱 2026.08 蓝青渐变外观与 12 分类布局
Exec=/usr/bin/toolbox-native
Icon=toolbox-native
Terminal=false
Categories=System;Utility;
Keywords=hardware;toolbox;硬件;图吧;测速;传感器;
StartupWMClass=toolbox-native
DESK
cat > "$STAGE/usr/share/doc/$PKG/README.md" <<'DOC'
# 图吧工具箱（纯 Rust 原生版）v2.0.0

按用户提供的 Windows 原版图吧工具箱 2026.08 截图复刻外观与交互：蓝青渐变窗口、左侧 12 个分类（硬件信息/CPU工具/主板工具/内存工具/显卡工具/磁盘工具/屏幕工具/综合工具/外设工具/烤鸡工具/游戏工具/其他工具）、顶部提示栏与窗口按钮、底部 Version : 2026.08。

- **硬件信息页**：型号信息、系统信息、运行时间三张半透明卡片 + 详细信息卡片（处理器/主板/内存/显卡/显示器/磁盘/声卡/网卡），数据来自 `/sys/class/dmi`、`/proc/cpuinfo`、`/proc/meminfo`、`/sys/class/drm`、`lspci`、`lsblk`、`/sys/class/net`。
- **分类工具页**：按原版图标网格布局展示 CPU/内存/显卡/磁盘/屏幕等工具（CPU-Z、Prime95、AIDA64、MemTest、GPU-Z、FurMark、ASSSD、DiskInfo、坏点测试等）。单击在顶部提示说明，双击弹出说明并尝试运行 Linux 等价命令（如 `lscpu`、`free -h`、`lsblk`、`sensors`、`lspci`）并显示本机真实输出。
- **纯 Rust + GTK3**：无 Electron / WebView / Python，不使用任何网页壳。
- 命令行：`toolbox-native --report` 输出硬件报告；`--version`。

安装：`sudo apt install -y ./toolbox-native_2.0.0_amd64.deb`。
DOC
SIZE_KB="$(du -sk "$STAGE/usr" | awk '{print $1}')"
cat > "$STAGE/DEBIAN/control" <<EOF2
Package: $PKG
Version: $VER
Section: utils
Priority: optional
Architecture: amd64
Installed-Size: $SIZE_KB
Maintainer: mcajun87 <mcajun87@users.noreply.github.com>
Depends: libgtk-3-0, libc6, pciutils, util-linux
Recommends: lm-sensors, smartmontools, memtester, stress-ng
Description: 图吧工具箱 Linux 原生版（纯 Rust + GTK3）
 复刻原版图吧工具箱 2026.08 蓝青渐变外观与 12 分类工具网格。
 硬件信息卡片与详细信息实时读取 Linux 系统；工具页双击可运行 Linux 等价命令。
EOF2
dpkg-deb --build --root-owner-group "$STAGE" "$OUT/${PKG}_${VER}_amd64.deb" >/dev/null
echo "OK: $OUT/${PKG}_${VER}_amd64.deb"
