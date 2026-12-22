package com.doubao.official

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
import android.widget.Button
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.Space
import android.widget.TextView
import android.widget.Toast
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

class MainActivity : Activity() {
    companion object {
        const val URL = "https://www.doubao.com/download/"
        const val PREFS = "doubao_official_prefs"
        const val VERSION = "1.0.0"
    }

    private var dark = false
    private var accent = Color.parseColor("#6848D8")
    private var accentSoft = Color.parseColor("#ECE5FF")
    private var bg = Color.parseColor("#F5F5F9")
    private var card = Color.WHITE
    private var text = Color.parseColor("#1B1B1F")
    private var muted = Color.parseColor("#6F6F7A")
    private var stroke = Color.parseColor("#E5E5EC")
    private var tab = 0
    private lateinit var root: FrameLayout
    private lateinit var content: LinearLayout
    private lateinit var bottomBar: LinearLayout
    private var fontRegular: Typeface? = null
    private var fontBold: Typeface? = null

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        loadFonts()
        root = FrameLayout(this)
        root.setBackgroundColor(bg)
        setContentView(root)
        val prefs = getSharedPreferences(PREFS, MODE_PRIVATE)
        dark = when (prefs.getString("theme", "system")) {
            "dark" -> true
            "light" -> false
            else -> (resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK) == Configuration.UI_MODE_NIGHT_YES
        }
        resolveColors()
        buildShell()
        render()
    }

    private fun loadFonts() {
        fun load(name: String): Typeface? = try {
            Typeface.createFromAsset(assets, "fonts/$name")
        } catch (_: Throwable) { null }
        fontRegular = load("SourceHanSansCN-Regular.otf")
        fontBold = load("SourceHanSansCN-Bold.otf") ?: fontRegular
    }

    private fun setFont(tv: TextView, bold: Boolean = false) {
        val base = if (bold) fontBold else fontRegular
        if (base != null) tv.typeface = base
    }

    private fun dp(v: Int): Int = (v * resources.displayMetrics.density + 0.5f).toInt()

    private fun resolveColors() {
        val prefs = getSharedPreferences(PREFS, MODE_PRIVATE)
        val dynamic = prefs.getBoolean("dynamic", true) && Build.VERSION.SDK_INT >= Build.VERSION_CODES.S
        if (dynamic) {
            accent = try { getColor(android.R.color.system_accent1_500) } catch (_: Throwable) { Color.parseColor("#6848D8") }
            accentSoft = try { getColor(android.R.color.system_accent1_100) } catch (_: Throwable) { Color.parseColor("#ECE5FF") }
        } else {
            accent = Color.parseColor(if (dark) "#B39CFF" else "#6848D8")
            accentSoft = Color.parseColor(if (dark) "#352B52" else "#ECE5FF")
        }
        if (dark) {
            bg = Color.parseColor("#0F0F13"); card = Color.parseColor("#1A1A20")
            text = Color.parseColor("#F2F2F7"); muted = Color.parseColor("#A0A0AD"); stroke = Color.parseColor("#2B2B34")
        } else {
            bg = Color.parseColor("#F5F5F9"); card = Color.WHITE
            text = Color.parseColor("#1B1B1F"); muted = Color.parseColor("#6F6F7A"); stroke = Color.parseColor("#E5E5EC")
        }
    }

    private fun rounded(color: Int, radius: Int, strokeColor: Int? = null, strokeWidth: Int = 0): GradientDrawable {
        val g = GradientDrawable()
        g.shape = GradientDrawable.RECTANGLE
        g.cornerRadius = dp(radius).toFloat()
        g.setColor(color)
        if (strokeColor != null && strokeWidth > 0) g.setStroke(dp(strokeWidth), strokeColor)
        return g
    }

    private fun tv(s: String, size: Float = 14f, bold: Boolean = false, color: Int = text): TextView {
        val v = TextView(this)
        v.text = s
        v.textSize = size
        v.setTextColor(color)
        v.setLineSpacing(0f, 1.12f)
        setFont(v, bold)
        return v
    }

    private fun pill(label: String, selected: Boolean, onClick: () -> Unit): TextView {
        val v = tv(label, 12.5f, true, if (selected) accent else muted)
        v.gravity = Gravity.CENTER
        v.setPadding(dp(14), dp(8), dp(14), dp(8))
        v.background = rounded(if (selected) accentSoft else card, 100, if (selected) accentSoft else stroke, 1)
        v.setOnClickListener { onClick() }
        return v
    }

    private fun actionButton(label: String, primary: Boolean, onClick: () -> Unit): TextView {
        val v = tv(label, 15f, true, if (primary) Color.WHITE else text)
        v.gravity = Gravity.CENTER
        v.setPadding(dp(16), dp(14), dp(16), dp(14))
        v.background = rounded(if (primary) accent else card, 16, if (primary) accent else stroke, 1)
        v.setOnClickListener { onClick() }
        return v
    }

    private fun cardContainer(): LinearLayout {
        val c = LinearLayout(this)
        c.orientation = LinearLayout.VERTICAL
        c.setPadding(dp(16), dp(16), dp(16), dp(16))
        c.background = rounded(card, 24, stroke, 1)
        return c
    }

    private fun buildShell() {
        val col = LinearLayout(this)
        col.orientation = LinearLayout.VERTICAL
        col.setBackgroundColor(bg)
        root.addView(col, FrameLayout.LayoutParams(-1, -1))

        val top = LinearLayout(this)
        top.orientation = LinearLayout.HORIZONTAL
        top.gravity = Gravity.CENTER_VERTICAL
        top.setPadding(dp(18), dp(14), dp(18), dp(8))
        val logo = tv("豆", 17f, true, Color.WHITE)
        logo.gravity = Gravity.CENTER
        logo.background = rounded(accent, 12)
        top.addView(logo, LinearLayout.LayoutParams(dp(36), dp(36)))
        val title = tv("豆包官方客户端", 20f, true)
        val tlp = LinearLayout.LayoutParams(0, -2, 1f)
        tlp.leftMargin = dp(10)
        top.addView(title, tlp)
        val themeBtn = pill(if (dark) "浅色" else "深色", false) {
            dark = !dark
            getSharedPreferences(PREFS, MODE_PRIVATE).edit().putString("theme", if (dark) "dark" else "light").apply()
            resolveColors(); recreate()
        }
        top.addView(themeBtn)
        col.addView(top)

        val sv = ScrollView(this)
        sv.isFillViewport = true
        content = LinearLayout(this)
        content.orientation = LinearLayout.VERTICAL
        content.setPadding(dp(16), dp(6), dp(16), dp(18))
        sv.addView(content, ViewGroup.LayoutParams(-1, -2))
        col.addView(sv, LinearLayout.LayoutParams(-1, 0, 1f))

        bottomBar = LinearLayout(this)
        bottomBar.orientation = LinearLayout.HORIZONTAL
        bottomBar.setPadding(dp(12), dp(8), dp(12), dp(12))
        bottomBar.background = rounded(card, 26, stroke, 1)
        val lp = LinearLayout.LayoutParams(-1, -2)
        lp.setMargins(dp(14), 0, dp(14), dp(12))
        col.addView(bottomBar, lp)
    }

    private fun render() {
        content.removeAllViews()
        bottomBar.removeAllViews()
        when (tab) {
            0 -> renderHome()
            1 -> renderHistory()
            else -> renderSettings()
        }
        val labels = listOf("入口", "记录", "我的")
        val icons = listOf("◉", "◷", "☺")
        for (i in labels.indices) {
            val item = LinearLayout(this)
            item.orientation = LinearLayout.VERTICAL
            item.gravity = Gravity.CENTER
            item.setPadding(dp(6), dp(9), dp(6), dp(9))
            item.background = rounded(if (tab == i) accentSoft else Color.TRANSPARENT, 100)
            val ic = tv(icons[i], 16f, true, if (tab == i) accent else muted)
            ic.gravity = Gravity.CENTER
            val lb = tv(labels[i], 11f, tab == i, if (tab == i) accent else muted)
            lb.gravity = Gravity.CENTER
            item.addView(ic); item.addView(lb)
            item.setOnClickListener { tab = i; render() }
            bottomBar.addView(item, LinearLayout.LayoutParams(0, -2, 1f).apply { setMargins(dp(3), 0, dp(3), 0) })
        }
    }

    private fun sectionTitle(s: String) {
        val v = tv(s, 12.5f, true, muted)
        v.setPadding(dp(4), dp(12), dp(4), dp(6))
        content.addView(v)
    }

    private fun renderHome() {
        val hero = cardContainer()
        val badge = tv("独立网页入口", 11.5f, true, accent)
        badge.gravity = Gravity.CENTER
        badge.setPadding(dp(10), dp(5), dp(10), dp(5))
        badge.background = rounded(accentSoft, 100)
        hero.addView(badge, LinearLayout.LayoutParams(-2, -2))
        val title = tv("豆包官方客户端", 26f, true)
        title.setPadding(0, dp(10), 0, dp(4))
        hero.addView(title)
        val desc = tv("原生客户端入口：检测本机官方客户端或打开豆包官方下载页。Android 端不内嵌 Wine/网页，提供独立原生卡片界面。", 14f, false, muted)
        desc.setPadding(0, 0, 0, dp(12))
        hero.addView(desc)
        val url = tv(URL, 13.5f, true, accent)
        url.setPadding(dp(12), dp(10), dp(12), dp(10))
        url.background = rounded(accentSoft, 14)
        hero.addView(url, LinearLayout.LayoutParams(-1, -2))
        val open = actionButton("用系统浏览器打开", true) { openUrl() }
        hero.addView(open, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(12) })
        val copy = actionButton("复制网址", false) { copyUrl() }
        hero.addView(copy, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(8) })
        content.addView(hero)

        sectionTitle("说明")
        val info = cardContainer()
        listOf(
            "• 本应用不申请网络权限，只负责打开官方客户端或系统浏览器下载页。",
            "• 不保存账号、不读取其他应用数据、不含任何系统电源动作。",
            "• 如系统未安装浏览器，将给出明确提示。"
        ).forEach {
            val t = tv(it, 13.5f, false, muted)
            t.setPadding(0, dp(4), 0, dp(4))
            info.addView(t)
        }
        content.addView(info)
    }

    private fun renderHistory() {
        val prefs = getSharedPreferences(PREFS, MODE_PRIVATE)
        val raw = prefs.getString("history", "") ?: ""
        val items = raw.split("\n").filter { it.isNotBlank() }.take(20)
        val c = cardContainer()
        c.addView(tv("最近打开记录", 18f, true))
        if (items.isEmpty()) {
            val e = tv("还没有打开记录。回到「入口」点击打开后，会在这里记录时间。", 13.5f, false, muted)
            e.setPadding(0, dp(8), 0, 0)
            c.addView(e)
        } else {
            items.forEachIndexed { i, line ->
                val row = LinearLayout(this)
                row.orientation = LinearLayout.HORIZONTAL
                row.gravity = Gravity.CENTER_VERTICAL
                row.setPadding(0, dp(11), 0, dp(11))
                val dot = View(this)
                dot.background = rounded(accent, 100)
                row.addView(dot, LinearLayout.LayoutParams(dp(8), dp(8)))
                val t = tv(line, 13.5f, false)
                t.setPadding(dp(10), 0, 0, 0)
                row.addView(t, LinearLayout.LayoutParams(0, -2, 1f))
                c.addView(row)
                if (i != items.lastIndex) {
                    val divider = View(this)
                    divider.setBackgroundColor(stroke)
                    c.addView(divider, LinearLayout.LayoutParams(-1, dp(1)))
                }
            }
        }
        content.addView(c)
        val clear = actionButton("清空记录", false) {
            prefs.edit().remove("history").apply(); render()
        }
        content.addView(clear, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(12) })
    }

    private fun renderSettings() {
        val prefs = getSharedPreferences(PREFS, MODE_PRIVATE)
        sectionTitle("外观")
        val themeCard = cardContainer()
        val cur = prefs.getString("theme", "system") ?: "system"
        val row = LinearLayout(this); row.orientation = LinearLayout.HORIZONTAL
        listOf("light" to "浅色", "dark" to "深色", "system" to "跟随系统").forEach { (k, label) ->
            val p = pill(label, cur == k) {
                prefs.edit().putString("theme", k).apply()
                dark = when (k) { "dark" -> true; "light" -> false; else -> (resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK) == Configuration.UI_MODE_NIGHT_YES }
                resolveColors(); recreate()
            }
            row.addView(p, LinearLayout.LayoutParams(0, -2, 1f).apply { if (k != "light") leftMargin = dp(6) })
        }
        themeCard.addView(row)
        val dyn = tv("Material You 动态取色（Android 12+）  ${if (prefs.getBoolean("dynamic", true)) "已开启" else "已关闭"}", 13.5f, false, muted)
        dyn.setPadding(0, dp(12), 0, 0)
        dyn.setOnClickListener {
            prefs.edit().putBoolean("dynamic", !prefs.getBoolean("dynamic", true)).apply()
            resolveColors(); recreate()
        }
        themeCard.addView(dyn)
        content.addView(themeCard)

        sectionTitle("关于")
        val about = cardContainer()
        about.addView(tv("豆包官方客户端 $VERSION", 16f, true))
        val d = tv("纯原生日志启动器 · 澎湃 4 / ColorOS 17 / One UI 9.5 风格\n思源黑体 Source Han Sans 已随包内置并应用。", 13.5f, false, muted)
        d.setPadding(0, dp(6), 0, 0); about.addView(d)
        content.addView(about)

        val exit = actionButton("退出软件", false) { finishAffinity() }
        content.addView(exit, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(12) })
    }

    private fun openUrl() {
        try {
            val i = Intent(Intent.ACTION_VIEW, Uri.parse(URL)).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            startActivity(i)
            val stamp = SimpleDateFormat("yyyy-MM-dd HH:mm", Locale.getDefault()).format(Date())
            val prefs = getSharedPreferences(PREFS, MODE_PRIVATE)
            val old = prefs.getString("history", "") ?: ""
            val list = (listOf("$stamp  已在系统浏览器打开") + old.split("\n").filter { it.isNotBlank() }).take(30)
            prefs.edit().putString("history", list.joinToString("\n")).apply()
            Toast.makeText(this, "已交给系统浏览器打开", Toast.LENGTH_SHORT).show()
        } catch (e: Throwable) {
            Toast.makeText(this, "无法打开系统浏览器：${e.message ?: "未找到可用浏览器"}", Toast.LENGTH_LONG).show()
        }
    }

    private fun copyUrl() {
        try {
            val cm = getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
            cm.setPrimaryClip(ClipData.newPlainText("豆包官方客户端", URL))
            Toast.makeText(this, "网址已复制", Toast.LENGTH_SHORT).show()
        } catch (_: Throwable) { Toast.makeText(this, "复制失败", Toast.LENGTH_SHORT).show() }
    }
}
