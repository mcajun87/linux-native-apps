# 火绒安全软件 Linux 原生版 2.0.0

Rust + GTK3 原生桌面应用（无 Electron / WebView），界面参考火绒安全软件 6.0.13.5 的模块结构，在 Linux 上实现真实可用的用户态安全工具。

## 功能（2.0.0，参考 QWGuard 功能语义并入）
- 首页安全总览、防御体检（ASLR、防火墙、kptr_restrict、dmesg_restrict、perf_event_paranoid、AppArmor、主目录权限、Secure Boot）
- 病毒查杀：EICAR 特征库 + PE 启发式（敏感 API/UPX）+ 脚本启发式（PowerShell 编码、mshta、certutil、curl/wget 管道执行等）
- 启动项 / 持久化查杀：只读扫描 autostart、systemd 服务、cron、用户 crontab、Shell 配置中的可疑命令行，不自动隔离系统文件
- 云查杀：可选 VirusTotal API Key，仅发送 SHA-256，不上传文件；逐项隔离、信任、忽略
- 系统清理：10 类白名单缓存/回收站，支持勾选、预演、二次确认、系统目录护栏与占用提示说明；回收站默认不勾选
- 硬件检测：CPU / 内存 / 磁盘 / 温度 / GPU / 内核 / 主机名真实读取，读不到如实标注
- 隔离区与信任区：隔离、恢复、彻底删除；禁止整盘或系统关键目录加入白名单
- 安全工具：文件粉碎（0x00 覆写）、XDG 启动项开关
- 严格模式：管理密码保护，清理/隔离/信任/恢复/粉碎/启动项切换逐项验证密码
- 防护中心策略开关与操作日志
- 设置 / 关于（含 VT Key、密码设置）
- 无任何系统关机、重启、睡眠、休眠、锁屏动作

## 构建
```bash
export PATH="$HOME/.cargo/bin:$PATH"
./build_deb.sh
./build_appimage.sh
# 产物：dist/huorong-security-native_2.0.0_amd64.deb
```

依赖：`libgtk-3-dev`（构建时）、`libgtk-3-0`（运行时）。常驻内存实测 RSS 约 45 MB。
