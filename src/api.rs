//! 视频平台 API 层：unified / openai(multipart) / seedance(content) 三种请求构造、响应归一化与状态映射
//! 对应源码 src/services/api/* 与 src/services/modelTemplates/*
use crate::model::*;
use crate::upload;
use base64::Engine;
use serde_json::{json, Map, Value};
use ureq::ResponseExt;

#[derive(Clone, Debug)]
pub struct MultipartPart { pub name: String, pub filename: String, pub mime: String, pub bytes: Vec<u8> }

#[derive(Clone, Debug)]
pub enum Body { Json(Value), Multipart(Vec<MultipartPart>) }

#[derive(Clone, Debug)]
pub struct ApiRequest { pub url: String, pub headers: Vec<(String, String)>, pub body: Body }

#[derive(Clone, Debug, Default)]
pub struct ParsedTask { pub task_id: Option<String>, pub status: String, pub video_url: Option<String>, pub error: Option<String>, pub created_at: Option<i64> }

pub fn join_url(base: &str, path: &str) -> String {
    if path.starts_with("http://") || path.starts_with("https://") { return path.to_string(); }
    format!("{}/{}", base.trim_end_matches('/'), path.trim_start_matches('/'))
}

/// endpoint 支持 {id}/{task_id} 占位符替换；无占位符则追加 ?id=；相对路径拼 baseUrl
pub fn resolve_endpoint(base: &str, path: &str, task_id: Option<&str>) -> String {
    let id = task_id.map(|s| urlencode(s)).unwrap_or_default();
    let p = path.replace("{id}", &id).replace("{task_id}", &id);
    let url = join_url(base, &p);
    if !path.contains("{id}") && !path.contains("{task_id}") {
        if let Some(id) = task_id {
            let sep = if url.contains('?') { "&" } else { "?" };
            return format!("{url}{sep}id={}", urlencode(id));
        }
    }
    url
}

pub fn urlencode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') { out.push(b as char); } else { out.push_str(&format!("%{b:02X}")); }
    }
    out
}

/// 宽高比 → size（OpenAI multipart 兼容）
pub fn size_for_ratio(r: &str) -> Option<&'static str> {
    match r { "16:9" => Some("1280x720"), "9:16" => Some("720x1280"), "1:1" => Some("720x720"), "4:3" => Some("960x720"), "3:4" => Some("720x960"), "21:9" => Some("1280x549"), "9:21" => Some("549x1280"), _ => None }
}

fn put_opt(m: &mut Map<String, Value>, k: &str, v: Option<&Value>) {
    if let Some(v) = v { if !v.is_null() && v.as_str() != Some("") { m.insert(k.to_string(), v.clone()); } }
}

pub struct SubmitInput {
    pub model: ModelDef,
    pub platform_name: String,
    pub base_url: String,
    pub endpoints: Endpoints,
    pub api_key: String,
    pub prompt: String,
    pub mode: String,
    pub aspect_ratio: String,
    pub resolution: String,
    pub duration: String,
    pub generate_audio: bool,
    pub tools_web_search: bool,
    pub cfg: AppConfig,
}

impl SubmitInput {
    /// 解析后的媒体 URL（发送前调用：本地文件走 GeekAI CDN / base64）
    fn media_urls(&self, items: &[MediaItem], kind: &str) -> Result<Vec<String>, String> {
        let mut out = Vec::new();
        for it in items {
            if it.src.trim().is_empty() { continue; }
            out.push(upload::resolve_media(it.src.trim(), it.is_local, &self.cfg, &self.platform_id(), kind)?);
        }
        Ok(out)
    }
    fn platform_id(&self) -> String { self.model.platform_id.clone() }
}

fn duration_value(s: &str) -> Value {
    if let Ok(n) = s.trim().parse::<i64>() { json!(n) } else { json!(s) }
}

/// 构造请求（会处理本地媒体上传/内联）；返回实际请求与发送时参数
pub fn build_request(inp: &SubmitInput, media: &SavedParams) -> Result<ApiRequest, String> {
    let imgs = inp.media_urls(&media.images, "image")?;
    let tails = inp.media_urls(&media.image_tail, "image")?;
    let videos = inp.media_urls(&media.videos, "video")?;
    let audios = inp.media_urls(&media.audios, "audio")?;
    let base = inp.base_url.clone();
    let auth = format!("Bearer {}", inp.api_key);
    let fmt = if inp.model.api_format.is_empty() { "unified".to_string() } else { inp.model.api_format.clone() };
    match fmt.as_str() {
        "openai" => build_openai(inp, &imgs, &tails, &videos, &audios),
        "seedance" => {
            let req = build_seedance(inp, &imgs, &tails, &videos, &audios);
            Ok(ApiRequest { url: resolve_endpoint(&base, &inp.endpoints.create_video, None), headers: vec![("Authorization".into(), auth), ("Content-Type".into(), "application/json".into())], body: Body::Json(req) })
        }
        _ => {
            let mut req = build_unified(inp, &imgs, &tails, &videos, &audios);
            // 可灵：有首帧图时将 text2video 替换为 image2video（对应 kling.ts）
            let mut create_path = inp.endpoints.create_video.clone();
            if inp.model.platform_id == "kling" && inp.mode != "text" && create_path.ends_with("text2video") {
                create_path = create_path.replace("text2video", "image2video");
                if let Some(o) = req.as_object_mut() { o.insert("model_name".into(), json!(inp.model.id)); }
            }
            Ok(ApiRequest { url: resolve_endpoint(&base, &create_path, None), headers: vec![("Authorization".into(), auth), ("Content-Type".into(), "application/json".into())], body: Body::Json(req) })
        }
    }
}

fn build_unified(inp: &SubmitInput, imgs: &[String], tails: &[String], videos: &[String], audios: &[String]) -> Value {
    let mut m = Map::new();
    m.insert("model".into(), json!(inp.model.id));
    m.insert("prompt".into(), json!(inp.prompt));
    m.insert("async".into(), json!(true));
    m.insert("watermark".into(), json!(false));
    match inp.mode.as_str() {
        "image" => { if let Some(f) = imgs.first() { m.insert("image".into(), json!(f)); } }
        "imageTail" => { if let Some(f) = imgs.first() { m.insert("image".into(), json!(f)); } if let Some(t) = tails.first() { m.insert("image_tail".into(), json!(t)); } }
        "multiImage" => { if !imgs.is_empty() { m.insert("images".into(), json!(imgs)); } }
        "multiModal" => {
            if !imgs.is_empty() { m.insert("images".into(), json!(imgs)); }
            if !videos.is_empty() { m.insert("videos".into(), json!(videos)); m.insert("video".into(), json!(videos)); }
            if !audios.is_empty() { m.insert("audios".into(), json!(audios)); m.insert("audio".into(), json!(audios)); }
        }
        _ => {}
    }
    if !inp.aspect_ratio.is_empty() && inp.aspect_ratio != "adaptive" { m.insert("aspect_ratio".into(), json!(inp.aspect_ratio)); }
    if !inp.resolution.is_empty() { m.insert("resolution".into(), json!(inp.resolution)); }
    if let Ok(d) = inp.duration.parse::<i64>() { m.insert("duration".into(), json!(d)); }
    if inp.platform_id() != "geekai" {
        m.insert("generate_audio".into(), json!(inp.generate_audio));
    }
    if inp.tools_web_search { m.insert("tools_web_search".into(), json!(true)); }
    Value::Object(m)
}

fn build_openai(inp: &SubmitInput, imgs: &[String], tails: &[String], videos: &[String], audios: &[String]) -> Result<ApiRequest, String> {
    let mut parts: Vec<MultipartPart> = Vec::new();
    let mut text = |name: &str, val: &str| parts.push(MultipartPart { name: name.into(), filename: String::new(), mime: String::new(), bytes: val.as_bytes().to_vec() });
    text("prompt", &inp.prompt);
    text("model", &inp.model.id);
    // 媒体：支持公网 URL 与 data URL / data:base64 上传
    let mut file_parts: Vec<MultipartPart> = Vec::new();
    let push_media = |name: &str, u: &str, files: &mut Vec<MultipartPart>| {
        if let Some(rest) = u.strip_prefix("data:") {
            if let Some((meta, b64)) = rest.split_once(',') {
                let mime = meta.split(';').next().unwrap_or("application/octet-stream").to_string();
                let ext = mime.split('/').nth(1).unwrap_or("bin");
                if let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(b64) {
                    files.push(MultipartPart { name: name.into(), filename: format!("media.{ext}"), mime, bytes });
                    return;
                }
            }
        }
        files.push(MultipartPart { name: name.into(), filename: format!("{name}.url"), mime: "text/plain".into(), bytes: u.as_bytes().to_vec() });
    };
    match inp.mode.as_str() {
        "imageTail" => {
            if let Some(f) = imgs.first() { push_media("images[]", f, &mut file_parts); }
            if let Some(t) = tails.first() { push_media("images[]", t, &mut file_parts); }
            if file_parts.is_empty() { if let Some(f) = imgs.first() { push_media("input_reference", f, &mut file_parts); } }
        }
        "image" | "multiImage" => {
            if !imgs.is_empty() { for f in imgs { push_media("images[]", f, &mut file_parts); } }
        }
        "multiModal" => {
            for f in imgs { push_media("images[]", f, &mut file_parts); }
            for _ in videos {}
            for _ in audios {}
        }
        _ => {}
    }
    parts.extend(file_parts);
    let secs = inp.duration.clone();
    let mut add = |k: &str, v: String| parts.push(MultipartPart { name: k.into(), filename: String::new(), mime: String::new(), bytes: v.into_bytes() });
    add("seconds", secs);
    if let Some(sz) = size_for_ratio(&inp.aspect_ratio) { add("size", sz.to_string()); } else if inp.aspect_ratio == "adaptive" { add("size", "adaptive".into()); }
    if !inp.resolution.is_empty() { add("resolution", inp.resolution.clone()); }
    add("watermark", "false".into());
    add("generate_audio", inp.generate_audio.to_string());
    add("enhance_prompt", "true".into());
    add("enable_upsample", "false".into());
    if inp.tools_web_search { add("tools_web_search", "true".into()); }
    Ok(ApiRequest { url: resolve_endpoint(&inp.base_url, &inp.endpoints.create_video, None), headers: vec![("Authorization".into(), format!("Bearer {}", inp.api_key))], body: Body::Multipart(parts) })
}

fn build_seedance(inp: &SubmitInput, imgs: &[String], tails: &[String], videos: &[String], audios: &[String]) -> Value {
    let mut content: Vec<Value> = vec![json!({"type": "text", "text": inp.prompt})];
    match inp.mode.as_str() {
        "image" => { if let Some(f) = imgs.first() { content.push(json!({"type": "image_url", "image_url": {"url": f}, "role": "first_frame"})); } }
        "imageTail" => {
            if let Some(f) = imgs.first() { content.push(json!({"type": "image_url", "image_url": {"url": f}, "role": "first_frame"})); }
            if let Some(t) = tails.first() { content.push(json!({"type": "image_url", "image_url": {"url": t}, "role": "last_frame"})); }
        }
        "multiImage" | "multiModal" => {
            for f in imgs { content.push(json!({"type": "image_url", "image_url": {"url": f}, "role": "reference_image"})); }
            if inp.mode == "multiModal" {
                for v in videos { content.push(json!({"type": "video_url", "video_url": {"url": v}, "role": "reference_video"})); }
                for a in audios { content.push(json!({"type": "audio_url", "audio_url": {"url": a}, "role": "reference_audio"})); }
            }
        }
        _ => {}
    }
    let mut m = Map::new();
    m.insert("model".into(), json!(inp.model.id));
    m.insert("content".into(), Value::Array(content));
    if inp.aspect_ratio != "adaptive" && !inp.aspect_ratio.is_empty() { m.insert("ratio".into(), json!(inp.aspect_ratio)); }
    if !inp.resolution.is_empty() { m.insert("resolution".into(), json!(inp.resolution)); }
    m.insert("duration".into(), duration_value(&inp.duration));
    m.insert("generate_audio".into(), json!(inp.generate_audio));
    m.insert("watermark".into(), json!(false));
    m.insert("return_last_frame".into(), json!(false));
    m.insert("service_tier".into(), json!("default"));
    m.insert("priority".into(), json!(0));
    if inp.tools_web_search { m.insert("tools".into(), json!([{"type": "web_search"}])); }
    Value::Object(m)
}

pub fn preview_json(inp: &SubmitInput, media: &SavedParams) -> Value {
    let imgs: Vec<String> = media.images.iter().map(|m| m.src.clone()).collect();
    let tails: Vec<String> = media.image_tail.iter().map(|m| m.src.clone()).collect();
    let videos: Vec<String> = media.videos.iter().map(|m| m.src.clone()).collect();
    let audios: Vec<String> = media.audios.iter().map(|m| m.src.clone()).collect();
    match inp.model.api_format.as_str() {
        "openai" => json!({"__format": "multipart/form-data", "model": inp.model.id, "prompt": inp.prompt, "seconds": inp.duration, "size": size_for_ratio(&inp.aspect_ratio), "aspect_ratio": inp.aspect_ratio, "resolution": inp.resolution, "images": imgs, "image_tail": tails, "watermark": false, "generate_audio": inp.generate_audio}),
        "seedance" => build_seedance(inp, &imgs, &tails, &videos, &audios),
        _ => build_unified(inp, &imgs, &tails, &videos, &audios),
    }
}

// ---------------- response normalize ----------------
fn norm_status(s: &str) -> &'static str {
    match s.to_ascii_lowercase().as_str() {
        "succeed" | "success" | "succeeded" | "completed" | "complete" | "done" => "succeed",
        "cancelled" | "canceled" | "cancel" | "deleted" | "user_cancelled" => "cancelled",
        "failed" | "fail" | "failure" | "error" | "expired" | "timeout" => "failed",
        "running" | "processing" | "generating" | "video_generating" | "in_progress" | "executing" => "running",
        _ => "pending",
    }
}

fn pick_status(v: &Value) -> Option<String> {
    for k in ["task_status", "status", "state"] {
        if let Some(s) = v.get(k).and_then(|x| x.as_str()) { return Some(s.to_string()); }
    }
    None
}

fn pick_error(v: &Value) -> Option<String> {
    for k in ["error_message", "error", "msg", "message", "fail_reason"] {
        if let Some(x) = v.get(k) {
            if let Some(s) = x.as_str() { if !s.is_empty() { return Some(s.to_string()); } }
            if let Some(s) = x.get("message").and_then(|y| y.as_str()) { if !s.is_empty() { return Some(s.to_string()); } }
        }
    }
    None
}

fn collect_urls(v: &Value, out: &mut Vec<String>) {
    let mut push = |s: &str| { if (s.starts_with("http://") || s.starts_with("https://")) && !out.iter().any(|x| x == s) { out.push(s.to_string()); } };
    if let Some(arr) = v.get("video_result").and_then(|x| x.as_array()) { for i in arr { if let Some(u) = i.get("url").and_then(|x| x.as_str()) { push(u); } } }
    for key in ["video_url", "url", "upsample_video_url"] { if let Some(u) = v.get(key).and_then(|x| x.as_str()) { push(u); } }
    if let Some(u) = v.get("video").and_then(|x| x.get("url")).and_then(|x| x.as_str()) { push(u); }
    if let Some(u) = v.get("content").and_then(|x| x.get("video_url")).and_then(|x| x.as_str()) { push(u); }
    if let Some(u) = v.get("output").and_then(|x| x.as_array()).and_then(|a| a.first()).and_then(|x| x.get("url")).and_then(|x| x.as_str()) { push(u); }
    if let Some(arr) = v.get("videos").and_then(|x| x.as_array()) { for i in arr { if let Some(u) = i.get("url").and_then(|x| x.as_str()) { push(u); } } }
}

pub fn normalize_response(root: &Value) -> ParsedTask {
    // 兼容 data / task / result 嵌套
    let mut target = root;
    for k in ["data", "task", "result"] {
        if let Some(inner) = target.get(k) {
            if inner.is_object() { target = inner; break; }
            if inner.is_array() { if let Some(first) = inner.as_array().and_then(|a| a.first()) { if first.is_object() { target = first; break; } } }
        }
    }
    let task_id = ["task_id", "id", "taskId"].iter().find_map(|k| target.get(*k).or_else(|| root.get(*k)).and_then(|x| { if let Some(s) = x.as_str() { Some(s.to_string()) } else if x.is_number() { Some(x.to_string()) } else { None } }));
    let raw_status = pick_status(target).or_else(|| pick_status(root));
    let mut urls = Vec::new();
    collect_urls(target, &mut urls);
    if urls.is_empty() { collect_urls(root, &mut urls); }
    let video_url = urls.into_iter().next();
    let error = pick_error(target).or_else(|| pick_error(root));
    let status = match raw_status {
        Some(s) => norm_status(&s).to_string(),
        None => if video_url.is_some() && error.is_none() { "succeed".into() } else if error.is_some() && task_id.is_some() { "failed".into() } else { "pending".into() },
    };
    let mut created_at = ["created_at", "createdAt", "create_time"].iter().find_map(|k| target.get(*k).or_else(|| root.get(*k))).and_then(|x| x.as_i64());
    if let Some(t) = created_at.as_mut() { if *t > 0 && *t < 10_000_000_000 { *t *= 1000; } }
    let video_url = if status == "succeed" { video_url } else { video_url };
    let error = if status == "failed" { error } else { error.filter(|e| !e.is_empty()) };
    ParsedTask { task_id, status, video_url, error, created_at }
}

pub fn extract_task_list(v: &Value) -> Vec<ParsedTask> {
    let arr = v.get("data").and_then(|d| d.get("tasks").or_else(|| d.get("items")).or_else(|| d.as_array().map(|_| d))).or_else(|| v.get("tasks")).or_else(|| v.get("items")).or_else(|| v.get("result")).and_then(|x| x.as_array().map(|_| x));
    let list: Vec<Value> = match arr { Some(Value::Array(a)) => a.clone(), Some(Value::Object(o)) => o.get("list").or_else(|| o.get("data")).and_then(|x| x.as_array()).cloned().unwrap_or_default(), _ => v.as_array().cloned().unwrap_or_default() };
    list.iter().map(normalize_response).collect()
}

fn read_body(resp: &mut ureq::http::Response<ureq::Body>) -> Result<String, String> { resp.body_mut().read_to_string().map_err(|e| format!("读取响应失败：{e}")) }

fn error_from_body(status: u16, text: &str) -> String {
    if let Ok(v) = serde_json::from_str::<Value>(text) {
        if let Some(e) = pick_error(&v) { return format!("HTTP {status}：{e}"); }
    }
    format!("HTTP {status}：{}", text.chars().take(200).collect::<String>())
}

/// 创建任务 POST
pub fn submit(req: &ApiRequest) -> Result<ParsedTask, String> {
    let ag = upload::agent(90);
    let mut r = match &req.body {
        Body::Json(v) => {
            let mut rq = ag.post(&req.url);
            for (k, v) in &req.headers { rq = rq.header(k, v); }
            rq.send(v.to_string())
        }
        Body::Multipart(parts) => {
            let mut rq = ag.post(&req.url);
            for (k, v) in &req.headers { rq = rq.header(k, v); }
            let mut mp = ureq::unversioned::multipart::Form::new();
            let owned: Vec<(String, String, String, Vec<u8>)> = parts.iter().map(|p| (p.name.clone(), p.filename.clone(), p.mime.clone(), p.bytes.clone())).collect();
            for (name, filename, mime, bytes) in owned.iter() {
                if filename.is_empty() {
                    mp = mp.text(name.as_str(), std::str::from_utf8(bytes).unwrap_or(""));
                } else {
                    let part = match ureq::unversioned::multipart::Part::bytes(bytes.as_slice()).file_name(filename.as_str()).mime_str(mime) {
                        Ok(p) => p, Err(_) => ureq::unversioned::multipart::Part::bytes(bytes.as_slice()).file_name(filename.as_str()),
                    };
                    mp = mp.part(name.as_str(), part);
                }
            }
            rq.send(mp)
        }
    }.map_err(|e| format!("网络请求失败：{e}"))?;
    let status = r.status().as_u16();
    let text = read_body(&mut r)?;
    if !(200..300).contains(&status) { return Err(error_from_body(status, &text)); }
    let v: Value = serde_json::from_str(&text).map_err(|_| format!("响应不是有效 JSON：{}", text.chars().take(160).collect::<String>()))?;
    Ok(normalize_response(&v))
}

/// 查询任务 GET
pub fn query(base_url: &str, endpoints: &Endpoints, api_key: &str, remote_id: &str) -> Result<ParsedTask, String> {
    let url = resolve_endpoint(base_url, &endpoints.query_task, Some(remote_id));
    let ag = upload::agent(45);
    let mut r = ag.get(&url).header("Authorization", &format!("Bearer {api_key}")).header("Accept", "application/json").call().map_err(|e| format!("查询任务失败：{e}"))?;
    let status = r.status().as_u16();
    let text = read_body(&mut r)?;
    if !(200..300).contains(&status) { return Err(error_from_body(status, &text)); }
    let v: Value = serde_json::from_str(&text).map_err(|_| "查询响应不是有效 JSON".to_string())?;
    Ok(normalize_response(&v))
}

/// 云端任务列表同步 GET
pub fn query_list(base_url: &str, endpoints: &Endpoints, api_key: &str) -> Result<Vec<ParsedTask>, String> {
    let path = endpoints.query_task_list.clone().ok_or_else(|| "该平台未配置任务列表路径".to_string())?;
    let url = resolve_endpoint(base_url, &path, None);
    let ag = upload::agent(45);
    let mut r = ag.get(&url).header("Authorization", &format!("Bearer {api_key}")).header("Accept", "application/json").call().map_err(|e| format!("同步云端任务失败：{e}"))?;
    let status = r.status().as_u16();
    let text = read_body(&mut r)?;
    if !(200..300).contains(&status) { return Err(error_from_body(status, &text)); }
    let v: Value = serde_json::from_str(&text).map_err(|_| "任务列表响应不是有效 JSON".to_string())?;
    Ok(extract_task_list(&v))
}

/// 远端取消/删除（尽力而为）
pub fn delete_remote(base_url: &str, endpoints: &Endpoints, api_key: &str, remote_id: &str) -> Result<(), String> {
    let path = endpoints.delete_task.clone().ok_or_else(|| "该平台未配置删除路径".to_string())?;
    let url = resolve_endpoint(base_url, &path, Some(remote_id));
    let ag = upload::agent(30);
    let mut r = ag.delete(&url).header("Authorization", &format!("Bearer {api_key}")).call().map_err(|e| e.to_string())?;
    if (200..300).contains(&r.status().as_u16()) { Ok(()) } else { let t = r.body_mut().read_to_string().unwrap_or_default(); Err(error_from_body(r.status().as_u16(), &t)) }
}