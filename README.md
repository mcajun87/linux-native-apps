# foobar2000 Plus（Linux 原生版）2.1.0

纯 **Rust + GTK3** 桌面音频播放器/工具，不含 Electron / WebView / Python。播放调用本机 `ffplay`，探测/标签/转码/响度分析调用 `ffmpeg`/`ffprobe`（依赖 `ffmpeg`）。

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
sudo apt install -y ./foobar2000-plus-native_2.1.0_amd64.deb
# 或
chmod +x foobar2000-plus-native_2.1.0_x86_64.AppImage
./foobar2000-plus-native_2.1.0_x86_64.AppImage
```

依赖：GTK3（Ubuntu 22.04/24.04 `libgtk-3-0`/`libgtk-3-0t64`）、`ffmpeg`、中文字体（`fonts-noto-cjk`，可选）。

## 截图

实机截图（Xvfb + ffplay 虚拟音频输出 + 真实转码/标签/响度分析）位于 `docs/screenshots/`：

- `01-main.png` 官方 foobox8 浅色风格主界面（按专辑分组）
- `02-playing.png` 真实播放状态、底部波形进度条与音频参数
- `07-effects.png` 10 段均衡器 / 前级 / 平衡 / ReplayGain 对话框
- `03-filter.png` 过滤搜索结果
- `04-tags.png` 标签编辑并真实写回
- `05-convert.png` MP3 转换完成
- `06-analysis.png` EBU R128 响度分析

## 四端说明

本分支保留此前已交付的 Android / iOS / Windows 源码与包；本次 2.1.0 为 Linux 桌面端在 2.0.0 官方 v2.25.10 外观基础上补入真实波形定位与音频效果，纯 GTK3 原生界面，无 WebView。
