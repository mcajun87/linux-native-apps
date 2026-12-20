#!/bin/bash
set -e
cd "$(dirname "$0")"
export PATH="$HOME/.cargo/bin:$PATH"
cargo build --release --offline
VER=1.0.0
STAGE="dist/stage"
rm -rf dist && mkdir -p "$STAGE/DEBIAN" "$STAGE/usr/bin" "$STAGE/usr/share/applications" "$STAGE/usr/share/icons/hicolor/256x256/apps" "$STAGE/usr/share/fonts/opentype/source-han-sans-cn" "$STAGE/usr/share/doc/huorong-security-native"
cp target/release/huorong-security-native "$STAGE/usr/bin/huorong-security-native"
cp assets/icon-256.png "$STAGE/usr/share/icons/hicolor/256x256/apps/huorong-security-native.png"
cp assets/fonts/SourceHanSansCN-Bold.otf "$STAGE/usr/share/fonts/opentype/source-han-sans-cn/"
chmod 644 "$STAGE/usr/share/fonts/opentype/source-han-sans-cn/"*.otf
cat > "$STAGE/usr/share/applications/huorong-security-native.desktop" <<'DESK'
[Desktop Entry]
Type=Application
Name=火绒安全软件
Name[en]=Huorong Security
Comment=火绒安全 Linux 原生版（病毒查杀、隔离区、文件粉碎、启动项管理）
Exec=huorong-security-native
Icon=huorong-security-native
Terminal=false
Categories=System;Security;
StartupWMClass=huorong-security-native
DESK
cat > "$STAGE/usr/share/doc/huorong-security-native/README.md" <<'DOC'
# 火绒安全软件 Linux 原生版 1.0.0

Rust + GTK3 原生桌面应用（无 Electron / WebView），常驻内存约 40–50 MB（实测 RSS 约 45 MB）。
参考火绒安全软件 6.0.13.5 Windows 安装包的界面结构与模块清单，在 Linux 上实现真实可用的用户态安全功能：

- 首页安全状态总览与系统基线检查（ASLR、防火墙、kptr_restrict、家目录权限）
- 病毒查杀：真实扫描 EICAR 测试病毒与可疑 Windows 可执行文件（.exe/.scr/.com/.pif）
- 隔离区：文件移入隔离目录，可恢复或彻底删除
- 安全工具：文件粉碎（0x00 多次覆写）、XDG 启动项开关
- 防护中心与日志：四项用户态防护策略开关，操作日志记录
- 设置：关于与数据位置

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
