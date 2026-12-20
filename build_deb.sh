#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "$0")" && pwd)"; OUT="${1:-$ROOT/dist}"; VER="1.0.0"; PKG="doubao-ime"
BIN="$ROOT/target/release/doubao-ime"; [ -x "$BIN" ] || { echo "请先 cargo build --release --offline"; exit 1; }
STAGE="$(mktemp -d /tmp/dbime-deb.XXXXXX)"; trap 'rm -rf "$STAGE"' EXIT
mkdir -p "$OUT" "$STAGE/DEBIAN" "$STAGE/usr/bin" "$STAGE/usr/share/applications" "$STAGE/usr/share/icons/hicolor/512x512/apps" \
  "$STAGE/usr/share/fcitx5/themes" "$STAGE/usr/share/fcitx5/pinyin/dictionaries" "$STAGE/usr/share/doc/$PKG" "$STAGE/etc/skel/.config/fcitx5/conf"
install -m 755 "$BIN" "$STAGE/usr/bin/doubao-ime-config"
ln -sf doubao-ime-config "$STAGE/usr/bin/doubao-ime"
strip --strip-unneeded "$STAGE/usr/bin/doubao-ime-config" 2>/dev/null || true
cp -a "$ROOT/themes/Doubao-Dark" "$ROOT/themes/Doubao-Light" "$STAGE/usr/share/fcitx5/themes/"
install -m 644 "$ROOT/assets/DoubaoPinyinDictionary.dict" "$STAGE/usr/share/fcitx5/pinyin/dictionaries/DoubaoPinyinDictionary.dict"
cp "$ROOT/assets/icon.png" "$STAGE/usr/share/icons/hicolor/512x512/apps/doubao-ime.png"
cat > "$STAGE/usr/share/applications/doubao-ime-config.desktop" <<'DESK'
[Desktop Entry]
Type=Application
Name=豆包输入法设置
Name[zh_CN]=豆包输入法设置
Name[en]=Doubao IME Settings
GenericName=中文输入法设置
Comment=豆包风格中文输入法：Fcitx5 拼音/双拼 + 云拼音 + 蓝白圆角候选窗
Exec=/usr/bin/doubao-ime-config
Icon=doubao-ime
Terminal=false
Categories=Utility;Settings;
Keywords=IME;Fcitx5;拼音;双拼;豆包输入法;
StartupWMClass=doubao-ime-config
DESK
cat > "$STAGE/usr/share/doc/$PKG/README.md" <<'DOC'
# 豆包输入法（Linux 原生方案）v1.0.0

> Fcitx5 拼音/双拼 + 云拼音 + 150 万词大词库 + 豆包蓝白圆角候选窗 + 纯 Rust GTK3 设置面板。

## 方案说明
- 官方豆包输入法 PC 页面仅提供 Windows V1.2.0 / macOS V1.1.3 及 iOS/Android/HarmonyOS，没有 Linux 原生版；本软件不伪造官方包。
- 参考 deepin 搜狗输入法、星火应用商店的 Fcitx5 中文输入方案：输入法引擎用系统标准 **Fcitx5 + fcitx5-chinese-addons（拼音/双拼）+ fcitx5-module-cloudpinyin（百度云拼音）**；本软件是纯 Rust + GTK3 的配置面板与配置应用器（`/usr/bin/doubao-ime-config`），不使用 Python/Electron/WebView。
- 自带豆包风格主题 `Doubao-Dark`（深蓝灰圆角 + 蓝色高亮胶囊）与 `Doubao-Light`（白底蓝边圆角 + 蓝色高亮胶囊），9-slice PNG 在 `assets` 生成。
- 自带 150 万词 `DoubaoPinyinDictionary.dict`（Fcitx5 libime 1.0.x 兼容 v1 格式，51MB，来源开源 `wuhgit/CustomPinyinDictionary`），装在独立文件名下，不与其它输入法包冲突。

## 功能
- 设置面板：深色/浅色主题、横排/竖排、每页 5/7/9 候选、全拼/双拼（小鹤/自然码/微软/紫光/智能ABC/拼音加加/中文之星 7 套）、云拼音、联想预测、Emoji、常用模糊音（z/zh、c/ch、s/sh、en/eng、in/ing）。
- 点击「应用并重启输入法」：写入 `~/.config/fcitx5/conf/{pinyin,cloudpinyin,classicui}.conf`、`profile`、`~/.config/environment.d/90-fcitx5-doubao.conf`、`~/.xprofile`、`~/.xinputrc`、自启 desktop，并调用 `fcitx5-remote -r` 重载。
- postinst 会为当前桌面用户自动应用一次默认配置；首次使用请注销重新登录，按 Ctrl+空格 切换中英文。
- 命令行：`doubao-ime-config`（GUI）、`doubao-ime-config --apply`、`--status`、`--version`。

## 依赖
fcitx5、fcitx5-chinese-addons、fcitx5-module-cloudpinyin、fcitx5-config-qt、fcitx5-frontend-gtk3/gtk4/qt5、im-config、fonts-noto-cjk、GTK3。
DOC
SIZE_KB="$(du -sk "$STAGE/usr" | awk '{print $1}')"
cat > "$STAGE/DEBIAN/control" <<EOF
Package: $PKG
Version: $VER
Section: utils
Priority: optional
Architecture: amd64
Installed-Size: $SIZE_KB
Depends: libgtk-3-0 | libgtk-3-0t64, fcitx5, fcitx5-chinese-addons, fcitx5-module-cloudpinyin, fcitx5-config-qt, fcitx5-frontend-gtk3, fcitx5-frontend-gtk4, fcitx5-frontend-qt5, im-config, fonts-noto-cjk, xdg-utils
Maintainer: Local Build <build@localhost>
Description: 豆包输入法（Linux 原生 Fcitx5 方案，纯 Rust 设置面板）
 豆包蓝白圆角候选窗 + 150 万词大词库 + Fcitx5 全拼/7 套双拼/云拼音/联想/模糊音；GTK3 原生设置面板为纯 Rust，无 Python/WebView。
EOF
cat > "$STAGE/DEBIAN/postinst" <<'POST'
#!/bin/sh
set -e
TARGET_USER="${SUDO_USER:-}"
if [ -z "$TARGET_USER" ] && [ -n "${PKEXEC_UID:-}" ]; then TARGET_USER="$(getent passwd "$PKEXEC_UID" | cut -d: -f1 || true)"; fi
if [ -n "$TARGET_USER" ] && [ "$TARGET_USER" != "root" ]; then
  su - "$TARGET_USER" -c "/usr/bin/doubao-ime-config --apply" >/dev/null 2>&1 || true
fi
command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database -q /usr/share/applications >/dev/null 2>&1 || true
command -v gtk-update-icon-cache >/dev/null 2>&1 && gtk-update-icon-cache -q -t -f /usr/share/icons/hicolor >/dev/null 2>&1 || true
exit 0
POST
chmod 755 "$STAGE/DEBIAN/postinst"
DEB="$OUT/${PKG}_${VER}_amd64.deb"; dpkg-deb --build --root-owner-group "$STAGE" "$DEB" >/dev/null; echo "$DEB"; ls -lh "$DEB"
