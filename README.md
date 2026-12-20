# 图吧工具箱（纯 Rust + GTK3 原生版）v2.0.0

按 Windows 原版图吧工具箱 2026.08 界面重新制作：蓝青渐变、左侧 12 分类、顶部提示栏、三张硬件信息卡片 + 详细信息卡片、分类工具图标网格。

- 纯 Rust + GTK3，无 Electron / WebView / Python / 网页壳。
- 硬件信息实时读取 Linux 系统（DMI、/proc、DRM、lspci、lsblk、sysfs）。
- 工具网格单击显示说明，双击打开说明并执行 Linux 等价命令（lscpu/free/lsblk/sensors 等）展示真实输出。
- CLI：`toolbox-native --report`、`--version`。

构建：`cargo build --release --offline && ./build_deb.sh`
