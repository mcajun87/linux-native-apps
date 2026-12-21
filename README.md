# AIVideoForge 原生版（Linux 纯 Rust 重写）

上游仓库：[LuluDeer/AIVideoForge](https://github.com/LuluDeer/AIVideoForge) v1.3.1（MIT，Electron + React + TypeScript）。
本项目按上游源码语义与官方界面参考图，用 **纯 Rust + GTK3 + Cairo + ureq** 重写为 Linux 原生桌面工作台，**不使用 Electron / WebView / 网页壳 / Python**。界面全部由 Cairo 自绘，仅输入框与多行文本域使用 GTK 原生 Entry/TextView 覆盖层（原生输入法、复制粘贴可用）；网络请求、文件读写、下载均由 Rust 直接完成，不调用浏览器或外部脚本。

## 功能对应（上游 src → 原生实现）

| 上游模块 | 原生实现文件 | 说明 |
| --- | --- | --- |
| `src/types/index.ts`、`src/context/ConfigContext.tsx` | `src/model.rs` | 配置 schema v2、平台/模型/任务/提示词库数据结构、`config.json` / `tasks.json` / `prompt_library.json` 持久化；配置文件位于 `~/.config/aivideo-forge-native/`（可用 `AIVIDEOFORGE_HOME` 覆盖，便于便携运行） |
| `src/services/modelTemplates/{seedance,geekai,apizzz,kling}.ts`、`commonParams.ts` | `assets/models.json` + `src/model.rs` | 由上游源码抽取的 4 个内置平台模板、62 个模型（Seedance 6 / 极客智坊 35 / APIZZZ 17 / 可灵 4），含 API 格式、支持模式、价格文案与默认模型 |
| `src/services/api/*`（Build Unified / OpenAI multipart / Seedance content） | `src/api.rs` | 三种协议请求构造、占位符 `{id}`/`{task_id}` URL 替换、Bearer 鉴权、JSON 预览、响应归一化（兼容 data/task/result 嵌套、多种状态与视频 URL 字段）、任务列表解析、远端删除 |
| `src/services/imageUpload.ts`、`geekaiAssets.ts` | `src/upload.rs` | GeekAI CDN 上传（MD5 秒传 → `/api/cos/credential` 取 COS 临时凭据 → SHA1 签名 PUT → `/api/block` 登记）、base64 内联、公网 URL；下载流式写盘（GeekAI 资源附带 Referer） |
| `src/services/promptLibrary.ts` | `assets/builtin_prompts.json` + `src/model.rs` | 13 条内置示例提示词（自然风景/城市建筑/人物动作/动物自然/抽象创意/产品展示），自定义提示词最多 200 条、文本 ≤ 2000 字、分类 ≤ 80 字 |
| `src/services/configImportExport.ts` | `src/model.rs` | 安全导出 `video-gen-config.safe.json`：剔除 API Key、Upload Cookie；导入不恢复密钥字段、保留本机系统设置 |
| `src/pages/GeneratePage.tsx` | `src/app.rs` `paint_generate` | 5 种模式（文生视频/图生视频/首尾帧/多图生成/多模态参考）、模型下拉、参考媒体、宽高比/分辨率/时长/开关、Prompt 批量（空行分隔）、词库选用/保存、每 Prompt 1–4 条、实时 JSON 预览、个人词库 |
| `src/pages/TasksPage.tsx` | `src/app.rs` `paint_tasks` + `paint_modal(task_detail)` | 5 张状态统计卡、搜索、按时间/状态排序、模型筛选 chips、全选/批量重试/批量删除、任务卡片操作（查看/播放、复制链接、下载、重试、删除、复用参数、取消）、任务详情弹窗（用系统播放器打开 `xdg-open`） |
| `src/pages/ConfigPage.tsx` | `src/app.rs` `paint_config` | 系统设置（自动下载、下载目录、上传 Cookie、清除敏感凭据、HTTP 代理字段）、平台折叠卡（API Key / 模型管理 / 参数设置三 Tab）、新增自定义平台、新增模型、启停平台/模型、设默认模型、导出/导入/保存 |
| `src/App.tsx`、`Sidebar.tsx`、`OnboardingOverlay.tsx`、`ShortcutsHelpDialog.tsx`、`useShortcuts.ts` | `src/app.rs`、`src/icons.rs` | 侧栏导航、顶部菜单（文件/编辑/视图）、新手引导、快捷键速查、暗色主题（持久化到 `ui_theme`）、快捷键 Ctrl+1/2/3、Ctrl+S、Ctrl+F、Ctrl+Enter、Esc |

## 界面与交互

- 浅色淡紫蓝渐变 + 径向光斑 + 44px 细网格背景；白色半透明圆角卡片；蓝紫渐变主按钮、蓝→青绿渐变生成按钮；暗色主题完整配色。
- 三页布局：**视频生成**（左列生成参数 + Prompt 卡，右列生成控制 + 请求体 JSON 预览 + 个人词库）、**任务管理**、**系统配置**。
- 所有点击热区、输入框、滚动均为原生实现；单窗口 1440×920 自适应布局，支持鼠标滚轮滚动、弹窗列表滚动。

## API Key 说明（请先阅读）

AIVideoForge 上游本身就是“自带平台 API Key”的多平台视频生成客户端：**没有豆包账号登录流程，也不能用豆包账号直接调用视频生成接口**。火山方舟/豆包官方在源码中是独立的 `seedance` 平台模板，需要用户在「系统配置 → 火山方舟 / 豆包官方 → API Key」中填写**火山方舟（Ark）API Key**（在火山引擎方舟控制台开通 Seedance 模型后获取）。极客智坊、APIZZZ、快手可灵同理，各自使用对应平台的 API Key。原生版严格保持上游这一语义，没有改成网页壳或抓取豆包网页来替代。

## 真实性验证说明

- **实机界面验证**：在 Xvfb 1440×920 下真实启动并通过 xdotool 进行了点击/输入测试：Prompt 输入与计数/JSON 预览实时联动、词库插入提示词、模型选择弹窗、平台切换弹窗、任务详情弹窗、Prompt 库管理弹窗、新增自定义平台弹窗、新手引导、快捷键速查、文件菜单、暗色/亮色主题切换、配置保存与启动加载等均已逐项截图确认。
- **网络链路验证（本地 Mock 服务器）**：由于本机没有各平台真实付费 API Key，使用本地 Python Mock HTTP 服务器分别验证了三条协议链路：
  - Seedance/火山方舟：`POST /contents/generations/tasks`（Bearer 鉴权、`model/content/ratio/resolution/duration/generate_audio/watermark/...` 请求体）→ 轮询 `GET /contents/generations/tasks/{id}`（先 running 后 succeeded）→ 自动下载 `video.mp4` 到下载目录并标记「已下载」。
  - Unified（自定义平台）：`POST /v1/video/create` JSON（Bearer、`prompt/model/aspect_ratio/resolution/duration/...`）→ `GET /v1/video/query?id=...` → 下载。
  - OpenAI multipart（自定义平台）：`POST /v1/video` `multipart/form-data`（`prompt/model/seconds/size/resolution/watermark/generate_audio/enhance_prompt/enable_upsample`，Bearer 鉴权）→ `GET /v1/videos/{id}` → 下载。
- 请求体、鉴权头、轮询与下载链路均已在 Mock 上跑通；**尚未使用真实平台 API Key 实际出片**，真实平台可用性取决于用户所填 Key 的权限与对应平台接口现状。设置页的「同步云端任务」「重试」「删除远程」「取消」等功能已按上游响应格式实现，未在真实平台逐一验证。

## 已知限制

- 上传方式中的 `cloudreve`（Cloudreve 图床）在原生版中未实现，选择时会给出明确错误提示；支持 `base64`、`geekai` 与公网 `url`。GeekAI CDN 上传需要填写 geekai.co Cookie。
- 原生界面不内嵌 `<video>` 播放器，任务详情弹窗的「用系统播放器打开」通过 `xdg-open` 调起系统默认播放器；任务卡片缩略图为状态占位图（与上游卡片未加载真实视频封面时一致）。
- 上游的自动更新检查面板（UpdatePanel）未实现（桌面版由发行包管理更新）。
- 本地媒体文件选择器使用 GTK FileChooser（原生对话框），而不是 Electron dialog；其余文件读写全部为原生 Rust。

## 构建

依赖 Rust 工具链（stable）与 GTK3 开发库：

```bash
sudo apt install -y build-essential pkg-config libgtk-3-dev libcairo2-dev fonts-noto-cjk
cargo build --release --offline   # 或去掉 --offline，使用 crates.io
./build_deb.sh                    # 生成 dist/aivideo-forge-native_1.3.1_amd64.deb
```

离线构建所需 crates 已缓存在本地 cargo 缓存（gtk 0.19 / gdk-pixbuf 0.22 / glib 0.22 / ureq 3.6 / serde / serde_json / md-5 / sha1 / hmac / base64 / chrono / libc）。

## 目录结构

```
aivideo-forge-native/
├── Cargo.toml / Cargo.lock
├── assets/
│   ├── app-icon.png            # 应用图标（取自上游 public-build/app-icon.png）
│   ├── models.json             # 4 平台 62 模型（由上游 modelTemplates 抽取）
│   └── builtin_prompts.json    # 13 条内置提示词（由上游 promptLibrary 抽取）
├── src/
│   ├── main.rs                 # GTK Application org.aivideoforge.Native
│   ├── app.rs                  # 状态、Cairo 自绘界面、交互、后台线程
│   ├── model.rs                # 数据模型、配置/任务/词库存取、安全导出导入
│   ├── api.rs                  # unified / openai / seedance 请求与响应归一化
│   ├── upload.rs               # 本地/base64/GeekAI 上传、下载
│   └── icons.rs                # 矢量图标与文字排版
├── build_deb.sh
├── README.md
└── 使用说明.md
```

## 许可

跟随上游 MIT License（见 `LICENSE`），版权归原作者 Kirdeer / LuluDeer；本原生重写仅用于个人学习与自用分发。