//! Linux 原生 MiniHIPS 追踪核心：ptrace 跟随命令及其子进程，拦截 open/openat/openat2，
//! 命中策略时把系统调用返回值改为 -EACCES，实现进程级文件访问拒绝。
use crate::model::{evaluate, normalize_path, Rule};
use serde::Serialize;
use std::collections::HashMap;
use std::ffi::CString;
use std::os::raw::{c_int, c_void};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::Arc;
use std::time::Duration;

#[derive(Clone, Debug, Serialize)]
pub struct TraceEvent {
    pub time: String,
    pub pid: i32,
    pub process: String,
    pub path: String,
    pub access: String,
    pub action: String,
    pub rule_id: String,
    pub rule_note: String,
}

#[derive(Clone, Debug)]
pub enum TraceMsg {
    Started { root_pid: i32 },
    Event(TraceEvent),
    Finished { exit_code: i32, error: Option<String> },
}

#[derive(Default)]
struct TraceeState {
    in_syscall: bool,
    deny_pending: bool,
}

const SYS_OPEN: i64 = 2;
const SYS_OPENAT: i64 = 257;
const SYS_OPENAT2: i64 = 437;

pub fn kill_group(root_pid: i32) {
    if root_pid > 1 {
        unsafe { libc::kill(-root_pid, libc::SIGKILL); }
    }
}

fn read_mem_string(pid: i32, addr: u64) -> String {
    if addr == 0 { return String::new(); }
    let mut buf = vec![0u8; 1024];
    let local = libc::iovec { iov_base: buf.as_mut_ptr() as *mut c_void, iov_len: buf.len() };
    let remote = libc::iovec { iov_base: addr as *mut c_void, iov_len: buf.len() };
    let n = unsafe { libc::process_vm_readv(pid, &local, 1, &remote, 1, 0) };
    if n > 0 {
        let end = buf[..n as usize].iter().position(|&b| b == 0).unwrap_or(n as usize);
        return String::from_utf8_lossy(&buf[..end]).to_string();
    }
    // 回退：逐字 PEEKDATA 读取
    let mut bytes = Vec::new();
    for i in 0..128usize {
        unsafe { *libc::__errno_location() = 0; }
        let word = unsafe { libc::ptrace(libc::PTRACE_PEEKDATA, pid, (addr + (i * 8) as u64) as *mut c_void, 0usize) };
        if word == -1 && unsafe { *libc::__errno_location() } != 0 { break; }
        for b in (word as usize).to_ne_bytes() {
            if b == 0 { return String::from_utf8_lossy(&bytes).to_string(); }
            bytes.push(b);
        }
    }
    String::from_utf8_lossy(&bytes).to_string()
}

fn proc_comm(pid: i32) -> String {
    std::fs::read_to_string(format!("/proc/{pid}/comm")).map(|s| s.trim().to_string()).unwrap_or_default()
}
fn proc_exe_name(pid: i32) -> String {
    std::fs::read_link(format!("/proc/{pid}/exe")).ok()
        .and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_string())).unwrap_or_default()
}
fn resolve_user_path(pid: i32, dirfd: i32, raw: &str) -> String {
    let joined = if raw.starts_with('/') {
        raw.to_string()
    } else {
        let base = if dirfd == libc::AT_FDCWD {
            std::fs::read_link(format!("/proc/{pid}/cwd")).ok()
        } else {
            std::fs::read_link(format!("/proc/{pid}/fd/{dirfd}")).ok()
        };
        match base {
            Some(b) => b.join(raw).to_string_lossy().to_string(),
            None => raw.to_string(),
        }
    };
    std::fs::canonicalize(&joined).map(|p| p.to_string_lossy().to_string()).unwrap_or_else(|_| normalize_path(&joined))
}

fn emit(tx: &Sender<TraceMsg>, rules: &[Rule], pid: i32, path: String, access: &str, action: &str, rule_id: &str) -> TraceEvent {
    let process = proc_comm(pid);
    let exe = proc_exe_name(pid);
    let note = rules.iter().find(|r| r.id == rule_id).map(|r| r.note.clone()).unwrap_or_default();
    let _ = exe;
    let ev = TraceEvent {
        time: chrono::Local::now().format("%H:%M:%S%.3f").to_string(),
        pid,
        process: if process.is_empty() { "?".into() } else { process },
        path,
        access: access.to_string(),
        action: action.to_string(),
        rule_id: rule_id.to_string(),
        rule_note: note,
    };
    let _ = append_event_log(&ev);
    let _ = tx.send(TraceMsg::Event(ev.clone()));
    ev
}

fn append_event_log(ev: &TraceEvent) {
    use std::io::Write;
    if let Ok(raw) = serde_json::to_string(ev) {
        if let Some(p) = crate::model::log_path().parent() { let _ = std::fs::create_dir_all(p); }
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(crate::model::log_path()) {
            let _ = writeln!(f, "{raw}");
        }
    }
}

pub fn run_traced(command: &str, rules: Vec<Rule>, tx: Sender<TraceMsg>, stop: Arc<AtomicBool>) -> Result<i32, String> {
    if command.trim().is_empty() { return Err("命令不能为空".into()); }
    let pid = unsafe { libc::fork() };
    if pid < 0 { return Err("fork 失败".into()); }
    if pid == 0 {
        unsafe {
            libc::setpgid(0, 0);
            if libc::ptrace(libc::PTRACE_TRACEME, 0, 0usize, 0usize) != 0 {
                libc::_exit(126);
            }
            libc::raise(libc::SIGSTOP);
            let sh = CString::new("/bin/sh").unwrap();
            let dash = CString::new("-c").unwrap();
            let cmd = CString::new(command).unwrap_or_else(|_| CString::new("true").unwrap());
            let argv = [sh.as_ptr(), dash.as_ptr(), cmd.as_ptr(), std::ptr::null()];
            libc::execvp(sh.as_ptr(), argv.as_ptr());
            libc::_exit(127);
        }
    }
    let mut status: c_int = 0;
    let w = unsafe { libc::waitpid(pid, &mut status, 0) };
    if w < 0 { return Err("waitpid 初始停止失败".into()); }
    if unsafe { libc::WIFEXITED(status) } {
        if unsafe { libc::WEXITSTATUS(status) } == 126 {
            return Err("ptrace 被系统策略禁止（检查 kernel.yama.ptrace_scope / 容器 seccomp）".into());
        }
        return Err("子进程在进入跟踪前退出".into());
    }
    let opts = (libc::PTRACE_O_TRACESYSGOOD | libc::PTRACE_O_TRACEFORK | libc::PTRACE_O_TRACEVFORK
        | libc::PTRACE_O_TRACECLONE | libc::PTRACE_O_TRACEEXEC | libc::PTRACE_O_EXITKILL) as usize;
    unsafe { libc::ptrace(libc::PTRACE_SETOPTIONS, pid, 0usize, opts); }
    let _ = tx.send(TraceMsg::Started { root_pid: pid });
    // 子进程初始 SIGSTOP 已消费，开始系统调用跟踪
    unsafe { libc::ptrace(libc::PTRACE_SYSCALL, pid, 0usize, 0usize); }
    let mut states: HashMap<i32, TraceeState> = HashMap::new();
    states.insert(pid, TraceeState::default());
    let mut root_done = false;
    let mut root_exit = 0i32;
    let mut kill_sent = false;

    loop {
        if stop.load(Ordering::Relaxed) && !kill_sent {
            kill_group(pid);
            kill_sent = true;
        }
        let mut status: c_int = 0;
        let w = unsafe { libc::waitpid(-1, &mut status, libc::__WALL) };
        if w < 0 {
            let e = std::io::Error::last_os_error();
            if e.raw_os_error() == Some(libc::EINTR) { continue; }
            if e.raw_os_error() == Some(libc::ECHILD) { break; }
            return Err(format!("waitpid 失败: {e}"));
        }
        let p = w;
        if unsafe { libc::WIFEXITED(status) } || unsafe { libc::WIFSIGNALED(status) } {
            let code = if unsafe { libc::WIFEXITED(status) } { unsafe { libc::WEXITSTATUS(status) } } else { 128 + unsafe { libc::WTERMSIG(status) } };
            states.remove(&p);
            if p == pid {
                root_done = true;
                root_exit = code;
                kill_group(pid);
            }
            continue;
        }
        if !unsafe { libc::WIFSTOPPED(status) } { continue; }
        let sig = unsafe { libc::WSTOPSIG(status) };
        let event = (status >> 16) & 0xffff;
        if sig == (libc::SIGTRAP | 0x80) {
            // 系统调用入口/出口
            let st = states.entry(p).or_default();
            if !st.in_syscall {
                st.in_syscall = true;
                st.deny_pending = false;
                let mut regs: libc::user_regs_struct = unsafe { std::mem::zeroed() };
                if unsafe { libc::ptrace(libc::PTRACE_GETREGS, p, 0usize, &mut regs as *mut _ as *mut c_void) } == 0 {
                    let sc = regs.orig_rax as i64;
                    if sc == SYS_OPEN || sc == SYS_OPENAT || sc == SYS_OPENAT2 {
                        let (dirfd, addr, flags) = match sc {
                            SYS_OPEN => (libc::AT_FDCWD, regs.rdi, regs.rsi),
                            SYS_OPENAT => (regs.rdi as i32, regs.rsi, regs.rdx),
                            _ => (regs.rdi as i32, regs.rsi, 0u64),
                        };
                        let raw = read_mem_string(p, addr);
                        if !raw.is_empty() {
                            let path = resolve_user_path(p, dirfd, &raw);
                            let access = if (flags as i32) & (libc::O_WRONLY | libc::O_RDWR | libc::O_CREAT | libc::O_TRUNC | libc::O_APPEND) != 0 { "write" } else { "read" };
                            let comm = proc_comm(p);
                            let exe = proc_exe_name(p);
                            let dec = evaluate(&rules, &comm, &exe, &path, access);
                            emit(&tx, &rules, p, path, access, &dec.action, dec.rule_id.as_deref().unwrap_or(""));
                            if dec.action == "deny" {
                                st.deny_pending = true;
                                regs.orig_rax = u64::MAX; // -1：跳过真实系统调用
                                unsafe { libc::ptrace(libc::PTRACE_SETREGS, p, 0usize, &mut regs as *mut _ as *mut c_void); }
                            }
                        }
                    }
                }
            } else {
                st.in_syscall = false;
                if st.deny_pending {
                    st.deny_pending = false;
                    let mut regs: libc::user_regs_struct = unsafe { std::mem::zeroed() };
                    if unsafe { libc::ptrace(libc::PTRACE_GETREGS, p, 0usize, &mut regs as *mut _ as *mut c_void) } == 0 {
                        regs.rax = (-(libc::EACCES as i64)) as u64;
                        unsafe { libc::ptrace(libc::PTRACE_SETREGS, p, 0usize, &mut regs as *mut _ as *mut c_void); }
                    }
                }
            }
            unsafe { libc::ptrace(libc::PTRACE_SYSCALL, p, 0usize, 0usize); }
            continue;
        }
        if sig == libc::SIGTRAP && event != 0 {
            // fork/vfork/clone/exec 事件；继续当前 tracee，新子进程会单独报告 SIGSTOP
            unsafe { libc::ptrace(libc::PTRACE_SYSCALL, p, 0usize, 0usize); }
            continue;
        }
        if sig == libc::SIGSTOP && !states.contains_key(&p) {
            // 新 fork 出来的 tracee 第一次停止
            let opts2 = (libc::PTRACE_O_TRACESYSGOOD | libc::PTRACE_O_TRACEFORK | libc::PTRACE_O_TRACEVFORK
                | libc::PTRACE_O_TRACECLONE | libc::PTRACE_O_TRACEEXEC | libc::PTRACE_O_EXITKILL) as usize;
            unsafe { libc::ptrace(libc::PTRACE_SETOPTIONS, p, 0usize, opts2); }
            states.insert(p, TraceeState::default());
            unsafe { libc::ptrace(libc::PTRACE_SYSCALL, p, 0usize, 0usize); }
            continue;
        }
        if sig == libc::SIGTRAP {
            unsafe { libc::ptrace(libc::PTRACE_SYSCALL, p, 0usize, 0usize); }
            continue;
        }
        // 其他信号透传给 tracee
        unsafe { libc::ptrace(libc::PTRACE_SYSCALL, p, 0usize, sig as usize); }
    }
    let _ = root_done;
    let _ = tx.send(TraceMsg::Finished { exit_code: root_exit, error: if kill_sent { Some("已停止监控".into()) } else { None } });
    Ok(root_exit)
}

/// 供 CLI/界面预检：尝试短暂跟踪 `/bin/true`，确认 ptrace 可用。
pub fn ptrace_available() -> bool {
    let (tx, _rx) = std::sync::mpsc::channel();
    let stop = Arc::new(AtomicBool::new(false));
    let res = run_traced_quiet("/bin/true", tx, stop);
    res.is_ok()
}
fn run_traced_quiet(cmd: &str, tx: Sender<TraceMsg>, stop: Arc<AtomicBool>) -> Result<i32, String> {
    run_traced(cmd, Vec::new(), tx, stop).map(|_| 0)
}

pub fn sleep_ms(ms: u64) { std::thread::sleep(Duration::from_millis(ms)); }