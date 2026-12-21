# DeepSeek Harness Desktop · Linux 原生版 v3.0.0

纯 Rust + GTK3 原生桌面软件。**不是 Electron/Tauri 壳、没有 WebView/WebKit、不加载任何网页、不含 Python。**

## 调研依据（GitHub 公开源码）
- `deepseek-ai/deepseek-harness`（官方，MIT）：dsh CLI 与 everything-is-a-plugin 后端；支持 `npx @deepseek-ai/dsh web` 与 `dsh --profile headless -- <prompt>`。
- `anywhere-labs/dsh-desktop`（第三方，Electron 壳）：界面参考来源——深色侧栏（新会话 / 工作区 / 会话列表 / 插件市场 / 设置）、对话与轨迹标签、Session log、用户气泡与助手回复、Think 思考行、底部输入框（＋ / Full access / 模型切换 / 发送）。
- `dsh-market/dsh-market` 与 `awesome-dsh-plugin/awesome-dsh-plugin`：插件市场条目参考。
- 本软件不采用任何 Electron/Tauri/WebView 外壳；仅用原生 GTK3 重写界面，直连 DeepSeek HTTP API 或调用官方开源 dsh CLI。

## 功能
- **对话主界面**：新会话、多会话持久化（`~/.local/share/deepseek-harness-native/sessions.json`）、工作区切换、自动以首条消息命名会话。
- **API 模式**：`deepseek-chat` / `deepseek-reasoner` 通过 `ureq` 直连 OpenAI 兼容 `{base_url}/chat/completions`，支持多轮上下文、`reasoning_content` 思考行展示、错误提示与 复制 按钮。默认 `base_url=https://api.deepseek.com`，API Key 读取 `DEEPSEEK_API_KEY` 或配置文件。
- **dsh-agent 模式**：模型切到 `dsh-agent` 后，在工作区目录执行 `dsh --profile headless -- <prompt>` 并回显完整输出；未安装时提示安装命令。
- **轨迹 / Session log**：查看完整对话记录与工具输出。
- **插件市场**：列出 dshmarket、awesome-dsh-plugin、dsh-plugin-desktop、dsh-agent、主题与 MCP 插件；一键执行 `dsh plugin add <pkg>`。
- **设置**：API Key（密码框）、Base URL、模型、默认工作区、添加工作区、保存配置、运行环境自检、一键安装官方 `@deepseek-ai/dsh@0.3.0-rc.4`。
- **配置**：`~/.config/deepseek-harness-native/config.json`；环境变量 `DEEPSEEK_API_KEY` 可作为默认 Key。
- 命令行：`--version`、`--doctor`、`--help`。

## 运行要求
- 图形依赖：GTK3（deb 已声明 `libgtk-3-0 | libgtk-3-0t64`）。
- API 模式只需网络与 DeepSeek API Key；dsh-agent / 插件安装需要 Node.js 24.22.3+ 与 `npm install -g @deepseek-ai/dsh@0.3.0-rc.4`（可选，不装也可正常使用 API 模式）。

## 验证记录（2026-12-21）
- 本机以 OpenAI 兼容 mock 服务实测：发送 "hello world" → 请求 `/chat/completions`，请求头 `Authorization: Bearer test-key-123`，请求体含 `model=deepseek-chat`、多轮 messages、`stream=false`；正确渲染用户气泡、Think 思考行、助手多行回复并写入会话文件。
- 以模拟 `dsh` 可执行文件实测 dsh-agent 模式：实际命令 `dsh --profile headless -- check my repo`，工作目录为所选 workspace，输出回显成功。
- 界面在 Xvfb 1400×900 下截图核对（首页 / 对话 / 插件市场 / 设置）。

## v3.0.0 更新
- 由 v2.0.0 的“控制台输出式”界面重构为与 DSH Desktop 对齐的完整对话式桌面 UI。
- 新增 DeepSeek API 直连对话（多轮上下文、思考内容、复制）、会话持久化、工作区管理。
- 新增插件市场页、设置页、环境自检与一键安装。
- 继续坚持纯 Rust + GTK3 原生实现，无 WebView、无网页、无 Electron。
