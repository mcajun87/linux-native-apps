package com.checkin.daily

import android.app.Activity
import android.graphics.Color
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.os.Bundle
import android.view.Gravity
import android.view.View
import android.widget.*
import java.text.SimpleDateFormat
import java.util.*

class MainActivity : Activity() {
    private lateinit var content: LinearLayout
    private val accent = 0xFF3FB950.toInt()
    private val blue = 0xFF58A6FF.toInt()
    private val apps = listOf("Trae CN" to "每日签到领积分", "Tuanjie Cowork" to "协作签到", "WorkBuddy" to "气泡签到", "豆包" to "每日签到", "Qoder CN" to "10:05 后可签到")
    private fun dp(v: Int) = (v * resources.displayMetrics.density).toInt()
    private fun font() = try { Typeface.createFromAsset(assets, "fonts/SourceHanSansCN-Regular.otf") } catch (_: Throwable) { Typeface.DEFAULT }
    private fun bold() = try { Typeface.createFromAsset(assets, "fonts/SourceHanSansCN-Bold.otf") } catch (_: Throwable) { Typeface.DEFAULT_BOLD }
    private fun round(c: Int, r: Int = 20) = GradientDrawable().apply { setColor(c); cornerRadius = dp(r).toFloat() }
    private fun txt(s: String, sz: Float, c: Int, b: Boolean = false) = TextView(this).apply { text = s; textSize = sz; setTextColor(c); typeface = if (b) bold() else font() }
    private fun today() = SimpleDateFormat("yyyy-MM-dd", Locale.US).format(Date())
    private fun prefs() = getSharedPreferences("daily_checkin", 0)
    private fun doneSet(): MutableSet<String> { val d = today(); if (prefs().getString("date", "") != d) { prefs().edit().putString("date", d).putStringSet("done", emptySet()).apply(); }
        val raw: Set<String> = prefs().getStringSet("done", emptySet()) ?: emptySet(); return HashSet(raw) }
    private fun log(s: String) { val old = prefs().getString("log", "") ?: ""; prefs().edit().putString("log", "${today()} $s\n$old").apply() }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val root = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setBackgroundColor(0xFF0F1318.toInt()); setPadding(dp(14), dp(18), dp(14), dp(10)) }
        val head = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL }
        head.addView(txt("✓", 16f, Color.WHITE, true).apply { gravity = Gravity.CENTER; background = round(0xFF238636.toInt(), 12); setPadding(dp(10), dp(6), dp(10), dp(6)) })
        head.addView(txt(" 每日签到控制台", 20f, 0xFFE6EDF3.toInt(), true), LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f))
        head.addView(txt("刷新", 12f, blue, true).apply { background = round(0xFF21262D.toInt(), 16); setPadding(dp(12), dp(7), dp(12), dp(7)); setOnClickListener { recreate() } })
        root.addView(head); root.addView(txt("daily_checkin · ${today()} · Android 原生版 1.0.0", 11f, 0xFF8B949E.toInt()).apply { setPadding(0, dp(4), 0, dp(10)) })
        content = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }; root.addView(ScrollView(this).apply { addView(content) })
        setContentView(root); build()
    }
    private fun card(title: String, body: String, btn: String? = null, act: (() -> Unit)? = null): LinearLayout {
        val c = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(16), dp(14), dp(16), dp(14)); background = round(0xFF171D24.toInt(), 20); setBackground(round(0xFF171D24.toInt(), 20).apply { setStroke(dp(1), 0xFF30363D.toInt()) }) }
        c.addView(txt(title, 15f, 0xFFE6EDF3.toInt(), true)); c.addView(txt(body, 12.5f, 0xFF8B949E.toInt()).apply { setPadding(0, dp(7), 0, 0); setLineSpacing(0f, 1.22f); setTextIsSelectable(true) })
        if (btn != null && act != null) { c.addView(txt(btn, 13f, blue, true).apply { gravity = Gravity.CENTER; setPadding(dp(10), dp(9), dp(10), dp(9)); background = round(0xFF21262D.toInt(), 14); setOnClickListener { act() } }, LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT).apply { topMargin = dp(10) }) }
        content.addView(c, LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT).apply { topMargin = dp(10) }); return c
    }
    private fun build() {
        content.removeAllViews(); val done = doneSet()
        card("今日进度 ${done.size}/${apps.size}", "已签到平台：${if (done.isEmpty()) "暂无" else done.joinToString("、")}\n点击下方平台切换签到状态，状态按日期保存在本机。")
        for ((name, note) in apps) {
            val c = card(if (done.contains(name)) "✓ $name" else "○ $name", "$note · ${if (done.contains(name)) "已签到" else "未签到"}")
            c.addView(txt(if (done.contains(name)) "取消签到" else "标记已签到", 13f, Color.WHITE, true).apply { gravity = Gravity.CENTER; setPadding(dp(10), dp(9), dp(10), dp(9)); background = round(if (done.contains(name)) 0xFF30363D.toInt() else 0xFF238636.toInt(), 14); setOnClickListener { val s = doneSet(); if (s.contains(name)) { s.remove(name); log("取消 $name") } else { s.add(name); log("已签到 $name") }; prefs().edit().putStringSet("done", s).apply(); build() } }, LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT).apply { topMargin = dp(10) })
        }
        val logText = prefs().getString("log", "") ?: ""
        card("运行日志", if (logText.isBlank()) "暂无记录" else logText, "全部标记签到") { val s = doneSet(); for ((n, _) in apps) s.add(n); prefs().edit().putStringSet("done", s).apply(); log("全部标记签到（${apps.size} 项）"); build() }
        card("说明", "本端为离线签到记录管理原生 Android 应用（纯 View，无 WebView）：不自动登录第三方平台、不包含浏览器自动化；原 Linux 版通过 CDP 连接已开启调试端口的客户端，Android 端仅管理每日签到清单与历史日志。")
    }
}
