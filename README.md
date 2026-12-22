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
| `daily-checkin-native` | 每日签到 Linux 原生版 1.0.0 | Rust + GTK3 | 按 kgwl886/daily-checkin 源码语义重做：多站点自动签到、自定义规则编辑、运行日志与定时执行 |
| `jvideo-native` | Jvideo 原生版 0.12.0 | Rust + GTK3 + Cairo | 按 deepfry666/jvideo 源码重做：B站/抖音/网易云/番茄书城/红果短剧六模式，原生播放与双页阅读器 |
| `lx-music-native` | 洛雪音乐原生版 1.0.0 | Rust + GTK3 | 移植 lx-music-desktop 酷我音源协议：搜索、试听、下载与进度控制，纯 Rust 原生界面 |
| `mydouyin-native` | MyDouyin 原生版 0.3.28 | Rust + GTK3 + Cairo | 按 margbug01/MyDouyin 十模式影音客户端重做：抖音/红果/哔哩哔哩/番茄书城与原生播放器 |
| `openhands-native` | OpenHands Agent Canvas 原生版 1.0.0 | Rust + GTK3 | 按 OpenHands Agent Canvas 重做的开发控制中心：仓库/会话/自动化任务管理，无 WebView |
| `workbox-linux` | WorkBox for Linux 1.1.0 | Python + tkinter | 早期 Linux 原生工具集：流量监控、看图、下载、搞机助手、Odin 刷机、图吧工具箱、网盘与输入法设置 |
| `aivideo-forge-native` | AIVideoForge 原生版 1.3.1 | Rust + GTK3 + Cairo | 按 LuluDeer/AIVideoForge 重做的多平台 AI 视频生成工作台：Seedance/火山方舟、极客智坊、APIZZZ、可灵、自定义平台，视频生成/任务管理/配置与模型三页 |
| `htdlp-native` | HT-DLP UI 原生版 0.1.0 | Rust + GTK3 + Cairo | 按 hbrens/m3u8-downloader 源码重做的 yt-dlp 下载管理器：任务队列/进度与分片解析、并发/筛选、m3u8dl:// 协议注册与单实例转发、托盘与三区块设置页，无 Electron/WebView |
| `aniplay-native` | AniPlay 原生版 0.1.0 | Rust + GTK3 | 按 Willleen/AniPlay 源码语义重做的追番与下载管理：Bangumi 新番日历/搜索/详情、Mikan 资源解析、选集偏好推荐与补齐、追番规则与后台自动轮询、qBittorrent 下载管理、自动整理进 Jellyfin 媒体库、活动记录与深浅主题，纯 Rust 原生无 WebView |
| `hongguo-native` | 红果短剧原生版 1.0.0 | Rust + GTK3 | 按 yuchen0x1/HongGuo-PC 源码语义重做的红果短剧客户端：官网四类目录/热播榜/分页/题材筛选、详情与公开播放页、西饭官方 App 全分集接口、双来源搜索合并、剧库/观看记录/收藏、下载队列与外部播放器、命令面板与深浅主题，纯 Rust 原生无 WebView |
| `minihips-native` | MiniHIPS 原生版 1.0.0 | Rust + GTK3 | 按 lyc8503/MiniHIPS 的进程级文件权限语义重做的 Linux 原生 HIPS：进程/路径通配规则（拒绝/审计）、ptrace 追踪 fork/clone/exec 并拦截 open/openat/openat2、命中拒绝返回 EACCES、实时事件流与 events.jsonl、规则持久化与 CLI 受控执行，纯 Rust 原生无 WebView |
| `ssz-native` | SSZ 原生版 1.0.0 | Rust + GTK3 | 按 junyaoWu133/ssz 源码语义重做的 Linux 原生 EDR 控制台：37 条 JSON 规则 + 4 条 Sigma + IOC 情报、/proc 与目录快照采集、攻击链与 beacon 关联、Unix Socket 引擎 IPC、告警终止进程树、历史/清空、自身完整性监控与开机自启，纯 Rust 原生无 WebView |
| `hrsword-native` | HRSword 火绒安全分析工具原生版 1.0.0 | Rust + GTK3 | 上游为闭源 Windows 二进制与 secanalysisui 界面资源，按其 7 大模块布局/文案/黑白双皮肤与功能语义在 Linux 重做：系统实时监控、进程树与详情/结束进程、启动项、systemd 服务、内核模块与存储挂载、TCP/UDP 连接与进程归属、一键诊断 11 项、系统摘要/硬件/网络配置/环境变量/已安装应用/Hosts，纯 Rust 原生无 WebView |
| `bangumitoday-native` | BangumiToday 原生版 1.0.0 | Rust + GTK3 | 按 BTMuli/BangumiToday 源码语义重做的番组追番客户端：放送日历（周一至周日/修仙模式/只看收藏与订阅）、排行榜（趋势/评分，P1 404 自动回退 v0 搜索）、多条件搜索、条目详情（评分分布/标签/简介/infobox/剧集看过/关联条目/角色声优）、本地收藏进度与 Token 登录同步、BMF 工作台与 AniBT/Mikan/Comicat/Anime Garden 资源聚合、HTTP 种子下载队列与外部播放器播放记录、深浅主题与镜像设置，纯 Rust 原生无 WebView |
| `sluice-native` | Sluice 下载管理器原生版 0.2.0 | Rust + GTK3 | 按 WaziXuan/sluice 源码语义重做的 Linux 原生下载器：HTTP/HTTPS/FTP 多连接分片与断点续传、ETag/大小变化校验与自动重试、HLS/m3u8 解析与 AES-128 解密合并及 ffmpeg 转封装、代理与加密凭据、Gopeed 格式 JS 插件独立子进程与站点授权、链接前缀规则、任务队列/限速/详情面板、设置 8 分区、深浅主题、sluicectl 命令行与 MCP stdio 工具服务，纯 Rust 原生无 WebView |

| `qwdownload-native` | QW 多线程下载管理器原生版 1.1.0 | Rust + GTK3 + Cairo | 按 QW351784/QWDownloadManager 源码语义重做：直接复用上游 Rust 核心 qwget_core 1.1.0（SQLite 任务库、1–1024 线程动态分段与工作窃取、断点续传、全局限速、13 引擎入口 A–M、队列与定时调度、SHA/MD5 校验值、本地 REST 18765、MCP stdio），GTK3 原生绘制蓝紫渐变/液态玻璃卡片/悬浮 Dock/分段进度带/速度波形，下载/已完成/设置/关于四页、新建任务与更换链接对话框、剪贴板监听、开机自启与深浅主题，附 qwctl 命令行与 qwget_mcp，纯 Rust 原生无 WebView |
| `hoshiminest-native` | HoshimiNest 番剧管理原生版 1.1.1 | Rust + GTK3 | 按 VaillerTeeter/HoshimiNest 源码语义重做的 Bangumi 番剧管理与下载工具：季度番剧查询（整季按月并行拉取）、多维筛选与关键词模糊搜索、番剧详情（剧集/角色/演职人员/简介）、追番三状态周历与网格视图、Nyaa 字幕组搜索（AND/OR/NOT 与快捷词）、内置纯 Rust HTTP 断点续传与 aria2c 磁力下载任务管理、MKV 轨道工坊（A 版视频音频 + 多份 B 版字幕，mkvmerge 优先 / ffmpeg 回退，清空轨道名/剔除章节/默认轨）、Bangumi Access Token 登录与头像资料、暖色羊皮纸主题与 ZCOOL KuaiLe 字体，纯 Rust 原生无 WebView |
| `youjmusic-native` | 柚见音乐原生版 0.1.2 | Rust + GTK3 | 按 happy1256/youjmusic 源码语义重做的 QQ 音乐 / 网易云音乐双源桌面音乐工具：双音源搜索分页与搜索历史、QQ 无损 FLAC/HQ 320k/标准与网易云 5 档音质自动降级下载、纯 Rust QMC2 解密（.mflac/.mgg）、封面与 LRC 歌词落盘、并发下载队列、本地音乐库（添加时间倒序/手动排序/歌手分组/重复检测与一键清理）、歌单新建/导入 QQ 与网易云歌单/批量下载/未下载占位回填、rodio 纯 Rust 播放器（FLAC/OGG/MP3/WAV、全屏歌词高亮点击跳转、进度记忆与最近播放）、6 套主题与背景图/遮罩/压暗/文字明暗自定义，纯 Rust 原生无 WebView |

| `ptmate-native` | PT Mate（PT伴侣）Linux 原生版 3.0.0 | Rust + GTK3 | 按 JustLookAtNow/pt_mate 3.0.0+199 Flutter 源码语义重做的私有 PT 站点客户端：内置 41 个站点预设与 M-Team/NexusPHP/NexusPHPWeb(infoFinder)/RousiPro/Unit3D/Gazelle/PigGo 适配、首页搜索/分类/标签筛选/排序分页与资料卡、多线程聚合搜索、种子详情/收藏/下载、qBittorrent v2 / Transmission RPC / ruTorrent httprpc 任务管理与 .torrent/magnet 提交、Cookie Cloud 本地 AES 解密与站点匹配同步、WebDAV 备份恢复（兼容上游 1.4.0 格式）、晴空/蓝天/月夜三主题，纯 Rust 原生无 WebView |
| `fluxdown-native` | FluxDown 下载管理器原生版 1.0.0 | Rust + GTK3 | 按 zerx-lab/FluxDown 源码语义重做的多协议桌面下载管理器：HTTP/HTTPS 多连接动态分段与慢段接管、断点续传与暂停恢复、FTP（PASV+REST）、HLS/m3u8（master 选流 + AES-128 解密 + fMP4）、队列并发/限速/跨夜定时窗口、三级 token bucket 限速、校验值、RSS/Atom 订阅首抓仅收录历史与新条目自动入队、Webhook JSON 事件与 HMAC-SHA256 签名、任务搜索排序筛选/按剧集分组/TSV 复制/TXT 导出/重命名/删除确认、7 套主题+4 强调色与明暗切换、CLI；纯 Rust GTK3 原生无 WebView（本版未内置 BT/eD2K P2P 引擎） |
| `bilisync-native` | Bili Sync 原生版 1.0.0 | Rust + GTK3 | 按 icezxf/bili-sync-cf 源码语义重做的 B 站视频同步到移动云盘 139 桌面客户端：UP 主投稿/收藏夹/稍后再看/合集/番剧五类源、关键词/时长/日期过滤与命名模板、B站渐进 MP4 与 DASH 音频下载、NFO/封面/弹幕 ASS、139 分片上传与删除、B站与139扫码登录、Webhook/企业微信通知、19 组 185 项设置动态表单、仪表盘/视频管理/视频详情/视频源/任务队列/日志/设置页面、深浅主题与 CLI；纯 Rust GTK3 原生无 WebView |

| `lensing-native` | Lensing 下载管理器原生版 1.8.4 | Rust + GTK3 | 按 Northern001/Lensing 1.8.4 源码语义重做的 Linux 原生下载管理器：HTTP/HTTPS 多连接动态分段与断点续传、镜像轮转与 503 自动降连接、限速、HLS/DASH 与 ffmpeg 无损转 MP4、音视频配对、FTP/FTPS、网盘解析器与 Cookie 网盘文件窗、yt-dlp 外部提取器、站点抓取/通配批量/HuggingFace+ModelScope 仓库与 SHA-256、SQLite 任务持久化与计划/重复调度、自动分类/后处理/on-complete、本地 HTTP API 与浏览器扩展、HTTP/SOCKS5 代理、19 种语言、诊断包与系统通知，纯 Rust GTK3 原生无 WebView |
| `rmmz-gpt-movement-native` | RMMZ NPC AI Movement 原生版 1.0.0 | Rust + GTK3 | 按 lemonhall/RMMZ_GPT_movement 源码语义重做的纯 Rust + GTK3 + Cairo 原生工作台：本地 HTTP 兼容服务 POST /v1/completions（与上游 server/main.py 同语义，返回 JSON 字符串字面量、system_prompt 仅注入一次）、豆包/火山方舟 Ark、Ollama、OpenAI 兼容与离线 Mock 提供方、原生 Cairo 场景预览、500ms×25 拍 NPC 朝事件 7 移动、jump、requestBalloon(1–10)、3 项 choices 与「没事了」结束回调、next_action 动作表现、设置对话框、导出上游 test.js 插件，含 CLI，沿用上游 MITNC-1.0 许可 |

发行包与中文使用说明同步存放在本地 `D:\Linux系统软件\`。
