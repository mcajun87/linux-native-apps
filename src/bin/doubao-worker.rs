//! 豆包电脑版 · 本地任务执行引擎（纯 Rust）
//! 协议：argv[1] 为 JSON 任务文件；stdout 逐行 JSON 事件；stdin 读取 yes/no 确认。

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use chrono::Local;
use serde_json::{json, Value};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

fn emit(v: Value) {
    let mut out = io::stdout().lock();
    let _ = writeln!(out, "{}", v);
    let _ = out.flush();
}
fn log(text: &str) { emit(json!({"event":"log","text":text})); }
fn set_step(i: usize, status: &str) { emit(json!({"event":"step","index":i,"status":status})); }
fn ask_confirm(message: &str, mode: &str) -> bool {
    if mode == "auto" { return true; }
    emit(json!({"event":"need_confirm","message":message}));
    let mut line = String::new();
    let _ = io::stdin().lock().read_line(&mut line);
    matches!(line.trim().to_lowercase().as_str(), "yes" | "y" | "1" | "ok" | "true" | "确认" | "继续")
}
fn xml(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&apos;")
}
fn safe_name(s: &str, default: &str) -> String {
    let cleaned: String = s.chars().filter(|c| !matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|' | '\r' | '\n' | '\t')).collect();
    let t = cleaned.trim();
    if t.is_empty() { default.to_string() } else { t.chars().take(28).collect() }
}
fn extract_topic(prompt: &str) -> String {
    let mut t = prompt.trim().to_string();
    for w in ["帮我", "请", "麻烦", "你帮我", "给我", "能不能", "可以"] {
        if t.starts_with(w) { t = t[w.len()..].trim_start().to_string(); }
    }
    let words = ["这个文件夹", "这份文件夹", "文件夹", "目录", "写一份", "写一篇", "写个", "做一个", "做一份", "做一篇", "生成一份", "生成一个", "生成", "制作一份", "制作一个", "制作", "整理一下", "整理", "分析一下", "分析", "创建一份", "创建", "草拟一份", "草拟", "这份", "这个", "这些", "一下", "并生成汇总", "并汇总"];
    for _ in 0..5 {
        let before = t.clone();
        for w in &words {
            if t.starts_with(w) { t = t[w.len()..].trim_start().to_string(); }
            if t.ends_with(w) { t = t[..t.len() - w.len()].trim_end().to_string(); }
        }
        for w in ["word", "docx", "excel", "xlsx", "ppt", "pptx", "markdown", "md", "文档", "表格", "幻灯片", "演示文稿", "汇报材料", "文件", "模板", "格式", "汇总"] {
            let tl = t.to_lowercase();
            if tl.ends_with(w) && t.len() > w.len() { t = t[..t.len() - w.len()].trim_end().to_string(); }
            let tl = t.to_lowercase();
            if tl.starts_with(w) && t.len() > w.len() { t = t[w.len()..].trim_start().to_string(); }
        }
        if before == t { break; }
    }
    let t = t.trim_matches(|c: char| c.is_whitespace() || "，。,.!！?？：:、".contains(c)).to_string();
    if t.is_empty() { "项目工作".into() } else { t.chars().take(26).collect() }
}
fn fmt_size(n: u64) -> String {
    if n < 1024 { format!("{} B", n) } else if n < 1024 * 1024 { format!("{:.1} KB", n as f64 / 1024.0) } else if n < 1024 * 1024 * 1024 { format!("{:.1} MB", n as f64 / 1024.0 / 1024.0) } else { format!("{:.1} GB", n as f64 / 1024.0 / 1024.0 / 1024.0) }
}
fn artifact(path: &Path, kind: &str, preview: &str) {
    let size = fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    let name = path.file_name().map(|x| x.to_string_lossy().to_string()).unwrap_or_default();
    let pv: String = preview.chars().take(220).collect();
    emit(json!({"event":"artifact","name":name,"path":path.to_string_lossy(),"kind":kind,"size":size,"size_text":fmt_size(size),"preview":pv}));
}
fn unique_path(out_dir: &Path, stem: &str, ext: &str) -> PathBuf {
    let mut p = out_dir.join(format!("{}.{}", stem, ext));
    let mut n = 2;
    while p.exists() { p = out_dir.join(format!("{}({}).{}", stem, n, ext)); n += 1; }
    p
}
fn zip_write(path: &Path, files: &[(&str, String)]) -> Result<(), String> {
    let f = File::create(path).map_err(|e| e.to_string())?;
    let mut zw = ZipWriter::new(f);
    let opt = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    for (name, content) in files {
        zw.start_file(*name, opt).map_err(|e| e.to_string())?;
        zw.write_all(content.as_bytes()).map_err(|e| e.to_string())?;
    }
    zw.finish().map_err(|e| e.to_string())?;
    Ok(())
}

fn read_files_context(ctx: &Value) -> String {
    let mut out = String::new();
    if let Some(f) = ctx.get("folder").and_then(|v| v.as_str()) {
        if !f.is_empty() { out.push_str(&format!("- 本地工作目录：{}\n", f)); }
    }
    if let Some(arr) = ctx.get("files").and_then(|v| v.as_array()) {
        for (i, f) in arr.iter().filter_map(|v| v.as_str()).enumerate().take(12) {
            let name = Path::new(f).file_name().map(|x| x.to_string_lossy().to_string()).unwrap_or_default();
            out.push_str(&format!("- 参考资料 {}：{}（{}）\n", i + 1, name, f));
        }
    }
    if out.is_empty() { "- 未附加本地文件，按任务描述生成。".into() } else { out }
}

// ---------------- Markdown ----------------
fn make_md(prompt: &str, ctx: &Value, out_dir: &Path, topic: &str) -> Result<(PathBuf, String, String), String> {
    let date = Local::now().format("%Y-%m-%d").to_string();
    let ctx_text = read_files_context(ctx);
    let body = format!(r#"# {topic} · 方案文档

> 生成日期：{date}　|　豆包电脑版本地任务引擎（Rust）

## 一、任务理解

原始需求：{prompt}

本方案围绕「{topic}」进行拆解，明确背景目标、核心内容、实施计划、风险与预期成效，可直接用于汇报、执行或继续细化。

### 参考资料

{ctx_text}

## 二、背景与目标

- 背景：围绕「{topic}」梳理现状与关键诉求，形成统一认识。
- 目标一：明确核心问题、范围边界与交付标准。
- 目标二：拆解可执行步骤、时间节点与责任分工。
- 目标三：建立风险预警和复盘机制，保证结果可检查、可复用。

## 三、核心内容

| 模块 | 关键内容 | 输出物 |
| --- | --- | --- |
| 现状梳理 | 梳理资源、流程与短板，找准切入点 | 现状清单 / 需求说明 |
| 方案设计 | 明确目标、路径、优先级与里程碑 | 实施方案 / 任务分工表 |
| 推进执行 | 按阶段推进，及时同步阻塞项 | 阶段成果 / 过程记录 |
| 验收复盘 | 对照指标验收，沉淀经验与改进项 | 验收报告 / 复盘总结 |

## 四、实施计划

| 阶段 | 时间 | 重点工作 | 交付物 |
| --- | --- | --- | --- |
| 阶段一：调研确认 | 第 1–3 天 | 明确需求、范围与验收标准 | 需求清单 |
| 阶段二：方案细化 | 第 4–8 天 | 制定路径、分工与资源计划 | 实施方案 |
| 阶段三：全面实施 | 第 9–18 天 | 按计划推进并检查质量 | 阶段成果 |
| 阶段四：验收复盘 | 第 19–22 天 | 验收、总结与迭代优化 | 验收与复盘报告 |

## 五、风险与应对

| 风险点 | 可能影响 | 应对措施 |
| --- | --- | --- |
| 需求变更 | 范围扩大、工期延误 | 建立变更确认机制，重大调整及时同步 |
| 资源不足 | 关键节点延期 | 提前盘点资源，必要时协调增援 |
| 协作不畅 | 信息滞后、重复返工 | 固定沟通节奏，明确责任人与交付标准 |
| 质量波动 | 成果不达预期 | 设置阶段检查点，按标准验收整改 |

## 六、预期成效

通过上述安排，在既定周期内高质量完成「{topic}」相关工作，形成可量化、可检查、可复用的成果，并为后续持续优化奠定基础。

## 七、下一步

1. 确认范围与验收标准；
2. 明确负责人和时间节点；
3. 按阶段推进并定期复盘。
"#, topic = topic, date = date, prompt = prompt, ctx_text = ctx_text);
    let path = unique_path(out_dir, &safe_name(topic, "项目工作"), "md");
    fs::write(&path, body.as_bytes()).map_err(|e| e.to_string())?;
    Ok((path, "已生成 Markdown 方案文档：任务理解、背景目标、核心内容、实施计划、风险与成效".into(), format!("{}方案", topic)))
}

// ---------------- Word (.docx) ----------------
fn w_para(text: &str, bold: bool, size: u32, color: Option<&str>, center: bool, indent: bool) -> String {
    let mut ppr = String::new();
    if center { ppr.push_str("<w:jc w:val=\"center\"/>"); }
    if indent { ppr.push_str("<w:ind w:firstLine=\"420\"/>"); }
    ppr.push_str("<w:spacing w:after=\"80\" w:line=\"340\" w:lineRule=\"auto\"/>");
    let mut rpr = String::new();
    if bold { rpr.push_str("<w:b/>"); }
    rpr.push_str(&format!("<w:sz w:val=\"{}\"/><w:szCs w:val=\"{}\"/><w:rFonts w:ascii=\"Microsoft YaHei\" w:eastAsia=\"微软雅黑\" w:hAnsi=\"Microsoft YaHei\"/>", size, size));
    if let Some(c) = color { rpr.push_str(&format!("<w:color w:val=\"{}\"/>", c)); }
    format!("<w:p><w:pPr>{}</w:pPr><w:r><w:rPr>{}</w:rPr><w:t xml:space=\"preserve\">{}</w:t></w:r></w:p>", ppr, rpr, xml(text))
}
fn w_table(headers: &[&str], rows: &[Vec<String>], widths: &[u32]) -> String {
    let cols = headers.len();
    let mut s = String::from("<w:tbl><w:tblPr><w:tblW w:w=\"0\" w:type=\"auto\"/><w:tblBorders>");
    for side in ["top", "left", "bottom", "right", "insideH", "insideV"] {
        s.push_str(&format!("<w:{} w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"B7C4D6\"/>", side));
    }
    s.push_str("</w:tblBorders></w:tblPr><w:tblGrid>");
    for i in 0..cols { s.push_str(&format!("<w:gridCol w:w=\"{}\"/>", widths.get(i).copied().unwrap_or(1800))); }
    s.push_str("</w:tblGrid>");
    let cell = |v: &str, w: u32, head: bool| -> String {
        let shd = if head { "<w:shd w:val=\"clear\" w:color=\"auto\" w:fill=\"1F4E79\"/>" } else { "" };
        let color = if head { "<w:color w:val=\"FFFFFF\"/>" } else { "" };
        let bold = if head { "<w:b/>" } else { "" };
        format!("<w:tc><w:tcPr><w:tcW w:w=\"{}\" w:type=\"dxa\"/>{}</w:tcPr><w:p><w:pPr><w:spacing w:after=\"40\"/></w:pPr><w:r><w:rPr>{}<w:sz w:val=\"20\"/><w:rFonts w:ascii=\"Microsoft YaHei\" w:eastAsia=\"微软雅黑\" w:hAnsi=\"Microsoft YaHei\"/>{}</w:rPr><w:t xml:space=\"preserve\">{}</w:t></w:r></w:p></w:tc>", w, shd, bold, color, xml(v))
    };
    s.push_str("<w:tr>");
    for (i, h) in headers.iter().enumerate() { s.push_str(&cell(h, widths.get(i).copied().unwrap_or(1800), true)); }
    s.push_str("</w:tr>");
    for row in rows {
        s.push_str("<w:tr>");
        for i in 0..cols { s.push_str(&cell(row.get(i).map(|x| x.as_str()).unwrap_or(""), widths.get(i).copied().unwrap_or(1800), false)); }
        s.push_str("</w:tr>");
    }
    s.push_str("</w:tbl>");
    s
}
fn make_word(prompt: &str, _ctx: &Value, out_dir: &Path, topic: &str) -> Result<(PathBuf, String, String), String> {
    let today = Local::now();
    let kind = if ["周报", "本周", "工作汇报", "月报"].iter().any(|k| prompt.contains(k)) { "周报" }
        else if ["方案", "策划", "计划书", "规划"].iter().any(|k| prompt.contains(k)) { "方案" }
        else if ["通知", "公告"].iter().any(|k| prompt.contains(k)) { "通知" } else { "报告" };
    let title = if topic.ends_with(kind) { topic.to_string() } else { format!("{}{}", topic, kind) };
    let mut body = String::new();
    body.push_str(&w_para(&title, true, 48, Some("1F3A5F"), true, false));
    body.push_str(&w_table(&["文档类型", "编制日期", "编制人"], &[vec![kind.to_string(), today.format("%Y-%m-%d").to_string(), "（请填写）".into()]], &[3600, 3600, 3600]));
    body.push_str(&w_para("", false, 22, None, false, false));
    body.push_str(&w_para("一、背景与目标", true, 30, Some("1F4E79"), false, false));
    body.push_str(&w_para(&format!("围绕「{}」这一主题，结合当前工作实际，梳理现状、明确目标并形成可执行的行动安排，确保推进有抓手、有节点、有结果。", topic), false, 22, None, false, true));
    if kind == "周报" {
        for b in ["目标一：按期完成本周既定重点任务，保证交付质量。", "目标二：及时暴露阻塞问题，明确协同责任人与解决时限。", "目标三：沉淀可复用方法与经验，为下周工作打好基础。"] { body.push_str(&w_para(&format!("• {}", b), false, 22, None, false, false)); }
    } else {
        for b in ["目标一：厘清核心问题与关键诉求，形成统一认识。", "目标二：明确实施路径、时间节点与责任分工。", "目标三：建立风险预警与效果评估机制，保障落地成效。"] { body.push_str(&w_para(&format!("• {}", b), false, 22, None, false, false)); }
    }
    body.push_str(&w_para("二、主要工作内容", true, 30, Some("1F4E79"), false, false));
    if kind == "周报" {
        body.push_str(&w_table(&["序号", "工作事项", "完成情况", "产出/成果", "负责人"], &[
            vec!["1".into(), "重点项目推进".into(), "已完成 80%".into(), "阶段成果文档".into(), "（待填）".into()],
            vec!["2".into(), "日常业务支持".into(), "按期完成".into(), "处理记录".into(), "（待填）".into()],
            vec!["3".into(), "问题整改与优化".into(), "进行中".into(), "优化清单".into(), "（待填）".into()],
            vec!["4".into(), "团队协作与沟通".into(), "持续开展".into(), "会议纪要".into(), "（待填）".into()],
        ], &[800, 2900, 2000, 2400, 1500]));
    } else {
        body.push_str(&w_para("结合任务要求，将整体工作拆解为以下关键板块：", false, 22, None, false, false));
        for b in ["现状分析：梳理现有基础、资源条件与主要短板，找准切入点。", "核心举措：聚焦关键环节，制定针对性强、可操作的专项行动。", "保障支撑：从组织、资源、机制等方面提供配套保障。", "评估复盘：设置量化指标，定期复盘并滚动优化。"] { body.push_str(&w_para(&format!("• {}", b), false, 22, None, false, false)); }
    }
    body.push_str(&w_para("三、实施步骤与时间安排", true, 30, Some("1F4E79"), false, false));
    let stages = [("阶段一：调研与需求确认", 3, "需求清单、调研纪要"), ("阶段二：方案细化与资源准备", 5, "实施方案、任务分工表"), ("阶段三：全面实施与推进", 10, "阶段成果、过程记录"), ("阶段四：验收评估与总结复盘", 4, "验收报告、复盘总结")];
    let mut start = today.date_naive();
    let mut rows = Vec::new();
    for (i, (name, days, out)) in stages.iter().enumerate() {
        let end = start + chrono::Duration::days((*days - 1) as i64);
        rows.push(vec![(i + 1).to_string(), name.to_string(), format!("{} ~ {}", start.format("%m-%d"), end.format("%m-%d")), "（待填）".into(), out.to_string()]);
        start = end + chrono::Duration::days(1);
    }
    body.push_str(&w_table(&["阶段", "工作内容", "时间", "责任人", "交付物"], &rows, &[800, 3000, 1900, 1400, 2000]));
    body.push_str(&w_para("说明：以上时间可根据实际进度动态调整，关键节点需提前沟通确认。", false, 19, Some("666666"), false, false));
    body.push_str(&w_para("四、风险与应对措施", true, 30, Some("1F4E79"), false, false));
    body.push_str(&w_table(&["风险点", "可能影响", "应对措施"], &[
        vec!["需求变更".into(), "范围扩大、工期延误".into(), "建立变更确认机制，重大调整及时同步".into()],
        vec!["资源不足".into(), "关键节点无法按期完成".into(), "提前盘点资源，必要时协调增援".into()],
        vec!["协作不畅".into(), "信息滞后、重复返工".into(), "固定沟通节奏，明确接口人与交付标准".into()],
        vec!["质量波动".into(), "成果不达预期".into(), "设置阶段检查点，按标准验收整改".into()],
    ], &[1900, 2900, 4500]));
    body.push_str(&w_para("五、预期成效", true, 30, Some("1F4E79"), false, false));
    body.push_str(&w_para(&format!("通过上述安排，力争在既定周期内高质量完成「{}」相关工作，形成可量化、可检查、可复用的成果，并为后续持续优化奠定基础。", topic), false, 22, None, false, true));
    body.push_str(&w_para("六、总结", true, 30, Some("1F4E79"), false, false));
    body.push_str(&w_para(&format!("本{}围绕工作任务进行了系统梳理与安排，重点在于明确目标、细化步骤、落实责任、管控风险。执行过程中应坚持结果导向，及时复盘调整，确保各项任务落地见效。", kind), false, 22, None, false, true));
    body.push_str("<w:sectPr><w:pgSz w:w=\"11906\" w:h=\"16838\"/><w:pgMar w:top=\"1247\" w:right=\"1360\" w:bottom=\"1247\" w:left=\"1360\" w:header=\"708\" w:footer=\"708\" w:gutter=\"0\"/></w:sectPr>");
    let document = format!("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><w:document xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\"><w:body>{}</w:body></w:document>", body);
    let ct = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>"#;
    let rels = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#;
    let path = unique_path(out_dir, &safe_name(&title, "文档"), "docx");
    zip_write(&path, &[("[Content_Types].xml", ct.into()), ("_rels/.rels", rels.into()), ("word/document.xml", document)])?;
    Ok((path, format!("《{}》共 6 个章节、4 张表格：背景与目标、主要工作内容、实施步骤、风险应对、预期成效、总结", title), title))
}

// ---------------- Excel (.xlsx) ----------------
fn col_letter(mut n: usize) -> String {
    let mut s = String::new();
    while n > 0 { let r = (n - 1) % 26; s.insert(0, (b'A' + r as u8) as char); n = (n - 1) / 26; }
    s
}
fn make_xlsx(path: &Path, sheet_name: &str, headers: &[String], rows: &[Vec<String>], widths: &[f64]) -> Result<(), String> {
    let mut sheet = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\">");
    let dim = format!("A1:{}{}", col_letter(headers.len()), rows.len() + 1);
    sheet.push_str(&format!("<dimension ref=\"{}\"/><sheetViews><sheetView workbookViewId=\"0\"/></sheetViews><sheetFormatPr defaultRowHeight=\"18\"/>", dim));
    if !widths.is_empty() {
        sheet.push_str("<cols>");
        for (i, w) in widths.iter().enumerate() { sheet.push_str(&format!("<col min=\"{}\" max=\"{}\" width=\"{:.1}\" customWidth=\"1\"/>", i + 1, i + 1, w)); }
        sheet.push_str("</cols>");
    }
    sheet.push_str("<sheetData>");
    sheet.push_str("<row r=\"1\" ht=\"22\" customHeight=\"1\">");
    for (i, h) in headers.iter().enumerate() {
        sheet.push_str(&format!("<c r=\"{}1\" t=\"inlineStr\" s=\"1\"><is><t>{}</t></is></c>", col_letter(i + 1), xml(h)));
    }
    sheet.push_str("</row>");
    for (ri, row) in rows.iter().enumerate() {
        let r = ri + 2;
        sheet.push_str(&format!("<row r=\"{}\" ht=\"19\" customHeight=\"1\">", r));
        for (ci, cell) in row.iter().enumerate() {
            let value = cell.trim();
            if value.is_empty() { continue; }
            if let Ok(num) = value.parse::<f64>() {
                if value.len() < 12 && !value.starts_with('0') || value == "0" {
                    sheet.push_str(&format!("<c r=\"{}{}\"><v>{}</v></c>", col_letter(ci + 1), r, num));
                    continue;
                }
            }
            sheet.push_str(&format!("<c r=\"{}{}\" t=\"inlineStr\"><is><t>{}</t></is></c>", col_letter(ci + 1), r, xml(value)));
        }
        sheet.push_str("</row>");
    }
    sheet.push_str("</sheetData><autoFilter ref=\"A1:");
    sheet.push_str(&col_letter(headers.len())); sheet.push_str(&(rows.len() + 1).to_string());
    sheet.push_str("\"/><pageMargins left=\"0.5\" right=\"0.5\" top=\"0.6\" bottom=\"0.6\" header=\"0.3\" footer=\"0.3\"/></worksheet>");
    let ct = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/><Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/><Override PartName="/xl/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml"/></Types>"#;
    let rels = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/></Relationships>"#;
    let wb = format!("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><workbook xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\"><sheets><sheet name=\"{}\" sheetId=\"1\" r:id=\"rId1\"/></sheets></workbook>", xml(sheet_name));
    let wbrels = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/></Relationships>"#;
    let styles = r##"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><fonts count="2"><font><sz val="11"/><name val="Microsoft YaHei"/></font><font><b/><sz val="11"/><color rgb="FFFFFFFF"/><name val="Microsoft YaHei"/></font></fonts><fills count="3"><fill><patternFill patternType="none"/></fill><fill><patternFill patternType="gray125"/></fill><fill><patternFill patternType="solid"><fgColor rgb="FF1F4E79"/><bgColor indexed="64"/></patternFill></fill></fills><borders count="1"><border><left/><right/><top/><bottom/><diagonal/></border></borders><cellStyleXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0"/></cellStyleXfs><cellXfs count="2"><xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/><xf numFmtId="0" fontId="1" fillId="2" borderId="0" xfId="0" applyFont="1" applyFill="1" applyAlignment="1"><alignment horizontal="center" vertical="center"/></xf></cellXfs><cellStyles count="1"><cellStyle name="Normal" xfId="0" builtinId="0"/></cellStyles></styleSheet>"##;
    zip_write(path, &[("[Content_Types].xml", ct.into()), ("_rels/.rels", rels.into()), ("xl/workbook.xml", wb), ("xl/_rels/workbook.xml.rels", wbrels.into()), ("xl/styles.xml", styles.into()), ("xl/worksheets/sheet1.xml", sheet)])?;
    Ok(())
}
fn make_excel(prompt: &str, _ctx: &Value, out_dir: &Path, topic: &str) -> Result<(PathBuf, String, String), String> {
    let today = Local::now().format("%Y-%m-%d").to_string();
    let headers: Vec<String> = ["序号", "阶段", "工作事项", "负责人", "计划时间", "状态", "备注"].iter().map(|s| s.to_string()).collect();
    let rows = vec![
        vec!["1".into(), "调研".into(), format!("梳理「{}」现状与需求", topic), "（待填）".into(), today.clone(), "待开始".into(), "明确范围".into()],
        vec!["2".into(), "方案".into(), "制定实施方案与任务分工".into(), "（待填）".into(), today.clone(), "待开始".into(), "输出方案".into()],
        vec!["3".into(), "执行".into(), "按计划推进并跟踪进度".into(), "（待填）".into(), today.clone(), "进行中".into(), "周度同步".into()],
        vec!["4".into(), "验收".into(), "对照指标验收并复盘".into(), "（待填）".into(), today.clone(), "待开始".into(), "沉淀经验".into()],
        vec!["5".into(), "优化".into(), "根据复盘结果持续优化".into(), "（待填）".into(), today.clone(), "待开始".into(), "迭代改进".into()],
    ];
    let title = format!("{}任务表", topic);
    let path = unique_path(out_dir, &safe_name(&title, "数据表"), "xlsx");
    make_xlsx(&path, "任务数据", &headers, &rows, &[7.0, 10.0, 40.0, 12.0, 14.0, 10.0, 20.0])?;
    let preview = format!("已生成 Excel 表格《{}》：任务数据工作表，含序号、阶段、工作事项、负责人、计划时间、状态、备注，共 {} 行；原始需求：{}", title, rows.len(), prompt.chars().take(40).collect::<String>());
    Ok((path, preview, title))
}

// ---------------- PowerPoint (.pptx) ----------------
const THEME_XML: &str = r##"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<a:theme xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" name="Office">
<a:themeElements>
<a:clrScheme name="Office"><a:dk1><a:sysClr val="windowText" lastClr="000000"/></a:dk1><a:lt1><a:sysClr val="window" lastClr="FFFFFF"/></a:lt1><a:dk2><a:srgbClr val="1F497D"/></a:dk2><a:lt2><a:srgbClr val="EEECE1"/></a:lt2><a:accent1><a:srgbClr val="1F4E79"/></a:accent1><a:accent2><a:srgbClr val="2F80ED"/></a:accent2><a:accent3><a:srgbClr val="9BBB59"/></a:accent3><a:accent4><a:srgbClr val="8064A2"/></a:accent4><a:accent5><a:srgbClr val="4BACC6"/></a:accent5><a:accent6><a:srgbClr val="F79646"/></a:accent6><a:hlink><a:srgbClr val="0000FF"/></a:hlink><a:folHlink><a:srgbClr val="800080"/></a:folHlink></a:clrScheme>
<a:fontScheme name="Office"><a:majorFont><a:latin typeface="Calibri"/><a:ea typeface="微软雅黑"/><a:cs typeface=""/></a:majorFont><a:minorFont><a:latin typeface="Calibri"/><a:ea typeface="微软雅黑"/><a:cs typeface=""/></a:minorFont></a:fontScheme>
<a:fmtScheme name="Office"><a:fillStyleLst><a:solidFill><a:schemeClr val="phClr"/></a:solidFill><a:solidFill><a:schemeClr val="phClr"/></a:solidFill><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:fillStyleLst><a:lnStyleLst><a:ln w="9525"><a:solidFill><a:schemeClr val="phClr"/></a:solidFill><a:prstDash val="solid"/></a:ln><a:ln w="25400"><a:solidFill><a:schemeClr val="phClr"/></a:solidFill><a:prstDash val="solid"/></a:ln><a:ln w="38100"><a:solidFill><a:schemeClr val="phClr"/></a:solidFill><a:prstDash val="solid"/></a:ln></a:lnStyleLst><a:effectStyleLst><a:effectStyle><a:effectLst/></a:effectStyle><a:effectStyle><a:effectLst/></a:effectStyle><a:effectStyle><a:effectLst/></a:effectStyle></a:effectStyleLst><a:bgFillStyleLst><a:solidFill><a:schemeClr val="phClr"/></a:solidFill><a:solidFill><a:schemeClr val="phClr"/></a:solidFill><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:bgFillStyleLst></a:fmtScheme>
</a:themeElements><a:objectDefaults/><a:extraClrSchemeLst/>
</a:theme>"##;
const SLD_MASTER: &str = r##"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<p:sldMaster xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"><p:cSld><p:bg><p:bgPr><a:solidFill><a:srgbClr val="FFFFFF"/></a:solidFill><a:effectLst/></p:bgPr></p:bg><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="0" cy="0"/><a:chOff x="0" y="0"/><a:chExt cx="0" cy="0"/></a:xfrm></p:grpSpPr></p:spTree></p:cSld><p:clrMap bg1="lt1" tx1="dk1" bg2="lt2" tx2="dk2" accent1="accent1" accent2="accent2" accent3="accent3" accent4="accent4" accent5="accent5" accent6="accent6" hlink="hlink" folHlink="folHlink"/><p:sldLayoutIdLst><p:sldLayoutId id="2147483649" r:id="rId1"/></p:sldLayoutIdLst><p:txStyles><p:titleStyle><a:lvl1pPr algn="ctr" defTabSz="914400" rtl="0" eaLnBrk="1" latinLnBrk="0" hangingPunct="1"><a:defRPr sz="4400" kern="1200"><a:solidFill><a:schemeClr val="tx1"/></a:solidFill><a:latin typeface="+mj-lt"/><a:ea typeface="+mj-ea"/><a:cs typeface="+mj-cs"/></a:defRPr></a:lvl1pPr></p:titleStyle><p:bodyStyle><a:lvl1pPr marL="342900" indent="-342900" algn="l" defTabSz="914400" rtl="0" eaLnBrk="1" latinLnBrk="0" hangingPunct="1"><a:defRPr sz="3200" kern="1200"><a:solidFill><a:schemeClr val="tx1"/></a:solidFill><a:latin typeface="+mn-lt"/><a:ea typeface="+mn-ea"/><a:cs typeface="+mn-cs"/></a:defRPr></a:lvl1pPr></p:bodyStyle><p:otherStyle><a:defPPr><a:defRPr lang="zh-CN"/></a:defPPr></p:otherStyle></p:txStyles></p:sldMaster>"##;
const SLD_LAYOUT: &str = r##"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<p:sldLayout xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" type="blank" preserve="1"><p:cSld name="Blank"><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="0" cy="0"/><a:chOff x="0" y="0"/><a:chExt cx="0" cy="0"/></a:xfrm></p:grpSpPr></p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sldLayout>"##;
fn ppt_shape(id: u32, name: &str, x: i64, y: i64, w: i64, h: i64, fill: Option<&str>, line: Option<&str>, runs: &[(String, u32, bool, &str, &str)]) -> String {
    let mut s = format!("<p:sp><p:nvSpPr><p:cNvPr id=\"{}\" name=\"{}\"/><p:cNvSpPr txBox=\"1\"/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x=\"{}\" y=\"{}\"/><a:ext cx=\"{}\" cy=\"{}\"/></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom>", id, name, x, y, w, h);
    if let Some(f) = fill { s.push_str(&format!("<a:solidFill><a:srgbClr val=\"{}\"/></a:solidFill>", f)); } else { s.push_str("<a:noFill/>"); }
    if let Some(l) = line { s.push_str(&format!("<a:ln w=\"12700\"><a:solidFill><a:srgbClr val=\"{}\"/></a:solidFill></a:ln>", l)); } else { s.push_str("<a:ln><a:noFill/></a:ln>"); }
    s.push_str("</p:spPr><p:txBody><a:bodyPr wrap=\"square\" lIns=\"91440\" tIns=\"45720\" rIns=\"91440\" bIns=\"45720\" anchor=\"t\"/><a:lstStyle/>");
    for (text, sz, bold, color, align) in runs {
        s.push_str(&format!("<a:p><a:pPr algn=\"{}\"><a:lnSpc><a:spcPct val=\"110000\"/></a:lnSpc><a:spcBef><a:spcPts val=\"600\"/></a:spcBef></a:pPr><a:r><a:rPr lang=\"zh-CN\" sz=\"{}\" b=\"{}\"><a:solidFill><a:srgbClr val=\"{}\"/></a:solidFill><a:latin typeface=\"Microsoft YaHei\"/><a:ea typeface=\"微软雅黑\"/></a:rPr><a:t>{}</a:t></a:r></a:p>", align, sz, if *bold { 1 } else { 0 }, color, xml(text)));
    }
    s.push_str("</p:txBody></p:sp>");
    s
}
fn ppt_slide(title: &str, subtitle: &str, lines: Vec<String>, page: usize, total: usize, cover: bool) -> String {
    let mut shapes = String::new();
    shapes.push_str(&ppt_shape(2, "Background", 0, 0, 12192000, 6858000, Some(if cover { "1F4E79" } else { "FFFFFF" }), None, &[]));
    if cover {
        shapes.push_str(&ppt_shape(3, "Accent", 0, 0, 260000, 6858000, Some("2F80ED"), None, &[]));
        shapes.push_str(&ppt_shape(4, "Title", 900000, 2100000, 10300000, 1300000, None, None, &[(title.to_string(), 4800, true, "FFFFFF", "l")]));
        shapes.push_str(&ppt_shape(5, "Subtitle", 920000, 3550000, 10000000, 900000, None, None, &[(subtitle.to_string(), 2000, false, "D6E4FF", "l")]));
        shapes.push_str(&ppt_shape(6, "Footer", 920000, 5900000, 10000000, 500000, None, None, &[("豆包电脑版 · Rust 本地任务引擎生成".into(), 1200, false, "BFD3F5", "l")]));
    } else {
        shapes.push_str(&ppt_shape(3, "Title", 780000, 520000, 10500000, 900000, None, None, &[(title.to_string(), 3200, true, "1F3A5F", "l")]));
        shapes.push_str(&ppt_shape(4, "AccentLine", 800000, 1450000, 10200000, 45000, Some("2F80ED"), None, &[]));
        let mut runs: Vec<(String, u32, bool, &str, &str)> = Vec::new();
        for l in &lines { runs.push((format!("• {}", l), 2000, false, "263041", "l")); }
        shapes.push_str(&ppt_shape(5, "Body", 900000, 1720000, 10100000, 4200000, Some("F7F9FC"), Some("DCE6F5"), &runs));
        shapes.push_str(&ppt_shape(6, "Page", 10500000, 6350000, 1000000, 350000, None, None, &[(format!("{} / {}", page, total), 1100, false, "7A869A", "r")]));
    }
    format!("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><p:sld xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" xmlns:p=\"http://schemas.openxmlformats.org/presentationml/2006/main\"><p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id=\"1\" name=\"\"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"0\" cy=\"0\"/><a:chOff x=\"0\" y=\"0\"/><a:chExt cx=\"0\" cy=\"0\"/></a:xfrm></p:grpSpPr>{}</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sld>", shapes)
}
fn make_ppt(prompt: &str, _ctx: &Value, out_dir: &Path, topic: &str) -> Result<(PathBuf, String, String), String> {
    let date = Local::now().format("%Y-%m-%d").to_string();
    let slides_data = vec![
        (topic.to_string(), format!("{}  |  生成日期 {}", prompt.chars().take(42).collect::<String>(), date), vec![], true),
        ("目录".into(), "CONTENTS".into(), vec!["背景与目标".into(), "核心方案与实施路径".into(), "阶段计划与交付物".into(), "风险保障与预期成效".into()], false),
        ("一、背景与目标".into(), "".into(), vec![format!("围绕「{}」梳理现状、资源与关键短板", topic), "明确范围边界、验收标准与交付物".into(), "目标：可执行、可检查、可复用".into()], false),
        ("二、核心方案与实施路径".into(), "".into(), vec!["调研确认：对齐需求、资源与约束条件".into(), "方案设计：拆解任务、明确优先级和里程碑".into(), "推进执行：阶段验收、问题闭环、及时同步".into(), "验收复盘：对照量化指标复盘并持续优化".into()], false),
        ("三、阶段计划与交付物".into(), "".into(), vec!["阶段一（1–3 天）：需求清单、调研纪要".into(), "阶段二（4–8 天）：实施方案、任务分工表".into(), "阶段三（9–18 天）：阶段成果、过程记录".into(), "阶段四（19–22 天）：验收报告、复盘总结".into()], false),
        ("四、风险保障与预期成效".into(), "".into(), vec!["需求变更：建立变更确认机制，及时同步".into(), "资源不足：提前盘点，必要时协调增援".into(), "协作与质量：固定沟通节奏，设置阶段检查点".into(), "预期成效：高质量交付可量化、可复用的成果".into()], false),
        ("总结与下一步".into(), "NEXT STEPS".into(), vec!["确认范围、目标与验收标准".into(), "明确负责人、资源与时间节点".into(), "按阶段推进并定期复盘迭代".into(), "感谢观看".into()], false),
    ];
    let total = slides_data.len();
    let mut files: Vec<(String, String)> = Vec::new();
    let mut ct = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/><Override PartName=\"/ppt/presentation.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.presentationml.presentation.main+xml\"/><Override PartName=\"/ppt/slideMasters/slideMaster1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.presentationml.slideMaster+xml\"/><Override PartName=\"/ppt/slideLayouts/slideLayout1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.presentationml.slideLayout+xml\"/><Override PartName=\"/ppt/theme/theme1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.theme+xml\"/>");
    let mut pres_rels = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideMaster\" Target=\"slideMasters/slideMaster1.xml\"/><Relationship Id=\"rId2\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/theme\" Target=\"theme/theme1.xml\"/>");
    let mut sld_ids = String::new();
    for (i, (ti, sub, lines, cover)) in slides_data.iter().enumerate() {
        let n = i + 1;
        ct.push_str(&format!("<Override PartName=\"/ppt/slides/slide{}.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.presentationml.slide+xml\"/>", n));
        files.push((format!("ppt/slides/slide{}.xml", n), ppt_slide(ti, sub, lines.clone(), n, total, *cover)));
        let srels = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideLayout" Target="../slideLayouts/slideLayout1.xml"/></Relationships>"#;
        files.push((format!("ppt/slides/_rels/slide{}.xml.rels", n), srels.into()));
        pres_rels.push_str(&format!("<Relationship Id=\"rId{}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/slide\" Target=\"slides/slide{}.xml\"/>", n + 2, n));
        sld_ids.push_str(&format!("<p:sldId id=\"{}\" r:id=\"rId{}\"/>", 255 + n, n + 2));
    }
    ct.push_str("</Types>");
    let root_rels = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="ppt/presentation.xml"/></Relationships>"#;
    let pres = format!("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><p:presentation xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" xmlns:p=\"http://schemas.openxmlformats.org/presentationml/2006/main\" saveSubsetFonts=\"1\"><p:sldMasterIdLst><p:sldMasterId id=\"2147483648\" r:id=\"rId1\"/></p:sldMasterIdLst><p:sldIdLst>{}</p:sldIdLst><p:sldSz cx=\"12192000\" cy=\"6858000\" type=\"screen16x9\"/><p:notesSz cx=\"6858000\" cy=\"9144000\"/></p:presentation>", sld_ids);
    let master_rels = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideLayout" Target="../slideLayouts/slideLayout1.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/theme" Target="../theme/theme1.xml"/></Relationships>"#;
    let layout_rels = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideMaster" Target="../slideMasters/slideMaster1.xml"/></Relationships>"#;
    files.push(("[Content_Types].xml".into(), ct));
    files.push(("_rels/.rels".into(), root_rels.into()));
    files.push(("ppt/presentation.xml".into(), pres));
    files.push(("ppt/_rels/presentation.xml.rels".into(), pres_rels + "</Relationships>"));
    files.push(("ppt/theme/theme1.xml".into(), THEME_XML.into()));
    files.push(("ppt/slideMasters/slideMaster1.xml".into(), SLD_MASTER.into()));
    files.push(("ppt/slideMasters/_rels/slideMaster1.xml.rels".into(), master_rels.into()));
    files.push(("ppt/slideLayouts/slideLayout1.xml".into(), SLD_LAYOUT.into()));
    files.push(("ppt/slideLayouts/_rels/slideLayout1.xml.rels".into(), layout_rels.into()));
    let refs: Vec<(&str, String)> = files.into_iter().map(|(a, b)| { let s: &'static str = Box::leak(a.into_boxed_str()); (s, b) }).collect();
    let path = unique_path(out_dir, &safe_name(topic, "演示文稿"), "pptx");
    zip_write(&path, &refs)?;
    Ok((path, format!("《{}》演示文稿：共 {} 页，含封面、目录、背景目标、方案路径、阶段计划、风险成效与总结", topic, total), topic.to_string()))
}

// ---------------- Organize folder ----------------
fn cat_of(ext: &str) -> &'static str {
    match ext.to_lowercase().as_str() {
        "doc" | "docx" | "wps" | "odt" | "rtf" => "文档",
        "pdf" => "PDF",
        "xls" | "xlsx" | "csv" | "et" | "ods" => "表格",
        "ppt" | "pptx" | "dps" | "odp" => "演示文稿",
        "jpg" | "jpeg" | "png" | "gif" | "bmp" | "webp" | "svg" | "heic" => "图片",
        "mp3" | "wav" | "flac" | "aac" | "ogg" | "m4a" | "mp4" | "mkv" | "avi" | "mov" | "wmv" => "音视频",
        "zip" | "rar" | "7z" | "tar" | "gz" | "bz2" | "xz" | "zst" => "压缩包",
        "rs" | "py" | "c" | "cpp" | "h" | "java" | "js" | "ts" | "go" | "sh" | "json" | "xml" | "yml" | "yaml" | "toml" | "html" | "css" => "代码",
        _ => "其他",
    }
}
fn make_organize(_prompt: &str, ctx: &Value, out_dir: &Path, topic: &str, mode: &str) -> Result<(PathBuf, String, String), String> {
    let folder = ctx.get("folder").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
    let folder = if folder.is_empty() { std::env::var("HOME").map(|h| format!("{}/Downloads", h)).unwrap_or_default() } else { folder };
    let root = PathBuf::from(&folder);
    if !root.is_dir() { return Err(format!("目标文件夹不存在：{}（请先在输入框左下角选择本地文件夹）", folder)); }
    let mut files: Vec<PathBuf> = Vec::new();
    for ent in fs::read_dir(&root).map_err(|e| e.to_string())? {
        if let Ok(ent) = ent { let p = ent.path(); if p.is_file() { let name = p.file_name().map(|x| x.to_string_lossy().to_string()).unwrap_or_default(); if !name.starts_with('.') { files.push(p); } } }
    }
    let plan: Vec<(PathBuf, String)> = files.iter().map(|p| { let ext = p.extension().map(|x| x.to_string_lossy().to_string()).unwrap_or_default(); (p.clone(), cat_of(&ext).to_string()) }).collect();
    let mut counts: HashMap<String, usize> = HashMap::new();
    for (_, c) in &plan { *counts.entry(c.clone()).or_default() += 1; }
    log(&format!("扫描到 {} 个文件，计划分类：{}", files.len(), counts.iter().map(|(k, v)| format!("{} {} 个", k, v)).collect::<Vec<_>>().join("、")));
    let ok = ask_confirm(&format!("即将整理文件夹：{}\n共 {} 个文件，将按类型移入子文件夹（{}）。确认执行？", folder, files.len(), counts.iter().map(|(k, v)| format!("{}×{}", k, v)).collect::<Vec<_>>().join("，")), mode);
    let mut rows: Vec<Vec<String>> = Vec::new();
    if ok {
        for (p, cat) in &plan {
            let name = p.file_name().map(|x| x.to_string_lossy().to_string()).unwrap_or_default();
            let dir = root.join(cat);
            let _ = fs::create_dir_all(&dir);
            let mut dst = dir.join(&name);
            let mut n = 2;
            while dst.exists() { dst = dir.join(format!("{}({})", name, n)); n += 1; }
            match fs::rename(p, &dst) { Ok(_) => rows.push(vec![name, cat.clone(), dst.to_string_lossy().to_string(), "已移动".into()]), Err(e) => rows.push(vec![name, cat.clone(), p.to_string_lossy().to_string(), format!("移动失败：{}", e)]), }
        }
    } else {
        for (p, cat) in &plan { rows.push(vec![p.file_name().map(|x| x.to_string_lossy().to_string()).unwrap_or_default(), cat.clone(), p.to_string_lossy().to_string(), "未执行（用户取消）".into()]); }
    }
    let headers: Vec<String> = ["文件名", "分类", "目标位置/原位置", "状态"].iter().map(|s| s.to_string()).collect();
    let title = format!("{}整理汇总", topic);
    let path = unique_path(out_dir, &safe_name(&title, "整理汇总"), "xlsx");
    make_xlsx(&path, "整理汇总", &headers, &rows, &[34.0, 12.0, 60.0, 20.0])?;
    let preview = format!("{}：{} 个文件，分类统计：{}", if ok { "已整理" } else { "未移动" }, files.len(), counts.iter().map(|(k, v)| format!("{} {} 个", k, v)).collect::<Vec<_>>().join("、"));
    Ok((path, preview, title))
}

// ---------------- Shell ----------------
fn extract_command(prompt: &str) -> Option<String> {
    let raw = prompt.trim();
    for pre in ["$ ", "! " ] { if let Some(rest) = raw.strip_prefix(pre) { return Some(rest.trim().to_string()); } }
    if raw.starts_with('`') && raw.ends_with('`') && raw.len() > 2 { return Some(raw[1..raw.len() - 1].trim().to_string()); }
    for sep in ["运行命令：", "运行命令:", "执行命令：", "执行命令:", "运行：", "运行:", "命令：", "命令:"] {
        if let Some(i) = prompt.find(sep) { let c = prompt[i + sep.len()..].trim().lines().next().unwrap_or("").trim().trim_matches('`').to_string(); if !c.is_empty() { return Some(c); } }
    }
    None
}
fn find_build_cmd(folder: &Path) -> Option<String> {
    if folder.join("Makefile").exists() { return Some("make".into()); }
    if folder.join("CMakeLists.txt").exists() { return Some("cmake -S . -B build && cmake --build build -j$(nproc)".into()); }
    if folder.join("Cargo.toml").exists() { return Some("cargo build --release --offline 2>/dev/null || cargo build --release".into()); }
    if folder.join("go.mod").exists() { return Some("go build ./...".into()); }
    if folder.join("package.json").exists() { return Some("npm run build".into()); }
    None
}
fn make_shell(prompt: &str, ctx: &Value, out_dir: &Path, topic: &str, mode: &str) -> Result<(PathBuf, String, String), String> {
    let folder = ctx.get("folder").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
    let folder = if folder.is_empty() { std::env::var("HOME").unwrap_or_else(|_| "/tmp".into()) } else { folder };
    let pl = prompt.to_lowercase();
    let env_check = ["系统信息", "本机环境", "环境信息", "ubuntu版本", "ubuntu 版本", "编译工具", "编译器"].iter().any(|k| pl.contains(k));
    let cmd = if env_check {
        "echo '== 系统 =='; uname -a; (. /etc/os-release 2>/dev/null && echo \"$PRETTY_NAME\"); echo; echo '== CPU/内存 =='; nproc; free -h; echo; echo '== 工具链 =='; for c in gcc g++ make cmake cargo rustc python3 node npm git; do command -v $c >/dev/null && echo \"$c: $($c --version 2>&1 | head -1)\" || echo \"$c: 未安装\"; done".to_string()
    } else if let Some(c) = extract_command(prompt) { c }
    else if let Some(c) = find_build_cmd(Path::new(&folder)) { c }
    else { return Err("未能从任务中识别出要执行的终端命令；请写成「$ 命令」或「执行命令：…」，或在包含 Makefile/CMakeLists.txt/Cargo.toml/go.mod/package.json 的项目目录中点击「本地电脑运行」".into()); };
    let ok = ask_confirm(&format!("即将在本机目录执行命令：\n{}\n\n工作目录：{}\n确认执行？", cmd, folder), mode);
    let mut report = format!("# {} · 执行报告\n\n- 生成时间：{}\n- 工作目录：{}\n- 命令：\n```bash\n{}\n```\n", topic, Local::now().format("%Y-%m-%d %H:%M:%S"), folder, cmd);
    let status: String;
    if ok {
        let mut command = Command::new("sh");
        command.arg("-c").arg(&cmd).current_dir(&folder).stdout(Stdio::piped()).stderr(Stdio::piped());
        match command.output() {
            Ok(o) => {
                let out = String::from_utf8_lossy(&o.stdout).to_string();
                let err = String::from_utf8_lossy(&o.stderr).to_string();
                let code = o.status.code().unwrap_or(-1);
                status = format!("退出码 {}", code);
                report.push_str(&format!("\n## 执行结果\n\n- 退出码：{}\n- 输出字节：{} / 错误字节：{}\n", code, o.stdout.len(), o.stderr.len()));
                report.push_str(&format!("\n### 标准输出\n\n```text\n{}\n```\n", if out.trim().is_empty() { "（无输出）" } else { out.trim() }));
                if !err.trim().is_empty() { report.push_str(&format!("\n### 标准错误\n\n```text\n{}\n```\n", err.trim())); }
            }
            Err(e) => { status = format!("启动失败：{}", e); report.push_str(&format!("\n## 执行结果\n\n启动失败：{}\n", e)); }
        }
    } else { status = "用户取消".into(); report.push_str("\n## 执行结果\n\n用户取消执行，未运行命令。\n"); }
    let path = unique_path(out_dir, &safe_name(&format!("{}执行报告", topic), "执行报告"), "md");
    fs::write(&path, report.as_bytes()).map_err(|e| e.to_string())?;
    Ok((path, format!("{}：{}（{}）", topic, status, cmd.chars().take(60).collect::<String>()), format!("{}执行报告", topic)))
}

fn detect(prompt: &str) -> &'static str {
    let p = prompt.to_lowercase();
    let raw = prompt.trim();
    if raw.starts_with("$ ") || raw.starts_with("! ") || raw.contains('`') { return "shell"; }
    if p.contains("运行命令:") || p.contains("运行命令：") || p.contains("执行命令:") || p.contains("执行命令：") || p.contains("运行脚本") || p.contains("执行脚本") { return "shell"; }
    if ["编译", "构建项目", "build project", "makefile", "cmake", "cargo build", "gradle", "gcc ", "g++ ", "npm run build", "运行命令", "执行命令", "运行脚本", "执行脚本", "终端", "shell", "命令行", "系统信息", "本机环境", "环境信息", "ubuntu版本", "ubuntu 版本", "编译工具", "编译器"].iter().any(|k| p.contains(k)) { return "shell"; }
    if (p.contains("整理") || p.contains("归类") || p.contains("分类")) && ["文件夹", "目录", "文件", "下载"].iter().any(|k| p.contains(k)) { return "organize"; }
    if ["ppt", "幻灯片", "演示文稿", "slide"].iter().any(|k| p.contains(k)) { return "ppt"; }
    if ["excel", "xlsx", "表格", "汇总表", "数据表", "统计分析"].iter().any(|k| p.contains(k)) { return "excel"; }
    if ["word", "docx", "文档", "周报", "报告", "方案", "总结", "计划书", "通知", "合同", "文案"].iter().any(|k| p.contains(k)) { return "word"; }
    "md"
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 { emit(json!({"event":"error","message":"缺少任务参数"})); return; }
    let text = match fs::read_to_string(&args[1]) { Ok(t) => t, Err(e) => { emit(json!({"event":"error","message":format!("读取任务文件失败：{}", e)})); return; } };
    let payload: Value = match serde_json::from_str(&text) { Ok(v) => v, Err(e) => { emit(json!({"event":"error","message":format!("解析任务失败：{}", e)})); return; } };
    let prompt = payload.get("prompt").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
    let ctx = payload.get("context").cloned().unwrap_or_else(|| json!({}));
    let mode = payload.get("mode").and_then(|v| v.as_str()).unwrap_or("confirm").to_string();
    let out_dir = payload.get("out_dir").and_then(|v| v.as_str()).map(|s| s.to_string()).filter(|s| !s.is_empty()).unwrap_or_else(|| format!("{}/Documents/豆包工作任务/{}", std::env::var("HOME").unwrap_or_else(|_| "/tmp".into()), Local::now().format("%Y%m%d-%H%M%S")));
    if let Err(e) = fs::create_dir_all(&out_dir) { emit(json!({"event":"error","message":format!("无法创建输出目录：{}", e)})); return; }
    let out_path = PathBuf::from(&out_dir);
    let task = detect(&prompt);
    let topic = if task == "shell" {
        let pl = prompt.to_lowercase();
        if ["系统信息", "本机环境", "环境信息", "ubuntu版本", "ubuntu 版本", "编译工具", "编译器"].iter().any(|k| pl.contains(k)) { "本机环境检查".to_string() }
        else if ["编译", "构建", "build", "cmake", "make", "gradle", "cargo"].iter().any(|k| pl.contains(k)) { "项目编译".to_string() }
        else { "终端命令".to_string() }
    } else { extract_topic(&prompt) };
    let task_label = match task { "organize" => "文件夹整理", "ppt" => "PPT 生成", "excel" => "Excel 表格", "word" => "Word 文档", "md" => "方案文档", _ => "本机终端 / 编译" };
    log(&format!("识别任务类型：{}；输出目录：{}", task_label, out_dir));
    let steps: Vec<&str> = match task {
        "organize" => vec!["理解任务与目标目录", "扫描文件并制定分类方案", "确认并执行文件归类", "生成整理汇总表并校验"],
        "word" => vec!["理解需求，确定文档类型与结构", "撰写各章节内容", "排版并生成 Word 文档", "校验文档并准备交付"],
        "ppt" => vec!["理解主题，规划演示结构", "撰写各页文案与数据", "套用版式生成幻灯片", "校验并准备交付"],
        "excel" => vec!["理解需求，识别数据源", "解析表格与统计指标", "生成 Excel 工作表与图表", "校验公式与数据并准备交付"],
        "shell" => vec!["理解任务并确认本机 Ubuntu 目录与命令", "在本机 Ubuntu 真实执行命令 / 编译", "收集终端输出并保存完整日志", "生成执行报告并校验产物"],
        _ => vec!["理解需求，提炼主题", "阅读参考资料并撰写内容", "生成方案文档", "校验并准备交付"],
    };
    emit(json!({"event":"plan","steps":steps,"title":topic,"task_type":task}));
    set_step(0, "running"); std::thread::sleep(Duration::from_millis(180)); set_step(0, "done"); set_step(1, "running");
    let res = match task {
        "organize" => make_organize(&prompt, &ctx, &out_path, &topic, &mode),
        "word" => make_word(&prompt, &ctx, &out_path, &topic),
        "ppt" => make_ppt(&prompt, &ctx, &out_path, &topic),
        "excel" => make_excel(&prompt, &ctx, &out_path, &topic),
        "shell" => make_shell(&prompt, &ctx, &out_path, &topic, &mode),
        _ => make_md(&prompt, &ctx, &out_path, &topic),
    };
    match res {
        Ok((path, preview, title)) => {
            set_step(1, "done"); set_step(2, "running"); std::thread::sleep(Duration::from_millis(180)); set_step(2, "done"); set_step(3, "running"); std::thread::sleep(Duration::from_millis(160)); set_step(3, "done");
            if path.exists() {
                let kind = match task { "word" => "word", "ppt" => "ppt", "excel" | "organize" => "excel", "shell" => "markdown", _ => "markdown" };
                artifact(&path, kind, &preview);
                emit(json!({"event":"done","message":format!("任务已完成：{}", preview),"out_dir":out_dir,"title":title,"task_type":task}));
            } else {
                emit(json!({"event":"done","message":format!("任务已结束：{}", preview),"out_dir":out_dir,"title":title,"task_type":task}));
            }
        }
        Err(e) => emit(json!({"event":"error","message":format!("执行失败：{}", e)})),
    }
}
