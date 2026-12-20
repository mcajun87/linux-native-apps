# Linux 原生桌面软件

用 Rust + GTK3 编写的低内存 Linux 原生桌面软件集合，按软件分分支维护：

| 分支 | 软件 | 技术栈 | 说明 |
| --- | --- | --- | --- |
| `doubao-native` | 豆包桌面版 2.2.0 | Rust + GTK3 | 原生工作界面 + 本地任务引擎；账号同步双模式：A 内嵌官方网页（WebKit2GTK）/ B Wine 运行官方 Windows 客户端（官方包无 Linux 原生版） |
| `thinkpad-native` | ThinkPad 电脑管家 2.0.1 | Rust + GTK3 | 电池养护、散热与性能、硬件信息、启动项、设置；常驻约 15–17 MB |
| `sogou-ime` | 搜狗风格输入法 1.2.0 | Fcitx5 + GTK3 | 150 万词大词库（22.04 兼容 v1 格式）、全拼/7 套双拼、云拼音/预测/模糊音、深浅圆角皮肤、新版设置面板 |
| `huorong-native` | 火绒安全软件 1.0.0 | Rust + GTK3 | 病毒查杀、隔离区、文件粉碎、启动项管理、系统基线检查 |
| `ttplayer-native` | 千千静听 7.1 | Rust + GTK3 | 原版经典皮肤、真实播放、LRC 歌词、M3U 播放列表、10 段均衡器 |

发行包与中文使用说明同步存放在本地 `D:\Linux系统软件\`。
