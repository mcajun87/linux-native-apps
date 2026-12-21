//! SSZ 原生版公共数据模型与路径约定。
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub fn data_dir() -> PathBuf {
    if let Ok(d) = std::env::var("SSZ_DATA_DIR") {
        if !d.trim().is_empty() { return PathBuf::from(d); }
    }
    let base = std::env::var("XDG_DATA_HOME").ok().filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| "/tmp".into())).join(".local/share"));
    base.join("ssz-native")
}
pub fn socket_path() -> PathBuf {
    if let Ok(p) = std::env::var("SSZ_SOCKET") {
        if !p.trim().is_empty() { return PathBuf::from(p); }
    }
    let dir = std::env::var("XDG_RUNTIME_DIR").ok().filter(|s| !s.is_empty())
        .unwrap_or_else(|| "/tmp".into());
    PathBuf::from(dir).join(format!("ssz-native-{}.sock", unsafe { libc::getuid() }))
}
pub fn logs_dir() -> PathBuf { data_dir().join("logs") }
pub fn rules_dir() -> PathBuf { data_dir().join("rules") }
pub fn ioc_dir() -> PathBuf { data_dir().join("ioc") }
pub fn sigma_dir() -> PathBuf { data_dir().join("sigma") }
pub fn events_file() -> PathBuf { logs_dir().join("events.jsonl") }
pub fn security_file() -> PathBuf { logs_dir().join("security-events.jsonl") }
pub fn alerts_file() -> PathBuf { logs_dir().join("alerts.jsonl") }
pub fn memory_file() -> PathBuf { logs_dir().join("memory.log") }

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct ProcRef {
    pub pid: i32,
    #[serde(default)] pub name: String,
    #[serde(default)] pub image: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct Event {
    #[serde(default)] pub id: String,
    #[serde(default)] pub ts: String,
    #[serde(default)] pub event_type: String,
    #[serde(default)] pub pid: i32,
    #[serde(default)] pub ppid: i32,
    #[serde(default)] pub process_name: String,
    #[serde(default)] pub image: String,
    #[serde(default)] pub commandline: String,
    #[serde(default)] pub user: String,
    #[serde(default)] pub ancestry: Vec<ProcRef>,
    #[serde(default)] pub dest_ip: String,
    #[serde(default)] pub dest_port: u16,
    #[serde(default)] pub source_ip: String,
    #[serde(default)] pub source_port: u16,
    #[serde(default)] pub query_name: String,
    #[serde(default)] pub target_path: String,
    #[serde(default)] pub file_hash: String,
    #[serde(default)] pub extra: String,
}

impl Event {
    pub fn new(event_type: &str) -> Self {
        Self {
            id: format!("e{}-{}", chrono::Local::now().timestamp_millis(), rand_suffix()),
            ts: chrono::Local::now().to_rfc3339(),
            event_type: event_type.to_string(),
            ..Default::default()
        }
    }
    pub fn get(&self, field: &str) -> String {
        match field {
            "Process.Name" => self.process_name.clone(),
            "Process.NameNormalized" => self.process_name.to_lowercase().trim_end_matches(".exe").to_string(),
            "Process.Image" => self.image.clone(),
            "Process.CommandLine" => self.commandline.clone(),
            "Process.Pid" => if self.pid > 0 { self.pid.to_string() } else { String::new() },
            "Process.ParentPid" => if self.ppid > 0 { self.ppid.to_string() } else { String::new() },
            "Process.User" | "User" => self.user.clone(),
            "Process.AncestryNamesNormalized" => self.ancestry.iter().map(|p| p.name.to_lowercase()).collect::<Vec<_>>().join("|"),
            "ParentImage" => {
                if self.ancestry.len() >= 2 { self.ancestry[self.ancestry.len() - 2].image.clone() }
                else if self.ppid > 0 { String::new() } else { String::new() }
            }
            "Network.DestinationIp" | "DestinationIp" => self.dest_ip.clone(),
            "Network.DestinationPort" | "DestinationPort" => if self.dest_port > 0 { self.dest_port.to_string() } else { String::new() },
            "Network.SourceIp" | "SourceIp" => self.source_ip.clone(),
            "Network.SourcePort" | "SourcePort" => if self.source_port > 0 { self.source_port.to_string() } else { String::new() },
            "Dns.QueryName" | "QueryName" => self.query_name.clone(),
            "File.TargetPath" | "TargetFilename" => self.target_path.clone(),
            "File.Hash" | "Hashes" => self.file_hash.clone(),
            "ImageLoad.ImageLoaded" | "ImageLoaded" => self.extra.clone(),
            "Service.ServiceName" | "ServiceName" => self.extra.clone(),
            "Service.ImagePath" | "ServiceFileName" => self.image.clone(),
            "Task.TaskName" | "TaskName" => self.extra.clone(),
            "Script.ScriptText" | "ScriptBlockText" => self.commandline.clone(),
            _ => String::new(),
        }
    }
    pub fn summary(&self) -> String {
        match self.event_type.as_str() {
            "process.start" => format!("进程启动 {} (PID {})", self.process_name, self.pid),
            "network.connect" => format!("外连 {} → {}:{}", self.process_name, self.dest_ip, self.dest_port),
            "file.write" => format!("文件写入 {}", self.target_path),
            "process.stop" => format!("进程退出 {} (PID {})", self.process_name, self.pid),
            _ => format!("{} {}", self.event_type, self.process_name),
        }
    }
}

fn rand_suffix() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let n = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.subsec_nanos()).unwrap_or(0);
    format!("{n:x}")
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct Alert {
    #[serde(default)] pub id: String,
    #[serde(default)] pub timestamp: String,
    #[serde(default)] pub detector_name: String,
    #[serde(default)] pub severity: String,
    #[serde(default)] pub technique: String,
    #[serde(default)] pub message: String,
    #[serde(default)] pub suggestions: Vec<String>,
    #[serde(default)] pub pid: i32,
    #[serde(default)] pub process_name: String,
    #[serde(default)] pub process_image: String,
    #[serde(default)] pub ancestry: Vec<ProcRef>,
    #[serde(default)] pub killed: bool,
}

impl Alert {
    pub fn severity_rank(&self) -> u8 {
        match self.severity.as_str() { "critical" => 4, "high" => 3, "medium" => 2, _ => 1 }
    }
    pub fn time_short(&self) -> String {
        // RFC3339 "2026-12-21T18:30:00.123+08:00" -> HH:MM:SS
        if self.timestamp.len() >= 19 { self.timestamp[11..19].to_string() } else { self.timestamp.clone() }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct Stats {
    #[serde(default)] pub event_count: u64,
    #[serde(default)] pub alert_count: u64,
    #[serde(default)] pub rule_count: usize,
    #[serde(default)] pub sigma_count: usize,
    #[serde(default)] pub ioc_count: usize,
    #[serde(default)] pub process_count: usize,
    #[serde(default)] pub events_per_sec: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct ClientCmd {
    pub cmd: String,
    #[serde(default)] pub pid: i32,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct EngineMsg {
    #[serde(rename = "type")] pub kind: String,
    #[serde(default)] pub alerts: Vec<Alert>,
    #[serde(default)] pub alert: Option<Alert>,
    #[serde(default)] pub stats: Option<Stats>,
    #[serde(default)] pub ok: bool,
    #[serde(default)] pub message: String,
}

pub fn read_history(limit: usize) -> Vec<Alert> {
    let mut alerts = Vec::new();
    if let Ok(raw) = std::fs::read_to_string(alerts_file()) {
        for line in raw.lines() {
            if let Ok(a) = serde_json::from_str::<Alert>(line) { alerts.push(a); }
        }
    }
    if alerts.len() > limit { alerts.split_off(alerts.len() - limit) } else { alerts }
}

pub fn read_last_alerts(limit: usize) -> Vec<Alert> {
    let mut v = read_history(limit * 2);
    let n = v.len();
    let start = n.saturating_sub(limit);
    v.drain(0..start);
    v.reverse(); // 最新在前
    v
}

pub fn format_time(ts: &str) -> String {
    if ts.len() >= 19 { ts[11..19].to_string() } else { ts.to_string() }
}