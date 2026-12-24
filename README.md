# 豆包电脑版 · Linux 原生桌面客户端 v3.9.1（纯 Rust + GTK3，不内嵌网页）

## v3.9.1：官方账号直接对话 + 设置/登录界面重做

- **官方账号登录后直接对话，无需 API Key**：主界面「账号对话」现在直接使用官方登录会话调用豆包官方对话接口（原生 SSE 流式，不加载网页）；登录官方账号（二维码扫码 / 手机号短信验证码）后直接在输入框发消息即可，不再要求配置火山方舟 API Key，也不再跳转到「豆包驿站」。
- **API 配置降级为高级可选项**：设置 → 账号 默认只显示官方账号登录/切换账号/退出登录；第三方模型 API 收进「高级（可选）→ 第三方模型 API」，普通用户看不到也不需要填写；只有未登录官方账号且主动配置了 API Key 时才会走第三方 API。
- **设置与登录窗口视觉重做**：改用无边框统一应用内窗口（去掉系统默认蓝色标题栏），设置页采用澎湃4骨架 + Material You 3 风格：左侧圆角分组导航、单一蓝色 tonal 图标、柔和分组卡片、胶囊主按钮；官方登录窗口同样使用统一标题栏与卡片式二维码/短信验证码面板。
- **修复未登录 hero 头像缺失、输入框默认直角样式**：设置头像、API 可选输入框统一为圆角与思源黑体风格。

## v3.9.0：审计修复、真实定时任务与弹窗重做

- **修复切换页面 / 重置设置后主内容与右侧产物面板空白**：移除会触发 GTK 布局异常的 Stack 交叉淡入动画；动态重建任务内容、产物面板、会话与欢迎卡片后，沿父级链刷新尺寸分配；同时修复欢迎页环境信息未加入布局、壁纸面板启动时误展开的问题。
- **设置/提示弹窗改用独立原生 GTK `Dialog` 窗口**：修复旧版 Overlay 弹窗空白、点击穿透到主界面、输入无效的问题；设置页可正常切换导航，提示/确认弹窗可正常阅读和关闭，从设置打开提示后关闭不会把设置窗口一起关掉。
- **修复未登录假账号残留**：`Settings::default()` 不再带示例账号；未登录时清空旧账号显示字段，界面显示「未登录」，只有官方登录成功才展示账号。
- **修复「重置设置」误清官方登录**：重置偏好时保留官方 cookie / userId / 昵称 / deviceId / webId 与 API 配置，只清偏好与历史遗留假昵称。
- **启动行为修正**：只按「启动时打开」设置执行；「记忆上次」恢复上次查看的任务，不再被已删除的旧开关覆盖。
- **清理假控件与假文案**：订阅页移除只会弹 toast 的礼品卡按钮；后续消息/关联推荐视频改为停用并标注未接入；修正“本地任务使用 python-docx/pptx/openpyxl”的错误说明（实际为纯 Rust 写入 OOXML）；移除账户菜单里未实现的收藏夹入口；画布助手与未接入能力说明保持一致。
- **新增原生「定时任务」**：侧栏「定时任务」打开纯 GTK 窗口，可新建任务（任务名、提示词、`daily HH:MM` 或 `every N` 分钟）、启用/停用、立即运行、删除；应用运行期间每 15 秒检查一次，由本地 Rust 任务引擎真实执行并写入历史与产物，过期任务下次启动补跑。
- **右侧面板「图片 / 视频」**：改为扫描历史任务产物中的图片/视频文件并可直接点击打开，不再永远显示“暂无图片或视频”。

## v3.8.1：官方账号登录（二维码扫码 + 手机号短信验证码）

- **修复 v3.8.0 未登录却显示占位账号「秉烛夜游 / user_9xy…」的问题**：移除示例账号默认值；未登录时侧面账号区显示「未登录」，账号菜单首项为「登录官方账号」，只有官方登录成功后才显示官方昵称与 userId。

- 侧栏「▣ 官方账号登录」或「设置 → 账号 → 官方账号登录」打开纯 GTK 原生窗口，包含「▣ 二维码扫码登录」与「✆ 手机号验证码登录」两个页签；**不内嵌 WebView、不启动浏览器**。
- **二维码扫码**：先访问豆包站点建立匿名会话，再请求官方 `/passport/web/get_qrcode/`，把官方返回的二维码 PNG 直接渲染在本机；确认后按官方 headless 登录协议（doubao-cli 0.23.4）跟随受信重定向，并调用 `/passport/account/info/v2/` 核验账号。轮询间隔 2 秒，支持刷新二维码。
- **手机号短信验证码**：调用官方 `/passport/web/send_code/` 与 `/passport/web/sms_login/`，手机号与验证码按官方 passport 协议（逐字节 XOR 5 的十六进制编码）提交，复用同一 CSRF 会话；按官方 `retry_time` 做重发倒计时，发送与登录期间禁用按钮，避免高频请求；成功后同样核验账号并写入「豆包驿站」账号池。
- 官方错误码会如实显示（如 1206 发送频繁、1203 验证码错误/过期、2046 需要官方新设备验证等），不会伪造登录成功。
- **关于手机号+密码登录**：豆包官方账号体系目前不支持密码登录（官方登录页只有手机号验证码、扫码、抖音/飞书登录；官方帮助也说明“不支持用户名和密码登录，因而无法设置密码”）。因此本软件只实现官方真实支持的二维码与手机号验证码两种方式，不伪造密码登录接口。

## Android 4.0.0：按官方豆包手机端重构（原生 Kotlin，无 WebView）

Android 端已从旧版桌面式卡片彻底重写为**官方手机端信息架构 + Material You 3 / M3 Expressive / 澎湃4 胶囊卡片风格**，单 Activity 自定义原生 View，无 WebView、无外部依赖，保留「豆伴（第三方）」标识：

- **聊天页**：顶部菜单 / 新会话 / 会话标题与「AI 生成可能有误 注意核实」/ 搜索 / 更多；欢迎页含模式·模型·推理副标题、API Key 未配置提示、写作/编程/分析/规划四张建议卡；用户气泡、助手正文/思考中/错误红框卡、复制/重新生成/分享/朗读/点赞点踩/相关视频操作栏、「已处理 N 秒」；底部胶囊 chips（对话或工作、选择项目、权限、技能）+ 输入卡片与发送/停止圆钮，支持 `adjustResize` 键盘避让。
- **抽屉**：主对话 / 新对话 / 新工作任务 / 定时任务 / 插件·技能 / 更多（展开项目、AI创作、资料库）/ 最近会话 / 底部账号、通知与设置。
- **设置页**：官方同款分组（账号、订阅、豆包形象、声音、字号与背景、记忆、通知、归档、清缓存、隐私、帮助、官网、关于、切换账号、退出登录）+ 第三方必需的「接口与账号」（API Key、接口地址、自定义模型/接入点）。
- **工作模式与选择器**：对话 / 工作·本机切换，模型、推理强度（5 级）、权限（3 档）、项目、技能与插件、更多操作、会话菜单、搜索、长期记忆、外观（浅色/深色/跟随系统、字号、背景）、声音/TTS、接口配置等均为真实交互；云电脑、官方账号登录、订阅/支付、官方插件执行等官方专有能力明确提示第三方不提供。
- **真实可用能力**：本地持久化会话/项目/记忆/偏好；真实火山方舟或 OpenAI 兼容 `/chat/completions` 请求（Bearer Key、错误 401/402/404 中文映射、停止生成、重新生成、引导/排队/打断）；「自动」默认路由到 DeepSeek V4.1 Flash；系统 TTS 朗读；相关视频跳转抖音搜索；缓存清理/导出/归档。
- **实测**：真机（1080×2280）安装运行，逐页核验首页、抽屉/展开、设置、浅色/深色实时切换、字号切换、工作模式、模型列表（含自动）、推理强度、权限、项目创建与记忆、技能选择、API Key 弹窗、键盘避让与返回键；修复了 edge-to-edge 状态栏/手势条遮挡、Android 16 预测返回退出、深色切换背景未同步等问题。
- 产物：`dist/DoubaoNative_4.0.0_android.apk`（versionCode 4000，minSdk 24 / targetSdk 36，签名 v2；SHA-256 见 `dist/DoubaoNative_4.0.0_SHA256SUMS.txt`），使用说明见 `dist/DoubaoNative_4.0.0_USAGE.txt`。

> 说明：Android 端为历史版本；当前 Linux 桌面端已升级到 v3.9.1，支持官方二维码与手机号验证码登录、真实定时任务等。



> **v3.6.1 四端补齐**：新增 Windows 10/11（Rust eframe，`windows/`）、Android 16/17/18（原生 Kotlin，`android/`，澎湃4/胶囊风格+动态取色+思源黑体）、iPhone iOS（SwiftUI，`ios/`，工程源码需 macOS/Xcode 编译）三端原生源码与产物；iOS 未在 Linux 本地编译验证。

用 Rust + GTK3 编写的独立 Linux 桌面软件，不是网页壳（不使用 Electron / Tauri / WebView / Python），
界面照 Windows 端豆包桌面客户端（工作模式）布局还原。**网页是网页、电脑版是电脑版、官方 Windows 版（Wine）是另一个独立软件，三者分开。**

## 只有豆包账号、没有 API Key 怎么办
**直接登录豆包官方账号即可对话，不需要 API Key。** 侧栏「▣ 官方账号登录」或 设置 → 账号，支持官方二维码扫码与手机号短信验证码两种原生登录方式；登录成功后主界面「账号对话」直接使用官方账号会话原生流式请求豆包官方接口（不内嵌网页）。同时仍保留官方网页版 / 官方 Windows 版（Wine）两个独立入口，以及不需要账号和 API 的本地任务（Word/PPT/Excel/整理/终端）。第三方 API Key 只是「设置 → 账号 → 高级（可选）」里的可选能力。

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
- 主区：欢迎页 6 张推荐卡、任务线程卡片、官方账号对话页、网页版与官方客户端说明页。
- 底部输入区：附件、工作模式、本地电脑运行、项目、技能·插件、更多、模型选择器（19 个模型、倍率、推理强度、上下文窗口）、发送/停止。
- 右侧「对话产物」面板：进度、产物列表（打开/复制路径）、技能快捷项、最近任务。
- 设置弹窗 10 页签：账号/订阅/通用/插件/外观/通知/工作模式/快捷键/数据/关于；支持搜索过滤、浅色/深色主题、开机自启、API 配置、默认输出目录、清空历史。
- 画布助手：侧栏「▷ 画布助手」入口 + 独立窗口 `--canvas-gui`，账号池 / 任务队列 / 豆包·画布·弹窗·即梦四模式 / 本地插件 HTTP API（v3.3.0 新增）。
- 豆包驿站：侧栏「❖ 豆包驿站」入口 + 独立窗口 `--dock-gui`，多账号池 / 在线工作模型目录与偏好 / 额度与每日签到 / 工作模式流式对话（可见思考）/ 签名桥（官方客户端 CDP）与直连兼容 / 活动记录 / 备份导入导出（v3.4.0 新增）。
- 豆包连接：侧栏「⇄ 豆包连接」入口 + 独立窗口 `--connect-gui`，本地 OpenAI 兼容桥 `http://127.0.0.1:18764/v1`，复用豆包驿站登录态调用豆包模型，支持流式 SSE / 工具调用 / 会话复用 / 标题本地回答 / 单飞队列 / 在线测试（v3.5.0 新增）。
- 签到中心：侧栏「✓ 签到中心」入口 + 独立窗口 `--checkin-gui`，按 dsh-checkin-all 1.5.12 语义纯 Rust 原生实现：豆包 / WPS 灵犀 / 百度 DuMate / AStudio / Qoder 国内+国际 / Trae / WorkBuddy 国内+国际 / 小浣熊 / 天翼 AI / LobsterAI / 华为 CodeArts / DIY 自定义服务，多账号独立记账 + Epic 免费游戏清单（v3.6.1 新增）。
- 小豆邀请码：侧栏「🎟 小豆邀请码」入口 + 独立窗口 `--invite-gui`，只读聚合接力豆实时看板（有效码/剩余名额/项目码池/动态）与小豆指南公开码池（复制/打开领码页）（v3.6.1 新增）。
- 界面规范：新窗口按「澎湃大标题骨架 + Material You 3 动态紫调色板 + M3 Expressive 大圆角/胶囊按钮/状态胶囊」实现，全窗口统一使用随包开源源思黑体（Source Han Sans CN）；豆包连接、豆包驿站、画布助手与主界面 CSS 也已补思源黑体字体声明（v3.6.1 起）。
- 桌面壁纸：右下角「壁纸」按钮 + 原版风格壁纸面板、Steam 创意工坊 431960 / 本地图片 / GIF / 视频 / theme.json、磨砂侧栏、轮播与恢复（v3.2.0 新增）。
- 本地电脑任务（真实执行，无需登录）：由随包安装的 Rust 二进制 `doubao-worker`（`/usr/lib/doubao-desktop/bin/doubao-worker`）执行——Word / PPT / Excel / Markdown 生成、文件夹整理（移动前必须确认）、Makefile/CMake/Cargo/Go/npm 项目识别与编译、终端命令（先确认后执行）。
- 官方账号对话：登录官方账号后直接通过官方账号会话原生直连豆包对话接口，不需要 API Key；也保留可选的第三方 API 对接（原生 HTTPS 调用火山方舟或任意 OpenAI 兼容 `/chat/completions` 接口，API Key 只保存在本机 `~/.config/doubao-desktop/state.json`）。
- 架构：Rust 主程序 + Rust 本地任务引擎，无 WebKit2GTK、无 Python、无 Electron、无内嵌网页。

## v3.6.1 新增：签到中心 + 小豆邀请码中心（纯 Rust 原生）

### 签到中心（按 AIcivilization/dsh-checkin-all 1.5.12 语义）
- 侧栏「✓ 签到中心」或 `--checkin-open` 在主程序打开；`--checkin-gui` 独立启动；数据保存在 `~/.config/doubao-desktop/checkin.json`（0600，可用 `DOUBAO_CHECKIN_DIR` 指定目录）。
- **内置 14 个提供商条目**：豆包（留空凭据即用豆包驿站当前账号，也可粘贴 Cookie）、WPS 灵犀（`wps_sid`）、百度 DuMate（含 `bce-user-info` 的 Cookie，Web+桌面端各领一次）、讯飞 AStudio（`accountId,token[,ssoSessionId]`，每日登录积分弹窗）、Qoder 国内版/国际版（PAT，北京时间 10:00 刷新轮次）、Trae（Cloud-IDE-JWT）、腾讯 WorkBuddy 国内版/国际版（access_token）、商汤小浣熊（`xhx_token`，心跳 + setting_info 激活 + points/grant 两步）、天翼 AI TeleAgent（`operationToken`，福利社活动领取）、有道 LobsterAI（accessToken，活动位/context/check_in）、华为云 CodeArts（`AK,SK[,SecurityToken]`，SDK-HMAC-SHA256 签名 + 领取 + 确认）、DIY 自定义服务（贴 JSON 定义，支持 `{{cookie}}` 替换、状态查询、成功路径判断）。
- 统一结果分类：`claimed` / `already_claimed` / `no_task` / `not_yet` / `needs_login` / `failed` / `dry-run`；逐账号独立执行，一个失败不影响其他；历史保留最近 400 条。
- Epic 每周免费游戏：调用 store-site 公共接口，按当前时间过滤正在赠送的条目并展示原价/截止时间/链接。
- 暂未内置：MiniMax Code（`~/.minimax/auth` OAuth 一次性 refresh token）与 OfficeAce（华为云 OAuth PKCE + DPoP + V11-HMAC），因其需要交互式 OAuth 登录与设备码流程，本版明确不伪造支持；上游其余服务的逻辑均已逐项对齐。
- 命令行：`--checkin-providers`、`--checkin-add PROVIDER NAME CREDENTIAL`、`--checkin-remove ID`、`--checkin-list`、`--checkin-run [--account ID] [--dry-run]`、`--checkin-history [N]`、`--checkin-epic`。

### 小豆邀请码中心（聚合 Ss-miao/xiaodou-codes 与 KEithwy1030/xiaodou-invite-code）
- 侧栏「🎟 小豆邀请码」或 `--invite-open` 打开；`--invite-gui` 独立启动；`--invite-summary`、`--invite-codes [--json]` 输出实时数据。
- 实时看板：`https://jielidou.xyz/api/summary.json`，展示实时有效码、剩余名额、累计激活、已归还、归还率、小豆/MUSE/up喵三个项目码池与最近动态；失败时回退 `Ss-miao/xiaodou-codes` 仓库 `data/live.json`。
- 公开码池：`https://www.xiaodouzhinan.com/api/codes`，展示 6 位邀请码、发现/过期时间、赞踩、可能过期标记，可一键复制或打开发码页；失败时回退 `KEithwy1030/xiaodou-invite-code` 仓库 `data/codes.json`。
- 仅做只读聚合展示与复制/跳转，不自动提交或领取邀请码。
- 界面采用 Material You 暖橙/粉紫动态调色板、26px 大圆角卡片、胶囊按钮、大号 KPI 数据卡、状态胶囊、渐变头部与思源黑体。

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

## v3.4.0 新增：豆包驿站（按 Jensen0925/dsh-doubao-dock 0.11.0 语义原生实现）

上游是 TypeScript/Node 的 DeepSeek Harness 插件（独立 Chrome 资料目录登录采 Cookie + CDP 签名桥 + 工作模式 API 客户端）；本软件以纯 Rust + GTK3 原生并入主程序，**不内嵌网页、不使用 Node/Python**。侧栏新增「❖ 豆包驿站」入口，也可单独运行 `doubao-desktop --dock-gui`。

- **账号池**：独立 Chromium 登录窗口自动采集 Cookie（必须含 `sessionid`）、请求身份 query（`aid` + `device_id` 等稳定参数，忽略带 token/secret 的字段）、UA、`sec-ch-ua`、referer；调用身份接口核验 userId/昵称；同一 userId 再次登录更新原会话。支持多账号、切换当前账号、检查账号、刷新额度、删除、上游 `dsh-doubao-dock.accounts` version 1 备份导出/导入（含明文 Cookie，文件权限 0600，UI 明确提示妥善保管）。
- **在线工作模型目录**：调用 `/alice/slot/action_bar_v3/brief_list`，仅保留 `default_mode=3` 或名称以「工作任务」开头的模型，过滤下线模型与 `id=4`，解析思考档位（低/中/高）和徽标；出现 Seedream/生图模型时附加 `image-gen` 别名。模型偏好（启用 / 图片 / 思考能力 / 默认档位）按账号保存；CLI 与默认网络请求兼容上游 `model_item_key` 规则（`[A-Za-z0-9][\w-]{0,199}`）。
- **额度与签到**：解析 `/alice/commerce/sale/subscription/quota/summary/` 的 5 小时 / 每周 / 活动赠送 / 套餐积分窗口与套餐名，统计可用积分与 7 天内到期积分；每日签到走 `pc_incentive_task_mvp_v3`（`daily_signin`）活动查询与领取，领取后再次回查确认，奖励发放失败（`reward_status=4`）标记 `failed` 且不计成功；支持手动一键签到全部账号与北京时间 09:00 后后台自动签到（每分钟检查，全部账号处理成功才写当天已执行日期）。
- **工作模式对话（可见思考）**：按上游语义构造 `/chat/completion` 请求体（`option.need_deep_think=10001`、`model_config`、`conversation_init_ext`、`client_meta` 会话游标、`ext.agent_mode='1'`）；解析 SSE（`SSE_ACK` / `STREAM_CHUNK` / `CHUNK_DELTA` / `STREAM_MSG_NOTIFY` / `SSE_REPLY_END`），区分 `block_type=10040` 思考根与 10000 文本块，过滤占位标题并抑制思考标题回显，思考过程与正文分栏实时显示；保存会话游标（`conversation_id` / `section_id` / `message_index`）实现续聊，「新对话」清除游标；支持 `--dock-chat` 命令行流式输出（思考输出到 stderr）与 `--dock-test-model` 模型测试。
- **风险与错误分类**：业务码 0/200 成功；`710022004` 且 `extra.decision.type=verify` 细分为 `RISK_CHALLENGE` / `REQUEST_RATE_LIMITED` / `REQUEST_RESTRICTED`；`710012001` 登录失效、`710010702` 工作运行时不可用、`710020202` 参数拒绝；提示含「涉嫌违反 / 内容审核 / 使用规范」→ `CONTENT_REFUSED`，含「额度 / 积分不足」→ `QUOTA_EXHAUSTED`；限流冷却 10/30/120 秒递进并记录在账号上，每条错误附中文处理建议并写入活动记录（最多 200 条）。
- **签名桥（CDP）与传输模式**：`bridge.rs` 用纯 Rust WebSocket 实现 CDP 客户端，诊断 9222 端口状态（ready / client-not-running / debug-port-off / port-foreign / probe-failed），连接官方客户端豆包页面，通过页面上下文 `fetch` 发起 JSON 与流式请求（`Runtime.addBinding` 推送流分片），核验页面身份与预期账号一致；支持 `auto`（默认：探测到可用签名桥即走桥，否则直连兼容）、`bridge`（严格签名桥，不回退直连）、`direct`（仅直连）。
- **界面**：侧栏「❖ 豆包驿站」原生 GTK3 窗口，6 个标签页——账号（添加账号 / 浏览器登录 / 检查 / 刷新额度 / 删除 / 导出导入备份）、模型（同步目录、启用/图片/思考/档位偏好、测试模型）、对话（账号与模型选择、思考档位/深度思考开关、新对话、思考与正文分栏实时流式显示）、签到（一键签到全部、只读查询、自动签到开关、逐账号查询/立即签到）、记录（活动记录）、传输（模式/端口/签名桥诊断）。
- **CLI**：`--dock-help`、`--dock-open`、`--dock-gui`、`--dock-list`、`--dock-login NAME`、`--dock-add-account NAME --cookie C --query Q [--ua U] [--sec-chua S]`、`--dock-remove-account ID`、`--dock-select ID`、`--dock-check [--account ID]`、`--dock-models [--sync] [--account ID]`、`--dock-checkin --all|--account ID`、`--dock-chat PROMPT [--account ID --model ID --effort 5 --no-thinking --new]`、`--dock-test-model ID [--capability text|reasoning]`、`--dock-set-route auto|bridge|direct [--bridge-port --base-url]`、`--dock-export-backup PATH`、`--dock-import-backup PATH`、`--dock-status`。
- **数据位置**：`~/.config/doubao-desktop/dock.json`（可用 `DOUBAO_DOCK_DIR` 覆盖），0600 权限，写入采用临时文件 + 原子改名；活动记录最多 200 条，备份最多 50 账号 / 2 MiB；`dock.log` 记录日志。
- **与上游的差异（如实说明）**：① 上游所有业务请求默认强制走签名桥，本实现默认 `auto`（无官方客户端环境可直连兼容），严格模式可选 `bridge`；② 上游账号备份用 AES-GCM / DPAPI 密封，本实现按上游明文备份格式（0600 权限保存）；③ 尚未实现：子智能体异步任务流（`/chat/async/chunk_stream`）、图片上传与视觉输入、Seedream 生图、项目绑定/创建、本地工具交接（`doubao-tool` 围栏）、停止生成（`break_stream_msg`）、`FULL_MSG_NOTIFY` 完整消息通知、桌面官方账号联动切换（`account-menu`）与系统浏览器 Checkin 兜底；④ 模型列表/额度/签到解析按上游 0.11.0 协议实现，豆包上游改版后需同步更新。

> 已实测（本地 mock 豆包服务端 + 系统 Chromium 独立登录 + 9222/19222 CDP 签名桥）：浏览器登录自动采集会话与 query、会话导入核验、账号检查（额度/套餐/签到状态）、模型目录同步与偏好、每日签到查询/领取/重复领取/奖励失败分类、直连与签名桥两种模式的流式对话（思考与正文分离、续聊游标）、模型测试、备份导出导入、活动记录；GTK3 界面 6 页实机截图（账号 / 模型 / 对话 / 签到 / 记录 / 传输）。

## v3.5.0 新增：豆包连接（按 owdnys/dsh-doubao-connect 0.1.0 语义纯 Rust 原生实现）

上游是 Node/ESM 写的 DeepSeek Harness bundle：随 DSH 启动一个本地 OpenAI 兼容桥（默认 `127.0.0.1:18764`），读取 Windows 豆包客户端的 `Local State` 拿 `sessionid` / `device_id`，把请求转换成豆包私有接口 `/chat/completion` 的 SSE，并在 `cordis.patch.yml` 中把 `llm-pi-ai` 的 `doubao` provider 指向这个本地桥。**本软件把整套桥以纯 Rust 原生并入豆包电脑版**（`src/connect/`：手写 `TcpListener` HTTP/1.1 服务 + `ureq` 调上游 + `serde_json` 处理，不引入 Node/Python，不内嵌网页），既能在豆包主界面里管理，也能让 DeepSeek Harness 或其他 OpenAI 兼容客户端直接接入。侧栏新增「⇄ 豆包连接」入口，也可独立运行 `doubao-desktop --connect-gui`。

- **为什么并入豆包电脑版**：桥的会话凭据本来就来自豆包客户端/豆包驿站账号，豆包电脑版已有账号池（Cookie、query 中 `device_id`、会话游标），放在豆包里其他客户端都能复用；如果只并入 DeepSeek Harness，则仍要另带一份桥和凭据读取逻辑。
- **接口**：`GET /health`、`GET /v1/models`（也接受 `/models`）、`POST /v1/chat/completions`（也接受 `/chat/completions`），支持 stream 与非 stream、`tools` / `tool_calls`、`stream_options.include_usage`、CORS 与 `OPTIONS` 预检。API Key 任意（如 `doubao-local`）。
- **凭据顺序**：环境变量 `DOUBAO_SESSIONID`（可配 `DOUBAO_DEVICE_ID`）→「豆包驿站」当前账号（Cookie 中 `sessionid` 与 `device_id`）→ 豆包客户端 `Local State`（与上游一致读取 `aha.device.device_id`、`saman.local_storage_app_for_web.enterprise` 内的 `x-tt-multi-sids`，支持 `DOUBAO_USER_DATA` / `LOCALAPPDATA` / Linux 配置目录候选）。
- **11 个模型**（OpenAI id / 显示名 / 豆包 `model_item_key`）：`auto` 自动 `9`、`doubao-2-1-lite` 豆包 2.1 Lite `seed-lite-7b`、`doubao-2-1-pro` 豆包 2.1 Pro `5`、`deepseek-v4-1-flash` DeepSeek V4.1 Flash `person-deepseek-v4-1-flash-261017`、`glm-5-4` GLM 5.4 `person-glm-5-4`、`qwen4-max` Qwen 4 Max `person-qwen4-max`、`kimi-k3-1-pro` Kimi K3.1 Pro `person-kimi-k3-1-pro-261111`、`kimi-k3-1-pro-highspeed` Kimi K3.1 Pro 高速 `person-kimi-k3-1-pro-highspeed-261111`、`kimi-k3` Kimi K3 `person-kimi-k3-261111`、`glm-5-3` GLM 5.3 `person-glm-5-3-261111`、`glm-5-3-flash` GLM 5.3 Flash `person-glm-5-3-flash-261111`。请求自动带 `conversation_init_ext.model_item_key`，默认 `reasoning_effort=5`、`mode_id=3`。
- **上游请求语义**：固定 `https://www.doubao.com`、`bot_id=7338286299411103781`、Windows 豆包 UA 与 25 项 PC 客户端 query；`option.agent_mode` 默认 0（普通对话，`DOUBAO_AGENT_MODE=1` 可切工作 Agent），`need_create_conversation` 仅新会话为 true，`sse_recv_event_options.support_chunk_delta=true`、`support_lazy_fetch_stream=true`；`SSE_ACK` 取 `conversation_id` / `section_id`，`CHUNK_DELTA`、`STREAM_CHUNK`（仅 `patch_object=1` 且 `block_type=10000`、`parent_id` 为空）、`STREAM_MSG_NOTIFY` 取正文，`SSE_REPLY_END` 结束。
- **会话复用**：按 `messages` 前缀 SHA-256（上游用 SHA-1，仅需内部一致）记录最多 80 条会话状态（`conversation_id` / `section_id` / `local_conversation_id` / `sent_count`）；前缀命中且末尾有真实新消息时只发新增部分并 `create=false`，跳过开头的 assistant 消息，续轮工具提示只列工具名；否则新开豆包会话。
- **请求整形（与上游一致）**：默认 `DOUBAO_SYSTEM_MODE=drop` 不转发 system/developer 与含 `<system-reminder>` 的 user 消息（避免破甲/渗透提示触发豆包审核拒答），`keep` 才保留（system 截 6000 字、reminder 截 4000 字）；assistant 的 `tool_calls` 还原成 `<tool_call>{"name":...,"arguments":...}</tool_call>`；工具结果加 `【工具结果 名称】` 并每条截 1600 字；有工具时注入工具说明与 `<tool_call>` 协议（最多 8 个属性），并附加“有工具直接调用不要推脱”提醒；过滤 `tools` 存在时无 `tool_calls` 的“无法读取/没有权限”推脱回合；按 `DOUBAO_CONNECT_MAX_CHARS`（默认 20000，最小保留 4000）从末尾截断较早对话。
- **工具调用**：解析正文中的 `<tool_call>{...}</tool_call>` 转为 OpenAI `tool_calls`（`id=call_<序号>_<8位>`, `arguments` 序列化为 JSON 字符串），`finish_reason=tool_calls` 并从正文移除标签；无工具时保持流式 token 输出，有工具时收齐后输出（流式下发 tool_calls delta）。
- **标题请求本地处理**：识别 DSH 的 `Generate the session title from this JSON array of human messages:` 与 `Update the session title from this JSON object:`，取最后一条 human 文本或 `currentTitle`，去引号/空白、超 24 字加 `…`、空则「新对话」，直接本地返回 OpenAI 响应，不请求豆包。
- **稳定性与错误分类**：全局单飞互斥，同一时刻只发一个豆包上游请求；空回复按 2s、5s 重试两次，工具结果后续轮追加“请直接根据工具结果用文字回答，不要再调用工具”，仍为空则流式返回 429 `upstream_empty`（带 `Retry-After: 20`）/ 非流式返回兜底提示；内容审核命中（涉嫌违反/使用规范/内容违规/content policy）且未发送 200 头时返回 400 `content_blocked`；上游 401/403→`session_dead`(401)、402→`hard_credit`(402)、429→`soft_rate`(429)、5xx→`server`、其他→`client`（502）。
- **界面**：黑蓝暗色原生 GTK3 窗口——运行状态与 Base URL、复制 DSH 配置、监听端口、启动/停止/重启、登录态来源、最后错误、11 模型表、接入说明、模型选择与提示词在线测试（经本地 `/v1/chat/completions`，显示回复或 tool_calls）。
- **CLI**：`--connect-help`、`--connect-open`、`--connect-gui`、`--connect-serve [--port N]`、`--connect-status [--port N]`、`--connect-models`、`--connect-chat PROMPT [--model ID] [--stream] [--port N]`。
- **环境变量**：`DOUBAO_CONNECT_PORT`（默认 18764）、`DOUBAO_CONNECT_AUTOSTART=0` 关闭随主程序自动启动、`DOUBAO_SESSIONID` / `DOUBAO_DEVICE_ID`、`DOUBAO_USER_DATA`、`DOUBAO_SYSTEM_MODE=drop|keep`、`DOUBAO_CONNECT_MAX_CHARS`、`DOUBAO_AGENT_MODE`、`DOUBAO_THINK=1`（对全部模型强制开深度思考）、`DOUBAO_CONNECT_BASE_URL`（调试/自建代理）、`DOUBAO_CONNECT_LOG`（默认 `~/.config/doubao-desktop/connect.log`）。
- **与上游的差异（如实说明）**：① 凭据优先复用豆包驿站当前账号，其次才读 Local State，并支持环境变量覆盖（上游仅 Windows Local State / 环境变量）；② 上游窗口化 SSE 头部预缓冲到 24 字才提交 200 头，本实现普通无工具流式同样预缓冲 24 字防把 `<tool_call` 前缀当正文，带工具时整段收齐后再发（行为正确但首个 token 延迟更高）；③ 上游用 SHA-1 做前缀哈希、本实现用 SHA-256（只用于进程内比对，无兼容影响）；④ 仅支持文本，不支持图片/文件附件；依赖豆包私有接口与登录态，豆包改版或账号被风控时可能失效；模型回复质量、工具调用命中率受豆包内置人设与上游审核影响。

> 已实测（本地 mock 豆包 SSE 服务端，127.0.0.1:18201）：`/health`、`/v1/models`（11 个）、非流式与流式 `/v1/chat/completions`、工具调用两轮（首轮 `<tool_call>` → OpenAI `tool_calls`，次轮命中前缀复用 `conversation_id=7001` 且 `create=false`）、流式工具调用、标题本地回答（上游请求数不增加）、内容审核 400、空回复 2s+5s 重试、豆包驿站账号作为凭据来源、CLI `--connect-status/--connect-chat`、独立窗口与主界面侧栏入口实机截图（在线测试成功显示回复）。

## 三个独立软件/入口
| 名称 | 形态 | 入口 |
|---|---|---|
| 豆包电脑版（本软件） | Linux 原生 Rust + GTK3 桌面软件 | 应用菜单「豆包」/ `doubao-desktop` |
| 豆包网页版 | 独立网页，系统浏览器打开（本软件不内嵌） | 菜单「网页版」/「打开豆包网页版（浏览器）」→ `https://www.doubao.com/chat/` |
| 豆包官方 Windows 版（Wine） | 另一个独立安装包，用 Wine 运行官方 Windows 客户端 | 独立应用菜单项 / `doubao-official-wine` |

## 运行环境
Ubuntu 22.04 / 24.04（或 Debian 12+ 等 GTK3 桌面发行版）。依赖：`libgtk-3-0 | libgtk-3-0t64`、`xdg-utils`、`fonts-noto-cjk`。
建议：`ca-certificates`（HTTPS 根证书）、`ffmpeg`（视频壁纸解码）。启动：应用菜单搜索「豆包」，或终端执行 `doubao-desktop`。

配置目录：`~/.config/doubao-desktop/state.json`（主程序）；`~/.config/doubao-desktop/canvas.json`（画布助手）；`~/.config/doubao-desktop/dock.json`（豆包驿站）；`~/.config/doubao-desktop/connect.log`（豆包连接日志）；`~/.config/doubao-wallpaper/settings.json`（壁纸）；默认输出：`~/Documents/豆包工作任务/`、`~/Downloads/豆包画布助手/`。
画布助手 / 豆包驿站浏览器登录依赖：建议安装 `chromium`（或 `chromium-browser`）与 `libnotify-bin`；可通过 `DOUBAO_CHROME=/path/to/chrome` 指定浏览器。
