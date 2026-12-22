# bilisync-native · Bili Sync Linux 原生版

> 按上游 [icezxf/bili-sync-cf](https://github.com/icezxf/bili-sync-cf)（commit `4ad70dd`）源码语义，使用 **纯 Rust + GTK3** 重做的 Linux 桌面客户端：把 B 站 UP 主投稿、收藏夹、稍后再看、合集、番剧自动下载到本地媒体库，并同步到移动云盘 139。  
> 无 Electron、无 WebView / WebKit、无 Python、无网页壳；全部界面由 GTK3 原生控件绘制，下载 / NFO / 弹幕 / 139 上传 / 二维码登录均为 Rust 实现。

| 项目 | 说明 |
| --- | --- |
| 版本 | 1.0.0（Linux 原生重做首版） |
| 技术栈 | Rust 2021 + GTK3（gtk-rs 0.18）/ reqwest 0.12(rustls) / serde / aes-cbc / md-5 / sha2 / sha1 / chrono / regex |
| 平台 | Linux x86_64（deb / 便携包 / 源码包） |
| 许可 | GPL-3.0-only（本重做实现；上游仓库未声明 LICENSE） |
| 上游源码 | https://github.com/icezxf/bili-sync-cf |
| 本仓库分支 | `bilisync-native`（属于 `mcajun87/linux-native-apps`） |

## 功能一览

- **仪表盘**：视频源 / 视频记录 / 云盘映射 / 任务记录 / 日志统计，最近任务、待处理队列、系统状态（Cookie / 139 Authorization / 同步引擎），更新记录，扫码登录入口，一键立即同步。
- **视频源管理**：按上游 `sources` 模型支持 UP 主投稿、收藏夹、稍后再看、合集 / 系列、番剧季度；添加 / 编辑 / 删除源，过滤条件（包含关键词、黑名单、白名单、合集类型、最短/最长时长、发布晚于/早于、仅同步指定 bvid、番剧指定季度），下载与同步选项 12 项，启用/暂停；点击「获取名称」通过 B 站接口自动解析源名称；外部平台源（YouTube / 抖音 / TikTok / 漫画 / 课程）保留配置，同步时记警告跳过。
- **同步引擎**：处理待删除视频 / 待刷新弹幕 / 下载任务队列 → 枚举源内视频（投稿翻页、收藏夹分页、稍后再看、合集、番剧）→ 关键词 / 时长 / 日期 / 指定视频过滤 → 去重（已同步 / 已删除跳过，失败可重试）→ 下载 → 生成 NFO 与封面 → 生成弹幕 ASS → 上传 139 云盘（分片 PUT + 合并）或仅保存本地 → 清理本地文件（可配置保留）→ 记录日志、任务摘要与下载任务记录；支持手动取消、扫描源侧已删除视频入队。
- **下载**：B 站 `playurl` 渐进 MP4（`fnval=0&qn=64&platform=html5`，番剧走 `/pgc/player/web/playurl?ep_id=`）；仅音频 / 仅 M4A 走 `fnval=16` DASH 音频保存 `.m4a`；支持多 P 分集与番剧剧集命名模板。
- **NFO / 弹幕 / 封面**：按上游语义生成 movie / episode NFO；封面下载为 jpg；B 站弹幕 protobuf 拉取并转换为 ASS 字幕（含基础样式与时间轴）。
- **移动云盘 139**：原生实现 `mcloud-sign` 签名、目录列举 / 创建、5MB 分片上传与合并、批量回收站删除 / 任务查询、直链获取；手机 App 扫码登录（二维码由自写纯 Rust QR 编码器生成，GTK DrawingArea 原生绘制），成功后自动保存 `mobile139_auth`。
- **B 站扫码登录**：Passport 网页二维码生成与轮询，成功后自动保存 `SESSDATA` / `bili_jct` / `buvid3` / `buvid4` / `DedeUserID` 等 Cookie 到设置。
- **视频管理**：平台分段筛选（全部 / B站 / YouTube / 抖音 / TikTok）、标题 / UP 主 / 视频 ID 搜索、排序、状态与视频源筛选、每页条数、3 列封面卡片、待处理 / 已同步 / 已删除 / 失败状态徽标；批量删除、批量刷新弹幕、批量重置同步；视频详情展示元数据、本地文件（存在 / 已清理，可打开）、云盘映射文件，以及刷新弹幕、重置同步、打开本地文件、删除视频、打开原视频（调用系统默认浏览器）。
- **任务队列**：当前同步进度条、进度计数、结果摘要、可取消；最近任务记录与单任务日志查看 / 导出 / 复制；待删除视频、待刷新弹幕、待迁移源目录队列；下载任务记录与清空已完成。
- **系统日志**：全部 / 信息 / 警告 / 错误 / 调试级别筛选，导出 CSV（带 BOM，可直接用 Excel 打开）。
- **设置**：完整复用上游 19 个分组、185 个设置项的动态渲染（文本 / 数字 / 开关 / 密码 / 多行文本 / 下拉选择），支持跨分组搜索；修改保存到本机 `state.json`；数据库管理页提供清理日志、清理任务记录、清空队列历史、清空 AI 历史、清理孤立 / 墓碑、优化存储、清理全部历史。
- **深色 / 浅色主题**：默认深色，设置页右上角一键切换浅色，配色对齐上游珊瑚渐变主色（`#ED6D6B → #F0B076`）。
- **通知**：Webhook / 企业微信机器人推送（按渠道开关、最小视频数阈值触发）。
- **CLI**：与桌面界面共用同一份 `state.json`，支持 `--sync`、`--list-sources`、`--list-videos`、`--add-source`、`--resolve`、`--set`、`--export-logs`、`--dump-schema`、`--dump-css`、`--dump-state`、`--version`、`--help`。

## 截图

正式交付包 `截图/` 目录提供：仪表盘（深色）、视频管理、视频详情、视频源列表、添加视频源、源名称自动获取、任务队列、任务日志、系统日志、设置-文件命名、设置-数据库管理、深色主题切换提示、扫码登录、扫码登录成功、浅色仪表盘、浅色设置。

## 构建

环境：Rust 1.75+、GTK3 开发库（`libgtk-3-dev`）、`dpkg-deb`。

```bash
cargo build --release --offline
./build_deb.sh          # 生成 dist/bilisync-native_1.0.0_amd64.deb 与便携/源码 tar.gz
cargo test --offline    # 6 项单元测试
```

离线依赖：`gtk 0.18`、`glib 0.18`、`gdk 0.18`、`gdk-pixbuf 0.18`、`serde/serde_json`、`base64 0.22`、`reqwest 0.12(blocking,json,rustls-tls)`、`aes 0.8`、`cbc 0.1`、`md-5 0.10`、`sha2 0.10`、`sha1 0.10`、`hex 0.4`、`chrono 0.4`、`regex 1`、`percent-encoding 2`、`rand 0.8`。

## 安装与运行

```bash
sudo apt install ./bilisync-native_1.0.0_amd64.deb
bilisync-native
```

便携包解压后执行 `./run.sh`。配置默认位于 `~/.config/bili-sync-native/state.json`（权限 600），可用环境变量 `BILI_SYNC_CONFIG_DIR` 覆盖；默认下载目录 `~/Videos/BiliSync`（设置项 `local_download_dir` 或 `BILI_SYNC_DOWNLOAD_DIR` 可覆盖）。

首次使用：打开「设置 → B站凭证 / 移动云盘(139)」或在仪表盘点击「扫码登录（B站 / 移动云盘）」，在弹出窗口中分别点击「生成二维码」并用手机 App 扫码；凭据只保存在本机 `state.json`（权限 600）。随后到「视频源」添加要同步的 UP 主 / 收藏夹 / 番剧，点击「立即同步」即可。

## 与上游 bili-sync-cf 的差异（如实说明）

上游由 Cloudflare Worker + D1 数据库 + 浏览器管理面板（`src/index.html`）与 Python 同步脚本（`scripts/sync.py`，依赖 yt-dlp）构成。本 Linux 原生版把管理面板与同步引擎重做为纯 Rust + GTK3 桌面程序，状态存储由 D1 改为本机 `state.json`：

- **已实现**：B 站 5 类源（投稿 / 收藏夹 / 稍后再看 / 合集 / 番剧）枚举与过滤、B 站渐进 MP4 与 DASH 音频下载、多 P/番剧命名、NFO、封面、弹幕 ASS、139 云盘目录 / 分片上传 / 删除、B 站与 139 扫码登录、设置 185 项动态表单、视频 / 源 / 队列 / 日志 / 仪表盘页面、数据库清理、Webhook 与企业微信通知、CSV 日志导出、CLI。
- **未移植**：YouTube / 抖音 / TikTok / 漫画 / 课程等外部平台提取器（上游依赖 yt-dlp 或平台专用逻辑），同步时会在日志中警告并跳过；云盘 `/file/move` 目录迁移（`pending_source_moves` 记录警告）；AI 重命名与 AI 字幕（设置可保存但不调用 AI）；Server酱等其他通知渠道（仅保留配置）；验证码 / 风控自动处理；上游 `D1` 迁移到单文件 JSON，已移除数据库状态在清理后仅保留本地记录语义。
- **界面**：布局与交互按上游管理面板语义重写为 GTK3 桌面形态，未逐像素复刻网页；无内嵌播放器（点击「打开原视频」调用系统浏览器）；封面缩略图异步下载并缓存于配置目录 `covers/`。
- **网络**：需要能访问 B 站 API 与移动云盘 139；上游的 Cloudflare Worker 代理与 D1 绑定不适用。验证与回归测试使用本地 mock 服务覆盖了同步、上传、删除、NFO、弹幕、扫码登录成功链路。

## 安全与隐私

- 所有数据保存在本机配置目录；不包含遥测、统计或自更新。
- Cookie、139 Authorization 以 600 权限明文存于 `state.json`，请勿分享配置目录或截图中的凭据。
- 请仅同步你有权下载与备份的视频，遵守 B 站与移动云盘服务条款及当地法律。

## 致谢

业务语义与设置结构来自 icezxf 的 bili-sync-cf；本项目为独立的 Linux 原生 Rust 重做实现。

## 单元测试

```bash
cargo test --offline
```

覆盖：设置 schema 计数（19 组 185 项）、源相对目录与关键词过滤、139 签名向量、弹幕 protobuf 解码与 ASS 输出、NFO 生成、QR 编码器基本用例。