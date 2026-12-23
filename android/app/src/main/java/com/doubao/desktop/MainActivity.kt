package com.doubao.desktop

import android.app.Activity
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
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.widget.*
import org.json.JSONArray
import org.json.JSONObject
import java.io.BufferedReader
import java.net.HttpURLConnection
import java.net.URL
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale
import kotlin.concurrent.thread

class MainActivity : Activity() {
    companion object {
        const val PREFS = "doubao_native_prefs"
        const val VERSION = "3.6.1"
        val MODELS = listOf(
            Triple("DeepSeek V4.1 Flash", "deepseek-v4-1-flash-261214", "火山方舟"),
            Triple("DeepSeek V4 Pro", "deepseek-v4-pro-ga-260813", "火山方舟"),
            Triple("豆包 2.2 Turbo", "doubao-seed-2-2-turbo-261215", "火山方舟"),
            Triple("豆包 2.1 Pro", "doubao-seed-2-1-pro-260915", "火山方舟"),
            Triple("豆包 2.1 Lite", "doubao-seed-2-1-lite-260915", "火山方舟"),
            Triple("GLM 5.4", "glm-5-4-261123", "火山方舟"),
            Triple("Kimi K3.1 Pro", "kimi-k3-1-pro-261024", "火山方舟")
        )
    }
    private var dark = false; private var accent = Color.parseColor("#6848D8"); private var soft = Color.parseColor("#ECE5FF")
    private var bg = Color.parseColor("#F5F5F9"); private var card = Color.WHITE; private var text = Color.parseColor("#1B1B1F"); private var muted = Color.parseColor("#6F6F7A"); private var stroke = Color.parseColor("#E5E5EC")
    private var tab = 0; private var modelIdx = 0
    private var messages = mutableListOf<Pair<String, String>>()
    private var memories = mutableListOf<String>()
    private var sending = false
    private lateinit var content: LinearLayout; private lateinit var bottomBar: LinearLayout; private lateinit var root: FrameLayout
    private var fReg: Typeface? = null; private var fBold: Typeface? = null

    override fun onCreate(b: Bundle?) {
        super.onCreate(b)
        fReg = try { Typeface.createFromAsset(assets, "fonts/SourceHanSansCN-Regular.otf") } catch (_: Throwable) { null }
        fBold = try { Typeface.createFromAsset(assets, "fonts/SourceHanSansCN-Bold.otf") } catch (_: Throwable) { null }
        val p = getSharedPreferences(PREFS, MODE_PRIVATE)
        dark = when (p.getString("theme", "system")) { "dark" -> true; "light" -> false; else -> (resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK) == Configuration.UI_MODE_NIGHT_YES }
        modelIdx = p.getInt("model", 0).coerceIn(0, MODELS.lastIndex)
        messages = loadMessages(); runCatching { val a = JSONArray(getSharedPreferences(PREFS, MODE_PRIVATE).getString("memories", "[]")); for (i in 0 until a.length()) memories.add(a.getString(i)) }
        root = FrameLayout(this); setContentView(root)
        colors(); shell(); render()
    }
    private fun loadMessages(): MutableList<Pair<String, String>> {
        val out = mutableListOf<Pair<String, String>>(); val raw = getSharedPreferences(PREFS, MODE_PRIVATE).getString("messages", "") ?: ""
        if (raw.isNotBlank()) try { val a = JSONArray(raw); for (i in 0 until a.length()) { val o = a.getJSONObject(i); out.add(o.getString("role") to o.getString("content")) } } catch (_: Throwable) {}
        return out
    }
    private fun saveMessages() { val a = JSONArray(); messages.forEach { a.put(JSONObject().put("role", it.first).put("content", it.second)) }; val m = JSONArray(); memories.forEach { m.put(it) }; getSharedPreferences(PREFS, MODE_PRIVATE).edit().putString("messages", a.toString()).putString("memories", m.toString()).apply() }
    private fun colors() {
        val p = getSharedPreferences(PREFS, MODE_PRIVATE); val dyn = p.getBoolean("dynamic", true) && Build.VERSION.SDK_INT >= 31
        if (dyn) { accent = try { getColor(android.R.color.system_accent1_500) } catch (_: Throwable) { Color.parseColor("#6848D8") }; soft = try { getColor(android.R.color.system_accent1_100) } catch (_: Throwable) { Color.parseColor("#ECE5FF") } }
        else { accent = Color.parseColor(if (dark) "#B39CFF" else "#6848D8"); soft = Color.parseColor(if (dark) "#352B52" else "#ECE5FF") }
        if (dark) { bg = Color.parseColor("#0F0F13"); card = Color.parseColor("#1A1A20"); text = Color.parseColor("#F2F2F7"); muted = Color.parseColor("#A0A0AD"); stroke = Color.parseColor("#2B2B34") }
        else { bg = Color.parseColor("#F5F5F9"); card = Color.WHITE; text = Color.parseColor("#1B1B1F"); muted = Color.parseColor("#6F6F7A"); stroke = Color.parseColor("#E5E5EC") }
    }
    private fun dp(v: Int) = (v * resources.displayMetrics.density + .5f).toInt()
    private fun round(c: Int, r: Int, sc: Int? = null): GradientDrawable { val g = GradientDrawable(); g.cornerRadius = dp(r).toFloat(); g.setColor(c); if (sc != null) g.setStroke(dp(1), sc); return g }
    private fun tv(s: String, sz: Float = 14f, bold: Boolean = false, c: Int = text): TextView { val v = TextView(this); v.text = s; v.textSize = sz; v.setTextColor(c); v.setLineSpacing(0f, 1.12f); val f = if (bold) fBold else fReg; if (f != null) v.typeface = f; return v }
    private fun cardView(): LinearLayout { val l = LinearLayout(this); l.orientation = LinearLayout.VERTICAL; l.setPadding(dp(16), dp(16), dp(16), dp(16)); l.background = round(card, 24, stroke); return l }
    private fun pill(s: String, sel: Boolean, fn: () -> Unit): TextView { val v = tv(s, 12.5f, true, if (sel) accent else muted); v.gravity = Gravity.CENTER; v.setPadding(dp(14), dp(8), dp(14), dp(8)); v.background = round(if (sel) soft else card, 100, if (sel) soft else stroke); v.setOnClickListener { fn() }; return v }
    private fun action(s: String, primary: Boolean, fn: () -> Unit): TextView { val v = tv(s, 15f, true, if (primary) Color.WHITE else text); v.gravity = Gravity.CENTER; v.setPadding(dp(14), dp(13), dp(14), dp(13)); v.background = round(if (primary) accent else card, 16, if (primary) accent else stroke); v.setOnClickListener { fn() }; return v }
    private fun shell() {
        val col = LinearLayout(this); col.orientation = LinearLayout.VERTICAL; col.setBackgroundColor(bg); root.addView(col, FrameLayout.LayoutParams(-1, -1))
        val top = LinearLayout(this); top.gravity = Gravity.CENTER_VERTICAL; top.setPadding(dp(18), dp(14), dp(18), dp(8))
        val logo = tv("豆", 17f, true, Color.WHITE); logo.gravity = Gravity.CENTER; logo.background = round(accent, 12); top.addView(logo, LinearLayout.LayoutParams(dp(36), dp(36)))
        val title = tv("豆伴", 20f, true); top.addView(title, LinearLayout.LayoutParams(0, -2, 1f).apply { leftMargin = dp(10) })
        top.addView(pill(if (dark) "浅色" else "深色", false) { getSharedPreferences(PREFS, MODE_PRIVATE).edit().putString("theme", if (!dark) "dark" else "light").apply(); recreate() })
        col.addView(top)
        val sv = ScrollView(this); sv.isFillViewport = true; content = LinearLayout(this); content.orientation = LinearLayout.VERTICAL; content.setPadding(dp(16), dp(6), dp(16), dp(16)); sv.addView(content, ViewGroup.LayoutParams(-1, -2)); col.addView(sv, LinearLayout.LayoutParams(-1, 0, 1f))
        bottomBar = LinearLayout(this); bottomBar.orientation = LinearLayout.HORIZONTAL; bottomBar.setPadding(dp(12), dp(8), dp(12), dp(12)); bottomBar.background = round(card, 26, stroke); col.addView(bottomBar, LinearLayout.LayoutParams(-1, -2).apply { setMargins(dp(14), 0, dp(14), dp(12)) })
    }
    private fun render() {
        content.removeAllViews(); bottomBar.removeAllViews()
        if (tab == 0) renderChat() else if (tab == 1) renderModels() else renderMe()
        val labels = listOf("对话", "模型", "我的"); val icons = listOf("◉", "✦", "☺")
        labels.indices.forEach { i -> val it = LinearLayout(this); it.orientation = LinearLayout.VERTICAL; it.gravity = Gravity.CENTER; it.setPadding(dp(6), dp(8), dp(6), dp(8)); it.background = round(if (tab == i) soft else Color.TRANSPARENT, 100); val ic = tv(icons[i], 16f, true, if (tab == i) accent else muted); ic.gravity = Gravity.CENTER; val lb = tv(labels[i], 11f, tab == i, if (tab == i) accent else muted); lb.gravity = Gravity.CENTER; it.addView(ic); it.addView(lb); it.setOnClickListener { tab = i; render() }; bottomBar.addView(it, LinearLayout.LayoutParams(0, -2, 1f).apply { setMargins(dp(3), 0, dp(3), 0) }) }
    }
    private fun renderChat() {
        val p = getSharedPreferences(PREFS, MODE_PRIVATE)
        val c0 = cardView(); c0.addView(tv("工作对话", 19f, true)); c0.addView(tv("模型：${MODELS[modelIdx].first}  ·  火山方舟兼容接口", 12.5f, false, muted).apply { setPadding(0, dp(5), 0, 0) }); content.addView(c0)
        val c1 = cardView(); c1.setPadding(dp(16), dp(14), dp(16), dp(14)); c1.background = GradientDrawable().apply { cornerRadius = dp(24).toFloat(); setColor(soft) }
        val inp = EditText(this); inp.hint = "输入消息，例如：帮我整理今天的工作计划"; inp.textSize = 14f; if (fReg != null) inp.typeface = fReg; inp.setHintTextColor(muted); inp.setTextColor(text); inp.minLines = 2; inp.setBackgroundColor(Color.TRANSPARENT); c1.addView(inp)
        val row = LinearLayout(this); row.orientation = LinearLayout.HORIZONTAL; row.gravity = Gravity.CENTER_VERTICAL
        val send = action(if (sending) "发送中…" else "发送", true) { if (!sending) send(inp.text.toString()) }; row.addView(send, LinearLayout.LayoutParams(0, -2, 1f))
        row.addView(action("清空", false) { messages.clear(); saveMessages(); render() }, LinearLayout.LayoutParams(0, -2, 1f).apply { leftMargin = dp(8) }); c1.addView(row, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(8) })
        content.addView(c1, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(12) })
        if (messages.isEmpty()) { val w = cardView(); w.addView(tv("有什么可以帮忙的？", 18f, true)); val d = tv("原生 Android 客户端，通过火山方舟 / OpenAI 兼容接口发送对话。请在「我的」页填写 API Key；本地记录仅保存在本机私有存储。", 13.5f, false, muted); d.setPadding(0, dp(6), 0, 0); w.addView(d); content.addView(w, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(12) }) }
        messages.forEach { (role, msg) -> val c = cardView(); val who = tv(if (role == "user") "你" else "豆包助手", 12.5f, true, accent); c.addView(who); val body = tv(msg, 14f, false); body.setPadding(0, dp(5), 0, 0); c.addView(body); content.addView(c, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) }) }
    }
    private fun renderModels() {
        val c = cardView(); c.addView(tv("模型选择", 19f, true)); c.addView(tv("选择后将绑定火山方舟 Model ID；也可在「我的」页填写自定义 ep- 接入点。", 12.5f, false, muted).apply { setPadding(0, dp(5), 0, 0) })
        MODELS.forEachIndexed { i, m -> val row = tv((if (i == modelIdx) "✓ " else "  ") + "${m.first}\n  ${m.second}", 13.5f, i == modelIdx, if (i == modelIdx) accent else text); row.setPadding(dp(10), dp(10), dp(10), dp(10)); row.background = round(if (i == modelIdx) soft else card, 16, if (i == modelIdx) soft else stroke); row.setOnClickListener { modelIdx = i; getSharedPreferences(PREFS, MODE_PRIVATE).edit().putInt("model", i).apply(); render() }; c.addView(row, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(8) }) }
        content.addView(c)
    }
    private fun renderMe() {
        val p = getSharedPreferences(PREFS, MODE_PRIVATE)
        val c = cardView(); c.addView(tv("接口与账号", 18f, true))
        c.addView(tv("API 地址", 12.5f, true, muted).apply { setPadding(0, dp(10), 0, dp(4)) })
        val base = EditText(this); base.setText(p.getString("base", "https://ark.cn-beijing.volces.com/api/v3").orEmpty()); base.textSize = 13.5f; if (fReg != null) base.typeface = fReg; base.setTextColor(text); base.setBackground(round(card, 14, stroke)); base.setPadding(dp(12), dp(10), dp(12), dp(10)); c.addView(base, LinearLayout.LayoutParams(-1, -2))
        c.addView(tv("API Key / 推理接入点（ep-… 可选）", 12.5f, true, muted).apply { setPadding(0, dp(10), 0, dp(4)) })
        val key = EditText(this); key.setText(p.getString("key", "") ?: ""); key.hint = "火山方舟 API Key"; key.textSize = 13.5f; if (fReg != null) key.typeface = fReg; key.setTextColor(text); key.setBackground(round(card, 14, stroke)); key.setPadding(dp(12), dp(10), dp(12), dp(10)); c.addView(key, LinearLayout.LayoutParams(-1, -2))
        val save = action("保存配置", true) { p.edit().putString("base", base.text.toString().trim()).putString("key", key.text.toString().trim()).apply(); Toast.makeText(this, "已保存到本机私有存储", Toast.LENGTH_SHORT).show() }
        c.addView(save, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(12) })
        content.addView(c)

        val a = cardView(); a.addView(tv("外观", 18f, true)); val row = LinearLayout(this); listOf("light" to "浅色", "dark" to "深色", "system" to "跟随系统").forEachIndexed { i, (k, l) -> val cur = p.getString("theme", "system"); row.addView(pill(l, cur == k) { p.edit().putString("theme", k).apply(); recreate() }, LinearLayout.LayoutParams(0, -2, 1f).apply { if (i > 0) leftMargin = dp(6) }) }; a.addView(row, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) })
        val dyn = tv("Material You 动态取色（Android 12+）：${if (p.getBoolean("dynamic", true)) "已开启" else "已关闭"}", 13.5f, false, muted); dyn.setPadding(0, dp(12), 0, 0); dyn.setOnClickListener { p.edit().putBoolean("dynamic", !p.getBoolean("dynamic", true)).apply(); recreate() }; a.addView(dyn); content.addView(a, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(12) })

        val mc = cardView(); mc.addView(tv("长期记忆（不限条数）", 18f, true)); mc.addView(tv("跨会话保存在本机；每次对话会自动注入全部记忆作为系统上下文。", 12.5f, false, muted).apply { setPadding(0, dp(5), 0, dp(8)) })
        val mi = EditText(this); mi.hint = "添加一条长期记忆，例如：我习惯用简洁的中文回答"; mi.textSize = 13.5f; if (fReg != null) mi.typeface = fReg; mi.setTextColor(text); mi.setHintTextColor(muted); mi.setBackground(round(card, 14, stroke)); mi.setPadding(dp(12), dp(10), dp(12), dp(10)); mc.addView(mi, LinearLayout.LayoutParams(-1, -2))
        mc.addView(action("添加记忆", true) { val v = mi.text.toString().trim(); if (v.isNotEmpty()) { memories.add(v); saveMessages(); render() } else Toast.makeText(this, "请输入记忆内容", Toast.LENGTH_SHORT).show() }, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(8) })
        memories.forEachIndexed { i, mem -> val r = LinearLayout(this); r.orientation = LinearLayout.HORIZONTAL; r.gravity = Gravity.CENTER_VERTICAL; val t = tv("• $mem", 13.5f, false); t.setPadding(dp(10), dp(10), dp(10), dp(10)); r.addView(t, LinearLayout.LayoutParams(0, -2, 1f)); r.addView(pill("删除", false) { memories.removeAt(i); saveMessages(); render() }); r.background = round(card, 16, stroke); mc.addView(r, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(6) }) }
        if (memories.isEmpty()) mc.addView(tv("暂无长期记忆", 13f, false, muted).apply { setPadding(0, dp(8), 0, 0) })
        content.addView(mc, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(12) })

        val ab = cardView(); ab.addView(tv("豆伴 $VERSION · 豆包第三方客户端（非官方）· Android 原生版", 16f, true)); ab.addView(tv("澎湃 4 / ColorOS 17 / One UI 9.5 胶囊卡片风格 · 思源黑体随包内置。无 WebView、无系统电源动作。", 13f, false, muted).apply { setPadding(0, dp(6), 0, 0) }); content.addView(ab, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(12) })
        content.addView(action("退出软件", false) { finishAffinity() }, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(12) })
    }
    private fun send(raw: String) {
        val prompt = raw.trim(); if (prompt.isEmpty() || sending) return
        val p = getSharedPreferences(PREFS, MODE_PRIVATE); val key = p.getString("key", "")?.trim().orEmpty(); val base = p.getString("base", "https://ark.cn-beijing.volces.com/api/v3")?.trim()?.trimEnd('/').orEmpty()
        if (key.isEmpty()) { Toast.makeText(this, "请先在「我的」页填写 API Key", Toast.LENGTH_LONG).show(); tab = 2; render(); return }
        messages.add("user" to prompt); messages.add("assistant" to "正在思考…"); saveMessages(); render(); sending = true; render()
        thread {
            val reply = callApi(base, key, prompt)
            runOnUiThread { if (messages.isNotEmpty()) messages[messages.lastIndex] = "assistant" to reply; sending = false; saveMessages(); render() }
        }
    }
    private fun callApi(base: String, key: String, prompt: String): String {
        return try {
            val model = if (prompt.isNotEmpty()) { val p = getSharedPreferences(PREFS, MODE_PRIVATE); MODELS[modelIdx].second } else MODELS[modelIdx].second
            val u = URL("$base/chat/completions"); val conn = u.openConnection() as HttpURLConnection; conn.requestMethod = "POST"; conn.connectTimeout = 25000; conn.readTimeout = 60000; conn.doOutput = true
            conn.setRequestProperty("Content-Type", "application/json"); conn.setRequestProperty("Authorization", "Bearer $key")
            val msgs = JSONArray(); if (memories.isNotEmpty()) msgs.put(JSONObject().put("role", "system").put("content", "【长期记忆】\n" + memories.joinToString("\n") { "- $it" })); messages.dropLast(1).takeLast(20).forEach { msgs.put(JSONObject().put("role", it.first).put("content", it.second)) }
            val body = JSONObject().put("model", model).put("messages", msgs).put("stream", false)
            conn.outputStream.use { it.write(body.toString().toByteArray(Charsets.UTF_8)) }
            val code = conn.responseCode; val stream = if (code in 200..299) conn.inputStream else conn.errorStream
            val text = stream?.bufferedReader()?.use { r: BufferedReader -> r.readText() } ?: ""
            if (code !in 200..299) "请求失败 HTTP $code：${text.take(300)}"
            else try { JSONObject(text).getJSONArray("choices").getJSONObject(0).getJSONObject("message").getString("content") } catch (_: Throwable) { "解析失败：${text.take(300)}" }
        } catch (e: Throwable) { "网络错误：${e.message ?: e.javaClass.simpleName}" }
    }
}
