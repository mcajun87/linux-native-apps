//! Wine 官方 Windows 客户端部署/启动逻辑（纯 Rust，不依赖 Python / zstd 命令行）。
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::os::unix::fs::PermissionsExt;

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Marker {
    pub exe: String,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub deployed_at: String,
}

pub fn data_dir() -> PathBuf {
    if let Ok(x) = std::env::var("XDG_DATA_HOME") {
        if !x.trim().is_empty() { return PathBuf::from(x).join("doubao-wine"); }
    }
    home().join(".local/share/doubao-wine")
}
pub fn home() -> PathBuf {
    std::env::var("HOME").map(PathBuf::from).unwrap_or_else(|_| PathBuf::from("/tmp"))
}
pub fn prefix_dir() -> PathBuf { data_dir().join("prefix") }
pub fn marker_path() -> PathBuf { data_dir().join("client.json") }
pub fn dest_dir() -> PathBuf { prefix_dir().join("drive_c/DoubaoOfficial") }

/// 在 PATH 中查找可执行文件。
pub fn which(name: &str) -> Option<PathBuf> {
    if name.contains('/') {
        let p = PathBuf::from(name);
        return if p.exists() { Some(p) } else { None };
    }
    let paths = std::env::var("PATH").unwrap_or_default();
    for d in paths.split(':') {
        if d.is_empty() { continue; }
        let p = Path::new(d).join(name);
        if p.is_file() { return Some(p); }
    }
    None
}

/// 返回 (wine 可执行文件路径, 名称)。
pub fn find_wine() -> Option<(String, PathBuf)> {
    for n in ["wine64", "wine", "wine-stable"] {
        if let Some(p) = which(n) { return Some((n.to_string(), p)); }
    }
    None
}

pub fn wine_version() -> String {
    let exe = find_wine().map(|(_, p)| p.to_string_lossy().to_string())
        .unwrap_or_else(|| "wine64".to_string());
    match Command::new(&exe).arg("--version").stdout(Stdio::piped()).stderr(Stdio::null()).output() {
        Ok(o) => String::from_utf8_lossy(&o.stdout).trim().to_string(),
        Err(_) => String::new(),
    }
}

pub fn wine_env_pairs() -> Vec<(String, String)> {
    let mut v = vec![
        ("WINEPREFIX".into(), prefix_dir().to_string_lossy().to_string()),
        ("WINEARCH".into(), "win64".into()),
        ("WINEDEBUG".into(), "-all".into()),
        ("WINEDLLOVERRIDES".into(), "winemenubuilder.exe=d".into()),
    ];
    if std::env::var("DISPLAY").is_err() && std::env::var("WAYLAND_DISPLAY").is_err() {
        v.push(("DISPLAY".into(), ":0".into()));
    }
    v
}
fn apply_env(cmd: &mut Command) {
    for (k, v) in wine_env_pairs() { cmd.env(k, v); }
}

pub fn load_marker() -> Option<Marker> {
    let data = fs::read_to_string(marker_path()).ok()?;
    let m: Marker = serde_json::from_str(&data).ok()?;
    if m.exe.trim().is_empty() { return None; }
    Some(m)
}

pub fn save_marker(exe: &Path, source: &str) -> Result<(), String> {
    fs::create_dir_all(data_dir()).map_err(|e| format!("创建数据目录失败：{}", e))?;
    let _ = fs::set_permissions(data_dir(), fs::Permissions::from_mode(0o700));
    let m = Marker {
        exe: exe.to_string_lossy().to_string(),
        source: source.to_string(),
        deployed_at: chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
    };
    let s = serde_json::to_string_pretty(&m).map_err(|e| e.to_string())?;
    let mp = marker_path();
    fs::write(&mp, s).map_err(|e| format!("写入 client.json 失败：{}", e))?;
    let _ = fs::set_permissions(&mp, fs::Permissions::from_mode(0o600));
    Ok(())
}

fn scan_dir(root: &Path, depth: usize, best: &mut Option<(u8, PathBuf)>) {
    if depth > 5 { return; }
    let rd = match fs::read_dir(root) { Ok(r) => r, Err(_) => return };
    for ent in rd.flatten() {
        let p = ent.path();
        let name = ent.file_name().to_string_lossy().to_string();
        let ft = match ent.file_type() { Ok(f) => f, Err(_) => continue };
        if ft.is_dir() {
            let low = name.to_ascii_lowercase();
            if matches!(low.as_str(), "cache" | "code cache" | "gpucache" | "temp" | "tmp" | "logs" | "crashpad" | "dawncache" | "dawngraphitecache" | "shadercache") { continue; }
            scan_dir(&p, depth + 1, best);
        } else if ft.is_file() {
            let low = name.to_ascii_lowercase();
            if low == "doubaowork.exe" || low == "doubao.exe" {
                let rank = if low == "doubaowork.exe" { 2 } else { 1 };
                let better = match best { Some((r, _)) => rank > *r, None => true };
                if better { *best = Some((rank, p)); }
            }
        }
    }
}

/// 扫描已安装的官方客户端（优先 DoubaoWork.exe，其次 Doubao.exe）。
pub fn scan_installed() -> Option<PathBuf> {
    let mut best: Option<(u8, PathBuf)> = None;
    let dest = dest_dir();
    if dest.exists() { scan_dir(&dest, 0, &mut best); }
    if best.is_none() {
        let dc = prefix_dir().join("drive_c");
        for sub in ["Program Files", "Program Files (x86)", "users"] {
            let d = dc.join(sub);
            if d.exists() { scan_dir(&d, 1, &mut best); }
        }
    }
    best.map(|(_, p)| p)
}

pub fn init_prefix(log: &dyn Fn(String)) -> Result<(), String> {
    let (_, wine_path) = find_wine().ok_or_else(|| "未安装 Wine。请先安装 wine64 / winetricks（Ubuntu：sudo apt install wine64 winetricks；Arch：sudo pacman -S wine winetricks）".to_string())?;
    fs::create_dir_all(prefix_dir()).map_err(|e| format!("创建 Wine 前缀失败：{}", e))?;
    let wb = which("wineboot").map(|p| p.to_string_lossy().to_string()).unwrap_or_else(|| "wineboot".into());
    log(format!("初始化 Wine 前缀：{}（wineboot -u）…", prefix_dir().display()));
    let mut cmd = Command::new(&wb);
    cmd.arg("-u").stdout(Stdio::null()).stderr(Stdio::null());
    apply_env(&mut cmd);
    match cmd.status() {
        Ok(st) => log(format!("wineboot 完成（退出码 {}）", st.code().unwrap_or(-1))),
        Err(_) => {
            // wineboot 缺失时退回直接运行 wine 触发前缀创建
            let mut c2 = Command::new(&wine_path);
            c2.args(["cmd", "/c", "echo prefix-init"]).stdout(Stdio::null()).stderr(Stdio::null());
            apply_env(&mut c2);
            let _ = c2.status();
        }
    }
    Ok(())
}

fn is_tar_header(h: &[u8]) -> bool {
    h.len() >= 512 && &h[257..262] == b"ustar"
}

pub fn extract_tar_reader<R: Read>(reader: R, dest: &Path, log: &dyn Fn(String), label: &str) -> Result<usize, String> {
    fs::create_dir_all(dest).map_err(|e| format!("创建目标目录失败：{}", e))?;
    let mut ar = tar::Archive::new(reader);
    let entries = ar.entries().map_err(|e| format!("读取 TAR 失败：{}", e))?;
    let mut count = 0usize;
    for ent in entries {
        let mut e = match ent { Ok(e) => e, Err(e) => { if count > 0 { break; } else { return Err(format!("TAR 条目损坏：{}", e)); } } };
        match e.unpack_in(dest) {
            Ok(ok) => { if ok { count += 1; } }
            Err(e) => {
                if count > 100 { log(format!("跳过无法解包条目：{}", e)); continue; }
                return Err(format!("解包失败：{}", e));
            }
        }
        if count > 0 && count % 300 == 0 { log(format!("{}：已解包 {} 个文件…", label, count)); }
    }
    if count == 0 { return Err("TAR 内没有文件（不是有效载荷）".into()); }
    Ok(count)
}

/// 扫描文件中的 zstd 帧起始（magic 28 B5 2F FD），且剩余字节 ≥ 10MB。
pub fn scan_zstd_offsets(path: &Path, log: &dyn Fn(String)) -> Vec<u64> {
    let mut offs: Vec<u64> = Vec::new();
    let mut f = match File::open(path) { Ok(f) => f, Err(e) => { log(format!("打开文件失败：{}", e)); return offs; } };
    let total = f.metadata().map(|m| m.len()).unwrap_or(0);
    let chunk = 4 * 1024 * 1024usize;
    let mut buf = vec![0u8; chunk + 3];
    let mut carry: [u8; 3] = [0; 3];
    let mut carry_len = 0usize;
    let mut pos = 0u64;
    const MAGIC: [u8; 4] = [0x28, 0xb5, 0x2f, 0xfd];
    loop {
        let n = match f.read(&mut buf[carry_len..]) { Ok(0) => break, Ok(n) => n, Err(_) => break };
        let data = &buf[..carry_len + n];
        if data.len() >= 4 {
            for i in 0..=data.len() - 4 {
                if data[i..i + 4] == MAGIC {
                    let abs = pos.saturating_sub(carry_len as u64) + i as u64;
                    if total.saturating_sub(abs) >= 10 * 1024 * 1024 && !offs.contains(&abs) {
                        offs.push(abs);
                        log(format!("发现候选 zstd 流偏移 {}（剩余 {} MB）", abs, total.saturating_sub(abs) / 1024 / 1024));
                        if offs.len() >= 16 { return offs; }
                    }
                }
            }
        }
        pos += n as u64;
        if data.len() >= 3 {
            carry.copy_from_slice(&data[data.len() - 3..]);
            carry_len = 3;
        } else {
            carry[..data.len()].copy_from_slice(data);
            carry_len = data.len();
        }
    }
    offs
}

fn peek_zstd_tar(path: &Path, offset: u64) -> bool {
    let mut f = match File::open(path) { Ok(f) => f, Err(_) => return false };
    if f.seek(SeekFrom::Start(offset)).is_err() { return false; }
    let mut dec = match zstd::stream::read::Decoder::new(f) { Ok(d) => d, Err(_) => return false };
    let _ = dec.window_log_max(31);
    let mut head = [0u8; 512];
    match dec.read_exact(&mut head) { Ok(_) => is_tar_header(&head), Err(_) => false }
}

fn deploy_zstd_candidate(path: &Path, offset: u64, dest: &Path, log: &dyn Fn(String)) -> Result<usize, String> {
    let mut f = File::open(path).map_err(|e| e.to_string())?;
    f.seek(SeekFrom::Start(offset)).map_err(|e| e.to_string())?;
    let mut dec = zstd::stream::read::Decoder::new(f).map_err(|e| format!("zstd 初始化失败：{}", e))?;
    let _ = dec.window_log_max(31);
    extract_tar_reader(dec, dest, log, &format!("zstd@{}", offset))
}

/// 清理并重建目标目录。
fn reset_dest(dest: &Path) -> Result<(), String> {
    if dest.exists() { let _ = fs::remove_dir_all(dest); }
    fs::create_dir_all(dest).map_err(|e| format!("创建部署目录失败：{}", e))
}

fn finalize(log: &dyn Fn(String), source: &str) -> Result<PathBuf, String> {
    let exe = scan_installed().ok_or_else(|| "解包完成但未找到 Doubao.exe / DoubaoWork.exe；可能此离线包结构不同，请改用「运行官方安装器」".to_string())?;
    save_marker(&exe, source)?;
    log(format!("已记录官方客户端：{}", exe.display()));
    Ok(exe)
}

/// 离线包一键部署：支持官方 .exe 内嵌 zstd 载荷、直接 TAR、或小体积安装器。
pub fn deploy_offline(path_str: &str, log: &dyn Fn(String)) -> Result<PathBuf, String> {
    let path = PathBuf::from(path_str);
    if !path.exists() { return Err(format!("安装包不存在：{}", path_str)); }
    log(format!("离线部署：{}", path.display()));
    let size = path.metadata().map(|m| m.len()).unwrap_or(0);
    log(format!("文件大小：{:.1} MB", size as f64 / 1048576.0));
    // 已部署则直接复用
    if let Some(m) = load_marker() {
        let p = PathBuf::from(&m.exe);
        if p.exists() { log(format!("已检测到已部署的官方客户端，跳过部署：{}", p.display())); return Ok(p); }
    }
    if scan_installed().is_none() {
        init_prefix(log)?;
    }
    let dest = dest_dir();
    let mut head = [0u8; 512];
    {
        let mut f = File::open(&path).map_err(|e| format!("打开失败：{}", e))?;
        let n = f.read(&mut head).unwrap_or(0);
        if n >= 512 && is_tar_header(&head) {
            log("检测到直接 TAR 载荷，开始解包…".to_string());
            reset_dest(&dest)?;
            let f2 = File::open(&path).map_err(|e| e.to_string())?;
            match extract_tar_reader(f2, &dest, log, "TAR") {
                Ok(n) => { log(format!("TAR 解包完成：{} 个条目", n)); return finalize(log, "offline-tar"); }
                Err(e) => { log(format!("直接 TAR 解包失败：{}", e)); let _ = reset_dest(&dest); }
            }
        }
    }
    let is_exe = path.extension().map(|e| e.eq_ignore_ascii_case("exe")).unwrap_or(false);
    if is_exe && size > 100 * 1024 * 1024 {
        log("扫描 .exe 内嵌的 zstd 载荷（magic 28 b5 2f fd）…".to_string());
        let offs = scan_zstd_offsets(&path, log);
        if offs.is_empty() { return Err("未在 .exe 中发现 zstd 载荷；请改用「运行官方安装器」".into()); }
        let mut last_err = String::new();
        for (i, off) in offs.iter().enumerate() {
            log(format!("检查候选 {}/{}：偏移 {}", i + 1, offs.len(), off));
            if !peek_zstd_tar(&path, *off) {
                log(format!("偏移 {} 解压头部不是 TAR（无 ustar），跳过", off));
                continue;
            }
            log(format!("偏移 {} 是 TAR 载荷，开始流式解包…", off));
            reset_dest(&dest)?;
            match deploy_zstd_candidate(&path, *off, &dest, log) {
                Ok(n) => {
                    log(format!("解包完成：{} 个条目", n));
                    match finalize(log, &format!("offline-zstd@{}", off)) {
                        Ok(exe) => return Ok(exe),
                        Err(e) => { last_err = e; log(format!("解包后校验失败：{}", last_err)); }
                    }
                }
                Err(e) => { last_err = e; log(format!("候选偏移 {} 解包失败：{}", off, last_err)); }
            }
        }
        return Err(format!("所有 zstd 候选均未能部署成功：{}", last_err));
    }
    // 普通安装器：用 Wine 运行
    let (_, wine_path) = find_wine().ok_or_else(|| "未安装 Wine，无法运行官方安装器".to_string())?;
    log("运行官方安装器，请在 Wine 窗口中完成安装…".to_string());
    let mut cmd = Command::new(&wine_path);
    cmd.arg(&path);
    apply_env(&mut cmd);
    let st = cmd.status().map_err(|e| format!("无法启动 Wine：{}", e))?;
    log(format!("安装器退出码：{}", st.code().unwrap_or(-1)));
    match scan_installed() {
        Some(exe) => { save_marker(&exe, "official-installer")?; Ok(exe) }
        None => Err("安装器运行结束但未检测到 Doubao.exe；若安装器崩溃，请改用「离线包一键部署」".into()),
    }
}

/// 启动已部署的官方 Windows 客户端。
pub fn launch_client() -> Result<String, String> {
    let (wine_name, wine_path) = find_wine().ok_or_else(|| "未安装 Wine：Ubuntu/Debian 请执行 sudo apt install wine64 winetricks".to_string())?;
    let exe = if let Some(m) = load_marker() {
        let p = PathBuf::from(&m.exe);
        if p.exists() { p } else { scan_installed().ok_or_else(|| "client.json 记录的客户端不存在，请重新部署离线包".to_string())? }
    } else {
        scan_installed().ok_or_else(|| "尚未部署官方客户端。请点击「离线包一键部署」并选择官方 .exe 安装包".to_string())?
    };
    if !prefix_dir().exists() { fs::create_dir_all(prefix_dir()).map_err(|e| e.to_string())?; }
    let win_path = format!("Z:{}", exe.to_string_lossy().replace('/', "\\"));
    let mut cmd = Command::new(&wine_path);
    cmd.arg(&win_path).arg("--no-sandbox").arg("--disable-gpu")
        .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    apply_env(&mut cmd);
    match cmd.spawn() {
        Ok(child) => Ok(format!("已启动官方 Windows 客户端（{}，pid {}）：{}", wine_name, child.id(), exe.display())),
        Err(e) => Err(format!("启动 Wine 客户端失败：{}", e)),
    }
}

/// 复制安装 Wine 所需命令。
pub fn install_cmd() -> &'static str {
    "sudo apt install wine64 winetricks; # Arch: sudo pacman -S wine winetricks"
}

/// 用系统浏览器打开豆包官方下载页（不做内嵌网页）。
pub fn open_download_page() {
    let _ = Command::new("xdg-open").arg("https://www.doubao.com/download/").stdout(Stdio::null()).stderr(Stdio::null()).spawn();
}

/// 状态文本，供 GUI 与 --status 共用。
pub fn status_report() -> (String, String, String, String, Option<PathBuf>) {
    let (wine_name, wine_path) = match find_wine() { Some((n, p)) => (n, p.to_string_lossy().to_string()), None => (String::new(), String::new()) };
    let ver = if wine_name.is_empty() { String::new() } else { wine_version() };
    let wine_txt = if wine_name.is_empty() { "未安装（需要 wine64 / wine）".to_string() } else { format!("已安装：{}（{}）", ver, wine_path) };
    let prefix_txt = format!("{}{}", prefix_dir().display(), if prefix_dir().exists() { "  ✓" } else { "  （尚未创建）" });
    let exe = load_marker().map(|m| PathBuf::from(m.exe)).filter(|p| p.exists()).or_else(scan_installed);
    let client_txt = match &exe { Some(p) => format!("已就绪：{}", p.display()), None => "尚未部署（请选择官方 .exe 安装包）".to_string() };
    let tar_txt = "内置 Rust tar + zstd 解码器（无需系统 zstd 命令行）".to_string();
    (wine_txt, prefix_txt, client_txt, tar_txt, exe)
}

pub fn cli_deploy(path: &str) -> i32 {
    match deploy_offline(path, &|s| { let _ = writeln!(std::io::stdout(), "{}", s); let _ = std::io::stdout().flush(); }) {
        Ok(exe) => { println!("已部署：{}", exe.display()); 0 }
        Err(e) => { eprintln!("部署失败：{}", e); 1 }
    }
}

/// 强制走 Wine 运行官方安装器（不走离线 zstd 解包）。
pub fn run_installer(path_str: &str, log: &dyn Fn(String)) -> Result<PathBuf, String> {
    let path = PathBuf::from(path_str);
    if !path.exists() { return Err(format!("安装包不存在：{}", path_str)); }
    let (_, wine_path) = find_wine().ok_or_else(|| "未安装 Wine。请先安装 wine64 / winetricks".to_string())?;
    init_prefix(log)?;
    log("运行官方安装器，请在弹出的 Wine 窗口完成安装…".to_string());
    let mut cmd = Command::new(&wine_path);
    cmd.arg(&path);
    apply_env(&mut cmd);
    let st = cmd.status().map_err(|e| format!("无法启动 Wine：{}", e))?;
    log(format!("安装器退出码：{}", st.code().unwrap_or(-1)));
    match scan_installed() {
        Some(exe) => { save_marker(&exe, "official-installer")?; log(format!("OK：{}", exe.display())); Ok(exe) }
        None => Err("未检测到已安装的豆包客户端；若安装器崩溃，请改用「离线包一键部署」".into()),
    }
}
