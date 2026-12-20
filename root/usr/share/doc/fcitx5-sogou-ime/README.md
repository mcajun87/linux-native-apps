# 搜狗风格中文输入法 v1.2.0

> Fcitx5 拼音/双拼 + 搜狗/社区 150 万词大词库 + 百度云拼音 + 搜狗风格圆角候选窗 + 原生 GTK3 设置面板

搜狗官方 Linux 版安装包 CDN 在当前环境返回 403，因此本包使用 Fcitx5 中文输入框架 + 搜狗风格皮肤与交互实现同等输入体验，**不是搜狗官方二进制**，也不依赖 Wine/Electron，常驻内存低。

## v1.2.0 更新内容
- **修复配置不生效**：1.1.0 把 `pinyin.conf` / `cloudpinyin.conf` 写成了 `[Pinyin]` / `[CloudPinyin]` 小节，Fcitx5 5.0.14 实际只读根级键，导致云拼音和分页设置全部被忽略；1.2.0 已改为根级 `CloudPinyinEnabled=True`、`PageSize`、`Prediction` 等并保留 `[Fuzzy]` 模糊音小节，实测 `Loaded addon pinyin` / `Loaded addon cloudpinyin`。
- **修复词库无法加载**：上游 2026 版 `CustomPinyinDictionary.dict` 已是 libime 1.1+ 的 v2（zstd 压缩）格式，Ubuntu 22.04 自带 libime 1.0.11 会报 `Invalid pinyin version` 并跳过；本包已解压并转换为 libime 1.0.x 兼容的 v1 二进制格式（51 MB），在 fcitx5 5.0.14 / libime 1.0.11 实测正常加载，22.04 与 24.04 均可用。
- **真正接通双拼**：设置面板可选全拼 / 双拼，内置小鹤、自然码、微软、紫光、智能ABC、拼音加加、中文之星 7 套方案；保存后自动把 Fcitx5 切换到 `pinyin` / `shuangpin` 输入法并写入 `ShuangpinProfile`。实测小鹤双拼输入 `nihc` 首选「你好」。
- **重做设置面板**：GTK3 原生界面，新增深/浅主题、横排/竖排、每页 5/7/9 候选、云拼音、联想预测、常用模糊音（z/zh、c/ch、s/sh、en/eng、in/ing）与 Emoji 开关；窄屏可滚动，底部按钮固定可见，一键「应用并重启输入法」。
- **修复环境变量与自启**：1.1.0 的 `environment.d` 误写 shell `export` 导致 systemd 忽略；1.2.0 改为 `KEY=VALUE` 并补全 `QT_IM_MODULES=wayland;fcitx`。同时写入 `~/.xprofile`、`~/.xinputrc`（`im-config -n fcitx5`）和 `~/.config/autostart/fcitx5-ime.desktop`。
- **修复已有 profile 不生效**：不再因为用户已有 `~/.config/fcitx5/profile` 而跳过，改为解析并合并已有输入法组，清除旧项后加入 `keyboard-us` + `pinyin`/`shuangpin`。
- **安装依赖与提权**：`Depends` 补上 `fcitx5-module-cloudpinyin`、`fcitx5-config-qt`、`fcitx5-frontend-gtk4`、`im-config`、`fonts-noto-cjk`，移除 22.04 不存在的 `fcitx5-frontend-qt6`；postinst 同时处理 `SUDO_USER` 与 `PKEXEC_UID`，安装后自动为当前桌面用户应用配置。

## 安装
```bash
sudo apt install ./fcitx5-sogou-ime_1.2.0_all.deb
```
安装脚本会自动为当前用户写入配置。**首次使用请注销并重新登录**（X11 会话立即生效；Wayland 会话需重新登录后由 `environment.d` 注入环境变量）。
之后按 `Ctrl+空格` 切换中英文；应用菜单打开「搜狗风格输入法设置」或终端执行 `sogou-ime-config` 可切换主题、横竖排、每页候选数、全拼/双拼方案与输入增强。

命令行：
```bash
sogou-ime-setup --status   # 查看当前生效配置摘要
sogou-ime-setup            # 重新应用配置并重载输入法
fcitx5-diagnose            # 排查输入法环境（可选）
```

## 内容清单
| 组件 | 位置 | 说明 |
|---|---|---|
| 大词库 | `/usr/share/fcitx5/pinyin/dictionaries/CustomPinyinDictionary.dict` | 约 1,498,781 词条，51 MB，v1 格式 |
| 深色主题 | `/usr/share/fcitx5/themes/Sogou-Dark` | 9-slice 圆角深色面板 + 蓝色高亮胶囊 |
| 浅色主题 | `/usr/share/fcitx5/themes/Sogou-Light` | 圆角白色面板 + 蓝色高亮胶囊 |
| 设置面板 | `/usr/bin/sogou-ime-config` | GTK3 原生，无 Electron/WebView |
| 配置脚本 | `/usr/bin/sogou-ime-setup` | 写 Fcitx5 配置、环境变量、自启并重载 |
| 默认配置 | `/etc/skel/.config/fcitx5/...` | 根级键格式的 pinyin/cloudpinyin/classicui/profile |

## 词库来源
词库来自 GitHub 开源项目 `wuhgit/CustomPinyinDictionary`（汇总第三方输入法词库、成语、诗歌、地名、常见人名等并去重，GFDL / CC-BY-SA）。搜狗官网 `.scel` 细胞词库为私有格式且官网下载在本环境受限，因此使用上述已转换好的 Fcitx5 `.dict` 词库；如需更多专业词库，可在 Fcitx5 配置 → 拼音 → 词典中导入 `.dict` 或 `.scel`。

## 实测记录（Ubuntu 22.04 / fcitx5 5.0.14 / libime 1.0.11）
- 全拼输入 `nihao`：深色横排候选窗显示「1.你好 2.云拼音占位 3.你 4.尼 5.泥 6.妮 7.逆」；
- 双拼（小鹤）输入 `nihc`：浅色竖排候选窗显示「1.你好」及其余候选；
- 设置面板点击「应用并重启输入法」后 `settings.json` 正确落盘并提示「已应用并重启输入法：深色 · 全拼 · 每页 7 个候选」；
- `pinyin.conf` / `cloudpinyin.conf` 保留根级键，`fcitx5` 日志无配置报错与词库加载报错。

## 故障排查
- **Ctrl+空格没反应**：确认已注销重新登录；执行 `im-config -n fcitx5 && sogou-ime-setup` 后重试；Wayland 下请确认 `/etc/environment.d` 或 `~/.config/environment.d/90-fcitx5.conf` 中的 `QT_IM_MODULES=wayland;fcitx` 已由会话读取。
- **英文应用里无法输入中文**：GTK/Qt 应用使用 `GTK_IM_MODULE=fcitx` / `QT_IM_MODULE=fcitx`；XWayland 旧应用可尝试 `sogou-ime-setup` 后重启应用。
- **云拼音占位不更新**：当前网络无法访问百度云拼音接口时会自动回退本地词库，可在设置面板关闭云拼音。
