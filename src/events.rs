use crate::model::{RssItem, Segment, TaskState};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct ProbeInfo {
    pub name: String,
    pub size: Option<u64>,
    pub supports_range: bool,
    pub content_type: String,
    pub final_url: String,
}

#[derive(Debug, Clone)]
pub enum BgEvent {
    TaskUpdate {
        id: String, state: TaskState, downloaded: u64, size_bytes: u64, speed_bps: u64,
        segments: Vec<Segment>, hls_done: u32, hls_total: u32,
        file_path: String, name: String, supports_range: bool, resumable: bool,
        final_url: String, content_type: String,
    },
    TaskFinished { id: String, state: TaskState, error: String, size_bytes: u64, downloaded: u64, file_path: String, name: String },
    Toast { message: String, kind: u8 },
    ProbeDone { result: Result<ProbeInfo, String> },
    RssFetched { id: String, items: Vec<RssItem>, error: Option<String> },
    WebhookTest { name: String, result: Result<u16, String> },
    GrabLog { line: String },
    GrabDone { summary: String, error: Option<String> },
    Wake,
}
