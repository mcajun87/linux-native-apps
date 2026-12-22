//! 任务执行器：账号池 + 调度 + 豆包/即梦页面驱动（系统 Chromium CDP）。
//! 驱动语义对齐上游 core/drivers/doubao.py、jimeng.py 的核心流程：
//! 登录检测 → 写提示词（豆包追加视频声明三行）→ 发送 → 轮询成片/报错分类 → 下载 → 成片校验 → 输出目录分类。

use crate::canvas::cdp::{self, Cdp};
use crate::canvas::store::{self, Account, CanvasHandle, Task};
use serde_json::Value;
use std::path::PathBuf;
use std::time::{Duration, Instant};

fn log(msg: &str) {
    store::log_line(msg);
}

fn is_cancelled(h: &CanvasHandle, id: &str) -> bool {
    let p = h.data.lock().unwrap();
    match p.tasks.iter().find(|t| t.id == id) {
        Some(t) => t.cancel_requested || t.status == "cancelled" || !matches!(t.status.as_str(), "running" | "generating" | "downloading"),
        None => true,
    }
}

fn set_stage(h: &CanvasHandle, id: &str, stage: &str, progress: Option<i64>) {
    let before = h.data.lock().unwrap().tasks.iter().find(|t| t.id == id).map(|t| t.stage.clone()).unwrap_or_default();
    h.update_task(id, |t| {
        t.stage = stage.to_string();
        if let Some(p) = progress {
            t.progress = p.clamp(0, 100);
        }
    });
    if before != stage { log(&format!("[stage] {} {}", id, stage)); }
    h.save_now();
}

fn set_status(h: &CanvasHandle, id: &str, status: &str, stage: &str) {
    h.update_task(id, |t| {
        t.status = status.to_string();
        t.stage = stage.to_string();
    });
    log(&format!("[status] {} -> {} ({})", id, status, stage));
    h.save_now();
}

#[derive(Debug)]
pub struct RunError {
    pub code: String,
    pub msg: String,
}

fn err(code: &str, msg: impl Into<String>) -> RunError {
    RunError { code: code.to_string(), msg: msg.into() }
}

fn js_str(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_else(|_| "\"\"".into())
}

const PAGE_STATE_JS: &str = r#"(()=>{
  const b=((document.body&&document.body.innerText)||'');
  const comp=!!((document.querySelector('#input-engine-container [contenteditable="true"]')||document.querySelector('.tiptap.ProseMirror[contenteditable="true"]')||document.querySelector('[contenteditable="true"]')||document.querySelector('textarea')));
  const loginBtn=[...document.querySelectorAll('button,a,[role="button"]')].some(e=>{const t=(e.innerText||'').replace(/\s+/g,' ').trim(); return t==='登录'||t==='立即登录'||t==='登录/注册';});
  const vs=[...document.querySelectorAll('video')].map(v=>v.currentSrc||v.src||'').filter(Boolean);
  return JSON.stringify({url:location.href, body:b.slice(0,8000), composer:comp, loginBtn:loginBtn, videos:vs,
    captcha:/请完成安全验证|拖动滑块|拖动完成|人机验证|验证码/.test(b)});
})()"#;

const FILL_JS: &str = r#"(function(arg){
  const sels=['#input-engine-container [contenteditable="true"]','.tiptap.ProseMirror[contenteditable="true"]','[contenteditable="true"]','textarea'];
  let ed=null;
  for(const s of sels){for(const el of document.querySelectorAll(s)){const r=el.getBoundingClientRect();if(r.width>4&&r.height>4){ed=el;break;}}if(ed)break;}
  if(!ed) return JSON.stringify({ok:false});
  ed.focus();
  if(ed.tagName==='TEXTAREA'||ed.tagName==='INPUT'){
    const proto=Object.getPrototypeOf(ed); const d=Object.getOwnPropertyDescriptor(proto,'value');
    if(d&&d.set){d.set.call(ed,arg);}else{ed.value=arg;}
    ed.dispatchEvent(new Event('input',{bubbles:true}));
  }else{
    ed.innerText=arg;
    ed.dispatchEvent(new InputEvent('input',{bubbles:true,inputType:'insertText',data:arg}));
  }
  return JSON.stringify({ok:true});
})"#;

const SEND_JS: &str = r#"(()=>{
  const sels=['button[data-testid="chat_input_send_button"]','button[data-testid="send-button"]','#send-button','button[type="submit"]','[data-testid="dreamina.generator.submit"]'];
  for(const s of sels){for(const b of document.querySelectorAll(s)){const r=b.getBoundingClientRect();if(r.width>4&&r.height>4&&!b.disabled){b.click();return JSON.stringify({ok:true,via:s});}}}
  const bs=[...document.querySelectorAll('#input-engine-container button,button')];
  for(const b of bs){const t=(b.innerText||'').trim();const al=(b.getAttribute('aria-label')||'');const r=b.getBoundingClientRect();if(r.width>4&&r.height>4&&!b.disabled&&(t==='发送'||t==='生成'||t==='提交'||t==='立即生成'||al.includes('发送'))){b.click();return JSON.stringify({ok:true,via:'text'});}}
  return JSON.stringify({ok:false});
})()"#;

fn page_state(cdp: &mut Cdp) -> Result<Value, String> {
    let s = cdp.eval(PAGE_STATE_JS, false)?.as_str().unwrap_or("{}").to_string();
    Ok(serde_json::from_str(&s).unwrap_or(Value::Null))
}

fn classify_body(body: &str) -> Option<(String, String)> {
    let quota = ["免费额度已用尽", "免费额度已用完", "额度已用尽", "额度已用完", "额度不足", "今日额度", "次数已用完", "今日免费额度", "额度用完", "近7天免费额度", "近 7 天免费额度"];
    if quota.iter().any(|s| body.contains(s)) {
        return Some(("quota".into(), "额度已用尽（页面提示额度不足/已用尽）".into()));
    }
    let moderation = ["无法生成你要求的内容", "我无法帮你生成", "我无法提供该", "无法满足你的要求", "无法满足你的请求", "审核不通过", "审核未通过", "未通过审核", "审核失败", "内容违规", "违规内容", "违反社区规范", "违反平台规范", "违反使用规范", "违反相关规定"];
    if moderation.iter().any(|s| body.contains(s)) {
        return Some(("moderation".into(), "审核不通过：豆包拒绝生成（无法生成你要求的内容；提示词/参考图可能触发内容审核），任务已结束".into()));
    }
    if body.contains("登录已失效") || body.contains("请重新登录") || body.contains("账号登录已失效") || body.contains("登录状态已失效") {
        return Some(("login".into(), "账号登录已失效（页面提示重新登录）".into()));
    }
    let novideo = ["无法直接调用视频生成引擎", "当前这个对话环境无法直接调用视频生成引擎", "不能一键生成成片", "没有内置", "无法直接生成视频", "不能直接生成视频", "不支持直接生成", "不支持直接渲染", "已为你整理好", "已生成视频生成提示词"];
    let mut hit = 0;
    for s in novideo { if body.contains(s) { hit += 1; } }
    if hit >= 2 || body.contains("当前这个对话环境无法直接调用视频生成引擎") || body.contains("不能一键生成成片") {
        return Some(("novideo".into(), "豆包连续回复无法直接生成视频（该账号可能没有视频生成额度或资格）".into()));
    }
    if body.contains("视频生成失败") || body.contains("生成失败") {
        return Some(("genfail".into(), "豆包页面显示视频生成失败（常见是参考图没随节点提交、内容受限或参数不支持）".into()));
    }
    None
}

fn check_login(cdp: &mut Cdp) -> Result<(), RunError> {
    // 带确认的未登录判断：刚打开页面时先渲染登录按钮，稍等再判（对齐上游 _login_failed）
    let mut last = Value::Null;
    for _ in 0..3 {
        match page_state(cdp) {
            Ok(st) => {
                last = st.clone();
                let body = last.get("body").and_then(|v| v.as_str()).unwrap_or("");
                let comp = last.get("composer").and_then(|v| v.as_bool()).unwrap_or(false);
                let login_btn = last.get("loginBtn").and_then(|v| v.as_bool()).unwrap_or(false);
                let url = last.get("url").and_then(|v| v.as_str()).unwrap_or("");
                let captcha = last.get("captcha").and_then(|v| v.as_bool()).unwrap_or(false);
                if captcha {
                    return Err(err("captcha", "页面弹出了人机验证（选图/拖动），请在该账号页面手动完成验证后重试"));
                }
                if comp && !url.contains("/login") {
                    return Ok(());
                }
                if login_btn || body.contains("扫码登录") || body.contains("验证码登录") || url.contains("/login") {
                    std::thread::sleep(Duration::from_millis(1200));
                    continue;
                }
                std::thread::sleep(Duration::from_millis(800));
            }
            Err(e) => return Err(err("browser", format!("读取账号页面失败：{}", e))),
        }
    }
    let body = last.get("body").and_then(|v| v.as_str()).unwrap_or("");
    if body.contains("扫码登录") || body.contains("验证码登录") || last.get("loginBtn").and_then(|v| v.as_bool()).unwrap_or(false) {
        return Err(err("login", "账号未登录（或登录态已失效），请先在账号卡片点「登录」完成登录"));
    }
    Err(err("composer", "未能识别对话框输入框（页面可能未加载完成或布局已变）"))
}

fn wait_composer(cdp: &mut Cdp, timeout_sec: i64) -> Result<(), RunError> {
    let deadline = Instant::now() + Duration::from_secs(timeout_sec.max(5) as u64);
    while Instant::now() < deadline {
        if let Ok(st) = page_state(cdp) {
            if st.get("composer").and_then(|v| v.as_bool()).unwrap_or(false) {
                return Ok(());
            }
            if st.get("captcha").and_then(|v| v.as_bool()).unwrap_or(false) {
                return Err(err("captcha", "页面弹出了人机验证（选图/拖动），请在该账号页面手动完成验证后重试"));
            }
        }
        std::thread::sleep(Duration::from_millis(700));
    }
    Err(err("composer", "输入框没找到，页面可能没加载完，请重试"))
}

fn videos(cdp: &mut Cdp) -> Vec<String> {
    let js = "JSON.stringify([...document.querySelectorAll('video')].map(v=>v.currentSrc||v.src||'').filter(Boolean))";
    match cdp.eval(js, false) {
        Ok(v) => v.as_str().and_then(|s| serde_json::from_str::<Vec<String>>(s).ok()).unwrap_or_default(),
        Err(_) => Vec::new(),
    }
}

fn upload_images(cdp: &mut Cdp, images: &[String]) -> Result<(), RunError> {
    if images.is_empty() { return Ok(()); }
    for p in images {
        if !std::path::Path::new(p).exists() {
            return Err(err("upload", format!("参考图不存在：{}", p)));
        }
    }
    let mut done = false;
    for _ in 0..8 {
        let has_input = cdp.eval("document.querySelectorAll('input[type=file]').length", false).ok()
            .and_then(|v| v.as_i64()).unwrap_or(0) > 0;
        if !has_input {
            let _ = cdp.eval(
                r#"(()=>{const bs=[...document.querySelectorAll('button,[role=button]')];for(const b of bs){const t=(b.innerText||'').trim();const al=b.getAttribute('aria-label')||'';if(t.includes('上传')||t.includes('参考图')||al.includes('上传')){b.click();return true;}}return false;})()"#,
                false,
            );
            std::thread::sleep(Duration::from_millis(900));
        }
        if let Ok(true) = cdp.set_files("input[type=file]", images) {
            done = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(700));
    }
    if !done {
        return Err(err("upload", "参考图上传失败（未找到上传入口或 input[type=file]）"));
    }
    // 给页面处理缩略图的时间（等待“上传中/处理中”消失，最多 12 秒）
    let deadline = Instant::now() + Duration::from_secs(12);
    while Instant::now() < deadline {
        let busy = cdp.eval("document.body.innerText.includes('上传中')||document.body.innerText.includes('处理中')", false)
            .ok().and_then(|v| v.as_bool()).unwrap_or(false);
        if !busy { break; }
        std::thread::sleep(Duration::from_millis(700));
    }
    std::thread::sleep(Duration::from_millis(1200));
    Ok(())
}

fn write_prompt(cdp: &mut Cdp, prompt: &str) -> Result<(), RunError> {
    let js = format!("{}({})", FILL_JS, js_str(prompt));
    let res = cdp.eval(&js, false).map_err(|e| err("composer", format!("写入提示词失败：{}", e)))?;
    let s = res.as_str().unwrap_or("{}");
    let ok = s.contains("\"ok\":true");
    if !ok { return Err(err("composer", "未能写入提示词（找不到输入框或输入框不可见）")); }
    std::thread::sleep(Duration::from_millis(350));
    Ok(())
}

fn click_send(cdp: &mut Cdp) -> Result<(), RunError> {
    let res = cdp.eval(SEND_JS, false).map_err(|e| err("send", format!("发送按钮脚本失败：{}", e)))?;
    let s = res.as_str().unwrap_or("");
    if !s.contains("\"ok\":true") {
        cdp.press_enter().map_err(|e| err("send", format!("按 Enter 发送失败：{}", e)))?;
        std::thread::sleep(Duration::from_millis(600));
    }
    std::thread::sleep(Duration::from_millis(700));
    Ok(())
}

fn download_result(cdp: &mut Cdp, url: &str, dest: &PathBuf, referer: &str) -> Result<u64, String> {
    if url.starts_with("data:") {
        // data URL 不常见；跳过 fetch 直下
    }
    let cookies = cdp.cookies();
    match cdp::download_url(url, dest, &cookies, referer) {
        Ok(n) => {
            if cdp::verify_video(dest, true).is_ok() { return Ok(n); }
            let _ = std::fs::remove_file(dest);
        }
        Err(e) => log(&format!("[download] direct failed: {}", e)),
    }
    // 兜底：浏览器上下文 fetch
    if let Ok(n) = cdp::download_via_js(cdp, url, dest) {
        if cdp::verify_video(dest, true).is_ok() {
            return Ok(n);
        }
        let _ = std::fs::remove_file(dest);
    }
    // 再试一次直下（等待瞬时错误恢复）
    std::thread::sleep(Duration::from_millis(1200));
    let cookies = cdp.cookies();
    let n = cdp::download_url(url, dest, &cookies, referer).map_err(|e| format!("成片下载失败：{}", e))?;
    cdp::verify_video(dest, true)?;
    Ok(n)
}

fn wait_for_new_video(
    h: &CanvasHandle,
    task_id: &str,
    cdp: &mut Cdp,
    baseline: &[String],
    timeout_sec: i64,
    extra_js_videos: Option<&str>,
) -> Result<String, RunError> {
    let start = Instant::now();
    let deadline = start + Duration::from_secs(timeout_sec.max(20) as u64);
    let mut last_err = String::new();
    while Instant::now() < deadline {
        if is_cancelled(h, task_id) {
            return Err(err("cancelled", "已取消"));
        }
        // 页面级错误 / 登录态检测
        if let Ok(st) = page_state(cdp) {
            let body = st.get("body").and_then(|v| v.as_str()).unwrap_or("");
            if st.get("captcha").and_then(|v| v.as_bool()).unwrap_or(false) {
                return Err(err("captcha", "页面弹出了人机验证，请在该账号页面手动完成验证后重试"));
            }
            if let Some((code, msg)) = classify_body(body) {
                return Err(err(&code, msg));
            }
            // progress 提示
            if let Some(p) = parse_progress(body) {
                set_stage(h, task_id, &format!("生成中… {}%", p), Some(p.min(85)));
            }
        }
        let mut now = videos(cdp);
        if let Some(js) = extra_js_videos {
            if let Ok(v) = cdp.eval(js, false) {
                if let Some(s) = v.as_str() {
                    if let Ok(mut more) = serde_json::from_str::<Vec<String>>(s) {
                        now.append(&mut more);
                    }
                }
            }
        }
        for v in &now {
            if !v.is_empty() && !baseline.iter().any(|b| b == v) {
                return Ok(v.clone());
            }
        }
        if last_err.is_empty() { last_err = String::new(); }
        std::thread::sleep(Duration::from_millis(1800));
    }
    let wait = timeout_sec;
    Err(err("timeout", format!("等待成片超时（{} 秒）", wait)))
}

fn parse_progress(body: &str) -> Option<i64> {
    let idx = body.find("生成中")?;
    let tail = &body[idx..];
    let mut num = String::new();
    let mut started = false;
    for c in tail.chars().take(24) {
        if c.is_ascii_digit() { num.push(c); started = true; }
        else if started { break; }
    }
    let n: i64 = num.parse().ok()?;
    if (0..=100).contains(&n) { Some(n) } else { None }
}

fn js_click_text(words: &[&str], selector: &str) -> String {
    let ws = words.iter().map(|w| js_str(w)).collect::<Vec<_>>().join(",");
    format!(
        r#"(()=>{{const words=[{ws}];const els=[...document.querySelectorAll({sel})];for(const el of els){{const r=el.getBoundingClientRect();if(r.width<4||r.height<4)continue;const t=(el.innerText||'').replace(/\s+/g,' ').trim();if(words.includes(t)){{el.click();return JSON.stringify({{ok:true,text:t}});}}}}return JSON.stringify({{ok:false}});}})()"#,
        ws = ws,
        sel = js_str(selector)
    )
}

fn run_doubao_chat(
    h: &CanvasHandle,
    task: &Task,
    acc: &Account,
    timeout_sec: i64,
    settings: &store::Settings,
) -> Result<(String, u64), RunError> {
    let base_url = std::env::var("DOUBAO_CANVAS_CHAT_URL").unwrap_or_else(|_| settings.chat_url.clone());
    let headless = settings.headless_chat && std::env::var("DOUBAO_CANVAS_VISIBLE").is_err();
    set_stage(h, &task.id, "启动中", Some(5));
    log(&format!("[cdp] opening {} for account {} port {}", base_url, acc.name, cdp::account_port(acc)));
    let mut cdp = cdp::open_for_account(h, acc, &base_url, headless).map_err(|e| { log(&format!("[cdp] open failed: {}", e)); err("browser", e) })?;
    log("[cdp] connected");
    set_stage(h, &task.id, "检查账号", Some(10));
    check_login(&mut cdp)?;
    wait_composer(&mut cdp, 25)?;
    let baseline = videos(&mut cdp);

    if !task.images.is_empty() {
        set_stage(h, &task.id, "上传参考图", Some(15));
        upload_images(&mut cdp, &task.images)?;
    }
    let full_prompt = store::build_prompt(&task.prompt, &task.model, &task.ratio, &task.duration);
    set_stage(h, &task.id, "写入提示词", Some(20));
    write_prompt(&mut cdp, &full_prompt)?;
    log(&format!("[prompt] written {} chars", full_prompt.chars().count()));
    set_status(h, &task.id, "generating", "已发送，等待生成…");
    h.update_task(&task.id, |t| t.progress = 25);
    click_send(&mut cdp)?;
    log("[send] clicked");
    // 若页面提示“需要确认”，自动发送一次 nudge（对齐上游 nudge_text）
    let nudge_at = Instant::now() + Duration::from_secs(8);
    let deadline = Instant::now() + Duration::from_secs(timeout_sec.max(30) as u64);
    let mut nudged = false;
    let mut video_url: Option<String> = None;
    let mut last_progress_check = Instant::now();
    while Instant::now() < deadline {
        if is_cancelled(h, &task.id) { return Err(err("cancelled", "已取消")); }
        if let Ok(st) = page_state(&mut cdp) {
            let body = st.get("body").and_then(|v| v.as_str()).unwrap_or("").to_string();
            if st.get("captcha").and_then(|v| v.as_bool()).unwrap_or(false) {
                return Err(err("captcha", "页面弹出了人机验证，请在该账号页面手动完成验证后重试"));
            }
            if let Some((code, msg)) = classify_body(&body) {
                return Err(err(&code, msg));
            }
            if !nudged && Instant::now() >= nudge_at && (body.contains("确认后") || body.contains("请确认") || body.contains("需要你确认") || body.contains("我需要你确认")) {
                nudged = true;
                let nudge = if settings.nudge_text.trim().is_empty() { "直接生成视频" } else { settings.nudge_text.trim() };
                let _ = write_prompt(&mut cdp, nudge);
                let _ = click_send(&mut cdp);
            }
            if last_progress_check.elapsed() >= Duration::from_millis(1800) {
                last_progress_check = Instant::now();
                if let Some(p) = parse_progress(&body) {
                    set_stage(h, &task.id, &format!("生成中… {}%", p), Some(p.min(85)));
                } else if body.contains("生成中") || body.contains("正在生成") || body.contains("正在排队") {
                    let cur = h.data.lock().unwrap().tasks.iter().find(|t| t.id == task.id).map(|t| t.progress).unwrap_or(25);
                    set_stage(h, &task.id, "生成中…", Some(cur.max(35).min(80)));
                }
            }
        }
        let now = videos(&mut cdp);
        if let Some(v) = now.iter().find(|v| !v.is_empty() && !baseline.iter().any(|b| b == *v)) {
            video_url = Some(v.clone());
            break;
        }
        std::thread::sleep(Duration::from_millis(1400));
    }
    let url = video_url.ok_or_else(|| err("timeout", format!("等待成片超时（{} 秒）", timeout_sec)))?;
    log(&format!("[video] found {}", url));
    set_status(h, &task.id, "downloading", "检测到成片，开始下载");
    h.update_task(&task.id, |t| t.progress = 90);
    let dest = h.output_path(task);
    let size = download_result(&mut cdp, &url, &dest, "https://www.doubao.com/").map_err(|e| err("exception", e))?;
    Ok((dest.to_string_lossy().to_string(), size))
}

fn run_doubao_canvas(
    h: &CanvasHandle,
    task: &Task,
    acc: &Account,
    timeout_sec: i64,
    settings: &store::Settings,
) -> Result<(String, u64), RunError> {
    let base_url = std::env::var("DOUBAO_CANVAS_CHAT_URL").unwrap_or_else(|_| settings.chat_url.clone());
    let headless = settings.headless_canvas && std::env::var("DOUBAO_CANVAS_VISIBLE").is_err();
    set_stage(h, &task.id, "启动中", Some(4));
    let mut cdp = cdp::open_for_account(h, acc, &base_url, headless).map_err(|e| err("browser", e))?;
    check_login(&mut cdp)?;
    wait_composer(&mut cdp, 25)?;

    set_stage(h, &task.id, "切换到工作页", Some(8));
    // 切到「工作」
    let _ = cdp.eval(&js_click_text(&["工作"], "button,[role=button],[role=tab],a,div,span"), false);
    std::thread::sleep(Duration::from_millis(1500));
    // 云电脑
    let _ = cdp.eval(&js_click_text(&["云电脑"], "button,[role=button],[role=tab],a,div,span"), false);
    std::thread::sleep(Duration::from_millis(1500));
    // 技能 → 创建画布
    let click_skill = r#"(()=>{const b=document.querySelector('button[data-testid="general-agent-skill-button"]'); if(b){b.click();return true;} const bs=[...document.querySelectorAll('#input-engine-container button,button')]; for(const x of bs){if((x.innerText||'').trim()==='技能'){x.click();return true;}} return false;})()"#;
    cdp.eval(click_skill, false).map_err(|e| err("canvas", format!("点击技能失败：{}", e)))?;
    std::thread::sleep(Duration::from_millis(1200));
    let r = cdp.eval(&js_click_text(&["创建画布"], "button,[role=button],[role=menuitem],span,div,[role=option]"), false)
        .map_err(|e| err("canvas", format!("创建画布脚本失败：{}", e)))?;
    if !r.as_str().unwrap_or("").contains("\"ok\":true") {
        return Err(err("canvas", "未能通过「技能 → 创建画布」打开画布（找不到技能按钮或创建画布项）"));
    }
    set_stage(h, &task.id, "正在打开画布…", Some(12));
    let deadline = Instant::now() + Duration::from_secs(20);
    let mut flow_ok = false;
    while Instant::now() < deadline {
        if is_cancelled(h, &task.id) { return Err(err("cancelled", "已取消")); }
        let ok = cdp.eval("!!document.querySelector('.react-flow')", false).ok().and_then(|v| v.as_bool()).unwrap_or(false);
        if ok { flow_ok = true; break; }
        std::thread::sleep(Duration::from_millis(800));
    }
    if !flow_ok {
        if let Ok(st) = page_state(&mut cdp) {
            let body = st.get("body").and_then(|v| v.as_str()).unwrap_or("");
            if let Some((code, msg)) = classify_body(body) { return Err(err(&code, msg)); }
        }
        return Err(err("canvas", "画布界面未出现（可能额度不足/被限制/布局已变）"));
    }
    set_stage(h, &task.id, "画布已打开，创建视频节点…", Some(18));
    // 点画布工具栏「视频生成」
    let create_node = r#"(()=>{const bs=[...document.querySelectorAll('button[aria-label="视频生成"],button[aria-label*="视频生成"]')];for(const b of bs){const r=b.getBoundingClientRect();if(r.width<4||r.height<4)continue;b.click();return true;}return false;})()"#;
    cdp.eval(create_node, false).map_err(|e| err("canvas", format!("点击画布视频生成失败：{}", e)))?;
    let deadline = Instant::now() + Duration::from_secs(20);
    let mut node_id = String::new();
    while Instant::now() < deadline {
        if is_cancelled(h, &task.id) { return Err(err("cancelled", "已取消")); }
        let v = cdp.eval("JSON.stringify([...document.querySelectorAll('.react-flow__node')].map(n=>n.getAttribute('data-id')||'').filter(Boolean))", false)
            .map_err(|e| err("canvas", format!("读取画布节点失败：{}", e)))?;
        if let Some(s) = v.as_str() {
            if let Ok(arr) = serde_json::from_str::<Vec<String>>(s) {
                if let Some(id) = arr.last() {
                    node_id = id.clone();
                    break;
                }
            }
        }
        std::thread::sleep(Duration::from_millis(800));
    }
    if node_id.is_empty() {
        return Err(err("canvas", "创建画布节点超时（点「视频生成」未生成节点）"));
    }
    // 选中节点
    let select_js = format!(
        r#"(()=>{{const n=document.querySelector('.react-flow__node[data-id="{}"]'); if(!n) return false; n.click(); const r=n.getBoundingClientRect(); return true;}})()"#,
        node_id.replace('"', "")
    );
    let _ = cdp.eval(&select_js, false);
    std::thread::sleep(Duration::from_millis(1200));
    if !task.images.is_empty() {
        set_stage(h, &task.id, "上传参考图", Some(22));
        upload_images(&mut cdp, &task.images)?;
    }
    let full_prompt = store::build_prompt(&task.prompt, &task.model, &task.ratio, &task.duration);
    set_stage(h, &task.id, "写入提示词", Some(26));
    write_prompt(&mut cdp, &full_prompt)?;
    log(&format!("[prompt] written {} chars", full_prompt.chars().count()));
    set_status(h, &task.id, "generating", "已发送，等待生成…");
    h.update_task(&task.id, |t| t.progress = 30);
    click_send(&mut cdp)?;

    let baseline = videos(&mut cdp);
    let node_videos_js = format!(
        "JSON.stringify([...document.querySelectorAll('.react-flow__node[data-id=\"{}\"] video')].map(v=>v.currentSrc||v.src||'').filter(Boolean))",
        node_id.replace('"', "")
    );
    let dest = h.output_path(task);
    let url = wait_for_new_video(h, &task.id, &mut cdp, &baseline, timeout_sec, Some(&node_videos_js))?;
    set_status(h, &task.id, "downloading", "检测到成片，开始下载");
    h.update_task(&task.id, |t| t.progress = 90);
    let size = download_result(&mut cdp, &url, &dest, "https://www.doubao.com/").map_err(|e| err("exception", e))?;
    Ok((dest.to_string_lossy().to_string(), size))
}

fn run_jimeng(
    h: &CanvasHandle,
    task: &Task,
    acc: &Account,
    timeout_sec: i64,
    settings: &store::Settings,
) -> Result<(String, u64), RunError> {
    let base_url = std::env::var("DOUBAO_CANVAS_JIMENG_URL").unwrap_or_else(|_| settings.jimeng_url.clone());
    let headless = settings.headless_jimeng && std::env::var("DOUBAO_CANVAS_VISIBLE").is_err();
    set_stage(h, &task.id, "启动中", Some(5));
    let mut cdp = cdp::open_for_account(h, acc, &base_url, headless).map_err(|e| err("browser", e))?;
    // 进入视频生成工作区（新版首页默认短剧/Agent）
    let deadline = Instant::now() + Duration::from_secs(20);
    let mut entered = false;
    while Instant::now() < deadline {
        let has_model = cdp.eval("!!document.querySelector('button[aria-label=\"模型\"]') || !!document.querySelector('[aria-label=\"提示词\"]') || !!document.querySelector('[data-testid=\"dreamina.generator.submit\"]')", false)
            .ok().and_then(|v| v.as_bool()).unwrap_or(false);
        if has_model { entered = true; break; }
        let st = page_state(&mut cdp).unwrap_or(Value::Null);
        let body = st.get("body").and_then(|v| v.as_str()).unwrap_or("");
        let url = st.get("url").and_then(|v| v.as_str()).unwrap_or("");
        if body.contains("扫码登录") || body.contains("请登录") || url.contains("/login") {
            return Err(err("login", "即梦账号未登录，请先在账号卡片点「登录」完成登录"));
        }
        // 尝试点 AI 工具 → 视频生成
        let _ = cdp.eval(&js_click_text(&["AI 工具", "AI工具"], "button,[role=button],[role=tab],a,div,span"), false);
        std::thread::sleep(Duration::from_millis(900));
        let _ = cdp.eval(&js_click_text(&["视频生成"], "button,[role=button],[role=tab],a,div,span"), false);
        std::thread::sleep(Duration::from_millis(1000));
    }
    if !entered {
        return Err(err("canvas", "即梦没有进入视频生成工作区，请确认账号已登录且页面已更新"));
    }
    // 可选：按任务模型点选页面模型（找不到不阻止，沿用页面当前模型）
    let model_click = r#"(()=>{const b=document.querySelector('button[aria-label="模型"]'); if(!b) return false; b.click(); return true;})()"#;
    if let Ok(true) = cdp.eval(model_click, false).map(|v| v.as_bool().unwrap_or(false)) {
        std::thread::sleep(Duration::from_millis(500));
        let _ = cdp.eval(&js_click_text(&[&task.model], "button,[role=menuitem],[role=option],li,div,span"), false);
        let _ = cdp.press_enter();
        std::thread::sleep(Duration::from_millis(300));
    }
    let baseline = videos(&mut cdp);
    set_stage(h, &task.id, "上传参考素材", Some(15));
    upload_images(&mut cdp, &task.images)?;
    set_stage(h, &task.id, "写入提示词", Some(20));
    write_prompt(&mut cdp, &task.prompt)?;
    set_status(h, &task.id, "generating", "已发送，等待生成…");
    h.update_task(&task.id, |t| t.progress = 25);
    click_send(&mut cdp)?;

    let url = wait_for_new_video(h, &task.id, &mut cdp, &baseline, timeout_sec, None)?;
    set_status(h, &task.id, "downloading", "检测到成片，开始下载");
    h.update_task(&task.id, |t| t.progress = 90);
    let dest = h.output_path(task);
    let size = download_result(&mut cdp, &url, &dest, "https://jimeng.jianying.com/").map_err(|e| err("exception", e))?;
    Ok((dest.to_string_lossy().to_string(), size))
}

fn finish_ok(h: &CanvasHandle, task_id: &str, account_id: &str, path: String, size: u64) {
    {
        let mut p = h.data.lock().unwrap();
        if let Some(t) = p.tasks.iter_mut().find(|t| t.id == task_id) {
            t.status = "done".into();
            t.stage = "已完成".into();
            t.progress = 100;
            t.result_path = path.clone();
            t.error.clear();
            t.error_code.clear();
            t.finished = store::now_sec();
        }
        if let Some(a) = p.accounts.iter_mut().find(|a| a.id == account_id) {
            a.used += 1;
            a.logged_in = true;
            a.last_error.clear();
            a.error_at = 0;
            a.last_check = store::now_sec();
        }
    }
    h.bump();
    h.save_now();
    log(&format!("[done] {} -> {} ({} bytes)", task_id, path, size));
}

fn finish_err(h: &CanvasHandle, task_id: &str, account_id: &str, e: &RunError) {
    if e.code == "cancelled" {
        h.update_task(task_id, |t| {
            t.status = "cancelled".into();
            t.stage = "已取消".into();
            t.finished = store::now_sec();
        });
        log(&format!("[cancelled] {}", task_id));
        h.save_now();
        return;
    }
    {
        let mut p = h.data.lock().unwrap();
        if let Some(t) = p.tasks.iter_mut().find(|t| t.id == task_id) {
            t.status = "failed".into();
            t.stage = "失败".into();
            t.error_code = e.code.clone();
            t.error = e.msg.clone();
            t.finished = store::now_sec();
        }
        if let Some(a) = p.accounts.iter_mut().find(|a| a.id == account_id) {
            a.last_error = e.msg.clone();
            a.error_at = store::now_sec();
            match e.code.as_str() {
                "login" => { a.logged_in = false; }
                "quota" => {
                    a.cooldown_until = store::now_sec() + 6 * 3600;
                    a.last_error = "额度用尽，已冷却 6 小时".into();
                }
                "novideo" => {
                    a.cooldown_until = store::now_sec() + 30 * 60;
                    a.last_error = "豆包对话不出片（疑似该账号视频生成受限），已冷却 30 分钟".into();
                }
                _ => {}
            }
        }
    }
    h.bump();
    h.save_now();
    log(&format!("[failed] {} code={} err={}", task_id, e.code, e.msg));
}

pub fn run_task(h: CanvasHandle, task_id: String, account_id: String) {
    let (task, acc, settings) = {
        let mut p = h.data.lock().unwrap();
        let acc = p.accounts.iter().find(|a| a.id == account_id).cloned().unwrap_or_default();
        let settings = p.settings.clone();
        let Some(t) = p.tasks.iter_mut().find(|t| t.id == task_id) else { return; };
        t.status = "running".into();
        t.stage = "启动中".into();
        t.started = store::now_sec();
        t.account = account_id.clone();
        t.account_name = acc.name.clone();
        let task = t.clone();
        (task, acc, settings)
    };
    h.bump();
    h.save_now();
    log(&format!("[run] task {} account {} mode {} model {}", task.id, acc.name, task.mode, task.model));
    let res = if task.mode == "jimeng" {
        run_jimeng(&h, &task, &acc, settings.jimeng_timeout_sec, &settings)
    } else if task.mode == "canvas" {
        run_doubao_canvas(&h, &task, &acc, settings.timeout_sec, &settings)
    } else {
        run_doubao_chat(&h, &task, &acc, settings.timeout_sec, &settings)
    };
    match res {
        Ok((path, size)) => finish_ok(&h, &task_id, &account_id, path, size),
        Err(e) => finish_err(&h, &task_id, &account_id, &e),
    }
}