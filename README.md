# DeepSeek Harness Desktop · Linux 原生版 v7.0.1

纯 **Rust + GTK3** 原生桌面客户端（`deepseek-harness-native`）。不是 Electron/Tauri 壳，不内嵌 WebView/WebKit，不含 Python；内置浏览器为纯 Rust 原生文字视图，仅在用户主动打开时使用，需要完整网页交互时可调用系统浏览器外部打开。

## v7.0.1：复查修复（网络与工具审批实测）

- **修复 TLS 根证书**：所有 ureq 客户端改用系统平台验证（`RootCerts::PlatformVerifier`），修复 `web_search` / `fetch_url` 报 `invalid peer certificate: UnknownIssuer` 的问题；在带系统证书代理或企业网络环境同样可用。
- **修复中文网页导致崩溃的 UTF-8 越界**：重写 `strip_html` 与 `url_decode`，按 UTF-8 字符边界扫描，不再对中文字节做 `as char` 强转或非字符边界切片；实测搜索中文结果与读取含中文页面不再 panic。
- **工具审批已实测**：实机弹窗点击「Yes」后 `write_file` 成功写入、`run_command` 成功执行；点击「No」时明确返回「用户拒绝了命令执行」。
- **定时任务已实测**：后台调度器在应用运行期间到点自动新建会话并执行任务，且正确写回 `last_run`。

## v7.0.0：对照官方 DeepSeek Harness 44.11.5 补齐 P0 执行层

- **官方 DeepSeek 账号 OAuth + PKCE 登录**：设置页新增「DeepSeek 官方账号」卡片，调用官方 `auth_init` / `auth_exchange`，在系统浏览器完成授权、本机回环 `127.0.0.1` 接收回调；令牌仅保存在本机 0600 权限的 `config.json`；登录后自动拉取 `/models` 并写入模型菜单，退出登录会调用官方 `/users/logout` 并清除令牌。与 Android 6.19+ 的账号实现一致。
- **官方账号 Anthropic Messages 流式对话**：已登录且选择账号模型时，携带 `x-dsh-auth-token` / `x-client-platform: web` / `x-client-version: 0.4.0-alpha.1` 请求 `https://api.deepseek.com/anthropic/v1/messages`；支持 SSE `thinking / text / tool_use / tool_result` 增量显示，不再需要 API Key。API Key + OpenAI 兼容 `/chat/completions` 保持为可选备用，并同样升级为流式。
- **真实工具循环（最多 8 轮）**：`list_dir`、`read_file`、`write_file`、`run_command`（45 秒超时）、`web_search`、`fetch_url`、`save_memory` 全部真实执行；文件读写强制限制在工作区内；`write_file` / `run_command` 在「审批执行」权限下弹出 GTK 原生确认框；工具调用与结果实时显示在消息的「工具调用」区域。
- **权限/模式不再是纯提示词**：权限改为「审批执行 / 只读 / 完全权限」三档真实策略（只读会拒绝写入/命令/联网/记忆工具，审批执行会弹窗），默认改为「审批执行」；规划/专家模式仍作用于系统提示，但不再冒充沙箱。
- **自动化任务接入真实后台调度器**：应用运行期间每 20 秒检查启用的任务，「每天 HH:MM」「每小时」到点自动在新会话运行，手动运行保留。
- **插件/技能标注外部运行时**：dsh-agent 与插件安装明确标为「外部运行时」，一键安装脚本升级为官方 `@deepseek-ai/dsh@0.3.0-rc.5`（与 DeepSeek Harness 44.11.5 一致）。
- **仓库同步**：将 Android 6.21.24 全部源码（含 `dsh_bundle.zip`、`DshRuntime.kt`、`Charts.kt`、`Glyphs.kt`、Manifest 等）纳入 `deepseek-harness-native` 分支，解决「APK 6.21.x 是新的、源码停在 6.19/6.21.6」的问题。

纯 **Rust + GTK3** 原生桌面客户端（`deepseek-harness-native`）。不是 Electron/Tauri 壳，不内嵌 WebView/WebKit，不含 Python；内置浏览器为纯 Rust 原生文字视图，仅在用户主动打开时使用，需要完整网页交互时可调用系统浏览器外部打开。

v6.1.0 在 v6.0.0 基础上补齐 Fusion 的两项子能力：**真实额度查询与额度路由**（Codex app-server `account/rateLimits/read`、Antigravity `agy usage --json`；DeepSeek 豆包 CLI 暂无可核验接口，如实标注）与**按需内置浏览器**（纯 Rust 原生轻量文字视图，默认不启用、不占主流程）。

v6.0.0 在 v5.0.0 基础上并入 **`AustinPerfect/Fusion`（Mars 0.8.3）** 的多模型协作工作台能力：原生 GTK3 界面管理本机 CLI 节点、共享上下文、并行派发、任务计划、活动日志、模型调度，并把协作结果写回当前会话。仍为纯 Rust + GTK3，不启动 Node.js 服务、不引入 WebView。

v5.0.0 依据官方仓库 **`deepseek-ai/deepseek-harness`** 的 `apps/desktop` 与 `packages/client`（`ui-sidebar`、`ui-brand-official`、`ui-chat`、`ui-conversation`、`ui-schedule`、`ui-skill`、`ui-plugin-market`、`ui-theme`）重做界面：官方浅色主题、官方品牌字标（鲸鱼 + deepseek HARNESS 字标取自 `BrandWordmark.tsx` 的 SVG 路径）、官方侧栏面板、标签页、输入框与模型显示名、官方错误码呈现。

## 调研到的 GitHub 仓库与取舍

| 仓库 | 结论 | 在本软件中的处理 |
|---|---|---|
| `AustinPerfect/Fusion`（Mars 0.8.3） | Node.js `fusion-hub` + SvelteKit 前端 + macOS Swift 壳的多模型协作工作台（GPL-3.0） | **按源码语义纯 Rust 原生并入本软件**：参考 `fusion-hub/src/{state,workers,model-options,server}.mjs` 的节点定义、`buildWorkerCommand`、共享上下文注入、并行派发、任务计划、活动日志与智能调度；v6.1.0 再按 `fusion-hub/src/{usage,codex-native}.mjs` 与 `macos/FusionBrowser.swift` 移植真实额度查询/路由与按需内置浏览器，重做为 GTK3「多模型协作」面板与 CLI；不引入 Node.js 服务或 WebView |
| `web-casa/DeepSeek-Harness-Desktop` | Tauri 2 壳 + Svelte 包装官方 Harness Web UI | **不采用壳**；按其源码接入 cordis.run 插件市场 API（搜索/详情/安装）、`dsh plugin --profile web add`、离线 `.tgz` 侧载、diagnostics 诊断导出与 `.dshpreset` 预设导出 |
| `cordis.run` | DeepSeek Harness 社区插件市场（API v1） | **直连其 API**：`GET /api/v1/plugins?q=&platform=web&limit=50`，展示插件名称/描述/★/分类/包名/版本，详情窗与安装命令 |
| `deepseek-ai/deepseek-harness`（官方 org） | 官方桌面端与 dsh CLI 的真实源码，MIT | **直接依据**：`apps/desktop` 为 Electron 外壳（`@deepseek-ai/dsh-desktop` 0.3.0-rc.4），本软件只取外观/布局/文案/配色/错误码，用纯 Rust + GTK3 重写；`dsh-agent` 模式直接调用官方 `dsh --profile headless` |
| `dsh-tauri/deepseek-harness-desktop` | Rust + Tauri，但界面仍是 Tauri/Chromium WebView 运行时 | **不采用壳**；仅参考其插件管理、档案/模型配置、主题、通知等桌面功能规划 |
| `dataelement/dsh-desktop` | Electron 壳（MIT），功能丰富 | **不采用壳**；参考其模型提供方、工作台/Office 模板、手机连接、安全模式等产品思路；「关于」页注明来源 |
| `xtekky/deepseek4free` | Python 逆向第三方私有 API / PoW | **仅协议研究参考，不内置、不依赖、不调用**；本软件只走官方 OpenAI 兼容 API 或官方 dsh CLI |
| `1sh1ro/ai-api-zhongzhuan` | 公益/低价 API 中转导航 | 仅资料；需要时用户可在「设置」自行填写兼容 Base URL 与 API Key |
| `pig-mesh/deepseek4j` | Java SDK | 不并入桌面端 |
| `OniVe/opencode-apply-patch` | 补丁应用插件 | 不并入桌面端 |
| `doxdk/deepseek-desktop` | Electron 网页包装 | 不采用 |
| `zgsfsec/DeepSeekSelfTool` | 安全工具箱 | 不并入桌面端 |
| `lessweb/deepcode-cli` | 终端 CLI | 不并入桌面端（dsh-agent 模式可继续用官方 dsh CLI） |
| `FareedKhan-dev/train-deepseek-r1` | 模型训练 | 不相关 |
| `BotHarness/DeepSeekBot` | Bot 团队框架 | 不并入桌面端 |
| `Vizards/deepseek-v4-for-copilot` | VS Code 插件 | 不并入桌面端 |

## v6.1.0 新增：真实额度 + 内置浏览器

### 真实额度查询与额度路由（对照 `fusion-hub/src/usage.mjs`、`codex-native.mjs`）

- **Codex（GPT）**：启动本机 `codex app-server --listen stdio://`，完成 `initialize` / `initialized` 握手后以 JSON-RPC 调用 `account/rateLimits/read`（9.5 秒读取超时），解析主 `codex` bucket 的 5 小时 / 每周窗口、`planType`、`spendControlReached`、`ordinaryUsageAllowed` 与购买积分 `credits`；`rateLimitResetCredits`（重置券）不会被当作购买积分。只保留脱敏窗口与积分，不保存/展示 `accountId` 等原始账号数据。
- **Antigravity（Gemini）**：执行 `agy usage --json`（`NO_COLOR=1`，9.5 秒超时），只纳入 Gemini 分组或 `gemini-*` 桶，按窗口时长排序展示剩余百分比与重置时间。
- **DeepSeek 豆包 CLI**：上游同样未提供可核验额度接口，本端如实显示「不可用：已安装/未检测到，豆包 CLI 未提供可核验的额度」，不编造额度。
- **额度路由**：按套餐压力（`ok / low / empty / unknown`）与可用积分计算定性信号 `gpt / gemini / gpt_allowance / prefer / may_spend_credits / advice`：GPT 套餐耗尽但积分可用时仍可继续 GPT；`spending_blocked` 视为不可用；未确认余量不用于切换模型；Gemini 耗尽且 GPT 可用时建议 `codex-worker`。缓存 60 秒（任一来源失败 15 秒，且不超过最近重置/过期时间）；读取结果只作为定性建议注入派发上下文（`【Fusion 额度路由建议】`），不泄露余额数值。面板「智能检测建议」会优先选择建议模型的节点。
- **界面**：多模型协作面板新增「真实额度」卡片，三列展示 GPT / Gemini / DeepSeek 账号状态、套餐、窗口剩余百分比（绿/橙/红状态点）、已用百分比、重置时间、可用积分，以及路由信号与建议；支持「刷新真实额度」。首次进入面板自动后台读取。
- **CLI**：`--fusion-quota` 输出脱敏文本报告，`--fusion-quota --json` 输出结构化快照；`--fusion-dispatch` 派发前最多等待 1.1 秒预热额度缓存，不阻塞超时。

### 内置浏览器（按需使用，默认不启用；对照 `macos/FusionBrowser.swift`）

- 入口：**更多菜单 → 内置浏览器**，或 **应用菜单 → 内置浏览器**，或 `--browser [网址]` 启动独立窗口；主对话/协作流程不会自动打开它。
- 工具栏：后退 / 前进 / 刷新 / 地址栏 / 打开 / 用系统浏览器打开；地址补全规则与上游一致：`//` 前缀补 `https:`，无协议时 `localhost`、`127.0.0.1`、`::1`、`[::1]` 用 `http://`，其余用 `https://`；只允许 http/https、不允许带账号密码的 URL；不持久化 Cookie/缓存。
- 渲染方式：遵守本软件「纯 Rust 原生、不内嵌 WebView/WebKit」约束，使用 `ureq` 抓取（15 秒超时、2 MB 上限）并用原生 HTML→文字排版渲染标题、正文、列表和绝对化后的页面链接列表，不执行 JavaScript；复杂页面可点「用系统浏览器打开 ↗」交给 `xdg-open`。这是与 macOS WKWebView 的明确差异，不冒充完整浏览器内核。
- 加载过程异步进行，不阻塞 GTK 主线程；错误（无效 URL、非 HTTP(S)、HTTP 4xx/5xx、超时）在窗口内明确提示，不崩溃。

## v6.0.0 新增：Fusion 多模型协作

- **四个协作节点（对齐上游 `WORKER_DEFINITIONS`）**：Codex 桌面主控（`codex-orchestrator` / `gpt-6.2-sol high`）、Antigravity（`agy` / `gemini-4-neon-high`）、DeepSeek V4.1 Flash（豆包 CLI / `person-deepseek-v4-1-flash-261017`）、Codex 执行节点（`codex-worker`）。
- **本机 CLI 检测与覆盖**：自动检测 `codex` / `agy` / `doubao` 是否可用并显示真实路径；支持 `FUSION_CODEX_BIN`、`FUSION_AGY_BIN`、`FUSION_DOUBAO_BIN` 环境变量；面板内可逐节点修改命令、模型、推理档位并启停。
- **共享上下文**：`~/.config/deepseek-harness-native/fusion.json` 持久化共享笔记（`key/title/value/author/updated_at`），每次派发自动注入所有节点的提示词。
- **并行派发与结果回写**：选择多个节点后并行执行（`codex exec --json --skip-git-repo-check -m …`、`agy -p … --output-format stream-json --mode auto`、`doubao -C … --model … --output-format stream-json --permission-mode always_allow`），解析 stream-json 正文、执行命令与变更文件，结果可自动写入当前会话，按节点署名展示。
- **任务计划 / 活动日志**：每次派发生成按节点的计划项（执行中 / 已完成 / 失败 / 超时），记录最近协作、输出摘要、命令与事件流，最多保留 30 次协作与 120 条事件。
- **智能检测与策略**：支持开关智能检测与五种调度策略（极致节省 / 额度优先 / 智能均衡 / 性能优先 / 原生优先）；对翻译、改写、简短解释等轻量任务建议仅派发给 DeepSeek 节点（「智能检测建议」按钮）。
- **CLI**：
  - `--fusion-status`：查看节点可用性、共享上下文、计划与最近协作；
  - `--fusion-dispatch <任务> [--nodes antigravity,deepseek-v4-1-flash,codex-worker] [--workspace 目录] [--json]`：无界面执行一轮协作并写入 `fusion.json`；
  - `--doctor` 同步输出 Fusion 节点检测结果。
- **v6.0.0 时未并入、v6.1.0 已补齐**：真实额度查询（`account/rateLimits/read` / `agy usage --json`）与按需内置浏览器（纯 Rust 文字视图）；**仍未并入**：画布、macOS DMG 壳、Codex 原生会话历史导入、`fusion_*` MCP 工具服务。

## v5.0.0 新增（对照 web-casa 与 cordis.run 源码）
- **Cordis 插件市场**：原生 GTK 面板直接请求 `https://cordis.run/api/v1/plugins`（平台 web / 桌面通用），支持搜索、刷新、查看插件详情与原始 JSON、复制安装命令，以及执行 `dsh plugin --profile web add <包名>`（找不到 dsh 时给出明确提示）。
- **离线插件侧载**：选择 `.tgz` / `.tar.gz` / `.dshpreset` 通过 `dsh plugin --profile web add <路径>` 安装。
- **诊断与预设**：导出 `~/.config/deepseek-harness-native/diagnostics-<时间>.json`（版本/模型/工作区/已记录插件/会话统计，不含 API Key）；导出 `.dshpreset` 配置预设（不含 API Key）。
- 已安装插件记录于 `~/.config/deepseek-harness-native/plugins.json`。

## 界面结构（与官方浅色桌面端一致）

- **无装饰标题栏**：应用图标、`应用` / `编辑` 菜单（Popover）、拖拽移动、最小化 / 最大化 / 关闭。
- **左侧 264px 浅灰侧栏**（`rgb(249,250,251)`）：
  - 官方 `brand.png` 字标（由官方 `assets/brand.svg` 生成，182×24）。
  - 白色圆角 `⊕ 新会话` 按钮。
  - 六个面板：**插件** ◈ / **多模型协作** ⚡ / **自动化任务** ◷ / **上下文洞察** ▤ / **技能中枢** ✦ / **记忆系统** ◎，以及 `⊞ 更多` 菜单。
  - **工作区**：搜索（可展开会话过滤框）、过滤（跳到上下文洞察）、添加工作区（目录选择）；当前工作区置顶，树形工作区按钮 + 会话行（选中灰底、会话标题、`刚刚` / `N天`），其他工作区与未分组排在后面。
  - 底部账号行：`$USER` 圆形首字母头像，点击进入设置。
- **主区对话页**：会话标题 + `标准模式 ⌄`（标准 / 规划 / 专家）、标签页 **对话 / 轨迹 / 上下文 / 编队 / ⋯**。
  - 对话空状态：应用图标 + `有什么可以帮忙的？` + 3 个建议按钮。
  - 用户消息：右对齐浅蓝气泡 `#e4edff` + 时间 + 复制。
  - 助手消息：`已完成分析` / `处理失败`、Think 思考文本、正文、`复制`；失败时红色 `● 本轮运行失败 ……`，右侧显示官方错误码（如 `ACCOUNT_QUOTA`）。
  - 底部白色圆角输入框：占位 `发消息或创建任务, / 调用指令, @ 文件或对话`；`＋` 文件引用、`◎ 权限 ⌄`（完全权限 / 仅询问 / 只读）、蓝色 `本地` pill、模型按钮 `DeepSeek-V4.1-Flash High ⌄`、圆形 `↑` 发送；下方 footer：`N 轮 · N 条消息 · 状态 | 输入 N 字 · 会话 N | 上下文 x%`。
  - 右下角黑色悬浮 `● Memory` 按钮，点击打开记忆系统。
- **模型显示名**：`deepseek-chat` / `DeepSeek-V4.1-Flash High` → `DeepSeek-V4.1-Flash High`；`deepseek-reasoner` / `DeepSeek-V4.1-Thinking High` → `DeepSeek-V4.1-Thinking High`；`dsh-agent` 原样。请求实际发送标准 API 模型 ID（`deepseek-chat` / `deepseek-reasoner`）。

## 面板功能

- **插件**：6 个内置能力（已启用）+ 6 个社区插件条目（dshmarket、awesome-dsh-plugin、官方 desktop/agent、主题、MCP），点「安装」执行 `dsh plugin add <包名>` 并回显结果；底部显示本地 `dsh` / `node` 运行时版本。
- **自动化任务**：持久化 `~/.config/deepseek-harness-native/tasks.json`；新建（名称、内容、计划：每天 09:00 / 每小时 / 手动）、启用/暂停、删除、**立即运行**（新建会话并以任务内容提交给当前模型），记录上次运行时间。计划字段用于展示与后续后台调度；当前版本定时执行需应用保持运行，暂未内置后台守护。
- **上下文洞察（侧栏面板与主区「上下文」标签两处同步）**：轮次、消息数、估算 tokens、上下文占用 %（按 128K 窗口）、进度条；逐条消息卡片（角色、预览、估算 tokens、字符数）；显示长期记忆数/是否注入、权限、模式、模型。
- **技能中枢**：6 个内置技能 + 「导入技能目录…」（选择含 `SKILL.md` 的目录，读取 `# 标题` 与首行描述，持久化到 `skills.json`，可移除）。
- **记忆系统**：`memory.json`；CheckButton 开关「在 API 对话中自动注入长期记忆（作为 system 提示）」；Entry 添加、列表删除；对话中以「记住」/「remember」开头的用户消息也会自动写入记忆。开启注入后，每次 API 请求会在 messages 前加入 system 记忆提示。
- **设置**：API Key（密码框，可用环境变量 `DEEPSEEK_API_KEY`）、Base URL、模型 ID、默认工作区；保存设置、添加工作区、运行环境自检、一键安装官方 `@deepseek-ai/dsh@0.3.0-rc.4`；「关于与调研来源」卡片。
- **更多 / 应用 / 编辑 / ⋯ 菜单**：新建会话、设置、插件市场、记忆、上下文洞察、清空当前对话、内置浏览器（按需）、复制最后一条回复、导出会话 Markdown 到当前工作区 `dsh-session-<id>.md`、退出。

## 网络与错误处理

- `ureq` 3.5，`http_status_as_error(false)`，POST `{base_url}/chat/completions`。
- 解析 `error.code` / `error.message`：错误码或消息含 `QUOTA`，或 HTTP 402/429 → 显示 `当前请求的额度已用尽`；402 且无具体 code 时置为 `ACCOUNT_QUOTA`。
- 其他错误码：`NETWORK`、`HTTP_<状态码>`、`EMPTY_RESPONSE`、`DSH_ERROR`、`DSH_NOT_FOUND`、`NOT_CONFIGURED`。未配置 Key 且不是 dsh-agent 模式时提示到设置中填写。
- 历史只发送非错误助手内容；`只读` 权限与 `规划模式` 会附加相应 system 提示。
- 兼容 3.0.0 的 `config.json` 与 `sessions.json`（新增 `permission`、`mode`、`memory_enabled`、消息 `error`/`code` 均带 serde 默认值）。

## 文件位置

- 配置：`~/.config/deepseek-harness-native/config.json`
- 会话：`~/.local/share/deepseek-harness-native/sessions.json`
- 自动化任务：`~/.config/deepseek-harness-native/tasks.json`
- 记忆：`~/.config/deepseek-harness-native/memory.json`
- Fusion 多模型协作：`~/.config/deepseek-harness-native/fusion.json`（节点配置、共享上下文、任务计划、最近协作、活动日志）
- 技能：`~/.config/deepseek-harness-native/skills.json`
- 安装后的资源：`/usr/share/deepseek-harness-native/`（程序也兼容从源码目录 `assets/` 加载）

## 构建与运行

```bash
# 依赖：Rust 工具链、libgtk-3-dev；离线构建需已有 Cargo 缓存（gtk 0.19 / ureq 3.5 / serde / chrono）
cargo build --release --offline
./target/release/deepseek-harness-native --version
./target/release/deepseek-harness-native --doctor
bash build_deb.sh            # 生成 dist/deepseek-harness-native_6.1.0_amd64.deb
```

命令行：`--version`、`--doctor`（dsh/node/配置/工作区/模型与 Fusion 节点、真实额度入口自检）、`--fusion-status`、`--fusion-quota [--json]`（真实额度与路由）、`--fusion-dispatch <任务> [--nodes …] [--workspace …] [--json]`、`--browser [网址]`（按需打开内置浏览器窗口）、`--help`。

## 验证记录（2026-12-22，v6.1.0：Xvfb 1440×920 + 本地 CLI / HTTP mock）

- `cargo build --release --offline` 编译通过；`cargo test --release --offline` 11 项单元测试全部通过（Codex 主 bucket/重置券/未知值、Gemini 分组排序、积分与消费限制路由、过期积分、路径补全/URL 白名单/HTML 渲染、额度路由节点优先级）。
- 真实额度 CLI（mock `codex app-server` 与 `agy usage --json`）：`--fusion-quota` 显示 GPT 5 小时 0%、每周 70%、可用积分 123.45，Gemini 5 小时 90%、每周 62%，DeepSeek 不可用；`--json` 结构化输出正确且不包含 `accountId` 私密标记；缺失 codex/agy 时返回明确不可用说明不崩溃；日志确认 `agy usage --json` 带 `NO_COLOR=1`、Codex 使用 `app-server --listen stdio://`。
- 真实额度 GUI：Xvfb 启动后进入「多模型协作」自动读取，三列额度卡片、状态色点、路由信号与建议、数据来源脚注渲染正常（截图见交付目录）。
- 内置浏览器 GUI：`--browser http://127.0.0.1:18876/` 与「更多 → 内置浏览器」均可打开独立窗口；本地测试页标题/正文/列表/链接列表渲染正常，`<script>` 未执行、`javascript:` 链接被忽略；地址栏进入第二页后点「后退」返回首页；纯 Rust 原生、无 WebView/WebKit 进程或依赖。

## 验证记录（2026-12-22，v6.0.0：Xvfb 1440×920 + 本地 CLI mock）

- `cargo build --release --offline` 编译通过（v6.0.0）。
- Fusion CLI：`--fusion-status` 正确识别 4 个节点；`--fusion-dispatch` 并行执行 Antigravity、DeepSeek（豆包 CLI）、Codex 执行节点，3 个节点均返回 stream-json 结果；mock 参数日志确认共享上下文已注入每个节点提示词，且 `--model` / `--effort` / `-C` / `--add-dir` 参数与上游 `buildWorkerCommand` 一致。
- Fusion GUI：侧栏「多模型协作」进入面板，节点卡片显示在线状态与真实路径，输入任务点击「并行派发」后任务计划、最近协作、活动日志刷新，并自动写入当前会话（会话标题「Fusion · …」、助手消息署名各节点输出，含命令/文件）。
- 缺失节点测试：`FUSION_AGY_BIN=/definitely/missing/agy --fusion-dispatch … --nodes antigravity` 返回 `status=error`，错误明确标注无法启动的路径，不崩溃。
- 旧功能回归：DeepSeek API mock 对话、插件/自动化任务/上下文/技能/记忆等面板保持可用。

## 验证记录（2026-12-21，Xvfb 1400×900 + 本地 OpenAI 兼容 mock）

- `cargo build --release --offline` 编译通过（gtk 0.19 / ureq 3.5）。
- 首页、对话页、插件、自动化任务、上下文洞察、技能中枢、记忆系统、设置、轨迹、上下文标签、编队均截图核对，布局为官方浅色风格。
- mock 正常回复：发送消息 → 用户浅蓝气泡右对齐、助手显示「已完成分析」、Think 文本、正文与复制按钮、会话持久化、侧栏会话标题自动命名。
- mock 402 `insufficient_quota`：显示「处理失败」+ 红色 `● 本轮运行失败 当前请求的额度已用尽` + 右侧错误码，不污染后续历史。
- 记忆：面板添加条目 → 写入 `memory.json` → 下一次请求 system 提示注入生效（mock 回显「已注入system记忆」）。
- 自动化任务：新建「Daily check / please summarize workspace status」→ `tasks.json` 持久化 → 立即运行创建新会话并完成一轮对话，`last_run` 更新。
- 模型菜单、权限菜单、模式菜单、更多菜单、应用/编辑菜单均已接入。

## 已知限制

- 自动化任务的定时（每天/每小时）仅作为计划记录与手动触发，后台守护调度尚未实现。
- 官方 dsh 子智能体编队需安装 dsh 多智能体插件；本软件已原生提供 Fusion 多模型协作（本机 Codex/Antigravity/豆包 CLI）。
- 图片附件、工具调用轨迹可视化未实现；助手工具调用通过 dsh-agent 模式由官方 dsh 输出文本回显。
- 本软件不内置任何第三方私有 API 逆向实现；API Key 由用户自行配置。
- 内置浏览器为纯 Rust 文字视图（无 JS/CSS 完整排版、无 WebView 引擎），不是 Chromium/WebKit 替代品；需要完整网页交互时使用「用系统浏览器打开」。DeepSeek 豆包 CLI 的真实额度上游未提供，因此只显示不可用原因。
## OpenHands Agent Canvas 评估结论（不并入）

已对比 `openhands-native` 的功能与现有 DeepSeek Harness：对话与 OpenAI 兼容模型配置已由本软件提供；Automations（任务列表/立即运行）已由本软件「自动化任务」面板覆盖；Agent 预设/多后端能力已由 Fusion 多模型协作节点覆盖；OpenHands 原版的终端/文件/浏览器执行沙箱在当前原生移植中并未实现，仅剩本地演示。强行并入只会重复入口、增加手机端英文认知负担。因此 **不并入**，保持 DeepSeek Harness 现有清晰功能结构。

## Android v6.2.0（官方 App 风格重做）

- 左侧抽屉：deepseek HARNESS 字标、新会话、插件 / 自动化任务 / 上下文洞察 / 技能中枢 / 记忆系统 / 更多、工作区会话列表（搜索/重命名/删除/复制 Session ID）、导出会话日志。
- 对话页：对话/轨迹双标签、流式 SSE 输出、深度思考 reasoning 折叠卡片、错误码识别（如 ACCOUNT_QUOTA）、消息复制/点赞/点踩/重新生成/分享、上下文占用胶囊与洞察弹窗。
- 输入栏：＋ 菜单（代码块/指令/新会话）、模型切换胶囊、发送按钮、自动批准提示；会话菜单含复制 Markdown、下载 Session 日志（MediaStore 保存到 Download/DeepSeekHarness）、复制 Session ID、分享、反馈。
- 其他页面：cordis.run 插件市场实时搜索、自动化任务增删启停与立即运行、上下文 token 构成、技能开关注入系统提示词、长期记忆持久化、API/模型/主题/动态取色设置。

## Android v6.3.0（对齐官方手机版截图）

- 首页改为官方欢迎页：「探索未至之境 预览版」、工作区（联想）与模式（创造模式）选择、大圆角输入框（＋ / 权限 / 模型 / 发送）。
- 插件页对齐官方：刷新与 ＋ 分体按钮、内置插件配置（子智能体/网页搜索与获取/代理循环/终端/自动电脑操作）、实验性插件（语音输入/语音朗读/自定义插件索引/自动授权审查/变更请求与工作树/连接器）、已安装插件（更好的侧边栏/dsh-code-index/上下文 dsh-context/dsh-diff-stat/故障降级/跨会话记忆/DSH Mnemon/dsh-pocket/dsh-skill-hub），开关状态本地持久化；＋ 菜单可进入 cordis.run 社区插件市场。
- 记忆系统页对齐官方：提示条、状态/运行时记忆/项目档案/记忆空间/技能管理五个标签，系统状态卡片（DSH-mnemon 0.5.68、运行时记忆、项目档案、记忆空间、技能管理、记忆 Provider、存储域），运行时记忆增删筛选，项目档案检索与容量条。
- 技能中枢页对齐官方：v0.3.41、编辑/新版本/新建技能、通用/工作区/市场/回收站、全部/按来源/按目录/按角色筛选、只读技能卡片与底部代币统计。

## Android v6.4.0（2026-12-23）
- 上下文洞察：对齐官方仪表盘，新增统计周期（今天/近7天/近30天）与日期范围、6 个指标卡（全部会话、Token 消耗、预估费用、缓存命中、工具调用、活跃时长）、近 7 天代币/费用双柱状图、活跃度热力图、Token 统计环形图与 8 类明细、耗时统计环形图与明细、项目分布、技能加载。
- 自动化任务：对齐官方页面，新增黑色分体「＋ 新建 ⌄」、已开启/已暂停/已结束/全部标签、搜索框、空态插画与新建按钮，并内置 8 个官方推荐模板（每日简报、每周回顾、问题扫描、插件兼容检查、主题和论文追踪、分支和 worktree 清理、天气和出行、一周运动计划），点击即可创建任务。
- 技能中枢：筛选区可切换「全部/按来源/按目录/按角色」；「按角色」显示角色名输入框、新建角色按钮、可展开的「未编入角色 · N」列表。

## Android v6.5.0（2026-12-23）
- 统一澎湃 4 / ColorOS 17 / One UI 9.5 手机端样式：大圆角分组卡片、低对比描边、Tonal 胶囊筛选与顶部「🧠 记忆」胶囊、胶囊底部导航（对话/插件/自动化/洞察/技能）。
- 浅色/深色主题配色刷新，Android 12+ 动态取色改为主色 + 卡片混合 Tonal 容器色，状态栏/导航栏跟随主题图标反色；思源黑体随包保留。

## Android v6.6.0（2026-12-23）
- 修复实机反馈的布局问题：欢迎页顶部菜单图标不再居中偏移，鲸鱼标志改为矢量绘制且标题单行；自动化空态改为居中矢量插画 + 居中文字 + 胶囊按钮；洞察指标卡压缩到 92dp 紧凑高度；无消息会话不再产生虚拟 Token / 轮次为 0；技能中枢操作行与 Tonal 筛选胶囊重新排布。

## Android v6.7.0（2026-12-23）
参考 Qwen Studio / Grok / Gemini / 纳米AI 最新手机端截图，只取功能与信息架构，不改既有澎湃 4 / ColorOS 17 / One UI 9.5 样式：
- **私密聊天**：顶栏帽子图标进入；会话仅保存在内存，不写入历史、不注入长期记忆、不参与导出，退出即销毁；界面明确说明「不会出现在历史记录中，也不会用于模型训练」。
- **语音输入与朗读**：输入框麦克风调用系统 `SpeechRecognizer` 实时转写（运行时申请 `RECORD_AUDIO`，音频不落盘）；消息下方「朗读」与设置「自动朗读回复」调用系统 `TextToSpeech`，可停止/重播。
- **照片库与图片附件**：系统图片选择器导入并压缩保存到应用私有目录；支持在输入框附加图片随消息以 OpenAI 兼容 `image_url` 发送（需模型支持视觉输入）；独立「照片库」页可管理、用于对话或删除。
- **项目**：抽屉内项目胶囊切换、新建、重命名、删除（会话移至默认项目），会话按项目归档；欢迎页项目选择器与项目弹窗同步。
- **模型选择升级**：顶栏与输入框均可打开底部样式模型面板；新增「自动」按问题长度与难度选择快速/深度思考，并展示各模型说明与当前勾选。
- **欢迎页**：建议问题胶囊、随机灵感换一条、快速入口（深度思考/照片库/自动化任务/技能中枢/记忆系统）；去掉表情符号图标，新增 Canvas 自绘 GlyphView。
- **设置重组**：模型与连接、账号与数据（用量、导入记忆/文件、已分享对话、导出、清除会话）、外观与主题（动态取色、触感）、语音与输入（语音说明、自动朗读、测试朗读）、支持与关于（帮助/反馈/开源许可/条款隐私/更新记录/关于）。
- 构建：`versionCode 670 / versionName 6.7.0`，Android 原生 View + Kotlin，无 WebView；随包保留思源黑体；无实机/模拟器环境，未附运行截图。

## Android v6.8.0（2026-12-23）
参考纳米AI、千问最新手机端截图的功能与信息架构，样式仍遵循既有规范：
- **智能体**：内置 6 个角色（通用/代码/写作/研究分析/办公整理/翻译），分类胶囊与搜索、卡片示例问题一键新建角色会话并把问题填入输入框；支持新建/长按删除自定义智能体；系统提示词随会话持久化并注入请求。
- **收藏**：回复下方收藏/已收藏，独立收藏页汇总并按时间倒序展示，可打开原会话或取消收藏。
- **快速 / 深度切换**：对话标签右侧分段胶囊一键切换模型；最新回复下方新增追问建议胶囊。
- **抽屉**：会话按今天/近 7 天/更早分组，导航新增智能体、收藏。
- **拍照**：＋ 菜单与照片库页调用系统相机，随消息发送或保存到照片库。
- **设置**：字号大小、本机昵称、朗读语速、退出本机账号（清除 API Key），客服中心与帮助、功能改进建议文案更新。
- 构建：`versionCode 680 / versionName 6.8.0`，纯 Kotlin + Android View；无实机环境未附运行截图。

## Android v6.9.0（2026-12-23）
参考千问最新选择设备/选择技能/选择模型弹层截图的功能与信息架构，样式保持既有规范：
- **模型选择升级**：自动模式分为「高级 / 标准 / 极速」三档（对应深度思考 / 通用对话 / Flash）；新增「添加自定义模型」（名称、模型 ID、说明），长按删除。
- **选择技能弹层**：推荐 / 联网 / 文件 / 开发 / 效率 / 自定义分类胶囊；点选技能后其说明注入当前会话系统提示词，再点停用；支持「创建技能」。
- **选择服务弹层**：保存并切换多个 OpenAI 兼容服务端点（名称、Base URL、API Key），本机直连，长按删除；未引入云端算力/云手机/本地电脑控制等无对应能力项。
- **输入框快捷胶囊条**：服务 / 技能 / 照片，对话页与欢迎页输入框上方均可使用。
- 构建：`versionCode 690 / versionName 6.9.0`；无实机环境未附运行截图。

## Android v6.10.0（2026-12-23）
根据真机截图修复界面问题：
- 重绘 `wand`（技能/智能体）与 `private`（私密）自绘图标，技能/智能体不再像放大镜；缩小欢迎页顶栏图标。
- 抽屉：修复 `deepseek` 与 `HARNESS` 徽标重叠；账号行改为两行（昵称 + API Key 私有保存）+ 右侧箭头，不再裁切；导航行更紧凑。
- 上下文洞察：修复指标卡固定高度导致副标题被裁切；去掉虚假「新版本 ↑」与常驻「投影补算中…」，改为「内置版 v0.99.1」「本机估算 · 随会话实时统计」。
- 技能中枢：操作行按钮统一 36dp 高度；版本统一 v0.3.41 内置；自定义技能现在也出现在列表并可删除；行距收紧。
- 欢迎页：顶部留白收紧、Logo 行对齐、快捷入口右侧留白。
- 构建：`versionCode 700 / versionName 6.10.0`。

## Android v6.11.0（2026-12-23）
- **插件页重做**：紧凑大圆角分组卡片（内置 / 实验性 / 已安装目录），Tonal 图标 + 单行说明 + 自绘 M3 开关（跟随主题强调色），去掉重复页标题。
- **插件真实性**：修复 cordis.run API v1 解析（中文 description、npm 包名、版本、GitHub homepage），点卡片可打开 GitHub 主页或复制安装命令；桌面端目录明确标注「Android 仅同步开关，不运行插件进程」。
- **更多页重做**：删除重复标题与巨大行高，三组大圆角列表卡片（左侧 Tonal 图标 + 标题 + 单行说明 + 箭头）。
- **欢迎页**：快捷入口精简为 4 个不再裁切；输入框高度收紧，第二行建议不再被底部导航裁断；访问模式去掉 Toast。
- **模型弹层 / 设置 / 抽屉**：弹层行高收紧；设置行紧凑；抽屉隐藏滚动条。
- 构建：`versionCode 710 / versionName 6.11.0`。

## Android v6.12.0（2026-12-23）
- **插件目录真实化**：内置清单替换为官方仓库 `packages/util/official-bundles` 的 18 个可选组合包、7 个连接器（飞书/企微/钉钉/腾讯会议/Notion/腾讯文档/Linear）、2 个按需子智能体（Claude Code / Codex），标题与中文说明取自官方 locale；每项展示真实 npm 包名与 `dsh plugin --profile web add <包>` 命令，取消旧版静态假开关。
- **插件市场**：切换为官方 format 1 社区索引 `awesome-dsh-plugin.com/index.json`（实测 8980 条、23 个分类），支持搜索、分类胶囊、综合/星标/下载/最近排序与分页加载；修复 gzip 二次读流问题，备用源 jsDelivr `dsh-plugin-catalog`。
- **圆角与尺寸收紧（样式语言不变）**：卡片 22→18、输入框 28→20~22、底部导航 30→24、按钮 16→14、弹层 26→22；顶栏按钮 40→36dp，欢迎页标题 22→20，更多页/设置页/抽屉/模型弹层行高与图标整体缩小，参考千问 / Grok / Gemini / 纳米AI 的紧凑比例。
- 构建：`versionCode 720 / versionName 6.12.0`，`aapt` 与 `apksigner` 校验通过。

## Android v6.13.0（2026-12-23）
- **按官方 ui-radius / web-styling 继续收敛**：卡片统一 R16（原 18/20），边框改 0.75dp 低对比中性线，分区标题间距收紧。
- **减少满屏蓝色**：更多页图标改中性色 + 中性 Tonal 底；提示卡、技能中枢、内置版徽章、社区市场标题改中性灰阶；强调色只留在选中态、主按钮与发送键。
- 构建：`versionCode 730 / versionName 6.13.0`，`aapt` 与 `apksigner` 校验通过。

## Android v6.14.0（2026-12-23）
- 细节收尾：上下文洞察五个小标题 19→16.5sp / 上边距收至 12dp；消息卡片圆角 20→16。
- 全部弹窗统一 R20，模型/技能/语音弹窗标题与语音图标（64→56dp）收紧。
- 构建：`versionCode 740 / versionName 6.14.0`，校验通过。

## Android v6.15.0（2026-12-23）
- **对齐官方模型目录**（`packages/llm/llm-deepseek/src/models.ts` 的 `DEFAULT_MODELS`）：`deepseek-flash`（DeepSeek-V4.1-Flash，图文理解）与 `deepseek-v4-pro`（DeepSeek-V4-Pro）；自动三档映射为 v4-pro / flash / flash；上下文上限对齐官方 1,048,576 tokens。
- **真实斜杠命令**（对齐官方 `packages/interaction/commands`）：`/new`、`/clear`、`/compact`（保留最近 2 轮）、`/model`、`/skill`、`/timeline`、`/export`、`/help`，发送前本机拦截执行；去掉旧版不存在的 `/summarize`、`/plan` 提示。
- 构建：`versionCode 750 / versionName 6.15.0`，校验通过。

## Android v6.16.0（2026-12-23）
- 按 6.14.0 实机截图逐页修：插件页「＋ 安装」与欢迎页服务胶囊被裁切、自动化「新建」拆分按钮错位，改为自适应单行胶囊。
- 去掉技能中枢 / 上下文洞察 / 自动化任务与顶栏重复的大标题；去掉假版本号 v0.3.41 / v0.99.1 与装饰数字。
- 技能行改真实 M3 开关（长按看详情/删除），去掉装饰圆点、内置圆徽与小圆按钮；筛选胶囊缩短并修正搜索胶囊被挤压。
- 欢迎页删掉重复的「随机灵感」条；上下文 KPI 收紧；自动化空态插画/模板行缩小；抽屉去图钉、收紧行距；「关于」versionCode 改为动态读取。
- 构建：`versionCode 760 / versionName 6.16.0`，校验通过。

## Android v6.17.0（2026-12-23）
- 参考官方 DSH Web UI：极简欢迎页（菜单 / 黑色🧠记忆胶囊 / 新建；居中鲸鱼 + 探索未至之境 + 预览版；项目与模式一行；输入卡片），去掉快捷入口与建议问题，对话页隐藏底部导航。
- 输入卡片改为官方工具栏：圆形 ＋、⛨ 权限预设（仅可查看 / 工作区内修改 / 完全权限）、模型与推理等级（Low / High / Max）弹出菜单、蓝色圆形发送键；白底圆角弹出卡片带勾选态。
- 权限预设与推理等级持久化并写入请求系统提示词。
- 构建：`versionCode 770 / versionName 6.17.0`，校验通过。

## Android v6.17.1（2026-12-23，实机验收）
- **真机实测**：通过 WiFi 无线 ADB 在 Galaxy Note10 5G（Android 17 / SDK 37）安装并逐页截图验收。
- **安全区修复**：Android 15+ 强制全屏绘制，顶栏原本压在状态栏且菜单点击被系统拦截；现按 WindowInsets 为状态栏/导航栏/输入法留白，抽屉同步适配，键盘弹出时输入卡片自动上移。
- 欢迎页：鲸鱼改单色灰阶、输入卡片 ＋ 改圆形浅灰底、权限/模型/项目/模式选择改下拉箭头、输入卡片高度收紧。
- 弹出菜单改为应用内圆角浮层（权限预设、模型、推理等级），去掉方形阴影压角，点外部关闭。
- 各页顶栏统一黑色「🧠 记忆」胶囊；关闭滚动条；智能体页去掉重复大标题、＋新建改小胶囊；自动化/插件市场/智能体搜索框收紧；上下文洞察日期改真实下拉图标；抽屉导航收紧。
- 诚实性修正：记忆页去掉虚构「DSH-mnemon 0.5.68」版本号与假 Provider 数量，改为本机真实存储文件路径；技能页去掉硬编码「1 周前」与无意义徽章。
- 构建：`versionCode 771 / versionName 6.17.1`，`aapt` 与 `apksigner` 校验通过。

## Android v6.18.0（2026-12-23，删假功能 + 真实插件/记忆/上下文 + 实机验证）
- **悬浮记忆胶囊**：不再固定在各页顶栏。仅在欢迎/对话、智能体、收藏页显示；按住可拖到任意位置，松手后按状态栏/导航栏/输入法边界夹紧并写入本机，重启与键盘弹出后保持；抽屉打开与记忆/插件/上下文/设置/图片页自动隐藏，避免遮挡按钮；私密聊天不显示。
- **删除假数据与假入口**：去掉硬编码工作区「联想」与整个项目/模式选择器（统一存为「默认」，旧 projects/skills 键自动清理）；抽屉/底部导航/更多页移除自动化任务与技能中枢入口；权限预设选择器改为真实的「本机权限说明」弹窗（只读写应用私有目录，无终端/无障碍/系统文件权限），不再向提示词注入假的权限预设。
- **真实插件运行时（核心）**：3 个真正可执行的本机工具插件，可单独开关，开启后通过 OpenAI `tools` 协议随请求发送并把工具结果回传模型：
  - `web_search` 联网搜索（Bing RSS 优先，DuckDuckGo 备用，返回标题/链接/摘要）
  - `fetch_url` 网页读取（HttpURLConnection 抓取并提取正文，400~8000 字）
  - `save_memory` 长期记忆写入（真正写入运行时记忆并持久化）
  发送流程支持最多 5 轮工具调用循环，回复下方显示真实执行记录（参数 + 结果摘要）；私密聊天不发送也不执行工具。社区插件市场与官方桌面端插件清单明确标注为只读目录（Android 不能运行桌面 Node 插件，App 体积小是因为插件是原生 Kotlin 实现而不是打包几十 MB 的 Node 依赖）。实测通过本机 mock SSE 服务验证「模型返回 tool_call → 执行 save_memory → 回传 role=tool → 最终回答 → 记忆页出现新条目」完整链路。
- **真实上下文页**：删除费用/缓存命中/工具调用次数/耗时公式/40tok/s/项目分布/技能加载/7 天假图等全部假数据。现只显示按实际请求估算的 token 与占 1,048,576 比例、系统提示词真实内容弹窗、系统提示词/长期记忆/聊天历史/已启用插件构成、当前会话最近消息估算、「清理早期消息（保留最近 2 轮）」真实删除与真实本机会话统计。
- **真实记忆页**：只保留「状态」「运行时记忆」。状态卡有真正控制系统提示词注入的开关（关掉后请求不再带记忆）、真实 SharedPreferences 路径/文件大小/修改时间/条数/token 估算；运行时记忆支持搜索、存入、文件导入、删除；去掉每条假「当前时间」、假 Provider/项目档案/记忆空间/技能管理。
- **Bug 修复**：未填 API Key 发送时不再清空输入框/丢图/销毁私密会话，只提示并跳设置；生成中显示停止键可真正断开请求；退出本机账号清除默认与全部自定义服务保存的 API Key；私密聊天改用真实输入栏并改写诚实文案；拍照改为系统相机原图（经 MediaStore，限制 1600px 并处理 EXIF 旋转）；工具调用轮次回传 `reasoning_content` 兼容推理模型。
- **构建与验收**：`versionCode 780 / versionName 6.18.0`，`aapt`/`apksigner` 校验通过，清单 `usesCleartextTraffic=false`。在 Galaxy Note10 5G（Android 17 / SDK 37）实机安装并逐页截图验收：欢迎页、抽屉、插件、上下文、记忆、更多、设置；实测记忆胶囊拖动并重启保持、长期记忆增删与注入开关、未填 Key 不丢输入、mock 模型工具调用全链路。

## Android v6.19.0（2026-12-23，DeepSeek 账号登录 + Anthropic Messages）
- **对照官方实现**（`deepseek-ai/deepseek-harness` 的 `packages/account/deepseek-account`、`packages/llm/llm-deepseek-account`、`packages/llm/llm-deepseek`）补上之前缺失的两块：官方账号授权与 Anthropic Messages 推理协议。
- **DeepSeek 账号登录**：设置页新增「DeepSeek 账号」卡片。点击后向 `https://platform.deepseek.com/auth-api/v0/dsh/auth_init` 申请授权（S256 PKCE、随机 state、本机回环 `http://127.0.0.1:<端口>/oauth/callback`、`login_source=web`、`x-client-*` 客户端头），打开系统浏览器到官方授权页；授权完成后由本机 `ServerSocket` 接收回调，校验 state 后调用 `auth_exchange`（带设备 ID / device_model / os_version）换取账号令牌并只保存在本机私有存储。
- **账号直接对话（不再强制 API Key）**：已登录时默认以 `x-dsh-auth-token` + `x-client-platform` + `x-client-version` + `x-deepseek-harness-user-id` 调用官方 `https://api.deepseek.com/anthropic/v1/messages`，按账号余额/额度计费；不再要求填写 API Key。登录后调用 `GET https://api.deepseek.com/models` 拉取账号可用模型并写入模型选择器（已登录账号的 `/models` 目录优先）。
- **Anthropic Messages 流式与工具**：解析 `message_start` / `content_block_start` / `content_block_delta`（text_delta、thinking_delta、signature_delta、input_json_delta）/ `message_delta` / `error`；`thinking: enabled` + `output_config.effort`；本机插件工具以 `tool_use` / `tool_result` 回传，最多 5 轮；支持图片 base64 块；HTTP 401 自动清除失效令牌并提示重新登录。
- **API Key / 其他模型保留**：原 OpenAI 兼容 `Base URL + API Key` 接入完整保留；设置页可在「DeepSeek 账号」与「API Key / 自定义服务」之间切换，也可同时配置；退出账号只删除本机令牌并通知官方 logout，不影响 API Key。
- **实机验收**：`versionCode 790 / versionName 6.19.0`。Galaxy Note10 5G（Android 17 / SDK 37）实机验证：设置页显示账号登录卡片；点击登录成功向官方申请授权并在系统浏览器打开 `platform.deepseek.com/sign_in?variant=harness&authorize_id=…` 官方登录页；返回应用后等待授权弹窗保持在设置页。完整回调兑换与真实账号对话需要用户本人完成手机验证码授权后验证。

## Android v6.20.1（2026-12-23，撤回远程网页模式）
- 6.20.0 曾加入「远程电脑（dsh-pocket）」WebView 远程网页窗口；经核对 `shaobeichen/dsh-pocket` 源码，它是运行在电脑 DSH 上的反向代理插件（把电脑 `dsh web` 页面通过局域网 / Cloudflare 隧道投到手机浏览器），不是在手机本地运行插件，也不只是「同账号自动同步」，仍需连接指定电脑地址。该方向不符合纯原生与本地内置插件目标，6.20.1 已完整撤回（移除 PocketActivity、设置入口、WebView 与明文流量开关），本机原生代码回到 6.19.0 基础上。
- 后续功能范围以 `dsh-tauri/deepseek-harness-desktop` 与其依赖的 `deepseek-ai/deepseek-harness` 为准；桌面版同样通过官方账号 OAuth 授权（桌面回调 `dsh://oauth/callback`），模型/提供商/API Key 配置在桌面版存在（DSH Tauri Model / Unified Provider）。
