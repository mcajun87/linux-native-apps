# daily-checkin（Linux 原生版）

按 [kgwl886/daily-checkin](https://github.com/kgwl886/daily-checkin) 的源码语义重做的**纯 Rust + GTK3 原生** Linux 桌面软件，不是网页壳：不启动本地 HTTP 服务、不内嵌 WebView/WebKit/Electron，也不需要 Node.js / PowerShell / Python。

- 引擎逐条移植 `checkin.ps1`：单实例锁、网络就绪等待、每日印章、`PENDING` 补查计数（`notfoundRecheck`）、`refreshAt`、`--only/--force/--passive`、进程检测、自动启动/关闭自己启动的客户端、重试、日志与结果汇总。
- 协议逐条移植 `cdp.js`：自实现 HTTP + WebSocket 客户端，`Runtime.evaluate`、`Input.dispatchMouseEvent` 真实点击、通用按钮扫描 + openers 链 + iframe target 动态重扫、`lsKey` localStorage 兜底、WorkBuddy closed-shadow 气泡轮播。
- 控制台照 `public/index.html` 复刻为 GTK3 暗色界面（#0f1318 / #171d24 / #3fb950 / #58a6ff 等原配色），包含开关、结果徽章、meta 徽章、最近结果、`▶ 只跑这个`、`✎ 自定义规则` 展开编辑、自动刷新日志、实时输出、toast、`▶ 运行全部`、`-Force`、`⬇ 导出 Skill`。
- Windows 专用的 `uia` / `panel` / `clickcard` 像素坐标路径在 Linux 上明确记录 SKIP 且不盖章；调试端口可用时仍走同一套 CDP 流程。

## 构建

```bash
cargo build --release
```

依赖系统 GTK3 开发包（`libgtk-3-dev`）。运行时只需 GTK3 运行库与中文字体。

## 命令行

```bash
daily-checkin                              # 打开原生控制台
daily-checkin --detect                     # 探测本机客户端并生成/修复 apps_config.json
daily-checkin --mode run --force           # 立即签到全部
daily-checkin --mode scan                  # 列出各客户端调试目标
daily-checkin --mode run --only "豆包" --force
daily-checkin --install                    # systemd --user timer + 登录自启（每天 10:05）
daily-checkin --install --time 09:30       # 只按每天 09:30 固定时间
daily-checkin --uninstall
daily-checkin --export-skill               # 导出 dist/daily-checkin-skill.zip
```

配置目录：`DAILY_CHECKIN_HOME`，否则 `$XDG_CONFIG_HOME/daily-checkin` / `~/.config/daily-checkin`。
文件：`apps_config.json`、`apps_config.example.json`、`logs/checkin.log`、`logs/lastrun_<app>.txt`、`logs/_run.lock`。

## 配置字段

与上游 `apps_config.example.json` 完全一致：`name / enabled / note / process / exe / port / waitSeconds / retries / keepRunning / panel / winTitle / openers / actions / done / webview2 / clickcard / bubble / uia / notfoundRecheck / refreshAt / lsKey`。

## 许可

上游 MIT；本重做版同许可。
