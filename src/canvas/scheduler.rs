//! 任务调度器：用户可调并发；同账号同一时间只跑一个本地页面任务（语义对齐 core/scheduler.py）。

use crate::canvas::store::{self, CanvasHandle};
use crate::canvas::worker;
use std::time::Duration;

pub fn start_scheduler(h: CanvasHandle) {
    {
        let mut st = h.scheduler_started.lock().unwrap();
        if *st { return; }
        *st = true;
    }
    std::thread::spawn(move || loop {
        tick(&h);
        std::thread::sleep(Duration::from_millis(450));
    });
}

fn tick(h: &CanvasHandle) {
    loop {
        let (maxc, paused, auto_shutdown) = {
            let p = h.data.lock().unwrap();
            (p.settings.max_concurrency.max(1), p.settings.paused, p.settings.auto_shutdown)
        };
        if auto_shutdown {
            maybe_notify_finished(h);
        }
        if paused { break; }
        let busy: Vec<String> = {
            let p = h.data.lock().unwrap();
            p.tasks.iter().filter(|t| matches!(t.status.as_str(), "running" | "generating" | "downloading") && !t.account.is_empty())
                .map(|t| t.account.clone()).collect()
        };
        let active = busy.len();
        if active >= maxc as usize { break; }
        let next = {
            let mut p = h.data.lock().unwrap();
            let mut q: Vec<_> = p.tasks.iter().filter(|t| t.status == "queued" && !t.cancel_requested).cloned().collect();
            q.sort_by_key(|t| (t.created, t.id.clone()));
            q.into_iter().next()
        };
        let Some(task) = next else { break; };
        let Some((acc, _)) = h.pick_account(&task, &busy) else { break; };
        // 再确认任务仍为排队状态（期间可能被取消/删除）
        let valid = {
            let mut p = h.data.lock().unwrap();
            if let Some(t) = p.tasks.iter_mut().find(|t| t.id == task.id) {
                if t.status == "queued" && !t.cancel_requested {
                    t.status = "running".into();
                    t.stage = "启动中".into();
                    t.account = acc.id.clone();
                    t.account_name = acc.name.clone();
                    t.started = store::now_sec();
                    true
                } else { false }
            } else { false }
        };
        if !valid { continue; }
        h.bump();
        h.save_now();
        let h2 = h.clone();
        let tid = task.id.clone();
        let aid = acc.id.clone();
        std::thread::spawn(move || worker::run_task(h2, tid, aid));
    }
}

/// 上游为全部完成后 30 秒自动关机；Linux 原生版改为桌面通知，避免误关机（README 如实说明）。
fn maybe_notify_finished(h: &CanvasHandle) {
    let should = {
        let mut p = h.data.lock().unwrap();
        let any_active = p.tasks.iter().any(|t| matches!(t.status.as_str(), "queued" | "running" | "generating" | "downloading"));
        let has_tasks = !p.tasks.is_empty();
        if has_tasks && !any_active && p.settings.auto_shutdown && p.settings.auto_shutdown_t0 == 0 {
            p.settings.auto_shutdown = false;
            true
        } else { false }
    };
    if should {
        h.save_now();
        let _ = std::process::Command::new("notify-send")
            .arg("--app-name=豆包画布助手")
            .arg("全部任务已结束")
            .arg("所有排队/运行中的视频任务都已完成或结束。")
            .status();
    }
}