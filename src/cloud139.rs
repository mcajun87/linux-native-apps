//! 中国移动云盘（139）客户端 + 扫码登录：移植自上游 scripts/sync.py Cloud139 与 src/qr139.ts。
use aes::cipher::{block_padding::Pkcs7, BlockDecrypt, BlockDecryptMut, BlockEncryptMut, KeyInit, KeyIvInit};
use base64::Engine;
use chrono::Utc;
use md5::{Digest, Md5};
use rand::Rng;
use serde_json::{json, Value};
use sha1::Sha1;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;
use std::time::Duration;

const UA_APP: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/120.0.0.0 Safari/537.36";
const UA_WEB: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36";
const QR_TRANSPORT_KEY: &str = "UqEZkrjCKfa02pP6jntzFmkzOz86zHUC";
const QR_DATA_KEY: &str = "qPqDw263XgFgL3u8";

fn b64e(b: &[u8]) -> String { base64::engine::general_purpose::STANDARD.encode(b) }
fn b64d(s: &str) -> Result<Vec<u8>, String> { base64::engine::general_purpose::STANDARD.decode(s.as_bytes()).map_err(|e| e.to_string()) }
fn md5_hex(s: &str) -> String { let mut h = Md5::new(); h.update(s.as_bytes()); hex::encode(h.finalize()) }
fn rand_str(n: usize) -> String {
    const CH: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";
    let mut rng = rand::thread_rng(); (0..n).map(|_| CH[rng.gen_range(0..CH.len())] as char).collect()
}

/// Go/JS 风格 query escape（用于 mcloud 签名）
pub fn go_escape(s: &str) -> String { crate::bili::qenc(s) }
/// mcloud-sign：对 body 的 go_escape 结果按字符排序 -> base64 -> md5(md5(b64)+md5(ts:rnd)).upper()
pub fn sign(body: &str, ts: &str, rnd: &str) -> String {
    let enc = go_escape(body);
    let mut chars: Vec<char> = enc.chars().collect(); chars.sort();
    let sorted: String = chars.into_iter().collect();
    let b64 = b64e(sorted.as_bytes());
    md5_hex(&format!("{}{}", md5_hex(&b64), md5_hex(&format!("{}:{}", ts, rnd)))).to_uppercase()
}

fn base_default() -> String { std::env::var("BILI_SYNC_139_BASE").ok().filter(|s| !s.trim().is_empty()).unwrap_or_else(|| "https://personal-kd-njs.yun.139.com/hcy".into()) }

#[derive(Clone)]
pub struct Cloud139 { pub base: String, pub auth: String, pub phone: String, pub client: reqwest::blocking::Client }
impl Cloud139 {
    pub fn new(auth: &str) -> Result<Self, String> {
        let auth = auth.trim().trim_start_matches("Basic ").trim().to_string();
        let raw = b64d(&auth).map_err(|_| "移动云盘 Authorization 格式无效（应为 base64(pc:手机号:token)）".to_string())?;
        let s = String::from_utf8_lossy(&raw).to_string();
        let phone = s.split(':').nth(1).unwrap_or("").to_string();
        if phone.is_empty() { return Err("移动云盘 Authorization 中没有手机号".into()); }
        let client = reqwest::blocking::Client::builder().timeout(Duration::from_secs(90)).build().unwrap_or_else(|_| reqwest::blocking::Client::new());
        Ok(Self { base: base_default(), auth, phone, client })
    }
    fn catalog_body(&self) -> String {
        format!("{{\"catalogID\":\"/\",\"sortDirection\":1,\"startNumber\":1,\"endNumber\":100,\"filterType\":0,\"catalogSortType\":0,\"contentSortType\":0,\"commonAccountInfo\":{{\"account\":\"{}\",\"accountType\":1}}}}", self.phone)
    }
    pub fn call(&self, path: &str, body: &Value) -> Result<Value, String> {
        let raw = serde_json::to_string(body).map_err(|e| e.to_string())?;
        let ts = (Utc::now() + chrono::Duration::hours(8)).format("%Y-%m-%d %H:%M:%S").to_string();
        let rnd = rand_str(16);
        let sig = sign(&self.catalog_body(), &ts, &rnd);
        let url = format!("{}{}", self.base.trim_end_matches('/'), path);
        let r = self.client.post(&url).body(raw).header("Accept", "application/json, text/plain, */*")
            .header("Authorization", format!("Basic {}", self.auth)).header("CMS-DEVICE", "default")
            .header("Content-Type", "application/json;charset=UTF-8").header("Inner-Hcy-Router-Https", "1").header("Caller", "web")
            .header("mcloud-channel", "1000101").header("mcloud-client", "10701").header("mcloud-route", "001").header("mcloud-version", "7.14.0")
            .header("mcloud-sign", format!("{},{},{}", ts, rnd, sig)).header("Origin", "https://yun.139.com")
            .header("Referer", "https://yun.139.com/w/").header("User-Agent", UA_APP)
            .header("x-DeviceInfo", "||9|7.14.0|chrome|120.0.0.0|||windows 10||zh-CN|||")
            .header("x-huawei-channelSrc", "10000034").header("x-inner-ntwk", "2").header("x-m4c-caller", "PC").header("x-m4c-src", "10002")
            .header("x-SvcType", "1").header("x-yun-api-version", "v1").header("x-yun-app-channel", "10000034").header("x-yun-channel-source", "10000034")
            .header("x-yun-client-info", "||9|7.14.0|chrome|120.0.0.0|||windows 10||zh-CN|||dW5kZWZpbmVk||")
            .header("x-yun-module-type", "100").header("x-yun-svc-type", "1")
            .send().map_err(|e| format!("139 API 请求失败 {}: {}", path, e))?;
        let status = r.status(); let text = r.text().map_err(|e| e.to_string())?;
        if !status.is_success() { return Err(format!("139 API HTTP {}: {}", status, text.chars().take(120).collect::<String>())); }
        let res: Value = serde_json::from_str(&text).map_err(|_| format!("139 API 返回非 JSON: {}", text.chars().take(100).collect::<String>()))?;
        let code = match res.get("code") { Some(Value::String(s)) => s.clone(), Some(Value::Number(n)) => n.to_string(), _ => String::new() };
        if code != "0000" { return Err(format!("{}: {} {}", path, code, res.get("desc").or_else(|| res.get("message")).map(|v| v.as_str().unwrap_or("")).unwrap_or(""))); }
        Ok(res.get("data").cloned().unwrap_or(Value::Null))
    }
    pub fn list_dir(&self, parent: &str) -> Result<Vec<Value>, String> {
        let d = self.call("/file/list", &json!({"parentFileId": parent, "pageInfo": {"pageCursor": "", "pageSize": 100}, "orderBy": "updated_at", "orderDirection": "DESC"}))?;
        Ok(d.get("items").and_then(|v| v.as_array()).cloned().unwrap_or_default())
    }
    pub fn ensure_dir(&self, path: &str) -> Result<String, String> {
        let mut parent = "/".to_string();
        for part in path.split('/').filter(|p| !p.trim().is_empty()) {
            let items = self.list_dir(&parent)?;
            let hit = items.iter().find(|x| x.get("name").and_then(|v| v.as_str()) == Some(part) && x.get("type").and_then(|v| v.as_str()) == Some("folder"));
            if let Some(h) = hit { parent = h.get("fileId").map(|v| v.as_str().unwrap_or("").to_string()).unwrap_or_default(); }
            else { let d = self.call("/file/create", &json!({"parentFileId": parent, "name": part, "type": "folder"}))?;
                parent = d.get("fileId").map(|v| v.as_str().unwrap_or("").to_string()).unwrap_or_default(); if parent.is_empty() { return Err("创建云盘目录失败：未返回 fileId".into()); } }
        }
        Ok(parent)
    }
    pub fn resolve_dir_chain(&self, path: &str) -> Result<Vec<(String, String)>, String> {
        let mut chain = vec![]; let mut parent = "/".to_string();
        for part in path.split('/').filter(|p| !p.trim().is_empty()) {
            let items = self.list_dir(&parent)?;
            match items.iter().find(|x| x.get("name").and_then(|v| v.as_str()) == Some(part) && x.get("type").and_then(|v| v.as_str()) == Some("folder")) {
                Some(h) => { parent = h.get("fileId").and_then(|v| v.as_str()).unwrap_or("").to_string(); chain.push((part.to_string(), parent.clone())); }
                None => break,
            }
        }
        Ok(chain)
    }
    pub fn wait_task(&self, task_id: &str) {
        if task_id.is_empty() { return; }
        for _ in 0..20 {
            std::thread::sleep(Duration::from_millis(150));
            if let Ok(st) = self.call("/task/get", &json!({"taskId": task_id})) {
                let s = st.pointer("/taskInfo/status").or_else(|| st.get("status")).map(|v| v.as_str().unwrap_or("")).unwrap_or("").to_lowercase();
                if matches!(s.as_str(), "succeed" | "success" | "fail" | "failed" | "error") { return; }
            }
        }
    }
    pub fn remove(&self, ids: &[String]) -> Result<(), String> {
        if ids.is_empty() { return Ok(()); }
        let d = self.call("/recyclebin/batchTrash", &json!({"fileIds": ids}))?;
        let tid = d.get("taskId").and_then(|v| v.as_str()).map(|s| s.to_string())
            .or_else(|| d.pointer("/taskInfo/taskId").and_then(|v| v.as_str()).map(|s| s.to_string())).unwrap_or_default();
        self.wait_task(&tid); Ok(())
    }
    pub fn direct_url(&self, file_id: &str) -> Result<String, String> {
        let d = self.call("/file/getDownloadUrl", &json!({"fileId": file_id}))?;
        Ok(["cdnUrl", "url", "downloadUrl"].iter().find_map(|k| d.get(*k).and_then(|v| v.as_str()).filter(|s| !s.is_empty()).map(|s| s.to_string())).unwrap_or_default())
    }
    /// 分片上传（5MB 分片，顺序 PUT，支持秒传 rapidUpload，失败重建会话重试 3 次）
    pub fn upload_file(&self, dir_id: &str, file_path: &Path) -> Result<String, String> {
        let name = file_path.file_name().and_then(|s| s.to_str()).unwrap_or("file.bin").to_string();
        let meta = std::fs::metadata(file_path).map_err(|e| e.to_string())?;
        let size = meta.len();
        let mut f = File::open(file_path).map_err(|e| e.to_string())?;
        let mut hasher = sha2::Sha256::new(); { use sha2::Digest as _; let mut buf = [0u8; 256 * 1024]; loop { let n = f.read(&mut buf).map_err(|e| e.to_string())?; if n == 0 { break; } hasher.update(&buf[..n]); } }
        let digest = hex::encode({ use sha2::Digest as _; hasher.finalize() });
        let mut part_size: u64 = 5 * 1024 * 1024;
        if size > part_size * 100 { part_size = (size + 99) / 100; if part_size == 0 { part_size = 1; } }
        let mut parts_json = vec![]; let mut parts: Vec<(u64, u64)> = vec![];
        if size == 0 { parts.push((0, 0)); parts_json.push(json!({"partNumber": 1, "partSize": 0, "parallelHashCtx": {"partOffset": 0}})); }
        else { let mut off = 0u64; while off < size { let ps = part_size.min(size - off); parts.push((off, ps));
            parts_json.push(json!({"partNumber": parts.len(), "partSize": ps, "parallelHashCtx": {"partOffset": off}})); off += ps; } }
        let mut last_err = String::new();
        for attempt in 1..=3 {
            let res: Result<String, String> = (|| {
                let created = self.call("/file/create", &json!({"parentFileId": dir_id, "name": name, "type": "file", "contentHash": digest,
                    "contentHashAlgorithm": "SHA256", "contentType": "application/octet-stream", "size": size, "fileRenameMode": "auto_rename",
                    "partInfos": parts_json.iter().take(100).cloned().collect::<Vec<_>>() }))?;
                if created.get("rapidUpload").and_then(|v| v.as_bool()).unwrap_or(false) { return created.get("fileId").and_then(|v| v.as_str()).map(|s| s.to_string()).ok_or("秒传缺少 fileId".to_string()); }
                let file_id = created.get("fileId").and_then(|v| v.as_str()).unwrap_or("").to_string();
                let upload_id = created.get("uploadId").and_then(|v| v.as_str()).unwrap_or("").to_string();
                let part_infos = created.get("partInfos").and_then(|v| v.as_array()).cloned().unwrap_or_default();
                if part_infos.is_empty() { if !file_id.is_empty() { return Ok(file_id); } return Err(format!("无 partInfos/uploadUrl: {}", name)); }
                for (i, pi) in part_infos.iter().enumerate() {
                    let url = pi.get("uploadUrl").and_then(|v| v.as_str()).unwrap_or("");
                    if url.is_empty() { return Err(format!("分片 {} 无 uploadUrl", i + 1)); }
                    let (off, ps) = parts.get(i).copied().unwrap_or((0, 0));
                    let mut chunk = vec![0u8; ps as usize]; f.seek(SeekFrom::Start(off)).map_err(|e| e.to_string())?; f.read_exact(&mut chunk).map_err(|e| e.to_string())?;
                    let mut patt_err = String::new();
                    for patt in 1..=3 {
                        match self.client.put(url).header("Content-Type", "application/octet-stream").header("Content-Length", chunk.len().to_string()).body(chunk.clone()).send() {
                            Ok(r) if r.status().is_success() => { patt_err.clear(); break; }
                            Ok(r) => patt_err = format!("PUT 分片 {} 失败 HTTP {}", i + 1, r.status()),
                            Err(e) => patt_err = format!("PUT 分片 {} 失败: {}", i + 1, e),
                        }
                        if patt < 3 { std::thread::sleep(Duration::from_millis(300 * patt)); }
                    }
                    if !patt_err.is_empty() { return Err(patt_err); }
                }
                self.call("/file/complete", &json!({"fileId": file_id, "uploadId": upload_id, "contentHash": digest, "contentHashAlgorithm": "SHA256", "size": size}))?;
                if file_id.is_empty() { return Err("上传完成但缺少 fileId".into()); }
                Ok(file_id)
            })();
            match res { Ok(id) => return Ok(id), Err(e) => { last_err = format!("上传失败(第{}次): {}", attempt, e); std::thread::sleep(Duration::from_millis(500)); } }
        }
        Err(last_err)
    }
}

// ================= 139 扫码登录（qr139.ts 移植） =================
fn login_url() -> String { std::env::var("BILI_SYNC_139_LOGIN_URL").ok().filter(|s| !s.trim().is_empty()).unwrap_or_else(|| "https://user-njs.yun.139.com/user/thirdlogin".into()) }
fn sha1_upper(s: &str) -> String { let mut h = Sha1::new(); h.update(s.as_bytes()); hex::encode(h.finalize()).to_uppercase() }
fn pkcs7_unpad(data: &[u8]) -> Vec<u8> { if data.is_empty() { return vec![]; } let n = *data.last().unwrap() as usize; if n == 0 || n > 16 || n > data.len() { return data.to_vec(); } data[..data.len()-n].to_vec() }

pub struct Login139 { pub client: reqwest::blocking::Client }
#[derive(Debug, Clone)]
pub struct Login139Poll { pub status: String, pub message: String, pub authorization: Option<String> }
impl Login139 {
    pub fn new() -> Self { Self { client: reqwest::blocking::Client::builder().timeout(Duration::from_secs(20)).build().unwrap_or_else(|_| reqwest::blocking::Client::new()) } }
    pub fn start(&self) -> (String, String) {
        let sid = rand_str(16); let vid = rand_str(32);
        let qr_url = format!("https://yun.139.com/w/#/qrcLogin?sID={}&dID={}&cType=9", sid, vid);
        let sess = json!({"ts": Utc::now().timestamp(), "sid": sid, "vid": vid});
        let token = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(sess.to_string().as_bytes());
        (token, qr_url)
    }
    fn decrypt_transport(&self, text: &str) -> Option<String> {
        let mut s = text.trim().to_string();
        if s.starts_with('"') { if let Ok(Value::String(v)) = serde_json::from_str::<Value>(&s) { s = v; } }
        let raw = b64d(&s).ok()?;
        if raw.len() < 32 || raw.len() % 16 != 0 { return None; }
        let (iv, ct) = raw.split_at(16);
        let dec = cbc::Decryptor::<aes::Aes256>::new_from_slices(QR_TRANSPORT_KEY.as_bytes(), iv).ok()?;
        let pt = dec.decrypt_padded_vec_mut::<Pkcs7>(ct).ok()?;
        Some(String::from_utf8_lossy(&pt).to_string())
    }
    fn parse_qr_data(&self, raw: &Value) -> Value {
        match raw {
            Value::Object(_) => raw.clone(),
            Value::String(s) => {
                let st = s.trim();
                if st.is_empty() { return json!({}); }
                if st.starts_with('{') { return serde_json::from_str(st).unwrap_or_else(|_| json!({})); }
                // hex -> AES-128-ECB
                let hx = st.trim_start_matches("0x").trim_start_matches("0X");
                if hx.len() % 2 != 0 { return json!({}); }
                let mut bytes = Vec::with_capacity(hx.len() / 2);
                for i in (0..hx.len()).step_by(2) { match u8::from_str_radix(&hx[i..i+2], 16) { Ok(b) => bytes.push(b), Err(_) => return json!({}) } }
                let cipher = match aes::Aes128::new_from_slice(QR_DATA_KEY.as_bytes()) { Ok(c) => c, Err(_) => return json!({}) };
                let mut dec = vec![0u8; bytes.len()];
                for (i, chunk) in bytes.chunks(16).enumerate() { if chunk.len() < 16 { return json!({}); }
                    let mut blk = aes::cipher::generic_array::GenericArray::clone_from_slice(chunk);
                    cipher.decrypt_block(&mut blk); dec[i*16..(i+1)*16].copy_from_slice(&blk); }
                let unp = pkcs7_unpad(&dec);
                serde_json::from_slice(&unp).unwrap_or_else(|_| json!({}))
            }
            _ => json!({}),
        }
    }
    pub fn poll(&self, token: &str) -> Login139Poll {
        let raw = match base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(token) { Ok(b) => b, Err(_) => return Login139Poll { status: "failed".into(), message: "会话无效".into(), authorization: None } };
        let sess: Value = match serde_json::from_slice(&raw) { Ok(v) => v, Err(_) => return Login139Poll { status: "failed".into(), message: "会话无效".into(), authorization: None } };
        let ts0 = sess.get("ts").and_then(|v| v.as_i64()).unwrap_or(0);
        let sid = sess.get("sid").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let vid = sess.get("vid").and_then(|v| v.as_str()).unwrap_or("").to_string();
        if sid.is_empty() || Utc::now().timestamp() - ts0 > 300 { return Login139Poll { status: "expired".into(), message: "二维码已过期".into(), authorization: None }; }
        let secinfo = sha1_upper(&format!("fetion.com.cn:{}", sid));
        let plain = format!("{{\"msisdn\":\"\",\"random\":\"\",\"dycpwd\":\"{}\",\"cpid\":292,\"clienttype\":670,\"version\":\"mCloud_4.3.0_536\",\"pintype\":21,\"secinfo\":\"{}\",\"loginMode\":\"0\",\"extInfo\":{{}}}}", sid, secinfo);
        let mut rng = rand::thread_rng(); let iv: [u8; 16] = rng.gen(); 
        let enc = cbc::Encryptor::<aes::Aes256>::new_from_slices(QR_TRANSPORT_KEY.as_bytes(), &iv).unwrap();
        let mut payload = iv.to_vec(); payload.extend_from_slice(&enc.encrypt_padded_vec_mut::<Pkcs7>(plain.as_bytes()));
        let body = serde_json::to_string(&b64e(&payload)).unwrap_or_default();
        let ts = (Utc::now() + chrono::Duration::hours(8)).format("%Y-%m-%d %H:%M:%S").to_string();
        let rnd = rand_str(16); let sg = sign(&plain, &ts, &rnd);
        let xdi = format!("||9|7.17.9|chrome|120.0.0.0|{}||windows 10||zh-CN|||", vid);
        let xci = format!("||9|7.17.9|chrome|120.0.0.0|{}||windows 10||zh-CN|||dW5kZWZpbmVk||", vid);
        let r = match self.client.post(login_url()).body(body)
            .header("Accept", "application/json, text/plain, */*").header("CMS_DEVICE", "default")
            .header("Content-Type", "application/json;charset=UTF-8").header("Inner-Hcy-Router-Https", "1").header("Caller", "web")
            .header("mcloud-channel", "1000101").header("mcloud-client", "10701").header("mcloud-route", "001")
            .header("mcloud-sign", format!("{},{},{}", ts, rnd, sg)).header("mcloud-version", "7.17.9")
            .header("Origin", "https://yun.139.com").header("Referer", "https://yun.139.com/w/").header("User-Agent", UA_WEB)
            .header("x-DeviceInfo", &xdi).header("x-yun-client-info", &xci).header("hcy-cool-flag", "1")
            .send() { Ok(r) => r, Err(_) => return Login139Poll { status: "waiting".into(), message: "等待扫码".into(), authorization: None } };
        let text = r.text().unwrap_or_default();
        if text.trim().is_empty() { return Login139Poll { status: "waiting".into(), message: "等待扫码".into(), authorization: None }; }
        let envelope: Value = self.decrypt_transport(&text).and_then(|s| serde_json::from_str(&s).ok())
            .or_else(|| serde_json::from_str(&text).ok()).unwrap_or(Value::Null);
        let success = match envelope.get("success") { Some(Value::Bool(b)) => *b, Some(Value::String(s)) => s == "true", _ => false };
        let code = match envelope.get("code") { Some(Value::String(s)) => s.clone(), Some(Value::Number(n)) => n.to_string(), _ => String::new() };
        let status_code = match envelope.get("statusCode") { Some(Value::String(s)) => s.clone(), Some(Value::Number(n)) => n.to_string(), _ => String::new() };
        let data = self.parse_qr_data(envelope.get("data").unwrap_or(&Value::Null));
        let find_deep = |keys: &[&str]| -> String {
            fn rec(v: &Value, want: &[String]) -> String {
                match v {
                    Value::String(s) => String::new(), Value::Number(n) => {
                        let _ = n; String::new() },
                    Value::Array(a) => { for x in a { let r = rec(x, want); if !r.is_empty() { return r; } } String::new() }
                    Value::Object(m) => {
                        for (k, v) in m { if want.contains(&k.to_lowercase()) { let s = match v { Value::String(s) => s.trim().to_string(), Value::Number(n) => n.to_string(), _ => String::new() }; if !s.is_empty() { return s; } } }
                        for (_, v) in m { let r = rec(v, want); if !r.is_empty() { return r; } } String::new()
                    }
                    _ => String::new(),
                }
            }
            let want: Vec<String> = keys.iter().map(|k| k.to_lowercase()).collect(); rec(&data, &want)
        };
        let mut has_creds = false;
        for k in ["account","msisdn","phoneNumber","authToken","token","accessToken"] { if data.get(k).map(|v| match v { Value::String(s) => !s.is_empty(), Value::Number(_) => true, _ => false }).unwrap_or(false) { has_creds = true; } }
        let deep_acc = find_deep(&["account","msisdn","phoneNumber","encryptAccount"]);
        if !deep_acc.is_empty() { has_creds = true; }
        if has_creds || success || code == "0" || code == "0000" || status_code == "200" {
            let mut acct = data.get("account").map(|v| v.as_str().unwrap_or("")).unwrap_or("").trim().to_string();
            if acct.is_empty() { acct = data.get("msisdn").map(|v| v.as_str().unwrap_or("")).unwrap_or("").trim().to_string(); }
            if acct.is_empty() { acct = data.get("phoneNumber").map(|v| v.as_str().unwrap_or("")).unwrap_or("").trim().to_string(); }
            if acct.is_empty() { acct = find_deep(&["account","msisdn","phoneNumber"]); }
            if acct.is_empty() {
                let enc_acc = data.get("encryptAccount").and_then(|v| v.as_str()).map(|s| s.to_string()).unwrap_or_else(|| find_deep(&["encryptAccount"]));
                if !enc_acc.is_empty() { acct = b64d(&enc_acc).map(|b| String::from_utf8_lossy(&b).trim().to_string()).unwrap_or(enc_acc); }
            }
            let mut tok = data.get("token").map(|v| v.as_str().unwrap_or("")).unwrap_or("").trim().to_string();
            if tok.is_empty() { tok = data.get("authToken").map(|v| v.as_str().unwrap_or("")).unwrap_or("").trim().to_string(); }
            if tok.is_empty() { tok = data.get("accessToken").map(|v| v.as_str().unwrap_or("")).unwrap_or("").trim().to_string(); }
            if tok.is_empty() { tok = find_deep(&["authToken","token","accessToken"]); }
            if !acct.is_empty() && !tok.is_empty() {
                return Login139Poll { status: "success".into(), message: "登录成功".into(), authorization: Some(b64e(format!("pc:{}:{}", acct, tok).as_bytes())) };
            }
            return Login139Poll { status: "failed".into(), message: "扫码成功但未返回账号或令牌".into(), authorization: None };
        }
        if code == "200059542" || Utc::now().timestamp() - ts0 > 300 { return Login139Poll { status: "expired".into(), message: "二维码已过期".into(), authorization: None }; }
        if ["200059549","200059543","200059545","200059546","200059547","9101"].contains(&code.as_str()) {
            return Login139Poll { status: "failed".into(), message: envelope.get("message").and_then(|v| v.as_str()).unwrap_or("登录失败").to_string(), authorization: None };
        }
        Login139Poll { status: "waiting".into(), message: "请用移动云盘 App 扫码并在手机上确认".into(), authorization: None }
    }
}
