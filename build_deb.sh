#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "$0")" && pwd)"; OUT="${1:-$ROOT/dist}"; VER="3.0.0"; PKG="toolbox-native"
BIN="$ROOT/target/release/$PKG"; [ -x "$BIN" ] || { echo "请先 cargo build --release --offline"; exit 1; }
STAGE="$(mktemp -d /tmp/tb-deb.XXXXXX)"; trap 'rm -rf "$STAGE"' EXIT
mkdir -p "$OUT" "$STAGE/DEBIAN" "$STAGE/usr/bin" "$STAGE/usr/share/applications" "$STAGE/usr/share/icons/hicolor/512x512/apps" "$STAGE/usr/share/toolbox-native/fluent" "$STAGE/usr/share/doc/$PKG"
install -m 755 "$BIN" "$STAGE/usr/bin/$PKG"; cp "$ROOT/assets/icon.png" "$STAGE/usr/share/icons/hicolor/512x512/apps/$PKG.png"
cp -r "$ROOT/assets/fluent/." "$STAGE/usr/share/toolbox-native/fluent/"
cat > "$STAGE/usr/share/applications/$PKG.desktop" <<'DESK'
[Desktop Entry]
Type=Application
Name=图吧工具箱 CE
Name[zh_CN]=图吧工具箱 CE
Name[en]=Tuba Toolbox CE
GenericName=硬件检测与系统工具
Comment=依据 luolangaga/tubatools 图吧工具箱 CE 的纯 Rust + GTK3 原生 Linux 版：135 款工具目录、55 款内置工具、Fluent 深色界面、全局搜索、收藏
Exec=/usr/bin/toolbox-native
Icon=toolbox-native
Terminal=false
Categories=System;Utility;
Keywords=hardware;toolbox;硬件;图吧;测速;传感器;fluent;
StartupWMClass=toolbox-native
DESK
cat > "$STAGE/usr/share/doc/$PKG/README.md" <<'DOC'
# 图吧工具箱 CE —— Linux 原生版 v3.0.0

依据开源项目 **luolangaga/tubatools（图吧工具箱 CE，WinUI 3 Fluent 重构版）** 重新实现，使用纯 **Rust + GTK3**，无 Electron / WebView / Python / 网页壳。

## 与参考项目的对应
- **界面**：复刻 CE 深色 Fluent 布局——顶栏搜索、左侧 17 项导航、Hero 横幅、快捷卡片、全部工具/收藏切换、4 列工具卡片、星标收藏、设置页；图标与 Hero 素材取自 luolangaga/tubatools 仓库（GPL-3.0）。
- **工具目录**：从仓库 `Metadata/tools.json` 自动生成 135 款工具（名称、简介、分类），覆盖处理器、内存、显卡、硬盘、显示器、外设、烤鸡、综合检测、其他、网络、系统、游戏。
- **内置工具**：读取 `Services/BuiltinTools` 与 `zh-CN` 资源，共 55 款内置工具卡片与说明。
- **原生实现**：硬件信息（DMI/proc/sysfs/lspci/lsblk/xrandr）、性能测试（CPU/内存/磁盘，真实命令输出）、空间清理（扫描/清理 ~/.cache 与 /tmp）、端口占用（ss）、流量监控（/proc/net/dev）、磁盘健康（lsblk/smartctl）、启动项、时间同步、任务管理器、网速测试（curl + Cloudflare）、屏幕坏点检测、键盘测试、硬件刷新/复制报告。
- **工具卡片**：单击收藏星标，双击弹窗说明并运行对应的 Linux 等价命令，展示本机真实输出。
- **数据持久化**：收藏保存在 `~/.config/toolbox-native/favorites.txt`。
- 命令行：`toolbox-native --report`、`--version`。

## 说明
原仓库中收录的第三方 Windows `.exe` 工具与 Windows 专属内置工具（如注册表修改、Windows 镜像、.NET 补全等）无法在 Linux 直接运行，本应用不会用网页壳冒充；对这类工具提供说明和 Linux 等价命令/原生替代实现。

构建：`cargo build --release --offline && ./build_deb.sh`
安装：`sudo apt install -y ./toolbox-native_3.0.0_amd64.deb`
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
Depends: libgtk-3-0, libc6, librsvg2-common, util-linux
Recommends: pciutils, lm-sensors, smartmontools, memtester, stress-ng, openssl, curl, iproute2
Description: 图吧工具箱 CE Linux 原生版（纯 Rust + GTK3）
 依据 luolangaga/tubatools（图吧工具箱 CE WinUI3 重构版）重做：
 Fluent 深色界面、135 款工具目录、55 款内置工具卡片、全局搜索、收藏、
 硬件信息、性能测试、清理、端口、流量监控、磁盘健康、键盘/屏幕测试等。
EOF2
dpkg-deb --build --root-owner-group "$STAGE" "$OUT/${PKG}_${VER}_amd64.deb" >/dev/null
echo "OK: $OUT/${PKG}_${VER}_amd64.deb"
