
## v5.30.0 新增：Android 界面按澎湃 4 / ColorOS 17 / One UI 9.5 风格重做 + 删除与编辑补齐

- Android 端重做视觉：低饱和浅灰底 + 纯白/深灰 24–26dp 大圆角分组卡片、柔和描边、紫色强调色/Tonal 胶囊筛选 chips、更简洁顶栏与胶囊底部导航；适配浅色/深色与 Android 12+ Material You 动态取色。
- Android 端修复：我的页账号昵称显示 `null`（JSON null 被误存为字符串）；状态栏/导航栏图标与浅色主题对比度；搜索类型切换后不自动重查、重复 IME 监听；仓库详情标题过长挤压换行；商店/仓库描述中 emoji 显示为豆腐块（思源黑体 + 系统字体回退）；错误提示卡片圆角与间距。
- Android 端新增操作：删除仓库、删除文件（生成提交）、编辑 Issue/PR 标题与正文、删除评论、删除 Gist，均带二次确认；仓库操作按钮适配窄屏等宽排列。
- 版本：Android 5.30.0（versionCode 74），桌面端 5.30.0。

## v5.29.0 新增：GitHub 软件商店

- 在码仓内新增「商店」Tab（桌面端顶栏/底栏、Android 底部五个 Tab），直接检索 GitHub 上可下载的开源软件，支持热门推荐、最近更新、安卓应用、Windows、Linux、iOS 分区和关键词搜索。
- 软件详情展示仓库信息、Topics 与 Release 列表，自动识别 `.apk/.exe/.msi/.deb/.AppImage/.ipa/压缩包` 等附件并优先展示当前平台文件；点击附件直接下载到系统下载目录。
- 桌面端修复 Release 附件点击无响应问题；Android 端使用系统 DownloadManager 下载。
- 同时修复 5.28.0/5.28.1 安卓端 chips 重复挂载导致的登录后闪退，并通过全页面 Robolectric 回归。
# 码仓 Macang · 三端原生版（Ubuntu / Windows / Android）

对标上游 [A-9420/zh-github](https://github.com/A-9420/zh-github)（码仓，全中文 GitHub 客户端，本仓库原生版 **v5.28.0**）重新实现的**原生软件**：

| 平台 | 技术栈 | 产物 | 是否内嵌网页 |
| --- | --- | --- | --- |
| Ubuntu 22.04 / 24.04 x86_64 | Rust + egui/eframe（OpenGL 自绘） | `Macang_5.28.0_amd64.deb`、`Macang_5.28.0_x86_64.AppImage` | 否，纯原生 UI |
| Windows 10/11 x64 | Rust + egui/eframe（OpenGL 自绘） | `Macang_5.28.0_windows_x64.zip`（内含 `Macang.exe`） | 否，纯原生 UI |
| Android 16/17/18（minSdk 24，compile/targetSdk 36） | Kotlin + Android Framework 视图自绘 | `Macang_5.28.0_android.apk` | 否，无 WebView / 无 AndroidX / 无 Compose |

> 三个端均是各自平台的原生软件，不是网页壳、不是 Electron/Tauri/WebView、不是 PWA，也没有在同一个软件里做"网页/原生 A/B 模式"。
> 界面统一为「澎湃 4 骨架 + Material You 动态色 / Material You 3 + M3 Expressive」：大圆角卡片（22–24dp）、M3 紫韵基线色调（可切换青绿/晴蓝/琥珀）、药丸导航与按钮；桌面端与安卓端均随包分发开源**思源黑体 Source Han Sans CN**并实际应用；安卓 12+ 支持系统动态取色开关。
> **无系统电源动作**：不包含关机、重启、睡眠、休眠、锁屏，仅提供「退出软件」（桌面：我的 → 退出软件；安卓：我的 → 退出软件，调用 finishAffinity 关闭窗口）。

---

## 一、功能总览

### 桌面版（Ubuntu / Windows 共用同一套 Rust 代码）

- **仓库**：未登录引导 → 令牌登录；登录后展示 `@你 · N 个仓库`，过滤 chips（全部 / 公开 / 私有 / 已归档）与排序（最近更新 / 星标数 / 名称）；操作分组（新建云端仓库、搜索仓库/用户/代码、我 Star 的仓库、通知）。
- **云端首页**：5 格统计（公开仓库 / 私有仓库 / 关注者 / 我的关注 / 剩余额度）、三张卡片（未读通知 / 最近访问 / 待发操作）、近 30 天活跃柱状图（提交数与公开事件数）、我的仓库 / 发现 / 账号分组行。
- **热门**：全站热门排行（`stars:>10000`，前 3 名彩色序号）、我的星标、我的仓库。
- **仓库详情**：名称/可见性徽章/简介/星标·复刻·关注·待办·主要语言、操作按钮（星标、复刻、分享、刷新）、4 格统计（待办 / 体积 / 主要语言 / 最近提交）；6 个 tab：
  - 代码：分支下拉、新建文件、目录浏览（目录优先）、面包屑、左右分栏（目录 + README 渲染，Markdown 标题/列表/引用/代码块/表格，自动剥离 README 中的原始 HTML 标签）；
  - 提交：提交列表 + 提交详情（文件级 diff 着色、+新增/−删除统计）；
  - 问题 / 合并：开启中 / 已关闭 / 全部筛选，列表（标签徽章、评论数、分支方向），详情（正文、评论、发表评论、关闭/重开、合并）；
  - 发布：Release 列表、Markdown 正文、附件下载列表；
  - 流水线：GitHub Actions 运行记录、状态徽章（成功/失败/进行中/排队中/已取消）、查看详情。
- **文件**：文件查看（文本 / 图片识别 / 二进制与超大文件提示）、编辑并提交（PUT contents）、Markdown 预览/源码切换。
- **搜索**：仓库 / 用户 / 问题（Issue/PR）/ 代码 四类；代码搜索需要令牌。
- **其他**：通知（已读/全部已读）、Gist、用户主页、命令面板 `Ctrl+K`、快捷键 `Ctrl+R` / `Ctrl+F` / `/` / `Esc`、深浅色主题、Material You 色调（紫韵/青绿/晴蓝/琥珀）/字号/密度/代码字体等外观设置、接口与网络设置（API 地址、上传地址、超时、镜像）、多账号保存与切换、令牌管理/自检、存储管理、诊断、检查更新、退出软件、关于。

### 安卓版（Kotlin 原生，自绘视图）

- 顶栏（渐变「码」Logo + 标题 + 搜索 + 深浅色切换 + ＋新建）与底部四 Tab：**仓库 / 云端 / 热门 / 我的**。
- **仓库**：未登录引导（连接步骤 + 登录按钮），登录后 `@你 · N 个仓库`、过滤（全部/公开/私有/已归档）、排序（最近更新/星标数/名称）、仓库行（首字母头像、名称、私有/已归档徽章、语言中文化、描述、更新时间、星标数）。
- **云端**：5 格账号统计、未读通知卡、最近访问（本机记录）、近 30 天活跃柱状图（自绘 `BarChartView`）、我的仓库/星标/代码片段与发现、账号分组行。
- **热门**：全站热门排行（前 3 名彩色序号）、我的星标、我的仓库。
- **仓库详情**：头信息（公开/私有/已归档徽章、简介、星标/复刻/关注/待办/语言）、星标（☆/★ 切换）、复刻、分享、刷新；6 个 tab：
  - 代码：分支切换对话框、新建文件并提交、目录浏览与面包屑、README 渲染为可读纯文本（剥离 HTML 与 Markdown 标记）、最近提交；
  - 提交：列表 + 提交详情（消息、作者时间、统计、逐文件 diff 着色、横向滚动）；
  - 问题 / 合并：状态筛选、标签徽章、新建 Issue、详情（正文、PR 统计、评论列表、发表评论、关闭/重开、合并）；
  - 发布：卡片列表（最新/预发布徽章、Markdown 正文、附件大小与下载次数，点击用系统浏览器下载）；
  - 流水线：运行记录、状态徽章、查看（系统浏览器）。
- **文件**：查看（文本可选中复制、图片/二进制提示）、编辑并提交、浏览器打开。
- **搜索**：仓库 / 用户 / 问题 / 代码；结果可点开仓库、用户主页、Issue/PR。
- **通知 / Gist / 用户主页**：通知列表与全部已读；Gist 列表与内容查看、+ 新建私密 Gist；用户资料与公开仓库列表。
- **我的**：账号卡（切换/添加账号、退出登录）、外观（浅色/深色/跟随系统、Material You 动态取色 Android 12+）、接口与网络（API 地址、上传地址、超时）、存储（最近访问、清除）、退出软件、关于（v5.28.0，澎湃 4 骨架 + M3 Expressive，思源黑体）。

### 登录方式

统一使用 **GitHub 个人访问令牌**：

1. 打开 <https://github.com/settings/tokens> → *Generate new token (classic)*；
2. 勾选 `repo`（完整仓库访问）与 `read:user`；
3. 把生成的令牌粘贴到码仓登录框。

令牌只保存在本机：桌面版在 `~/.config/macang-native/store.json`（Windows 为 `%APPDATA%\macang-native\store.json`）；安卓版在应用私有 `SharedPreferences`（`macang`）。

---

## 二、真实运行截图（Ubuntu 22.04，Xvfb 实跑，桌面版）

> 说明：以下均为启动最终 release 二进制后逐页操作并用 `import` 抓取的真实窗口截图（1240×880），未做任何后期合成。
> **安卓端未能实机截图**：本次构建环境为无 KVM 的云端 Linux（无 Android 模拟器镜像、无 adb 设备、无法安装 APK 到真机），因此只完成了离线编译、签名校验（`apksigner verify`）与 `aapt2 dump badging` 校验；安卓端界面按上表功能实现，截图需在真机/模拟器安装后补拍。

### v5.28.0 重做后真实截图（澎湃 4 骨架 + M3 Expressive）

| 浅色首页（药丸导航 + 大圆角） | 我的 / Material You 色调 |
| --- | --- |
| ![v5.28 浅色首页](docs/screenshots/18_v528_home_light.png) | ![v5.28 我的](docs/screenshots/19_v528_me_m3.png) |

| 退出软件入口（无任何系统电源动作） | 深色主题 |
| --- | --- |
| ![v5.28 退出软件](docs/screenshots/20_v528_me_exit.png) | ![v5.28 深色](docs/screenshots/21_v528_home_dark.png) |

### 功能页面截图（v5.27.0 基线，功能逻辑未变；外观已在 v5.28.0 升级）

| 未登录首页 | 登录弹窗（令牌） |
| --- | --- |
| ![未登录首页](docs/screenshots/01_home_login.png) | ![登录弹窗](docs/screenshots/02_login_modal.png) |

| 仓库首页（已登录 60 个仓库） | 云端首页（统计 + 近 30 天活跃） |
| --- | --- |
| ![仓库首页](docs/screenshots/03_home_logged.png) | ![云端首页](docs/screenshots/04_cloud.png) |

| 全站热门排行 | 我的 / 设置 |
| --- | --- |
| ![热门](docs/screenshots/05_hot.png) | ![我的](docs/screenshots/06_me.png) |

| 仓库代码页（目录 + README） | 命令面板 Ctrl+K |
| --- | --- |
| ![仓库代码页](docs/screenshots/07_repo_code.png) | ![命令面板](docs/screenshots/08_command_palette.png) |

| 搜索页 | 搜索结果（真实数据） |
| --- | --- |
| ![搜索页](docs/screenshots/09_search.png) | ![搜索结果](docs/screenshots/10_search_result.png) |

| 开源仓库 README 渲染（rustdesk） | 深色主题 |
| --- | --- |
| ![rustdesk](docs/screenshots/11_repo_rustdesk.png) | ![深色](docs/screenshots/12_dark_repo.png) |

| 提交列表 | 问题列表 |
| --- | --- |
| ![提交列表](docs/screenshots/13_commits.png) | ![问题列表](docs/screenshots/14_issues.png) |

| 合并请求列表 | 发布版本 |
| --- | --- |
| ![合并请求](docs/screenshots/15_pulls.png) | ![发布版本](docs/screenshots/16_releases.png) |

| 流水线（Actions） |
| --- |
| ![流水线](docs/screenshots/17_actions.png) |

---

## 三、安装与运行

### Ubuntu 22.04 / 24.04（.deb 或 AppImage）

```bash
sudo apt install ./Macang_5.28.0_amd64.deb
# 或直接：sudo dpkg -i Macang_5.28.0_amd64.deb && sudo apt -f install
macang-desktop          # 命令行启动
# 或在应用菜单里搜索「码仓」

# AppImage（免安装）
chmod +x Macang_5.28.0_x86_64.AppImage
./Macang_5.28.0_x86_64.AppImage
```

- 依赖：`libc6 (>= 2.34) libgcc-s1 libssl3 libgl1 libegl1 libx11-6 libxcursor1 libxrandr2 libxi6 libxkbcommon0 libxkbcommon-x11-0 libglib2.0-0 xdg-utils`
- 卸载：`sudo apt remove macang-desktop`
- 配置文件：`~/.config/macang-native/store.json`（可用环境变量 `MACANG_CONFIG_DIR` 覆盖目录，便于多配置测试）。

### Windows 10/11 x64（zip）

1. 解压 `Macang_5.28.0_windows_x64.zip` 到任意目录（例如 `D:\Linux系统软件\码仓\`）；
2. 双击 `Macang.exe` 运行（便携版，单文件，无需安装）；
3. 配置文件保存在 `%APPDATA%\macang-native\store.json`。

> Windows exe 由 GitHub Actions `windows-latest` 使用同一套 Rust 源码执行 `cargo build --release` 交叉环境原生编译得到，产物随本仓库 Release 一起发布。

### Android 7.0+（APK）

```bash
adb install -r Macang_5.28.0_android.apk
```

- 包名 `com.macang.client`，versionCode `71`，versionName `5.28.0`，minSdk 24 / compileSdk 36 / targetSdk 36（覆盖 Android 16/17/18），使用 `android/keystore/macang.jks` 签名；APK 内随包打包 `assets/fonts/SourceHanSansCN-{Regular,Bold}.otf` 并实际用于全部文本控件。
- 只申请 `INTERNET` 与 `ACCESS_NETWORK_STATE` 权限；不包含 WebView、AndroidX、Compose、任何第三方 SDK。

---

## 四、从源码构建

### 桌面版（Ubuntu 22.04 / Windows 通用）

```bash
# 需要 Rust stable（rustc >= 1.75）；Ubuntu 另需 libssl-dev pkg-config
cargo build --release
./target/release/macang-desktop
```

打包：

```bash
./build_deb.sh
# 输出 dist/Macang_5.28.0_amd64.deb
./build_appimage.sh
# 输出 dist/Macang_5.28.0_x86_64.AppImage
```

Windows 版在 `windows-latest` 上执行：

```powershell
cargo build --release
# 产物 target\release\macang-desktop.exe，重命名为 Macang.exe 后打包为 zip
```

工作流文件：`.github/workflows/windows.yml`（push 分支/tag 或手动 `workflow_dispatch` 触发，上传 artifact `Macang_5.28.0_windows_x64`）。

### 安卓版

```bash
# 需要 JDK 17、Android SDK（platform 34、build-tools 34.0.0）、Gradle 8.7
cd android
./gradlew assembleRelease     # 或本机使用 gradle-8.7：gradle --offline assembleRelease
# 产物 app/build/outputs/apk/release/app-release.apk
```

---

## 五、目录结构

```
macang-work/
├── Cargo.toml / Cargo.lock          # 桌面版 Rust 工程（crate: macang-desktop 5.28.0）
├── src/
│   ├── main.rs                      # 窗口入口（1240×880，app_id macang-desktop，图标 assets/icon.png）
│   ├── theme.rs                     # 码仓色板（浅/深）、思源黑体 + DejaVuSans 后备字体、egui 视觉样式
│   ├── store.rs                     # 本机配置 store.json（账号、主题、接口、最近访问等）
│   ├── api.rs                       # ureq + native-tls 的 GitHub REST 客户端与中文错误映射
│   ├── ui.rs                        # 卡片/按钮/徽章/头像/Markdown 渲染/代码高亮/diff 着色
│   ├── app.rs                       # App 状态机、View/Modal、后台请求、快捷键、命令面板
│   └── views.rs                     # 全部页面视图（仓库/云端/热门/我的/搜索/详情/弹窗）
├── assets/                          # 图标 + 思源黑体 Regular/Bold + DejaVuSans 后备字体
├── android/                         # 安卓原生版（Kotlin，包名 com.macang.client）
│   ├── app/src/main/java/com/macang/client/
│   │   ├── MainActivity.kt          # 外壳：顶栏、底部导航、页面栈、登录/新建/设置弹窗
│   │   ├── Screens.kt               # 全部页面：仓库/云端/热门/我的/仓库详情/文件/提交/Issue/PR/搜索/通知/Gist
│   │   ├── Ui.kt                    # 色板、圆角/按钮/标签工厂、Canvas 自绘矢量图标
│   │   ├── Net.kt                   # HttpURLConnection + Base64/URL 编码
│   │   ├── Api.kt                   # GitHub REST 封装 + 内存缓存 + 中文错误提示
│   │   ├── Store.kt                 # SharedPreferences 配置（账号/主题/接口/最近访问）
│   │   └── Util.kt                  # 时间/数字/字节/语言中文化、Markdown 转纯文本
│   └── keystore/macang.jks          # 发布签名（仅用于本应用）
├── build_deb.sh                     # .deb 打包脚本
├── .github/workflows/windows.yml    # Windows 原生构建工作流
├── docs/screenshots/                # 桌面版真实运行截图
├── README.md
└── LICENSE                          # MIT（上游 A-9420/zh-github 同为 MIT）
```

---

## 六、已知限制与说明

- **安卓端未实机运行截图**：构建环境无模拟器/真机，已通过离线编译与签名校验，但界面实际渲染效果需真机确认。
- **字体覆盖**：桌面版内置思源黑体 CN + DejaVuSans 后备字体，覆盖中/英/日/韩/西里尔/希腊等常见文字；README 语言列表中少数脚本（马拉雅拉姆语、孟加拉语、格鲁吉亚语等）可能显示为方框，不影响功能。
- **README 渲染**：桌面版支持 Markdown 标题/段落/列表/引用/代码块/表格，并对 README 中原始 HTML 做去标签纯文本化；安卓版统一转为可读纯文本。两者都不是浏览器级 HTML/CSS 渲染。
- **安卓端暂未内置图片查看器**：图片文件提供「在浏览器打开」查看原图；桌面版支持在文件页预览图片。
- **安卓端新建 Pull Request**：需要先在 GitHub 网页/桌面版准备分支，应用内提供跳转指引；评论、合并、关闭/重开均已支持。
- 本项目为独立重写实现，界面/文案/色值对标上游码仓（A-9420/zh-github，MIT），与原项目无官方关联。

## 七、许可

MIT License，见 [LICENSE](LICENSE)。