# 码仓商店 Macang Store v5.29.0 · GitHub 软件商店原生多端版

参考 [komi-store/komi-store](https://github.com/komi-store/komi-store) 的「从 GitHub Releases 发现与下载软件」理念，按本仓库统一标准重做的原生软件商店：**纯原生实现，不使用 WebView / Electron / Tauri / Flutter / React Native / Python**。

## 多系统适配

| 平台 | 实现 | 产物 |
|---|---|---|
| Ubuntu 22.04 / 24.04 x86_64 | Rust + egui/eframe（OpenGL 原生绘制） | `MacangStore_5.29.0_amd64.deb`、`MacangStore_5.29.0_x86_64.AppImage` |
| Windows 10 / 11 x64 | Rust + egui/eframe（OpenGL 原生绘制） | `MacangStore_5.29.0_windows_x64.zip`（内含 `Macang.exe`） |
| Android 16 / 17 / 18 | Kotlin + Android Framework 原生视图（minSdk 24，targetSdk 36） | `MacangStore_5.29.0_android.apk` |
| 苹果 iPhone iOS | 原生 SwiftUI 工程（需 macOS/Xcode 构建与真机/模拟器实测，当前 Linux 环境无法本机编译与截图） | 源码工程 `ios/`（待在 macOS 环境补齐构建产物） |

## 功能

- **GitHub 软件发现**：热门推荐（`topic:desktop-app` 高星项目）、最近更新、安卓应用（`topic:android-app`）、Windows（`topic:windows-app`）、Linux（`topic:linux-app`）、iOS（`topic:ios-app`）。
- **关键词搜索**：按软件名、描述、README 或 `owner/repo` 检索，也可以直接登录 GitHub 获取更高 API 配额。
- **软件详情**：仓库简介、Stars/Forks、语言、Topics、Release 列表与更新说明。
- **附件识别与下载**：自动识别 `.apk/.aab/.exe/.msi/.deb/.rpm/.AppImage/.ipa/.dmg/.zip/.7z/.tar.gz` 等附件，桌面端优先标注当前系统文件，Android 端优先排序 APK，点击即可下载到系统下载目录。
- **登录与个性化**：可选填写 GitHub 访问令牌（仅保存在本机，用于提高限流额度）；浅色/深色主题、Material You 动态取色（Android 12+）、随包分发开源思源黑体 CN。
- **只保留退出软件**：不含关机/重启/睡眠/休眠/锁屏等系统电源动作。

## 当前验证

- Ubuntu 桌面端：Xvfb 实机启动、商店列表/详情实机截图（`docs/screenshots/01_store_light.png`）。
- Android：Release APK 已编译签名，商店列表/详情/下载逻辑通过 Robolectric 全页面回归；真机当前未连接，未做实机截图。
- Windows：由 GitHub Actions `windows-latest` 构建原生 zip，本地 Linux 无法图形实测，如实标注。
- iOS：当前环境无 Xcode/macOS，尚未产出可验证 IPA 与截图；需补 macOS runner 构建与实测后才能闭环。
