# youjmusic-native — 柚见音乐（youjmusic）Linux 原生版

按上游 [happy1256/youjmusic](https://github.com/happy1256/youjmusic) 0.1.2 源码语义重做的 **Linux 纯 Rust 原生桌面音乐工具**：界面使用 GTK3 原生控件绘制（无 Electron / WebView / WebKit / Python / 网页壳），网络层为纯 Rust `reqwest + rustls`，数据库为内嵌 SQLite（rusqlite bundled），音频播放为纯 Rust `rodio`。

## 功能

- **登录态（本机凭据）**：
  - **QQ 音乐**：`uin / authst / VIP`，来自登录对话框（左下角卡片 ⚙ 凭据按钮）或环境变量 `YOUZI_QQ_AUTHST / YOUZI_QQ_UIN / YOUZI_QQ_VIP`，保存于 `qq_login.json`（0600），保存后自动重新检测。
  - **网易云音乐**：`MUSIC_U / UID`，来自登录对话框或环境变量 `YOUZI_NE_MUSIC_U / YOUZI_NE_UID`，输入后调用 `/eapi/nuser/account/get` 异步校验昵称与 VIP，保存于 `ne_login.json`（0600）。
  - 登录态 30 分钟自动过期并触发重新检测；侧栏卡片显示当前登录状态，可点击重新检测或重新输入。
- **双音源搜索**：
  - QQ 音乐：`u.y.qq.com /cgi-bin/musicu.fcg`（`music.search.SearchCgiService` 桌面搜索），支持分页、搜索历史、音源切换；
  - 网易云音乐：eapi 加密协议（AES-128-ECB + MD5），`/eapi/search/get` 后补 `/eapi/v3/song/detail` 获取封面。
- **多档音质与自动降级**：
  - QQ：SQ 无损（FLAC `.mflac`，QMC2 加密）/ HQ 高品质（320k）/ 标准（192k）；下载按 `FLAC → 320k OGG → 320k MP3 → 192k OGG → 128k MP3` 逐档实测降级，队列中明确显示「音质降级」；
  - 网易云：5 档音质（标准 128k / 极高 320k / 无损 / 高解析度无损 / 高清臻音），逐档回退取直链。
- **QMC2 解密**：纯 Rust 实现 `parse_ekey`（明文 ekey / Base64 / RC4 长密钥 >300 分支）、`footer` 解析音频真实长度、`make_cipher` 流式解密；下载 `.mflac` / `.mgg` 后自动解密为明文 FLAC / OGG，MP3 / 网易云明文直接落盘；魔数校验格式。
- **下载与落盘**：
  - 并发下载队列（1–10 个并发，默认 5），实时进度 / 总大小 / 百分比，失败可重试，完成后可清除已完成记录；
  - 自动保存专辑封面与歌词（LRC），按 `music/`、`covers/`、`lyrics/` 分类存放在下载目录；文件名统一为 `歌手 - 歌名.ext`；
  - 点击搜索结果的封面即可「下载并自动播放并打开播放页」，已完成歌曲直接播放；下载完成后自动回填歌单占位、同曲低音质去重。
- **本地音乐管理**：
  - 扫描下载目录（FLAC / OGG / MP3 / WAV / M4A 识别入库），同名封面 / 歌词自动关联；
  - 默认按添加时间倒序，支持 `↑ ↓` 手动排序并永久保存（`local_order`），支持按歌手分组与关键词筛选；
  - 显示来源标签、歌词 / 封面标记、格式、文件大小；一键打开文件夹；删除歌曲时同步清理封面、歌词与歌单记录；
  - 重复歌曲检测与一键清理：按「歌手 + 歌名」归一化 SHA-256 身份键识别同曲不同音质，保留音质最高的一份。
- **我的歌单**：
  - 新建、重命名、删除歌单，自定义歌单封面（或自动使用导入歌单封面），歌单卡片 `← →` 排序并持久化；
  - 从本地音乐添加歌曲，歌单内搜索过滤、`↑ ↓` 排序、单曲移除；
  - 一键导入 QQ 音乐歌单（`fcg_user_created_diss` + `fcg_get_profile_order_asset`）与网易云歌单（`/eapi/user/playlist` + `/eapi/v6/playlist/detail`）：自动下载封面，未下载歌曲显示「未下载」占位，本地已存在同名歌曲自动标记已下载；
  - 歌单内「下载全部未下载」弹窗选择音质并批量入队，支持单曲单独下载；播放歌单时自动按已下载曲目建队列。
- **播放器**：
  - 底部常驻播放条（封面 / 歌名 / 歌手 / 播放进度 / 播放模式 / 播放列表 / 音量）+ 全屏播放页（左封面与歌曲信息，右侧大歌词）；
  - 纯 Rust `rodio + symphonia` 播放线程：支持 FLAC / OGG / MP3 / WAV；无声卡或设置 `YOUZI_FORCE_SIMULATED=1` 时自动切换为等时长模拟走带，方便无音频设备环境验证；
  - 播放模式：顺序播放 / 随机播放 / 单曲循环；播放列表面板（查看队列、`↑ ↓` 调整顺序、移除单曲、清空列表）；
  - 歌词解析（LRC 多时间标签）、逐行高亮滚动、点击歌词跳转、左右对齐切换；进度条拖动、音量调节；
  - 播放进度记忆（`resume.json`，播放结束或接近结尾自动归零）、最近播放（`recent.json`）、搜索历史（点击即搜）。
- **界面与个性化**：
  - 6 套主题：**紫夜（深紫 + 柚子黄，默认）、青绿（墨绿 + 青绿）、深海（深蓝 + 亮蓝）、落日（暖棕 + 落日橙）、晨光（浅灰紫 + 紫，亮色）、奶油（米黄 + 焦糖橙，亮色）**，点击主题按钮循环切换并持久化；
  - 设置页：下载目录浏览 / 保存并迁移旧目录文件、同时下载数滑块、重复歌曲检测 / 清理、界面背景图片（jpg / png / webp）与遮罩浓度 / 背景压暗 / 文字明暗调节、默认下载音质三档卡片、保存封面开关、关于信息；
  - 搜索结果的远程封面与播放页封面按 URL 哈希做本机封面缓存（`cover_cache/`），后台预取完成后自动刷新当前界面。
- **本地数据**（`~/.config/youjmusic-native/`，可用 `YOUZI_CONFIG_DIR` 覆盖）：
  - `youzi.db`（SQLite：歌单、歌单曲目、本地来源 / 添加时间 / 手动顺序）
  - `settings.json`、`ui_state.json`、`search_history.json`、`recent.json`、`resume.json`、`autoplay_requests.json`、`qq_login.json`、`ne_login.json`、`cover_cache/`

## 源码结构（纯 Rust，约 4600 行）

| 文件 | 说明 |
| --- | --- |
| `src/main.rs` | 入口：启动 GTK3 应用（`com.youzi.youjmusic.native`） |
| `src/model.rs` | 数据模型：Song / Album / Singer / SongFile / Playlist / PlaylistTrack / LocalTrack / Settings / 默认下载目录等 |
| `src/qmc2.rs` | QMC2 解密：parse_ekey / footer 解析 / make_cipher / 流式解密（含上游真实 ekey 测试向量） |
| `src/footer.rs` | 加密文件尾部解析与音频长度定位 |
| `src/net.rs` | QQ musicu.fcg（搜索、GetEDownUrl、GetEVkey、歌词、歌单）与网易云 eapi（AES/MD5 加密）全部接口、登录态读写 |
| `src/db.rs` | SQLite 持久化：歌单 CRUD / 排序 / 占位回填、local_song / local_order / local_added / local_source |
| `src/library.rs` | 本地扫描、封面 / 歌词关联、SHA-256 song_key、音质 rank、重复检测 / 清理、路径迁移 |
| `src/download.rs` | 音质枚举、fallback_chain、魔数校验、QQ / 网易云下载、QMC2 解密、封面 / 歌词落盘、单元测试 |
| `src/audio.rs` | rodio 播放线程：Play / Pause / Resume / Toggle / Stop / Seek / SetVolume、无声卡模拟走带 |
| `src/theme.rs` | 6 套主题精确调色板 + GTK CSS 生成 |
| `src/app.rs` | App 状态与业务逻辑：搜索 / 门禁 / 下载队列调度 / 后台事件处理 / 队列、本地、最近播放重建 / 播放器控制 / 封面缓存预取 |
| `src/ui.rs` | GTK3 外壳：侧栏、搜索页、下载队列页、本地音乐页、最近播放页、底部播放条、全屏播放层、队列 Popover、250ms 定时刷新 |
| `src/views.rs` | 我的歌单（首页 / 详情 / 导入 / 下载全部 / 从本地添加）、设置页、文件夹与图片选择、歌单对话框 |
| `src/dialogs.rs` | QQ / 网易云登录对话框、通用确认框 |

## 与上游的差异（如实说明）

- 上游为 **Windows 专属 Tauri 2 + React + WebView2**；本版按源码语义以 **Rust + GTK3 原生控件**重写，保留 8 个页面（搜索下载 / 最近播放 / 本地音乐 / 我的歌单 / 下载队列 / 设置 / 底部播放条 / 全屏播放页）、6 套主题与完整下载解密链路，不使用任何 WebView / 网页壳。
- **登录态来源**：上游在 Windows 上扫描运行中的 `QQMusic.exe` / `cloudmusic.exe` 进程内存读取凭据，并在遇到 `104003` 时从内存自动刷新重试；Linux 桌面没有对应客户端进程可扫，本版改为**登录对话框手动输入凭据或环境变量**，并保留 30 分钟本地缓存 TTL 与过期重新校验；`104003` 时不自动刷新，重新输入或重启即可。
- **网易云搜索**：当前行只实现了 `/eapi/search/get`（`type=1` 单曲）结果解析；QQ 搜索类型 chips（单曲 / 歌手 / 专辑 / 歌单）会按上游 `search_type`（0/1/2/3）发请求，但原生结果列表只解析 `body.song.list`，切到歌手 / 专辑 / 歌单类型时可能为空——搜歌请用「单曲」。
- **音质**：QQ 无损（FLAC）/ 320k / 192k 与网易云 5 档均已接入；真实账号的 VIP / 版权可用性取决于凭据本身，不可用时按降级链回退或报「所有音质均下载失败」。
- **桌面集成**：上游的「关闭隐藏到系统托盘、托盘菜单控制播放、Windows 任务栏缩略图按钮、窗口标题跟随歌曲」属于 Windows 平台集成，本版未实现；窗口为常规 GTK 窗口（默认 1180×780，最小 900×620），关闭即退出。
- **播放引擎**：上游使用 HTMLAudio / WebAudio；本版使用纯 Rust `rodio + symphonia`，实测 FLAC / OGG / MP3 / WAV 可播放；**M4A 目前可被扫描进本地库并显示，但 rodio 默认解码特性不含 AAC，播放不保证**。OGG 若解码器不提供时长，进度条退化为固定模拟时长；无声卡环境自动模拟走带。
- **交互微调**：列表排序（本地、歌单、播放队列）与歌单卡片排序由上游拖拽改为 `↑ ↓` / `← →` 按钮，语义与持久化一致；播放页未实现歌词字号与背景虚化 / 亮度设置，保留封面、歌词高亮、点击跳转、左右对齐切换及进度 / 音量控制。
- **默认下载目录**：上游默认 `D:/youzi_music`；本版默认 `~/Music/youzi_music`（设置页可改并迁移旧文件）。
- **验证方式**：本机外网无法直连 QQ / 网易云真实接口，全链路使用本地 mock 服务（模拟两个平台的搜索、下载链接、ekey、歌词、封面、歌单接口 + 真实 QMC2 ekey 加密 FLAC）在 Xvfb 下完成 GTK 界面端到端实测；程序默认仍指向真实官方接口，并保留 `YOUZI_*` 环境变量覆盖。

## 构建与运行

```bash
cargo test --offline            # QMC2 真实 ekey 往返 / 解密 / 解码测试（4 passed）
cargo build --release --offline
./build_deb.sh                  # 生成 deb / 便携 tar.gz / 源码 tar.gz 到 dist/
./target/release/youjmusic-native              # 启动 GTK3 主窗口
```

依赖：Rust stable、GTK3 开发库（`libgtk-3-dev`）、Noto CJK 字体；可选 `xdg-utils`（打开音乐目录）。

## 环境变量

| 变量 | 说明 |
| --- | --- |
| `YOUZI_CONFIG_DIR` | 数据目录，默认 `~/.config/youjmusic-native` |
| `YOUZI_QQ_AUTHST` / `YOUZI_QQ_UIN` / `YOUZI_QQ_VIP` | QQ 音乐登录态（优先于 `qq_login.json`） |
| `YOUZI_NE_MUSIC_U` / `YOUZI_NE_UID` / `YOUZI_NE_NICK` / `YOUZI_NE_VIPTYPE` | 网易云登录态（优先于 `ne_login.json`） |
| `YOUZI_QQ_API_BASE` / `YOUZI_QQ_PLAYLIST_BASE` / `YOUZI_QQ_CDN_BASE` / `YOUZI_QQ_COVER_BASE` | 覆盖 QQ 音乐接口 / CDN / 封面基址（自建反代或本地 mock） |
| `YOUZI_NE_API_BASE` | 覆盖网易云接口基址 |
| `YOUZI_FORCE_SIMULATED=1` | 强制使用等时长模拟走带（无声卡环境验证播放页 / 进度 / 歌词） |

## 许可

MIT，与上游 happy1256/youjmusic 保持一致。

---

## 0.2.0 合并版更新（音频播放器三合一）

以本仓库 `youjmusic-native` 为底座，合并原 `lx-music-native` 与 `ttplayer-native` 两个音频播放器分支（`foobar2000-plus-native` 因 USB 音频接入需求按要求保持独立，`monkey-audio-native` 为 APE 编码工具也保持独立）：

- **酷我音乐音源**（并入自 `lx-music-native`）：搜索栏新增「酷我音乐」来源按钮，接入 `search.kuwo.cn` 匿名搜索（单曲 30 条分页、歌手/专辑/时长/封面/大小字段、加载更多）；点击下载/播放走 `antiserver.kuwo.cn` 直链（强制 HTTP/1.1 + 自动回退 http），支持歌词拉取、封面保存、入库到本地音乐库；酷我源无需登录即可使用。
- **10 段图形均衡器**（并入自 `ttplayer-native` 千千静听音效）：播放栏新增「🎚 EQ」按钮，10 个频段（31/62/125/250/500/1k/2k/4k/8k/16k Hz）±12 dB 滑块，7 个预设（默认/流行/摇滚/古典/爵士/低音增强/高音增强），启用开关、一键重置；DSP 为每声道独立双二阶峰值滤波器，真实作用于 rodio 播放管线，修改立即重建当前 Sink 生效；配置保存到 `~/.config/youjmusic-native/eq.json`。
- 原 QQ 音乐 / 网易云音乐双源搜索、下载、QMC2 自动解密、本地音乐、歌单、最近播放、歌词、悬浮播放页全部保留。
- 已知边界：酷我匿名直链当前返回试听片段（约 11 秒，128 kbps MP3）；完整音源仍需登录/会员。已有 QQ/网易云下载逻辑不受影响。
