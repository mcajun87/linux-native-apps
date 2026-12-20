# Linux 原生桌面软件

用 Rust + GTK3 编写的低内存 Linux 原生桌面软件集合，按软件分分支维护：

| 分支 | 软件 | 技术栈 | 说明 |
| --- | --- | --- | --- |
| `doubao-native` | 豆包电脑版 3.0.0 | Rust + GTK3 | 纯 Rust 原生工作界面 + 纯 Rust 本地任务引擎（doubao-worker）；不内嵌网页、不含 Python/WebKit |
| `doubao-official-wine` | 豆包官方 Windows 版（Wine）3.0.0 | Rust + GTK3 | 独立软件：Wine 运行官方 Windows 客户端，独立前缀，内置 Rust tar/zstd 离线解包 |
| `doubao-web` | 豆包网页版 3.0.0 | Rust（纯启动器） | 独立网页入口：系统默认浏览器打开官网，不内嵌网页，与电脑版/Wine 版分开 |
| `deepseek-harness-native` | DeepSeek Harness 原生控制台 2.0.0 | Rust + GTK3 | 深色侧边栏工作台、会话历史、运行时诊断、隔离 DSH_HOME、npm 安装官方 dsh、`dsh plugin` 插件管理；参考官方与第三方源码，纯 GTK3 无 WebView |
| `traffic-monitor-native` | 流量监控原生版 1.0.0 | Rust + GTK3 | TrafficMonitor 重写：置顶网速悬浮窗 + 网卡/CPU/内存/磁盘/GPU/温度详情，数据来自 /proc 与 /sys |
| `odin-assistant` | 搞机助手 1.0.0 | Rust + GTK3 | Odin4 线刷界面（BL/AP/CP/CSC、--check-only、确认后刷入）+ ADB 快捷工具 |
| `doubao-ime` | 豆包输入法 1.0.0 | Rust + GTK3 + Fcitx5 | 豆包蓝白圆角候选窗、150 万词库、全拼/7 套双拼、云拼音；纯 Rust 设置面板 |
| `sevenzip-native` | 7-Zip 文件管理器 1.0.0 | Rust + GTK3 + 官方 7zz 26.02 | 纯 Rust 原生文件管理器，压缩/解压由随包官方 7zz 引擎完成，无 Electron |
| `monkey-audio-native` | Monkey's Audio 无损音频 1.0.0 | Rust + GTK3 + 官方 MAC 13.72 | 原生 APE 无损压缩/解压/校验，内置 mac + libMAC.so.17 |
| `image-viewer-native` | 看图王 1.0.0 | Rust + GTK3 + GDK-Pixbuf | 原生看图：缩放、旋转、翻转、幻灯片、文件夹列表 |
| `download-manager-native` | 极速下载管理器 1.0.0（IDM 类） | Rust + GTK3 + ureq(rustls) | 多线程 HTTP Range 分段下载、暂停/继续、取消、实时速度 |
| `toolbox-native` | 图吧工具箱 1.0.0 | Rust + GTK3 | 硬件概览、存储分区、温度传感器、内存/磁盘写入测速、系统诊断 |
| `foobar2000-plus-native` | foobar2000 Plus 1.0.0 | Rust + GTK3 + ffmpeg/ffplay | 深色现代界面：播放列表、标签编辑、FLAC/MP3/WAV/OGG/Opus/AAC 转换、EBU R128 响度分析 |
| `thinkpad-native` | ThinkPad 电脑管家 2.0.1 | Rust + GTK3 | 电池养护、散热与性能、硬件信息、启动项、设置；常驻约 15–17 MB |
| `sogou-ime` | 搜狗风格输入法 1.2.0 | Fcitx5 + GTK3 | 150 万词大词库（22.04 兼容 v1 格式）、全拼/7 套双拼、云拼音/预测/模糊音、深浅圆角皮肤、新版设置面板 |
| `huorong-native` | 火绒安全软件 1.0.0 | Rust + GTK3 | 病毒查杀、隔离区、文件粉碎、启动项管理、系统基线检查 |
| `ttplayer-native` | 千千静听 7.1 | Rust + GTK3 | 原版经典皮肤、真实播放、LRC 歌词、M3U 播放列表、10 段均衡器 |

发行包与中文使用说明同步存放在本地 `D:\Linux系统软件\`。
