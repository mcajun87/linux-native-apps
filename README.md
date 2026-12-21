# HRSword 火绒安全分析工具 原生版（hrsword-native）

对应上游仓库 [szdyg/HRSword](https://github.com/szdyg/HRSword)。**上游仓库发布的是 Windows 闭源二进制（Git LFS 指针未含可读源码）与界面资源**，没有可编译的源代码；本原生版依据上游 `secanalysisui.ui` 解包出的真实界面资源（`dlg_main.xml` 1456×916、7 个主 tab `system/process/autorun/service/drives/network/sysdiag`、`view_*.xml`、`strings/zh-cn.xml`、`skin/black|white/gs.xml`、`img/logo.svg`）的布局、中文文案、深浅双皮肤，以及「火绒安全分析工具」的功能语义，用 **Linux 纯 Rust + GTK 3** 重做，所有数据来自本机真实系统接口。

**不使用 Electron / WebView / WebKit / Python / 网页壳**。界面由 Rust + GTK 3 原生控件与 CSS 构成，logo 由上游 `img/logo.svg` 经 ImageMagick 转成 PNG 内嵌。

## 界面对照（按上游 `secanalysisui.ui` 的 7 个主 tab）

| 上游模块（`secanalysisui.ui`） | 原生版对应（Linux 真实数据源） |
| --- | --- |
| 主窗口 1456×916、顶部 logo 与橙色品牌、底部状态 | `src/app.rs`：1360×860（最小 1080×680），顶栏 `logo + HRSword 火绒安全分析工具 · Linux 原生版`、版本说明、浅色/深色皮肤切换；左侧 86px 7 项导航（系统/进程/启动项/服务/驱动/网络/系统诊断）与底部 toast/数据来源 |
| `skin/black/gs.xml`、`skin/white/gs.xml` 双皮肤 | `css(dark)` 逐项对应黑皮肤色板（bg `#1f1f1f`、header `#242424`、panel `#2d2d2d`、border `#3d3d3d`、text `#dddddd`、accent `#de8705` 等）；`css(false)` 对应白皮肤（bg `#f4f4f4`、header `#ffffff`、border `#bfbfbf`、text `#1f1f1f`、accent `#ff9800` 等）；点击顶栏按钮即时切换 |
| **系统**：实时行为监控日志、过滤/搜索/导出、开启/停止监控 | 工具栏开启监控/停止监控/清空全部日志/导出日志（TSV，文件选择器）+ 执行/文件/网络/退出过滤 + 搜索；统计卡总日志数/显示日志数/监控状态；表格列 时间/PID/进程名/动作/参数/路径/结果。监控线程每 200 ms 扫描 `/proc` 新/退出进程，每 400 ms 从 `/proc/net/{tcp,tcp6}` 捕获新非未指定地址连接并映射到进程，每 400 ms 对 `HRSWORD_WATCH_DIRS` 目录快照（默认 `~/.config/autostart:~/.local/bin:/etc/cron.d`）捕获文件新建/修改/删除 |
| **进程**：进程与父子关系、CPU/内存、路径/命令行、模块/句柄/线程/环境详情、结束进程 | `/proc/<pid>/stat`、`status`、`cmdline`、`exe`、`maps`、`fd`、`task`、`environ`（token/key/secret/password 值展示时脱敏）；8 列 进程名/PID/PPID/用户/CPU%/内存/路径/描述·命令行；支持树形缩进（进程树 开/关）；底部 4 个 Notebook 子页模块(maps)/句柄(fd)/线程(task)/环境(environ)；1.5 s 自动原位更新保留滚动与选中；手动刷新保留选中 pid 与滚动位置；结束进程弹中文确认框（取消/结束进程），SIGTERM → 180 ms → SIGKILL |
| **启动项**：自启项分类列表 | 扫描桌面自启 `~/.config/autostart`、`/etc/xdg/autostart`；systemd 启用 wants 链接；用户 `crontab -l`、`/etc/crontab`、`/etc/cron.d/*`；Shell 启动文件（`.bashrc/.profile/.bash_profile/.zshrc`、`/etc/profile`、`/etc/bash.bashrc`）；`/etc/ld.so.preload`、`/etc/ld.so.conf.d/*.conf`；`/etc/modules`、`/etc/modules-load.d/*`；分类下拉（全部/桌面自启/Systemd 服务/计划任务/Shell 启动/动态链接/内核模块）+ 刷新 + 计数；表列 名称/类别/路径/状态/详情 |
| **服务**：Windows 服务列表与启动/停止/重启 | `systemctl list-unit-files --type=service` 与 `list-units --all` 合并（回退扫 wants 目录），解析 Description/ExecStart；表列 服务名/显示名·描述/状态/启动类型/PID/路径；启动/停止/重启按钮调用 `systemctl start/stop/restart` 并在 toast 显示真实成功或失败 stderr；PID 从 `/proc/<pid>/cgroup` 的 `.service` 归属提取 |
| **驱动**：内核驱动列表与磁盘/卷 | 「内核模块」读 `/proc/modules`（模块名/内存大小/引用计数/依赖模块/状态）；「存储设备与挂载」合并 `/sys/block`（过滤 loop/ram/zram/fd/sr 虚拟设备，仅真实块设备如 pmem0/1/2）与 `/proc/mounts`（过滤伪文件系统），表列 设备/源、类型、详细信息、挂载点、状态 |
| **网络**：TCP/UDP 连接、进程归属、安全状态 | `/proc/net/{tcp,tcp6,udp,udp6}` 解析十六进制地址端口、TCP 状态码转名称；用 `/proc/*/fd` 的 `socket:[inode]` 反查 PID 与进程名；表列 进程名/PID/协议/本地地址/远端地址/状态/访问模式/安全状态；按 LISTEN > ESTABLISHED > UDP > SYN_SENT > CLOSE_WAIT > 其他 > TIME_WAIT 排序且无主套接字靠后；支持搜索与 1.5 s 自动刷新 |
| **系统诊断**：安全体检 + 系统摘要/硬件/网络配置/环境变量/已安装应用/Hosts | 外层「系统诊断」含 7 个子页：① 一键诊断：线程顺序执行 11 项真实检查（ld.so.preload、SUID/SGID、/etc 顶层全局可写、UID 0 账号、sshd_config、TCP 监听端口、Cron 任务、/tmp /var/tmp /dev/shm 顶层可执行/脚本、`systemctl --failed`、核心文件权限、/etc/hosts 异常映射），逐项可取消，生成 [安全]/[提示]/[风险] 报告与结论，统计卡监测项/病毒·风险项/诊断耗时，支持导出 txt 与查看配置；② 系统摘要；③ 硬件信息（DMI/CPU/内存/磁盘）；④ 网络配置；⑤ 环境变量（脱敏）；⑥ 已安装应用（解析 `/var/lib/dpkg/status`，含搜索与一键复制）；⑦ Hosts 管理（读取/编辑/保存 `/etc/hosts`、复制） |

## 目录结构

```
hrsword-native/
├── Cargo.toml / Cargo.lock
├── build_deb.sh
├── README.md / 使用说明.md
├── assets/                 # app-icon.png（256）、logo.png（64）、icon.png（32）
└── src/
    ├── main.rs             # GUI 入口、--selftest、--help、--version
    ├── collect.rs          # 全部真实采集逻辑（/proc、/sys、systemctl、dpkg、诊断、监控线程）
    └── app.rs              # GTK 3 七页界面与深浅皮肤
```

## 构建与运行

```bash
# 依赖：Rust 工具链、GTK 3 开发库（libgtk-3-dev pkg-config）
cargo build --release --offline
./target/release/hrsword-native            # 打开 GUI
./target/release/hrsword-native --selftest # 打印各采集面真实计数
```

环境变量 `HRSWORD_WATCH_DIRS`（冒号分隔）可配置「系统」页文件监控目录。打包：`bash build_deb.sh` 在 `dist/` 生成 deb、便携 tar、源码 tar。

## 实机验证记录

- `--selftest`：`procs=54 autorun=19 services=102 modules=5 devices=15 net=65 packages=1305 diag=11 risks=2`（设备过滤后真实块设备 15 条）。
- 系统监控：开启后触发测试脚本（创建/退出进程、写监控目录文件、Python 后台连接 1.1.1.1:80），捕获 13 条真实事件（新建/退出进程、文件新建 `/tmp/hr_watch/demo.txt`、新建 TCP 连接 `python3 ... -> 1.1.1.1:80 socket:[...]`），单行展示无换行污染。
- 进程页：树形显示 pid 1 根链与真实 CPU%/内存；选中 `sleep 150`（PID 47757）底部显示 `/usr/bin/sleep` 的 maps 模块详情；此前用确认对话框结束 sleep（PID 47198）实测 `alive=no`、列表移除并 toast「已结束进程」。
- 启动项 15/15 真实项（systemd 启用链接、crontab、cron.d、profile/bash.bashrc、ld.so.conf.d 等）；服务 102 个 systemd unit；驱动 5 个内核模块（elkeid、fmmap、hpvs_030507、hpvs_proxy、virtio_fmmap）与 pmem0/1/2 + 真实挂载；网络 70 条套接字按 LISTEN/ESTABLISHED 排序并映射到 mcp_vm_server、gost、Xvnc、python3、chrome、caddy 等进程，无主套接字标注「属主不可见」。
- 系统诊断一键体检执行 11 项，耗时 0.4 s：监测项 11 / 风险项 2 / 提示 6 / 安全 3；报告列出真实发现（/etc 顶层 5 个全局可写文件、临时目录 15 个可执行文件/脚本、32 个 SUID/SGID、20 个监听端口、Cron 4 条、Hosts 20 条自定义映射等）。
- 已安装应用列出 1305 个 dpkg 包；Hosts 页显示真实 `/etc/hosts`，点击「保存修改」如实失败并 toast「保存 /etc/hosts 失败：Permission denied (os error 13)（需要 root 权限）」；点击顶栏按钮切到浅色皮肤成功（HRSword white 配色生效）。

## 已知限制（如实说明）

- **上游无真实源码**：只有闭源 Windows 二进制与 `.ui` 界面资源；本版按照界面布局/文案/皮肤与功能语义在 Linux 重做，不是逐行移植，也不可能运行原 Windows 二进制组件。
- 进程/网络/文件事件来自纯用户态 `/proc` 轮询与目录快照（200–400 ms），生命周期极短（<200 ms）的进程可能漏检；文件监控只覆盖配置的目录（默认 `~/.config/autostart:~/.local/bin:/etc/cron.d`），不是全盘文件系统过滤驱动。
- 普通用户无法读取 root 进程的 `exe/fd/maps/environ`，网络套接字属主可能显示「属主不可见」，这些受 Linux 权限模型限制；以 root 运行可看到更多信息。
- 服务管理依赖 systemd；在容器或非 systemd 环境（如本测试容器 PID 1 非 systemd）所有服务会显示已停止，启动/停止/重启会返回 systemctl 的真实错误，`systemctl --failed` 检查会提示跳过。
- 保存 `/etc/hosts` 需要 root 权限，普通用户保存会真实报 Permission denied；不自动提权。
- 导出日志/导出诊断报告的文件选择器、复制列表/复制 Hosts 的剪贴板操作、服务启停按钮的失败提示路径均已实现并编译，但实机验证以页面展示与关键动作（结束进程、保存 Hosts、浅色切换、监控捕获、一键诊断）为主，未逐一人工点击所有辅助按钮。
- Windows 注册表、驱动对象钩子、ETW、Windows 服务控制管理器在 Linux 无对应物，均映射到 Linux 等价数据源（/proc、/sys、systemd、dpkg、ld.so.preload、cron 等），不模拟 Windows 专有机制。