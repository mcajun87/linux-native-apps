# SSZ 原生版（ssz-native）

按上游仓库 [junyaoWu133/ssz](https://github.com/junyaoWu133/ssz)（Windows C#/WPF 主机入侵检测与响应演示系统）的规则、检测面与交互语义重写的 **Linux 纯 Rust 原生 EDR 控制台**。上游由内置 JSON 规则、Sigma 规则、IOC 模板、Sysmon/安全日志增强、服务与 GUI 的 IPC、日志滚动、replay、历史与告警去重、跨进程/beacon 关联检测、自身完整性监控等组成；本原生版在 Linux 上用 `/proc` 轮询 + Unix Socket 引擎 + GTK 3 原生界面按同一套模型重做。

**不使用 Electron / Vue / WebView / WebKit / Python / 网页壳**。引擎与界面均为 Rust 原生编译。

## 功能对照

| 上游模块 | 原生版对应 |
| --- | --- |
| 33 条 JSON 检测规则（含 Sigma 3 条、IOC 模板） | `assets/builtin_rules.json`（含 Linux 补充规则，共 37 条，按 `include_str!` 内嵌并首次启动时落到数据目录 `rules/`）；`assets/sigma_builtin.yml`（4 条 Sigma YAML 规则，含 Linux 侦察命令） |
| IOC 情报匹配（域名 / IP / 哈希 / 路径正则） | `assets/ioc/{domains.txt,ips.txt,hashes.txt,paths_regex.txt,README.md}`；引擎加载并对进程可执行文件哈希、命令行与网络目标做匹配，命中 IOC 哈希可产生 critical 告警 |
| Sysmon / 安全日志增强 | 用 `/proc` 进程表与 `/proc/<pid>/cmdline`、`/proc/net/{tcp,tcp6,udp,udp6}`、目录文件系统快照模拟事件来源，生成 `logs/events.jsonl`、`logs/alerts.jsonl`、`security-events.jsonl`、`memory/` 留档 |
| 检测服务 + GUI IPC | `ssz-native --engine` 后台引擎监听 Unix Socket（默认 `${XDG_RUNTIME_DIR:-/tmp}/ssz-native-{uid}.sock`）；GUI 自动连接，未运行时自动拉起引擎子进程，JSON 行协议实时推送告警与统计 |
| 检测逻辑：临时目录可执行/脚本落地、Shell 下载执行链、Sigma 规则、跨进程关联、beacon 心跳、自身完整性 | `src/engine.rs`：规则求值、Sigma 解析、beacon（同 PID 同 ip:port 60 秒内 ≥8 次非 loopback 连接）、进程父子关联与攻击链 `ancestry`、自身文件（rules/sigma/ioc 顶文件与当前可执行文件）哈希基线监控（变化产生 critical 告警，并更新基线） |
| 告警去重、历史、日志滚动、replay | 引擎内告警去重与滚动日志；`--replay <文件>` 重放事件触发检测；GUI「历史」读取最近 `logs/alerts.jsonl`，「清空」清理监控窗口与 `alerts.jsonl` |
| 告警处理（终止进程树） | 告警卡「终止进程」经 Socket 发送 `kill`，引擎按父子关系终止整棵进程树；卡片变为「已终止」并禁用按钮，攻击链目标变红 |
| 告警界面与设置 | 深色安全风 GTK 3 界面（760×820）：顶栏品牌与引擎连接状态；告警页统计（规则 / Sigma / IOC / 事件 / 当前进程 / 事件每秒）、告警卡（严重度徽章、技术编号 ATT&CK、消息、建议、时间、进程、攻击链面板）；设置页开机自启（写入/删除 `~/.config/autostart/ssz-native.desktop`）、检测面说明、重新连接、打开数据/规则/日志目录与限制说明 |
| CLI | `--engine` 启动检测引擎；`--replay <路径>` 重放事件文件；`--seed` 初始化数据目录内置规则与 IOC；`--help` / `--version` |

## 目录结构

```
ssz-native/
├── Cargo.toml / Cargo.lock
├── build_deb.sh
├── README.md / 使用说明.md
├── assets/
│   ├── app-icon.png / icon.png
│   ├── builtin_rules.json      # 37 条内置规则（JSON）
│   ├── sigma_builtin.yml       # 4 条 Sigma 规则
│   └── ioc/                    # domains/ips/hashes/paths_regex 模板与 README
└── src/
    ├── main.rs                 # CLI 入口与 GUI 分发
    ├── model.rs                # 路径约定、事件/告警/统计/协议结构、持久化
    ├── engine.rs               # 检测引擎、规则/Sigma/IOC、关联、自身完整性、Unix Socket IPC
    └── app.rs                  # GTK 3 告警与设置界面
```

## 构建与运行

```bash
# 依赖：Rust 工具链、GTK 3 开发库（libgtk-3-dev pkg-config）
cargo build --release --offline
./target/release/ssz-native            # 打开 GUI，自动拉起引擎
./target/release/ssz-native --engine   # 仅启动后台引擎
```

常用环境变量：`SSZ_DATA_DIR`（默认 `~/.local/share/ssz-native`）、`SSZ_SOCKET`（默认 `${XDG_RUNTIME_DIR:-/tmp}/ssz-native-{uid}.sock`）、`SSZ_WATCH_DIRS`（额外监控目录，冒号分隔）、`SSZ_EXCLUDE`（排除路径，冒号分隔）。

打包：`bash build_deb.sh` 在 `dist/` 生成 deb、便携 tar 与源码 tar。

## 实机验证记录

- `cargo test` 3 项单元测试通过；规则/Sigma/IOC 资产经 `include_str!` 编入并落盘。
- 引擎实机触发 6 条告警（含 IOC 哈希 critical）与真实 `network.connect` 事件。
- 图形界面实机触发（临时目录可执行、Shell 下载执行、临时脚本落地、Sigma Linux 侦察命令）得到 4 条真实告警：高「临时目录可执行文件启动」T1204.002、高「Shell 下载执行链路」T1059.004、中「临时目录脚本落地」T1105、低「Sigma: Linux 侦察命令」T1033；选中告警卡可看到完整父子进程攻击链。
- 「终止进程」选中 PID 的告警：进程 `alive=no`，出现「已终止进程树（1 个进程）」提示，卡片显示已终止徽章，攻击链目标变红。
- 「历史」从 `logs/alerts.jsonl` 读取到 4 条；「清空」后 `alerts.jsonl` 被删除且页面显示暂无历史告警。
- 设置页「开机自启」开关：开启写入 `~/.config/autostart/ssz-native.desktop`（含当前可执行文件路径），关闭删除。
- 自身完整性：运行中修改数据目录 `rules/linux-shell-download.json` 约 3.5 秒内产生 critical「自身完整性监控」T1562.001；恢复文件也会记录并更新基线。
- 网络捕获：`/proc/net/tcp` 解析到真实新连接事件（如 `bash 1.1.1.1:80`）。

## 已知限制（如实说明）

- Linux 版为纯用户态 `/proc` 轮询（进程 40 ms、网络 150 ms），生命周期短于轮询间隔的超短命进程可能漏掉 `process.start`；测试触发时请让目标进程保持约 100 ms 以上。
- 不采集 DNS 查询事件，因此域名类 IOC 与依赖 DNS 的隧道规则无法真实触发（域名 IOC 文件可填写但当前不会匹配到真实 DNS 流量）；IP 与文件哈希 IOC 可正常匹配。
- IOC 通过数据目录 `ioc/` 下模板文件配置，初始模板为空；修改规则/Sigma/IOC 需重启引擎，运行中修改会触发自身完整性告警。
- beacon 关联只对同一 PID 同一 `ip:port` 的非 loopback 连接生效（60 秒 ≥8 次）；每次新建进程的短连接不会累积。
- 自身完整性覆盖 `rules/`、`sigma/`、`ioc/` 顶层文件与当前可执行文件；不覆盖内核模块、动态库注入等更底层篡改。
- 上游 Windows 的 Sysmon/Windows 安全日志/ETW 在 Linux 无对应物，用 `/proc` 与目录快照语义映射，不采集系统审计日志。