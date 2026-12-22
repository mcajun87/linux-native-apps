#!/bin/bash
# 构建 Jithub 原生桌面版（Ubuntu 22.04 amd64）的 .deb 安装包。
# 依赖：cargo（Rust stable ≥ 1.75）、dpkg-deb。
# 用法：./build_deb.sh        # 产物在 dist/Jithub_<版本>_amd64.deb
set -e
cd "$(dirname "$0")"
HERE=$(pwd)
export PATH="$HOME/.cargo/bin:$PATH"

VER=$(grep -m1 '^version' "$HERE/Cargo.toml" | sed -E 's/.*"([^"]+)".*/\1/')
OUT_DIR=${OUT_DIR:-$HERE/dist}

echo ">> cargo build --release"
CARGO_NET_OFFLINE=${CARGO_NET_OFFLINE:-true} cargo build --release
BIN="$HERE/target/release/jithub-desktop"
[ -x "$BIN" ] || { echo "构建失败：找不到 $BIN"; exit 1; }

STAGE="$OUT_DIR/stage"
rm -rf "$OUT_DIR/stage" "$OUT_DIR/Jithub_${VER}_amd64.deb"
mkdir -p \
  "$STAGE/DEBIAN" \
  "$STAGE/usr/bin" \
  "$STAGE/usr/share/jithub/assets/icons" \
  "$STAGE/usr/share/applications" \
  "$STAGE/usr/share/icons/hicolor/256x256/apps" \
  "$STAGE/usr/share/doc/jithub-desktop"

install -m 755 "$BIN" "$STAGE/usr/bin/jithub-desktop"
strip "$STAGE/usr/bin/jithub-desktop" 2>/dev/null || true

# 应用数据：内置目录 JSON 已编译进二进制（include_str!），assets 目录提供图标与 Logo
install -m 644 "$HERE/assets/icon.png" "$STAGE/usr/share/jithub/assets/icon.png"
install -m 644 "$HERE/assets/icon-256.png" "$STAGE/usr/share/jithub/assets/icon-256.png"
install -m 644 "$HERE/assets/apps.json" "$STAGE/usr/share/jithub/assets/apps.json"
install -m 644 "$HERE/assets/alternatives.json" "$STAGE/usr/share/jithub/assets/alternatives.json"
install -m 644 "$HERE/assets/monthly.json" "$STAGE/usr/share/jithub/assets/monthly.json"
install -m 644 "$HERE/assets/categories.json" "$STAGE/usr/share/jithub/assets/categories.json"
cp -r "$HERE/assets/icons/." "$STAGE/usr/share/jithub/assets/icons/"
chmod 644 "$STAGE"/usr/share/jithub/assets/icons/*.png
cp "$HERE/assets/icon-256.png" "$STAGE/usr/share/icons/hicolor/256x256/apps/jithub-desktop.png"

cat > "$STAGE/usr/share/applications/jithub-desktop.desktop" <<'DESK'
[Desktop Entry]
Type=Application
Name=Jithub
Name[zh_CN]=Jithub
Comment=Jithub native desktop app store browser (Rust + egui, no WebView)
Comment[zh_CN]=Jithub 原生桌面版：开源应用商店、分类、排行、每月精选、下载中心与软件库
Exec=jithub-desktop
Icon=jithub-desktop
Terminal=false
Categories=Development;Utility;
Keywords=github;opensource;appstore;foss;Jithub;
StartupWMClass=jithub-desktop
DESK

install -m 644 "$HERE/README.md" "$STAGE/usr/share/doc/jithub-desktop/README.md"
install -m 644 "$HERE/LICENSE" "$STAGE/usr/share/doc/jithub-desktop/copyright" 2>/dev/null || true

cat > "$STAGE/DEBIAN/control" <<CTL
Package: jithub-desktop
Version: $VER
Section: utils
Priority: optional
Architecture: amd64
Depends: libc6 (>= 2.34), libgcc-s1, libssl3, libgl1, libegl1, libx11-6, libxcursor1, libxrandr2, libxi6, libxkbcommon0, libxkbcommon-x11-0, libglib2.0-0, xdg-utils
Maintainer: mcajun87 <mcajun87@users.noreply.github.com>
Installed-Size: $(du -sk "$STAGE/usr" | cut -f1)
Homepage: https://github.com/Jensen-AI-dot/Jithub
Description: Jithub native desktop app store browser (Rust + egui, no WebView)
 Pure Rust native desktop client that rebuilds Jithub 0.5.0: discover, categories,
 open-source alternatives, AI assistant, charts, HelloGitHub monthly picks,
 favorites, resumable download center and software library. Not a web wrapper:
 the UI is drawn directly with OpenGL via egui/eframe.
CTL

cat > "$STAGE/DEBIAN/postinst" <<'POST'
#!/bin/sh
set -e
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -q -t -f /usr/share/icons/hicolor >/dev/null 2>&1 || true
fi
if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database -q /usr/share/applications >/dev/null 2>&1 || true
fi
exit 0
POST
chmod 755 "$STAGE/DEBIAN/postinst"

mkdir -p "$OUT_DIR"
DEB="$OUT_DIR/Jithub_${VER}_amd64.deb"
dpkg-deb --build --root-owner-group "$STAGE" "$DEB" >/dev/null
echo ">> 打包完成: $DEB ($(du -h "$DEB" | cut -f1))"