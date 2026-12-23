package com.sogou.styleime

import android.content.Context
import android.content.Intent
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.os.Bundle
import android.provider.Settings
import android.text.InputType
import android.view.Gravity
import android.view.View
import android.view.inputmethod.InputMethodManager
import android.widget.*
import org.json.JSONArray

class MainActivity : android.app.Activity() {
    private val prefs by lazy { getSharedPreferences("sogou_ime", Context.MODE_PRIVATE) }
    private var dark = false
    private var reg: Typeface? = null
    private var bold: Typeface? = null
    private lateinit var root: LinearLayout
    private lateinit var input: EditText
    private var phrases = mutableListOf<String>()
    private var phraseInput = ""

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        dark = prefs.getBoolean("dark", false)
        reg = runCatching { Typeface.createFromAsset(assets, "fonts/SourceHanSansCN-Regular.otf") }.getOrNull()
        bold = runCatching { Typeface.createFromAsset(assets, "fonts/SourceHanSansCN-Bold.otf") }.getOrNull()
        loadPhrases()
        root = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(18), dp(18), dp(18), dp(24)) }
        val sv = ScrollView(this); sv.addView(root); setContentView(sv)
        render()
    }

    private fun loadPhrases() {
        phrases.clear()
        runCatching { val a = JSONArray(prefs.getString("phrases", "[]")); for (i in 0 until a.length()) phrases.add(a.getString(i)) }
    }
    private fun savePhrases() {
        val a = JSONArray(); phrases.forEach { a.put(it) }
        prefs.edit().putString("phrases", a.toString()).apply()
    }
    private fun bg(c: Int, r: Float = 24f, stroke: Int = 0): GradientDrawable = GradientDrawable().apply {
        shape = GradientDrawable.RECTANGLE; cornerRadius = dp(r.toInt()).toFloat(); setColor(c)
        if (stroke != 0) setStroke(dp(1), stroke)
    }
    private fun tv(s: String, size: Float, strong: Boolean = false, color: Int = 0xFF17233D.toInt()): TextView = TextView(this).apply {
        text = s; textSize = size; setTextColor(color); typeface = if (strong) bold ?: Typeface.DEFAULT_BOLD else reg ?: Typeface.DEFAULT
    }
    private fun dp(v: Int): Int = (v * resources.displayMetrics.density).toInt()

    private fun render() {
        root.removeAllViews()
        val bgC = if (dark) 0xFF101217.toInt() else 0xFFF4F7FF.toInt()
        val cardC = if (dark) 0xFF1B1E26.toInt() else 0xFFFFFFFF.toInt()
        val textC = if (dark) 0xFFF1F3F8.toInt() else 0xFF17233D.toInt()
        val muted = if (dark) 0xFF9AA1B0.toInt() else 0xFF5D6B85.toInt()
        val accent = if (dark) 0xFF9DB4FF.toInt() else 0xFF1668FF.toInt()
        root.setBackgroundColor(bgC)

        val head = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL }
        head.addView(tv("豆", 20f, true, 0xFFFFFFFF.toInt()).apply { gravity = Gravity.CENTER; setBackground(bg(accent, 14f)); setPadding(dp(12), dp(8), dp(12), dp(8)) })
        head.addView(tv("  搜狗风格输入法", 21f, true, textC).apply { layoutParams = LinearLayout.LayoutParams(0, -2, 1f) })
        val theme = tv(if (dark) "浅色" else "深色", 13f, true, accent).apply { setPadding(dp(14), dp(7), dp(14), dp(7)); setBackground(bg(if (dark) 0xFF27304A.toInt() else 0xFFE8F0FF.toInt(), 18f)); setOnClickListener { dark = !dark; prefs.edit().putBoolean("dark", dark).apply(); render() } }
        head.addView(theme); root.addView(head); root.addView(Space(this).apply { layoutParams = LinearLayout.LayoutParams(1, dp(14)) })

        // 启用状态卡片
        val c1 = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(16), dp(14), dp(16), dp(14)); setBackground(bg(cardC, 22f, if (dark) 0xFF2C313E.toInt() else 0xFFE1E8F7.toInt())) }
        c1.addView(tv("启用与切换", 16f, true, textC)); c1.addView(tv("搜狗风格输入法 · 全拼键盘 · 内置基础词库与常用短语", 12.5f, false, muted).apply { setPadding(0, dp(4), 0, dp(8)) })
        try { val imm = getSystemService(Context.INPUT_METHOD_SERVICE) as InputMethodManager; val on = imm.enabledInputMethodList.any { it.packageName == packageName }; c1.addView(tv(if (on) "状态：已启用" else "状态：未启用", 12.5f, true, if (on) 0xFF2DA44E.toInt() else 0xFFD64550.toInt())) } catch (_: Exception) {}
        val row = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; setPadding(0, dp(8), 0, 0) }
        row.addView(tv("去系统启用", 13f, true, 0xFFFFFFFF.toInt()).apply { gravity = Gravity.CENTER; setPadding(dp(12), dp(9), dp(12), dp(9)); setBackground(bg(accent, 14f)); layoutParams = LinearLayout.LayoutParams(0, -2, 1f).apply { marginEnd = dp(8) }; setOnClickListener { startActivity(Intent(Settings.ACTION_INPUT_METHOD_SETTINGS)) } })
        row.addView(tv("切换输入法", 13f, true, textC).apply { gravity = Gravity.CENTER; setPadding(dp(12), dp(9), dp(12), dp(9)); setBackground(bg(if (dark) 0xFF22252E.toInt() else 0xFFF5F7FC.toInt(), 14f)); layoutParams = LinearLayout.LayoutParams(0, -2, 1f); setOnClickListener { (getSystemService(Context.INPUT_METHOD_SERVICE) as? InputMethodManager)?.showInputMethodPicker() } })
        c1.addView(row); root.addView(c1); root.addView(Space(this).apply { layoutParams = LinearLayout.LayoutParams(1, dp(12)) })

        // 输入体验
        val c2 = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(16), dp(14), dp(16), dp(14)); setBackground(bg(cardC, 22f, if (dark) 0xFF2C313E.toInt() else 0xFFE1E8F7.toInt())) }
        c2.addView(tv("输入体验", 16f, true, textC)); c2.addView(tv("点击输入框唤起搜狗风格输入法，输入拼音选候选。", 12.5f, false, muted).apply { setPadding(0, dp(4), 0, dp(8)) })
        input = EditText(this).apply { hint = "点这里试打：nihao / zhongguo"; textSize = 14f; typeface = reg; setTextColor(textC); setHintTextColor(muted); setBackground(bg(if (dark) 0xFF22252E.toInt() else 0xFFF5F7FC.toInt(), 14f)); setPadding(dp(12), dp(10), dp(12), dp(10)); inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_MULTI_LINE; minHeight = dp(64) }
        c2.addView(input, LinearLayout.LayoutParams(-1, -2)); root.addView(c2); root.addView(Space(this).apply { layoutParams = LinearLayout.LayoutParams(1, dp(12)) })

        // 常用短语
        val c3 = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(16), dp(14), dp(16), dp(14)); setBackground(bg(cardC, 22f, if (dark) 0xFF2C313E.toInt() else 0xFFE1E8F7.toInt())) }
        c3.addView(tv("常用短语", 16f, true, textC)); c3.addView(tv("候选栏会优先展示这些短语，保存在本机。", 12.5f, false, muted).apply { setPadding(0, dp(4), 0, dp(8)) })
        val pr = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL }
        val pe = EditText(this).apply { hint = "例如：收到，马上处理"; setText(phraseInput); textSize = 13.5f; typeface = reg; setTextColor(textC); setHintTextColor(muted); setBackground(bg(if (dark) 0xFF22252E.toInt() else 0xFFF5F7FC.toInt(), 14f)); setPadding(dp(12), dp(9), dp(12), dp(9)); setOnEditorActionListener { v, _, _ -> phraseInput = v.text.toString(); false } }
        pr.addView(pe, LinearLayout.LayoutParams(0, -2, 1f).apply { marginEnd = dp(8) })
        pr.addView(tv("添加", 13f, true, 0xFFFFFFFF.toInt()).apply { gravity = Gravity.CENTER; setPadding(dp(14), dp(10), dp(14), dp(10)); setBackground(bg(accent, 14f)); setOnClickListener { val v = pe.text.toString().trim(); if (v.isNotEmpty()) { phrases.add(v); phraseInput = ""; savePhrases(); render() } else Toast.makeText(this@MainActivity, "请输入短语", Toast.LENGTH_SHORT).show() } })
        c3.addView(pr)
        phrases.forEachIndexed { i, p ->
            val r = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL; setPadding(dp(10), dp(8), dp(10), dp(8)); setBackground(bg(if (dark) 0xFF22252E.toInt() else 0xFFF5F7FC.toInt(), 14f)); layoutParams = LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(7) } }
            r.addView(tv("• $p", 13.5f, false, textC), LinearLayout.LayoutParams(0, -2, 1f))
            r.addView(tv("删除", 12.5f, true, 0xFFD64550.toInt()).apply { setPadding(dp(8), dp(4), dp(4), dp(4)); setOnClickListener { phrases.removeAt(i); savePhrases(); render() } })
            c3.addView(r)
        }
        root.addView(c3); root.addView(Space(this).apply { layoutParams = LinearLayout.LayoutParams(1, dp(12)) })

        val foot = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(16), dp(14), dp(16), dp(14)); setBackground(bg(cardC, 22f, if (dark) 0xFF2C313E.toInt() else 0xFFE1E8F7.toInt())) }
        foot.addView(tv("搜狗风格输入法 1.0.0 · Android 原生版", 14f, true, textC))
        foot.addView(tv("纯 Kotlin 原生输入法服务与设置页，无 WebView；思源黑体随包内置。", 12.5f, false, muted).apply { setPadding(0, dp(4), 0, dp(8)) })
        foot.addView(tv("退出软件", 13.5f, true, textC).apply { gravity = Gravity.CENTER; setPadding(dp(12), dp(10), dp(12), dp(10)); setBackground(bg(if (dark) 0xFF22252E.toInt() else 0xFFF5F7FC.toInt(), 14f)); setOnClickListener { finishAffinity() } })
        root.addView(foot)
    }
}


