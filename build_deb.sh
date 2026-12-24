#!/bin/bash
set -e
cd "$(dirname "$0")"
export PATH="$HOME/.cargo/bin:$PATH"
cargo build --release --offline
VER=3.0.0
STAGE="dist/stage"
rm -rf dist && mkdir -p "$STAGE/DEBIAN" "$STAGE/usr/bin" "$STAGE/usr/share/applications" "$STAGE/usr/share/icons/hicolor/256x256/apps" "$STAGE/usr/share/fonts/opentype/source-han-sans-cn" "$STAGE/usr/share/doc/huorong-security-native"
cp target/release/huorong-security-native "$STAGE/usr/bin/huorong-security-native"
cp assets/icon-256.png "$STAGE/usr/share/icons/hicolor/256x256/apps/huorong-security-native.png"
mkdir -p "$STAGE/usr/share/huorong-security-native/icons"
cp assets/official_png/*.png "$STAGE/usr/share/huorong-security-native/icons/"
cp assets/fonts/SourceHanSansCN-Bold.otf assets/fonts/SourceHanSansCN-Regular.otf "$STAGE/usr/share/fonts/opentype/source-han-sans-cn/"
chmod 644 "$STAGE/usr/share/fonts/opentype/source-han-sans-cn/"*.otf
cat > "$STAGE/usr/share/applications/huorong-security-native.desktop" <<'DESK'
[Desktop Entry]
Type=Application
Name=火绒安全软件
Name[en]=Huorong Security
Comment=火绒安全 Linux 原生版（查杀、清理、防御体检、硬件检测）
Exec=huorong-security-native
Icon=huorong-security-native
Terminal=false
Categories=System;Security;
StartupWMClass=huorong-security-native
DESK
cat > "$STAGE/usr/share/doc/huorong-security-native/README.md" <<'DOC'
# 火绒安全软件 Linux 原生版 3.0.0

Rust + GTK3 原生桌面应用（无 Electron / WebView），常驻内存约 40–55 MB。界面布局、图标与文案对齐火绒安全软件 6.0.13.5 官方资源，在 Linux 上实现真实可用的用户态安全功能：

- 首页安全总览、防御体检与系统基线检查
- 病毒查杀：EICAR 特征库、PE/脚本启发式、启动项/持久化只读查杀（autostart、systemd、cron、Shell 配置）
- 云查杀：可选 VirusTotal API Key，仅发送 SHA-256，不上传文件；支持逐项隔离/信任
- 系统清理：24 类白名单缓存的勾选、预演、二次确认、系统目录护栏；回收站内容默认不勾选
- 硬件检测：CPU / 内存 / 磁盘 / 温度 / GPU / 内核 / 主机名真实读数，读不到不伪造
- 隔离区与信任区：隔离、恢复、彻底删除、信任项管理（禁止整盘或系统关键目录白名单）
- 安全工具：文件粉碎（0x00 覆写）、XDG 启动项开关
- 严格模式：管理密码保护，清理/隔离/信任/恢复/粉碎/启动项切换逐项验密
- 全部功能不含关机、重启、睡眠、休眠或锁屏，仅退出软件

Linux 版不加载 Windows 内核驱动，所有功能均为用户态原生实现。
DOC
cat > "$STAGE/DEBIAN/control" <<CTL
Package: huorong-security-native
Version: $VER
Section: utils
Priority: optional
Architecture: amd64
Depends: libgtk-3-0, libc6 (>= 2.34)
Maintainer: Local Build <local@localhost>
Installed-Size: $(du -sk "$STAGE/usr" | cut -f1)
Description: 火绒安全软件 Linux 原生版
 Rust + GTK3 native security toolkit for Linux: EICAR/suspicious executable scan,
 quarantine, file shredding, autostart management and baseline checks.
CTL
cat > "$STAGE/DEBIAN/postinst" <<'POST'
#!/bin/sh
command -v fc-cache >/dev/null 2>&1 && fc-cache -f >/dev/null 2>&1 || true
exit 0
POST
chmod 755 "$STAGE/DEBIAN/postinst"
dpkg-deb --build --root-owner-group "$STAGE" "dist/huorong-security-native_${VER}_amd64.deb" >/dev/null
ls -lh "dist/huorong-security-native_${VER}_amd64.deb"
