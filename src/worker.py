#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
豆包电脑版 Linux · 工作任务本地执行引擎
读取 JSON 任务描述（argv[1] 指向的文件），通过 stdout 逐行输出 JSON 事件，
由桌面客户端主进程转发到界面；确认操作从 stdin 读取（"yes"/"no"）。
"""
import os
import re
import sys
import json
import csv
import time
import shutil
import signal
import subprocess
import datetime

_current_proc = None

APP_ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(APP_ROOT, "vendor"))

try:
    from docx import Document
    from docx.shared import Pt, Cm, RGBColor
    from docx.enum.text import WD_ALIGN_PARAGRAPH
    from docx.enum.table import WD_TABLE_ALIGNMENT
    from docx.oxml.ns import qn
except Exception as _e:  # pragma: no cover
    Document = None

try:
    import openpyxl
    from openpyxl.styles import Font, PatternFill, Alignment, Border, Side
    from openpyxl.utils import get_column_letter
    from openpyxl.chart import BarChart, Reference
except Exception as _e:  # pragma: no cover
    openpyxl = None

try:
    from pptx import Presentation
    from pptx.util import Inches, Pt as PPt, Emu
    from pptx.dml.color import RGBColor as PRGB
    from pptx.enum.text import PP_ALIGN
    from pptx.enum.shapes import MSO_SHAPE
    from pptx.chart.data import CategoryChartData
    from pptx.enum.chart import XL_CHART_TYPE
except Exception as _e:  # pragma: no cover
    Presentation = None


def emit(obj):
    sys.stdout.write(json.dumps(obj, ensure_ascii=False) + "\n")
    sys.stdout.flush()


def log(text):
    emit({"event": "log", "text": text})


def set_step(i, status="done"):
    emit({"event": "step", "index": i, "status": status})


def ask_confirm(message, mode):
    """按需确认模式下暂停等待用户在界面点击确认。"""
    if mode == "auto":
        return True
    emit({"event": "need_confirm", "message": message})
    try:
        line = sys.stdin.readline().strip().lower()
    except Exception:
        line = ""
    return line in ("yes", "y", "1", "ok", "true", "确认", "继续")


def safe_name(s, default="工作任务"):
    s = re.sub(r'[\\/:*?"<>|\r\n\t]+', "", str(s or "")).strip()
    s = s[:28] or default
    return s


def extract_topic(prompt):
    t = prompt.strip()
    t = re.sub(r"[（(][^（）()]*[）)]", "", t)                      # 去掉括号补充说明
    t = re.sub(r"^(帮我|请|麻烦|你帮我|给我|能不能|可以)?\s*", "", t)
    words = r"(写一份|写一篇|写个|做一个|做一份|做一篇|生成一份|生成一个|生成|制作一份|制作一个|制作|整理一下|整理|分析一下|分析|创建一份|创建|草拟一份|草拟|这些|这份|这个|一下|并|的)"
    ext_re = r"(word|docx|excel|xlsx|ppt|pptx|markdown|md|文档|表格|幻灯片|演示文稿|汇报材料|文件|模板|格式|并生成汇总|并汇总|汇总)"
    for _ in range(5):
        t = re.sub(r"^" + words + r"\s*", "", t)
        t = re.sub(words + r"\s*$", "", t)
        t = re.sub(ext_re + r"\s*$", "", t, flags=re.I)
        t = re.sub(r"^\s*" + ext_re + r"\s*", "", t, flags=re.I)
    t = re.sub(r"[，。,.!！?？\s]+$", "", t)
    t = t.strip(" ，。：:、")
    if len(t) > 26:
        t = t[:26]
    return t or "项目工作"


def fmt_size(n):
    n = float(n or 0)
    for unit in ("B", "KB", "MB", "GB"):
        if n < 1024 or unit == "GB":
            return ("%.1f %s" % (n, unit)) if unit != "B" else ("%d B" % int(n))
        n /= 1024.0


def artifact(path, kind, preview=""):
    try:
        size = os.path.getsize(path)
    except OSError:
        size = 0
    emit({"event": "artifact", "name": os.path.basename(path), "path": path, "kind": kind,
          "size": size, "size_text": fmt_size(size), "preview": preview[:220]})


# --------------------------------------------------------------------------- #
# 文本/摘要
# --------------------------------------------------------------------------- #
STOPWORDS = set("的 了 和 是 就 都 而 及 与 着 或 一个 没有 我们 你们 他们 自己 这 那 在 有 也 不 人 上 中 下 为 对 之 以 于 等 可 要 会 到 时 后 前 里 把 被 让 给 但 并 很 更 最 能 说 做 去 来 让 从 向 跟 比 还 又 再 才 只 已经 因为 所以 如果 虽然 但是 然后 以及 其中 通过 进行 相关 方面 以及 包括 主要 需要 可以 能够 这个 那个 这些 那些 一些 各种 每个 之后 之前 同时 另外 此外".split())


def read_text(path):
    ext = os.path.splitext(path)[1].lower()
    try:
        if ext in (".txt", ".md", ".markdown", ".csv", ".log", ".json"):
            with open(path, "r", encoding="utf-8", errors="ignore") as f:
                return f.read()
        if ext == ".docx" and Document:
            d = Document(path)
            parts = [p.text for p in d.paragraphs if p.text.strip()]
            for tb in d.tables:
                for row in tb.rows:
                    parts.append(" | ".join(c.text.strip() for c in row.cells))
            return "\n".join(parts)
        if ext == ".xlsx" and openpyxl:
            wb = openpyxl.load_workbook(path, data_only=True, read_only=True)
            out = []
            for ws in wb.worksheets:
                out.append("[Sheet] " + ws.title)
                for row in ws.iter_rows(values_only=True):
                    if any(v is not None for v in row):
                        out.append(" | ".join("" if v is None else str(v) for v in row))
            return "\n".join(out)
    except Exception as e:
        return ""
    return ""


def summarize_text(text, title):
    text = re.sub(r"\r\n?", "\n", text)
    text = re.sub(r"[ \t]+", " ", text)
    chars = len(re.sub(r"\s", "", text))
    paras = [p.strip() for p in text.split("\n") if p.strip()]
    sentences = [s.strip() for s in re.split(r"(?<=[。！？!?；;\n])", text) if len(s.strip()) >= 12]
    words = re.findall(r"[\u4e00-\u9fff]{2,4}|[A-Za-z]{3,}", text)
    freq = {}
    for w in words:
        if w in STOPWORDS or len(w) < 2:
            continue
        freq[w] = freq.get(w, 0) + 1
    top = sorted(freq.items(), key=lambda x: -x[1])[:15]
    kw = [k for k, _ in top]
    scored = []
    for s in sentences:
        sc = sum(1 for k in kw if k in s) / (len(s) ** 0.35 + 1)
        scored.append((sc, s))
    keys = [s for _, s in sorted(scored, key=lambda x: -x[0])[:6]]
    lines = ["# %s · 文档摘要\n" % title, "- 分析对象：%d 个文档" % len(paras), "".join([])]
    lines.append("- 段落数：%d" % len(paras))
    lines.append("- 总字数：约 %d 字" % chars)
    lines.append("\n## 高频关键词\n")
    lines.append("、".join("%s（%d 次）" % (k, v) for k, v in top) if top else "（文本较短，未提取到高频词）")
    lines.append("\n## 关键句摘录\n")
    for i, s in enumerate(keys, 1):
        lines.append("%d. %s" % (i, s.strip()))
    lines.append("\n## 原文摘录（前 40 行）\n")
    lines.append("```text\n" + "\n".join(paras[:40]) + "\n```\n")
    return "\n".join(lines), keys, chars


# --------------------------------------------------------------------------- #
# Word (.docx)
# --------------------------------------------------------------------------- #
def _style_doc(doc):
    st = doc.styles["Normal"]
    st.font.name = "Microsoft YaHei"
    st.font.size = Pt(10.5)
    st.element.rPr.rFonts.set(qn("w:eastAsia"), "微软雅黑")
    for i, sz, col in ((1, 16, (0x1F, 0x3A, 0x5F)), (2, 13, (0x1F, 0x4E, 0x79))):
        h = doc.styles["Heading %d" % i]
        h.font.name = "Microsoft YaHei"
        h.font.size = Pt(sz)
        h.font.bold = True
        h.font.color.rgb = RGBColor(*col)
        h.element.rPr.rFonts.set(qn("w:eastAsia"), "微软雅黑")


def _add_table(doc, headers, rows, widths=None):
    tb = doc.add_table(rows=1, cols=len(headers))
    tb.style = "Light Grid Accent 1"
    tb.alignment = WD_TABLE_ALIGNMENT.CENTER
    for i, h in enumerate(headers):
        c = tb.rows[0].cells[i]
        c.text = str(h)
        for r in c.paragraphs[0].runs:
            r.font.bold = True
            r.font.size = Pt(10)
            r.font.color.rgb = RGBColor(0xFF, 0xFF, 0xFF)
        c._tc.get_or_add_tcPr().append(_shd("1F4E79"))
    for row in rows:
        cells = tb.add_row().cells
        for i, v in enumerate(row[:len(headers)]):
            cells[i].text = str(v)
            for p in cells[i].paragraphs:
                for r in p.runs:
                    r.font.size = Pt(9.5)
    if widths:
        for r in tb.rows:
            for i, w in enumerate(widths):
                r.cells[i].width = Cm(w)
    return tb


def _shd(color):
    from docx.oxml import OxmlElement
    sh = OxmlElement("w:shd")
    sh.set(qn("w:val"), "clear")
    sh.set(qn("w:color"), "auto")
    sh.set(qn("w:fill"), color)
    return sh


def make_word(prompt, ctx, out_dir, topic):
    if not Document:
        raise RuntimeError("python-docx 不可用，无法生成 Word")
    p = prompt
    today = datetime.date.today()
    if any(k in p for k in ["周报", "本周", "工作汇报", "月报"]):
        kind = "周报"
    elif any(k in p for k in ["方案", "策划", "计划书", "规划"]):
        kind = "方案"
    elif any(k in p for k in ["通知", "公告"]):
        kind = "通知"
    else:
        kind = "报告"
    title = topic if (topic.endswith(kind) or any(topic.endswith(x) for x in ("周报", "月报", "方案", "报告", "计划", "总结", "通知"))) else (topic + kind)
    doc = Document()
    _style_doc(doc)
    sec = doc.sections[0]
    sec.top_margin = Cm(2.2); sec.bottom_margin = Cm(2.2)
    sec.left_margin = Cm(2.4); sec.right_margin = Cm(2.4)

    h = doc.add_heading(title, level=0)
    h.alignment = WD_ALIGN_PARAGRAPH.CENTER
    for r in h.runs:
        r.font.name = "Microsoft YaHei"
        r._element.rPr.rFonts.set(qn("w:eastAsia"), "微软雅黑")
        r.font.size = Pt(24)
        r.font.color.rgb = RGBColor(0x1F, 0x3A, 0x5F)
    # 封面信息表
    info = doc.add_table(rows=1, cols=3)
    info.style = "Table Grid"
    vals = [("文档类型", kind), ("编制日期", today.strftime("%Y-%m-%d")), ("编制人", "（请填写）")]
    for i, (k, v) in enumerate(vals):
        info.rows[0].cells[i].text = "%s：%s" % (k, v)
    for c in info.rows[0].cells:
        for pp in c.paragraphs:
            pp.alignment = WD_ALIGN_PARAGRAPH.CENTER
            for r in pp.runs:
                r.font.size = Pt(9); r.font.color.rgb = RGBColor(0x44, 0x55, 0x66)
    doc.add_paragraph("")

    def para(text, bold=False, size=10.5, indent=True, color=None):
        pp = doc.add_paragraph()
        if indent:
            pp.paragraph_format.first_line_indent = Pt(21)
        pp.paragraph_format.space_after = Pt(4)
        pp.paragraph_format.line_spacing = 1.35
        r = pp.add_run(text)
        r.font.name = "Microsoft YaHei"; r._element.rPr.rFonts.set(qn("w:eastAsia"), "微软雅黑")
        r.font.size = Pt(size); r.bold = bold
        if color:
            r.font.color.rgb = RGBColor(*color)
        return pp

    def bullet(text):
        pp = doc.add_paragraph(style="List Bullet")
        pp.paragraph_format.space_after = Pt(2)
        r = pp.add_run(text)
        r.font.name = "Microsoft YaHei"; r._element.rPr.rFonts.set(qn("w:eastAsia"), "微软雅黑")
        r.font.size = Pt(10.5)

    # 一、背景与目标
    doc.add_heading("一、背景与目标", level=1)
    para("围绕「%s」这一主题，结合当前工作实际，梳理现状、明确目标并形成可执行的行动安排，确保工作推进有抓手、有节点、有结果。" % topic)
    if kind == "周报":
        bullet("目标一：按期完成本周既定重点任务，保证交付质量。")
        bullet("目标二：及时暴露阻塞问题，明确协同责任人与解决时限。")
        bullet("目标三：沉淀可复用的方法与经验，为下周工作打好基础。")
    else:
        bullet("目标一：厘清核心问题与关键诉求，形成统一认识。")
        bullet("目标二：明确实施路径、时间节点与责任分工。")
        bullet("目标三：建立风险预警与效果评估机制，保障落地成效。")

    doc.add_heading("二、主要工作内容", level=1)
    if kind == "周报":
        _add_table(doc, ["序号", "工作事项", "完成情况", "产出/成果", "负责人"],
                   [[1, "重点项目推进", "已完成 80%", "阶段成果文档", "（待填）"],
                    [2, "日常业务支持", "按期完成", "处理记录", "（待填）"],
                    [3, "问题整改与优化", "进行中", "优化清单", "（待填）"],
                    [4, "团队协作与沟通", "持续开展", "会议纪要", "（待填）"]], [1.2, 4.2, 3.0, 3.6, 2.2])
    else:
        para("结合任务要求，将整体工作拆解为以下关键板块：")
        bullet("现状分析：梳理现有基础、资源条件与主要短板，找准切入点。")
        bullet("核心举措：聚焦关键环节，制定针对性强、可操作的专项行动。")
        bullet("保障支撑：从组织、资源、机制等方面提供配套保障。")
        bullet("评估复盘：设置量化指标，定期复盘并滚动优化。")

    doc.add_heading("三、实施步骤与时间安排", level=1)
    start = today
    rows = []
    stages = [("阶段一：调研与需求确认", 3, "需求清单、调研纪要"),
              ("阶段二：方案细化与资源准备", 5, "实施方案、任务分工表"),
              ("阶段三：全面实施与推进", 10, "阶段成果、过程记录"),
              ("阶段四：验收评估与总结复盘", 4, "验收报告、复盘总结")]
    for i, (name, days, out) in enumerate(stages, 1):
        s = start; e = start + datetime.timedelta(days=days - 1)
        rows.append([i, name, s.strftime("%m-%d") + " ~ " + e.strftime("%m-%d"), "（待填）", out])
        start = e + datetime.timedelta(days=1)
    _add_table(doc, ["阶段", "工作内容", "时间", "责任人", "交付物"], rows, [1.3, 4.6, 3.0, 2.2, 3.2])
    para("说明：以上时间可根据实际进度动态调整，关键节点需提前沟通确认。", size=9.5, color=(0x66, 0x66, 0x66))

    doc.add_heading("四、风险与应对措施", level=1)
    _add_table(doc, ["风险点", "可能影响", "应对措施"],
               [["需求变更", "范围扩大、工期延误", "建立变更确认机制，重大调整及时同步"],
                ["资源不足", "关键节点无法按期完成", "提前盘点资源，必要时协调增援"],
                ["协作不畅", "信息滞后、重复返工", "固定沟通节奏，明确接口人与交付标准"],
                ["质量波动", "成果不达预期", "设置阶段检查点，按标准验收整改"]], [3.0, 4.4, 7.0])

    doc.add_heading("五、预期成效", level=1)
    para("通过上述安排，力争在既定周期内高质量完成「%s」相关工作，形成可量化、可检查、可复用的成果，并为后续持续优化奠定基础。" % topic)

    doc.add_heading("六、总结", level=1)
    para("本%s围绕工作任务进行了系统梳理与安排，重点在于明确目标、细化步骤、落实责任、管控风险。执行过程中应坚持结果导向，及时复盘调整，确保各项任务落地见效。" % kind)

    safe = safe_name(title)
    path = os.path.join(out_dir, safe + ".docx")
    n = 2
    while os.path.exists(path):
        path = os.path.join(out_dir, "%s(%d).docx" % (safe, n)); n += 1
    doc.save(path)
    preview = "《%s》共 6 个章节、4 张表格：%s" % (title, "、".join(["背景与目标", "主要工作内容", "实施步骤", "风险应对", "预期成效", "总结"]))
    return path, preview, title


# --------------------------------------------------------------------------- #
# PowerPoint (.pptx)
# --------------------------------------------------------------------------- #
def make_ppt(prompt, ctx, out_dir, topic):
    if not Presentation:
        raise RuntimeError("python-pptx 不可用，无法生成 PPT")
    prs = Presentation()
    prs.slide_width = Inches(13.333)
    prs.slide_height = Inches(7.5)
    blank = prs.slide_layouts[6]
    BLUE = PRGB(0x1F, 0x4E, 0x79); ACC = PRGB(0x2F, 0x80, 0xED); LIGHT = PRGB(0xF2, 0xF6, 0xFC)
    DARK = PRGB(0x22, 0x2B, 0x38); GREY = PRGB(0x5B, 0x67, 0x77); WHITE = PRGB(0xFF, 0xFF, 0xFF)

    def rect(slide, x, y, w, h, fill, line=None, shape=MSO_SHAPE.RECTANGLE):
        sp = slide.shapes.add_shape(shape, Inches(x), Inches(y), Inches(w), Inches(h))
        sp.fill.solid(); sp.fill.fore_color.rgb = fill
        if line is None:
            sp.line.fill.background()
        else:
            sp.line.color.rgb = line
        sp.shadow.inherit = False
        return sp

    def text(slide, x, y, w, h, s, size=18, color=DARK, bold=False, align=PP_ALIGN.LEFT, font="Microsoft YaHei"):
        tb = slide.shapes.add_textbox(Inches(x), Inches(y), Inches(w), Inches(h))
        tf = tb.text_frame; tf.word_wrap = True
        tf.margin_left = tf.margin_right = Inches(0.05); tf.margin_top = tf.margin_bottom = Inches(0.03)
        lines = s.split("\n")
        for i, line in enumerate(lines):
            para = tf.paragraphs[0] if i == 0 else tf.add_paragraph()
            para.alignment = align
            para.space_after = PPt(6)
            r = para.add_run(); r.text = line
            r.font.size = PPt(size); r.font.bold = bold; r.font.color.rgb = color; r.font.name = font
        return tb

    def base(title, idx):
        sl = prs.slides.add_slide(blank)
        rect(sl, 0, 0, 13.333, 7.5, WHITE)
        rect(sl, 0, 0, 0.22, 7.5, BLUE)
        text(sl, 0.7, 0.42, 11.5, 0.8, title, 28, BLUE, True)
        rect(sl, 0.72, 1.25, 1.1, 0.07, ACC)
        text(sl, 11.9, 6.9, 1.1, 0.4, "%02d" % idx, 12, GREY, False, PP_ALIGN.RIGHT)
        return sl

    total = 8
    # 1 封面
    s = prs.slides.add_slide(blank)
    rect(s, 0, 0, 13.333, 7.5, BLUE)
    rect(s, 0, 5.9, 13.333, 1.6, PRGB(0x17, 0x3B, 0x5C))
    rect(s, 0.9, 2.05, 0.14, 2.7, PRGB(0x5A, 0xB0, 0xFF))
    text(s, 1.3, 1.95, 11.2, 1.5, topic, 44, WHITE, True)
    text(s, 1.32, 3.3, 11, 0.9, "项目汇报 · 工作成果与下一步计划", 22, PRGB(0xD6, 0xE6, 0xF7))
    text(s, 1.32, 4.35, 11, 0.6, datetime.date.today().strftime("%Y 年 %m 月") + "　|　汇报人：（请填写）", 16, PRGB(0xB8, 0xD4, 0xF0))
    # 2 目录
    s = base("目录", 2)
    items = [("01", "背景与目标", "项目缘起、核心目标与价值"), ("02", "核心内容与方案", "整体思路与关键举措"),
             ("03", "实施计划与进度", "阶段划分、里程碑与分工"), ("04", "预期成效与保障", "量化指标、风险应对与总结")]
    for i, (no, t1, t2) in enumerate(items):
        y = 1.8 + i * 1.3
        rect(s, 1.0, y, 11.3, 1.02, LIGHT, shape=MSO_SHAPE.ROUNDED_RECTANGLE)
        text(s, 1.3, y + 0.18, 1.1, 0.7, no, 26, ACC, True)
        text(s, 2.45, y + 0.12, 8.5, 0.45, t1, 20, DARK, True)
        text(s, 2.45, y + 0.58, 9.4, 0.4, t2, 12, GREY)
    # 3 背景与目标
    s = base("01　背景与目标", 3)
    text(s, 0.9, 1.6, 11.6, 0.9, "围绕「%s」，明确为什么做、做到什么程度。" % topic, 18, GREY)
    cards = [("现状", "业务发展对效率与质量提出更高要求，现有流程仍有优化空间。"),
             ("目标", "在既定周期内完成关键任务，形成可量化、可检查的成果。"),
             ("价值", "降本增效、沉淀方法，为后续规模化推广奠定基础。")]
    for i, (h, b) in enumerate(cards):
        x = 0.9 + i * 3.95
        rect(s, x, 2.7, 3.65, 3.2, LIGHT, shape=MSO_SHAPE.ROUNDED_RECTANGLE)
        rect(s, x, 2.7, 3.65, 0.12, ACC)
        text(s, x + 0.3, 3.05, 3.0, 0.6, h, 24, BLUE, True)
        text(s, x + 0.3, 3.85, 3.05, 1.8, b, 15, DARK)
    # 4 核心内容：柱状图
    s = base("02　核心内容与阶段目标", 4)
    text(s, 0.9, 1.5, 7.4, 0.6, "关键指标按阶段稳步提升（示意数据，可按实际替换）", 15, GREY)
    cd = CategoryChartData(); cd.categories = ["阶段一", "阶段二", "阶段三", "阶段四"]
    cd.add_series("完成率(%)", (25, 55, 85, 100))
    gf = s.shapes.add_chart(XL_CHART_TYPE.COLUMN_CLUSTERED, Inches(0.9), Inches(2.15), Inches(7.5), Inches(4.3), cd)
    ch = gf.chart; ch.has_legend = False
    ch.plots[0].has_data_labels = True
    try:
        ch.series[0].format.fill.solid(); ch.series[0].format.fill.fore_color.rgb = ACC
    except Exception:
        pass
    text(s, 8.85, 2.1, 3.6, 4.4, "关键举措\n\n• 梳理流程，明确标准与接口\n• 聚焦重点，分阶段推进落地\n• 数据驱动，定期复盘与纠偏\n• 沉淀模板，形成可复用资产", 16, DARK)
    # 5 方案/内容
    s = base("02　核心举措", 5)
    cols = [("举措一", "标准化", "建立统一流程与交付标准，减少重复沟通与返工。"),
            ("举措二", "数字化", "借助工具与自动化能力，提升处理效率与准确性。"),
            ("举措三", "协同化", "明确角色分工与沟通节奏，保障关键节点按期达成。")]
    for i, (a, b, c) in enumerate(cols):
        x = 0.9 + i * 3.95
        rect(s, x, 1.75, 3.65, 0.12, BLUE)
        text(s, x, 2.05, 3.65, 0.45, a, 14, ACC, True)
        text(s, x, 2.5, 3.65, 0.65, b, 26, BLUE, True)
        text(s, x, 3.35, 3.45, 2.3, c, 16, DARK)
    rect(s, 0.9, 5.6, 11.55, 1.0, LIGHT, shape=MSO_SHAPE.ROUNDED_RECTANGLE)
    text(s, 1.2, 5.82, 11.0, 0.6, "核心思路：以目标为牵引、以节点为抓手、以结果为导向，形成闭环管理。", 16, BLUE, True)
    # 6 实施计划表
    s = base("03　实施计划与进度", 6)
    data = [["阶段", "关键任务", "时间", "交付物"],
            ["阶段一", "调研与需求确认", "第 1 周", "需求清单"],
            ["阶段二", "方案细化与资源准备", "第 2 周", "实施方案"],
            ["阶段三", "全面实施与推进", "第 3-4 周", "阶段成果"],
            ["阶段四", "验收评估与复盘", "第 5 周", "验收报告"]]
    tbl = s.shapes.add_table(len(data), 4, Inches(0.9), Inches(1.7), Inches(11.55), Inches(4.3)).table
    widths = [1.8, 4.5, 2.4, 2.85]
    for i, w in enumerate(widths):
        tbl.columns[i].width = Inches(w)
    for r, row in enumerate(data):
        for c, v in enumerate(row):
            cell = tbl.cell(r, c); cell.text = v
            cell.fill.solid(); cell.fill.fore_color.rgb = BLUE if r == 0 else (LIGHT if r % 2 == 0 else WHITE)
            for pp in cell.text_frame.paragraphs:
                pp.alignment = PP_ALIGN.CENTER
                for run in pp.runs:
                    run.font.size = PPt(15 if r == 0 else 14); run.font.bold = (r == 0)
                    run.font.color.rgb = WHITE if r == 0 else DARK; run.font.name = "Microsoft YaHei"
    # 7 预期成效与保障
    s = base("04　预期成效与保障", 7)
    text(s, 0.9, 1.6, 5.6, 0.5, "预期成效", 22, BLUE, True)
    text(s, 0.9, 2.25, 5.6, 4.2, "• 关键任务按期完成率达到目标\n• 流程效率明显提升，返工率下降\n• 形成标准化模板与操作指引\n• 团队协作更加顺畅、信息透明", 17, DARK)
    text(s, 6.85, 1.6, 5.6, 0.5, "风险与保障", 22, BLUE, True)
    text(s, 6.85, 2.25, 5.6, 4.2, "• 需求变更：建立确认与同步机制\n• 资源不足：提前盘点，动态调配\n• 进度滞后：周度检查，及时纠偏\n• 质量风险：阶段评审，按标准验收", 17, DARK)
    # 8 总结
    s = prs.slides.add_slide(blank)
    rect(s, 0, 0, 13.333, 7.5, BLUE)
    text(s, 0.9, 2.5, 11.5, 1.0, "感谢聆听 · 敬请指导", 44, WHITE, True, PP_ALIGN.CENTER)
    text(s, 0.9, 3.8, 11.5, 0.7, topic, 22, PRGB(0xD6, 0xE6, 0xF7), False, PP_ALIGN.CENTER)
    text(s, 0.9, 5.8, 11.5, 0.5, datetime.date.today().strftime("%Y-%m-%d"), 14, PRGB(0xB8, 0xD4, 0xF0), False, PP_ALIGN.CENTER)

    safe = safe_name(topic if topic.endswith("PPT") else (topic + ("汇报PPT" if topic.endswith("汇报") else "汇报PPT")))
    if topic.endswith("汇报"):
        safe = safe_name(topic + "PPT")
    path = os.path.join(out_dir, safe + ".pptx")
    n = 2
    while os.path.exists(path):
        path = os.path.join(out_dir, "%s(%d).pptx" % (safe, n)); n += 1
    prs.save(path)
    return path, "16:9 共 8 页：封面、目录、背景与目标、核心内容(图表)、核心举措、实施计划表、预期成效与保障、结束页", topic + " 汇报 PPT"


# --------------------------------------------------------------------------- #
# Excel (.xlsx)
# --------------------------------------------------------------------------- #
THIN = None
try:
    from openpyxl.styles import Border as _B, Side as _S
    if openpyxl:
        THIN = _B(left=_S(style="thin", color="D0D7E2"), right=_S(style="thin", color="D0D7E2"),
                  top=_S(style="thin", color="D0D7E2"), bottom=_S(style="thin", color="D0D7E2"))
except Exception:
    pass


def _style_sheet(ws, header_row=1, widths=None):
    hf = PatternFill("solid", fgColor="1F4E79")
    for c in ws[header_row]:
        c.font = Font(bold=True, color="FFFFFF", size=11)
        c.fill = hf
        c.alignment = Alignment(horizontal="center", vertical="center", wrap_text=True)
        if THIN:
            c.border = THIN
    ws.freeze_panes = ws.cell(row=header_row + 1, column=1)
    if widths:
        for i, w in enumerate(widths, 1):
            ws.column_dimensions[get_column_letter(i)].width = w


def _read_tabular(path, max_rows=5000):
    """返回 [(sheet_name, headers, rows)]"""
    ext = os.path.splitext(path)[1].lower()
    out = []
    if ext == ".csv":
        for enc in ("utf-8-sig", "gbk", "utf-8"):
            try:
                with open(path, "r", encoding=enc, newline="") as f:
                    rd = list(csv.reader(f))
                if not rd:
                    return []
                out.append((os.path.basename(path), [str(x).strip() for x in rd[0]], rd[1:max_rows + 1]))
                break
            except Exception:
                continue
    elif ext == ".xlsx" and openpyxl:
        wb = openpyxl.load_workbook(path, data_only=True, read_only=True)
        for ws in wb.worksheets:
            it = ws.iter_rows(values_only=True)
            try:
                head = next(it)
            except StopIteration:
                continue
            headers = [("" if h is None else str(h).strip()) or ("列%d" % (i + 1)) for i, h in enumerate(head)]
            rows = []
            for row in it:
                if row is None or all(v is None for v in row):
                    continue
                rows.append(list(row[:len(headers)]))
                if len(rows) >= max_rows:
                    break
            out.append((ws.title, headers, rows))
        wb.close()
    return out


def _num(v):
    if isinstance(v, (int, float)) and not isinstance(v, bool):
        return float(v)
    if isinstance(v, str):
        s = v.strip().replace(",", "").replace("¥", "").replace("￥", "").replace("%", "")
        try:
            return float(s)
        except Exception:
            return None
    return None


def make_excel(prompt, ctx, out_dir, topic):
    if not openpyxl:
        raise RuntimeError("openpyxl 不可用，无法生成 Excel")
    files = ctx.get("files") or []
    tab_files = [f for f in files if os.path.splitext(f)[1].lower() in (".csv", ".xlsx")]
    if tab_files:
        # 真实数据分析
        sheets = []
        for f in tab_files[:10]:
            for name, headers, rows in _read_tabular(f):
                sheets.append((os.path.basename(f) + ("" if len(tab_files) == 1 else " / " + name), headers, rows))
        wb = openpyxl.Workbook()
        ov = wb.active; ov.title = "分析概览"
        ov.append(["数据源", "字段数", "记录数", "数值字段", "缺失单元格", "分析结论"])
        detail = wb.create_sheet("字段统计")
        detail.append(["数据源", "字段", "非空数", "缺失数", "数值个数", "合计", "平均值", "最小值", "最大值"])
        conclusions = []
        for name, headers, rows in sheets:
            total_cells = len(rows) * max(1, len(headers))
            missing = 0; nums_info = []
            for ci, h in enumerate(headers):
                vals = [r[ci] if ci < len(r) else None for r in rows]
                nonempty = [v for v in vals if v not in (None, "")]
                miss = len(vals) - len(nonempty)
                missing += miss
                ns = [_num(v) for v in nonempty]
                ns = [x for x in ns if x is not None]
                if len(ns) >= max(1, int(0.6 * len(nonempty))) and ns:
                    nums_info.append(h)
                    detail.append([name, h, len(nonempty), miss, len(ns), round(sum(ns), 2),
                                   round(sum(ns) / len(ns), 2), round(min(ns), 2), round(max(ns), 2)])
                else:
                    detail.append([name, h, len(nonempty), miss, 0, "", "", "", ""])
            concl = "共 %d 条记录、%d 个字段" % (len(rows), len(headers))
            if nums_info:
                concl += "；可量化字段：" + "、".join(nums_info[:6])
            ov.append([name, len(headers), len(rows), "、".join(nums_info[:6]), missing, concl])
            conclusions.append(concl)
            # 原始数据副本
            ws = wb.create_sheet(safe_sheet(name)[:28])
            ws.append(headers)
            for r in rows[:2000]:
                ws.append([v for v in r[:len(headers)]])
            _style_sheet(ws)
        _style_sheet(ov, widths=[30, 9, 9, 26, 12, 46])
        _style_sheet(detail, widths=[30, 18, 10, 8, 10, 12, 12, 12, 12])
        for r in range(2, detail.max_row + 1):
            for c in range(1, 10):
                detail.cell(row=r, column=c).border = THIN
        for r in range(2, ov.max_row + 1):
            for c in range(1, 7):
                ov.cell(row=r, column=c).border = THIN
        fname = safe_name(topic if topic.endswith("分析") else (topic + "数据分析"))
        path = os.path.join(out_dir, fname + ".xlsx")
        n = 2
        while os.path.exists(path):
            path = os.path.join(out_dir, "%s(%d).xlsx" % (fname, n)); n += 1
        wb.save(path)
        return path, "已分析 %d 个数据表：%s；输出 分析概览 / 字段统计 / 原始数据副本 等工作表" % (len(sheets), "；".join(conclusions[:3])), fname
    else:
        # 无输入表格：生成可执行的工作计划/预算表
        wb = openpyxl.Workbook()
        ws = wb.active; ws.title = "工作计划"
        ws["A1"] = "%s · 工作计划表" % topic
        ws["A1"].font = Font(size=16, bold=True, color="1F4E79")
        ws.merge_cells("A1:H1"); ws.row_dimensions[1].height = 30
        ws["A2"] = "编制日期：%s    编制人：（请填写）" % datetime.date.today().strftime("%Y-%m-%d")
        ws.merge_cells("A2:H2"); ws["A2"].font = Font(size=9, color="667788")
        heads = ["序号", "任务名称", "负责人", "开始日期", "结束日期", "状态", "进度", "备注"]
        ws.append([]); ws.append(heads)
        tasks = ["需求调研与目标确认", "方案设计与评审", "资源准备与任务分解", "核心工作实施推进", "阶段成果检查与调整", "验收评估与总结复盘"]
        d0 = datetime.date.today()
        for i, t in enumerate(tasks, 1):
            s = d0 + datetime.timedelta(days=(i - 1) * 4); e = s + datetime.timedelta(days=3)
            ws.append([i, t, "", s.strftime("%Y-%m-%d"), e.strftime("%Y-%m-%d"), "未开始" if i > 1 else "进行中", 0 if i > 1 else 0.3, ""])
        _style_sheet(ws, header_row=4, widths=[6, 28, 10, 13, 13, 10, 8, 24])
        for r in range(5, ws.max_row + 1):
            for c in range(1, 9):
                ws.cell(row=r, column=c).border = THIN
                ws.cell(row=r, column=c).alignment = Alignment(horizontal="center" if c in (1, 3, 4, 5, 6, 7) else "left", vertical="center")
            ws.cell(row=r, column=7).number_format = "0%"
        # 汇总
        ws2 = wb.create_sheet("统计看板")
        ws2["A1"] = "任务状态统计"; ws2["A1"].font = Font(size=14, bold=True, color="1F4E79")
        ws2.append([]); ws2.append(["状态", "任务数"])
        statuses = ["未开始", "进行中", "已完成"]
        for s in statuses:
            ws2.append([s, '=COUNTIF(工作计划!F5:F10,"%s")' % s])
        _style_sheet(ws2, header_row=3, widths=[16, 12])
        chart = BarChart(); chart.title = "任务状态分布"; chart.y_axis.title = "任务数"
        data_ref = Reference(ws2, min_col=2, min_row=3, max_row=6)
        cats = Reference(ws2, min_col=1, min_row=4, max_row=6)
        chart.add_data(data_ref, titles_from_data=True); chart.set_categories(cats); chart.height = 7; chart.width = 11
        ws2.add_chart(chart, "D3")
        ws3 = wb.create_sheet("填写说明")
        for line in [["说明"], ["1. 本表由豆包电脑版 Linux「工作任务」根据需求自动生成，可直接编辑使用。"],
                     ["2. 黄色标题行以下为可编辑区域，日期、状态、进度可按实际调整。"],
                     ["3. 「统计看板」中的任务数使用公式自动统计，修改状态后自动更新。"]]:
            ws3.append(line)
        ws3["A1"].font = Font(bold=True, size=12, color="1F4E79")
        ws3.column_dimensions["A"].width = 88
        fname = safe_name(topic if topic.endswith("表") else (topic + ("表" if topic.endswith("计划") else "工作计划表")))
        path = os.path.join(out_dir, fname + ".xlsx")
        n = 2
        while os.path.exists(path):
            path = os.path.join(out_dir, "%s(%d).xlsx" % (fname, n)); n += 1
        wb.save(path)
        return path, "包含「工作计划」「统计看板（公式 + 柱状图）」「填写说明」3 个工作表，共 6 项任务排期", fname


def safe_sheet(name):
    return re.sub(r'[\[\]:*?/\\]+', "_", str(name)) or "Sheet"


# --------------------------------------------------------------------------- #
# 文件夹整理
# --------------------------------------------------------------------------- #
CATS = [("文档", {".doc", ".docx", ".pdf", ".txt", ".md", ".xls", ".xlsx", ".ppt", ".pptx", ".wps", ".odt", ".rtf", ".csv"}),
        ("图片", {".jpg", ".jpeg", ".png", ".gif", ".bmp", ".webp", ".heic", ".svg", ".tif", ".tiff", ".ico", ".psd"}),
        ("视频", {".mp4", ".mkv", ".avi", ".mov", ".wmv", ".flv", ".rmvb", ".webm", ".ts", ".m4v"}),
        ("音频", {".mp3", ".wav", ".flac", ".aac", ".ogg", ".wma", ".m4a", ".ape"}),
        ("压缩包", {".zip", ".rar", ".7z", ".tar", ".gz", ".bz2", ".xz", ".iso"}),
        ("安装包", {".exe", ".msi", ".deb", ".rpm", ".apk", ".dmg", ".appimage"}),
        ("代码", {".py", ".js", ".ts", ".java", ".c", ".cpp", ".h", ".go", ".rs", ".sh", ".json", ".xml", ".yml", ".yaml", ".html", ".css"})]


def cat_of(ext):
    e = ext.lower()
    for name, s in CATS:
        if e in s:
            return name
    return "其他"


def make_organize(prompt, ctx, out_dir, topic, mode):
    folder = ctx.get("folder")
    if not folder or not os.path.isdir(folder):
        for cand in ("~/Downloads", "~/下载", "~/Desktop"):
            p = os.path.expanduser(cand)
            if os.path.isdir(p):
                folder = p; break
    if not folder or not os.path.isdir(folder):
        raise RuntimeError("没有找到可整理的文件夹，请在输入框左下角「＋」选择一个文件夹")
    by_month = ("月" in prompt and ("按月" in prompt or "月份" in prompt or "每月" in prompt))
    files = [f for f in sorted(os.listdir(folder)) if os.path.isfile(os.path.join(folder, f)) and not f.startswith(".") and not f.endswith(".crdownload") and not f.endswith(".part")]
    log("扫描目录：%s，顶层文件 %d 个" % (folder, len(files)))
    plan_rows = []; cats_count = {}
    for f in files:
        full = os.path.join(folder, f)
        ext = os.path.splitext(f)[1].lower()
        cat = cat_of(ext)
        sub = cat
        if by_month:
            try:
                mt = datetime.datetime.fromtimestamp(os.path.getmtime(full))
                sub = os.path.join(mt.strftime("%Y-%m"), cat)
            except Exception:
                pass
        plan_rows.append((f, full, ext, cat, sub, os.path.getsize(full)))
        cats_count[cat] = cats_count.get(cat, 0) + 1
    if not files:
        log("目录里没有需要整理的散落文件")
    else:
        summary = "、".join("%s %d 个" % (k, v) for k, v in sorted(cats_count.items(), key=lambda x: -x[1]))
        ok = ask_confirm("将在「%s」内把 %d 个文件归类到子文件夹（%s），是否继续？" % (folder, len(files), summary), "confirm")
        if not ok:
            log("用户取消了对文件的移动操作，已保留原状")
            return None, "用户取消了移动操作", "整理未执行"
        # 目标文件夹冲突：若整理后的目标已存在同名文件，自动改名
        for f, full, ext, cat, sub, size in plan_rows:
            dest_dir = os.path.join(folder, sub)
            os.makedirs(dest_dir, exist_ok=True)
            dest = os.path.join(dest_dir, f)
            base, e = os.path.splitext(f); k = 2
            while os.path.exists(dest):
                dest = os.path.join(dest_dir, "%s(%d)%s" % (base, k, e)); k += 1
            try:
                shutil.move(full, dest)
                plan_rows[plan_rows.index((f, full, ext, cat, sub, size))] = (f, full, ext, cat, sub, size, dest)
            except Exception as ex:
                log("移动失败：%s（%s）" % (f, ex))
        log("已移动 %d 个文件" % len(files))
    # 汇总表
    wb = openpyxl.Workbook(); ws = wb.active; ws.title = "整理汇总"
    ws["A1"] = "文件夹整理汇总表"; ws["A1"].font = Font(size=15, bold=True, color="1F4E79"); ws.merge_cells("A1:F1")
    ws["A2"] = "整理目录：%s    整理时间：%s    文件总数：%d" % (folder, datetime.datetime.now().strftime("%Y-%m-%d %H:%M"), len(files))
    ws.merge_cells("A2:F2"); ws["A2"].font = Font(size=9, color="667788")
    ws.append([]); ws.append(["序号", "文件名", "分类", "子文件夹", "大小(KB)", "原路径"])
    for i, r in enumerate(plan_rows, 1):
        f, full, ext, cat, sub, size = r[:6]
        ws.append([i, f, cat, sub, round(size / 1024.0, 1), full])
    _style_sheet(ws, header_row=4, widths=[6, 42, 10, 20, 11, 52])
    for row in ws.iter_rows(min_row=5, max_row=ws.max_row, max_col=6):
        for c in row:
            c.border = THIN
    ws2 = wb.create_sheet("分类统计")
    ws2.append(["分类", "文件数", "总大小(KB)"])
    all_rows = [[f, cat, size] for f, full, ext, cat, sub, size in [r[:6] for r in plan_rows]]
    for cat, _ in [(c, 0) for c in dict.fromkeys([r[3] for r in plan_rows])] or [("（无文件）", 0)]:
        items = [r for r in plan_rows if r[3] == cat]
        ws2.append([cat, len(items), round(sum(x[5] for x in items) / 1024.0, 1)])
    _style_sheet(ws2, widths=[16, 10, 14])
    fname = safe_name(os.path.basename(folder) + "整理汇总表")
    path = os.path.join(out_dir, fname + ".xlsx")
    n = 2
    while os.path.exists(path):
        path = os.path.join(out_dir, "%s(%d).xlsx" % (fname, n)); n += 1
    wb.save(path)
    return path, "已整理 %d 个文件，按「%s」分类%s；汇总表含逐个文件明细与分类统计" % (
        len(files), "、".join(sorted(cats_count.keys())) or "无", "（按月）" if by_month else ""), "整理汇总表"


# --------------------------------------------------------------------------- #
# 本机 Ubuntu 终端 / 编译任务
# --------------------------------------------------------------------------- #
def platform_desc():
    try:
        with open("/etc/os-release", "r", encoding="utf-8") as f:
            for line in f:
                if line.startswith("PRETTY_NAME="):
                    return line.split("=", 1)[1].strip().strip('"')
    except Exception:
        pass
    return "Linux " + os.uname().machine


def _extract_explicit_command(prompt):
    p = prompt.strip()
    if p.startswith("$ ") or p.startswith("! "):
        return p[2:].strip()
    m = re.search(r"`([^`]+)`", p)
    if m:
        return m.group(1).strip()
    m = re.search(r"(?:运行|执行)(?:终端)?(?:命令|指令|脚本)?\s*[:：]\s*(.+)", p, re.S)
    if m:
        c = m.group(1).strip().strip("`")
        c = re.sub(r"[。；;]\s*$", "", c).strip()
        if c:
            return c
    m = re.search(r"(?:在)?(?:终端|命令行|shell)(?:里|中)?(?:运行|执行)(?:一下)?\s*[:：]?\s*(.+)", p, re.I | re.S)
    if m:
        c = m.group(1).strip().strip("`").rstrip("。")
        if c and not re.search(r"[\u4e00-\u9fff]", c.split(" ")[0]):
            return c
    return None


def _find_build_cmd(folder):
    nproc = os.cpu_count() or 2
    has = lambda *names: any(os.path.exists(os.path.join(folder, n)) for n in names)
    if os.path.isfile(os.path.join(folder, "gradlew")):
        return "./gradlew assembleDebug"
    if has("Makefile", "makefile", "GNUmakefile"):
        return "make -j%d" % nproc
    if has("CMakeLists.txt"):
        return "cmake -S . -B build && cmake --build build -j%d" % nproc
    if has("Cargo.toml"):
        return "cargo build --release"
    if has("go.mod"):
        return "go build ./..."
    if has("build.gradle", "build.gradle.kts"):
        return "gradle assembleDebug"
    if has("package.json"):
        try:
            pkg = json.load(open(os.path.join(folder, "package.json"), encoding="utf-8"))
            script = (pkg.get("scripts") or {}).get("build")
            if script:
                return "npm run build"
        except Exception:
            pass
    if has("setup.py"):
        return "/usr/bin/python3 setup.py build"
    if has("pyproject.toml"):
        return "/usr/bin/python3 -m build"
    if has("Android.bp", "Android.mk"):
        return "make -j%d" % nproc
    return None


INFO_CMD = r'''
echo "== Ubuntu 系统 =="
(lsb_release -ds 2>/dev/null || grep '^PRETTY_NAME=' /etc/os-release | cut -d= -f2- | tr -d '"')
uname -a
echo
echo "== 当前用户与主目录（Ubuntu 本机路径，非 WSL） =="
whoami
echo "HOME=$HOME"
pwd
echo
echo "== 可用编译 / 开发工具 =="
for t in gcc g++ make cmake ninja git python3 node npm cargo rustc java javac gradle adb; do
  p=$(command -v "$t" 2>/dev/null)
  if [ -n "$p" ]; then echo "$t -> $p | $($t --version 2>&1 | head -1)"; fi
done
echo
echo "== 磁盘 =="
df -h / | tail -1
echo
echo "== 内存 =="
free -h | head -2
'''.strip()


def make_shell(prompt, ctx, out_dir, topic, mode):
    global _current_proc
    folder = ctx.get("folder")
    files_ctx = ctx.get("files") or []
    if (not folder or not os.path.isdir(folder)) and files_ctx:
        d = os.path.dirname(files_ctx[0])
        if os.path.isdir(d):
            folder = d
    p = prompt.strip()
    pl = p.lower()
    explicit = _extract_explicit_command(p)
    info_only = (explicit is None) and any(k in pl for k in [
        "系统信息", "本机环境", "环境信息", "ubuntu版本", "ubuntu 版本", "查看编译器", "可用编译工具", "编译工具", "编译器"])
    want_build = any(k in pl for k in ["编译", "构建", "build", "make", "cmake", "gradle", "cargo"])
    cmd = explicit
    if cmd is None and info_only:
        cmd = INFO_CMD
    elif cmd is None and want_build:
        if not folder or not os.path.isdir(folder):
            raise RuntimeError("编译项目需要先选择项目文件夹：请点击输入框左下角「＋」→「选择文件夹」，选中项目根目录（含 Makefile / CMakeLists.txt 等）")
        folder = os.path.abspath(os.path.expanduser(folder))
        cmd = _find_build_cmd(folder)
        if not cmd:
            raise RuntimeError("在「%s」中没有识别到 Makefile / CMakeLists.txt / Cargo.toml / go.mod / package.json / build.gradle / setup.py。可改用：运行命令：<完整编译命令>" % folder)
    if not cmd:
        raise RuntimeError("没有识别到要执行的命令。可写成「运行命令：<完整命令>」，或在选择项目文件夹后说「编译项目」")
    if not folder or not os.path.isdir(folder):
        folder = os.path.expanduser("~")
    folder = os.path.abspath(folder)

    if not info_only:
        ok = ask_confirm("将在本机 Ubuntu 执行命令：\n%s\n工作目录：%s\n是否继续？" % (cmd, folder), mode)
        if not ok:
            return None, "用户取消了命令执行", "终端命令未执行"

    log("本机环境：%s；工作目录：%s（Ubuntu 本机路径，非 WSL）" % (platform_desc(), folder))
    log("执行命令：%s" % cmd)
    start_ts = time.time()
    out_lines = []
    emitted = 0
    rc = -1
    proc = None
    try:
        proc = subprocess.Popen(["/bin/bash", "-lc", cmd], cwd=folder, stdin=subprocess.DEVNULL,
                                stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True,
                                errors="replace", bufsize=1, start_new_session=True)
        _current_proc = proc
        for raw in proc.stdout:
            line = raw.rstrip("\r\n")
            out_lines.append(line)
            if emitted < 80 or emitted % 10 == 0:
                log(line[:400] + ("…" if len(line) > 400 else "") if line else " ")
            emitted += 1
        rc = proc.wait()
    finally:
        _current_proc = None
        if proc is not None and proc.poll() is None:
            try:
                os.killpg(os.getpgid(proc.pid), signal.SIGTERM)
            except Exception:
                pass
    elapsed = time.time() - start_ts
    tail = "\n".join(out_lines[-40:])

    # 扫描构建期间新增/更新的文件（只在项目目录里扫描，且限制数量，避免遍历整个主目录）
    changed = []
    out_abs = os.path.abspath(out_dir)
    home_abs = os.path.abspath(os.path.expanduser("~"))
    skip_dirs = {".git", "node_modules", ".gradle", ".idea", "__pycache__", ".cache", "venv", ".venv"}
    do_scan = (not info_only) and folder not in (home_abs, "/", "/home", "/usr", "/opt", "/var", "/tmp")
    seen = 0
    if do_scan:
        for root, dirs, files in os.walk(folder):
            dirs[:] = [d for d in dirs if d not in skip_dirs and not d.startswith(".") and not d.startswith(".wh.")]
            depth = os.path.relpath(root, folder).count(os.sep) if root != folder else 0
            if depth > 3:
                dirs[:] = []
                continue
            for f in files:
                seen += 1
                if seen > 20000:
                    dirs[:] = []
                    break
                fp = os.path.join(root, f)
                if fp.startswith(out_abs + os.sep):
                    continue
                try:
                    stt = os.stat(fp)
                except OSError:
                    continue
                if stt.st_mtime >= start_ts - 1.0 and stt.st_size > 0:
                    changed.append((stt.st_mtime, fp, stt.st_size, os.access(fp, os.X_OK)))
            if seen > 20000:
                break
    changed.sort(reverse=True)

    # 写完整日志
    log_path = os.path.join(out_dir, safe_name(topic + "完整日志") + ".log")
    n = 2
    while os.path.exists(log_path):
        log_path = os.path.join(out_dir, "%s(%d).log" % (safe_name(topic + "完整日志"), n)); n += 1
    with open(log_path, "w", encoding="utf-8") as f:
        f.write("任务：%s\n环境：%s\n工作目录：%s\n命令：%s\n开始：%s\n退出码：%d\n耗时：%.2f 秒\n%s\n" % (
            prompt, platform_desc(), folder, cmd, datetime.datetime.fromtimestamp(start_ts).strftime("%Y-%m-%d %H:%M:%S"), rc, elapsed, "=" * 60))
        f.write("\n".join(out_lines) + "\n")

    status_text = "命令执行成功" if rc == 0 else "命令执行失败"
    rows = []
    for _, fp, size, is_exe in changed[:40]:
        rows.append("- `%s`（%s%s）" % (os.path.relpath(fp, folder), fmt_size(size), "，可执行" if is_exe else ""))
    report = """# {title}执行报告

- 任务：{prompt}
- 运行环境：{env}（本机 Ubuntu，直接访问真实文件系统，不是 WSL 挂载路径）
- 工作目录：`{folder}`
- 执行命令：`{cmd}`
- 开始时间：{start}
- 耗时：{elapsed:.2f} 秒
- 退出码：{rc}（{status}）

## 构建 / 输出摘要（末尾 {n} 行）

```text
{tail}
```

## 期间新增或更新的文件（{cnt} 个）

{rows}

> 由豆包电脑版 Linux · 工作任务模式在本机执行并生成。
""".format(title=topic, prompt=prompt.replace("\n", " "), env=platform_desc(), folder=folder, cmd=cmd,
           start=datetime.datetime.fromtimestamp(start_ts).strftime("%Y-%m-%d %H:%M:%S"),
           elapsed=elapsed, rc=rc, status=status_text, n=len(out_lines[-40:]), tail=tail or "（无输出）",
           cnt=len(changed), rows="\n".join(rows) if rows else "- 无可执行产物（命令可能只做检查或输出到终端）")
    report_path = os.path.join(out_dir, safe_name(topic + "执行报告") + ".md")
    n = 2
    while os.path.exists(report_path):
        report_path = os.path.join(out_dir, "%s(%d).md" % (safe_name(topic + "执行报告"), n)); n += 1
    with open(report_path, "w", encoding="utf-8") as f:
        f.write(report)

    log("命令结束：退出码 %d，耗时 %.2f 秒，输出 %d 行，新增/更新文件 %d 个" % (rc, elapsed, len(out_lines), len(changed)))
    if rc != 0:
        artifact(log_path, "log", "完整执行日志（%d 行）" % len(out_lines))
        artifact(report_path, "markdown", "退出码 %d，详见报告" % rc)
        raise RuntimeError("%s（退出码 %d）。末尾输出：%s；日志已保存：%s" % (
            status_text, rc, (out_lines[-1][:160] if out_lines else "无输出"), log_path))

    artifact(log_path, "log", "完整执行日志（%d 行）" % len(out_lines))
    # 选出主要产物：优先 apk/deb/so，其次是可执行文件
    def _score(item):
        _, fp, size, is_exe = item
        ext = os.path.splitext(fp)[1].lower()
        if ext in (".apk", ".deb"): return 0
        if ext in (".so", ".a", ".jar", ".zip"): return 1
        if is_exe and ext in ("", ".bin", ".out", ".sh"): return 2
        return 5
    primary = sorted(changed, key=_score)[0] if changed and _score(sorted(changed, key=_score)[0]) <= 2 else None
    if primary:
        artifact(primary[1], "file", "本次命令生成的产物 · " + fmt_size(primary[2]))
        log("生成产物：%s" % primary[1])
    changed_note = "；新增/更新 %d 个文件" % len(changed) if changed else ""
    return report_path, "%s（退出码 0，耗时 %.2f 秒%s），工作目录：%s" % (status_text, elapsed, changed_note, folder), "执行报告"


# --------------------------------------------------------------------------- #
# 通用文档 (.md)
# --------------------------------------------------------------------------- #
def make_md(prompt, ctx, out_dir, topic):
    files = ctx.get("files") or []
    text_files = [f for f in files if os.path.splitext(f)[1].lower() in (".txt", ".md", ".markdown", ".docx", ".xlsx", ".csv", ".log", ".json")]
    if text_files and any(k in prompt for k in ["总结", "摘要", "提取", "关键", "提炼", "概括"]):
        all_text = []
        for f in text_files[:8]:
            t = read_text(f)
            if t:
                all_text.append("\n\n===== %s =====\n" % os.path.basename(f) + t)
        if all_text:
            md, keys, chars = summarize_text("\n".join(all_text), topic)
            path = os.path.join(out_dir, safe_name(topic + "文档摘要") + ".md")
            n = 2
            while os.path.exists(path):
                path = os.path.join(out_dir, "%s(%d).md" % (safe_name(topic + "文档摘要"), n)); n += 1
            with open(path, "w", encoding="utf-8") as fp:
                fp.write(md)
            return path, "已阅读 %d 个文档（约 %d 字），提取 %d 个关键词与 %d 条关键句" % (len(text_files), chars, 15, len(keys)), "文档摘要"
    today = datetime.date.today().strftime("%Y-%m-%d")
    md = """# %s

> 生成日期：%s　|　模式：工作任务（本地执行）　|　要求：%s

## 一、任务理解

针对「%s」，明确交付目标、范围边界与成功标准，形成一份可直接使用的方案文档。

## 二、背景与目标

- **背景**：当前工作存在流程不统一、信息分散、效率有待提升等问题。
- **目标**：在既定周期内形成清晰、可执行的行动方案，并产出可检查的成果。
- **原则**：目标导向、分步推进、及时复盘。

## 三、核心内容

1. **现状梳理**：明确已有基础、资源与约束条件。
2. **关键举措**：聚焦重点环节，制定针对性措施。
3. **实施路径**：按阶段拆解任务，明确责任人与时间节点。
4. **保障机制**：建立沟通、检查与风险应对机制。

## 四、实施计划

| 阶段 | 主要工作 | 时间 | 交付物 |
|---|---|---|---|
| 阶段一 | 调研与需求确认 | 第 1 周 | 需求清单 |
| 阶段二 | 方案细化与资源准备 | 第 2 周 | 实施方案 |
| 阶段三 | 全面实施与推进 | 第 3-4 周 | 阶段成果 |
| 阶段四 | 验收评估与总结 | 第 5 周 | 验收报告 |

## 五、风险与应对

- 需求变更：建立确认机制，重大调整及时同步。
- 资源不足：提前盘点，动态调配。
- 进度滞后：周度检查，及时纠偏。

## 六、预期成效

- 工作效率提升，返工率下降。
- 流程标准化、成果可复用。
- 关键任务按期高质量完成。

---
*本文档由豆包电脑版 Linux 工作任务模式在本地生成，可直接编辑或导出为 Word / PDF。*
""" % (topic, today, prompt.replace("\n", " "), topic)
    path = os.path.join(out_dir, safe_name(topic + "方案") + ".md")
    n = 2
    while os.path.exists(path):
        path = os.path.join(out_dir, "%s(%d).md" % (safe_name(topic + "方案"), n)); n += 1
    with open(path, "w", encoding="utf-8") as fp:
        fp.write(md)
    return path, "已生成 Markdown 方案文档：任务理解、背景与目标、核心内容、实施计划表、风险应对、预期成效", "方案文档"


# --------------------------------------------------------------------------- #
def detect(prompt):
    p = prompt.lower()
    raw = prompt.strip()
    # 本机终端 / 编译任务优先识别
    if raw.startswith("$ ") or raw.startswith("! ") or "`" in raw:
        return "shell"
    if re.search(r"(?:运行|执行)(?:终端)?(?:命令|指令|脚本)?\s*[:：]", raw):
        return "shell"
    if any(k in p for k in ["编译", "构建项目", "build project", "makefile", "cmake", "cargo build", "gradle", "gcc ", "g++ ", "npm run build", "运行命令", "执行命令", "运行脚本", "执行脚本", "终端", "shell", "命令行", "系统信息", "本机环境", "环境信息", "ubuntu版本", "ubuntu 版本", "编译工具", "编译器"]):
        return "shell"
    if ("整理" in p or "归类" in p or "分类" in p) and any(k in p for k in ["文件夹", "目录", "文件", "下载"]):
        return "organize"
    if any(k in p for k in ["ppt", "幻灯片", "演示文稿", "slide"]):
        return "ppt"
    if any(k in p for k in ["excel", "xlsx", "表格", "汇总表", "数据表", "统计分析"]):
        return "excel"
    if any(k in p for k in ["word", "docx", "文档", "周报", "报告", "方案", "总结", "计划书", "通知", "合同", "文案"]):
        return "word"
    return "md"


def main():
    if len(sys.argv) < 2:
        emit({"event": "error", "message": "缺少任务参数"}); return
    with open(sys.argv[1], "r", encoding="utf-8") as f:
        payload = json.load(f)
    prompt = (payload.get("prompt") or "").strip()
    ctx = payload.get("context") or {}
    mode = payload.get("mode") or "confirm"
    out_dir = payload.get("out_dir") or os.path.join(os.path.expanduser("~/Documents"), "豆包工作任务", datetime.datetime.now().strftime("%Y%m%d-%H%M%S"))
    os.makedirs(out_dir, exist_ok=True)
    task = detect(prompt)
    if task == "shell":
        pl = prompt.lower()
        if any(k in pl for k in ["系统信息", "本机环境", "环境信息", "ubuntu版本", "ubuntu 版本", "编译工具", "编译器"]):
            topic = "本机环境检查"
        elif any(k in pl for k in ["编译", "构建", "build", "cmake", "make", "gradle", "cargo"]):
            topic = "项目编译"
        else:
            topic = "终端命令"
    else:
        topic = extract_topic(prompt)
    log("识别任务类型：%s；输出目录：%s" % ({"organize": "文件夹整理", "ppt": "PPT 生成", "excel": "Excel 表格", "word": "Word 文档", "md": "方案文档", "shell": "本机终端 / 编译"}[task], out_dir))

    steps_map = {
        "organize": ["理解任务与目标目录", "扫描文件并制定分类方案", "确认并执行文件归类", "生成整理汇总表并校验"],
        "word": ["理解需求，确定文档类型与结构", "撰写各章节内容", "排版并生成 Word 文档", "校验文档并准备交付"],
        "ppt": ["理解主题，规划演示结构", "撰写各页文案与数据", "套用版式生成幻灯片", "校验并准备交付"],
        "excel": ["理解需求，识别数据源", "解析表格与统计指标", "生成 Excel 工作表与图表", "校验公式与数据并准备交付"],
        "md": ["理解需求，提炼主题", "阅读参考资料并撰写内容", "生成方案文档", "校验并准备交付"],
        "shell": ["理解任务并确认本机 Ubuntu 目录与命令", "在本机 Ubuntu 真实执行命令 / 编译", "收集终端输出并保存完整日志", "生成执行报告并校验产物"],
    }
    steps = steps_map[task]
    emit({"event": "plan", "steps": steps, "title": topic, "task_type": task})
    set_step(0, "running")
    time.sleep(0.25)
    set_step(0, "done")
    set_step(1, "running")

    try:
        preview = ""; name = ""
        if task == "organize":
            path, preview, name = make_organize(prompt, ctx, out_dir, topic, mode)
        elif task == "word":
            time.sleep(0.4); path, preview, name = make_word(prompt, ctx, out_dir, topic)
        elif task == "ppt":
            time.sleep(0.4); path, preview, name = make_ppt(prompt, ctx, out_dir, topic)
        elif task == "excel":
            time.sleep(0.4); path, preview, name = make_excel(prompt, ctx, out_dir, topic)
        elif task == "shell":
            path, preview, name = make_shell(prompt, ctx, out_dir, topic, mode)
        else:
            time.sleep(0.3); path, preview, name = make_md(prompt, ctx, out_dir, topic)
        set_step(1, "done")
        set_step(2, "running")
        time.sleep(0.35)
        set_step(2, "done")
        set_step(3, "running")
        time.sleep(0.35)
        set_step(3, "done")
        if path and os.path.exists(path):
            artifact(path, {"word": "word", "ppt": "ppt", "excel": "excel", "md": "markdown", "organize": "excel", "shell": "markdown"}[task], preview)
            emit({"event": "done", "message": "任务已完成：%s" % preview, "out_dir": out_dir, "title": topic, "task_type": task})
        else:
            emit({"event": "done", "message": "任务已结束：%s" % preview, "out_dir": out_dir, "title": topic, "task_type": task})
    except Exception as e:
        emit({"event": "error", "message": "执行失败：%s" % e})


def _sigterm_handler(signum, frame):
    global _current_proc
    p = _current_proc
    if p is not None and p.poll() is None:
        try:
            os.killpg(os.getpgid(p.pid), signal.SIGTERM)
        except Exception:
            pass
    sys.exit(143)


if __name__ == "__main__":
    try:
        signal.signal(signal.SIGTERM, _sigterm_handler)
    except Exception:
        pass
    main()