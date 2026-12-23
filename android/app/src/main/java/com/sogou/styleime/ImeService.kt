package com.sogou.styleime

import android.content.Context
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.inputmethodservice.InputMethodService
import android.view.Gravity
import android.view.View
import android.view.inputmethod.EditorInfo
import android.widget.HorizontalScrollView
import android.widget.LinearLayout
import android.widget.TextView
import org.json.JSONArray

class ImeService : InputMethodService() {
    private var compose = ""
    private var english = false
    private var dark = true
    private var reg: Typeface? = null
    private var bold: Typeface? = null
    private var candBar: LinearLayout? = null
    private var composingTv: TextView? = null
    private var root: LinearLayout? = null

    private val dict: Map<String, List<String>> = mapOf(
        "ni" to listOf("你", "呢", "泥", "拟", "逆"), "hao" to listOf("好", "号", "毫", "豪", "浩"),
        "wo" to listOf("我", "握", "窝", "沃"), "shi" to listOf("是", "时", "事", "十", "使", "市"),
        "de" to listOf("的", "得", "地", "德"), "zhong" to listOf("中", "种", "重", "终", "钟"),
        "guo" to listOf("国", "过", "果", "锅"), "ren" to listOf("人", "认", "忍", "任"),
        "le" to listOf("了", "乐", "勒"), "zai" to listOf("在", "再", "载", "灾"),
        "ma" to listOf("吗", "妈", "马", "嘛"), "bu" to listOf("不", "部", "步", "布"),
        "mei" to listOf("没", "美", "每", "妹"), "you" to listOf("有", "又", "友", "由", "游"),
        "he" to listOf("和", "喝", "合", "河", "何"), "ta" to listOf("他", "她", "它", "塔"),
        "men" to listOf("们", "门", "闷"), "hen" to listOf("很", "恨", "狠"), "da" to listOf("大", "打", "达", "答"),
        "xiao" to listOf("小", "笑", "校", "晓"), "shuo" to listOf("说", "硕"), "kan" to listOf("看", "刊", "砍"),
        "lai" to listOf("来", "赖"), "qu" to listOf("去", "取", "区", "曲"), "dao" to listOf("到", "道", "倒", "刀"),
        "shang" to listOf("上", "商", "尚", "伤"), "xia" to listOf("下", "夏", "吓"), "yi" to listOf("一", "以", "已", "意", "易"),
        "er" to listOf("二", "而", "儿", "耳"), "san" to listOf("三", "散", "伞"), "si" to listOf("四", "思", "死", "司"),
        "wu" to listOf("五", "无", "物", "务"), "liu" to listOf("六", "流", "留"), "qi" to listOf("七", "起", "其", "期"),
        "ba" to listOf("八", "把", "吧", "爸"), "jiu" to listOf("九", "就", "久", "酒"), "shi0" to emptyList(),
        "nihao" to listOf("你好", "妮好"), "woshi" to listOf("我是"), "zhongguo" to listOf("中国"),
        "shijie" to listOf("世界"), "pengyou" to listOf("朋友"), "xiexie" to listOf("谢谢"),
        "zaijian" to listOf("再见"), "shouji" to listOf("手机"), "diannao" to listOf("电脑"),
        "shurufa" to listOf("输入法"), "styleime" to listOf("搜狗"), "zaoshanghao" to listOf("早上好")
    )
    private val syllables = dict.keys.sortedByDescending { it.length }

    private fun dp(v: Int) = (v * resources.displayMetrics.density).toInt()
    private fun bg(c: Int, r: Float = 14f, stroke: Int = 0): GradientDrawable = GradientDrawable().apply {
        shape = GradientDrawable.RECTANGLE; cornerRadius = dp(r.toInt()).toFloat(); setColor(c)
        if (stroke != 0) setStroke(dp(1), stroke)
    }
    private fun tv(s: String, size: Float, color: Int, strong: Boolean = false): TextView = TextView(this).apply {
        text = s; textSize = size; setTextColor(color); typeface = if (strong) bold ?: Typeface.DEFAULT_BOLD else reg ?: Typeface.DEFAULT
        gravity = Gravity.CENTER
    }
    private fun loadPhrases(): List<String> {
        val out = mutableListOf<String>()
        runCatching { val a = JSONArray(getSharedPreferences("sogou_ime", Context.MODE_PRIVATE).getString("phrases", "[]")); for (i in 0 until a.length()) out.add(a.getString(i)) }
        return out
    }

    override fun onCreate() {
        super.onCreate()
        reg = runCatching { Typeface.createFromAsset(assets, "fonts/SourceHanSansCN-Regular.otf") }.getOrNull()
        bold = runCatching { Typeface.createFromAsset(assets, "fonts/SourceHanSansCN-Bold.otf") }.getOrNull()
        dark = getSharedPreferences("sogou_ime", Context.MODE_PRIVATE).getBoolean("dark", true)
    }

    override fun onStartInput(attribute: EditorInfo?, restarting: Boolean) {
        super.onStartInput(attribute, restarting)
        compose = ""; refreshCandidates()
    }

    override fun onEvaluateFullscreenMode(): Boolean = false

    override fun onCreateInputView(): View {
        val bgC = if (dark) 0xFF101217.toInt() else 0xFFEEF3FF.toInt()
        val keyC = if (dark) 0xFF2A2E3A.toInt() else 0xFFFFFFFF.toInt()
        val textC = if (dark) 0xFFF1F3F8.toInt() else 0xFF17233D.toInt()
        val muted = if (dark) 0xFF9AA1B0.toInt() else 0xFF5D6B85.toInt()
        val accent = if (dark) 0xFF9DB4FF.toInt() else 0xFF1668FF.toInt()
        val border = if (dark) 0xFF3A4050.toInt() else 0xFFD8E2F5.toInt()
        val root = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setBackgroundColor(bgC); setPadding(dp(6), dp(6), dp(6), dp(8)) }
        this.root = root

        // 候选栏
        val top = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setBackground(bg(if (dark) 0xFF1B1E26.toInt() else 0xFFFFFFFF.toInt(), 16f, border)); setPadding(dp(8), dp(6), dp(8), dp(6)) }
        composingTv = tv("", 12.5f, muted).apply { gravity = Gravity.START; setPadding(dp(4), 0, 0, dp(2)) }
        top.addView(composingTv)
        val sv = HorizontalScrollView(this); sv.isHorizontalScrollBarEnabled = false
        candBar = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL }
        sv.addView(candBar)
        top.addView(sv)
        root.addView(top, LinearLayout.LayoutParams(-1, -2).apply { bottomMargin = dp(6) })

        val rows = listOf("qwertyuiop", "asdfghjkl", "zxcvbnm")
        for ((ri, letters) in rows.withIndex()) {
            val row = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER }
            if (ri == 2) row.addView(key("⇧", 0, muted, keyC, border, false) { english = !english; refreshCandidates() }, LinearLayout.LayoutParams(0, -2, 1.4f))
            for (ch in letters) row.addView(key(ch.toString(), 0, textC, keyC, border, false) { onLetter(ch) }, LinearLayout.LayoutParams(0, -2, 1f))
            if (ri == 2) row.addView(key("⌫", 0, muted, keyC, border, false) { onBackspace() }, LinearLayout.LayoutParams(0, -2, 1.4f))
            root.addView(row, LinearLayout.LayoutParams(-1, -2).apply { bottomMargin = dp(4) })
        }
        val bottom = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER }
        bottom.addView(key(if (english) "英" else "中", 0, accent, keyC, border, true) { english = !english; refreshCandidates() }, LinearLayout.LayoutParams(0, -2, 1.2f))
        bottom.addView(key(",", 0, textC, keyC, border, false) { onLetter(',') }, LinearLayout.LayoutParams(0, -2, 0.8f))
        bottom.addView(key("空格", 0, textC, keyC, border, false) { onSpace() }, LinearLayout.LayoutParams(0, -2, 3.6f))
        bottom.addView(key("。", 0, textC, keyC, border, false) { onLetter('。') }, LinearLayout.LayoutParams(0, -2, 0.8f))
        bottom.addView(key("↵", 0, 0xFFFFFFFF.toInt(), accent, accent, true) { onEnter() }, LinearLayout.LayoutParams(0, -2, 1.2f))
        root.addView(bottom, LinearLayout.LayoutParams(-1, -2))
        refreshCandidates()
        return root
    }

    private fun key(label: String, _unused: Int, color: Int, fill: Int, stroke: Int, strong: Boolean, onClick: () -> Unit): TextView {
        return tv(label, 17f, color, strong).apply {
            setPadding(0, dp(11), 0, dp(11)); background = bg(fill, 10f, stroke)
            layoutParams = LinearLayout.LayoutParams(0, -2, 1f).apply { setMargins(dp(2), 0, dp(2), 0) }
            setOnClickListener { onClick() }
        }
    }

    private fun onLetter(ch: Char) {
        if (english) { currentInputConnection?.commitText(ch.toString(), 1); return }
        compose += ch; refreshCandidates()
    }
    private fun onBackspace() {
        val ic = currentInputConnection ?: return
        if (compose.isNotEmpty()) { compose = compose.dropLast(1); refreshCandidates() }
        else { ic.deleteSurroundingText(1, 0) }
    }
    private fun onSpace() {
        if (english) { currentInputConnection?.commitText(" ", 1); return }
        if (compose.isEmpty()) { currentInputConnection?.commitText(" ", 1); return }
        val cs = buildCandidates(); val pick = cs.firstOrNull() ?: compose
        currentInputConnection?.commitText(pick, 1); compose = ""; refreshCandidates()
    }
    private fun onEnter() {
        if (compose.isNotEmpty()) { onSpace(); return }
        val ic = currentInputConnection ?: return
        val action = currentInputEditorInfo?.imeOptions?.and(EditorInfo.IME_MASK_ACTION) ?: EditorInfo.IME_ACTION_NONE
        if (action != EditorInfo.IME_ACTION_NONE && action != EditorInfo.IME_ACTION_UNSPECIFIED) ic.performEditorAction(action) else ic.commitText("\n", 1)
    }

    private fun segment(s: String): List<String> {
        val out = mutableListOf<String>(); var i = 0
        while (i < s.length) {
            val m = syllables.firstOrNull { s.startsWith(it, i) }
            if (m != null) { out.add(m); i += m.length } else { out.add(s.substring(i)); break }
        }
        return out
    }
    private fun buildCandidates(): List<String> {
        if (compose.isBlank()) return emptyList()
        val out = LinkedHashSet<String>()
        for (p in loadPhrases()) if (out.size < 3) out.add(p)
        dict[compose]?.let { out.addAll(it) }
        val segs = segment(compose)
        if (segs.size > 1) {
            val conv = segs.joinToString("") { dict[it]?.firstOrNull() ?: it }
            out.add(conv)
            val last = dict[segs.last()] ?: emptyList()
            out.addAll(last)
        } else if (out.isEmpty()) {
            out.add(compose)
        }
        return out.toList()
    }

    private fun refreshCandidates() {
        val bar = candBar ?: return
        bar.removeAllViews()
        composingTv?.text = if (compose.isBlank()) (if (english) "英文模式" else "搜狗风格输入法 · 输入拼音") else compose
        val muted = if (dark) 0xFF9AA1B0.toInt() else 0xFF5D6B85.toInt()
        val accent = if (dark) 0xFF9DB4FF.toInt() else 0xFF1668FF.toInt()
        val cands = buildCandidates()
        if (cands.isEmpty()) {
            bar.addView(tv(if (english) "ABC" else "styleime", 14f, muted)); return
        }
        cands.forEachIndexed { i, c ->
            val item = tv(c, if (i == 0) 16f else 14.5f, if (i == 0) accent else muted, i == 0).apply {
                setPadding(dp(12), dp(6), dp(12), dp(6))
                setOnClickListener { currentInputConnection?.commitText(c, 1); compose = ""; refreshCandidates() }
            }
            bar.addView(item)
        }
    }
}
