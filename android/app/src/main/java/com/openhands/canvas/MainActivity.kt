package com.openhands.canvas

import android.app.Activity
import android.graphics.Color
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.os.Bundle
import android.text.InputType
import android.view.Gravity
import android.widget.*
import org.json.JSONArray
import org.json.JSONObject

class MainActivity : Activity() {
    private lateinit var content: LinearLayout
    private var tab = 2
    private val blue = 0xFF3B82F6.toInt(); private val green = 0xFF2EA043.toInt()
    private fun dp(v: Int) = (v * resources.displayMetrics.density).toInt()
    private fun font() = try { Typeface.createFromAsset(assets, "fonts/SourceHanSansCN-Regular.otf") } catch (_: Throwable) { Typeface.DEFAULT }
    private fun bold() = try { Typeface.createFromAsset(assets, "fonts/SourceHanSansCN-Bold.otf") } catch (_: Throwable) { Typeface.DEFAULT_BOLD }
    private fun round(c: Int, r: Int = 18) = GradientDrawable().apply { setColor(c); cornerRadius = dp(r).toFloat() }
    private fun txt(s: String, sz: Float, c: Int, b: Boolean = false) = TextView(this).apply { text = s; textSize = sz; setTextColor(c); typeface = if (b) bold() else font() }
    private fun prefs() = getSharedPreferences("openhands_native", 0)
    private fun load(): JSONObject {
        val raw = prefs().getString("store", "") ?: ""
        if (raw.isNotBlank()) try { return JSONObject(raw) } catch (_: Throwable) {}
        val s = JSONObject(); val arr = JSONArray()
        fun add(n: String, d: String, sc: String, r: String, a: Boolean) { arr.put(JSONObject().put("name", n).put("desc", d).put("schedule", sc).put("repo", r).put("active", a)) }
        add("PR Triage Digest", "Summarize new pull requests, label them by risk, and post a daily digest to Slack.", "Every weekday at 9:00 AM", "repo:acme/backend", true)
        add("Nightly Security Pass", "Scan dependencies and recent changes for security issues every night.", "Every day at 2:00 AM", "repo:acme/backend", true)
        add("Dependency Upgrade Bot", "Keep dependencies current with grouped upgrade pull requests.", "Every Monday at 8:00 AM", "repo:acme/frontend", false)
        add("Release Notes Writer", "Draft release notes from merged pull requests before each release.", "On release branch push", "repo:acme/backend", false)
        s.put("autos", arr); s.put("convs", JSONArray()); s.put("model", "gpt-4o-mini"); s.put("api", "https://api.openai.com/v1"); return s
    }
    private fun save(s: JSONObject) { prefs().edit().putString("store", s.toString()).apply() }
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val root = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setBackgroundColor(0xFF0D1117.toInt()); setPadding(dp(14), dp(18), dp(14), dp(10)) }
        val head = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL }
        head.addView(txt("OH", 13f, Color.WHITE, true).apply { gravity = Gravity.CENTER; background = round(blue, 10); setPadding(dp(8), dp(6), dp(8), dp(6)) })
        head.addView(txt(" OpenHands · Agent Canvas", 19f, 0xFFE6EDF3.toInt(), true), LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f))
        head.addView(txt("刷新", 12f, blue, true).apply { background = round(0xFF21262D.toInt(), 16); setPadding(dp(12), dp(7), dp(12), dp(7)); setOnClickListener { recreate() } })
        root.addView(head); root.addView(txt("v1.0.0 · Android 原生版 · Local", 11f, 0xFF8B949E.toInt()).apply { setPadding(0, dp(4), 0, dp(10)) })
        val tabs = listOf("+ Chat", "Customize", "Automate", "Conversations")
        root.addView(HorizontalScrollView(this).apply { isHorizontalScrollBarEnabled = false; addView(LinearLayout(this@MainActivity).apply { orientation = LinearLayout.HORIZONTAL; setPadding(0, 0, 0, dp(10)) }.also { row -> for ((i, t) in tabs.withIndex()) { val c = txt(t, 12f, if (i == tab) Color.WHITE else 0xFF8B949E.toInt(), i == tab).apply { background = round(if (i == tab) blue else 0xFF21262D.toInt(), 16); setPadding(dp(13), dp(8), dp(13), dp(8)); setOnClickListener { tab = i; build() } }; val lp = LinearLayout.LayoutParams(LinearLayout.LayoutParams.WRAP_CONTENT, LinearLayout.LayoutParams.WRAP_CONTENT); if (i > 0) lp.setMargins(dp(7), 0, 0, 0); row.addView(c, lp) } }) })
        content = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }; root.addView(ScrollView(this).apply { addView(content) }); setContentView(root); build()
    }
    private fun card(title: String, body: String, btn: String? = null, act: (() -> Unit)? = null) {
        val c = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(16), dp(14), dp(16), dp(14)); background = round(0xFF161B22.toInt(), 20).apply { setStroke(dp(1), 0xFF30363D.toInt()) } }
        c.addView(txt(title, 15f, 0xFFE6EDF3.toInt(), true)); c.addView(txt(body, 12.5f, 0xFF8B949E.toInt()).apply { setPadding(0, dp(7), 0, 0); setLineSpacing(0f, 1.22f); setTextIsSelectable(true) })
        if (btn != null && act != null) c.addView(txt(btn, 13f, Color.WHITE, true).apply { gravity = Gravity.CENTER; setPadding(dp(10), dp(9), dp(10), dp(9)); background = round(blue, 14); setOnClickListener { act() } }, LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT).apply { topMargin = dp(10) })
        content.addView(c, LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT).apply { topMargin = dp(10) })
    }
    private fun build() {
        content.removeAllViews(); val st = load(); val autos = st.optJSONArray("autos") ?: JSONArray(); val convs = st.optJSONArray("convs") ?: JSONArray()
        if (tab == 2) {
            card("Automations", "Put your agents to work on a schedule or in response to events. 共 ${autos.length()} 个自动化。")
            val nameEt = EditText(this).apply { hint = "Name"; setTextColor(0xFFE6EDF3.toInt()); setHintTextColor(0xFF8B949E.toInt()); setBackground(round(0xFF0D1117.toInt(), 10)); setPadding(dp(10), dp(8), dp(10), dp(8)) }
            val descEt = EditText(this).apply { hint = "Description"; setTextColor(0xFFE6EDF3.toInt()); setHintTextColor(0xFF8B949E.toInt()); setBackground(round(0xFF0D1117.toInt(), 10)); setPadding(dp(10), dp(8), dp(10), dp(8)) }
            card("Add Automation", "新建自动化任务（本地持久化，不含远程执行）", "Add") { if (nameEt.text.isNotBlank()) { autos.put(JSONObject().put("name", nameEt.text.toString()).put("desc", descEt.text.toString().ifBlank { "Custom automation" }).put("schedule", "Every day at 9:00 AM").put("repo", "repo:local/workspace").put("active", true)); st.put("autos", autos); save(st); build() } }
            content.addView(nameEt); content.addView(descEt)
            for (i in 0 until autos.length()) {
                val a = autos.getJSONObject(i); val title = (if (a.optBoolean("active")) "● " else "○ ") + a.optString("name")
                card(title, a.optString("desc") + "\n" + a.optString("schedule") + " · " + a.optString("repo") + "\n状态：" + if (a.optBoolean("active")) "Active" else "Inactive", if (a.optBoolean("active")) "设为 Inactive" else "设为 Active") { a.put("active", !a.optBoolean("active")); st.put("autos", autos); save(st); build() }
                card("▶ Run", "立即为 ${a.optString("name")} 创建会话", "Run") { val c = JSONObject().put("title", a.optString("name")).put("agent", "OpenHands").put("ts", "run: " + a.optString("desc")); convs.put(c); st.put("convs", convs); save(st); tab = 3; build() }
            }
        } else if (tab == 0 || tab == 3) {
            card(if (tab == 0) "New Chat" else "Conversations", "What should we work on? 会话总数 ${convs.length()}。")
            val q = EditText(this).apply { hint = "Ask OpenHands... (offline demo mode)"; inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_MULTI_LINE; minLines = 2; setTextColor(0xFFE6EDF3.toInt()); setHintTextColor(0xFF8B949E.toInt()); setBackground(round(0xFF161B22.toInt(), 12)); setPadding(dp(12), dp(10), dp(12), dp(10)) }
            card("Composer", "离线本地会话体验：发送后记录到本地 Conversations；联网调用 OpenAI 兼容 API 的完整对话见 Ubuntu 端。", "Send") { if (q.text.isNotBlank()) { convs.put(JSONObject().put("title", q.text.toString().take(24)).put("agent", "OpenHands").put("ts", "Local demo reply: 已记录请求（Android 精简端不含网络请求）")); st.put("convs", convs); save(st); q.setText(""); tab = 3; build() } }
            content.addView(q)
            for (i in convs.length() - 1 downTo 0) { val c = convs.getJSONObject(i); card(c.optString("title"), c.optString("agent") + " · " + c.optString("ts")) }
        } else {
            card("Customize", "Agents：OpenHands / Claude Code / Codex / Gemini / Pi / OpenCode\n桌面端检测本机 CLI，Android 端仅展示可用 Agent 列表。")
            val model = EditText(this).apply { setText(st.optString("model")); setTextColor(0xFFE6EDF3.toInt()); setBackground(round(0xFF0D1117.toInt(), 10)); setPadding(dp(10), dp(8), dp(10), dp(8)) }
            card("Model & API", "API Base：${st.optString("api")}\n配置仅保存到本机 SharedPreferences。", "保存模型") { st.put("model", model.text.toString()); save(st); build() }
            content.addView(model)
            card("关于", "OpenHands Agent Canvas 原生版 1.0.0 · Android 纯原生 View（无 WebView/网页壳）。设备：${android.os.Build.MANUFACTURER} ${android.os.Build.MODEL} · Android ${android.os.Build.VERSION.RELEASE}（API ${android.os.Build.VERSION.SDK_INT}）。\n\n精简说明：本地自动化/会话/配置管理，不含 Agent Server 沙箱、Node/Python 服务与真实模型网络请求。未在真机/模拟器测试。")
        }
    }
}
