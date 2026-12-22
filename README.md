# BangumiToday 原生版（bangumitoday-native）

按上游源码 [BTMuli/BangumiToday](https://github.com/BTMuli/BangumiToday)（Flutter + Fluent UI 4 + Riverpod + Drift + media_kit + bt_download，版本 `1.4.0+27`，MIT）重写的 **Linux 纯 Rust 原生桌面番组客户端**。界面、深色/浅色配色（`#202020 / #1c1c1c / #2b2b2b / #333333`、强调色 `#60cdff`）与业务流程对照上游 `lib/core/theme/bt_theme.dart`、`lib/pages/**`、`lib/request/**`、`lib/domain/rss/*` 实现：放送日历、排行榜、多条件搜索、条目详情与单集进度、收藏、RSS & BMF 资源聚合、下载管理、播放记录、设置。

**不使用 Flutter / Electron / WebView / WebKit / Python / 网页壳**。界面由 GTK 3 原生控件 + CSS 构成，图标沿用上游 logo 转换的 PNG；全部网络请求与 RSS/种子下载由 Rust 直接发起。

## 功能对照

| 上游实现 | 原生版对应 |
| --- | --- |
| `bt_theme.dart` Fluent 深/浅主题、可换主题色、`NavigationRail` 侧栏 | `src/app.rs::css_for` 逐项照抄 Fluent 色值；10 个预设强调色（Cairo 自绘色点）+ 系统强调色；侧栏依次为 Bangumi / RSS & BMF / 下载管理 / 收藏 / 播放 / 深色·浅色切换 / 应用设置 |
| 放送日历：周一至周日 7 个 tab、今日高亮、修仙模式（凌晨 6 点换日，24:00–29:59 仍算前一天）、只看收藏与 BMF 订阅 | `pages_home.rs::render_calendar_body`；`net.rs::calendar` 调用 `/calendar`；卡片 104×146 封面、放送时间/集数、收藏状态循环按钮、RSS / ↗ / 详情快捷按钮、底部「排行榜」FAB |
| 排行榜：`/p1/trends`（热度）与 `/p1/rank`（评分），年份/月份 combo 筛选 | `net.rs::browse`：优先 P1 接口；镜像返回 404 时自动回退 `POST /v0/search/subjects`（趋势→按收藏人数 heat 排序；评分→rank 且过滤 rank≥1）；每页 24 条、上一页/下一页 |
| 搜索：`POST /v0/search/subjects`，sort match/heat/rank/score，类型 1/2/3/4/6、NSFW、标签、日期/评分/排名范围、分页 | `pages_home.rs::render_search_body` 的完整表单与结果 2 列卡片；`net.rs::search` 原样提交 filter 条件；支持快捷「直接浏览全部动画（按热度）」 |
| 条目详情：`GET /v0/subjects/{id}`、`/v0/episodes`、`/v0/subjects/{id}/subjects`（关联）、`/characters`（角色与声优）、评分分布、标签、infobox、简介 | `net.rs::subject_bundle`：详情返回后剧集/关联/角色三线程并行；`pages_home.rs::render_detail_body` 完整展示封面 186×262、评分/排名、5 种收藏状态、观看进度、评分分布进度条、标签 FlowBox（点击跳搜索）、可选中简介、infobox 表、Bangumi 收藏分布、按类型分组的剧集列表与「看过」切换、关联条目、角色与声优 |
| 收藏：状态 1想看 / 2看过 / 3在看 / 4搁置 / 5抛弃；已看单集勾选与观看进度 | 本地模式持久化到 `~/.local/share/bangumitoday-native/state.json`；详情页收藏状态循环按钮与 5 状态按钮、单集「已看」切换（自动更新在看重看进度）；收藏页按状态 tabs 计数、封面卡、切换状态/移除/查看详情 |
| 多站点 RSS & BMF：BMF 工作台、AniBT、Mikan（多镜像）、Comicat（分类）、Anime Garden | `pages_rss.rs` 五个 tab：BMF 订阅搜索/增删改/检查更新/每订阅最新资源前 5 条/本地视频扫描；AniBT 默认源与 `?q=` 搜索；Mikan Classic/Search 三镜像并发探测；Comicat 分类（全部/动画/Raw/OVA/剧场版/合集）与站内搜索；Anime Garden 分页搜索；统一资源行显示字幕组/分辨率/语言/字幕/格式/体积/时间，支持 HTTP 种子下载、磁力复制、打开页面 |
| 下载：BT/媒体下载任务队列、进度、完成状态 | `pages_other.rs::render_downloads_body`：任务统计、筛选、手动添加 URL、进度条、重试、删除、清理已完成、打开文件/目录；`net.rs::download_to` 流式写 `.part` 后原子改名，失败自动重试 1 次；磁力链接单独记录并复制到剪贴板交外部 BT 客户端 |
| 播放记录、本地视频与播放器（media_kit / libmpv） | `pages_other.rs::render_playback_body`：播放记录/本地视频两个 tab，搜索、清空、播放/条目详情/打开目录/删除；本地目录输入或文件选择器、递归扫描三层、识别集数；`net.rs::spawn_player` 调用系统 `ffplay`（默认）或 `mpv`，播放后写入记录 |
| 设置：主题、网络镜像（API/站点/图片/Mikan）、账号、存储缓存、关于与更新检查 | `pages_other.rs::render_settings_body`：外观主题三态 + 10 色点；网络与镜像 4 个输入框 + ffplay/mpv 下拉 + 保存/恢复默认/检测 API 可用性；Bangumi Token 登录/同步；RSS & BMF 默认行为；存储与缓存统计及清理；关于徽章、上游仓库/官网、GitHub Releases 检测更新、与上游差异说明 |

## 目录结构

```
bangumitoday-native/
├── Cargo.toml / Cargo.lock
├── src/
│   ├── main.rs        # 入口：参数（--version / --download-test）+ gtk::init + App::new + gtk::main
│   ├── model.rs       # Settings/State/CollectionEntry/BmfSub/DownloadTask/PlayRecord 与 JSON 持久化、工具函数
│   ├── net.rs         # Bangumi API 镜像回退、RSS 解析、Mikan 并发镜像、Anime Garden、流式下载、外部播放器
│   ├── app.rs         # GTK3 主窗口、CSS 主题、侧栏、异步消息泵、封面缓存、toast、页面路由
│   ├── pages_home.rs  # 放送日历 / 排行榜 / 搜索 / 条目详情
│   ├── pages_rss.rs   # RSS & BMF 五个标签页、订阅对话框、资源行、本地视频播放
│   └── pages_other.rs # 下载管理 / 收藏 / Token 登录 / 播放记录 / 设置
├── assets/
│   ├── logo.png / app-icon.png / icon.png   # 上游图标转换（512/256/64）
├── build_deb.sh       # 生成 deb、便携 tar、源码 tar
├── README.md / 使用说明.md
```

## 构建

系统依赖（Ubuntu 22.04/24.04）：

```bash
sudo apt install build-essential pkg-config libgtk-3-dev fonts-noto-cjk xdg-utils
cargo build --release --offline
./build_deb.sh                         # 产物在 dist/
```

运行依赖：`libgtk-3-0 | libgtk-3-0t64`、`fonts-noto-cjk`、`xdg-utils`、`ca-certificates`；推荐安装 `ffmpeg`（提供 `ffplay`）或 `mpv` 用于外部播放器。未安装播放器时仍可浏览、搜索、下载、管理资源，仅播放时会提示安装。

## 已验证行为（实机，Xvfb 1440×920，真实公网，2026-12-21）

> 说明：以下均在构建环境的虚拟显示器中运行真实二进制、访问真实公网接口完成，未使用 mock 数据；个别站点在测试网络存在超时/不可达，已如实标注。

- 放送日历：默认加载真实 `/calendar`（数据源 `bgmapi.anibt.net`），显示「114 部在放」；周一至周日切换、修仙模式、只看收藏/订阅、首卡显示在看状态、排行榜/刷新/搜索入口正常。
- 排行榜：显示「第 1 / 1219 页 · 数据源 bgmapi.anibt.net（v0 搜索回退）」，真实返回《Steins;Gate》《孤独摇滚》《葬送的芙莉莲》《魔法少女小圆》等封面与评分；因 `bgmapi.anibt.net/p1/*` 返回 404，自动回退到 `POST /v0/search/subjects`。
- 搜索：按收藏人数（heat）返回「共 29245 部 · 第 1 / 1463 页」，4 张结果封面齐全；表单含关键词、排序、类型、NSFW、标签、日期/评分/排名范围、快捷浏览。
- 条目详情：Steins;Gate（Bangumi 10380）真实返回 8.9 分（力荐）、41449 人评分、排名 #7、全 26 集、评分分布与简介；另一条目 id 624923 点击第 1 集「看过」后观看进度变为 1/12、收藏状态自动变为「在看」。
- 收藏持久化：本地模式保存 1 部 id 624923（在看、进度 1/12），重启后保留；Token 对话框可打开并说明不内置 OAuth 凭证。
- BMF 工作台：真实订阅 1 部动画的 AniBT 磁力 RSS，检查更新返回 77 条资源并展示最新 5 条，可编辑/删除/查看详情。
- AniBT：默认源返回 100 条真实资源，含字幕组/分辨率/语言/大小；Mikan：三镜像并发探测，`https://mikanani.kas.pub` 返回 100 条真实资源（标题、字幕组、1080p、简繁内封、大小）；Comicat：返回 50 条（Raw 分类，字幕组/分辨率/语言/字幕识别）；Anime Garden：`api.animes.garden/resources` 返回 50 条并支持翻页。
- 下载：对真实 AniBT `.torrent` 文件执行 HTTP 下载成功（`torrent-final.torrent` 7572 字节，进度 100%，显示路径与打开文件/目录按钮）；下载失败自动重试 1 次。
- 播放：本地扫描到 `sample E01.mp4` 并识别「本地视频 · 第 1 集」，调用 `ffplay` 播放成功并写入播放记录（设置页可切换 `mpv`）。
- 主题：深色/浅色即时切换并持久化（toast「已切换为浅色模式」）。
- 网络瞬态：Mikan 无关键词首次请求可能 20 秒超时，重试或关键词搜索后可正常返回；Comicat 在当前网络首次请求超时、再次点击标签后返回 50 条；错误横幅提供「重试」按钮。

## 与上游的差异与如实限制

- **运行形态**：上游为 Flutter（Dart）+ Fluent UI 4 + media_kit + libtorrent 的跨平台客户端；原生版按「纯 Rust + GTK3 无网页壳」重做，保留核心番组日历、搜索、详情、收藏、RSS 聚合和下载记录，不嵌入 Flutter/WebView。
- **Bangumi OAuth 登录**：上游 `getBgmAppId()/secret` 来自构建时注入的私有凭证；原生版不内置任何第三方应用凭证、不伪造登录。账号改用个人 Bangumi Token（`/v0/me` 验证身份）并支持一键同步/补全你的动画收藏；未登录时全部功能以本地收藏与本地进度运行。官方 `https://api.bgm.tv` 在测试环境超时，应用自动按「本次会话成功镜像 → 用户配置 → bgmapi.anibt.net → api.bgmapi.com → api.bangumi.vip」顺序回退并记录可用镜像。
- **排行榜接口**：`bgmapi.anibt.net/p1/trends` 与 `/p1/rank` 实测返回 404（`{"code":404,"error":"Not Found"}`），原生版自动回退 v0 搜索（热度/评分排序），界面会标明「v0 搜索回退」。
- **播放内核**：不内嵌 libmpv/media_kit，不移植 Anime4K/AnimeJaNai 画质增强；播放统一调用系统外部 `ffplay` 或 `mpv`，播放记录仍会写入本地。未安装时仅提示安装，不影响其他功能。
- **BT 下载**：不内置 libtorrent/BT 引擎；`.torrent`/HTTP 资源走 HTTP 下载队列，磁力链接仅保存记录并支持一键复制，交外部 BT 客户端（qBittorrent/Transmission 等）下载；未实现做种、上传限速、Tracker/Peer 列表。
- **Mikan / Comicat / BMF 调度**：Mikan 与 Comicat 在测试网络存在偶发超时，Mikan 已改为三镜像并发探测并保留重试；未移植上游 `bangumi-data` 自动补全（Bangumi 条目日期/标题补全）、BMF 后台定时自动检查更新、系统托盘最小化、Dev 构建脚本与 Android/Windows/macOS 打包。
- **未移植的细节**：角色/声优头像、条目评论/讨论、Bangumi 动态时间线、图片全屏查看器、追番统计图表、多用户切换、上游桌面通知与别名映射表；相关功能未在界面中伪造入口，关于页「与上游的差异说明」已逐条披露。
- **资源搜索站点**：Anime Garden 仅支持动画（type=动画）搜索；Mikan 搜索/Classic 受镜像网络状况影响；Comicat 分类映射沿用其 RSS 路径；站点改版或反爬可能导致暂时失败，失败原因会在横幅中原样显示。

## 许可证与致谢

上游 BangumiToday 采用 MIT License；本原生版按其语义重做，图标取自上游公开仓库。番组数据、RSS 资源与磁力链接版权归各自平台/字幕组所有，请遵守来源服务条款，仅用于个人学习与追番辅助。
---

## 2.0.0 合并版更新（追番客户端三合一）

以本仓库 `bangumitoday-native` 为底座，合并原 `aniplay-native` 与 `hoshiminest-native` 两个追番分支为一个追番客户端：

- **保留底座全部能力**：Bangumi 放送日历、每日放送、季度/年度排行、番剧搜索与详情、章节观看标记、我的收藏、BMF 订阅（RSS 资源自动汇总）、AniBT / Mikan / Comicat / Anime Garden 资源搜索、RSS 与种子/磁力下载管理、本地视频播放记录、Bangumi 账号同步、深浅主题。
- **追番订阅（并入自 `aniplay-native`）**：新增「☍ 追番订阅」页面，可添加/编辑/启用/删除规则；字段为规则名、Mikan 搜索关键词、字幕组关键词（逗号分隔）、分辨率过滤（如 1080 / 4K）、每次最多下载集数；抓取 Mikan RSS 搜索后按规则过滤，已下过的资源（种子/磁力/标题键）自动去重，只把新集加入下载队列；后台每 30 分钟自动轮询，也可一键「立即检查全部启用规则」；规则与去重记录保存于数据目录 `subs.json`，展示上次检查时间与累计下载数。
- **Nyaa 资源搜索（并入自 `hoshiminest-native`）**：新增「⌕ Nyaa 资源」页面，直连 nyaa.si 动画分类（1_2）HTML 解析，显示标题、大小、日期、做种/下载/完成数；支持磁力下载（检测到系统 `aria2c` 时直接后台下载并进下载管理，未安装时复制磁力）、复制磁力、下载 `.torrent` 到下载管理、打开 Nyaa 详情页；快捷关键词。
- **MKV 轨道工坊（并入自 `hoshiminest-native`）**：新增「⇄ MKV 工坊」页面，选择 A 版（视频/正片）与 B 版（字幕或附属 MKV），`ffprobe` 识别两条文件轨道（视频/音频/字幕、编码、分辨率、声道、语言、标题），`ffmpeg -c copy` 无损合并：保留 A 版视频/音频，抽取 B 版字幕轨并把第一条字幕设为默认轨，不重新编码；B 版为 `.ass/.ssa/.srt/.vtt` 纯字幕时自动转 ASS 封装；输出路径可自定义，合并结果实时显示在页面。
- **下载管理增强**：`magnet:` 任务优先调用 `aria2c --dir <下载目录> --seed-time=0` 后台下载并记录状态；未安装 aria2c 时保持复制磁力链接的降级行为。原 HTTP 种子下载不变。
- 说明：AniPlay 的 qBittorrent/Jellyfin 外部服务联动未纳入本版（本版用内置下载管理 + aria2c 覆盖磁力/BT 下载，订阅自动追番与去重逻辑已并入）；HoshimiNest 的账号探测、季番多条件筛选与观看三态整合由底座 Bangumi 搜索/排行/收藏提供等价能力。

### 2.0.0 已知边界

- Nyaa 搜索依赖外网可达性；如网络不通会显示失败原因。本次交付测试机访问 nyaa.si 返回 503，已用本地 mock 页面验证 HTML 解析、结果卡片与快捷搜索界面；在可直连 nyaa.si 的网络环境即可使用。
- 磁力 BT 下载需要系统安装 `aria2c`；未安装时自动降级复制磁力到剪贴板，并在界面标明。
- MKV 合并需要系统 `ffmpeg` / `ffprobe`；不要求安装 mkvmerge。
- 规则订阅默认轮询 Mikan 镜像（沿用底座镜像并发回退）。
