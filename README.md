# MiniHIPS 原生版（minihips-native）

按上游仓库 [lyc8503/MiniHIPS](https://github.com/lyc8503/MiniHIPS) 的功能语义重写的 **Linux 纯 Rust 原生进程级文件访问控制工具**。上游是 Windows 端的原型（`src/main.rs`、`src/executor/core.rs`、`src/etw/event.rs`），核心语义是「对指定进程按路径规则放行 / 拒绝 / 审计文件访问」；Linux 上没有 ETW 与驱动拦截，本原生版用 **`ptrace` 系统调用追踪**实现等价的进程级规则执行，并配套 GTK 3 原生规则管理界面与命令行模式。

**不使用 Electron / Tauri 前端 / WebView / WebKit / Python / 网页壳**。界面由 Rust + GTK 3 原生控件与 CSS 构成。

## 功能对照

| 上游语义 | 原生版对应 |
| --- | --- |
| 进程匹配条件（按进程名 / 路径 / 通配） | `src/model.rs::Rule`：`process_glob`、`path_glob`（glob 匹配）、`action`（读取 / 写入 / 任意）、效果（拒绝 / 审计） |
| 路径级文件权限策略 | 默认内置 4 条示例规则：`**/.ssh/id_*` 拒绝读取、`/etc/shadow` 拒绝读取、`**/*.key` 审计任意、`**/secret*` 拒绝任意；可在界面启用/停用/删除/新增 |
| 执行器根据策略放行或阻断访问 | `src/tracer.rs`：`ptrace(PTRACE_SYSCALL)` 追踪目标命令及其 `fork/clone/exec` 子进程，在 x86_64 的 `open(2)` / `openat(257)` / `openat2(437)` 进入内核前读取路径并匹配规则；命中「拒绝」时把系统调用返回值改写为 `-EACCES`，被监控进程收到 `Permission denied` |
| 事件日志与实时监控 | 每个被检查的访问写入 `events.jsonl`（JSON Lines），界面「实时访问事件」列表实时显示允许 / 拒绝 / 审计徽章、PID、进程名、动作、路径与命中规则 |
| 规则持久化 | 默认 `~/.config/minihips-native/rules.json`（可用 `MINIHIPS_CONFIG_DIR` 指定目录）；界面保存/恢复默认/增删改规则实时落盘 |
| 配置与命令行执行 | `--run <命令>` 无界面拦截并打印访问事件；`--rules <路径>` 指定规则文件；`--list-rules` 打印规则；`--help` / `--version` |
| 界面 | 深藏青 + 青色 GTK 3 界面（1180×820）：左侧规则列表与新增表单，右侧受控进程命令输入、开始监控/停止、事件统计（总数/已拒绝/允许/审计）与实时事件列表 |

## 目录结构

```
minihips-native/
├── Cargo.toml / Cargo.lock
├── build_deb.sh              # 生成 deb、便携包、源码包
├── README.md / 使用说明.md
├── assets/                   # app-icon.png（256）、icon.png（32）
└── src/
    ├── main.rs               # CLI 参数解析与 GUI 入口
    ├── model.rs              # 规则模型、glob、默认规则、求值、JSON 持久化（含单元测试）
    ├── tracer.rs             # ptrace 追踪与 open/openat/openat2 拦截
    └── app.rs                # GTK 3 界面
```

## 构建与运行

```bash
# 依赖：Rust 工具链、GTK 3 开发库（Ubuntu/Debian: libgtk-3-dev pkg-config）
cargo build --release --offline     # 或联网环境去掉 --offline
./target/release/minihips-native    # 打开图形界面
./target/release/minihips-native --list-rules
./target/release/minihips-native --run cat /tmp/test/secret.txt
```

打包：`bash build_deb.sh` 在 `dist/` 生成 `minihips-native_1.0.0_amd64.deb`、`minihips-native-1.0.0-linux-x64.tar.gz`、`minihips-native-1.0.0-src.tar.gz`。

## 实机验证记录

- `cargo test` 2 项单元测试通过（规则 glob 匹配、默认规则求值）。
- `MINIHIPS_CONFIG_DIR=/tmp/mh_cfg timeout 10 ./target/release/minihips-native --run cat /tmp/mh_test/secret.txt` → 输出 `deny cat ... /tmp/mh_test/secret.txt` 与 `Permission denied`，退出码 1；读 `public.txt` 正常输出内容、退出码 0。
- 图形界面实机点击「开始监控」执行 `cat /tmp/mh_test/secret.txt`：统计显示事件 11 / 已拒绝 1 / 允许 10 / 审计 0，事件流中可见目标路径命中 `default-secret-deny` 被拒绝，进程退出码 1；规则新增、保存、删除与恢复默认均验证落盘生效，停止监控可中断运行中的受控进程。

## 已知限制（如实说明）

- Linux 版仅能监控**由本应用启动并追踪的命令及其子进程**（`--run` 或界面「开始监控」），不是全系统常驻 HIPS，不追踪已在运行的其他进程；这是用 ptrace 替代 Windows 内核回调/ETW 的边界。
- 仅拦截 `open` / `openat` / `openat2` 路径访问；通过继承的文件描述符读写、`mmap`、`execve` 直接执行等不覆盖。
- 路径在匹配前做规范化（`canonicalize`），相对路径与符号链接会解析为真实路径；文件系统变化与规范化之间存在理论竞态。
- 仅支持 x86_64 Linux（系统调用号 2 / 257 / 437 与寄存器约定）；ARM64 需另行适配系统调用号。
- 上游 Windows 的 ETW、驱动、注册表等内容在 Linux 无对应物，未做仿制。

## 许可与来源

上游 [lyc8503/MiniHIPS](https://github.com/lyc8503/MiniHIPS) 的实现思路与规则语义为参考；本目录为独立编写、按功能重做的 Linux 原生版本。