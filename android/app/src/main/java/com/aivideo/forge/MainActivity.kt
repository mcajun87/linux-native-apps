package com.aivideo.forge
import android.view.View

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
    private var tab = 0
    private val purple = 0xFF5B4CF5.toInt(); private val bgC = 0xFFEEF2FF.toInt()
    private val platforms = listOf("火山方舟 / 豆包官方", "极客智坊", "APIZZZ", "快手可灵")
    private val models = listOf("doubao-seedance-2-0-260128", "seedance-1.0-pro", "kling-v2-master", "sora-2")
    private val modes = listOf("文生视频", "图生视频", "首尾帧", "多图生成", "多模态参考")
    private var platform = 0; private var model = 0; private var mode = 0
    private fun dp(v: Int) = (v * resources.displayMetrics.density).toInt()
    private fun font() = try { Typeface.createFromAsset(assets, "fonts/SourceHanSansCN-Regular.otf") } catch (_: Throwable) { Typeface.DEFAULT }
    private fun bold() = try { Typeface.createFromAsset(assets, "fonts/SourceHanSansCN-Bold.otf") } catch (_: Throwable) { Typeface.DEFAULT_BOLD }
    private fun round(c: Int, r: Int = 20) = GradientDrawable().apply { setColor(c); cornerRadius = dp(r).toFloat() }
    private fun txt(s: String, sz: Float, c: Int, b: Boolean = false) = TextView(this).apply { text = s; textSize = sz; setTextColor(c); typeface = if (b) bold() else font() }
    private fun prefs() = getSharedPreferences("aivideo_forge", 0)
    private fun loadTasks(): JSONArray = try { JSONArray(prefs().getString("tasks", "[]")) } catch (_: Throwable) { JSONArray() }
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val root = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setBackgroundColor(bgC); setPadding(dp(14), dp(18), dp(14), dp(10)) }
        val head = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL }
        head.addView(txt("AI", 14f, Color.WHITE, true).apply { gravity = Gravity.CENTER; background = round(0xFF14B8A6.toInt(), 10); setPadding(dp(9), dp(6), dp(9), dp(6)) })
        head.addView(txt(" AIVideoForge", 21f, 0xFF1F2937.toInt(), true), LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f))
        head.addView(txt("刷新", 12f, purple, true).apply { background = round(0xFFE0E7FF.toInt(), 16); setPadding(dp(12), dp(7), dp(12), dp(7)); setOnClickListener { recreate() } })
        root.addView(head); root.addView(txt("v1.3.1 · Android 原生版 · 多平台 AI 视频生成工作台", 11f, 0xFF6B7280.toInt()).apply { setPadding(0, dp(4), 0, dp(10)) })
        root.addView(HorizontalScrollView(this).apply { isHorizontalScrollBarEnabled = false; addView(LinearLayout(this@MainActivity).apply { orientation = LinearLayout.HORIZONTAL; setPadding(0, 0, 0, dp(10)) }.also { row -> for ((i, t) in listOf("视频生成", "任务管理", "系统配置").withIndex()) { val c = txt(t, 12f, if (i == tab) Color.WHITE else 0xFF4B5563.toInt(), i == tab).apply { background = round(if (i == tab) purple else Color.WHITE, 16); setPadding(dp(14), dp(8), dp(14), dp(8)); setOnClickListener { tab = i; build() } }; val lp = LinearLayout.LayoutParams(LinearLayout.LayoutParams.WRAP_CONTENT, LinearLayout.LayoutParams.WRAP_CONTENT); if (i > 0) lp.setMargins(dp(8), 0, 0, 0); row.addView(c, lp) } }) })
        content = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }; root.addView(ScrollView(this).apply { addView(content) }); setContentView(root); build()
    }
    private fun card(title: String, body: String, btn: String? = null, act: (() -> Unit)? = null): LinearLayout {
        val c = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(16), dp(14), dp(16), dp(14)); background = round(Color.WHITE, 20).apply { setStroke(dp(1), 0xFFDCE3F5.toInt()) } }
        c.addView(txt(title, 15f, 0xFF1F2937.toInt(), true)); if (body.isNotEmpty()) c.addView(txt(body, 12.5f, 0xFF6B7280.toInt()).apply { setPadding(0, dp(6), 0, 0); setLineSpacing(0f, 1.2f) })
        if (btn != null && act != null) c.addView(txt(btn, 13f, Color.WHITE, true).apply { gravity = Gravity.CENTER; setPadding(dp(10), dp(9), dp(10), dp(9)); background = round(purple, 14); setOnClickListener { act() } }, LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT).apply { topMargin = dp(9) })
        content.addView(c, LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT).apply { topMargin = dp(10) }); return c
    }
    private fun build() {
        content.removeAllViews()
        if (tab == 0) {
            card("视频生成", "按模式选择模型、填写 Prompt 与参数（Android 精简端为本地任务演示，不发起真实 API 请求）。")
            val plat = Spinner(this).apply { adapter = ArrayAdapter(this@MainActivity, android.R.layout.simple_spinner_dropdown_item, platforms); setSelection(platform); onItemSelectedListener = object : AdapterView.OnItemSelectedListener { override fun onItemSelected(p: AdapterView<*>?, v: View?, pos: Int, id: Long) { platform = pos } override fun onNothingSelected(p: AdapterView<*>?) {} } }
            val modSp = Spinner(this).apply { adapter = ArrayAdapter(this@MainActivity, android.R.layout.simple_spinner_dropdown_item, models); setSelection(model); onItemSelectedListener = object : AdapterView.OnItemSelectedListener { override fun onItemSelected(p: AdapterView<*>?, v: View?, pos: Int, id: Long) { model = pos } override fun onNothingSelected(p: AdapterView<*>?) {} } }
            card("平台与模型", "平台模板：${platforms[platform]}\n模型：${models[model]}")
            content.addView(plat); content.addView(modSp)
            val modeRow = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL }
            for ((i, m) in modes.withIndex()) { modeRow.addView(txt(m, 11f, if (i == mode) Color.WHITE else purple, i == mode).apply { background = round(if (i == mode) purple else 0xFFE0E7FF.toInt(), 14); setPadding(dp(9), dp(7), dp(9), dp(7)); setOnClickListener { mode = i; build() } }, LinearLayout.LayoutParams(LinearLayout.LayoutParams.WRAP_CONTENT, LinearLayout.LayoutParams.WRAP_CONTENT).apply { if (i > 0) setMargins(dp(5), 0, 0, 0) }) }
            content.addView(modeRow, LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT).apply { topMargin = dp(8) })
            val prompt = EditText(this).apply { hint = "描述你想生成的视频画面（多个 Prompt 空行分隔）"; inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_MULTI_LINE; minLines = 4; setTextColor(0xFF1F2937.toInt()); setHintTextColor(0xFF9CA3AF.toInt()); setBackground(round(Color.WHITE, 14).apply { setStroke(dp(1), 0xFFDCE3F5.toInt()) }); setPadding(dp(12), dp(10), dp(12), dp(10)) }
            content.addView(prompt, LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT).apply { topMargin = dp(10) })
            card("请求体参数 JSON 预览", "{\n  \"model\": \"${models[model]}\",\n  \"mode\": \"${modes[mode]}\",\n  \"duration\": 6,\n  \"resolution\": \"720p\"\n}", "开始生成") { val text = prompt.text.toString(); if (text.isBlank()) { Toast.makeText(this, "请输入 Prompt", Toast.LENGTH_SHORT).show() } else { val tasks = loadTasks(); for (p in text.split("\n\n").map { it.trim() }.filter { it.isNotEmpty() }) tasks.put(JSONObject().put("prompt", p).put("model", models[model]).put("status", "排队中（本地演示）")); prefs().edit().putString("tasks", tasks.toString()).apply(); tab = 1; build() } }
        } else if (tab == 1) {
            val tasks = loadTasks(); card("任务管理", "共 ${tasks.length()} 个本地任务（Android 精简端不连接真实生成平台）。")
            for (i in tasks.length() - 1 downTo 0) { val t = tasks.getJSONObject(i); card("任务 #${i + 1} · ${t.optString("status")}", "模型：${t.optString("model")}\nPrompt：${t.optString("prompt")}") }
        } else {
            card("系统配置", "平台模板：火山方舟 / 豆包官方、极客智坊、APIZZZ、快手可灵。\n当前平台：${platforms[platform]}\n\nWindows/Ubuntu 完整端支持 API Key、模型管理、任务轮询、自动下载与词库管理；Android 精简端仅保存配置与本地任务演示。")
            val key = EditText(this).apply { hint = "API Key（仅本地保存）"; inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_PASSWORD; setText(prefs().getString("key", "")); setTextColor(0xFF1F2937.toInt()); setBackground(round(Color.WHITE, 12)); setPadding(dp(10), dp(8), dp(10), dp(8)) }
            card("API Key", "", "保存配置") { prefs().edit().putString("key", key.text.toString()).putInt("platform", platform).putInt("model", model).apply(); Toast.makeText(this, "已保存到本机", Toast.LENGTH_SHORT).show() }
            content.addView(key)
            card("关于", "AIVideoForge 原生版 1.3.1 · 包名 $packageName · 纯原生 Android View（无 WebView）· 思源黑体随包。软件默认中文。未在真机/模拟器测试。")
        }
    }
}
