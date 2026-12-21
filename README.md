# Jvideo Linux 原生版（纯 Rust + GTK3/Cairo）

按 [`deepfry666/jvideo`](https://github.com/deepfry666/jvideo)（Go + MyGo 原生绘制客户端，commit `7b6f046`，Apache-2.0）的源码语义、六模式结构与配色重制的 Linux 桌面客户端。

**纯原生**：Rust + GTK3 + Cairo + Pango + GdkPixbuf 直接绘制，不含 WebView / WebKit / Electron / 网页壳。视频帧由系统 `ffmpeg` 解码为原始 BGRA 帧，经管道直接送入 Cairo 画面；音频由 `ffplay` 输出。

## 安装与运行

```bash
# 方式一：deb（Debian / Ubuntu，amd64）
sudo apt install ./jvideo_0.12.0_amd64.deb
jvideo-native

# 方式二：便携包
tar -xzf jvideo-0.12.0-linux-amd64.tar.gz -C /tmp/jvideo
JVIDEO_ASSETS=/tmp/jvideo/usr/share/jvideo-native/assets /tmp/jvideo/usr/bin/jvideo-native
```

依赖：`libgtk-3-0`、`libcairo2`、`libpango-1.0-0`、`libgdk-pixbuf-2.0-0`、`fonts-noto-cjk`，音视频播放需 `ffmpeg`（含 `ffplay`、`ffprobe`）。可用 `jvideo-native --check` 自检。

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
| **B 站** | Bilibili 真实匿名公共接口 | 番剧/国创/纪录片/电影/电视剧/综艺 PGC 索引（20 张真封面、角标、集数、评分）、详情页、选集、360P/480P html5 源真实播放；热门、排行、UP 主视频；WBI 搜索（关键词或 BV 号）；收藏/复制链接 |
| **网易云音乐** | 网易云真实匿名公共接口 | 14 个官方榜单、榜单/歌单详情（含 100 首歌）、真实封面、搜索、全屏歌词播放器、双语歌词（有译文时显示）、喜欢/循环/上下首/进度拖动/音量/播放队列；外链音源真实播放，VIP/无版权歌曲如实报错不假播放 |
| **抖音** | 本地短片库 | 17 个分类标签、左大卡 + 右双卡 + 更多推荐网格、5 个内置离线示例短片、导入本地视频、原生播放（进度、暂停、重播） |
| **红果短剧** | 本地短剧场 | 推荐/真人剧/漫剧分类、5 列竖版封面、内置示例与导入本地视频、原生播放 |
| **番茄小说** | 本地书库 | 推荐/热门/出版/分类、12 本内置原创示例书、6 列书封网格、导入本地 TXT 书源、双页原生阅读器 |
| **微信读书** | 本地书架 | 全部/在读/已读完筛选、蓝色主题书架、导入 TXT、复用原生双页阅读器 |

### 双页阅读器

目录（按章跳转、显示字数）、查找、书签、Aa 字号（17/19/21/23 循环）、自动阅读、听书（调用系统 `spd-say`，未安装时给出提示）、评论占位、左右页点击与键盘 `←/→`、`PageUp/PageDown` 翻页、`Esc` 返回；进入阅读器与全屏歌词播放器时自动隐藏全局顶栏，返回后恢复。

> 说明：阅读器的“评论”与“听书”沿用原界面入口；听书依赖系统语音工具，评论为本地占位。番茄与微信读书未接入受登录限制的云端内容，使用原创示例文本 + 本地导入，不伪造登录或云端数据。

## 快捷键

- `Esc`：返回上一级（详情 → 首页、播放器/阅读器 → 列表页）
- `← / →`、`PageUp / PageDown`：阅读器翻页
- 顶栏品牌下拉菜单：切换六模式
- 右上角太阳/月亮：切换深色/浅色主题（按模式保留配色）

## 网络与合规说明

- 仅访问 B 站与网易云的公开匿名 Web 接口，不保存账号、不绕过付费/登录限制；受限内容会明确提示。
- 接口地址与 UA/Cookie（`buvid`、WBI 签名等）逻辑对齐原项目实现；若上游改版，可参考 `src/net.rs` 调整。
- 其余四种模式不请求对应平台的私有接口，界面与交互按原项目复刻，内容使用原创示例与本地导入。

## 构建

```bash
cargo build --release --offline   # 或联网构建
# 产物 target/release/jvideo-native
```

Rust 2021，主要依赖：`gtk 0.19`（v3_24）、`gdk-pixbuf 0.22`、`cairo-rs`、`ureq 3.5`（rustls + 系统 CA 读取）、`serde`、`image 0.25`、`md-5`、`chrono`。release 启用 `opt-level="s"`、thin LTO、strip，单文件约 4.2 MB。

## 目录结构

```
src/main.rs     入口 / CLI / GTK 初始化
src/app.rs      App 状态、路由、顶栏/侧栏/底栏、六模式页、搜索、弹窗、主题切换
src/theme.rs    从原项目 CSS 对齐的调色板与配色（六模式 accent）
src/icons.rs    Cairo 矢量图标集
src/widgets.rs  封面卡、按钮、进度条、作者头像、悬浮态、图片自动重绘
src/net.rs      公共接口（B 站/PGC/WBI、网易云榜单/搜索/歌词/音频）与图片缓存
src/video.rs    番剧详情、选集、原生播放页（ffmpeg → Cairo）
src/music.rs    网易云榜单页、全屏歌词播放器（ffplay）
src/reader.rs   双页阅读器与工具条
src/books.rs    12 本原创示例书、TXT 解析与分页
src/media.rs    视频/音频进程管理、ffprobe 探测
assets/         应用与六模式图标、5 个离线示例短片
```

## 已知边界

- B 站匿名 html5 源最高 480P/360P；大会员专享集可能返回试看或受限提示。
- 网易云部分歌曲为 VIP/无版权，外链返回 403/404 时会保留页面并提示真实失败原因。
- 测试虚拟机无音频输出设备，`ffplay` 可启动但无声卡输出；实体 Linux 桌面有声卡时正常出声。
- 部分生僻字/表情可能因系统字体缺字显示为方框，安装完整 Noto CJK/表情字体即可。
