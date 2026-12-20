#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "$0")" && pwd)"; OUT="${1:-$ROOT/dist}"; VER="1.0.0"; PKG="traffic-monitor-native"
BIN="$ROOT/target/release/$PKG"; [ -x "$BIN" ] || { echo "请先 cargo build --release --offline"; exit 1; }
STAGE="$(mktemp -d /tmp/tm-deb.XXXXXX)"; trap 'rm -rf "$STAGE"' EXIT
mkdir -p "$OUT" "$STAGE/DEBIAN" "$STAGE/usr/bin" "$STAGE/usr/share/applications" "$STAGE/usr/share/icons/hicolor/512x512/apps" "$STAGE/usr/share/doc/$PKG"
install -m 755 "$BIN" "$STAGE/usr/bin/$PKG"; strip --strip-unneeded "$STAGE/usr/bin/$PKG" 2>/dev/null || true
cp "$ROOT/assets/icon.png" "$STAGE/usr/share/icons/hicolor/512x512/apps/$PKG.png"
cat > "$STAGE/usr/share/applications/$PKG.desktop" <<'DESK'
[Desktop Entry]
Type=Application
Name=流量监控
Name[zh_CN]=流量监控
Name[en]=Traffic Monitor
GenericName=网络与系统监控
Comment=TrafficMonitor 原生重写：悬浮窗实时网速、CPU/内存/磁盘/GPU 详情
Exec=/usr/bin/traffic-monitor-native
Icon=traffic-monitor-native
Terminal=false
Categories=System;Monitor;
Keywords=Traffic;Monitor;流量;网速;CPU;内存;
StartupWMClass=traffic-monitor-native
DESK
cat > "$STAGE/usr/share/doc/$PKG/README.md" <<'DOC'
# 流量监控（TrafficMonitor 原生重写）v1.0.0

纯 Rust + GTK3，无网页/无 Electron。功能参考 `zhongyang219/TrafficMonitor` V1.86：
- **悬浮窗**：无边框、置顶、可拖动；实时显示所选网卡 ↓ 下载 / ↑ 上传速率，可选显示 CPU%、内存%、磁盘%；双击打开详情，右键菜单（详细监控 / 置顶 / 隐藏 / 退出）。
- **详细监控窗口**：网卡选择（自动或指定 eth0/wlan0…）、刷新间隔（1/2/5 秒）、悬浮窗透明度、是否显示 CPU/内存/磁盘；显示实时网速、CPU 使用率、内存已用/总量、根分区磁盘、DRM 显卡 PCI_ID、温度传感器（/sys/class/thermal 或 hwmon）。
- **数据全部来自内核**：`/proc/net/dev`、`/proc/stat`、`/proc/meminfo`、`statvfs("/")`、`/sys/class/drm`、`/sys/class/thermal`；不联网、不上传。
- 设置保存在 `~/.config/traffic-monitor-native/state.json`。
- 命令行：`traffic-monitor-native --once` 输出一次采样；`--version`。

说明：TrafficMonitor 原版“嵌入 Windows 任务栏”的形态属于 Windows 任务栏 API；Linux 各桌面面板不通用，本原生版用置顶悬浮窗 + 详情窗实现等价常驻监控，保持低内存（GTK3 原生控件，无 WebView）。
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
Maintainer: Local Build <build@localhost>
Description: 流量监控（TrafficMonitor Linux 原生重写）
 纯 Rust + GTK3：任务栏风格置顶网速悬浮窗、网络连接选择、CPU/内存/磁盘/显卡/温度详情，数据来自 /proc 与 /sys。
EOF
cat > "$STAGE/DEBIAN/postinst" <<'POST'
#!/bin/sh
set -e
command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database -q /usr/share/applications >/dev/null 2>&1 || true
exit 0
POST
chmod 755 "$STAGE/DEBIAN/postinst"
DEB="$OUT/${PKG}_${VER}_amd64.deb"; dpkg-deb --build --root-owner-group "$STAGE" "$DEB" >/dev/null; echo "$DEB"; ls -lh "$DEB"
