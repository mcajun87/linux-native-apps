#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "$0")" && pwd)"
OUT="${1:-$ROOT/dist}"
VER="1.0.0"
PKG="rmmz-npc-native"
BIN="$ROOT/target/release/$PKG"
[ -x "$BIN" ] || { echo "请先 cargo build --release --offline"; exit 1; }
mkdir -p "$OUT"

STAGE="$(mktemp -d /tmp/rmmz-deb.XXXXXX)"; PSTAGE=""; SSTAGE=""
trap 'rm -rf "$STAGE" "$PSTAGE" "$SSTAGE"' EXIT
chmod 755 "$STAGE"
mkdir -p "$STAGE/DEBIAN" "$STAGE/usr/bin" "$STAGE/usr/share/applications" \
  "$STAGE/usr/share/icons/hicolor/512x512/apps" "$STAGE/usr/share/icons/hicolor/256x256/apps" \
  "$STAGE/usr/share/icons/hicolor/128x128/apps" "$STAGE/usr/share/doc/$PKG" \
  "$STAGE/usr/share/$PKG"
install -m 755 "$BIN" "$STAGE/usr/bin/$PKG"
cp "$ROOT/assets/icons/rmmz-npc-native.png" "$STAGE/usr/share/icons/hicolor/512x512/apps/$PKG.png"
cp "$ROOT/assets/icons/rmmz-npc-native-256.png" "$STAGE/usr/share/icons/hicolor/256x256/apps/$PKG.png"
cp "$ROOT/assets/icons/rmmz-npc-native-128.png" "$STAGE/usr/share/icons/hicolor/128x128/apps/$PKG.png"
cp -r "$ROOT/assets" "$STAGE/usr/share/$PKG/assets"
cat > "$STAGE/usr/share/applications/$PKG.desktop" <<'DESK'
[Desktop Entry]
Type=Application
Name=RMMZ NPC AI Movement
Name[zh_CN]=RMMZ NPC AI Movement 原生版
GenericName=RPG Maker MZ NPC AI Workbench
Comment=纯 Rust + GTK3 原生 RMMZ NPC 对话/移动/气泡/next_action 工作台与本地兼容服务
Exec=/usr/bin/rmmz-npc-native
Icon=rmmz-npc-native
Terminal=false
Categories=Development;Game;GTK;
Keywords=rpgmaker;rmmz;npc;ollama;doubao;ark;游戏;插件;对话;
StartupWMClass=rmmz-npc-native
DESK
cp "$ROOT/README.md" "$STAGE/usr/share/doc/$PKG/README.md"
cp "$ROOT/使用说明.md" "$STAGE/usr/share/doc/$PKG/使用说明.md"
cp "$ROOT/LICENSE" "$STAGE/usr/share/doc/$PKG/copyright"
SIZE_KB="$(du -sk "$STAGE/usr" | awk '{print $1}')"
cat > "$STAGE/DEBIAN/control" <<CTRL
Package: $PKG
Version: $VER
Section: devel
Priority: optional
Architecture: amd64
Installed-Size: $SIZE_KB
Maintainer: mcajun87 <mcajun87@users.noreply.github.com>
Depends: libgtk-3-0 | libgtk-3-0t64, fonts-noto-cjk, xdg-utils
Description: RMMZ NPC AI Movement Linux 原生版（Rust + GTK3）
 按 lemonhall/RMMZ_GPT_movement 源码语义重做的纯 Rust + GTK3 + Cairo 原生桌面工作台，
 提供本地 HTTP 兼容服务（POST /v1/completions）、豆包/Ark、Ollama、OpenAI 兼容与 Mock
 提供方，原生预览 NPC 移动、跳跃、requestBalloon(1-10)、choices 与 next_action，支持导出
 test.js 插件。不含 Electron/WebView/Python。
CTRL
cat > "$STAGE/DEBIAN/postinst" <<'POST'
#!/bin/sh
set -e
if command -v update-desktop-database >/dev/null 2>&1; then update-desktop-database -q /usr/share/applications || true; fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then gtk-update-icon-cache -q -t -f /usr/share/icons/hicolor || true; fi
exit 0
POST
chmod 755 "$STAGE/DEBIAN/postinst"
dpkg-deb --build --root-owner-group "$STAGE" "$OUT/${PKG}_${VER}_amd64.deb" >/dev/null

# 便携包
PSTAGE="$(mktemp -d /tmp/rmmz-portable.XXXXXX)"
mkdir -p "$PSTAGE/${PKG}-${VER}-linux-x64"
PDIR="$PSTAGE/${PKG}-${VER}-linux-x64"
install -m 755 "$BIN" "$PDIR/$PKG"
cp -r "$ROOT/assets" "$PDIR/assets"
cp "$ROOT/README.md" "$ROOT/使用说明.md" "$ROOT/LICENSE" "$PDIR/"
cat > "$PDIR/run.sh" <<'RUN'
#!/bin/sh
DIR="$(cd "$(dirname "$0")" && pwd)"
exec "$DIR/rmmz-npc-native" "$@"
RUN
chmod 755 "$PDIR/run.sh"
tar -C "$PSTAGE" -czf "$OUT/${PKG}-${VER}-linux-x64-portable.tar.gz" "${PKG}-${VER}-linux-x64"

# 源码包
SSTAGE="$(mktemp -d /tmp/rmmz-src.XXXXXX)"
mkdir -p "$SSTAGE/${PKG}-${VER}"
SDIR="$SSTAGE/${PKG}-${VER}"
cp "$ROOT/Cargo.toml" "$ROOT/Cargo.lock" "$ROOT/build_deb.sh" "$ROOT/README.md" "$ROOT/使用说明.md" "$ROOT/LICENSE" "$SDIR/"
cp -r "$ROOT/src" "$ROOT/assets" "$SDIR/"
[ -f "$ROOT/.gitignore" ] && cp "$ROOT/.gitignore" "$SDIR/"
tar -C "$SSTAGE" -czf "$OUT/${PKG}-${VER}-source.tar.gz" "${PKG}-${VER}"
ls -lh "$OUT"