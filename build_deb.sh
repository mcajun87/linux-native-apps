#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "$0")" && pwd)"; OUT="${1:-$ROOT/dist}"; VER="2.0.0"; PKG="traffic-monitor-native"
BIN="$ROOT/target/release/$PKG"; [ -x "$BIN" ] || { echo "请先 cargo build --release --offline"; exit 1; }
STAGE="$(mktemp -d /tmp/tm-deb.XXXXXX)"; trap 'rm -rf "$STAGE"' EXIT
mkdir -p "$OUT" "$STAGE/DEBIAN" "$STAGE/usr/bin" "$STAGE/usr/share/applications" "$STAGE/usr/share/icons/hicolor/512x512/apps" "$STAGE/usr/share/doc/$PKG" "$STAGE/usr/share/traffic-monitor-native"
install -m 755 "$BIN" "$STAGE/usr/bin/$PKG"; strip --strip-unneeded "$STAGE/usr/bin/$PKG" 2>/dev/null || true
cp "$ROOT/assets/icon.png" "$STAGE/usr/share/icons/hicolor/512x512/apps/$PKG.png"
cp -r "$ROOT/assets/skins" "$STAGE/usr/share/traffic-monitor-native/skins"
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
# 流量监控（TrafficMonitor 原生重写）v2.0.0

纯 Rust + GTK3，无网页/无 Electron/无 WebView。按照 `zhongyang219/TrafficMonitor` 源码重做，并内置其原版皮肤目录（skin.ini + background(_l).png）。

## 界面与功能（对照原版源码）
- **主悬浮窗**：使用原版皮肤引擎（skin.ini 的 width_l/height_l、up/down/cpu/memory 绝对坐标与对齐、text_color、text_height），显示上传/下载速度、CPU、内存；支持拖动记忆位置、透明度、置顶、鼠标穿透、锁定位置、双击打开连接详情。
- **右键菜单**：还原原版条目——选择网络连接(S)、连接详情(I)、总是置顶(T)、鼠标穿透(M)、锁定窗口位置(L)、显示通知区域图标(N)、显示更多信息(C)、显示任务栏窗口(W)、显示主窗口(H)、窗口不透明度(P)、其他功能(E)（历史流量统计 / 更换皮肤 / 插件管理）、选项(O)...、帮助(H)（帮助文档 / 关于）、退出(X)。
- **任务栏窗口**：独立置顶小窗，用皮肤的小布局（*_s 坐标）显示上传/下载/CPU/内存，可独立设置不透明度。
- **连接详情**：逐网卡实时上传/下载速度与累计流量，底部显示今日已使用流量与内存使用。
- **历史流量统计**：按天记录上传/下载、今日/本月/历史总流量，可重置。
- **选项设置**：主窗口设置（字体、字号、文本颜色、背景透明、交换上传和下载、网速简洁模式、数值右对齐、网速数据宽度、空格分隔、水平排列、鼠标提示、显示更多信息、CPU/内存/磁盘/温度/GPU 开关、B/s 与 bps 单位、自动/KB/MB、不显示单位）；任务栏窗口设置；常规设置（网卡、刷新间隔、置顶、穿透、锁定、通知区图标、不透明度、更换皮肤、历史统计）。
- **更换皮肤**：内置 15 套原版皮肤并带预览，可读取用户皮肤目录 `~/.local/share/traffic-monitor-native/skins/`。
- **数据来源**：`/proc/net/dev`、`/proc/stat`、`/proc/meminfo`、`statvfs("/")`、`/sys/class/thermal`、`/sys/class/hwmon`、`/sys/class/drm`；不联网。
- 配置：`~/.config/traffic-monitor-native/config.json`；历史：`~/.local/share/traffic-monitor-native/history.json`。
- 命令行：`--version`、`--once`（输出一次采样）。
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
Description: 流量监控（TrafficMonitor Linux 原生重写）v2.0.0
 纯 Rust + GTK3：原版皮肤引擎（15 套皮肤）、主悬浮窗/任务栏窗口、完整右键菜单、连接详情、历史流量统计、选项设置，数据来自 /proc 与 /sys。
EOF
cat > "$STAGE/DEBIAN/postinst" <<'POST'
#!/bin/sh
set -e
command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database -q /usr/share/applications >/dev/null 2>&1 || true
exit 0
POST
chmod 755 "$STAGE/DEBIAN/postinst"
DEB="$OUT/${PKG}_${VER}_amd64.deb"; dpkg-deb --build --root-owner-group "$STAGE" "$DEB" >/dev/null; echo "$DEB"; ls -lh "$DEB"
