#!/usr/bin/env bash
# 构建豆包电脑版 3.0.0 deb（纯 Rust + GTK3，不内嵌网页；本地任务引擎 doubao-worker 也是 Rust）
set -euo pipefail
ROOT="$(cd "$(dirname "$0")" && pwd)"
OUT="${1:-$ROOT/dist}"
VER="3.0.0"
BIN="$ROOT/target/release/doubao-desktop"
WORKER="$ROOT/target/release/doubao-worker"
[ -x "$BIN" ] || { echo "找不到已编译的 doubao-desktop，请先 cargo build --release --offline"; exit 1; }
[ -x "$WORKER" ] || { echo "找不到已编译的 doubao-worker，请先 cargo build --release --offline"; exit 1; }
STAGE="$(mktemp -d /tmp/doubao-deb.XXXXXX)"
trap 'rm -rf "$STAGE"' EXIT

mkdir -p "$OUT" "$STAGE/DEBIAN" "$STAGE/usr/bin" "$STAGE/usr/lib/doubao-desktop/bin" \
  "$STAGE/usr/share/applications" "$STAGE/usr/share/icons/hicolor/512x512/apps" \
  "$STAGE/usr/share/icons/hicolor/256x256/apps" "$STAGE/usr/share/fonts/opentype/doubao-desktop" \
  "$STAGE/usr/share/doc/doubao-desktop"

install -m 755 "$BIN" "$STAGE/usr/bin/doubao-desktop"
install -m 755 "$WORKER" "$STAGE/usr/lib/doubao-desktop/bin/doubao-worker"
strip --strip-unneeded "$STAGE/usr/bin/doubao-desktop" 2>/dev/null || true
strip --strip-unneeded "$STAGE/usr/lib/doubao-desktop/bin/doubao-worker" 2>/dev/null || true
cp "$ROOT/assets/doubao-desktop.desktop" "$STAGE/usr/share/applications/doubao-desktop.desktop"
cp "$ROOT/assets/icon.png" "$STAGE/usr/share/icons/hicolor/512x512/apps/doubao-desktop.png"
cp "$ROOT/assets/icon-256.png" "$STAGE/usr/share/icons/hicolor/256x256/apps/doubao-desktop.png"
cp "$ROOT/assets/fonts/SourceHanSansCN-Bold.otf" "$STAGE/usr/share/fonts/opentype/doubao-desktop/"
cp "$ROOT/assets/fonts/SourceHanSansCN-Regular.otf" "$STAGE/usr/share/fonts/opentype/doubao-desktop/"
chmod 644 "$STAGE/usr/share/fonts/opentype/doubao-desktop/"*.otf

cat > "$STAGE/usr/share/doc/doubao-desktop/README.md" <<'DOC'
# 豆包电脑版 · Linux 原生桌面客户端 v3.0.0（纯 Rust + GTK3，不内嵌网页）

用 Rust + GTK3 编写的独立 Linux 桌面软件，不是网页壳（不使用 Electron / Tauri / WebView / Python），
界面照 Windows 端豆包桌面客户端（工作模式）布局还原。**网页是网页、电脑版是电脑版、官方 Windows 版（Wine）是另一个独立软件，三者分开。**

## 三个独立软件/入口
| 名称 | 形态 | 入口 |
|---|---|---|
| 豆包电脑版（本软件） | Linux 原生 Rust + GTK3 桌面软件 | 应用菜单「豆包」/ `doubao-desktop` |
| 豆包网页版 | 独立网页，系统浏览器打开（本软件不内嵌） | 菜单「网页版」/「打开豆包网页版（浏览器）」→ `https://www.doubao.com/chat/` |
| 豆包官方 Windows 版（Wine） | 另一个独立安装包，用 Wine 运行官方 Windows 客户端 | 独立应用菜单项 / `doubao-official-wine` |

## 本软件已实现（全部原生 Rust）
- 无边框标题栏、左侧豆包工作菜单、项目区、最近任务、账号菜单。
- 主区：欢迎页 6 张推荐卡、任务线程卡片、API 对话页、网页版与官方客户端说明页。
- 底部输入区：附件、工作模式、本地电脑运行、项目、技能·插件、更多、模型选择器（19 个模型、倍率、推理强度、上下文窗口）、发送/停止。
- 右侧「对话产物」面板：进度、产物列表（打开/复制路径）、技能快捷项、最近任务。
- 设置弹窗 10 页签：账号/订阅/通用/插件/外观/通知/工作模式/快捷键/数据/关于；支持搜索过滤、浅色/深色主题、开机自启、API 配置、默认输出目录、清空历史。
- 本地电脑任务（真实执行，无需登录）：由随包安装的 Rust 二进制 `doubao-worker`（`/usr/lib/doubao-desktop/bin/doubao-worker`）执行——
  Word `.docx` / PPT `.pptx` / Excel `.xlsx` / Markdown 生成、文件夹整理（移动前必须确认并生成汇总表）、
  Makefile/CMake/Cargo/Go/npm 项目识别与编译、终端命令（先确认后执行）。
- 原生 API 对话：通过原生 HTTPS（ureq + rustls，系统根证书）调用火山方舟或任意 OpenAI 兼容 `/chat/completions` 接口，
  API Key 只保存在本机 `~/.config/doubao-desktop/state.json`。
- 架构：Rust 主程序 + Rust 本地任务引擎，无 WebKit2GTK、无 Python、无 Electron、无内嵌网页。

## 关于「本地电脑」（重要，已核实）
- 豆包官方网页版/云电脑里的「本地电脑」只识别**已安装、登录并在线的官方豆包电脑版**（官方说明：需在「工作数据/工作设备 → 本地电脑」中授权设备）。
- 本软件不是官方电脑版，**官方网页不会把本软件识别为官方「本地电脑」**，点击仍会提示下载官方电脑版。
- 本软件的「本地电脑运行」是自带 Rust 本地任务引擎：Word / PPT / Excel / 整理 / 终端命令均在本机真实执行并产出文件，不接官方云端，功能范围与官方云端「本地电脑」不同。
- 若需要与 Windows 版官方「本地电脑」一致，请使用独立软件「豆包官方 Windows 版（Wine）」（`doubao-official-wine`）；它用 Wine 运行真正的官方 Windows 客户端，能否登录并被官方网页识别为在线设备取决于 Wine 与官方客户端兼容性，不能保证与 Windows 原版完全一致。

## 运行环境
Ubuntu 22.04 / 24.04（或 Debian 12+ 等 GTK3 桌面发行版）。依赖：`libgtk-3-0 | libgtk-3-0t64`、`xdg-utils`、`fonts-noto-cjk`。
可选：`libnotify-bin`（桌面通知）。启动：应用菜单搜索「豆包」，或终端执行 `doubao-desktop`。

配置目录：`~/.config/doubao-desktop/state.json`；默认输出：`~/Documents/豆包工作任务/`。
DOC

SIZE_KB="$(du -sk "$STAGE/usr" | awk '{print $1}')"
cat > "$STAGE/DEBIAN/control" <<EOF
Package: doubao-desktop
Version: $VER
Section: office
Priority: optional
Architecture: amd64
Installed-Size: $SIZE_KB
Depends: libgtk-3-0 | libgtk-3-0t64, xdg-utils, fonts-noto-cjk
Suggests: doubao-official-wine, libnotify-bin, desktop-file-utils
Maintainer: Local Build <build@localhost>
Description: 豆包电脑版 Linux 原生桌面客户端（纯 Rust + GTK3，不内嵌网页）
 纯 Rust + GTK3 原生应用，内置纯 Rust 本地任务引擎（Word/PPT/Excel/Markdown、整理、终端命令）与原生 API 对话；不内嵌官方网页，网页版用系统浏览器打开，官方 Windows 客户端（Wine）为独立软件。
EOF
cat > "$STAGE/DEBIAN/postinst" <<'POST'
#!/bin/sh
set -e
command -v fc-cache >/dev/null 2>&1 && fc-cache -f >/dev/null 2>&1 || true
command -v gtk-update-icon-cache >/dev/null 2>&1 && gtk-update-icon-cache -q -t -f /usr/share/icons/hicolor >/dev/null 2>&1 || true
command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database -q /usr/share/applications >/dev/null 2>&1 || true
exit 0
POST
chmod 755 "$STAGE/DEBIAN/postinst"

DEB="$OUT/doubao-desktop_${VER}_amd64.deb"
dpkg-deb --build --root-owner-group "$STAGE" "$DEB" >/dev/null
echo "$DEB"
ls -lh "$DEB"
