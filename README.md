# OpenHands Agent Canvas 原生版 v1.0.0

纯 Rust + GTK3 原生桌面端，不使用 Electron、Tauri、WebView/Python 或网页壳。界面、导航与数据模型依据 `OpenHands/OpenHands` 源码/README 的 **Agent Canvas**（self-hosted developer control center for coding agents and automations）重做。

## 界面（对照原版）
- **深色侧栏（252px）**：OpenHands / Agent Canvas 品牌字标、`+ New Chat`、`Customize`、`Automate`（激活态）、`Conversations` 计数与列表（绿点 + 相对时间 + agent/backend）、底部 `● Local` 与设置入口。
- **Automations 页**：标题/副标题、`+ Add Automation` 按钮、搜索框；**Active** 默认卡片 `PR Triage Digest`（Every weekday at 9:00 AM）与 `Nightly Security Pass`（Every day at 2:00 AM）；**Inactive** 默认卡片 `Dependency Upgrade Bot`、`Release Notes Writer`；卡片显示描述、schedule、repo、last run，支持 `▶ Run` / `Edit` / `Delete`；**Start from a proven workflow** 四张模板卡片：GitHub PR review copilot、GitHub repository monitor、Slack standup digest、Slack channel monitor（Use template → 打开编辑器预填）。
- **Add/Edit Automation 编辑器**：Name、Description、Prompt、Schedule、Repository、Active 开关；`Run` 立即创建会话并发送 Prompt。
- **会话页**：空状态 “What should we work on?”、用户右对齐气泡、助手卡片（可复制文本）、相对时间、底部 composer（Enter 发送 / Shift+Enter 换行）、顶部元信息（agent · backend · 时间）与 Automations 返回 pill。
- **Customize 页**：Agents 六项（OpenHands / Claude Code / Codex / Gemini / Pi / OpenCode，自动检测本机 CLI 是否安装）、Backends 四项（Local / Docker / Remote / Cloud，高亮当前）、Model & API 卡片与 `Open Settings`。
- **Settings**：API Base URL、API Key（隐藏）、Model、Display name、Workspace、Default agent、Backend；保存到 `~/.config/openhands-native/config.json`。可接任意 OpenAI 兼容 `/chat/completions`；未填 Key 时使用本地演示回复，便于离线验证会话/自动化流程。
- **持久化**：会话与自动化保存在 `~/.local/share/openhands-native/store.json`。

## 说明与取舍
- 原版是 Web 前端（Node 24 + uv/Docker 运行 Agent Server + Automation Server）。本软件将 UI 与数据模型原生重写，**不启动 Node/Python 服务、不内嵌网页**；模型调用直接走 OpenAI 兼容 REST API。
- 原版 Agent Server 的工具执行（终端/文件/浏览器沙箱）需后端服务支持；本原生端目前为前端控制中心 + 模型对话，CLI Agent 检测展示，不冒充已集成远程执行沙箱。
- 命令行：`openhands-native --version`；`openhands-native --list` 输出持久化的会话与自动化摘要。
