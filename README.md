# RMMZ NPC AI Movement · Linux 原生版（rmmz-npc-native）

按 [lemonhall/RMMZ_GPT_movement](https://github.com/lemonhall/RMMZ_GPT_movement) 上游源码语义重做的 **纯 Rust + GTK3 + Cairo 原生 Linux 桌面工作台**，不含 Electron / WebView / WebKit / Python / 网页壳。用于调试 RPG Maker MZ 的 `js/test.js` NPC 对话插件：本地兼容服务接收 `POST /v1/completions`，调用豆包（火山方舟 Ark）/ Ollama / OpenAI 兼容接口，解析模型返回的 `response / choices / next_action`，并在原生 Cairo 地图上预览 NPC 移动、跳跃、气泡与动作表现。

版本：1.0.0 · 许可证：MITNC-1.0（沿用上游，含 Section 2 NO CLAUDE 条款）

## 与上游的对应关系

| 上游文件 | 上游语义 | 原生版实现 |
| --- | --- | --- |
| `server/main.py` | FastAPI；启动注入一次 system_prompt；`POST /v1/completions` 追加 user → Ark `chat.completions.create` → 追加 assistant → 返回 Python `str`（即 JSON 字符串字面量） | `src/server.rs`：纯 `std::net::TcpListener` 本地 HTTP 服务（默认 127.0.0.1:8000），同一路由、同一请求体 `{"content":"..."}`、同样返回 JSON 字符串字面量、同样只注入一次 system_prompt、正确回滚失败轮次 |
| `server/main.py` system_prompt | 要求模型返回 `{response, choices(3 项，末项"没事了"), next_action}` | `src/model.rs::DEFAULT_SYSTEM_PROMPT` 原文逐字照抄；设置页可编辑或一键恢复 |
| Ark SDK 调用 | `model="ep-20240526112518-f2m5k"`，AK/SK 从环境变量 | `src/provider.rs`：豆包 / Ark 走 `POST {api_base}/chat/completions` + `Authorization: Bearer <API Key>`；默认 Base `https://ark.cn-beijing.volces.com/api/v3`、默认模型 `ep-20240526112518-f2m5k` |
| `js/test.js` `saySth` | 开头 `setInterval` 每 500ms 让 NPC `moveTowardCharacter($gameMap.event(7))`，共 25 次后 `clearInterval` | `src/sim.rs`：500ms 节拍，朝事件 7 逐格移动（到点即停），日志逐拍记录；25 拍上限与 `clearInterval` 语义一致 |
| `js/test.js` 回复处理 | `JSON.parse` 回复；有 `next_action` → `$gamePlayer.requestBalloon(3)`（♪），不展示选项；否则 `$gameMessage.setChoices(choices, 2, 2)`，回调 `n==2` 显示"好的，回见"结束，其他递归 `saySth` | `src/prompt.rs` + `src/ui.rs`：容错解析（```json 代码块、前后缀文本、非 JSON 降级为普通回复）；无 next_action 时规范化 3 项且末项"没事了"；第 3 项只显示"好的，回见"不再请求；其他选项重新走 `saySth`（移动 + 请求） |
| `js/test.js` 注释列出的 RMMZ API | `moveStraight(2/4/6/8)`、`jump(0,0)`、`requestBalloon(1..10)`、`moveTowardCharacter`、`eraseEvent` 等 | 工作台动作面板：`▶ saySth 移动`、`npc.jump(0, 0)`、玩家 jump、朝玩家移动、`requestBalloon(1–10)` 全部可点，实时反映在 Cairo 场景与 RMMZ API 调用日志 |
| `js/libs/ollama.js` | 上游打包的浏览器端 Ollama JS 客户端（`test.js` 实际未调用） | 原生版提供真正的 Ollama 后端：`POST {api_base}/api/chat`，`stream:false`，取 `message.content` |

### 上游缺失资源与界面说明（如实披露）

- 上游仓库只有 `index.html`、`js/test.js`、`js/libs/ollama.js`、`server/main.py`、`README.md`、`LICENSE`，而 `index.html` 引用的 `css/game.css`、`js/main.js`、`icon/icon.png` 不在仓库中，且缺少 RPG Maker MZ 运行时，因此**上游 demo 本身无法独立运行，也没有可照抄的成品界面**。
- 原生工作台界面是依据 `server/main.py` 与 `js/test.js` 的交互语义设计的 Fluent Light 风格：左侧为 12×8 Cairo 场景预览 + 手动动作面板 + RMMZ API 日志，右侧为 NPC 对话/选项/动作条，外加设置与导出对话框。它不是对上游界面的像素复刻（上游无界面可复刻），请知悉。
- 导出按钮与 `--export-plugin` 会原样写出上游 `js/test.js` 到目标目录的 `test.js`（`assets/rmmz/test.js` 为上游原文）。上游 `test.js` 中 `fetch` 地址硬编码为 `http://127.0.0.1:8000/v1/completions`，如修改端口需自行在 RMMZ 工程里同步调整。
- 上游 CORS 仅允许 `https://blog.lemonhall.me`；原生服务为便于本地 `file://` 或任意本地页面调试，放宽为 `Access-Control-Allow-Origin: *`（只监听 127.0.0.1，不对外网开放）。
- 上游 Ark 使用 AK/SK 环境变量；原生版按火山方舟 OpenAI 兼容接口使用单一 API Key（Bearer）。也可在设置里切换 Ollama / OpenAI 兼容 / 本地演示（Mock，离线、确定性回复，仅用于演示与自动化测试，不是上游行为）。

## 功能特性

- **原生 GTK3 工作台**：1200×800，单窗口；标题栏实时显示本地服务状态/地址、提供方徽标、版本号与「导出 test.js」「设置」。
- **Cairo 场景预览**：12×8 草地/水池/小径；NPC 橙色、玩家蓝色、事件 7 金色旗；支持 NPC 逐拍斜向移动、jump 弧线、player jump、朝玩家移动、`requestBalloon(1–10)` 气泡、钓竿、唱歌音符与 NPC 对话气泡。
- **对话与选项**：玩家/ NPC 气泡卡片；带 `next_action` 的回复显示橙色徽标，不展示 options 并弹玩家 `requestBalloon(3)`；普通回复展示 3 个 choices，第 3 项灰色结束并输出「好的，回见」。
- **本地兼容服务**：默认 `127.0.0.1:8000`，可改端口；`GET /health`、`GET /api/state`、`POST /api/reset`、`POST /v1/completions`。
- **设置对话框**：提供方下拉（豆包/Ark、Ollama、OpenAI 兼容、Mock）随切换自动填入默认 Base/Model；API Key 密码框；端口 Spin 与请求地址联动；`move_on_say`、`balloon_on_action` 开关；system_prompt 编辑与恢复默认；保存立即生效（同端口保历史，改端口或改提示词按上游语义重建历史）。
- **导出与 CLI**：导出 `test.js`；`--serve [--port N]` 仅启动兼容服务；`--provider`、`--port`、`--ask <文本>`、`--export-plugin <目录>`、`--version/--help`。
- **数据目录**：`RMMZ_NPC_DATA_DIR` 优先；否则可执行文件旁可写目录；否则 `~/.config/rmmz-npc-native`。配置存于 `config.json`；环境变量 `RMMZ_PROVIDER/RMMZ_API_BASE/RMMZ_API_KEY/RMMZ_MODEL/RMMZ_PORT` 可覆盖。

## 构建

依赖：Rust 1.75+、GTK3 开发库（`libgtk-3-dev` / `gtk+-3.0` pkg-config）、Cairo、GLib、fontconfig 与 Noto Sans CJK 字体。网络依赖首次构建需联网获取 crates.io 包。

```bash
cargo build --release --offline   # 或去掉 --offline 首次拉取
./target/release/rmmz-npc-native
```

Debian/Ubuntu 打包（生成 deb、便携 tar.gz、源码 tar.gz 到 `dist/`）：

```bash
./build_deb.sh
```

## 使用

1. 启动后默认自动在本机 `127.0.0.1:8000` 启动兼容服务。
2. 点击「设置」选择提供方并填入 API Key / Endpoint（豆包默认模型 `ep-20240526112518-f2m5k` 为上游示例接入点，实际使用请换成自己的方舟 Endpoint），或选「本地演示（Mock，离线）」先体验交互。
3. 点击「你好啊」或输入内容发送；观察左侧 NPC 移动、气泡与动作，以及日志区的 RMMZ API 调用。
4. 需要给 RMMZ 工程使用时，点击「导出 test.js」或执行 `rmmz-npc-native --export-plugin <目录>`，将导出的 `test.js` 作为插件加载到 RPG Maker MZ 工程。
5. 仅需后端时：`rmmz-npc-native --serve --port 8000`。

## 目录结构

```
src/main.rs      CLI 入口
src/model.rs     Config / Message / 默认提示词 / 配置读写 / 环境变量覆盖
src/prompt.rs    NpcReply 容错解析与 choices 规范化（含单测）
src/provider.rs  mock / ollama / doubao(Ark) / openai 提供方
src/server.rs    本地 HTTP 兼容服务（TcpListener 线程）
src/sim.rs       RMMZ 移动/跳跃/气泡/动作语义模拟
src/theme.rs     Fluent Light GTK3 CSS
src/ui.rs        GTK3 + Cairo 工作台界面
assets/rmmz/test.js  上游插件原文（导出用）
assets/icons/    应用图标（512/256/128）
```

## 差异与限制

- 模型真实调用依赖外部 Ark/Ollama/OpenAI 服务与可用凭据；离线环境仅 Mock 可演示，未对真实 Ark 服务做线上验证。
- 上游 `moveTowardCharacter` 由 RMMZ 引擎按寻路逐帧执行；原生预览简化为 500ms 一拍逐格逼近并在到达后停止，仅用于可视化语义验证，不是完整 RMMZ 运行时。
- 上游没有可运行的界面与游戏资源，因此工作台场景（草地/水池/小径/人物造型）为原生自绘示意，非上游素材。
- 本软件仅用于本地调试与学习；RPG Maker MZ 及其运行时属各自权利人所有，本仓库不包含其任何资源。

## 许可证与上游声明

衍生自 `lemonhall/RMMZ_GPT_movement`，沿用 **MIT + NO CLAUDE License (MITNC-1.0)**，完整条款见 `LICENSE`（含 Section 2 NO CLAUDE EXCLUSION AND RESERVATION OF RIGHTS，任何再分发/衍生作品须继续受 Section 2 约束）。上游版权声明：Copyright (c) 2026 lemonhall。
