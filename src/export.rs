//! 导出为 Trae Skill 包（对应 export_skill.ps1）。

use crate::config;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

const SKILL_MD: &str = r#"---
name: daily-checkin
description: Set up and run a Linux native daily auto-checkin tool that claims AI app credits (Trae CN, Qoder CN, WorkBuddy, Doubao, Tuanjie Cowork). Use when the user says 签到, 领积分, 自动签到 or wants daily point claiming. Linux desktop only (pure Rust + GTK3 native app).
---

# Daily Checkin Setup (Linux 原生版)

Claim daily credits from AI desktop apps automatically. Everything runs locally
via Chrome DevTools Protocol — no account passwords are read or stored.

## Steps

1. **Prerequisites** — Linux desktop with GTK3 (`libgtk-3-0` / `libgtk-3-0t64`),
   `xdg-utils`, and `fonts-noto-cjk`. The app is a native binary, no Node.js or
   Python needed at runtime.

2. **Install binary** — copy `assets/daily-checkin` to `~/.local/bin/daily-checkin`
   and `chmod +x ~/.local/bin/daily-checkin`. Config dir is
   `~/.config/daily-checkin/` (override with `DAILY_CHECKIN_HOME`).

3. **Configure** — run `daily-checkin --detect`. It scans running processes,
   common install dirs / PATH and `.desktop` entries, then generates or repairs
   `~/.config/daily-checkin/apps_config.json`; undetected apps are disabled.
   Set each app's `exe` to the real Linux executable (or a launcher that
   accepts `--remote-debugging-port=<port>`). Only edit `exe`, `enabled`,
   `port` unless the user asks for rule changes.

4. **Register automation** — run `daily-checkin --install`. It writes
   `~/.config/systemd/user/daily-checkin.{service,timer}` (+ `--user` enable), plus
   `~/.config/autostart/daily-checkin.desktop` for the logon trigger (same two
   triggers as the original: logon + daily 10:05). Use
   `daily-checkin --install --time 09:30` for a fixed daily time; remove with
   `daily-checkin --uninstall`.

5. **First run** — run `daily-checkin --mode run --force`, then read
   `~/.config/daily-checkin/logs/checkin.log` and report each app's `RESULT` line.
   Native GUI dashboard: run `daily-checkin` (toggles, per-app runs, rule editor,
   live log, export Skill).

## Interpreting results

- `OK / ALREADY` — claimed or already claimed today. Success.
- `NOTFOUND` — no checkin entry found this run. Usually means the daily popup
  did not appear (already consumed or no activity). NOT a failure.
- `CLICKED ... UNVERIFIED` — clicked but the completion text was not seen.
  Usually fine; next day's run will confirm via ALREADY.
- `SKIP (already running without debug port)` — the app was already open, the
  tool refuses to touch user-owned instances.

## Constraints

- Never kill user-launched app instances; only the tool closes apps it started.
- Do not run two checkin passes concurrently (per-app stamps + single-run lock).
- Qoder credits refresh at 10:00 UTC+8; `refreshAt` skips earlier runs.
- `apps_config.json` contains machine-specific paths — never commit it.

Details, per-app quirks and troubleshooting: [references/apps.md](references/apps.md)
"#;

const APPS_MD: &str = r#"# Supported Apps Reference (Linux 原生版)

| App | process | port | checkin mechanism | notes |
| --- | --- | --- | --- | --- |
| Trae CN | `Trae CN` | 9410 | CDP 扫描「签到」按钮并真实点击，`done` 复验 | Electron；Linux 版把 `exe` 指向真正接受 `--remote-debugging-port` 的可执行文件 |
| Qoder CN | `Qoder CN` | 9411 | openers：`打开用户菜单` → `权益中心` → iframe 弹窗 `领取` | `refreshAt: "10:05"`（每天 10:00 UTC+8 刷新）；CDP 每轮重新拉取 targets |
| WorkBuddy | `WorkBuddy` | 9413 | closed-shadow 气泡轮播（`bubble: true`），点圆点切卡找「领取/签到」 | 用 `localStorage['pcfc.lastClaimBjDay']` 验证到账 |
| 豆包 (Doubao) | `Doubao` | 9414 | 登录后左下角签到/领积分入口 | 指向真正接受调试端口的可执行文件，不是外层启动器 |
| Tuanjie Cowork | `cowork` | 9415 | 左下角每日签到卡「今日签到」，点击后自动消失 | `webview2: true` 需通过环境变量 `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=<port>` 启动；`lsKey` 兜底验证 |

## Linux 与 Windows 路径差异

- 原版 Windows 专用的 `uia`（UIAutomation）、`panel`（积分面板像素点击）、
  `clickcard`（窗口坐标点击）在 Linux 原生版里不执行，遇到时日志记
  `SKIP ... unsupported` 且不盖章；只有调试端口可用时仍走正版 CDP 流程。
- 进程名从 `/proc/<pid>/comm` 与命令行匹配，关闭时只清理工具自己启动的实例。
- 定时任务改为 systemd --user timer + XDG autostart（等价于原版登录 + 每天 10:05 双触发）。

## Result rules

- Each app keeps a per-day stamp `logs/lastrun_<app>.txt`. OK / ALREADY /
  NOTFOUND write the stamp; SKIP / FAIL / UNVERIFIED do not, so a later trigger retries.
- `notfoundRecheck` keeps a PENDING stamp and lets passive/next triggers relaunch a
  bounded number of times before locking the day.
- `refreshAt` apps are skipped before their refresh time.

## Troubleshooting

- `FAIL ... debug port never came up` — wrong `exe` path, or the app swallows launch args.
- Always `NOTFOUND` — entry text is server-driven; add the real button text to `actions`.
- Repeatedly `UNVERIFIED` — add the post-claim text to `done` or set `lsKey`.
- GUI dashboard: `daily-checkin` (native GTK3 window; no localhost web server).
"#;

fn write_file(zw: &mut ZipWriter<File>, name: &str, data: &[u8]) -> Result<(), String> {
    let opt = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    zw.start_file(name, opt).map_err(|e| e.to_string())?;
    zw.write_all(data).map_err(|e| e.to_string())?;
    Ok(())
}

pub fn export_skill(out: Option<&Path>) -> Result<(PathBuf, u64), String> {
    let zip_path = match out {
        Some(p) => {
            if p.is_dir() { p.join("daily-checkin-skill.zip") }
            else if p.extension().and_then(|x| x.to_str()) == Some("zip") { p.to_path_buf() }
            else { p.join("daily-checkin-skill.zip") }
        }
        None => config::dist_dir().join("daily-checkin-skill.zip"),
    };
    if let Some(parent) = zip_path.parent() { fs::create_dir_all(parent).map_err(|e| e.to_string())?; }
    let f = File::create(&zip_path).map_err(|e| e.to_string())?;
    let mut zw = ZipWriter::new(f);
    write_file(&mut zw, "daily-checkin/SKILL.md", SKILL_MD.as_bytes())?;
    write_file(&mut zw, "daily-checkin/references/apps.md", APPS_MD.as_bytes())?;
    write_file(&mut zw, "daily-checkin/assets/apps_config.example.json", config::EXAMPLE_JSON.as_bytes())?;
    // 附带当前可执行文件与 README，便于导入方直接复制使用
    if let Ok(exe) = std::env::current_exe() {
        if let Ok(bytes) = fs::read(&exe) {
            if bytes.len() < 40 * 1024 * 1024 {
                write_file(&mut zw, "daily-checkin/assets/daily-checkin", &bytes)?;
            }
        }
    }
    let readme = fs::read_to_string(config::home_dir().join("README.md")).unwrap_or_else(|_| include_str!("../README.md").to_string());
    write_file(&mut zw, "daily-checkin/assets/README.md", readme.as_bytes())?;
    zw.finish().map_err(|e| e.to_string())?;
    let kb = fs::metadata(&zip_path).map(|m| (m.len() + 1023) / 1024).unwrap_or(0);
    Ok((zip_path, kb))
}
