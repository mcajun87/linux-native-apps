# 搜狗风格中文输入法 v1.1.0（Fcitx5 + 搜狗大词库 + 原生 GTK3 设置面板）

Ubuntu 22.04/24.04 默认的 IBus 候选词少、界面朴素。本包一键配置原生 Fcitx5 输入法框架，并参考新版搜狗输入法 / 微信输入法 / 豆包输入法的外观与交互做了增强：

## 安装内容
- Fcitx5 框架 + 拼音引擎（全拼 / 双拼 / 模糊音 / emoji）+ 云拼音模块（默认百度云拼音）+ GTK3/GTK4/Qt5 前端 + 配置工具；
- **搜狗/社区大词库** `CustomPinyinDictionary.dict`（约 150 万词条，29 MB，安装到 `/usr/share/fcitx5/pinyin/dictionaries/`，全局生效）；
- 两套现代圆角候选窗主题：**Sogou-Dark（深色）**、**Sogou-Light（浅色）**，9-slice 圆角背景 + 蓝色高亮胶囊；
- 每页 7 个候选词、横向候选栏、滚轮翻页、云拼音、联想预测；
- 原生 GTK3 设置面板「搜狗风格输入法设置」（应用菜单可搜索），可切换深/浅候选窗主题、一键应用并重启输入法、跳转 Fcitx5 高级配置；
- 写入 GTK/QT/XMODIFIERS/SDL 输入法环境变量、`~/.config/environment.d`、`.xprofile`、`im-config` 和开机自启。

## 使用
1. 安装：`sudo apt install ./fcitx5-sogou-ime_1.1.0_all.deb`
2. 安装过程会自动为当前用户写入配置；**注销并重新登录**后生效。
3. 按 `Ctrl+空格` 切换中英文；在应用菜单打开「搜狗风格输入法设置」可切换深/浅主题；`fcitx5-configtool` 可继续调双拼方案、模糊音、按键等。
4. 终端可执行 `sogou-ime-setup` 重新应用配置。

## 词库说明
内置搜狗/社区综合大词库来自 GitHub 开源项目 `wuhgit/CustomPinyinDictionary`（汇总第三方输入法词库、成语、诗歌、地名、常见人名等并去重，约 1,498,781 词条），比 Ubuntu 默认拼音词库完整得多。搜狗官网细胞词库 `.scel` 为私有格式且官网下载在本环境受限，因此使用上述已转换好的 Fcitx5 `.dict` 词库；如需更多专业词库，可在 Fcitx5 配置 → 拼音 → 词典中导入 `.dict` 或 `.scel`。
