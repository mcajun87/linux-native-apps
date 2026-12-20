# 火绒安全软件 Linux 原生版 1.0.0

Rust + GTK3 原生桌面应用（无 Electron / WebView），界面参考火绒安全软件 6.0.13.5 的模块结构，在 Linux 上实现真实可用的用户态安全工具。

## 功能
- 首页安全总览与系统基线检查（ASLR、防火墙、kptr_restrict、家目录权限）
- 病毒查杀：扫描 EICAR 测试病毒与可疑 Windows 可执行文件
- 隔离区：隔离、恢复、彻底删除
- 安全工具：文件粉碎（0x00 覆写）、XDG 启动项开关
- 防护中心策略开关与操作日志
- 设置 / 关于

## 构建
```bash
export PATH="$HOME/.cargo/bin:$PATH"
./build_deb.sh
# 产物：dist/huorong-security-native_1.0.0_amd64.deb
```

依赖：`libgtk-3-dev`（构建时）、`libgtk-3-0`（运行时）。常驻内存实测 RSS 约 45 MB。
