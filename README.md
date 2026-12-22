# 豆包电脑版 · Linux 原生桌面客户端 v3.3.0（纯 Rust + GTK3，不内嵌网页）

用 Rust + GTK3 编写的独立 Linux 桌面软件，不是网页壳（不使用 Electron / Tauri / WebView / Python），
界面照 Windows 端豆包桌面客户端（工作模式）布局还原。**网页是网页、电脑版是电脑版、官方 Windows 版（Wine）是另一个独立软件，三者分开。**

## 只有豆包账号、没有 API Key 怎么办
豆包没有向第三方客户端提供「用豆包账号直接调用云端模型」的公开接口；本软件的原生 API 对话必须用火山方舟 API Key，不能拿豆包账号密码/扫码登录来调云端 DeepSeek。如果你只有豆包账号，请走官方入口（与本软件分开，不内嵌）：
1. **豆包官方网页版（系统浏览器，独立入口）**：点软件里的「用豆包账号打开官方网页版」，登录豆包账号 → 进入「工作」标签 → 模型选择里选 DeepSeek V4.1 Flash / Pro。官方独立入口 `doubao-web` 只负责打开 `https://www.doubao.com/chat/`。
2. **豆包官方 Windows 客户端（Wine，独立软件包）**：`doubao-official-wine` 用 Wine 运行真正的官方 Windows 客户端，登录豆包账号即用官方客户端内置的 DeepSeek（需系统安装 Wine 与官方安装包，兼容性取决于 Wine）。
3. **本软件的本地任务**（Word/PPT/Excel/整理/终端）不需要账号也不需要 API，离线可用。

## v3.1.1 重点：真正调用豆包平台（火山方舟）的 DeepSeek

模型选择器不再只是界面显示，选中的模型会**自动绑定火山方舟官方 Model ID** 并真实写入 `/chat/completions` 请求：

| 界面模型 | 火山方舟实际请求 Model ID |
|---|---|
| DeepSeek V4.1 Flash（默认） | `deepseek-v4-1-flash-261214` |
| DeepSeek V4 Pro | `deepseek-v4-pro-ga-260813` |
| 豆包 2.2 Turbo | `doubao-seed-2-2-turbo-261215` |
| 豆包 2.1 Pro | `doubao-seed-2-1-pro-260915` |
| 豆包 2.1 Lite | `doubao-seed-2-1-lite-260915` |
| GLM 5.4 | `glm-5-4-261123` |
| GLM 5.3 Flash | `glm-5-3-flash-260828` |
| Kimi K3.1 Pro / 高速 | `kimi-k3-1-pro-261024` |

- 也支持手动填写火山方舟推理接入点 `ep-…`，或改 API 地址接其他 OpenAI 兼容服务（此时沿用自定义模型名）。
- 原生 HTTPS 使用 `ureq + rustls + rustls-platform-verifier`，信任系统证书（Ubuntu 下 `ca-certificates` 的根证书），不再因 webpki 内置根证书缺少而报 `UnknownIssuer`。
- 设置 → 账号：新增「测试连接并验证模型」按钮，发送最小验证请求，弹窗显示「请求模型 / 服务端实际返回模型 / 模型核对 / 耗时 / Token 用量 / 回复」；聊天回复末尾也会标注服务端实际响应模型。
- 命令行：
  - `doubao-desktop --check-api`：读取配置真实请求一次，打印实际请求模型与服务端返回模型（成功退出码 0，失败 2）。
  - `doubao-desktop --list-models`：列出界面模型与对应 Model ID。
  - `doubao-desktop --version`。

已实测：
- 请求 `https://ark.cn-beijing.volces.com/api/v3/chat/completions` → 真实到达火山方舟并返回标准 `HTTP 401 AuthenticationError`（证明域名/TLS/错误解析正常；配置真实 API Key 后即可对话）。
- 使用本地 OpenAI 兼容模拟服务端到端验证：请求体 `model` 为 `deepseek-v4-1-flash-261214`，界面「测试连接并验证模型」显示「连接成功 / 服务端返回模型 deepseek-v4-1-flash-261214 / 模型核对：一致」。

> 要真正拿到模型回复，需要你自己的火山方舟 API Key：登录火山方舟控制台 → API Key 管理创建 → 在模型广场开通对应模型（如 DeepSeek-V4.1-Flash）→ 粘贴到 设置 → 账号 → API Key。本软件不会内置或伪造任何密钥。

## 已实现（全部原生）
- 无边框标题栏、左侧豆包工作菜单、项目区、最近任务、账号菜单。
- 主区：欢迎页 6 张推荐卡、任务线程卡片、API 对话页、网页版与官方客户端说明页。
- 底部输入区：附件、工作模式、本地电脑运行、项目、技能·插件、更多、模型选择器（19 个模型、倍率、推理强度、上下文窗口）、发送/停止。
- 右侧「对话产物」面板：进度、产物列表（打开/复制路径）、技能快捷项、最近任务。
- 设置弹窗 10 页签：账号/订阅/通用/插件/外观/通知/工作模式/快捷键/数据/关于；支持搜索过滤、浅色/深色主题、开机自启、API 配置、默认输出目录、清空历史。
- 画布助手：侧栏「▷ 画布助手」入口 + 独立窗口 `--canvas-gui`，账号池 / 任务队列 / 豆包·画布·弹窗·即梦四模式 / 本地插件 HTTP API（v3.3.0 新增）。
- 桌面壁纸：右下角「壁纸」按钮 + 原版风格壁纸面板、Steam 创意工坊 431960 / 本地图片 / GIF / 视频 / theme.json、磨砂侧栏、轮播与恢复（v3.2.0 新增）。
- 本地电脑任务（真实执行，无需登录）：由随包安装的 Rust 二进制 `doubao-worker`（`/usr/lib/doubao-desktop/bin/doubao-worker`）执行——Word / PPT / Excel / Markdown 生成、文件夹整理（移动前必须确认）、Makefile/CMake/Cargo/Go/npm 项目识别与编译、终端命令（先确认后执行）。
- 原生 API 对话：通过原生 HTTPS 调用火山方舟或任意 OpenAI 兼容 `/chat/completions` 接口；API Key 只保存在本机 `~/.config/doubao-desktop/state.json`。
- 架构：Rust 主程序 + Rust 本地任务引擎，无 WebKit2GTK、无 Python、无 Electron、无内嵌网页。

## v3.2.0 新增：豆包桌面壁纸（按 baizixuan-cmd/doubao-wallpaper 源码复刻）

原项目通过 Node.js + 调试端口给 Windows 版豆包注入网页壁纸面板；本软件把同一套壁纸能力**原生实现在纯 Rust + GTK3 的豆包电脑版里**，不需要 Node.js、不需要调试端口、不内嵌网页，安装即用。主界面右下角新增红色圆角「壁纸」按钮，点开就是原版风格的 `Wallpaper · 豆包主题` 面板：

- **壁纸库**
  - 内置默认「红围巾 · 暖霞」渐变（颜色/方向/径向高光按原版 `rose` 渐变复刻）。
  - **Steam 创意工坊 431960**：自动读取 `~/.steam/steam`、`~/.local/share/Steam`、Flatpak Steam 以及 `libraryfolders.vdf` 中的额外库目录，解析 `steamapps/workshop/content/431960/*/project.json`（`title` / `type` / `file` / `preview`），每 30 秒自动复查（与原版一致）；也可用环境变量 `STEAM_PATH` 指定 Steam 根目录。
  - **本地文件**：点「＋ 本地文件」支持 JPG / JPEG / PNG / WebP / GIF / AVIF / MP4 / M4V / WebM，以及 `theme.json` 主题包（解析 `background.image`、`background.focusX/focusY`、`colors.accent`，`accent` 会同步改变面板/按钮/滑杆强调色）。
  - 顶部标签：`全部 / 视频 / 图片 / 网页 / 场景`；场景与网页壁纸只显示预览（遵循本软件纯原生、不内嵌网页的规则，不加载 iframe，也不会自创网页壳）。
- **显示与调节**
  - 三种适配：`完整显示 · 虚化填边`（默认）、`完整显示 · 避开侧栏`（主体避让左侧栏）、`铺满窗口 · 允许裁切`；沿用主题包的焦点位置 `focusX/focusY`。
  - 四个滑杆：`模糊`（0–32 px）、`暗化`（0–85%）、`侧栏阴影`（0–100%）、`玻璃`（0–100%）。
  - 左侧栏圆角 20px 磨砂玻璃（背景透明度、阴影随滑杆变化），主区域透明，输入框/卡片半透明玻璃效果；浅色/深色主题自动切换色调。
  - 视频壁纸由系统 `ffmpeg` 解码帧后原生绘制（静音循环，约 12fps，不启动播放器控件）；GIF 动图按帧延时循环播放；失焦时暂停视频、恢复焦点后重新加载，GIF 不暂停（与原版一致）。
- **轮播与恢复**
  - 勾选缩略图右上角复选框加入轮播，按勾选顺序播放；`顺序 / 随机` 切换；间隔 `1 / 5 / 10 / 30 / 60 / 120 分钟`；窗口失焦不切歌（与原版一致）。
  - `暂停 / 继续` 暂停视频与轮播；`恢复官方 / 启用主题` 一键停用/恢复壁纸（停用后仍保留面板入口）。
  - 配置保存在 `~/.config/doubao-wallpaper/settings.json`（`local` 本地文件列表 + `state` 状态，与原版字段一致），重启后自动恢复上次壁纸与设置。
  - 命令行自检：`doubao-desktop --list-wallpapers` 列出扫描到的全部壁纸项目（Steam 库数量、类型、ID、标题、路径）与配置位置。
- **无 ffmpeg 时**：图片/GIF/默认渐变不受影响；视频壁纸会在加载失败时回退到内置「红围巾 · 暖霞」并在面板提示，安装 `ffmpeg` 即可播放视频壁纸（deb 已声明 `Recommends: ffmpeg`）。

> 已实测：Steam 创意工坊扫描（图片/视频/场景/网页四类 project.json）、本地 `theme.json` 主题包（accent 强调色与 focusX/focusY）、本地 JPG、GIF 动画播放、MP4 静音视频循环与失焦暂停、三种适配模式、四个滑杆、轮播队列与 1 分钟自动切换、恢复官方与重新启用、本地文件选择对话框。

## v3.3.0 新增：豆包画布助手（按 368175704-blip/doubao-release V1.4.7 语义原生实现）

上游是 PySide6/QtWebEngine + Playwright 的 Windows 工具；本软件按纯 Rust 原生规则重做，**不使用 QtWebEngine / WebView / Python / 网页壳**：
账号登录改为**系统 Chromium 独立窗口 + 每账号独立 `--user-data-dir`**，任务执行用**纯 Rust 原生 WebSocket 实现 CDP（Chrome DevTools Protocol）**驱动页面，再以原生 HTTP（ureq）下载成片。侧栏新增「▷ 画布助手」入口，也可单独运行 `doubao-desktop --canvas-gui`。

- **账号池**：平台 `doubao` / `jimeng`、分组、使用次数 `used/limit`、冷却 `cooldown_until`、启用开关、上次错误；自动轮换（按平台/分组过滤、跳过冷却/停用/达到上限/忙碌账号，rr 轮询）。账号卡片支持 登录（弹出独立 Chromium 资料目录窗口完成扫码/验证码）、标记已登录/取消登录态、重置次数、编辑、删除、重置全部次数。
- **任务队列**：模式 `chat`（豆包对话）/ `canvas`（豆包工作→云电脑→技能→创建画布→视频生成节点）/ `popup`（弹窗对话）/ `jimeng`（即梦）；模型（Seedance 2.0 Fast/Mini、即梦 Seedance 2.0 Fast VIP / 2.0 mini / 2.0 VIP / 2.5 Flash / 2.5 / 2.5 样片模式）、比例、时长、分辨率、参考图（`DOM.setFileInputFiles`）、项目/分镜；状态 `queued/running/generating/downloading/done/failed/cancelled`，实时进度、取消/重试/打开成片/删除，支持中文引号内提示词与 `nudge_text`（未生成时自动补发，默认「直接生成视频」）。
- **上游提示词与落盘语义**：豆包任务在提示词末尾追加三行「视频模型：%s。」「视频比例要求：%s。」「视频时长要求：%s。」；成片保存为 `<下载目录>/<项目>/<分镜>.mp4`（手动任务 `<task_id>.mp4`），重名自动 `-2/-3…` 去重；下载流式写 `.mp4.part` 后原子改名并校验 MP4/WebM 魔数。
- **错误分类与冷却**：`moderation` 内容审核、`quota` 额度用尽（冷却 6 小时）、`novideo` 未生成视频（冷却 30 分钟）、`login` 登录失效、`canvas`、`upload`、`send`、`composer`、`timeout`、`genfail`、`browser`、`captcha`、`exception`；每条失败任务附中文排查建议。
- **设置**：最大并发（1–50）、等待超时（60–7200 秒）、未生成时自动回复内容、默认模型/比例/时长/清晰度、下载目录、即梦默认项、任务结束后桌面通知（`notify-send`）、打开数据/下载目录；暂停/继续调度（暂停会取消全部进行中与排队任务）。
- **本地插件 HTTP API（127.0.0.1:18765）**：`/api/health`、`/api/license`、`/api/state`、`/api/generate`、`/api/tasks/<id>`、`/api/tasks/{cancel,retry,delete,cancel_all,clear}`、`/api/settings`、`/api/scheduler/pause`、`/api/accounts`（增删改/打开/登录/重置次数/批量操作/清错误）、`/api/update/{check,apply}`、`/api/open`，CORS `*`，供「字字动画」插件 `video_plugin_doubao_self` 直接接入。
- **CLI**：`--canvas-help`、`--canvas-list`、`--canvas-add-account NAME [doubao|jimeng] [GROUP] [LIMIT]`、`--canvas-reset-account ID`、`--canvas-toggle-account ID`、`--canvas-add-task PROMPT [--mode --model --ratio --duration --resolution --account --group --project --shot --images ';'分隔]`、`--canvas-run`、`--canvas-serve`、`--canvas-gui`、`--canvas-open`。
- **数据位置**：`~/.config/doubao-desktop/canvas.json`（可用 `DOUBAO_CANVAS_DIR` 覆盖），日志 `canvas.log`；账号浏览器调试端口 `19400 + hash(id) % 500`。
- **与上游的差异（如实说明）**：① Linux 原生版「任务结束后自动关机」改为桌面通知，不执行 `poweroff`；② 未实现上游的视频去水印/裁剪后处理；③ 豆包/画布的 DOM 选择器与即梦页面的模型/比例/时长点选基于上游脚本与页面结构尽力匹配，官方页面改版后可能需要更新选择器；④ 需要本机已安装 Chromium（或 `chromium-browser` / `google-chrome`，也可用环境变量 `DOUBAO_CHROME` 指定），deb 已将其列为 `Suggests`。

> 已实测（mock 页面 + 本地插件接口）：chat / needsconfirm（8 秒后自动 nudge）/ canvas / jimeng 四模式全流程出片与重名去重；`quota` 失败并冷却 360 分钟、`moderation`、`login` 错误分类；双账号并发轮换同时派发；`--canvas-serve` 的 `/api/health`、`/api/settings`、`/api/generate` → 轮询 `done` 落盘；GTK 主界面、新建任务、设置、添加账号对话框实机截图。

## 三个独立软件/入口
| 名称 | 形态 | 入口 |
|---|---|---|
| 豆包电脑版（本软件） | Linux 原生 Rust + GTK3 桌面软件 | 应用菜单「豆包」/ `doubao-desktop` |
| 豆包网页版 | 独立网页，系统浏览器打开（本软件不内嵌） | 菜单「网页版」/「打开豆包网页版（浏览器）」→ `https://www.doubao.com/chat/` |
| 豆包官方 Windows 版（Wine） | 另一个独立安装包，用 Wine 运行官方 Windows 客户端 | 独立应用菜单项 / `doubao-official-wine` |

## 运行环境
Ubuntu 22.04 / 24.04（或 Debian 12+ 等 GTK3 桌面发行版）。依赖：`libgtk-3-0 | libgtk-3-0t64`、`xdg-utils`、`fonts-noto-cjk`。
建议：`ca-certificates`（HTTPS 根证书）、`ffmpeg`（视频壁纸解码）。启动：应用菜单搜索「豆包」，或终端执行 `doubao-desktop`。

配置目录：`~/.config/doubao-desktop/state.json`（主程序）；`~/.config/doubao-desktop/canvas.json`（画布助手）；`~/.config/doubao-wallpaper/settings.json`（壁纸）；默认输出：`~/Documents/豆包工作任务/`、`~/Downloads/豆包画布助手/`。
画布助手依赖：建议安装 `chromium`（或 `chromium-browser`）与 `libnotify-bin`；可通过 `DOUBAO_CHROME=/path/to/chrome` 指定浏览器。
