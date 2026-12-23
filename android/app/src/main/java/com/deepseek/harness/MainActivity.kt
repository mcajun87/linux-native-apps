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
        const val PREFS = "dsh_native_prefs"; const val VERSION = "6.3.0"; const val TOKEN_LIMIT = 1_000_000L
        val MODELS = listOf("deepseek-chat" to "DeepSeek V4.1 通用对话", "deepseek-reasoner" to "DeepSeek V4.1 深度思考", "deepseek-v4-1-flash-261017" to "DeepSeek V4.1 Flash")
        val NAV = listOf("插件" to "✦", "自动化任务" to "◷", "上下文洞察" to "▤", "技能中枢" to "✧", "记忆系统" to "◎", "更多" to "⋯")
        val PLG_BUILTIN = listOf(Triple("子智能体", "设置子智能体的递归层级、数量和模型。", "▣"), Triple("网页搜索与获取", "选择网页搜索与网页获取使用的提供方。", "◎"), Triple("代理循环", "控制 Agent 派发工具调用的方式。", "✧"), Triple("终端", "限制每条命令最多能跑多久、最多输出多少内容。", "›_"), Triple("自动电脑操作", "允许智能体直接操作电脑上的应用程序。", "✦"))
        val PLG_EXP = listOf(Triple("语音输入", "登录 DeepSeek 账号或配置 API Key 后启用。", "≋"), Triple("语音朗读", "登录 DeepSeek 账号或配置 API Key 后启用。", "🔊"), Triple("自定义插件索引", "在插件页添加“发现”标签页，从你添加的源安装插件。", "⊞"), Triple("自动授权审查", "提供“自动审查”访问模式：每次工具调用前审查。", "⛨"), Triple("变更请求与工作树", "在会话侧栏集中跟踪关联的代码变更。", "⑂"), Triple("连接器", "在“插件”页新增“连接器”标签，可查看与连接外部服务。", "↗"))
        val PLG_INSTALLED = listOf(Triple("更好的侧边栏", "更好用的右侧边栏——文件树、编辑器与预览。", "▥"), Triple("dsh-code-index", "DeepSeek Harness（DSH）的本地代码索引。", "⌘"), Triple("上下文（dsh-context）", "DeepSeek Harness 官方推荐的上下文管理。", "▤"), Triple("dsh-diff-stat", "编辑/写入工具行上的内联 +N -M 统计。", "±"), Triple("故障降级", "为模型请求配置命名降级链：失败时自动切换。", "⇄"), Triple("跨会话记忆", "一个类型安全的 ctx.memory 接缝 + 跨会话记忆。", "Ⓜ"), Triple("DSH Mnemon", "面向 DeepSeek Harness 的可组合记忆系统。", "◈"), Triple("dsh-pocket", "把 DeepSeek Harness 装进你的口袋。", "▯"), Triple("dsh-skill-hub", "DSH Web GUI 技能中心：浏览/搜索/安装技能。", "✧"))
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
    private var pluginCfg = HashSet<String>(); private var pluginMarketOpen = false; private var pluginMarketQuery = ""; private var pluginMarketItems = ArrayList<PluginItem>(); private var pluginMarketLoading = false; private var pluginMarketErr = ""
    private var memTab = 0; private var skillHubTab = 0; private var skillFilter = 0; private var skillQuery = ""; private var skillTabMem = 0
    private var wsName = "联想"; private var modeName = "创造模式"
    private var archiveSearch = ""; private var memQuery = ""; private var spaceOn = true; private var skillHubGroup = 0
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
        runCatching { pluginCfg = HashSet(p.getStringSet("plugin_cfg", defaultPluginCfg()) ?: defaultPluginCfg()) }
        wsName = p.getString("ws", "联想") ?: "联想"; modeName = p.getString("mode_name", "创造模式") ?: "创造模式"
        loadAll(); applyColors(); root = FrameLayout(this).apply { setBackgroundColor(bg) }; setContentView(root); render()
    }
    private fun defaultPluginCfg(): Set<String> { val h = HashSet<String>(); h.add("b:自动电脑操作"); PLG_INSTALLED.forEach { h.add("i:${it.first}") }; return h }
    private fun cur(): Session = sessions.firstOrNull { it.id == currentId } ?: Session(UUID.randomUUID().toString(), "新会话", "联想").also { sessions.add(0, it); currentId = it.id; saveAll() }
    private fun applyColors() {
        val p = getSharedPreferences(PREFS, MODE_PRIVATE); val dyn = p.getBoolean("dynamic", true) && Build.VERSION.SDK_INT >= 31
        if (dyn) { accent = runCatching { getColor(android.R.color.system_accent1_500) }.getOrDefault(Color.parseColor("#4D6BFE")); soft = runCatching { getColor(android.R.color.system_accent1_100) }.getOrDefault(Color.parseColor("#E4E9FF")) } else { accent = Color.parseColor(if (dark) "#A8B8FF" else "#4D6BFE"); soft = Color.parseColor(if (dark) "#252D4D" else "#E4E9FF") }
        if (dark) { bg = Color.parseColor("#101217"); card = Color.parseColor("#1B1E26"); text = Color.parseColor("#F1F3F8"); muted = Color.parseColor("#9AA1B0"); stroke = Color.parseColor("#2C313E") } else { bg = Color.parseColor("#F6F7FB"); card = Color.WHITE; text = Color.parseColor("#181A20"); muted = Color.parseColor("#6C7280"); stroke = Color.parseColor("#E4E7EF") }
    }
    private fun dfmt(p: String, t: Long): String = android.text.format.DateFormat.format(p, t).toString()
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
        when (page) { 0 -> renderChat(body); 1 -> { if (pluginMarketOpen) renderPluginMarket(body) else renderPlugins(body) }; 2 -> renderAutomations(body); 3 -> renderContext(body); 4 -> renderSkills(body); 5 -> renderMemory(body); 6 -> renderMore(body); 7 -> renderSettings(body) }
        if (page == 0 && !sending && !(cur().msgs.isEmpty() && chatTab == 0)) main.addView(buildInputBar())
        if (drawerOpen) buildDrawer(r)
        if (page == 0) handler.post { sv.post { sv.fullScroll(View.FOCUS_DOWN) } }
    }
    private fun buildTop(): LinearLayout {
        val wrap = LinearLayout(this); wrap.orientation = LinearLayout.VERTICAL; wrap.setBackgroundColor(bg); wrap.setPadding(dp(10), dp(10), dp(10), dp(4))
        if (page == 0 && cur().msgs.isEmpty() && chatTab == 0) {
            val ht = LinearLayout(this); ht.orientation = LinearLayout.HORIZONTAL; ht.gravity = Gravity.CENTER_VERTICAL
            ht.addView(tv("▯", 20f, true, text).apply { gravity = Gravity.CENTER; setPadding(dp(8), dp(4), dp(8), dp(4)); setOnClickListener { drawerOpen = !drawerOpen; render() } }, LinearLayout.LayoutParams(0, dp(40), 1f))
            ht.addView(tv("◫", 19f, true, muted).apply { gravity = Gravity.CENTER; setPadding(dp(8), dp(4), dp(8), dp(4)); setOnClickListener { showOverflow(it) } }, LinearLayout.LayoutParams(dp(40), dp(40)))
            wrap.addView(ht); return wrap
        }
        val top = LinearLayout(this); top.orientation = LinearLayout.HORIZONTAL; top.gravity = Gravity.CENTER_VERTICAL
        val ham = tv("☰", 21f, true, text).apply { gravity = Gravity.CENTER; setPadding(dp(8), dp(4), dp(8), dp(4)); setOnClickListener { drawerOpen = !drawerOpen; render() } }
        top.addView(ham, LinearLayout.LayoutParams(dp(40), dp(40)))
        if (page == 1 && pluginMarketOpen) top.addView(tv("‹", 24f, true, text).apply { setPadding(dp(6), 0, dp(6), dp(4)); setOnClickListener { pluginMarketOpen = false; render() } }, LinearLayout.LayoutParams(-2, dp(40)))
        val title = when (page) { 0 -> cur().title; 1 -> if (pluginMarketOpen) "插件市场" else "插件"; 2 -> "自动化任务"; 3 -> "上下文洞察"; 4 -> "技能中枢"; 5 -> "记忆系统"; 6 -> "更多"; else -> "设置" }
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
            val col = LinearLayout(this); col.orientation = LinearLayout.VERTICAL; col.gravity = Gravity.CENTER; col.setPadding(dp(6), dp(48), dp(6), dp(10))
            val logo = LinearLayout(this); logo.orientation = LinearLayout.HORIZONTAL; logo.gravity = Gravity.CENTER_VERTICAL
            logo.addView(tv("🐳", 34f, false, text)); logo.addView(tv("探索未至之境", 26f, true, text).apply { setPadding(dp(6), 0, dp(6), 0) }); logo.addView(tv("预览版", 11.5f, true, accent).apply { setPadding(dp(8), dp(4), dp(8), dp(4)); background = round(soft, 100) })
            col.addView(logo)
            val sel = LinearLayout(this); sel.orientation = LinearLayout.HORIZONTAL; sel.gravity = Gravity.CENTER
            val ws = tv("▱ $wsName ▾", 13.5f, false, text).apply { setPadding(dp(8), dp(8), dp(8), dp(8)); setOnClickListener { pickChoice("选择工作区", listOf("联想", "默认工作区", "crDroid", "SUSFS 2.4"), wsName) { wsName = it; getSharedPreferences(PREFS, MODE_PRIVATE).edit().putString("ws", it).apply(); render() } } }
            val md = tv("⌘ $modeName ▾", 13.5f, false, text).apply { setPadding(dp(8), dp(8), dp(8), dp(8)); setOnClickListener { pickChoice("选择模式", listOf("创造模式", "对话模式", "计划模式"), modeName) { modeName = it; getSharedPreferences(PREFS, MODE_PRIVATE).edit().putString("mode_name", it).apply(); render() } } }
            sel.addView(ws); sel.addView(md); col.addView(sel, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(14) })
            val composer = LinearLayout(this); composer.orientation = LinearLayout.VERTICAL; composer.setPadding(dp(14), dp(12), dp(12), dp(10)); composer.background = round(card, 28, stroke)
            val inp = EditText(this); inputBox = inp; inp.hint = "创建一个带左侧栏入口的 DSH 插件。"; inp.textSize = 16f; if (fReg != null) inp.typeface = fReg; inp.setTextColor(text); inp.setHintTextColor(muted); inp.background = null; inp.minLines = 3; inp.maxLines = 6; inp.setPadding(dp(2), dp(4), dp(2), dp(4))
            composer.addView(inp, LinearLayout.LayoutParams(-1, -2))
            val row = LinearLayout(this); row.orientation = LinearLayout.HORIZONTAL; row.gravity = Gravity.CENTER_VERTICAL
            row.addView(tv("＋", 20f, false, text).apply { gravity = Gravity.CENTER; background = round(soft, 100); setOnClickListener { showPlusMenu(it, inp) } }, LinearLayout.LayoutParams(dp(38), dp(38)))
            row.addView(tv("⛨ ⌄", 15f, false, muted).apply { setPadding(dp(12), dp(6), dp(8), dp(6)); setOnClickListener { toast("访问模式：自动批准（移动端仅对话）") } })
            row.addView(View(this), LinearLayout.LayoutParams(0, 1, 1f))
            row.addView(tv("⛁ ▾", 16f, false, muted).apply { setPadding(dp(8), dp(6), dp(8), dp(6)); setOnClickListener { pickModel() } })
            row.addView(tv("↑", 20f, true, Color.WHITE).apply { gravity = Gravity.CENTER; background = round(accent, 100); setOnClickListener { val t = inp.text.toString(); if (t.isNotBlank()) { inp.setText(""); sendPrompt(t) } } }, LinearLayout.LayoutParams(dp(40), dp(40)).apply { leftMargin = dp(6) })
            composer.addView(row, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(8) })
            col.addView(composer, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(16) })
            col.addView(tv("模型：${MODELS[modelIdx].second} · ${MODELS[modelIdx].first}", 11f, false, muted).apply { setPadding(0, dp(10), 0, 0) })
            body.addView(col, LinearLayout.LayoutParams(-1, -2))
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
            val head = "STEP ${i + 1} · ${if (m.role == "user") "用户输入" else "模型响应"} · ${dfmt("HH:mm:ss", m.ts)}"
            c2.addView(tv(head, 11f, true, accent))
            val preview = (if (m.role == "assistant") (if (m.reasoning.isNotBlank()) "分析：${m.reasoning.take(120)}…\n" else "") + m.content else m.content).ifBlank { m.errorMsg }
            c2.addView(tv(preview, 12.5f, false, if (m.errorCode.isNotEmpty()) Color.parseColor("#E5484D") else text).apply { setPadding(0, dp(5), 0, 0) })
            c2.addView(tv("tokens ≈ ${estTokens(m.content) + estTokens(m.reasoning)}", 10.5f, false, muted).apply { setPadding(0, dp(5), 0, 0) })
            body.addView(c2, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(8) })
        }
    }
    private fun pickChoice(title: String, items: List<String>, current: String, cb: (String) -> Unit) { AlertDialog.Builder(this@MainActivity).setTitle(title).setItems(items.toTypedArray()) { _, i -> cb(items[i]) }.setNegativeButton("取消", null).show() }
    private fun pluginRow(key: String, name: String, desc: String, icon: String, exp: Boolean = false, toggle: Boolean = true): LinearLayout {
        val row = LinearLayout(this); row.orientation = LinearLayout.HORIZONTAL; row.gravity = Gravity.CENTER_VERTICAL; row.setPadding(dp(2), dp(10), dp(2), dp(10))
        val ib = tv(icon, 21f, false, accent).apply { gravity = Gravity.CENTER; background = round(card, 16, stroke) }
        row.addView(ib, LinearLayout.LayoutParams(dp(50), dp(50)))
        val col = LinearLayout(this); col.orientation = LinearLayout.VERTICAL; col.setPadding(dp(14), 0, dp(8), 0)
        val tr = LinearLayout(this); tr.orientation = LinearLayout.HORIZONTAL; tr.gravity = Gravity.CENTER_VERTICAL
        tr.addView(tv(name, 15.5f, true, text)); if (exp) tr.addView(tv("实验性", 10.5f, true, accent).apply { setPadding(dp(7), dp(3), dp(7), dp(3)); background = round(soft, 100) }, LinearLayout.LayoutParams(-2, -2).apply { leftMargin = dp(8) })
        col.addView(tr); col.addView(tv(desc, 12.5f, false, muted).apply { maxLines = 2; ellipsize = android.text.TextUtils.TruncateAt.END; setPadding(0, dp(5), 0, 0) })
        row.addView(col, LinearLayout.LayoutParams(0, -2, 1f))
        if (toggle) { val sw = Switch(this); sw.isChecked = pluginCfg.contains(key); sw.setOnCheckedChangeListener { _, v -> if (v) pluginCfg.add(key) else pluginCfg.remove(key); getSharedPreferences(PREFS, MODE_PRIVATE).edit().putStringSet("plugin_cfg", pluginCfg).apply() }; row.addView(sw) }
        else row.addView(tv("›", 20f, false, muted).apply { setPadding(dp(8), 0, dp(6), 0) })
        row.setOnClickListener { pluginDetail(name, desc) }
        return row
    }
    private fun pluginDetail(name: String, desc: String) { AlertDialog.Builder(this@MainActivity).setTitle(name).setMessage("$desc\n\n移动端说明：插件运行在桌面端 DeepSeek Harness 进程中；此开关仅同步启用状态与提示词描述，完整插件能力需在 Windows/Ubuntu 桌面端运行。").setPositiveButton("知道了", null).setNeutralButton(if (pluginCfg.contains("x:$name")) "取消启用" else "标记启用") { _, _ -> if (pluginCfg.contains("x:$name")) pluginCfg.remove("x:$name") else pluginCfg.add("x:$name"); getSharedPreferences(PREFS, MODE_PRIVATE).edit().putStringSet("plugin_cfg", pluginCfg).apply(); render() }.show() }
    private fun showPluginPlusMenu(anchor: View) {
        val pm = PopupMenu(this, anchor); pm.menu.add("＋ 从社区市场安装（cordis.run）"); pm.menu.add("从本地 .tgz 安装"); pm.menu.add("创建你的插件"); pm.menu.add("刷新")
        pm.setOnMenuItemClickListener { item -> when (item.title.toString()) { "＋ 从社区市场安装（cordis.run）" -> { pluginMarketOpen = true; pluginMarketItems.clear(); pluginMarketErr = ""; render() }; "从本地 .tgz 安装" -> AlertDialog.Builder(this@MainActivity).setTitle("从本地 .tgz 安装").setMessage("桌面端命令：\ndsh plugin --profile web add ./your-plugin.tgz\n\nAndroid 端暂不执行桌面进程，可在「插件市场」搜索后复制安装命令。").setPositiveButton("打开插件市场") { _, _ -> pluginMarketOpen = true; render() }.setNegativeButton("关闭", null).show(); "创建你的插件" -> showCreatePlugin(); else -> { toast("已刷新插件列表"); render() } }; true }; pm.show()
    }
    private fun renderPlugins(body: LinearLayout) {
        val head = LinearLayout(this); head.orientation = LinearLayout.HORIZONTAL; head.gravity = Gravity.CENTER_VERTICAL; head.setPadding(dp(4), dp(8), dp(2), dp(8))
        val hc = LinearLayout(this); hc.orientation = LinearLayout.VERTICAL; hc.addView(tv("插件", 27f, true, text)); hc.addView(tv("安装、启用和配置插件 ⓘ", 12.5f, false, muted).apply { setPadding(0, dp(6), 0, 0) }); head.addView(hc, LinearLayout.LayoutParams(0, -2, 1f))
        head.addView(tv("↻", 20f, true, text).apply { gravity = Gravity.CENTER; background = round(card, 14, stroke); setOnClickListener { toast("已刷新"); render() } }, LinearLayout.LayoutParams(dp(46), dp(46)).apply { rightMargin = dp(8) })
        val plus = LinearLayout(this); plus.orientation = LinearLayout.HORIZONTAL; plus.gravity = Gravity.CENTER_VERTICAL; plus.background = round(accent, 14); plus.setPadding(dp(10), 0, dp(4), 0)
        plus.addView(tv("＋", 21f, true, Color.WHITE).apply { setPadding(dp(4), dp(6), dp(8), dp(6)); setOnClickListener { showPluginPlusMenu(it) } }); val line = View(this); line.setBackgroundColor(0x55FFFFFF.toInt()); plus.addView(line, LinearLayout.LayoutParams(dp(1), dp(20))); plus.addView(tv("⌄", 16f, true, Color.WHITE).apply { setPadding(dp(8), dp(4), dp(6), dp(8)); setOnClickListener { showPluginPlusMenu(it) } })
        head.addView(plus, LinearLayout.LayoutParams(dp(92), dp(46))); body.addView(head)
        body.addView(tv("内置插件配置", 14.5f, true, text).apply { setPadding(dp(4), dp(16), 0, dp(4)) })
        PLG_BUILTIN.forEach { (n, d, ic) -> body.addView(pluginRow("b:$n", n, d, ic, false, n == "自动电脑操作")) }
        val expHead = LinearLayout(this); expHead.orientation = LinearLayout.HORIZONTAL; expHead.gravity = Gravity.CENTER_VERTICAL; expHead.setPadding(dp(4), dp(18), dp(4), dp(4)); expHead.addView(tv("实验性插件", 14.5f, true, text), LinearLayout.LayoutParams(0, -2, 1f)); expHead.addView(tv("更多 ›", 12.5f, false, muted).apply { setPadding(dp(8), dp(6), dp(4), dp(6)); setOnClickListener { AlertDialog.Builder(this@MainActivity).setTitle("实验性插件").setMessage("实验性插件默认关闭，开启后会在桌面端注入对应能力。\n\n可用插件：" + PLG_EXP.joinToString("、") { it.first }).setPositiveButton("知道了", null).show() } }); body.addView(expHead)
        PLG_EXP.forEach { (n, d, ic) -> body.addView(pluginRow("e:$n", n, d, ic, true)) }
        body.addView(tv("已安装插件", 14.5f, true, text).apply { setPadding(dp(4), dp(20), 0, dp(4)) })
        PLG_INSTALLED.forEach { (n, d, ic) -> body.addView(pluginRow("i:$n", n, d, ic)) }
        val marketBtn = cardView(14); marketBtn.background = round(soft, 18); marketBtn.addView(tv("🧩 发现更多插件 · cordis.run 社区插件市场  ›", 13.5f, true, accent)); marketBtn.setOnClickListener { pluginMarketOpen = true; render() }; body.addView(marketBtn, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(14) })
    }
    private fun renderPluginMarket(body: LinearLayout) {
        val c = cardView(); c.addView(tv("cordis.run 社区市场", 17f, true)); c.addView(tv("API v1 · 搜索后点卡片可复制安装命令（dsh plugin --profile web add 包名）。", 12f, false, muted).apply { setPadding(0, dp(5), 0, 0) })
        val row = LinearLayout(this); row.orientation = LinearLayout.HORIZONTAL; row.gravity = Gravity.CENTER_VERTICAL
        val q = edit("搜索插件，如：记忆、浏览器", pluginMarketQuery); row.addView(q, LinearLayout.LayoutParams(0, -2, 1f)); row.addView(btn("搜索", true) { pluginMarketQuery = q.text.toString().trim(); fetchPluginMarket() }, LinearLayout.LayoutParams(-2, -2).apply { leftMargin = dp(8) }); c.addView(row, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) }); body.addView(c)
        if (pluginMarketLoading) { val l = cardView(); l.addView(tv("正在从 cordis.run 加载插件…", 13f, false, muted)); body.addView(l, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) }) }
        if (pluginMarketErr.isNotEmpty()) { val l = cardView(); l.addView(tv("加载失败：${pluginMarketErr}", 12.5f, false, Color.parseColor("#E5484D"))); body.addView(l, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) }) }
        pluginMarketItems.forEach { p -> val item = cardView(14); val h = LinearLayout(this); h.orientation = LinearLayout.HORIZONTAL; h.gravity = Gravity.CENTER_VERTICAL; h.addView(tv(p.name, 14.5f, true), LinearLayout.LayoutParams(0, -2, 1f)); h.addView(tv("★ ${p.stars}", 11.5f, true, accent)); item.addView(h); item.addView(tv(p.desc.ifBlank { "暂无描述" }, 12.5f, false, muted).apply { setPadding(0, dp(5), 0, 0) }); item.addView(tv("${p.author.ifBlank { "未知作者" }} · ${p.pkg.ifBlank { "-" }}", 10.5f, false, muted).apply { setPadding(0, dp(5), 0, 0) }); item.setOnClickListener { copyText("dsh plugin --profile web add ${p.pkg}"); toast("已复制安装命令") }; body.addView(item, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(8) }) }
        if (!pluginMarketLoading && pluginMarketErr.isEmpty() && pluginMarketItems.isEmpty()) handler.post { fetchPluginMarket() }
    }
    private fun fetchPluginMarket() {
        if (pluginMarketLoading) return; pluginMarketLoading = true; pluginMarketErr = ""; render()
        thread {
            val out = ArrayList<PluginItem>(); var err = ""
            try {
                val q = URLEncoder.encode(pluginMarketQuery, "UTF-8"); val c = URL("https://cordis.run/api/v1/plugins?q=$q&platform=web&limit=30").openConnection() as HttpURLConnection; c.connectTimeout = 12000; c.readTimeout = 18000; c.setRequestProperty("Accept", "application/json"); c.setRequestProperty("User-Agent", "DeepSeekHarness-Android/$VERSION")
                val code = c.responseCode; val txt = (if (code in 200..299) c.inputStream else c.errorStream)?.bufferedReader()?.use { it.readText() } ?: ""
                if (code !in 200..299) err = "HTTP $code" else { val o = JSONObject(txt); val arr = o.optJSONArray("plugins") ?: o.optJSONArray("items") ?: o.optJSONArray("data") ?: JSONArray(); for (i in 0 until arr.length()) { val it = arr.optJSONObject(i) ?: continue; val nm = it.optString("name", it.optString("title", it.optString("id", "插件"))); val ds = it.optString("description", it.optString("summary", "")); val au = it.optString("author", it.optString("owner", "")); var st = it.optInt("stars", it.optInt("stargazers_count", 0)); if (st == 0) st = it.optInt("starCount", 0); val pk = it.optString("package", it.optString("npm", it.optString("name", ""))); out.add(PluginItem(nm, ds.take(160), au, st, pk)) } }
            } catch (e: Throwable) { err = e.message ?: e.javaClass.simpleName }
            runOnUiThread { pluginMarketItems = out; pluginMarketErr = err; pluginMarketLoading = false; render() }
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
        AlertDialog.Builder(this@MainActivity).setTitle("新建自动化任务").setView(col).setPositiveButton("保存") { _, _ -> if (n.text.isNotBlank() && pr.text.isNotBlank()) { autos.add(JSONObject().put("name", n.text.toString()).put("schedule", sch.text.toString().ifBlank { "手动" }).put("prompt", pr.text.toString()).put("enabled", true).toString()); saveAll(); render() } }.setNegativeButton("取消", null).show()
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
    private fun hTabs(body: LinearLayout, names: List<String>, sel: Int, underline: Boolean = true, cb: (Int) -> Unit) {
        val hs = HorizontalScrollView(this); hs.isHorizontalScrollBarEnabled = false; val row = LinearLayout(this); row.orientation = LinearLayout.HORIZONTAL; row.setPadding(0, dp(2), 0, 0)
        names.forEachIndexed { i, n -> val col = LinearLayout(this); col.orientation = LinearLayout.VERTICAL; col.gravity = Gravity.CENTER
            col.addView(tv(n, 14f, sel == i, if (sel == i) accent else muted).apply { setPadding(dp(6), dp(12), dp(6), dp(10)) })
            if (underline) { val line = View(this); line.setBackgroundColor(if (sel == i) accent else Color.TRANSPARENT); col.addView(line, LinearLayout.LayoutParams(-1, dp(2))) }
            col.setOnClickListener { cb(i) }; row.addView(col, LinearLayout.LayoutParams(-2, -2).apply { rightMargin = dp(8) }) }
        hs.addView(row); body.addView(hs, LinearLayout.LayoutParams(-1, -2))
        if (underline) { val d = View(this); d.setBackgroundColor(stroke); body.addView(d, LinearLayout.LayoutParams(-1, dp(1))) }
    }
    private fun segTabs(body: LinearLayout, names: List<String>, sel: Int, cb: (Int) -> Unit) {
        val bgRow = LinearLayout(this); bgRow.orientation = LinearLayout.HORIZONTAL; bgRow.setPadding(dp(4), dp(4), dp(4), dp(4)); bgRow.background = round(if (dark) 0xFF232838.toInt() else 0xFFF0F1F5.toInt(), 14)
        names.forEachIndexed { i, n -> val t = tv(n, 12.5f, sel == i, if (sel == i) text else muted).apply { gravity = Gravity.CENTER; setPadding(dp(6), dp(9), dp(6), dp(9)); background = if (sel == i) round(card, 11, if (dark) stroke else null) else null; setOnClickListener { cb(i) } }; bgRow.addView(t, LinearLayout.LayoutParams(0, -2, 1f)) }
        body.addView(bgRow, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) })
    }
    private fun memStatCard(body: LinearLayout, label: String, big: String, sub: String, dot: Boolean = true, click: (() -> Unit)? = null) {
        val c = LinearLayout(this); c.orientation = LinearLayout.VERTICAL; c.setPadding(dp(16), dp(14), dp(16), dp(14)); c.background = round(card, 18, stroke)
        val lr = LinearLayout(this); lr.orientation = LinearLayout.HORIZONTAL; lr.gravity = Gravity.CENTER_VERTICAL; if (dot) lr.addView(tv("●", 9f, false, Color.parseColor("#22C55E")), LinearLayout.LayoutParams(dp(16), -2)); lr.addView(tv(label, 13f, false, muted), LinearLayout.LayoutParams(0, -2, 1f)); lr.addView(tv("›", 17f, false, muted)); c.addView(lr)
        c.addView(tv(big, 19f, true, text).apply { setPadding(if (dot) dp(16) else 0, dp(7), 0, 0) }); c.addView(tv(sub, 12f, false, muted).apply { setPadding(if (dot) dp(16) else 0, dp(5), 0, 0) })
        if (click != null) c.setOnClickListener { click() }; body.addView(c, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) })
    }
    private fun addMemoryDialog() {
        val col = LinearLayout(this); col.orientation = LinearLayout.VERTICAL; col.setPadding(dp(20), dp(8), dp(20), dp(2)); val e = edit("要长期记住的内容，如：我的项目叫 crDroid d1x，使用 Ubuntu 22.04 编译", "", true); col.addView(e, LinearLayout.LayoutParams(-1, -2))
        AlertDialog.Builder(this@MainActivity).setTitle("存入记忆").setView(col).setPositiveButton("保存") { _, _ -> val v = e.text.toString().trim(); if (v.isNotEmpty()) { memories.add(v); saveAll(); toast("已存入记忆"); render() } }.setNegativeButton("取消", null).show()
    }
    private fun renderMemory(body: LinearLayout) {
        val banner = tv("提示 1 条 · 本机持久化（远程只读同步不可用）  ⌄", 12.5f, false, Color.parseColor(if (dark) "#F5C778" else "#A15C00")).apply { setPadding(dp(14), dp(12), dp(14), dp(12)); background = round(Color.parseColor(if (dark) "#33291A" else "#FFF4E0"), 14); setOnClickListener { AlertDialog.Builder(this@MainActivity).setTitle("记忆系统提示").setMessage("Android 端记忆保存在本机私有存储 SharedPreferences，并自动注入每次对话的系统提示词。桌面端 dsh-mnemon 的远程记忆空间需在 Windows/Ubuntu 端启用。").setPositiveButton("知道了", null).show() } }
        body.addView(banner, LinearLayout.LayoutParams(-1, -2))
        hTabs(body, listOf("状态", "运行时记忆", "项目档案", "记忆空间", "技能管理"), memTab) { memTab = it; render() }
        val totalBytes = sessions.sumOf { it.msgs.sumOf { m -> (m.content.length + m.reasoning.length).toLong() * 2 } } + memories.sumOf { it.length.toLong() * 2 }
        val kb = "%.1f".format(totalBytes / 1024.0)
        when (memTab) {
            0 -> {
                body.addView(tv("系统状态", 19f, true, text).apply { setPadding(dp(2), dp(16), 0, 0) }); body.addView(tv("dsh-mnemon、记忆 Provider 与各层存储的运行状态。", 12.5f, false, muted).apply { setPadding(dp(2), dp(6), 0, dp(4)) })
                val row = LinearLayout(this); row.orientation = LinearLayout.HORIZONTAL; row.gravity = Gravity.CENTER_VERTICAL; row.setPadding(dp(2), dp(8), dp(2), dp(6)); row.addView(pill("系统正常", false) { toast("记忆引擎运行正常") }); row.addView(View(this), LinearLayout.LayoutParams(0, 1, 1f)); row.addView(pill("版本", false) { AlertDialog.Builder(this@MainActivity).setTitle("版本信息").setMessage("DSH-mnemon 0.5.68（Android 本机实现）\n存储：SharedPreferences · 应用私有目录\n当前占用：$kb KB").setPositiveButton("知道了", null).show() }); body.addView(row)
                val line = View(this); line.setBackgroundColor(stroke); body.addView(line, LinearLayout.LayoutParams(-1, dp(1)).apply { topMargin = dp(4) })
                memStatCard(body, "记忆引擎", "DSH-mnemon 0.5.68", "插件运行正常")
                memStatCard(body, "运行时记忆", "${memories.size} 项", "$kb KB 已使用") { memTab = 1; render() }
                memStatCard(body, "项目档案", "${sessions.size} 份活跃 · 0 份归档", "$kb KB / 10.0 MB 活跃容量") { memTab = 2; render() }
                memStatCard(body, "记忆空间", "${if (spaceOn) memories.size else 0} / ${memories.size} 已激活", if (spaceOn) "${memories.size} 条激活记忆" else "0 条激活记忆") { memTab = 3; render() }
                memStatCard(body, "技能管理", "${skills.size} 个技能", "自进化未开启") { memTab = 4; render() }
                val prov = cardView(16); val phr = LinearLayout(this); phr.orientation = LinearLayout.HORIZONTAL; phr.gravity = Gravity.CENTER_VERTICAL; phr.addView(tv("记忆 Provider", 15f, true), LinearLayout.LayoutParams(0, -2, 1f)); phr.addView(tv("0 / 8 已启用", 11.5f, true, muted).apply { setPadding(dp(10), dp(5), dp(10), dp(5)); background = round(if (dark) 0xFF2A3040.toInt() else 0xFFF0F2F7.toInt(), 100) }); prov.addView(phr); prov.addView(tv("正在运行的 Provider 及其记忆空间的连接状态。", 12f, false, muted).apply { setPadding(0, dp(8), 0, dp(10)) }); val ln = View(this); ln.setBackgroundColor(stroke); prov.addView(ln, LinearLayout.LayoutParams(-1, dp(1))); val pr2 = LinearLayout(this); pr2.orientation = LinearLayout.HORIZONTAL; pr2.gravity = Gravity.CENTER_VERTICAL; pr2.setPadding(0, dp(12), 0, 0); pr2.addView(tv("另有 8 个 Provider 未启用", 13f, false, muted), LinearLayout.LayoutParams(0, -2, 1f)); pr2.addView(tv("去配置", 13f, true, accent).apply { setPadding(dp(8), dp(4), 0, dp(4)); setOnClickListener { AlertDialog.Builder(this@MainActivity).setTitle("记忆 Provider").setMessage("移动端使用本机记忆 Provider（已启用 1 项）。其余 8 个远程 Provider（dsh-mnemon、Mem0、Zep 等）需在桌面端配置连接。").setPositiveButton("知道了", null).show() } }); prov.addView(pr2); body.addView(prov, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) })
                val store = cardView(16); val shr = LinearLayout(this); shr.orientation = LinearLayout.HORIZONTAL; shr.gravity = Gravity.CENTER_VERTICAL; shr.addView(tv("存储域", 15f, true), LinearLayout.LayoutParams(0, -2, 1f)); shr.addView(tv("全局", 11.5f, true, muted).apply { setPadding(dp(10), dp(5), dp(10), dp(5)); background = round(if (dark) 0xFF2A3040.toInt() else 0xFFF0F2F7.toInt(), 100) }); store.addView(shr); store.addView(tv("运行时记忆、记忆空间与项目档案共用的存储位置。", 12f, false, muted).apply { setPadding(0, dp(8), 0, dp(10)) })
                val rootPath = "$filesDir/mnemon"; val rootBox = LinearLayout(this); rootBox.orientation = LinearLayout.VERTICAL; rootBox.setPadding(dp(12), dp(12), dp(12), dp(12)); rootBox.background = round(if (dark) 0xFF222837.toInt() else 0xFFF3F5F9.toInt(), 14); rootBox.addView(tv("全局 · 当前读写根", 11.5f, false, muted)); rootBox.addView(tv(rootPath, 11.5f, false, text).apply { setPadding(0, dp(5), 0, dp(10)) }); rootBox.addView(tv("$kb KB", 17f, true, text)); rootBox.addView(tv("目录可用", 11.5f, false, muted).apply { setPadding(0, dp(4), 0, 0) }); store.addView(rootBox); body.addView(store, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) })
            }
            1 -> {
                body.addView(tv("运行时记忆", 19f, true, text).apply { setPadding(dp(2), dp(16), 0, 0) }); body.addView(tv("每轮对话常驻的精简上下文。", 12.5f, false, muted).apply { setPadding(dp(2), dp(6), 0, dp(8)) }); body.addView(pill("${memories.size} 条记忆", false) {}, LinearLayout.LayoutParams(-2, -2))
                val note = tv("当前可在本机增删运行时记忆；已有内容会自动注入每次对话。", 12.5f, false, muted).apply { setPadding(dp(14), dp(12), dp(14), dp(12)); background = round(if (dark) 0xFF232838.toInt() else 0xFFF0F2F7.toInt(), 14) }; body.addView(note, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(12) })
                val userCard = cardView(14); userCard.addView(tv("USER.md", 10.5f, false, muted)); val ur = LinearLayout(this); ur.orientation = LinearLayout.HORIZONTAL; ur.gravity = Gravity.CENTER_VERTICAL; ur.addView(tv("用户画像", 15f, true), LinearLayout.LayoutParams(0, -2, 1f)); ur.addView(tv("0", 12f, true, muted).apply { setPadding(dp(10), dp(4), dp(10), dp(4)); background = round(if (dark) 0xFF2A3040.toInt() else 0xFFF0F2F7.toInt(), 100) }); userCard.addView(ur, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(6) }); body.addView(userCard, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) })
                segTabs(body, listOf("全部 ${memories.size}", "工作记忆 ${memories.size}"), 0) { }
                val addRow = LinearLayout(this); addRow.orientation = LinearLayout.HORIZONTAL; addRow.gravity = Gravity.CENTER_VERTICAL; addRow.background = round(card, 14, stroke); addRow.setPadding(dp(12), dp(2), dp(6), dp(2)); val mq = edit("筛选…", memQuery); mq.background = null; mq.hint = "筛选…"; mq.setOnEditorActionListener { _, _, _ -> memQuery = mq.text.toString(); render(); true }; addRow.addView(mq, LinearLayout.LayoutParams(0, -2, 1f)); addRow.addView(tv("＋ 存入", 12.5f, true, accent).apply { setPadding(dp(8), dp(10), dp(8), dp(10)); setOnClickListener { addMemoryDialog() } }); body.addView(addRow, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) })
                body.addView(btn("＋ 存入记忆", true) { addMemoryDialog() }, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(8) })
                val filtered = memories.filter { memQuery.isBlank() || it.contains(memQuery, true) }
                if (filtered.isEmpty()) { val e = cardView(); e.addView(tv(if (memories.isEmpty()) "还没有运行时记忆，点击上方「存入记忆」添加第一条。" else "没有匹配的记忆", 13f, false, muted)); body.addView(e, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(12) }) }
                filtered.forEach { mem -> val idx = memories.indexOf(mem); val c = cardView(14); val h = LinearLayout(this); h.orientation = LinearLayout.HORIZONTAL; h.gravity = Gravity.CENTER_VERTICAL; h.addView(tv("MEMORY.md", 10.5f, true, accent).apply { setPadding(dp(8), dp(4), dp(8), dp(4)); background = round(soft, 8) }); h.addView(tv("关键", 10.5f, true, Color.parseColor("#A15C00")).apply { setPadding(dp(8), dp(4), dp(8), dp(4)); background = round(Color.parseColor(if (dark) "#33291A" else "#FFF4E0"), 8) }, LinearLayout.LayoutParams(-2, -2).apply { leftMargin = dp(6) }); h.addView(View(this), LinearLayout.LayoutParams(0, 1, 1f)); h.addView(tv("${dfmt("yyyy/MM/dd HH:mm:ss", System.currentTimeMillis())}", 10.5f, false, muted)); c.addView(h); c.addView(tv(mem, 14.5f, false, text).apply { setPadding(0, dp(10), 0, dp(6)) }); c.addView(tv("删除", 12f, true, Color.parseColor("#E5484D")).apply { setPadding(0, dp(4), 0, 0); setOnClickListener { if (idx >= 0) { memories.removeAt(idx); saveAll(); render() } } }); body.addView(c, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) }) }
            }
            2 -> {
                body.addView(tv("项目档案", 19f, true, text).apply { setPadding(dp(2), dp(16), 0, 0) }); body.addView(tv("按需检索的工作区文档，超限时自动归档。", 12.5f, false, muted).apply { setPadding(dp(2), dp(6), 0, dp(8)) }); body.addView(pill("$kb KB / 10.0 MB", false) {}, LinearLayout.LayoutParams(-2, -2))
                val sr = LinearLayout(this); sr.orientation = LinearLayout.HORIZONTAL; sr.setPadding(0, dp(12), 0, 0); val c1 = cardView(14); c1.addView(tv("活跃档案", 12f, false, muted)); c1.addView(tv("${sessions.size}", 24f, true), LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(6) }); c1.addView(tv("近场检索范围", 11.5f, false, muted).apply { setPadding(0, dp(4), 0, 0) }); val c2 = cardView(14); c2.addView(tv("归档", 12f, false, muted)); c2.addView(tv("0", 24f, true), LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(6) }); c2.addView(tv("不占活跃容量", 11.5f, false, muted).apply { setPadding(0, dp(4), 0, 0) }); sr.addView(c1, LinearLayout.LayoutParams(0, -2, 1f).apply { rightMargin = dp(6) }); sr.addView(c2, LinearLayout.LayoutParams(0, -2, 1f).apply { leftMargin = dp(6) }); body.addView(sr)
                val cap = cardView(14); val pct = (kb.toDouble() / 10240.0 * 100).coerceIn(0.0, 100.0); cap.addView(tv("活跃容量", 12f, false, muted)); cap.addView(tv("${"%.1f".format(pct)}%", 24f, true), LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(6) }); val bar = ProgressBar(this, null, android.R.attr.progressBarStyleHorizontal).apply { max = 1000; progress = (pct * 10).toInt() }; cap.addView(bar, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(8) }); cap.addView(tv("按实际 UTF-8 文件大小计算", 11.5f, false, muted).apply { setPadding(0, dp(8), 0, 0) }); body.addView(cap, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) })
                val searchRow = LinearLayout(this); searchRow.orientation = LinearLayout.HORIZONTAL; searchRow.gravity = Gravity.CENTER_VERTICAL; searchRow.addView(edit("搜索档案…", archiveSearch), LinearLayout.LayoutParams(0, -2, 1f)); searchRow.addView(pill("检索", false) { val f = (searchRow.getChildAt(0) as EditText).text.toString(); archiveSearch = f; render() }, LinearLayout.LayoutParams(-2, -2).apply { leftMargin = dp(6) }); body.addView(searchRow, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) })
                val list = sessions.filter { archiveSearch.isBlank() || it.title.contains(archiveSearch, true) || it.msgs.any { m -> m.content.contains(archiveSearch, true) } }.sortedByDescending { it.updated }
                list.forEach { ss -> val last = ss.msgs.lastOrNull { it.content.isNotBlank() }?.content ?: "暂无消息"; val bytes = ss.msgs.sumOf { (it.content.length + it.reasoning.length).toLong() * 2 }; val c = cardView(14); val h = LinearLayout(this); h.orientation = LinearLayout.HORIZONTAL; h.addView(tv(ss.title, 14f, true), LinearLayout.LayoutParams(0, -2, 1f)); h.addView(tv(dfmt("yyyy/MM/dd", ss.updated), 11f, false, muted)); c.addView(h); c.addView(tv(last.replace("\n", " ").take(110), 12f, false, muted).apply { setPadding(0, dp(6), 0, dp(6)) }); c.addView(tv("${"%.1f".format(bytes / 1024.0)} KB", 11f, false, muted)); c.setOnClickListener { currentId = ss.id; page = 0; chatTab = 0; render() }; body.addView(c, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) }) }
            }
            3 -> {
                body.addView(tv("记忆空间", 19f, true, text).apply { setPadding(dp(2), dp(16), 0, 0) }); body.addView(tv("由 Mnemon Native 或第三方 Provider 承载的长期记忆；已激活的空间参与召回。", 12.5f, false, muted).apply { setPadding(dp(2), dp(6), 0, dp(8)) }); body.addView(pill("仅可切换激活状态", false) {}, LinearLayout.LayoutParams(-2, -2))
                val br = LinearLayout(this); br.orientation = LinearLayout.HORIZONTAL; br.setPadding(0, dp(12), 0, dp(4)); br.addView(btn("存入记忆", true) { addMemoryDialog() }, LinearLayout.LayoutParams(0, -2, 1f)); br.addView(btn("空间策略", false) { AlertDialog.Builder(this@MainActivity).setTitle("空间策略").setMessage("本机记忆空间参与每轮对话召回；超出 10 MB 自动归档策略仅桌面端 dsh-mnemon 支持。").setPositiveButton("知道了", null).show() }, LinearLayout.LayoutParams(0, -2, 1f).apply { leftMargin = dp(8) }); body.addView(br)
                hTabs(body, listOf("概览", "检索", "内容", "实体"), 0) { }
                body.addView(tv("记忆空间目录", 14.5f, true).apply { setPadding(dp(2), dp(12), 0, 0) }); body.addView(tv("点击卡片检查连接，开关决定它是否参与召回。", 12f, false, muted).apply { setPadding(dp(2), dp(4), 0, dp(8)) }); body.addView(pill("${if (spaceOn) memories.size else 0} / ${memories.size} 已激活", false) {}, LinearLayout.LayoutParams(-2, -2))
                if (memories.isEmpty()) { val e = cardView(16); val er = LinearLayout(this); er.orientation = LinearLayout.HORIZONTAL; er.gravity = Gravity.CENTER_VERTICAL; er.addView(tv("◇", 24f, false, muted), LinearLayout.LayoutParams(dp(40), -2)); val ec = LinearLayout(this); ec.orientation = LinearLayout.VERTICAL; ec.addView(tv("还没有记忆空间", 15f, true)); ec.addView(tv("创建第一个记忆空间并写入稳定上下文后，它会出现在这里。", 12f, false, muted).apply { setPadding(0, dp(5), 0, 0) }); er.addView(ec, LinearLayout.LayoutParams(0, -2, 1f)); e.addView(er); body.addView(e, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(12) }) }
                else { val c = cardView(14); val hr = LinearLayout(this); hr.orientation = LinearLayout.HORIZONTAL; hr.gravity = Gravity.CENTER_VERTICAL; hr.addView(tv("◈ 本机记忆空间", 15f, true), LinearLayout.LayoutParams(0, -2, 1f)); val sw = Switch(this); sw.isChecked = spaceOn; sw.setOnCheckedChangeListener { _, v -> spaceOn = v; render() }; hr.addView(sw); c.addView(hr); c.addView(tv("${memories.size} 条 · 最后更新 ${dfmt("MM-dd HH:mm", System.currentTimeMillis())}", 11.5f, false, muted).apply { setPadding(0, dp(6), 0, dp(6)) }); memories.take(4).forEach { m -> c.addView(tv("• ${m.take(80)}", 12.5f).apply { setPadding(0, dp(6), 0, 0) }) }; body.addView(c, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) }) }
            }
            else -> {
                body.addView(tv("技能管理", 19f, true, text).apply { setPadding(dp(2), dp(16), 0, 0) }); body.addView(tv("DSH 技能的管理与自进化", 12.5f, false, muted).apply { setPadding(dp(2), dp(6), 0, dp(8)) }); body.addView(pill("只读", false) {}, LinearLayout.LayoutParams(-2, -2))
                hTabs(body, listOf("技能", "进化", "评测", "市场", "回收站"), 0) { }
                val sr = LinearLayout(this); sr.orientation = LinearLayout.HORIZONTAL; sr.gravity = Gravity.CENTER_VERTICAL; sr.setPadding(0, dp(12), 0, dp(4)); sr.addView(edit("搜索技能", ""), LinearLayout.LayoutParams(0, -2, 1f)); sr.addView(pill("＋ 新建", false) { AlertDialog.Builder(this@MainActivity).setTitle("新建技能").setMessage("技能创建请在「技能中枢」页使用「新建技能」，或桌面端使用 skill-creator 生成 SKILL.md。").setPositiveButton("去技能中枢") { _, _ -> page = 4; render() }.setNegativeButton("关闭", null).show() }, LinearLayout.LayoutParams(-2, -2).apply { leftMargin = dp(8) }); body.addView(sr)
                SKILLS.forEach { (n, d) -> val c = cardView(14); val h = LinearLayout(this); h.orientation = LinearLayout.HORIZONTAL; h.gravity = Gravity.CENTER_VERTICAL; val cc = LinearLayout(this); cc.orientation = LinearLayout.VERTICAL; cc.addView(tv(n, 14.5f, true)); cc.addView(tv(d, 12f, false, muted).apply { setPadding(0, dp(4), 0, 0) }); h.addView(cc, LinearLayout.LayoutParams(0, -2, 1f)); val sw = Switch(this); sw.isChecked = skills.contains(n); sw.setOnCheckedChangeListener { _, v -> if (v) skills.add(n) else skills.remove(n); getSharedPreferences(PREFS, MODE_PRIVATE).edit().putStringSet("skills", skills).apply() }; h.addView(sw); c.addView(h); body.addView(c, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) }) }
            }
        }
    }
    private fun renderSkills(body: LinearLayout) {
        val head = LinearLayout(this); head.orientation = LinearLayout.HORIZONTAL; head.gravity = Gravity.CENTER_VERTICAL; head.setPadding(dp(2), dp(12), dp(2), dp(4))
        head.addView(tv("✧", 20f, true, accent)); head.addView(tv(" 技能中枢", 21f, true, text)); head.addView(tv(" v0.3.41", 10.5f, false, muted).apply { setPadding(dp(6), dp(6), dp(6), 0) }); head.addView(tv("共 ${SKILLS.size} 个技能", 11.5f, false, muted).apply { setPadding(dp(10), dp(5), dp(10), dp(5)); background = round(if (dark) 0xFF2A3040.toInt() else 0xFFF0F2F7.toInt(), 100) }); body.addView(head)
        val act = LinearLayout(this); act.orientation = LinearLayout.HORIZONTAL; act.gravity = Gravity.CENTER_VERTICAL; act.setPadding(0, dp(8), 0, dp(8))
        act.addView(pill("编辑", false) { toast("技能清单已启用 ${skills.size} 项") }, LinearLayout.LayoutParams(-2, -2)); act.addView(tv("新版本 v0.3.42", 12f, true, text).apply { setPadding(dp(8), dp(8), dp(8), dp(8)); setOnClickListener { toast("当前已是 Android 内置最新技能中枢实现") } }, LinearLayout.LayoutParams.WRAP_CONTENT)
        act.addView(btn("新建技能", true) { createSkillDialog() }, LinearLayout.LayoutParams(0, -2, 1f).apply { leftMargin = dp(4) }); act.addView(pill("?", false) { AlertDialog.Builder(this@MainActivity).setTitle("技能中枢帮助").setMessage("技能启用后，其说明会注入系统提示词，帮助模型了解可用能力。桌面端支持完整技能执行（文件/终端/Office 等），Android 端提供清单管理与提示词注入。").setPositiveButton("知道了", null).show() }, LinearLayout.LayoutParams(-2, -2).apply { leftMargin = dp(4) }); act.addView(pill("⋯", false) { toast("技能中枢 v0.3.41 · 清单 ${SKILLS.size} 项 · 已启用 ${skills.size} 项") }, LinearLayout.LayoutParams(-2, -2).apply { leftMargin = dp(4) }); body.addView(act)
        hTabs(body, listOf("通用", "工作区", "市场", "回收站"), skillHubTab) { skillHubTab = it; render() }
        if (skillHubTab != 0) { val c = cardView(); c.addView(tv(listOf("通用", "工作区", "市场", "回收站")[skillHubTab], 16f, true)); c.addView(tv(when (skillHubTab) { 1 -> "当前工作区：${cur().workspace} · 工作区技能来自桌面端项目目录。"; 2 -> "技能市场需在桌面端 skill-hub 插件中浏览安装；Android 端可在「插件 → 社区插件市场」搜索插件。"; else -> "回收站为空，没有已删除技能。" }, 12.5f, false, muted).apply { setPadding(0, dp(6), 0, 0) }); body.addView(c, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) }); return }
        val chips = LinearLayout(this); chips.orientation = LinearLayout.HORIZONTAL; chips.setPadding(0, dp(4), 0, dp(6))
        chips.addView(tv("全部", 12f, true, text).apply { setPadding(dp(10), dp(7), dp(10), dp(7)); background = round(card, 150, stroke) }); chips.addView(tv("  按来源", 12f, false, muted).apply { setPadding(dp(10), dp(7), dp(10), dp(7)) }); chips.addView(tv("  按目录", 12f, false, muted).apply { setPadding(dp(10), dp(7), dp(10), dp(7)) }); chips.addView(tv("  按角色", 12f, false, muted).apply { setPadding(dp(10), dp(7), dp(10), dp(7)) })
        chips.addView(View(this), LinearLayout.LayoutParams(0, 1, 1f)); chips.addView(tv("搜", 12f, false, muted).apply { setPadding(dp(10), dp(7), dp(10), dp(7)); background = round(if (dark) 0xFF2A3040.toInt() else 0xFFF0F2F7.toInt(), 100); setOnClickListener { val e = edit("搜索技能名称或说明"); val w = LinearLayout(this@MainActivity).apply { setPadding(dp(20), dp(8), dp(20), 0); addView(e, LinearLayout.LayoutParams(-1, -2)) }; AlertDialog.Builder(this@MainActivity).setTitle("搜索技能").setView(w).setPositiveButton("搜索") { _, _ -> skillQuery = e.text.toString().trim(); render() }.setNegativeButton("清除") { _, _ -> skillQuery = ""; render() }.show() } }); chips.addView(tv(" 筛选", 12f, false, muted).apply { setPadding(dp(8), dp(7), dp(8), dp(7)); background = round(if (dark) 0xFF2A3040.toInt() else 0xFFF0F2F7.toInt(), 100); setOnClickListener { pickChoice("筛选技能", listOf("全部技能", "已启用", "未启用"), "全部技能") { v -> skillFilter = when (v) { "已启用" -> 1; "未启用" -> 2; else -> 0 }; render() } } }, LinearLayout.LayoutParams(-2, -2).apply { leftMargin = dp(6) }); body.addView(chips)
        val list = SKILLS.filter { (skillQuery.isBlank() || it.first.contains(skillQuery, true) || it.second.contains(skillQuery, true)) && (skillFilter == 0 || (skillFilter == 1 && skills.contains(it.first)) || (skillFilter == 2 && !skills.contains(it.first))) }
        val group = cardView(12); group.background = round(card, 18, stroke)
        val gh = LinearLayout(this); gh.orientation = LinearLayout.HORIZONTAL; gh.gravity = Gravity.CENTER_VERTICAL; gh.setPadding(dp(4), dp(6), dp(4), dp(8)); gh.addView(tv("⌄  个人 · ${list.size}", 13f, true, muted), LinearLayout.LayoutParams(0, -2, 1f)); gh.addView(tv("${list.count { skills.contains(it.first) }}", 11.5f, true, Color.parseColor("#A15C00")).apply { setPadding(dp(8), dp(3), dp(8), dp(3)); background = round(Color.parseColor(if (dark) "#33291A" else "#FFF4E0"), 100) }, LinearLayout.LayoutParams(-2, -2).apply { rightMargin = dp(8) }); gh.addView(tv("1 周前", 11.5f, false, muted)); group.addView(gh)
        if (list.isEmpty()) group.addView(tv("没有匹配的技能，点击「新建技能」添加。", 13f, false, muted).apply { setPadding(dp(10), dp(12), dp(10), dp(14)) })
        list.forEachIndexed { idx, (n, d) -> val on = skills.contains(n); val row = LinearLayout(this); row.orientation = LinearLayout.HORIZONTAL; row.gravity = Gravity.CENTER_VERTICAL; row.setPadding(dp(8), dp(12), dp(8), dp(12))
            val cc = LinearLayout(this); cc.orientation = LinearLayout.VERTICAL; val tr = LinearLayout(this); tr.orientation = LinearLayout.HORIZONTAL; tr.gravity = Gravity.CENTER_VERTICAL; tr.addView(tv(n, 14.5f, true)); tr.addView(tv(" ●", 8f, false, accent)); cc.addView(tr); cc.addView(tv(d, 12f, false, muted).apply { maxLines = 2; ellipsize = android.text.TextUtils.TruncateAt.END; setPadding(0, dp(5), 0, 0) }); row.addView(cc, LinearLayout.LayoutParams(0, -2, 1f))
            row.addView(tv("只读", 11f, false, muted).apply { setPadding(dp(10), dp(5), dp(10), dp(5)); background = round(card, 100, stroke) }); row.addView(tv("⋯", 15f, true, muted).apply { setPadding(dp(10), dp(6), dp(8), dp(6)); setBackgroundColor(Color.TRANSPARENT); setOnClickListener { AlertDialog.Builder(this@MainActivity).setTitle(n).setMessage("$d\n\n状态：${if (on) "已启用" else "未启用"}（随包只读技能）").setPositiveButton("关闭", null).setNeutralButton(if (on) "停用" else "启用") { _, _ -> if (on) skills.remove(n) else skills.add(n); getSharedPreferences(PREFS, MODE_PRIVATE).edit().putStringSet("skills", skills).apply(); render() }.show() } })
            row.setOnClickListener { if (on) skills.remove(n) else skills.add(n); getSharedPreferences(PREFS, MODE_PRIVATE).edit().putStringSet("skills", skills).apply(); render() }
            group.addView(row); if (idx < list.size - 1) { val line = View(this); line.setBackgroundColor(stroke); group.addView(line, LinearLayout.LayoutParams(-1, dp(1)).apply { setMargins(dp(4), 0, dp(4), 0) }) } }
        body.addView(group, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(6) })
        val chars = SKILLS.sumOf { it.first.length + it.second.length }; body.addView(tv("技能清单 $chars 字符 ≈ ${(chars * 0.33).toInt()} 个代币 · ${skills.size} 个技能", 12f, false, muted).apply { setPadding(dp(4), dp(16), 0, 0) })
    }
    private fun createSkillDialog() {
        val col = LinearLayout(this); col.orientation = LinearLayout.VERTICAL; col.setPadding(dp(20), dp(8), dp(20), dp(2)); val n = edit("技能名称"); val d = edit("技能说明", "", true); col.addView(n, LinearLayout.LayoutParams(-1, -2)); col.addView(d, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(8) })
        AlertDialog.Builder(this@MainActivity).setTitle("新建技能").setView(col).setPositiveButton("保存") { _, _ -> if (n.text.isNotBlank()) { toast("已启用技能：${n.text}"); skills.add(n.text.toString().trim()); getSharedPreferences(PREFS, MODE_PRIVATE).edit().putStringSet("skills", skills).apply(); render() } }.setNegativeButton("取消", null).show()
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
            row.addView(tv("${s.msgs.size} 条消息 · ${dfmt("MM-dd HH:mm", s.updated)}", 10.5f, false, muted).apply { setPadding(0, dp(3), 0, 0) })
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
    private fun renameSession(s: Session) { val e = edit("会话名称", s.title); val wrap = LinearLayout(this).apply { setPadding(dp(20), dp(8), dp(20), 0); addView(e, LinearLayout.LayoutParams(-1, -2)) }; AlertDialog.Builder(this@MainActivity).setTitle("重命名会话").setView(wrap).setPositiveButton("保存") { _, _ -> if (e.text.isNotBlank()) { s.title = e.text.toString().trim(); saveAll(); render() } }.setNegativeButton("取消", null).show() }
    private fun searchDialog() {
        val e = edit("搜索会话标题或内容"); val wrap = LinearLayout(this).apply { setPadding(dp(20), dp(8), dp(20), 0); addView(e, LinearLayout.LayoutParams(-1, -2)) }
        AlertDialog.Builder(this@MainActivity).setTitle("搜索会话").setView(wrap).setPositiveButton("搜索") { _, _ -> val q = e.text.toString().trim(); if (q.isNotEmpty()) { val hit = sessions.firstOrNull { it.title.contains(q, true) || it.msgs.any { m -> m.content.contains(q, true) } }; if (hit != null) { currentId = hit.id; page = 0; drawerOpen = false; render() } else toast("没有匹配的会话") } }.setNegativeButton("取消", null).show()
    }
    private fun pickModel() { val names = MODELS.map { "${it.second}\n${it.first}" }.toTypedArray(); AlertDialog.Builder(this@MainActivity).setTitle("选择模型").setItems(names) { _, i -> modelIdx = i; getSharedPreferences(PREFS, MODE_PRIVATE).edit().putInt("model", i).apply(); render() }.show() }
    private fun showPlusMenu(anchor: View, inp: EditText) {
        val pm = PopupMenu(this, anchor); pm.menu.add("插入代码块"); pm.menu.add("插入 / 指令说明"); pm.menu.add("新建会话"); pm.menu.add("清空当前输入")
        pm.setOnMenuItemClickListener { item -> when (item.title.toString()) { "插入代码块" -> inp.append("\n```\n\n```\n"); "插入 / 指令说明" -> toast("常用：/summarize 总结会话  /plan 生成计划  /clear 清空上下文"); "新建会话" -> { newSession(); page = 0; render() }; "清空当前输入" -> inp.setText("") }; true }; pm.show()
    }
    private fun showCreatePlugin() {
        AlertDialog.Builder(this@MainActivity).setTitle("创建你的插件").setMessage("插件开发使用官方 plugin-creator 技能：\n\n1. 在桌面端工作区运行 dsh plugin create\n2. 编写 plugin.json 与入口逻辑\n3. dsh plugin --profile web add ./your-plugin\n4. 通过 cordis.run 发布并在「插件」页搜索安装\n\nAndroid 端可在「插件」页搜索、复制安装命令。").setPositiveButton("去插件市场") { _, _ -> page = 1; render() }.setNegativeButton("关闭", null).show()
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
