package com.deepseek.harness

import android.app.Activity
import android.app.AlertDialog
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.content.res.Configuration
import android.graphics.Color
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.provider.MediaStore
import android.text.InputType
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.view.WindowManager
import android.widget.*
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.net.HttpURLConnection
import java.net.URL
import java.net.URLEncoder
import java.util.UUID
import kotlin.concurrent.thread

class MainActivity : Activity() {
    companion object {
        const val PREFS = "dsh_native_prefs"; const val VERSION = "6.2.0"; const val TOKEN_LIMIT = 1_000_000L
        val MODELS = listOf("deepseek-chat" to "DeepSeek V4.1 通用对话", "deepseek-reasoner" to "DeepSeek V4.1 深度思考", "deepseek-v4-1-flash-261017" to "DeepSeek V4.1 Flash")
        val NAV = listOf("插件" to "✦", "自动化任务" to "◷", "上下文洞察" to "▤", "技能中枢" to "✧", "记忆系统" to "◎", "更多" to "⋯")
        val SKILLS = listOf("联网搜索" to "检索实时网页信息并汇总来源", "文件读写" to "读取与生成工作区文件", "代码执行" to "运行代码片段与命令", "长期记忆" to "跨会话记住用户偏好与项目上下文", "定时自动化" to "按计划触发任务并通知", "插件市场" to "从 cordis.run 搜索与安装插件", "多模型协作" to "Fusion 节点派发与额度路由")
    }
    data class Msg(val role: String, var content: String, var reasoning: String = "", var errorCode: String = "", var errorMsg: String = "", var ts: Long = System.currentTimeMillis(), var like: Int = 0)
    data class Session(val id: String, var title: String, var workspace: String, val msgs: MutableList<Msg> = mutableListOf(), var updated: Long = System.currentTimeMillis())
    data class PluginItem(val name: String, val desc: String, val author: String, val stars: Int, val pkg: String)

    private var dark = false; private var accent = Color.parseColor("#4D6BFE"); private var soft = Color.parseColor("#E4E9FF")
    private var bg = Color.parseColor("#F6F7FB"); private var card = Color.WHITE; private var text = Color.parseColor("#181A20"); private var muted = Color.parseColor("#6C7280"); private var stroke = Color.parseColor("#E4E7EF")
    private var page = 0 // 0 对话/会话, 1 插件, 2 自动化, 3 上下文洞察, 4 技能, 5 记忆, 6 更多, 7 设置
    private var chatTab = 0 // 0 对话 1 轨迹
    private var drawerOpen = false; private var sending = false; private var modelIdx = 0
    private var sessions = ArrayList<Session>(); private var currentId = ""; private var memories = ArrayList<String>(); private var skills = HashSet<String>()
    private var autos = ArrayList<String>() // JSON strings
    private var plugins = ArrayList<PluginItem>(); private var pluginLoading = false; private var pluginQuery = ""; private var pluginErr = ""
    private var expanded = HashSet<String>()
    private var root: FrameLayout? = null; private var scroll: ScrollView? = null; private var inputBox: EditText? = null
    private var fReg: Typeface? = null; private var fBold: Typeface? = null
    private val handler = Handler(Looper.getMainLooper())

    override fun onCreate(b: Bundle?) {
        super.onCreate(b)
        fReg = runCatching { Typeface.createFromAsset(assets, "fonts/SourceHanSansCN-Regular.otf") }.getOrNull()
        fBold = runCatching { Typeface.createFromAsset(assets, "fonts/SourceHanSansCN-Bold.otf") }.getOrNull()
        val p = getSharedPreferences(PREFS, MODE_PRIVATE)
        dark = when (p.getString("theme", "system")) { "dark" -> true; "light" -> false; else -> (resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK) == Configuration.UI_MODE_NIGHT_YES }
        modelIdx = p.getInt("model", 0).coerceIn(0, MODELS.lastIndex)
        runCatching { skills = HashSet(p.getStringSet("skills", SKILLS.map { it.first }.toSet()) ?: emptySet()) }
        loadAll(); applyColors(); root = FrameLayout(this).apply { setBackgroundColor(bg) }; setContentView(root); render()
    }
    private fun cur(): Session = sessions.firstOrNull { it.id == currentId } ?: Session(UUID.randomUUID().toString(), "新会话", "联想").also { sessions.add(0, it); currentId = it.id; saveAll() }
    private fun applyColors() {
        val p = getSharedPreferences(PREFS, MODE_PRIVATE); val dyn = p.getBoolean("dynamic", true) && Build.VERSION.SDK_INT >= 31
        if (dyn) { accent = runCatching { getColor(android.R.color.system_accent1_500) }.getOrDefault(Color.parseColor("#4D6BFE")); soft = runCatching { getColor(android.R.color.system_accent1_100) }.getOrDefault(Color.parseColor("#E4E9FF")) } else { accent = Color.parseColor(if (dark) "#A8B8FF" else "#4D6BFE"); soft = Color.parseColor(if (dark) "#252D4D" else "#E4E9FF") }
        if (dark) { bg = Color.parseColor("#101217"); card = Color.parseColor("#1B1E26"); text = Color.parseColor("#F1F3F8"); muted = Color.parseColor("#9AA1B0"); stroke = Color.parseColor("#2C313E") } else { bg = Color.parseColor("#F6F7FB"); card = Color.WHITE; text = Color.parseColor("#181A20"); muted = Color.parseColor("#6C7280"); stroke = Color.parseColor("#E4E7EF") }
    }
    private fun dp(v: Int) = (v * resources.displayMetrics.density + .5f).toInt()
    private fun round(c: Int, r: Int, sc: Int? = null): GradientDrawable { val g = GradientDrawable(); g.cornerRadius = dp(r).toFloat(); g.setColor(c); if (sc != null) g.setStroke(dp(1), sc); return g }
    private fun tv(s: String, sz: Float = 14f, bold: Boolean = false, c: Int = text): TextView { val v = TextView(this); v.text = s; v.textSize = sz; v.setTextColor(c); v.setLineSpacing(0f, 1.15f); val f = if (bold) fBold else fReg; if (f != null) v.typeface = f; return v }
    private fun cardView(pad: Int = 16): LinearLayout { val l = LinearLayout(this); l.orientation = LinearLayout.VERTICAL; l.setPadding(dp(pad), dp(pad), dp(pad), dp(pad)); l.background = round(card, 22, stroke); return l }
    private fun pill(s: String, sel: Boolean, fn: () -> Unit): TextView { val v = tv(s, 12f, true, if (sel) accent else muted); v.gravity = Gravity.CENTER; v.setPadding(dp(11), dp(7), dp(11), dp(7)); v.background = round(if (sel) soft else card, 100, if (sel) soft else stroke); v.setOnClickListener { fn() }; return v }
    private fun btn(s: String, primary: Boolean, fn: () -> Unit): TextView { val v = tv(s, 14f, true, if (primary) Color.WHITE else text); v.gravity = Gravity.CENTER; v.setPadding(dp(14), dp(12), dp(14), dp(12)); v.background = round(if (primary) accent else card, 16, if (primary) accent else stroke); v.setOnClickListener { fn() }; return v }
    private fun edit(hint: String, value: String = "", multi: Boolean = false): EditText {
        val e = EditText(this)
        e.hint = hint; e.setText(value); e.textSize = 13.5f
        if (fReg != null) { e.typeface = fReg }
        e.setTextColor(text); e.setHintTextColor(muted)
        e.setBackground(round(card, 14, stroke)); e.setPadding(dp(12), dp(10), dp(12), dp(10))
        if (multi) { e.inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_MULTI_LINE; e.minLines = 3; e.gravity = Gravity.TOP }
        return e
    }

    // ---------- persistence ----------
    private fun saveAll() {
        val p = getSharedPreferences(PREFS, MODE_PRIVATE)
        val arr = JSONArray(); sessions.forEach { s -> val o = JSONObject().put("id", s.id).put("title", s.title).put("workspace", s.workspace).put("updated", s.updated); val ms = JSONArray(); s.msgs.forEach { m -> ms.put(JSONObject().put("role", m.role).put("content", m.content).put("reasoning", m.reasoning).put("errorCode", m.errorCode).put("errorMsg", m.errorMsg).put("ts", m.ts).put("like", m.like)) }; o.put("msgs", ms); arr.put(o) }
        val mm = JSONArray(); memories.forEach { mm.put(it) }; val aa = JSONArray(); autos.forEach { aa.put(it) }
        p.edit().putString("sessions", arr.toString()).putString("current", currentId).putString("memories", mm.toString()).putString("autos", aa.toString()).apply()
    }
    private fun loadAll() {
        val p = getSharedPreferences(PREFS, MODE_PRIVATE)
        runCatching { val a = JSONArray(p.getString("sessions", "[]")); for (i in 0 until a.length()) { val o = a.getJSONObject(i); val s = Session(o.optString("id", UUID.randomUUID().toString()), o.optString("title", "新会话"), o.optString("workspace", "联想")); s.updated = o.optLong("updated", System.currentTimeMillis()); val ms = o.optJSONArray("msgs") ?: JSONArray(); for (j in 0 until ms.length()) { val m = ms.getJSONObject(j); s.msgs.add(Msg(m.optString("role"), m.optString("content"), m.optString("reasoning"), m.optString("errorCode"), m.optString("errorMsg"), m.optLong("ts", System.currentTimeMillis()), m.optInt("like", 0))) }; sessions.add(s) } }
        runCatching { val m = JSONArray(p.getString("memories", "[]")); for (i in 0 until m.length()) memories.add(m.getString(i)) }
        runCatching { val a = JSONArray(p.getString("autos", "[]")); for (i in 0 until a.length()) autos.add(a.getString(i)) }
        currentId = p.getString("current", "") ?: ""
        if (sessions.none { it.id == currentId }) { if (sessions.isEmpty()) { val s = Session(UUID.randomUUID().toString(), "新会话", "联想"); sessions.add(s); currentId = s.id } else currentId = sessions[0].id }
    }
    private fun newSession(ws: String = "联想"): Session { val s = Session(UUID.randomUUID().toString(), "新会话", ws); sessions.add(0, s); currentId = s.id; saveAll(); return s }
    private fun addMsg(s: Session, m: Msg) { s.msgs.add(m); s.updated = System.currentTimeMillis(); saveAll() }
    private fun estTokens(s: String): Long { if (s.isBlank()) return 0; var zh = 0; var other = 0; for (c in s) { if (c.code > 0x2E80) zh++ else other++ }; return (zh * 0.62 + other / 3.6).toLong().coerceAtLeast(1) }
    private fun sessionTokens(s: Session): Long = s.msgs.sumOf { estTokens(it.content) + estTokens(it.reasoning) }

    // ---------- render ----------
    private fun render() {
        val r = root ?: return; r.removeAllViews(); r.setBackgroundColor(bg)
        val main = LinearLayout(this); main.orientation = LinearLayout.VERTICAL; main.setBackgroundColor(bg)
        r.addView(main, FrameLayout.LayoutParams(-1, -1))
        main.addView(buildTop())
        val sv = ScrollView(this); sv.isFillViewport = true; scroll = sv
        val body = LinearLayout(this); body.orientation = LinearLayout.VERTICAL; body.setPadding(dp(14), dp(4), dp(14), dp(18)); body.setBackgroundColor(bg)
        sv.addView(body, ViewGroup.LayoutParams(-1, -2)); main.addView(sv, LinearLayout.LayoutParams(-1, 0, 1f))
        when (page) { 0 -> renderChat(body); 1 -> renderPlugins(body); 2 -> renderAutomations(body); 3 -> renderContext(body); 4 -> renderSkills(body); 5 -> renderMemory(body); 6 -> renderMore(body); 7 -> renderSettings(body) }
        if (page == 0 && !sending) main.addView(buildInputBar())
        if (drawerOpen) buildDrawer(r)
        if (page == 0) handler.post { sv.post { sv.fullScroll(View.FOCUS_DOWN) } }
    }
    private fun buildTop(): LinearLayout {
        val wrap = LinearLayout(this); wrap.orientation = LinearLayout.VERTICAL; wrap.setBackgroundColor(bg); wrap.setPadding(dp(10), dp(10), dp(10), dp(4))
        val top = LinearLayout(this); top.orientation = LinearLayout.HORIZONTAL; top.gravity = Gravity.CENTER_VERTICAL
        val ham = tv("☰", 21f, true, text).apply { gravity = Gravity.CENTER; setPadding(dp(8), dp(4), dp(8), dp(4)); setOnClickListener { drawerOpen = !drawerOpen; render() } }
        top.addView(ham, LinearLayout.LayoutParams(dp(40), dp(40)))
        val title = when (page) { 0 -> cur().title; 1 -> "插件"; 2 -> "自动化任务"; 3 -> "上下文洞察"; 4 -> "技能中枢"; 5 -> "记忆系统"; 6 -> "更多"; else -> "设置" }
        top.addView(tv(title, 16.5f, true).apply { maxLines = 1; ellipsize = android.text.TextUtils.TruncateAt.END }, LinearLayout.LayoutParams(0, -2, 1f).apply { leftMargin = dp(4) })
        if (page == 0) { val tk = sessionTokens(cur()); val pct = (tk * 100 / TOKEN_LIMIT).coerceIn(0, 100); top.addView(pill("上下文 ${if (tk > 1000) "%.1fk".format(tk / 1000f) else "$tk"} · $pct%", false) { page = 3; render() }, LinearLayout.LayoutParams(-2, -2).apply { rightMargin = dp(4) }) }
        val more = tv("⋮", 23f, true, text).apply { gravity = Gravity.CENTER; setPadding(dp(8), 0, dp(8), dp(6)); setOnClickListener { showOverflow(it) } }
        top.addView(more, LinearLayout.LayoutParams(dp(36), dp(40))); wrap.addView(top)
        if (page == 0) {
            val tabs = LinearLayout(this); tabs.orientation = LinearLayout.HORIZONTAL; tabs.setPadding(dp(6), dp(2), 0, dp(4))
            listOf("对话", "轨迹").forEachIndexed { i, s -> val t = tv(s, 13.5f, chatTab == i, if (chatTab == i) accent else muted).apply { setPadding(dp(6), dp(6), dp(6), dp(6)); setOnClickListener { chatTab = i; render() } }
                val col = LinearLayout(this); col.orientation = LinearLayout.VERTICAL; col.addView(t); val line = View(this); line.setBackgroundColor(if (chatTab == i) accent else Color.TRANSPARENT); col.addView(line, LinearLayout.LayoutParams(-1, dp(2))); tabs.addView(col, LinearLayout.LayoutParams(-2, -2).apply { rightMargin = dp(14) }) }
            wrap.addView(tabs)
            val div = View(this); div.setBackgroundColor(stroke); wrap.addView(div, LinearLayout.LayoutParams(-1, dp(1)))
        }
        return wrap
    }
    private fun buildInputBar(): LinearLayout {
        val outer = LinearLayout(this); outer.orientation = LinearLayout.VERTICAL; outer.setPadding(dp(10), dp(4), dp(10), dp(10)); outer.setBackgroundColor(bg)
        val box = LinearLayout(this); box.orientation = LinearLayout.VERTICAL; box.setPadding(dp(12), dp(8), dp(8), dp(8)); box.background = round(card, 24, stroke)
        val inp = EditText(this); inputBox = inp; inp.hint = "发消息或创建任务，/ 调用指令，@ 文件或对话"; inp.textSize = 14.5f; if (fReg != null) inp.typeface = fReg; inp.setTextColor(text); inp.setHintTextColor(muted); inp.background = null; inp.minLines = 1; inp.maxLines = 5; inp.setPadding(dp(4), dp(6), dp(4), dp(6))
        box.addView(inp, LinearLayout.LayoutParams(-1, -2))
        val row = LinearLayout(this); row.orientation = LinearLayout.HORIZONTAL; row.gravity = Gravity.CENTER_VERTICAL
        val plus = tv("＋", 18f, true, text).apply { gravity = Gravity.CENTER; background = round(soft, 100); setOnClickListener { showPlusMenu(it, inp) } }
        row.addView(plus, LinearLayout.LayoutParams(dp(36), dp(36)))
        row.addView(tv("⛨ 自动批准", 11f, false, muted).apply { setPadding(dp(8), 0, 0, 0) })
        val spacer = View(this); row.addView(spacer, LinearLayout.LayoutParams(0, 1, 1f))
        val mchip = tv("${MODELS[modelIdx].second} ▾", 11.5f, true, accent).apply { setPadding(dp(8), dp(6), dp(8), dp(6)); background = round(soft, 100); setOnClickListener { pickModel() } }
        row.addView(mchip, LinearLayout.LayoutParams(-2, -2).apply { rightMargin = dp(6) })
        val send = tv("↑", 20f, true, Color.WHITE).apply { gravity = Gravity.CENTER; background = round(accent, 100); setOnClickListener { val t = inp.text.toString(); if (t.isNotBlank()) { inp.setText(""); sendPrompt(t) } } }
        row.addView(send, LinearLayout.LayoutParams(dp(38), dp(38)))
        box.addView(row, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(4) }); outer.addView(box)
        return outer
    }
    private fun renderChat(body: LinearLayout) {
        val s = cur()
        if (chatTab == 1) { renderTrace(body, s); return }
        if (s.msgs.isEmpty()) {
            val w = cardView(22); w.gravity = Gravity.CENTER; w.setPadding(dp(20), dp(28), dp(20), dp(28))
            w.addView(tv("deepseek HARNESS", 20f, true, accent).apply { gravity = Gravity.CENTER }, LinearLayout.LayoutParams(-1, -2))
            w.addView(tv("有什么可以帮你？", 17f, true).apply { gravity = Gravity.CENTER; setPadding(0, dp(10), 0, 0) }, LinearLayout.LayoutParams(-1, -2))
            w.addView(tv("Android 原生客户端 · 流式对话 · 思考过程 · 会话/工作区 · 上下文洞察", 12f, false, muted).apply { gravity = Gravity.CENTER; setPadding(0, dp(6), 0, 0) }, LinearLayout.LayoutParams(-1, -2))
            body.addView(w, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(16) })
            val suggestions = listOf("解释一下这个项目的架构", "帮我排查编译错误并给出修复步骤", "把这段需求整理成开发计划")
            suggestions.forEach { q -> val c = cardView(14); c.background = round(card, 18, stroke); c.addView(tv("↗  $q", 13.5f, false, text)); c.setOnClickListener { sendPrompt(q) }; body.addView(c, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(8) }) }
            return
        }
        s.msgs.forEachIndexed { idx, m ->
            if (m.role == "user") {
                val bubble = tv(m.content, 14.5f, false, text).apply { setPadding(dp(14), dp(11), dp(14), dp(11)); background = round(soft, 20) }
                val row = LinearLayout(this); row.gravity = Gravity.END; row.addView(bubble, LinearLayout.LayoutParams(-2, -2).apply { if (m.content.length > 26) width = (resources.displayMetrics.widthPixels * 0.82f).toInt() })
                body.addView(row, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(12) })
                return@forEachIndexed
            }
            val col = LinearLayout(this); col.orientation = LinearLayout.VERTICAL; col.setPadding(dp(4), dp(8), dp(4), dp(4))
            if (m.reasoning.isNotBlank()) {
                val key = "${s.id}:${idx}"; val open = expanded.contains(key)
                val rc = LinearLayout(this); rc.orientation = LinearLayout.VERTICAL; rc.setPadding(dp(12), dp(10), dp(12), dp(10)); rc.background = round(card, 16, stroke)
                val head = LinearLayout(this); head.orientation = LinearLayout.HORIZONTAL; head.gravity = Gravity.CENTER_VERTICAL
                head.addView(tv("✦ 已完成分析 · ${estTokens(m.reasoning)} tokens", 12f, true, muted), LinearLayout.LayoutParams(0, -2, 1f)); head.addView(tv(if (open) "▴" else "▾", 13f, true, muted)); rc.addView(head)
                if (open) rc.addView(tv(m.reasoning, 12.5f, false, muted).apply { setPadding(0, dp(8), 0, 0) })
                rc.setOnClickListener { if (open) expanded.remove(key) else expanded.add(key); render() }; col.addView(rc, LinearLayout.LayoutParams(-1, -2).apply { bottomMargin = dp(8) })
            }
            if (m.content.isNotBlank()) {
                val c = cardView(14); c.background = round(card, 20, stroke)
                val t = tv(m.content, 14.5f, false, text); t.setTextIsSelectable(true); c.addView(t)
                if (sending && idx == s.msgs.lastIndex && m.content == "正在思考…") { c.addView(tv("生成中… 可点击右上角 ⋮ 查看会话选项", 11f, false, muted).apply { setPadding(0, dp(6), 0, 0) }) }
                col.addView(c, LinearLayout.LayoutParams(-1, -2))
            }
            if (m.errorCode.isNotEmpty() || m.errorMsg.isNotEmpty()) {
                val c = cardView(12); c.background = round(Color.parseColor(if (dark) "#3A1D20" else "#FFF1F1"), 14, Color.parseColor("#E5484D"))
                c.addView(tv("● 本轮运行失败  ${m.errorMsg}  ${m.errorCode}", 12.5f, true, Color.parseColor("#E5484D")))
                col.addView(c, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(4) })
            }
            if (m.content.isNotBlank() || m.errorCode.isNotEmpty()) {
                val tools = LinearLayout(this); tools.orientation = LinearLayout.HORIZONTAL; tools.gravity = Gravity.CENTER_VERTICAL; tools.setPadding(dp(2), dp(6), dp(2), 0)
                fun tool(sym: String, act: () -> Unit): TextView = tv(sym, 13f, false, muted).apply { setPadding(dp(9), dp(5), dp(9), dp(5)); setOnClickListener { act() } }
                tools.addView(tool("⧉ 复制") { copyText(m.content) })
                tools.addView(tool(if (m.like == 1) "👍" else "👍") { m.like = if (m.like == 1) 0 else 1; saveAll(); render() })
                tools.addView(tool(if (m.like == -1) "👎" else "👎") { m.like = if (m.like == -1) 0 else -1; saveAll(); render() })
                tools.addView(tool("↻ 重新生成") { regenerate() })
                tools.addView(tool("⤴ 分享") { shareText(m.content) })
                col.addView(tools)
            }
            body.addView(col, LinearLayout.LayoutParams(-1, -2))
        }
    }
    private fun renderTrace(body: LinearLayout, s: Session) {
        val c = cardView(); c.addView(tv("执行轨迹", 16f, true)); c.addView(tv("会话 ${s.id.take(8)} · 每轮的用户输入、分析、工具与输出会在此按时间线展示。", 12f, false, muted).apply { setPadding(0, dp(6), 0, 0) })
        body.addView(c)
        if (s.msgs.isEmpty()) { val e = cardView(); e.addView(tv("暂无轨迹记录，发送消息后生成。", 13f, false, muted)); body.addView(e, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) }) }
        s.msgs.forEachIndexed { i, m ->
            val c2 = cardView(12); c2.background = round(card, 16, stroke)
            val head = "STEP ${i + 1} · ${if (m.role == "user") "用户输入" else "模型响应"} · ${android.text.format.DateFormat.format("HH:mm:ss", m.ts)}"
            c2.addView(tv(head, 11f, true, accent))
            val preview = (if (m.role == "assistant") (if (m.reasoning.isNotBlank()) "分析：${m.reasoning.take(120)}…\n" else "") + m.content else m.content).ifBlank { m.errorMsg }
            c2.addView(tv(preview, 12.5f, false, if (m.errorCode.isNotEmpty()) Color.parseColor("#E5484D") else text).apply { setPadding(0, dp(5), 0, 0) })
            c2.addView(tv("tokens ≈ ${estTokens(m.content) + estTokens(m.reasoning)}", 10.5f, false, muted).apply { setPadding(0, dp(5), 0, 0) })
            body.addView(c2, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(8) })
        }
    }
    private fun renderPlugins(body: LinearLayout) {
        val c = cardView(); c.addView(tv("插件市场", 17f, true)); c.addView(tv("来自 cordis.run 社区市场（API v1）。搜索后展示名称、作者、星标与说明。", 12f, false, muted).apply { setPadding(0, dp(5), 0, 0) })
        val row = LinearLayout(this); row.orientation = LinearLayout.HORIZONTAL; row.gravity = Gravity.CENTER_VERTICAL
        val q = edit("搜索插件，如：记忆、浏览器", pluginQuery); row.addView(q, LinearLayout.LayoutParams(0, -2, 1f)); row.addView(btn("搜索", true) { pluginQuery = q.text.toString().trim(); fetchPlugins(); }, LinearLayout.LayoutParams(-2, -2).apply { leftMargin = dp(8) }); c.addView(row, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) })
        body.addView(c)
        if (pluginLoading) { val l = cardView(); l.addView(tv("正在从 cordis.run 加载插件…", 13f, false, muted)); body.addView(l, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) }) }
        if (pluginErr.isNotEmpty()) { val l = cardView(); l.addView(tv("加载失败：$pluginErr", 12.5f, false, Color.parseColor("#E5484D"))); body.addView(l, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) }) }
        plugins.forEach { p ->
            val item = cardView(14); val h = LinearLayout(this); h.orientation = LinearLayout.HORIZONTAL; h.gravity = Gravity.CENTER_VERTICAL
            h.addView(tv(p.name, 14.5f, true), LinearLayout.LayoutParams(0, -2, 1f)); h.addView(tv("★ ${p.stars}", 11.5f, true, accent)); item.addView(h)
            item.addView(tv(p.desc.ifBlank { "暂无描述" }, 12.5f, false, muted).apply { setPadding(0, dp(5), 0, 0) })
            item.addView(tv("${p.author.ifBlank { "未知作者" }} · ${p.pkg.ifBlank { "-" }}", 10.5f, false, muted).apply { setPadding(0, dp(5), 0, 0) })
            item.setOnClickListener { copyText("dsh plugin --profile web add ${p.pkg}"); toast("已复制安装命令：dsh plugin --profile web add ${p.pkg}") }
            body.addView(item, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(8) })
        }
        if (!pluginLoading && pluginErr.isEmpty() && plugins.isEmpty() && pluginQuery.isNotEmpty()) { val l = cardView(); l.addView(tv("没有找到相关插件", 13f, false, muted)); body.addView(l, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) }) }
        if (!pluginLoading && plugins.isEmpty() && pluginErr.isEmpty()) handler.post { fetchPlugins() }
    }
    private fun fetchPlugins() {
        if (pluginLoading) return; pluginLoading = true; pluginErr = ""; render()
        thread {
            val out = ArrayList<PluginItem>(); var err = ""
            try {
                val q = URLEncoder.encode(pluginQuery, "UTF-8"); val c = URL("https://cordis.run/api/v1/plugins?q=$q&platform=web&limit=30").openConnection() as HttpURLConnection; c.connectTimeout = 12000; c.readTimeout = 18000; c.setRequestProperty("Accept", "application/json"); c.setRequestProperty("User-Agent", "DeepSeekHarness-Android/$VERSION")
                val code = c.responseCode; val txt = (if (code in 200..299) c.inputStream else c.errorStream)?.bufferedReader()?.use { it.readText() } ?: ""
                if (code !in 200..299) err = "HTTP $code" else {
                    val o = JSONObject(txt); val arr = o.optJSONArray("plugins") ?: o.optJSONArray("items") ?: o.optJSONArray("data") ?: JSONArray()
                    for (i in 0 until arr.length()) { val it = arr.optJSONObject(i) ?: continue; val nm = it.optString("name", it.optString("title", it.optString("id", "插件"))); val ds = it.optString("description", it.optString("summary", "")); val au = it.optString("author", it.optString("owner", "")); var st = it.optInt("stars", it.optInt("stargazers_count", 0)); if (st == 0) st = it.optInt("starCount", 0); val pk = it.optString("package", it.optString("npm", it.optString("name", ""))); out.add(PluginItem(nm, ds.take(160), au, st, pk)) }
                }
            } catch (e: Throwable) { err = e.message ?: e.javaClass.simpleName }
            runOnUiThread { plugins = out; pluginErr = err; pluginLoading = false; render() }
        }
    }
    private fun renderAutomations(body: LinearLayout) {
        val c = cardView(); c.addView(tv("自动化任务", 17f, true)); c.addView(tv("创建周期性或一次性任务（本机保存提示词与计划），随时一键运行并进入新会话执行；桌面端可接管系统级调度。", 12f, false, muted).apply { setPadding(0, dp(5), 0, 0) })
        c.addView(btn("＋ 新建自动化任务", true) { addAutoDialog() }, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) }); body.addView(c)
        if (autos.isEmpty()) { val e = cardView(); e.addView(tv("暂无自动化任务", 13f, false, muted)); body.addView(e, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) }) }
        autos.forEachIndexed { i, js ->
            val o = runCatching { JSONObject(js) }.getOrElse { JSONObject() }; val item = cardView(14)
            val h = LinearLayout(this); h.orientation = Gravity.CENTER_VERTICAL.let { LinearLayout.HORIZONTAL }; h.gravity = Gravity.CENTER_VERTICAL
            h.addView(tv(o.optString("name", "任务"), 14.5f, true), LinearLayout.LayoutParams(0, -2, 1f))
            h.addView(tv(if (o.optBoolean("enabled", true)) "已启用" else "已停用", 11.5f, true, if (o.optBoolean("enabled", true)) accent else muted).apply { setPadding(dp(8), dp(6), dp(8), dp(6)); background = round(soft, 100); setOnClickListener { o.put("enabled", !o.optBoolean("enabled", true)); autos[i] = o.toString(); saveAll(); render() } })
            item.addView(h)
            item.addView(tv("计划：${o.optString("schedule", "手动")}", 12f, false, muted).apply { setPadding(0, dp(6), 0, 0) })
            item.addView(tv(o.optString("prompt", ""), 12.5f).apply { setPadding(0, dp(6), 0, 0) })
            val r = LinearLayout(this); r.orientation = LinearLayout.HORIZONTAL
            r.addView(btn("▶ 立即运行", true) { val s = newSession("自动化"); s.title = o.optString("name", "自动化任务"); page = 0; chatTab = 0; render(); sendPrompt(o.optString("prompt", "")) }, LinearLayout.LayoutParams(0, -2, 1f))
            r.addView(btn("删除", false) { autos.removeAt(i); saveAll(); render() }, LinearLayout.LayoutParams(0, -2, 1f).apply { leftMargin = dp(8) }); item.addView(r, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) })
            body.addView(item, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) })
        }
    }
    private fun addAutoDialog() {
        val col = LinearLayout(this); col.orientation = LinearLayout.VERTICAL; col.setPadding(dp(20), dp(8), dp(20), dp(4))
        val n = edit("任务名称，如：每日巡检"); val sch = edit("计划，如：每天 09:00 / 每周一 / 手动"); val pr = edit("要执行的提示词", "", true)
        col.addView(n); col.addView(sch, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(8) }); col.addView(pr, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(8) })
        AlertDialog.Builder(this).setTitle("新建自动化任务").setView(col).setPositiveButton("保存") { _, _ -> if (n.text.isNotBlank() && pr.text.isNotBlank()) { autos.add(JSONObject().put("name", n.text.toString()).put("schedule", sch.text.toString().ifBlank { "手动" }).put("prompt", pr.text.toString()).put("enabled", true).toString()); saveAll(); render() } }.setNegativeButton("取消", null).show()
    }
    private fun renderContext(body: LinearLayout) {
        val s = cur(); val total = sessionTokens(s); val pct = (total * 100.0 / TOKEN_LIMIT).coerceIn(0.0, 100.0)
        val c = cardView(); c.addView(tv("上下文洞察", 17f, true)); c.addView(tv("${if (total >= 10000) "%.1fk".format(total / 1000f) else "$total"} / 1.0M tokens", 25f, true).apply { setPadding(0, dp(12), 0, 0) }); c.addView(tv("占用 ${"%.1f".format(pct)}%", 12f, true, accent).apply { setPadding(0, dp(4), 0, 0) })
        val bar = ProgressBar(this, null, android.R.attr.progressBarStyleHorizontal).apply { max = 100; progress = pct.toInt() }; c.addView(bar, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) }); c.addView(tv("按字符估算：中文约 0.62 token/字，英文约 0.28 token/词；仅用于本地上下文占用提示。", 11f, false, muted).apply { setPadding(0, dp(8), 0, 0) }); body.addView(c)
        val d = cardView(); d.addView(tv("构成统计", 15f, true))
        val user = s.msgs.filter { it.role == "user" }.sumOf { estTokens(it.content) }; val ans = s.msgs.filter { it.role == "assistant" }.sumOf { estTokens(it.content) }; val think = s.msgs.sumOf { estTokens(it.reasoning) }; val tools = s.msgs.count { it.role == "assistant" } - 1
        listOf("用户输入" to user, "模型回复" to ans, "分析/思考" to think, "系统技能注入" to estTokens(SKILLS.filter { skills.contains(it.first) }.joinToString { it.second }), "长期记忆" to memories.sumOf { estTokens(it) }).forEach { (k, v) -> val r = LinearLayout(this); r.orientation = LinearLayout.HORIZONTAL; r.setPadding(dp(4), dp(9), dp(4), dp(9)); r.addView(tv(k, 13f, false, text), LinearLayout.LayoutParams(0, -2, 1f)); r.addView(tv("$v tokens", 12.5f, true, accent)); d.addView(r); val line = View(this); line.setBackgroundColor(stroke); d.addView(line, LinearLayout.LayoutParams(-1, dp(1))) }
        d.addView(tv("消息 ${s.msgs.size} 条 · 工具调用 ${tools.coerceAtLeast(0)} 次 · 技能 ${skills.size} 个已启用 · 记忆 ${memories.size} 条", 12f, false, muted).apply { setPadding(0, dp(10), 0, 0) }); body.addView(d, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) })
    }
    private fun renderSkills(body: LinearLayout) {
        val c = cardView(); c.addView(tv("技能中枢", 17f, true)); c.addView(tv("启用后的技能说明会注入系统提示词，影响模型可用能力描述。", 12f, false, muted).apply { setPadding(0, dp(5), 0, 0) }); body.addView(c)
        SKILLS.forEach { (name, desc) -> val on = skills.contains(name); val item = LinearLayout(this); item.orientation = LinearLayout.HORIZONTAL; item.gravity = Gravity.CENTER_VERTICAL; item.setPadding(dp(14), dp(12), dp(14), dp(12)); item.background = round(card, 18, stroke)
            val col = LinearLayout(this); col.orientation = LinearLayout.VERTICAL; col.addView(tv("✧ $name", 14f, true, text)); col.addView(tv(desc, 12f, false, muted).apply { setPadding(0, dp(4), 0, 0) }); item.addView(col, LinearLayout.LayoutParams(0, -2, 1f))
            val sw = tv(if (on) "已启用" else "未启用", 11.5f, true, if (on) Color.WHITE else muted).apply { gravity = Gravity.CENTER; setPadding(dp(10), dp(7), dp(10), dp(7)); background = round(if (on) accent else card, 100, if (on) accent else stroke); setOnClickListener { if (on) skills.remove(name) else skills.add(name); getSharedPreferences(PREFS, MODE_PRIVATE).edit().putStringSet("skills", skills).apply(); render() } }; item.addView(sw)
            body.addView(item, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(8) }) }
    }
    private fun renderMemory(body: LinearLayout) {
        val c = cardView(); c.addView(tv("记忆系统", 17f, true)); c.addView(tv("跨会话保存在本机，每次对话自动作为【长期记忆】注入系统提示词。", 12f, false, muted).apply { setPadding(0, dp(5), 0, 0) })
        val mi = edit("添加记忆，例如：我的项目叫 crDroid d1x，使用 Ubuntu 22.04 编译"); c.addView(mi, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) })
        c.addView(btn("添加记忆", true) { val v = mi.text.toString().trim(); if (v.isNotEmpty()) { memories.add(v); saveAll(); render() } }, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(8) }); body.addView(c)
        if (memories.isEmpty()) { val e = cardView(); e.addView(tv("暂无长期记忆", 13f, false, muted)); body.addView(e, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) }) }
        memories.forEachIndexed { i, mem -> val r = LinearLayout(this); r.orientation = LinearLayout.HORIZONTAL; r.gravity = Gravity.CENTER_VERTICAL; r.setPadding(dp(12), dp(10), dp(8), dp(10)); r.background = round(card, 16, stroke); r.addView(tv("• $mem", 13f).apply { setPadding(0, dp(2), 0, dp(2)) }, LinearLayout.LayoutParams(0, -2, 1f)); r.addView(tv("删除", 12f, true, Color.parseColor("#E5484D")).apply { setPadding(dp(10), dp(6), dp(10), dp(6)); setOnClickListener { memories.removeAt(i); saveAll(); render() } }); body.addView(r, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(8) }) }
    }
    private fun renderMore(body: LinearLayout) {
        val c = cardView(); c.addView(tv("更多", 17f, true))
        val rows = listOf("模型与 API 设置" to "Base URL、API Key、模型、主题与动态取色", "浏览更多插件" to "打开 cordis.run 插件市场", "创建你的插件" to "查看插件开发与打包命令", "导出全部会话日志" to "生成 Markdown 并分享/保存", "关于与反馈" to "版本信息、反馈邮件")
        rows.forEach { (t, d) -> val r = LinearLayout(this); r.orientation = LinearLayout.HORIZONTAL; r.gravity = Gravity.CENTER_VERTICAL; r.setPadding(0, dp(12), 0, dp(12)); val col = LinearLayout(this); col.orientation = LinearLayout.VERTICAL; col.addView(tv(t, 14f, true)); col.addView(tv(d, 11.5f, false, muted).apply { setPadding(0, dp(3), 0, 0) }); r.addView(col, LinearLayout.LayoutParams(0, -2, 1f)); r.addView(tv("›", 20f, false, muted)); r.setOnClickListener { when (t) { "模型与 API 设置" -> { page = 7; render() }; "浏览更多插件" -> { page = 1; render() }; "创建你的插件" -> showCreatePlugin(); "导出全部会话日志" -> exportAll(); else -> feedback() } }; c.addView(r); val line = View(this); line.setBackgroundColor(stroke); c.addView(line, LinearLayout.LayoutParams(-1, dp(1))) }
        body.addView(c)
        body.addView(btn("退出软件", false) { finishAffinity() }, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(14) })
    }
    private fun renderSettings(body: LinearLayout) {
        val p = getSharedPreferences(PREFS, MODE_PRIVATE); val c = cardView(); c.addView(tv("官方 API / OpenAI 兼容", 17f, true))
        fun field(label: String, value: String, hint: String, pw: Boolean = false): EditText { c.addView(tv(label, 12f, true, muted).apply { setPadding(0, dp(10), 0, dp(4)) }); val e = edit(hint, value); if (pw) e.inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_PASSWORD; c.addView(e, LinearLayout.LayoutParams(-1, -2)); return e }
        val base = field("Base URL", p.getString("base", "https://api.deepseek.com/v1") ?: "", "https://api.deepseek.com/v1")
        val key = field("API Key", p.getString("key", "") ?: "", "sk-…", true)
        val custom = field("自定义模型 ID（留空用所选模型）", p.getString("custom", "") ?: "", "deepseek-chat")
        val sys = field("自定义系统提示词（追加）", p.getString("sys", "") ?: "", "例如：回答尽量简洁，用中文")
        c.addView(btn("保存配置", true) { p.edit().putString("base", base.text.toString().trim()).putString("key", key.text.toString().trim()).putString("custom", custom.text.toString().trim()).putString("sys", sys.text.toString().trim()).apply(); toast("已保存到本机私有存储") }, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(12) }); body.addView(c)
        val m = cardView(); m.addView(tv("模型选择", 15f, true)); MODELS.forEachIndexed { i, mo -> val row = tv((if (modelIdx == i) "✓ " else "   ") + "${mo.second}\n   ${mo.first}", 13f, modelIdx == i, if (modelIdx == i) accent else text).apply { setPadding(dp(12), dp(10), dp(12), dp(10)); background = round(if (modelIdx == i) soft else card, 14, if (modelIdx == i) soft else stroke); setOnClickListener { modelIdx = i; p.edit().putInt("model", i).apply(); render() } }; m.addView(row, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(8) }) }; body.addView(m, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) })
        val a = cardView(); a.addView(tv("外观", 15f, true)); val row = LinearLayout(this); row.orientation = LinearLayout.HORIZONTAL; listOf("light" to "浅色", "dark" to "深色", "system" to "跟随系统").forEachIndexed { i, (k, l) -> row.addView(pill(l, p.getString("theme", "system") == k) { p.edit().putString("theme", k).apply(); dark = when (k) { "dark" -> true; "light" -> false; else -> (resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK) == Configuration.UI_MODE_NIGHT_YES }; applyColors(); render() }, LinearLayout.LayoutParams(0, -2, 1f).apply { if (i > 0) leftMargin = dp(6) }) }; a.addView(row, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) })
        val dyn = tv("Material You 动态取色（Android 12+）：${if (p.getBoolean("dynamic", true)) "已开启" else "已关闭"}", 13f, false, muted).apply { setPadding(0, dp(12), 0, 0); setOnClickListener { p.edit().putBoolean("dynamic", !p.getBoolean("dynamic", true)).apply(); applyColors(); render() } }; a.addView(dyn)
        a.addView(tv("DeepSeek Harness $VERSION · Android 原生版 · 澎湃 4 / Material You 3 / Expressive · 思源黑体随包内置", 11f, false, muted).apply { setPadding(0, dp(8), 0, 0) }); body.addView(a, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) })
    }
    private fun buildDrawer(r: FrameLayout) {
        val dim = View(this); dim.setBackgroundColor(0x99000000.toInt()); dim.setOnClickListener { drawerOpen = false; render() }; r.addView(dim, FrameLayout.LayoutParams(-1, -1))
        val w = (resources.displayMetrics.widthPixels * 0.84f).toInt()
        val panel = LinearLayout(this); panel.orientation = LinearLayout.VERTICAL; panel.setBackgroundColor(bg); panel.setPadding(dp(14), dp(14), dp(10), dp(10))
        val head = LinearLayout(this); head.orientation = LinearLayout.HORIZONTAL; head.gravity = Gravity.CENTER_VERTICAL
        head.addView(tv("deepseek", 20f, true, text), LinearLayout.LayoutParams(-2, -2)); head.addView(tv(" HARNESS", 11f, true, Color.WHITE).apply { setPadding(dp(6), dp(3), dp(6), dp(3)); background = round(Color.parseColor("#1A1D24"), 4) }, LinearLayout.LayoutParams(-2, -2)); head.addView(View(this), LinearLayout.LayoutParams(0, 1, 1f)); head.addView(tv("✕", 16f, true, muted).apply { setPadding(dp(8), dp(4), dp(8), dp(4)); setOnClickListener { drawerOpen = false; render() } }); panel.addView(head)
        panel.addView(btn("＋ 新会话", true) { newSession(); page = 0; chatTab = 0; drawerOpen = false; render() }, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(14) })
        val sv = ScrollView(this); val sc = LinearLayout(this); sc.orientation = LinearLayout.VERTICAL; sv.addView(sc)
        NAV.forEachIndexed { i, (name, sym) -> val p = i + 1; val row = LinearLayout(this); row.orientation = LinearLayout.HORIZONTAL; row.gravity = Gravity.CENTER_VERTICAL; row.setPadding(dp(8), dp(11), dp(8), dp(11))
            row.addView(tv(sym, 15f, true, if (page == p) accent else muted), LinearLayout.LayoutParams(dp(30), -2)); row.addView(tv(name, 14.5f, page == p, if (page == p) accent else text), LinearLayout.LayoutParams(0, -2, 1f)); row.addView(tv("📌", 10f, false, muted)); row.setOnClickListener { page = p; chatTab = 0; drawerOpen = false; render() }; sc.addView(row, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(2) }) }
        val wh = LinearLayout(this); wh.orientation = LinearLayout.HORIZONTAL; wh.gravity = Gravity.CENTER_VERTICAL; wh.setPadding(dp(4), dp(16), dp(4), dp(6))
        wh.addView(tv("工作区", 12.5f, true, muted), LinearLayout.LayoutParams(0, -2, 1f)); wh.addView(tv("⌕", 16f, true, muted).apply { setPadding(dp(8), 0, dp(8), 0); setOnClickListener { searchDialog() } }); wh.addView(tv("＋", 17f, true, muted).apply { setPadding(dp(8), 0, dp(4), 0); setOnClickListener { newSession(); page = 0; drawerOpen = false; render() } }); sc.addView(wh)
        val ws = LinearLayout(this); ws.orientation = LinearLayout.HORIZONTAL; ws.gravity = Gravity.CENTER_VERTICAL; ws.setPadding(dp(4), dp(4), dp(4), dp(6)); ws.addView(tv("▱ 联想", 13.5f, true, accent), LinearLayout.LayoutParams(0, -2, 1f)); ws.addView(tv("＋", 16f, true, muted).apply { setPadding(dp(8), 0, dp(4), 0); setOnClickListener { newSession("联想"); page = 0; drawerOpen = false; render() } }); sc.addView(ws)
        val ordered = sessions.sortedByDescending { it.updated }
        ordered.forEach { s -> val active = s.id == currentId && page == 0; val row = LinearLayout(this); row.orientation = LinearLayout.VERTICAL; row.setPadding(dp(12), dp(10), dp(10), dp(10)); row.background = round(if (active) soft else Color.TRANSPARENT, 14)
            val top = LinearLayout(this); top.orientation = LinearLayout.HORIZONTAL; top.gravity = Gravity.CENTER_VERTICAL; top.addView(tv(s.title, 13.5f, active, if (active) accent else text), LinearLayout.LayoutParams(0, -2, 1f)); top.addView(tv("⋯", 15f, true, muted).apply { setPadding(dp(8), 0, dp(4), 0); setOnClickListener { sessionMenu(s) } }); row.addView(top)
            row.addView(tv("${s.msgs.size} 条消息 · ${android.text.format.DateFormat.format("MM-dd HH:mm", s.updated)}", 10.5f, false, muted).apply { setPadding(0, dp(3), 0, 0) })
            row.setOnClickListener { currentId = s.id; page = 0; chatTab = 0; drawerOpen = false; saveAll(); render() }; row.setOnLongClickListener { sessionMenu(s); true }; sc.addView(row, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(2) }) }
        sc.addView(View(this), LinearLayout.LayoutParams(-1, dp(12)))
        panel.addView(sv, LinearLayout.LayoutParams(-1, 0, 1f))
        val ex = LinearLayout(this); ex.orientation = LinearLayout.HORIZONTAL; ex.gravity = Gravity.CENTER_VERTICAL; ex.setPadding(dp(8), dp(10), dp(8), dp(10)); ex.addView(tv("⤓ 导出会话日志", 13f, true, muted), LinearLayout.LayoutParams(0, -2, 1f)); ex.setOnClickListener { exportCurrent() }; panel.addView(ex)
        val line = View(this); line.setBackgroundColor(stroke); panel.addView(line, LinearLayout.LayoutParams(-1, dp(1)))
        val acc = LinearLayout(this); acc.orientation = LinearLayout.HORIZONTAL; acc.gravity = Gravity.CENTER_VERTICAL; acc.setPadding(dp(8), dp(10), dp(8), dp(6)); acc.addView(tv("◉", 18f, true, accent)); acc.addView(tv("  本机账号 · API Key 私有保存", 12f, false, muted), LinearLayout.LayoutParams(0, -2, 1f)); panel.addView(acc)
        r.addView(panel, FrameLayout.LayoutParams(w, -1, Gravity.START))
    }

    // ---------- dialogs/menus ----------
    private fun showOverflow(anchor: View) {
        val pm = PopupMenu(this, anchor); pm.menu.add("复制会话为 Markdown"); pm.menu.add("下载 Session 日志"); pm.menu.add("复制 Session ID"); pm.menu.add("在应用中打开 / 分享"); pm.menu.add("反馈")
        pm.setOnMenuItemClickListener { item -> when (item.title.toString()) { "复制会话为 Markdown" -> { copyText(sessionMarkdown(cur())); toast("已复制会话 Markdown") }; "下载 Session 日志" -> downloadLog(); "复制 Session ID" -> { copyText(cur().id); toast("已复制 Session ID") }; "在应用中打开 / 分享" -> shareText(sessionMarkdown(cur())); else -> feedback() }; true }; pm.show()
    }
    private fun sessionMenu(s: Session) {
        val pm = PopupMenu(this, root ?: return); pm.menu.add("打开会话"); pm.menu.add("重命名"); pm.menu.add("复制会话为 Markdown"); pm.menu.add("复制 Session ID"); pm.menu.add("删除会话")
        pm.setOnMenuItemClickListener { item -> when (item.title.toString()) { "打开会话" -> { currentId = s.id; page = 0; drawerOpen = false }; "重命名" -> renameSession(s); "复制会话为 Markdown" -> copyText(sessionMarkdown(s)); "复制 Session ID" -> { copyText(s.id); toast("已复制 Session ID") }; "删除会话" -> { sessions.remove(s); if (currentId == s.id) { currentId = sessions.firstOrNull()?.id ?: "" }; if (sessions.isEmpty()) newSession(); saveAll() }; }; drawerOpen = false; render(); true }; pm.show()
    }
    private fun renameSession(s: Session) { val e = edit("会话名称", s.title); val wrap = LinearLayout(this).apply { setPadding(dp(20), dp(8), dp(20), 0); addView(e, LinearLayout.LayoutParams(-1, -2)) }; AlertDialog.Builder(this).setTitle("重命名会话").setView(wrap).setPositiveButton("保存") { _, _ -> if (e.text.isNotBlank()) { s.title = e.text.toString().trim(); saveAll(); render() } }.setNegativeButton("取消", null).show() }
    private fun searchDialog() {
        val e = edit("搜索会话标题或内容"); val wrap = LinearLayout(this).apply { setPadding(dp(20), dp(8), dp(20), 0); addView(e, LinearLayout.LayoutParams(-1, -2)) }
        AlertDialog.Builder(this).setTitle("搜索会话").setView(wrap).setPositiveButton("搜索") { _, _ -> val q = e.text.toString().trim(); if (q.isNotEmpty()) { val hit = sessions.firstOrNull { it.title.contains(q, true) || it.msgs.any { m -> m.content.contains(q, true) } }; if (hit != null) { currentId = hit.id; page = 0; drawerOpen = false; render() } else toast("没有匹配的会话") } }.setNegativeButton("取消", null).show()
    }
    private fun pickModel() { val names = MODELS.map { "${it.second}\n${it.first}" }.toTypedArray(); AlertDialog.Builder(this).setTitle("选择模型").setItems(names) { _, i -> modelIdx = i; getSharedPreferences(PREFS, MODE_PRIVATE).edit().putInt("model", i).apply(); render() }.show() }
    private fun showPlusMenu(anchor: View, inp: EditText) {
        val pm = PopupMenu(this, anchor); pm.menu.add("插入代码块"); pm.menu.add("插入 / 指令说明"); pm.menu.add("新建会话"); pm.menu.add("清空当前输入")
        pm.setOnMenuItemClickListener { item -> when (item.title.toString()) { "插入代码块" -> inp.append("\n```\n\n```\n"); "插入 / 指令说明" -> toast("常用：/summarize 总结会话  /plan 生成计划  /clear 清空上下文"); "新建会话" -> { newSession(); page = 0; render() }; "清空当前输入" -> inp.setText("") }; true }; pm.show()
    }
    private fun showCreatePlugin() {
        AlertDialog.Builder(this).setTitle("创建你的插件").setMessage("插件开发使用官方 plugin-creator 技能：\n\n1. 在桌面端工作区运行 dsh plugin create\n2. 编写 plugin.json 与入口逻辑\n3. dsh plugin --profile web add ./your-plugin\n4. 通过 cordis.run 发布并在「插件」页搜索安装\n\nAndroid 端可在「插件」页搜索、复制安装命令。").setPositiveButton("去插件市场") { _, _ -> page = 1; render() }.setNegativeButton("关闭", null).show()
    }
    private fun feedback() { runCatching { startActivity(Intent(Intent.ACTION_SENDTO, Uri.parse("mailto:support@deepseek.com?subject=DeepSeek%20Harness%20Android%20$VERSION"))); }.onFailure { toast("未找到邮件应用") } }
    private fun toast(s: String) = Toast.makeText(this, s, Toast.LENGTH_SHORT).show()
    private fun copyText(s: String) { val cm = getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager; cm.setPrimaryClip(ClipData.newPlainText("dsh", s)); toast("已复制") }
    private fun shareText(s: String) { val i = Intent(Intent.ACTION_SEND).apply { type = "text/plain"; putExtra(Intent.EXTRA_SUBJECT, cur().title); putExtra(Intent.EXTRA_TEXT, s) }; runCatching { startActivity(Intent.createChooser(i, "分享会话")) } }
    private fun sessionMarkdown(s: Session): String { val sb = StringBuilder("# ${s.title}\n\n- Session ID: `${s.id}`\n- 工作区：${s.workspace}\n- 模型：${MODELS[modelIdx].first}\n- 导出时间：${java.text.SimpleDateFormat("yyyy-MM-dd HH:mm:ss", java.util.Locale.US).format(java.util.Date())}\n\n---\n\n"); s.msgs.forEach { m -> if (m.role == "user") sb.append("## 用户\n\n${m.content}\n\n") else { sb.append("## DeepSeek Harness\n\n"); if (m.reasoning.isNotBlank()) sb.append("<details><summary>分析过程</summary>\n\n${m.reasoning}\n\n</details>\n\n"); if (m.content.isNotBlank()) sb.append(m.content).append("\n\n"); if (m.errorCode.isNotEmpty()) sb.append("> 本轮运行失败：${m.errorMsg} (${m.errorCode})\n\n") } }; return sb.toString() }
    private fun exportAll(): String { val sb = StringBuilder("# DeepSeek Harness 全部会话\n\n共 ${sessions.size} 个会话\n\n"); sessions.sortedByDescending { it.updated }.forEach { sb.append(sessionMarkdown(it)).append("\n\n---\n\n") }; copyText(sb.toString()); toast("已生成并复制全部会话 Markdown"); return sb.toString() }
    private fun exportCurrent() { exportCurrentLog(false) }
    private fun downloadLog() {
        val md = sessionMarkdown(cur()); runCatching { val name = "${cur().title.replace(Regex("[\\\\/:*?\"<>|]"), "_")}_${System.currentTimeMillis()}.md"; val values = android.content.ContentValues().apply { put(MediaStore.Downloads.DISPLAY_NAME, name); put(MediaStore.Downloads.MIME_TYPE, "text/markdown"); put(MediaStore.Downloads.RELATIVE_PATH, "Download/DeepSeekHarness") }; val uri = contentResolver.insert(MediaStore.Downloads.EXTERNAL_CONTENT_URI, values)!!; contentResolver.openOutputStream(uri)!!.use { it.write(md.toByteArray()) }; toast("已保存到 下载/DeepSeekHarness/$name") }.onFailure { runCatching { val f = File(getExternalFilesDir(null), "sessions"); f.mkdirs(); val file = File(f, "${cur().title}_log.md"); file.writeText(md); toast("已保存：${file.absolutePath}") }.onFailure { toast("保存失败：${it.message}") } }
    }
    private fun exportCurrentLog(share: Boolean) { val md = sessionMarkdown(cur()); copyText(md); downloadLog(); if (share) shareText(md) }

    // ---------- chat / API ----------
    private fun sendPrompt(raw: String, appendUser: Boolean = true) {
        val prompt = raw.trim()
        if (prompt.isEmpty() || sending) return
        val p = getSharedPreferences(PREFS, MODE_PRIVATE)
        val key = p.getString("key", "")?.trim().orEmpty()
        val base = p.getString("base", "https://api.deepseek.com/v1")?.trim()?.trimEnd('/').orEmpty()
        if (key.isEmpty()) { toast("请先在「更多 → 模型与 API 设置」填写 API Key"); page = 7; render(); return }
        val s = cur()
        if (appendUser) addMsg(s, Msg("user", prompt))
        if (s.title == "新会话") s.title = prompt.replace("\n", " ").take(20)
        val asst = Msg("assistant", "正在思考…")
        addMsg(s, asst)
        sending = true; chatTab = 0; render()
        val custom = p.getString("custom", "")?.trim().orEmpty()
        val model = if (custom.isNotEmpty()) custom else MODELS[modelIdx].first
        val sys = p.getString("sys", "")?.trim().orEmpty()
        thread {
            var lastUi = 0L
            try {
                val u = URL("$base/chat/completions")
                val c = u.openConnection() as HttpURLConnection
                c.requestMethod = "POST"; c.connectTimeout = 25000; c.readTimeout = 180000; c.doOutput = true
                c.setRequestProperty("Content-Type", "application/json")
                c.setRequestProperty("Accept", "text/event-stream")
                c.setRequestProperty("Authorization", "Bearer $key")
                val msgs = JSONArray()
                val sysParts = ArrayList<String>()
                if (memories.isNotEmpty()) sysParts.add("【长期记忆】\n" + memories.joinToString("\n") { "- $it" })
                val enabled = SKILLS.filter { skills.contains(it.first) }
                if (enabled.isNotEmpty()) sysParts.add("【已启用技能】\n" + enabled.joinToString("\n") { "- ${it.first}：${it.second}" })
                if (sys.isNotEmpty()) sysParts.add(sys)
                if (sysParts.isNotEmpty()) msgs.put(JSONObject().put("role", "system").put("content", sysParts.joinToString("\n\n")))
                val history = s.msgs.dropLast(1).filter { it.errorCode.isEmpty() && it.content != "正在思考…" }.takeLast(30)
                history.forEach { msgs.put(JSONObject().put("role", it.role).put("content", it.content)) }
                val body = JSONObject().put("model", model).put("messages", msgs).put("stream", true)
                c.outputStream.use { it.write(body.toString().toByteArray(Charsets.UTF_8)) }
                val code = c.responseCode
                val stream = if (code in 200..299) c.inputStream else c.errorStream
                val rawText = StringBuilder()
                if (stream != null) {
                    val br = stream.bufferedReader(Charsets.UTF_8)
                    var done = false
                    while (!done) {
                        val line = br.readLine() ?: break
                        val l = line.trim()
                        if (l.isEmpty()) continue
                        if (l.startsWith("data:")) {
                            val data = l.substring(5).trim()
                            if (data == "[DONE]") { done = true; break }
                            val o = runCatching { JSONObject(data) }.getOrNull() ?: continue
                            val er = o.optJSONObject("error")
                            if (er != null) {
                                asst.errorCode = er.optString("code", er.optString("type", "ERROR"))
                                asst.errorMsg = er.optString("message", er.toString())
                                done = true; break
                            }
                            val ch = o.optJSONArray("choices")
                            if (ch != null && ch.length() > 0) {
                                val d = ch.getJSONObject(0).optJSONObject("delta") ?: JSONObject()
                                val rc = d.optString("reasoning_content", "")
                                val ct = d.optString("content", "")
                                if (rc.isNotEmpty() || ct.isNotEmpty()) {
                                    if (asst.content == "正在思考…") asst.content = ""
                                    if (rc.isNotEmpty()) asst.reasoning += rc
                                    if (ct.isNotEmpty()) asst.content += ct
                                    val now = System.currentTimeMillis()
                                    if (now - lastUi > 140) { lastUi = now; runOnUiThread { render() } }
                                }
                            }
                        } else if (l.startsWith("{")) {
                            rawText.append(l)
                        }
                    }
                    br.close()
                }
                val allText = rawText.toString()
                if (code !in 200..299) {
                    val o = runCatching { JSONObject(allText) }.getOrNull()
                    val er = o?.optJSONObject("error")
                    val em = er?.optString("message") ?: allText.take(240).ifBlank { "HTTP $code" }
                    var ec = er?.optString("code", "") ?: ""
                    if (ec.isEmpty()) ec = if (code == 402 || em.contains("quota", true) || em.contains("余额", true) || em.contains("额度", true)) "ACCOUNT_QUOTA" else "HTTP_$code"
                    asst.errorCode = ec; asst.errorMsg = em; asst.content = ""
                } else if (asst.content.isBlank() && asst.errorCode.isEmpty()) {
                    if (allText.isNotBlank()) {
                        runCatching {
                            val o = JSONObject(allText)
                            val msg = o.getJSONArray("choices").getJSONObject(0).getJSONObject("message")
                            asst.content = msg.optString("content", "")
                            asst.reasoning = msg.optString("reasoning_content", "")
                        }.onFailure { asst.errorCode = "PARSE_ERROR"; asst.errorMsg = "响应解析失败：${allText.take(200)}" }
                    } else { asst.errorCode = "EMPTY_RESPONSE"; asst.errorMsg = "模型返回为空" }
                }
            } catch (e: Throwable) {
                asst.errorCode = "NETWORK_ERROR"
                asst.errorMsg = "网络错误：${e.message ?: e.javaClass.simpleName}"
                if (asst.content == "正在思考…") asst.content = ""
            }
            runOnUiThread {
                if (asst.content == "正在思考…") asst.content = ""
                sending = false; s.updated = System.currentTimeMillis(); saveAll(); render()
            }
        }
    }
    private fun regenerate() {
        if (sending) return; val s = cur(); val lastUser = s.msgs.lastOrNull { it.role == "user" } ?: return
        while (s.msgs.isNotEmpty() && s.msgs.last().role == "assistant") s.msgs.removeAt(s.msgs.size - 1)
        sendPrompt(lastUser.content, appendUser = false)
    }
    override fun onBackPressed() { if (drawerOpen) { drawerOpen = false; render() } else if (page != 0) { page = 0; render() } else if (chatTab == 1) { chatTab = 0; render() } else super.onBackPressed() }
}
