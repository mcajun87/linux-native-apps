# 豆包 电脑版 · Linux 原生桌面客户端 v2.2.0

用 Rust + GTK3 编写的原生 Linux 桌面软件（本地任务与界面不是网页壳，不使用 Electron / Tauri）；
界面照 Windows 端豆包桌面客户端（工作模式）布局还原。

## 已实现（全部原生）
- 无边框标题栏（拖拽移动、双击最大化、最小化/最大化/关闭），左侧豆包工作菜单、项目区、最近任务、账号菜单。
- 主区：欢迎页 6 张推荐卡、任务线程卡片、API 对话页、云端工作台说明页（含账号同步双模式入口）。
- 底部输入区：附件、工作模式、本地电脑运行、项目、技能·插件、更多、模型选择器（19 个模型、倍率、推理强度、上下文窗口）、发送/停止。
- 右侧「对话产物」面板：进度、产物列表（打开/复制路径）、技能快捷项、最近任务。
- 设置弹窗 10 页签：账号/订阅/通用/插件/外观/通知/工作模式/快捷键/数据/关于；支持搜索过滤、浅色/深色主题、开机自启、API 配置、默认输出目录、清空历史。
- 本地工作任务（真实执行，无需登录）：Word / PPT / Excel / Markdown 生成、文件夹整理（移动前必须确认）、
  Makefile/CMake/Cargo/Go/npm 项目识别与编译、终端命令（先确认后执行）；路径为本机真实路径。
- 原生 API 对话：通过原生 HTTPS（ureq + rustls，系统根证书）调用火山方舟或任意 OpenAI 兼容 /chat/completions 接口，
  API Key 只保存在本机 ~/.config/doubao-desktop/state.json。

## 账号与多端同步（2.2.0：A / B 两种模式，二选一）
官方包核查结论：豆包官网只提供 Windows / macOS；已下载的两个官方离线安装包逐层解包后（PE → zstd → TAR，约 4700 个成员）为 0 个 ELF、0 个 .so/.desktop/AppImage，全部为 Windows PE/DLL，**目前没有官方 Linux 原生包**。因此按用户确认同时提供两种模式：

- **A. 内嵌官方网页（默认推荐，轻量）**：账号菜单 →「登录豆包账号」→「A 内嵌官方网页」，或「工作台」页入口。用 WebKit2GTK 打开官方工作台（https://www.doubao.com/chat/），持久登录态，支持扫码/手机号登录。依赖 python3-gi、gir1.2-gtk-3.0、gir1.2-webkit2-4.0。
- **B. Wine 运行官方 Windows 客户端（真正的官方客户端，可选）**：账号菜单 →「登录豆包账号」→「B Wine 官方客户端」，或「工作台」页入口。窗口自动检测 Wine 与解包工具；推荐选择完整离线安装包（例如 `D:\LeStoreDownload\doubao_client_*_store_*.exe`）点「离线包一键部署」：自动扫描官方 exe `.rsrc\2052\ZIP\133` 的 zstd 流，边解压边解出完整 TAR 到独立 Wine 前缀 `~/.local/share/doubao-wine/prefix/drive_c/DoubaoOfficial`（只需系统有 zstd，不需要 7-Zip、不受官方安装器在 Wine 6 下 0xc06d007e 崩溃影响）。也可选择「运行官方安装器（.exe）」走标准安装流程。
  - 本 deb 不强制依赖 Wine；需要时安装：`sudo apt install wine64 winetricks zstd`（Arch：`sudo pacman -S wine winetricks zstd`）。
  - Wine 版本与显卡驱动差异可能影响官方 Chromium/Electron 客户端兼容性；若启动异常请改用 A 模式或升级 Wine。
- 两种模式只用于「账号与多端同步」；本地任务（Word/PPT/Excel、整理、终端等）仍由 Rust+GTK3 原生引擎在本机执行。

## 运行环境
Ubuntu 22.04 / 24.04（或 Debian 12+ 等 GTK3 桌面发行版），依赖：libgtk-3-0、python3、xdg-utils、fonts-noto-cjk、python3-gi、gir1.2-gtk-3.0、gir1.2-webkit2-4.0 | gir1.2-webkit2-4.1；
建议 zstd（B 模式离线解包）。启动：应用菜单搜索「豆包」，或终端执行 doubao-desktop。

配置目录：~/.config/doubao-desktop/state.json；默认输出：~/Documents/豆包工作任务/。
