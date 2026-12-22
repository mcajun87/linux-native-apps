#!/bin/bash
# 构建 码仓商店 Macang 原生桌面版（Ubuntu 22.04 amd64）的 .deb 安装包。
# 依赖：cargo（Rust stable）、dpkg-deb。产物在 dist/MacangStore_<版本>_amd64.deb
set -e
cd "$(dirname "$0")"
HERE=$(pwd)
export PATH="$HOME/.cargo/bin:$PATH"

VER=$(grep -m1 '^version' "$HERE/Cargo.toml" | sed -E 's/.*"([^"]+)".*/\1/')
OUT_DIR=${OUT_DIR:-$HERE/dist}

echo ">> cargo build --release"
CARGO_NET_OFFLINE=${CARGO_NET_OFFLINE:-true} cargo build --release
BIN="$HERE/target/release/macang-desktop"
[ -x "$BIN" ] || { echo "构建失败：找不到 $BIN"; exit 1; }

STAGE="$OUT_DIR/stage"
rm -rf "$OUT_DIR/stage" "$OUT_DIR/MacangStore_${VER}_amd64.deb"
mkdir -p \
  "$STAGE/DEBIAN" \
  "$STAGE/usr/bin" \
  "$STAGE/usr/share/applications" \
  "$STAGE/usr/share/icons/hicolor/256x256/apps" \
  "$STAGE/usr/share/doc/macang-store"

install -m 755 "$BIN" "$STAGE/usr/bin/macang-store"
strip "$STAGE/usr/bin/macang-store" 2>/dev/null || true
install -m 644 "$HERE/assets/icon.png" "$STAGE/usr/share/icons/hicolor/256x256/apps/macang-store.png"

cat > "$STAGE/usr/share/applications/macang-store.desktop" <<'DESK'
[Desktop Entry]
Type=Application
Name=码仓商店
Name[zh_CN]=码仓商店
Name[en]=Macang
Comment=Macang native GitHub client (Rust + egui, no WebView)
Comment[zh_CN]=码仓商店 原生桌面版：全中文 GitHub 客户端
Exec=macang-store
Icon=macang-store
Terminal=false
Categories=Development;Utility;Network;
Keywords=github;git;macang;码仓商店;仓库;
StartupWMClass=macang-store
DESK

install -m 644 "$HERE/README.md" "$STAGE/usr/share/doc/macang-store/README.md"
install -m 644 "$HERE/LICENSE" "$STAGE/usr/share/doc/macang-store/copyright"

cat > "$STAGE/DEBIAN/control" <<CTL
Package: macang-store
Version: $VER
Section: devel
Priority: optional
Architecture: amd64
Depends: libc6 (>= 2.34), libgcc-s1, libssl3, libgl1, libegl1, libx11-6, libxcursor1, libxrandr2, libxi6, libxkbcommon0, libxkbcommon-x11-0, libglib2.0-0, xdg-utils
Maintainer: mcajun87 <mcajun87@users.noreply.github.com>
Installed-Size: $(du -sk "$STAGE/usr" | cut -f1)
Homepage: https://github.com/mcajun87/linux-native-apps
Description: Macang native GitHub client for Ubuntu (Rust + egui, no WebView)
 Pure Rust native desktop client that rebuilds Macang 5.28.0 (zh-github): all-Chinese GitHub
 client with repositories, cloud dashboard, trending, repo code/commits/issues/pulls/releases/
 actions, README rendering, file editing, diff, search, notifications, gists, profiles,
 command palette, light/dark themes and multi-account switching. Not a web wrapper: the UI
 is drawn directly with OpenGL via egui/eframe.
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
DEB="$OUT_DIR/MacangStore_${VER}_amd64.deb"
dpkg-deb --build --root-owner-group "$STAGE" "$DEB" >/dev/null
rm -rf "$OUT_DIR/stage"
echo ">> 打包完成: $DEB ($(du -h "$DEB" | cut -f1))"
