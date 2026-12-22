#!/usr/bin/env bash
# 构建独立入口「豆包网页版」deb（纯 Rust 启动器，用系统浏览器打开官网，不内嵌网页）
set -euo pipefail
ROOT="$(cd "$(dirname "$0")" && pwd)"
OUT="${1:-$ROOT/dist}"
VER="3.0.1"
BIN="$ROOT/target/release/doubao-web"
[ -x "$BIN" ] || { echo "找不到 target/release/doubao-web，请先 cargo build --release --offline"; exit 1; }
STAGE="$(mktemp -d /tmp/doubao-web-deb.XXXXXX)"
trap 'rm -rf "$STAGE"' EXIT
mkdir -p "$OUT" "$STAGE/DEBIAN" "$STAGE/usr/bin" "$STAGE/usr/share/applications" "$STAGE/usr/share/doc/doubao-web"
install -m 755 "$BIN" "$STAGE/usr/bin/doubao-web"
strip --strip-unneeded "$STAGE/usr/bin/doubao-web" 2>/dev/null || true
cat > "$STAGE/usr/share/applications/doubao-web.desktop" <<'DESK'
[Desktop Entry]
Type=Application
Name=豆包网页版
Name[zh_CN]=豆包网页版（独立网页）
Name[en]=Doubao Web
GenericName=豆包网页版
Comment=独立网页入口：用系统默认浏览器打开豆包官网（不内嵌网页）
Exec=/usr/bin/doubao-web
Icon=web-browser
Terminal=false
Categories=Network;Office;
Keywords=Doubao;豆包;网页版;Web;
StartupNotify=true
DESK
cat > "$STAGE/usr/share/doc/doubao-web/README.md" <<'DOC'
# 豆包网页版 v3.0.1 — 独立入口（纯 Rust）

网页是网页：本入口不内嵌网页、不含 WebView、不包含任何账号同步或本地任务代码。
它只是一个用 Rust 写的系统启动器，运行 `xdg-open https://www.doubao.com/chat/`，在你的默认浏览器里打开豆包官网。

- 与「豆包电脑版（Linux 原生 Rust + GTK3）」分开安装、分开菜单、分开进程。
- 与「豆包官方 Windows 版（Wine）」也完全分开。
- 命令行：`doubao-web`（打开浏览器）、`doubao-web --url`（打印网址）、`doubao-web --version`。

依赖：`xdg-utils`（或系统自带的 gio / sensible-browser）。启动：应用菜单「豆包网页版」或终端 `doubao-web`。
DOC
SIZE_KB="$(du -sk "$STAGE/usr" | awk '{print $1}')"
cat > "$STAGE/DEBIAN/control" <<EOF
Package: doubao-web
Version: $VER
Section: net
Priority: optional
Architecture: amd64
Installed-Size: $SIZE_KB
Depends: xdg-utils
Maintainer: Local Build <build@localhost>
Description: 豆包网页版独立入口（纯 Rust，系统浏览器打开，不内嵌网页）
 独立网页入口：纯 Rust 启动器调用系统默认浏览器打开 https://www.doubao.com/chat/；不内嵌网页，与豆包电脑版、官方 Windows（Wine）版完全分开。
EOF
cat > "$STAGE/DEBIAN/postinst" <<'POST'
#!/bin/sh
set -e
command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database -q /usr/share/applications >/dev/null 2>&1 || true
exit 0
POST
chmod 755 "$STAGE/DEBIAN/postinst"
DEB="$OUT/doubao-web_${VER}_amd64.deb"
dpkg-deb --build --root-owner-group "$STAGE" "$DEB" >/dev/null
echo "$DEB"
ls -lh "$DEB"
