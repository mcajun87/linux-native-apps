# fluxdown-native · FluxDown 下载中心 Linux 原生版 3.0.0

> 按上游 [zerx-lab/FluxDown](https://github.com/zerx-lab/FluxDown)（commit `756df3a`，AGPL-3.0）源码语义，使用 **纯 Rust + GTK3** 重做的 Linux 桌面下载中心；**3.0.0 三合一合并版**并入 `ptmate-native`、`lensing-native`（以及此前已合并的 download-manager / qwdownload / sluice / htdlp），把 FluxDown 下载引擎、PT 站点/种子/做种管理与 Lensing 协议能力统一为一个软件、一个分支 `fluxdown-native`。  
> 无 Electron、无 WebView / WebKit、无 Python、无网页壳；全部界面由 GTK3 原生控件绘制，下载引擎、队列、RSS、Webhook、DASH、站点抓取、MCP 均为 Rust 实现。

| 项目 | 说明 |
| --- | --- |
| 版本 | 3.0.0（三合一合并版：FluxDown 下载引擎 + PT Mate + Lensing，并保留此前下载器合并能力） |
| 技术栈 | Rust 2021 + GTK3（gtk-rs 0.18）/ reqwest 0.12(rustls) / tokio 风格的线程分段引擎 / serde / aes-cbc / hmac-sha256 / sha2 / sha1 / md-5 / chrono / regex |
| 平台 | Linux x86_64（deb / 便携包 / 源码包） |
| 许可 | AGPL-3.0-only（随上游） |
| 上游源码 | https://github.com/zerx-lab/FluxDown |
| 本仓库分支 | `fluxdown-native`（属于 `mcajun87/linux-native-apps`） |

## 功能一览

- **PT 伴侣（并入自 ptmate-native，3.0.0）**：左侧导航「PT 伴侣」进入并打开原生面板；内置 41 个 PT 站点预设与 M-Team/NexusPHP/Unit3D/Gazelle 等适配器，支持首页/多站点聚合搜索、分类标签筛选、种子详情/收藏/下载、qBittorrent v2 / Transmission RPC / ruTorrent 任务管理、Cookie Cloud 本地 AES 解密同步、WebDAV 备份恢复。

- **HTTP / HTTPS 多连接下载**：HEAD/Range 探测大小与 `Accept-Ranges`；预分配文件后按连接数分段并行下载；空闲连接（worker）在任务进行中自动参加最慢分段的「后半段」实现**运行期动态拆分 / 慢段接管**；连接中断自动重试、不可续传时明确标记失败；支持自定义 `User-Agent`、保存目录与文件名。
- **单流降级**：服务器不支持 Range 或大小未知时自动回退单流下载；进度、速度实时刷新。
- **断点续传与暂停**：分段偏移 `pos` 随任务持久化到 `state.json`；暂停后可从各分段断点继续，已下载部分的 SHA-256 与源文件一致（实机验证）。下载过程中每约 1.5 秒落盘，异常退出后可恢复。
- **FTP**：被动模式 PASV，`USER/PASS`（230 免密/匿名）、`TYPE I`、`SIZE`、`REST` 续传、`RETR` 流式落盘；支持 `ftp://user:pass@host:port/path`。
- **HLS / m3u8**：解析 master 播放列表按 `BANDWIDTH` 选最高码率变体，支持媒体播放列表、`#EXT-X-KEY` `AES-128`（显式/序号 IV）解密、`#EXT-X-MAP` fMP4 初始化段，输出可播放的 MP4；302 重定向自动跟随；支持暂停/续传。
- **队列与调度**：主队列（始终运行）+ 自定义队列；最大并发、队列限速、每日定时窗口 `HH:MM–HH:MM`（支持跨夜），到点自动开始/停止；「稍后下载（默认停止）」控制任务是否自动启动。
- **三级限速**：单任务、队列、全局 token bucket 同时生效，取最严格者；0 表示不限制；设置与新建任务对话框均可配置。
- **校验值**：支持 `sha256:` / `sha1:` / `md5:` 或 64 位十六进制值；下载完成后自动校验，不匹配置为失败并显示原因。
- **RSS 订阅**：支持 RSS 2.0 与 Atom；首次抓取只收录历史（不自动下载），后续新条目按关键词包含/排除过滤后自动入队并分类为 RSS，立即抓取与定时刷新均可。
- **Webhook 通知**：任务事件 `task.started` / `task.completed` / `task.failed` 以 JSON `POST` 推送，可选 HMAC-SHA256 签名（`X-FluxDown-Signature`，十六进制，对原始请求体字节计算），`X-FluxDown-Event` 标明事件；卡片支持编辑、删除、启停与「发送测试」（`ping` 事件）；实机验证了签名与事件触发。
- **任务管理界面**：搜索、排序（最近添加/名称/大小/进度）、状态筛选、分类筛选、按剧集分组（移植上游 `series_title` 剧名解析规则，45 条夹具全量通过）、批量选择、复制任务列表 TSV、导出 TXT（中文表头，TSV 转义含 `\t`/`\r`/`\n`，对 `= + - @` 开头单元格加单引号前缀，对齐上游 selection_bar / export 规则）、重命名、删除确认（可选同时删除文件）、打开目录。
- **任务详情**：分段可视化条、状态、大小、已完成字节、保存路径、URL、分类、队列、校验值、错误信息、时间戳等。
- **主题与外观**：对齐上游 `crates/theme` 调色板的 7 套主题（深色：默认深色 / 午夜蓝 / Nord 北欧 / 石墨控制台；浅色：默认浅色 / 暖阳浅色 / 石墨·纸面）+ 四强调色（蓝 / 绿 / 紫 / 玫瑰红）；明暗模式支持跟随系统 / 浅色 / 深色；文件类型图标使用上游 `assets/icon-packs/thunder`，Logo 使用上游 `assets/logo/fluxdown_logo.png`。
- **CLI**：`--add <URL>`（可带 `--dir/--name/--queue/--category/--connections/--limit-kib/--checksum/--paused/--engine <id>`）、`--grab <URL>`、`--mcp`、`--ytdlp-check`、`--list [--json]`、`--export-txt <文件>`、`--dump-css`、`--version/--help`，与桌面界面共用同一 `state.json`。
- **DASH / MPD 原生引擎（并入自 lensing-native）**：解析 MPD `SegmentTemplate`（duration / SegmentTimeline）、`SegmentList`、`SegmentBase`、多级 `BaseURL`；自动选择最高带宽视频轨与音频轨并行下载分片，写入 `<输出>.dashparts` 支持断点续传；双轨用 `ffmpeg -c copy` 无损合并为 MP4（无 ffmpeg 时回退分别保存视频与音频）。
- **yt-dlp 视频引擎 + m3u8dl:// 协议（并入自 htdlp-native，兼容 QW Ghost/XDM 入口）**：在新建下载对话框「下载引擎」选择 `yt-dlp 视频`（或 `--engine ytdlp`），解析 yt-dlp `%`/大小/速度进度，支持暂停/取消（终止子进程后自动续传）、MP4 合并与校验值；`m3u8dl://` 协议链接（含 `--save-name`、`--save-dir`、`--headers`）可被解析并加入队列，直接传单个协议链接启动应用即可转发下载。
- **站点抓取 / 通配符批量下载（并入自 lensing-native）**：左侧「站点抓取」页或 `--grab` CLI，同站 BFS 抓取 HTML `href/src` 链接，按扩展名过滤资源并镜像保存；页面上限 60、文件上限 200，实时日志与汇总。
- **A–M 兼容引擎入口与剪贴板监听（并入自 qwdownload-native）**：新建下载可选 14 个引擎入口（FluxDown 原生 + QW A–M），任务行显示引擎徽标，设置→下载可配置默认引擎；`Ghost` / `XDM` 入口走 yt-dlp 执行层，其余入口统一走 FluxDown 原生内核（与 QW 上游同类近似核心语义一致）。通用设置可开启「剪贴板链接监听」，复制 http(s)/ftp/m3u8dl 链接自动加入主队列（新建对话框也会预填剪贴板中的链接）。
- **SOCKS5 / 系统代理（并入自 sluice/lensing）**：连接与代理设置支持 HTTP、SOCKS5（`socks5h`）与跟随系统环境变量（`HTTP_PROXY` / `ALL_PROXY` / `NO_PROXY`）；RSS、Webhook 与 yt-dlp 均复用同一代理配置。
- **MCP stdio 工具服务（并入自 sluice/qwdownload）**：`fluxdown-native --mcp` 提供 JSON-RPC 工具 `list_downloads` / `get_download` / `add_download` / `pause_download` / `resume_download` / `remove_download`，与桌面界面、CLI 共用 `state.json`。
- **download-manager-native 覆盖**：多线程分段 HTTP、断点续传、任务队列已由原生引擎完整覆盖，其 IDM 风格入口同时并入 QW 兼容引擎 `M·IDM`。
- **隐私**：无遥测、无账号、无云端、无 CDN 众包测速、无任何向 fluxdown.com 或第三方上报下载信息的行为；代理仅使用用户自行配置的 HTTP/SOCKS5/系统代理。

## 截图

2.0.0 正式交付包内 `截图/` 目录提供：下载中心总览（HTTP/DASH/yt-dlp/QW 引擎任务）、新建下载与 yt-dlp 引擎选择、站点抓取日志、yt-dlp 界面实测完成、设置-网络代理（HTTP/SOCKS5/系统）、设置-下载与 yt-dlp 探测。

## 构建

环境：Rust 1.75+、GTK3 开发库（`libgtk-3-dev`）、`dpkg-deb`。

```bash
cargo build --release --offline
./build_deb.sh          # 生成 dist/fluxdown-native_2.0.0_amd64.deb 与便携/源码 tar.gz
cargo test --offline    # 9 项单元测试
```

离线依赖：`gtk 0.18`、`glib 0.18`、`gdk 0.18`、`gdk-pixbuf 0.18`、`reqwest 0.12(blocking,json,rustls-tls)`、`serde/serde_json`、`base64 0.22`、`aes 0.8`、`cbc 0.1`、`md-5 0.10`、`hmac 0.12`、`sha2 0.10`、`sha1 0.10`、`chrono 0.4`、`regex 1`、`percent-encoding 2`、`rand 0.8`。

## 安装与运行

```bash
sudo apt install ./fluxdown-native_2.0.0_amd64.deb
fluxdown-native
```

便携包解压后执行 `./run.sh`。配置文件默认位于 `~/.config/fluxdown-native/state.json`（权限 600），可用环境变量 `FLUXDOWN_CONFIG_DIR` 覆盖；资源目录可用 `FLUXDOWN_ASSETS` 覆盖（默认查找 exe 同级 `assets`、`/usr/share/fluxdown-native/assets` 等）。

调试参数：`--version`、`--help`、`--list [--json]`、`--add`、`--grab`、`--mcp`、`--ytdlp-check`、`--export-txt`、`--dump-css`。

## 与上游 FluxDown 的差异（如实说明）

上游是包含 Tokio 下载内核、GPUI 桌面、React Web、移动端、浏览器扩展、CLI/API/MCP 的大型 workspace。本 Linux 原生版用 GTK3 + 纯 Rust 重做了其中**核心可用子集**：

- **仍未移植**：BitTorrent（librqbit：DHT / UPnP / 做种 / WebSeed / PT 防护）与 eD2K P2P 引擎、LL-HLS、JS 插件运行时（sluice）、FluxCloud 账号 / 设备协同 / 局域网配对、REST/OpenAPI HTTP 服务、aria2 JSON-RPC 兼容层、浏览器扩展 Native Messaging、系统托盘 / 多窗口 / 拖拽分组、SQLite（改为单文件 `state.json`）、PAC 脚本与多网卡分流。
- **已补上的原差异项**：DASH/MPD 原生引擎、站点抓取、外部 yt-dlp 视频引擎与 m3u8dl:// 协议、SOCKS5 代理、MCP stdio 服务、A–M 兼容引擎入口、剪贴板链接监听、HTTP 代理之外的系统代理。
- **合并取舍（如实说明）**：lensing-native 的网盘解析器插件（夸克/UC/123 等需站点私有算法）、模型仓库下载（HuggingFace/ModelScope）与内置 REST 服务未并入；sluice-native 的 JS 插件市场未并入；qwdownload-native 的 A–M 引擎中除 Ghost/XDM 走 yt-dlp 外，其余入口统一调度 FluxDown 原生内核（兼容标签与默认引擎可配置）；htdlp-native 的浏览器 Native Messaging 注册未并入，但 m3u8dl:// 协议解析与命令行转发已可用。
- **协议范围**：HTTP/HTTPS 覆盖多分段、动态拆段、慢段接管、断点续传、重定向、Content-Disposition 命名；HLS 覆盖 master 选流、AES-128 与 fMP4，不含 LL-HLS 与直播流；FTP 覆盖 PASV 下载与 REST 续传，不含 FTPS/SFTP；DASH 覆盖 VOD MPD 的分段模板/列表/单文件与 ffmpeg 合流。
- **任务列表**：上游 Web/桌面部分高级列与交互（如列表虚拟滚动细节、多选拖拽、缩略图预览）简化；详情面板采用行内紧凑布局以适配 GTK3 窗口。
- **RSS**：首抓只收录历史、新条目自动入队并分类为 RSS；自动下载的二次确认流程简化为按设置自动开始/需手动确认（默认自动开始，遵循「添加任务后自动开始下载」设置）。
- **Webhook**：事件集合与签名算法对齐，重试队列未实现（单次发送 + 超时）。
- **主题**：调色板与预设名称对齐上游 `crates/theme`，未逐像素复刻 GPUI 的阴影/圆角细节；字体使用系统默认（中文字体依赖 `fonts-noto-cjk`）。
- **2.0.0 实测边界**：DASH 实测 ffmpeg 生成的 320x240 H.264+AAC 4 秒双轨流，分片下载后用 ffmpeg 合成 55.8 KB MP4（4.018s，视频+音频轨俱全）；yt-dlp 实测本地 HLS 流（3.04s，42.6 KB MP4）与界面选择 yt-dlp 下载；站点抓取实测本地 2 页 mock 站抓到 3 个资源（19,155 字节）；MCP 实测 initialize/tools/list/add/list 工具调用；SOCKS5 与系统代理配置界面/客户端构造已通过，未在测试机搭建真实 SOCKS5 上游实测。
- **未包含遥测 / 匿名安装统计 / CDN 众包测速 / 自更新**。

## 安全提示

- 下载仅应使用于你有权访问的资源，遵守目标站点条款与当地法律。
- 配置目录中的 Webhook 密钥、代理密码为 **600 权限明文**保存在 `state.json`，请勿分享配置目录。

## 致谢

界面与业务语义来自 zerx-lab 的 FluxDown（AGPL-3.0）。本项目为独立的 Linux 原生 Rust 重做实现。

## 单元测试

```bash
cargo test --offline
```

覆盖：`series_title` 45 条上游夹具、TXT 导出转义与公式前缀、链接解析（`out=` / `checksum=` / aria2c 命令行 / magnet / eD2K 名称 / 去重）、RSS/Atom 解析与关键词过滤、Webhook HMAC-SHA256 向量、任务进度/过滤/定时窗口（含跨夜）、HLS 媒体播放列表与 AES-128 往返、下载引擎集成测试。
