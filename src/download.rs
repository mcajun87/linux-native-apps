//! 下载管理：后台线程下载、进度/速度、暂停/继续（HTTP Range 断点续传）、取消与镜像回退。
use crate::net;
use eframe::egui;
use crate::store::Transfer;
use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

#[derive(Clone)]
pub struct DlManager {
    pub state: Arc<Mutex<Vec<Transfer>>>,
    /// id -> 控制信号：1 暂停，2 取消
    pub ctl: Arc<Mutex<HashMap<u64, u8>>>,
}

pub struct Job {
    pub id: u64,
    pub repo: String,
    pub title: String,
    pub url: String,
    pub name: String,
    pub size: u64,
    pub dest_dir: PathBuf,
    pub mirror: Option<String>,
    pub token: Option<String>,
    pub tag: String,
}

fn now_ts() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

impl DlManager {
    pub fn new() -> Self {
        DlManager { state: Arc::new(Mutex::new(Vec::new())), ctl: Arc::new(Mutex::new(HashMap::new())) }
    }

    pub fn snapshot(&self) -> Vec<Transfer> {
        self.state.lock().map(|g| g.clone()).unwrap_or_default()
    }

    fn update<F: FnOnce(&mut Transfer)>(&self, id: u64, f: F) {
        if let Ok(mut g) = self.state.lock() {
            if let Some(t) = g.iter_mut().find(|t| t.id == id) {
                f(t);
            }
        }
    }

    fn signal(&self, id: u64, code: u8) {
        if let Ok(mut c) = self.ctl.lock() {
            c.insert(id, code);
        }
    }

    fn take_signal(&self, id: u64) -> u8 {
        self.ctl.lock().ok().and_then(|mut c| c.remove(&id)).unwrap_or(0)
    }

    pub fn pause(&self, id: u64) {
        self.signal(id, 1);
    }
    pub fn cancel(&self, id: u64) {
        self.signal(id, 2);
    }
    pub fn remove(&self, id: u64) {
        if let Ok(mut g) = self.state.lock() {
            g.retain(|t| t.id != id);
        }
    }

    /// 继续一个已暂停/失败的下载（使用已有 .part 文件续传）
    pub fn resume(&self, ctx: egui::Context, job: Job) {
        // 清除上一次暂停/取消遗留的控制信号，避免新线程立即退出
        if let Ok(mut c) = self.ctl.lock() {
            c.remove(&job.id);
        }
        let dest = job.dest_dir.clone();
        let _ = std::fs::create_dir_all(&dest);
        let part = dest.join(format!("{}.part", job.name));
        let done = std::fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
        let exists = self.state.lock().map(|g| g.iter().any(|t| t.id == job.id)).unwrap_or(false);
        if exists {
            self.update(job.id, |t| {
                t.status = "queued".into();
                t.message = String::new();
                t.done = done;
            });
        } else {
            let t = Transfer {
                id: job.id,
                repo: job.repo.clone(),
                title: job.title.clone(),
                name: job.name.clone(),
                url: job.url.clone(),
                size: job.size,
                done,
                status: "queued".into(),
                path: dest.join(&job.name).to_string_lossy().to_string(),
                message: String::new(),
                created: now_ts(),
                tag: job.tag.clone(),
            };
            if let Ok(mut g) = self.state.lock() {
                g.insert(0, t);
            }
        }
        self.spawn(ctx, job);
    }

    fn spawn(&self, ctx: egui::Context, job: Job) {
        let state = self.state.clone();
        let ctl = self.ctl.clone();
        std::thread::spawn(move || {
            run_job(ctx, state, ctl, job);
        });
    }
}

fn run_job(ctx: egui::Context, state: Arc<Mutex<Vec<Transfer>>>, ctl: Arc<Mutex<HashMap<u64, u8>>>, job: Job) {
    let set = |f: &dyn Fn(&mut Transfer)| {
        if let Ok(mut g) = state.lock() {
            if let Some(t) = g.iter_mut().find(|t| t.id == job.id) {
                f(t);
            }
        }
    };
    let _ = std::fs::create_dir_all(&job.dest_dir);
    let part: PathBuf = job.dest_dir.join(format!("{}.part", job.name));
    let final_path: PathBuf = job.dest_dir.join(&job.name);

    let mut urls: Vec<(String, bool)> = vec![(job.url.clone(), false)];
    if let Some(m) = job.mirror.as_deref() {
        if net::is_github_url(&job.url) && !m.trim().is_empty() {
            urls.push((net::mirror_url(m, &job.url), true));
        }
    }
    let mut last_error = String::from("下载失败");
    for (idx, (url, via_mirror)) in urls.iter().enumerate() {
        // 控制信号
        match ctl.lock().ok().and_then(|mut c| c.remove(&job.id)) {
            Some(1) => {
                set(&|t| t.status = "paused".into());
                ctx.request_repaint();
                return;
            }
            Some(2) => {
                let _ = std::fs::remove_file(&part);
                set(&|t| {
                    t.status = "cancelled".into();
                    t.done = 0;
                });
                ctx.request_repaint();
                return;
            }
            _ => {}
        }
        set(&|t| {
            t.status = "downloading".into();
            t.message = if *via_mirror { format!("镜像下载 · 尝试 {}", idx + 1) } else { String::new() };
            t.url = url.clone();
        });
        ctx.request_repaint();

        let offset = std::fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
        let a = net::agent(600);
        let mut req = a.get(url).set("User-Agent", net::UA).set("Accept", "*/*");
        if offset > 0 {
            req = req.set("Range", &format!("bytes={offset}-"));
        }
        if let Some(tok) = job.token.as_deref() {
            if !tok.is_empty() && url.contains("api.github.com") {
                req = req.set("Authorization", &format!("Bearer {tok}"));
            }
        }
        let resp = match req.call() {
            Ok(r) => r,
            Err(ureq::Error::Status(code, _)) => {
                last_error = format!("HTTP {code}");
                continue;
            }
            Err(e) => {
                last_error = format!("连接失败：{e}");
                continue;
            }
        };
        let status = resp.status();
        let total = resp
            .header("Content-Length")
            .and_then(|v| v.parse::<u64>().ok())
            .map(|len| if status == 206 { offset + len } else { len })
            .unwrap_or(job.size);
        if total > 0 {
            set(&|t| t.size = total);
        }
        let append = status == 206 && offset > 0;
        if !append {
            if let Err(e) = std::fs::File::create(&part) {
                last_error = format!("无法创建文件：{e}");
                continue;
            }
            set(&|t| t.done = 0);
        }
        let mut reader = resp.into_reader();
        let mut file = match std::fs::OpenOptions::new().create(true).append(append).write(true).open(&part) {
            Ok(f) => f,
            Err(e) => {
                last_error = format!("无法写入文件：{e}");
                continue;
            }
        };
        let mut done = if append { offset } else { 0 };
        set(&|t| t.done = done);
        let mut buf = vec![0u8; 64 * 1024];
        let mut last_paint = Instant::now();
        let mut interrupted = false;
        loop {
            // 控制信号检查
            let sig = ctl.lock().ok().and_then(|mut c| c.remove(&job.id));
            if let Some(code) = sig {
                drop(file);
                if code == 2 {
                    let _ = std::fs::remove_file(&part);
                    set(&|t| {
                        t.status = "cancelled".into();
                        t.done = 0;
                    });
                } else {
                    set(&|t| {
                        t.status = "paused".into();
                        t.done = done;
                    });
                }
                ctx.request_repaint();
                return;
            }
            match reader.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => {
                    if let Err(e) = file.write_all(&buf[..n]) {
                        last_error = format!("写入失败：{e}");
                        interrupted = true;
                        break;
                    }
                    done += n as u64;
                    if last_paint.elapsed().as_millis() >= 180 {
                        set(&|t| t.done = done);
                        ctx.request_repaint();
                        last_paint = Instant::now();
                    }
                }
                Err(e) => {
                    last_error = format!("网络中断：{e}");
                    interrupted = true;
                    break;
                }
            }
        }
        let _ = file.flush();
        drop(file);
        if interrupted {
            set(&|t| t.done = done);
            // 已写入部分保留，尝试镜像/重试；先简单记为失败并允许继续
            continue;
        }
        // 完整性检查
        if total > 0 && done < total {
            last_error = format!("下载不完整（{done}/{total} 字节）");
            set(&|t| t.done = done);
            continue;
        }
        // 处理同名文件
        let mut target = final_path.clone();
        if target.exists() {
            let stem = target.file_stem().and_then(|s| s.to_str()).unwrap_or("file").to_string();
            let ext = target.extension().and_then(|s| s.to_str()).map(|s| format!(".{s}")).unwrap_or_default();
            for i in 1..1000 {
                let cand = job.dest_dir.join(format!("{stem} ({i}){ext}"));
                if !cand.exists() {
                    target = cand;
                    break;
                }
            }
        }
        if let Err(e) = std::fs::rename(&part, &target) {
            last_error = format!("重命名失败：{e}");
            continue;
        }
        let target_s = target.to_string_lossy().to_string();
        set(&|t| {
            t.status = "complete".into();
            t.done = done;
            t.size = done.max(t.size);
            t.path = target_s.clone();
            t.message = if *via_mirror { "已完成（镜像）".into() } else { String::new() };
        });
        ctx.request_repaint();
        return;
    }
    // 全部来源失败
    set(&|t| {
        t.status = "failed".into();
        t.message = last_error.clone();
    });
    ctx.request_repaint();
}