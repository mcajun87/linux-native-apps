#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "$0")" && pwd)"
VER="1.2.0"
OUT="$ROOT/dist"; mkdir -p "$OUT"
STAGE="$(mktemp -d /tmp/sogou-ime.XXXXXX)"; trap 'rm -rf "$STAGE"' EXIT
cp -a "$ROOT/root/." "$STAGE/"
mkdir -p "$STAGE/DEBIAN"
cp "$ROOT/debian/control" "$STAGE/DEBIAN/control"
install -m 755 "$ROOT/debian/postinst" "$STAGE/DEBIAN/postinst"
SIZE_KB="$(du -sk "$STAGE" | awk '{print $1}')"
sed -i "s/^Installed-Size:.*/Installed-Size: $SIZE_KB/" "$STAGE/DEBIAN/control"
DEB="$OUT/fcitx5-sogou-ime_${VER}_all.deb"
dpkg-deb --build --root-owner-group "$STAGE" "$DEB" >/dev/null
echo "$DEB"; ls -lh "$DEB"
