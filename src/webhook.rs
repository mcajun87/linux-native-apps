use crate::model::{DownloadTask, Settings, WebhookConfig, APP_VERSION};
use hmac::{Hmac, Mac};
use sha2::Sha256;

pub fn sign(secret: &str, body: &[u8]) -> String {
    type HmacSha256 = Hmac<Sha256>;
    let mut mac = HmacSha256::new_from_slice(secret.as_bytes()).expect("hmac key");
    mac.update(body);
    let bytes = mac.finalize().into_bytes();
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn build_payload(event: &str, task: &DownloadTask) -> serde_json::Value {
    serde_json::json!({
        "event": event,
        "app": "fluxdown-native",
        "version": APP_VERSION,
        "timestamp": chrono::Local::now().to_rfc3339(),
        "task": {
            "id": task.id, "name": task.name, "url": task.copyable_share_url(), "state": task.state,
            "kind": task.kind, "saveDir": task.save_dir, "filePath": task.file_path,
            "sizeBytes": task.size_bytes, "downloadedBytes": task.downloaded_bytes,
            "category": task.category, "queueId": task.queue_id, "error": task.error,
            "completedAt": task.completed_at,
        }
    })
}

pub fn dispatch(settings: &Settings, hooks: &[WebhookConfig], event: &str, task: &DownloadTask) {
    if !settings.webhooks_enabled { return; }
    for hook in hooks.iter().filter(|h| h.enabled && h.url.trim().starts_with("http") && (h.events.is_empty() || h.events.iter().any(|e| e == event))) {
        let hook = hook.clone();
        let event = event.to_string();
        let body = serde_json::to_vec(&build_payload(&event, task)).unwrap_or_default();
        let timeout = settings.connect_timeout_secs.max(5);
        let settings_clone = settings.clone();
        std::thread::spawn(move || {
            if let Ok(client) = crate::engine::build_client(&settings_clone, &settings_clone.default_user_agent) {
                let mut req = client.post(&hook.url).header("Content-Type", "application/json").header("X-FluxDown-Event", event.as_str()).body(body.clone());
                if !hook.secret.trim().is_empty() { req = req.header("X-FluxDown-Signature", sign(hook.secret.trim(), &body)); }
                let _ = req.send().map(|r| r.status().as_u16());
            }
        });
    }
}

pub fn test_hook(hook: &WebhookConfig, settings: &Settings, tx: glib::Sender<crate::events::BgEvent>) {
    let hook = hook.clone(); let settings = settings.clone();
    std::thread::spawn(move || {
        let body = serde_json::to_vec(&serde_json::json!({
            "event": "ping", "app": "fluxdown-native", "version": APP_VERSION,
            "timestamp": chrono::Local::now().to_rfc3339(), "message": "FluxDown webhook test"
        })).unwrap_or_default();
        let result = (|| -> Result<u16, String> {
            let client = crate::engine::build_client(&settings, &settings.default_user_agent)?;
            let mut req = client.post(&hook.url).header("Content-Type", "application/json").header("X-FluxDown-Event", "ping").body(body.clone());
            if !hook.secret.trim().is_empty() { req = req.header("X-FluxDown-Signature", sign(hook.secret.trim(), &body)); }
            let resp = req.send().map_err(|e| e.to_string())?;
            Ok(resp.status().as_u16())
        })();
        let _ = tx.send(crate::events::BgEvent::WebhookTest { name: hook.name, result });
    });
}
