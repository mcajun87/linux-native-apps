# Jvideo Linux 原生版 0.13.0（纯 Rust + GTK3/Cairo）

以 [`deepfry666/jvideo`](https://github.com/deepfry666/jvideo) 的六模式结构与界面为底座，合并 [`margbug01/MyDouyin`](https://github.com/margbug01/MyDouyin)（抖音匿名推荐流 / a_bogus+SM3 签名 / 原生播放）与 [`yuchen0x1/HongGuo-PC`](https://github.com/yuchen0x1/HongGuo-PC)（红果官网目录 / 西饭官方 App 聚合目录 / 详情选集 / 分集播放与下载）的 Linux 纯 Rust 原生实现，合并为一个「影音中心」。

**纯原生**：Rust + GTK3 + Cairo + Pango + GdkPixbuf，不含 WebView / WebKit / Electron / Python / 网页壳。视频帧由系统 `ffmpeg` 解码后直接送入 Cairo 绘制，声音由 `ffplay` 输出。

## 安装与运行

```bash
# 方式一：deb（Debian / Ubuntu，amd64）
sudo apt install ./jvideo_0.13.0_amd64.deb
jvideo-native

# 方式二：便携包
tar -xzf jvideo-0.13.0-linux-amd64.tar.gz -C /tmp/jvideo
/tmp/jvideo/jvideo-0.13.0-linux-amd64/run.sh
```

依赖：`libgtk-3-0`、`libcairo2`、`libpango-1.0-0`、`libgdk-pixbuf-2.0-0`、`fonts-noto-cjk`；播放需 `ffmpeg`（含 `ffplay`、`ffprobe`）。运行 `jvideo-native --check` 自检。

## CLI

```text
jvideo-native --version | -V   显示版本
jvideo-native --help    | -h   显示帮助
jvideo-native --check          检测 ffmpeg / ffplay / ffprobe
jvideo-native                  启动图形界面（1440×920 默认窗口）
```

## 六模式

| 模式 | 数据来源 | 能力 |
| --- | --- | --- |
| **B 站** | Bilibili 真实匿名公共接口 | 番剧/国创/纪录片/电影/电视剧/综艺 PGC 索引、封面、详情、选集、360P/480P html5 源原生播放；热门、排行、UP 主视频；WBI 搜索；收藏/复制链接 |
| **网易云音乐** | 网易云真实匿名公共接口 | 14 个官方榜单、榜单/歌单详情、封面、搜索、全屏歌词播放器、双语歌词、喜欢/循环/上下首/进度拖动/音量/队列；外链音源真实播放 |
| **抖音** | 抖音 Web 匿名接口（ttwid + a_bogus/SM3 签名） | **推荐**：匿名推荐流真实加载（大卡 + 侧栏卡 + 更多推荐），点击卡片原生播放；**搜索**：调用真实搜索接口，若上游要求登录则明确提示（不伪造结果）；**本地片库**：内置离线示例、导入本地视频、原生播放；右上角「刷新」重新拉取 |
| **红果短剧** | 红果官网公开数据 + 西饭官方 App 聚合接口 | **六个标签**：热播榜 / 真人剧 / 漫剧 / AI剧 / 西饭目录 / 本地片库，均为真实目录与封面；**双源搜索**（红果 + 西饭，按标题/ID 去重合并）；**详情页**：封面、来源、集数、完结状态、评分、标签、简介、选集网格（每行 10 集）；**播放**：真实解析播放地址后原生播放；**下载**：后台解析并下载到 `~/Downloads/红果短剧/剧名 - 第N集.mp4`，下载管理对话框显示进度/速度/完成状态，支持播放已下载文件、打开目录、重新下载 |
| **番茄小说** | 本地书库 | 推荐/热门/出版/分类、12 本内置原创示例书、6 列书封、导入 TXT、双页原生阅读器 |
| **微信读书** | 本地书架 | 全部/在读/已读完筛选、蓝色主题书架、导入 TXT、复用原生双页阅读器 |

> 红果官网对单部短剧通常只公开前几集（如 5 集/全 210 集），未公开分集在详情页如实注明；西饭目录返回全部分集（如 40/69/99 集）均可选集播放与下载。

### 双页阅读器

目录跳转、查找、书签、Aa 字号、自动阅读、听书（系统 `spd-say`，未安装时提示）、评论占位、左右页点击与键盘翻页、`Esc` 返回；进入阅读器与全屏歌词播放器时自动隐藏全局顶栏。

## 快捷键与操作

- `Esc`：返回上一级（详情 → 列表、播放器 → 详情/首页、阅读器 → 列表）
- `空格`：播放/暂停；`←/→`：快退/快进 5 秒（播放器）；阅读器翻页
- 顶栏品牌下拉：切换六模式
- 顶栏右上：主题切换、刷新、下载管理（红果详情页右上也有「下载管理」）、导入、登录说明、设置

## 网络与合规说明

- B 站、网易云、抖音、红果/西饭均只访问公开匿名接口，不保存账号、不绕过付费/登录限制；受限内容明确提示。
- 抖音搜索在匿名状态下若上游返回 `2483`，界面提示「搜索需要登录抖音账号」，可改用「刷新」推荐流或「本地片库」。
- 番茄小说与微信读书仍为本地书库模式，不伪造登录或云端内容。

## 构建

```bash
cargo build --release --offline   # 或联网构建
# 产物 target/release/jvideo-native
```

Rust 2021；主要依赖：`gtk 0.19`（v3_24）、`gdk-pixbuf 0.22`、`cairo-rs`、`ureq 3.6`（rustls + 系统 CA）、`serde`、`image 0.25`、`regex 1`、`md-5`、`chrono`。release 启用 `opt-level="s"`、thin LTO、strip。

## 目录结构

```
src/main.rs      入口 / CLI / GTK 初始化
src/app.rs       App 状态、路由、顶栏/侧栏/底栏、六模式页、搜索、弹窗、主题切换
src/theme.rs     调色板与六模式 accent
src/icons.rs     Cairo 矢量图标集
src/widgets.rs   封面卡、按钮、进度条、悬浮态、远程视频卡叠层
src/net.rs       公共接口（B 站/PGC/WBI、网易云）与图片缓存、远程卡片动作
src/video.rs     番剧/短剧详情、选集、原生播放页（ffmpeg → Cairo）
src/music.rs     网易云榜单页、全屏歌词播放器（ffplay）
src/reader.rs    双页阅读器
src/books.rs     示例书、TXT 解析与分页
src/media.rs     ffmpeg/ffplay/ffprobe 进程管理
src/douyin.rs    抖音 Web 匿名客户端（ttwid、feed、搜索、解析）
src/sign.rs      抖音 a_bogus / SM3 签名
src/douyin_ui.rs 抖音模式 UI（推荐流、搜索、本地片库、播放）
src/hg_model.rs  红果/西饭数据模型
src/hg_parser.rs 红果官网与西饭聚合数据解析
src/hg_net.rs    红果/西饭请求、播放地址解析、下载（系统 CA）
src/hg_ui.rs     红果模式 UI（六标签、双源搜索、详情选集、播放/下载/下载管理）
assets/          应用与模式图标、离线示例视频
```

## 已知边界

- B 站匿名源最高 480P/360P，大会员专享集可能试看或受限。
- 网易云 VIP/无版权歌曲返回 403/404 时保留页面并提示真实原因。
- 抖音搜索接口目前匿名返回需登录；推荐流匿名可用，已实测真实加载与播放。
- 红果官网仅公开部分分集；其余分集需上游 App 签名接口，本版不内置，可在来源页面查看；西饭目录分集完整。
- 测试虚拟机无音频输出设备，`ffplay` 可启动但无声卡输出；实体 Linux 桌面有声卡时正常出声。

## 版本

- **0.13.0**：以 jvideo 为底座合并 mydouyin-native 与 hongguo-native；新增抖音真实推荐流/搜索/原生播放、红果六标签真实目录、双源搜索、详情选集网格、分集解析播放、后台下载与下载管理；删除 `mydouyin-native`、`hongguo-native` 两个多余分支。
- 0.12.0：jvideo 六模式初始原生版。
