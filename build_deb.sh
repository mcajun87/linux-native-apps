#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "$0")" && pwd)"; OUT="${1:-$ROOT/dist}"; VER="2.0.0"; PKG="deepseek-harness-native"
BIN="$ROOT/target/release/$PKG"; [ -x "$BIN" ] || { echo "请先 cargo build --release --offline"; exit 1; }
STAGE="$(mktemp -d /tmp/dsh-deb.XXXXXX)"; trap 'rm -rf "$STAGE"' EXIT
mkdir -p "$OUT" "$STAGE/DEBIAN" "$STAGE/usr/bin" "$STAGE/usr/share/applications" "$STAGE/usr/share/icons/hicolor/512x512/apps" "$STAGE/usr/share/doc/$PKG"
install -m 755 "$BIN" "$STAGE/usr/bin/$PKG"; strip --strip-unneeded "$STAGE/usr/bin/$PKG" 2>/dev/null || true
cp "$ROOT/assets/icon.png" "$STAGE/usr/share/icons/hicolor/512x512/apps/$PKG.png"
cat > "$STAGE/usr/share/applications/$PKG.desktop" <<'DESK'
[Desktop Entry]
Type=Application
Name=DeepSeek Harness（Linux 原生）
Name[zh_CN]=DeepSeek Harness（Linux 原生）
Name[en]=DeepSeek Harness Native
GenericName=AI Agent Harness
Comment=纯 Rust + GTK3 原生控制台：调用官方开源 dsh headless 后端，不使用 Electron/WebView
Exec=/usr/bin/deepseek-harness-native %U
Icon=deepseek-harness-native
Terminal=false
Categories=Development;Utility;Network;
Keywords=DeepSeek;Harness;dsh;AI;Agent;
StartupWMClass=deepseek-harness-native
DESK
cat > "$STAGE/usr/share/doc/$PKG/README.md" <<'DOC'
# DeepSeek Harness · Linux 原生控制台 v2.0.0

纯 Rust + GTK3 原生桌面软件。**不是 Electron 壳、没有 WebView、不加载任何网页。**

## 为什么这样做
- 已核查官方 Windows 安装包 `DeepSeekHarness_windows_x64.exe`（0.3.0-rc.4）：它是 Electron 壳（`resources/app.asar`、`app.asar.unpacked`、内置 Node 与 `@deepseek-ai/dsh-*`），不是原生应用；官方目前只有 Windows / macOS 桌面端。
- 官方开源了 Harness 后端/CLI：`@deepseek-ai/dsh`（GitHub `deepseek-ai/deepseek-harness`，MIT）。`dsh --profile headless "<任务>"` 可无界面执行任务；`dsharness.app` 的第三方 DSH Desktop 是 Tauri/WebView 包装，本软件不采用。
- 因此本软件只做原生 GTK3 控制台：选工作目录、输入任务、启动官方 `dsh` 后端、实时显示输出、停止进程；不复制 Electron 外壳。

## 功能
- 自动检测后端：优先 PATH 中的 `dsh`，否则使用 `npx --yes @deepseek-ai/dsh@0.3.0-rc.4`；也可点击按钮切换为自定义命令。
- 工作目录选择（作为官方 Harness 的 workspace 根目录），任务输入框，运行 / 停止（杀整个进程组）。
- 实时显示官方 CLI 的 stdout / stderr，任务结束显示退出码；日志可清空。
- 设置保存在 `~/.config/deepseek-harness-native/state.json`。

## 运行要求
- Node.js **24.22.3+**（官方 `dsh` 的 engines 要求；本机 Node 22 会报 EBADENGINE，需升级 Node）。
- 安装官方 CLI：`npm install -g @deepseek-ai/dsh@0.3.0-rc.4`；模型 API Key / 供应商按官方 Harness 文档在 dsh profile 或环境变量中配置，本软件不保存、不伪造密钥。
- 本软件实际执行：`dsh --profile headless "<你的任务>"`（工作目录为所选目录）。

## v2.0.0 更新（基于官方与第三方源码调研）
- 调研官方仓库 deepseek-ai/deepseek-harness（MIT，TypeScript/Node 的 dsh CLI + 插件体系）与第三方 web-casa/DeepSeek-Harness-Desktop（MIT，Tauri 外壳 + dsh-sidecar）。第三方内核仍是官方 Node dsh，仅桌面层为 Rust；本软件保持纯 Rust + GTK3，不复制 WebView，仅借鉴其有界行读取（单行 ≤16KB）与进程组管理思路。
- 新界面：深色侧边栏（工作台 / 会话历史 / 运行时诊断 / 配置与插件 / 关于）+ 白色卡片工作区。
- 隔离 DSH_HOME 到 ~/.local/share/deepseek-harness-native/dsh-home，不污染 ~/.dsh。
- 运行时诊断：检测 Node/dsh/npx 版本、提示 Node 24.22.3+ 要求；支持一键 npm install -g @deepseek-ai/dsh@0.3.0-rc.4。
- 配置与插件：调用官方 `dsh plugin --profile <p> add/list`，支持初始化 profile（--dump-config）；任务结束自动保存会话历史 JSON 并可回看。
- 命令行：`--version`、`--doctor`。
DOC
echo "Installed-Size: $(du -sk "$STAGE/usr" | awk '{print $1}')" > /dev/null
SIZE_KB="$(du -sk "$STAGE/usr" | awk '{print $1}')"
cat > "$STAGE/DEBIAN/control" <<EOF
Package: $PKG
Version: $VER
Section: devel
Priority: optional
Architecture: amd64
Installed-Size: $SIZE_KB
Depends: libgtk-3-0 | libgtk-3-0t64, xdg-utils, fonts-noto-cjk
Recommends: nodejs (>= 24.22.3) | nodejs, npm
Maintainer: Local Build <build@localhost>
Description: DeepSeek Harness Linux 原生控制台（纯 Rust + GTK3）
 调用官方开源 dsh CLI（headless profile）的原生 GTK3 控制台；不使用 Electron/WebView，不加载网页。
EOF
cat > "$STAGE/DEBIAN/postinst" <<'POST'
#!/bin/sh
set -e
exit 0
POST
chmod 755 "$STAGE/DEBIAN/postinst"
DEB="$OUT/${PKG}_${VER}_amd64.deb"; dpkg-deb --build --root-owner-group "$STAGE" "$DEB" >/dev/null; echo "$DEB"; ls -lh "$DEB"
