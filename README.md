# Jithub · 原生双端（Ubuntu 22.04 桌面版 + Android 版）

Jithub 是上游 [Jensen-AI-dot/Jithub](https://github.com/Jensen-AI-dot/Jithub)（v0.5.0，MIT）所实现的「开源应用商店」浏览器：内置 591 款开源应用目录、13 类分类、24 期 HelloGitHub 月刊、开源替代清单、热度排行与 AI 找应用助手，并能直接下载各平台安装包。

本仓库分支 `jithub-native` 是它的**原生重做版**，两个端都**不是网页壳**，也不内嵌 WebView：

| 端 | 技术栈 | 产物 | 说明 |
| --- | --- | --- | --- |
| Ubuntu 22.04 桌面版 | Rust + eframe/egui 0.29（glow，X11 / Wayland 原生窗口），ureq + native-tls，image | `Jithub_0.5.0_amd64.deb`（约 13 MB） | 单个原生二进制 `jithub-desktop`，字体与目录数据用 `include_bytes!` 内嵌，运行时零外部依赖（除系统图形库） |
| Android 版 | Kotlin + Android Framework 视图（`android.widget.*` 手写布局，无 AndroidX / Compose / WebView） | `Jithub_0.5.0_android.apk`（约 7.9 MB，minSdk 24 / targetSdk 34） | 唯一依赖是 Kotlin 标准库；图标自绘 Canvas `IconView`，卡片、进度条全部原生 View |

两端与上游保持相同的数据模型、配色（浅色 / 深色两套）与页面语义，并针对各自平台做了原生交互适配（桌面端键盘快捷键，安卓端底部标签栏与独立 Activity）。

---

## 功能一览

### 两端共有

- **发现**：Hero 轮播（RustDesk / 思源笔记 / LocalSend / YesPlayMusic / PowerToys）→ 精选应用 → 逛一逛入口 → 热门排行前 6。
- **应用分类**：591 款应用卡片；分类筛选（13 类）、排序（最受欢迎 / 最近更新 / 按名称）、可用性筛选；桌面端 3 列网格，安卓端分批加载（每批 40 个）。
- **热门排行**：最多星标、最多 Fork、最近更新（星标 ≥ 500）三个榜单。
- **每月精选**：HelloGitHub 月刊 24 期，期号可切换，项目列表直达目录详情或 GitHub。
- **开源替代**：13 个用途场景（每个场景标注可替代的商业软件），每个开源选项展示许可、中文支持、上手难度、适配说明与迁移提醒。
- **AI 助手**：
  - 未配置 API Key：**内置本地助手**，21 组意图扩展 + 目录相关性检索，直接给出 1–4 款应用卡片；
  - 配置了 OpenAI 兼容接口（`/chat/completions`）：把 591 款目录摘要作为 system 上下文交给在线模型，回答中出现的 `owner/repo` 自动变成可点击的应用行。
- **详情页**：应用图标、简介、Stars/分类/许可/版本；平台下拉选择安装包（Android / Linux / Windows / macOS / iOS / Web）、大小与下载按钮；「项目介绍 / 更新日志 / 应用截图」三个 Tab：
  - 项目介绍：摘要、描述、topics、截图、README（GitHub API `application/vnd.github.raw` → `raw.githubusercontent.com/HEAD/README.md` → 镜像回退，清洗 HTML/Markdown 后展示）；
  - 更新日志：`/releases/latest`（未登录 403 时回退 `releases.atom` 解析首个 entry）；
  - 应用截图：大图点击用系统浏览器打开原图。
- **收藏**：详情页一键收藏 / 取消，持久化到本机配置。
- **搜索**：按名称、简介、分类、topics、`owner/repo` 实时检索，带中文二元组回退。
- **下载中心**：后台下载、进度、速度、暂停 / 继续 / 取消 / 移除；**HTTP Range 断点续传**（`.part` 临时文件）；GitHub 下载地址可选**镜像加速**（默认 `https://gh-proxy.com/` 前缀拼接，失败自动回退直连）；同名文件自动重命名 `stem (1).ext`。
- **软件库**：下载完成记录（打开 / 安装 / 移除）；桌面端读取本机 `dpkg` 已安装包（`dpkg-query`），安卓端列出本机可启动应用（`PackageManager`，点击直接启动）。
- **设置**：主题（跟随系统 / 浅色 / 深色）、下载目录、镜像加速开关与前缀、GitHub Token、AI API 地址 / Key / 模型、重置目录缓存；安卓端另有同步目录按钮（拉取上游 `catalog.json`，按 `fullName` 合并内置中文标题与分类后写入应用私有目录）。

### 桌面版（Ubuntu 22.04）特有

- 单窗口 1220×830（最小 740×540），顶部栏带搜索框（`Ctrl+K` 聚焦）与「同步目录」按钮。
- 左侧栏：发现 / 应用分类 / 开源替代 / AI 助手 / 热门排行 / 每月精选 / 我的收藏 / 下载中心 / 软件库 / 设置，底部显示目录条目数。
- 下载中心支持用系统文件管理器打开所在文件夹、直接打开已下载文件（`xdg-open`）。
- 配置目录 `~/.config/jithub-native/`（`store.json` 设置与收藏、`catalog.json` 同步后的目录），图片磁盘缓存 `~/.cache/jithub-native/img/`，默认下载目录 `~/Downloads/Jithub`。
- 支持 `JITHUB_THEME=dark|light` 与 `JITHUB_ASSETS=<dir>` 环境变量覆盖主题 / 资源目录（deb 安装后资源位于 `/usr/share/jithub/assets`）。

### 安卓版特有

- 底部 5 个标签：发现 / 分类 / 排行 / 每月 / 我的；顶部搜索框 + AI 助手入口 + 同步目录按钮。
- 「我的」页整合：收藏、下载中心（约 500ms 轮询刷新进度，可暂停 / 继续 / 重试 / 取消 / 移除 / 打开或安装 APK）、软件库（下载记录 + 本机已安装应用）、开源替代 / 每月精选 / AI 助手入口、设置与关于。
- 通过 `ContentProvider`（`app.jithub.android.files`）+ 授权 URI 以只读方式把下载好的 APK 交给系统安装器；文件保存在应用专属外部下载目录 `Android/data/app.jithub.android/files/Download/Jithub`，无需存储权限。
- 主题切换即时重建 Activity；`adjustResize` 适配输入法；浅色 / 深色两套配色与桌面版一致。

---

## 截图（Ubuntu 22.04 桌面版）

| 发现 | 应用分类 | 详情 |
| --- | --- | --- |
| ![发现](docs/screenshots/01-discover.png) | ![应用分类](docs/screenshots/02-applications.png) | ![详情](docs/screenshots/03-detail.png) |

| 更新日志 | 应用截图 | 开源替代 |
| --- | --- | --- |
| ![更新日志](docs/screenshots/04-changelog.png) | ![应用截图](docs/screenshots/05-screenshots.png) | ![开源替代](docs/screenshots/07-alternatives.png) |

| AI 助手 | 热门排行 | 每月精选 |
| --- | --- | --- |
| ![AI 助手](docs/screenshots/08-assistant.png) | ![热门排行](docs/screenshots/09-charts.png) | ![每月精选](docs/screenshots/10-monthly.png) |

| 下载中心 | 软件库 · 本机已安装 | 搜索 |
| --- | --- | --- |
| ![下载中心](docs/screenshots/11-downloads.png) | ![软件库](docs/screenshots/12-library-installed.png) | ![搜索](docs/screenshots/13-search.png) |

| 深色主题 · 发现 | 设置 | 收藏 |
| --- | --- | --- |
| ![深色发现](docs/screenshots/14-discover-dark.png) | ![设置](docs/screenshots/15-settings.png) | ![收藏](docs/screenshots/06-favorites.png) |

截图在 Xvfb + openbox（1920×1080）下运行打包安装后的 `/usr/bin/jithub-desktop` 实拍。安卓端因构建环境为无 KVM 的 3 GB 内存虚拟机、无法运行模拟器，未附实机截图；APK 已通过 `aapt2 dump badging` 与 `apksigner verify` 校验（包名、版本、签名、资源完整性）。

---

## 安装与使用

### Ubuntu 22.04（amd64）

```bash
sudo dpkg -i Jithub_0.5.0_amd64.deb
# 如提示缺少依赖：sudo apt-get -f install
```

从应用菜单打开「Jithub」，或终端运行 `jithub-desktop`。卸载：`sudo dpkg -r jithub-desktop`。

依赖：`libc6 (>= 2.34), libgcc-s1, libssl3, libgl1, libegl1, libx11-6, libxcursor1, libxrandr2, libxi6, libxkbcommon0, libxkbcommon-x11-0, libglib2.0-0, xdg-utils`（Ubuntu 22.04 桌面版默认已具备）。

### Android（7.0 / API 24 及以上）

```bash
adb install Jithub_0.5.0_android.apk
```

或把 APK 传到手机后点击安装（需允许「安装未知来源应用」）。应用包名 `app.jithub.android`，版本 0.5.0（versionCode 5）。下载好的 APK 在应用内「我的 → 下载中心 → 打开 / 安装」即可调起系统安装器。

---

## 从源码构建

### 桌面版（Rust）

要求：Rust stable（开发时使用 1.100.1）、Linux 图形开发库（`libgl1-mesa-dev libxkbcommon-dev libx11-dev libssl-dev` 等，仅编译期需要）。

```bash
cargo build --release
# 生成 target/release/jithub-desktop；开发时可直接指定资源目录运行：
JITHUB_ASSETS=$PWD/assets ./target/release/jithub-desktop
```

打包 `.deb`（需要 `dpkg-deb`）：

```bash
./build_deb.sh
# 生成 dist/Jithub_0.5.0_amd64.deb
```

桌面版源码结构：

```
Cargo.toml / Cargo.lock
src/
  main.rs      入口、窗口配置、图标
  theme.rs     Palette 浅/深两套配色、字体族（内嵌思源黑体）
  data.rs      AppInfo / 目录解析、搜索评分、本地助手意图、数据模型
  store.rs     ~/.config/jithub-native/store.json 读写
  net.rs       HTTP 封装、GitHub API / raw / atom / catalog 请求、镜像 URL
  download.rs  后台下载线程、Range 续传、暂停/继续/取消、历史记录
  icons.rs     内置图标加载、远程截图缓存
  app.rs       应用壳：顶栏、侧栏、toast、页面调度
  pages.rs     发现 / 分类 / 开源替代 / AI 助手 / 排行 / 每月 / 收藏 / 下载中心 / 软件库 / 设置
  detail.rs    详情页、README 清洗、发布说明解析
assets/        591 个应用图标、4 份目录 JSON、思源黑体、应用图标
build_deb.sh   deb 打包脚本
docs/screenshots/  实拍截图
```

### 安卓版（Kotlin）

要求：JDK 17、Android SDK（platform `android-34`、build-tools 34.0.0）、Gradle 8.7（或系统 Gradle 8.x）。AGP 8.3.2 + Kotlin 1.9.24，`compileSdk 34`、`minSdk 24`。

```bash
cd android
JAVA_HOME=/path/to/jdk17 ANDROID_HOME=/path/to/android-sdk gradle assembleRelease
# 产物：app/build/outputs/apk/release/app-release.apk
```

签名：`android/keystore/jithub.jks`（alias `jithub`，store/key 口令 `jithub2026`，CN=Jithub, O=mcajun87）。这是本项目的自有签名，随仓库提供以便复现同签名构建；正式分发前请自行更换。仅本地调试可用 `gradle assembleDebug`。

安卓工程结构：

```
android/
  settings.gradle.kts / build.gradle.kts / gradle.properties
  keystore/jithub.jks
  app/build.gradle.kts
  app/src/main/AndroidManifest.xml
  app/src/main/res/            strings / colors / themes / mipmap 图标
  app/src/main/assets/         apps.json、alternatives.json、monthly.json、categories.json、icons/*.png（591）
  app/src/main/java/app/jithub/android/
    Data.kt         数据模型、Repo 目录加载 / 搜索 / 同步 / 本地助手
    Ui.kt           Palette 配色、圆角与控件工厂、IconView 自绘矢量图标
    Store.kt        SharedPreferences 设置、收藏、下载历史
    Net.kt          手动跟随 3xx 的 HTTP 封装、镜像、外链与文件打开、图片加载缓存
    Downloads.kt    下载队列、断点续传、暂停/继续/取消/重试、进度回调
    Widgets.kt      JithubProvider（ContentProvider）与通用卡片 / 标题 / 搜索框
    MainActivity.kt 发现 / 分类 / 排行 / 搜索 / 底部导航 / 同步
    Mine.kt         我的：收藏、下载中心、软件库、设置
    DetailActivity.kt   详情三 Tab、README 与发布说明拉取、下载
    AssistantActivity.kt AI 助手（本地 / 在线）
    AltsActivity.kt     开源替代
    MonthlyActivity.kt  每月精选
```

---

## 数据来源与网络

- 应用目录：内置版本导出自上游 Jithub 的数据快照；手动「同步目录」时拉取 `https://raw.githubusercontent.com/Setups-Works/getfoss/main/apps/web/data/catalog.json`，与内置中文标题 / 分类按 `fullName` 合并后缓存到本机。
- 图标：随包内置 591 个 128px PNG（来源为上游 Jithub）；应用截图与 README 按需从 GitHub 拉取。
- 镜像加速：仅对 `github.com` / `raw.githubusercontent.com` / `objects.githubusercontent.com` 链接前拼接镜像前缀（默认 `https://gh-proxy.com/`），可通过设置关闭或更换前缀。下载与请求失败时自动回退直连。
- GitHub Token（可选）：仅保存在本机，用于提高 GitHub API 限额（`/releases/latest` 未登录时容易 403，此时自动回退到 `releases.atom`）。
- AI 助手：仅在填写 API Key 后才会向用户设置的 API 地址发起请求；Key 留空则完全使用内置本地检索。

## 与上游的关系

- 上游项目：[Jensen-AI-dot/Jithub](https://github.com/Jensen-AI-dot/Jithub)（Tauri 2 + React 的桌面应用），MIT License。
- 本分支是按上游的数据、页面与视觉语义重写的**独立原生实现**（Rust + egui / Kotlin + Android View），未复用上游的 Web 前端代码，不包含任何 WebView 或网页壳。
- 应用图标、README、发布说明等内容的版权归各自项目所有；HelloGitHub 月刊内容来自 [521xueweihan/HelloGitHub](https://github.com/521xueweihan/HelloGitHub)。

## License

MIT，见 [LICENSE](LICENSE)。