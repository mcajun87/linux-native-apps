#!/usr/bin/env bash
# 构建豆包电脑版 3.10.0 deb（纯 Rust + GTK3，不内嵌网页；本地任务引擎 doubao-worker 也是 Rust）
set -euo pipefail
ROOT="$(cd "$(dirname "$0")" && pwd)"
OUT="${1:-$ROOT/dist}"
VER="3.10.0"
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

cp "$ROOT/README.md" "$STAGE/usr/share/doc/doubao-desktop/README.md"
cp "$ROOT/使用说明.md" "$STAGE/usr/share/doc/doubao-desktop/使用说明.md"

SIZE_KB="$(du -sk "$STAGE/usr" | awk '{print $1}')"
cat > "$STAGE/DEBIAN/control" <<EOF
Package: doubao-desktop
Version: $VER
Section: office
Priority: optional
Architecture: amd64
Installed-Size: $SIZE_KB
Depends: libgtk-3-0 | libgtk-3-0t64, xdg-utils, fonts-noto-cjk
Recommends: ffmpeg
Suggests: doubao-official-wine, libnotify-bin, desktop-file-utils, chromium | chromium-browser
Maintainer: Local Build <build@localhost>
Description: 豆包电脑版 Linux 原生桌面客户端（纯 Rust + GTK3，不内嵌网页）
 纯 Rust + GTK3 原生应用，内置纯 Rust 本地任务引擎（Word/PPT/Excel/Markdown、整理、终端命令）与原生 API 对话；模型选择器绑定火山方舟官方 Model ID（DeepSeek V4.1 Flash -> deepseek-v4-1-flash-261214），支持测试连接验证服务端实际返回模型；v3.5.0 并入「豆包连接」原生模块（dsh-doubao-connect 0.1.0 语义：纯 Rust 手写 HTTP/1.1 本地桥 127.0.0.1:18764，提供 /health、/v1/models、/v1/chat/completions 与流式 SSE；复用豆包驿站账号或 Local State 的 sessionid/device_id，默认 drop 系统提示、agent_mode=0，会话前缀哈希复用豆包会话，<tool_call> 工具协议转 OpenAI tool_calls，标题请求本地回答，空回复 2s/5s 重试，上游单飞串行，11 个模型）；v3.8.1 新增官方账号登录（原生 GTK 窗口支持二维码扫码与手机号短信验证码登录，不内嵌网页/不打开浏览器，登录后自动写入豆包驿站账号池）；v3.4.0 并入「豆包驿站」原生模块（dsh-doubao-dock 语义：多账号池 / 独立 Chromium 登录采集 / 在线工作模型目录与偏好 / 额度与每日签到 / 工作模式流式思考对话 / 签名桥 CDP 与直连兼容 / 活动记录 / 备份导入导出，纯 Rust 原生，无 WebView）；v3.3.0 并入「豆包画布助手」原生模块（账号池 / 任务队列 / 豆包·画布·弹窗·即梦四模式 / 设置 / 本地插件 HTTP API / 字字动画接口，纯 Rust 原生 CDP 驱动本机 Chromium，无 WebView）；v3.2.0 已按 doubao-wallpaper 源码原生实现桌面壁纸（本地图片/GIF/视频/theme.json、Steam 创意工坊 431960、磨砂侧栏、模糊/暗化/阴影/玻璃滑杆、轮播与恢复）；不内嵌官方网页，网页版用系统浏览器打开，官方 Windows 客户端（Wine）为独立软件。v3.9.0 修复弹窗与页面切换后的空白渲染、清理假控件，并新增纯 Rust 本地定时任务（daily HH:MM / every N，应用运行期间每 15 秒调度）；v3.10.0 官方账号登录后直接对话（无需 API Key），第三方 API 收进高级可选，设置与官方登录界面统一重做。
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
