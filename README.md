# DeepSeek Harness Desktop · Linux 原生版 v4.0.0

纯 **Rust + GTK3** 原生桌面客户端（`deepseek-harness-native`）。不是 Electron/Tauri 壳，不使用 WebView/WebKit，不嵌入网页，不含 Python，不调用浏览器。

v4.0.0 依据官方仓库 **`deepseek-ai/deepseek-harness`** 的 `apps/desktop` 与 `packages/client`（`ui-sidebar`、`ui-brand-official`、`ui-chat`、`ui-conversation`、`ui-schedule`、`ui-skill`、`ui-plugin-market`、`ui-theme`）重做界面：官方浅色主题、官方品牌字标（鲸鱼 + deepseek HARNESS 字标取自 `BrandWordmark.tsx` 的 SVG 路径）、官方侧栏面板、标签页、输入框与模型显示名、官方错误码呈现。

## 调研到的 GitHub 仓库与取舍

| 仓库 | 结论 | 在本软件中的处理 |
|---|---|---|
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

## 界面结构（与官方浅色桌面端一致）

- **无装饰标题栏**：应用图标、`应用` / `编辑` 菜单（Popover）、拖拽移动、最小化 / 最大化 / 关闭。
- **左侧 264px 浅灰侧栏**（`rgb(249,250,251)`）：
  - 官方 `brand.png` 字标（由官方 `assets/brand.svg` 生成，182×24）。
  - 白色圆角 `⊕ 新会话` 按钮。
  - 五个面板：**插件** ◈ / **自动化任务** ◷ / **上下文洞察** ▤ / **技能中枢** ✦ / **记忆系统** ◎，以及 `⊞ 更多` 菜单。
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
- **更多 / 应用 / 编辑 / ⋯ 菜单**：新建会话、设置、插件市场、记忆、上下文洞察、清空当前对话、复制最后一条回复、导出会话 Markdown 到当前工作区 `dsh-session-<id>.md`、退出。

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
- 技能：`~/.config/deepseek-harness-native/skills.json`
- 安装后的资源：`/usr/share/deepseek-harness-native/`（程序也兼容从源码目录 `assets/` 加载）

## 构建与运行

```bash
# 依赖：Rust 工具链、libgtk-3-dev；离线构建需已有 Cargo 缓存（gtk 0.19 / ureq 3.5 / serde / chrono）
cargo build --release --offline
./target/release/deepseek-harness-native --version
./target/release/deepseek-harness-native --doctor
bash build_deb.sh            # 生成 dist/deepseek-harness-native_4.0.0_amd64.deb
```

命令行：`--version`、`--doctor`（dsh/node/配置/工作区/模型自检）、`--help`。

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
- 「子智能体编队」需官方 dsh 多智能体插件；原生端仅提供说明与 dsh-agent 代理入口。
- 图片附件、工具调用轨迹可视化未实现；助手工具调用通过 dsh-agent 模式由官方 dsh 输出文本回显。
- 本软件不内置任何第三方私有 API 逆向实现；API Key 由用户自行配置。