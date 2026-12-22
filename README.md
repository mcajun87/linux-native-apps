# Linux 原生桌面软件

用 Rust + GTK3 编写的低内存 Linux 原生桌面软件集合，按软件分分支维护：

| 分支 | 软件 | 技术栈 | 说明 |
| --- | --- | --- | --- |
| `doubao-native` | 豆包电脑版 3.0.0 | Rust + GTK3 | 纯 Rust 原生工作界面 + 纯 Rust 本地任务引擎（doubao-worker）；不内嵌网页、不含 Python/WebKit |
| `doubao-official-wine` | 豆包官方 Windows 版（Wine）3.0.0 | Rust + GTK3 | 独立软件：Wine 运行官方 Windows 客户端，独立前缀，内置 Rust tar/zstd 离线解包 |
| `doubao-web` | 豆包网页版 3.0.0 | Rust（纯启动器） | 独立网页入口：系统默认浏览器打开官网，不内嵌网页，与电脑版/Wine 版分开 |
| `deepseek-harness-native` | DeepSeek Harness 原生控制台 1.0.0 | Rust + GTK3 | 调用官方开源 dsh CLI（headless profile）的原生控制台，不是 Electron/WebView 壳 |
| `traffic-monitor-native` | 流量监控原生版 2.0.0（Windows/Android/Ubuntu/iOS 四端） | Rust + GTK3 / eframe / Kotlin / SwiftUI | TrafficMonitor 重写：Ubuntu 原版皮肤悬浮窗+详情；Windows/Android/iOS 原生网速与 CPU/内存/存储监控 |
| `odin-assistant` | 搞机助手 1.0.0 | Rust + GTK3 | Odin4 线刷界面（BL/AP/CP/CSC、--check-only、确认后刷入）+ ADB 快捷工具 |
| `doubao-ime` | 豆包输入法 1.0.0 | Rust + GTK3 + Fcitx5 | 豆包蓝白圆角候选窗、150 万词库、全拼/7 套双拼、云拼音；纯 Rust 设置面板 |
| `thinkpad-native` | ThinkPad 电脑管家 2.0.1 | Rust + GTK3 | 电池养护、散热与性能、硬件信息、启动项、设置；常驻约 15–17 MB |
| `sogou-ime` | 搜狗风格输入法 1.2.0 | Fcitx5 + GTK3 | 150 万词大词库（22.04 兼容 v1 格式）、全拼/7 套双拼、云拼音/预测/模糊音、深浅圆角皮肤、新版设置面板 |
| `huorong-native` | 火绒安全软件 1.0.0 | Rust + GTK3 | 病毒查杀、隔离区、文件粉碎、启动项管理、系统基线检查 |
| `ttplayer-native` | 千千静听 7.1 | Rust + GTK3 | 原版经典皮肤、真实播放、LRC 歌词、M3U 播放列表、10 段均衡器 |

发行包与中文使用说明同步存放在本地 `D:\Linux系统软件\`。
