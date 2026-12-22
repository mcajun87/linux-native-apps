# Linux 原生桌面软件

用 Rust + GTK3 编写的低内存 Linux 原生桌面软件集合，按软件分分支维护；**`main` 根目录同时存放「码仓 Macang 5.28.0」完整三端源码（Rust + egui 桌面端 / Kotlin 原生安卓端）与 `docs/macang-README.md` 详细说明**。

| 分支 | 软件 | 技术栈 | 说明 |
| --- | --- | --- | --- |
| `doubao-native` | 豆包电脑版 3.6.0 | Rust + GTK3 | 纯 Rust 原生工作界面 + 纯 Rust 本地任务引擎（doubao-worker）+ 桌面壁纸 + 豆包画布助手（账号池/任务队列/豆包·画布·弹窗·即梦四模式/设置/本地插件 HTTP API/字字动画接口，纯 Rust 原生 CDP 驱动本机 Chromium）+ 豆包驿站（dsh-doubao-dock 语义：多账号池/独立 Chromium 登录采集/在线工作模型目录与偏好/额度与每日签到/工作模式流式思考对话/CDP 签名桥与直连兼容/活动记录/备份导入导出）+ 豆包连接（dsh-doubao-connect 语义：本地 OpenAI 兼容桥 127.0.0.1:18764，11 模型，流式 SSE/工具调用/会话复用/标题本地回答/单飞队列/GTK3 控制窗口）+ 签到中心（dsh-checkin-all 1.5.12 语义：豆包/灵犀/DuMate/AStudio/Qoder/Trae/WorkBuddy/小浣熊/TeleAgent/LobsterAI/CodeArts/DIY，多账号独立记账 + Epic 免费游戏清单）+ 小豆邀请码中心（聚合接力豆实时看板与公开码池）；v3.6.0 界面按澎湃骨架 + Material You 3 + M3 Expressive，全窗口统一思源黑体；不内嵌网页、不含 Python/WebKit |
| `doubao-official-wine` | 豆包官方 Windows 版（Wine）3.0.0 | Rust + GTK3 | 独立软件：Wine 运行官方 Windows 客户端，独立前缀，内置 Rust tar/zstd 离线解包 |
| `doubao-web` | 豆包网页版 3.0.0 | Rust（纯启动器） | 独立网页入口：系统默认浏览器打开官网，不内嵌网页，与电脑版/Wine 版分开 |
| `macang-native`（`main` 根目录） | 码仓 Macang 5.28.0 | Rust + egui（桌面）/ Kotlin Framework（Android） | 全中文 GitHub 原生客户端：仓库/云端/热门/我的、Issues/PR/Release/Actions/搜索/通知/Gist；澎湃 4 骨架 + Material You 3 / M3 Expressive（大圆角、M3 色调、药丸导航）、随包思源黑体、Android 12+ 动态取色、Ubuntu deb + AppImage、Windows zip、Android APK（targetSdk 36）；仅「退出软件」，无任何系统电源动作；无 WebView/Electron/AndroidX/Compose |
| `deepseek-harness-native` | DeepSeek Harness 原生版 6.1.0（并入 Fusion） | Rust + GTK3 | 官方浅色桌面界面 + DeepSeek API/官方 dsh headless、插件市场（cordis.run/侧载/诊断/预设）、自动化任务、上下文洞察、技能、记忆；并入 AustinPerfect/Fusion（Mars 0.8.3）多模型协作：Codex 主控/执行节点、Antigravity(agy)、豆包 DeepSeek CLI 节点检测、共享上下文、并行派发、任务计划、活动日志、智能调度、结果回写当前对话与 Fusion CLI；v6.1.0 补齐真实额度查询/额度路由（Codex app-server account/rateLimits/read、agy usage --json；`--fusion-quota`）与按需内置浏览器（纯 Rust 原生轻量文字视图，`--browser` / 更多→内置浏览器，默认不启用，无 WebView/WebKit） |
| `traffic-monitor-native` | 流量监控原生版 1.0.0 | Rust + GTK3 | TrafficMonitor 重写：置顶网速悬浮窗 + 网卡/CPU/内存/磁盘/GPU/温度详情，数据来自 /proc 与 /sys |
| `odin-assistant` | 搞机助手 1.0.0 | Rust + GTK3 | Odin4 线刷界面（BL/AP/CP/CSC、--check-only、确认后刷入）+ ADB 快捷工具 |
| `doubao-ime` | 豆包输入法 1.0.0 | Rust + GTK3 + Fcitx5 | 豆包蓝白圆角候选窗、150 万词库、全拼/7 套双拼、云拼音；纯 Rust 设置面板 |
| `sevenzip-native` | 7-Zip 文件管理器 1.0.0 | Rust + GTK3 + 官方 7zz 26.02 | 纯 Rust 原生文件管理器，压缩/解压由随包官方 7zz 引擎完成，无 Electron |
| `monkey-audio-native` | Monkey's Audio 无损音频 1.0.0 | Rust + GTK3 + 官方 MAC 13.72 | 原生 APE 无损压缩/解压/校验，内置 mac + libMAC.so.17 |
| `image-viewer-native` | 看图王 1.0.0 | Rust + GTK3 + GDK-Pixbuf | 原生看图：缩放、旋转、翻转、幻灯片、文件夹列表 |
| `toolbox-native` | 图吧工具箱 1.0.0 | Rust + GTK3 | 硬件概览、存储分区、温度传感器、内存/磁盘写入测速、系统诊断 |
| `foobar2000-plus-native` | foobar2000 Plus 1.0.0 | Rust + GTK3 + ffmpeg/ffplay | 深色现代界面：播放列表、标签编辑、FLAC/MP3/WAV/OGG/Opus/AAC 转换、EBU R128 响度分析 |
| `thinkpad-native` | ThinkPad 电脑管家 2.0.1 | Rust + GTK3 | 电池养护、散热与性能、硬件信息、启动项、设置；常驻约 15–17 MB |
| `sogou-ime` | 搜狗风格输入法 1.2.0 | Fcitx5 + GTK3 | 150 万词大词库（22.04 兼容 v1 格式）、全拼/7 套双拼、云拼音/预测/模糊音、深浅圆角皮肤、新版设置面板 |
| `huorong-native` | 火绒安全软件 2.0.0 | Rust + GTK3 | 在 1.0 病毒查杀/隔离/粉碎/启动项基础上并入 QWGuard 功能语义：硬件检测（CPU/内存/磁盘/温度/GPU）、系统清理（勾选/预演/二次确认/系统目录护栏）、启动项与持久化只读查杀（autostart/systemd/cron/Shell）、内置特征+PE/脚本启发式、可选 VirusTotal 云查（仅 SHA-256）、信任区/隔离区、防御体检（ASLR/防火墙/kptr_restrict/dmesg_restrict/perf_event_paranoid/AppArmor/Secure Boot）、严格模式密码逐项验密、deb + AppImage；无任何关机/重启/睡眠/锁屏动作 |
| `daily-checkin-native` | 每日签到 Linux 原生版 1.0.0 | Rust + GTK3 | 按 kgwl886/daily-checkin 源码语义重做：多站点自动签到、自定义规则编辑、运行日志与定时执行 |
| `jvideo-native` | Jvideo 影音中心 0.13.0 | Rust + GTK3 + Cairo | 以 deepfry666/jvideo 六模式为底座，合并 margbug01/MyDouyin 与 yuchen0x1/HongGuo-PC：B站/网易云/番茄/微信读书 + 抖音匿名推荐流(a_bogus+SM3)与原生播放 + 红果六标签真实目录/双源搜索/详情选集/分集解析播放与后台下载管理；原 `mydouyin-native`、`hongguo-native` 已合并并删除 |
| `openhands-native` | OpenHands Agent Canvas 原生版 1.0.0 | Rust + GTK3 | 按 OpenHands Agent Canvas 重做的开发控制中心：仓库/会话/自动化任务管理，无 WebView |
| `workbox-linux` | WorkBox for Linux 1.1.0 | Python + tkinter | 早期 Linux 原生工具集：流量监控、看图、下载、搞机助手、Odin 刷机、图吧工具箱、网盘与输入法设置 |
| `aivideo-forge-native` | AIVideoForge 原生版 1.3.1 | Rust + GTK3 + Cairo | 按 LuluDeer/AIVideoForge 重做的多平台 AI 视频生成工作台：Seedance/火山方舟、极客智坊、APIZZZ、可灵、自定义平台，视频生成/任务管理/配置与模型三页 |
| `minihips-native` | MiniHIPS 原生版 1.0.0 | Rust + GTK3 | 按 lyc8503/MiniHIPS 的进程级文件权限语义重做的 Linux 原生 HIPS：进程/路径通配规则（拒绝/审计）、ptrace 追踪 fork/clone/exec 并拦截 open/openat/openat2、命中拒绝返回 EACCES、实时事件流与 events.jsonl、规则持久化与 CLI 受控执行，纯 Rust 原生无 WebView |
| `ssz-native` | SSZ 原生版 1.0.0 | Rust + GTK3 | 按 junyaoWu133/ssz 源码语义重做的 Linux 原生 EDR 控制台：37 条 JSON 规则 + 4 条 Sigma + IOC 情报、/proc 与目录快照采集、攻击链与 beacon 关联、Unix Socket 引擎 IPC、告警终止进程树、历史/清空、自身完整性监控与开机自启，纯 Rust 原生无 WebView |
| `hrsword-native` | HRSword 火绒安全分析工具原生版 1.0.0 | Rust + GTK3 | 上游为闭源 Windows 二进制与 secanalysisui 界面资源，按其 7 大模块布局/文案/黑白双皮肤与功能语义在 Linux 重做：系统实时监控、进程树与详情/结束进程、启动项、systemd 服务、内核模块与存储挂载、TCP/UDP 连接与进程归属、一键诊断 11 项、系统摘要/硬件/网络配置/环境变量/已安装应用/Hosts，纯 Rust 原生无 WebView |
| `bangumitoday-native` | BangumiToday 追番中心 2.0.0 | Rust + GTK3 | 以 BTMuli/BangumiToday 为底座的追番客户端，合并 aniplay-native 与 hoshiminest-native：放送日历/排行榜（P1 404 自动回退 v0）/多条件搜索/详情与收藏进度/Token 同步/BMF 与 AniBT·Mikan·Comicat·Anime Garden 资源聚合/HTTP 下载管理/播放记录；新增追番订阅（Mikan 关键词+字幕组/分辨率过滤、去重、30 分钟轮询、subs.json）、Nyaa 资源搜索（1_2 分类 HTML 解析、磁力/aria2c/BT 种子）、MKV 轨道工坊（ffprobe 识别 + ffmpeg -c copy 无损合并、B 版字幕设默认、纯字幕自动转 ASS）；原 `aniplay-native`、`hoshiminest-native` 已合并并删除 |
| `youjmusic-native` | 柚见音乐原生版 0.2.0 | Rust + GTK3 | 以 happy1256/youjmusic 为底座的音乐中心，合并 lx-music-native（酷我音源）与 ttplayer-native（10 段均衡器）：QQ 音乐 / 网易云音乐 / 酷我音乐三源搜索分页与历史、三源下载（QQ FLAC/HQ/标准与网易云 5 档自动降级 + 酷我 MP3）、QMC2 解密、封面与 LRC 落盘、并发下载队列、本地音乐库与歌单管理、rodio 纯 Rust 播放器与全屏歌词、10 段图形均衡器（7 预设/±12dB/播放中实时生效/eq.json 持久化）、6 套主题；原 `lx-music-native`、`ttplayer-native` 已合并并删除；`foobar2000-plus-native`（USB 音频接入）与 `monkey-audio-native`（APE 工具）保持独立 |
| `ptmate-native` | PT Mate（PT伴侣）Linux 原生版 3.0.0 | Rust + GTK3 | 按 JustLookAtNow/pt_mate 3.0.0+199 Flutter 源码语义重做的私有 PT 站点客户端：内置 41 个站点预设与 M-Team/NexusPHP/NexusPHPWeb(infoFinder)/RousiPro/Unit3D/Gazelle/PigGo 适配、首页搜索/分类/标签筛选/排序分页与资料卡、多线程聚合搜索、种子详情/收藏/下载、qBittorrent v2 / Transmission RPC / ruTorrent httprpc 任务管理与 .torrent/magnet 提交、Cookie Cloud 本地 AES 解密与站点匹配同步、WebDAV 备份恢复（兼容上游 1.4.0 格式）、晴空/蓝天/月夜三主题，纯 Rust 原生无 WebView |
| `fluxdown-native` | FluxDown 下载中心原生版 2.0.0（下载器合并版） | Rust + GTK3 | 以 zerx-lab/FluxDown 为底座，合并 download-manager-native、qwdownload-native、sluice-native、lensing-native、htdlp-native 为一个软件/一个分支：原生 HTTP/HTTPS 动态分段与慢段接管、断点续传、FTP(PASV+REST)、HLS/m3u8(AES-128+fMP4)、原生 DASH/MPD(SegmentTemplate/Timeline/List/Base、多轨并行、ffmpeg 无损合流)、yt-dlp 视频引擎与 m3u8dl:// 协议解析、站点抓取/通配批量下载、A–M 共 14 个兼容引擎入口（Ghost/XDM 走 yt-dlp，其余统一原生内核）、剪贴板链接监听、HTTP/SOCKS5/系统环境变量代理、MCP stdio 工具服务(list/get/add/pause/resume/remove)、队列并发/三级限速/跨夜定时、校验值、RSS/Atom、Webhook+HMAC、剧集分组/TSV/TXT、7 套主题、CLI（--add/--grab/--mcp/--ytdlp-check）；纯 Rust GTK3 原生无 WebView（未内置 BT/eD2K P2P；原五个下载器分支已合并并删除） |
| `bilisync-native` | Bili Sync 原生版 1.0.0 | Rust + GTK3 | 按 icezxf/bili-sync-cf 源码语义重做的 B 站视频同步到移动云盘 139 桌面客户端：UP 主投稿/收藏夹/稍后再看/合集/番剧五类源、关键词/时长/日期过滤与命名模板、B站渐进 MP4 与 DASH 音频下载、NFO/封面/弹幕 ASS、139 分片上传与删除、B站与139扫码登录、Webhook/企业微信通知、19 组 185 项设置动态表单、仪表盘/视频管理/视频详情/视频源/任务队列/日志/设置页面、深浅主题与 CLI；纯 Rust GTK3 原生无 WebView |
| `rmmz-gpt-movement-native` | RMMZ NPC AI Movement 原生版 1.0.0 | Rust + GTK3 | 按 lemonhall/RMMZ_GPT_movement 源码语义重做的纯 Rust + GTK3 + Cairo 原生工作台：本地 HTTP 兼容服务 POST /v1/completions（与上游 server/main.py 同语义，返回 JSON 字符串字面量、system_prompt 仅注入一次）、豆包/火山方舟 Ark、Ollama、OpenAI 兼容与离线 Mock 提供方、原生 Cairo 场景预览、500ms×25 拍 NPC 朝事件 7 移动、jump、requestBalloon(1–10)、3 项 choices 与「没事了」结束回调、next_action 动作表现、设置对话框、导出上游 test.js 插件，含 CLI，沿用上游 MITNC-1.0 许可 |



## 合并记录

- 影音/短剧：`mydouyin-native`、`hongguo-native` → `jvideo-native`（已合并并删除冗余分支）
- 音频：`lx-music-native`、`ttplayer-native` → `youjmusic-native`；`foobar2000-plus-native`（支持 USB 音频接入）与 `monkey-audio-native`（APE 工具）按要求保持独立
- 追番：`aniplay-native`、`hoshiminest-native` → `bangumitoday-native`（已合并并删除冗余分支）
- 下载器：`download-manager-native`、`qwdownload-native`、`sluice-native`、`lensing-native`、`htdlp-native` → `fluxdown-native` 2.0.0（已合并并删除冗余分支）
- 暂不与其他软件合并：`deepseek-harness-native`（已并入 AustinPerfect/Fusion Mars 0.8.3，v6.1.0 含真实额度与按需内置浏览器）、`doubao-native`（已并入 368175704-blip/doubao-release 豆包画布助手 v3.3.0、Jensen0925/dsh-doubao-dock 豆包驿站 v3.4.0、owdnys/dsh-doubao-connect 豆包连接 v3.5.0、AIcivilization/dsh-checkin-all 签到中心 + 小豆邀请码聚合 v3.6.0）、`doubao-web`、`doubao-official-wine` 后续逐个用新 GitHub 链接补充功能；安全类、输入法类、工具类及其他独立项目保持独立

发行包与中文使用说明同步存放在本地 `D:\Linux系统软件\`。
