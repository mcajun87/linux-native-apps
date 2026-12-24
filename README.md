# foobar2000 Plus 2.2.0（Linux 桌面 + Android 1.4.1 原生版）

纯 **Rust + GTK3** 桌面音频播放器/工具，不含 Electron / WebView / Python。播放调用本机 `ffplay`，探测/标签/转码/响度分析调用 `ffmpeg`/`ffprobe`（依赖 `ffmpeg`）。

## 2.2.0：Monkey's Audio 压缩/解压/校验合并进 foobar2000 Plus + Android Material You 3 / M3 Expressive

- **不再拆分 Monkey's Audio 软件**：官方 Monkey's Audio 13.73 风格工具栏、文件列表、Options / File Info / 任务日志以及官方 MAC 13.72 引擎（`mac` + `libMAC.so.17`）全部并入 foobar2000 Plus；从「文件 → Monkey's Audio 无损工具…」直接打开内嵌工具窗口，与播放器同一进程，继续支持 WAV ⇄ APE 压缩 / 解压、快速/完整校验与标签写入。
- **Linux 外观不变**：保持 2.0/2.1 的官方 foobar2000 v2.25.10 汉化版 foobox8 浅色布局，不改成网页壳或其他风格。
- **Android 端加入 Material You 3**：Android 12+ 从系统壁纸动态调色板（`system_accent1_*` / `system_accent2_*`）取色，自动生成浅色/深色明暗层级、低对比描边与 Tonal 容器；支持系统深浅色初始化与手动切换并持久化。
- **Android 端 Material 3 Expressive**：34dp 大圆角渐变播放 Hero 卡、悬浮胶囊底部导航、Tonal 胶囊筛选（预设、播放模式）、28dp 圆角分组卡片、放大胶囊播放键、Source Han Sans 思源黑体随包分发。
- **Android 1.4.0 真正加入 Monkey's Audio 压缩功能**：Monkey 页不再只有解码，已扩为 **WAV → APE 五档压缩（Fast / Normal / High / Extra High / Insane）**、**APE → WAV 解压**、**快速校验**、**完整校验**，并保留官方 13.72 SDK `.ape` 流式解码播放与 16-bit PCM WAV 音量增益；新增 JNI 直接调用官方 `CompressFileW` / `DecompressFileW` / `VerifyFileW`，压缩时按机器核心数自动多线程（1–8 线程）。版本 1.4.0（versionCode 140，SDK 36，含 arm64-v8a / armeabi-v7a 两套 `libapejni.so`）。
- **Android 5 段均衡器**：5 段系统均衡器手动频段滑条（播放后实时生效并自动切换为自定义预设）。
- **Android 1.4.1 文件夹选择卡死修复**：选择音乐文件夹并确认后主线程曾同步递归扫描 SAF 目录、对每个文件重复调用 `nameOf` 排序、逐首读取头部/`MediaMetadataRetriever`，并把全部曲目一次性构造成视图，遇到大型音乐文件夹会触发 ANR/黑屏；1.4.1 将扫描与元数据读取全部移到后台线程并显示进度，用内存缓存名称排序，限制单次最多导入 1200 首，播放列表每批只渲染 100 行并提供「显示更多」分批加载；重新打开仍卡住的任务也会因不再阻塞主线程而正常恢复。
- **Android 验证边界**：当前环境没有 Android 模拟器或在线真机，1.4.0 已通过 Gradle `assembleRelease`、`aapt2 dump badging` 及双架构 `.so` 导出符号检查；压缩/解压/校验沿用 Linux 端已实测的官方 MAC 引擎与 API，但未附 Android 实机运行截图，需在真机安装后补验。
- **Android 1.3.1 错误修复**：修复切页返回后正在播放曲目标题/播放键/状态丢失、播放准备与 APE 解码状态被界面刷新覆盖、非 APE 首次播放不显示曲名、APE 顺序播放与随机/单曲模式不生效、顺序播放末曲不停止；移除未实际实现的“无缝”假开关；补全真实 SAF 文件夹递归导入；大文件仅读取 1 MB 头部避免 OOM；修复预设选择在未播放时不更新频段、低音强度标题不实时刷新、Monkey 文件信息切换页面后丢失。

## 2.1.0：加入真实波形进度条与音频效果（参考 UAPP 功能，保持 foobar2000 外观）

在 2.0.0 官方 foobox8 浅色布局基础上新增，外观不变，仅增强本地播放能力：

- **波形进度条**：底部播放栏改为真实解码波形（ffmpeg 解码后归一化为柱状振幅）；播放进度以绿色填充，点击或拖动波形直接调用 `ffplay -ss` 跳转，时间显示同步更新。
- **10 段图形均衡器**：31 / 62 / 125 / 250 / 500 / 1k / 2k / 4k / 8k / 16k Hz，±12 dB，另含前级（-24…+12 dB）、左右平衡与启用开关；通过 `ffplay -af` 的 `equalizer` / `volume` / `pan` 滤镜链实时生效，设置保存到 `~/.config/foobar2000-plus-native/audio.json`。
- **ReplayGain**：读取曲目 `REPLAYGAIN_TRACK_GAIN` 标签（缺失时回退 `REPLAYGAIN_ALBUM_GAIN`），通过 `volume` 滤镜应用；界面明确标注数据来源。
- **应用即生效**：在“编辑 → 音频效果（均衡器/ReplayGain）…”中点击“应用并立即生效”，会按当前进度重建 ffplay 滤镜链；暂停/继续与波形定位保持同步。
- **音频参数显示**：播放栏第二行显示真实 `FLAC · 44.1 kHz · 16-bit · 112 kbps` 等信息，由 ffprobe 探测。
- **边界说明**：ASIO、Bit-perfect、原生 DSD/DoP、USB DAC 独占、TIDAL/Qobuz 等依赖硬件或账号的能力未接入，也不做假开关。

## 2.0.0：对照官方 foobar2000 v2.25.10 汉化版重做

界面按本机官方 `C:\Program Files\foobar2000`（v2.25.10，foobox8 浅色主题）逐项还原：

- **顶部栏**：官方图标 + 菜单 `文件`、`编辑`、`视图`、`播放`、`媒体库`、`帮助` + 标题 `foobar2000 v2.25.10`，浅灰背景与右侧窗口按钮。
- **左侧栏**：`搜索媒体库` 入口、过滤输入框及匹配计数、四个播放列表标签行（`默认列表` / `艺术家` / `综合` / `其他`，带数量，选中灰底），白底浅分隔线。
- **右侧播放列表**：浅灰表头 `封面 / 状态 / # / 标题 / 艺术家`；按专辑/艺术家分组，绿色分组标题（`专辑 | 艺术家`）与绿色分隔线；封面列 136×136 专辑图（自动读取文件夹内 `cover/folder/front/album` 图片，无封面时浅灰占位），状态列浅灰方块；专辑首行高约 140px、其余行 50px；双击播放、选中浅蓝。
- **播放控制栏**：播放时底部出现：⏮ ▶/⏸ ⏹ ⏭、`艺术家 — 标题`、`当前 / 总时长`、绿色进度条；暂停使用 `SIGSTOP/SIGCONT`，停止结束 `ffplay`；播放结束自动下一首；未播放时隐藏，保持官方空列表外观。
- **功能对话框（2.0）**：标签编辑（读取/无损写回 Title/Artist/Album/Genre/Date/Track/Comment）、格式转换（FLAC/MP3/WAV/OGG/Opus/AAC，实时日志+进度条）、音频分析（EBU R128 响度 + ffprobe 详情）、首选项、关于。全部延续浅灰/白色原生对话框风格，不伪造未接入能力。

未接入：Windows 专用组件（ASIO、DSD Processor、在线歌词源等）；Bit-perfect、原生 DSD/DoP、USB DAC 独占与流媒体账号；APE 解码与原版专属 DSP 未内置（取决于系统 ffmpeg 能力）。

## 功能

- **播放列表**：添加多文件/整个文件夹；ffprobe 读取标题、艺术家、专辑、音轨号、时长、格式；按专辑分组；过滤即时搜索；标签页切换；清空列表。
- **播放**：`ffplay` 真实播放；上一首/下一首、暂停/继续、停止、自动下一首；真实波形进度条支持点击/拖动定位；10 段图形均衡器、前级、左右平衡、ReplayGain 标签增益实时生效。
- **标签编辑**：`ffmpeg -c copy -metadata` 无损重封装并原子替换，写回后刷新列表。
- **格式转换**：FLAC 无损 / MP3（128–320k）/ WAV PCM 16bit / OGG Vorbis / Opus / AAC M4A；选中项或全部；输出到源目录或指定目录；若目标文件已存在或与源文件同名，自动改名为 `xxx (converted).ext`，不会覆盖源文件。
- **音频分析**：EBU R128（Integrated LUFS / LRA / True Peak / Threshold）与完整 ffprobe 信息。
- 命令行：`foobar2000-plus-native --version`，可带音频文件/文件夹启动。

## 安装

```bash
sudo apt install -y ./foobar2000-plus-native_2.2.0_amd64.deb
# 或
chmod +x foobar2000-plus-native_2.2.0_x86_64.AppImage
./foobar2000-plus-native_2.2.0_x86_64.AppImage
```

依赖：GTK3（Ubuntu 22.04/24.04 `libgtk-3-0`/`libgtk-3-0t64`）、`ffmpeg`、中文字体（`fonts-noto-cjk`，可选）。

## 截图

实机截图（Xvfb + ffplay 虚拟音频输出 + 真实转码/标签/响度分析）位于 `docs/screenshots/`：

- `01-main.png` 官方 foobox8 浅色风格主界面（按专辑分组）
- `02-playing.png` 真实播放状态、底部波形进度条与音频参数
- `07-effects.png` 10 段均衡器 / 前级 / 平衡 / ReplayGain 对话框
- `08-monkey-tool.png` 内嵌 Monkey's Audio 工具（真实 WAV→APE 压缩完成，16.0% 压缩比）
- `03-filter.png` 过滤搜索结果
- `04-tags.png` 标签编辑并真实写回
- `05-convert.png` MP3 转换完成
- `06-analysis.png` EBU R128 响度分析

## 四端说明

本分支保留此前已交付的 Android / iOS / Windows 源码与包。2.2.0 将 Monkey's Audio 完整工具（WAV → APE 压缩、APE → WAV 解压、快速/完整校验）并入 foobar2000 Plus：Linux 通过内嵌官方 13.73 窗口使用 `mac`/`libMAC.so.17`，Android 1.4.1 通过 JNI 直接调用官方 MAC 13.72 静态库并接入 Material You 3 动态色与 Material 3 Expressive；Linux 桌面端继续保持官方 v2.25.10 foobox8 浅色外观，纯 GTK3 原生界面，无 WebView。
